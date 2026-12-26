// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The pty capture battery (tests only): the terminal lifecycle
//! and the session loop proven against a REAL pseudoterminal, byte
//! for byte. A unit test cannot enter the developer's own
//! terminal, so the battery re-executes its own test binary as a
//! child on a pty slave, in a new session with that slave as the
//! controlling terminal - exactly the seat a shell gives a TUI.
//! From there the kernel does its ordinary work: a 0x03 on the
//! master arrives as SIGINT (raw mode keeps ISIG), a 0x1a as
//! SIGTSTP, a TIOCSWINSZ on the master as SIGWINCH.
//!
//! Two sides per test:
//!   - the child (a `probes::probe_*` test): runs the real session
//!     loop on a synthetic estate and leaves through process::exit;
//!   - the parent (this file): reads the master through the
//!     miniature VT (`vt`), and asserts the bytes, the screen,
//!     the exit code and the restored termios.
//!
//! Every probe here spawns the test binary again; under miri's
//! isolation there is no pty to spawn on, so each test stands down.

mod harness;
mod probes;
mod vt;

use std::time::{Duration, Instant};

use self::harness::{
    CLEAR, ENTER, Pty, RESTORE, deliver, finish, is_stopped, opened, quit, the_first_frame, the_job,
};
use self::vt::{find, has, widest_jump};

/// The capture's evidence dump: the raw byte stream lands under
/// target/captures (a gitignored host artifact - the dirty-state
/// law keeps it out of the tree; the test names the path). A
/// capture the suite cannot write is a failed assertion - the
/// evidence must exist to be evidence.
fn dump_capture(name: &str, pty: &Pty) {
    let dir = std::path::Path::new("target/captures");
    std::fs::create_dir_all(dir).expect("target/captures creates");
    let path = dir.join(format!("{name}.bytes"));
    std::fs::write(&path, &pty.raw).expect("the capture writes");
    println!("capture evidence: {}", path.display());
}

/// Frame 0 lands on a CLEAN slate over a terminal left dirty by
/// an earlier app; q restores the shell's screen and termios.
#[test]
fn frame_zero_paints_a_clean_alternate_screen_and_q_restores_the_terminal() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("frame0");
    let mut seed = pty.spawn("seed", &runtime);
    assert_eq!(finish(&mut pty, &mut seed), 0);
    pty.checked(
        pty.screen.text().contains("$ GHOST-PROMPT>"),
        "the prompt sits on the main screen",
    );

    let mut child = pty.spawn("tui", &runtime);
    the_first_frame(&mut pty);
    pty.raw_mode("raw mode: echo and canon off, signals kept");
    // The byte law of the entry: alternate screen and cursor
    // hidden first, then the clear, then the frame's first text.
    let (Some(enter), Some(clear)) = (find(&pty.raw, ENTER), find(&pty.raw, CLEAR)) else {
        panic!(
            "the entry bytes are missing: {:?}",
            String::from_utf8_lossy(&pty.raw)
        );
    };
    let frame = find(&pty.raw[clear + CLEAR.len()..], b"zycla").map(|at| at + clear + CLEAR.len());
    pty.checked(
        frame.is_some_and(|frame| enter < clear && clear < frame),
        "enter, then clear, then the frame",
    );
    let text = pty.screen.text();
    pty.checked(
        text.contains("zyclanium")
            && !text.contains("STALE-ALT-GHOST")
            && !text.contains("GHOST-PROMPT"),
        "no ghost of the dirty terminal on the alternate screen",
    );
    quit(&mut pty, &mut child);
    pty.checked(
        pty.screen.text().contains("$ GHOST-PROMPT>"),
        "the shell's prompt survives",
    );
    let _ = std::fs::remove_dir_all(runtime);
}

