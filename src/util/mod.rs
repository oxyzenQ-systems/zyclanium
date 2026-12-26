// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Shared helpers: the comm-bytes sanitizer (every kernel string
//! that crosses into the terminal goes through it) and bounded
//! integer parsing for CLI values.

/// TASK_COMM_LEN: the kernel's own comm buffer size (documented
/// contract; the record type in ebpf/event.rs carries the sized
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
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub fn comm_to_display(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end])
        .chars()
        .map(|c| {
            if c.is_control() || c == '\u{7f}' {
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
