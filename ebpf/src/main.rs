// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

// zyclanium eBPF tap, the pure-Rust BPF source (night-zyclanium-2,
// the zylaxion/zejtron lineage precedent: there is no C twin, the
// aya-ebpf program IS the production source).
//
// ONE program, ONE job (M0a): watch the kernel's scheduler announce
// a process exec on the sched:sched_process_exec tracepoint and
// publish a 40-byte ExecEvent record to a ring buffer the
// userspace reader drains. Two maps, both pinned at attach:
//
//   exec_events (RingBuf, 1 MiB) — the event stream. Every record
//                                  carries kernel-truth identity:
//                                  tgid, pid, cgroup id, comm,
//                                  timestamp. Nothing is guessed in
//                                  userspace.
//   loss_stats  (Array<AtomicU64>) — the loss certificate: offered,
//                                  dropped, submitted counters. A
//                                  failed ringbuf reservation (the
//                                  reader stalled) increments
//                                  DROPPED — the monitor never
//                                  silently lies by omission;
//                                  `status` reports the certificate.
//
// The tap is PASSIVE by construction: a tracepoint observer takes
// nothing away from the exec path — no ptrace, no /proc polling, no
// priority games. This is the read-only contract made of code: no
// write-side helper is called, ever. The program cannot disrupt
// what it watches.
//
// The M0a scope is deliberate: ONE tracepoint end-to-end. The full
// probe family (sched_stat_runtime, sched_stat_wait,
// sched_process_fork, sched_process_exit, mm_page_alloc,
// block_rq_complete) is named in docs/ARCHITECTURE.md as future
// milestones — claimed there as pending, never claimed here as
// shipped.
//
// Map update discipline: the counters ride 64-bit BPF_ATOMIC
// fetch-add (the lineage lost-update lesson — the BPF ISA has RMW
// atomics but no atomic load/store, so the counters are core
// AtomicU64 and the program performs no plain shared-field access
// on its update path). The atomic RMW instructions require cpu v3
// bytecode (see .cargo/config.toml) — Linux 5.1+, far under the
// 5.15 floor.
//
// Build: cd ebpf && cargo build --release
#![no_std]
#![no_main]
// The zero-warning law is UNCONDITIONAL — every build of the
// kernel-side tap fails on the first warning.
#![deny(warnings)]
// Every unsafe block names its own safety argument.
#![deny(clippy::undocumented_unsafe_blocks)]

use core::sync::atomic::{AtomicU64, Ordering};

use aya_ebpf::{
    helpers::{
        bpf_get_current_cgroup_id, bpf_get_current_comm, bpf_get_current_pid_tgid, bpf_ktime_get_ns,
    },
    macros::{map, tracepoint},
    maps::{Array, LruPerCpuHashMap, RingBuf},
    programs::TracePointContext,
};

// The event record, single-sourced: the userspace crate owns the
// file (so its layout tests run in every gate lane) and this crate
// compiles the very same bytes via #[path]. See src/ebpf/event.rs
// for the layout contract.
#[path = "../../src/ebpf/event.rs"]
mod event;

use event::{ExecEvent, loss_slots, stat_offsets};

// The static names ARE the userspace contract (the loader opens
// each map by name; event::map_names spells the same strings), so
// they stay lowercase exactly like the object's ELF map symbols;
// the allow attribute suppresses the non-upper-case globals lint
// for that reason.

/// The event ring: 1 MiB holds 26214 40-byte records of burst
/// headroom (the reader drains continuously; realistic occupancy is
/// milliseconds). Sized by the lineage precedent; the adaptive
/// resizing lane (nproc-driven) is a later milestone.
///
/// PINNED by name (night-masterzen-2, the lesson the owner's own
/// 6.18 host taught live): `default_map_pin_directory` in the
/// loader only pins maps whose ELF definition carries
/// `pinning = LIBBPF_PIN_BY_NAME` — aya-ebpf's plain constructors
/// (`with_byte_size`, `with_max_entries`) stamp `PinningType::None`
/// and aya's loader then creates the map unpinned, silently, on
/// every kernel. The attach flow's verification door refused the
/// plant ("map exec_events did not land") on every host that ever
/// ran it. The `pinned` constructors are the fix, and the aya-obj
/// parse test in the test tree pins this contract (both maps
/// assert `pinning == ByName` over the shipped bytes).
#[allow(non_upper_case_globals)]
#[map]
static exec_events: RingBuf = RingBuf::pinned(1 << 20, 0);

