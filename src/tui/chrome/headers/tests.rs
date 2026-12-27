// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The header builders' tests (split from headers.rs under
//! the size-cap law: a pure move, no assertion changed).

use super::*;

fn st() -> Styles {
    Styles::mono()
}

fn host() -> HostStats {
    HostStats {
        cpu_pct: Some(23.0),
        mem_pct: Some(41.0),
        swap_pct: Some(12.0),
        mem_bytes: Some((2_300_000_000, 4_000_000_000)),
        swap_bytes: Some((500_000_000, 4_000_000_000)),
        load1: Some(0.42),
        load5: Some(0.31),
        load15: Some(0.28),
        runqueue: Some((2, 8)),
        per_core: Vec::new(),
        uptime_secs: Some(200_194),
        knob: crate::tui::stats::Knob::On,
    }
}

fn ticks() -> TickStats {
    TickStats {
        page_pages: 3,
        block_bytes: 3_400_000,
        ..TickStats::default()
    }
}

/// oQs: two strata - the bar line (cpu, mem, swap, load, rq)
/// and the rates line (pg, io, loss). The micro-bar glyphs
/// ride, the separators are the middot.
#[test]
fn hadal_wears_two_strata() {
    let lines = hadal("zyclanium", &host(), &ticks(), 1.0, 120, &st(), false);
    assert_eq!(lines.len(), 2);
    let one = lines[0].text();
    assert!(one.starts_with("zyclanium"), "{one:?}");
    assert!(one.contains("CPU "), "{one:?}");
    assert!(
        one.contains('\u{25b0}') && one.contains('\u{25b1}'),
        "{one:?}"
    );
    assert!(one.contains("23%"), "{one:?}");
    assert!(one.contains("MEM ") && one.contains("41%"), "{one:?}");
    assert!(one.contains("swap 12%"), "{one:?}");
    assert!(one.contains("load 0.42 0.31 0.28"), "{one:?}");
    assert!(one.contains("rq 2/8"), "{one:?}");
    let two = lines[1].text();
    assert!(two.contains("pg 3/s"), "{two:?}");
    assert!(two.contains("io 3.4MB/s"), "{two:?}");
    assert!(two.contains("loss drop=0 evict=0 overflow=0"), "{two:?}");
}

/// The per-core ribbon rides stratum 2 (up to 32 cores, one
/// height glyph each); past 32 it collapses to the count.
#[test]
fn the_core_ribbon_rides_stratum_two() {
    let mut h = host();
    h.per_core = vec![10.0, 62.0, 90.0];
    let lines = hadal("zyclanium", &h, &ticks(), 1.0, 120, &st(), false);
    let two = lines[1].text();
    assert!(
        two.contains("cores \u{2581}\u{2586}\u{2588}"),
        "one glyph per core, kernel order: {two:?}"
    );
    h.per_core = vec![50.0; 40];
    let lines = hadal("zyclanium", &h, &ticks(), 1.0, 120, &st(), false);
    assert!(lines[1].text().contains("cores 40"), "past 32: the count");
}

/// The precision strata: byte pairs on the bar line, exact
/// rates on the rates line.
#[test]
fn hadal_precision_carries_the_exact_counters() {
    let lines = hadal("zyclanium", &host(), &ticks(), 1.0, 160, &st(), true);
    let one = lines[0].text();
    assert!(one.contains("23.0%"), "{one:?}");
    assert!(one.contains("2.3GB/4.0GB"), "{one:?}");
    assert!(one.contains("500.0MB/4.0GB"), "{one:?}");
    let two = lines[1].text();
    assert!(two.contains("pg 3 pages/s"), "{two:?}");
    assert!(two.contains("io 3400000B/s"), "{two:?}");
}

