// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The session's tests (split from session.rs under the
//! size-cap law: a pure move, no assertion changed).

use super::*;

fn state(rows: usize) -> TuiState {
    TuiState::new(rows, 80)
}

static HOST: HostStats = HostStats {
    cpu_pct: None,
    mem_pct: None,
    swap_pct: None,
    mem_bytes: None,
    swap_bytes: None,
    load1: None,
    load5: None,
    load15: None,
    runqueue: None,
    per_core: Vec::new(),
    per_core_burst: Vec::new(),
    cpu_burst: crate::tui::burst::Burst::None,
    uptime_secs: None,
    cores: 0,
    swap_kinds: Vec::new(),
    knob: crate::tui::stats::Knob::Absent,
};
static TICKS: TickStats = TickStats {
    page_pages: 0,
    block_bytes: 0,
    drop: 0,
    evict: 0,
    overflow: 0,
    wait_offers: 0,
    runtime_offers: 0,
};

fn frame<'a>(state: &'a TuiState, tree: &'a TreeNode, palette: &'a str) -> TickRender<'a> {
    TickRender {
        state,
        view: View::Tree,
        rows: &[],
        tree,
        depth: 6,
        framework: "oQs",
        palette,
        color: false,
        host: &HOST,
        ticks: &TICKS,
        interval_secs: 1.0,
        precision: false,
        help_open: false,
        spire: None,
    }
}

/// The key law: q quits; t cycles the palette; f cycles the
/// framework; up/down scroll; h toggles the help; c closes it
/// (only when open); nothing else exists.
#[test]
fn the_locked_keys_do_exactly_that() {
    let mut s = state(24);
    assert!(apply_key(Key::Quit, &mut s, 100, 22), "q quits");
    assert!(!apply_key(Key::Theme, &mut s, 100, 22));
    assert_eq!(s.palette_index, 1, "t cycles the palette");
    assert!(!apply_key(Key::Framework, &mut s, 100, 22));
    assert_eq!(
        s.framework(),
        "oQs",
        "f cycles the framework off the default deck"
    );
    let before = s.scroll;
    apply_key(Key::Down, &mut s, 100, 22);
    assert_eq!(s.scroll, before + 1, "down scrolls");
    apply_key(Key::Up, &mut s, 100, 22);
    assert_eq!(s.scroll, before, "up scrolls back");
    assert!(!apply_key(Key::Help, &mut s, 100, 22));
    assert!(s.help_open, "h opens the help");
    assert!(!apply_key(Key::Help, &mut s, 100, 22));
    assert!(!s.help_open, "h again closes it");
    apply_key(Key::Help, &mut s, 100, 22);
    assert!(!apply_key(Key::CloseHelp, &mut s, 100, 22));
    assert!(!s.help_open, "c closes the open help");
    // c on a closed help is ignored (no toggle, no state).
    assert!(!apply_key(Key::CloseHelp, &mut s, 100, 22));
    assert!(!s.help_open, "c on a closed help stays closed");
    // s cycles the sort metric through the whole list and wraps.
    assert_eq!(s.sort, SortKey::Cpu, "the default metric is cpu");
    assert!(!apply_key(Key::Sort, &mut s, 100, 22));
    assert_eq!(s.sort, SortKey::Mem);
    apply_key(Key::Sort, &mut s, 100, 22);
    assert_eq!(s.sort, SortKey::Time);
    apply_key(Key::Sort, &mut s, 100, 22);
    assert_eq!(s.sort, SortKey::Wait);
    apply_key(Key::Sort, &mut s, 100, 22);
    assert_eq!(s.sort, SortKey::Cpu, "the cycle wraps to cpu");
}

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
    let t = frame(&s, &tree, "oQs");
    let _ = render_tick(&mut grid, &t);
    let last = grid.painted_row(39);
    assert!(last.contains("sort cpu"), "{last:?}");
}

/// The options ride the CLI: depth, framework, palette, and
/// the tick in seconds (never below one).
#[test]
fn the_options_ride_the_cli() {
    let cli = Cli::parse(["--realtime", "5", "--theme-colors", "caffee"]).unwrap();
    let options = TuiOptions::from_cli(&cli);
    assert_eq!(options.depth, cli.depth);
    assert_eq!(
        options.framework, "oQs-cosmic",
        "the cosmic deck opens by default"
    );
    assert_eq!(
        options.palette, "caffee",
        "--theme-colors is the opening palette"
    );
    assert_eq!(options.tick, Duration::from_secs(5));
    assert_eq!(palette_start("caffee"), 5);
    assert_eq!(palette_start("mono"), 7);
    assert_eq!(
        palette_start("not-a-palette"),
        0,
        "unknown: the default seat"
    );
}