/// Ctrl-C, SIGTERM, SIGHUP and SIGQUIT all leave through the one
/// door: 128 + signal, the restore closing the stream, termios back.
#[test]
fn the_exit_signals_leave_with_128_plus_signal_and_a_restored_terminal() {
    if cfg!(miri) {
        return;
    }
    let cases: [(Option<libc::c_int>, i32); 4] = [
        (None, 130),
        (Some(libc::SIGTERM), 143),
        (Some(libc::SIGHUP), 129),
        (Some(libc::SIGQUIT), 131),
    ];
    for (number, expected) in cases {
        let (mut pty, runtime) = opened("signals");
        let mut child = pty.spawn("tui", &runtime);
        the_first_frame(&mut pty);
        let before = pty.raw.len();
        match number {
            // Ctrl-C: the byte, which ISIG turns into SIGINT.
            None => pty.send(b"\x03"),
            Some(number) => deliver(child.id(), number),
        }
        let code = finish(&mut pty, &mut child);
        pty.checked(code == expected, "the exit code");
        pty.checked(
            pty.raw[before..].ends_with(RESTORE),
            "the restore closes the stream",
        );
        pty.cooked_again("the termios is the shell's again");
        let _ = std::fs::remove_dir_all(runtime);
    }
}

/// A second exit signal while the loop is wedged inside a tick:
/// the escape hatch restores and leaves from the signal's own
/// stack, long before the tick would have answered.
#[test]
fn a_second_exit_signal_escapes_a_wedged_session() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("wedge");
    let mut child = pty.spawn("wedge", &runtime);
    the_first_frame(&mut pty);
    // The second tick (a second after the first) is the wedge:
    // wait past it, then knock twice.
    std::thread::sleep(Duration::from_millis(1500));
    let start = Instant::now();
    deliver(child.id(), libc::SIGTERM);
    std::thread::sleep(Duration::from_millis(100));
    deliver(child.id(), libc::SIGTERM);
    let code = finish(&mut pty, &mut child);
    pty.checked(code == 143, "the escape leaves with 143");
    pty.checked(
        start.elapsed() < Duration::from_secs(5),
        "the escape does not wait for the tick",
    );
    pty.checked(pty.raw.ends_with(RESTORE), "the restore closes the stream");
    pty.cooked_again("the termios is the shell's again");
    let _ = std::fs::remove_dir_all(runtime);
}

/// 80x24, then 300 columns by 100 rows, then 20x5: every resize
/// clears and repaints whole, never past the new bounds.
#[test]
fn a_resize_clears_and_repaints_whole() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("resize");
    let mut child = pty.spawn("tui", &runtime);
    the_first_frame(&mut pty);

    let before = pty.raw.len();
    pty.resize(100, 300);
    let cleared = pty.wait_until(&|p: &Pty| p.raw.len() > before && has(&p.raw[before..], CLEAR));
    pty.checked(cleared, "the resize cleared");
    pty.checked(
        pty.raw[before..].starts_with(CLEAR),
        "the clear is the first byte of the resize",
    );
    let grew = pty.wait_until(&|p: &Pty| widest_jump(&p.raw[before..]).0 >= 60);
    pty.checked(grew, "the repaint reaches the new rows");
    pty.checked(
        pty.screen.text().contains("zyclanium"),
        "the header repaints at 100x300",
    );

    let before = pty.raw.len();
    pty.resize(5, 20);
    let shrank = pty.wait_until(&|p: &Pty| widest_jump(&p.raw[before..]).0 == 5);
    pty.checked(shrank, "the repaint reaches the last of the 5 rows");
    pty.checked(
        pty.raw[before..].starts_with(CLEAR),
        "the clear is the first byte of the resize",
    );
    pty.checked(
        widest_jump(&pty.raw[before..]).1 <= 20,
        "no jump past the 20 columns",
    );
    pty.checked(
        pty.screen.text().contains("zyclanium"),
        "the header repaints at 20x5",
    );
    dump_capture("resize-shrink", &pty);

    // The matrix goes back UP: 20x5 -> 80x24 repaints the whole
    // frame again, no ghost rows from the small terminal.
    let before = pty.raw.len();
    pty.resize(24, 80);
    let regrew = pty.wait_until(&|p: &Pty| {
        p.raw.len() > before
            && has(&p.raw[before..], CLEAR)
            && widest_jump(&p.raw[before..]).1 <= 80
    });
    pty.checked(regrew, "the regrowth cleared and stayed in 80 columns");
    pty.checked(
        pty.screen.text().contains("zyclanium"),
        "the header repaints back at 80x24",
    );
    dump_capture("resize-matrix", &pty);
    quit(&mut pty, &mut child);
    pty.checked(
        !pty.screen.out_of_bounds,
        "nothing was painted past the screen",
    );
    dump_capture("resize-full-session", &pty);
    let _ = std::fs::remove_dir_all(runtime);
}

