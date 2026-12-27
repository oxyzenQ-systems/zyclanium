<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# safety analysis: the read-only proof

## what the kernel program can never do

the eBPF oQs-engine (ebpf/src/main.rs) is the entire kernel-side
surface. its full helper inventory:

- bpf_get_current_pid_tgid (read, current task)
- bpf_get_current_cgroup_id (read, current task)
- bpf_get_current_comm (read, current task)
- bpf_ktime_get_ns (read, clock)
- ringbuf reserve/submit (write, own ring)
- array map get/fetch_add (read/RMW, own map)

there is no write-side helper, no bpf_send_signal, no
bpf_probe_write_user, no override return, no skb mutation. the
program could not disrupt the exec path if it tried: a
tracepoint observer with a zero return and no write helper is
observation by construction. the kernel verifier re-proves this
at every load.

## what the userspace never does

- no ptrace, no process_vm_writev, no /proc/<pid> writes
- no sched_setscheduler, no setpriority, no kill, no signals of
  any kind sent to any process
- the only privileged operations are the attach-time BPF
  lifecycle (load, attach, pin, chown) and the detach-time unpin
- the chown targets only files the process itself just created
  under /sys/fs/bpf/zyclanium

## untrusted input discipline

- comm strings from the kernel are sanitized at the boundary
  (util::comm_to_display): NUL-terminated, control characters
  replaced, the bytes decoded as UTF-8 lossy - a hostile process
  name cannot smuggle ANSI escapes into the terminal (OSC 8
  links, CSI rewrites) or into JSON, while valid non-ASCII names
  render as themselves
- ring records are read with read_unaligned from the kernel's
  own bytes; the 40-byte layout is pinned by test
- CLI values are range-checked with named errors

## concurrency and crash safety

- attach is idempotent: complete pin set = success, partial =
  sweep + replant, failed = sweep everything (the fail protocol)
- detach is ordered: link pin first, so an interrupted detach
  leaves a detached oQs-engine; a re-run completes the sweep
- a crashed attach cannot leave a half-attached oQs-engine: every
  failure path funnels through the fail protocol's sweep

## what this analysis is not

this is a design-level analysis, not a third-party audit. the
audits/ directory stays empty until a real audit happens; a
fabricated audit record would violate the honesty law.
