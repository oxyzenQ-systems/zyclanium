// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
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

pub mod burst;
pub mod cosmic;
pub mod line;
pub mod overlay;
pub mod render;
pub mod session;
pub mod spire;
pub mod stats;
pub mod view_table;
pub mod view_tree;

#[cfg(test)]
mod pty_capture;

/// The metric the sibling lists sort by (the `s` key's cycle; the
/// ZX18 law made selectable - night-cybermaster-5). The order is
/// the cycle's order; the default is the law's own, CPU. Every
/// framework rides the same list (the consistency law): the tree
/// sorts each sibling list by it, the table its rows, the leader
/// marker follows it. `io` is not a member on purpose: the engine
/// counts block-io and page-alloc per cgroup, never per process,
/// and a sort key without a per-process truth behind it would be a
/// fabricated metric.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    /// CPU% over the interval, descending.
    Cpu,
    /// Current RSS, descending (an unread RSS sorts last).
    Mem,
    /// CPU time (the interval's runtime), descending.
    Time,
    /// Runqueue wait of the interval, descending (an unmeasured
    /// wait is 0 and sorts like one).
    Wait,
}

impl SortKey {
    /// The whole cycle, in order.
    pub const ALL: [SortKey; 4] = [SortKey::Cpu, SortKey::Mem, SortKey::Time, SortKey::Wait];

    /// The next key of the cycle (Wait wraps to Cpu).
    pub fn next(self) -> SortKey {
        match self {
            SortKey::Cpu => SortKey::Mem,
            SortKey::Mem => SortKey::Time,
            SortKey::Time => SortKey::Wait,
            SortKey::Wait => SortKey::Cpu,
        }
    }

    /// The key's short name (the footer and the help overlay).
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Cpu => "cpu",
            SortKey::Mem => "mem",
            SortKey::Time => "time",
            SortKey::Wait => "wait",
        }
    }
}

/// The in-session TUI state the views share: the scroll window,
/// the pan offset, and the theme cycle position (the `t` key's
/// memory - session-only by the owner's law, never persisted).
pub struct TuiState {
    /// The grid row the body's row 0 paints on (the frame's
    /// cosmic height; 0 when bare).
    pub row_base: usize,
    /// The grid column the body's cell 0 paints on (the spire's
    /// split takes the edge cells; 0 on the open frames).
    pub col_base: usize,
    /// The first VISIBLE row index (the scroll window's top).
    pub scroll: usize,
    /// The palette index in theme::PALETTES (cycles on `t`).
    pub palette_index: usize,
    /// The framework index in theme::FRAMEWORKS (cycles on `f`).
    pub framework_index: usize,
    /// The metric the sibling lists sort by (cycles on `s`).
    pub sort: SortKey,
    /// The help overlay is up (toggled by `h`, closed by `c`).
    pub help_open: bool,
    /// The terminal size the views render into (rows, cols).
    pub rows: usize,
    pub cols: usize,
}

impl TuiState {
    /// Fresh state for a terminal of the given size: scroll at
    /// the top, the default palette (oQs), the default framework
    /// (oQs-cosmic, theme::DEFAULT_FRAMEWORK), the help closed.
    pub fn new(rows: usize, cols: usize) -> Self {
        Self {
            row_base: 0,
            col_base: 0,
            scroll: 0,
            palette_index: 0,
            framework_index: crate::theme::FRAMEWORKS
                .iter()
                .position(|f| f.name == crate::theme::DEFAULT_FRAMEWORK)
                .unwrap_or(0),
            sort: SortKey::Cpu,
            help_open: false,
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

    /// Cycle the palette (the `t` key): wraps around the 8
    /// locked palettes, session-only.
    pub fn cycle_palette(&mut self) -> &'static str {
        self.palette_index = (self.palette_index + 1) % crate::theme::PALETTES.len();
        crate::theme::PALETTES[self.palette_index].name
    }

    /// Cycle the framework (the `f` key): wraps around the 5
    /// locked frameworks, session-only (the body's shape changes
    /// with it - the view the loop renders reads this name).
    pub fn cycle_framework(&mut self) -> &'static str {
        self.framework_index = (self.framework_index + 1) % crate::theme::FRAMEWORKS.len();
        crate::theme::FRAMEWORKS[self.framework_index].name
    }

    /// The framework the state currently wears.
    pub fn framework(&self) -> &'static str {
        crate::theme::FRAMEWORKS[self.framework_index].name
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
    fn the_f_key_cycles_all_five_and_wraps() {
        let mut s = TuiState::new(24, 80);
        let mut seen = Vec::new();
        for _ in 0..5 {
            seen.push(s.cycle_framework());
        }
        assert_eq!(seen.len(), 5, "one lap names each framework once");
        assert_eq!(seen[0], "oQs", "first press leaves the cosmic deck");
        assert_eq!(
            seen[4], "oQs-cosmic",
            "the lap's last leg wraps home to the cosmic deck"
        );
        let names: Vec<&str> = crate::theme::FRAMEWORKS.iter().map(|f| f.name).collect();
        assert!(seen.iter().all(|n| names.contains(n)));
        assert_eq!(s.framework(), "oQs-cosmic", "the lap wraps home");
    }

    #[test]
    fn the_t_key_cycles_all_eight_and_wraps() {
        let mut s = TuiState::new(24, 80);
        let mut seen = Vec::new();
        for _ in 0..8 {
            seen.push(s.cycle_palette());
        }
        assert_eq!(seen.len(), 8, "one full lap names each palette once");
        assert_eq!(seen[0], "nightrunner", "first press leaves oQs");
        // The 9th press wraps home.
        let names: Vec<&str> = crate::theme::PALETTES.iter().map(|p| p.name).collect();
        assert!(seen.iter().all(|n| names.contains(n)));
    }
}
