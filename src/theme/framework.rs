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
//!                       accent — the pipe-friendly frame.
//!
//! The frame is the wrapper the views paint INSIDE; the palette
//! (the skin) is orthogonal — any palette rides any framework.

use crate::tui::render::DiffGrid;

/// The layout a framework resolves to (the paint parameters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The header's prefix glyph row (None: no header).
    pub header: Option<String>,
    /// The border style (None: none).
    pub border: Border,
    /// A rule line between header and body (None: none).
    pub rule: Option<char>,
    /// The header's title alignment (pro renders right-aligned).
    pub right_align: bool,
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
            header: Some(String::new()),
            border: Border::None,
            rule: Some('─'),
            right_align: false,
        }),
        "spaceship" => Some(Frame {
            header: Some(String::new()),
            border: Border::None,
            rule: Some('═'),
            right_align: false,
        }),
        "sci-fi" => Some(Frame {
            header: Some(String::new()),
            border: Border::Double,
            rule: Some('┄'),
            right_align: false,
        }),
        "pro" => Some(Frame {
            header: Some(String::new()),
            border: Border::None,
            rule: Some('─'),
            right_align: true,
        }),
        "boring" => Some(Frame {
            header: None,
            border: Border::None,
            rule: None,
            right_align: false,
        }),
        _ => None,
    }
}

/// Paint a frame's chrome around the body's row budget: returns
/// the body's first grid row (after the header/rule/borders) and
/// the body's row budget. The caller paints the view inside.
pub fn paint_frame(grid: &mut DiffGrid, framework: &str, title: &str) -> (usize, usize) {
    let frame = match frame_for(framework) {
        Some(f) => f,
        None => {
            // The unreachable-by-CLI arm; paint nothing, the body
            // starts at row 0 (the refusal happened at parse).
            return (0, grid_rows(grid));
        }
    };
    let cols = grid_cols(grid);
    let rows = grid_rows(grid);
    let mut top = 0usize;
    match frame.border {
        Border::Double => {
            // ╔════╗
            grid.put_str(
                0,
                0,
                &format!("╔{}╗", "═".repeat(cols.saturating_sub(2))),
                0,
            );
            top = 1;
        }
        Border::None => {}
    }
    let mut used = top;
    if frame.header.is_some() {
        // The header line: the title, framed per family; pro
        // right-aligns (the clean-tables look: labels hug the
        // numbers' edge).
        let line = match frame.border {
            Border::Double => format!("║ {title} ║"),
            Border::None if frame.right_align => {
                let pad = cols.saturating_sub(title.chars().count());
                format!("{}{title}", " ".repeat(pad))
            }
            Border::None => title.to_string(),
        };
        grid.put_str(used, 0, &line, 0);
        used += 1;
    }
    if let Some(rule) = frame.rule {
        let line = match frame.border {
            Border::Double => format!("║{}║", rule.to_string().repeat(cols.saturating_sub(2))),
            Border::None => rule.to_string().repeat(cols),
        };
        grid.put_str(used, 0, &line, 0);
        used += 1;
    }
    let mut bottom_pad = 0usize;
    if frame.border == Border::Double {
        // Reserve the bottom border row.
        bottom_pad = 1;
    }
    (used, rows.saturating_sub(used + bottom_pad))
}

/// The grid's row count (the helper the frame needs; DiffGrid's
/// own rows field is private - this reads through painted_row's
/// bounds logic by asking for the size the painter exposes).
fn grid_rows(grid: &DiffGrid) -> usize {
    // The painted_row returns "" past the end; walk down from a
    // known cap is wasteful - instead the frame module trusts the
    // caller's TuiState... but the grid knows. Expose via probe:
    grid.row_count()
}

/// The grid's column count.
fn grid_cols(grid: &DiffGrid) -> usize {
    grid.col_count()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut firsts = Vec::new();
        for name in ["deepsea", "spaceship", "sci-fi", "pro", "boring"] {
            let mut grid = DiffGrid::new(24, 80);
            let (top, _budget) = paint_frame(&mut grid, name, "zyclanium");
            let _ = grid.flush();
            // The chrome's signature: rows 0..top (empty rows for
            // boring - its signature IS emptiness).
            let sig: Vec<String> = (0..3).map(|r| grid.painted_row(r)).collect();
            firsts.push((name.to_string(), top, sig));
        }
        // Pairwise distinct signatures.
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

    /// deepsea: one-line header + single rule, no border.
    #[test]
    fn deepsea_is_one_line_and_a_rule() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, budget) = paint_frame(&mut grid, "deepsea", "zyclanium");
        let _ = grid.flush();
        assert_eq!(top, 2, "header + rule");
        assert_eq!(budget, 22, "the body gets the rest");
        assert!(grid.painted_row(0).starts_with("zyclanium"));
        assert!(grid.painted_row(1).starts_with('─'));
    }

    /// spaceship: the double rule (the dashboard's ═).
    #[test]
    fn spaceship_uses_the_double_rule() {
        let mut grid = DiffGrid::new(24, 80);
        let _ = paint_frame(&mut grid, "spaceship", "zyclanium");
        let _ = grid.flush();
        assert!(grid.painted_row(1).starts_with('═'), "the dashboard rule");
    }

    /// sci-fi: the double-line box wraps the frame.
    #[test]
    fn scifi_wraps_in_a_double_box() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, budget) = paint_frame(&mut grid, "sci-fi", "zyclanium");
        let _ = grid.flush();
        assert!(grid.painted_row(0).starts_with('╔'), "the box top");
        assert_eq!(top, 3, "border + header + rule");
        assert_eq!(
            budget,
            24 - 4,
            "the body loses top chrome AND the bottom border"
        );
        // The bottom border row is reserved (painted by the caller
        // on flush; the budget accounts for it).
    }

    /// pro: thin rule only, no border (like deepsea but the
    /// signature differs via the title's alignment - pinned by
    /// the distinct-chrome test above).
    #[test]
    fn pro_is_a_thin_rule() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, _) = paint_frame(&mut grid, "pro", "zyclanium");
        let _ = grid.flush();
        assert_eq!(top, 2);
        assert!(grid.painted_row(1).starts_with('─'));
    }

    /// boring: NO chrome at all - the body starts at row 0.
    #[test]
    fn boring_has_no_chrome() {
        let mut grid = DiffGrid::new(24, 80);
        let (top, budget) = paint_frame(&mut grid, "boring", "zyclanium");
        let _ = grid.flush();
        assert_eq!(top, 0, "no header, no rule, no border");
        assert_eq!(budget, 24, "the full viewport");
        assert!(grid.painted_row(0).trim().is_empty());
    }

    /// The refusal text names the legal list (the CLI's error).
    #[test]
    fn the_cli_refusal_names_the_legal_list() {
        let err = crate::cli::Cli::parse(["--theme-framework", "xyz"]).unwrap_err();
        assert!(err.message().contains("xyz"));
        // The message must name every legal framework.
        for name in ["deepsea", "spaceship", "sci-fi", "pro", "boring"] {
            assert!(
                err.message().contains(name),
                "the refusal lists {name}: {}",
                err.message()
            );
        }
    }
}
