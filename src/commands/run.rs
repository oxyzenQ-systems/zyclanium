// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The default run (ZX5-ZX10 shape): the stat table. With
//! `--print-json` the run is a ONE-SHOT snapshot instead: one
//! interval read, one JSON object on stdout, exit 0 - with or
//! without a terminal (a terminal asking for JSON wants data,
//! not a viewport). Without the flag: every
//! `--realtime` seconds (default 1, range 1..=30) the pinned
//! `runtime_ns` and `wait_ns` per-CPU maps are aggregated (per-pid
//! CPU-time and runqueue-wait deltas since the previous tick) and
//! rendered as a table: PID, CPU% (one-core cap), RUNTIME(ms),
//! WAIT(ms), COMM, the page_alloc and block_io rate lines, and the
//! honesty footer with the complete loss certificate. Ctrl-C
//! (SIGINT) is the documented exit: the default handler exits
//! with 130.
//!
//! With `--verbose` the lifecycle stream (exec/fork/exit) rides
//! after each tick. The SINGLE-READER LAW (the witness battery's
//! lesson): the aggregator drains the lifecycle ring exactly once
//! per tick - the exit set feeds the evict detector, the raw
//! events ride the Tick to this renderer. Two readers on one
//! ringbuf race for the consumer position; one reader cannot.

use crate::error::Result;

/// The default run: tick, aggregate, render, sleep; until Ctrl-C.
pub fn run(cli: &crate::cli::Cli) -> Result<i32> {
    run_inner(cli.verbose, cli.print_json, cli.realtime, cli)
}

/// The header's (accent, reset) pair, resolved through the
/// capability ladder: NO_COLOR or --no-color -> ("", ""); the
/// terminal's truecolor -> the oklab/forced pipeline; 256-color
/// -> the cube; a dumb pipe -> plain. --force-color WINS over
/// NO_COLOR when set explicitly (forced-explicit-beats-implicit).
/// Full-lane only: the dormant run never renders a table.
#[cfg(feature = "ebpf")]
pub(crate) fn header_style(cli: &crate::cli::Cli) -> (String, &'static str) {
    use crate::cli::ColorMode;
    // The forced ladder: --no-color is the explicit off.
    if cli.no_color {
        return (String::new(), "");
    }
    let no_color_env = std::env::var("NO_COLOR").is_ok();
    // --force-color beats NO_COLOR (the owner's law); without a
    // force, NO_COLOR wins over any terminal capability.
    if no_color_env && !cli.color_forced {
        return (String::new(), "");
    }
    // The pipeline: the forced mode when given; else the
    // terminal's own rung (truecolor -> oklab; 256 -> cube;
    // else legacy).
    let mode = if cli.color_forced {
        cli.color_mode
    } else {
        match crate::output::stdout_capability() {
            crate::output::ColorCapability::TrueColor => ColorMode::Oklab,
            crate::output::ColorCapability::Color256 => ColorMode::Rgb256,
            _ => ColorMode::Legacy,
        }
    };
    match crate::theme::colors::resolve(&cli.theme_colors, 0) {
        Some(c) => (c.sgr(mode), "\x1b[0m"),
        None => (String::new(), ""),
    }
}

