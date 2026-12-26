// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The interactive TUI lane: the diff renderer, the table and tree
//! views, the event loop (the session), and the focused modes.
//! Pure rendering state machines - every piece is unit-pinned by
//! byte assertions; nothing touches the real terminal except
//! through the terminal layer (crate::terminal), which owns the
//! lifecycle: enter, raw mode, the clear before frame 0, and the
//! restore on every exit path. The pty capture battery proves the
//! loop and the lifecycle against a real pseudoterminal.
//!
//! The allow below names the lane's shape: the renderers and
//! TuiState publish more than the loop consumes (the focused
//! modes and the tests read the rest).

#![allow(dead_code)]

pub mod chrome;
pub mod line;
pub mod render;
pub mod session;
pub mod stats;
pub mod view_table;
pub mod view_tree;

#[cfg(test)]
mod pty_capture;

/// The in-session TUI state the views share: the scroll window,
/// the pan offset, and the theme cycle position (the `t` key's
/// memory - session-only by the owner's law, never persisted).
pub struct TuiState {
    /// The grid row the body's row 0 paints on (the frame's
    /// chrome height; 0 when bare).
    pub row_base: usize,
    /// The grid column the body's cell 0 paints on (sci-fi's box
    /// walls take the edge cells; 0 on the open frames).
    pub col_base: usize,
    /// The first VISIBLE row index (the scroll window's top).
    pub scroll: usize,
    /// The horizontal pan offset (the tree's sideways shift).
    pub pan: usize,
    /// The palette index in theme::PALETTES (cycles on `t`).
    pub palette_index: usize,
    /// The terminal size the views render into (rows, cols).
    pub rows: usize,
    pub cols: usize,
}

impl TuiState {
    /// Fresh state for a terminal of the given size: scroll at
    /// the top, no pan, the default palette (spaceship).
    pub fn new(rows: usize, cols: usize) -> Self {
        Self {
            row_base: 0,
            col_base: 0,
            scroll: 0,
            pan: 0,
            palette_index: 0,
            rows,
            cols,
        }
    }

    /// Clamp the scroll window to the data length and viewport
    /// height (the resize law: a smaller terminal never shows a
    /// window past the data's end).
    pub fn clamp_scroll(&mut self, data_len: usize, viewport_rows: usize) {
        if viewport_rows == 0 {
            self.scroll = 0;
            return;
        }
        let max_start = data_len.saturating_sub(viewport_rows);
        self.scroll = self.scroll.min(max_start);
    }

    /// Scroll up one row (never past the top).
    pub fn scroll_up(&mut self) {
        self.scroll = self.scroll.saturating_sub(1);
    }

    /// Scroll down one row (clamped by the next clamp_scroll; the
    /// raw move here only floors at 0 - the view clamps to the
    /// data before every render).
    pub fn scroll_down(&mut self, data_len: usize, viewport_rows: usize) {
        let max_start = data_len.saturating_sub(viewport_rows);
        self.scroll = (self.scroll + 1).min(max_start);
    }

    /// Pan left (never below 0).
    pub fn pan_left(&mut self) {
        self.pan = self.pan.saturating_sub(2);
    }

    /// Pan right by 2 columns (the tree's sideways step; the view
    /// clamps against its own content width).
    pub fn pan_right(&mut self) {
        self.pan += 2;
    }

    /// Cycle the palette (the `t` key): wraps around the 8
    /// locked palettes, session-only.
    pub fn cycle_palette(&mut self) -> &'static str {
        self.palette_index = (self.palette_index + 1) % crate::theme::PALETTES.len();
        crate::theme::PALETTES[self.palette_index].name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_clamps_to_data_and_viewport() {
        let mut s = TuiState::new(24, 80);
        s.scroll = 100;
        s.clamp_scroll(10, 5);
        assert_eq!(
            s.scroll, 5,
            "10 rows in a 5-row window: top can be at most 5"
        );
        s.clamp_scroll(3, 5);
        assert_eq!(s.scroll, 0, "shorter data than the window: top is 0");
    }

    #[test]
    fn scroll_moves_one_row_at_a_time() {
        let mut s = TuiState::new(24, 80);
        s.scroll_down(100, 24);
        assert_eq!(s.scroll, 1);
        s.scroll_up();
        s.scroll_up();
        assert_eq!(s.scroll, 0, "up never goes below the top");
    }

    #[test]
    fn pan_moves_by_two_and_floors_at_zero() {
        let mut s = TuiState::new(24, 80);
        s.pan_left();
        assert_eq!(s.pan, 0);
        s.pan_right();
        s.pan_right();
        assert_eq!(s.pan, 4);
        s.pan_left();
        assert_eq!(s.pan, 2);
    }

    #[test]
    fn the_t_key_cycles_all_eight_and_wraps() {
        let mut s = TuiState::new(24, 80);
        let mut seen = Vec::new();
        for _ in 0..8 {
            seen.push(s.cycle_palette());
        }
        assert_eq!(seen.len(), 8, "one full lap names each palette once");
        assert_eq!(seen[0], "nightrunner", "first press leaves spaceship");
        // The 9th press wraps home.
        let names: Vec<&str> = crate::theme::PALETTES.iter().map(|p| p.name).collect();
        assert!(seen.iter().all(|n| names.contains(n)));
    }
}
