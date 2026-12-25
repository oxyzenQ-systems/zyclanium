// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX15 diff renderer (the cosmostrix pattern, ported, not
//! depended on): a cell grid double buffer, a dirty map, a diff
//! emitter that only writes CHANGED spans, an SGR cache that
//! never re-emits the same color twice in a row, and the idle
//! frame skip - a frame identical to the last emits ZERO bytes.
//!
//! The laws, unit-pinned below:
//!   - a repeat frame is byte-identical to the previous -> the
//!     emitter returns an EMPTY string (zero I/O, the idle skip);
//!   - only changed CELLS ride the output, cursor-jumped;
//!   - SGR state is cached: consecutive same-style runs emit the
//!     style once, not per cell;
//!   - the grid never grows past its allocation: writes outside
//!     the grid are dropped (the 1x1 extreme is legal).

/// One cell: the glyph plus its SGR style index (0 = plain; the
/// index maps to the style table the caller registered).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub glyph: char,
    pub style: u8,
}

impl Cell {
    pub fn plain(glyph: char) -> Self {
        Self { glyph, style: 0 }
    }
}

/// The double-buffered grid: `front` is what the terminal last
/// SAW, `back` is what it should see. The diff is front->back;
/// after a flush they swap.
pub struct DiffGrid {
    cols: usize,
    rows: usize,
    front: Vec<Cell>,
    back: Vec<Cell>,
    /// The SGR sequences, by style index (0 = the empty string:
    /// plain text, the reset style).
    styles: Vec<String>,
    /// The style index the cursor currently wears (the cache:
    /// consecutive same-style cells do not re-emit SGR).
    cur_style: u8,
    /// The cursor row/col the emitter last left the terminal at.
    cur_row: usize,
    cur_col: usize,
    /// Diagnostics for the tests and the idle counter: how many
    /// bytes the last flush emitted.
    last_emit_bytes: usize,
    /// How many consecutive frames were idle (zero bytes) - the
    /// idle-skip witness.
    pub idle_frames: u64,
}

impl DiffGrid {
    /// A grid of `rows` x `cols` plain spaces, one style (plain).
    pub fn new(rows: usize, cols: usize) -> Self {
        let n = rows * cols;
        Self {
            cols,
            rows,
            front: vec![Cell::plain(' '); n],
            back: vec![Cell::plain(' '); n],
            styles: vec![String::new()],
            cur_style: 0,
            cur_row: 0,
            cur_col: 0,
            last_emit_bytes: 0,
            idle_frames: 0,
        }
    }

    /// Register a style, get its index (for the style table the
    /// caller paints cells with).
    pub fn register_style(&mut self, sgr: &str) -> u8 {
        self.styles.push(sgr.to_string());
        (self.styles.len() - 1) as u8
    }

    /// Write one cell into the BACK buffer (out-of-grid writes
    /// are dropped - the grid is the viewport's truth).
    pub fn put(&mut self, row: usize, col: usize, cell: Cell) {
        if row >= self.rows || col >= self.cols {
            return;
        }
        self.back[row * self.cols + col] = cell;
    }

    /// Write a string starting at (row, col), clipped at the
    /// grid's right edge (no wrap - the caller owns layout).
    pub fn put_str(&mut self, row: usize, col: usize, text: &str, style: u8) {
        for (i, ch) in text.chars().enumerate() {
            self.put(row, col + i, Cell { glyph: ch, style });
        }
    }

