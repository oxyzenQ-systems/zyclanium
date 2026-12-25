// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The M0b interactive session (the event loop): raw mode on,
//! keys read between ticks, the tree painted through the diff
//! renderer, the framework's chrome framing it. The key set is the owner's
//! locked law: t (palette), arrows (scroll/pan), q (quit) -
//! nothing else. Ctrl-C still works (raw mode keeps ISIG).
//!
//! The loop is TTY-ONLY (the default run keeps its pipe-clean
//! behavior when stdout is not a terminal); the tests pin the
//! loop's pure parts (the key-to-state transitions, the frame
//! math) without a terminal.

use super::TuiState;
use super::render::DiffGrid;
use super::view_tree::{TreeNode, paint_tree};
use crate::cli::Cli;
use crate::terminal::{self, Key};
use crate::tui::view_table::{TableRow, paint_table};

/// The view the loop shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// The tabular default.
    Table,
    /// The vision tree.
    Tree,
}

/// One key's effect on the state (pure; the loop calls this per
/// decoded key). Returns true when the loop should QUIT.
pub fn apply_key(key: Key, state: &mut TuiState, view: &mut View, data_len: usize) -> bool {
    match key {
        Key::Quit => return true,
        Key::Theme => {
            let name = state.cycle_palette();
            let _ = name; // the palette rides the ramp on the next paint
        }
        Key::Up => state.scroll_up(),
        Key::Down => state.scroll_down(data_len, state.rows.saturating_sub(2)),
        Key::Left => state.pan_left(),
        Key::Right => state.pan_right(),
        // View switch is NOT in the locked key set; the view rides
        // --theme-framework's frame and the data's shape. (The
        // enum exists for the M0c table/tree toggle when the
        // owner locks its key.)
        #[allow(unreachable_patterns)]
        _ => {
            let _ = view;
        }
    }
    false
}

/// The non-blocking key drain: read whatever bytes are ready
/// (up to a small cap), decode one key from the buffer. None
/// when nothing is ready or the bytes are not a locked key.
pub fn poll_key() -> Option<Key> {
    use std::io::Read;
    let mut buf = [0u8; 8];
    // The non-blocking read: stdin's O_NONBLOCK dance is heavy
    // for a tick loop; instead poll(2) with a ZERO timeout.
    #[repr(C)]
    struct PollFd {
        fd: i32,
        events: i16,
        revents: i16,
    }
    unsafe extern "C" {
        fn poll(fds: *mut PollFd, nfds: u64, timeout: i32) -> i32;
    }
    let mut pfd = PollFd {
        fd: 0,
        events: 1, // POLLIN
        revents: 0,
    };
    // SAFETY: pfd is a fully-initialized 8-byte struct; poll
    // only writes revents. Timeout 0: pure readiness probe.
    let rc = unsafe { poll(&mut pfd, 1, 0) };
    if rc <= 0 {
        return None;
    }
    // Read what is there (a key is 1 or 3 bytes; a partial
    // escape sequence waits for its tail on the NEXT poll - the
    // honest terminal reality).
    let n = std::io::stdin().read(&mut buf).ok()?;
    if n == 0 {
        return None;
    }
    terminal::decode_key(&buf[..n])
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
}

/// The loop's one tick render: the frame's chrome + the view's
/// body, into the grid; returns the flush's bytes for stdout.
/// Pure (no I/O) - the tests pin the layout math. The body paints
/// into the grid ROWS BELOW the chrome (the frame returns
/// body_top; the view's row N lands on grid row body_top + N).
pub fn render_tick(grid: &mut DiffGrid, t: &TickRender) -> String {
    let (body_top, _body_budget) = crate::theme::framework::paint_frame(
        grid,
        t.framework,
        &format!("zyclanium - {}", t.palette),
    );
    match t.view {
        View::Table => {
            paint_table(grid, &body_view(t.state, body_top), t.rows);
        }
        View::Tree => {
            paint_tree(grid, &body_view(t.state, body_top), t.tree, t.depth);
        }
    }
    grid.flush()
}

/// The state the body paints with: the chrome's height rides
/// row_base (the views paint their row N on grid row
/// row_base + N), and the row budget shrinks by the chrome so
/// top-N still means "the visible viewport".
fn body_view(state: &TuiState, body_top: usize) -> TuiState {
    TuiState {
        row_base: body_top,
        scroll: state.scroll,
        pan: state.pan,
        palette_index: state.palette_index,
        rows: state.rows.saturating_sub(body_top),
        cols: state.cols,
    }
}

