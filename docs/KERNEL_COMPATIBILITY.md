<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# kernel compatibility

## the floor: 5.15 LTS

zyclanium requires Linux 5.15 or newer. the floor is a law, not a
suggestion: attach refuses below it, by name, before any probe is
loaded. the floor exists because every feature M0a needs is
complete and stable there:

| feature | kernel | used by |
|---|---|---|
| BPF ring buffer | 5.8 | exec_events |
| bpf_get_current_cgroup_id helper | 4.18 | cgroup attribution |
| LIBBPF_PIN_BY_NAME map pinning | 5.5+ (libbpf contract) | the pin estate |
| BPF_atomic 64-bit fetch-add (cpu v3) | 5.1 | loss counters |
| pinned bpf_link (fd-backed) | 5.5+ | the daemonless oQs-engine |
| tracepoint programs | forever | the probe family |
| BTF (debug info in the object) | 5.2+ | aya's verifier diagnostics |

the 5.15 floor sits above all of them with margin; it is also an
LTS kernel every supported distro of the era ships, which keeps
the support matrix boring.

## doctor is the oracle

`zyclanium doctor` reports the live verdicts: kernel release
against the floor, BTF presence, bpffs mount, privileges, the
eBPF lane, the oQs-engine estate. every verdict names its evidence. on a
refused host, doctor's output is the complete diagnosis.

## what is NOT supported, ever

- kernels below 5.15 (no fallback lane, no compat shims)
- non-Linux kernels (the whole design is eBPF + bpffs + tracefs)
- the musl static binary runs on any x86-64-v3 Linux with 5.15+;
  no glibc dependency exists to break

## the distro matrix (honest: empty until real runs)

CROSS_DISTRO_RESULTS.md carries the matrix. until a real run on a
real distro is recorded by the supermassive lane, the matrix stays
empty - a fabricated green table is worse than an empty one.