    /// Flush: walk front->back, emit ONLY the changed cells as
    /// cursor jumps + spans, swap the buffers. Returns the bytes
    /// to write ("" when nothing changed - the idle skip).
    pub fn flush(&mut self) -> String {
        let mut out = String::new();
        // The run coalescing: a run ends when the style changes,
        // the cursor must jump, or a cell in between is clean.
        let mut run_style: Option<u8> = None;
        let mut run_open = false;
        for row in 0..self.rows {
            for col in 0..self.cols {
                let idx = row * self.cols + col;
                if self.front[idx] == self.back[idx] {
                    // Clean cell: close any open run.
                    run_open = false;
                    continue;
                }
                // Dirty cell: jump if the cursor is not already
                // at (row, col) - a fresh jump closes the run.
                let cursor_here = self.cur_row == row && self.cur_col == col;
                if !cursor_here {
                    run_open = false;
                    out.push_str(&format!("\x1b[{};{}H", row + 1, col + 1));
                    self.cur_row = row;
                    self.cur_col = col;
                }
                let cell = self.back[idx].clone();
                if run_style != Some(cell.style) || !run_open {
                    // Close the previous style span, open the new.
                    out.push_str(&self.styles[cell.style as usize]);
                    run_style = Some(cell.style);
                    run_open = true;
                    self.cur_style = cell.style;
                }
                out.push(cell.glyph);
                self.cur_col += 1;
            }
            // End of row: the cursor conceptually wraps; force a
            // jump next time (unless the grid is 1 wide).
            if self.cols > 0 {
                run_open = false;
            }
        }
        // The post-flush law: the terminal now shows `back`, so
        // BOTH buffers must hold it - front as the next diff's
        // baseline, back as the canvas the caller paints over.
        // (A bare swap left back holding the STALE baseline, so
        // every flush re-diffed against the pre-paint state - the
        // 10-dirty-cells bug the first test run caught.)
        self.front.clone_from(&self.back);
        // The idle law: zero output = an idle frame, counted.
        self.last_emit_bytes = out.len();
        if out.is_empty() {
            self.idle_frames += 1;
        } else {
            self.idle_frames = 0;
        }
        out
    }

    /// The last flush's emitted byte count (the A/B witness).
    pub fn last_emit_bytes(&self) -> usize {
        self.last_emit_bytes
    }

    /// The grid's row count (the frame painter's layout input).
    pub fn row_count(&self) -> usize {
        self.rows
    }

    /// The grid's column count.
    pub fn col_count(&self) -> usize {
        self.cols
    }

    /// The painted row as a string (the CONTENT assertion
    /// surface): what the terminal would show on row `r` after
    /// the last flush, ignoring jump/span mechanics. Test-facing;
    /// the runtime never reads it.
    pub fn painted_row(&self, r: usize) -> String {
        if r >= self.rows {
            return String::new();
        }
        self.back[r * self.cols..(r + 1) * self.cols]
            .iter()
            .map(|c| c.glyph)
            .collect()
    }

    /// Resize: reallocate both buffers at the new size, copying
    /// the overlapping region (the front keeps what it saw; the
    /// back starts as a copy so only the deltas render). Content
    /// outside the new bounds is lost - the grid is the viewport.
    pub fn resize(&mut self, rows: usize, cols: usize) {
        let mut front = vec![Cell::plain(' '); rows * cols];
        let mut back = vec![Cell::plain(' '); rows * cols];
        for r in 0..rows.min(self.rows) {
            for c in 0..cols.min(self.cols) {
                front[r * cols + c] = self.front[r * self.cols + c].clone();
                back[r * cols + c] = self.back[r * self.cols + c].clone();
            }
        }
        self.rows = rows;
        self.cols = cols;
        self.front = front;
        self.back = back;
        // The cursor state is stale after a resize: force jumps
        // by sending it somewhere it cannot be.
        self.cur_row = usize::MAX;
        self.cur_col = usize::MAX;
    }

