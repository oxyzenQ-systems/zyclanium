// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The 5-layer emergency terminal reset, `--reset-terminal`'s
//! engine. A faithful port of the cosmostrix lineage design (the
//! owner named that mature project as the source of this power),
//! adapted to zyclanium's laws: no crossterm anywhere, so the
//! third layer is zyclanium's own termios discipline instead.
//!
//! THE USE CASE: a TUI (zyclanium's own interactive viewport, or any terminal
//! app) died mid-frame — SIGKILL, a lost ssh, a jammed pty — and
//! left the terminal broken: alternate screen still active, raw
//! mode still on (no echo, no canonical line), mouse reporting
//! armed, the cursor hidden, synchronized output stuck. The
//! kernel's termios state persists in the pty after the offender
//! is gone; the shell is unusable and ANSI bytes alone cannot fix
//! termios. `zyclanium --reset-terminal` is the rescue tool.
//!
//! The recovery, defense-in-depth, five layers (each best-effort —
//! a broken terminal can fail anything; the goal is maximum
//! recovery probability, never perfection):
//!
//!   1. ANSI restore sequence — every optional mode OFF (mouse
//!      reporting, bracketed paste, focus events, kitty keyboard
//!      pop, synchronized output, alternate screen leave) plus the
//!      structural resets: scroll region, charset, autowrap,
//!      cursor show, SGR reset.
//!   2. ANSI reset sequence — layer one plus the destructive
//!      wipes: cursor home, clear screen (2J), purge scrollback
//!      (3J), home again. The visible slate goes blank.
//!   3. cooked-termios imposition — the crossterm slot, replaced
//!      by zyclanium's own nix termios code: impose the cooked
//!      sane flag set on fd 0 (ECHO, ICANON, ISIG, IEXTEN, IXON,
//!      ICRNL, OPOST, ONLCR). In-process, so it works even on
//!      minimal containers with no `stty` binary.
//!   4. `stty sane` — the kernel's own line-discipline definition
//!      of sane, belt-and-suspenders over layer 3.
//!   5. `reset` then `tput reset` — the external terminfo
//!      utilities: full mode/tabstop/init-string reset. Each may
//!      not exist; failure is ignored by design.
//!
//! NOTHING prints after the layers (the cosmostrix
//! night-moonlight-1 lesson): the reset hands back a clean
//! screen, and any trailing text would land as residual dirt on
//! the freshly restored terminal.

use std::io::{IsTerminal, Write};

/// Layer 1: the best-effort ANSI restore — every optional mode a
/// full-screen TUI may have armed, disarmed, plus the structural
/// resets. The alt-screen leave (`\x1b[?1049l`) rides only when
/// TERM reports a terminal that has an alternate screen at all
/// (the cosmostrix night-netrunner-Z2 lesson: on `TERM=dumb` or
/// an unset TERM the leave byte is forbidden noise, not a
/// restore).
pub(crate) const TERMINAL_RESTORE_SEQUENCE: &str = "\x1b[0m\
     \x1b[?2026l\
     \x1b[<1u\
     \x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?1015l\
     \x1b[?2004l\
     \x1b[?1004l\
     \x1b[?1049l\
     \x1b[r\
     \x1b(B\
     \x1b[?7h\
     \x1b[?25h\
     \x1b[0m";

/// The no-alt-screen variant of layer 1: every byte of
/// [`TERMINAL_RESTORE_SEQUENCE`] minus the `\x1b[?1049l` leave.
/// Kept as a sibling constant so the two sequences stay
/// byte-reviewable against each other.
pub(crate) const TERMINAL_RESTORE_SEQUENCE_NO_ALT: &str = "\x1b[0m\
     \x1b[?2026l\
     \x1b[<1u\
     \x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?1015l\
     \x1b[?2004l\
     \x1b[?1004l\
     \x1b[r\
     \x1b(B\
     \x1b[?7h\
     \x1b[?25h\
     \x1b[0m";

