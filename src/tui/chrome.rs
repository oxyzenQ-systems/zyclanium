// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The frame's flesh: the header's metric lines, the footer's
//! honesty line, and the palette ramp registered as styles on the
//! grid. deepsea, sci-fi and pro wear a one-line header (the
//! accent title, then the host metrics); spaceship wears two (the
//! title with the loads, then the gauges with the rates and the
//! loss line); boring wears none and never an accent (its
//! charter). The footer is the honesty line: the loss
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
/// None or the frame is boring (no accent color, by charter).
pub fn apply(grid: &mut DiffGrid, palette: &str, color: Option<ColorMode>, boring: bool) -> Styles {
    if boring {
        return Styles::mono();
    }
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

/// The header's metric segments: cpu, mem, load, runqueue, the
/// page-alloc rate, the block-io rate, the loss certificate.
fn segments(host: &HostStats, ticks: &TickStats, interval_secs: f64) -> Vec<Segment> {
    let rate = |n: u64| -> String {
        if interval_secs > 0.0 {
            crate::tui::view_table::fmt_mem((n as f64 / interval_secs) as u64)
        } else {
            "0B".to_string()
        }
    };
    let mut v = Vec::new();
    match host.cpu_pct {
        Some(p) => v.push(Segment {
            label: "cpu ",
            value: format!("{p:.0}%"),
            hot: p >= 80.0,
        }),
        None => v.push(Segment {
            label: "cpu ",
            value: "-".to_string(),
            hot: false,
        }),
    }
    match host.mem_pct {
        Some(p) => v.push(Segment {
            label: "mem ",
            value: format!("{p:.0}%"),
            hot: false,
        }),
        None => v.push(Segment {
            label: "mem ",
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
        value: format!("{}/s", rate(ticks.page_pages)),
        hot: false,
    });
    v.push(Segment {
        label: "io ",
        value: format!("{}/s", rate(ticks.block_bytes)),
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
/// the metrics follow on the same line (deepsea, sci-fi, pro) or
/// split over a second, gauge line (spaceship). pro right-aligns
/// its title (the clean-tables look). sci-fi's budget leaves
/// room for the box's side walls.
pub fn header_lines(
    framework: &str,
    title: &str,
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
) -> Vec<Line> {
    let budget = match framework {
        "sci-fi" => cols.saturating_sub(4),
        _ => cols,
    };
    if framework == "boring" {
        return Vec::new();
    }
    let segs = segments(host, ticks, interval_secs);
    if framework == "spaceship" {
        // Line 1: the title, then the loads and the runqueue.
        let mut first = Line::new();
        first.push_str(title, st.accent);
        let started = first.width() > 0;
        for seg in segs.iter().take(4).skip(2) {
            push_segment(&mut first, seg, st, cols, started);
        }
        // Line 2: the gauges, then the rates and the loss.
        let mut second = Line::new();
        gauge(&mut second, "cpu ", host.cpu_pct, st, cols);
        gauge(&mut second, "mem ", host.mem_pct, st, cols);
        let started = second.width() > 0;
        for seg in segs.iter().skip(4) {
            push_segment(&mut second, seg, st, cols, started);
        }
        return vec![first, second];
    }
    let mut line = Line::new();
    if framework == "pro" {
        // The title hugs the right edge; the metrics follow plain.
        let pad = cols.saturating_sub(text_width(title));
        line.pad_to(pad, 0);
        line.push_str(title, st.accent);
        for seg in &segs {
            push_segment(&mut line, seg, st, cols, true);
        }
    } else {
        line.push_str(title, st.accent);
        let started = line.width() > 0;
        for seg in &segs {
            push_segment(&mut line, seg, st, budget, started);
        }
    }
    vec![line]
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
            load1: Some(0.42),
            load5: Some(0.31),
            load15: Some(0.28),
            runqueue: Some((2, 8)),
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
            "deepsea",
            "zyclanium - spaceship",
            &host(),
            &ticks(),
            1.0,
            120,
            &st(),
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
        let lines = header_lines("deepsea", "t", &h, &ticks(), 1.0, 80, &st());
        assert!(lines[0].text().contains("cpu -"));
        assert!(lines[0].text().contains("mem -"));
    }

    /// spaceship's two lines: the title + loads, then the gauges.
    #[test]
    fn spaceship_wears_two_header_lines() {
        let lines = header_lines("spaceship", "zyclanium", &host(), &ticks(), 1.0, 100, &st());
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
            "deepsea",
            "zyclanium - spaceship",
            &host(),
            &ticks(),
            1.0,
            30,
            &st(),
        );
        let text = lines[0].text();
        assert!(text.contains("cpu 23%"), "the head stays: {text:?}");
        assert!(text_width(&text) <= 30, "nothing overflows: {text:?}");
    }

    /// pro right-aligns its title.
    #[test]
    fn pro_right_aligns_the_title() {
        let lines = header_lines("pro", "zyclanium", &host(), &ticks(), 1.0, 60, &st());
        let text = lines[0].text();
        assert!(
            text.trim_end().ends_with("zyclanium")
                || text.contains("zyclanium |")
                || text.contains("| zyclanium"),
            "the title rides right: {text:?}"
        );
        assert!(text.starts_with(' '), "padded on the left: {text:?}");
    }

    /// boring carries no header at all.
    #[test]
    fn boring_has_no_header() {
        let lines = header_lines("boring", "zyclanium", &host(), &ticks(), 1.0, 80, &st());
        assert!(lines.is_empty());
    }

    /// The footer: the loss certificate, the schedstats verdict,
    /// the theme and the keys; the WAIT-off verdict is loud.
    #[test]
    fn the_footer_names_the_verdicts_and_the_keys() {
        let mut h = host();
        h.knob = super::super::stats::Knob::Off;
        let footer = footer_line("spaceship", &h, &ticks(), 120, &st()).text();
        assert!(footer.contains("drop=0 evict=0 overflow=0"), "{footer:?}");
        assert!(
            footer.contains("schedstats off - WAIT unavailable"),
            "{footer:?}"
        );
        assert!(footer.contains("theme spaceship"));
        assert!(footer.contains("q quit"));
        let lossy = TickStats {
            drop: 3,
            ..TickStats::default()
        };
        let footer = footer_line("spaceship", &h, &lossy, 120, &st()).text();
        assert!(footer.contains("drop=3"), "{footer:?}");
    }

    /// A narrow footer clips with the marker, keeping the head
    /// (the verdicts) and losing the keys first.
    #[test]
    fn a_narrow_footer_clips_the_keys_first() {
        let footer = footer_line("spaceship", &host(), &ticks(), 40, &st());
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
        let footer = footer_line("spaceship", &h, &lossy, 60, &st);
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
}
