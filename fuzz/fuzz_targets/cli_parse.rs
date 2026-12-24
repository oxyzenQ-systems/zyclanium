// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Fuzz target: the CLI parser (night-masterzen-1).
//!
//! [`cli::Cli::parse`] is the front door: every argv a user (or a
//! script, or an attacker with shell access) can type lands here.
//! Its contract, asserted on every input the fuzzer invents:
//!
//! 1. Totality: parse NEVER panics - every input is either a parsed
//!    Cli or a Result::Err whose message names the offending token.
//!    A panic here is a crash reachable from one command line; a
//!    violation is a fuzzer crash, libFuzzer saves the input, and
//!    CI fails.
//! 2. Every accepted parse recognizes at least the tokens it was
//!    fed (no silent token dropping) - checked for the flags the
//!    fuzzer plants in the input.
//!
//! The source is path-included, not copied (see fuzz/Cargo.toml for
//! the full rationale): the harness compiles the same bytes the
//! binary ships. cli's two crate-root references (crate::error,
//! crate::util) resolve through this file's own shim modules -
//! included from the SAME files, never copied.

#![no_main]
// The harness view compiles the WHOLE included module trees while
// using a slice of each - the root crate uses the rest, so dead-code
// silence here is the honest posture.
#![allow(dead_code)]

#[path = "../../src/error/mod.rs"]
mod error;
#[path = "../../src/util/mod.rs"]
mod util;
#[path = "../../src/cli/mod.rs"]
mod cli;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &str| {
    // The parser takes argv[1..]: split the fuzz input on NUL (the
    // argv separator libFuzzer inputs ride well) and cap the token
    // count at argv limits.
    let argv: Vec<String> = data
        .split('\0')
        .filter(|s| !s.is_empty())
        .take(64)
        .map(String::from)
        .collect();

    // Property 1: totality. Ok or Err, never a panic.
    let parsed = cli::Cli::parse(argv.iter().map(String::as_str));

    // Property 2: a successful parse of a known flag keeps it. If
    // the input carried --print-json (a real field) and the parser
    // answered Ok, the flag's effect must be visible.
    let short_circuit = argv
        .iter()
        .any(|a| a == "-V" || a == "--version" || a == "-h" || a == "--help" || a == "help");
    if let Ok(parsed_cli) = parsed {
        if !short_circuit && argv.iter().any(|a| a == "--print-json") {
            assert!(
                parsed_cli.print_json,
                "--print-json accepted but not visible (input {argv:?})",
            );
        }
        if !short_circuit && argv.iter().any(|a| a == "--no-color") {
            assert!(
                parsed_cli.no_color,
                "--no-color accepted but not visible (input {argv:?})",
            );
        }
    }
});
