// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The shared event record — the layout contract between the kernel
//! oQs-engine (ebpf/src/main.rs) and every userspace consumer.
//!
//! Single-sourced the lineage way: THIS file is the one definition;
//! the ebpf crate compiles the same bytes via
//! `#[path = "../../src/ebpf/event.rs"]`, so both sides share one
//! struct with zero drift. The userspace crate owns the file so its
//! tests run in every gate lane.
//!
//! Layout (repr(C), 40 bytes, 8-aligned):
//!   offset 0   ts_ns      u64  — CLOCK_MONOTONIC ns (bpf_ktime_get_ns)
//!   offset 8   cgroup_id  u64  — bpf_get_current_cgroup_id at event time
//!   offset 16  tgid       u32  — thread-group id (the process)
//!   offset 20  pid        u32  — the task id (thread id)
//!   offset 24  comm       [u8; 16] — TASK_COMM_LEN, NUL-padded
//! (trailing padding to 40 is implicit; both sides derive from the
//! same type so the ABI can never disagree.)

/// The ringbuf record the kernel oQs-engine publishes for every process
/// exec. `comm` arrives NUL-padded and may contain non-UTF-8 bytes;
/// rendering goes through `util`'s sanitizer, never raw `from_utf8`.
/// (The dormant lane never constructs one; the allow keeps the
/// kernel crate's zero-warning build clean — it compiles this file
/// via #[path] and constructs records itself.)
#[allow(dead_code)]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecEvent {
    /// CLOCK_MONOTONIC nanoseconds at the event.
    pub ts_ns: u64,
    /// The cgroup id of the task at the event (kernel-truth
    /// attribution; never resolved from /proc).
    pub cgroup_id: u64,
    /// The process id (thread-group leader id).
    pub tgid: u32,
    /// The task id (thread id; equals tgid for the leader).
    pub pid: u32,
    /// The command name, TASK_COMM_LEN bytes, NUL-padded.
    pub comm: [u8; 16],
}

/// The loss-counter array slots (the index contract with the kernel
/// oQs-engine; keep both sides in lockstep). The allow covers the two
/// compile lanes that never read some slots (the kernel crate
/// compiles this file without reading the userspace-only names;
/// the dormant lane reads none of them).
///
/// THE COMPLETE LOSS CERTIFICATE (ZX10), the three blindness
/// classes and where each is counted:
///   drop     - ringbuf reservations that failed (DROPPED): the
///              kernel's own count, exact.
///   overflow - LRU map inserts that could not land (the four
///              *_OVERFLOW slots): the kernel's own count, exact.
///   evict    - LRU rows reclaimed while still live (a task or
///              cgroup that kept producing events but lost its
///              row to newer keys). eBPF has NO eviction hook -
///              a kernel-side counter would be a lie. The
///              detection is USERSPACE: the aggregator diffs the
///              consecutive key-sets per map; a key that vanished
///              without an exit event (stat maps) is an eviction,
///              reported per reader session in status and
///              --print-json. The count is a lower bound (an
///              evicted-then-reinserted key looks alive again) -
///              stated as such, never implied exact.
#[allow(dead_code)]
pub mod loss_slots {
    /// Total events offered to the ringbuf since attach.
    pub const OFFERED: u32 = 0;
    /// Events dropped because the ringbuf reservation failed
    /// (reader stalled, buffer full). The loss certificate:
    /// `OFFERED - SUBMITTED - DROPPED == 0` must always hold.
    pub const DROPPED: u32 = 1;
    /// Events successfully submitted to the ringbuf.
    pub const SUBMITTED: u32 = 2;
    /// The runtime probe's offers: every sched_stat_runtime event
    /// the kernel handed the oQs-engine, before any map decision. The
    /// denominator of the runtime lane's honesty: a zero here with
    /// a busy host means the kernel does not fire the tracepoint
    /// (CONFIG_SCHEDSTATS off, or kernel.sched_schedstats=0 on
    /// kernels that gate it), never "no process ran".
    pub const RUNTIME_OFFERS: u32 = 3;
    /// The runtime map's failed inserts: the LRU per-CPU hash was
    /// full at capacity and an update could not land. A non-zero
    /// value means the per-pid rows undercount - reported by
    /// status, never hidden.
    pub const RUNTIME_OVERFLOW: u32 = 4;
    /// The wait probe's offers (ZX6): every sched_stat_wait event
    /// the kernel handed the oQs-engine. The sched_stat family is the
    /// differentiator (runqueue wait is data /proc does not carry);
    /// the same silent-zero law as RUNTIME_OFFERS applies, with a
    /// second gate: this family compiles to a NOP when the kernel
    /// was built without CONFIG_SCHEDSTATS, and is static-key
    /// gated by kernel.sched_schedstats on kernels that build it.
    pub const WAIT_OFFERS: u32 = 5;
    /// The wait map's failed inserts (ZX6); same law as
    /// RUNTIME_OVERFLOW.
    pub const WAIT_OVERFLOW: u32 = 6;
    /// The page-alloc probe's offers (ZX8): mm_page_alloc events
    /// the kernel handed the oQs-engine. Fires in the allocating task's
    /// own context, so the cgroup attribution is exact.
    pub const PAGE_OFFERS: u32 = 7;
    /// The page-alloc map's failed inserts (ZX8).
    pub const PAGE_OVERFLOW: u32 = 8;
    /// The block probe's offers (ZX9): block_bio_queue events the
    /// kernel handed the oQs-engine. Fires in the submitting task's own
    /// context, so the cgroup attribution is exact.
    pub const BLOCK_OFFERS: u32 = 9;
    /// The block map's failed inserts (ZX9).
    pub const BLOCK_OVERFLOW: u32 = 10;
    /// The array's total length (kernel-lane constant: the oQs-engine's
    /// Array::with_max_entries reads it; userspace tests assert it).
    #[allow(dead_code)]
    pub const SLOTS: u32 = 11;
}

