// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The miniature VT of the pty capture battery (tests only):
//! what the child wrote to the terminal, rebuilt as a screen. It
//! models exactly what zyclanium emits - cursor addresses, erase,
//! text, the alternate buffer, lazy auto-wrap - and nothing else
//! (SGR is asserted on the raw capture, not painted here).
//!
//! Two strict choices make a missing clear visible: `?1049h`
//! switches to the alternate buffer WITHOUT erasing it, and any
//! cursor address or text past the screen is counted in
//! `out_of_bounds` instead of being clipped away in silence.

/// One screen buffer: rows x cols of chars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Buffer {
    rows: usize,
    cols: usize,
    cells: Vec<char>,
}

impl Buffer {
    fn new(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            cells: vec![' '; rows * cols],
        }
    }

    fn clear(&mut self) {
        self.cells.fill(' ');
    }

    /// Every line moves up one: the top line leaves, a blank one
    /// enters at the bottom (a line feed on the last row).
    fn scroll_up(&mut self) {
        self.cells.drain(..self.cols);
        self.cells.extend(std::iter::repeat_n(' ', self.cols));
    }

    fn line(&self, row: usize) -> String {
        let line: String = self.cells[row * self.cols..(row + 1) * self.cols]
            .iter()
            .collect();
        line.trim_end().to_string()
    }

    fn text(&self) -> String {
        (0..self.rows)
            .map(|r| self.line(r))
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The buffer re-cut to a new size: the overlap survives.
    fn recut(&self, rows: usize, cols: usize) -> Self {
        let mut fresh = Self::new(rows, cols);
        for (r, old_row) in self.cells.chunks(self.cols).take(rows).enumerate() {
            for (c, cell) in old_row.iter().take(cols).enumerate() {
                fresh.cells[r * cols + c] = *cell;
            }
        }
        fresh
    }
}

/// The miniature VT: cursor moves, erase, printable text, the
/// alternate buffer (with the cursor position 1049 saves and
/// restores), lazy auto-wrap, the scroll of a line feed on the
/// last row. SGR and anything unknown is skipped; any cursor
/// address or text past the screen is remembered in `out_of_bounds`.
#[derive(Debug)]
pub(super) struct Screen {
    pub(super) in_alt: bool,
    pub(super) out_of_bounds: bool,
    rows: usize,
    cols: usize,
    main: Buffer,
    alt: Buffer,
    /// The cursor the entry to the alternate screen saves (the
    /// restore's home).
    saved: Option<(usize, usize)>,
    row: usize,
    col: usize,
    wrap: bool,
    pending: Vec<u8>,
}

impl Screen {
    pub(super) fn new(rows: usize, cols: usize) -> Self {
        Self {
            in_alt: false,
            out_of_bounds: false,
            rows,
            cols,
            main: Buffer::new(rows, cols),
            alt: Buffer::new(rows, cols),
            saved: None,
            row: 0,
            col: 0,
            wrap: false,
            pending: Vec::new(),
        }
    }

    pub(super) fn resize(&mut self, rows: usize, cols: usize) {
        self.main = self.main.recut(rows, cols);
        self.alt = self.alt.recut(rows, cols);
        self.rows = rows;
        self.cols = cols;
        self.row = 0;
        self.col = 0;
        self.wrap = false;
    }

    /// The buffer the model paints into.
    fn buffer(&mut self) -> &mut Buffer {
        if self.in_alt {
            &mut self.alt
        } else {
            &mut self.main
        }
    }

    fn shown(&self) -> &Buffer {
        if self.in_alt { &self.alt } else { &self.main }
    }

    /// The shown buffer's non-empty lines, top to bottom.
    pub(super) fn text(&self) -> String {
        self.shown().text()
    }

    /// One row exactly as the terminal shows it, full width and
    /// untrimmed - the alignment assertions read this (text()
    /// trims and joins, losing the columns). Test-facing; the
    /// runtime never reads it.
    pub(super) fn row(&self, row: usize) -> String {
        let buffer = self.shown();
        buffer.cells[row * buffer.cols..(row + 1) * buffer.cols]
            .iter()
            .collect()
    }

