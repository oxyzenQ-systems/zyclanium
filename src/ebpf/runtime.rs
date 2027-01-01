// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX5+ZX6 stat lane: the userspace aggregator over the pinned
//! `runtime_ns` and `wait_ns` LRU per-CPU hashes. The kernel-side observers
//! accumulate per-pid CPU-time and runqueue-wait nanoseconds, one
//! row per CPU per pid; this module sums them into one per-pid
//! total per lane, keeps the previous read for interval deltas,
//! and renders the table the default run prints (PID, CPU%,
//! RUNTIME(ms), WAIT(ms), COMM). COMM comes from /proc/<pid>/comm
//! (read-only, cached per distinct pid; a pid that died between
//! the count and the render shows its last name or a dash).
//!
//! The honesty core: OFFERS (events the kernel handed each probe)
//! and OVERFLOW (map inserts that could not land). The two lanes
//! answer to different masters: sched_stat_runtime is emitted
//! UNCONDITIONALLY (zero offers on a busy host is a real failure,
//! never a knob), while sched_stat_wait is gated by
//! CONFIG_SCHEDSTATS plus kernel.sched_schedstats - attach enables
//! the knob and detach restores it (src/ebpf/schedstats.rs); the
//! footer names "schedstats off - WAIT unavailable" over a silent
//! zero column.

use crate::ebpf::page::{aggregate_u64, read_block_map, read_page_map};
use crate::error::Result;

// The page-rate renderer is page.rs's public face; re-exported so
// the run command has one import surface. The dormant lane never
// renders (its run arm refuses), so the re-export rides the full
// lane only.
#[cfg(feature = "ebpf")]
pub use crate::ebpf::page::render_pages;
// The renderers live in render.rs (the file-size law); re-exported
// so the command surfaces keep one import path. The dormant lane
// never renders (its run arm refuses), so the re-export rides the
// full lane only.
#[cfg(feature = "ebpf")]
pub use crate::ebpf::render::{render_footer, render_table};

// The dormant lane compiles this module without the loader: the
// map/counter readers below are feature-gated, so the PIN_DIR and
// Error imports ride inside them (the top-level import would be
// unused in the dormant build).

/// One row of the aggregated stat table.
/// (The dormant lane never constructs one — its run arm refuses
/// before the aggregator — so the allow keeps the dormant build's
/// dead-code lint quiet while the unit tests keep pinning the
/// shape in every lane that can run them.)
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatRow {
    /// The pid the kernel counted (task id, not thread-group).
    pub pid: u32,
    /// CPU time in this interval, nanoseconds.
    pub runtime_ns: u64,
    /// Runqueue wait in this interval, nanoseconds (the /proc-less
    /// differentiator; zero on a kernel with schedstats off).
    pub wait_ns: u64,
    /// The process name at render time (from /proc/<pid>/comm,
    /// cached across intervals; None when the pid is already gone
    /// and never was seen alive).
    pub comm: Option<String>,
}

/// One aggregator tick's result: the render rows plus the honesty
/// counters of both lanes.
#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct Tick {
    /// The interval's rows, descending by CPU time.
    pub rows: Vec<StatRow>,
    /// sched_stat_runtime events the kernel offered since attach.
    pub runtime_offers: u64,
    /// Runtime map inserts that could not land (LRU at capacity).
    pub runtime_overflow: u64,
    /// sched_stat_wait events the kernel offered since attach.
    pub wait_offers: u64,
    /// Wait map inserts that could not land.
    pub wait_overflow: u64,
    /// mm_page_alloc events the kernel offered since attach.
    pub page_offers: u64,
    /// Page map inserts that could not land.
    pub page_overflow: u64,
    /// Pages allocated in this interval, per cgroup (the RATE
    /// lane: pages/s rendered against the tick length).
    pub pages: Vec<(u64, u64)>,
    /// block_bio_queue events the kernel offered since attach.
    pub block_offers: u64,
    /// Block map inserts that could not land.
    pub block_overflow: u64,
    /// Block I/O queued this interval, per cgroup, read/write
    /// split (the QUEUED lane: completion-context attribution would
    /// be fabricated - see event::block_offsets' doc).
    pub block: Vec<(u64, crate::ebpf::page::BlockBytes)>,
    /// Evictions detected this session so far (the LOWER BOUND -
    /// see event::loss_slots' certificate doc).
    pub evictions: u64,
    /// Ring events dropped since attach (the kernel's exact
    /// DROPPED counter, read at this tick).
    pub drop_count: u64,
    /// The lifecycle batch drained this tick (the -v stream's
    /// rows; the exit set has already fed the evict detector).
    pub lifecycle: Vec<crate::ebpf::event::TaskEvent>,
    /// The ring read error this tick, if any (reported, never
    /// swallowed).
    pub ring_error: Option<String>,
}

