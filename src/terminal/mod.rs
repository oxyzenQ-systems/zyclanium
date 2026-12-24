// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The custom terminal layer: termios raw mode + the ANSI
//! writer, the cosmostrix diff-renderer patterns as REFERENCE (not
//! as a dependency — no crossterm, no ratatui, ever).
//!
//! M0a carries the scaffolding for the M0b TUI (raw mode
//! enter/leave, the writer's escape discipline, the key reader)
//! plus ONE live surface today: the 5-layer emergency reset
//! (`reset::reset_terminal_emergency`, `--reset-terminal`'s
//! engine — the cosmostrix lineage port). Nothing here renders a
//! frame yet; nothing claims to. The TUI-facing surfaces are
//! exercised by their unit tests until the M0b renderer arrives;
//! the allow below is that scaffold state, honest and named.
#![allow(dead_code)]

pub mod reset;

use crate::error::{Error, Result};

/// The keys the M0b TUI will honor (the owner's locked set: t,
/// arrows, q — nothing else).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// t — cycle the theme
    Theme,
    /// Arrow up/down/left/right — pan the tree
    Up,
    Down,
    Left,
    Right,
    /// q — quit
    Quit,
}

/// Decode one key from the raw byte stream (ANSI sequences for the
/// arrows, single bytes for t/q). Returns None for bytes that are
/// not in the locked key set — the TUI ignores everything else by
/// design (no sort keys, no hidden bindings).
pub fn decode_key(bytes: &[u8]) -> Option<Key> {
    match bytes {
        b"t" => Some(Key::Theme),
        b"q" => Some(Key::Quit),
        // The ANSI cursor sequences (the one dialect every
        // terminal zyclanium cares about speaks).
        b"\x1b[A" => Some(Key::Up),
        b"\x1b[B" => Some(Key::Down),
        b"\x1b[D" => Some(Key::Left),
        b"\x1b[C" => Some(Key::Right),
        _ => None,
    }
}

/// Enter termios raw mode on stdin. The M0b TUI's entry; M0a
/// carries the scaffolding so the lane lands as one commit then.
pub fn enter_raw_mode() -> Result<()> {
    use nix::sys::termios::{LocalFlags, SetArg};
    use std::os::fd::AsFd;
    let stdin = std::io::stdin();
    let mut termios = nix::sys::termios::tcgetattr(stdin.as_fd())
        .map_err(|e| Error::runtime(format!("cannot read terminal attributes: {e}")))?;
    let original = termios.clone();
    // Raw-ish: no echo, no line buffering. ISIG stays ON so Ctrl-C
    // still works (the universal exit). The flags are LocalFlags
    // bitset members (ECHO, ICANON, ISIG live on the type itself).
    let clear = LocalFlags::ECHO | LocalFlags::ICANON | LocalFlags::ISIG;
    termios.local_flags &= !clear;
    nix::sys::termios::tcsetattr(stdin.as_fd(), SetArg::TCSANOW, &termios)
        .map_err(|e| Error::runtime(format!("cannot set raw mode: {e}")))?;
    // Restore on demand: the original lives in a thread-local so
    // leave_raw_mode can restore it (M0b wires the drop guard).
    ORIGINAL_TERMIOS.with(|slot| *slot.borrow_mut() = Some(original));
    Ok(())
}

thread_local! {
    static ORIGINAL_TERMIOS: std::cell::RefCell<Option<nix::sys::termios::Termios>> =
        const { std::cell::RefCell::new(None) };
}

/// Restore the original termios (the raw-mode exit). Safe to call
/// without a matching enter (a no-op then).
pub fn leave_raw_mode() {
    let original = ORIGINAL_TERMIOS.with(|slot| slot.borrow_mut().take());
    if let Some(original) = original {
        use std::os::fd::AsFd;
        let stdin = std::io::stdin();
        let _ = nix::sys::termios::tcsetattr(
            stdin.as_fd(),
            nix::sys::termios::SetArg::TCSANOW,
            &original,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_decode_exactly() {
        assert_eq!(decode_key(b"t"), Some(Key::Theme));
        assert_eq!(decode_key(b"q"), Some(Key::Quit));
        assert_eq!(decode_key(b"\x1b[A"), Some(Key::Up));
        assert_eq!(decode_key(b"\x1b[B"), Some(Key::Down));
        assert_eq!(decode_key(b"\x1b[D"), Some(Key::Left));
        assert_eq!(decode_key(b"\x1b[C"), Some(Key::Right));
    }

    #[test]
    fn foreign_keys_are_ignored() {
        assert_eq!(decode_key(b"x"), None);
        assert_eq!(decode_key(b"\x1b[H"), None); // home: not in the locked set
        assert_eq!(decode_key(b"s"), None); // no sort key by law
        assert_eq!(decode_key(b""), None);
    }
}
