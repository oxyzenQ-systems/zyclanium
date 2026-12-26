// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The screen bytes: the alternate screen, the cursor, the clear
//! before frame 0, and the restore that hands the shell its screen
//! back. Every write rides raw `write(2)` on fd 1 - never the
//! std stdout lock - so the restore paths stay open to a signal
//! context and never queue behind a frame.
//!
//! The alternate screen rides only when TERM reports a terminal
//! that has one (the reset lane's rule: `dumb` or an unset TERM
//! gets no 1049 bytes - there they are noise, not a restore).

use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::{Error, Result};
use crate::terminal::reset::has_alt_screen;

pub const ALT_ENTER: &str = "\x1b[?1049h";
pub const ALT_LEAVE: &str = "\x1b[?1049l";
pub const CURSOR_HIDE: &str = "\x1b[?25l";
pub const CURSOR_SHOW: &str = "\x1b[?25h";
/// SGR reset, erase the whole screen, cursor home: the clean slate
/// frame 0 paints over (frame 0 is a full emit on top of it).
pub const CLEAR_HOME: &str = "\x1b[0m\x1b[2J\x1b[H";

/// Enter: alternate screen, then cursor hidden.
const ENTER_ALT: &str = "\x1b[?1049h\x1b[?25l";
const ENTER_NO_ALT: &str = "\x1b[?25l";
/// Restore: SGR reset, cursor visible, alternate screen left (the
/// shell gets its screen and its cursor position back).
const RESTORE_ALT: &str = "\x1b[0m\x1b[?25h\x1b[?1049l";
const RESTORE_NO_ALT: &str = "\x1b[0m\x1b[?25h";

static ACTIVE: AtomicBool = AtomicBool::new(false);
static WITH_ALT: AtomicBool = AtomicBool::new(false);

fn term_has_alt() -> bool {
    has_alt_screen(&std::env::var("TERM").unwrap_or_default())
}

/// Enter the screen (alternate screen + cursor hidden). The raw
/// mode and the clear are the lifecycle's next steps, in that
/// order: screen, raw mode, clear, frame 0.
pub fn enter() -> Result<()> {
    let alt = term_has_alt();
    WITH_ALT.store(alt, Ordering::SeqCst);
    let rc = write_raw(if alt { ENTER_ALT } else { ENTER_NO_ALT }.as_bytes());
    ACTIVE.store(true, Ordering::SeqCst);
    rc?;
    Ok(())
}

/// Erase the screen and park the cursor home (frame 0, every
/// resize, every resume: the full-redraw slate).
pub fn clear() -> Result<()> {
    write_raw(CLEAR_HOME.as_bytes())
}

/// Leave the screen when the screen is ours (idempotent).
pub fn leave() {
    if ACTIVE.swap(false, Ordering::SeqCst) {
        let _ = write_raw(restore_bytes());
    }
}

/// The signal-context twin of [`leave`].
pub fn restore_now() {
    leave();
}

fn restore_bytes() -> &'static [u8] {
    if WITH_ALT.load(Ordering::SeqCst) {
        RESTORE_ALT.as_bytes()
    } else {
        RESTORE_NO_ALT.as_bytes()
    }
}

/// One raw write on fd 1, retried across EINTR, every byte or an
/// error naming the os error.
pub fn write_raw(mut bytes: &[u8]) -> Result<()> {
    while !bytes.is_empty() {
        // SAFETY: the pointer names `bytes.len()` initialized
        // bytes of this slice; write only reads them.
        let n = unsafe { libc::write(1, bytes.as_ptr().cast(), bytes.len()) };
        if n > 0 {
            bytes = &bytes[n as usize..];
        } else if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            continue;
        } else {
            return Err(Error::runtime(format!(
                "terminal write failed: {}",
                std::io::Error::last_os_error()
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The byte laws the owner's fix prompt pinned: enter hides the
    /// cursor right after the alternate screen; the restore shows
    /// it, resets SGR first, leaves the alternate screen last; the
    /// clear is reset + erase + home.
    #[test]
    fn the_sequences_are_exactly_the_law() {
        assert_eq!(ENTER_ALT, "\x1b[?1049h\x1b[?25l");
        assert_eq!(RESTORE_ALT, "\x1b[0m\x1b[?25h\x1b[?1049l");
        assert_eq!(CLEAR_HOME, "\x1b[0m\x1b[2J\x1b[H");
    }

    /// A dumb or unset TERM carries no alternate screen: the
    /// 1049 bytes are dropped, nothing else changes.
    #[test]
    fn dumb_term_drops_the_alt_screen_bytes() {
        assert!(!ENTER_NO_ALT.contains("1049"));
        assert!(!RESTORE_NO_ALT.contains("1049"));
        assert_eq!(ENTER_NO_ALT, CURSOR_HIDE);
        assert_eq!(RESTORE_NO_ALT, "\x1b[0m\x1b[?25h");
    }

    /// leave/restore_now without an enter is silent (no bytes, no
    /// state flip) - every exit path may call them freely.
    #[test]
    fn restore_without_enter_is_a_no_op() {
        leave();
        restore_now();
        assert!(!ACTIVE.load(Ordering::SeqCst));
    }
}
