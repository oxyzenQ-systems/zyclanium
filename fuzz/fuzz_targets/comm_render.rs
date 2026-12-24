// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Fuzz target: the comm renderer (night-masterzen-1).
//!
//! [`util::comm_to_display`] and [`util::comm_to_json_string`] are
//! the one gate between hostile text (a process name a local
//! process sets byte for byte via prctl - TASK_COMM_LEN bytes, any
//! value the kernel accepts) and the rendered row / the JSON lane.
//! The contracts, asserted on every input the fuzzer invents:
//!
//! 1. Display safety (the CWE-150 class): the output alphabet is
//!    printable ASCII, the space, and U+FFFD - nothing else. An
//!    escape sequence that reaches the terminal can forge the
//!    evidence stream zyclanium exists to report; a violation here
//!    is a fuzzer crash, libFuzzer saves the input, and CI fails.
//! 2. JSON safety: the json-string lane wraps in quotes, escapes
//!    the metacharacters and every control or non-ASCII byte as
//!    \\uXXXX, and never emits a raw control byte or a raw
//!    non-ASCII byte.
//!
//! The source is path-included, not copied (see fuzz/Cargo.toml for
//! the full rationale): the harness compiles the same bytes the
//! binary ships.

#![no_main]
// The harness view compiles the WHOLE included module while using a
// slice of it - the root crate uses the rest, so dead-code silence
// here is the honest posture.
#![allow(dead_code)]

#[path = "../../src/util/mod.rs"]
mod util_under_test;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // The display lane: arbitrary bytes in, the locked alphabet out.
    let display = util_under_test::comm_to_display(data);
    for ch in display.chars() {
        assert!(
            ch.is_ascii_graphic() || ch == ' ' || ch == '\u{fffd}',
            "display alphabet violation: {ch:?} (input {data:?})",
        );
    }

    // The JSON lane: wrapped in quotes, metacharacters escaped, and
    // no raw control or non-ASCII byte anywhere inside.
    let json = util_under_test::comm_to_json_string(data);
    assert!(
        json.starts_with('"') && json.ends_with('"') && json.len() >= 2,
        "json lane lost its quoting: {json:?} (input {data:?})",
    );
    for ch in json[1..json.len() - 1].chars() {
        assert!(
            ch == '\\' || ch.is_ascii_graphic() || ch == ' ',
            "json lane raw byte leak: {ch:?} (input {data:?})",
        );
    }
});
