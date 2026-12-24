// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The CLI battery: drives the BUILT binary rootless through the
//! surfaces that must answer without root and without a planted
//! tap. Runtime-dependent lanes (attach/detach) belong to the
//! supermassive harness on a real host; this battery is
//! environment-honest.

use std::process::{Command, Output};

/// The built binary under test (the debug build the test tree
/// rides). Falls back to compiling nothing: if the binary is
/// missing the test says so instead of passing silently.
fn binary() -> Command {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let path = std::path::Path::new(&manifest).join("target/debug/zyclanium");
    assert!(
        path.is_file(),
        "the built binary is missing at {}",
        path.display()
    );
    let mut c = Command::new(path);
    c.env_remove("ZYCLANIUM_COLOR");
    c
}

fn run(args: &[&str]) -> Output {
    binary()
        .args(args)
        .output()
        .expect("the binary must be launchable")
}

#[test]
fn version_reports_the_estate_contract() {
    let out = run(&["-V"]);
    assert!(out.status.success(), "-V must succeed");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.starts_with("zyclanium: v"),
        "the estate header shape (name, colon, v-prefixed version): {text}"
    );
    assert!(
        text.contains("Build: local-"),
        "the canonical build label must be present: {text}"
    );
    assert!(
        text.contains("Signature: Pure eBPF builtin") || text.contains("Signature: eBPF dormant"),
        "the Signature line's honest two states (full lane claims the builtin; a \
         dormant build refuses the claim): {text}"
    );
    assert!(
        text.contains("Depth-matrix: fp="),
        "the depth-matrix status line must be present: {text}"
    );
    assert!(
        text.contains("Copyright (c) 2025-2026 rezky_nightky (oxyzenQ)"),
        "the materialized Copyright line must be present: {text}"
    );
    // The pipe receives plain bytes: no escape sequences in -V output.
    assert!(
        !text.contains('\x1b'),
        "piped -V must render zero escape bytes: {text:?}"
    );
}

#[test]
fn help_answers() {
    let out = run(&["--help"]);
    assert!(out.status.success(), "--help must succeed");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("attach"), "help must name attach: {text}");
}

#[test]
fn unknown_flag_fails_loud() {
    let out = run(&["--definitely-not-a-flag"]);
    assert!(!out.status.success(), "an unknown flag must fail non-zero");
}

/// --reset-terminal is the rescue surface: it must answer the
/// pipes (no tty) with exit 0 and the two ANSI layers on stdout —
/// never a fall-through to the default run's event-stream error
/// (the bug this test pins), never a refusal. Under the pipes the
/// tty-gated external layers (stty/reset/tput) self-skip, so the
/// run is also fast and side-effect-free.
#[test]
fn reset_terminal_answers_without_a_tap_or_tty() {
    let out = run(&["--reset-terminal"]);
    assert!(
        out.status.success(),
        "--reset-terminal must succeed with no tap planted and no tty: {:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("\x1b[?25h"),
        "layer 1 (restore: cursor show) must be on stdout: {stdout:?}"
    );
    assert!(
        stdout.contains("\x1b[H\x1b[2J\x1b[3J\x1b[H"),
        "layer 2 (reset: clear + scrollback purge) must be on stdout: {stdout:?}"
    );
    // the emergency lane prints NOTHING after the layers (the
    // clean screen is the message) — the sequences are the entire
    // output, so the last byte is the final SGR reset.
    assert!(
        stdout.ends_with("\x1b[0m"),
        "nothing may trail the layers: {stdout:?}"
    );
}