/// One writer per tty: a second session on a held terminal is
/// refused by pid before it touches a byte; the seat frees with
/// the holder.
#[test]
fn a_second_session_on_the_same_tty_is_refused_by_pid() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("lock");
    let mut holder = pty.spawn("hold", &runtime);
    let held = pty.wait_until(&|p: &Pty| has(&p.raw, ENTER));
    pty.checked(held, "the holder entered the terminal");

    let before = pty.raw.len();
    let mut second = pty.spawn("refuse", &runtime);
    let code = finish(&mut pty, &mut second);
    pty.checked(code == 7, "the second session is refused");
    let answer = &pty.raw[before..];
    pty.checked(
        !has(answer, b"\x1b[?1049h"),
        "the refusal touched no terminal byte",
    );
    let refusal = format!(
        "refused: this terminal already has a zyclanium session (pid {})",
        holder.id()
    );
    let said = String::from_utf8_lossy(answer).into_owned();
    pty.checked(
        said.contains(&refusal),
        &format!("the refusal names the holder: {said}"),
    );

    std::fs::write(runtime.join("release"), b"go").expect("the release file");
    let code = finish(&mut pty, &mut holder);
    pty.checked(code == 0, "the holder leaves normally");
    pty.checked(
        pty.raw.ends_with(RESTORE),
        "the holder restored the terminal",
    );

    let mut third = pty.spawn("refuse", &runtime);
    the_first_frame(&mut pty);
    quit(&mut pty, &mut third);
    let _ = std::fs::remove_dir_all(runtime);
}

/// A panic mid-tick restores the terminal first: the panic message
/// lands on the shell's screen, with the cooked termios.
#[test]
fn a_panic_restores_the_terminal() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("panic");
    let mut child = pty.spawn("panic", &runtime);
    let code = finish(&mut pty, &mut child);
    pty.checked(code == 101, "the panic is a failed probe");
    let restored = find(&pty.raw, RESTORE);
    let panicked = find(&pty.raw, b"PROBE-PANIC");
    pty.checked(
        matches!((restored, panicked), (Some(r), Some(p)) if r < p),
        "the restore comes before the panic text",
    );
    pty.checked(!pty.screen.in_alt, "the shell's screen is back");
    pty.checked(
        pty.screen.text().contains("PROBE-PANIC"),
        "the panic lands on the shell's screen",
    );
    pty.cooked_again("the termios is the shell's again");
    let _ = std::fs::remove_dir_all(runtime);
}

