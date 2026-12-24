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
- the hand-rolled CLI parser (no clap), the hand-rolled JSON writer
  (no serde)
- theme scaffolds: 8 color palettes, 5 frameworks (parse + validate;
  TUI render is M0b)
- the gate family: SPDX headers, permissions, emoji ban, dep bans,
  lowercase law, src-root law, language discipline
- CI: fmt + clippy + tests + musl release build, gate-keepers,
  codeql; release/crates-io workflows scaffolded but publish-blocked
- IP-EVIDENCE scaffolding; GPG public key assets; GENESIS provenance

### not yet (honest)

- the vision-tree TUI (M0b): themes render, keys (t, arrows, q),
  focused subtree views
- `show-process`, `show-cgroup`, `list-available-cgroups` (M0b)
- `--reset-terminal` 5-layer recovery (M0b)
- `--check-update` network fetch (honest pending stub in M0a)
- multi-kernel KVM supermassive verification (named pending)
