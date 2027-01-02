// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The floating windows, composited OVER the live frame inside the
//! alternate screen - never a second screen, never a mode switch.
//! Two windows live here:
//!   - the help overlay (the `h` key's window): it names the MVP
//!     key set and carries the one-line honesty note (the
//!     read-only contract, right where a lost user looks). The
//!     painter clips to the terminal: below the minimum size the
//!     overlay yields to the data (the degrade law: the optional
//!     surface drops first). Closing is `c` (only when open) or
//!     `h` again - both documented on the window itself;
//!   - the too-small notice (night-cybermaster-1, the owner's
//!     sizes; night-cybermaster-2, the owner's retune): under the
//!     terminal floor the frame still paints what fits, and a
//!     one-line window - "ups the screen, too small" - floats
//!     over it, centered both ways. The owner's pixel sizes
//!     translate at the standard 8x16 px cell: the medium
//!     reference, a 900x600 px window, is 112 columns by 37 rows;
//!     the floor, a 700x400 px window, is 87 columns by 25 rows.
//!     The notice rides while either side is under the floor -
//!     the classic 80x24 terminal (640x384 px at the cell) rides
//!     it, and the pty battery proves the centering live.

use super::line::{Line, text_width};
use super::render::DiffGrid;
use crate::tui::cosmic::Styles;

/// The overlay's content rows: (keys column, description). The
/// MVP key law's own reference.
const ROWS: [(&str, &str); 7] = [
    ("q", "quit"),
    ("t", "cycle theme colors"),
    ("f", "cycle framework"),
    ("s", "sort: cpu, mem, time, wait"),
    ("up / down", "scroll the process tree"),
    ("h", "toggle this help"),
    ("c", "close this help"),
];

/// The one-line honesty note under the keys (the read-only
/// contract, named where a lost user looks).
const NOTE: &str = "read-only: zyclanium never signals a process";

/// The terminal floor (the owner's 700x400 px window at the 8x16
/// px cell): under either side the floating notice rides.
pub const FLOOR_COLS: usize = 87;
pub const FLOOR_ROWS: usize = 25;
/// The medium reference (the owner's 900x600 px window at the
/// same cell): the deck fills from here up.
pub const MEDIUM_COLS: usize = 112;
pub const MEDIUM_ROWS: usize = 37;
/// The notice's one line.
pub const TOO_SMALL: &str = "ups the screen, too small";

/// Whether the terminal is under the floor (the notice rides).
pub fn too_small(rows: usize, cols: usize) -> bool {
    cols < FLOOR_COLS || rows < FLOOR_ROWS
}

/// Paint the too-small notice: a one-line window centered over
/// the frame when the terminal carries the box whole (three rows
/// by the line plus the walls and gutters; a two-row terminal
/// keeps the line and its bottom border; a one-row terminal keeps
/// the line alone - a border would overwrite it), else the bare
/// line, centered, clipped to whatever the terminal still shows.
/// Pure: paints cells.
pub fn paint_too_small(grid: &mut DiffGrid, rows: usize, cols: usize, st: &Styles) {
    if rows == 0 || cols == 0 {
        return;
    }
    let box_width = text_width(TOO_SMALL) + 4;
    if cols < box_width {
        // No room for the walls: the bare line, centered, clipped.
        // The vertical anchor centers a one-row window the same way
        // the box path centers a three-row one ((rows - height) / 2).
        let mut bare = Line::new();
        bare.push_str(TOO_SMALL, st.accent);
        let top = (rows - 1) / 2;
        grid.put_line(top, cols.saturating_sub(text_width(TOO_SMALL)) / 2, &bare);
        return;
    }
    let height = 3.min(rows);
    let top = (rows - height) / 2;
    let left = (cols - box_width) / 2;
    let mut row = top;
    if height == 3 {
        grid.put_line(
            row,
            left,
            &notice_border('\u{250c}', '\u{2510}', box_width, st),
        );
        row += 1;
    }
    grid.put_line(row, left, &notice_line(st.accent));
    // The bottom border shares the box with the line from height 2
    // up; at height 1 the line rides alone - a border on the same
    // row would overwrite the words the notice exists to say.
    if height >= 2 {
        grid.put_line(
            top + height - 1,
            left,
            &notice_border('\u{2514}', '\u{2518}', box_width, st),
        );
    }
}

/// The notice's one content row: the wall, the gutter, the words,
/// the gutter, the wall.
fn notice_line(accent: u8) -> Line {
    let mut line = Line::new();
    line.push('\u{2502}', accent);
    line.push(' ', 0);
    line.push_str(TOO_SMALL, accent);
    line.push(' ', 0);
    line.push('\u{2502}', accent);
    line
}

