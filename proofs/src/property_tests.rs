// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The proptest tier (night-focus-1, the property lane of the
//! zejtron night-datapath-1 shape): exhaustion of the pure cores'
//! laws on stable - 4096 shrinkable cases per law per run, rootless
//! (the cores are pure functions; no root, no network, no kernel
//! surface). A red here is a real counterexample with a shrunk
//! witness.
//!
//! The laws pin the SECURITY-relevant contracts, not the happy
//! path: the comm sanitizer must never let an escape byte or a raw
//! JSON metacharacter cross from kernel data into a terminal or a
//! document, the bounded parser must accept exactly the range it
//! names, and the digest must always be the 64-hex BLAKE3 shape the
//! provenance depths pin.

use proptest::prelude::*;

use crate::{blake3_core, escape_core, util_core};

/// The exhaustion budget: 4096 cases per law per run (the owner's
/// night-focus-1 ask, the zejtron lane's own number).
const CASES: u32 = 4096;

fn config() -> ProptestConfig {
    ProptestConfig::with_cases(CASES)
}

/// The comm buffer a kernel hands back: up to TASK_COMM_LEN bytes,
/// any byte value (hostile or corrupted names included).
fn comm() -> impl Strategy<Value = Vec<u8>> {
    proptest::collection::vec(any::<u8>(), 0..=util_core::TASK_COMM_LEN)
}

// -- The comm sanitizer's display law --------------------------------------

proptest! {
    #![proptest_config(config())]

    /// Nothing that can carry a terminal escape ever reaches the
    /// display lane: every escape primitive is a C0/C1 control
    /// (still replaced by U+FFFD), every format/zero-width char
    /// (bidi controls, soft hyphen, interlinear marks) has display
    /// width 0 by the line layer's table (also replaced), and a
    /// VALID printable non-ASCII name (CJK, Cyrillic - the
    /// night-zyclanium-tui-fix requirement) renders as itself at
    /// its real width. The predicate is the width law: positive
    /// display width and no control bit, or the replacement mark.
    #[test]
    fn display_never_carries_an_escape_byte(bytes in comm()) {
        let out = util_core::comm_to_display(&bytes);
        for ch in out.chars() {
            assert!(
                ch == '\u{fffd}'
                    || (!ch.is_control() && !util_core::is_invisible(ch)),
                "the char {ch:?} is not display-safe: {out:?}"
            );
        }
    }

    /// The first NUL ends the string: nothing after it can affect
    /// the display (the kernel buffer's garbage tail stays garbage).
    #[test]
    fn display_cuts_at_the_first_nul(pre in comm(), post in comm()) {
        let mut buf = pre.clone();
        buf.push(0);
        buf.extend_from_slice(&post);
        assert_eq!(
            util_core::comm_to_display(&buf),
            util_core::comm_to_display(&pre)
        );
    }

    /// Printable ASCII is the identity: a clean comm renders as
    /// itself, byte for byte.
    #[test]
    fn display_keeps_printable_ascii(
        clean in proptest::collection::vec(0x20u8..=0x7e, 0..=util_core::TASK_COMM_LEN)
    ) {
        let want = String::from_utf8(clean.clone()).expect("printable ASCII is UTF-8");
        assert_eq!(util_core::comm_to_display(&clean), want);
    }
}

// -- The JSON writer's string law -------------------------------------------
//
// The binary's JSON lane reads a comm as UTF-8 text (/proc/<pid>/comm;
// bytes that are not UTF-8 never reach the writer) and every string
// rides `escape`. The laws below drive that exact gate with hostile
// input: the raw bytes read the way a lossy read hands them over.

proptest! {
    #![proptest_config(config())]

    /// The value between its quotes never carries a raw control
    /// character (C0, DEL, or the C1 escape class), a raw quote, or
    /// a stray backslash. A hostile name cannot break out of the
    /// JSON document or smuggle a terminal escape through it.
    #[test]
    fn json_value_never_carries_a_raw_metachar(bytes in comm()) {
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let out = escape_core::escape(&text);
        assert!(out.starts_with('"') && out.ends_with('"'), "the quotes: {out:?}");
        let inner = &out[1..out.len() - 1];
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            match ch {
                '"' => panic!("a raw quote rode the JSON value: {out:?}"),
                '\\' => match chars.next() {
                    Some('"' | '\\' | 'n' | 'r' | 't' | 'u') => {},
                    other => panic!("a stray backslash: {other:?} in {out:?}"),
                },
                ch if ch.is_control() => {
                    panic!("a raw control character {ch:?} rode the value: {out:?}")
                }
                _ => {}
            }
        }
    }

    /// Printable, metacharacter-free text is the identity between
    /// the quotes (the clean path a reader sees).
    #[test]
    fn json_keeps_clean_text(
        clean in proptest::collection::vec(
            (0x20u8..=0x7e).prop_filter("no metacharacters", |&b| b != b'"' && b != b'\\'),
            0..=util_core::TASK_COMM_LEN
        )
    ) {
        let want = String::from_utf8(clean).expect("printable ASCII is UTF-8");
        assert_eq!(escape_core::escape(&want), format!("\"{want}\""));
    }
}

// -- The bounded parser's law -----------------------------------------------

proptest! {
    #![proptest_config(config())]

    /// The parser is Ok EXACTLY inside the named range and names
    /// the flag and the range on every refusal.
    #[test]
    fn bounded_parser_is_ok_exactly_inside_the_range(
        v in any::<u64>(),
        min in any::<u64>(),
        span in 0u64..=64
    ) {
        let max = min.saturating_add(span);
        let got = util_core::parse_bounded(&v.to_string(), "--x", min, max);
        if v >= min && v <= max {
            assert_eq!(got, Ok(v), "a value inside {min}..={max} refused");
        } else {
            let err = got.expect_err("a value outside the range passed");
            assert!(err.contains("--x"), "the flag name: {err}");
            assert!(err.contains(&v.to_string()), "the value: {err}");
            assert!(err.contains(&format!("{min}..={max}")), "the range: {err}");
        }
    }

    /// Non-numeric input is refused by name, never parsed.
    #[test]
    fn bounded_parser_refuses_non_numbers(
        junk in "[^0-9]{0,16}"
    ) {
        let got = util_core::parse_bounded(&junk, "--x", 1, 30);
        assert!(got.is_err(), "the junk {junk:?} parsed");
        let err = got.unwrap_err();
        assert!(err.contains("--x") || junk.is_empty(), "the flag name: {err}");
    }
}

// -- The digest law ---------------------------------------------------------

proptest! {
    #![proptest_config(config())]

    /// The digest is always 64 lowercase hex characters and is
    /// deterministic call to call - the shape every provenance
    /// depth (the anchor, the self-hash, the object pin) writes.
    #[test]
    fn digest_is_always_64_deterministic_hex(bytes in proptest::collection::vec(any::<u8>(), 0..=128)) {
        let a = blake3_core::blake3_hex(&bytes);
        let b = blake3_core::blake3_hex(&bytes);
        assert_eq!(a, b, "the digest is not deterministic");
        assert_eq!(a.len(), 64, "the digest length: {a}");
        assert!(
            a.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
            "the digest carries a non-hex character: {a}"
        );
    }
}

/// The reference vectors (b3sum 1.8.7): the wired implementation is
/// the real BLAKE3, pinned at the fixed points the root crate's own
/// suite carries.
#[test]
fn the_reference_vectors_hold() {
    assert_eq!(
        blake3_core::blake3_hex(b""),
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    );
    assert_eq!(
        blake3_core::blake3_hex(b"abc"),
        "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
    );
}
