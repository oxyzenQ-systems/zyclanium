<!--
  SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# Security Policy

zyclanium loads a read-only eBPF observer as root for `attach` and
`detach` only, then runs unprivileged — security is part of the
product, not an afterthought. This file is the security
foundation: how to report, what we support, what counts as a
vulnerability, and where the audit trail lives.

## Supported versions

| Version | Branch | Status |
|---------|--------|--------|
| latest (main) | `main` | **supported** — active maintenance (bug fixes, kernel compatibility, hardening) |

Pre-release channels (`dev`, `nightly`, `alpha`, `beta`) are
development artifacts: reports against them are welcome and triaged,
but fixes land on `main` first.

## Reporting a vulnerability

**Do not open a public GitHub issue for security problems.**

Use GitHub's **private vulnerability reporting** on this repository:
*Security tab → "Report a vulnerability"*. If that button is disabled
on your view, open a **draft security advisory** instead
(*Security → Advisories → New draft security advisory*) — both routes
reach the maintainer privately.

Please include:

- the affected command/option or code path (`zyclanium -V` output helps),
- a minimal reproduction (commands, expected vs. observed),
- impact assessment — who can trigger it and what it costs.

You will get an acknowledgment within a reasonable window; fixes ship
as patch releases on `main` with credit in the changelog unless you
prefer to stay anonymous. Coordinated disclosure: we ask for up to
90 days before public disclosure, and we will not pursue anyone who
acts in good faith.

## Scope

In scope:

- The Rust CLI and everything it executes (`src/`), including the
  curl-backed `--check-update` surface.
- The eBPF loader and datapath (`src/ebpf/` userspace + the `ebpf/`
  pure-Rust BPF source) — privilege handling, map writes, pin
  lifecycle, raw-syscall wrappers.
- The release pipeline and artifacts: workflows (`.github/workflows/`),
  tarballs, checksums, install scripts.
- The security-relevant UX contract: privilege guards, error surfaces,
  the one-writer-per-tty lock.

Out of scope (by design, not neglect):

- **Anything requiring the attacker to already be root.** The operator
  running zyclanium owns the machine; a guard against a deliberately
  mistyped invocation is a UX rail, not a containment boundary.
- **Traffic shaping.** zyclanium is a read-only monitor: it limits,
  drops or redirects nothing (that is zyntralium's domain), so there
  is no enforcement to circumvent.
- **Denial of service by a user who can already run processes on the
  machine against their own session**, unless it degrades other users
  or the host (a foreign lock file planted in the `/tmp` fallback
  costs a session its second-writer guard - the seat is taken only on
  a file the invoking user owns, so the holder's pid never lands in
  a foreign file; the viewport still runs).
- Unmaintained versions, and social-engineering/phishing.

## What we treat as a vulnerability

Concrete classes we care about, with the current posture of each:

| Class | Posture |
|-------|---------|
| Privilege confusion (root used where it is not needed, or the inverse) | Guarded — `--check-update` refuses root; eBPF surfaces require root and fail fast |
| Local DoS by an unprivileged user against the root tool or other users | In scope — the pins are chowned to the invoking user only (`$SUDO_USER`, or the owner of the tty attach runs on - never a guessed account; src/ebpf/loader/mod.rs); the TUI's one-writer lock rides XDG_RUNTIME_DIR (per-user 0700) with an `O_NOFOLLOW`, 0600, uid-scoped and ownership-checked `/tmp` fallback (src/terminal/owner.rs) |
| Injection (command, path, format-string, CI script) | Audited — every process spawn is a fixed-argv array: the `--check-update` curl (the URL from `RELEASE_URL`, or the test-only `ZYCLANIUM_UPDATE_URL` override), the rescue utils `stty`/`reset`/`tput` (a PATH lookup, best-effort, interactive only), the prebuilt lane's `git`/`date` helpers; no user input reaches an argument, paths under the pin directory are constants, CI scripts are env-isolated |
| Memory safety in the kernel datapath | BPF verifier bounds-checks; the pure-Rust eBPF crate reviewed per release |
| Panic surfaces reachable from user input | Pinned by the non-root depth suite (exit 101 asserted absent) |
| Supply chain (dependency compromise) | 3 runtime dependencies + 1 dev dependency (`aya`, `libc`, `nix`; `aya-obj` dev-only), `cargo audit` + `cargo deny` in CI, the banned family denied in `deny.toml`, every dep justified in [docs/DEPENDENCY_AUDIT.md](docs/DEPENDENCY_AUDIT.md) |
| Release artifact tampering | SHA-512 and SHAKE256 sidecars on every package (BLAKE3 when the host has `b3sum`, a detached GPG signature when the signing key is configured); verify per [docs/VERIFY_RELEASE.md](docs/VERIFY_RELEASE.md) |
| AI-agent-swarm abuse (prompt-injected agent fleets looping zyclanium surfaces) | Bounded — the eBPF maps are sized under a memory budget at attach (the sizing law, src/ebpf/sizing.rs); terminal injection dies at the sanitizer boundaries; the one outbound surface (the `--check-update` fetch) runs at most one completed exchange per hour per user (the disclosed cooldown) |

What is verified, where, and by what command lives once in the
claims ledger, [docs/CLAIMS_VERIFICATION.md](docs/CLAIMS_VERIFICATION.md).
The design-level analysis of the eBPF layer — what it can and cannot
touch, stated without marketing fluff — lives in
[docs/SAFETY_ANALYSIS.md](docs/SAFETY_ANALYSIS.md); the accepted
dependency risks in [docs/DEPENDENCY_AUDIT.md](docs/DEPENDENCY_AUDIT.md).

## Hardening posture (already shipped)

- Root is required only where the kernel demands it (`attach`,
  `detach`) and refused where it is a hazard (`--check-update`).
- The privileged mutations serialize (night-oQs-1): one attach or
  one detach at a time through an flock seat under `/run/zyclanium`,
  so two concurrent attaches can no longer sweep each other's pins
  and leave the host detached after a reported success (the second
  mutation refuses by name).
- The one state `attach` writes is the schedstats restore marker
  under `/run/zyclanium/` — the knob's previous value, restored and
  removed by `detach` (src/ebpf/schedstats.rs). It is the charter's
  one sysctl write, reversible and reported on every surface; the
  directory is created 0755 by explicit mode (never the caller's
  umask) and the marker is written link-proof (`O_NOFOLLOW`), so a
  planted symlink or a loosened umask cannot redirect the write.
- Read-only by construction: no BPF program zyclanium loads ever holds
  a write-side helper; there is no datapath to fail safe because there
  is no datapath — only observation.
- CodeQL + dependency audit + policy gates run in CI on every change.
- No config files, no daemons, no background network surface: the
  binary makes exactly one outbound connection, in `--check-update`,
  time-boxed, size-capped (1 MiB, refused before it is buffered) and
  root-refused, its URL riding behind curl's option terminator. That
  one response is untrusted input
  too: the release tag it prints must BE a version (dotted digits
  with an optional pre-release label) or the answer is refused, and
  the refusal's quoted head carries `?` where the answer carried a
  control byte — a MITM'd or compromised proxy response cannot
  reach the admin's terminal as escape sequences (OSC 52 clipboard
  rewrites, output forging); a unit test plants raw ESC, BEL and a
  newline in the tag and reads back a clean refusal.