/// A horizontal border of `width` cells between two corners.
fn notice_border(left: char, right: char, width: usize, st: &Styles) -> Line {
    let mut border = Line::new();
    border.push(left, st.rule);
    for _ in 0..width.saturating_sub(2) {
        border.push('\u{2500}', st.rule);
    }
    border.push(right, st.rule);
    border
}

/// Paint the help overlay onto the grid, centered, when the
/// terminal can carry it (at least 7 rows and 24 columns; below
/// that the data keeps the screen - the optional surface drops
/// first). Pure: paints cells, returns nothing.
pub fn paint(grid: &mut DiffGrid, rows: usize, cols: usize, st: &Styles) {
    // The window's own width: the widest content line plus the
    // box's two walls and two gutters.
    let content_width = ROWS
        .iter()
        .map(|(k, d)| text_width(k) + 2 + text_width(d))
        .chain([text_width(NOTE)])
        .max()
        .unwrap_or(0);
    let width = (content_width + 4).min(cols.saturating_sub(2));
    let height = ROWS.len() + 3; // top border, keys, note, bottom border
    if rows < height || width < 20 {
        // Too small to carry the window honestly: no overlay.
        return;
    }
    let top = (rows - height) / 2;
    let left = (cols - width) / 2;

    // The top border with the title inline: + zyclanium keys ─+
    let title = "zyclanium keys";
    let mut border = Line::new();
    border.push('\u{250c}', st.rule);
    border.push(' ', 0);
    border.push_str(title, st.accent);
    border.push(' ', 0);
    let used = 2 + text_width(title) + 1 + 1;
    for _ in used..width - 1 {
        border.push('\u{2500}', st.rule);
    }
    border.push('\u{2510}', st.rule);
    grid.put_line(top, left, &border);

    // The keys.
    for (i, (key, desc)) in ROWS.iter().enumerate() {
        let mut line = Line::new();
        line.push('\u{2502}', st.rule);
        line.push(' ', 0);
        line.push_str(key, st.accent);
        let key_col = text_width(key);
        for _ in key_col..12 {
            line.push(' ', 0);
        }
        line.push_str(desc, 0);
        line.pad_to(width - 1, 0);
        line.push('\u{2502}', st.rule);
        grid.put_line(top + 1 + i, left, &line);
    }

    // The honesty note (dim; it is a promise, not a key).
    let mut note = Line::new();
    note.push('\u{2502}', st.rule);
    note.push(' ', 0);
    note.push_str(NOTE, st.dim);
    note.pad_to(width - 1, 0);
    note.push('\u{2502}', st.rule);
    grid.put_line(top + 1 + ROWS.len(), left, &note);

    // The bottom border carries the close hint.
    let hint = "c closes";
    let mut bottom = Line::new();
    bottom.push('\u{2514}', st.rule);
    bottom.push(' ', 0);
    bottom.push_str(hint, st.dim);
    bottom.push(' ', 0);
    let used = 2 + text_width(hint) + 1 + 1;
    for _ in used..width - 1 {
        bottom.push('\u{2500}', st.rule);
    }
    bottom.push('\u{2518}', st.rule);
    grid.put_line(top + height - 1, left, &bottom);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st() -> Styles {
        Styles::mono()
    }

    /// The overlay paints centered, boxed, and names the whole
    /// MVP key set plus the honesty note.
    #[test]
    fn the_overlay_paints_the_key_set() {
        let mut grid = DiffGrid::new(24, 80);
        paint(&mut grid, 24, 80, &st());
        let _ = grid.flush();
        let text = (0..24).map(|r| grid.painted_row(r)).collect::<Vec<_>>();
        let joined = text.join("\n");
        assert!(joined.contains("zyclanium keys"), "{joined:?}");
        for (key, desc) in ROWS {
            assert!(joined.contains(key), "the key {key} rides");
            assert!(joined.contains(desc), "the desc {desc} rides");
        }
        assert!(
            joined.contains("read-only: zyclanium never signals a process"),
            "the honesty note rides: {joined:?}"
        );
        assert!(joined.contains("c closes"), "the close hint rides");
        // Centered-ish: the box's corners exist on the screen.
        assert!(joined.contains('\u{250c}') && joined.contains('\u{2518}'));
    }

    /// A terminal too small to carry the window honestly gets no
    /// overlay - the data keeps the screen, nothing panics.
    #[test]
    fn a_tiny_terminal_drops_the_overlay() {
        let mut grid = DiffGrid::new(5, 20);
        paint(&mut grid, 5, 20, &st());
        let _ = grid.flush();
        for r in 0..5 {
            assert!(
                grid.painted_row(r).trim().is_empty(),
                "row {r} stays clear: {:?}",
                grid.painted_row(r)
            );
        }
        // Just above the floor it paints again (12x24).
        let mut grid = DiffGrid::new(12, 24);
        paint(&mut grid, 12, 24, &st());
        let _ = grid.flush();
        let joined = (0..12).map(|r| grid.painted_row(r)).collect::<String>();
        assert!(joined.contains("zyclanium keys"), "{joined:?}");
    }

    /// The overlay never paints past the terminal's edge (the
    /// 20x5..300x100 resize matrix's overlay arm).
    #[test]
    fn the_overlay_stays_inside_any_frame() {
        for (rows, cols) in [(8usize, 24usize), (24, 80), (40, 120), (100, 300)] {
            let mut grid = DiffGrid::new(rows, cols);
            paint(&mut grid, rows, cols, &st());
            let _ = grid.flush();
            for r in 0..rows {
                let line = grid.painted_row(r);
                assert!(
                    line.chars().count() <= cols,
                    "{rows}x{cols}: row {r} overflows: {line:?}"
                );
            }
        }
    }

    /// The floor: the owner's sizes at the 8x16 px cell
    /// (night-cybermaster-2's numbers: the 700x400 px floor, the
    /// 900x600 px medium). Under either side the notice rides; at
    /// or above it never does.
    #[test]
    fn the_floor_is_the_owners_window_sizes() {
        assert!(
            !too_small(MEDIUM_ROWS, MEDIUM_COLS),
            "the medium reference stands (900x600 px at the cell)"
        );
        assert!(
            too_small(FLOOR_ROWS - 1, MEDIUM_COLS),
            "a row under the floor rides, however wide"
        );
        assert!(!too_small(25, 87), "the floor itself stands");
        assert!(too_small(24, 87), "one row under");
        assert!(too_small(25, 86), "one column under");
        assert!(too_small(37, 86), "a wide-enough but short-enough mix");
        assert!(too_small(24, 300), "width never rescues height");
        assert!(
            too_small(24, 80),
            "the classic 80x24 terminal rides the notice (640x384 px, under the 700x400 px floor)"
        );
    }

    /// The notice paints its one line in a floating window,
    /// centered, and names the owner's words.
    #[test]
    fn the_notice_floats_over_the_frame() {
        let mut grid = DiffGrid::new(8, 60);
        paint_too_small(&mut grid, 8, 60, &st());
        let _ = grid.flush();
        let rows: Vec<String> = (0..8).map(|r| grid.painted_row(r)).collect();
        let at = rows
            .iter()
            .position(|r| r.contains(TOO_SMALL))
            .expect("the notice rides");
        assert!(rows[at].contains('\u{2502}'), "boxed: {:?}", rows[at]);
        assert!(
            rows[at - 1].contains('\u{250c}'),
            "the top border: {:?}",
            rows[at - 1]
        );
        assert!(
            rows[at + 1].contains('\u{2514}'),
            "the bottom border: {:?}",
            rows[at + 1]
        );
        // Centered: the same margin on both sides of the window.
        let left = rows[at].find('\u{2502}').unwrap();
        let right = 60 - rows[at].rfind('\u{2502}').unwrap() - 1;
        assert!(left.abs_diff(right) <= 1, "left {left}, right {right}");
    }

    /// A terminal smaller than the window still gets the line,
    /// clipped, never a panic and never an overflow. The one-row
    /// wide terminal (1x30) pins the height==1 law: the line
    /// rides alone - a border on its own row would overwrite the
    /// words.
    #[test]
    fn the_notice_clips_to_a_tiny_terminal() {
        for (rows, cols) in [
            (1usize, 1usize),
            (2, 1),
            (1, 10),
            (1, 30),
            (2, 20),
            (3, 28),
            (4, 6),
        ] {
            let mut grid = DiffGrid::new(rows, cols);
            paint_too_small(&mut grid, rows, cols, &st());
            let _ = grid.flush();
            let joined = (0..rows).map(|r| grid.painted_row(r)).collect::<String>();
            assert!(
                joined.contains(&TOO_SMALL[..cols.min(TOO_SMALL.len())]),
                "{rows}x{cols}: {joined:?}"
            );
            for r in 0..rows {
                assert!(
                    grid.painted_row(r).chars().count() <= cols,
                    "{rows}x{cols}: row {r}"
                );
            }
        }
    }
}
