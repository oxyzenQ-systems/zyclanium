// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The custom terminal layer: termios raw mode + the ANSI
//! writer, the cosmostrix diff-renderer patterns as REFERENCE (not
//! as a dependency — no crossterm, no ratatui, ever).
//!
//! The layer owns the TUI's whole terminal lifecycle:
//!   - `lifecycle` - the session: alternate screen in, cursor
//!     hidden, raw mode, the clear before frame 0, and the restore
//!     on EVERY exit path (return, error, panic, SIGINT, SIGTERM,
//!     SIGHUP, SIGQUIT, the second-signal escape);
//!   - `screen` - the byte sequences themselves (alt screen,
//!     cursor, clear), written through raw `write(2)`;
//!   - `raw` - termios: ECHO/ICANON/IEXTEN off, ISIG kept, the
//!     saved attributes reachable from a signal context;
//!   - `signal` - the handlers (async-signal-safe: atomics only);
//!   - `owner` - one active TUI writer per tty (a flock);
//!   - `reset` - the 5-layer emergency reset (`--reset-terminal`).
//!
//! Nothing here renders a frame; the TUI lane (crate::tui) does.
#![allow(dead_code)]

pub mod lifecycle;
pub mod owner;
pub mod raw;
pub mod reset;
pub mod screen;
pub mod signal;

use std::collections::VecDeque;

use crate::error::Result;

/// The keys the TUI honors (the owner's locked MVP set: t, f,
/// up/down, h, c, q - nothing else; Ctrl-C and Ctrl-D ride as the
/// raw-mode fallbacks of the universal exit. Left/right are NOT
/// keys: the pan retired with the MVP law, their sequences are
/// consumed as unknown and ignored).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// t - cycle the theme colors
    Theme,
    /// f - cycle the framework
    Framework,
    /// Arrow up/down - scroll the process tree
    Up,
    Down,
    /// h - toggle the help overlay (h again closes it)
    Help,
    /// c - close the help overlay (only when it is open)
    CloseHelp,
    /// q - quit (also the 0x03/0x04 fallbacks: a tty with ISIG
    /// off hands Ctrl-C over as a byte, never as a signal).
    Quit,
    /// s - cycle the sort metric (cpu, mem, time, wait)
    Sort,
}

/// Decode exactly ONE key from a byte slice (the unit surface of
/// [`KeyReader`]). Returns None when the bytes carry no complete
/// locked key.
pub fn decode_key(bytes: &[u8]) -> Option<Key> {
    let mut reader = KeyReader::new();
    reader.feed(bytes);
    reader.next_key()
}

/// The buffered key decoder: bytes in (one read may carry a key
/// and half of the next), keys out. An escape sequence split
/// across two reads waits for its tail instead of being lost.
#[derive(Debug, Default)]
pub struct KeyReader {
    buf: VecDeque<u8>,
}

