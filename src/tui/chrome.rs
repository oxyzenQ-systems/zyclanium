// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The frame's flesh: the header's metric lines, the footer's
//! honesty line, and the palette ramp registered as styles on the
//! grid. oQs, focus and cyberblade wear a one-line header (the
//! accent title, then the host metrics); spaceship wears two (the
//! title with the loads, then the gauges with the rates and the
//! loss line). The footer is the honesty line: the loss
//! certificate, the schedstats verdict (WAIT is claimed only
//! when the kernel offers the events), the theme, the keys.
//! Mono (NO_COLOR, --no-color, a dumb pipe) registers no styles.

use super::line::{Line, text_width};
use super::render::DiffGrid;
use super::stats::{HostStats, TickStats};
use crate::cli::ColorMode;

/// The style indexes chrome registers (0 stays the grid's plain).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Styles {
    /// The palette ramp's full anchor (the title, the hot values).
    pub accent: u8,
    /// Two steps down the ramp (the separators, the footer).
    pub dim: u8,
    /// One step down (the rule line).
    pub rule: u8,
}

impl Styles {
    /// The mono register: every style maps to plain.
    pub fn mono() -> Self {
        Self {
            accent: 0,
            dim: 0,
            rule: 0,
        }
    }
}

/// Register the palette ramp on the grid. Mono when `color` is
/// None (NO_COLOR, --no-color, or a dumb pipe).
pub fn apply(grid: &mut DiffGrid, palette: &str, color: Option<ColorMode>) -> Styles {
    let Some(mode) = color else {
        return Styles::mono();
    };
    let Some(ramp) = crate::theme::colors::ramp(palette, mode) else {
        return Styles::mono();
    };
    Styles {
        accent: grid.register_style(&ramp[0]),
        rule: grid.register_style(&ramp[1]),
        dim: grid.register_style(&ramp[2]),
    }
}

/// One metric segment: the label (dim) and the value (plain, or
/// the accent when the value is hot).
struct Segment {
    label: &'static str,
    value: String,
    hot: bool,
}

/// The header's metric segments: cpu, mem, swap, load, runqueue,
/// the page-alloc rate, the block-io rate, the loss certificate.
/// Default mode renders percentages (the owner's default-view
/// law); --precision renders the exact counters (SI bytes, exact
/// rates) instead. The page rate is a COUNT (pages/s), the block
/// rate is bytes (SI).
fn segments(
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    precision: bool,
) -> Vec<Segment> {
    let page_rate = |pages: u64| -> String {
        if interval_secs <= 0.0 {
            return "0/s".to_string();
        }
        let per_sec = pages as f64 / interval_secs;
        if precision {
            format!("{pages} pages/s")
        } else {
            format!("{}/s", crate::util::fmt_si_count(per_sec))
        }
    };
    let io_rate = |bytes: u64| -> String {
        if interval_secs <= 0.0 {
            return "0B/s".to_string();
        }
        if precision {
            format!("{bytes}B/s")
        } else {
            format!(
                "{}/s",
                crate::util::fmt_si_bytes(bytes / interval_secs.max(1.0) as u64)
            )
        }
    };
    let mut v = Vec::new();
    match host.cpu_pct {
        Some(p) => v.push(Segment {
            label: "cpu ",
            value: if precision {
                format!("{p:.1}%")
            } else {
                format!("{p:.0}%")
            },
            hot: p >= 80.0,
        }),
        None => v.push(Segment {
            label: "cpu ",
            value: "-".to_string(),
            hot: false,
        }),
    }
    match (host.mem_pct, host.mem_bytes) {
        (Some(p), Some((used, total))) => v.push(Segment {
            label: "mem ",
            value: if precision {
                format!(
                    "{}/{}",
                    crate::util::fmt_si_bytes(used),
                    crate::util::fmt_si_bytes(total),
                )
            } else {
                format!("{p:.0}%")
            },
            hot: p >= 85.0,
        }),
        (Some(p), None) => v.push(Segment {
            label: "mem ",
            value: format!("{p:.0}%"),
            hot: p >= 85.0,
        }),
        _ => v.push(Segment {
            label: "mem ",
            value: "-".to_string(),
            hot: false,
        }),
    }
    match (host.swap_pct, host.swap_bytes) {
        (Some(p), Some((used, total))) => v.push(Segment {
            label: "swap ",
            value: if precision {
                format!(
                    "{}/{}",
                    crate::util::fmt_si_bytes(used),
                    crate::util::fmt_si_bytes(total),
                )
            } else {
                format!("{p:.0}%")
            },
            hot: p >= 85.0,
        }),
        (Some(p), None) => v.push(Segment {
            label: "swap ",
            value: format!("{p:.0}%"),
            hot: p >= 85.0,
        }),
        _ => v.push(Segment {
            label: "swap ",
            value: "-".to_string(),
            hot: false,
        }),
    }
    if let (Some(l1), Some(l5), Some(l15)) = (host.load1, host.load5, host.load15) {
        v.push(Segment {
            label: "load ",
            value: format!("{l1:.2} {l5:.2} {l15:.2}"),
            hot: false,
        });
    }
    if let Some((running, total)) = host.runqueue {
        v.push(Segment {
            label: "rq ",
            value: format!("{running}/{total}"),
            hot: false,
        });
    }
    v.push(Segment {
        label: "pg ",
        value: page_rate(ticks.page_pages),
        hot: false,
    });
    v.push(Segment {
        label: "io ",
        value: io_rate(ticks.block_bytes),
        hot: false,
    });
    v.push(Segment {
        label: "loss ",
        value: format!("{}/{}", ticks.drop, ticks.evict + ticks.overflow),
        hot: ticks.drop + ticks.evict + ticks.overflow > 0,
    });
    v
}