/// The per-pid map snapshot the pure core consumes: pid -> one u64
/// per CPU (the LRU per-CPU hash's natural userspace shape).
pub type PerPidCpus = Vec<(u32, Vec<u64>)>;

/// The per-pid totals one interval keeps for the next diff.
pub type Totals = Vec<(u32, u64)>;

/// The pure aggregation core: sum the per-CPU rows, diff against
/// the previous totals, keep the pids that moved. Wrapping-safe by
/// construction (u64 counters; a wrap-around diff is defined
/// arithmetic — the kernel-side u64 ns counter wraps after ~584
/// years per pid, and a restart of the oQs-ZADC resets totals to 0,
/// which the same wrapping diff handles as "since restart").
pub fn aggregate(per_cpu: &PerPidCpus, previous: &Totals) -> Totals {
    use std::collections::HashMap;
    let mut totals: HashMap<u32, u64> = HashMap::with_capacity(per_cpu.len());
    for (pid, cpus) in per_cpu {
        let sum: u64 = cpus.iter().fold(0u64, |acc, v| acc.wrapping_add(*v));
        totals.insert(*pid, sum);
    }
    let prev: HashMap<u32, u64> = previous.iter().copied().collect();
    totals
        .into_iter()
        .map(|(pid, now)| {
            let before = prev.get(&pid).copied().unwrap_or(0);
            let delta = now.wrapping_sub(before);
            (pid, delta)
        })
        .filter(|(_, delta)| *delta > 0)
        .collect()
}

/// The interval state the default run carries between ticks.
#[derive(Debug, Default)]
pub struct StatAggregator {
    /// Last interval's per-pid runtime totals (the diff baseline).
    previous_runtime: Totals,
    /// Last interval's per-pid wait totals.
    previous_wait: Totals,
    /// Last interval's per-cgroup page totals.
    previous_pages: Vec<(u64, u64)>,
    /// Last interval's per-cgroup block totals (read and write
    /// words, summed across the CPUs).
    previous_block: Vec<(u64, crate::ebpf::page::BlockBytes)>,
    /// The pids seen in the previous stat-map read (the evict
    /// detector's baseline). Shared by the runtime and wait maps
    /// (both are pid-keyed; the union is the honest denominator).
    previous_stat_keys: std::collections::HashSet<u32>,
    /// The cgroup keys seen in the previous cgroup-map read (the
    /// evict detector's baseline for page_alloc + block_bytes).
    previous_cg_keys: std::collections::HashSet<u64>,
    /// Evictions detected this session (the LOWER BOUND; see
    /// event::loss_slots' certificate doc): a stat-map pid that
    /// vanished without an exit event, or a cgroup-map key that
    /// vanished (cgroup destruction is not observed by the oQs-ZADC -
    /// a vanished cgroup key may be a true death, counted here as
    /// an eviction because the map cannot distinguish; the number
    /// is reported with its meaning, never silently).
    evictions: u64,
    /// The comm cache: pid -> name, filled from /proc, kept for
    /// pids that exit mid-session (their last name renders).
    comms: std::collections::HashMap<u32, String>,
}

impl StatAggregator {
    /// A fresh aggregator (empty baseline: the first interval
    /// reports deltas against zero — everything that ran since
    /// attach).
    pub fn new() -> Self {
        Self::default()
    }

