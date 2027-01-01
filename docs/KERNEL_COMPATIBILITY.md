<!-- SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ) -->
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
| BPF_ATOMIC 64-bit fetch-add | 5.1 | loss counters |
| pinned bpf_link (fd-backed) | 5.5+ | the daemonless oQs-ZADC |
| tracepoint programs | forever | the probe family |
| BTF at /sys/kernel/btf/vmlinux (CONFIG_DEBUG_INFO_BTF) | 5.2+ | doctor's readiness row - today's probes load without it (fixed, source-verified offsets through bpf_probe_read_kernel, no CO-RE relocation against vmlinux BTF), but a kernel that ships no BTF is outside the support matrix |

the 5.15 floor sits above all of them with margin; it is also an
LTS kernel every supported distro of the era ships, which keeps
the support matrix boring.

## doctor is the oracle

`zyclanium doctor` reports the live verdicts: kernel release
against the floor, BTF presence, bpffs mount, privileges, the
eBPF lane, the oQs-ZADC estate. every verdict names its evidence. on a
refused host, doctor's output is the complete diagnosis.

## what is NOT supported, ever

- kernels below 5.15 (no fallback lane, no compat shims)
- non-Linux kernels (the whole design is eBPF + bpffs + tracefs)
- the musl static binary runs on any x86-64-v3 Linux with 5.15+;
  no glibc dependency exists to break

## the distro matrix (recorded runs only)

[CROSS_DISTRO_RESULTS.md](CROSS_DISTRO_RESULTS.md) carries the
matrix - the kernel-witness lane's recorded rows on jammy
5.15.0-25, noble 6.8.0-31 and mainline 7.4.0-070400 (52 battery
rows each) and the hosted runner's kernels (6.8.0-1077-azure,
7.0.0-1020-azure). a row exists only for a real run with its run id
and commit - a fabricated green table is worse than an empty one.
