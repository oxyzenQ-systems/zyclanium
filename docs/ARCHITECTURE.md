<!-- SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# architecture: oQs-ZADC (Zenlysium Adaptive Dynamic Curiosity)

one name for two things, by the owner's law: the architecture and
the eBPF engine are the same identifier. this document describes
both.

## the attach chain (implemented, verified by the test tree)

The M0a core was one probe and a ring; the shipped chain plants the
whole probe family (the table below) through the same steps.

```
            sudo zyclanium attach
                      |
   kernel floor >= 5.15, bpffs mounted, root?
                      |
   resolve the sizing law (the maps' entries are replaced before the
   kernel allocates them; a machine the budget cannot fund is refused)
                      |
   load embedded object (aya 0.16, LIBBPF_PIN_BY_NAME)
                      |
   attach seven tracepoints: sched_process_exec, sched_process_fork,
   sched_process_exit, sched_stat_runtime, sched_stat_wait,
   mm_page_alloc, block_bio_queue
                      |
   for each probe: pin its link FIRST, then its program; the maps pin
   by name under /sys/fs/bpf/zyclanium (7 programs, 7 links, 6 maps)
                      |
   chown pins to $SUDO_USER, ensure kernel.sched_schedstats=1
   (the previous value recorded) -> exit (nothing resident)
                      |
                      v
   [kernel] lifecycle event -> TaskEvent{kind,ts,cgroup,tgid,pid,comm}
              |                               |
   exec_events ring (1 MiB)   loss_stats array (offers/overflow per lane,
              |                ring reservations dropped)
              |                runtime_ns / wait_ns / page_alloc /
              |                block_bytes per-CPU maps
              v
   zyclanium (default run): the stat table, or the viewport on a
   terminal; -v appends the lifecycle stream after each tick
   zyclanium status: counters + loss certificate
                      |
            sudo zyclanium detach
                      |
   sweep the link pins FIRST -> sweep the rest -> gone
```

- the object is built from ebpf/src/main.rs (pure Rust, aya-ebpf
  0.3, cross-compiled bpfel-unknown-none by the nested nightly in
  build.rs) - no C, ever
- the record layout (48 bytes, repr(C): kind, ts_ns, cgroup_id,
  tgid, pid, comm[16]) is single-sourced in src/ebpf/event.rs; the
  kernel crate compiles the same file via #[path], so the ABI
  cannot drift
- the loss certificate is the honesty core: offered = submitted +
  dropped must hold; a drop is counted in the kernel, never
  hidden in userspace

## the probe family (one per milestone, verified before the next)

| probe | milestone | what it adds |
|---|---|---|
| sched_process_exec | M0a (shipped) | process exec events |
| sched_stat_runtime | ZX5 (shipped) | per-task CPU time (the RUNTIME column) |
| sched_stat_wait | ZX6 (shipped) | runqueue wait (the WAIT column) |
| sched_process_fork | ZX7 (shipped) | the tree's edges (parent->child) |
| sched_process_exit | ZX7 (shipped) | post-mortem rows |
| mm_page_alloc | ZX8 (shipped) | page-allocation rate per cgroup (pages/s) |
| block I/O | ZX9 (shipped) | queued block I/O bytes per cgroup (read/write split) |

every probe lands with the same discipline: one tracepoint,
end-to-end, verified, before the next.

## the ZX5 runtime lane (shipped)

