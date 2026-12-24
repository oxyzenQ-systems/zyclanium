// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The shared event record — the layout contract between the kernel
//! tap (ebpf/src/main.rs) and every userspace consumer.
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

/// The ringbuf record the kernel tap publishes for every process
/// exec. `comm` arrives NUL-padded and may contain non-UTF-8 bytes;
/// rendering goes through `util`'s sanitizer, never raw `from_utf8`.
/// (The dormant lane never constructs one — the ebpf crate and the
/// full-lane reader are its only constructors — so the dead_code
/// allowance below is the honest description of that lane.)
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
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
/// tap; keep both sides in lockstep). The dormant lane reads no
/// counters — the ebpf crate and the full-lane status are the
/// consumers — so the module carries the dormant-lane allowance.
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub mod loss_slots {
    /// Total events offered to the ringbuf since attach.
    pub const OFFERED: u32 = 0;
    /// Events dropped because the ringbuf reservation failed
    /// (reader stalled, buffer full). The loss certificate:
    /// `OFFERED - SUBMITTED - DROPPED == 0` must always hold.
    pub const DROPPED: u32 = 1;
    /// Events successfully submitted to the ringbuf.
    pub const SUBMITTED: u32 = 2;
    /// The array's total length (kernel-lane constant: the tap's
    /// Array::with_max_entries reads it; userspace tests assert it).
    #[allow(dead_code)]
    pub const SLOTS: u32 = 3;
}

/// The map names — the pin-name contract with the loader. The
/// statics in the kernel tap and the `take_map` calls in the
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

    #[test]
    fn slots_are_distinct_and_bounded() {
        // The runtime arm of the slot law (the ebpf crate's build
        // carries the kernel-side Array bound; this test pins the
        // userspace mirror).
        assert_eq!(loss_slots::SLOTS, 3);
        assert_ne!(loss_slots::OFFERED, loss_slots::DROPPED);
        assert_ne!(loss_slots::OFFERED, loss_slots::SUBMITTED);
        assert_ne!(loss_slots::DROPPED, loss_slots::SUBMITTED);
        // The bound law rides the ebpf crate's Array definition
        // (SLOTS is the max_entries); the userspace mirror checks
        // the same law through runtime values so the pair cannot
        // drift. The slot values pass through locals so clippy's
        // assertions-on-constants lint (correct for dead const
        // asserts) does not fire on a tautology-looking line.
        let (offered, dropped, submitted, slots) = (
            loss_slots::OFFERED,
            loss_slots::DROPPED,
            loss_slots::SUBMITTED,
            loss_slots::SLOTS,
        );
        assert!(offered < slots && dropped < slots && submitted < slots);
    }
}