/// A longer cadence names its window: a three-second tick prints
/// its exact count as "pages/3s" (a three-second total is not a
/// per-second rate), while the default lane keeps the true
/// per-second division. Both heads carry the law (hadal, tubruk).
#[test]
fn precision_rates_name_the_tick_window() {
    let lines = hadal("zyclanium", &host(), &ticks(), 3.0, 160, &st(), true);
    let two = lines[1].text();
    assert!(two.contains("pg 3 pages/3s"), "{two:?}");
    assert!(two.contains("io 3400000B/3s"), "{two:?}");
    let plain = hadal("zyclanium", &host(), &ticks(), 3.0, 160, &st(), false);
    let two = plain[1].text();
    assert!(two.contains("pg 1/s"), "the default lane divides: {two:?}");
    assert!(two.contains("io 1.1MB/s"), "{two:?}");

    let mut h = host();
    h.per_core = vec![50.0, 0.0];
    let lines = tubruk(&h, &ticks(), 3.0, 160, &st(), true);
    let rates = lines[4].text();
    assert!(rates.contains("pg 3 pages/3s"), "{rates:?}");
    assert!(rates.contains("io 3400000B/3s"), "{rates:?}");
}

/// The orrery wears four rows: the arcs, the labels, the
/// satellites, the orbit dots. The arcs fill from the left.
#[test]
fn orrery_wears_four_rows() {
    let mut h = host();
    h.per_core = vec![70.0, 20.0];
    let lines = orrery(&h, &ticks(), 1.0, 120, &st(), false);
    assert_eq!(lines.len(), 4);
    let arcs = lines[0].text();
    assert!(arcs.contains('\u{2588}'), "the filled arc peak: {arcs:?}");
    assert!(arcs.contains('\u{2581}'), "the empty arc base: {arcs:?}");
    let labels = lines[1].text();
    assert!(labels.contains("cpu 23%"), "{labels:?}");
    assert!(labels.contains("mem 41%"), "{labels:?}");
    let satellites = lines[2].text();
    assert!(satellites.contains("load 0.42"), "{satellites:?}");
    assert!(satellites.contains("pg 3/s"), "{satellites:?}");
    let orbits = lines[3].text();
    assert!(orbits.contains("cores "), "{orbits:?}");
    assert!(orbits.contains('\u{25cf}'), "the hot dot: {orbits:?}");
}

/// Below 24 columns the arcs degrade to the compact line.
#[test]
fn orrery_degrades_below_twenty_four_columns() {
    let mut h = host();
    h.per_core = vec![70.0, 20.0];
    let lines = orrery(&h, &ticks(), 1.0, 20, &st(), false);
    assert_eq!(lines.len(), 1, "the compact shape");
    let text = lines[0].text();
    assert!(text.contains("cpu 23%"), "{text:?}");
    assert!(text.contains("mem 41%"), "{text:?}");
    assert!(!text.contains('\u{2588}'), "no arc glyphs: {text:?}");
}

/// Past 64 cores the orbit dots collapse to hot N/M and a
/// micro-bar.
#[test]
fn orrery_collapses_past_sixty_four_cores() {
    let mut h = host();
    h.per_core = vec![70.0; 80];
    let lines = orrery(&h, &ticks(), 1.0, 120, &st(), false);
    let orbits = lines[3].text();
    assert!(orbits.contains("cores hot 80/80"), "{orbits:?}");
}

/// The orrery labels carry the precision lane (night-caffeine-1):
/// one-decimal shares under the arcs, the byte pairs on the
/// satellites - the lane every builder speaks.
#[test]
fn orrery_precision_wears_the_one_decimal_labels() {
    let mut h = host();
    h.per_core = vec![70.0, 20.0];
    let lines = orrery(&h, &ticks(), 1.0, 120, &st(), true);
    let labels = lines[1].text();
    assert!(labels.contains("cpu 23.0%"), "{labels:?}");
    assert!(labels.contains("mem 41.0%"), "{labels:?}");
    let satellites = lines[2].text();
    assert!(satellites.contains("mem 2.3GB/4.0GB"), "{satellites:?}");
    assert!(satellites.contains("swap 500.0MB/4.0GB"), "{satellites:?}");
    assert!(satellites.contains("pg 3 pages/s"), "{satellites:?}");
}

