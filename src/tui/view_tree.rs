// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX17 vision tree: parent->child rendering with box-drawing
//! connectors, a depth limit (1..=6, default 6), and horizontal
//! pan (the `←→` keys shift the columns sideways).
//!
//! The tree DATA comes from the tick's fork/exit events plus the
//! initial /proc snapshot (parents seen before the tap attached);
//! this module is the pure renderer: a `TreeRoot` in, a painted
//! grid out, sibling-sorted (ZX18's law: CPU% desc, ties PID asc,
//! stable across refreshes because the comparator is total).

use super::TuiState;
use super::render::DiffGrid;

/// One node in the render tree.
#[derive(Debug, Clone)]
pub struct TreeNode {
    pub pid: u32,
    pub name: String,
    pub cpu_pct: f64,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// A leaf node.
    pub fn leaf(pid: u32, name: &str, cpu_pct: f64) -> Self {
        Self {
            pid,
            name: name.to_string(),
            cpu_pct,
            children: Vec::new(),
        }
    }

    /// The ZX18 law applied recursively: each sibling list sorted
    /// CPU% desc, tie PID asc - hot bubbles up, the tree's shape
    /// otherwise intact, stable between refreshes (total order).
    pub fn sort_siblings(&mut self) {
        self.children.sort_by(|a, b| {
            b.cpu_pct
                .partial_cmp(&a.cpu_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.pid.cmp(&b.pid))
        });
        for c in self.children.iter_mut() {
            c.sort_siblings();
        }
    }

    /// Count the VISIBLE rows under this node at the given depth
    /// budget (this node itself counts against the budget).
    fn visible_rows(&self, depth_left: u8) -> usize {
        if depth_left == 0 {
            return 0;
        }
        1 + self
            .children
            .iter()
            .map(|c| c.visible_rows(depth_left - 1))
            .sum::<usize>()
    }
}

/// Paint the tree view: each visible node on its own row, the
/// depth encoded by the connector prefix (`└─`, `├─`, `│`), the
/// depth limit from TuiState's `depth` field... the depth rides
/// the argument (the CLI's --depth flag, default 6). The pan
/// offset shifts columns right-to-left (columns before the pan
/// window are clipped - the sideways scroll).
pub fn paint_tree(grid: &mut DiffGrid, state: &TuiState, root: &TreeNode, depth: u8) {
    root_visible_rows(root, state, depth, grid);
}

/// The row-painting walker: emits the visible rows within the
/// scroll window into the grid.
fn root_visible_rows(root: &TreeNode, state: &TuiState, depth: u8, grid: &mut DiffGrid) {
    let total = root.visible_rows(depth);
    let data_budget = state.rows.saturating_sub(1);
    let max_start = total.saturating_sub(data_budget);
    let start = state.scroll.min(max_start);

    // Walk the visible rows, painting those in [start, end).
    let mut painted = 0usize;
    let mut skipped = 0usize;
    walk(root, depth, "", &mut |node, prefix, depth_lvl| {
        let _ = depth_lvl;
        if skipped < start {
            skipped += 1;
            return;
        }
        if painted >= data_budget {
            return;
        }
        let line = format!("{prefix}{} {}", node.pid, node.name);
        // The pan law: clip `pan` columns off the left, pad into
        // the grid from column 0.
        let visible: String = line.chars().skip(state.pan).collect();
        grid.put_str(painted + 1, 0, &visible, 0);
        painted += 1;
    });
}

