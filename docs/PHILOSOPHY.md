<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# boring and serious

zyclanium is a read-only resource monitor. that sentence carries
the whole philosophy: the tool watches, the tool reports, the
tool never touches. every design decision below follows from it.

## refusal is a feature

the never-be fences (no kill, no renice, no signal, no network,
no GPU) are not missing features - they are the product. an
operator who runs zyclanium on a production host knows, from the
code and not from a promise, that the monitor cannot disrupt what
it watches. a SRE can hand the binary to a junior engineer
without a runbook paragraph about what it might do. the fences
are enforced structurally: no write-side BPF helper is ever
called, so the kernel verifier itself refuses any future drift
toward control.

## kernel truth, not proc races

/proc is a snapshot that lies under load: a process can exit
between the readdir and the stat, a comm can change mid-read, a
cgroup can be reparented between two lookups. the eBPF oQs-engine reads
identity from the kernel at the event's own moment - tgid, pid,
cgroup id, comm from the task itself - so the monitor reports
what actually happened, not what a polling race reconstructed.
when the kernel must drop an event (the reader lagged), the drop
is counted and reported: the loss certificate. a monitor that
silently lies by omission is worse than no monitor.

## daemonless by construction

nothing resident. attach pins programs, links, and maps, then
exits; the pinned bpf_link keeps the oQs-engine firing; the pinned maps
hold the truth; every reader opens the pins it needs and closes
them. no PID file, no socket, no config watcher, no upgrade
dance. detach unpins and the oQs-engine is gone. the attack surface of a
tool that is not running is zero.

## the dragon knows its limits

the adaptive engine (oxyzenQ-77ADC) sizes itself from the host
instead of hardcoding a core count: map fan-out derives from
nproc, capped by a memory budget, resolution reported honestly by
doctor and status. "100 million cores, trillions of events" is
the design goal, stated as a goal: no such machine exists to test
on, so the honest claim is exactly this - no hardcoded limit,
bounded by memory, losses counted and reported. the dragon that
claims to breathe fire it has never breathed is not a dragon; it
is a marketing department.

## boring wins

the CLI is small and stable. the flags are few and strict. the
exit codes are three. piped output is line-oriented, while a
terminal gets the interactive tree view - no themes-within-themes,
no plugin API, no config file dialect to master. when a choice
arises between a feature
and a refusal, zyclanium chooses the refusal, every time, because
the operator's trust compounds and the feature's value does not.
