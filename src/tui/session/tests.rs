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
        color: None,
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
    assert!(apply_key(Key::Quit, &mut s, 100), "q quits");
    assert!(!apply_key(Key::Theme, &mut s, 100));
    assert_eq!(s.palette_index, 1, "t cycles the palette");
    assert!(!apply_key(Key::Framework, &mut s, 100));
    assert_eq!(s.framework(), "spaceship", "f cycles the framework");
    let before = s.scroll;
    apply_key(Key::Down, &mut s, 100);
    assert_eq!(s.scroll, before + 1, "down scrolls");
    apply_key(Key::Up, &mut s, 100);
    assert_eq!(s.scroll, before, "up scrolls back");
    assert!(!apply_key(Key::Help, &mut s, 100));
    assert!(s.help_open, "h opens the help");
    assert!(!apply_key(Key::Help, &mut s, 100));
    assert!(!s.help_open, "h again closes it");
    apply_key(Key::Help, &mut s, 100);
    assert!(!apply_key(Key::CloseHelp, &mut s, 100));
    assert!(!s.help_open, "c closes the open help");
    // c on a closed help is ignored (no toggle, no state).
    assert!(!apply_key(Key::CloseHelp, &mut s, 100));
    assert!(!s.help_open, "c on a closed help stays closed");
}

/// The options ride the CLI: depth, framework, palette, and
/// the tick in seconds (never below one).
#[test]
fn the_options_ride_the_cli() {
    let cli = Cli::parse(["--realtime", "5", "--theme-colors", "caffee"]).unwrap();
    let options = TuiOptions::from_cli(&cli);
    assert_eq!(options.depth, cli.depth);
    assert_eq!(options.framework, "oQs");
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
/// shrink by the chrome's height.
#[test]
fn the_frame_and_body_compose() {
    let mut grid = DiffGrid::new(24, 80);
    let s = state(24);
    let tree = TreeNode::leaf(1, "p", 1.0);
    let out = render_tick(&mut grid, &frame(&s, &tree, "oQs"));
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
        "the body under the chrome: {:?}",
        grid.painted_row(3)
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
    let second = render_tick(&mut grid, &frame(&s, &tree, "oQs"));
    assert_eq!(
        second, "",
        "identical data through the same frame: zero emit"
    );
}

/// The t-key's effect rides the NEXT paint (the palette name
/// in the header changes).
#[test]
fn the_palette_cycle_shows_in_the_header() {
    let mut grid = DiffGrid::new(24, 80);
    let mut s = state(24);
    let tree = TreeNode::leaf(1, "p", 1.0);
    let _ = render_tick(&mut grid, &frame(&s, &tree, "oQs"));
    apply_key(Key::Theme, &mut s, 1);
    let out = render_tick(&mut grid, &frame(&s, &tree, "nightrunner"));
    assert!(
        grid.painted_row(0).contains("zyclanium - nightrunner"),
        "the header wears the cycled name: {:?}",
        grid.painted_row(0)
    );
    assert!(!out.is_empty());
}
