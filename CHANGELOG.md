# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

# changelog

all notable changes to zyclanium are documented here. the format
follows keep-a-changelog (https://keepachangelog.com); the versioning
is owner-owned (no agent bumps versions or tags).

## [1.0.0] - pending

### added (M0a - the first working milestone)

- the pure-Rust eBPF core: `sched:sched_process_exec` tracepoint
  probe, ringbuf event stream (tgid, pid, cgroup_id, comm), loss
  counter array
- `attach` / `detach` lifecycle: pinned programs, link, and maps
  under /sys/fs/bpf/zyclanium/, pins chowned to the invoking user,
  idempotent, fail-protocol cleaned
- the default run: raw exec event stream to stdout
- `doctor`: kernel floor (5.15), BTF presence, bpffs mount,
  capability verdicts
- `status`: pin state, event counter, loss certificate
- `sig`, `-V`, `--help`, `--print-json` on one-shot commands
- `--reset-terminal`: the emergency 5-layer terminal recovery
  (ANSI restore, ANSI reset, cooked-termios imposition, `stty
  sane`, `reset`/`tput reset`) - the cosmostrix lineage port
  without crossterm; an early return that needs no tap, no root,
  and no tty (the tty-gated layers self-skip under a redirect)
- the hand-rolled CLI parser (no clap), the hand-rolled JSON writer
  (no serde)
- theme scaffolds: 8 color palettes, 5 frameworks (parse + validate;
  TUI render is M0b)
- the gate family: SPDX headers, permissions, emoji ban, dep bans,
  lowercase law, src-root law, language discipline
- CI: fmt + clippy + tests + musl release build, gate-keepers,
  codeql; release/crates-io workflows scaffolded but publish-blocked
- IP-EVIDENCE scaffolding; GPG public key assets; GENESIS provenance

### added (M0a - the amd64 naming pass, night-init-engine-4)

- the release package carries the zyntralium platform field:
  `zyclanium-v1.0.0-linux-amd64-v3-musl.tar.gz` - never the bare
  triple (the naming law now lives in the RULES platform section);
  the release workflow's asset tripwire asserts the same name
- the amd64-v3 name became a BUILD FACT: the musl target config
  carries `-C target-cpu=x86-64-v3 -C target-feature=+crt-static`,
  so the owner aliases, the package lane, and the CI musl lanes
  all build the same v3 static shape (no drift possible); the
  shipped manifest records the row (`platform_flags = ...`) so
  the verifier reads the fact from the package itself
- the package manifest names the platform flags (the v3 claim is
  now verifiable from inside the tarball)

### fixed (M0a - the amd64 naming pass, night-init-engine-4)

- the owner's pro-* cargo aliases NEVER worked: `--release` and
  `--profile <name>` are mutually exclusive (a leftover of the
  scaffold); the aliases now build through their profiles
  (pro-native-musl, pro-linux-amd64-v3-musl, pro-linux-amd64-v4-musl)
- profile-level rustflags are not stabilized on cargo 1.98.1
  (discovered trying to carry the v3 flag there) - the flags live
  in the target config instead, which reaches every musl build
- CONTRIBUTING.md pointed at two README anchors that do not
  exist in this repo's README (a zyntralium section leftover);
  retargeted to the real sections, and the "alias-injected"
  flag wording became the config-injected reality

### added (M0a - the template parity pass, night-init-engine-3)

- README.md restructured onto the zyntralium template skeleton,
  section for section (the header + AI-agents note, Demo, Why,
  Quick Start, Requirements/install lanes/Usage, formats,
  Limitations honest, Safety, Architecture, Philosophy with the
  never-be charter, Branches, Contributing, Security, Docs, Test
  Results, Release Verification, the arc, Support, IP) - the
  content stays zyclanium's own honest M0a scope
- .github/FUNDING.yml (Open Collective, the single support
  channel) and .github/actions/harden-dns (the poisoned-resolver
  defense), wired into every checkout of all nine workflows
- docs/RULES.md restructured onto the zyntralium law skeleton
  (source tree layout, file size caps, CI runtime caps, the
  toolchain pin, build law, documentation disclaimer, tell once,
  language discipline, name casing, commit law, manual workflow,
  release honesty, test discipline, platform law) - every one of
  zyclanium's ten original laws preserved, none loosened
- src/main.rs reshaped to the try_main dispatch-only entry (the
  hand-rolled twin of the template's entry - no anyhow, no clap,
  one error type, one render path)
- three new gates, wired into gate-keepers: check-loc.sh (rust
  cap 600, scripts cap 500), check-rust-version-sync.sh (both
  toolchain pins, every surface), check-signature-assets.sh (the
  GPG pin, the armored key, every reference agrees)
- the signature gate's first run caught a real shape bug (an
  armor check too strict for the owner's notes-plus-block asset
  shape); the gate now PARSES the block with gpg and pins the
  primary fingerprint, proven red under a tampered pin and green
  on the real tree

