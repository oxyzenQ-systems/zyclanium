// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The TUI session's terminal lifecycle, the whole contract in one
//! place. ENTER, in this order:
//!
//!   1. the tty's writer seat ([`owner::acquire`]): a second
//!      session is refused before it touches the terminal;
//!   2. the exit signals are delayed ([`signal::ExitMask`]): no
//!      signal can land in the window between the alternate screen
//!      and the first handler;
//!   3. the alternate screen, the cursor hidden ([`screen::enter`]);
//!   4. raw mode ([`raw::enter`]);
//!   5. the clear ([`screen::clear`]): frame 0 paints over a clean
//!      slate, never over the shell prompt that was there;
//!   6. the handlers ([`signal::install`]);
//!   7. the panic hook: an unwinding panic restores the terminal
//!      before the default hook prints.
//!
//! The mask drops once the session is armed; a delayed signal then
//! meets a live handler. LEAVE reverses it: the handlers off, raw
//! mode off, then the restore bytes (SGR reset, cursor visible,
//! alternate screen left). Every exit path runs that same code: an
//! ordinary return, an error, a drop, SIGINT/SIGTERM/SIGHUP/
//! SIGQUIT (the loop, exit 128 + signal), a panic (the hook), and a
//! SECOND exit signal while the loop is not waking ([`escape`], on
//! the signal's own stack).
//!
//! RESIZE and RESUME clear and repaint whole (the loop's frame-0
//! law). Ctrl-Z hands the terminal back, stops, and takes it again
//! on the continue.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::Result;
use crate::terminal::{owner, raw, screen, signal};

static HOOK: AtomicBool = AtomicBool::new(false);

/// An armed terminal session. Keep it alive for as long as the TUI
/// runs; the drop leaves the terminal.
pub struct Session {
    owner: Option<owner::TtyOwner>,
    armed: bool,
}

impl Session {
    /// Enter (the module doc's order). On a failure every step
    /// that already landed is undone before the error returns.
    pub fn enter() -> Result<Self> {
        let owner = owner::acquire()?;
        let mask = signal::ExitMask::block()?;
        let mut session = Session {
            owner,
            armed: false,
        };
        if let Err(error) = session.arm() {
            session.leave();
            return Err(error);
        }
        drop(mask);
        Ok(session)
    }

    fn arm(&mut self) -> Result<()> {
        screen::enter()?;
        raw::enter()?;
        screen::clear()?;
        signal::install()?;
        install_panic_hook();
        self.armed = true;
        Ok(())
    }

    /// Erase the screen and park the cursor home: the slate a full
    /// redraw paints over (resize, resume).
    pub fn clear(&self) -> Result<()> {
        screen::clear()
    }

    /// The Ctrl-Z protocol: hand the terminal back, stop, and take
    /// it again once the process was continued. The repaint after
    /// it is the loop's (a full frame).
    pub fn suspend(&mut self) -> Result<()> {
        if !self.armed || !signal::suspend_is_ours() {
            return Ok(());
        }
        raw::leave();
        screen::leave();
        signal::stop_with_default();
        signal::clear_resume();
        self.reenter()
    }

    /// A SIGCONT that arrived without our stop protocol (a `bg`
    /// continued us): the shell may have reset the termios, so raw
    /// mode is taken again from the cooked attributes.
    pub fn resume(&mut self) -> Result<()> {
        if !self.armed {
            return Ok(());
        }
        raw::leave();
        self.reenter()
    }

    fn reenter(&mut self) -> Result<()> {
        raw::enter()?;
        if let Err(error) = screen::enter() {
            raw::leave();
            return Err(error);
        }
        screen::clear()
    }

    /// Leave (idempotent): the handlers off, raw mode off, the
    /// restore bytes out.
    pub fn leave(&mut self) {
        signal::uninstall();
        raw::leave();
        screen::leave();
        self.armed = false;
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.leave();
    }
}

/// The second exit signal's exit, on the signal's own stack: the
/// restore bytes and the cooked attributes, then `_exit` - no
/// destructors, no locks, nothing that can block or allocate.
pub fn escape(code: i32) -> ! {
    screen::restore_now();
    raw::restore_now();
    // SAFETY: _exit never returns and touches no memory.
    unsafe { libc::_exit(code) }
}

/// The panic hook, installed once per process: the terminal is
/// restored before the previous hook (the default one prints the
/// panic) runs, so the panic message lands on the shell's screen.
fn install_panic_hook() {
    if HOOK.swap(true, Ordering::SeqCst) {
        return;
    }
    // The hook globals are touched here only: the session's entry,
    // on the one thread, before the loop can panic.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        screen::restore_now();
        raw::restore_now();
        previous(info);
    }));
}
