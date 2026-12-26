// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The interactive session: the event loop. The terminal
//! lifecycle belongs to the terminal layer (crate::terminal::
//! lifecycle enters before the loop and leaves on every exit
//! path); the loop owns the cadence:
//!   - the first tick runs BEFORE the first frame: the session
//!     opens on real data;
//!   - frame 0 is a FULL emit over the cleared alternate screen
//!     (never a diff against a shell prompt the grid never saw);
//!   - keys are waited for with poll(2) between ticks - a key
//!     paints the moment it lands, and a signal ends the wait at
//!     once (the handlers are installed without SA_RESTART);
//!   - SIGWINCH clears and repaints whole; so does a resume from
//!     Ctrl-Z (the terminal came back through the shell);
//!   - the exit signals (SIGINT/SIGTERM/SIGHUP/SIGQUIT) leave
//!     through the same door as q, with 128 + signal;
//!   - a failing tick is an Err (the session restores on its
//!     drop), never a process::exit that skips the restore.
//!
//! The key set is the owner's locked MVP law: t (palette), f
//! (framework), up/down (scroll), h (help overlay, toggles), c
//! (closes the help - only when it is open), q (quit) - nothing
//! else. Ctrl-C still works (raw mode keeps ISIG); a tty with
//! ISIG off hands it over as the 0x03 byte, which decodes as quit
//! too.

use std::time::{Duration, Instant};

use super::TuiState;
use super::render::DiffGrid;
use super::stats::{HostStats, Sampler, TickStats};
use super::view_tree::{TreeCol, TreeNode, paint_tree};
use crate::cli::{Cli, ColorMode};
use crate::error::Result;
use crate::terminal::{self, Key, KeyReader, Ready};
use crate::tui::view_table::{TableRow, paint_table};

/// The session tree's metric columns (the widest set; paint_tree
/// drops trailing ones when the terminal is too narrow).
const TREE_COLS: &[TreeCol] = &[
    TreeCol::Cpu,
    TreeCol::Runtime,
    TreeCol::Wait,
    TreeCol::Rss,
    TreeCol::State,
];

/// The view the loop shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// The tabular listing.
    Table,
    /// The vision tree (the default).
    Tree,
}

/// One key's effect on the state (pure; the loop calls this per
/// decoded key). Returns true when the loop should QUIT.
pub fn apply_key(key: Key, state: &mut TuiState, data_len: usize) -> bool {
    match key {
        Key::Quit => return true,
        Key::Theme => {
            let _ = state.cycle_palette(); // the palette rides the next paint
        }
        Key::Framework => {
            let _ = state.cycle_framework(); // the framework rides the next paint
        }
        Key::Up => state.scroll_up(),
        Key::Down => state.scroll_down(data_len, body_rows(state.rows)),
        Key::Help => {
            // h toggles: the same key opens and closes the overlay.
            state.help_open = !state.help_open;
        }
        Key::CloseHelp => {
            // c closes ONLY when open; closed, it is ignored.
            state.help_open = false;
        }
    }
    false
}

/// The body's row budget: the viewport minus the chrome (header +
/// rule) - the scroll window means "the visible viewport".
fn body_rows(rows: usize) -> usize {
    rows.saturating_sub(2)
}

/// The session's options: the CLI's theme choices and cadence.
#[derive(Debug, Clone)]
pub struct TuiOptions {
    pub depth: u8,
    pub framework: String,
    /// The palette the session OPENS on (--theme-colors, honored).
    pub palette: String,
    /// The color pipeline the ladder chose (None = mono: NO_COLOR,
    /// --no-color, or a dumb pipe - the ramp registers nothing).
    pub color: Option<ColorMode>,
    /// --precision: the exact-counter header (SI bytes, exact
    /// rates) instead of the default percentages.
    pub precision: bool,
    pub tick: Duration,
}

