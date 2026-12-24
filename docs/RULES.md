<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# the laws

<!-- name-case-law: this file names the illegal forms -->
these are contracts, not preferences. a violation is a bug even
when the code compiles and the tests pass.

## 1. the read-only contract (never-be)

zyclanium NEVER implements kill, renice, signal, write,
sched_setscheduler, setrlimit, ptrace writes, or ANY
process-control feature. this is a never-be fence, not a TODO.
no BPF program zyclanium loads ever holds a write-side helper. a
feature request for control-plane capability is closed, not
roadmapped. read-only is the product.

## 2. the lowercase law

the name is `zyclanium` - lowercase, always: code, docs, CLI
output, -V, the TUI, commit subjects, file paths. `Zyclanium` and
`ZYCLANIUM` are illegal in every context. the one exception
family: the identifier-attached form (`ZYCLANIUM_GIT_HASH` as an
env prefix) and banner comments opening with the all-caps name -
the nginx/curl convention. `oxyzenQ-77ADC` is a proper identifier
and keeps its exact spelling, capitals included. prose may start
a sentence with the lowercase name rather than capitalize it:
rewrite the sentence if it reads badly.

## 3. the source-root law

`src/` carries exactly one file at its root: `main.rs`. every
other module lives in a directory with a `mod.rs`. no loose
`src/foo.rs` files, ever.

## 4. the dependency diet

serde, serde_json, tokio, clap, crossterm, ratatui are BANNED
(deny.toml + the gate). the CLI parser is hand-rolled. the JSON
writer is hand-rolled. the terminal layer is custom termios +
ANSI. a new dependency must earn its place in the manifest
comments with a live call-site justification; anything with zero
call sites gets removed.

## 5. the commit law

one task = one commit. the message starts with
`Internal research: night-<task>. <description>` in pure English,
and ends with the maintainer Signed-off-by trailer. no emoji in
any repo file. versions, tags, and publishes are owner-owned: an
agent never bumps, never tags, never publishes.

## 6. the honesty law

never claim something works that was not verified by a real
command. unimplemented surfaces exit non-zero with an honest
refusal, never a silent no-op. no fabricated checksums, no fake
logos, no invented benchmark numbers, no "up to 87%" style
marketing claims without the measurement behind them. design
goals are labeled design goals, not capabilities.

## 7. the platform law

Linux only, kernel >= 5.15 LTS, forever. no other OS, ever. no
GPU monitoring. no network monitoring (zyntralium owns that
domain). the release lane is amd64-v3 native musl (no glibc/GNU);
local builds may also target x86-64-v4; arm64 is not built.

## 8. the gate law

`./scripts/build.sh check-all -q` (the 2-minute local cap; CI
owns the heavy lifting) and `./scripts/gate-keepers.sh` must pass
before every commit. a skipped gate is a failed gate.

## 9. the docs law

after any change, update every doc that references what changed.
stale docs are a bug. the CLAIMS_VERIFICATION.md table and the
code it describes cannot disagree.

## 10. the daemon law

no daemon, no background service, no systemd unit, no config
file, no REST API, no network listener. attach plants pins and
exits; the kernel holds the tap. zero config: CLI flags only.