impl KeyReader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one read's bytes.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buf.extend(bytes.iter().copied());
    }

    /// True while the buffer holds the start of a key that is not
    /// complete yet (a lone ESC, or a CSI without its final byte).
    pub fn incomplete(&self) -> bool {
        if self.buf.front() == Some(&0x1b) {
            if self.buf.len() == 1 {
                return true;
            }
            // CSI ends at its final byte (0x40..=0x7e).
            return self.buf[1] == b'['
                && !self.buf.iter().skip(2).any(|b| (0x40u8..=0x7e).contains(b));
        }
        false
    }

    /// Drop a lone pending ESC (a keypress of its own, the
    /// opposite of an escape sequence's head).
    pub fn expire_lone_escape(&mut self) {
        if self.buf.len() == 1 && self.buf[0] == 0x1b {
            self.buf.clear();
        }
    }

    /// Pop the next complete key, ignoring every byte that is not
    /// in the locked set. None when nothing complete is buffered.
    pub fn next_key(&mut self) -> Option<Key> {
        loop {
            match self.buf.front() {
                None => return None,
                Some(0x1b) => {
                    if self.buf.len() < 2 {
                        return None;
                    }
                    if self.buf[1] == b'[' {
                        // CSI ends at its final byte (0x40..=0x7e).
                        let end = self
                            .buf
                            .iter()
                            .enumerate()
                            .skip(2)
                            .find(|(_, b)| (0x40u8..=0x7e).contains(b))
                            .map(|(i, _)| i);
                        let Some(end) = end else {
                            // An unterminated sequence past any sane
                            // length is noise: drop it whole.
                            if self.buf.len() < 16 {
                                return None;
                            }
                            self.buf.clear();
                            continue;
                        };
                        let final_byte = self.buf[end];
                        self.buf.drain(..=end);
                        let key = match final_byte {
                            b'A' => Some(Key::Up),
                            b'B' => Some(Key::Down),
                            // Left/right decode to nothing: the pan
                            // retired with the MVP key law.
                            _ => None,
                        };
                        if let Some(key) = key {
                            return Some(key);
                        }
                        continue;
                    }
                    // Alt + key: not in the locked set; both bytes go.
                    self.buf.drain(..2);
                }
                Some(b't') => {
                    self.buf.pop_front();
                    return Some(Key::Theme);
                }
                Some(b'f') => {
                    self.buf.pop_front();
                    return Some(Key::Framework);
                }
                Some(b'h') => {
                    self.buf.pop_front();
                    return Some(Key::Help);
                }
                Some(b'c') => {
                    self.buf.pop_front();
                    return Some(Key::CloseHelp);
                }
                Some(b's') => {
                    self.buf.pop_front();
                    return Some(Key::Sort);
                }
                Some(b'q') => {
                    self.buf.pop_front();
                    return Some(Key::Quit);
                }
                Some(0x03) | Some(0x04) => {
                    self.buf.pop_front();
                    return Some(Key::Quit);
                }
                Some(_) => {
                    self.buf.pop_front();
                }
            }
        }
    }
}

/// How the wait on stdin ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ready {
    /// Bytes are readable.
    Key,
    /// The timeout ran out (the next tick is due).
    Idle,
    /// A signal interrupted the wait (the loop checks its flags).
    Interrupted,
}

/// poll(2) on stdin for up to `timeout`: the key wait of the
/// session loop. A signal always ends the wait early (the
/// handlers are installed without SA_RESTART).
pub fn wait_keys(timeout: std::time::Duration) -> Ready {
    let mut pfd = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    let ms = timeout.as_millis().min(i32::MAX as u128) as libc::c_int;
    // SAFETY: pfd is a fully initialized pollfd; poll only writes
    // revents; nfds matches the one element behind the pointer.
    let rc = unsafe { libc::poll(&mut pfd, 1, ms) };
    if rc > 0 {
        Ready::Key
    } else if rc == 0 {
        Ready::Idle
    } else if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
        Ready::Interrupted
    } else {
        Ready::Idle
    }
}

/// One read of stdin into the decoder, then every complete key it
/// holds. stdin wears raw mode (VMIN 1, VTIME 0), so the read
/// returns with the bytes poll saw ready - it never blocks.
pub fn read_keys(reader: &mut KeyReader) -> Result<Vec<Key>> {
    use std::io::Read;
    let mut buf = [0u8; 64];
    let n = std::io::stdin()
        .read(&mut buf)
        .map_err(|e| crate::error::Error::runtime(format!("cannot read the keyboard: {e}")))?;
    if n == 0 {
        // EOF: the tty went away (the terminal closed under us).
        reader.feed(&[0x04]);
    } else {
        reader.feed(&buf[..n]);
    }
    let mut keys = Vec::new();
    while let Some(key) = reader.next_key() {
        keys.push(key);
    }
    Ok(keys)
}

