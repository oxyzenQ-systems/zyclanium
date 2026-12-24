<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# usage

## the lifecycle

```
sudo zyclanium attach        # once, as root: plant the tap
zyclanium                   # stream exec events (Ctrl-C to stop)
zyclanium status            # counters + loss certificate
sudo zyclanium detach       # once, as root: sweep the tap
```

after attach, the pins under /sys/fs/bpf/zyclanium are chowned to
the invoking user, so reads (the run, status) never need sudo
again. attach is idempotent: a second attach reports
already-attached; a partial pin set (a crashed attach) is swept
and replanted. detach removes the link pin first, so an
interrupted detach leaves a detached tap, never a half-attached
one.

## commands

| command | what it does | M0a |
|---|---|---|
| (none) | stream exec events: tgid, pid, cgroup, comm | live |
| attach | plant the tap (root) | live |
| detach | sweep the tap (root) | live |
| status | pin estate, counters, loss certificate | live |
| doctor | kernel, BTF, bpffs, privileges, lane, tap verdicts | live |
| sig | identity/provenance report (minimal; ladder pending) | live |
| --check-update | release check | honest refusal |
| show-process PID | focused process view | M0b refusal |
| show-cgroup ID | focused cgroup view | M0b refusal |
| list-available-cgroups | cgroup listing | M0b refusal |
| help, -h, --help | the reference | live |
| -V, --version | version report | live |

## flags

| flag | range/default | M0a |
|---|---|---|
| -v, --verbose | off | live (traces) |
| --realtime SECONDS | 1..30, default 1 | parsed; the TUI cadence is M0b |
| --depth N | 1..6, default 6 | parsed; the tree render is M0b |
| --no-color | off | parsed |
| --force-color MODE | rgb256, oklab (default), legacy | parsed |
| --reset-terminal | - | M0b refusal |
| --print-json | off | live on doctor, status, sig, the run |
| --theme-colors NAME | 8 names, spaceship default | parsed + validated |
| --theme-framework NAME | 5 names, deepsea default | parsed + validated |

## exit codes

- 0: success
- 1: runtime failure (attach refused, pin unreadable, honest
  refusal of an unimplemented surface)
- 2: usage error (unknown flag, bad value, missing argument)

## the JSON shapes (hand-rolled writer, no serde)

```
$ zyclanium --print-json status
{"status":{"tap":"detached"}}

$ zyclanium --print-json doctor
{"doctor":{"verdicts":[{"check":"kernel","evidence":"...","pass":true},...]}}

$ zyclanium --print-json            # the run: one object per line
{"event":{"tgid":42,"pid":42,"cgroup_id":1234,"comm":"ls"}}
```

## Ctrl-C

the M0a stream exits on Ctrl-C (SIGINT), the universal
convention. the M0b TUI adds q as the in-app quit; Ctrl-C keeps
working there.
