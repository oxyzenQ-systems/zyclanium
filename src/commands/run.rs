// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The default run (ZX5+ZX6 shape): the stat table. Every
//! `--realtime` seconds (default 1, range 1..=30) the pinned
//! `runtime_ns` and `wait_ns` per-CPU maps are aggregated (per-pid
//! CPU-time and runqueue-wait deltas since the previous tick) and
//! rendered as a table: PID, CPU%, RUNTIME(ms), WAIT(ms), COMM,
//! plus the honesty footer (events counted, overflows, or the
//! "the kernel is not firing the tracepoint" verdicts). Ctrl-C
//! (SIGINT) is the documented exit: the default handler exits
//! with 130.
//!
//! With `--verbose` the M0a exec-event stream rides between the
//! ticks: the exec ring is drained (non-blocking; the consumer
//! position lives in the map, so nothing is lost between ticks)
//! and every event prints its `tgid pid cgroup comm` line after
//! the table. The table is the default face; the stream is the
//! diagnostic.

use crate::error::Result;

/// The default run: tick, aggregate, render, sleep; until Ctrl-C.
pub fn run(verbose: bool, print_json: bool, realtime: u64) -> Result<i32> {
    run_inner(verbose, print_json, realtime)
}

#[cfg(feature = "ebpf")]
fn run_inner(verbose: bool, print_json: bool, realtime: u64) -> Result<i32> {
    let mut aggregator = crate::ebpf::runtime::StatAggregator::new();
    let interval_ms = realtime * 1000;
    if verbose {
        eprintln!(
            "zyclanium: stat table every {realtime}s (Ctrl-C to stop); exec events follow each tick"
        );
    }
    loop {
        let tick = aggregator.tick()?;
        if print_json {
            println!("{}", crate::ebpf::runtime::render_json(&tick));
        } else {
            print!(
                "{}",
                crate::ebpf::runtime::render_table(&tick.rows, interval_ms)
            );
            println!("{}", crate::ebpf::runtime::render_footer(&tick));
            println!(
                "{}",
                crate::ebpf::runtime::render_pages(&tick.pages, interval_ms)
            );
            println!(
                "{}",
                crate::ebpf::page::render_block(&tick.block, interval_ms)
            );
        }
        if verbose {
            drain_exec_events();
        }
        std::thread::sleep(std::time::Duration::from_secs(realtime));
    }
}

/// Drain the lifecycle ring (M0a + ZX7) and print one line per
/// event. Non-blocking: whatever the kernel queued since the last
/// drain prints now; the consumer position lives in the map, so
/// nothing between ticks is lost.
#[cfg(feature = "ebpf")]
fn drain_exec_events() {
    use crate::ebpf::event::{TaskEvent, task_kinds};
    let Ok(mut ring) = crate::ebpf::loader::open_events_ring() else {
        return; // the honest error already surfaced by the table's tick
    };
    while let Some(frame) = ring.next() {
        // SAFETY: the frame is 48-byte aligned-padded TaskEvent
        // bytes written by the kernel tap; read_unaligned copies
        // them without any alignment assumption, and the frame
        // length (48) is the record contract (the layout test in
        // event.rs pins it).
        let record: TaskEvent = unsafe { core::ptr::read_unaligned(frame.as_ptr() as *const _) };
        let comm = crate::util::comm_to_display(&record.comm);
        let label = match record.kind {
            k if k == task_kinds::FORK => "fork",
            k if k == task_kinds::EXIT => "exit",
            _ => "exec",
        };
        println!(
            "{label}: {:<9} {:<9} {:<17} {}",
            record.tgid, record.pid, record.cgroup_id, comm
        );
    }
}

#[cfg(not(feature = "ebpf"))]
fn run_inner(_verbose: bool, _print_json: bool, _realtime: u64) -> Result<i32> {
    // Unreachable in practice: dispatch refuses the dormant lane
    // before calling run. This arm exists so the module compiles
    // in a dormant build without dead references into the loader.
    unreachable!("dispatch refuses the dormant lane before run")
}
