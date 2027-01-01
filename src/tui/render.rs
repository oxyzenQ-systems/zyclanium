// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX15 diff renderer (the cosmostrix pattern, ported, not
//! depended on): a cell grid double buffer, a dirty map, a diff
//! emitter that only writes CHANGED spans, an SGR cache that
//! never re-emits the same color twice, and the idle frame skip -
//! a frame identical to the last emits ZERO bytes.
//!
//! The laws, unit-pinned below:
//!   - a repeat frame is byte-identical to the previous -> the
//!     emitter returns an EMPTY string (zero I/O, the idle skip);
//!   - only changed CELLS ride the output, cursor-jumped;
//!   - SGR state is cached across jumps and runs (the cursor
//!     wears its style until something changes it);
//!   - a wide glyph advances the cursor by TWO cells and its tail
//!     cell ([`WIDE_TAIL`] in the line layer) is never emitted -
//!     the head's glyph covered both terminal cells, so a stale
//!     half-glyph can never ghost;
//!   - the grid never grows past its allocation: writes outside
//!     the grid are dropped (the 1x1 extreme is legal);
//!   - the caller clears the BACK buffer at the start of every
//!     frame ([`DiffGrid::clear_all`]) and paints full-width
//!     rows: a cell nothing painted this frame is a space, so a
//!     shrunk row or a shorter table erases its own tail.

