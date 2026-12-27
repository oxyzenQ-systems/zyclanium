// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX11 sizing law: "naga tahu batasnya" — the oQs-engine's maps are
//! sized from the machine, under a total memory budget, and the
//! resolution is reported, never implied.
//!
//! The budget covers the four per-CPU LRU rate maps (runtime_ns,
//! wait_ns, page_alloc, block_bytes). A per-CPU hash's kernel
//! memory is roughly `entries x possible_cpus x (key + value +
//! per-slot overhead)`; the sizing below uses the CONSERVATIVE
//! closed form (assumes every possible CPU has a full slot set,
//! adds the kernel's per-entry hashing overhead) so the real
//! footprint lands UNDER the budget, never over it.
//!
//! The formula, stated openly:
//!   proc_slots = the LRU capacity per map for process-keyed maps
//!                (runtime_ns, wait_ns share one size)
//!   cg_slots   = the capacity for the cgroup-keyed maps
//!                (page_alloc, block_bytes share one size)
//!   bytes_per_entry_per_cpu = key_size + value_size + 32 (the
//!                kernel's hlist node + bucket share, rounded up)
//!   budget     = 64 MiB total, fixed by the budget law below
//!
//! Resolution ladder (the honesty surface):
//!   1. read ZYCLANIUM_PROC_FLOOR (the test override; a value
//!      smaller than nproc simulates a bigger machine honestly -
//!      the sizing only ever sees the floor, never a lie about
//!      the machine);
//!   2. else read nproc (the online CPU count the kernel reports);
//!   3. size the maps so proc_slots >= floor x 64 (the working
//!      set a fully-loaded machine can produce) while the four
//!      maps' worst-case total stays <= budget;
//!   4. if even the minimum honest sizes (1024 slots each) bust
//!      the budget, REFUSE - a oQs-engine that would silently
//!      under-allocate is a oQs-engine that lies about its capacity.

use crate::error::{Error, Result};

/// The total budget the four rate maps may consume (worst case):
/// 64 MiB, the ZX11 law. Fixed here so every surface (attach's
/// refusal, status's report, doctor's row, the tests) reads the
/// same number.
pub const BUDGET_BYTES: u64 = 64 * 1024 * 1024;

/// The comfortable capacity floor per map on a NORMAL machine:
/// below this a small host's LRU tracks too small a working set.
/// NOT a hard floor: the budget law wins - a huge machine
/// (100k+ CPUs) cannot afford 1024 slots/CPU under 64 MiB and the
/// sizing honestly steps below it (the report line says what was
/// planted); the hard refusal fires only when even ONE slot per
/// CPU per map busts the budget.
pub const MIN_SLOTS: u32 = 1024;
/// The absolute floor: a map tracking fewer rows than the machine
/// has CPUs cannot represent one hot task per CPU - that is the
/// refusal line, not a sizing result.
pub const ABSOLUTE_FLOOR: u32 = 1;

/// The per-process multiplier: how many tracked slots per CPU the
/// sizing aims for (the working-set headroom - a CPU can host far
/// more tasks than 64, but the LRU keeps the HOT ones; the
/// witness battery's eviction detector reports the reclaim).
pub const SLOTS_PER_CPU: u32 = 64;

/// The environment override for tests and simulations: when set,
/// the sizing uses this CPU count instead of the machine's nproc
/// (documented as the test seam; a production machine never sets
/// it).
pub const PROC_FLOOR_ENV: &str = "ZYCLANIUM_PROC_FLOOR";

/// One map's shape for the resolution report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapShape {
    /// The map this shape sizes (its name in the object).
    pub name: &'static str,
    /// The LRU capacity (entries per CPU).
    pub slots: u32,
    /// The entry's key width in bytes.
    pub key_bytes: u32,
    /// The entry's value width in bytes.
    pub value_bytes: u32,
}

impl MapShape {
    /// The worst-case kernel bytes this map can occupy across all
    /// `cpus` (the conservative closed form: every CPU holds a
    /// full slot set). The dormant lane never sizes (attach
    /// refuses first); the full lane and the tests read this.
    #[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
    pub fn worst_case_bytes(&self, cpus: u32) -> u64 {
        let per_entry = (self.key_bytes + self.value_bytes + 32) as u64;
        self.slots as u64 * cpus as u64 * per_entry
    }
}

/// The resolved sizing: what attach planted (or must plant), with
/// the numbers the surfaces report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// The CPU count the sizing saw (the env override or nproc).
    pub cpus: u32,
    /// The process-keyed maps' capacity (runtime_ns, wait_ns).
    pub proc_slots: u32,
    /// The cgroup-keyed maps' capacity (page_alloc, block_bytes).
    pub cg_slots: u32,
    /// The worst-case total bytes of the four rate maps.
    pub worst_case_bytes: u64,
}

