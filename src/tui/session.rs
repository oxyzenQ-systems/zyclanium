// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The interactive session: the event loop. The terminal
//! lifecycle belongs to the terminal layer (crate::terminal::
//! lifecycle enters before the loop and leaves on every exit
//! path); the loop owns the cadence:
//!   - the first tick and the host sampler's first read run
//!     BEFORE the first frame: the session opens on real data
//!     (the no-interval gauges ride frame 0; only the deltas -
//!     cpu, the cores - dash until the first tick);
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
//! (framework), s (sort metric), up/down (scroll), h (help
//! overlay, toggles), c (closes the help - only when it is open),
//! q (quit) - nothing else. Ctrl-C still works (raw mode keeps
//! ISIG); a tty with ISIG off hands it over as the 0x03 byte,
//! which decodes as quit too.
//!
//! The sort law (night-cybermaster-5): the engine answers each
//! tick in its own order (runtime-descending rows, the tree as it
//! walked the estate); the loop re-sorts the answer by the
//! session's metric the moment it lands and the moment the `s`
//! key moves the metric - in place, once per tick, never a clone
//! per frame. The tree sorts every sibling list, the table its
//! rows, the leader marker follows the same metric, and every
//! framework rides the one law.

use std::time::{Duration, Instant};

use super::SortKey;
use super::TuiState;
use super::render::DiffGrid;
use super::stats::{HostStats, Sampler, TickStats};
use super::view_table::sibling_sort_by;
use super::view_tree::{TreeCol, TreeNode, paint_tree, tree_row_total};
use crate::cli::Cli;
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
/// decoded key). `data_len` is the current view's data length (the
/// table's row count, or the tree's visible row total), and
/// `viewport_rows` the body's data-row budget the last render
/// measured. Returns true when the loop should QUIT.
pub fn apply_key(key: Key, state: &mut TuiState, data_len: usize, viewport_rows: usize) -> bool {
    match key {
        Key::Quit => return true,
        Key::Theme => {
            let _ = state.cycle_palette(); // the palette rides the next paint
        }
        Key::Framework => {
            let _ = state.cycle_framework(); // the framework rides the next paint
        }
        Key::Sort => {
            // s cycles the metric; the loop re-sorts the current
            // answer the moment the key lands (the new order paints
            // before the next tick, never a tick late).
            state.sort = state.sort.next();
        }
        Key::Up => state.scroll_up(),
        Key::Down => state.scroll_down(data_len, viewport_rows),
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

/// The body's row budget BEFORE the first render measures it (the
/// viewport minus the cosmic's header and rule): the scroll window
/// means "the visible viewport". The render's measured budget
/// replaces this fallback after every frame.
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
    /// Whether the ladder chose the one paint (false = mono:
    /// NO_COLOR, --no-color, or a dumb pipe - the ramp registers
    /// nothing).
    pub color: bool,
    /// --precision: the exact-counter header (SI byte pairs; the
    /// tick's exact rates, their window named) instead of the
    /// default percentages.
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
/// explicit off; NO_COLOR wins over any capability; else the
/// stream's own verdict decides. One paint when on: the oklab
/// pipeline's 24-bit SGR (there is no shallower rung).
fn color_of(cli: &Cli) -> bool {
    if cli.no_color {
        return false;
    }
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    crate::output::stdout_capability() == crate::output::ColorCapability::TrueColor
}

/// One tick's data from the engine (the tick closure's answer).
pub struct SessionTick {
    pub rows: Vec<TableRow>,
    pub tree: TreeNode,
    /// The oQs-ZADC's counters for this tick (the header's rates and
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
    // the previous sample, so it lives with the loop. The first
    // read rides frame 0 (night-caffeine-1): the no-interval
    // gauges - the byte pairs, load, runqueue, uptime - are real
    // from the first frame; only the deltas (CPU, the cores) dash
    // until the first tick's interval.
    let mut sampler = Sampler::new();
    let mut host = sampler.sample();
    // The spire's telemetry ring (cyberblade's right panel): an
    // in-memory push per tick, dead with the session (the
    // no-history law: nothing touches the disk).
    let mut spire_history = super::spire::SpireHistory::new();
    // The first tick before the first frame: real data on frame 0.
    let mut data = tick()?;
    sort_answer(&mut data, state.sort);
    // The metric the current answer is sorted by (the `s` key moves
    // the state; the answer re-sorts the moment the two differ).
    let mut sorted_by = state.sort;
    let mut next_tick = Instant::now() + options.tick;
    // Frame 0 is a full emit: the screen was cleared, none of our
    // cells are on it yet.
    let mut full = true;
    let mut dirty = true;
    // The body's data-row budget, measured by every render (the
    // cosmic's real height): the scroll window's viewport.
    let mut body_budget = body_rows(state.rows);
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
        // The scroll bound is the CURRENT view's data length: the
        // table's row count, or the tree's visible row total (the
        // root's own row included - a data length one short made the
        // tail rows unreachable). The clamp itself rides the render's
        // measured budget below (night-cosmic-engine).
        let framework_now = state.framework();
        let data_len = if framework_now == "spaceship" {
            data.rows.len()
        } else {
            tree_row_total(&data.tree, options.depth)
        };
        // The tick when due (fixed cadence).
        let now = Instant::now();
        if now >= next_tick {
            data = tick()?;
            sort_answer(&mut data, state.sort);
            sorted_by = state.sort;
            // The host gauges ride the tick (the CPU delta is the
            // tick's interval - the same window the oQs-ZADC's rates use).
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
                // The spire rides the framework on screen NOW: the
                // f key may have cycled onto cyberblade from another
                // deck, and the panel must fill its side of the
                // screen the moment it does (night-cybermaster-5 - the
                // initial option left the panel blank).
                spire: if framework == "cyberblade" {
                    Some(&spire_history)
                } else {
                    None
                },
            };
            let (out, budget) = render_tick(&mut grid, &frame);
            if !out.is_empty() {
                terminal::screen::write_raw(out.as_bytes())?;
            }
            body_budget = budget;
            // The window floors at the data's tail: the rows the
            // cosmic's real height leaves room for stay reachable.
            state.clamp_scroll(data_len, body_budget);
            dirty = false;
        }
        // The key wait: until the next tick, or a key, or a signal.
        let timeout = next_tick.saturating_duration_since(Instant::now());
        if let Ready::Key = terminal::wait_keys(timeout) {
            for key in take_keys(&mut keys)? {
                if apply_key(key, &mut state, data_len, body_budget) {
                    return Ok(0);
                }
            }
            if state.sort != sorted_by {
                // The s key landed: the current answer takes the new
                // order now, so the next paint shows it (the scroll
                // window returns to the top - the rows it named
                // moved).
                sort_answer(&mut data, state.sort);
                sorted_by = state.sort;
                state.scroll = 0;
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

/// The sort law applied to a fresh answer (or to the current one
/// when the `s` key moved the metric): every sibling list of the
/// tree and the table's rows take the session's metric, in place -
/// the ZX18 law's comparator per metric, the tie always PID
/// ascending so the order is total and stable between refreshes.
fn sort_answer(data: &mut SessionTick, key: SortKey) {
    data.tree.sort_siblings_by(key);
    sibling_sort_by(&mut data.rows, key);
}

/// The palette index the session opens on (--theme-colors).
fn palette_start(name: &str) -> usize {
    crate::theme::PALETTES
        .iter()
        .position(|p| p.name == name)
        .unwrap_or(0)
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
    /// Whether the ladder chose the one paint (false = mono).
    pub color: bool,
    /// The host's gauges (the header's metrics).
    pub host: &'a HostStats,
    /// The oQs-ZADC's counters (the footer's certificate, the rates).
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

/// The loop's one frame render: the cosmic + the view's body, into
/// the grid; returns the flush's bytes for stdout AND the body's
/// data-row budget (the view's own header line included) - the
/// scroll viewport the loop clamps with, the views' single source.
/// Pure (no I/O) - the tests pin the layout math.
pub fn render_tick(grid: &mut DiffGrid, t: &TickRender) -> (String, usize) {
    // The frame painter's law: the back buffer starts blank, so
    // every cell this frame does not paint is a space - a shrunk
    // row, a shorter table or a dropped column erases its own
    // tail instead of ghosting (the diff emits only the changed
    // cells, so the cost rides the actual delta).
    grid.clear_all();
    // The ramp rides the grid as styles: mono registers nothing.
    let styles = crate::tui::cosmic::apply(grid, t.palette, t.color);
    let title = format!("zyclanium - {}", t.palette);
    let header = crate::tui::cosmic::header_lines(
        t.framework,
        &title,
        t.host,
        t.ticks,
        t.interval_secs,
        t.state.cols,
        t.state.rows,
        &styles,
        t.precision,
    );
    let footer = crate::tui::cosmic::footer_line(
        t.palette,
        t.host,
        t.ticks,
        t.state.cols,
        &styles,
        t.state.sort,
    );
    let (body_top, _paint_budget) =
        crate::theme::framework::paint_frame(grid, t.framework, &header, Some(&footer), &styles);
    let margins =
        crate::theme::framework::body_margins(t.framework, grid.row_count(), grid.col_count());
    let body_state = body_view(t.state, body_top, margins);
    // The body's data-row budget: what the VIEW will paint - the
    // tree fills the body minus the frame's reserved footer row;
    // the table also spends its own header line. The same numbers
    // the views subtract, so the state's scroll window and the
    // painted window agree and the tail rows stay reachable
    // (night-cosmic-engine).
    let body_budget = match t.view {
        View::Table => body_state.rows.saturating_sub(2),
        View::Tree => body_state.rows.saturating_sub(1),
    };
    match t.view {
        View::Table => {
            paint_table(grid, &body_state, t.rows, styles.accent);
        }
        View::Tree => {
            // The hadal dressing: the oQs tree wears the depth
            // ladder (registered from the ramp when color rides);
            // oQs-cosmic keeps the same tree below its deck head
            // (only the head differs, the owner's law); the
            // other frameworks run plain, the accent parked
            // at 0 (the styles' own slot).
            let depth_styles: Vec<u8> = if matches!(t.framework, "oQs" | "oQs-cosmic") {
                match t.color {
                    true => match crate::theme::colors::depth_ramp(t.palette) {
                        Some(ramp) => ramp.iter().map(|sgr| grid.register_style(sgr)).collect(),
                        None => Vec::new(),
                    },
                    false => Vec::new(),
                }
            } else {
                Vec::new()
            };
            paint_tree(
                grid,
                &body_state,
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
    if super::overlay::too_small(grid.row_count(), grid.col_count()) {
        super::overlay::paint_too_small(grid, grid.row_count(), grid.col_count(), &styles);
    }
    if t.help_open {
        super::overlay::paint(grid, grid.row_count(), grid.col_count(), &styles);
    }
    (grid.flush(), body_budget)
}

/// The state the body paints with: the cosmic's height rides
/// row_base (the views paint their row N on grid row
/// row_base + N), the box walls ride col_base (sci-fi), and the
/// row/column budgets shrink by the cosmic so top-N still means
/// "the visible viewport".
fn body_view(state: &TuiState, body_top: usize, margins: (usize, usize)) -> TuiState {
    TuiState {
        row_base: state.row_base + body_top,
        col_base: state.col_base + margins.0,
        scroll: state.scroll,
        palette_index: state.palette_index,
        framework_index: state.framework_index,
        sort: state.sort,
        help_open: state.help_open,
        rows: state.rows.saturating_sub(body_top),
        cols: state.cols.saturating_sub(margins.0 + margins.1),
    }
}

#[cfg(test)]
mod degenerate_tests;
#[cfg(test)]
mod sort_tests;
#[cfg(test)]
mod tests;