the `sched_stat_runtime` tracepoint fires on every CFS accounting
update, and its record has TWO eras, verified against the real
kernel sources: the fixed era (5.15 through 6.12) is
`entry[8], comm[16]@8, pid@24, runtime u64@32` (5.15 carries a
trailing vruntime field 6.1+ dropped; it is never read); the
dynamic era (6.16 through 7.4, where `comm` became a `__string`)
is `entry[8], __data_loc@8, pid@12, value u64@16`. the probe
discriminates on the word at offset 8 (ASCII comm bytes read as a
huge u32, a data_loc as a small one) and reads its era's offsets
(src/ebpf/event.rs, `stat_offsets`); the kernel-witness battery
caught the 7.4 wait lane reading string bytes as pid before the
law existed. the probe reads the RECORD's pid (not the
current-task helper: the event can fire against a remote task on
another CPU's tick, where the helper would name the wrong process)
and accumulates into `runtime_ns`, an LRU PERCPU hash
(pid -> u64 ns; 16384 rows is the compile-time capacity, replaced
at attach by the sizing law's resolution). per-CPU is the correctness core: each
CPU updates only its own slot, so there is no cross-CPU
lost-update window; the userspace aggregator (src/ebpf/runtime.rs)
sums the per-CPU rows and diffs against the previous tick.

the honesty pair rides the loss array: RUNTIME_OFFERS (every event
the kernel offered — the tracepoint is emitted UNCONDITIONALLY, so
zero on a busy host means the kernel is not firing it at all: a
real failure, not a knob) and RUNTIME_OVERFLOW (map inserts that
could not land; the rows undercount by exactly that count). both
surface in `status` (text and --print-json) and the table's footer.
the WAIT lane answers to kernel.sched_schedstats instead (the
static key gates sched_stat_wait at runtime; CONFIG_SCHEDSTATS
compiles it in): attach ensures the knob is 1 as root and records
the old value, detach restores it, and doctor/status/the footer
state "schedstats off - WAIT unavailable" loudly when the gate is
closed (src/ebpf/schedstats.rs).

## the ZX8 page lane (shipped)

mm_page_alloc fires in the allocating task's own context, so
bpf_get_current_cgroup_id() is the exact attribution. the probe
reads ONLY order@8 from the record (pfn u64@0 precedes it; gfp
follows and WIDENED from gfp_t/u32 to unsigned long/u64 in v7.4 -
nothing after `order` is ever touched, which is why the ABI holds
from 5.15 through 7.4). each hit adds 2^order PAGES into
`page_alloc`, a pinned Lru per-CPU hash keyed by cgroup id (4096
rows compiled in, resized at attach by the sizing law): a rate
(pages/s per cgroup), not the /proc RSS snapshot.
the honesty pair (PAGE_OFFERS / PAGE_OVERFLOW) rides the loss
array; the default run prints the page_alloc line (top cgroups,
pages/s); status + --print-json carry the pair and the per-cgroup
rows.

## the ZX9 block lane (shipped, and why NOT block_rq_complete)

the owner's sketch named block_rq_complete; the shipped lane uses
block_bio_queue instead, for two verified reasons. first,
rq_complete fires in IRQ/softirq completion context, where
bpf_get_current_cgroup_id() names the interrupt's cgroup, not the
I/O owner's - per-cgroup attribution there would be fabricated
data (the exact gimmick this project refuses to ship). second,
rq_complete's record layout changed in v6.12 (an ioprio field was
inserted, shifting rwbs). block_bio_queue fires in the submitting
task's own context (the cgroup is exact) and its record is
byte-identical across 5.15/6.8/6.12/7.4: dev u32@0, sector
u64@8, nr_sector u32@16, rwbs[8]@20, comm[16]@28 - only
nr_sector@16 and rwbs[0]@20 are read.

the lane measures QUEUED I/O bytes per cgroup (stated in the
docs and the footer, never implied as completed bytes): each hit
adds nr_sector*512 bytes into block_bytes, a pinned Lru per-CPU
hash keyed by cgroup id whose value is two 64-bit words: read bytes
at [0] (rwbs[0] 'R'/'A'), write bytes at [1]. The totals are cumulative since
each entry's birth and each direction wraps on its own 64-bit
wheel, so the userspace aggregator's wrapping diff is exact and a
read total can never leak into the write column (night-oQs-1
retired a packed 32-bit-halves shape whose fourth-billionth read
byte carried a phantom 4 GiB into the write column). the default
run prints the
block_io line (top 5 cgroups, r/w bytes per second in SI); status + --print-json
carry the honesty pair and the per-cgroup rows.

## the complete loss certificate (ZX10, shipped)

