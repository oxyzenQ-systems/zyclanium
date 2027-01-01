// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The oQs-cosmic deck's own tests (night-cybermaster-1, the
//! owner's order and the adaptive laws): the cpu line and the
//! thread grid on top, the memory and swap decks under them, the
//! rates last; every row flush with the terminal's right edge;
//! the grid folding on a short terminal.

use super::{host, st, ticks};
use crate::tui::cosmic::headers::cosmic::cosmic;
use crate::tui::line::text_width;
use crate::tui::stats::SwapKind;

/// A terminal well above the medium reference: the height law
/// never folds anything here.
const TALL: usize = 40;

/// Sixteen cores: the owner's host shape.
fn sixteen() -> Vec<f64> {
    (0..16).map(|i| (i * 6) as f64).collect()
}

/// oQs-cosmic: the luxury deck - the title with the uptime, the
/// cpu line with the thread count, the per-thread pipe grid, the
/// memory and swap decks in SI (used / total, the free remainder,
/// the share, the swap kinds), the rates.
#[test]
fn cosmic_wears_the_deck() {
    let mut h = host();
    h.cores = 6;
    h.per_core = vec![50.0, 0.0, 25.0, 75.0, 100.0, 12.5];
    h.swap_kinds = vec![SwapKind::Zram];
    let lines = cosmic(
        "zyclanium - oQs",
        &h,
        &ticks(),
        1.0,
        120,
        TALL,
        &st(),
        false,
    );
    assert_eq!(
        lines.len(),
        7,
        "title + cpu + one grid row (six columns) + the breathing gap + 2 decks + rates"
    );
    let title = lines[0].text();
    assert!(title.starts_with("zyclanium - oQs"), "{title:?}");
    assert!(
        title.trim_end().ends_with("up 2 days, 07:36:34"),
        "the uptime rides the title's right edge: {title:?}"
    );
    let cpu = lines[1].text();
    assert!(
        cpu.contains("cpu 23% · threads 6 · load 0.42 0.31 0.28 · rq 2/8"),
        "{cpu:?}"
    );
    // The grid sits under the cpu line: six threads, one row, the
    // kernel's order left to right, the cells grown by the slack.
    let grid = lines[2].text();
    assert!(grid.starts_with("  0["), "{grid:?}");
    for (idx, pct) in [
        (0, "50%"),
        (1, "0%"),
        (2, "25%"),
        (3, "75%"),
        (4, "100%"),
        (5, "12%"),
    ] {
        assert!(
            grid.contains(&format!(" {idx:>2}[")),
            "thread {idx} rides: {grid:?}"
        );
        assert!(grid.contains(pct), "thread {idx} at {pct}: {grid:?}");
    }
    assert_eq!(
        text_width(&grid),
        120,
        "the grid ends flush with the right edge"
    );
    // The breathing gap (night-cybermaster-5): one blank row parts
    // the grid from the decks on a screen with room.
    assert!(
        lines[3].text().is_empty(),
        "the gap row: {:?}",
        lines[3].text()
    );
    assert_eq!(lines[3].width(), 0, "the gap carries no cells");
    let mem = lines[4].text();
    assert!(mem.starts_with("Mem  ["), "{mem:?}");
    assert!(
        mem.contains("] 2.3GB/4.0GB free 1.7GB  41%"),
        "the SI pair, the free remainder, the share: {mem:?}"
    );
    assert_eq!(text_width(&mem), 120, "the bar takes the row's slack");
    let swp = lines[5].text();
    assert!(swp.starts_with("Swap ["), "{swp:?}");
    assert!(
        swp.contains("500.0MB/4.0GB free 3.5GB  12% zram"),
        "the swap deck names its backing kind: {swp:?}"
    );
    assert_eq!(text_width(&swp), 120, "flush too");
    let rates = lines[6].text();
    assert!(
        rates.contains("pg 3/s · io 3.4MB/s · loss drop=0 evict=0 overflow=0"),
        "{rates:?}"
    );
    assert!(
        !rates.contains("up "),
        "the uptime rides the title once: {rates:?}"
    );
}

