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
fn version_reports_the_architecture() {
    let out = run(&["-V"]);
    assert!(out.status.success(), "-V must succeed");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("zyclanium"),
        "the name must be lowercase zyclanium: {text}"
    );
    assert!(
        text.contains("oxyzenQ-77ADC"),
        "the architecture line must be present: {text}"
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
