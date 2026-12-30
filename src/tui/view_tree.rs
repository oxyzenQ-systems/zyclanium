// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX17 vision tree: parent->child rendering with box-drawing
//! connectors and a depth limit (1..=6, default 6). The horizontal
//! pan retired with the MVP key law: the tree renders whole rows
//! from column 0.
//!
//! The night-zyclanium-tui-2 dressing: each row wears its DEPTH's
//! style (the hadal depth-of-field law - the caller passes the
//! six OKLab depth styles, empty for mono), and the hottest
//! VISIBLE row (the interval's CPU% leader; only when that
//! leader is actually busy) carries the selection marker and the
//! bright name - the accent at the focal point, nowhere else.
//!
//! The tree is a TREE-TABLE: left of the metric block sit the
//! connectors, the PID and the comm; right of it the metric
//! columns (CPU%, RUNTIME(ms), WAIT(ms), RSS, STATE - the
//! caller's chosen set) land at ONE fixed column for every row.
//! The gutter reserves the deepest prefix's width, so a deeper
//! indentation shifts only the name, never the metrics. A name
//! too long for its budget clips with a `>` marker. Unknown
//! values render as `-` (the honesty law).
//!
//! The tree DATA comes from the tick's fork/exit events plus the
//! initial /proc snapshot (parents seen before the oQs-ZADC attached);
//! this module is the pure renderer: a `TreeNode` in, a painted
//! grid out, sibling-sorted (ZX18's law: CPU% desc, tie runtime
//! desc, tie PID asc, stable across refreshes because the
//! comparator is total).

use super::SortKey;
use super::TuiState;
use super::line::{Line, fit};
use super::render::DiffGrid;

/// One node in the render tree.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeNode {
    pub pid: u32,
    pub name: String,
    /// CPU share over one interval, percent of one core (the
    /// session's annotation; the focused views carry 0.0 here and
    /// sort by the runtime below).
    pub cpu_pct: f64,
    /// The CPU time the node vouches for, ns: the interval's in
    /// the session tree, cumulative-since-attach in the focused
    /// trees (the JSON lane's `runtime_ns` value).
    pub runtime_ns: u64,
    /// Runqueue wait of the interval, ns (0 where not measured -
    /// rendered `-`, never a fabricated wait).
    pub wait_ns: u64,
    /// Current RSS; None = not read.
    pub rss_bytes: Option<u64>,
    /// The scheduler state letter; ' ' = unknown.
    pub state: char,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// A leaf node (zero metrics - the callers annotate).
    pub fn leaf(pid: u32, name: &str, cpu_pct: f64) -> Self {
        Self {
            pid,
            name: name.to_string(),
            cpu_pct,
            runtime_ns: 0,
            wait_ns: 0,
            rss_bytes: None,
            state: ' ',
            children: Vec::new(),
        }
    }

    /// The node's CPU time in ms.
    pub fn runtime_ms(&self) -> u64 {
        self.runtime_ns / 1_000_000
    }

    /// The ZX18 law applied recursively in its default metric:
    /// CPU% desc, tie runtime desc, tie PID asc - hot bubbles up,
    /// the tree's shape otherwise intact, stable between
    /// refreshes (total order).
    pub fn sort_siblings(&mut self) {
        self.sort_siblings_by(SortKey::Cpu);
    }

    /// The ZX18 law in the session's metric (the `s` key's cycle):
    /// each sibling list sorted by the metric descending, the ties
    /// resolved to a total order (PID ascending), the tree's shape
    /// otherwise intact. An unread RSS sorts below every read one -
    /// never as a fabricated zero.
    pub fn sort_siblings_by(&mut self, key: SortKey) {
        self.children.sort_by(|a, b| compare_nodes(key, a, b));
        for c in self.children.iter_mut() {
            c.sort_siblings_by(key);
        }
    }

    /// The node's standing in the session's metric (the leader
    /// marker's measure): an unread RSS ranks below every read one.
    fn rank(&self, key: SortKey) -> f64 {
        match key {
            SortKey::Cpu => self.cpu_pct,
            SortKey::Mem => self.rss_bytes.map_or(f64::NEG_INFINITY, |v| v as f64),
            SortKey::Time => self.runtime_ns as f64,
            SortKey::Wait => self.wait_ns as f64,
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

/// The ZX18 comparator per metric: the metric descending, then the
/// ties to a total order. CPU keeps the law's own tie chain
/// (runtime, then PID) so the default order is byte-identical to
/// the law's first form.
fn compare_nodes(key: SortKey, a: &TreeNode, b: &TreeNode) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let by_metric = match key {
        SortKey::Cpu => b
            .cpu_pct
            .partial_cmp(&a.cpu_pct)
            .unwrap_or(Ordering::Equal)
            .then(b.runtime_ns.cmp(&a.runtime_ns)),
        SortKey::Mem => match (b.rss_bytes, a.rss_bytes) {
            (Some(y), Some(x)) => y.cmp(&x),
            (Some(_), None) => Ordering::Greater,
            (None, Some(_)) => Ordering::Less,
            (None, None) => Ordering::Equal,
        },
        SortKey::Time => b.runtime_ns.cmp(&a.runtime_ns),
        SortKey::Wait => b.wait_ns.cmp(&a.wait_ns),
    };
    by_metric.then(a.pid.cmp(&b.pid))
}

/// The tree's metric columns (the caller's chosen set).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeCol {
    /// CPU% over the interval (the session; the focused views
    /// leave it out - a one-shot pass has no interval).
    Cpu,
    /// CPU time (the interval's in the session; the focused
    /// views carry the cumulative since-attach truth).
    Runtime,
    /// Runqueue wait of the interval.
    Wait,
    /// Current RSS.
    Rss,
    /// The scheduler state letter.
    State,
}

