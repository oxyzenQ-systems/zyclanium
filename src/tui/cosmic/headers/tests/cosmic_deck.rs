// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The oQs-cosmic deck's own tests (split from the parent under
//! the size-cap law: a pure move, no assertion changed).

use super::{host, st, ticks};
use crate::tui::cosmic::headers::cosmic::cosmic;
use crate::tui::stats::SwapKind;

/// oQs-cosmic: the luxury deck - the title with the uptime, the
/// memory and swap decks in SI (used / total, the free remainder,
/// the share, the swap kinds), the cpu line with the thread count,
/// the per-thread pipe grid (column-major, htop's shape), the rates.
#[test]
fn cosmic_wears_the_deck() {
    let mut h = host();
    h.cores = 6;
    h.per_core = vec![50.0, 0.0, 25.0, 75.0, 100.0, 12.5];
    h.swap_kinds = vec![SwapKind::Zram];
    let lines = cosmic("zyclanium - oQs", &h, &ticks(), 1.0, 120, &st(), false);
    assert_eq!(
        lines.len(),
        8,
        "title + 2 decks + cpu + 3 grid rows + rates"
    );
    let title = lines[0].text();
    assert!(title.starts_with("zyclanium - oQs"), "{title:?}");
    assert!(
        title.trim_end().ends_with("up 2 days, 07:36:34"),
        "the uptime rides the title's right edge: {title:?}"
    );
    let mem = lines[1].text();
    assert!(mem.starts_with("Mem  ["), "{mem:?}");
    assert!(
        mem.contains("] 2.3GB/4.0GB free 1.7GB  41%"),
        "the SI pair, the free remainder, the share: {mem:?}"
    );
    let swp = lines[2].text();
    assert!(swp.starts_with("Swap ["), "{swp:?}");
    assert!(
        swp.contains("500.0MB/4.0GB free 3.5GB  12% zram"),
        "the swap deck names its backing kind: {swp:?}"
    );
    let cpu = lines[3].text();
    assert!(
        cpu.contains("cpu 23% · threads 6 · load 0.42 0.31 0.28 · rq 2/8"),
        "{cpu:?}"
    );
    // Six threads, two columns of three (htop's column-of-four law).
    let zero = lines[4].text();
    assert!(zero.contains("  0[|||···]    50%"), "{zero:?}");
    assert!(zero.contains("  3[|||||·]    75%"), "{zero:?}");
    let one = lines[5].text();
    assert!(one.contains("  1[······]     0%"), "{one:?}");
    assert!(one.contains("  4[||||||]   100%"), "{one:?}");
    let two = lines[6].text();
    assert!(two.contains("  2[||····]    25%"), "{two:?}");
    assert!(two.contains("  5[|·····]    12%"), "{two:?}");
    let rates = lines[7].text();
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
    let lines = cosmic("zyclanium", &h, &ticks(), 1.0, 160, &st(), true);
    let zero = lines[4].text();
    assert!(zero.contains("  0[|||···]  50.0%"), "{zero:?}");
    let mem = lines[1].text();
    assert!(mem.contains("2.3GB/4.0GB"), "{mem:?}");
    assert!(mem.ends_with(" 41.0%"), "the one-decimal share: {mem:?}");
    let rates = lines[6].text();
    assert!(rates.contains("pg 3 pages/s"), "{rates:?}");
    assert!(rates.contains("io 3400000B/s"), "{rates:?}");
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
        let lines = cosmic("zyclanium", &h, &ticks(), 1.0, 160, &st(), precision);
        let swp = lines[2].text();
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
    let wide = cosmic("zyclanium", &h, &ticks(), 1.0, 120, &st(), false);
    assert!(
        wide[2].text().contains(" free 3.5GB  12% zram+partition"),
        "{:?}",
        wide[2].text()
    );
    let kinds_dropped = cosmic("zyclanium", &h, &ticks(), 1.0, 60, &st(), false);
    let swp = kinds_dropped[2].text();
    assert!(!swp.contains("zram"), "the kinds drop first: {swp:?}");
    assert!(swp.contains(" free 3.5GB  12%"), "{swp:?}");
    let free_dropped = cosmic("zyclanium", &h, &ticks(), 1.0, 45, &st(), false);
    let swp = free_dropped[2].text();
    assert!(
        !swp.contains(" free "),
        "the free remainder drops next: {swp:?}"
    );
    assert!(swp.contains("500.0MB/4.0GB  12%"), "{swp:?}");
    let bare = cosmic("zyclanium", &h, &ticks(), 1.0, 30, &st(), false);
    let swp = bare[2].text();
    assert!(
        !swp.contains('['),
        "the narrowest honest shape: the bare pair: {swp:?}"
    );
    assert!(swp.contains("500.0MB/4.0GB"), "{swp:?}");
    for cols in [24usize, 30, 40, 45, 60, 80, 120, 300] {
        for line in cosmic("zyclanium", &h, &ticks(), 1.0, cols, &st(), false) {
            assert!(line.width() <= cols, "{cols}: {:?}", line.text());
        }
    }
}

