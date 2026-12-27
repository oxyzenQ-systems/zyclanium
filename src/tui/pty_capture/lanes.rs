// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The capture battery's night-kafe lanes (tests only; split from
//! pty_capture.rs under the size-cap law - a pure move, no
//! assertion changed): the --precision lane and the fifth
//! framework, each the real session loop proven on a pty.

use super::harness::{Pty, opened, quit, the_first_frame};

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

/// The precision lane at a longer cadence, live on the pty
/// (night-caffeine-1): the same real loop with a three-second tick
/// (--realtime 3's seat) prints the tick's exact count and NAMES
/// its window - "pg 7 pages/3s", "io 2097152B/3s" - never a
/// per-second unit over a three-second total.
#[test]
fn the_precision_lane_names_a_slow_cadences_window_live() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("precision-slow");
    let mut child = pty.spawn("tui_precision_slow", &runtime);
    the_first_frame(&mut pty);
    let named = pty.wait_until(&|p: &Pty| {
        let text = p.screen.text();
        text.contains("pg 7 pages/3s") && text.contains("io 2097152B/3s")
    });
    pty.checked(named, "the three-second tick names its window");
    pty.checked(
        !pty.screen.text().contains("pages/s"),
        "no per-second unit over a three-second total",
    );
    quit(&mut pty, &mut child);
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
