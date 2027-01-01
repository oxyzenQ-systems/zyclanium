// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

// zyclanium eBPF oQs-ZADC, the pure-Rust BPF source (night-zyclanium-2,
// the zylaxion/zejtron lineage precedent: there is no C twin, the
// aya-ebpf program IS the production source).
//
// SEVEN programs, ONE ring, SIX maps (M0a + ZX5..ZX9):
//
//   sched_process_exec    -> TaskEvent{kind=EXEC} on exec_events
//   sched_process_fork    -> TaskEvent{kind=FORK} (parent->child)
//   sched_process_exit    -> TaskEvent{kind=EXIT} (the dying task)
//   sched_stat_runtime    -> runtime_ns (LRU percpu, pid -> ns)
//   sched_stat_wait       -> wait_ns    (LRU percpu, pid -> ns)
//   mm_page_alloc         -> page_alloc (LRU percpu, cgroup -> pages)
//   block_bio_queue       -> block_bytes (LRU percpu, cgroup -> bytes)
//
//   exec_events (RingBuf, 1 MiB) - the lifecycle stream, 48-byte
//                                  tagged records (event::TaskEvent)
//   runtime_ns  (LruPerCpuHash)   - per-pid CPU-time nanoseconds
//   wait_ns     (LruPerCpuHash)   - per-pid runqueue-wait ns
//   page_alloc  (LruPerCpuHash)   - per-cgroup page allocation counts
//   block_bytes (LruPerCpuHash)   - per-cgroup queued I/O bytes
//   loss_stats  (Array<AtomicU64>)- the loss certificate: offered,
//                                  dropped, submitted, runtime
//                                  offers/overflow, wait
//                                  offers/overflow
//
// The oQs-ZADC is PASSIVE by construction: tracepoint observers take
// nothing away from the paths they watch — no ptrace, no /proc
// polling, no priority games. No write-side helper is ever called.
//
// Map update discipline: the counters ride 64-bit BPF_ATOMIC
// fetch-add (cpu v3 bytecode, Linux 5.1+, far under the 5.15
// floor). The stat maps are per-CPU, so the hot path has no
// cross-CPU lost-update window.
//
// Build: cd ebpf && cargo build --release
#![no_std]
#![no_main]
// The zero-warning law is UNCONDITIONAL — every build of the
// kernel-side oQs-ZADC fails on the first warning.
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

use event::{TaskEvent, block_offsets, fork_offsets, loss_slots, page_offsets, stat_offsets, task_kinds};

// The static names ARE the userspace contract (the loader opens
// each map by name; event::map_names spells the same strings), so
// they stay lowercase exactly like the object's ELF map symbols.

/// The lifecycle ring: 1 MiB holds 21845 48-byte records of burst
/// headroom (the reader drains continuously). PINNED by name
/// (night-masterzen-2, the lesson the owner's own 6.18 host taught
/// live: only PinningType::ByName maps land under the loader's
/// default_map_pin_directory; the aya-obj parse test in the test
/// tree pins this contract over the shipped bytes).
#[allow(non_upper_case_globals)]
#[map]
static exec_events: RingBuf = RingBuf::pinned(1 << 20, 0);

/// The loss-certificate counters: offered, dropped, submitted,
/// runtime offers/overflow, wait offers/overflow. PINNED by name.
#[allow(non_upper_case_globals)]
#[map]
static loss_stats: Array<AtomicU64> = Array::pinned(loss_slots::SLOTS, 0);

/// The runtime accumulator (ZX5): per-pid CPU-time nanoseconds in
/// an LRU PERCPU hash — CPU-local updates, no cross-CPU
/// lost-update window; the LRU bounds memory under pid churn (the
/// eviction reports through the honesty lane, never silently).
#[allow(non_upper_case_globals)]
#[map]
static runtime_ns: LruPerCpuHashMap<u32, u64> = LruPerCpuHashMap::pinned(16_384, 0);

/// The page-allocation accumulator (ZX8): per-cgroup allocated
/// PAGES (2^order summed as pages, not events) in an LRU PERCPU
/// hash. mm_page_alloc fires in the allocating task's own context,
/// so bpf_get_current_cgroup_id() is the exact attribution - a
/// RATE (pages/s), not the /proc RSS snapshot. The LRU bounds the
/// cgroup count (4096 distinct cgroups).
#[allow(non_upper_case_globals)]
#[map]
static page_alloc: LruPerCpuHashMap<u64, u64> = LruPerCpuHashMap::pinned(4096, 0);