/// The render: the frame rides the body, the body's rows
/// shrink by the cosmic's height.
#[test]
fn the_frame_and_body_compose() {
    let mut grid = DiffGrid::new(24, 80);
    let s = state(24);
    let tree = TreeNode::leaf(1, "p", 1.0);
    let (out, _) = render_tick(&mut grid, &frame(&s, &tree, "oQs"));
    assert!(!out.is_empty(), "the first frame paints");
    assert!(
        grid.painted_row(0).contains("CPU "),
        "the hadal stratum 1: {:?}",
        grid.painted_row(0)
    );
    assert!(
        grid.painted_row(2).starts_with('─'),
        "the rule: {:?}",
        grid.painted_row(2)
    );
    assert!(
        grid.painted_row(3).contains("1 p"),
        "the body under the cosmic: {:?}",
        grid.painted_row(3)
    );
}

/// The scroll window is the body's real viewport (night-cosmic-engine):
/// the loop clamps with the data-row budget the render measured - the
/// cosmic's real height, the view's own header line included - and the
/// tree's data length counts the root's own row, so Down to the bottom
/// lands on the tree's LAST row (proc150). The guessed rows-minus-two
/// viewport and the children-only data length left the tail two rows
/// short: proc149/proc150 were unreachable on oQs at 80x24.
#[test]
fn the_scroll_window_rides_the_real_body_budget() {
    let mut root = TreeNode::leaf(1, "PIDONE-ROOT", 0.0);
    for i in 1..=150u32 {
        root.children
            .push(TreeNode::leaf(i, &format!("proc{i}"), 1.0));
    }
    let s = state(24); // 80 cols; the frame() helper paints oQs
    let mut grid = DiffGrid::new(24, 80);
    let (_, budget) = render_tick(&mut grid, &frame(&s, &root, "oQs"));
    let total = tree_row_total(&root, 6);
    assert_eq!(total, 151, "the root's own row rides the data length");
    let mut s2 = state(24);
    for _ in 0..200 {
        apply_key(Key::Down, &mut s2, total, budget);
    }
    assert_eq!(
        s2.scroll,
        total - budget,
        "the window floors at the data's tail"
    );
    // A fresh grid paints whole (the diff on the first grid would
    // emit only the changed cells): the tree's tail row must be ON
    // the screen.
    let mut grid2 = DiffGrid::new(24, 80);
    let _ = render_tick(&mut grid2, &frame(&s2, &root, "oQs"));
    assert!(
        grid2.painted_row(22).contains("proc150"),
        "the tree's last row is reachable: {:?}",
        grid2.painted_row(22)
    );
    assert!(
        grid2.painted_row(3).contains("proc131"),
        "the window shows the tail's own head: {:?}",
        grid2.painted_row(3)
    );
}

/// The idle law through the full loop render: the same tick
/// twice emits nothing the second time.
#[test]
fn a_repeated_tick_is_idle() {
    let mut grid = DiffGrid::new(24, 80);
    let s = state(24);
    let tree = TreeNode::leaf(1, "p", 1.0);
    let _ = render_tick(&mut grid, &frame(&s, &tree, "oQs"));
    let (second, _) = render_tick(&mut grid, &frame(&s, &tree, "oQs"));
    assert_eq!(
        second, "",
        "identical data through the same frame: zero emit"
    );
}

/// The t-key's effect rides the NEXT paint (the palette name
/// changes in the footer's theme segment - hadal's strata
/// carry the metrics, not the palette).
#[test]
fn the_palette_cycle_shows_in_the_footer() {
    // 120 columns: the theme segment must survive the footer's
    // honesty clip (at 80 the WAIT verdict wins the room).
    let mut grid = DiffGrid::new(24, 120);
    let mut s = TuiState::new(24, 120);
    let tree = TreeNode::leaf(1, "p", 1.0);
    let _ = render_tick(&mut grid, &frame(&s, &tree, "oQs"));
    apply_key(Key::Theme, &mut s, 1, 22);
    let (out, _) = render_tick(&mut grid, &frame(&s, &tree, "nightrunner"));
    assert!(
        grid.painted_row(23).contains("theme nightrunner"),
        "the footer wears the cycled name: {:?}",
        grid.painted_row(23)
    );
    assert!(!out.is_empty());
}