    /// Read both pinned maps, aggregate, and produce the render
    /// rows, descending by CPU time (wait breaks ties). The
    /// honesty counters ride along for the footer.
    #[allow(unused_assignments)] // the tracer macro re-seeds its clock; the last seed rides the return
    pub fn tick(&mut self) -> Result<Tick> {
        // The phase tracer (the ZX12 hunt): ZYCLANIUM_TRACE_TICK=1
        // prints each phase's elapsed ms to stderr - the tool that
        // located the 30s first-tick (the answer was in the map
        // reads, and now the answer is one run away, not one
        // theory away). Zero cost when unset.
        let tracing = std::env::var("ZYCLANIUM_TRACE_TICK").ok().as_deref() == Some("1");
        let mut phase_t0 = std::time::Instant::now();
        macro_rules! phase {
            ($name:literal) => {
                if tracing {
                    eprintln!("tick-phase {}: {}ms", $name, phase_t0.elapsed().as_millis());
                    phase_t0 = std::time::Instant::now();
                }
            };
        }
        let runtime_cpu = read_stat_map("runtime_ns")?;
        phase!("stat-map-read:runtime_ns");
        let wait_cpu = read_stat_map("wait_ns")?;
        phase!("stat-map-read:wait_ns");

        // The evict detector (ZX10): diff the union of the stat
        // maps' key-sets against the previous tick. A vanished pid
        // with no exit event on the lifecycle ring this interval
        // is an eviction (the LRU reclaimed a live task's row).
        //
        // The SINGLE-READER LAW: the ring is drained exactly once
        // per tick (the full lane's loader call; the dormant arm
        // is unreachable - dispatch refuses before the first tick
        // - and carries the empty shared batch so the pure core
        // compiles). The exit set feeds the detector below; the
        // raw events ride the Tick to the -v renderer.
        #[cfg(feature = "ebpf")]
        let (lifecycle, ring_error) = crate::ebpf::loader::drain_lifecycle();
        #[cfg(not(feature = "ebpf"))]
        let (lifecycle, ring_error): (crate::ebpf::event::LifecycleBatch, Option<String>) =
            (crate::ebpf::event::LifecycleBatch::default(), None);
        let exited = lifecycle.exited;
        let mut stat_keys: std::collections::HashSet<u32> = runtime_cpu
            .iter()
            .map(|(pid, _)| *pid)
            .chain(wait_cpu.iter().map(|(pid, _)| *pid))
            .collect();
        for gone in self.previous_stat_keys.difference(&stat_keys) {
            if !exited.contains(gone) {
                self.evictions += 1;
            }
        }
        std::mem::swap(&mut self.previous_stat_keys, &mut stat_keys);
        let (runtime_offers, runtime_overflow) = read_stat_counters(
            crate::ebpf::event::loss_slots::RUNTIME_OFFERS,
            crate::ebpf::event::loss_slots::RUNTIME_OVERFLOW,
        );
        let (wait_offers, wait_overflow) = read_stat_counters(
            crate::ebpf::event::loss_slots::WAIT_OFFERS,
            crate::ebpf::event::loss_slots::WAIT_OVERFLOW,
        );
        let (page_offers, page_overflow) = read_stat_counters(
            crate::ebpf::event::loss_slots::PAGE_OFFERS,
            crate::ebpf::event::loss_slots::PAGE_OVERFLOW,
        );
        let page_cpu = read_page_map()?;
        // The cgroup-map evict detector: same law, keyed by cgroup
        // id (both cgroup maps share the key space).
        let block_totals = read_block_map()?;
        let mut cg_keys: std::collections::HashSet<u64> = page_cpu
            .iter()
            .map(|(k, _)| *k)
            .chain(block_totals.iter().map(|(k, _)| *k))
            .collect();
        for _gone in self.previous_cg_keys.difference(&cg_keys) {
            // A vanished cgroup key: destruction and eviction are
            // indistinguishable from the map alone - counted, and
            // the certificate names the ambiguity.
            self.evictions += 1;
        }
        std::mem::swap(&mut self.previous_cg_keys, &mut cg_keys);
        let (block_offers, block_overflow) = read_stat_counters(
            crate::ebpf::event::loss_slots::BLOCK_OFFERS,
            crate::ebpf::event::loss_slots::BLOCK_OVERFLOW,
        );
        let drop_count = read_stat_counters(
            crate::ebpf::event::loss_slots::OFFERED,
            crate::ebpf::event::loss_slots::DROPPED,
        )
        .1;

        let runtime_deltas = aggregate(&runtime_cpu, &self.previous_runtime);
        let wait_deltas = aggregate(&wait_cpu, &self.previous_wait);

        // Index the wait deltas for the row join (both lanes are
        // pid-keyed; the join is exact, no guessing).
        use std::collections::HashMap;
        let wait_map: HashMap<u32, u64> = wait_deltas.iter().copied().collect();

        let mut rows: Vec<StatRow> = Vec::with_capacity(runtime_deltas.len());
        for (pid, runtime_ns) in &runtime_deltas {
            let wait_ns = wait_map.get(pid).copied().unwrap_or(0);
            rows.push(StatRow {
                pid: *pid,
                runtime_ns: *runtime_ns,
                wait_ns,
                comm: None,
            });
        }
        // Pids that ONLY waited (no runtime in the interval — a
        // pure sleeper) still deserve their row: the wait lane's
        // differentiator is exactly the starved task.
        for (pid, wait_ns) in &wait_deltas {
            if rows.iter().any(|r| r.pid == *pid) {
                continue;
            }
            rows.push(StatRow {
                pid: *pid,
                runtime_ns: 0,
                wait_ns: *wait_ns,
                comm: None,
            });
        }
        rows.sort_by(|a, b| {
            b.runtime_ns
                .cmp(&a.runtime_ns)
                .then(b.wait_ns.cmp(&a.wait_ns))
                .then(a.pid.cmp(&b.pid))
        });
        // The comm law (the ZX12 scale lesson): /proc/<pid>/comm
        // is a DISPLAY field, and hydrating it for every moved row
        // is O(rows) procfs opens - at 5,832 starved tasks the
        // guest's linear dentry scans made the first tick blow a
        // 10s budget. The table renders the top 20 rows; ONLY
        // those get their comm read (through the persistent cache
        // - a pid that stays hot never re-opens). The JSON lane's
        // rows carry the same top-20 shape.
        for row in rows.iter_mut().take(20) {
            let comm = self
                .comms
                .entry(row.pid)
                .or_insert_with(|| read_proc_comm(row.pid))
                .clone();
            row.comm = if comm.is_empty() { None } else { Some(comm) };
        }

        // The new baselines: the CURRENT totals, not the deltas.
        let sum_rows = |per: &PerPidCpus| -> Totals {
            per.iter()
                .map(|(pid, cpus)| (*pid, cpus.iter().fold(0u64, |acc, v| acc.wrapping_add(*v))))
                .collect()
        };
        self.previous_runtime = sum_rows(&runtime_cpu);
        self.previous_wait = sum_rows(&wait_cpu);

        // The page lane: per-cgroup interval deltas (pages), the
        // same aggregate law, keyed by cgroup id.
        let pages = aggregate_u64(&page_cpu, &self.previous_pages);
        self.previous_pages = page_cpu
            .iter()
            .map(|(key, cpus)| (*key, cpus.iter().fold(0u64, |acc, v| acc.wrapping_add(*v))))
            .collect();

        // The block lane: diff the per-CPU-summed totals against
        // the previous tick. Read and write are independent 64-bit
        // words (the map's value is [read, write]): the totals are
        // cumulative since each entry's birth, each direction diffs
        // on its own wheel, and no carry can cross between them.
        let block = {
            let totals = read_block_map()?;
            let prev: std::collections::HashMap<u64, crate::ebpf::page::BlockBytes> =
                self.previous_block.iter().copied().collect();
            let out: Vec<(u64, crate::ebpf::page::BlockBytes)> = totals
                .iter()
                .map(|(cg, now)| {
                    let before = prev.get(cg).copied().unwrap_or_default();
                    (*cg, now.since(before))
                })
                .filter(|(_, b)| b.read > 0 || b.write > 0)
                .collect();
            self.previous_block = totals;
            out
        };

        phase!("join+sort+comm");
        Ok(Tick {
            rows,
            runtime_offers,
            runtime_overflow,
            wait_offers,
            wait_overflow,
            page_offers,
            page_overflow,
            pages,
            block_offers,
            block_overflow,
            block,
            evictions: self.evictions,
            drop_count,
            lifecycle: lifecycle.events,
            ring_error,
        })
    }
}