    fn goto(&mut self, row: usize, col: usize) {
        self.wrap = false;
        if row >= self.rows || col >= self.cols {
            self.out_of_bounds = true;
        }
        self.row = row.min(self.rows - 1);
        self.col = col.min(self.cols - 1);
    }

    /// The next row, scrolling the shown buffer on the last row.
    fn line_feed(&mut self) {
        if self.row + 1 >= self.rows {
            self.buffer().scroll_up();
        } else {
            self.row += 1;
        }
    }

    fn put(&mut self, ch: char) {
        if self.wrap {
            self.wrap = false;
            self.col = 0;
            self.line_feed();
        }
        let at = self.row * self.cols + self.col;
        self.buffer().cells[at] = ch;
        if self.col + 1 >= self.cols {
            self.wrap = true;
        } else {
            self.col += 1;
        }
    }

    /// Feed the byte stream; an incomplete escape at the tail
    /// waits for its rest.
    pub(super) fn feed(&mut self, bytes: &[u8]) {
        self.pending.extend_from_slice(bytes);
        let buf = std::mem::take(&mut self.pending);
        let mut i = 0;
        while i < buf.len() {
            if buf[i] != 0x1b {
                let Some((ch, len)) = char_at(&buf, i) else {
                    break;
                };
                match ch {
                    '\r' => {
                        self.col = 0;
                        self.wrap = false;
                    }
                    '\n' => self.line_feed(),
                    ch if ch.is_control() => {}
                    _ => self.put(ch),
                }
                i += len;
                continue;
            }
            let Some(next) = buf.get(i + 1) else {
                break;
            };
            if *next != b'[' {
                i += 2;
                continue;
            }
            let Some(end) = (i + 2..buf.len()).find(|j| (0x40..=0x7e).contains(&buf[*j])) else {
                break;
            };
            self.csi(&buf[i + 2..end], buf[end]);
            i = end + 1;
        }
        self.pending = buf[i..].to_vec();
    }

    fn csi(&mut self, params: &[u8], final_byte: u8) {
        self.wrap = false;
        let text = String::from_utf8_lossy(params).into_owned();
        if text.starts_with('?') {
            // The strict model: 1049h switches, it never clears;
            // the cursor it leaves behind is the restore's home.
            if final_byte == b'h' && &text[1..] == "1049" {
                self.saved = Some((self.row, self.col));
                self.in_alt = true;
                self.goto(0, 0);
            } else if final_byte == b'l' && &text[1..] == "1049" {
                self.in_alt = false;
                self.goto(0, 0);
                if let Some((row, col)) = self.saved.take() {
                    self.row = row;
                    self.col = col;
                }
            }
            return;
        }
        let numbers: Vec<Option<usize>> = if text.is_empty() {
            Vec::new()
        } else {
            text.split(';').map(|n| n.parse().ok()).collect()
        };
        let arg = |k: usize, default: usize| {
            numbers
                .get(k)
                .and_then(|n| *n)
                .filter(|n| *n > 0)
                .unwrap_or(default)
        };
        let mode = numbers.first().and_then(|n| *n).unwrap_or(0);
        match final_byte {
            b'H' | b'f' => self.goto(arg(0, 1) - 1, arg(1, 1) - 1),
            b'A' => self.goto(self.row.saturating_sub(arg(0, 1)), self.col),
            b'B' => self.goto(self.row + arg(0, 1), self.col),
            b'C' => self.goto(self.row, self.col + arg(0, 1)),
            b'D' => self.goto(self.row, self.col.saturating_sub(arg(0, 1))),
            b'J' => match mode {
                2 | 3 => self.buffer().clear(),
                0 => {
                    // From the cursor to the end of the screen.
                    let from = self.row * self.cols + self.col;
                    self.buffer().cells[from..].fill(' ');
                }
                _ => {}
            },
            b'K' => {
                let erased = match mode {
                    1 => 0..(self.col + 1).min(self.cols),
                    2 => 0..self.cols,
                    _ => self.col..self.cols,
                };
                let row = self.row * self.cols;
                self.buffer().cells[row..][erased].fill(' ');
            }
            _ => {}
        }
    }
}