/// The vellum masthead right-aligns the loads; the hairline
/// gauges wear the heavy-over-light hairlines, no blocks.
#[test]
fn vellum_wears_the_masthead_and_hairlines() {
    let lines = vellum("zyclanium", &host(), &ticks(), 1.0, 100, &st(), false);
    assert_eq!(lines.len(), 2);
    let masthead = lines[0].text();
    assert!(masthead.starts_with("zyclanium"), "{masthead:?}");
    assert!(masthead.contains("0.42 0.31 0.28"), "{masthead:?}");
    assert!(masthead.contains("rq 2/8"), "{masthead:?}");
    let gauges = lines[1].text();
    assert!(gauges.contains('\u{2501}'), "the heavy fill: {gauges:?}");
    assert!(
        gauges.contains('\u{2500}'),
        "the light baseline: {gauges:?}"
    );
    assert!(gauges.contains("cpu "), "{gauges:?}");
    assert!(gauges.contains(" 23%"), "{gauges:?}");
    assert!(gauges.contains("mem "), "{gauges:?}");
    assert!(gauges.contains("swap "), "{gauges:?}");
    assert!(gauges.contains(" 12%"), "{gauges:?}");
}

/// The vellum precision lane (night-caffeine-1): the hairline
/// gauges wear the one-decimal share and, on the byte gauges, the
/// SI byte pairs - the same exact counters every framework carries
/// (focus used to ignore --precision whole: a silent no-op).
#[test]
fn vellum_precision_wears_the_exact_gauges() {
    let lines = vellum("zyclanium", &host(), &ticks(), 1.0, 100, &st(), true);
    assert_eq!(lines.len(), 2, "the vellum pair keeps its shape");
    let gauges = lines[1].text();
    assert!(
        gauges.contains('\u{2501}'),
        "the heavy fill rides: {gauges:?}"
    );
    assert!(
        gauges.contains(" 23.0%"),
        "the one-decimal share: {gauges:?}"
    );
    assert!(
        gauges.contains(" 2.3GB/4.0GB"),
        "the mem byte pair: {gauges:?}"
    );
    assert!(
        gauges.contains(" 500.0MB/4.0GB"),
        "the swap byte pair: {gauges:?}"
    );
    assert!(!gauges.contains(" 23%"), "no integer share under precision");

    // No swap read: the gauge answers with the dash - the same
    // language every head speaks (never silence, never a
    // fabricated 0B/0B).
    let mut h = host();
    h.swap_pct = None;
    h.swap_bytes = Some((0, 0));
    let lines = vellum("zyclanium", &h, &ticks(), 1.0, 100, &st(), true);
    let gauges = lines[1].text();
    assert!(gauges.contains("swap -"), "the honest dash: {gauges:?}");
    assert!(!gauges.contains("0B"), "no fabricated 0B/0B: {gauges:?}");
}

/// The spire header is one line over the split body.
#[test]
fn spire_wears_one_line() {
    let lines = spire("zyclanium", &host(), &ticks(), 1.0, 120, &st(), false);
    assert_eq!(lines.len(), 1);
    let text = lines[0].text();
    assert!(text.starts_with("zyclanium"), "{text:?}");
    assert!(text.contains("cpu 23%"), "{text:?}");
}

/// A narrow terminal drops the tail segments whole, never
/// overlapping; every builder obeys its width on both lanes (the
/// precision lane's wider byte pairs and named windows included).
#[test]
fn every_builder_respects_the_width() {
    for precision in [false, true] {
        for cols in [20usize, 40, 80, 120, 300] {
            let frames: Vec<Vec<Line>> = vec![
                hadal("zyclanium", &host(), &ticks(), 1.0, cols, &st(), precision),
                orrery(&host(), &ticks(), 1.0, cols, &st(), precision),
                vellum("zyclanium", &host(), &ticks(), 1.0, cols, &st(), precision),
                spire("zyclanium", &host(), &ticks(), 1.0, cols, &st(), precision),
                tubruk(&host(), &ticks(), 1.0, cols, &st(), precision),
            ];
            for lines in &frames {
                for line in lines {
                    assert!(
                        line.width() <= cols,
                        "a header line overflows {cols} (precision {precision}): {:?}",
                        line.text()
                    );
                }
            }
        }
    }
}