/// The cosmic precision law: the one-decimal thread percents, the
/// exact rates naming their window, the one-decimal shares.
#[test]
fn cosmic_precision_carries_the_exact_counters() {
    let mut h = host();
    h.per_core = vec![50.0, 0.0];
    let lines = cosmic("zyclanium", &h, &ticks(), 1.0, 160, TALL, &st(), true);
    let grid = lines[2].text();
    assert!(grid.contains("  0["), "{grid:?}");
    assert!(grid.contains("]  50.0%"), "{grid:?}");
    let mem = lines[4].text();
    assert!(mem.contains("2.3GB/4.0GB"), "{mem:?}");
    assert!(mem.ends_with(" 41.0%"), "the one-decimal share: {mem:?}");
    let rates = lines[6].text();
    assert!(rates.contains("pg 3 pages/s"), "{rates:?}");
    assert!(rates.contains("io 3.4MB/s"), "the SI byte rate: {rates:?}");
}

/// A host with no swap wears the honest dash on the swap deck on
/// both lanes (the sampler answers swap_pct None there): never a
/// fabricated 0B / 0B - the same dash hadal wears.
#[test]
fn cosmic_dashes_a_host_without_swap() {
    let mut h = host();
    h.swap_pct = None;
    h.swap_bytes = Some((0, 0));
    for precision in [false, true] {
        let lines = cosmic("zyclanium", &h, &ticks(), 1.0, 160, TALL, &st(), precision);
        let swp = lines[5].text();
        assert_eq!(swp, "Swap -", "the honest dash: {swp:?}");
        assert!(!swp.contains("0B"), "no fabricated 0B/0B: {swp:?}");
    }
}

/// The deck's width ladder: the swap kinds drop first, then the
/// free remainder, then the bar shrinks to its floor, then the bare
/// pair - a value is never truncated, and no row ever overflows.
#[test]
fn cosmic_deck_drops_kinds_then_free_then_shrinks_by_width() {
    let mut h = host();
    h.swap_kinds = vec![SwapKind::Zram, SwapKind::Partition];
    let wide = cosmic("zyclanium", &h, &ticks(), 1.0, 120, TALL, &st(), false);
    assert!(
        wide[5].text().contains(" free 3.5GB  12% zram+partition"),
        "{:?}",
        wide[5].text()
    );
    // 60 columns: the bar at its floor still carries both pieces.
    let floored = cosmic("zyclanium", &h, &ticks(), 1.0, 60, TALL, &st(), false);
    assert!(
        floored[5].text().contains("zram+partition"),
        "{:?}",
        floored[5].text()
    );
    assert!(
        floored[5].text().contains(" free 3.5GB"),
        "{:?}",
        floored[5].text()
    );
    let kinds_dropped = cosmic("zyclanium", &h, &ticks(), 1.0, 50, TALL, &st(), false);
    let swp = kinds_dropped[5].text();
    assert!(!swp.contains("zram"), "the kinds drop first: {swp:?}");
    assert!(swp.contains(" free 3.5GB  12%"), "{swp:?}");
    let free_dropped = cosmic("zyclanium", &h, &ticks(), 1.0, 40, TALL, &st(), false);
    let swp = free_dropped[5].text();
    assert!(
        !swp.contains(" free "),
        "the free remainder drops next: {swp:?}"
    );
    assert!(swp.contains("500.0MB/4.0GB  12%"), "{swp:?}");
    let bare = cosmic("zyclanium", &h, &ticks(), 1.0, 30, TALL, &st(), false);
    let swp = bare[5].text();
    assert!(
        !swp.contains('['),
        "the narrowest honest shape: the bare pair: {swp:?}"
    );
    assert!(swp.contains("500.0MB/4.0GB"), "{swp:?}");
    for cols in [24usize, 30, 40, 45, 50, 60, 80, 120, 300] {
        for line in cosmic("zyclanium", &h, &ticks(), 1.0, cols, TALL, &st(), false) {
            assert!(line.width() <= cols, "{cols}: {:?}", line.text());
        }
    }
}

