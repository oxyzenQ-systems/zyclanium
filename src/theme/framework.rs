// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The framework layouts: the tulang naga (the bones) - WHAT goes
//! where. Five locked layouts, each painting the SAME data through
//! a different frame:
//!
//!   oQs               - the hadal design: zero decoration, one-line
//!                       header, a horizontal hairline stratum
//!                       under the header and above the footer;
//!   spaceship         - the orrery design: a two-row dashboard
//!                       header over a double rule, the table
//!                       below;
//!   focus             - the vellum design: the editorial ledger's
//!                       one-line masthead over a hairline;
//!   cyberblade        - the spire design: the twin-spire split's
//!                       header line (the split body itself paints
//!                       through the spire panel);
//!   oQs-cosmic        - the luxury deck (the default since
//!                       night-cybermaster-1): the cpu line and the
//!                       thread grid on top, the memory and swap
//!                       decks under them, the hadal tree below.
//!
//! The frame paints the STRUCTURE (the rules, the cosmic rows'
//! placement, the footer's reservation); the cosmic
//! (src/tui/cosmic/mod.rs) builds the header's content lines and the
//! footer's line. The palette (the skin) is orthogonal - any
//! palette rides any framework.

use crate::tui::line::Line;
use crate::tui::render::DiffGrid;

/// The layout a framework resolves to (the paint parameters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// How many header rows the framework carries (cosmic paints
    /// the content; 0 = no header).
    pub header_rows: usize,
    /// A rule line between header and body (None: none).
    pub rule: Option<char>,
    /// The footer row (the honesty line) is reserved.
    pub footer: bool,
}

/// Resolve a framework name to its frame (None: unknown name -
/// the CLI refuses those with the legal list; this is the
/// second gate).
pub fn frame_for(name: &str) -> Option<Frame> {
    match name {
        "oQs" => Some(Frame {
            header_rows: 1,
            rule: Some('─'),
            footer: true,
        }),
        "spaceship" => Some(Frame {
            // The orrery dashboard: arcs, labels, satellites,
            // orbit dots - four rows over the double rule.
            header_rows: 4,
            rule: Some('═'),
            footer: true,
        }),
        "focus" => Some(Frame {
            // The vellum pair: masthead + hairline gauges, closed
            // by the masthead's double rule.
            header_rows: 2,
            rule: Some('═'),
            footer: true,
        }),
        "cyberblade" => Some(Frame {
            header_rows: 1,
            // The spire carries no horizontal stratum: the header
            // flows straight into the split body (the vertical
            // divider paints with the spire panel).
            rule: None,
            footer: true,
        }),
        "oQs-cosmic" => Some(Frame {
            // The cosmic deck: the row count adapts to the thread
            // grid the data and the terminal's height bring (the
            // title, the cpu line, zero to eight grid rows, the two
            // decks, the rates: six to fourteen rows). The field
            // names the shape, not a promise.
            header_rows: 7,
            rule: Some('─'),
            footer: true,
        }),
        _ => None,
    }
}

/// The body's column margins for a framework at a terminal size:
/// cyberblade (the spire) reserves its right telemetry panel -
/// 38% of the columns when wide, a 12-column collapse from 60 to
/// 99, nothing below 60 (the panel hides, the tree keeps the
/// whole width). Every other frame runs the open body.
pub fn body_margins(framework: &str, _rows: usize, cols: usize) -> (usize, usize) {
    if framework != "cyberblade" {
        return (0, 0);
    }
    if cols < 60 {
        (0, 0)
    } else if cols < 100 {
        (0, 12)
    } else {
        (0, (cols * 38 / 100).max(20))
    }
}