/// The segment law, line by line (night-caffeine-1): no builder
/// ever lands a separator without the value behind it - a line
/// never ends on a separator, and a label never rides without its
/// number (the orphan " · load " and the trailing middot a narrow
/// terminal used to print). Every width from the title's own room
/// to the wide terminal, both lanes, all five heads.
#[test]
fn no_builder_ever_orphans_a_separator() {
    const LABELS: [&str; 9] = [
        "CPU ", "MEM ", "cpu ", "mem ", "swap ", "load ", "rq ", "pg ", "io ",
    ];
    fn whole(text: &str) {
        let trimmed = text.trim_end();
        assert!(
            !trimmed.ends_with('\u{b7}') && !trimmed.ends_with('|'),
            "a trailing separator: {text:?}"
        );
        for label in LABELS {
            for (at, _) in text.match_indices(label) {
                let tail = &text[at + label.len()..];
                let end = tail
                    .find(" \u{b7} ")
                    .or(tail.find(" | "))
                    .unwrap_or(tail.len());
                assert!(
                    !tail[..end].trim().is_empty(),
                    "{label:?} rides without a value: {text:?}"
                );
            }
        }
    }
    let mut h = host();
    h.per_core = vec![50.0, 10.0, 75.0];
    for precision in [false, true] {
        for cols in (10..=170).step_by(3) {
            let frames: Vec<Vec<Line>> = vec![
                hadal("zyclanium", &h, &ticks(), 1.0, cols, &st(), precision),
                orrery(&h, &ticks(), 1.0, cols, &st(), precision),
                vellum("zyclanium", &h, &ticks(), 1.0, cols, &st(), precision),
                spire("zyclanium", &h, &ticks(), 1.0, cols, &st(), precision),
                tubruk(&h, &ticks(), 1.0, cols, &st(), precision),
            ];
            for lines in &frames {
                for line in lines {
                    whole(&line.text());
                }
            }
        }
    }
}

/// The cyberblade title keeps its separator: the metrics never
/// glue onto the name (the "oQscpu" collision of the one-line
/// head), and the hadal ribbon lands behind its own middot instead
/// of gluing onto the loss certificate.
#[test]
fn the_spire_title_and_the_ribbon_keep_their_separators() {
    let mut h = host();
    h.per_core = vec![50.0, 10.0, 75.0];
    let spire_line = spire("zyclanium - oQs", &h, &ticks(), 1.0, 160, &st(), false);
    assert!(
        spire_line[0].text().contains("zyclanium - oQs | cpu 23%"),
        "{:?}",
        spire_line[0].text()
    );
    let lines = hadal("zyclanium", &h, &ticks(), 1.0, 160, &st(), false);
    assert!(
        lines[1]
            .text()
            .contains(" \u{b7} cores \u{2586}\u{2581}\u{2588}"),
        "the ribbon behind its separator: {:?}",
        lines[1].text()
    );
}