/// Depth-first walk with connector prefixes (the box-drawing
/// grammar: the last child gets `└─`, others `├─`, continuation
/// `│ `).
fn walk(node: &TreeNode, depth_left: u8, prefix: &str, f: &mut dyn FnMut(&TreeNode, &str, u8)) {
    if depth_left == 0 {
        return;
    }
    f(node, prefix, depth_left);
    let n = node.children.len();
    for (i, child) in node.children.iter().enumerate() {
        let connector = if i + 1 == n { "└─ " } else { "├─ " };
        walk(child, depth_left - 1, &format!("{prefix}{connector}"), f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A nested workload helper: root -> mid -> leaf chain.
    fn nested(depth: u8) -> TreeNode {
        let mut leaf = TreeNode::leaf(300, "worker", 5.0);
        if depth >= 3 {
            leaf = TreeNode {
                pid: 300,
                name: "mid2".into(),
                cpu_pct: 3.0,
                children: vec![leaf],
            };
        }
        TreeNode {
            pid: 100,
            name: "root".into(),
            cpu_pct: 10.0,
            children: vec![TreeNode {
                pid: 200,
                name: "mid".into(),
                cpu_pct: 7.0,
                children: vec![leaf],
            }],
        }
    }

    /// Depth 6 (the default): the 3-level workload renders every
    /// level, connectors intact.
    #[test]
    fn depth_six_shows_the_full_chain() {
        let tree = nested(3);
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(&mut grid, &TuiState::new(24, 80), &tree, 6);
        let _ = grid.flush();
        let row1 = grid.painted_row(1);
        let row2 = grid.painted_row(2);
        let row3 = grid.painted_row(3);
        assert!(row1.contains("100 root"), "the root row: {row1:?}");
        assert!(row2.contains("└─ 200 mid"), "the mid row: {row2:?}");
        assert!(row3.contains("└─ 300"), "the leaf row: {row3:?}");
    }

    /// Depth 1 truncates to the root only.
    #[test]
    fn depth_one_truncates_to_the_root() {
        let tree = nested(3);
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(&mut grid, &TuiState::new(24, 80), &tree, 1);
        let _ = grid.flush();
        let row1 = grid.painted_row(1);
        assert!(row1.contains("100 root"));
        assert!(
            grid.painted_row(2).trim().is_empty(),
            "children truncated at depth 1"
        );
    }

    /// Depth 2 shows root + mid, truncates the leaf.
    #[test]
    fn depth_two_shows_two_levels() {
        let tree = nested(3);
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(&mut grid, &TuiState::new(24, 80), &tree, 2);
        let _ = grid.flush();
        assert!(grid.painted_row(2).contains("└─ 200 mid"));
        assert!(
            grid.painted_row(3).trim().is_empty(),
            "the leaf truncated at depth 2"
        );
    }

    /// Two children: the connectors split `├─` / `└─`.
    #[test]
    fn siblings_get_split_connectors() {
        let tree = TreeNode {
            pid: 1,
            name: "p".into(),
            cpu_pct: 1.0,
            children: vec![TreeNode::leaf(2, "a", 1.0), TreeNode::leaf(3, "b", 1.0)],
        };
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(&mut grid, &TuiState::new(24, 80), &tree, 6);
        let _ = grid.flush();
        assert!(
            grid.painted_row(2).contains("├─ 2"),
            "the first child branches"
        );
        assert!(
            grid.painted_row(3).contains("└─ 3"),
            "the last child corners"
        );
    }

    /// The pan law: pan shifts the columns sideways, clipping the
    /// left edge (the arrows' sideways scroll).
    #[test]
    fn pan_shifts_columns_sideways() {
        let tree = nested(3);
        let mut state = TuiState::new(24, 80);
        state.pan = 4;
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(&mut grid, &state, &tree, 6);
        let _ = grid.flush();
        // pan=4 clips "100 " entirely -> "root" rides row 1 from col 0.
        assert!(
            grid.painted_row(1).starts_with("root"),
            "clipped: {:?}",
            grid.painted_row(1)
        );
        // And the deep line keeps its tail past the connector.
        assert!(
            grid.painted_row(2).contains("mid"),
            "the name survives the pan: {:?}",
            grid.painted_row(2)
        );
    }

    /// The ZX18 law in the tree: hot siblings bubble up at every
    /// level, ties by PID, stable across two sorts (idempotent).
    #[test]
    fn hot_siblings_bubble_and_sort_is_stable() {
        let mut tree = TreeNode {
            pid: 1,
            name: "p".into(),
            cpu_pct: 1.0,
            children: vec![
                TreeNode::leaf(5, "idle", 0.1),
                TreeNode::leaf(4, "hot", 9.0),
                TreeNode::leaf(6, "warm", 1.0),
            ],
        };
        tree.sort_siblings();
        let pids: Vec<u32> = tree.children.iter().map(|c| c.pid).collect();
        assert_eq!(pids, vec![4, 6, 5], "9% first, 1%, then 0.1%");
        // Idempotent: re-sorting the same tree keeps the order.
        let before: Vec<u32> = tree.children.iter().map(|c| c.pid).collect();
        tree.sort_siblings();
        let after: Vec<u32> = tree.children.iter().map(|c| c.pid).collect();
        assert_eq!(
            before, after,
            "the comparator is total: stable across refreshes"
        );
    }

    /// The scroll law: a tree taller than the viewport scrolls to
    /// its tail, never past the end.
    #[test]
    fn tall_tree_scrolls_to_the_tail() {
        let mut tree = TreeNode::leaf(1, "p", 1.0);
        for i in 2..50u32 {
            tree.children.push(TreeNode::leaf(1000 + i, "c", 0.5));
        }
        let mut state = TuiState::new(10, 80);
        state.scroll = 999; // way past
        let mut grid = DiffGrid::new(10, 80);
        paint_tree(&mut grid, &state, &tree, 6);
        let _ = grid.flush();
        let last = grid.painted_row(9);
        assert!(last.contains("1049"), "the last child visible: {last:?}");
        assert!(
            grid.painted_row(1).contains("1041"),
            "the window starts at the clamp: {:?}",
            grid.painted_row(1)
        );
    }
}
