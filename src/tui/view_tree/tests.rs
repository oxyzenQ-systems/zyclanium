// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The tree view's tests (split from view_tree.rs under the
//! size-cap law: a pure move, no assertion changed).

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