/// oQs-2 (tubruk): the htop-style gauge stack - the per-core
/// pipe gauges in columns (column-major, htop's shape), the
/// mem/swap bars with the tasks/load/uptime band beside, the
/// rates row with the uptime right-anchored.
#[test]
fn tubruk_wears_the_gauge_stack() {
    let mut h = host();
    h.per_core = vec![50.0, 0.0, 25.0, 75.0, 100.0, 12.5];
    let lines = tubruk(&h, &ticks(), 1.0, 120, &st(), false);
    // Six cores, two columns of three (htop's column-of-four law).
    assert_eq!(lines.len(), 6, "3 core rows + the 3-row band");
    let zero = lines[0].text();
    assert!(zero.contains("  0[|||···]    50%"), "{zero:?}");
    assert!(zero.contains("  3[|||||·]    75%"), "{zero:?}");
    let one = lines[1].text();
    assert!(one.contains("  1[······]     0%"), "{one:?}");
    assert!(one.contains("  4[||||||]   100%"), "{one:?}");
    let two = lines[2].text();
    assert!(two.contains("  2[||····]    25%"), "{two:?}");
    assert!(two.contains("  5[|·····]    12%"), "{two:?}");
    // The band: bars left, info right-anchored on the edge.
    let mem = lines[3].text();
    assert!(mem.starts_with("Mem["), "{mem:?}");
    assert!(mem.contains("41%"), "{mem:?}");
    assert!(mem.ends_with("Tasks: 8, 2 running"), "{mem:?}");
    let swp = lines[4].text();
    assert!(swp.starts_with("Swp["), "{swp:?}");
    assert!(swp.ends_with("Load average: 0.42 0.31 0.28"), "{swp:?}");
    let rates = lines[5].text();
    assert!(rates.contains("pg 3/s"), "{rates:?}");
    assert!(rates.contains("io 3.4MB/s"), "{rates:?}");
    assert!(rates.ends_with("Uptime: 2 days, 07:36:34"), "{rates:?}");
}

/// The tubruk precision law: the byte pairs on the bars, the
/// exact rates, the one-decimal core percents.
#[test]
fn tubruk_precision_carries_the_exact_counters() {
    let mut h = host();
    h.per_core = vec![50.0, 0.0];
    let lines = tubruk(&h, &ticks(), 1.0, 160, &st(), true);
    let zero = lines[0].text();
    assert!(zero.contains("  0[|||···]  50.0%"), "{zero:?}");
    let mem = lines[2].text();
    assert!(mem.contains("2.3GB/4.0GB"), "{mem:?}");
    let swp = lines[3].text();
    assert!(swp.contains("500.0MB/4.0GB"), "{swp:?}");
    let rates = lines[4].text();
    assert!(rates.contains("pg 3 pages/s"), "{rates:?}");
    assert!(rates.contains("io 3400000B/s"), "{rates:?}");
}

/// A host with no swap dashes the swap bar under --precision too
/// (the sampler answers swap_pct None, swap_bytes (0, 0) there):
/// never a fabricated 0B/0B - the same dash the plain lane and
/// hadal wear.
#[test]
fn tubruk_precision_dashes_a_host_without_swap() {
    let mut h = host();
    h.per_core = vec![50.0, 0.0];
    h.swap_pct = None;
    h.swap_bytes = Some((0, 0));
    let lines = tubruk(&h, &ticks(), 1.0, 160, &st(), true);
    let swp = lines[3].text();
    assert!(swp.contains("] -"), "the honest dash: {swp:?}");
    assert!(!swp.contains("0B"), "no fabricated 0B/0B: {swp:?}");
}

/// The hadal stratum and the vellum hairline wear the same dash on a
/// host with no swap, on both lanes: the gauge still rides, the
/// segment names itself and answers with the dash - never silence
/// (a head that dropped the gauge would hide the read).
#[test]
fn hadal_and_vellum_dash_the_swap_on_a_host_without_swap() {
    let mut h = host();
    h.swap_pct = None;
    h.swap_bytes = Some((0, 0));
    for precision in [false, true] {
        let hadal_lines = hadal("zyclanium", &h, &ticks(), 1.0, 120, &st(), precision);
        let one = hadal_lines[0].text();
        assert!(one.contains(" · swap -"), "hadal: {one:?}");
        assert!(!one.contains("0B"), "no fabricated 0B/0B: {one:?}");
        let vellum_lines = vellum("zyclanium", &h, &ticks(), 1.0, 120, &st(), precision);
        let gauges = vellum_lines[1].text();
        assert!(gauges.contains("swap -"), "vellum: {gauges:?}");
        assert!(!gauges.contains("0B"), "no fabricated 0B/0B: {gauges:?}");
    }
}

