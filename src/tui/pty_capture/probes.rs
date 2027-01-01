// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The probes of the pty capture battery (tests only): the child
//! side of each test. A probe is idle in a plain `cargo test` -
//! it acts only when ZYCLANIUM_PTY_PROBE names it (the parent
//! sets it on the spawn), runs the real session on a synthetic
//! estate, and always leaves through process::exit so the libtest
//! summary never lands on the captured terminal. One act is named
//! by ZYCLANIUM_PTY_SHELL instead: the shell helper, which runs a
//! probe as the foreground job of a process group of its own (the
//! seat a stop needs - see `probe_shell`).

use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::harness::{
    CEILING, JOB_PID, PROBE, SHELL, mount_stdout, probe_is, probe_run, probe_run_precise,
    probe_run_precise_at, synthetic,
};
use crate::terminal::lifecycle::Session;
use crate::tui::session::SessionTick;
use crate::tui::stats::TickStats;
use crate::tui::view_table::TableRow;
use crate::tui::view_tree::TreeNode;

/// The session's shell of the job seat: the direct child the
/// harness spawned (setsid and TIOCSCTTY already done for it), it
/// runs the probe SHELL names as the foreground job of a process
/// group of its own, notes the job's pid for the parent, and exits
/// with the job's code. A stop is real from that seat and only
/// from it: the kernel discards the stop signals sent to an
/// orphaned process group, and a direct child of the battery never
/// has a shell for a parent. This helper writes nothing to the
/// terminal itself.
#[test]
fn probe_shell() {
    let Ok(mode) = std::env::var(SHELL) else {
        return;
    };
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_default();
    let probe = format!("tui::pty_capture::probes::probe_{mode}");
    let mut command =
        std::process::Command::new(std::env::current_exe().expect("the test binary path"));
    command
        .args([
            "--exact",
            probe.as_str(),
            "--nocapture",
            "--test-threads",
            "1",
        ])
        .env(PROBE, &mode)
        .stdin(std::process::Stdio::inherit())
        .stdout(File::create("/dev/null").expect("/dev/null opens"))
        .stderr(std::process::Stdio::inherit());
    // SAFETY: pre_exec runs on the job's single thread between fork
    // and exec; the three calls below are async-signal-safe.
    unsafe {
        command.pre_exec(|| {
            // SAFETY: setpgid, tcsetpgrp and signal touch only
            // the kernel's own process-group, terminal and signal
            // bookkeeping of this child.
            let _ = libc::setpgid(0, 0);
            // A background group asking for the foreground is sent
            // SIGTTOU first: it is ignored for the asking, and
            // back to its default once the seat is the job's.
            let _ = libc::signal(libc::SIGTTOU, libc::SIG_IGN);
            let _ = libc::tcsetpgrp(0, libc::getpid());
            let _ = libc::signal(libc::SIGTTOU, libc::SIG_DFL);
            Ok(())
        });
    }
    let mut job = command.spawn().expect("the job spawns");
    let _ = std::fs::write(runtime.join(JOB_PID), job.id().to_string());
    let code = job
        .wait()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(-1);
    std::process::exit(code);
}

/// The ordinary session.
#[test]
fn probe_tui() {
    if probe_is("tui") {
        probe_run(|_| synthetic(), 1);
    }
}

/// The precision session: the same real loop with --precision on.
/// The estate's rates carry pinned exact counters (7 pages,
/// 2 MiB of block traffic) so the parent's byte assertions hold.
#[test]
fn probe_tui_precision() {
    if probe_is("tui_precision") {
        probe_run_precise(|_| pinned_rates(), 1);
    }
}

/// The precision session at a three-second cadence (--realtime 3):
/// the same pinned counters over a longer tick - the header must
/// name the window ("pages/3s"), never a per-second unit.
#[test]
fn probe_tui_precision_slow() {
    if probe_is("tui_precision_slow") {
        probe_run_precise_at(Duration::from_secs(3), |_| pinned_rates(), 1);
    }
}

/// The synthetic estate with the precision lane's pinned counters.
fn pinned_rates() -> SessionTick {
    let mut tick = synthetic();
    tick.stats = TickStats {
        page_pages: 7,
        block_bytes: 2 * 1024 * 1024,
        ..TickStats::default()
    };
    tick
}

/// Tick 2 never answers (30s): the loop sits wedged inside it.
#[test]
fn probe_wedge() {
    if probe_is("wedge") {
        probe_run(
            |number| {
                if number == 1 {
                    synthetic()
                } else {
                    std::thread::sleep(Duration::from_secs(30));
                    synthetic()
                }
            },
            1,
        );
    }
}

/// Tick 2 panics: the unwind path.
#[test]
fn probe_panic() {
    if probe_is("panic") {
        probe_run(
            |number| {
                if number == 1 {
                    synthetic()
                } else {
                    panic!("PROBE-PANIC the engine broke mid-tick")
                }
            },
            1,
        );
    }
}

/// The refusal probe: a session that may be refused (exit 7) or
/// may run (then it is quit with q).
#[test]
fn probe_refuse() {
    if probe_is("refuse") {
        probe_run(|_| synthetic(), 7);
    }
}

/// The shrink probe: tick 1 paints 150 long-named children, tick
/// 2 is 3 short ones - the live terminal must erase every stale
/// row (the row-owned tail law, proven on a real pty).
#[test]
fn probe_shrink() {
    if probe_is("shrink") {
        probe_run(shrink_tick, 1);
    }
}

/// The shrink probe's two ticks: a wide estate, then a tiny one.
fn shrink_tick(number: u64) -> crate::tui::session::SessionTick {
    let (count, name): (u32, &dyn Fn(u32) -> String) = if number == 1 {
        (150, &|i: u32| format!("proc{i}-with-a-long-display-name"))
    } else {
        (3, &|i: u32| format!("s{i}"))
    };
    let mut children = Vec::new();
    let mut rows = Vec::new();
    for i in 1..=count {
        children.push(TreeNode::leaf(i, &name(i), 1.0));
        rows.push(TableRow {
            pid: i,
            cgroup: String::new(),
            cpu_pct: 1.0,
            runtime_ms: 1,
            wait_ms: Some(1),
            rss_bytes: None,
            state: 'S',
            name: name(i),
        });
    }
    let mut tree = TreeNode::leaf(1, "PIDONE-ROOT", 0.0);
    tree.children = children;
    SessionTick {
        rows,
        tree,
        stats: crate::tui::stats::TickStats::default(),
    }
}

/// A session that holds the tty until the release file appears
/// (the lock holder of the refusal test).
#[test]
fn probe_hold() {
    if !probe_is("hold") {
        return;
    }
    mount_stdout();
    let mut session = Session::enter().unwrap_or_else(|error| {
        eprintln!("PROBE-ERROR: {error}");
        std::process::exit(1);
    });
    let release = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("release");
    let start = Instant::now();
    while !release.exists() && start.elapsed() < CEILING {
        std::thread::sleep(Duration::from_millis(20));
    }
    session.leave();
    std::process::exit(0);
}

/// A terminal left dirty: a stale alternate screen (an app died
/// inside it) and a shell prompt on the main screen.
#[test]
fn probe_seed() {
    if probe_is("seed") {
        use std::io::Write;
        mount_stdout();
        let mut out = std::io::stdout();
        let _ = out.write_all(
            b"\x1b[?1049h\x1b[HSTALE-ALT-GHOST was never cleared\x1b[?1049l\r\n$ GHOST-PROMPT> ",
        );
        let _ = out.flush();
        std::process::exit(0);
    }
}