/// Paint one segment into the line (label dim, value plain or
/// hot), only when it still fits the budget.
fn push_segment(line: &mut Line, seg: &Segment, st: &Styles, budget: usize, first: bool) -> bool {
    let sep = if first { 0 } else { 3 };
    let width = text_width(seg.label) + text_width(&seg.value) + sep;
    if line.width() + width > budget {
        return false;
    }
    if !first {
        line.push_str(" | ", st.dim);
    }
    line.push_str(seg.label, st.dim);
    line.push_str(&seg.value, if seg.hot { st.accent } else { 0 });
    true
}

/// The header's lines per framework. The title wears the accent;
/// the metrics follow on the same line (oQs, focus, cyberblade)
/// or split over a second, gauge line (spaceship). Every
/// framework paints a header today (no bare frame remains).
#[allow(clippy::too_many_arguments)]
pub fn header_lines(
    framework: &str,
    title: &str,
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
) -> Vec<Line> {
    if framework == "spaceship" {
        // Line 1: the title, then the loads and the runqueue
        // (segments: cpu, mem, swap, load, rq - indexes 3 and 4).
        let mut first = Line::new();
        first.push_str(title, st.accent);
        let started = first.width() > 0;
        for seg in segs_iter(host, ticks, interval_secs, precision)
            .skip(3)
            .take(2)
        {
            push_segment(&mut first, &seg, st, cols, started);
        }
        // Line 2: the gauges, then the rates and the loss
        // (indexes 5..: pg, io, loss).
        let mut second = Line::new();
        gauge(&mut second, "cpu ", host.cpu_pct, st, cols);
        gauge(&mut second, "mem ", host.mem_pct, st, cols);
        let started = second.width() > 0;
        for seg in segs_iter(host, ticks, interval_secs, precision).skip(5) {
            push_segment(&mut second, &seg, st, cols, started);
        }
        return vec![first, second];
    }
    let mut line = Line::new();
    line.push_str(title, st.accent);
    let started = line.width() > 0;
    for seg in segs_iter(host, ticks, interval_secs, precision) {
        push_segment(&mut line, &seg, st, cols, started);
    }
    vec![line]
}

/// The header's metric segments, built fresh per call (the old
/// shared-Vec borrow shape fought the per-framework iteration).
fn segs_iter(
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    precision: bool,
) -> impl Iterator<Item = Segment> {
    segments(host, ticks, interval_secs, precision).into_iter()
}

/// One bar gauge: `label [████░░░░░░] 41%` (ten cells, the label
/// dim, the value plain) - only when it fits the budget.
fn gauge(line: &mut Line, label: &str, pct: Option<f64>, st: &Styles, cols: usize) {
    let filled = pct.map(|p| (p / 10.0).round().clamp(0.0, 10.0) as usize);
    let value = match pct {
        Some(p) => format!(" {p:.0}%"),
        None => " -".to_string(),
    };
    let width = text_width(label) + 12 + text_width(&value) + 2;
    if line.width() + width > cols {
        return;
    }
    line.push_str(label, st.dim);
    let filled = filled.unwrap_or(0);
    line.push_str(&"█".repeat(filled), st.accent);
    line.push_str(&"░".repeat(10 - filled), st.dim);
    line.push_str(&value, 0);
    line.push_str("  ", st.dim);
}

