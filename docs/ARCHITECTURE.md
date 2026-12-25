<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# architecture: oxyzenQ-77ADC (Adaptive Dynamic Curiosity)

one name for two things, by the owner's law: the architecture and
the eBPF engine are the same identifier. this document describes
both.

## the M0a chain (implemented, verified by the test tree)

```
            sudo zyclanium attach
                      |
   kernel floor >= 5.15, bpffs mounted, root?
                      |
   load embedded object (aya 0.16, LIBBPF_PIN_BY_NAME)
                      |
   attach tracepoint sched:sched_process_exec
                      |
   pin: tap_link (FIRST), tap, exec_events, loss_stats
                      |
   chown pins to $SUDO_USER -> exit (nothing resident)
                      |
                      v
   [kernel] exec event -> ExecEvent{ts,cgroup,tgid,pid,comm}
              |                        |
   exec_events ring (1 MiB)    loss_stats array
              |                 offered/dropped/submitted
              v
   zyclanium (default run): drain ring, print lines
   zyclanium status: counters + loss certificate
                      |
            sudo zyclanium detach
                      |
   unpin link FIRST -> sweep the rest -> gone
```

- the object is built from ebpf/src/main.rs (pure Rust, aya-ebpf
  0.3, cross-compiled bpfel-unknown-none by the nested nightly in
  build.rs) - no C, ever
- the record layout (40 bytes, repr(C)) is single-sourced in
  src/ebpf/event.rs; the kernel crate compiles the same file via
  #[path], so the ABI cannot drift
- the loss certificate is the honesty core: offered = submitted +
  dropped must hold; a drop is counted in the kernel, never
  hidden in userspace

## the future probe family (named, pending, NOT claimed)

| probe | milestone | what it adds |
|---|---|---|
| sched_process_exec | M0a (shipped) | process exec events |
| sched_process_fork | M0b+ | the tree's edges |
| sched_process_exit | M0b+ | post-mortem rows |
| sched_stat_runtime | M0c+ | per-task CPU time |
| sched_stat_wait | M0c+ | runqueue wait (the WAIT column) |
| mm_page_alloc | later | page allocation pressure |
| block_rq_complete | later | block I/O per process |

every probe lands with the same discipline: one tracepoint,
end-to-end, verified, before the next.

## the adaptive engine (design goal, honestly labeled)

map sizing derives from the host at attach: nproc drives per-CPU
fan-out, a memory budget caps the total, and the chosen
resolution is reported by doctor and status. there is no
hardcoded core-count limit anywhere in the code. "100M cores /
trillions of events" is the design target, not a tested claim:
no machine of that size exists to test on. what is proven today:
the engine holds no hardcoded limit, bounds itself by memory, and
reports its actual resolution and losses honestly.

## the theme axes (scaffolds shipped, renderer in M0b)

--theme-colors is the skin (8 locked palettes, spaceship
#a855f7 default). --theme-framework is the bones (5 locked
layouts, deepsea default). the two axes are independent: any
palette rides any framework. the M0b vision tree renders through
the custom terminal layer (termios raw mode + an ANSI writer, no
crossterm/ratatui), sibling-sorted CPU% descending, pan/scroll
with arrows, t cycles the palette, q quits.

## the build pipeline

- root: stable 1.98.1, edition 2024, musl release lane
  (x86-64-v3/v4 profiles), the aya 0.16 userspace behind the
  default `ebpf` feature
- ebpf/: detached workspace, dated nightly-2026-09-18 pin,
  aya-ebpf =0.3.0 exact, repo-local bpfel-unknown-none.json
  (atomic-cas), -Z build-std=core, cpu v3, BTF debug info
- build.rs drives the nested cross-build through
  `rustup run <pin> cargo` (env hygiene: RUSTC and wrappers
  stripped), stages and structurally validates the object into
  OUT_DIR, stamps the identity (git hash, UTC build time via
  Hinnant's algorithm, SOURCE_DATE_EPOCH honored)
- ebpf-prebuilt/: the maintainer-built object + manifest.toml
  (BLAKE3 pins for the object and the ebpf/ source tree). A
  registry tarball (no ebpf/ tree) and the release lane
  (ZYCLANIUM_USE_PREBUILT_EBPF=1) stage the tracked object after
  build/prebuilt.rs verifies its pins; a checkout with the ebpf/
  sources always builds from source. Writer:
  scripts/release/refresh-prebuilt.sh; the parity tests in
  src/ebpf/prebuilt.rs ride every cargo test
- the dormant lane (--no-default-features) compiles the honest
  refusals instead of the loader; every eBPF-touching command
  refuses loudly