impl Resolution {
    /// The one-line human report every surface prints (status,
    /// doctor, attach's verbose line): plain, with the numbers.
    /// When the budget stepped below the comfortable floor the
    /// line says WHAT that means ("tracking top N procs/CPU"),
    /// so a huge machine's smaller maps are never mistaken for a
    /// misconfiguration.
    pub fn report_line(&self) -> String {
        let budget_mib = BUDGET_BYTES / (1024 * 1024);
        let base = format!(
            "maps: proc-keyed {} slots, cgroup-keyed {} slots, worst-case {} MiB of the {} MiB budget (sized for {} CPUs)",
            self.proc_slots,
            self.cg_slots,
            self.worst_case_bytes / (1024 * 1024),
            budget_mib,
            self.cpus
        );
        if self.proc_slots < MIN_SLOTS {
            format!("{base} - tracking top {} procs/CPU", self.proc_slots)
        } else {
            base
        }
    }
}

/// Read the CPU count the sizing will use: the env override when
/// set (tests and simulations), else the machine's online CPUs.
/// A machine reporting zero possible CPUs (a broken sysconf) is
/// refused loudly - never sized on a lie.
pub fn effective_cpus() -> Result<u32> {
    if let Ok(raw) = std::env::var(PROC_FLOOR_ENV) {
        let parsed: u32 = raw.trim().parse().map_err(|_| {
            Error::runtime(format!(
                "{PROC_FLOOR_ENV} is set but not a number: {raw:?}. unset it or set a CPU count"
            ))
        })?;
        if parsed == 0 {
            return Err(Error::runtime(format!(
                "{PROC_FLOOR_ENV}=0 refuses to size: a zero-CPU machine cannot host the oqs_engine"
            )));
        }
        return Ok(parsed);
    }
    let n = std::thread::available_parallelism()
        .map_err(|e| Error::runtime(format!("cannot read the CPU count: {e}")))?;
    let n = n.get() as u32;
    if n == 0 {
        return Err(Error::runtime(
            "the kernel reports zero online CPUs: refusing to size the maps on a lie",
        ));
    }
    Ok(n)
}