### fixed (M0a - the template parity pass, night-init-engine-3)

- the README carried a hallucinated reference (a "lynx" lineage
  link the real lineage never names); removed, the lineage stays
  lyvoxa (predecessor) + the zyntralium/zylaxion/zejtron sibling
  references

### added (M0a - the release template lane, night-init-engine-2)

- the package lane: `./scripts/build.sh package` /
  `scripts/release/package-release.sh` - the zyntralium release
  template at M0a scale, end to end: the deterministic build
  (the HEAD commit's SOURCE_DATE_EPOCH), binary verification,
  the two-route eBPF byte-identity proof, the flat tarball with
  a member tripwire, the proof pack (the provenance manifest,
  the claims ledger, the byte-identity record), SHA-512 +
  SHAKE256 checksums (BLAKE3 when b3sum is installed), detached
  GPG signing when key material is configured (checksums-only
  fallback, never a blocker), and self-verification of the
  extraction
- `scripts/release/wait-for-ci.sh` - the tag-lane serialization
  gate: poll the ci.yml push-run for the tagged SHA, require
  success, classify infra-vs-tree on red (fail-closed)
- the CLA/DCO gate: `scripts/ci/cla-dco-gate.sh` (the 11-case
  self-test matrix + the live-mode rehearsal) and the
  cla-dco.yml PR lane - every contribution carries a sign-off
  or the agreeing comment, the CLA.md contract enforced
- the commit law gate: `scripts/gates/check-commit-gate.sh` +
  `.githooks/pre-commit` (self-installed by gate-keepers.sh via
  core.hooksPath; the header's old claim of a self-installing
  hook was true only after this) - the message prefix, the
  maintainer sign-off trailer, the language law, at commit time
- `scripts/package/uninstall.sh` - kernel enforcement first
  (sweep the pins while a binary still exists to sweep them),
  then every artifact, postconditions verified
- `scripts/dev/generate-evidence-manifests.sh` - the one writer
  of IP-EVIDENCE/manifests/SHA256SUMS
- the supermassive CI lane: the rootless harness runs on every
  push to main and every PR
- `build.sh` grows `test`, `package`, and `clean`; the release
  workflow is the template shape (validate the tag + version
  match, package through the one recipe, create the release
  with the asset inventory asserted)

### fixed (M0a - precision audit, night-init-engine-1)

- `--reset-terminal` used to fall through silently to the default
  run (the event-stream lane) instead of answering as itself; the
  emergency lane is now an early return with the real 5-layer
  recovery
- every CI workflow file (seven) carried an unquoted colon in the
  manual-checkout step name (nine occurrences: ci.yml's three
  lanes plus one in each other file), invalidating the whole
  YAML file, so no lane ever ran on GitHub; all quoted, the yaml
  gate now proves the parse on every commit
- the nested eBPF build inherited the parent cargo's
  CARGO_ENCODED_RUSTFLAGS/RUSTFLAGS, letting the parent's flags
  (the root musl crt-static) shadow the ebpf crate's own config
  flags - so the embedded object missed target-cpu=v3 (the
  64-bit atomic RMW path), debuginfo, and --btf, and could never
  be byte-identical to the direct route; the nested build is now
  hermetic (env removed), both routes produce the same sha256,
  and the reproducible lane's cmp proves it
- deny.toml rode the obsolete per-section `version = 2` keys and
  a compound `MIT OR Apache-2.0` allow entry, which cargo-deny
  0.22.x (the CI action's pin) rejects at deserialization; the
  config is now the 0.22 schema and the workspace crate's own
  AGPL-3.0-only OR LicenseRef-Commercial is explicitly allowed

### not yet (honest)

- the vision-tree TUI (M0b): themes render, keys (t, arrows, q),
  focused subtree views
- `show-process`, `show-cgroup`, `list-available-cgroups` (M0b)
- `--check-update` network fetch (honest pending stub in M0a)
- multi-kernel KVM supermassive verification (named pending)