/// The five frameworks paint pairwise-distinct frames from
/// the same data, at both the standard and the wide size (the
/// owner's verification law: 80x24 and 120x40).
#[test]
fn the_five_frameworks_paint_pairwise_distinct_frames() {
    let tree = TreeNode::leaf(1, "p", 1.0);
    for (rows, cols) in [(24usize, 80usize), (40, 120)] {
        let mut sigs = Vec::new();
        for framework in ["oQs", "spaceship", "focus", "cyberblade", "oQs-cosmic"] {
            let mut grid = DiffGrid::new(rows, cols);
            let s = state(rows);
            let (out, _) = render_tick(
                &mut grid,
                &TickRender {
                    state: &s,
                    view: View::Tree,
                    rows: &[],
                    tree: &tree,
                    depth: 6,
                    framework,
                    palette: "oQs",
                    color: false,
                    host: &HOST,
                    ticks: &TICKS,
                    interval_secs: 1.0,
                    precision: false,
                    help_open: false,
                    spire: None,
                },
            );
            assert!(!out.is_empty(), "{framework} paints at {rows}x{cols}");
            let sig: Vec<String> = (0..rows).map(|r| grid.painted_row(r)).collect();
            sigs.push((framework.to_string(), sig));
        }
        for i in 0..sigs.len() {
            for j in (i + 1)..sigs.len() {
                assert_ne!(
                    sigs[i].1, sigs[j].1,
                    "{} and {} paint the same frame at {rows}x{cols}",
                    sigs[i].0, sigs[j].0
                );
            }
        }
    }
}

/// The resize matrix's unit arm: every extreme size renders
/// without panic and never past the grid (20x5, 40x10, 80x24,
/// 120x40, 300x100).
#[test]
fn every_extreme_size_renders_inside_its_grid() {
    let tree = TreeNode::leaf(1, "root", 0.0);
    for (rows, cols) in [(5usize, 20usize), (10, 40), (24, 80), (40, 120), (100, 300)] {
        let mut grid = DiffGrid::new(rows, cols);
        let s = state(rows);
        let _ = render_tick(
            &mut grid,
            &TickRender {
                state: &s,
                view: View::Tree,
                rows: &[],
                tree: &tree,
                depth: 6,
                framework: "oQs",
                palette: "oQs",
                color: false,
                host: &HOST,
                ticks: &TICKS,
                interval_secs: 1.0,
                precision: false,
                help_open: false,
                spire: None,
            },
        );
        for r in 0..rows {
            assert!(
                grid.painted_row(r).chars().count() <= cols,
                "{rows}x{cols}: row {r} overflows"
            );
        }
    }
}