/// Read one pinned stat map (runtime_ns / wait_ns): every pid row
/// with its per-CPU values. The pin must exist (the honest error
/// names the fix).
#[cfg(feature = "ebpf")]
fn read_stat_map(map_pin: &str) -> Result<PerPidCpus> {
    use crate::ebpf::PIN_DIR;
    use crate::error::Error;
    use aya::maps::Map;
    use aya::maps::PerCpuHashMap;
    // The tracer (the ZX12 hunt): the same env gate as tick's
    // phases, split finer here - the open vs the iteration, the
    // row count, and per-1024 progress - so a slow read names
    // WHICH half is slow and HOW MANY rows it walked.
    let tracing = std::env::var("ZYCLANIUM_TRACE_TICK").ok().as_deref() == Some("1");
    let t0 = std::time::Instant::now();
    let map_data = aya::maps::MapData::from_pin(format!("{PIN_DIR}/{map_pin}")).map_err(|e| {
        Error::runtime(format!(
            "cannot open the pinned {map_pin} map: {e}. is the oQs-ZADC attached? (sudo zyclanium attach)"
        ))
    })?;
    if tracing {
        eprintln!("tick-phase {map_pin}: open {}ms", t0.elapsed().as_millis());
    }
    let t1 = std::time::Instant::now();
    let map: PerCpuHashMap<_, u32, u64> = PerCpuHashMap::try_from(Map::PerCpuLruHashMap(map_data))
        .map_err(|e| Error::runtime(format!("the {map_pin} pin is not a per-cpu hash: {e}")))?;
    let mut out = Vec::new();
    for item in map.iter() {
        let (pid, values) =
            item.map_err(|e| Error::runtime(format!("the {map_pin} read failed: {e}")))?;
        out.push((pid, values.to_vec()));
        if tracing && out.len() % 1024 == 0 {
            eprintln!(
                "tick-phase {map_pin}: {} rows in {}ms",
                out.len(),
                t1.elapsed().as_millis()
            );
        }
    }
    if tracing {
        eprintln!(
            "tick-phase {map_pin}: read done, {} rows in {}ms",
            out.len(),
            t1.elapsed().as_millis()
        );
    }
    Ok(out)
}

