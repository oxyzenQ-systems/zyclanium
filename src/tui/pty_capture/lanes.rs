// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The capture battery's night-kafe lanes (tests only; split from
//! pty_capture.rs under the size-cap law - a pure move, no
//! assertion changed): the --precision lane and the fifth
//! framework, each the real session loop proven on a pty.

use std::time::{Duration, Instant};

use super::harness::{Pty, opened, quit, the_first_frame};

/// True once a mem gauge's own line wears an SI byte pair
/// (used/total), whatever the head's spelling (MEM, mem, Mem[). The
/// check is line-bound on purpose: the whole screen's text also
/// carries the rates row, whose "2.1MB/s" (the SI form of 2097152
/// under --precision) satisfied the older whole-screen check with
/// no mem pair on the gauge at all (a false positive,
/// night-caffeine-1). The pair is the first slash token behind the
/// label, both halves byte units - "MB/s" is a rate, never a pair.
fn mem_pair_line(text: &str) -> bool {
    text.lines().any(|line| {
        ["MEM ", "mem ", "Mem  "].iter().any(|label| {
            line.split_once(label).is_some_and(|(_, tail)| {
                tail.split_whitespace()
                    .find_map(|token| token.split_once('/'))
                    .is_some_and(|(used, total)| used.ends_with('B') && total.ends_with('B'))
            })
        })
    })
}

/// The precision lane, live on the pty (night-kafe-1): --precision
/// rides the real loop, and the header answers with the exact
/// counters - the estate's pinned rates byte-exact ("pg 7 pages/s",
/// "io 2.1MB/s" - the tick's byte count in SI, never a rounded
/// per-second rate), the mem gauge
/// with the SI byte pair from the REAL /proc/meminfo (the sampler's
/// first read rides frame 0; no delta is needed for bytes). This is
/// the proof the exact-counter header is a rendered truth, not a
/// help-page promise.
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
        text.contains("pg 7 pages/s") && text.contains("io 2.1MB/s")
    });
    pty.checked(
        exact,
        "the exact rates ride the header (never a rounded rate)",
    );
    let mem_pair = pty.wait_until(&|p: &Pty| mem_pair_line(&p.screen.text()));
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

/// Frame 0 opens on the host's REAL no-interval gauges
/// (night-caffeine-1): the sampler's first read precedes the first
/// frame, so the mem SI pair is on screen at the first frame, not a
/// tick later. The three-second cadence makes the law sharp: the
/// pair lands within a second, two full seconds before the first
/// tick could paint it (the old loop sampled at the first tick, so
/// a --realtime N session opened with N seconds of dashes).
#[test]
fn the_first_frame_opens_on_the_hosts_real_gauges() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("frame0-host");
    let mut child = pty.spawn("tui_precision_slow", &runtime);
    let start = Instant::now();
    the_first_frame(&mut pty);
    let paired = pty.wait_until(&|p: &Pty| mem_pair_line(&p.screen.text()));
    pty.checked(paired, "the mem gauge wears the real /proc SI byte pair");
    pty.checked(
        start.elapsed() < Duration::from_secs(1),
        "the pair rides frame 0, never the first tick",
    );
    quit(&mut pty, &mut child);
    let _ = std::fs::remove_dir_all(runtime);
}

/// The precision lane at a longer cadence, live on the pty
/// (night-caffeine-1): the same real loop with a three-second tick
/// (--realtime 3's seat) prints the tick's exact count and NAMES
/// its window - "pg 7 pages/3s", "io 2.1MB/3s" - never a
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
        text.contains("pg 7 pages/3s") && text.contains("io 2.1MB/3s")
    });
    pty.checked(named, "the three-second tick names its window");
    pty.checked(
        !pty.screen.text().contains("pages/s"),
        "no per-second unit over a three-second total",
    );
    quit(&mut pty, &mut child);
    let _ = std::fs::remove_dir_all(runtime);
}

/// True once the screen rows wear one framework's own head shape
/// (the precision tour's landing check: every head's first rows
/// are its own).
fn head_landed(framework: &str, lines: &[&str]) -> bool {
    let row = |i: usize| lines.get(i).copied().unwrap_or("");
    match framework {
        "oQs" => row(0).starts_with("zyclanium - oQs") && row(1).starts_with("pg "),
        "spaceship" => row(4).starts_with('\u{2550}'),
        "focus" => row(0).starts_with("zyclanium - oQs") && row(1).starts_with("cpu "),
        "cyberblade" => row(0).contains("cpu ") && row(1).contains("PIDONE-ROOT"),
        _ => lines.iter().any(|line| line.starts_with("Mem  ")),
    }
}

/// The precision lane reaches every framework, live on the pty
/// (night-caffeine-1): f walks the five heads under --precision and
/// each one wears the SI byte pair from the REAL /proc/meminfo on
/// its own mem gauge (focus used to ignore the flag whole - a silent
/// no-op; the lane is every head's now).
#[test]
fn the_precision_lane_rides_every_framework_live() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("precision-tour");
    let mut child = pty.spawn("tui_precision", &runtime);
    the_first_frame(&mut pty);
    for framework in ["oQs", "spaceship", "focus", "cyberblade", "oQs-cosmic"] {
        let landed = pty.wait_until(&|p: &Pty| {
            let text = p.screen.text();
            let lines: Vec<&str> = text.lines().collect();
            head_landed(framework, &lines)
        });
        pty.checked(
            landed,
            &format!("{framework}'s head lands under --precision"),
        );
        let paired = pty.wait_until(&|p: &Pty| mem_pair_line(&p.screen.text()));
        pty.checked(
            paired,
            &format!("{framework} wears the real /proc SI byte pair"),
        );
        pty.send(b"f");
    }
    pty.checked(
        !pty.screen.out_of_bounds,
        "nothing was painted past the screen",
    );
    quit(&mut pty, &mut child);
    let _ = std::fs::remove_dir_all(runtime);
}

/// The fifth framework (cosmic, night-cybermaster-1), live on the
/// pty: f cycled four times wears oQs-cosmic - the luxury deck (the
/// memory and swap decks in SI, the cpu line with the thread count,
/// the uptime) over the SAME hadal tree (only the head differs, the
/// owner's law). The thread gauges need the sampler's interval, so
/// the grid assertion rides the second tick's frame.
#[test]
fn the_fifth_framework_wears_the_cosmic_deck() {
    if cfg!(miri) {
        return;
    }
    let (mut pty, runtime) = opened("cosmic");
    let mut child = pty.spawn("tui", &runtime);
    the_first_frame(&mut pty);
    // oQs -> spaceship -> focus -> cyberblade -> oQs-cosmic (the f law).
    for _ in 0..4 {
        pty.send(b"f");
    }
    let swapped = pty.wait_until(&|p: &Pty| {
        let text = p.screen.text();
        text.contains("Mem  [")
            && text.contains("Swap ")
            && text.contains("threads ")
            && text.contains("cpu ")
            && text.contains("up ")
    });
    pty.checked(
        swapped,
        "f x4 wears the cosmic deck: the SI decks + the cpu line + the uptime",
    );
    pty.checked(
        pty.screen.text().contains("PIDONE-ROOT"),
        "the oQs tree rides under the cosmic deck, unchanged",
    );
    let gauged = pty.wait_until(&|p: &Pty| p.screen.text().contains("0["));
    pty.checked(
        gauged,
        "the live per-thread gauges paint once the sampler has an interval",
    );
    pty.checked(
        !pty.screen.out_of_bounds,
        "nothing was painted past the screen",
    );
    quit(&mut pty, &mut child);
    let _ = std::fs::remove_dir_all(runtime);
}