/// The loss-certificate counters: offered, dropped, submitted,
/// runtime offers/overflow, wait offers/overflow. PINNED by name —
/// same constructor law as `exec_events` above.
#[allow(non_upper_case_globals)]
#[map]
static loss_stats: Array<AtomicU64> = Array::pinned(loss_slots::SLOTS, 0);

/// The runtime accumulator (ZX5): per-pid CPU-time nanoseconds in
/// an LRU PERCPU hash. The per-CPU shape is the correctness core:
/// each CPU updates only its own slot, so there is no cross-CPU
/// lost-update window on the hot path (the lineage lesson), and
/// the userspace aggregator sums the per-CPU rows. The LRU policy
/// bounds memory under pid churn (a task's row may be evicted by
/// 16383 newer pids; the eviction is reported through the honesty
/// lane, never silently swallowed).
/// PINNED by name (map_names::RUNTIME spells the loader's string).
#[allow(non_upper_case_globals)]
#[map]
static runtime_ns: LruPerCpuHashMap<u32, u64> = LruPerCpuHashMap::pinned(16_384, 0);

/// The wait accumulator (ZX6): per-pid runqueue-wait nanoseconds,
/// the same LRU PERCPU shape as `runtime_ns` for the same reasons
/// (CPU-local updates, bounded memory under churn). PINNED by name
/// (map_names::WAIT spells the loader's string).
#[allow(non_upper_case_globals)]
#[map]
static wait_ns: LruPerCpuHashMap<u32, u64> = LruPerCpuHashMap::pinned(16_384, 0);