/// The block-I/O accumulator (ZX9): per-cgroup QUEUED bytes in an
/// LRU PERCPU hash, read and write riding their own 64-bit word in
/// one two-word value (read at [0], write at [1]). Each word wraps
/// on its own 64-bit wheel: no carry can ever cross from one
/// direction into the other, and the totals carry no lifetime bound
/// (night-oQs-1: the earlier shape packed both directions into the
/// halves of one u64 and wrap-added the pair, so a cgroup's
/// four-billionth read byte carried a phantom 4 GiB into its write
/// column - the counters are cumulative since the entry's birth,
/// so any sustained reader reached the bound).
/// block_bio_queue fires in the submitting task's own context, so
/// bpf_get_current_cgroup_id() is the exact attribution. The lane
/// measures QUEUED I/O (documented; rq_complete's IRQ context would
/// fabricate the attribution - see event::block_offsets' doc).
#[allow(non_upper_case_globals)]
#[map]
static block_bytes: LruPerCpuHashMap<u64, [u64; 2]> = LruPerCpuHashMap::pinned(4096, 0);

/// The ZX9 oQs-ZADC: block:block_bio_queue. The record is
/// `dev u32@0, sector u64@8, nr_sector u32@16, rwbs[8]@20,
/// comm[16]@28` — byte-identical across 5.15/6.8/6.12/7.4
/// (verified against the kernel sources). Only nr_sector@16 and
/// rwbs[0]@20 are read. rwbs[0] is 'R' for reads, 'W' for writes
/// (blk_fill_rwbs' contract); anything else counts as write (the
/// conservative default for the unknown-op case, never dropped).
#[tracepoint(name = "block_bio_queue", category = "block")]
pub fn block_bio_queue(ctx: TracePointContext) -> u32 {
    // SAFETY: two bounded record reads; the cgroup helper reads
    // the current task (the submitter); the map update is the
    // per-CPU LRU shape. The read/write split: the delta lands in
    // its own 64-bit word (read at [0], write at [1]) and each word
    // wrap-adds on its own wheel, so no carry can ever reach the
    // other direction.
    unsafe {
        let Ok(nr_sector) = ctx.read_at::<u32>(block_offsets::NR_SECTOR) else {
            return 0;
        };
        let Ok(rwbs) = ctx.read_at::<u8>(block_offsets::RWBS) else {
            return 0;
        };
        let cgroup_id = bpf_get_current_cgroup_id();
        if let Some(counter) = loss_stats.get(loss_slots::BLOCK_OFFERS) {
            counter.fetch_add(1, Ordering::Relaxed);
        }
        let bytes = (nr_sector as u64) * 512;
        // 'R' (and 'A' read-async in older kernels) is a read; the
        // rest count as write - the conservative default.
        let delta: [u64; 2] = if rwbs == b'R' || rwbs == b'A' {
            [bytes, 0]
        } else {
            [0, bytes]
        };
        match block_bytes.get_ptr_mut(&cgroup_id) {
            Some(slot) => {
                let now = slot.read_volatile();
                slot.write_volatile([
                    now[0].wrapping_add(delta[0]),
                    now[1].wrapping_add(delta[1]),
                ]);
            }
            None => {
                if block_bytes.insert(&cgroup_id, &delta, 0).is_err() {
                    if let Some(counter) = loss_stats.get(loss_slots::BLOCK_OVERFLOW) {
                        counter.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }
        0
    }
}

/// The ZX8 oQs-ZADC: kmem:mm_page_alloc. The record is `pfn u64@0,
/// order u32@8` - only `order` is read (stable across 5.15..7.4;
/// the gfp field that follows widened in 7.4 and is never
/// touched). The event counts 2^order PAGES per hit, the unit the
/// "page_alloc/s" rate renders.
#[tracepoint(name = "mm_page_alloc", category = "kmem")]
pub fn mm_page_alloc(ctx: TracePointContext) -> u32 {
    // SAFETY: one bounded record read; the cgroup helper reads the
    // current task (the allocator itself); the map update is the
    // per-CPU LRU shape documented on the map above.
    unsafe {
        let Ok(order) = ctx.read_at::<u32>(page_offsets::ORDER) else {
            return 0;
        };
        let cgroup_id = bpf_get_current_cgroup_id();
        if let Some(counter) = loss_stats.get(loss_slots::PAGE_OFFERS) {
            counter.fetch_add(1, Ordering::Relaxed);
        }
        // 2^order pages; order is 0..=10 in practice, the shift is
        // bounded by u32 so the value cannot exceed u64.
        let pages: u64 = 1u64 << (order & 31);
        match page_alloc.get_ptr_mut(&cgroup_id) {
            Some(slot) => {
                slot.write_volatile(slot.read_volatile().wrapping_add(pages));
            }
            None => {
                if page_alloc.insert(&cgroup_id, &pages, 0).is_err() {
                    if let Some(counter) = loss_stats.get(loss_slots::PAGE_OVERFLOW) {
                        counter.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }
        0
    }
}

/// The wait accumulator (ZX6): per-pid runqueue-wait nanoseconds,
/// the same shape and discipline as `runtime_ns`.
#[allow(non_upper_case_globals)]
#[map]
static wait_ns: LruPerCpuHashMap<u32, u64> = LruPerCpuHashMap::pinned(16_384, 0);

/// The shared submit path: count the offer, reserve, write,
/// submit; a failed reservation counts the drop. Never block,
/// never retry, never lie.
fn submit_event(record: TaskEvent) {
    if let Some(counter) = loss_stats.get(loss_slots::OFFERED) {
        counter.fetch_add(1, Ordering::Relaxed);
    }
    if let Some(mut entry) = exec_events.reserve::<TaskEvent>(0) {
        entry.write(record);
        entry.submit(0);
        if let Some(counter) = loss_stats.get(loss_slots::SUBMITTED) {
            counter.fetch_add(1, Ordering::Relaxed);
        }
    } else if let Some(counter) = loss_stats.get(loss_slots::DROPPED) {
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

/// The current-task identity (the exec and exit lanes: both events
/// fire in the observed task's own context, so the helpers are
/// exact). Returns (cgroup_id, tgid, pid, comm).
fn current_identity() -> (u64, u32, u32, [u8; 16]) {
    // SAFETY: the three helpers read only the current task's own
    // kernel state; the comm read is exactly TASK_COMM_LEN bytes.
    unsafe {
        let id = bpf_get_current_pid_tgid();
        let tgid = (id >> 32) as u32;
        let pid = id as u32;
        let cgroup_id = bpf_get_current_cgroup_id();
        let comm = bpf_get_current_comm().unwrap_or([0u8; 16]);
        (cgroup_id, tgid, pid, comm)
    }
}

/// The M0a oQs-ZADC: sched:sched_process_exec fires in the child, after
/// the point of no return, with comm already the new image's name.
/// The program reads no tracepoint context fields, so the exec ABI
/// stays a non-dependency: the attach pair alone is the contract.
#[tracepoint(name = "sched_process_exec", category = "sched")]
pub fn sched_process_exec(_ctx: TracePointContext) -> u32 {
    // SAFETY: current-task helpers only (see current_identity).
    unsafe {
        let (cgroup_id, tgid, pid, comm) = current_identity();
        submit_event(TaskEvent {
            kind: task_kinds::EXEC,
            ts_ns: bpf_ktime_get_ns(),
            cgroup_id,
            tgid,
            pid,
            comm,
        });
    }
    0
}

/// The ZX7 fork oQs-ZADC: sched_process_fork fires in the PARENT'S
/// context (kernel/fork.c, before wake_up_new_task), with the
/// record carrying parent_comm[16]@0, parent_pid i32@16,
/// child_comm[16]@20, child_pid i32@36 — byte-stable across
/// 5.15/6.8/6.12/7.4 (verified against the kernel sources). The
/// record is the truth for the edge; the cgroup is the PARENT'S
/// (the firing context), which the child inherits at fork —
/// documented, never guessed.
#[tracepoint(name = "sched_process_fork", category = "sched")]
pub fn sched_process_fork(ctx: TracePointContext) -> u32 {
    // SAFETY: read_at is bpf_probe_read_kernel over the
    // tracepoint's own entry record; the verifier re-proves the
    // bounds. comm is read as one 16-byte chunk at the record's
    // exact offset. bpf_get_current_cgroup_id is the parent's own
    // context (the event fires in the parent).
    unsafe {
        let Ok(parent_pid) = ctx.read_at::<u32>(fork_offsets::PARENT_PID) else {
            return 0;
        };
        let Ok(child_pid) = ctx.read_at::<u32>(fork_offsets::CHILD_PID) else {
            return 0;
        };
        let Ok(child_comm) = ctx.read_at::<[u8; 16]>(fork_offsets::CHILD_COMM) else {
            return 0;
        };
        let cgroup_id = bpf_get_current_cgroup_id();
        submit_event(TaskEvent {
            kind: task_kinds::FORK,
            ts_ns: bpf_ktime_get_ns(),
            cgroup_id,
            tgid: parent_pid,
            pid: child_pid,
            comm: child_comm,
        });
    }
    0
}

/// The ZX7 exit oQs-ZADC: sched_process_exit fires in the exiting
/// task's own context (do_exit), with the record carrying
/// comm[16]@0, pid i32@16 (prio@20, never read). The current-task
/// helpers are exact here; the record's comm is the dying name.
#[tracepoint(name = "sched_process_exit", category = "sched")]
pub fn sched_process_exit(ctx: TracePointContext) -> u32 {
    // SAFETY: current-task helpers (exact in the exit context) and
    // one bounded record read for the dying comm.
    unsafe {
        let (cgroup_id, tgid, pid, _comm) = current_identity();
        let Ok(comm) = ctx.read_at::<[u8; 16]>(fork_offsets::EXIT_COMM) else {
            return 0;
        };
        submit_event(TaskEvent {
            kind: task_kinds::EXIT,
            ts_ns: bpf_ktime_get_ns(),
            cgroup_id,
            tgid,
            pid,
            comm,
        });
    }
    0
}

/// Read (pid, stat-value) from a sched_stat_* record, handling
/// BOTH record eras the kernel family ships (see
/// event::stat_offsets for the source-verified law):
/// - fixed era (v5.15..v6.12): comm[16]@8, pid@24, value@32;
/// - dynamic era (v6.16+): a u32 __data_loc@8, pid@12, value@16.
/// Discriminated by the u32@8: a well-formed data_loc is small
/// (offset<=64, len<=16); fixed-era comm[0..4] is ASCII bytes - a
/// huge u32. A record whose value fails BOTH reads returns None
/// (the event is dropped, the offers counter NOT moved: an
/// unreadable record must not masquerade as counted work).
unsafe fn read_stat_record(ctx: &TracePointContext) -> Option<(u32, u64)> {
    // SAFETY: the caller (a tracepoint probe) holds the ctx; the
    // reads are bounded u32/u64 loads the verifier can check.
    unsafe {
        let discriminator: u32 = ctx.read_at::<u32>(stat_offsets::DISCRIMINATOR).ok()?;
        if discriminator <= stat_offsets::DATA_LOC_MAX {
            // The dynamic era (v6.16+): __string comm.
            let pid = ctx.read_at::<u32>(stat_offsets::dynamic::PID).ok()?;
            let value = ctx.read_at::<u64>(stat_offsets::dynamic::VALUE).ok()?;
            Some((pid, value))
        } else {
            // The fixed era (v5.15..v6.12): __array comm[16].
            let pid = ctx.read_at::<u32>(stat_offsets::fixed::PID).ok()?;
            let value = ctx.read_at::<u64>(stat_offsets::fixed::VALUE).ok()?;
            Some((pid, value))
        }
    }
}

/// The ZX5 oQs-ZADC: sched:sched_stat_runtime. The record's two eras
/// are parsed by read_stat_record (fixed 5.15-6.12, dynamic
/// 6.16+); the probe reads the RECORD's pid, not the current-task
/// helper: on SMP the event can fire against a remote task
/// (another CPU's tick), where the helper would name the wrong
/// process — the record is the truth.
#[tracepoint(name = "sched_stat_runtime", category = "sched")]
pub fn sched_stat_runtime(ctx: TracePointContext) -> u32 {
    // SAFETY: bounded record reads; the map operations are the
    // aya-ebpf helpers' own unsafe surface (per-CPU, LRU-bounded).
    unsafe {
        let (pid, runtime) = match read_stat_record(&ctx) {
            Some(pair) => pair,
            None => return 0,
        };

        if let Some(counter) = loss_stats.get(loss_slots::RUNTIME_OFFERS) {
            counter.fetch_add(1, Ordering::Relaxed);
        }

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

/// The ZX6 oQs-ZADC: sched:sched_stat_wait — the runqueue wait, the
/// data /proc does not carry. The event fires in the WAKER'S
/// context: the current-task helpers would name the waker, the
/// RECORD names the task that actually waited. The family is
/// compiled to a NOP on kernels without CONFIG_SCHEDSTATS and
/// static-key gated by kernel.sched_schedstats elsewhere; the
/// userspace footer reports the silent-zero case, the probe never
/// fabricates a wait.
#[tracepoint(name = "sched_stat_wait", category = "sched")]
pub fn sched_stat_wait(ctx: TracePointContext) -> u32 {
    // SAFETY: same shape as sched_stat_runtime above.
    unsafe {
        let (pid, delay) = match read_stat_record(&ctx) {
            Some(pair) => pair,
            None => return 0,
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

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

// The license section must stay the literal string "GPL": the
// kernel verifier's gpl-only helper gate matches that family of
// strings. This is the kernel's naming convention for helper
// access, not the project's license: zyclanium's source carries
// both doors (AGPL-3.0-only, or the Commercial License).
#[unsafe(no_mangle)]
#[unsafe(link_section = "license")]
static LICENSE: [u8; 4] = *b"GPL\0";