#[cfg(feature = "ebpf")]
fn run_inner(verbose: bool, print_json: bool, realtime: u64, cli: &crate::cli::Cli) -> Result<i32> {
    // The pre-tick sentinel (the ZX12 hunt's last blind spot): the
    // tracer's first line only prints AFTER the first map open,
    // so a hang BEFORE the tick left no trace. This line prints
    // the moment the reader boots - if it is missing, the binary
    // itself never started; if it is present with nothing after,
    // the hang is between boot and the first map read.
    if std::env::var("ZYCLANIUM_TRACE_TICK").ok().as_deref() == Some("1") {
        eprintln!("tick-phase reader: booted");
    }
    // The interactive session rides a TTY (the viewport loop: raw
    // mode, the locked keys, the tree through the diff renderer);
    // a pipe keeps the byte-clean default - the witness battery
    // and the stress scripts ride it. The branch is chosen once.
    let mut aggregator = crate::ebpf::runtime::StatAggregator::new();
    // --print-json is a ONE-SHOT snapshot, with or without a TTY:
    // one interval read, one JSON object, exit 0 - never the TUI
    // (a pipe gets no raw-mode stream; a terminal asking for JSON
    // wants data, not a viewport).
    if print_json {
        let tick = aggregator.tick()?;
        println!("{}", crate::json::snapshot_json(&tick, realtime * 1000));
        return Ok(0);
    }
    let interactive = std::io::IsTerminal::is_terminal(&std::io::stdout());
    if interactive {
        // The interactive session rides a TUI options pack: the
        // theme choices, the cadence. The tick closure answers a
        // Result - a failing tick leaves through the session's own
        // exit path (the terminal restored), never process::exit.
        let options = crate::tui::session::TuiOptions::from_cli(cli);
        // The CPU% law is the piped table's (ebpf::render's): the
        // interval's share of ONE core, capped at 100.0. The wait
        // rides only when the kernel offered wait events at all
        // (schedstats off means every wait is unknown, never 0).
        let interval_ms = (realtime.max(1)) * 1000;
        return crate::tui::session::run_interactive(&options, || {
            let tick = aggregator.tick()?;
            let rows: Vec<crate::tui::view_table::TableRow> = tick
                .rows
                .iter()
                .map(|r| crate::tui::view_table::TableRow {
                    pid: r.pid,
                    cgroup: String::new(),
                    cpu_pct: if interval_ms == 0 {
                        0.0
                    } else {
                        ((r.runtime_ns as f64 / 1_000_000.0) / interval_ms as f64 * 100.0)
                            .min(100.0)
                    },
                    runtime_ms: r.runtime_ns / 1_000_000,
                    wait_ms: if tick.wait_offers == 0 {
                        None
                    } else {
                        Some(r.wait_ns / 1_000_000)
                    },
                    rss_bytes: None,
                    state: ' ',
                    name: r.comm.clone().unwrap_or_default(),
                })
                .collect();
            let tree = crate::commands::focused::snapshot_tree_pub(&rows);
            let stats = crate::tui::stats::TickStats {
                page_pages: tick.pages.iter().map(|(_, p)| *p).sum(),
                block_bytes: tick.block.iter().map(|(_, b)| b.read + b.write).sum(),
                drop: tick.drop_count,
                evict: tick.evictions,
                overflow: tick.runtime_overflow
                    + tick.wait_overflow
                    + tick.page_overflow
                    + tick.block_overflow,
                wait_offers: tick.wait_offers,
                runtime_offers: tick.runtime_offers,
            };
            Ok(crate::tui::session::SessionTick { rows, tree, stats })
        });
    }
    let interval_ms = realtime * 1000;
    // The tick-count seam (the ZX12 stress's own law): when
    // ZYCLANIUM_TICKS is set, the loop exits after N ticks
    // instead of running forever - a bounded run for measurement
    // (production never sets it; the default run loops until
    // Ctrl-C, unchanged).
    let max_ticks: Option<u64> = std::env::var("ZYCLANIUM_TICKS")
        .ok()
        .and_then(|v| v.parse().ok());
    let mut tick_no: u64 = 0;
    if verbose {
        eprintln!(
            "zyclanium: stat table every {realtime}s (Ctrl-C to stop); lifecycle events follow each tick"
        );
    }
    loop {
        // The per-tick read cost for the stress tracer: measured
        // around the map reads alone (the sleep between ticks is
        // not part of a tick's cost).
        let read_t0 = std::time::Instant::now();
        let tick = aggregator.tick()?;
        if std::env::var("ZYCLANIUM_TRACE_TICK").ok().as_deref() == Some("1") {
            eprintln!(
                "tick-phase tick {}: {}ms",
                tick_no + 1,
                read_t0.elapsed().as_millis()
            );
        }
        {
            // The ZX20 surface: the table's header wears the
            // palette's accent at the pipeline the ladder chose
            // (the rung honors NO_COLOR, --no-color, and the
            // forced mode - the style is empty when color is
            // off, and NOTHING changes in the numbers).
            let (accent, reset) = header_style(cli);
            let table = crate::ebpf::runtime::render_table(&tick.rows, interval_ms);
            let table = if accent.is_empty() {
                table
            } else {
                // The header line wears the accent; the body stays
                // plain (the rows' readability law).
                let mut lines = table.lines();
                let mut out = String::with_capacity(table.len() + 32);
                if let Some(h) = lines.next() {
                    out.push_str(&accent);
                    out.push_str(h);
                    out.push_str(reset);
                }
                for l in lines {
                    out.push('\n');
                    out.push_str(l);
                }
                out.push('\n');
                out
            };
            print!("{table}");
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
            render_lifecycle(&tick.lifecycle);
            if let Some(err) = &tick.ring_error {
                eprintln!("zyclanium: the lifecycle ring read failed: {err}");
            }
        }
        tick_no += 1;
        if let Some(max) = max_ticks
            && tick_no >= max
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(realtime));
    }
    Ok(0)
}

/// Render one drained lifecycle batch (the -v stream): one line
/// per event, labeled by kind. The batch is the tick's own drain
/// (the single-reader law - the aggregator drained the ring once;
/// this renders what it caught, nothing races).
#[cfg(feature = "ebpf")]
fn render_lifecycle(events: &[crate::ebpf::event::TaskEvent]) {
    use crate::ebpf::event::task_kinds;
    for record in events {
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
fn run_inner(
    _verbose: bool,
    _print_json: bool,
    _realtime: u64,
    _cli: &crate::cli::Cli,
) -> Result<i32> {
    // Unreachable in practice: dispatch refuses the dormant lane
    // before calling run. This arm exists so the module compiles
    // in a dormant build without dead references into the loader.
    unreachable!("dispatch refuses the dormant lane before run")
}