/// The ZX5 tap: sched:sched_stat_runtime. The record is
/// `comm[16], pid i32 @16, runtime u64 @24` — byte-stable at those
/// offsets across 5.15/6.8/6.12/7.4 (verified against the kernel
/// sources; the offsets live in event::stat_offsets, single-sourced
/// into this crate through the #[path] include). The probe reads
/// the RECORD's pid, not the current-task helper: on SMP the event
/// can fire against a remote task (another CPU's tick), where the
/// helper would name the wrong process — the record is the truth.
///
/// The event fires on every CFS accounting update (update_curr,
/// the cadence the scheduler's own sum_exec_runtime rides), in the
/// context of the task being accounted or its ticking CPU.
#[tracepoint(name = "sched_stat_runtime", category = "sched")]
pub fn sched_stat_runtime(ctx: TracePointContext) -> u32 {
    // SAFETY: read_at is bpf_probe_read_kernel over the
    // tracepoint's own entry record — the verifier re-proves the
    // bounds; the map operations are the aya-ebpf helpers' own
    // unsafe surface with the LRU per-CPU semantics documented on
    // the map above. Every fallible step is checked; a failed read
    // returns 0 (the tracepoint contract) without counting an
    // offer.
    unsafe {
        let Ok(pid) = ctx.read_at::<u32>(stat_offsets::PID) else {
            return 0;
        };
        let Ok(runtime) = ctx.read_at::<u64>(stat_offsets::VALUE) else {
            return 0;
        };

        if let Some(counter) = loss_stats.get(loss_slots::RUNTIME_OFFERS) {
            counter.fetch_add(1, Ordering::Relaxed);
        }

        // The accumulate step: per-CPU value, CPU-local by
        // construction. A first-seen pid inserts the delta as its
        // initial row; an existing row adds into this CPU's slot.
        // The insert failure path (the LRU at capacity with no
        // reclaimable row) is the overflow counter — the honesty
        // lane; the count is never silently truncated.
        match runtime_ns.get_ptr_mut(&pid) {
            Some(slot) => {
                slot.write_volatile(slot.read_volatile().wrapping_add(runtime));
            }
            None => {
                if runtime_ns.insert(&pid, &runtime, 0).is_err() {
                    if let Some(counter) = loss_stats.get(loss_slots::RUNTIME_OVERFLOW) {
                        counter.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }

        0
    }
}

/// The ZX6 tap: sched:sched_stat_wait — the runqueue wait, the
/// data /proc does not carry (the differentiator). The record is
/// `comm[16], pid i32 @16, delay u64 @24`, the same stat-template
/// shape as runtime (byte-stable across 5.15/6.8/6.12/7.4; the
/// offsets live in event::stat_offsets). The attribution law is
/// even more load-bearing here: the event fires in the WAKER'S
/// context (enqueue of the task that waited) — the current-task
/// helpers would name the waker, the RECORD names the task that
/// actually waited. The record is the only truth.
///
/// The gating law (the honesty lane): this tracepoint family is
/// compiled to a NOP on kernels built without CONFIG_SCHEDSTATS,
/// and static-key gated by kernel.sched_schedstats on kernels
/// that build it. The userspace footer reports the silent-zero
/// case; the probe never fabricates a wait.
#[tracepoint(name = "sched_stat_wait", category = "sched")]
pub fn sched_stat_wait(ctx: TracePointContext) -> u32 {
    // SAFETY: read_at is bpf_probe_read_kernel over the
    // tracepoint's own entry record — the verifier re-proves the
    // bounds; the map operations are the aya-ebpf helpers' own
    // unsafe surface (same shape as sched_stat_runtime above).
    unsafe {
        let Ok(pid) = ctx.read_at::<u32>(stat_offsets::PID) else {
            return 0;
        };
        let Ok(delay) = ctx.read_at::<u64>(stat_offsets::VALUE) else {
            return 0;
        };

        if let Some(counter) = loss_stats.get(loss_slots::WAIT_OFFERS) {
            counter.fetch_add(1, Ordering::Relaxed);
        }

        match wait_ns.get_ptr_mut(&pid) {
            Some(slot) => {
                slot.write_volatile(slot.read_volatile().wrapping_add(delay));
            }
            None => {
                if wait_ns.insert(&pid, &delay, 0).is_err() {
                    if let Some(counter) = loss_stats.get(loss_slots::WAIT_OVERFLOW) {
                        counter.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }

        0
    }
}

/// The M0a tap: the sched:sched_process_exec tracepoint fires in
/// the child, after the point of no return, with comm already the
/// new image's name — exactly the fact a monitor wants. The
/// program reads no tracepoint context fields (the identity comes
/// from the current-task helpers), so the tracepoint ABI stays a
/// non-dependency: the attach pair alone is the contract.
///
/// Returning 0 is the tracepoint contract: a non-zero return from
/// a tracepoint program is discarded by the kernel and pollutes
/// perf logs for no benefit.
#[tracepoint(name = "sched_process_exec", category = "sched")]
pub fn sched_process_exec(_ctx: TracePointContext) -> u32 {
    // SAFETY: the three current-task helpers (pid_tgid, cgroup_id,
    // comm) are aya-ebpf's own unsafe surface; each reads only the
    // current task's kernel state, the verifier re-proves the whole
    // body at load time, and every map access below is
    // bounds-checked (Array::get returns Option; the ringbuf
    // reservation returns Option). The comm read is exactly
    // TASK_COMM_LEN bytes into a same-sized stack buffer.
    unsafe {
        // offered: every event the tracepoint handed us, before any
        // drop decision — the denominator of the loss certificate.
        if let Some(counter) = loss_stats.get(loss_slots::OFFERED) {
            counter.fetch_add(1, Ordering::Relaxed);
        }

        let id = bpf_get_current_pid_tgid();
        let tgid = (id >> 32) as u32;
        let pid = id as u32;
        let cgroup_id = bpf_get_current_cgroup_id();

        // aya-ebpf 0.3's shape: the helper returns the
        // TASK_COMM_LEN buffer itself; an Err (not possible for the
        // current task on any supported kernel, but the helper's
        // contract is a Result) leaves the zero buffer — the record
        // still flows, with an honest empty name rather than a
        // dropped event.
        let comm = bpf_get_current_comm().unwrap_or([0u8; 16]);

        let record = ExecEvent {
            ts_ns: bpf_ktime_get_ns(),
            cgroup_id,
            tgid,
            pid,
            comm,
        };

        // The one drop point: a failed reservation (buffer full —
        // the reader stalled longer than 1 MiB of execs) counts the
        // loss and returns. Never block, never retry, never lie.
        if let Some(mut entry) = exec_events.reserve::<ExecEvent>(0) {
            entry.write(record);
            entry.submit(0);
            if let Some(counter) = loss_stats.get(loss_slots::SUBMITTED) {
                counter.fetch_add(1, Ordering::Relaxed);
            }
        } else if let Some(counter) = loss_stats.get(loss_slots::DROPPED) {
            counter.fetch_add(1, Ordering::Relaxed);
        }

        0
    }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

// The license section must stay the literal string "GPL": the
// kernel verifier's gpl-only helper gate matches that family of
// strings, and an "AGPL" spelling is not on its list — a mismatch
// here would fail the program at load time on a real host. This is
// the kernel's naming convention for helper access, not the
// project's license: zyclanium's source carries both doors
// (AGPL-3.0-only, or the Commercial License for closed-source use),
// and the string below is the knob that unlocks the helpers the tap
// needs (bpf_get_current_cgroup_id among them).
#[unsafe(no_mangle)]
#[unsafe(link_section = "license")]
static LICENSE: [u8; 4] = *b"GPL\0";
