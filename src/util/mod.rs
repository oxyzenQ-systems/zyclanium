// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Shared helpers: the comm-bytes sanitizer (every kernel string
//! that crosses into the terminal goes through it) and bounded
//! integer parsing for CLI values.

/// TASK_COMM_LEN: the kernel's own comm buffer size (documented
/// contract; the record type in src/ebpf/event.rs carries the sized
/// field, tests assert the pair).
#[allow(dead_code)]
pub const TASK_COMM_LEN: usize = 16;

/// Render a kernel comm buffer as a display string: take bytes up
/// to the first NUL, decode as UTF-8 (lossy: a truncated or
/// invalid byte becomes U+FFFD), and replace every control
/// character (and DEL) with U+FFFD. A comm is kernel data, never
/// trusted input: a hostile or corrupted name must not reach the
/// terminal as escape sequences (OSC 8 hyperlinks, CSI rewrites) -
/// but a VALID non-ASCII name (CJK, Cyrillic, accented latin)
/// renders as itself, at its real display width (the line layer's
/// job), not as a row of replacement marks.
/// The well-known zero-width/format blocks (soft hyphen, Arabic
/// letter mark, Mongolian vowel separator, bidi embedding and
/// isolate controls, word joiners, interlinear annotations, the
/// tag block): invisible payload a hostile comm could hide, never
/// display. They render as U+FFFD, and the line layer's width
/// table also carries them (the width law rejects them twice).
const INVISIBLE: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x061C, 0x061C),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
    (0xE0100, 0xE01EF),
];

/// True when the char is one of the zero-width/format blocks (the
/// hidden-payload set - see INVISIBLE). The display law's second
/// arm: the proofs and the fuzz net read this same check.
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub fn is_invisible(c: char) -> bool {
    INVISIBLE
        .iter()
        .any(|&(lo, hi)| (c as u32) >= lo && (c as u32) <= hi)
}

