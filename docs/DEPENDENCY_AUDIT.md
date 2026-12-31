<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# dependency audit (night-focus-1)

The skinny-diet law (night-init-engine-1): every direct dependency
must earn its place, and the banned family (serde / serde_json /
tokio / clap / crossterm / ratatui / anyhow / chrono) never enters
the graph. This file is the audit trail: the table every direct
dependency answers to, the enforcement that keeps it true, and the
accepted risks. The zyntralium DEPENDENCY_AUDIT.md shape, filled
with zyclanium's own (much skinnier) truth.

## headline results

- 3 direct runtime dependencies in the userspace crate, 1 dev-only,
  1 exact-pinned dependency in the kernel-side crate - the whole
  estate's leanest graph
- 26 locked crates in the root Cargo.lock, zero from the banned
  family; the nested ebpf lock holds 28, four of them banned-family
  names (anyhow, serde, serde_derive, serde_json) riding under
  aya-build's build-dependencies - host build-time crates of
  aya-ebpf's own build script, compiled for the build machine,
  never for the target, never in the object (`cargo tree -e normal`
  under ebpf/ shows none of them)
- the CLI parser is hand-rolled (`src/cli/`), the JSON lane is
  hand-written (`src/json/`), the terminal layer is custom termios +
  ANSI (`src/terminal/`) - the crates a normal tool would lean on
  are absent by design, not by oversight

## the audited dependency table

| Dependency | Verdict | Justification (live call sites) |
|-----------|---------|----------------------------------|
| `aya` 0.16 (optional) | keep | the entire point of the project: the eBPF loader. Gated behind the `ebpf` feature (the default), so the dormant lane (`--no-default-features`) compiles without it and names its absence honestly. Call sites: `src/ebpf/loader/mod.rs` (load, attach, pin sweep) |
| `libc` 0.2 | keep | the one unsafe seam: `chown(2)` over the pin files after attach (src/ebpf/loader - the pins become user-readable so an unprivileged `status` works), the TUI's terminal lifecycle (tcgetattr/tcsetattr on the kernel's own `termios`, sigaction, poll, flock, write(2) - src/terminal/; a reshaped library copy of the attributes left a shell with ISIG off once, so raw mode speaks libc directly), plus the supporting constants. aya owns its own bpf(2) plumbing; zyclanium touches libc only where the safe wrappers do not reach |
| `nix` 0.31 | keep, trimmed | safe wrappers for `getuid` (the doctor/sig privilege rows), `uname` (the kernel-floor check, src/ebpf/mod.rs), `termios` (the 5-layer rescue of src/terminal/reset.rs) and `pty` (the pty capture battery's pseudoterminals, tests only). Features `user` + `term` + `feature` only - the same three-module trim zyntralium's audit landed; no other nix module compiles in |
| `aya-obj` 0.6 (dev) | keep | dev-only: the embedded-object integration test (`test/integration/embedded_object.rs`) parses the shipped eBPF ELF bytes with no syscall. The same parser crate aya 0.16 compiles in (aya-obj rides the same release train), already in the locked graph - zero additional binary surface |
| `aya-ebpf` =0.3.0 (ebpf/ crate) | keep, exact-pinned | the kernel-side programs compile against it. The exact-pin law (the lineage discipline): pinned to the version `ebpf/Cargo.lock` carries, so a hijacked new release of an existing crate cannot enter the kernel-side graph on a re-resolve. 0.3 is the upstream pairing of the userspace aya 0.16 pin |

Removed before first release, never added: the whole banned family
(serde / serde_json for JSON - hand-written in src/json/ instead;
clap for the CLI - hand-rolled in src/cli/; tokio - there is no
async runtime and none is wanted; crossterm / ratatui - the terminal
layer is custom termios + ANSI; anyhow - the error lane is
src/error/ with the estate exit codes; chrono - build-time stamps
are the Hinnant civil-from-days algorithm in build.rs, std-only).

## enforcement (how this stays true)

1. `deny.toml [bans]` denies every banned name (the serde family:
   serde, serde_json, serde_derive; tokio; clap; crossterm;
   ratatui; anyhow; chrono; async-trait; futures; reqwest;
   tracing) and denies multiple versions of one crate - re-adding
   any of them fails `cargo deny check all` in the audit lane
   (`.github/workflows/audit.yml`), which scans the root graph. The
   same lane runs cargo-audit over every committed lockfile (the
   root, ebpf/, proofs/); the ebpf lock's build-time transitives are
   the accepted exception below.
2. `scripts/gates/check-dep-bans.sh` (gate-keepers, every commit)
   greps every tracked Cargo.toml for a direct dependency line of
   the banned family - a manifest that never reaches cargo-deny
   still fails the local gate.
3. `Cargo.toml` carries the dependency contract comment: every
   direct dependency must have a live call-site justification
   recorded in this file, feature lists trimmed to the modules used,
   zero-call-site deps removed.
4. The nested `ebpf/` crate keeps its own lockfile with the
   exact-pin discipline above, and `ebpf-prebuilt/` pins the built
   object's BLAKE3 against its manifest row (the parity tests ride
   every `cargo test`). That lock rides the weekly refresh like
   any other, and the lane's parity rider heals the pin before its
   quality gates (`scripts/release/refresh-prebuilt.sh --check`, then
   the one writer); by hand, an `ebpf/` lock bump lands in one commit
   with its refresh.
5. `Cargo.lock` is committed; builds run `--locked` in CI.

## accepted risks (tracked, warn-level)

- The nested ebpf build-time chain (bpf-linker and its Rust
  satellite crates) lives outside the root `cargo deny` scan - the
  same accepted risk zyntralium documents; the bpf-linker binary
  itself is version-pinned (0.11.1) by the installer, and the
  finding that the release asset download carries no checksum pin
  is on record with the owner (night-masterzen-3).
- The ebpf lock's four banned-family names (headline above) are
  aya-build's own build-dependencies, upstream's choice, and no
  zyclanium code calls them; cargo-audit still judges them with the
  rest of that lockfile on every push.
- No crate in any lockfile carries an open RustSec advisory at
  the time of this audit; the audit lane re-checks on every push.

## The proofs package (night-focus-1)

`proofs/` is a detached nested package (the ebpf/ crate's own
detachment shape) carrying one dev-only instrument: proptest
(pinned =1.12.0, the sampled-but-shrinking engine behind the
proofs CI lane). It never enters the root manifest's dependency
graph - the root Cargo.lock never sees it - and nothing in it
ships in any binary; its own lock carries proptest's dev chain
(serde and serde_derive among them), and that chain ends at the
harness. The cores it exhausts are #[path] wirings
of the tree's own pure law files (src/util/mod.rs,
build/blake3.rs), so a law the lane verifies is a law the
binary runs. The audit's table above stays the userspace
binary's own truth; this package's dev instrument rides beside
it, capped at its own file.

## policy for adding dependencies

A new direct dependency must: replace real code this repo would
otherwise carry (not convenience), have a live call-site
justification added to the table above, trim its feature list to
the modules used, and never come from the banned family. If a task
needs a crate from the banned family, the task is wrong - that is
the law, and the gates hold it.