/// Ctrl-Z hands the terminal back (cooked, main screen) and stops;
/// the continue takes the terminal again and repaints whole. The
/// session runs as a job behind a session shell: from an orphaned
/// process group the kernel would discard the stop signal, as it
/// does for any direct child of the battery.
#[test]
fn ctrl_z_hands_the_terminal_back_and_the_continue_retakes_it() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("suspend");
    let mut shell = pty.spawn_job("tui", &runtime);
    the_first_frame(&mut pty);
    let job = the_job(&runtime);
    let before = pty.raw.len();
    pty.send(b"\x1a");
    let halted = pty.wait_until(&|_: &Pty| is_stopped(job));
    pty.checked(halted, "the session stopped on Ctrl-Z");
    pty.checked(
        has(&pty.raw[before..], b"\x1b[?1049l"),
        "the alternate screen was left before the stop",
    );
    pty.checked(
        !pty.screen.in_alt,
        "the shell's screen is back while stopped",
    );
    pty.cooked_again("the termios is the shell's while stopped");

    let before = pty.raw.len();
    deliver(job, libc::SIGCONT);
    let retaken = pty.wait_until(&|p: &Pty| {
        has(&p.raw[before..], ENTER) && p.screen.in_alt && p.screen.text().contains("zyclanium")
    });
    pty.checked(retaken, "the continue re-entered and repainted");
    pty.raw_mode("raw mode is back");
    quit(&mut pty, &mut shell);
    let _ = std::fs::remove_dir_all(runtime);
}

/// A key paints the moment it lands - not on the next tick (the
/// tick is a full second away here).
#[test]
fn a_key_paints_immediately() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("keys");
    let mut child = pty.spawn("tui", &runtime);
    the_first_frame(&mut pty);
    pty.checked(
        pty.screen.text().contains("PIDONE-ROOT"),
        "the tree opens at its root",
    );

    let start = Instant::now();
    pty.send(b"\x1b[B");
    let scrolled = pty.wait_until(&|p: &Pty| !p.screen.text().contains("PIDONE-ROOT"));
    pty.checked(scrolled, "arrow-down scrolls the tree");
    pty.checked(
        start.elapsed() < Duration::from_millis(700),
        "the key painted well before the next tick",
    );

    let start = Instant::now();
    pty.send(b"t");
    let recolored = pty.wait_until(&|p: &Pty| p.screen.text().contains("nightrunner"));
    pty.checked(recolored, "t cycles the palette");
    pty.checked(
        start.elapsed() < Duration::from_millis(700),
        "t painted at once",
    );
    quit(&mut pty, &mut child);
    let _ = std::fs::remove_dir_all(runtime);
}

/// A shrinking estate erases its stale rows: tick 1 paints 150
/// long-named children, tick 2 is 3 short ones - nothing of the
/// old rows survives on the real terminal (the row-owned tail
/// law, live on a pty, not just in the unit grid).
#[test]
fn a_shrinking_estate_erases_its_stale_rows() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("shrink");
    let mut child = pty.spawn("shrink", &runtime);
    the_first_frame(&mut pty);
    pty.checked(
        pty.screen.text().contains("proc1-with-a-long-display"),
        "tick 1 paints the long names",
    );
    let gone = pty.wait_until(&|p: &Pty| !p.screen.text().contains("proc1-with"));
    pty.checked(gone, "tick 2 erases every stale row");
    let text = pty.screen.text();
    pty.checked(
        text.contains("s1") && text.contains("s3"),
        "tick 2's children are on the screen",
    );
    quit(&mut pty, &mut child);
    let _ = std::fs::remove_dir_all(runtime);
}

/// The MVP key set's surfaces, live on the pty: f swaps the
/// framework (the orrery's double rule and table ride in over the
/// tree), h opens the help overlay inside the screen, c closes
/// it, and every step paints at once (well before the next tick).
#[test]
fn the_mvp_keys_swap_frameworks_and_drive_the_help_overlay() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("mvpkeys");
    let mut child = pty.spawn("tui", &runtime);
    the_first_frame(&mut pty);
    pty.checked(
        pty.screen.text().contains("PIDONE-ROOT"),
        "the session opens on the oQs tree",
    );

    let start = Instant::now();
    pty.send(b"f");
    let swapped = pty.wait_until(&|p: &Pty| p.screen.text().contains('\u{2550}'));
    pty.checked(swapped, "f wears the orrery's double rule");
    pty.checked(
        start.elapsed() < Duration::from_millis(700),
        "f painted at once",
    );

    let start = Instant::now();
    pty.send(b"h");
    let opened = pty.wait_until(&|p: &Pty| p.screen.text().contains("zyclanium keys"));
    pty.checked(opened, "h opens the help overlay");
    pty.checked(
        start.elapsed() < Duration::from_millis(700),
        "h painted at once",
    );
    pty.checked(
        pty.screen
            .text()
            .contains("read-only: zyclanium never signals a process"),
        "the honesty note rides the overlay",
    );

    pty.send(b"c");
    let closed = pty.wait_until(&|p: &Pty| !p.screen.text().contains("zyclanium keys"));
    pty.checked(closed, "c closes the overlay");
    pty.checked(
        pty.screen.text().contains("PID"),
        "the orrery table is back under the closed overlay",
    );
    quit(&mut pty, &mut child);
    pty.checked(
        !pty.screen.out_of_bounds,
        "nothing was painted past the screen",
    );
    let _ = std::fs::remove_dir_all(runtime);
}