/// The sizing core (pure; unit-pinned): given a CPU count, pick
/// the two capacities. The ladder:
///   1. aim: proc_slots = cpus x 64, cg_slots = 1024 (cgroups are
///      bounded by the container estate, not the CPU count);
///   2. if the four maps' worst case busts the budget, step
///      proc_slots down (halving) until it fits or MIN_SLOTS;
///   3. if even MIN_SLOTS everywhere busts the budget, refuse.
pub fn resolve(cpus: u32) -> Result<Resolution> {
    if cpus == 0 {
        return Err(Error::runtime(
            "resolve(0): a zero-CPU machine cannot host the oqs_engine",
        ));
    }
    // The shapes' arithmetic, single-sourced through
    // worst_case_bytes: two proc-keyed maps (u32 key, u64 value)
    // and two cgroup-keyed maps (u64 key, u64 value).
    let proc_shape = |slots: u32| MapShape {
        name: "runtime_ns",
        slots,
        key_bytes: 4,
        value_bytes: 8,
    };
    let cg_shape = |slots: u32| MapShape {
        name: "page_alloc",
        slots,
        key_bytes: 8,
        value_bytes: 8,
    };
    // The budget ceiling per map family, derived (not guessed):
    // each family gets half the budget.
    let family_budget = BUDGET_BYTES / 2;

    // The cgroup maps keep their comfortable 1024 unless the
    // budget cannot afford it; then they share the ladder down.
    let mut cg_slots: u32 = MIN_SLOTS;
    while cg_slots > ABSOLUTE_FLOOR && 2 * cg_shape(cg_slots).worst_case_bytes(cpus) > family_budget
    {
        cg_slots /= 2;
    }
    if 2 * cg_shape(cg_slots.max(ABSOLUTE_FLOOR)).worst_case_bytes(cpus) > family_budget {
        return Err(Error::runtime(format!(
            "attach refused: even one cgroup-map slot per CPU needs {} bytes for {cpus} CPUs, over the {} MiB budget. this machine cannot host the oqs_engine",
            2 * cg_shape(ABSOLUTE_FLOOR).worst_case_bytes(cpus),
            BUDGET_BYTES / (1024 * 1024)
        )));
    }

    // The proc maps: the aim is cpus x SLOTS_PER_CPU (at least
    // MIN_SLOTS on a normal machine), halved until the family
    // fits its half of the budget; never below one slot per CPU.
    let aim = (cpus as u64 * SLOTS_PER_CPU as u64)
        .max(MIN_SLOTS as u64)
        .min(u32::MAX as u64) as u32;
    let mut proc_slots = aim;
    while proc_slots > ABSOLUTE_FLOOR
        && 2 * proc_shape(proc_slots).worst_case_bytes(cpus) > family_budget
    {
        proc_slots /= 2;
    }
    if 2 * proc_shape(proc_slots.max(ABSOLUTE_FLOOR)).worst_case_bytes(cpus) > family_budget {
        return Err(Error::runtime(format!(
            "attach refused: even one proc-map slot per CPU needs {} bytes for {cpus} CPUs, over the {} MiB budget. this machine cannot host the oqs_engine",
            2 * proc_shape(ABSOLUTE_FLOOR).worst_case_bytes(cpus),
            BUDGET_BYTES / (1024 * 1024)
        )));
    }

    let total = 2 * proc_shape(proc_slots).worst_case_bytes(cpus)
        + 2 * cg_shape(cg_slots).worst_case_bytes(cpus);
    debug_assert!(total <= BUDGET_BYTES, "the ladder must land under budget");
    Ok(Resolution {
        cpus,
        proc_slots,
        cg_slots,
        worst_case_bytes: total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small machine gets the aim: at least MIN_SLOTS (the aim
    /// cpus x 64 = 256 is below the comfortable floor, so the
    /// floor wins), the comfortable cgroup capacity, well under
    /// budget.
    #[test]
    fn small_machine_gets_the_aim() {
        let r = resolve(4).unwrap();
        assert_eq!(
            r.proc_slots, MIN_SLOTS,
            "the comfortable floor wins on small hosts"
        );
        assert_eq!(r.cg_slots, MIN_SLOTS);
        assert!(r.worst_case_bytes <= BUDGET_BYTES);
        // The honest report names every number.
        assert!(r.report_line().contains("proc-keyed 1024 slots"));
        assert!(r.report_line().contains("sized for 4 CPUs"));
    }

    /// The tiny floor: a 1-CPU machine still gets at least
    /// MIN_SLOTS (the LRU needs a working set, not 64 rows).
    #[test]
    fn one_cpu_still_gets_the_floor() {
        let r = resolve(1).unwrap();
        assert_eq!(r.proc_slots, MIN_SLOTS);
    }

    /// A huge machine (the 100k-CPU simulation): the aim busts
    /// the budget; the halving ladder lands on a capacity that
    /// fits - BELOW the comfortable floor (the budget law wins),
    /// never below one slot per CPU, and the report names the
    /// honest "tracking top N procs/CPU" number.
    #[test]
    fn huge_machine_steps_down_to_fit() {
        let r = resolve(100_000).unwrap();
        assert!(r.worst_case_bytes <= BUDGET_BYTES, "must fit the budget");
        assert!(
            r.proc_slots >= ABSOLUTE_FLOOR,
            "never below one slot per CPU"
        );
        // With 100k CPUs the budget cannot hold the comfortable
        // 1024 floor (that alone is ~16 GiB): the ladder MUST have
        // stepped below it - and the report still names what was
        // planted.
        assert!(
            r.proc_slots < MIN_SLOTS,
            "100k CPUs cannot afford the comfortable floor: {}",
            r.proc_slots
        );
        let line = r.report_line();
        assert!(line.contains("sized for 100000 CPUs"), "the report: {line}");
    }

    /// The truly impossible machine: so many CPUs that even ONE
    /// slot per CPU per map busts the budget - the loud refusal,
    /// never a silent fit.
    #[test]
    fn impossible_machine_is_refused() {
        // 2^32 CPUs x 1 slot x 44 bytes x 2 maps is ~378 GiB: far
        // over any budget; resolve must refuse with the numbers.
        let err = resolve(u32::MAX).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("attach refused"), "the refusal text: {msg}");
        assert!(msg.contains("budget"), "names the budget: {msg}");
    }

    /// The closed form is conservative: the worst case assumes
    /// every CPU holds every slot.
    #[test]
    fn worst_case_is_monotone_in_cpus() {
        let small = resolve(2).unwrap();
        let big = resolve(4).unwrap();
        assert!(big.worst_case_bytes >= small.worst_case_bytes);
    }

    /// The shapes' arithmetic, pinned: the per-entry width the
    /// ladder uses is the shapes' own method.
    #[test]
    fn shape_arithmetic_is_pinned() {
        let m = MapShape {
            name: "runtime_ns",
            slots: 10,
            key_bytes: 4,
            value_bytes: 8,
        };
        assert_eq!(m.worst_case_bytes(2), 10 * 2 * (4 + 8 + 32));
    }

    /// The env override is the test seam: a floor smaller than
    /// nproc simulates a bigger machine honestly (the sizing only
    /// sees the number it is given).
    #[test]
    fn env_override_parses() {
        // resolve() itself is pure; the override lands in
        // effective_cpus(), pinned here through std::env in a
        // serial test (tests run multi-threaded, so this test
        // must not race others reading the same var: it uses a
        // guard value and restores it).
        let key = PROC_FLOOR_ENV;
        let saved = std::env::var(key).ok();
        // SAFETY of test hygiene: std::env::set_var is process-
        // global; this test is the only writer in the suite and
        // restores the previous state on exit.
        unsafe {
            // SAFETY: single-writer test hygiene (see above).
            std::env::set_var(key, "100000");
        }
        let cpus = effective_cpus().unwrap();
        // SAFETY: same single-writer hygiene as above.
        unsafe {
            std::env::remove_var(key);
        }
        if let Some(v) = saved {
            // SAFETY: restoring the pre-test value, same hygiene.
            unsafe {
                std::env::set_var(key, v);
            }
        }
        assert_eq!(cpus, 100_000);
        let r = resolve(cpus).unwrap();
        assert!(r.worst_case_bytes <= BUDGET_BYTES);
    }
}