the certificate counts every way the oQs-ZADC can go blind, and every
number is reported:

  drop     the ring's failed reservations (DROPPED): kernel-side,
           exact. rendered in the tick footer's `loss:` line and
           status.
  overflow the four rate maps' failed inserts (the *_OVERFLOW
           slots): kernel-side, exact, summed in the `loss:` line.
  evict    LRU rows reclaimed while live. eBPF has NO eviction
           hook - a kernel counter would be a lie. the detection
           is userspace: the aggregator diffs consecutive key-sets;
           a stat-map pid that vanished without an exit event (the
           lifecycle ring supplies the exclusion set) is an
           eviction. the count is a LOWER BOUND (an
           evicted-then-reinserted key looks alive again) - stated
           in the footer, never implied exact. a vanished
           cgroup-map key counts as one (destruction and eviction
           are indistinguishable from the map alone; the
           certificate names the ambiguity).

status renders `loss: drop=N evict=<reader-session> overflow=K`
(the status one-shot cannot see a running reader's session count;
the live number rides the default run's footer and the one-shot snapshot),
and --print-json carries the loss block. the witness battery
asserts the line renders and that a drop>0 burst is REPORTED (the
point is the honesty, not the drop: drop=0 under the burst is
also a pass - the certificate is exact either way).

## the ZX11 sizing law (shipped): the oQs-ZADC knows its limits

"the engine knows its limits" - the maps are sized from the machine, under
a budget, and the resolution is reported on every surface. the
law lives in src/ebpf/sizing.rs:

- the budget is the machine's (night-cybermaster-1): the floor
  is 67108864 bytes (67.1 MB) total, worst case, across the four rate maps
  (runtime_ns, wait_ns, page_alloc, block_bytes); a host with
  more memory funds MemTotal / 256 (under half a percent of the
  machine's memory), so the engine scales to any core count the
  host's memory can carry - 100 million CPUs resolve on a host
  whose memory funds them, and the same count on an 8.6 GB
  (2^33 bytes) host is refused with the budget named. the limit is the kernel's
  memory, never a constant of zyclanium's. the worst-case form
  is conservative: entries x possible_cpus x (key + value + 32
  bytes of kernel overhead), saturating - a product past u64
  reads as the refusal it is, never a wrapped fit.
- the aim: cpus x 64 proc-keyed slots (floor 1024 on normal
  machines), 1024 cgroup-keyed slots.
- the ladder: if the aim busts the budget, halves until it fits.
  the budget law WINS over the comfort floor: a 100k-CPU machine
  at the floor budget gets "proc-keyed 3 slots - tracking top 3
  procs/CPU" (45.6 MB), and the report line says exactly that.
  the hard refusal fires only when even one slot per CPU per map
  busts the budget (u32::MAX CPUs: attach refuses with the
  numbers).
- the seam: ZYCLANIUM_PROC_FLOOR overrides the CPU count for
  tests and simulations (a production machine never sets it);
  non-numeric or zero values refuse loudly. the memory side of
  the law is unit-pinned through resolve_for_host over a supplied
  MemTotal (1.13 PB funds 4.40 TB - 2^50 and 2^42 bytes; 8.6 GB
  stays at the floor).

attach resolves BEFORE the load (aya's map_max_entries replaces
the maps' compile-time capacities before the kernel allocates
them - the footprint is the resolved one); status prints the
resolution line (or the refusal) whenever the oQs-ZADC is attached;
doctor carries the sizing verdict with the same evidence; the
attach banner carries the line too.

the attribution scope, honestly: the runtime map is keyed by pid
(the task id), not tgid — the kernel tracepoint record carries pid
only. the table renders one row per task; thread grouping (the
tree view) is the fork/exit lane's (ZX7) job, not guessed here.

## the adaptive engine (design goal, honestly labeled)

map sizing derives from the host at attach: nproc drives per-CPU
fan-out, a memory budget caps the total, and the chosen
resolution is reported by doctor and status. there is no
hardcoded core-count limit anywhere in the code. "100M cores /
trillions of events" is the design target, not a tested claim:
no machine of that size exists to test on. what is tested today,
on real kernels (5.15 GA / 6.8 GA / mainline 7.4, KVM boots, the
kernel-witnesses CI lane): the full probe battery - the lifecycle
stream delivers real exec events (the recorded rows are in
[docs/CROSS_DISTRO_RESULTS.md](CROSS_DISTRO_RESULTS.md)), forks and
exits reconstructed, non-zero runtime and wait under load (the wait
totals physically exact on 5.15/6.8), page-alloc offers moving,
the loss certificate rendering with its invariant holding - and
the ZX12 scale stress: 10,000 live processes held concurrently
against the oQs-ZADC, the certificate rendered, three bounded
reader ticks inside the 120 s hang bound, RSS under 537 MB, all
10k fork+execs offered. what is ALSO proven honestly: a
100k-CPU machine (simulated through the ZYCLANIUM_PROC_FLOOR
seam) sizes down to top-3 procs/CPU under the 67.1 MB floor
budget - the engine bounds itself and says so; 100 million CPUs
are proven by the pure sizing core as math (they resolve when
the host's memory funds them and are refused when it cannot),
not on hardware - the design target beyond the witnessed scale
is untested and labeled as such.

## the theme axes (the renderers and the interactive loop)

--theme-colors is the skin (8 locked palettes, `oQs` / #a855f7
default). --theme-framework is the bones (5 locked layouts,
`oQs-cosmic` default). the two axes are independent: any palette
rides any framework.

the render stack, all in-tree, no crossterm/ratatui:

- src/tui/line.rs - the display-width text layer: one cell is
  what the terminal says it is (a CJK glyph covers two cells,
  combining marks none), rows are built as full-width lines with
  fixed columns that clip with a `>` marker and pad with spaces,
  and the pan slices by display cells, never splitting a glyph;
- src/tui/render.rs - the diff renderer: cell-grid double
  buffer, dirty map, jump-only-delta emitter, SGR cache (it
  survives cursor jumps), the idle skip (a repeat frame emits
  zero bytes - unit-pinned); the back buffer starts blank every
  frame, so a shrunk row or estate erases its own tail - a
  stale half-glyph cannot ghost (unit + pty-pinned);
- src/tui/view_table.rs - the tabular view (PID, CGROUP, CPU%,
  RUNTIME(ms), WAIT(ms), RSS (SI bytes: KB/MB/GB/TB/PB), STATE,
  COMM by tier; top-N = the
  viewport's height minus its own header line and the frame's
  reserved footer row (the last data row never lands on the
  footer), the scroll window rides the render's measured budget, the
  memory rungs; the
  unknowns render as `-`, never a fabricated 0);
- src/tui/view_tree.rs - the vision tree as a tree-table (box
  connectors, the depth limit 1..=6, sideways pan, the metric
  columns right-aligned at one fixed cell for every row whatever
  the indentation; the ZX18 sibling law: the session's sort
  metric desc - cpu by default, the s key cycles cpu, mem, time,
  wait - the ties to a total order, CPU keeping runtime then PID
  asc; an unread RSS sinks below the read ones; stable);
- src/theme/colors.rs - the color engine: ONE pipeline, oklab
  (Ottosson both ways, the emphasis ladder dims lightness with
  the hue anchored), emitted as 24-bit SGR - no 256-color cube
  rung, no 16-color classic rung (the owner's one-default-forever
  law); the capability ladder decides only whether a stream may
  carry escapes (NO_COLOR/--no-color plain);
- src/tui/cosmic/mod.rs - the frame's flesh: the header's metric
  lines (cpu, mem, load, runqueue, the page-alloc and block-io
  rates, the loss line - every segment lands whole behind its
  separator or not at all: a label, its gauge and its value
  ride together, a narrow terminal drops the tail segments
  whole, nothing overflows), spaceship's bar gauges, oQs-cosmic's
  luxury deck (the cpu line with the thread count and the
  per-thread pipe grid on top - every row flush with the right
  edge, the gauges grown by the slack, the grid folded on a short
  terminal - then the SI memory and swap decks with the swap
  kinds from /proc/swaps, the rates row; the floor notice
  `ups the screen, too small` floats centered over the frame
  under 87x25 cells), the
  footer (the loss certificate, the schedstats verdict with the
  loud WAIT-unavailable truth, the theme, the keys), and the
  palette ramp registered as styles (mono registers none;
  every framework wears the ramp
  never wears an accent);
- src/tui/stats.rs - the host sampler: pure parsers over
  /proc/stat, /proc/meminfo, /proc/loadavg and /proc/uptime (the
  CPU gauge is a
  real interval delta - the first sample dashes the cpu gauges
  out while its mem/swap, load, runqueue and uptime reads are
  real, and ride the session's frame 0) plus the
  kernel.sched_schedstats knob's state (the WAIT verdict's
  source);
- src/theme/framework.rs - the five frames: oQs (hadal), spaceship
  (orrery), focus (vellum), cyberblade (spire), and oQs-cosmic
  (the luxury deck over the same hadal tree, the default);
  pairwise-distinct
  by test, and the CLI refusal names the legal set;
- src/terminal/ - the TUI's terminal lifecycle, no TUI framework:
  lifecycle.rs enters in a fixed order (the terminal's writer
  seat, the exit signals delayed, alternate screen + cursor
  hidden, raw mode, the clear before frame 0, the handlers, the
  panic hook) and leaves the same way on EVERY exit path (q, an
  error, a drop, SIGINT/SIGTERM/SIGHUP/SIGQUIT with 128 + signal,
  a panic, a second signal into a wedged tick); owner.rs is the
  one writer per terminal (an flock by the terminal's device
  number, a refusal naming the holder's pid); raw.rs keeps the
  kernel's own termios for the restore (never a library's
  reshaped copy, which a raw tcsetattr misreads); screen.rs
  owns the 1049 / cursor / clear / restore bytes through write(2);
  signal.rs flips atomics only (the handlers install without
  SA_RESTART, so a signal ends the key wait at once). The pty
  capture battery (src/tui/pty_capture/) re-executes the test
  binary on a pty slave in a new session and reads the frames
  back through a miniature VT.

the focused modes are live (src/commands/focused.rs):
show-process <PID> builds the subtree from /proc's PPid map,
annotated by the runtime map (a dead pid is a LOUD refusal
before the oQs-ZADC is touched); show-cgroup <ID> lists the cgroup's
live tasks - every task whose /proc/<pid>/cgroup names the
cgroup's v2 path, resolved through the listing below - and falls
back to the page-alloc map's hot rows, labelled as such, on a
host with no v2 tree (an id live nowhere names the fix). both
render through the tree renderer, non-interactive. the
interactive viewport rides src/tui/session.rs on a terminal: the
first tick runs before the first frame (a full redraw over the
cleared alternate screen) and the host sampler's first read rides
with it - the no-interval gauges (the mem/swap byte pairs, load,
runqueue, uptime) are real on frame 0, only the delta gauges (cpu,
the per-core ribbon) dash until the first tick - keys are waited
for between ticks (a
key paints the moment it lands; t cycles the palette, f the
framework, s the sort metric (the loop re-sorts the current
answer in place the moment the key lands), arrows
scroll - the window floors at the data's tail: the tree's
data length counts the root's own row and the viewport is the
budget the render measured, so the last row is always reachable
(the guessed rows-minus-two viewport left proc149/proc150
unreachable), q quits), a resize or a resume clears and repaints
whole; a pipe keeps the one-shot render.

list-available-cgroups (src/commands/cgroups.rs) reads the cgroup
v2 tree from the cgroupfs walk: the root is the `cgroup2` mount
of /proc/self/mountinfo, every directory under it is a cgroup,
its id is the directory's inode number (the kernel numbers a
cgroup with its kernfs node id, which on a 64-bit-inode host is
the inode - so the listing needs no BPF call and no privilege),
and its process count is the lines of `cgroup.procs`. the witness
battery proves the id law live on every matrix kernel: every id
the attached oQs-ZADC reports must be a row of the listing. a host
with no `cgroup2` mount is refused by name.

## the build pipeline

- root: stable 1.101.0, edition 2024, musl release lane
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
  registry tarball (no ebpf/ tree) stages the tracked object after
  build/prebuilt.rs verifies its pins; the release lane and a
  checkout with the ebpf/ sources build from source (the package
  recipe proves the two routes byte-identical), and the opt-in
  ZYCLANIUM_USE_PREBUILT_EBPF=1 stages the tracked object. Writer:
  scripts/release/refresh-prebuilt.sh; the parity tests in
  src/ebpf/prebuilt.rs ride every cargo test
- the dormant lane (--no-default-features) compiles the honest
  refusals instead of the loader; every eBPF-touching command
  refuses loudly