/// The width law (the owner's: the grid never leaves a gap at the
/// right border while the left cells sit near the left one): with
/// no slack the cells stay eighteen wide and the leftover is
/// shared between the columns; with slack every gauge grows; a
/// full row always ends on the terminal's right edge.
#[test]
fn cosmic_grid_fills_the_width_at_every_size() {
    let mut h = host();
    h.per_core = vec![50.0; 4];
    // 74 columns, four columns of one row: 72 cells of grid, the
    // two spare cells ride the gaps (the first gap is wider).
    let tight = cosmic("zyclanium", &h, &ticks(), 1.0, 74, TALL, &st(), false);
    let grid = tight[2].text();
    assert!(
        grid.starts_with("  0[|||···]    50%"),
        "the eighteen-wide cell: {grid:?}"
    );
    assert_eq!(text_width(&grid), 74, "flush right: {grid:?}");
    // 120 columns: the slack (48 cells) grows every gauge by twelve.
    let wide = cosmic("zyclanium", &h, &ticks(), 1.0, 120, TALL, &st(), false);
    let grid = wide[2].text();
    assert!(
        grid.starts_with("  0[|||||||||·········]"),
        "the grown gauge (18 pipes, half full): {grid:?}"
    );
    assert_eq!(text_width(&grid), 120, "flush right: {grid:?}");
    // Sixteen cores across the resize matrix: every full grid row
    // ends on the right edge, nothing overflows.
    h.per_core = sixteen();
    // The same sixteen on a short terminal: the room cannot carry
    // sixteen rows, the summary answers, honestly.
    let short = cosmic("zyclanium", &h, &ticks(), 1.0, 24, 20, &st(), false);
    assert!(
        short[2].text().starts_with("threads 16 hot 90% "),
        "{:?}",
        short[2].text()
    );
    for cols in [24usize, 36, 54, 72, 80, 100, 120, 160, 200, 300] {
        let lines = cosmic("zyclanium", &h, &ticks(), 1.0, cols, TALL, &st(), false);
        let first = lines[2].text();
        assert!(
            text_width(&first) <= cols,
            "{cols}: the first grid row overflows: {first:?}"
        );
        if cols >= 36 {
            assert!(
                first.starts_with("  0["),
                "{cols}: the grid rides: {first:?}"
            );
            assert_eq!(
                text_width(&first),
                cols,
                "{cols}: the first grid row is flush right"
            );
        } else {
            // One column of sixteen rows: on a tall terminal the
            // adaptive height law affords all sixteen (no hardcoded
            // cap - night-cybermaster-5); the grid rides.
            assert!(first.starts_with("  0["), "{cols}: {first:?}");
        }
        for line in &lines {
            assert!(line.width() <= cols, "{cols}: {:?}", line.text());
        }
    }
}

/// The height law: a short terminal folds the grid to the one-line
/// summary, a shorter one drops it (the tree keeps its rows); a
/// tall one paints every row.
#[test]
fn cosmic_folds_the_grid_on_a_short_terminal() {
    let mut h = host();
    h.cores = 16;
    h.per_core = sixteen();
    let tall = cosmic("zyclanium", &h, &ticks(), 1.0, 80, TALL, &st(), false);
    assert_eq!(
        tall.len(),
        10,
        "title + cpu + four grid rows + the breathing gap + 2 decks + rates"
    );
    let short = cosmic("zyclanium", &h, &ticks(), 1.0, 80, 12, &st(), false);
    assert_eq!(
        short.len(),
        7,
        "title + cpu + the summary + the gap (three spare rows afford it) + 2 decks + rates"
    );
    let summary = short[2].text();
    assert!(summary.starts_with("threads 16 hot 90% "), "{summary:?}");
    assert!(summary.contains('\u{25b0}'), "the micro-bar rides");
    let tiny = cosmic("zyclanium", &h, &ticks(), 1.0, 80, 8, &st(), false);
    assert_eq!(tiny.len(), 5, "no grid row at all: the tree keeps its rows");
    assert!(
        tiny[1].text().contains("threads 16"),
        "{:?}",
        tiny[1].text()
    );
    assert!(tiny[2].text().starts_with("Mem"), "{:?}", tiny[2].text());
}