/// Layer 2: the destructive reset — layer 1 plus cursor home,
/// clear screen, purge scrollback, home again. This is the last
/// resort: it wipes the visible screen AND the scrollback
/// buffer. The alt-screen leave rides unconditionally here (the
/// cosmostrix precedent: the destructive path accepts the byte —
/// a user pasting `--reset-terminal` into a broken terminal wants
/// every gun fired, and a dumb terminal discards the sequence as
/// inert input).
pub(crate) const TERMINAL_RESET_SEQUENCE: &str = "\x1b[0m\
     \x1b[?2026l\
     \x1b[<1u\
     \x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?1015l\
     \x1b[?2004l\
     \x1b[?1004l\
     \x1b[?1049l\
     \x1b[r\
     \x1b(B\
     \x1b[?7h\
     \x1b[?25h\
     \x1b[H\x1b[2J\x1b[3J\x1b[H\
     \x1b[0m";

/// The emergency 5-layer reset. See the module doc for the layer
/// contract. Best-effort at every layer: failures are ignored
/// (the terminal may be in a state where some operations do not
/// work — the goal is recovery probability, not an error
/// report). Nothing prints after this returns.
pub fn reset_terminal_emergency() {
    let mut out = std::io::stdout();

    // Layer 1: ANSI restore, alt-screen-gated on TERM.
    let restore = restore_sequence_for(&std::env::var("TERM").unwrap_or_default());
    let _ = out.write_all(restore.as_bytes());
    let _ = out.flush();

    // Layer 2: ANSI reset — the destructive wipe.
    let _ = out.write_all(TERMINAL_RESET_SEQUENCE.as_bytes());
    let _ = out.flush();

    // Layers 4 and 5 (the external utilities) only make sense
    // with a terminal on this side of the pipe: a redirected run
    // (CI, a file capture) has no line discipline to fix, and
    // spawning externals there is pure noise. The gate mirrors
    // the cosmostrix precedent (stdin OR stdout is a tty).
    let interactive = std::io::stdin().is_terminal() || out.is_terminal();

    // Layer 3: cooked-termios imposition. Runs even under a
    // redirect only when fd 0 is a tty (tcgetattr fails on a
    // pipe, and the layer is skipped by its own probe).
    impose_cooked_termios();

    if interactive {
        // Layer 4: stty sane — the kernel's own line-discipline
        // definition (raw mode off, echo on, canonical on). stty
        // works on ITS stdin, which is ours by inheritance.
        let _ = std::process::Command::new("stty").arg("sane").status();

        // Layer 5: reset, then tput reset — the terminfo
        // utilities. Each may not exist on minimal hosts; each
        // failure is silently ignored by design.
        let _ = std::process::Command::new("reset").status();
        let _ = std::process::Command::new("tput").arg("reset").status();
    }
}

/// The layer-1 variant selection: the alt-screen leave rides
/// only when TERM reports a terminal that has an alternate screen
/// at all. `dumb` (any case) and an unset/empty TERM get the
/// no-alt sequence — the leave byte there is forbidden noise, not
/// a restore.
fn restore_sequence_for(term: &str) -> &'static str {
    if has_alt_screen(term) {
        TERMINAL_RESTORE_SEQUENCE
    } else {
        TERMINAL_RESTORE_SEQUENCE_NO_ALT
    }
}

/// Does TERM report a terminal that has an alternate screen at
/// all? `dumb` (any case) and an unset/empty TERM do not - the
/// 1049 bytes are forbidden noise there, never a restore. The
/// screen lane shares this gate for its own enter and leave.
pub(crate) fn has_alt_screen(term: &str) -> bool {
    !term.eq_ignore_ascii_case("dumb") && !term.is_empty()
}