/// Paint a frame's cosmic around the body's row budget: the
/// header rows' content lines, the rule (in the ramp's mid step),
/// the footer. Returns the body's first grid row and the body's
/// row budget (the footer's row already excluded).
pub fn paint_frame(
    grid: &mut DiffGrid,
    framework: &str,
    header: &[Line],
    footer: Option<&Line>,
    styles: &crate::tui::cosmic::Styles,
) -> (usize, usize) {
    let frame = match frame_for(framework) {
        Some(f) => f,
        None => {
            // The unreachable-by-CLI arm; paint nothing, the body
            // starts at row 0 (the refusal happened at parse).
            return (0, grid.row_count());
        }
    };
    let cols = grid.col_count();
    let rows = grid.row_count();
    let mut used = 0usize;
    for line in header {
        grid.put_line(used, 0, &full_width(line, cols));
        used += 1;
    }
    if let Some(rule) = frame.rule {
        let mut line = Line::new();
        for _ in 0..cols {
            line.push(rule, styles.rule);
        }
        grid.put_line(used, 0, &full_width(&line, cols));
        used += 1;
    }
    // The footer owns the last row (when the framework wears one
    // and the terminal keeps a body besides).
    let footer_rows = if frame.footer && footer.is_some() && rows >= used + 2 {
        1
    } else {
        0
    };
    if footer_rows == 1 {
        grid.put_line(
            rows - 1,
            0,
            &full_width(footer.expect("checked above"), cols),
        );
    }
    (used, rows.saturating_sub(used + footer_rows))
}