/// The tagged lifecycle record (ZX7): one ring, three kinds. The
/// kind discriminates the `a`/`b` semantics; every kind carries
/// the kernel-truth identity it can honestly carry:
///
///   kind 0 (exec): tgid/pid/comm/cgroup of the exec'ing task
///                  (its own context - all fields exact)
///   kind 1 (fork): tgid = parent_pid, pid = child_pid, comm =
///                  child_comm (all from the fork record - exact);
///                  cgroup is the PARENT's (the event fires in the
///                  parent's context; documented, never guessed)
///   kind 2 (exit): tgid/pid/comm of the dying task (its own
///                  context; cgroup exact)
///
/// Layout (repr(C), 48 bytes, 8-aligned):
///   offset 0   kind       u32
///   offset 8   ts_ns      u64
///   offset 16  cgroup_id  u64
///   offset 24  tgid       u32
///   offset 28  pid        u32
///   offset 32  comm       [u8; 16]
/// The ring record the kernel oQs-engine publishes for every lifecycle
/// event (exec/fork/exit, discriminated by `kind`). `comm` arrives
/// NUL-padded and may contain non-UTF-8 bytes; rendering goes
/// through `util`'s sanitizer, never raw `from_utf8`. (The allow
/// covers the compile lanes that never construct one.)
#[allow(dead_code)]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskEvent {
    /// The record kind: 0 exec, 1 fork, 2 exit.
    pub kind: u32,
    /// CLOCK_MONOTONIC nanoseconds at the event.
    pub ts_ns: u64,
    /// The cgroup id (kind-dependent; see the struct doc).
    pub cgroup_id: u64,
    /// kind 0/2: the task's tgid. kind 1: the PARENT's pid.
    pub tgid: u32,
    /// kind 0/2: the task's pid. kind 1: the CHILD's pid.
    pub pid: u32,
    /// The command name (kind 1: the child's comm), NUL-padded.
    pub comm: [u8; 16],
}

/// The TaskEvent kinds (the tag contract).
#[allow(dead_code)]
pub mod task_kinds {
    /// A process exec (the M0a lane).
    pub const EXEC: u32 = 0;
    /// A fork: parent in `tgid`, child in `pid`.
    pub const FORK: u32 = 1;
    /// A task exit: the dying task in `tgid`/`pid`.
    pub const EXIT: u32 = 2;
}

/// One drained lifecycle batch (ZX10's single-reader law): the
/// exit exclusion set for the evict detector AND the raw event
/// records for the -v stream, from ONE ring drain. Two separate
/// readers on one ringbuf race for the consumer position - the
/// first drain wins and the second sees nothing (the witness
/// battery caught exactly that: counters moving, stream empty).
/// Lives here (not the loader) so both compile lanes share it;
/// the userspace-only shape (std collections) is gated away from
/// the no_std kernel crate that compiles this file via #[path].
#[cfg(not(target_arch = "bpf"))]
#[allow(dead_code)]
#[derive(Debug, Default)]
pub struct LifecycleBatch {
    /// The pids whose EXIT events arrived in this batch (the
    /// evict detector's exclusion set).
    pub exited: std::collections::HashSet<u32>,
    /// Every event of this batch, in arrival order (the -v
    /// stream's rows).
    pub events: Vec<TaskEvent>,
}