/// A gauge whose byte read never answered wears the one-decimal
/// share under --precision (never a fabricated 0B/0B pair); a zero
/// total is no read either - the same share, never 0B/0B.
#[test]
fn gauge_text_falls_back_to_the_share_without_a_byte_read() {
    assert_eq!(gauge_text(41.0, None, true), "41.0%");
    assert_eq!(gauge_text(41.0, None, false), "41%");
    assert_eq!(
        gauge_text(41.0, Some((2_300_000_000, 4_000_000_000)), true),
        "2.3GB/4.0GB"
    );
    assert_eq!(
        gauge_text(41.0, Some((2_300_000_000, 4_000_000_000)), false),
        "41%"
    );
    assert_eq!(gauge_text(7.0, Some((0, 0)), true), "7.0%");
}

/// The first sample (no interval yet) dashes the grid; the bars
/// and the band still ride under it.
#[test]
fn tubruk_first_sample_dashes_the_grid() {
    let lines = tubruk(&host(), &ticks(), 1.0, 120, &st(), false);
    assert_eq!(lines[0].text(), "cores -", "the honest dash");
    assert!(lines[1].text().starts_with("Mem["), "the band rides");
    assert_eq!(lines.len(), 4);
}

/// Past the row cap (32+ cores at 80 columns) the grid collapses
/// to the count, the hottest, the average micro-bar.
#[test]
fn tubruk_collapses_the_huge_core_counts() {
    let mut h = host();
    h.per_core = vec![50.0; 33];
    let lines = tubruk(&h, &ticks(), 1.0, 80, &st(), false);
    assert_eq!(lines.len(), 4, "the summary + the 3-row band");
    let summary = lines[0].text();
    assert!(summary.starts_with("cores 33 hot 50% "), "{summary:?}");
    assert!(summary.contains('\u{25b0}'), "the micro-bar rides");
    assert!(summary.contains('\u{25b1}'));
}

/// Under 24 columns the stack degrades to the compact metric
/// line (the resize law); a mid-width terminal stacks the band
/// under the bars instead of anchoring it beside them.
#[test]
fn tubruk_degrades_and_stacks_by_width() {
    let narrow = tubruk(&host(), &ticks(), 1.0, 20, &st(), false);
    assert_eq!(narrow.len(), 1, "the compact line");
    assert!(
        narrow[0].text().contains("cpu 23%"),
        "{:?}",
        narrow[0].text()
    );

    let mut h = host();
    h.per_core = vec![50.0, 25.0];
    let stacked = tubruk(&h, &ticks(), 1.0, 40, &st(), false);
    // 2 core rows + bars + rates + the three info rows, stacked.
    assert_eq!(stacked.len(), 8, "{:?}", stacked.len());
    assert!(stacked[2].text().starts_with("Mem["));
    assert!(stacked[3].text().starts_with("Swp["));
    assert!(stacked[4].text().contains("pg 3/s"), "the rates row");
    assert!(
        stacked[5].text().contains("Tasks: 8, 2 running"),
        "{:?}",
        stacked[5].text()
    );
    assert!(stacked[6].text().contains("Load average:"), "the load row");
    assert!(stacked[7].text().contains("Uptime: 2 days, 07:36:34"));
}

/// The uptime clock: whole days and the clock over a day, the plain clock
/// under it, the singular day.
#[test]
fn tubruks_uptime_clock_writes_the_days_and_clock_shape() {
    let mut h = host();
    h.uptime_secs = Some(86_401);
    let lines = tubruk(&h, &ticks(), 1.0, 120, &st(), false);
    assert!(
        lines
            .iter()
            .any(|l| l.text().contains("Uptime: 1 day, 00:00:01")),
        "the singular day"
    );
    h.uptime_secs = Some(27_394);
    let lines = tubruk(&h, &ticks(), 1.0, 120, &st(), false);
    assert!(
        lines.iter().any(|l| l.text().contains("Uptime: 07:36:34")),
        "under a day: the clock alone"
    );
}