/// The first sample (no interval yet) dashes the thread grid; the
/// cpu line and the decks still ride around it.
#[test]
fn cosmic_first_sample_dashes_the_grid() {
    let lines = cosmic("zyclanium", &host(), &ticks(), 1.0, 120, TALL, &st(), false);
    assert_eq!(lines[2].text(), "threads -", "the honest dash");
    assert!(
        lines[4].text().starts_with("Mem  ["),
        "the deck rides past the gap"
    );
    assert_eq!(
        lines.len(),
        7,
        "title + cpu + the dash + the gap + 2 decks + rates"
    );
}

/// The grid sizes itself to the terminal (night-cybermaster-5, the
/// owner's adaptive law - no hardcoded row cap): 33 threads at 80
/// columns need nine rows; a tall terminal paints all nine, a short
/// one folds them to the count, the hottest, the average micro-bar.
#[test]
fn cosmic_sizes_the_grid_to_the_terminal() {
    let mut h = host();
    h.cores = 33;
    h.per_core = vec![50.0; 33];
    let tall = cosmic("zyclanium", &h, &ticks(), 1.0, 80, TALL, &st(), false);
    assert_eq!(
        tall.len(),
        15,
        "title + cpu + nine grid rows + the breathing gap + 2 decks + rates"
    );
    assert!(tall[2].text().starts_with("  0["), "{:?}", tall[2].text());
    // Column-major: the last row opens on thread 8; thread 32 (the
    // last) rides the fourth column of row five.
    assert!(tall[10].text().starts_with("  8["), "{:?}", tall[10].text());
    assert!(tall[7].text().contains(" 32["), "{:?}", tall[7].text());
    assert!(tall[11].text().is_empty(), "the gap: {:?}", tall[11].text());
    let short = cosmic("zyclanium", &h, &ticks(), 1.0, 80, 14, &st(), false);
    assert_eq!(
        short.len(),
        7,
        "title + cpu + the summary + the gap + 2 decks + rates"
    );
    let summary = short[2].text();
    assert!(summary.starts_with("threads 33 hot 50% "), "{summary:?}");
    assert!(summary.contains('\u{25b0}'), "the micro-bar rides");
    assert!(summary.contains('\u{25b1}'));
}

/// Under 24 columns the deck degrades to the compact metric line
/// (the resize law).
#[test]
fn cosmic_degrades_below_twenty_four_columns() {
    let narrow = cosmic("zyclanium", &host(), &ticks(), 1.0, 20, TALL, &st(), false);
    assert_eq!(narrow.len(), 1, "the compact line");
    assert!(
        narrow[0].text().contains("cpu 23%"),
        "{:?}",
        narrow[0].text()
    );
}

/// The uptime rides the title row while the width carries both,
/// else its own stacked line under the rates - never a clipped
/// clock, never a second copy on another row.
#[test]
fn cosmic_moves_the_uptime_by_width() {
    let h = host();
    let title_row = cosmic("zyclanium", &h, &ticks(), 1.0, 120, TALL, &st(), false);
    assert!(title_row[0].text().contains("up 2 days, 07:36:34"));
    assert!(!title_row[6].text().contains("up "));
    assert_eq!(title_row.len(), 7);
    // 28 columns: the title cannot carry the uptime whole (9 + 19
    // + 2), so it stacks on its own line under the rates.
    let stacked = cosmic("zyclanium", &h, &ticks(), 1.0, 28, TALL, &st(), false);
    assert!(!stacked[0].text().contains("up "));
    assert!(!stacked[6].text().contains("up "));
    assert_eq!(stacked.len(), 8);
    assert!(
        stacked[7].text().contains("up 2 days, 07:36:34"),
        "{:?}",
        stacked[7].text()
    );
    for line in &stacked {
        assert!(line.width() <= 28, "{:?}", line.text());
    }
}

