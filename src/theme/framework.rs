// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX21 framework layouts: the tulang naga (the bones) —
//! WHAT goes where. Five locked layouts, each painting the SAME
//! data through a different frame:
//!
//!   deepsea (default) - one-line header, dense body, no
//!                       decorative borders;
//!   spaceship         - dashboard header (gauges + load), a
//!                       rule, the body below;
//!   sci-fi            - double-line box borders around the
//!                       whole frame;
//!   pro               - thin dividers, right-aligned numbers,
//!                       zero decoration;
//!   boring            - plain columns, no bars, no borders, no
//!                       accent, no chrome - the pipe-friendly
//!                       frame.
//!
//! The frame paints the STRUCTURE (the borders, the rules, the
//! chrome rows' placement, the footer's reservation); the chrome
//! (src/tui/chrome.rs) builds the header's content lines and the
//! footer's line. The palette (the skin) is orthogonal - any
//! palette rides any framework.

use crate::tui::line::Line;
use crate::tui::render::DiffGrid;

/// The layout a framework resolves to (the paint parameters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// How many header rows the framework carries (chrome paints
    /// the content; 0 = no header).
    pub header_rows: usize,
    /// The border style (None: none).
    pub border: Border,
    /// A rule line between header and body (None: none).
    pub rule: Option<char>,
    /// The footer row (the honesty line) is reserved; boring
    /// runs bare.
    pub footer: bool,
}

/// The border family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Border {
    /// No border (deepsea, pro, boring).
    None,
    /// Double-line box (sci-fi).
    Double,
}

/// Resolve a framework name to its frame (None: unknown name —
/// the CLI refuses those with the legal list; this is the
/// second gate).
pub fn frame_for(name: &str) -> Option<Frame> {
    match name {
        "deepsea" => Some(Frame {
            header_rows: 1,
            border: Border::None,
            rule: Some('─'),
            footer: true,
        }),
        "spaceship" => Some(Frame {
            header_rows: 2,
            border: Border::None,
            rule: Some('═'),
            footer: true,
        }),
        "sci-fi" => Some(Frame {
            header_rows: 1,
            border: Border::Double,
            rule: Some('┄'),
            footer: true,
        }),
        "pro" => Some(Frame {
            header_rows: 1,
            border: Border::None,
            rule: Some('─'),
            footer: true,
        }),
        "boring" => Some(Frame {
            header_rows: 0,
            border: Border::None,
            rule: None,
            footer: false,
        }),
        _ => None,
    }
}

/// The body's column margins for a framework at a terminal size:
/// sci-fi's box walls take one cell on each side (and degrade to
/// no box at all below 6 rows or 12 columns - a box that cannot
/// hold a body is noise, not chrome). paint_frame and the loop
/// share this helper, so the walls and the body's margins always
/// agree.
pub fn body_margins(framework: &str, rows: usize, cols: usize) -> (usize, usize) {
    match frame_for(framework) {
        Some(f) if f.border == Border::Double && rows >= 6 && cols >= 12 => (1, 1),
        _ => (0, 0),
    }
}