impl TuiOptions {
    pub fn from_cli(cli: &Cli) -> Self {
        Self {
            depth: cli.depth,
            framework: cli.theme_framework.clone(),
            palette: cli.theme_colors.clone(),
            color: color_of(cli),
            precision: cli.precision,
            tick: Duration::from_secs(cli.realtime.max(1)),
        }
    }
}

/// The color ladder the session renders with: --no-color is the
/// explicit off; NO_COLOR wins over any capability unless
/// --force-color names its pipeline explicitly (the owner's
/// forced-explicit-beats-implicit law); the terminal's own rung
/// decides otherwise (truecolor -> oklab, 256 -> the cube, else
/// legacy).
fn color_of(cli: &Cli) -> Option<ColorMode> {
    if cli.no_color {
        return None;
    }
    if std::env::var_os("NO_COLOR").is_some() && !cli.color_forced {
        return None;
    }
    Some(if cli.color_forced {
        cli.color_mode
    } else {
        match crate::output::stdout_capability() {
            crate::output::ColorCapability::TrueColor => ColorMode::Oklab,
            crate::output::ColorCapability::Color256 => ColorMode::Rgb256,
            _ => ColorMode::Legacy,
        }
    })
}

/// One tick's data from the engine (the tick closure's answer).
pub struct SessionTick {
    pub rows: Vec<TableRow>,
    pub tree: TreeNode,
    /// The tap's counters for this tick (the header's rates and
    /// the footer's loss certificate).
    pub stats: TickStats,
}

/// How long a lone ESC waits for a sequence tail before it is
/// taken as the key of its own it is.
const ESCAPE_WAIT: Duration = Duration::from_millis(30);

/// The interactive run loop. TTY-only (the caller checked). The
/// terminal is entered here and left on EVERY exit path: the
/// session's drop restores (errors and panics included); the
/// answer is the process exit code (0 on q, 128 + signal on the
/// exit signals).
pub fn run_interactive(
    options: &TuiOptions,
    tick: impl FnMut() -> Result<SessionTick>,
) -> Result<i32> {
    let mut session = terminal::lifecycle::Session::enter()?;
    let outcome = drive(&mut session, options, tick);
    session.leave();
    outcome
}