/// The first sample (no interval yet) dashes the thread grid; the
/// decks and the cpu line still ride under it.
#[test]
fn cosmic_first_sample_dashes_the_grid() {
    let lines = cosmic("zyclanium", &host(), &ticks(), 1.0, 120, &st(), false);
    assert_eq!(lines[4].text(), "threads -", "the honest dash");
    assert!(lines[1].text().starts_with("Mem  ["), "the deck rides");
    assert_eq!(lines.len(), 6, "title + 2 decks + cpu + the dash + rates");
}

/// Past the row cap (32+ threads at 80 columns) the grid collapses
/// to the count, the hottest, the average micro-bar.
#[test]
fn cosmic_collapses_the_huge_thread_counts() {
    let mut h = host();
    h.cores = 33;
    h.per_core = vec![50.0; 33];
    let lines = cosmic("zyclanium", &h, &ticks(), 1.0, 80, &st(), false);
    assert_eq!(
        lines.len(),
        6,
        "title + 2 decks + cpu + the summary + rates"
    );
    let summary = lines[4].text();
    assert!(summary.starts_with("threads 33 hot 50% "), "{summary:?}");
    assert!(summary.contains('\u{25b0}'), "the micro-bar rides");
    assert!(summary.contains('\u{25b1}'));
}

/// Under 24 columns the deck degrades to the compact metric line
/// (the resize law).
#[test]
fn cosmic_degrades_below_twenty_four_columns() {
    let narrow = cosmic("zyclanium", &host(), &ticks(), 1.0, 20, &st(), false);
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
    let title_row = cosmic("zyclanium", &h, &ticks(), 1.0, 120, &st(), false);
    assert!(title_row[0].text().contains("up 2 days, 07:36:34"));
    assert!(!title_row[5].text().contains("up "));
    assert_eq!(title_row.len(), 6);
    // 28 columns: the title cannot carry the uptime whole (9 + 19
    // + 2), so it stacks on its own line under the rates.
    let stacked = cosmic("zyclanium", &h, &ticks(), 1.0, 28, &st(), false);
    assert!(!stacked[0].text().contains("up "));
    assert!(!stacked[5].text().contains("up "));
    assert_eq!(stacked.len(), 7);
    assert!(
        stacked[6].text().contains("up 2 days, 07:36:34"),
        "{:?}",
        stacked[6].text()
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
    let lines = cosmic("zyclanium", &h, &ticks(), 1.0, 120, &st(), false);
    assert!(
        lines
            .iter()
            .any(|l| l.text().contains("up 1 day, 00:00:01")),
        "the singular day"
    );
    h.uptime_secs = Some(27_394);
    let lines = cosmic("zyclanium", &h, &ticks(), 1.0, 120, &st(), false);
    assert!(
        lines.iter().any(|l| l.text().contains("up 07:36:34")),
        "under a day: the clock alone"
    );
}