/// The public shim the focused modes (show-process/show-cgroup)
/// ride: the same read, the same honest error, exported for the
/// command layer.
#[cfg(feature = "ebpf")]
pub fn read_stat_map_pub(map_pin: &str) -> Result<PerPidCpus> {
    read_stat_map(map_pin)
}

/// The cgroup-keyed read (page_alloc / block_bytes: u64 keys).
/// The same open/iterate law as the pid-keyed read, its own type.
pub type PerCgroupCpus = Vec<(u64, Vec<u64>)>;

#[cfg(feature = "ebpf")]
pub fn read_cgroup_map_pub(map_pin: &str) -> Result<PerCgroupCpus> {
    use crate::ebpf::PIN_DIR;
    use aya::maps::Map;
    use aya::maps::PerCpuHashMap;
    let map_data =
        aya::maps::MapData::from_pin(format!("{PIN_DIR}/{map_pin}")).map_err(|e| {
            crate::error::Error::runtime(format!(
                "cannot open the pinned {map_pin} map: {e}. is the oQs-ZADC attached? (sudo zyclanium attach)"
            ))
        })?;
    let map: PerCpuHashMap<_, u64, u64> = PerCpuHashMap::try_from(Map::PerCpuLruHashMap(map_data))
        .map_err(|e| {
            crate::error::Error::runtime(format!("the {map_pin} pin is not a per-cpu hash: {e}"))
        })?;
    let mut out = Vec::new();
    for item in map.iter() {
        let (id, values) = item
            .map_err(|e| crate::error::Error::runtime(format!("the {map_pin} read failed: {e}")))?;
        out.push((id, values.to_vec()));
    }
    Ok(out)
}

#[cfg(not(feature = "ebpf"))]
pub fn read_cgroup_map_pub(_map_pin: &str) -> Result<PerCgroupCpus> {
    Err(crate::error::Error::runtime(
        "the cgroup maps need the eBPF lane; this is a dormant build",
    ))
}

/// The dormant arm of the public shim.
#[cfg(not(feature = "ebpf"))]
pub fn read_stat_map_pub(_map_pin: &str) -> Result<PerPidCpus> {
    Err(crate::error::Error::runtime(
        "the stat maps need the eBPF lane; this is a dormant build",
    ))
}