- Every string that crosses a trust boundary into the terminal is
  sanitized at the boundary: process names (the comm boundary,
  `comm_to_display` in src/util/mod.rs), the update-check release
  tag (judged as a version), the one error sink (every usage and
  runtime message, argv quoted included, through `terminal_safe` in
  src/main.rs) and the cgroup path column of list-available-cgroups
  (a delegated user names their own cgroups). Cgroup paths never
  ride the kernel ring: the records carry the numeric cgroup id, and
  only `list-available-cgroups` prints paths, read from the
  cgroupfs. The kernel-side reads are bounded `read_at` loads the
  verifier checks, and the per-CPU counters wrap-add (the userspace
  diff handles the wrap).
- The one outbound surface answers an agent-swarm bound
  (src/update/cooldown.rs): `--check-update` performs at most one
  completed network exchange per hour per user — a per-user
  runtime stamp (XDG_RUNTIME_DIR tmpfs, `/tmp` fallback), opened
  link-proof and ownership-checked (a planted symlink is refused by
  the kernel, a stamp another user owns is neither read nor
  written), disclosed
  in the throttled verdict, failing open on every read error, and
  armed only after a real exchange (so transient DNS/timeout
  failures never suppress a retry). A prompt-injected agent loop
  or a million-agent fleet gets one fetch, then fast local exits.

## Easy to use, by construction

Security that costs usability gets switched off by users. zyclanium keeps
the two aligned: no keys, no config, no new workflow steps — the
hardening is invisible (pin chown, the writer lock, CI isolation,
guards) and the
one behavioral rule that matters is a clear error message, not a
foot-gun (`--check-update` tells you to drop sudo instead of failing
cryptically).

<!-- ZYCLANIUM-DISCLAIMER -->
<!--
  Documentation Disclaimer — read before relying on any data point.

  This document may contain stale data, hardcoded counts, or outdated
  file paths and symbol names. Maintainers update source code but may
  forget to sync every doc — perfect sync across every .md file is a
  known maintenance burden with diminishing returns.

  Source code (`src/**/*.rs`, `ebpf/src/**/*.rs`) is the single source of
  truth. Always cross-check against the actual source files before
  relying on any specific number (target count, LOC, rate bound),
  file path, function name, or config key.

  If you find a discrepancy, please open a PR — the doc is wrong, not
  the source.
-->