use super::line::{Line, WIDE_TAIL, char_width};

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
    /// caller paints cells with). The same SGR registers ONCE:
    /// the table is append-only, so an index names the same
    /// sequence for the grid's whole life. Every frame
    /// re-registers its ramp (cosmic::apply and the depth ladder
    /// ride each tick); a table that grew with them wrapped the
    /// u8 index past 255 and cells wore each other's colors -
    /// the blink the owner saw under a palette that never
    /// changed. A full table answers plain (0), never a wrapped
    /// index.
    pub fn register_style(&mut self, sgr: &str) -> u8 {
        if let Some(idx) = self.styles.iter().position(|s| s == sgr) {
            return idx as u8;
        }
        if self.styles.len() > usize::from(u8::MAX) {
            return 0;
        }
        self.styles.push(sgr.to_string());
        (self.styles.len() - 1) as u8
    }

    /// The style table's size (the test witness: a frame re-
    /// registering its ramp must not grow it).
    pub fn style_count(&self) -> usize {
        self.styles.len()
    }

    /// The SGR a style index names (the test witness for the
    /// table's honesty: an index names the sequence it was
    /// registered for).
    pub fn style_at(&self, idx: u8) -> &str {
        &self.styles[idx as usize]
    }

    /// Write one cell into the BACK buffer (out-of-grid writes
    /// are dropped - the grid is the viewport's truth).
    pub fn put(&mut self, row: usize, col: usize, cell: Cell) {
        if row >= self.rows || col >= self.cols {
            return;
        }
        self.back[row * self.cols + col] = cell;
    }

    /// Write a string starting at (row, col) by display cells:
    /// a wide glyph covers two cells (its tail lands in the next
    /// one), nothing wraps - the caller owns layout - and a wide
    /// glyph on the grid's last column degrades to a space (it
    /// would wrap onto the next row).
    pub fn put_str(&mut self, row: usize, col: usize, text: &str, style: u8) {
        let mut line = Line::new();
        line.push_str(text, style);
        self.put_line(row, col, &line);
    }

    /// Write one built [`Line`] starting at (row, col), clipped at
    /// the grid's right edge. This is the only row-painting path:
    /// every view assembles full-width lines and lands them here.
    pub fn put_line(&mut self, row: usize, col: usize, line: &Line) {
        if row >= self.rows || col >= self.cols {
            return;
        }
        for (offset, &(ch, style)) in line.cells().iter().enumerate() {
            let at = col + offset;
            if at >= self.cols {
                break;
            }
            if ch == WIDE_TAIL {
                // Continuation of the wide glyph before it: the
                // cell exists in the grid so the diff stays honest
                // (it flips dirty with the head).
                self.back[row * self.cols + at] = Cell { glyph: ch, style };
            } else if char_width(ch) == 2 && at + 1 == self.cols {
                // A wide glyph needs both cells; only one is left.
                self.back[row * self.cols + at] = Cell::plain(' ');
            } else {
                self.back[row * self.cols + at] = Cell { glyph: ch, style };
            }
        }
    }

    /// Blank the whole BACK buffer: the frame painter calls this
    /// first, so every cell it does not paint is a space this
    /// frame (shrunk rows erase their own tails).
    pub fn clear_all(&mut self) {
        for cell in self.back.iter_mut() {
            *cell = Cell::plain(' ');
        }
    }

    /// Blank `count` rows starting at `top` (a region-owner's
    /// reset; the frame painter uses clear_all).
    pub fn clear_rows(&mut self, top: usize, count: usize) {
        for r in top..(top + count).min(self.rows) {
            for c in 0..self.cols {
                self.back[r * self.cols + c] = Cell::plain(' ');
            }
        }
    }

    /// Flush: walk front->back, emit ONLY the changed cells as
    /// cursor jumps + spans, swap the buffers. Returns the bytes
    /// to write ("" when nothing changed - the idle skip).
    pub fn flush(&mut self) -> String {
        let mut out = String::new();
        let mut cur_row = self.cur_row;
        let mut cur_col = self.cur_col;
        let mut cur_style = self.cur_style;
        for row in 0..self.rows {
            for col in 0..self.cols {
                let idx = row * self.cols + col;
                if self.front[idx] == self.back[idx] {
                    continue;
                }
                let cell = self.back[idx].clone();
                if cell.glyph == WIDE_TAIL {
                    // The wide glyph's continuation: the head's
                    // glyph already covered this terminal cell -
                    // emitting anything here would corrupt it.
                    // The cursor sits past the cell either way.
                    continue;
                }
                if cur_row != row || cur_col != col {
                    out.push_str(&format!("\x1b[{};{}H", row + 1, col + 1));
                    cur_row = row;
                    cur_col = col;
                }
                if cur_style != cell.style {
                    out.push_str(&self.styles[cell.style as usize]);
                    cur_style = cell.style;
                }
                out.push(cell.glyph);
                // A wide glyph advances the terminal's cursor by
                // two cells; so does ours.
                cur_col += char_width(cell.glyph);
            }
        }
        self.cur_row = cur_row;
        self.cur_col = cur_col;
        self.cur_style = cur_style;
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
            .filter(|g| *g != WIDE_TAIL)
            .collect()
    }

    /// The painted row's TRUE cell sequence, tails included (a
    /// cell index in this slice is a terminal column - the
    /// alignment assertions read this, a String index would lie
    /// past a wide glyph).
    pub fn painted_row_cells(&self, r: usize) -> &[Cell] {
        if r >= self.rows {
            return &[];
        }
        &self.back[r * self.cols..(r + 1) * self.cols]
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
    /// everything dirty (used after clear/redraw decisions). The
    /// sentinel glyph differs from every paintable cell AND from
    /// the tail marker, so wide glyphs and their tails all flip
    /// dirty; the style cache resets to plain (a clear wrote SGR
    /// reset to the terminal).
    pub fn mark_all_dirty(&mut self) {
        for c in self.front.iter_mut() {
            *c = Cell::plain('\u{1}');
        }
        self.cur_style = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // NON_LATIN_FIXTURE: the half-glyph law is rehearsed on a CJK ideograph - a wide glyph covers two cells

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

    /// The style table registers a sequence once: the same SGR
    /// answers the same index for the grid's whole life, so a
    /// frame re-registering its ramp every tick never grows the
    /// table (the growth wrapped the index and blinked the colors).
    #[test]
    fn the_same_sgr_registers_once() {
        let mut g = DiffGrid::new(1, 10);
        let accent = g.register_style("\x1b[38;2;74;222;128m");
        for _ in 0..300 {
            assert_eq!(g.register_style("\x1b[38;2;74;222;128m"), accent);
        }
        assert_eq!(g.style_count(), 2, "plain + the one accent");
    }

    /// A full table never wraps: past 255 styles the answer is
    /// plain (0), and every index the grid handed out still names
    /// the sequence it was registered for.
    #[test]
    fn a_full_style_table_never_wraps_its_index() {
        let mut g = DiffGrid::new(1, 10);
        let mut seen = Vec::new();
        for i in 0..300usize {
            let sgr = format!("\x1b[38;2;{i};{i};{i}m");
            let idx = g.register_style(&sgr);
            if i < 255 {
                assert_ne!(idx, 0, "style {i} has room");
                assert_eq!(g.style_at(idx), sgr, "index {idx} names its own sequence");
            } else {
                assert_eq!(idx, 0, "style {i} must fall back to plain, never wrap");
            }
            seen.push(idx);
        }
        assert_eq!(
            g.style_count(),
            256,
            "plain + 255 styles, then the table is full"
        );
        assert_ne!(seen[1], seen[2], "distinct styles keep distinct indices");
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

    /// A shrunk row erases its own tail: the frame painter clears
    /// the back buffer first, so the cells the new (short) row
    /// does not paint are spaces this frame - the diff emits them
    /// and nothing of the old row survives.
    #[test]
    fn a_shrinking_row_erases_its_tail() {
        let mut g = DiffGrid::new(1, 12);
        g.put_str(0, 0, "hello world", 0);
        let _ = g.flush();
        g.clear_all();
        g.put_str(0, 0, "hi", 0);
        let out = g.flush();
        assert_eq!(g.painted_row(0), "hi          ");
        assert!(
            out.contains("\x1b[1;2H"),
            "the tail erasure jumps past the changed cell: {out:?}"
        );
        assert!(
            !out.contains('w') && !out.contains('d'),
            "no stale glyphs ride: {out:?}"
        );
    }

    /// A wide glyph covers two cells; replacing it with narrow
    /// glyphs erases BOTH terminal cells (the stale half-glyph
    /// ghost of the old char-counting renderer).
    #[test]
    fn a_replaced_wide_glyph_leaves_no_half_glyph() {
        let mut g = DiffGrid::new(1, 6);
        g.put_str(0, 0, "中b", 0);
        let _ = g.flush();
        g.clear_all();
        g.put_str(0, 0, "ab", 0);
        let out = g.flush();
        assert_eq!(g.painted_row(0), "ab    ");
        assert!(
            out.contains('a') && out.contains('b'),
            "both cells repainted: {out:?}"
        );
    }

    /// The style cache survives a cursor jump: two same-style
    /// runs separated by clean cells emit ONE SGR.
    #[test]
    fn the_style_cache_survives_a_jump() {
        let mut g = DiffGrid::new(1, 12);
        let red = g.register_style("\x1b[31m");
        g.put_str(0, 0, "ab", red);
        g.put_str(0, 6, "cd", red);
        let out = g.flush();
        assert_eq!(
            out.matches("\x1b[31m").count(),
            1,
            "one SGR across the jump: {out:?}"
        );
    }

    /// A wide glyph never lands its HEAD on the grid's last
    /// column (it would wrap onto the next row): it degrades to a
    /// space. One cell earlier it fits, tail inside the grid.
    #[test]
    fn a_wide_glyph_on_the_last_column_degrades_to_a_space() {
        let mut g = DiffGrid::new(1, 3);
        g.put_str(0, 2, "中", 0);
        assert_eq!(
            g.painted_row(0),
            "   ",
            "the head at cell 2 is the edge: degraded to a space"
        );
        let mut g = DiffGrid::new(1, 3);
        g.put_str(0, 1, "中", 0);
        let out = g.flush();
        assert!(out.ends_with('中'), "one cell in, the glyph fits: {out:?}");
        let cells = g.painted_row_cells(0);
        assert_eq!(cells[0].glyph, ' ');
        assert_eq!(cells[1].glyph, '中');
        assert_eq!(cells[2].glyph, WIDE_TAIL, "the tail marks cell 2");
    }
}