/// Paint a frame's chrome around the body's row budget: the top
/// border (sci-fi), the header rows' content lines, the rule (in
/// the ramp's mid step), the footer, the box's bottom wall and -
/// for the boxed frame - the side walls along the body's rows.
/// Returns the body's first grid row and the body's row budget
/// (the footer's and walls' rows already excluded).
pub fn paint_frame(
    grid: &mut DiffGrid,
    framework: &str,
    header: &[Line],
    footer: Option<&Line>,
    styles: &crate::tui::chrome::Styles,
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
    let boxed = body_margins(framework, rows, cols).0 == 1;
    let bottom_wall = if boxed { 1 } else { 0 };
    let mut used = 0usize;
    if boxed {
        // ╔════╗
        let mut top = Line::new();
        top.push('╔', 0);
        for _ in 0..cols.saturating_sub(2) {
            top.push('═', 0);
        }
        top.push('╗', 0);
        grid.put_line(0, 0, &top);
        used = 1;
    }
    for line in header {
        grid.put_line(used, 0, &wrapped(line, boxed, cols));
        used += 1;
    }
    if let Some(rule) = frame.rule {
        let mut line = Line::new();
        for _ in 0..cols.saturating_sub(if boxed { 2 } else { 0 }) {
            line.push(rule, styles.rule);
        }
        grid.put_line(used, 0, &wrapped(&line, boxed, cols));
        used += 1;
    }
    // The footer owns the row above the bottom wall (when the
    // framework wears one and the terminal keeps a body besides).
    let footer_rows = if frame.footer && footer.is_some() && rows >= used + bottom_wall + 2 {
        1
    } else {
        0
    };
    if footer_rows == 1 {
        let at = rows - 1 - bottom_wall;
        grid.put_line(at, 0, &wrapped(footer.expect("checked above"), boxed, cols));
    }
    if boxed {
        // ╚════╝
        let mut bottom = Line::new();
        bottom.push('╚', 0);
        for _ in 0..cols.saturating_sub(2) {
            bottom.push('═', 0);
        }
        bottom.push('╝', 0);
        grid.put_line(rows - 1, 0, &bottom);
        // The body's side walls: one cell on each edge of every
        // body row (the body paints between them - its lines are
        // budgeted to cols - 2 and land at column 1).
        let body_top = used;
        let body_rows = rows - used - footer_rows - bottom_wall;
        for r in body_top..body_top + body_rows {
            let mut walls = Line::new();
            walls.push('║', 0);
            walls.pad_to(cols - 1, 0);
            walls.push('║', 0);
            grid.put_line(r, 0, &walls);
        }
    }
    (used, rows.saturating_sub(used + footer_rows + bottom_wall))
}

