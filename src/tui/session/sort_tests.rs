// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The sort law's tests (night-cybermaster-5; split from
//! tests.rs under the size-cap law: a pure move, no assertion
//! changed).

use super::*;

/// A sibling list for the sort law: three children whose metrics
/// disagree on every ordering (the hot one is small, the big one
/// is slow, the slow one is idle) plus one child with nothing read.
fn sort_estate() -> TreeNode {
    let mut hot = TreeNode::leaf(11, "hot", 90.0);
    hot.runtime_ns = 1_000_000;
    hot.wait_ns = 0;
    hot.rss_bytes = Some(1);
    let mut big = TreeNode::leaf(12, "big", 1.0);
    big.runtime_ns = 2_000_000;
    big.wait_ns = 5_000_000;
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

fn child_order(root: &TreeNode) -> Vec<u32> {
    root.children.iter().map(|c| c.pid).collect()
}

/// The sort law on a fresh answer: every metric orders the sibling
/// lists its own way, in place; an unread RSS sinks below the read
/// ones; the table's rows take the same metric.
#[test]
fn the_sort_law_orders_every_sibling_list_by_the_metric() {
    let mut tick = SessionTick {
        rows: Vec::new(),
        tree: sort_estate(),
        stats: TickStats::default(),
    };
    sort_answer(&mut tick, SortKey::Cpu);
    assert_eq!(
        child_order(&tick.tree),
        vec![11, 13, 12, 14],
        "cpu: hot, slow, big, idle"
    );
    sort_answer(&mut tick, SortKey::Mem);
    assert_eq!(
        child_order(&tick.tree),
        vec![12, 13, 11, 14],
        "mem: big, slow, hot, then the unread RSS last"
    );
    sort_answer(&mut tick, SortKey::Time);
    assert_eq!(
        child_order(&tick.tree),
        vec![13, 12, 11, 14],
        "time: the most runtime first"
    );
    sort_answer(&mut tick, SortKey::Wait);
    assert_eq!(
        child_order(&tick.tree),
        vec![13, 12, 11, 14],
        "wait: the most waited first"
    );
    // The rows ride the same law.
    let row = |pid: u32, cpu: f64, rss: Option<u64>| TableRow {
        pid,
        cgroup: String::new(),
        cpu_pct: cpu,
        runtime_ms: 0,
        wait_ms: None,
        rss_bytes: rss,
        state: 'S',
        name: "p".into(),
    };
    tick.rows = vec![
        row(1, 9.0, Some(1)),
        row(2, 1.0, None),
        row(3, 5.0, Some(9)),
    ];
    sort_answer(&mut tick, SortKey::Mem);
    let pids: Vec<u32> = tick.rows.iter().map(|r| r.pid).collect();
    assert_eq!(
        pids,
        vec![3, 1, 2],
        "the table sorts by the same metric, unread last"
    );
}

/// The footer names the metric behind the help door.
#[test]
fn the_footer_names_the_sort_metric() {
    let tree = TreeNode::leaf(1, "p", 1.0);
    let mut grid = DiffGrid::new(40, 160);
    let s = TuiState::new(40, 160);
    let t = super::tests::frame(&s, &tree, "oQs");
    let _ = render_tick(&mut grid, &t);
    let last = grid.painted_row(39);
    assert!(last.contains("sort cpu"), "{last:?}");
}
