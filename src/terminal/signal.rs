// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The signal contract of the TUI. The handlers do ONE thing each
//! and stay async-signal-safe: atomics only (no locks, no
//! allocation, no std io, no unwinding). The restore itself runs on
//! the session loop's own stack - the handler raises a flag, the
//! loop takes it at the top of its next iteration (the poll is
//! installed without SA_RESTART, so the wait ends right there) and
//! leaves through the ordinary exit path: the terminal is restored
//! by exactly one owner, never from two stacks at once.
//!
//! The exit codes are the shell's convention, 128 + signal:
//! SIGINT 130, SIGTERM 143, SIGHUP 129, SIGQUIT 131. A SECOND exit
//! signal means the loop cannot be waking (a wedged tick): the
//! handler then restores the terminal itself and `_exit`s - the
//! escape hatch, on the signal's own stack.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

use crate::error::{Error, Result};

type Handler = extern "C" fn(libc::c_int);

const EXIT_SIGNALS: [(libc::c_int, i32); 4] = [
    (libc::SIGINT, 130),
    (libc::SIGTERM, 143),
    (libc::SIGHUP, 129),
    (libc::SIGQUIT, 131),
];

/// The exit the loop must take (0 = none yet).
static EXIT_CODE: AtomicI32 = AtomicI32::new(0);
static EXIT_BURST: AtomicU32 = AtomicU32::new(0);
static RESIZED: AtomicBool = AtomicBool::new(false);
static SUSPENDED: AtomicBool = AtomicBool::new(false);
static RESUMED: AtomicBool = AtomicBool::new(false);
/// Ctrl-Z is not ours to take when the parent process group already
/// ignores it (a background job starts that way).
static TSTP_IGNORED: AtomicBool = AtomicBool::new(false);

/// The dispositions that were there before the session; restored on
/// leave. Only the loop's own threads touch this (never a handler).
static PREVIOUS: Mutex<Vec<(libc::c_int, libc::sigaction)>> = Mutex::new(Vec::new());

extern "C" fn on_exit_signal(sig: libc::c_int) {
    let code = EXIT_SIGNALS
        .iter()
        .find(|(s, _)| *s == sig)
        .map(|(_, code)| *code)
        .unwrap_or(128);
    if EXIT_BURST.fetch_add(1, Ordering::SeqCst) >= 1 {
        crate::terminal::lifecycle::escape(code);
    }
    EXIT_CODE.store(code, Ordering::SeqCst);
}

extern "C" fn on_winch(_sig: libc::c_int) {
    RESIZED.store(true, Ordering::SeqCst);
}

extern "C" fn on_tstp(_sig: libc::c_int) {
    SUSPENDED.store(true, Ordering::SeqCst);
}

extern "C" fn on_cont(_sig: libc::c_int) {
    RESUMED.store(true, Ordering::SeqCst);
}

/// The exit code an exit signal asked for (0 = none); consumed.
pub fn exit_code() -> i32 {
    EXIT_CODE.swap(0, Ordering::SeqCst)
}

/// SIGWINCH arrived; consumed. The loop clears and repaints whole.
pub fn take_resized() -> bool {
    RESIZED.swap(false, Ordering::SeqCst)
}

/// SIGTSTP arrived; consumed. The loop runs the stop protocol.
pub fn take_suspend() -> bool {
    SUSPENDED.swap(false, Ordering::SeqCst)
}

/// SIGCONT arrived; consumed. The loop re-enters and repaints.
pub fn take_resumed() -> bool {
    RESUMED.swap(false, Ordering::SeqCst)
}

/// The counts the unit tests reset between sessions (the flags are
/// process-global by design - a handler has nowhere else to put
/// them).
pub fn reset_flags() {
    EXIT_CODE.store(0, Ordering::SeqCst);
    EXIT_BURST.store(0, Ordering::SeqCst);
    RESIZED.store(false, Ordering::SeqCst);
    SUSPENDED.store(false, Ordering::SeqCst);
    RESUMED.store(false, Ordering::SeqCst);
}

/// A mask that delays the four exit signals while the handlers are
/// being installed: no signal lands in the window between the
/// alternate screen and the first handler. Dropped when the
/// session is armed (the old mask returns; a delayed signal then
/// meets a live handler).
pub struct ExitMask {
    previous: libc::sigset_t,
}

impl ExitMask {
    pub fn block() -> Result<Self> {
        let mut set: libc::sigset_t = zeroed();
        let mut previous: libc::sigset_t = zeroed();
        // SAFETY: both pointers name fully sized sigset_t locals;
        // sigemptyset/sigaddset only touch `set`; sigprocmask
        // writes the old mask into `previous`. The call is
        // process-wide for a single-threaded process - the
        // session's caller is the only thread running.
        let rc = unsafe {
            libc::sigemptyset(&mut set);
            for (sig, _) in EXIT_SIGNALS {
                libc::sigaddset(&mut set, sig);
            }
            libc::sigprocmask(libc::SIG_BLOCK, &set, &mut previous)
        };
        if rc != 0 {
            return Err(Error::runtime(format!(
                "cannot delay the exit signals: {}",
                std::io::Error::last_os_error()
            )));
        }
        Ok(Self { previous })
    }
}

impl Drop for ExitMask {
    fn drop(&mut self) {
        // SAFETY: `previous` was filled by sigprocmask above; the
        // pointer is valid for the call.
        unsafe {
            libc::sigprocmask(libc::SIG_SETMASK, &self.previous, std::ptr::null_mut());
        }
    }
}