impl TreeCol {
    /// The column's display-cell width (the table's, so the two
    /// views align under each other).
    pub fn width(self) -> usize {
        match self {
            TreeCol::Cpu => 6,
            TreeCol::Runtime => 11,
            TreeCol::Wait => 8,
            TreeCol::Rss => 8,
            TreeCol::State => 5,
        }
    }

    /// The column's header label.
    pub fn title(self) -> &'static str {
        match self {
            TreeCol::Cpu => "CPU%",
            TreeCol::Runtime => "RUNTIME(ms)",
            TreeCol::Wait => "WAIT(ms)",
            TreeCol::Rss => "RSS",
            TreeCol::State => "STATE",
        }
    }

    /// One node's cell text (the `-` where the truth is unknown).
    pub fn text_of(self, node: &TreeNode) -> String {
        match self {
            TreeCol::Cpu => format!("{:.1}", node.cpu_pct),
            TreeCol::Runtime => node.runtime_ms().to_string(),
            TreeCol::Wait => {
                if node.wait_ns == 0 {
                    "-".to_string()
                } else {
                    (node.wait_ns / 1_000_000).to_string()
                }
            }
            TreeCol::Rss => node
                .rss_bytes
                .map(crate::util::fmt_si_bytes)
                .unwrap_or_else(|| "-".to_string()),
            TreeCol::State => {
                if node.state == ' ' {
                    "-".to_string()
                } else {
                    node.state.to_string()
                }
            }
        }
    }
}

/// The metric block's total width for a column set (the gaps are
/// one space each).
fn metrics_width(cols: &[TreeCol]) -> usize {
    if cols.is_empty() {
        return 0;
    }
    cols.iter().map(|c| c.width() + 1).sum::<usize>() - 1
}

/// The tree's visible row total (the root's own row plus every
/// visible descendant at this depth): the tree view's data length,
/// the scroll bound's other half (a root-only tree is one row).
pub fn tree_row_total(root: &TreeNode, depth: u8) -> usize {
    root.visible_rows(depth)
}