/// The uptime clock: whole days and the clock over a day, the plain
/// clock under it, the singular day.
#[test]
fn cosmics_uptime_clock_writes_the_days_and_clock_shape() {
    let mut h = host();
    h.uptime_secs = Some(86_401);
    let lines = cosmic("zyclanium", &h, &ticks(), 1.0, 120, TALL, &st(), false);
    assert!(
        lines
            .iter()
            .any(|l| l.text().contains("up 1 day, 00:00:01")),
        "the singular day"
    );
    h.uptime_secs = Some(27_394);
    let lines = cosmic("zyclanium", &h, &ticks(), 1.0, 120, TALL, &st(), false);
    assert!(
        lines.iter().any(|l| l.text().contains("up 07:36:34")),
        "under a day: the clock alone"
    );
}

/// The style of the cells spelling `needle` on a line (None when
/// the line does not carry it).
fn style_of(line: &crate::tui::line::Line, needle: &str) -> Option<u8> {
    let cells = line.cells();
    let chars: Vec<char> = needle.chars().collect();
    cells
        .windows(chars.len())
        .find(|w| w.iter().map(|(c, _)| *c).collect::<Vec<_>>() == chars)
        .map(|w| w[0].1)
}

/// The dynamic ambient (the owner's law): the tick a core spikes
/// hard, its value ALONE wears the burst color - red when the
/// burst lands extreme, yellow when it lands hot - while a core
/// that is merely hot keeps the theme's accent and the palette
/// itself never moves; the aggregate cpu share wears its own
/// verdict the same way.
#[test]
fn a_bursting_core_wears_the_burst_color_alone() {
    let mut grid = crate::tui::render::DiffGrid::new(24, 80);
    let st = crate::tui::cosmic::apply(&mut grid, "netrunner", true);
    let mut h = host();
    h.cores = 3;
    h.cpu_pct = Some(95.0);
    h.per_core = vec![95.0, 85.0, 60.0];
    h.cpu_burst = crate::tui::burst::Burst::Hot;
    h.per_core_burst = vec![
        crate::tui::burst::Burst::Hot,
        crate::tui::burst::Burst::None,
        crate::tui::burst::Burst::Warn,
    ];
    let lines = cosmic("zyclanium", &h, &ticks(), 1.0, 80, TALL, &st, false);
    let grid_row = &lines[2];
    assert_eq!(
        style_of(grid_row, "95%"),
        Some(st.burst_hot),
        "the extreme burst wears red: {:?}",
        grid_row.text()
    );
    assert_eq!(
        style_of(grid_row, "85%"),
        Some(st.accent),
        "hot without a new rise keeps the theme: {:?}",
        grid_row.text()
    );
    assert_eq!(
        style_of(grid_row, "60%"),
        Some(st.burst_warn),
        "a burst landing hot (15 to 60 in one tick) wears yellow: {:?}",
        grid_row.text()
    );
    assert_eq!(
        style_of(&lines[1], "95%"),
        Some(st.burst_hot),
        "the aggregate share wears its own verdict: {:?}",
        lines[1].text()
    );
    // The palette never moved: the accent is netrunner's ramp, the
    // burst colors are the owner's semantic tiers through the one
    // paint's shape.
    let ramp = crate::theme::colors::ramp("netrunner").unwrap();
    assert_eq!(grid.style_at(st.accent), ramp[0]);
    assert!(grid.style_at(st.burst_hot).contains("255;90;90"));
    assert!(grid.style_at(st.burst_warn).contains("255;235;60"));
    assert!(grid.style_at(st.burst_hot).starts_with("\x1b[38;2;"));
}