/// Install the handlers (the session's entry). A signal the parent
/// already ignores stays ignored - inherited policy is not ours to
/// reverse.
pub fn install() -> Result<()> {
    let mut saved: Vec<(libc::c_int, libc::sigaction)> = Vec::new();
    let table: [(libc::c_int, Handler); 7] = [
        (EXIT_SIGNALS[0].0, on_exit_signal),
        (EXIT_SIGNALS[1].0, on_exit_signal),
        (EXIT_SIGNALS[2].0, on_exit_signal),
        (EXIT_SIGNALS[3].0, on_exit_signal),
        (libc::SIGWINCH, on_winch),
        (libc::SIGTSTP, on_tstp),
        (libc::SIGCONT, on_cont),
    ];
    for (sig, handler) in table {
        match install_one(sig, handler) {
            Ok(Some(old)) => saved.push((sig, old)),
            Ok(None) => {}
            Err(e) => {
                // Roll back what landed, then refuse.
                for (sig, old) in &saved {
                    // SAFETY: `old` is the kernel's own answer for
                    // this signal, copied back verbatim.
                    unsafe {
                        libc::sigaction(*sig, old, std::ptr::null_mut());
                    }
                }
                return Err(e);
            }
        }
    }
    TSTP_IGNORED.store(
        !saved.iter().any(|(sig, _)| *sig == libc::SIGTSTP),
        Ordering::SeqCst,
    );
    *PREVIOUS.lock().unwrap_or_else(|p| p.into_inner()) = saved;
    Ok(())
}

/// A zeroed libc struct: the valid starting point of every
/// sigset_t and sigaction here (filled by the kernel, or fully
/// initialized before use).
fn zeroed<T>() -> T {
    // SAFETY: sigset_t and sigaction accept the all-zero bit
    // pattern (an empty set, a null handler); no restricted
    // reference is created before the value is filled in.
    unsafe { std::mem::zeroed() }
}

/// One handler on one signal; None when the inherited disposition
/// was SIG_IGN (left alone).
fn install_one(sig: libc::c_int, handler: Handler) -> Result<Option<libc::sigaction>> {
    let mut old: libc::sigaction = zeroed();
    // SAFETY: `old` is a fully sized sigaction the kernel fills;
    // a null new-action makes the call a pure query.
    if unsafe { libc::sigaction(sig, std::ptr::null(), &mut old) } != 0 {
        return Err(Error::runtime(format!(
            "cannot read the disposition of signal {sig}: {}",
            std::io::Error::last_os_error()
        )));
    }
    if old.sa_sigaction == libc::SIG_IGN {
        return Ok(None);
    }
    let mut action: libc::sigaction = zeroed();
    // SAFETY: `action` is this call's own local; sigemptyset only
    // touches its mask field. sa_flags 0 = no SA_RESTART: a signal
    // ends the poll wait immediately (the loop lives off that).
    unsafe {
        libc::sigemptyset(&mut action.sa_mask);
        action.sa_sigaction = handler as libc::sighandler_t;
        action.sa_flags = 0;
        if libc::sigaction(sig, &action, std::ptr::null_mut()) != 0 {
            return Err(Error::runtime(format!(
                "cannot install the handler for signal {sig}: {}",
                std::io::Error::last_os_error()
            )));
        }
    }
    Ok(Some(old))
}

/// Undo the session's handlers (the dispositions before it).
pub fn uninstall() {
    let saved = std::mem::take(&mut *PREVIOUS.lock().unwrap_or_else(|p| p.into_inner()));
    for (sig, old) in saved {
        // SAFETY: `old` is the kernel's own answer for this signal,
        // copied back verbatim.
        unsafe {
            libc::sigaction(sig, &old, std::ptr::null_mut());
        }
    }
}

/// True when Ctrl-Z is not ours (the parent ignores SIGTSTP).
pub fn suspend_is_ours() -> bool {
    !TSTP_IGNORED.load(Ordering::SeqCst)
}

/// The stop protocol's middle: put SIGTSTP back to its default
/// (stop), raise it, and return only once the process was
/// continued. Our handler is re-armed afterwards; the loop's
/// re-entry follows.
pub fn stop_with_default() {
    if !suspend_is_ours() {
        return;
    }
    // SAFETY: signal, raise and the sigaction query are
    // async-signal-safe calls on this process's own SIGTSTP;
    // `previous` is a fully sized sigaction local the query fills.
    unsafe {
        libc::signal(libc::SIGTSTP, libc::SIG_DFL);
        libc::raise(libc::SIGTSTP);
    }
    // Continued: our handler again (the pre-session disposition
    // stays recorded in PREVIOUS for the leave path).
    let _ = install_one(libc::SIGTSTP, on_tstp);
}

/// The counts the lifecycle reports after a stop/continue cycle
/// (the resume path clears them; the loop calls it after the stop
/// protocol returned).
pub fn clear_resume() {
    let _ = take_resumed();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exit codes are the shell's law, one per signal.
    #[test]
    fn exit_codes_are_the_shell_convention() {
        assert_eq!(EXIT_SIGNALS[0], (libc::SIGINT, 130));
        assert_eq!(EXIT_SIGNALS[1], (libc::SIGTERM, 143));
        assert_eq!(EXIT_SIGNALS[2], (libc::SIGHUP, 129));
        assert_eq!(EXIT_SIGNALS[3], (libc::SIGQUIT, 131));
    }

    /// The flags take-and-clear: one read consumes each.
    #[test]
    fn flags_are_take_and_clear() {
        reset_flags();
        assert!(!take_resized());
        RESIZED.store(true, Ordering::SeqCst);
        assert!(take_resized());
        assert!(!take_resized(), "consumed by the first take");
        assert_eq!(exit_code(), 0);
        on_exit_signal(libc::SIGTERM);
        assert_eq!(exit_code(), 143);
        assert_eq!(exit_code(), 0, "consumed");
        reset_flags();
    }
}
