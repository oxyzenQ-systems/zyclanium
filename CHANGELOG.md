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