/// Frame a content line with the box's side walls (sci-fi), or
/// pad it full-width (the open frames). The cells copy verbatim:
/// a re-push would double every wide glyph's tail.
fn wrapped(line: &Line, boxed: bool, cols: usize) -> Line {
    let mut out = Line::new();
    if boxed {
        out.push('║', 0);
        out.push(' ', 0);
        for &(ch, style) in line.cells().iter().take(cols.saturating_sub(4)) {
            out.push_raw(ch, style);
        }
        out.pad_to(cols.saturating_sub(1), 0);
        out.push('║', 0);
        out
    } else {
        for &(ch, style) in line.cells() {
            out.push_raw(ch, style);
        }
        out.pad_to(cols, 0);
        out
    }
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

    fn mono() -> crate::tui::chrome::Styles {
        crate::tui::chrome::Styles::mono()
    }

    /// All five frameworks resolve; unknown names do not.
    #[test]
    fn the_five_resolve_and_the_rest_refuse() {
        for name in ["deepsea", "spaceship", "sci-fi", "pro", "boring"] {
            assert!(frame_for(name).is_some(), "{name} must resolve");
        }
        assert!(frame_for("xyz").is_none());
        assert!(frame_for("scifi").is_none(), "the hyphenless form refuses");
    }

    /// Each framework paints a DISTINCT chrome on the same grid:
    /// no two frameworks' first rows are identical.
    #[test]
    fn every_framework_paints_distinct_chrome() {
        use crate::tui::chrome;
        use crate::tui::stats;
        let host = stats::HostStats {
            cpu_pct: Some(23.0),
            mem_pct: Some(41.0),
            load1: Some(0.42),
            load5: Some(0.31),
            load15: Some(0.28),
            runqueue: Some((2, 8)),
            knob: stats::Knob::On,
        };
        let ticks = stats::TickStats::default();
        let mut firsts = Vec::new();
        for name in ["deepsea", "spaceship", "sci-fi", "pro", "boring"] {
            let mut grid = DiffGrid::new(24, 80);
            let header = chrome::header_lines(name, "zyclanium", &host, &ticks, 1.0, 80, &mono());
            let footer = chrome::footer_line("spaceship", &host, &ticks, 80, &mono());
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
                    "{n1} and {n2} paint the same chrome - the frameworks must differ"
                );
            }
        }
    }

    /// deepsea: one-line header + single rule + a footer row, the
    /// body between.
    #[test]
    fn deepsea_is_header_rule_footer() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, budget) = paint_frame(
            &mut grid,
            "deepsea",
            &bare_lines(1, "zyclanium"),
            Some(&bare_lines(1, "footer")[0]),
            &mono(),
        );
        let _ = grid.flush();
        assert_eq!(top, 2, "header + rule");
        assert_eq!(budget, 21, "the body gets the rest minus the footer");
        assert!(grid.painted_row(0).starts_with("zyclanium"));
        assert!(grid.painted_row(1).starts_with('─'));
        assert!(grid.painted_row(23).starts_with("footer"));
    }

    /// spaceship: two header rows and the double rule.
    #[test]
    fn spaceship_uses_two_rows_and_the_double_rule() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, _) = paint_frame(
            &mut grid,
            "spaceship",
            &bare_lines(2, "zyclanium"),
            Some(&bare_lines(1, "footer")[0]),
            &mono(),
        );
        let _ = grid.flush();
        assert_eq!(top, 3, "two header rows + rule");
        assert!(grid.painted_row(2).starts_with('═'), "the dashboard rule");
        assert!(grid.painted_row(23).starts_with("footer"));
    }

    /// sci-fi: the double-line box wraps header, rule and body.
    #[test]
    fn scifi_wraps_in_a_double_box() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, budget) = paint_frame(
            &mut grid,
            "sci-fi",
            &bare_lines(1, "zyclanium"),
            Some(&bare_lines(1, "footer")[0]),
            &mono(),
        );
        let _ = grid.flush();
        assert!(grid.painted_row(0).starts_with('╔'), "the top wall");
        assert!(
            grid.painted_row(1).starts_with("║ zyclanium"),
            "the framed header"
        );
        assert!(grid.painted_row(1).ends_with('║'), "the right wall");
        assert!(grid.painted_row(2).starts_with('║'), "the framed rule");
        assert!(grid.painted_row(3).starts_with('║'), "the body's left wall");
        assert!(grid.painted_row(3).ends_with('║'), "the body's right wall");
        assert_eq!(top, 3);
        assert_eq!(budget, 24 - 3 - 1 - 1, "the body sits between the walls");
        assert!(
            grid.painted_row(22).starts_with("║ footer"),
            "the framed footer: {:?}",
            grid.painted_row(22)
        );
        assert!(
            grid.painted_row(23).starts_with('╚'),
            "the bottom wall: {:?}",
            grid.painted_row(23)
        );
    }

    /// A tiny terminal (no room for a body plus a footer): the
    /// footer yields, the body keeps everything below the chrome.
    #[test]
    fn a_tiny_terminal_drops_the_footer() {
        let mut grid = DiffGrid::new(3, 80);
        let (top, budget) = paint_frame(
            &mut grid,
            "deepsea",
            &bare_lines(1, "zyclanium"),
            Some(&bare_lines(1, "footer")[0]),
            &mono(),
        );
        let _ = grid.flush();
        assert_eq!(top, 2);
        assert_eq!(budget, 1, "the body keeps the last row");
        assert!(grid.painted_row(2).trim().is_empty(), "the footer yielded");
    }

    /// boring paints nothing: bare rows, no footer.
    #[test]
    fn boring_paints_nothing() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, budget) = paint_frame(&mut grid, "boring", &[], None, &mono());
        let _ = grid.flush();
        assert_eq!(top, 0);
        assert_eq!(budget, 24);
        assert!(grid.painted_row(0).trim().is_empty());
    }
}