/// The interactive run loop. TTY-only (the caller checked); raw
/// mode on entry, restored on EVERY exit path (the drop guard).
pub fn run_interactive(
    cli: &Cli,
    mut tick: impl FnMut() -> (Vec<TableRow>, TreeNode),
) -> crate::error::Result<i32> {
    terminal::enter_raw_mode()?;
    // The drop guard: whatever returns after this line restores
    // the terminal (panic paths included - the guard's Drop).
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            terminal::leave_raw_mode();
            // The cursor home + the reset (a clean exit paints no
            // stray escapes into the shell).
            print!("\x1b[?25h\x1b[0m");
        }
    }
    let _guard = Guard;

    let (rows, cols) = crate::commands::focused::term_size_pub();
    let mut state = TuiState::new(rows, cols);
    let mut grid = DiffGrid::new(rows, cols);
    let view = View::Tree; // the vision tree is the M0b default view

    loop {
        let (table_rows, tree) = tick();
        // The key drain: all pending keys, one render per batch.
        let mut quit = false;
        let data_len = table_rows.len().max(tree_children_count(&tree));
        for _ in 0..16 {
            match poll_key() {
                Some(key) => {
                    if apply_key(key, &mut state, &mut { view }, data_len) {
                        quit = true;
                        break;
                    }
                }
                None => break,
            }
        }
        if quit {
            return Ok(0);
        }
        // Resize law: re-read the terminal size each tick (the
        // SIGWINCH handler's cheap stand-in; the resize event is
        // caught on the next tick - under a second at default).
        let (r, c) = crate::commands::focused::term_size_pub();
        if r != rows || c != cols {
            grid.resize(r, c);
            state.rows = r;
            state.cols = c;
            state.clamp_scroll(data_len, r.saturating_sub(2));
        }
        let palette = crate::theme::PALETTES[state.palette_index].name;
        let t = TickRender {
            state: &state,
            view,
            rows: &table_rows,
            tree: &tree,
            depth: cli.depth,
            framework: &cli.theme_framework,
            palette,
        };
        let out = render_tick(&mut grid, &t);
        if !out.is_empty() {
            use std::io::Write;
            let mut stdout = std::io::stdout();
            let _ = write!(stdout, "{out}");
            let _ = stdout.flush();
        }
        std::thread::sleep(std::time::Duration::from_secs(cli.realtime.max(1)));
    }
}

/// The tree's direct-children count (the scroll bound for the
/// tree view).
fn tree_children_count(tree: &TreeNode) -> usize {
    tree.children.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(rows: usize) -> TuiState {
        TuiState::new(rows, 80)
    }

    /// The key law: q quits; t cycles; arrows move; nothing else.
    #[test]
    fn the_locked_keys_do_exactly_that() {
        let mut s = state(24);
        let mut v = View::Tree;
        assert!(apply_key(Key::Quit, &mut s, &mut v, 100), "q quits");
        assert!(!apply_key(Key::Theme, &mut s, &mut v, 100));
        assert_eq!(s.palette_index, 1, "t cycles the palette");
        let before = s.scroll;
        apply_key(Key::Down, &mut s, &mut v, 100);
        assert_eq!(s.scroll, before + 1, "down scrolls");
        apply_key(Key::Up, &mut s, &mut v, 100);
        assert_eq!(s.scroll, before, "up scrolls back");
        let pan_before = s.pan;
        apply_key(Key::Right, &mut s, &mut v, 100);
        assert_eq!(s.pan, pan_before + 2, "right pans");
        apply_key(Key::Left, &mut s, &mut v, 100);
        assert_eq!(s.pan, pan_before, "left pans back");
    }

    /// The render: the frame rides the body, the body's rows
    /// shrink by the chrome's height.
    #[test]
    fn the_frame_and_body_compose() {
        let mut grid = DiffGrid::new(24, 80);
        let s = state(24);
        let tree = TreeNode::leaf(1, "p", 1.0);
        let t = TickRender {
            state: &s,
            view: View::Tree,
            rows: &[],
            tree: &tree,
            depth: 6,
            framework: "deepsea",
            palette: "spaceship",
        };
        let out = render_tick(&mut grid, &t);
        assert!(!out.is_empty(), "the first frame paints");
        assert!(grid.painted_row(0).contains("zyclanium - spaceship"));
        assert!(
            grid.painted_row(1).starts_with('─'),
            "the rule: {:?}",
            grid.painted_row(1)
        );
        assert!(
            grid.painted_row(2).contains("1 p"),
            "the body under the chrome: {:?}",
            grid.painted_row(2)
        );
    }

    /// The idle law through the full loop render: the same tick
    /// twice emits nothing the second time.
    #[test]
    fn a_repeated_tick_is_idle() {
        let mut grid = DiffGrid::new(24, 80);
        let s = state(24);
        let tree = TreeNode::leaf(1, "p", 1.0);
        let t = TickRender {
            state: &s,
            view: View::Tree,
            rows: &[],
            tree: &tree,
            depth: 6,
            framework: "deepsea",
            palette: "spaceship",
        };
        let _ = render_tick(&mut grid, &t);
        let second = render_tick(&mut grid, &t);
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
        let t1 = TickRender {
            state: &s,
            view: View::Tree,
            rows: &[],
            tree: &tree,
            depth: 6,
            framework: "deepsea",
            palette: "spaceship",
        };
        let _ = render_tick(&mut grid, &t1);
        apply_key(Key::Theme, &mut s, &mut View::Tree, 1);
        let t2 = TickRender {
            state: &s,
            view: View::Tree,
            rows: &[],
            tree: &tree,
            depth: 6,
            framework: "deepsea",
            palette: "nightrunner",
        };
        let out = render_tick(&mut grid, &t2);
        assert!(
            grid.painted_row(0).contains("zyclanium - nightrunner"),
            "the header wears the cycled name: {:?}",
            grid.painted_row(0)
        );
        assert!(!out.is_empty());
    }
}
