# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

# zyclanium

Professional-grade read-only native Linux resource monitor via pure
eBPF. Boring and serious.

zyclanium is the successor of
[lyvoxa](https://github.com/oxyzenQ/lyvoxa) (archived): the same
read-only posture, rebuilt on a pure-Rust eBPF core. It watches the
kernel instead of polling /proc, renders what it sees, and never
reaches for a single control-plane syscall.

- architecture and eBPF engine: **oxyzenQ-77ADC** (Adaptive Dynamic
  Curiosity)
- Linux only. Minimum kernel 5.15 LTS. Never any other OS.
- read-only is a contract, not a missing feature (see below)
- output packages are amd64-v3 native musl (no glibc/GNU); local
  builds may also target x86-64-v4; arm64 is not built (yet)

## the never-be fences (contract)

these are permanent refusals, not TODOs:

- never kill, renice, signal, or otherwise control processes
- never write to anything the kernel owns; no sched_setscheduler,
  no setrlimit, no ptrace writes
- never monitor or police the network (that belongs to zyntralium)
- never touch the GPU (no GPU counters, no GPU awareness)
- never run as a daemon, background service, or systemd unit
- never read a config file; CLI flags only
- never depend on serde, tokio, clap, crossterm, ratatui, or any
  crate from the banned list (deny.toml); if it can be slim, it is
  slim

the lowercase law: the name is always `zyclanium` - in code, docs,
CLI output, -V, the TUI. `oxyzenQ-77ADC` is a proper identifier and
keeps its spelling. see docs/RULES.md.

## what M0a ships (honest scope)

M0a is the first working milestone: the eBPF chain proven
end-to-end with one probe.

- `sudo zyclanium attach` - load the embedded eBPF object, attach
  the `sched:sched_process_exec` tracepoint, pin programs, link,
  and maps under /sys/fs/bpf/zyclanium/, chown the pins to the
  invoking user, exit. nothing stays resident.
- `zyclanium` - open the pinned ring buffer and print raw exec
  events (`tgid= pid= cgroup= comm=`), one per line, until Ctrl-C.
- `sudo zyclanium detach` - unpin everything; the link pins go
  first so an interrupted cleanup leaves a detached probe, never a
  half-attached one.
- `zyclanium doctor` - kernel version, BTF presence, bpffs mount,
  capabilities; refuses to guess.
- `zyclanium status` - attach/pin state, event counter, loss
  certificate (ringbuf reserve failures), all read from the pinned
  maps.
- `zyclanium -V`, `--help`, `sig`, `--check-update` (honest stub),
  `--print-json` on the one-shot commands above.
- `zyclanium --reset-terminal` - the emergency 5-layer terminal
  recovery (ANSI restore, ANSI reset, cooked termios, stty sane,
  reset/tput): the rescue tool for a terminal a dead TUI left
  broken. Early return, no tap needed, nothing printed after.
- `./scripts/build.sh package` - the release package lane (the
  zyntralium template, M0a scale): build under the HEAD commit's
  SOURCE_DATE_EPOCH, prove the eBPF object's two-route
  byte-identity, stage the flat tarball (binary + LICENSE +
  README + proof pack: the provenance manifest, the claims
  ledger, the byte-identity record), write SHA-512 + SHAKE256
  checksums, detach-sign with GPG when key material exists
  (checksums-only otherwise, never a silent skip), and
  self-verify the extraction. the release workflow calls the
  same script - one recipe, two entry points.

not yet implemented (M0b/M0c, honest refusals with non-zero exit):
the vision-tree TUI and its keys, `show-process`, `show-cgroup`,
`list-available-cgroups`, themes (the flags parse and validate but
the TUI does not render yet).

## design target, stated honestly

the adaptive engine sizes its maps from the host (nproc-driven
per-CPU fan-out, memory-capped, no hardcoded core limit) so a
larger machine gets a bigger engine, not a failure. "100 million
cores / trillions of events" is the design goal, not a tested
claim: no such machine exists to test on. what can be proven today:
no hardcoded limit, bounded by memory, resolution reported honestly
by `doctor` and `status` (with a loss certificate when the kernel
had to drop). see docs/CLAIMS_VERIFICATION.md.

## build

```
./scripts/dev/bootstrap-ebpf.sh   # once per machine: dated nightly + bpf-linker
cargo build --release             # userspace + embedded eBPF object
```

or via the gate: `./scripts/build.sh check-all` (fmt + clippy +
tests + musl release build, the 2-minute local cap; CI owns the
heavy lifting).

## license

AGPL-3.0-only OR the zyclanium Commercial License
(COMMERCIAL_LICENSE.md). you choose the door; they are
alternatives, not additions.

## lineage

- predecessor: [lyvoxa](https://github.com/oxyzenQ/lyvoxa)
  (archived)
- sibling references (structure and pipeline discipline, no code
  copied for the monitor core):
  [zyntralium](https://github.com/oxyzenQ-systems/zyntralium),
  [zylaxion](https://github.com/oxyzenQ-systems/zylaxion),
  [zejtron](https://github.com/oxyzenQ/zejtron)
