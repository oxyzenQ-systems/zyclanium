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
/// to the first NUL, then replace every control character (and
/// DEL) with U+FFFD REPLACEMENT CHARACTER. A comm is kernel data,
/// never trusted input: a hostile or corrupted name must not reach
/// the terminal as escape sequences (OSC 8 hyperlinks, CSI
/// rewrites). Non-UTF-8 bytes also become U+FFFD, lossless for
/// display, never for parsing.
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub fn comm_to_display(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes[..end]
        .iter()
        .map(|&b| {
            if b.is_ascii_control() || b == 0x7f {
                '\u{fffd}'
            } else {
                b as char
            }
        })
        .map(|c| {
            // multi-byte non-UTF-8 bytes read as Latin-1 above;
            // map anything outside printable ASCII to the
            // replacement character too (comm names in practice are
            // printable, but the contract does not assume it)
            if c.is_ascii_graphic() || c == b' ' as char {
                c
            } else {
                '\u{fffd}'
            }
        })
        .collect()
}

/// JSON-safe rendering of a comm: like [`comm_to_display`] but
/// escapes the JSON metacharacters (the writer's value discipline
/// lives in json/, this is the kernel-string arm of it).
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub fn comm_to_json_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let mut out = String::with_capacity(end + 2);
    out.push('"');
    for &b in &bytes[..end] {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x00..=0x1f | 0x7f => {
                // control characters never ride the value raw
                out.push_str(&format!("\\u{b:04x}"));
            }
            0x20..=0x7e => out.push(b as char),
            // non-ASCII bytes: escape rather than guess an encoding
            _ => out.push_str(&format!("\\u{b:04x}")),
        }
    }
    out.push('"');
    out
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

    #[test]
    fn json_string_escapes() {
        assert_eq!(comm_to_json_string(b"say \"hi\"\0"), "\"say \\\"hi\\\"\"");
        assert_eq!(comm_to_json_string(&[0x09, 0, 0, 0]), "\"\\u0009\"");
        assert_eq!(
            comm_to_json_string(&[0xc3, 0xa9, 0, 0]),
            "\"\\u00c3\\u00a9\""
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
