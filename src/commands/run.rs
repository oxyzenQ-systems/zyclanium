// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The default run: the raw event stream. Opens the pinned events
//! ring and prints one line per exec event —
//! `tgid=<u32> pid=<u32> cgroup=<u64> comm=<name>` — until Ctrl-C
//! (SIGINT) or the ring dies. This is the M0a shape; the vision
//! tree TUI (M0b) replaces the renderer, not the lane.
//!
//! Ctrl-C is the documented exit (USAGE.md); the default handler
//! exits with code 130 (128+SIGINT), the universal convention. No
//! raw-mode terminal games in M0a — the stream is line-oriented.

use crate::error::Result;
#[cfg(feature = "ebpf")]
use crate::util::{comm_to_display, comm_to_json_string};

/// Stream events until interrupted. The pin must exist (the honest
/// error names the fix if not).
pub fn run(verbose: bool, print_json: bool) -> Result<i32> {
    run_inner(verbose, print_json)
}

#[cfg(feature = "ebpf")]
fn run_inner(verbose: bool, print_json: bool) -> Result<i32> {
    let mut ring = crate::ebpf::loader::open_events_ring()?;
    if verbose {
        eprintln!("zyclanium: streaming exec events (Ctrl-C to stop)");
    }
    if !print_json {
        println!("tgid      pid       cgroup            comm");
    }
    loop {
        // Drain everything the kernel has. aya's RingBuf iterator
        // wakes on new records through its pollable fd; the loop
        // parks in next() when the ring is idle. Ctrl-C (the
        // documented exit) never returns here: the default SIGINT
        // handler terminates the process.
        if let Some(frame) = ring.next() {
            // SAFETY: the frame is 40-byte aligned-padded ExecEvent
            // bytes written by the kernel tap; read_unaligned
            // copies them without any alignment assumption, and the
            // frame length (40) is the record contract (the layout
            // test in event.rs pins it).
            let record: crate::ebpf::event::ExecEvent =
                unsafe { core::ptr::read_unaligned(frame.as_ptr() as *const _) };
            if print_json {
                // The JSON event line: the writer module owns the
                // escaping discipline; the framing braces are plain
                // concatenation here (built, not format-escaped).
                let mut line = String::with_capacity(64);
                line.push_str("{\"event\":{\"tgid\":");
                line.push_str(&record.tgid.to_string());
                line.push_str(",\"pid\":");
                line.push_str(&record.pid.to_string());
                line.push_str(",\"cgroup_id\":");
                line.push_str(&record.cgroup_id.to_string());
                line.push_str(",\"comm\":");
                line.push_str(&comm_to_json_string(&record.comm));
                line.push_str("}}");
                println!("{line}");
            } else {
                let comm = comm_to_display(&record.comm);
                println!(
                    "{:<9} {:<9} {:<17} {}",
                    record.tgid, record.pid, record.cgroup_id, comm
                );
            }
        }
    }
}

#[cfg(not(feature = "ebpf"))]
fn run_inner(_verbose: bool, _print_json: bool) -> Result<i32> {
    // Unreachable in practice: dispatch refuses the dormant lane
    // before calling run. This arm exists so the module compiles
    // in a dormant build without dead references into the loader.
    unreachable!("dispatch refuses the dormant lane before run")
}