/// The precision lane, live on the pty (night-kafe-1): --precision
/// rides the real loop, and the header answers with the exact
/// counters - the estate's pinned rates byte-exact ("pg 7 pages/s",
/// "io 2097152B/s", never a rounded per-second rate), the mem gauge
/// with the SI byte pair from the REAL /proc/meminfo (the sampler's
/// first read; no delta needed for bytes, so this lands within the
/// first tick). This is the proof the exact-counter header is a
/// rendered truth, not a help-page promise.
#[test]
fn the_precision_lane_paints_exact_counters_live() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("precision");
    let mut child = pty.spawn("tui_precision", &runtime);
    the_first_frame(&mut pty);
    let exact = pty.wait_until(&|p: &Pty| {
        let text = p.screen.text();
        text.contains("pg 7 pages/s") && text.contains("io 2097152B/s")
    });
    pty.checked(
        exact,
        "the exact rates ride the header (never a rounded rate)",
    );
    let mem_pair = pty
        .wait_until(&|p: &Pty| p.screen.text().contains("MEM ") && p.screen.text().contains("B/"));
    pty.checked(
        mem_pair,
        "the mem gauge wears the real /proc SI byte pair (used/total)",
    );
    quit(&mut pty, &mut child);
    pty.checked(
        !pty.screen.out_of_bounds,
        "nothing was painted past the screen",
    );
    let _ = std::fs::remove_dir_all(runtime);
}

/// The fifth framework (tubruk, night-kafe-1), live on the pty: f
/// cycled four times wears oQs-2 - the btop-style head (the
/// per-core pipe gauges, the mem/swap bars, the tasks/load/uptime
/// band) over the SAME hadal tree (only the head differs, the
/// owner's law). The core gauges need the sampler's interval, so
/// the grid assertion rides the second tick's frame.
#[test]
fn the_fifth_framework_wears_the_tubruk_gauge_stack() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("tubruk");
    let mut child = pty.spawn("tui", &runtime);
    the_first_frame(&mut pty);
    // oQs -> spaceship -> focus -> cyberblade -> oQs-2 (the f law).
    for _ in 0..4 {
        pty.send(b"f");
    }
    let swapped = pty.wait_until(&|p: &Pty| {
        let text = p.screen.text();
        text.contains("Mem[")
            && text.contains("Swp[")
            && text.contains("Tasks:")
            && text.contains("Load average:")
            && text.contains("Uptime:")
    });
    pty.checked(
        swapped,
        "f x4 wears the tubruk stack: bars + the tasks/load/uptime band",
    );
    pty.checked(
        pty.screen.text().contains("PIDONE-ROOT"),
        "the oQs tree rides under the gauge stack, unchanged",
    );
    let gauged = pty.wait_until(&|p: &Pty| p.screen.text().contains("0["));
    pty.checked(
        gauged,
        "the live per-core gauges paint once the sampler has an interval",
    );
    pty.checked(
        !pty.screen.out_of_bounds,
        "nothing was painted past the screen",
    );
    quit(&mut pty, &mut child);
    let _ = std::fs::remove_dir_all(runtime);
}