/// The fork/exit record offsets (verified against v5.15, v6.8,
/// v6.12 and v7.4 sources): sched_process_fork is a C struct of
/// `char parent_comm[16]; pid_t parent_pid; char child_comm[16];
/// pid_t child_pid` — parent_comm@0, parent_pid@16, child_comm@20,
/// child_pid@36. sched_process_exit carries comm[16]@0, pid i32@16
/// (prio i32@20, never read).
#[allow(dead_code)]
pub mod fork_offsets {
    /// parent_pid in the fork record. The eBPF tracepoint context
    /// is the SEQ-packed record the format file prints: the
    /// trace_entry header (8 bytes) leads, parent_comm[16]
    /// follows at 8, parent_pid lands at 24 (the raw-struct
    /// offsets misread the fields - the witness battery caught
    /// ASCII pids and trillion-ms runtimes).
    pub const PARENT_PID: usize = 24;
    /// child_comm[16] in the fork record (after parent_pid).
    pub const CHILD_COMM: usize = 28;
    /// child_pid in the fork record (after child_comm[16]).
    pub const CHILD_PID: usize = 44;
    /// pid in the exit record (entry[8] + comm[16] + pid).
    pub const EXIT_PID: usize = 24;
    /// The exit record's comm (entry[8] + comm).
    pub const EXIT_COMM: usize = 8;
}

/// The mm_page_alloc record offsets (verified against v5.15,
/// v6.12 and v7.4 sources): pfn u64@0, order u32@8 — only `order`
/// is read; gfp_flags widened from gfp_t(u32) to unsigned
/// long(u64) in v7.4, which is why nothing after `order` is ever
/// touched. The cgroup comes from the current-task helper (the
/// tracepoint fires in the allocating task's own context).
#[allow(dead_code)]
pub mod page_offsets {
    /// `order` in the mm_page_alloc record (SEQ-packed: entry[8] +
    /// pfn u64 + order u32).
    pub const ORDER: usize = 16;
}

/// The block_bio_queue record offsets (verified against v5.15,
/// v6.8, v6.12 and v7.4 sources — the layout is byte-identical in
/// all four): `dev_t dev` u32@0, `sector_t sector` u64@8,
/// `unsigned int nr_sector` u32@16, `char rwbs[8]`@20,
/// `char comm[16]`@28. Only `nr_sector`@16 is read (sectors are
/// 512B units; bytes = nr_sector * 512).
///
/// Why block_bio_queue and NOT block_rq_complete (the honest
/// engineering call, documented): rq_complete fires in IRQ/softirq
/// completion context, where bpf_get_current_cgroup_id() names the
/// INTERRUPT's cgroup, not the I/O owner's - per-cgroup attribution
/// there would be fabricated data; and its record layout changed
/// in v6.12 (an ioprio field inserted, shifting rwbs). bio_queue
/// fires in the submitter's own context with a stable record: the
/// attribution is real, the ABI holds. The lane measures QUEUED
/// I/O bytes per cgroup - stated, never implied as completed.
#[allow(dead_code)]
pub mod block_offsets {
    /// `nr_sector` in the block_bio_queue record (SEQ-packed:
    /// entry[8] + dev u32 + pad + sector u64 + nr_sector u32).
    pub const NR_SECTOR: usize = 24;
    /// The read/write flag byte in rwbs[8] (SEQ-packed: after
    /// nr_sector; 'R' read, 'W' write - the lane splits read from
    /// write bytes).
    pub const RWBS: usize = 28;
}

/// The map names — the pin-name contract with the loader. The
/// statics in the kernel oQs-engine and the `take_map` calls in the
/// userspace loader both spell exactly these strings. The kernel
/// crate compiles this file too (the #[path] single-source) but
/// does not read these constants — its #[map] statics ARE the
/// names — so the shared compile unit carries an explicit
/// dead_code allowance for that lane.
#[allow(dead_code)]
pub mod map_names {
    /// The event ring buffer.
    pub const EVENTS: &str = "exec_events";
    /// The loss/stats counter array.
    pub const LOSS: &str = "loss_stats";
    /// The runtime nanoseconds per-CPU hash (ZX5).
    pub const RUNTIME: &str = "runtime_ns";
    /// The wait nanoseconds per-CPU hash (ZX6).
    pub const WAIT: &str = "wait_ns";
    /// The page-allocation per-cgroup per-CPU hash (ZX8).
    pub const PAGE: &str = "page_alloc";
    /// The block-I/O per-cgroup per-CPU hash (ZX9).
    pub const BLOCK: &str = "block_bytes";
}

