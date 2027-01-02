// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The degenerate extremes through the whole loop render (the
//! resize matrix's 1x1 row, night-final-frontier-ZX1): a one-cell
//! terminal and the one-column terminals never panic and never
//! paint past the grid, on every framework and both views, and
//! the repeated tick stays idle there. tui::overlay pins the
//! notice's own clip law; this is the same law through
//! render_tick - the header, the footer, the frame and the body
//! painters all meet the tiny grid.

use super::tests::{HOST, TICKS};
use super::*;

/// Every framework, both views, every degenerate size: the loop
/// render returns, no row grows past the terminal, and the
/// second identical tick emits nothing.
#[test]
fn the_whole_loop_survives_the_degenerate_sizes() {
    let tree = TreeNode::leaf(1, "p", 1.0);
    for (rows, cols) in [(1usize, 1usize), (2, 1), (1, 2), (2, 2), (3, 3), (5, 20)] {
        for framework in ["oQs", "spaceship", "focus", "cyberblade", "oQs-cosmic"] {
            for view in [View::Tree, View::Table] {
                let mut grid = DiffGrid::new(rows, cols);
                let state = TuiState::new(rows, cols);
                let tick = TickRender {
                    state: &state,
                    view,
                    rows: &[],
                    tree: &tree,
                    depth: 6,
                    framework,
                    palette: "oQs",
                    color: true,
                    host: &HOST,
                    ticks: &TICKS,
                    interval_secs: 1.0,
                    precision: false,
                    help_open: false,
                    spire: None,
                };
                let _ = render_tick(&mut grid, &tick);
                let (repeat, _) = render_tick(&mut grid, &tick);
                assert!(
                    repeat.is_empty(),
                    "{rows}x{cols} {framework} {view:?}: the repeated tick is idle"
                );
                for r in 0..rows {
                    assert!(
                        grid.painted_row(r).chars().count() <= cols,
                        "{rows}x{cols} {framework} {view:?}: row {r} paints past the terminal"
                    );
                }
            }
        }
    }
}
