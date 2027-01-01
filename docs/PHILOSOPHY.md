<!-- SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# boring and serious

zyclanium is a read-only resource monitor: it watches, it reports,
it never touches a task it watches. every design decision below
follows from it. one kernel knob is bent, once, by the owner's
order and reported on every verdict line: kernel.sched_schedstats,
the WAIT events' gate - attach ensures it reads 1 and detach
restores exactly what it found.

## refusal is a feature

the never-be fences (no kill, no renice, no signal to another
process, no GPU, no telemetry) are not missing features - they
are the product. the one network act is the opt-in `--check-update`:
the system's `curl` fetches the latest release record once per
hour at most, and the request carries nothing about the host. an
operator who runs zyclanium on a production host knows, from the
code and not from a promise, that the monitor cannot disrupt what
it watches. a SRE can hand the binary to a junior engineer
without a runbook paragraph about what it might do. the fences
are enforced structurally: no helper that writes kernel or user
memory is ever called, so the kernel verifier itself refuses any
future drift toward control.

## kernel truth, not proc races

/proc is a snapshot that lies under load: a process can exit
between the readdir and the stat, a comm can change mid-read, a
cgroup can be reparented between two lookups. the eBPF oQs-ZADC reads
identity from the kernel at the event's own moment - tgid, pid,
cgroup id, comm from the task itself - so the monitor reports
what actually happened, not what a polling race reconstructed.
when the kernel must drop an event (the reader lagged), the drop
is counted and reported: the loss certificate. a monitor that
silently lies by omission is worse than no monitor.

## daemonless by construction

nothing resident. attach pins programs, links, and maps, then
exits; the pinned bpf_link keeps the oQs-ZADC firing; the pinned maps
hold the truth; every reader opens the pins it needs and closes
them. no PID file, no socket, no config watcher, no upgrade
dance. detach unpins and the oQs-ZADC is gone. the attack surface of a
tool that is not running is zero.

## the engine knows its limits

the adaptive engine (oQs-ZADC) sizes itself from the host
instead of hardcoding a core count: the aim is cpus x 64 slots per
keyed map (floor 1024), halved step by step until the four rate
maps' worst case fits a budget of MemTotal / 256 (floor 64 MiB),
and the resolution is reported honestly by attach, doctor and
status. "100 million cores, trillions of events" is
the design goal, stated as a goal: no such machine exists to test
on, so the honest claim is exactly this - no hardcoded limit,
bounded by memory, losses counted and reported. an engine that
claims capacity it has never measured is not an engine; it is a
marketing department.

## boring wins

the CLI is small and stable. the flags are few and strict. the
exit codes are three. piped output is line-oriented, while a
terminal gets the interactive tree view - no themes-within-themes,
no plugin API, no config file dialect to master. when a choice
arises between a feature
and a refusal, zyclanium chooses the refusal, every time, because
the operator's trust compounds and the feature's value does not.