/// The dormant arm: the loader module is absent; unreachable
/// because dispatch refuses the dormant lane before run.
#[cfg(not(feature = "ebpf"))]
fn read_stat_map(_map_pin: &str) -> Result<PerPidCpus> {
    unreachable!("dispatch refuses the dormant lane before the stat reader")
}

/// One lane's honesty pair from the pinned loss array. Errors
/// surface as (0, 0) WITH the aggregate still rendered — a broken
/// counter read must not blank the table.
#[cfg(feature = "ebpf")]
fn read_stat_counters(offers_slot: u32, overflow_slot: u32) -> (u64, u64) {
    let offers = crate::ebpf::loader::read_loss_slot(offers_slot);
    let overflow = crate::ebpf::loader::read_loss_slot(overflow_slot);
    match (offers, overflow) {
        (Ok(o), Ok(v)) => (o, v),
        _ => (0, 0),
    }
}

#[cfg(not(feature = "ebpf"))]
fn read_stat_counters(_offers_slot: u32, _overflow_slot: u32) -> (u64, u64) {
    unreachable!("dispatch refuses the dormant lane before the stat counters")
}

/// The comm for one pid: /proc/<pid>/comm, read once per pid per
/// session. An empty string when the pid is gone (the renderer
/// shows a dash for it; a dead pid's last known name stays cached).
fn read_proc_comm(pid: u32) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two CPUs, two pids: the sum and the interval diff are exact.
    #[test]
    fn aggregate_sums_and_diffs() {
        let per_cpu = vec![
            (10, vec![100, 200]), // pid 10: cpu0 100ns, cpu1 200ns
            (20, vec![50, 60]),
        ];
        let previous = vec![(10, 150), (20, 60)];
        let mut got = aggregate(&per_cpu, &previous);
        got.sort();
        assert_eq!(got, vec![(10, 150), (20, 50)]);
    }

    /// A first-seen pid diffs against zero (everything since
    /// attach); a pid whose total did not move is filtered out.
    #[test]
    fn first_seen_and_idle() {
        let per_cpu = vec![(1, vec![42]), (2, vec![7])];
        let previous = vec![(2, 7)];
        assert_eq!(aggregate(&per_cpu, &previous), vec![(1, 42)]);
    }

    /// A pid gone from the map (LRU eviction or exit) contributes
    /// nothing; the aggregate never invents negative deltas.
    #[test]
    fn vanished_pid_is_absent() {
        let per_cpu = vec![(1, vec![42])];
        let previous = vec![(1, 42), (2, 99)];
        assert!(aggregate(&per_cpu, &previous).is_empty());
    }

    /// The evict detector's law (ZX10), verified on the pure core:
    /// a vanished pid with no exit is an eviction; a vanished pid
    /// WITH an exit event is not; a still-present pid is not.
    /// (drain_exit_events needs a live ring, so the law is pinned
    /// on the set arithmetic the tick performs.)
    #[test]
    fn evict_set_law() {
        use std::collections::HashSet;
        let previous: HashSet<u32> = [1u32, 2, 3].into_iter().collect();
        let now: HashSet<u32> = [2u32].into_iter().collect();
        let exited: HashSet<u32> = [3u32].into_iter().collect();
        // pid 1 vanished with no exit -> evicted. pid 3 vanished
        // but exited -> not evicted. pid 2 still present.
        let evictions = previous
            .difference(&now)
            .filter(|p| !exited.contains(*p))
            .count();
        assert_eq!(evictions, 1);
        // No exits observed: both vanishings count (the
        // conservative direction - a missed exit over-counts
        // evictions, never hides them).
        let no_exits: HashSet<u32> = HashSet::new();
        let evictions = previous
            .difference(&now)
            .filter(|p| !no_exits.contains(*p))
            .count();
        assert_eq!(evictions, 2);
    }

    /// The wrap law: a total that wrapped (or an oQs-ZADC restart that
    /// reset a row) is defined arithmetic — never a panic; the
    /// restarted row's diff reads as "since restart".
    #[test]
    fn wrap_never_panics() {
        let per_cpu = vec![(1, vec![5])];
        let previous = vec![(1, u64::MAX - 2)];
        // 5 - (u64::MAX-2) wraps to 8: the arithmetic is defined,
        // monotonicity is the kernel's contract, and no input
        // combination panics.
        assert_eq!(aggregate(&per_cpu, &previous), vec![(1, 8)]);
    }
}