/// The steady-state heap law: for IDENTICAL data, every frame
/// allocates the SAME count and the SAME bytes - the renderer
/// churns at a constant, bounded rate and never grows with
/// the frame count (the near-zero-heap contract's own
/// definition: bounded churn, zero drift). The counter rides
/// the test build's counting allocator (test_alloc).
#[test]
fn the_steady_state_probe_measures_one_frame_cost() {
    // This helper is also collected by the parent test binary. Keep
    // that standalone invocation idle: only the deliberately re-executed
    // child process should measure the global counting allocator.
    if std::env::var_os("ZYCLANIUM_ALLOC_PROBE_ATTEMPT").is_none() {
        return;
    }
    let tree = TreeNode::leaf(1, "p", 1.0);
    let rows: Vec<TableRow> = (0..40)
        .map(|i| TableRow {
            pid: i,
            cgroup: String::new(),
            cpu_pct: 1.0,
            runtime_ms: 1,
            wait_ms: Some(1),
            rss_bytes: Some(2048),
            state: 'S',
            name: format!("proc{i}"),
        })
        .collect();
    let mut grid = DiffGrid::new(24, 80);
    let s = state(24);
    let make = || TickRender {
        state: &s,
        view: View::Table,
        rows: &rows,
        tree: &tree,
        depth: 6,
        framework: "oQs",
        palette: "oQs",
        color: false,
        host: &HOST,
        ticks: &TICKS,
        interval_secs: 1.0,
        precision: false,
        help_open: false,
        spire: None,
    };
    // Warm the caches (the first frame registers the styles).
    for _ in 0..10 {
        let _ = render_tick(&mut grid, &make());
    }
    let (calls_warm, _bytes_warm) = crate::test_alloc::alloc_snapshot();
    let _ = render_tick(&mut grid, &make());
    let (calls_one, bytes_one) = crate::test_alloc::alloc_snapshot();
    let per_frame_calls = calls_one - calls_warm;
    let per_frame_bytes = bytes_one - _bytes_warm;
    // Forty more frames of the SAME data: exactly forty times
    // the per-frame cost - any drift is a leak by another name.
    for _ in 0..40 {
        let _ = render_tick(&mut grid, &make());
    }
    let (calls_total, bytes_total) = crate::test_alloc::alloc_snapshot();
    assert_eq!(
        calls_total - calls_one,
        40 * per_frame_calls,
        "the alloc call count drifts per frame"
    );
    assert_eq!(
        bytes_total - bytes_one,
        40 * per_frame_bytes,
        "the alloc byte count drifts per frame"
    );
    println!(
        "steady-state render cost: {per_frame_calls} allocs, {per_frame_bytes} bytes per frame (constant across 40 frames)"
    );
    // The probe's machine answer, one line, parsed by the parent
    // test (which runs this probe in a process of its own - the
    // counting allocator measures ONLY this test's allocations
    // there, no parallel-pollution drift).
    println!("COST {per_frame_calls} {per_frame_bytes}");
}

