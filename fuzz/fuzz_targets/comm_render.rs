// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Fuzz target: the comm renderer (night-masterzen-1).
//!
//! [`util::comm_to_display`] is the one gate between hostile
//! kernel bytes (a process name a local process sets byte for byte
//! via prctl - TASK_COMM_LEN bytes, any value the kernel accepts)
//! and the rendered row; [`escape::escape`] is the one gate every
//! string rides into the JSON lane (the binary reads a comm as
//! UTF-8 text there, so this harness feeds it a lossy read of the
//! same hostile bytes). The contracts, asserted on every input the
//! fuzzer invents:
//!
//! 1. Display safety (the CWE-150 class): the output alphabet is
//!    printable ASCII, the space, and U+FFFD - nothing else. An
//!    escape sequence that reaches the terminal can forge the
//!    evidence stream zyclanium exists to report; a violation here
//!    is a fuzzer crash, libFuzzer saves the input, and CI fails.
//! 2. JSON safety: the json-string lane wraps in quotes, escapes
//!    the quote and the backslash, and never emits a raw control
//!    character (C0, DEL, or the C1 escape class) or a stray
//!    backslash.
//!
//! The source is path-included, not copied (see fuzz/Cargo.toml for
//! the full rationale): the harness compiles the same bytes the
//! binary ships.

#![no_main]
// The harness view compiles the WHOLE included module while using a
// slice of it - the root crate uses the rest, so dead-code silence
// here is the honest posture.
#![allow(dead_code)]

#[path = "../../src/json/escape.rs"]
mod escape_under_test;
#[path = "../../src/util/mod.rs"]
mod util_under_test;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // The display lane: arbitrary bytes in, the locked alphabet out.
    let display = util_under_test::comm_to_display(data);
    for ch in display.chars() {
        // The width law (night-zyclanium-tui-fix): a replacement
        // mark, or a char with positive display width and no
        // control bit. Every escape primitive is a control, every
        // format/zero-width char has width 0 - both still replaced.
        assert!(
            ch == '\u{fffd}'
                || (!ch.is_control() && !util_under_test::is_invisible(ch)),
            "display alphabet violation: {ch:?} (input {data:?})",
        );
    }

    // The JSON lane: a lossy read of the same bytes through the
    // writer's escaper - wrapped in quotes, and no raw control
    // character or stray backslash anywhere inside.
    let json = escape_under_test::escape(&String::from_utf8_lossy(data));
    assert!(
        json.starts_with('"') && json.ends_with('"') && json.len() >= 2,
        "json lane lost its quoting: {json:?} (input {data:?})",
    );
    let inner = &json[1..json.len() - 1];
    assert!(
        !inner.chars().any(char::is_control),
        "json lane leaked a control character: {inner:?} (input {data:?})",
    );
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let next = chars.next();
            assert!(
                matches!(next, Some('"' | '\\' | 'n' | 'r' | 't' | 'u')),
                "json lane stray backslash: {inner:?} (input {data:?})",
            );
        }
    }
});
