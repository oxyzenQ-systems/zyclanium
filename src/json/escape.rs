// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The JSON string escaper: the pure core of the hand-rolled JSON
//! writer (no serde, no serde_json - the supply-chain law). This
//! file is std-only and crate-import-free ON PURPOSE: the fuzz lane
//! path-includes these exact bytes (fuzz/fuzz_targets/json_escape.rs),
//! so a guarantee the fuzzer proves is a guarantee the binary ships.

/// Escape a string for a JSON value position.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // The terminal-safety control set: C0 (U+0000..U+001F),
            // DEL (U+007F), and ALL of C1 (U+0080..U+009F - the
            // single-byte CSI/OSC class, the sharpest end of the
            // CWE-150 stick). Every other character rides raw (valid
            // UTF-8 is valid JSON); the kernel-byte display lane
            // has its own gate (util::comm_to_display). The fuzz
            // lane agrees. Found by the
            // fuzz lane, night-masterzen-1: first `|\t\x7f"\t"\t|`
            // leaked DEL raw (the < 0x20 arm missed it), then
            // `\t\u{9b}` leaked C1 CSI raw (the same arm missed
            // the 8-bit controls entirely).
            c if ('\u{0}'..='\u{1f}').contains(&c) || ('\u{7f}'..='\u{9f}').contains(&c) => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_is_exact() {
        assert_eq!(escape("plain"), "\"plain\"");
        assert_eq!(escape("a\"b"), "\"a\\\"b\"");
        assert_eq!(escape("a\\b"), "\"a\\\\b\"");
        assert_eq!(escape("a\nb"), "\"a\\nb\"");
        assert_eq!(escape("a\tb"), "\"a\\tb\"");
        assert_eq!(escape("\u{0001}"), "\"\\u0001\"");
        // the fuzz finding pinned as a unit test (night-masterzen-1):
        // DEL never rides raw
        assert_eq!(escape("\u{7f}"), "\"\\u007f\"");
        assert_eq!(
            escape("|\t\u{7f}\"\t\"\t|"),
            "\"|\\t\\u007f\\\"\\t\\\"\\t|\""
        );
        // the second fuzz finding pinned (C1 controls: single-byte
        // CSI is U+009B)
        assert_eq!(escape("\t\u{9b}"), "\"\\t\\u009b\"");
        assert_eq!(escape("\u{80}\u{9f}"), "\"\\u0080\\u009f\"");
    }
}