/// Paint the tree view: each visible node on its own row, the
/// depth encoded by the connector prefix (`└─`, `├─`, `│`), the
/// depth limit from the argument (the CLI's --depth flag,
/// default 6). The pan offset shifts whole rows (the sideways
/// scroll); the metric block stays right-aligned at the edge.
pub fn paint_tree(
    grid: &mut DiffGrid,
    state: &TuiState,
    root: &TreeNode,
    depth: u8,
    wanted: &[TreeCol],
    depth_styles: &[u8],
    accent_style: u8,
) {
    let total = root.visible_rows(depth);
    let data_budget = state.rows.saturating_sub(1);
    let max_start = total.saturating_sub(data_budget);
    let start = state.scroll.min(max_start);

    // The deepest prefix reserves the gutter: 3 cells per level
    // past the root, so every row's metrics land at one column.
    let gutter = 3 * (depth as usize).saturating_sub(1);
    let left_fixed = gutter + 7 + 1; // prefix room + PID(7) + gap
    let mut cols: Vec<TreeCol> = wanted.to_vec();
    // Drop trailing metric columns until the name keeps room.
    while !cols.is_empty() && left_fixed + metrics_width(&cols) + 12 > state.cols {
        cols.pop();
    }
    let metrics_at = state.cols.saturating_sub(metrics_width(&cols));

    // The selection: the visible window's leader in the session's
    // metric (tie: the first walked). Marked only when the leader
    // actually carries the metric - a flat screen has no focal
    // point to lie about.
    let sort = state.sort;
    let mut leader_rank = f64::NEG_INFINITY;
    let mut leader_pid: Option<u32> = None;
    let mut probe_skipped = 0usize;
    let mut probe_painted = 0usize;
    walk(root, depth, "", &mut |node, _prefix, _depth_lvl| {
        if probe_skipped < start {
            probe_skipped += 1;
            return;
        }
        if probe_painted >= data_budget {
            return;
        }
        probe_painted += 1;
        let rank = node.rank(sort);
        if rank > leader_rank {
            leader_rank = rank;
            leader_pid = Some(node.pid);
        }
    });
    let leader = leader_pid.filter(|_| leader_rank > 0.0);

    // Walk the visible rows, painting those in [start, end).
    let mut painted = 0usize;
    let mut skipped = 0usize;
    walk(root, depth, "", &mut |node, prefix, depth_lvl| {
        // The row's depth from the root (0 = the root row): the
        // hadal lightness ladder's index.
        let level = (depth as usize).saturating_sub(depth_lvl as usize);
        let row_style = depth_styles
            .get(level.min(depth_styles.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0);
        let selected = leader == Some(node.pid);
        if skipped < start {
            skipped += 1;
            return;
        }
        if painted >= data_budget {
            return;
        }
        let mut line = Line::new();
        if selected {
            line.push('\u{258c}', accent_style);
        }
        line.push_str(prefix, row_style);
        line.push_str(&format!("{:>7}", node.pid), row_style);
        line.push(' ', 0);
        let name_budget = metrics_at.saturating_sub(line.width());
        if name_budget >= 4 {
            let (name_fitted, _) = fit(
                &crate::util::comm_to_display(node.name.as_bytes()),
                name_budget,
            );
            line.push_str(
                &name_fitted,
                if selected { accent_style } else { row_style },
            );
        }
        line.pad_to(metrics_at, 0);
        let mut at = metrics_at;
        for col in &cols {
            line.set_column(at, &col.text_of(node), col.width(), true, row_style);
            at += col.width() + 1;
        }
        line.pad_to(state.cols, 0);
        grid.put_line(state.row_base + painted, state.col_base, &line);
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

    /// A nested workload helper: root -> mid -> leaf chain (every
    /// node carries the SAME metrics, so the alignment assertions
    /// can compare metric cells across rows byte for byte).
    fn nested(depth: u8) -> TreeNode {
        let mut leaf = TreeNode::leaf(300, "worker", 10.0);
        leaf.runtime_ns = 10_000_000;
        if depth >= 3 {
            let mut mid2 = TreeNode::leaf(300, "mid2", 10.0);
            mid2.runtime_ns = 10_000_000;
            mid2.children.push(leaf);
            leaf = mid2;
        }
        let mut mid = TreeNode::leaf(200, "mid", 10.0);
        mid.runtime_ns = 10_000_000;
        mid.children.push(leaf);
        let mut root = TreeNode::leaf(100, "root", 10.0);
        root.runtime_ns = 10_000_000;
        root.children.push(mid);
        root
    }

    /// Depth 6 (the default): the 3-level workload renders every
    /// level, connectors intact.
    #[test]
    fn depth_six_shows_the_full_chain() {
        let tree = nested(3);
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(
            &mut grid,
            &TuiState::new(24, 80),
            &tree,
            6,
            &[TreeCol::Cpu, TreeCol::Runtime, TreeCol::Wait],
            &[],
            0,
        );
        let _ = grid.flush();
        let row0 = grid.painted_row(0);
        let row1 = grid.painted_row(1);
        let row2 = grid.painted_row(2);
        let row3 = grid.painted_row(3);
        assert!(row0.contains("100 root"), "the root row: {row0:?}");
        assert!(
            row1.starts_with("└─") && row1.contains("200 mid"),
            "the mid row keeps the connector and the name: {row1:?}"
        );
        assert!(row2.contains("300 mid2"), "the second mid row: {row2:?}");
        assert!(
            row3.contains("└─") && row3.contains("worker"),
            "the leaf row: {row3:?}"
        );
    }

    /// Depth 1 truncates to the root only.
    #[test]
    fn depth_one_truncates_to_the_root() {
        let tree = nested(3);
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(&mut grid, &TuiState::new(24, 80), &tree, 1, &[], &[], 0);
        let _ = grid.flush();
        assert!(grid.painted_row(0).contains("100 root"));
        assert!(
            grid.painted_row(1).trim().is_empty(),
            "children truncated at depth 1"
        );
    }

    /// Depth 2 shows root + mid, truncates the leaf.
    #[test]
    fn depth_two_shows_two_levels() {
        let tree = nested(3);
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(&mut grid, &TuiState::new(24, 80), &tree, 2, &[], &[], 0);
        let _ = grid.flush();
        assert!(
            grid.painted_row(1).contains("200 mid"),
            "the mid row: {:?}",
            grid.painted_row(1)
        );
        assert!(
            grid.painted_row(2).trim().is_empty(),
            "the leaf truncated at depth 2"
        );
    }

    /// The metric columns land at ONE cell index for every row,
    /// whatever the row's indentation depth (the gutter law).
    #[test]
    fn the_metrics_align_across_the_indentation() {
        let tree = nested(3);
        let state = TuiState::new(24, 80);
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(
            &mut grid,
            &state,
            &tree,
            3,
            &[TreeCol::Cpu, TreeCol::Runtime, TreeCol::Wait],
            &[],
            0,
        );
        let _ = grid.flush();
        // The metric block at 80 cols: left_fixed = 3*(3-1)+8 = 14,
        // metrics (6+11+8 + 2 gaps = 27) start at 53.
        let at = 53;
        let rows: Vec<Vec<char>> = (0..3)
            .map(|r| {
                grid.painted_row_cells(r)[at..at + 8]
                    .iter()
                    .map(|c| c.glyph)
                    .collect()
            })
            .collect();
        for (i, pair) in rows.windows(2).enumerate() {
            assert_eq!(
                pair[0],
                pair[1],
                "rows {i} and {} share the metric cells",
                i + 1
            );
        }
        assert!(rows[0].iter().collect::<String>().contains("10.0"));
    }

    /// Every tree row is a full-width line: the tail is owned
    /// spaces, so a previous frame's longer row erases itself.
    #[test]
    fn the_tree_rows_are_full_width() {
        let tree = nested(3);
        let state = TuiState::new(24, 80);
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(&mut grid, &state, &tree, 3, &[], &[], 0);
        let _ = grid.flush();
        for r in 0..3 {
            assert_eq!(
                grid.painted_row(r).chars().count(),
                80,
                "row {r} spans the viewport"
            );
        }
    }

    /// Unknowns render as `-`; a measured wait renders in ms.
    #[test]
    fn unknowns_dash_out_and_measured_waits_render() {
        let mut node = TreeNode::leaf(9, "measured", 2.0);
        node.wait_ns = 15_000_000;
        node.rss_bytes = Some(2048);
        node.state = 'R';
        assert_eq!(TreeCol::Wait.text_of(&node), "15");
        assert_eq!(TreeCol::Rss.text_of(&node), "2.0KB");
        assert_eq!(TreeCol::State.text_of(&node), "R");
        let bare = TreeNode::leaf(10, "bare", 0.0);
        assert_eq!(TreeCol::Wait.text_of(&bare), "-");
        assert_eq!(TreeCol::Rss.text_of(&bare), "-");
        assert_eq!(TreeCol::State.text_of(&bare), "-");
    }

    /// The sibling law with the runtime tiebreak: equal CPU%
    /// orders by runtime, then PID.
    #[test]
    fn sibling_sort_orders_by_cpu_then_runtime_then_pid() {
        let mut a = TreeNode::leaf(1, "a", 5.0);
        a.runtime_ns = 1;
        let mut b = TreeNode::leaf(2, "b", 5.0);
        b.runtime_ns = 9;
        let mut root = TreeNode::leaf(0, "root", 0.0);
        root.children.push(a);
        root.children.push(b);
        root.sort_siblings();
        assert_eq!(root.children[0].pid, 2, "the bigger runtime first");
    }

    /// The hadal depth law on the tree: each level's row wears
    /// its own style (the caller's ladder), the metrics aligned.
    #[test]
    fn the_depth_styles_ride_the_levels() {
        let tree = nested(3);
        let state = TuiState::new(24, 80);
        let mut grid = DiffGrid::new(24, 80);
        // The style indexes the test names must EXIST on the grid
        // (the flush indexes the registered table).
        let s4 = grid.register_style("s4");
        let s5 = grid.register_style("s5");
        let s6 = grid.register_style("s6");
        paint_tree(&mut grid, &state, &tree, 3, &[], &[s4, s5, s6], 1);
        let _ = grid.flush();
        // The root row (level 0) wears style 4, the mid (level 1)
        // style 5, the leaf (level 2) style 6.
        let at = grid
            .painted_row(0)
            .find("100")
            .expect("the root's pid rides");
        assert_eq!(
            grid.painted_row_cells(0)[at].style,
            s4,
            "the root's depth style"
        );
        let mid = grid
            .painted_row(1)
            .find("200")
            .expect("the mid's pid rides");
        assert_eq!(
            grid.painted_row_cells(1)[mid].style,
            s5,
            "the mid's depth style"
        );
    }

    /// The selection: the hottest visible row carries the marker
    /// and the bright name; a flat estate marks nothing.
    #[test]
    fn the_hottest_row_wears_the_marker() {
        let tree = nested(3);
        let state = TuiState::new(24, 80);
        let mut grid = DiffGrid::new(24, 80);
        grid.register_style("accent");
        paint_tree(&mut grid, &state, &tree, 3, &[], &[], 1);
        let _ = grid.flush();
        let rows: Vec<String> = (0..3).map(|r| grid.painted_row(r)).collect();
        let marked: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.contains('\u{258c}'))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(marked, vec![0], "one marked row: the leader's");
        let _ = grid.flush();

        // A flat estate (every cpu 0.0): no marker at all.
        let flat = TreeNode::leaf(1, "idle", 0.0);
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(&mut grid, &TuiState::new(24, 80), &flat, 2, &[], &[], 1);
        let _ = grid.flush();
        assert!(
            !grid.painted_row(0).contains('\u{258c}'),
            "no busy leader: no marker"
        );
    }

    /// A sibling list whose metrics disagree on every ordering,
    /// plus one child with nothing read.
    fn estate() -> TreeNode {
        let mut hot = TreeNode::leaf(11, "hot", 90.0);
        hot.runtime_ns = 1_000_000;
        hot.rss_bytes = Some(1);
        let mut big = TreeNode::leaf(12, "big", 1.0);
        big.runtime_ns = 2_000_000;
        big.rss_bytes = Some(9_000_000);
        let mut slow = TreeNode::leaf(13, "slow", 5.0);
        slow.runtime_ns = 3_000_000;
        slow.wait_ns = 9_000_000;
        slow.rss_bytes = Some(2_000_000);
        let mut blind = TreeNode::leaf(14, "blind", 0.0);
        blind.rss_bytes = None;
        let mut root = TreeNode::leaf(1, "root", 0.0);
        root.children = vec![blind, slow, big, hot];
        root
    }

    /// The sort law in the other metrics: RSS descending with the
    /// unread value last, runtime descending, wait descending -
    /// the ties to a total order.
    #[test]
    fn sibling_sort_by_mem_time_and_wait() {
        let mut tree = estate();
        tree.sort_siblings_by(SortKey::Mem);
        let order: Vec<u32> = tree.children.iter().map(|c| c.pid).collect();
        assert_eq!(
            order,
            vec![12, 13, 11, 14],
            "mem: big, slow, hot, unread last"
        );
        tree.sort_siblings_by(SortKey::Time);
        let order: Vec<u32> = tree.children.iter().map(|c| c.pid).collect();
        assert_eq!(order, vec![13, 12, 11, 14], "time: the most runtime first");
        tree.sort_siblings_by(SortKey::Wait);
        let order: Vec<u32> = tree.children.iter().map(|c| c.pid).collect();
        assert_eq!(
            order,
            vec![13, 11, 12, 14],
            "wait: the one that waited, then the ties by pid"
        );
        // The default metric is the law's first form, byte for byte.
        tree.sort_siblings_by(SortKey::Cpu);
        let order: Vec<u32> = tree.children.iter().map(|c| c.pid).collect();
        assert_eq!(order, vec![11, 13, 12, 14], "cpu: hot, slow, big, idle");
    }

    /// The leader marker follows the session's metric: under mem
    /// the biggest row wears it, under time the longest-running one.
    #[test]
    fn the_leader_marker_follows_the_sort_metric() {
        let mut tree = estate();
        tree.sort_siblings_by(SortKey::Mem);
        let mut state = TuiState::new(24, 80);
        state.sort = SortKey::Mem;
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(
            &mut grid,
            &state,
            &tree,
            6,
            &[TreeCol::Cpu, TreeCol::Rss],
            &[],
            0,
        );
        let _ = grid.flush();
        let marked = (0..5)
            .find(|r| grid.painted_row(*r).starts_with('\u{258c}'))
            .expect("a row wears the marker");
        assert!(
            grid.painted_row(marked).contains("12 big"),
            "the biggest row leads under mem"
        );
        state.sort = SortKey::Time;
        tree.sort_siblings_by(SortKey::Time);
        let mut grid = DiffGrid::new(24, 80);
        paint_tree(
            &mut grid,
            &state,
            &tree,
            6,
            &[TreeCol::Cpu, TreeCol::Runtime],
            &[],
            0,
        );
        let _ = grid.flush();
        let marked = (0..5)
            .find(|r| grid.painted_row(*r).starts_with('\u{258c}'))
            .expect("a row wears the marker");
        assert!(
            grid.painted_row(marked).contains("13 slow"),
            "the longest runtime leads under time"
        );
    }
}