/// The tracepoint record offsets the probes read (the ABI contract
/// with the kernel's tracepoint entries, verified against the real
/// kernel sources 5.15, 6.8, 6.12 and 7.4 — see docs/ARCHITECTURE.md
/// for the verification table). The records all begin with
/// `char comm[16]` (TASK_COMM_LEN), so the first scalar field of
/// every sched tracepoint sits at offset 16.
///
/// sched_stat_runtime (5.15, 6.8, 6.12, 7.4 — byte-identical at
/// these offsets):
///   offset 16  pid      pid_t (i32)
///   offset 24  runtime  u64
/// (5.15 carries a trailing `vruntime` u64 at 32 that 6.1+ dropped;
/// it is never read, so the layout difference is a non-dependency.)
///
/// The kernel-side probe reads `pid` and `runtime` with
/// `read_at::<u64>` at 16 and 24; these constants are the
/// single source both sides pin.
#[allow(dead_code)]
pub mod stat_offsets {
    /// The stat family has TWO record eras, both source-verified:
    ///
    /// FIXED era (v5.15 .. v6.12): `__array(char, comm, 16)`
    /// leads: entry[8] + comm[16]@8 + pid@24 + pad + value@32.
    ///
    /// DYNAMIC era (v6.16+): `__string(comm, ...)` leads, and a
    /// __string field compiles to a u32 `__data_loc` (offset<<16 |
    /// len) in the STATIC part with the string bytes moved to the
    /// record's END: entry[8] + data_loc@8 + pid@12 + value@16
    /// (u64 aligned). All fixed offsets - just different ones.
    ///
    /// The probe discriminates at runtime: the u32 at offset 8 is
    /// comm[0..4] in the fixed era (ASCII bytes -> a huge value)
    /// and a well-formed data_loc in the dynamic era (offset <= 64
    /// and len <= TASK_COMM_LEN=16 -> a small value). The witness
    /// battery caught the 7.4 wait lane reading string bytes as
    /// pid/value (the 1.4e13-ms tables); this law ends that.
    pub mod fixed {
        /// entry[8] + comm[16]: pid's home in the fixed era.
        pub const PID: usize = 24;
        /// The u64 stat value (after pid + 4 alignment).
        pub const VALUE: usize = 32;
    }
    pub mod dynamic {
        /// entry[8] + data_loc(u32): pid's home in the dynamic era.
        pub const PID: usize = 12;
        /// The u64 stat value right after pid (u64-aligned at 16).
        pub const VALUE: usize = 16;
    }
    /// The word both eras can be discriminated by: offset 8.
    pub const DISCRIMINATOR: usize = 8;
    /// The dynamic-era data_loc validity bound: a well-formed
    /// `__data_loc` carries offset <= 64 and len <= 16; any u32
    /// above this bound is fixed-era ASCII, not a data_loc.
    pub const DATA_LOC_MAX: u32 = (64 << 16) | 16;
}

/// The program name — the ELF symbol the loader looks up
/// (userspace-side; see map_names for the shared-lane note).
#[allow(dead_code)]
pub const PROGRAM_NAME: &str = "sched_process_exec";

/// The tracepoint attach pair (category, event) — the loader passes
/// both to aya's `TracePoint::attach` (userspace-side; see
/// map_names for the shared-lane note).
#[allow(dead_code)]
pub const TRACEPOINT_CATEGORY: &str = "sched";
#[allow(dead_code)]
pub const TRACEPOINT_EVENT: &str = "sched_process_exec";

#[cfg(test)]
mod tests {
    use super::*;

    /// The layout contract is load-bearing (the kernel writes these
    /// bytes): 40 bytes, 8-aligned, field offsets exactly as
    /// documented. If this test fails after an edit, the ebpf crate
    /// and every reader must be re-derived together.
    #[test]
    fn layout_is_pinned() {
        assert_eq!(core::mem::size_of::<ExecEvent>(), 40);
        assert_eq!(core::mem::align_of::<ExecEvent>(), 8);
        assert_eq!(core::mem::offset_of!(ExecEvent, ts_ns), 0);
        assert_eq!(core::mem::offset_of!(ExecEvent, cgroup_id), 8);
        assert_eq!(core::mem::offset_of!(ExecEvent, tgid), 16);
        assert_eq!(core::mem::offset_of!(ExecEvent, pid), 20);
        assert_eq!(core::mem::offset_of!(ExecEvent, comm), 24);
    }

