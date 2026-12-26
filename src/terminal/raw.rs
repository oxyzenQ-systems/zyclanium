// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! termios raw mode: the TUI's input discipline. The keys reach
//! the process unechoed and unline-buffered; ISIG stays as it was
//! (Ctrl-C remains the signal exit when the tty hands it over as
//! one); IXON goes, so Ctrl-S/Ctrl-Q arrive as the unlocked bytes
//! they are instead of freezing the output; VMIN 1 / VTIME 0: one
//! read wakes per key, no timed batching.
//!
//! The saved cooked attributes live in leaked memory behind an
//! atomic pointer, worded exactly as the kernel words them (the
//! `termios` of tcgetattr itself, never a library's reshaped copy,
//! which a raw tcsetattr would misread): the restore paths include
//! a signal context, where locks, allocation and thread-locals
//! are all off-limits. Every restore is idempotent: the first one
//! wins, the rest see the inactive flag and do nothing.

use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use crate::error::{Error, Result};

/// stdin, the terminal raw mode rides on.
const STDIN: libc::c_int = 0;

static SAVED: AtomicPtr<libc::termios> = AtomicPtr::new(std::ptr::null_mut());
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Enter raw mode on stdin (fails when stdin is not a terminal).
pub fn enter() -> Result<()> {
    let mut original: libc::termios = zeroed();
    // SAFETY: tcgetattr only writes a fully sized termios local
    // for our own stdin.
    if unsafe { libc::tcgetattr(STDIN, &mut original) } != 0 {
        return Err(Error::runtime(format!(
            "the viewport needs a terminal on stdin and stdout (cannot read terminal attributes: {})",
            std::io::Error::last_os_error()
        )));
    }
    let mut raw = original;
    raw.c_lflag &= !(libc::ECHO | libc::ICANON | libc::IEXTEN);
    raw.c_iflag &= !libc::IXON;
    raw.c_cc[libc::VMIN] = 1;
    raw.c_cc[libc::VTIME] = 0;
    // SAFETY: the pointer is to the fully initialized local above;
    // tcsetattr only reads through it.
    if unsafe { libc::tcsetattr(STDIN, libc::TCSANOW, &raw) } != 0 {
        return Err(Error::runtime(format!(
            "cannot set raw mode: {}",
            std::io::Error::last_os_error()
        )));
    }
    let boxed = Box::into_raw(Box::new(original));
    let previous = SAVED.swap(boxed, Ordering::SeqCst);
    if !previous.is_null() {
        // SAFETY: the pointer was produced by Box::into_raw on the
        // previous enter and is exchanged here atomically, so this
        // is the one and only free of it.
        unsafe { drop(Box::from_raw(previous)) };
    }
    ACTIVE.store(true, Ordering::SeqCst);
    Ok(())
}

/// Restore the cooked attributes when raw mode is ours (a no-op
/// otherwise - safe from any exit path, any number of times).
pub fn leave() {
    if ACTIVE.swap(false, Ordering::SeqCst) {
        restore();
    }
}

/// The signal-context twin of [`leave`]: atomics and one
/// async-signal-safe tcsetattr.
pub fn restore_now() {
    leave();
}

fn restore() {
    let saved = SAVED.load(Ordering::SeqCst);
    if saved.is_null() {
        return;
    }
    // SAFETY: the pointer names a fully initialized termios in
    // leaked memory that stays live until the next enter replaces
    // it; tcsetattr only reads through it.
    unsafe {
        libc::tcsetattr(STDIN, libc::TCSANOW, saved);
    }
}

/// An all-zero termios: the blank page tcgetattr fills in (never
/// installed anywhere before it is filled).
fn zeroed() -> libc::termios {
    // SAFETY: termios is plain integers and arrays; the zero bit
    // pattern is a valid value, replaced by the kernel's answer
    // before any use.
    unsafe { std::mem::zeroed() }
}