/// The char at `buf[i]`, with its utf-8 length; None when its
/// bytes are not all there yet (an incomplete tail). A stray byte
/// that is no char of its own is taken as one replacement cell.
fn char_at(buf: &[u8], i: usize) -> Option<(char, usize)> {
    let len = match buf[i] {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => return Some((char::REPLACEMENT_CHARACTER, 1)),
    };
    let bytes = buf.get(i..i + len)?;
    match std::str::from_utf8(bytes).ok() {
        Some(text) => text.chars().next().map(|ch| (ch, len)),
        None => Some((char::REPLACEMENT_CHARACTER, 1)),
    }
}

/// True when `needle` rides somewhere in `bytes`.
pub(super) fn has(bytes: &[u8], needle: &[u8]) -> bool {
    find(bytes, needle).is_some()
}

/// The offset of the first `needle` in `bytes`.
pub(super) fn find(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes.windows(needle.len()).position(|w| w == needle)
}

/// The largest (row, col) the cursor addresses in `bytes` - the
/// proof a repaint reached every row, and never past the screen.
pub(super) fn widest_jump(bytes: &[u8]) -> (usize, usize) {
    fn number(bytes: &[u8], at: &mut usize) -> usize {
        let mut value = 0;
        while *at < bytes.len() && bytes[*at].is_ascii_digit() {
            value = value * 10 + usize::from(bytes[*at] - b'0');
            *at += 1;
        }
        value
    }
    let mut widest = (0, 0);
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == 0x1b && bytes[i + 1] == b'[' {
            let mut at = i + 2;
            let row = number(bytes, &mut at);
            if at < bytes.len() && bytes[at] == b';' {
                at += 1;
                let col = number(bytes, &mut at);
                if at < bytes.len() && bytes[at] == b'H' {
                    widest = (widest.0.max(row), widest.1.max(col));
                }
            }
            i = at;
        } else {
            i += 1;
        }
    }
    widest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The model lands text where the cursor addresses say: the
    /// alternate switch never clears, 2J does, and a wrap moves
    /// to the next row.
    #[test]
    fn the_model_tracks_the_screen_it_is_fed() {
        let mut s = Screen::new(3, 10);
        // Home, then the text (the H of the address is the CSI's
        // final byte - the text that follows it is plain).
        s.feed(b"\x1b[?1049h\x1b[HSTALE\x1b[?1049l$ ");
        assert_eq!(s.text(), "$", "the alternate text is not the main screen's");
        s.feed(b"\x1b[?1049h");
        assert!(
            s.text().contains("STALE"),
            "1049h keeps the stale alternate text"
        );
        s.feed(b"\x1b[2J\x1b[H");
        assert_eq!(s.text(), "", "2J clears the alternate screen");
        s.feed(b"0123456789ABC");
        assert_eq!(s.shown().line(0), "0123456789");
        assert_eq!(s.shown().line(1), "ABC", "the wrap paints on the next row");
        assert!(!s.out_of_bounds);
    }

    /// An address past the screen is counted, never painted.
    #[test]
    fn an_address_past_the_screen_is_counted() {
        let mut s = Screen::new(4, 8);
        s.feed(b"\x1b[2;3HX\x1b[9;9HY\x1b[1;99HZ");
        assert!(s.out_of_bounds, "row 9 and column 99 are past 4x8");
        assert!(s.text().contains("X"), "the in-bounds address paints");
        assert_eq!(find(b"\x1b[9;9H", b"9;9"), Some(2));
        assert!(has(b"abc", b"b") && !has(b"abc", b"d"));
    }

    /// The widest jump is read off the addresses, not the text.
    #[test]
    fn the_widest_jump_reads_the_addresses() {
        assert_eq!(widest_jump(b"\x1b[3;7Hx\x1b[12;2Hy"), (12, 7));
        assert_eq!(widest_jump(b"plain 9;9 text"), (0, 0));
    }
}
