<!-- SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# safety analysis: the read-only proof

## what the kernel program can never do

the eBPF oQs-ZADC (ebpf/src/main.rs - the whole kernel-side
surface, seven tracepoint programs) is an observer by
construction. its full helper and map inventory:

- bpf_get_current_pid_tgid, bpf_get_current_cgroup_id,
  bpf_get_current_comm (read, the current task)
- bpf_ktime_get_ns (read, the clock)
- bpf_probe_read_kernel (aya-ebpf's read_at over the tracepoint's
  own entry record - the kernel's bytes, a bounded load per call)
- ringbuf reserve/submit (write, the 1 MiB exec_events ring)
- array get + fetch_add (read/RMW, the loss_stats counters, all
  Relaxed)
- LRU per-CPU hash insert (RMW, the four rate maps: runtime_ns,
  wait_ns, page_alloc, block_bytes - a failed insert is counted in
  that map's overflow slot, never hidden)

every write lands in a map the program itself owns. no helper
writes kernel or user memory - no bpf_probe_write_user, no
bpf_send_signal, no override_return, no skb or xdp mutation - and
every program returns 0: a tracepoint observer with a zero return
cannot disrupt the exec path it watches. the kernel verifier
re-proves all of this at every load, and a load that fails is
refused whole, never half-planted.

## what the userspace never does

- no ptrace, no process_vm_writev, no /proc/<pid> writes
- no sched_setscheduler, no setpriority, no kill. the one signal
  the tool ever sends is the TUI's own SIGTSTP to itself on
  Ctrl-Z (its stop protocol, src/terminal/signal.rs)
- the privileged operations are exactly the lifecycle's own: the
  attach-time BPF load, attach, pin and chown (the pins to the
  invoking user), the attach-time kernel.sched_schedstats sysctl
  write - only when the knob reads 0, the previous value recorded
  under /run/zyclanium (a directory created 0755 by explicit mode,
  the marker written O_NOFOLLOW) - the detach-time restore of that knob,
  and the detach-time unpin
- the chown targets only files the process itself just created
  under /sys/fs/bpf/zyclanium; the unpin removes only those files
- everything else writes to files the user owns and nothing else
  reads: the update-check stamp (XDG_RUNTIME_DIR or /tmp, opened
  O_NOFOLLOW and only when owned by the invoking user), the
  terminal holder's lock file, and the reset layer's tcsetattr on
  the caller's own stdin
- the spawn sites are two: the system's `curl` (--check-update)
  and the `stty`/`reset`/`tput` fallbacks of --reset-terminal

## untrusted input discipline

- comm strings from the kernel are sanitized at the boundary
  (util::comm_to_display): NUL-terminated, control characters
  replaced, the bytes decoded as UTF-8 lossy - a hostile process
  name cannot smuggle ANSI escapes into the terminal (OSC 8
  links, CSI rewrites) or into JSON, while valid non-ASCII names
  render as themselves
- ring records are copied with read_unaligned from the kernel's
  own bytes, one frame at a time; a frame shorter than the
  48-byte TaskEvent layout is skipped before the copy, and the
  layout is pinned by test
  (ebpf::event::tests::task_event_layout_is_pinned)
- the release tag --check-update reads from the network is
  judged before it is shown (update::judge: a tag carrying a
  control byte refuses the record), so no remote string reaches
  the terminal raw
- CLI values are range-checked with named errors

## concurrency and crash safety

- attach is idempotent: complete pin set = success, partial =
  sweep + replant, failed = sweep everything (the fail protocol)
- detach is ordered: link pin first, so an interrupted detach
  leaves a detached oQs-ZADC; a re-run completes the sweep
- a crashed attach cannot leave a half-attached oQs-ZADC: every
  failure path funnels through the fail protocol's sweep
- the schedstats knob is restored from its marker on detach, and
  the marker survives a crash: after a dead attach session the
  next detach still restores the knob; /run is tmpfs, so a reboot
  returns the kernel's own boot default

## what this analysis is not

this is a design-level analysis, not a third-party audit.
docs/audits/ holds real audit records only (auditor, scope, date,
findings, artifact hashes) and is empty today; a fabricated audit
record would violate the honesty law.