/// The loop proper (the session already owns the terminal).
fn drive(
    session: &mut terminal::lifecycle::Session,
    options: &TuiOptions,
    mut tick: impl FnMut() -> Result<SessionTick>,
) -> Result<i32> {
    let (rows, cols) = terminal::size();
    let mut state = TuiState::new(rows, cols);
    state.palette_index = palette_start(&options.palette);
    state.framework_index = crate::theme::FRAMEWORKS
        .iter()
        .position(|f| f.name == options.framework)
        .unwrap_or(0);
    let mut grid = DiffGrid::new(rows, cols);
    let mut keys = KeyReader::new();
    // The host sampler (the header's gauges): the CPU gauge needs
    // the previous sample, so it lives with the loop; the first
    // rendered frame samples (its CPU gauge answers the honest
    // dash - no interval yet).
    let mut sampler = Sampler::new();
    let mut host = HostStats::default();
    // The spire's telemetry ring (cyberblade's right panel): an
    // in-memory push per tick, dead with the session (the
    // no-history law: nothing touches the disk).
    let mut spire_history = super::spire::SpireHistory::new();
    // The first tick before the first frame: real data on frame 0.
    let mut data = tick()?;
    let mut next_tick = Instant::now() + options.tick;
    // Frame 0 is a full emit: the screen was cleared, none of our
    // cells are on it yet.
    let mut full = true;
    let mut dirty = true;
    loop {
        // The signals first (a signal may have landed anywhere).
        let code = terminal::signal::exit_code();
        if code != 0 {
            return Ok(code);
        }
        let resumed = terminal::signal::take_resumed();
        if resumed {
            // Continued without our stop protocol (a `bg`): the
            // shell may have reset the termios - raw again, clear.
            session.resume()?;
        }
        let stopped = terminal::signal::take_suspend();
        if stopped {
            // Ctrl-Z: hand the terminal back, stop, take it again.
            session.suspend()?;
        }
        let (rows_now, cols_now) = terminal::size();
        let resized =
            terminal::signal::take_resized() || rows_now != state.rows || cols_now != state.cols;
        if stopped || resumed || resized {
            if !resumed {
                // A resize clears too: the full-redraw slate.
                session.clear()?;
            }
            grid.resize(rows_now, cols_now);
            state.rows = rows_now;
            state.cols = cols_now;
            // The screen is blank again: repaint every cell.
            full = true;
        }
        let data_len = data.rows.len().max(tree_children_count(&data.tree));
        state.clamp_scroll(data_len, body_rows(state.rows));
        // The tick when due (fixed cadence).
        let now = Instant::now();
        if now >= next_tick {
            data = tick()?;
            // The host gauges ride the tick (the CPU delta is the
            // tick's interval - the same window the tap's rates use).
            host = sampler.sample();
            spire_history.push(super::spire::Entry::from_tick(
                &host,
                &data.stats,
                options.tick.as_secs_f64(),
            ));
            next_tick = now + options.tick;
            dirty = true;
        }
        if dirty {
            if full {
                grid.mark_all_dirty();
                full = false;
            }
            let palette = crate::theme::PALETTES[state.palette_index].name;
            // The body per framework, recomputed every frame (the
            // f key may have moved it): spaceship is the dashboard
            // (the table), the rest run the vision tree.
            let framework = state.framework();
            let view = if framework == "spaceship" {
                View::Table
            } else {
                View::Tree
            };
            let frame = TickRender {
                state: &state,
                view,
                rows: &data.rows,
                tree: &data.tree,
                depth: options.depth,
                framework,
                palette,
                color: options.color,
                host: &host,
                ticks: &data.stats,
                interval_secs: options.tick.as_secs_f64(),
                precision: options.precision,
                help_open: state.help_open,
                spire: if options.framework == "cyberblade" {
                    Some(&spire_history)
                } else {
                    None
                },
            };
            let out = render_tick(&mut grid, &frame);
            if !out.is_empty() {
                terminal::screen::write_raw(out.as_bytes())?;
            }
            dirty = false;
        }
        // The key wait: until the next tick, or a key, or a signal.
        let timeout = next_tick.saturating_duration_since(Instant::now());
        if let Ready::Key = terminal::wait_keys(timeout) {
            for key in take_keys(&mut keys)? {
                if apply_key(key, &mut state, data_len) {
                    return Ok(0);
                }
            }
            dirty = true;
        }
    }
}

/// The keys of one readiness (bytes in, keys out). A lone ESC -
/// or a sequence split across reads - waits briefly for its tail.
fn take_keys(keys: &mut KeyReader) -> Result<Vec<Key>> {
    let mut all = terminal::read_keys(keys)?;
    if keys.incomplete()
        && let Ready::Key = terminal::wait_keys(ESCAPE_WAIT)
    {
        all.extend(terminal::read_keys(keys)?);
    } else if keys.incomplete() {
        keys.expire_lone_escape();
    }
    Ok(all)
}

/// The palette index the session opens on (--theme-colors).
fn palette_start(name: &str) -> usize {
    crate::theme::PALETTES
        .iter()
        .position(|p| p.name == name)
        .unwrap_or(0)
}

/// The tree's direct-children count (the scroll bound for the
/// tree view).
fn tree_children_count(tree: &TreeNode) -> usize {
    tree.children.len()
}

/// One tick's render inputs (the packed shape - the law against
/// eight-argument functions).
pub struct TickRender<'a> {
    pub state: &'a TuiState,
    pub view: View,
    pub rows: &'a [TableRow],
    pub tree: &'a TreeNode,
    pub depth: u8,
    pub framework: &'a str,
    pub palette: &'a str,
    /// The color pipeline the ladder chose (None = mono).
    pub color: Option<ColorMode>,
    /// The host's gauges (the header's metrics).
    pub host: &'a HostStats,
    /// The tap's counters (the footer's certificate, the rates).
    pub ticks: &'a TickStats,
    /// The tick's length in seconds (the rates' denominator).
    pub interval_secs: f64,
    /// The exact-counter header (--precision), else percentages.
    pub precision: bool,
    /// The help overlay is up (painted over the frame).
    pub help_open: bool,
    /// The spire's telemetry ring (cyberblade only; None keeps
    /// the other frameworks honest about not owning history).
    pub spire: Option<&'a super::spire::SpireHistory>,
}