/// The footer's honesty line: the loss certificate, the
/// schedstats verdict (the WAIT truth), the theme, the keys.
pub fn footer_line(
    palette: &str,
    host: &HostStats,
    ticks: &TickStats,
    cols: usize,
    st: &Styles,
) -> Line {
    let mut line = Line::new();
    line.push_str(
        &ticks.loss_text(),
        if ticks.drop + ticks.evict + ticks.overflow > 0 {
            st.accent
        } else {
            st.dim
        },
    );
    line.push_str(" | ", st.dim);
    line.push_str(
        host.knob.verdict(),
        if host.knob == super::stats::Knob::On {
            st.dim
        } else {
            st.accent
        },
    );
    line.push_str(" | theme ", st.dim);
    line.push_str(palette, 0);
    line.push_str(" | t theme · arrows pan · q quit", st.dim);
    // Clip by display cells, CELLS VERBATIM: a narrow terminal
    // loses the keys first, never the verdicts, and the loss
    // certificate's accent and the WAIT verdict's accent survive
    // the clip (the string round-trip flattened them to one
    // style).
    line.truncate_cells(cols)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st() -> Styles {
        Styles::mono()
    }

    fn host() -> HostStats {
        HostStats {
            cpu_pct: Some(23.0),
            mem_pct: Some(41.0),
            swap_pct: None,
            mem_bytes: None,
            swap_bytes: None,
            load1: Some(0.42),
            load5: Some(0.31),
            load15: Some(0.28),
            runqueue: Some((2, 8)),
            per_core: Vec::new(),
            knob: super::super::stats::Knob::On,
        }
    }

    fn ticks() -> TickStats {
        TickStats {
            page_pages: 3,
            block_bytes: 0,
            ..TickStats::default()
        }
    }

    /// The one-line header carries the title and every metric
    /// (120 columns fits them all; 80 drops the tail segments -
    /// the narrow test pins that).
    #[test]
    fn the_one_line_header_carries_the_metrics() {
        let lines = header_lines(
            "oQs",
            "zyclanium - spaceship",
            &host(),
            &ticks(),
            1.0,
            120,
            &st(),
            false,
        );
        assert_eq!(lines.len(), 1);
        let text = lines[0].text();
        assert!(text.starts_with("zyclanium - spaceship"));
        assert!(text.contains("cpu 23%"), "{text:?}");
        assert!(text.contains("mem 41%"));
        assert!(text.contains("load 0.42 0.31 0.28"));
        assert!(text.contains("rq 2/8"));
        assert!(text.contains("pg "), "the page-alloc rate: {text:?}");
        assert!(text.contains("io "), "the block-io rate: {text:?}");
        assert!(text.contains("loss 0/0"));
    }

    /// The first sample renders the honest dash, never a fake 0.
    #[test]
    fn the_first_sample_dashes_out() {
        let h = HostStats::default();
        let lines = header_lines("oQs", "t", &h, &ticks(), 1.0, 80, &st(), false);
        assert!(lines[0].text().contains("cpu -"));
        assert!(lines[0].text().contains("mem -"));
    }

    /// spaceship's two lines: the title + loads, then the gauges.
    #[test]
    fn spaceship_wears_two_header_lines() {
        let lines = header_lines(
            "spaceship",
            "zyclanium",
            &host(),
            &ticks(),
            1.0,
            100,
            &st(),
            false,
        );
        assert_eq!(lines.len(), 2);
        assert!(lines[0].text().starts_with("zyclanium"));
        assert!(lines[0].text().contains("load 0.42"));
        assert!(lines[1].text().contains("cpu "), "{:?}", lines[1].text());
        assert!(lines[1].text().contains("█"), "the gauge bar paints");
        assert!(lines[1].text().contains("░"), "the empty part too");
    }

    /// A narrow terminal drops the trailing segments (never
    /// overlapping), the leading ones stay.
    #[test]
    fn a_narrow_terminal_drops_the_trailing_segments() {
        let lines = header_lines(
            "oQs",
            "zyclanium - spaceship",
            &host(),
            &ticks(),
            1.0,
            30,
            &st(),
            false,
        );
        let text = lines[0].text();
        assert!(text.contains("cpu 23%"), "the head stays: {text:?}");
        assert!(text_width(&text) <= 30, "nothing overflows: {text:?}");
    }

    /// The footer: the loss certificate, the schedstats verdict,
    /// the theme and the keys; the WAIT-off verdict is loud.
    #[test]
    fn the_footer_names_the_verdicts_and_the_keys() {
        let mut h = host();
        h.knob = super::super::stats::Knob::Off;
        let footer = footer_line("oQs", &h, &ticks(), 120, &st()).text();
        assert!(footer.contains("drop=0 evict=0 overflow=0"), "{footer:?}");
        assert!(
            footer.contains("schedstats off - WAIT unavailable"),
            "{footer:?}"
        );
        assert!(footer.contains("theme oQs"));
        assert!(footer.contains("q quit"));
        let lossy = TickStats {
            drop: 3,
            ..TickStats::default()
        };
        let footer = footer_line("oQs", &h, &lossy, 120, &st()).text();
        assert!(footer.contains("drop=3"), "{footer:?}");
    }

    /// A narrow footer clips with the marker, keeping the head
    /// (the verdicts) and losing the keys first.
    #[test]
    fn a_narrow_footer_clips_the_keys_first() {
        let footer = footer_line("oQs", &host(), &ticks(), 40, &st());
        assert!(footer.width() <= 40);
        assert!(
            footer.text().contains("drop=0"),
            "the cert rides: {footer:?}"
        );
    }

    /// The clip is cell-verbatim: on a narrow terminal the loss
    /// certificate keeps its accent and the WAIT-off verdict
    /// keeps its accent - the style never flattens to one.
    #[test]
    fn a_narrow_footer_keeps_every_cell_style() {
        // Two styles distinct from dim (0): accent = 1, dim = 2.
        let st = Styles {
            accent: 1,
            dim: 2,
            rule: 2,
        };
        let mut h = host();
        h.knob = super::super::stats::Knob::Off;
        let lossy = TickStats {
            drop: 3,
            ..TickStats::default()
        };
        // 60 columns: the cert and the WAIT verdict both ride,
        // the keys are cut.
        let footer = footer_line("oQs", &h, &lossy, 60, &st);
        assert!(footer.width() <= 60);
        let text = footer.text();
        assert!(text.contains("drop=3"), "the cert rides: {text:?}");
        assert!(
            text.contains("schedstats off"),
            "the verdict rides: {text:?}"
        );
        // The accent cells: the drop count's digits and the
        // verdict's own cells carry style 1, not the dim's 2.
        // loss_text is "drop=3 evict=0 overflow=0": cell 5 is the
        // digit, cell 6 the space, cell 7 'e' - all accent (the
        // cert is one hot run when the counts are nonzero).
        let cells = footer.cells();
        let drop_at = footer
            .text()
            .find("drop=")
            .expect("the cert is at the head");
        assert_eq!(
            cells[drop_at + 5].1,
            1,
            "the loss digit keeps its accent through the clip"
        );
        let verdict_at = text.find("schedstats off").expect("the verdict rides");
        assert_eq!(
            cells[verdict_at].1, 1,
            "the WAIT-off verdict keeps its accent through the clip"
        );
        // The ' | ' separator between the cert and the verdict
        // stays dim (style 2), not the accent.
        let sep_at = text.find(" | ").expect("the separator rides");
        assert_eq!(cells[sep_at].1, 2, "the separator stays dim");
    }

    /// The default header is percentages (the owner's default-view
    /// law); swap rides as a percent, no swap configured dashes.
    #[test]
    fn the_default_header_is_percentages_with_swap() {
        let mut h = host();
        h.swap_pct = Some(12.0);
        h.mem_bytes = Some((2_300_000_000, 4_000_000_000));
        let lines = header_lines("oQs", "t", &h, &ticks(), 1.0, 120, &st(), false);
        let text = lines[0].text();
        assert!(text.contains("cpu 23%"), "{text:?}");
        assert!(text.contains("mem 41%"), "{text:?}");
        assert!(text.contains("swap 12%"), "{text:?}");
        assert!(
            !text.contains("GB"),
            "no bytes in the default header: {text:?}"
        );
    }

    /// The precision header renders the exact counters: SI byte
    /// pairs for mem and swap, the exact page count and byte rate,
    /// one-decimal cpu.
    #[test]
    fn the_precision_header_renders_the_exact_counters() {
        let mut h = host();
        h.swap_pct = Some(12.0);
        h.mem_bytes = Some((2_300_000_000, 4_000_000_000));
        h.swap_bytes = Some((500_000_000, 4_000_000_000));
        let lossy = TickStats {
            page_pages: 1_234,
            block_bytes: 3_400_000,
            ..TickStats::default()
        };
        let lines = header_lines("oQs", "t", &h, &lossy, 1.0, 140, &st(), true);
        let text = lines[0].text();
        assert!(text.contains("cpu 23.0%"), "{text:?}");
        assert!(text.contains("mem 2.3GB/4.0GB"), "{text:?}");
        assert!(text.contains("swap 500.0MB/4.0GB"), "{text:?}");
        assert!(text.contains("pg 1234 pages/s"), "{text:?}");
        assert!(text.contains("io 3400000B/s"), "{text:?}");
    }

    /// No swap configured (SwapTotal absent): the swap segment
    /// dashes in both modes - never a fabricated 0%.
    #[test]
    fn an_absent_swap_dashes_out() {
        let h = host();
        let lines = header_lines("oQs", "t", &h, &ticks(), 1.0, 120, &st(), false);
        assert!(lines[0].text().contains("swap -"), "{:?}", lines[0].text());
        let lines = header_lines("oQs", "t", &h, &ticks(), 1.0, 120, &st(), true);
        assert!(lines[0].text().contains("swap -"), "{:?}", lines[0].text());
    }
}
