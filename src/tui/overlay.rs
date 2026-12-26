// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The help overlay (the `h` key's window): a floating,
//! box-drawing frame composited OVER the live frame inside the
//! alternate screen - never a second screen, never a mode switch.
//! It names the MVP key set and carries the one-line honesty note
//! (the read-only contract, right where a lost user looks). The
//! painter clips to the terminal: below the minimum size the
//! overlay yields to the data (the degrade law: the optional
//! surface drops first). Closing is `c` (only when open) or `h`
//! again - both documented on the window itself.

use super::line::{Line, text_width};
use super::render::DiffGrid;
use crate::tui::chrome::Styles;

/// The overlay's content rows: (keys column, description). The
/// MVP key law's own reference.
const ROWS: [(&str, &str); 6] = [
    ("q", "quit"),
    ("t", "cycle theme colors"),
    ("f", "cycle framework"),
    ("up / down", "scroll the process tree"),
    ("h", "toggle this help"),
    ("c", "close this help"),
];

/// The one-line honesty note under the keys (the read-only
/// contract, named where a lost user looks).
const NOTE: &str = "read-only: zyclanium never signals a process";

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
}