/// The loop's one frame render: the chrome + the view's body, into
/// the grid; returns the flush's bytes for stdout. Pure (no I/O) -
/// the tests pin the layout math.
pub fn render_tick(grid: &mut DiffGrid, t: &TickRender) -> String {
    // The frame painter's law: the back buffer starts blank, so
    // every cell this frame does not paint is a space - a shrunk
    // row, a shorter table or a dropped column erases its own
    // tail instead of ghosting (the diff emits only the changed
    // cells, so the cost rides the actual delta).
    grid.clear_all();
    // The ramp rides the grid as styles: mono registers nothing.
    let styles = crate::tui::chrome::apply(grid, t.palette, t.color);
    let title = format!("zyclanium - {}", t.palette);
    let header = crate::tui::chrome::header_lines(
        t.framework,
        &title,
        t.host,
        t.ticks,
        t.interval_secs,
        t.state.cols,
        &styles,
        t.precision,
    );
    let footer = crate::tui::chrome::footer_line(t.palette, t.host, t.ticks, t.state.cols, &styles);
    let (body_top, _body_budget) =
        crate::theme::framework::paint_frame(grid, t.framework, &header, Some(&footer), &styles);
    let margins =
        crate::theme::framework::body_margins(t.framework, grid.row_count(), grid.col_count());
    match t.view {
        View::Table => {
            paint_table(grid, &body_view(t.state, body_top, margins), t.rows);
        }
        View::Tree => {
            // The hadal dressing: the oQs tree wears the depth
            // ladder (registered from the ramp when color rides);
            // the other frameworks run plain, the accent parked
            // at 0 (the styles' own slot).
            let depth_styles: Vec<u8> = if t.framework == "oQs" {
                match t.color {
                    Some(mode) => {
                        let ramp = crate::theme::colors::depth_ramp(t.palette, mode);
                        match ramp {
                            Some(ramp) => ramp.iter().map(|sgr| grid.register_style(sgr)).collect(),
                            None => Vec::new(),
                        }
                    }
                    None => Vec::new(),
                }
            } else {
                Vec::new()
            };
            paint_tree(
                grid,
                &body_view(t.state, body_top, margins),
                t.tree,
                t.depth,
                TREE_COLS,
                &depth_styles,
                styles.accent,
            );
        }
    }
    if t.framework == "cyberblade"
        && let Some(spire) = t.spire
    {
        let panel_left = grid.col_count().saturating_sub(margins.1);
        super::spire::paint(
            grid,
            panel_left,
            grid.row_count().saturating_sub(body_top),
            grid.col_count(),
            spire,
            &styles,
        );
    }
    if t.help_open {
        super::overlay::paint(grid, grid.row_count(), grid.col_count(), &styles);
    }
    grid.flush()
}

/// The state the body paints with: the chrome's height rides
/// row_base (the views paint their row N on grid row
/// row_base + N), the box walls ride col_base (sci-fi), and the
/// row/column budgets shrink by the chrome so top-N still means
/// "the visible viewport".
fn body_view(state: &TuiState, body_top: usize, margins: (usize, usize)) -> TuiState {
    TuiState {
        row_base: state.row_base + body_top,
        col_base: state.col_base + margins.0,
        scroll: state.scroll,
        palette_index: state.palette_index,
        framework_index: state.framework_index,
        help_open: state.help_open,
        rows: state.rows.saturating_sub(body_top),
        cols: state.cols.saturating_sub(margins.0 + margins.1),
    }
}

#[cfg(test)]
mod tests {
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
}