#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub fn comm_to_display(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end])
        .chars()
        .map(|c| {
            if c.is_control() || c == '\u{7f}' || is_invisible(c) {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}

/// Render arbitrary text for the terminal (night-oQs-1): every
/// control character (C0, DEL and the C1 block through
/// `char::is_control`) and every invisible format character becomes
/// U+FFFD; everything else rides as itself. The terminal gate for
/// the strings that are not kernel comm - a usage error quoting
/// argv, a cgroup path read from the cgroupfs - so an escape
/// sequence riding untrusted input reaches the terminal as
/// replacement marks, never as a terminal command.
pub fn terminal_safe(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || is_invisible(c) {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}

/// Parse a bounded integer CLI value (`1..=max`, inclusive). The
/// error names the flag, the value, and the legal range.
pub fn parse_bounded(value: &str, flag: &str, min: u64, max: u64) -> Result<u64, String> {
    let parsed: u64 = value
        .parse()
        .map_err(|_| format!("{flag}: '{value}' is not a number"))?;
    if parsed < min || parsed > max {
        return Err(format!("{flag}: {parsed} is out of range {min}..={max}"));
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;
    // NON_LATIN_FIXTURE: the comm boundary must pass UTF-8 names through untouched - CJK and Cyrillic comm names ride its fixtures

    #[test]
    fn comm_nul_terminates() {
        assert_eq!(comm_to_display(b"systemd\0\0\0\0\0\0\0\0\0"), "systemd");
    }

    #[test]
    fn comm_control_chars_are_replaced() {
        let mut raw = [
            b'a', 0x1b, b']', b'0', b';', 0x07, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        assert_eq!(comm_to_display(&raw), "a\u{fffd}]0;\u{fffd}");
        raw[0] = 0x7f;
        assert_eq!(comm_to_display(&raw), "\u{fffd}\u{fffd}]0;\u{fffd}");
    }

    #[test]
    fn comm_non_ascii_is_replaced() {
        assert_eq!(
            comm_to_display(&[0xff, 0xfe, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
            "\u{fffd}\u{fffd}"
        );
    }

    /// Valid UTF-8 names render as themselves (the display-width
    /// layer sizes their cells); only the hostile bytes become
    /// replacement marks.
    /// The invisible-format set (soft hyphen, bidi controls,
    /// interlinear annotations) renders as replacement marks, not
    /// as invisible payload; U+00A0 renders as itself (a
    /// space-like glyph carries no escape).
    #[test]
    fn comm_format_chars_are_replaced() {
        assert_eq!(comm_to_display("a\u{00ad}b".as_bytes()), "a\u{fffd}b");
        assert_eq!(comm_to_display("a\u{202e}b".as_bytes()), "a\u{fffd}b");
        assert_eq!(comm_to_display("a\u{00a0}b".as_bytes()), "a\u{00a0}b");
    }

    #[test]
    fn comm_utf8_names_survive() {
        assert_eq!(comm_to_display("中文程序".as_bytes()), "中文程序");
        assert_eq!(comm_to_display("приложение\0".as_bytes()), "приложение");
        assert_eq!(
            comm_to_display(b"a\xe4\xb8\xad\x1b[2J"),
            "a\u{4e2d}\u{fffd}[2J",
            "a valid CJK glyph rides, the ESC does not"
        );
    }

    /// The terminal gate for non-comm text: an OSC-52 clipboard
    /// rewrite, a clear-screen sequence, a DEL and a C1 CSI riding
    /// a usage error all become replacement marks, while the
    /// printable text around them survives untouched.
    #[test]
    fn terminal_safe_strips_every_control() {
        let hostile = "\u{1b}]52;p;SGVsbG8=\u{7}";
        assert_eq!(
            terminal_safe(&format!("--realtime: '{hostile}' is not a number")),
            "--realtime: '\u{fffd}]52;p;SGVsbG8=\u{fffd}' is not a number"
        );
        assert_eq!(terminal_safe("\u{1b}[2Jx"), "\u{fffd}[2Jx");
        assert_eq!(terminal_safe("a\u{7f}b\u{9b}c"), "a\u{fffd}b\u{fffd}c");
        assert_eq!(terminal_safe("plain text 123"), "plain text 123");
        assert_eq!(terminal_safe("cgroup \u{202e}x/y"), "cgroup \u{fffd}x/y");
    }

    #[test]
    fn bounded_parser_names_the_range() {
        assert_eq!(parse_bounded("5", "--realtime", 1, 30), Ok(5));
        assert_eq!(
            parse_bounded("0", "--realtime", 1, 30),
            Err("--realtime: 0 is out of range 1..=30".to_string())
        );
        assert_eq!(
            parse_bounded("31", "--realtime", 1, 30),
            Err("--realtime: 31 is out of range 1..=30".to_string())
        );
        assert!(parse_bounded("x", "--depth", 1, 6).is_err());
    }
}

/// The SI byte size: KB = 1e3, MB = 1e6, GB = 1e9, TB = 1e12,
/// PB = 1e15 (the SI units law for EVERY size zyclanium renders -
/// the header decks, the RSS columns, the byte rates; one decimal
/// past the base unit, exact digits below a kilo). The ladder
/// reaches the petabyte so a memory total on the largest hosts
/// never prints as a four-digit terabyte.
pub(crate) fn fmt_si_bytes(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e15 {
        format!("{:.1}PB", b / 1e15)
    } else if b >= 1e12 {
        format!("{:.1}TB", b / 1e12)
    } else if b >= 1e9 {
        format!("{:.1}GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1}MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.1}KB", b / 1e3)
    } else {
        format!("{bytes}B")
    }
}

/// The SI count rate: K = 1e3, M = 1e6, G = 1e9 (pages/s and
/// friends; one decimal past the base, exact digits below a kilo).
pub(crate) fn fmt_si_count(n: f64) -> String {
    if n >= 1e9 {
        format!("{:.1}G", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.1}M", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.1}K", n / 1e3)
    } else {
        format!("{}", n as u64)
    }
}

#[cfg(test)]
mod si_tests {
    use super::*;

    /// The SI byte formatter: KB = 1e3, MB = 1e6, GB = 1e9,
    /// TB = 1e12, PB = 1e15 (the one units law for every size the
    /// TUI and the rates render - the RSS columns included).
    #[test]
    fn fmt_si_bytes_uses_the_si_ladder() {
        assert_eq!(fmt_si_bytes(512), "512B");
        assert_eq!(fmt_si_bytes(999), "999B");
        assert_eq!(fmt_si_bytes(1_000), "1.0KB");
        assert_eq!(fmt_si_bytes(1_500), "1.5KB");
        assert_eq!(fmt_si_bytes(3_400_000), "3.4MB");
        assert_eq!(fmt_si_bytes(2_300_000_000), "2.3GB");
        assert_eq!(fmt_si_bytes(2_300_000_000_000), "2.3TB");
        assert_eq!(fmt_si_bytes(2_300_000_000_000_000), "2.3PB");
        // Every rung's widest cell fits the eight-cell RSS column.
        for bytes in [
            999_u64,
            999_999,
            999_999_999,
            999_999_999_999,
            999_999_999_999_999,
        ] {
            assert!(
                fmt_si_bytes(bytes).len() <= 8,
                "{bytes}: {}",
                fmt_si_bytes(bytes)
            );
        }
    }

    /// The SI count formatter for the pages/s rate.
    #[test]
    fn fmt_si_count_uses_the_si_ladder() {
        assert_eq!(fmt_si_count(123.0), "123");
        assert_eq!(fmt_si_count(1_234.0), "1.2K");
        assert_eq!(fmt_si_count(1_200_000.0), "1.2M");
    }
}