/// Pad a content line full-width, cells verbatim: a re-push would
/// double every wide glyph's tail.
fn full_width(line: &Line, cols: usize) -> Line {
    let mut out = Line::new();
    for &(ch, style) in line.cells() {
        out.push_raw(ch, style);
    }
    out.pad_to(cols, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare_lines(n: usize, title: &str) -> Vec<Line> {
        (0..n)
            .map(|_| {
                let mut l = Line::new();
                l.push_str(title, 0);
                l
            })
            .collect()
    }

    fn mono() -> crate::tui::cosmic::Styles {
        crate::tui::cosmic::Styles::mono()
    }

    /// All five frameworks resolve; the retired names and unknown
    /// names do not.
    #[test]
    fn the_five_resolve_and_the_rest_refuse() {
        for name in ["oQs", "spaceship", "focus", "cyberblade", "oQs-cosmic"] {
            assert!(frame_for(name).is_some(), "{name} must resolve");
        }
        assert!(
            frame_for("oQs-2").is_none(),
            "the replaced gauge stack refuses"
        );
        assert!(frame_for("deepsea").is_none(), "the retired set refuses");
        assert!(frame_for("sci-fi").is_none());
        assert!(frame_for("pro").is_none());
        assert!(frame_for("boring").is_none());
        assert!(frame_for("xyz").is_none());
        assert!(frame_for("oqs").is_none(), "the brand mark keeps its Q");
    }

    /// Each framework paints a DISTINCT cosmic on the same grid:
    /// no two frameworks' first rows are identical.
    #[test]
    fn every_framework_paints_distinct_cosmic() {
        use crate::tui::cosmic;
        use crate::tui::stats;
        let host = stats::HostStats {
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
            per_core_burst: Vec::new(),
            cpu_burst: crate::tui::burst::Burst::None,
            uptime_secs: Some(200_000),
            cores: 0,
            swap_kinds: Vec::new(),
            knob: stats::Knob::On,
        };
        let ticks = stats::TickStats::default();
        let mut firsts = Vec::new();
        for name in ["oQs", "spaceship", "focus", "cyberblade", "oQs-cosmic"] {
            let mut grid = DiffGrid::new(24, 80);
            let header = cosmic::header_lines(
                name,
                "zyclanium",
                &host,
                &ticks,
                1.0,
                80,
                24,
                &mono(),
                false,
            );
            let footer =
                cosmic::footer_line("oQs", &host, &ticks, 80, &mono(), crate::tui::SortKey::Cpu);
            let (top, _budget) = paint_frame(&mut grid, name, &header, Some(&footer), &mono());
            let _ = grid.flush();
            let sig: Vec<String> = (0..3).map(|r| grid.painted_row(r)).collect();
            firsts.push((name.to_string(), top, sig));
        }
        for i in 0..firsts.len() {
            for j in (i + 1)..firsts.len() {
                let (n1, t1, s1) = &firsts[i];
                let (n2, t2, s2) = &firsts[j];
                assert!(
                    s1 != s2 || t1 != t2,
                    "{n1} and {n2} paint the same cosmic - the frameworks must differ"
                );
            }
        }
    }

    /// oQs: one-line header + single hairline rule + a footer row,
    /// the body between.
    #[test]
    fn oqs_is_header_rule_footer() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, budget) = paint_frame(
            &mut grid,
            "oQs",
            &bare_lines(1, "zyclanium"),
            Some(&bare_lines(1, "footer")[0]),
            &mono(),
        );
        let _ = grid.flush();
        assert_eq!(top, 2, "header + rule");
        assert_eq!(budget, 21, "the body gets the rest minus the footer");
        assert!(grid.painted_row(0).starts_with("zyclanium"));
        assert!(grid.painted_row(1).starts_with('─'), "the hairline stratum");
        assert!(grid.painted_row(23).starts_with("footer"));
    }

    /// spaceship: four header rows and the double rule (the
    /// orrery dashboard's strata).
    #[test]
    fn spaceship_uses_four_rows_and_the_double_rule() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, _) = paint_frame(
            &mut grid,
            "spaceship",
            &bare_lines(4, "zyclanium"),
            Some(&bare_lines(1, "footer")[0]),
            &mono(),
        );
        let _ = grid.flush();
        assert_eq!(top, 5, "four header rows + rule");
        assert!(grid.painted_row(4).starts_with('═'), "the double rule");
        assert!(grid.painted_row(23).starts_with("footer"));
    }

    /// focus closes its masthead pair with the double rule
    /// (vellum); cyberblade's header flows straight into the
    /// split body (spire: no horizontal stratum).
    #[test]
    fn focus_and_cyberblade_carry_their_own_masthead_shapes() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, budget) = paint_frame(
            &mut grid,
            "focus",
            &bare_lines(2, "zyclanium"),
            Some(&bare_lines(1, "footer")[0]),
            &mono(),
        );
        let _ = grid.flush();
        assert_eq!(top, 3, "masthead pair + the double rule");
        assert_eq!(budget, 20);
        assert!(grid.painted_row(2).starts_with('═'), "the masthead rule");

        let mut grid = DiffGrid::new(24, 80);
        let (top, budget) = paint_frame(
            &mut grid,
            "cyberblade",
            &bare_lines(1, "zyclanium"),
            Some(&bare_lines(1, "footer")[0]),
            &mono(),
        );
        let _ = grid.flush();
        assert_eq!(top, 1, "the header, then the body directly");
        assert_eq!(budget, 22);
        assert!(
            !grid.painted_row(1).starts_with('─'),
            "no horizontal stratum under the spire's header"
        );
    }

    /// oQs-cosmic: the cosmic deck closes with the same hairline
    /// stratum oQs wears, the footer below.
    #[test]
    fn cosmic_closes_with_the_hairline_rule() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, budget) = paint_frame(
            &mut grid,
            "oQs-cosmic",
            &bare_lines(5, "zyclanium"),
            Some(&bare_lines(1, "footer")[0]),
            &mono(),
        );
        let _ = grid.flush();
        assert_eq!(top, 6, "the gauge stack + rule");
        assert_eq!(budget, 17);
        assert!(grid.painted_row(5).starts_with('─'), "the hairline rule");
        assert!(grid.painted_row(23).starts_with("footer"));
    }

    /// A tiny terminal (no room for a body plus a footer): the
    /// footer yields, the body keeps everything below the cosmic.
    #[test]
    fn a_tiny_terminal_drops_the_footer() {
        let mut grid = DiffGrid::new(3, 80);
        let (top, budget) = paint_frame(
            &mut grid,
            "oQs",
            &bare_lines(1, "zyclanium"),
            Some(&bare_lines(1, "footer")[0]),
            &mono(),
        );
        let _ = grid.flush();
        assert_eq!(top, 2);
        assert_eq!(budget, 1, "the body keeps the last row");
        assert!(grid.painted_row(2).trim().is_empty(), "the footer yielded");
    }
}