/// Layer 3: impose the cooked sane flag set on fd 0. The raw mode
/// a dead TUI left behind lives in the KERNEL's termios state —
/// no ANSI sequence can reach it, and this process never saved an
/// original to restore (the breakage predates it). So the layer
/// imposes the cooked defaults directly: echo, canonical mode,
/// signals, extended input processing on the input side; flow
/// control and CR/NL mapping on the output side. Skipped without
/// a tty on fd 0 (a redirected run has no line discipline).
fn impose_cooked_termios() {
    use std::os::fd::AsFd;

    if !std::io::stdin().is_terminal() {
        return;
    }
    let stdin = std::io::stdin();
    let mut termios = match nix::sys::termios::tcgetattr(stdin.as_fd()) {
        Ok(t) => t,
        Err(_) => return,
    };
    termios.local_flags |= nix::sys::termios::LocalFlags::ECHO
        | nix::sys::termios::LocalFlags::ICANON
        | nix::sys::termios::LocalFlags::ISIG
        | nix::sys::termios::LocalFlags::IEXTEN;
    termios.input_flags |=
        nix::sys::termios::InputFlags::IXON | nix::sys::termios::InputFlags::ICRNL;
    termios.output_flags |=
        nix::sys::termios::OutputFlags::OPOST | nix::sys::termios::OutputFlags::ONLCR;
    let _ =
        nix::sys::termios::tcsetattr(stdin.as_fd(), nix::sys::termios::SetArg::TCSANOW, &termios);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Layer 1 pins: every optional mode's OFF byte, the kitty
    /// keyboard pop, the sync-output end, and the structural
    /// resets. A byte lost here is a recovery regression.
    #[test]
    fn restore_sequence_carries_every_mode_off() {
        for byte in [
            "\x1b[?2026l", // synchronized output end
            "\x1b[<1u",    // kitty keyboard protocol pop
            "\x1b[?1000l", // mouse tracking (legacy)
            "\x1b[?1002l", // mouse drag
            "\x1b[?1003l", // mouse any-motion
            "\x1b[?1006l", // mouse SGR encoding
            "\x1b[?1015l", // mouse urxvt encoding
            "\x1b[?2004l", // bracketed paste off
            "\x1b[?1004l", // focus events off
            "\x1b[?1049l", // alternate screen leave
            "\x1b[r",      // scroll region reset
            "\x1b(B",      // charset US ASCII
            "\x1b[?7h",    // autowrap on
            "\x1b[?25h",   // cursor show
        ] {
            assert!(
                TERMINAL_RESTORE_SEQUENCE.contains(byte),
                "restore sequence lost {byte:?}"
            );
        }
        assert!(TERMINAL_RESTORE_SEQUENCE.starts_with("\x1b[0m"));
        assert!(TERMINAL_RESTORE_SEQUENCE.ends_with("\x1b[0m"));
    }

    /// The no-alt variant is the full restore minus exactly the
    /// one leave byte (byte-reviewable against its sibling).
    #[test]
    fn no_alt_variant_drops_only_the_leave_byte() {
        assert_eq!(
            TERMINAL_RESTORE_SEQUENCE_NO_ALT.len(),
            TERMINAL_RESTORE_SEQUENCE.len() - "\x1b[?1049l".len()
        );
        assert!(!TERMINAL_RESTORE_SEQUENCE_NO_ALT.contains("\x1b[?1049l"));
    }

    /// Layer 2 pins: the restore carries over, and the
    /// destructive wipe (home, clear, purge, home) lands in
    /// order.
    #[test]
    fn reset_sequence_carries_the_destructive_wipe() {
        assert!(TERMINAL_RESET_SEQUENCE.contains("\x1b[H\x1b[2J\x1b[3J\x1b[H"));
        assert!(TERMINAL_RESET_SEQUENCE.contains("\x1b[?1049l"));
        // the reset is a superset: layer 1's head survives inside
        assert!(TERMINAL_RESET_SEQUENCE.contains("\x1b[?1006l\x1b[?1015l"));
        assert!(TERMINAL_RESET_SEQUENCE.ends_with("\x1b[0m"));
    }

    /// The layer-1 selection: dumb/empty TERM get the no-alt
    /// variant, every real terminal gets the full leave. The
    /// emergency call itself is NOT invoked here — its
    /// tty-gated layers (stty/reset/tput) belong behind the
    /// integration battery's pipes, never inside a test run on
    /// the developer's own terminal.
    #[test]
    fn restore_variant_gates_on_term() {
        assert_eq!(
            restore_sequence_for("dumb"),
            TERMINAL_RESTORE_SEQUENCE_NO_ALT
        );
        assert_eq!(
            restore_sequence_for("DUMB"),
            TERMINAL_RESTORE_SEQUENCE_NO_ALT
        );
        assert_eq!(restore_sequence_for(""), TERMINAL_RESTORE_SEQUENCE_NO_ALT);
        assert_eq!(
            restore_sequence_for("xterm-256color"),
            TERMINAL_RESTORE_SEQUENCE
        );
        assert_eq!(restore_sequence_for("linux"), TERMINAL_RESTORE_SEQUENCE);
    }
}
