// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Fuzz target: the JSON string escaper (night-masterzen-1).
//!
//! [`escape::escape`] is the one writer every string rides when it
//! enters a zyclanium JSON lane (status, doctor, the focused views,
//! the snapshot). Its contract,
//! asserted on every input the fuzzer invents:
//!
//! 1. The output is one JSON string literal: quoted at both ends,
//!    with every quote, backslash, and control byte escaped.
//! 2. The escaped output, fed back through a minimal un-escaper,
//!    roundtrips to the input (lossless for every UTF-8 input) -
//!    the evidence the JSON lane reports must be readable, not
//!    mangled.
//!
//! The source is path-included, not copied (see fuzz/Cargo.toml for
//! the full rationale): the harness compiles the same bytes the
//! binary ships (src/json/escape.rs, the pure core extracted for
//! exactly this law).

#![no_main]
// The harness view compiles the WHOLE included module while using a
// slice of it - the root crate uses the rest, so dead-code silence
// here is the honest posture.
#![allow(dead_code)]

#[path = "../../src/json/escape.rs"]
mod escape_under_test;

use libfuzzer_sys::fuzz_target;

/// The minimal un-escaper for the roundtrip property: understands
/// exactly the six escape forms `escape` can emit (\\", \\\\, \\n,
/// \\r, \\t, \\uXXXX). Anything else in the output is a contract
/// violation the harness reports.
fn unescape(input: &str) -> Option<String> {
    let inner = &input[1..input.len() - 1]; // strip the outer quotes
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'u' => {
                let hex: String = chars.by_ref().take(4).collect();
                let code = u32::from_str_radix(&hex, 16).ok()?;
                out.push(char::from_u32(code)?);
            }
            _ => return None,
        }
    }
    Some(out)
}

fuzz_target!(|data: &str| {
    let escaped = escape_under_test::escape(data);

    // Property 1: the literal shape (quoted, no raw control byte;
    // non-ASCII rides raw, which is valid JSON - the kernel-byte
    // lane never reaches the writer: it reads as UTF-8 text first).
    assert!(
        escaped.starts_with('"') && escaped.ends_with('"') && escaped.len() >= 2,
        "escape lost its quoting: {escaped:?} (input {data:?})",
    );
    for ch in escaped[1..escaped.len() - 1].chars() {
        assert!(
            !ch.is_control(),
            "escape leaked a raw control byte: {ch:?} (input {data:?})",
        );
    }

    // Property 2: lossless roundtrip through the minimal un-escaper.
    let round = unescape(&escaped)
        .unwrap_or_else(|| panic!("escape emitted an unknown escape form: {escaped:?}"));
    assert!(
        round == data,
        "escape roundtrip loss: {data:?} -> {escaped:?} -> {round:?}",
    );
});