/// The terminal size (rows, cols): TIOCGWINSZ on stdout; 24x80
/// when stdout is not a tty (the pipe default). A zero-sized
/// answer (a terminal mid-resize) takes the default too - the
/// grid never allocates zero cells on a live terminal.
pub fn size() -> (usize, usize) {
    let mut ws = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // Under miri's isolation the ioctl is refused - the honest
    // 24x80 fallback, same as a pipe.
    if cfg!(miri) {
        return (24, 80);
    }
    // SAFETY: TIOCGWINSZ only writes into a fully sized winsize
    // on fd 1 (our own stdout).
    let rc = unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut ws) };
    if rc == 0 && ws.ws_row > 0 && ws.ws_col > 0 {
        (ws.ws_row as usize, ws.ws_col as usize)
    } else {
        (24, 80)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_decode_exactly() {
        assert_eq!(decode_key(b"t"), Some(Key::Theme));
        assert_eq!(decode_key(b"f"), Some(Key::Framework));
        assert_eq!(decode_key(b"h"), Some(Key::Help));
        assert_eq!(decode_key(b"c"), Some(Key::CloseHelp));
        assert_eq!(decode_key(b"s"), Some(Key::Sort));
        assert_eq!(decode_key(b"q"), Some(Key::Quit));
        assert_eq!(decode_key(b"\x1b[A"), Some(Key::Up));
        assert_eq!(decode_key(b"\x1b[B"), Some(Key::Down));
        // The universal exit's byte fallbacks.
        assert_eq!(decode_key(&[0x03]), Some(Key::Quit));
        assert_eq!(decode_key(&[0x04]), Some(Key::Quit));
    }

    /// The pan retired with the MVP key law: left and right are
    /// consumed as unknown sequences, never keys.
    #[test]
    fn the_pan_keys_decode_to_nothing() {
        assert_eq!(decode_key(b"\x1b[D"), None);
        assert_eq!(decode_key(b"\x1b[C"), None);
        assert_eq!(decode_key(b"\x1b[A"), Some(Key::Up), "up still rides");
    }

    #[test]
    fn foreign_keys_are_ignored() {
        assert_eq!(decode_key(b"x"), None);
        assert_eq!(decode_key(b"\x1b[H"), None); // home: not in the locked set
        assert_eq!(decode_key(b"z"), None); // s became the sort key (night-cybermaster-5)
        assert_eq!(decode_key(b""), None);
    }

    /// A read may carry several keys: every one of them decodes,
    /// and the unlocked bytes between them vanish.
    #[test]
    fn one_read_many_keys_none_lost() {
        let mut r = KeyReader::new();
        r.feed(b"tq\x1b[Ax\x1b[B");
        assert_eq!(r.next_key(), Some(Key::Theme));
        assert_eq!(r.next_key(), Some(Key::Quit));
        assert_eq!(r.next_key(), Some(Key::Up));
        assert_eq!(r.next_key(), Some(Key::Down));
        assert_eq!(r.next_key(), None, "the x was never a key");
    }

    /// An escape sequence split across two reads: the first half
    /// waits (incomplete), the second completes exactly one key.
    #[test]
    fn a_split_sequence_waits_for_its_tail() {
        let mut r = KeyReader::new();
        r.feed(b"\x1b");
        assert!(r.incomplete(), "a lone ESC is a pending sequence head");
        assert_eq!(r.next_key(), None, "nothing complete yet");
        r.feed(b"[A");
        assert!(!r.incomplete());
        assert_eq!(r.next_key(), Some(Key::Up));
        // And the head of the NEXT key may ride in the same read.
        r.feed(b"q\x1b");
        assert_eq!(r.next_key(), Some(Key::Quit));
        assert!(r.incomplete());
        r.expire_lone_escape();
        assert_eq!(r.next_key(), None);
        assert!(!r.incomplete());
    }

    /// A real CSI of many parameters is consumed whole: a
    /// parameterized arrow is its arrow, an unknown sequence
    /// vanishes whole; the keys after it survive.
    #[test]
    fn a_long_csi_is_consumed_whole() {
        let mut r = KeyReader::new();
        r.feed(b"\x1b[1;5A\x1b[200~t");
        assert_eq!(
            r.next_key(),
            Some(Key::Up),
            "ctrl+arrow: the final byte names the arrow"
        );
        assert_eq!(
            r.next_key(),
            Some(Key::Theme),
            "the bracketed-paste head vanished, t survived"
        );
        assert_eq!(r.next_key(), None);
    }

    /// Alt + key is not in the locked set: both bytes go.
    #[test]
    fn alt_keys_are_dropped() {
        let mut r = KeyReader::new();
        r.feed(b"\x1btq");
        assert_eq!(r.next_key(), Some(Key::Quit), "alt+t gone, plain q kept");
    }
}