    /// The lifecycle record layout (the ZX7 ring contract) and the
    /// fork/exit offsets, pinned. If this fails after an edit, the
    /// ebpf crate and every reader must be re-derived together.
    #[test]
    fn task_event_layout_is_pinned() {
        assert_eq!(core::mem::size_of::<TaskEvent>(), 48);
        assert_eq!(core::mem::align_of::<TaskEvent>(), 8);
        assert_eq!(core::mem::offset_of!(TaskEvent, kind), 0);
        assert_eq!(core::mem::offset_of!(TaskEvent, ts_ns), 8);
        assert_eq!(core::mem::offset_of!(TaskEvent, cgroup_id), 16);
        assert_eq!(core::mem::offset_of!(TaskEvent, tgid), 24);
        assert_eq!(core::mem::offset_of!(TaskEvent, pid), 28);
        assert_eq!(core::mem::offset_of!(TaskEvent, comm), 32);
        let kinds = [task_kinds::EXEC, task_kinds::FORK, task_kinds::EXIT];
        assert_eq!(kinds, [0, 1, 2]);
        let fork_layout = [
            fork_offsets::PARENT_PID,
            fork_offsets::CHILD_COMM,
            fork_offsets::CHILD_PID,
            fork_offsets::EXIT_PID,
            fork_offsets::EXIT_COMM,
        ];
        assert_eq!(fork_layout, [24, 28, 44, 24, 8]);
    }

    #[test]
    fn slots_are_distinct_and_bounded() {
        // The runtime arm of the slot law (the ebpf crate's build
        // carries the kernel-side Array bound; this test pins the
        // userspace mirror).
        assert_eq!(loss_slots::SLOTS, 11);
        assert_ne!(loss_slots::OFFERED, loss_slots::DROPPED);
        assert_ne!(loss_slots::OFFERED, loss_slots::SUBMITTED);
        assert_ne!(loss_slots::DROPPED, loss_slots::SUBMITTED);
        assert_ne!(
            loss_slots::RUNTIME_OFFERS,
            loss_slots::RUNTIME_OVERFLOW,
            "the runtime pair must be distinct slots"
        );
        assert_ne!(
            loss_slots::WAIT_OFFERS,
            loss_slots::WAIT_OVERFLOW,
            "the wait pair must be distinct slots"
        );
        assert_ne!(
            loss_slots::PAGE_OFFERS,
            loss_slots::PAGE_OVERFLOW,
            "the page pair must be distinct slots"
        );
        assert_ne!(
            loss_slots::BLOCK_OFFERS,
            loss_slots::BLOCK_OVERFLOW,
            "the block pair must be distinct slots"
        );
        // The bound law rides the ebpf crate's Array definition
        // (SLOTS is the max_entries); the userspace mirror checks
        // the same law through runtime values so the pair cannot
        // drift. The slot values pass through locals so clippy's
        // assertions-on-constants lint (correct for dead const
        // asserts) does not fire on a tautology-looking line.
        let slots = [
            loss_slots::OFFERED,
            loss_slots::DROPPED,
            loss_slots::SUBMITTED,
            loss_slots::RUNTIME_OFFERS,
            loss_slots::RUNTIME_OVERFLOW,
            loss_slots::WAIT_OFFERS,
            loss_slots::WAIT_OVERFLOW,
            loss_slots::PAGE_OFFERS,
            loss_slots::PAGE_OVERFLOW,
            loss_slots::BLOCK_OFFERS,
            loss_slots::BLOCK_OVERFLOW,
        ];
        assert!(slots.iter().all(|s| *s < loss_slots::SLOTS));
        assert_eq!(block_offsets::NR_SECTOR, 24);
        assert_eq!(block_offsets::RWBS, 28);
        assert_eq!(page_offsets::ORDER, 16);
        // The two-era stat-offset contract: fixed era (5.15-6.12,
        // __array comm) vs dynamic era (6.16+, __string comm); the
        // u32@8 discriminator separates them (see stat_offsets).
        assert_eq!(stat_offsets::fixed::PID, 24);
        assert_eq!(stat_offsets::fixed::VALUE, 32);
        assert_eq!(stat_offsets::dynamic::PID, 12);
        assert_eq!(stat_offsets::dynamic::VALUE, 16);
        assert_eq!(stat_offsets::DISCRIMINATOR, 8);
        assert_eq!(stat_offsets::DATA_LOC_MAX, (64 << 16) | 16);
    }
}
