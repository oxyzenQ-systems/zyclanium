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

/// The published-hash witness over real bytes (the tamper detection a
/// bare fingerprint cannot give): a one-byte flip of the image is
/// invisible while no hash is expected, and the moment the published
/// hash is named the flipped copy answers TAMPERED with D3 named,
/// exit 1. The pristine image against its own hash keeps D3 green;
/// against a foreign hash it is refused too.
#[test]
fn sig_expect_b3_refuses_a_flipped_byte() {
    use std::os::unix::fs::PermissionsExt;
    let text = String::from_utf8_lossy(&run(&["sig", "--print-json"]).stdout).to_string();
    let (_, start) = text
        .split_once("\"binary_self_hash\":\"")
        .expect("the JSON lane names the self-hash");
    let pristine = start[..64].to_string();
    assert!(
        pristine.bytes().all(|b| b.is_ascii_hexdigit()),
        "{pristine}"
    );

    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let root = std::path::Path::new(&manifest);
    let mut tampered = std::fs::read(root.join("target/debug/zyclanium")).unwrap();
    let last = tampered.len() - 1;
    tampered[last] ^= 0x01;
    let dir = std::env::temp_dir().join(format!("zyclanium-expect-b3-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let flipped = dir.join("zyclanium");
    std::fs::write(&flipped, &tampered).unwrap();
    std::fs::set_permissions(&flipped, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run_flipped = |args: &[&str]| Command::new(&flipped).args(args).output().unwrap();

    let out = run_flipped(&["sig", "--expect-b3", &pristine]);
    let report = String::from_utf8_lossy(&out.stdout).to_string();
    assert_eq!(out.status.code(), Some(1), "{report}");
    assert!(
        report.contains("TAMPERED (D3"),
        "D3 is the named depth: {report}"
    );
    // The documented limit: without an expectation the flipped image
    // only reports its (different) fingerprint - no verdict on it.
    let bare = String::from_utf8_lossy(&run_flipped(&["sig"]).stdout).to_string();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        !bare.contains(&format!("b3:{pristine}")),
        "the flipped image hashes differently: {bare}"
    );
    assert!(!bare.contains("TAMPERED (D3"), "{bare}");

    let out = run(&["sig", "--expect-b3", &pristine]);
    let report = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(report.contains("= the published hash"), "{report}");
    let out = run(&["sig", "--expect-b3", &"00".repeat(32)]);
    let report = String::from_utf8_lossy(&out.stdout).to_string();
    assert_eq!(out.status.code(), Some(1), "{report}");
    assert!(report.contains("TAMPERED (D3"), "{report}");
    // The flag rides sig alone, and the value must be a digest.
    assert_eq!(
        run(&["status", "--expect-b3", &pristine]).status.code(),
        Some(2)
    );
    assert_eq!(run(&["sig", "--expect-b3", "abc"]).status.code(), Some(2));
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

/// The JSON lane's rootless surfaces (ZX22): status, doctor, and
/// a refusal each put exactly one JSON object on stdout that a
/// strict parser accepts, with every object key sorted (the
/// writer's deterministic-bytes law). Python's `json` is the
/// independent parser (never our own reader judging itself); a
/// host without python3 skips the parse and keeps the shape pins.
/// The independent parser's program: one line, one object, every
/// object key sorted at every depth. (Built from explicit lines:
/// a Rust `\`-continuation eats the next line's indentation, and
/// Python's blocks live on it.)
const STRICT_JSON_PROBE: &str = concat!(
    "import json,sys\n",
    "def sorted_keys(v):\n",
    "    if isinstance(v, dict):\n",
    "        keys = list(v.keys())\n",
    "        assert keys == sorted(keys), keys\n",
    "        return all(sorted_keys(x) for x in v.values())\n",
    "    if isinstance(v, list):\n",
    "        return all(sorted_keys(x) for x in v)\n",
    "    return True\n",
    "text = sys.stdin.read()\n",
    "assert text.count('\\n') == 1 and text.endswith('\\n'), 'not one line'\n",
    "assert sorted_keys(json.loads(text)), 'keys unsorted'\n",
);

fn parses_strictly(text: &str) -> bool {
    let Ok(mut child) = std::process::Command::new("python3")
        .args(["-c", STRICT_JSON_PROBE])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return true; // no python3 on this host: not a parse failure
    };
    use std::io::Write;
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(text.as_bytes())
        .expect("write stdin");
    child.wait().expect("wait").success()
}

#[test]
fn the_json_lane_is_one_sorted_object_per_surface() {
    // status: detached here (no tap, no root) - still a JSON object.
    let out = run(&["status", "--print-json"]);
    assert!(out.status.success());
    let status = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(status.starts_with("{\"status\":{"), "{status}");
    assert!(parses_strictly(&status), "status JSON: {status}");

    // doctor: the verdicts array and the build block.
    let out = run(&["--print-json", "doctor"]);
    let doctor = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(doctor.contains("\"verdicts\":[{"), "{doctor}");
    assert!(parses_strictly(&doctor), "doctor JSON: {doctor}");

    // a refusal under --print-json: JSON on stdout (never a prose
    // line a parser could choke on), the error's exit code kept.
    let out = run(&["show-process", "4000000", "--print-json"]);
    assert_eq!(out.status.code(), Some(1));
    let refusal = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        refusal.starts_with("{\"error\":{\"exit_code\":1,"),
        "{refusal}"
    );
    assert!(
        out.stderr.is_empty(),
        "the JSON lane keeps stderr clean under a pipe"
    );
    assert!(parses_strictly(&refusal), "refusal JSON: {refusal}");

    // the same refusal without the flag stays the prose line on
    // stderr - the human lane is unchanged.
    let out = run(&["show-process", "4000000"]);
    assert!(out.stdout.is_empty());
    assert!(!out.stderr.is_empty());
}

/// The cgroup v2 listing (ZX24) is filesystem reads only: it must
/// answer the same way in a dormant build as in the full one. The
/// host decides the verdict, never the lane: a cgroup v2 host
/// lists its tree (table and JSON agree), any other host is
/// refused by name. Neither answer may mention the dormant lane.
#[test]
fn the_cgroup_listing_needs_no_ebpf_lane() {
    let out = run(&["list-available-cgroups"]);
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    let both = format!("{text}{err}");
    assert!(
        !both.contains("dormant"),
        "the listing never blames the lane: {both}"
    );
    if out.status.code() == Some(1) {
        assert!(
            both.contains("no cgroup v2 hierarchy is mounted"),
            "the refusal names the reason: {both}"
        );
        return;
    }
    assert_eq!(out.status.code(), Some(0), "{both}");
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("ID                 PROCS  PATH"));
    let rows: Vec<&str> = lines.collect();
    assert!(rows.len() >= 2, "root plus at least one child: {text}");
    for row in &rows {
        let id: u64 = row
            .split_whitespace()
            .next()
            .and_then(|t| t.parse().ok())
            .unwrap_or_else(|| panic!("a row starts with a numeric id: {row}"));
        assert!(id > 0);
    }
    assert!(
        rows.iter().any(|r| r.ends_with(" /")),
        "the root is `/`: {text}"
    );
    let procs_of = |path: &str| -> usize {
        rows.iter()
            .find(|r| r.ends_with(&format!(" {path}")))
            .and_then(|r| r.split_whitespace().nth(1))
            .and_then(|t| t.parse().ok())
            .unwrap_or_else(|| panic!("a procs count for {path}: {text}"))
    };
    let kernel = std::fs::read_to_string("/sys/fs/cgroup/cgroup.procs")
        .map(|body| body.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    assert_eq!(
        procs_of("/"),
        kernel,
        "the root's proc count is the kernel's"
    );

    // The JSON lane carries the same tree, strictly sorted.
    let out = run(&["list-available-cgroups", "--print-json"]);
    assert_eq!(out.status.code(), Some(0));
    let json = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        json.starts_with("{\"cgroups\":{\"cgroups\":[{\"cgroup_id\":"),
        "{json}"
    );
    assert!(parses_strictly(&json), "listing JSON: {json}");
    assert!(out.stderr.is_empty(), "stdout is the object alone");

    // A typo in the door word names the near miss, exit 2.
    let out = run(&["shw-process"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("did you mean 'show-process'?"),
        "the near-miss tip names the fix"
    );
}

/// The capability ladder in the BUILT binary (ZX23): `--help` is
/// the inked surface, so the bytes a pipe receives under each
/// environment name the ladder's verdict. Without a force promise
/// a piped stdout carries zero escape bytes whatever TERM and
/// COLORTERM say; NO_COLOR and CLICOLOR=0 silence even the
/// promise; the promise then renders the ONE paint - 24-bit RGB -
/// whatever the environment names (a 256-color TERM, a dumb TERM:
/// there is no cube rung and no classic rung to fall back to).
#[test]
fn the_color_ladder_in_the_built_binary() {
    let esc = "\x1b";
    /// One environment row: the variables, the label, the rung the
    /// bytes must show ("plain" = zero escapes).
    struct Row {
        envs: &'static [(&'static str, &'static str)],
        label: &'static str,
        rung: &'static str,
    }
    let cases: &[Row] = &[
        Row {
            envs: &[],
            label: "unset",
            rung: "plain",
        },
        Row {
            envs: &[("TERM", "xterm-256color")],
            label: "xterm-256color",
            rung: "plain",
        },
        Row {
            envs: &[("TERM", "xterm"), ("COLORTERM", "truecolor")],
            label: "truecolor",
            rung: "plain",
        },
        Row {
            envs: &[("TERM", "dumb")],
            label: "dumb",
            rung: "plain",
        },
        Row {
            envs: &[
                ("TERM", "xterm"),
                ("COLORTERM", "truecolor"),
                ("NO_COLOR", "1"),
            ],
            label: "truecolor + NO_COLOR=1",
            rung: "plain",
        },
        Row {
            envs: &[
                ("TERM", "xterm"),
                ("COLORTERM", "truecolor"),
                ("CLICOLOR", "0"),
            ],
            label: "truecolor + CLICOLOR=0",
            rung: "plain",
        },
        Row {
            envs: &[
                ("TERM", "xterm"),
                ("COLORTERM", "truecolor"),
                ("CLICOLOR_FORCE", "1"),
            ],
            label: "truecolor + CLICOLOR_FORCE=1",
            rung: "truecolor",
        },
        Row {
            envs: &[("TERM", "xterm-256color"), ("CLICOLOR_FORCE", "1")],
            label: "256color + CLICOLOR_FORCE=1",
            rung: "truecolor",
        },
        Row {
            envs: &[("TERM", "dumb"), ("CLICOLOR_FORCE", "1")],
            label: "dumb + CLICOLOR_FORCE=1",
            rung: "truecolor",
        },
        Row {
            envs: &[("TERM", "xterm"), ("CLICOLOR_FORCE", "1")],
            label: "xterm + CLICOLOR_FORCE=1",
            rung: "truecolor",
        },
    ];
    for case in cases {
        let mut cmd = binary();
        cmd.args(["--help"]).env_clear();
        for (key, value) in case.envs {
            cmd.env(key, value);
        }
        let out = cmd.output().expect("the binary must launch");
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let label = format!(
            "TERM={} ({} escapes)",
            case.label,
            text.matches(esc).count()
        );
        assert!(out.status.success(), "--help exits 0: {label}");
        assert!(
            text.contains("Usage:"),
            "the text itself never changes: {label}"
        );
        if case.rung == "plain" {
            assert!(
                !text.contains(esc),
                "a pipe with no promise carries zero escapes ({label})"
            );
            continue;
        }
        assert!(text.contains(esc), "the promise paints ({label})");
        assert!(
            text.contains(&format!("{esc}[38;2;")),
            "the one paint: {label}"
        );
        // The no-fallback law, on the bytes: no cube index and no
        // classic slot ever rides the output.
        assert!(
            !text.contains(&format!("{esc}[38;5;")),
            "no cube index on any rung: {label}"
        );
        assert!(
            !has_classic_slot(&text),
            "no classic slot on any rung: {label}"
        );
    }
}

/// The classic 16-color slots in their exact SGR shapes: `ESC[3Xm`,
/// `ESC[9Xm` and their bold forms `ESC[1;3Xm`, `ESC[1;9Xm` (X a
/// digit). A bare `ESC[3` prefix would also match the one paint's
/// `ESC[38;2;`, so the shapes are spelled out whole.
fn has_classic_slot(text: &str) -> bool {
    (0..=9u8).any(|x| {
        [
            format!("\x1b[3{x}m"),
            format!("\x1b[9{x}m"),
            format!("\x1b[1;3{x}m"),
            format!("\x1b[1;9{x}m"),
        ]
        .iter()
        .any(|slot| text.contains(slot.as_str()))
    })
}

/// The broken-pipe law on the built binary: a reader that closes
/// stdout before the report ends (a witness row's `grep -q`, a
/// `| head -1`) cuts the report at the pipe boundary - the process
/// keeps its own exit code and never panics with 101. Before
/// night-cybermaster-3 the status and -V reports still printed
/// through `println!`, and the kernel-witness lane caught it.
#[test]
fn a_closed_stdout_never_turns_a_report_into_a_panic() {
    for args in [&["--help"][..], &["-V"], &["status"], &["doctor"]] {
        let mut child = binary()
            .args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("the binary must be launchable");
        // The reader leaves at once: the pipe's read end closes
        // before the first report line lands.
        drop(child.stdout.take());
        let out = child.wait_with_output().expect("the binary must answer");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_ne!(
            out.status.code(),
            Some(101),
            "{args:?}: a panic on a closed pipe: {stderr}"
        );
        assert!(
            !stderr.contains("failed printing to stdout"),
            "{args:?}: a raw println reached the pipe: {stderr}"
        );
    }
}