    /// Full repaint marker: force the next flush to consider
    /// everything dirty (used after clear/redraw decisions).
    pub fn mark_all_dirty(&mut self) {
        for c in self.front.iter_mut() {
            *c = Cell::plain('\u{0}');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// THE idle-skip law: a repeated frame emits zero bytes.
    #[test]
    fn a_repeat_frame_emits_zero_bytes() {
        let mut g = DiffGrid::new(3, 10);
        g.put_str(0, 0, "hello", 0);
        let first = g.flush();
        assert!(!first.is_empty(), "the first frame paints");
        // Paint the SAME thing again: the diff is empty.
        g.put_str(0, 0, "hello", 0);
        let second = g.flush();
        assert_eq!(second, "", "the idle frame emits nothing");
        assert_eq!(g.idle_frames, 1, "the idle counter witnessed it");
        assert_eq!(g.last_emit_bytes(), 0);
    }

    /// Only the CHANGED cells ride the output (the cursor jumps
    /// to the delta, not a full repaint).
    #[test]
    fn only_changed_cells_are_emitted() {
        let mut g = DiffGrid::new(2, 10);
        g.put_str(0, 0, "aaaaa", 0);
        g.put_str(1, 0, "bbbbb", 0);
        let _ = g.flush();
        // Change ONE cell far from the cursor's end position.
        g.put_str(1, 3, "X", 0);
        let out = g.flush();
        assert!(
            out.contains("\x1b[2;4H"),
            "the jump lands on row 2 col 4: {out:?}"
        );
        assert!(
            !out.contains('a') || !out.contains("aaaa"),
            "no full repaint"
        );
        assert!(out.ends_with('X'), "the glyph rides last");
    }

    /// The SGR cache: two adjacent same-style dirty cells emit
    /// the style once, not twice.
    #[test]
    fn sgr_is_cached_between_same_style_runs() {
        let mut g = DiffGrid::new(1, 10);
        let red = g.register_style("\x1b[31m");
        g.put_str(0, 0, "ab", red);
        let out = g.flush();
        assert_eq!(
            out.matches("\x1b[31m").count(),
            1,
            "one SGR for the run: {out:?}"
        );
        assert_eq!(out.matches("ab").count(), 1, "the run is contiguous");
    }

    /// A style CHANGE mid-run emits the new SGR exactly once.
    #[test]
    fn style_change_emits_the_new_sgr_once() {
        let mut g = DiffGrid::new(1, 10);
        let red = g.register_style("\x1b[31m");
        let blue = g.register_style("\x1b[34m");
        g.put_str(0, 0, "ab", red);
        g.put_str(0, 2, "cd", blue);
        let out = g.flush();
        assert_eq!(out.matches("\x1b[31m").count(), 1);
        assert_eq!(out.matches("\x1b[34m").count(), 1);
        assert!(
            out.contains("ab") && out.contains("cd"),
            "both runs ride: {out:?}"
        );
        assert!(out.ends_with("cd"), "the style span closes the output");
    }

    /// The 1x1 extreme (ZX14's resize law partner): a 1x1 grid
    /// is legal, paints one cell, and a repeat is idle.
    #[test]
    fn one_by_one_grid_is_legal() {
        let mut g = DiffGrid::new(1, 1);
        g.put_str(0, 0, "x", 0);
        assert!(g.flush().contains('x'));
        g.put_str(0, 0, "x", 0);
        assert_eq!(g.flush(), "");
    }

    /// Resize keeps the overlapping content in the front buffer
    /// (the untouched region renders as idle after the resize
    /// flush repaints the delta).
    #[test]
    fn resize_preserves_the_overlap_and_forces_jumps() {
        let mut g = DiffGrid::new(4, 20);
        g.put_str(0, 0, "stable", 0);
        let _ = g.flush();
        g.resize(2, 10);
        // The overlap survives in BOTH buffers (front keeps what
        // the terminal saw, back holds the same content): a flush
        // right after the resize emits nothing new for it.
        g.put_str(0, 0, "stable", 0);
        let out = g.flush();
        assert_eq!(out, "", "identical content in the overlap: idle");
        // But new content in the resized bounds still paints.
        g.put_str(1, 0, "new!", 0);
        assert!(g.flush().contains("new!"));
    }

    /// Resize extreme: 1x1 -> 300x100 grows cleanly (ZX14's
    /// evidence pair), content preserved, no panic.
    #[test]
    fn resize_from_one_by_one_to_three_hundred_by_one_hundred() {
        let mut g = DiffGrid::new(1, 1);
        g.put_str(0, 0, "z", 0);
        let _ = g.flush();
        g.resize(100, 300);
        g.put_str(99, 299, "Z", 0);
        let out = g.flush();
        assert!(
            out.contains("\x1b[100;300H"),
            "the far corner jump: {out:?}"
        );
        assert!(out.contains('Z'));
    }

    /// Out-of-grid writes are dropped (the grid is the truth).
    #[test]
    fn out_of_grid_writes_are_dropped() {
        let mut g = DiffGrid::new(2, 5);
        g.put_str(5, 0, "gone", 0);
        g.put_str(0, 9, "gone", 0);
        assert_eq!(g.flush(), "", "nothing dirty: idle");
    }

    /// mark_all_dirty forces the next flush to repaint fully.
    #[test]
    fn mark_all_dirty_forces_a_full_repaint() {
        let mut g = DiffGrid::new(1, 5);
        g.put_str(0, 0, "12345", 0);
        let _ = g.flush();
        g.mark_all_dirty();
        g.put_str(0, 0, "12345", 0);
        let out = g.flush();
        assert_eq!(
            out.len(),
            5 + "\x1b[1;1H".len(),
            "five glyphs + one jump: {out:?}"
        );
    }
}