/// The steady-state heap law, measured where nothing else
/// allocates: the parent re-executes the probe in a process of
/// its own (`--exact --test-threads 1`) TWICE and requires the
/// two answers to be IDENTICAL. A parallel test run would
/// pollute the global counting allocator with the other tests'
/// allocations (the CI red of night-zyclanium-tui-2: 16738 vs
/// 16720), so the measurement happens in a solo process and the
/// constancy is asserted across processes.
#[test]
fn the_steady_state_frame_allocates_a_constant_cost() {
    if cfg!(miri) {
        return;
    }
    let exe = std::env::current_exe().expect("the test binary path");
    let cost_of = |attempt: u32| -> (u64, u64) {
        let out = std::process::Command::new(&exe)
            .args([
                "--exact",
                "tui::session::tests::the_steady_state_probe_measures_one_frame_cost",
                "--nocapture",
                "--test-threads",
                "1",
            ])
            .env("ZYCLANIUM_ALLOC_PROBE_ATTEMPT", attempt.to_string())
            .output()
            .expect("the probe child spawns");
        assert!(
            out.status.success(),
            "the probe child failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        let line = stdout
            .lines()
            .find(|l| l.starts_with("COST "))
            .unwrap_or_else(|| panic!("no COST line in: {stdout:?}"));
        let mut it = line.split_whitespace();
        assert_eq!(it.next(), Some("COST"));
        let calls: u64 = it
            .next()
            .expect("the call count")
            .parse()
            .expect("a number");
        let bytes: u64 = it
            .next()
            .expect("the byte count")
            .parse()
            .expect("a number");
        (calls, bytes)
    };
    let first = cost_of(1);
    let second = cost_of(2);
    assert_eq!(first, second, "the per-frame cost drifts between runs");
    let (calls, bytes) = first;
    // The sanity bounds name the measured shape (the honest
    // near-zero-heap definition: bounded constant churn); the
    // claims ledger carries the exact measured values.
    assert!(calls > 0 && calls < 5_000, "calls/frame: {calls}");
    assert!(bytes > 0 && bytes < 2_000_000, "bytes/frame: {bytes}");
}

/// The SGR bodies an emit carries ("38;2;74;222;128" for the one
/// paint): the parameter run before an `m`, cursor jumps skipped.
fn sgr_bodies(out: &str) -> Vec<&str> {
    out.split("\x1b[")
        .skip(1)
        .filter_map(|seg| {
            let end = seg
                .find(|c: char| !(c.is_ascii_digit() || c == ';'))
                .unwrap_or(seg.len());
            seg[end..].starts_with('m').then(|| &seg[..end])
        })
        .collect()
}

/// The blink the owner saw - colors cycling while the footer
/// named one palette - was the style table growing by its ramp on
/// every frame until the u8 index wrapped and cells wore each
/// other's colors. Sixty changing frames under netrunner: the
/// table registers the ramp and the depth ladder once and never
/// grows, and every color the frames emit keeps the palette's
/// anchored hue (green over red and blue - the ladder dims
/// lightness, it never moves the hue).
#[test]
fn the_style_table_stays_put_across_a_long_run() {
    let mut grid = DiffGrid::new(24, 120);
    let s = TuiState::new(24, 120);
    let mut emitted = String::new();
    for tick in 0..60u32 {
        let tree = TreeNode::leaf(1, "p", (tick % 7) as f64 * 10.0);
        let mut t = frame(&s, &tree, "netrunner");
        t.color = true;
        let (out, _) = render_tick(&mut grid, &t);
        emitted.push_str(&out);
        assert_eq!(
            grid.style_count(),
            12,
            "frame {tick}: plain + the ramp's three + the two burst colors + the depth ladder's six"
        );
    }
    let bodies = sgr_bodies(&emitted);
    assert!(!bodies.is_empty(), "sixty frames painted something");
    for body in &bodies {
        let nums: Vec<u8> = body
            .split(';')
            .map(|n| n.parse::<u8>().expect("an SGR number"))
            .collect();
        assert_eq!(&nums[..2], &[38, 2], "the one paint only: {body}");
        let (r, g, b) = (nums[2], nums[3], nums[4]);
        assert!(
            g >= r && g >= b,
            "netrunner's hue stays anchored (g {g} over r {r}, b {b})"
        );
    }
}

/// The cosmic deck rides the loop in the owner's order: the cpu
/// line under the title, the thread grid under it, the memory and
/// swap decks below, the rates last.
#[test]
fn the_cosmic_deck_rides_the_loop_in_the_owners_order() {
    let tree = TreeNode::leaf(1, "p", 1.0);
    let mut grid = DiffGrid::new(24, 80);
    let s = TuiState::new(24, 80);
    let mut t = frame(&s, &tree, "oQs");
    t.framework = "oQs-cosmic";
    let _ = render_tick(&mut grid, &t);
    assert!(
        grid.painted_row(0).starts_with("zyclanium - oQs"),
        "{}",
        grid.painted_row(0)
    );
    assert!(
        grid.painted_row(1).starts_with("cpu -"),
        "{}",
        grid.painted_row(1)
    );
    assert_eq!(
        grid.painted_row(2).trim_end(),
        "threads -",
        "the grid's honest dash"
    );
    assert!(
        grid.painted_row(3).starts_with("Mem -"),
        "{}",
        grid.painted_row(3)
    );
    assert!(
        grid.painted_row(4).starts_with("Swap -"),
        "{}",
        grid.painted_row(4)
    );
    assert!(
        grid.painted_row(5).contains("pg "),
        "{}",
        grid.painted_row(5)
    );
}

/// The floating notice rides through the whole loop render while
/// the terminal is under the floor (45 columns by 8 rows), and
/// never at or above it.
#[test]
fn the_too_small_notice_rides_under_the_floor() {
    let tree = TreeNode::leaf(1, "p", 1.0);
    for (rows, cols) in [(7usize, 80usize), (8, 44), (4, 30)] {
        let mut grid = DiffGrid::new(rows, cols);
        let s = TuiState::new(rows, cols);
        let _ = render_tick(&mut grid, &frame(&s, &tree, "oQs"));
        let joined = (0..rows)
            .map(|r| grid.painted_row(r))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            joined.contains("ups the screen"),
            "{rows}x{cols}: the notice rides: {joined:?}"
        );
    }
    for (rows, cols) in [(8usize, 45usize), (24, 80), (36, 98)] {
        let mut grid = DiffGrid::new(rows, cols);
        let s = TuiState::new(rows, cols);
        let _ = render_tick(&mut grid, &frame(&s, &tree, "oQs"));
        let joined = (0..rows)
            .map(|r| grid.painted_row(r))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !joined.contains("ups the screen"),
            "{rows}x{cols}: the floor stands: {joined:?}"
        );
    }
}
