<!-- SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# usage

## the lifecycle

```
sudo zyclanium attach        # once, as root: plant the oQs-ZADC
zyclanium                   # the runtime table every 1s (Ctrl-C to stop)
zyclanium status            # counters + loss certificate
sudo zyclanium detach       # once, as root: sweep the oQs-ZADC
```

after attach, the pins under /sys/fs/bpf/zyclanium are chowned to
the invoking user, so reads (the run, status) never need sudo
again. attach is idempotent: a second attach reports
already-attached; a partial pin set (a crashed attach) is swept
and replanted. detach removes the link pin first, so an
interrupted detach leaves a detached oQs-ZADC, never a half-attached
one.

## commands

| command | what it does | status |
|---|---|---|
| (none) | the stat table (ZX5-ZX9): per-task CPU time AND runqueue wait (PID, CPU%, RUNTIME(ms), WAIT(ms), COMM) plus the per-cgroup page_alloc and block_io (queued r/w bytes) rate lines, refreshed every --realtime seconds; -v adds the lifecycle event stream (exec/fork/exit) after each tick | live |
| attach | plant the oQs-ZADC (root). also ensures kernel.sched_schedstats=1 (the WAIT lane's gate): the report names the action ("schedstats: enabled ... WAIT events ride" / already on / "NOT enabled ... WAIT unavailable" with the fix); the old value is recorded and detach restores it | live |
| detach | sweep the oQs-ZADC (root); restores kernel.sched_schedstats to the value attach recorded ("schedstats: restored ..." / "nothing to restore") | live |
| status | pin estate, counters, the complete loss certificate (drop/evict/overflow), the ZX11 map-sizing resolution line | live |
| ZYCLANIUM_PROC_FLOOR=<cpus> | the ZX11 test seam: override the CPU count the map sizing sees (simulates huge machines; production never sets it) | env |
| doctor | the diagnostics report: the BUILD block, the kernel/BTF/BPF fs/root/oQs-ZADC rows, the eBPF verdict, the warnings | live |
| sig | the depth-matrix self-check: six depths, the provenance report. The report is the verdict surface (the zyntralium shape): it prints once and the exit code carries the class - AUTHENTIC exits 0, UNSIGNED and TAMPERED exit 1, no second error line. `--expect-b3 <64-hex>` turns the D3 row into a real comparison against the published release hash (a mismatch is TAMPERED, D3 named) | live |
| --expect-b3 <64-hex> | off | sig only: the published release hash (`binary_b3` in the package manifest). The binary-self-hash row compares the running image against it; without it the row only reports the fingerprint. A non-digest value or another command is a usage error (exit 2) |
| --check-update | release check: the system's `curl` fetches the GitHub release record (refuses as root) | live: the Update Check report (current, latest, the verdict, the source). The binary carries no TLS stack, so the fetch rides `curl` on PATH - absent curl is named, exit 1. At most one completed exchange per hour per user: inside the window the report says `throttled` and the remaining time, exit 0. No release published, a rate-limited request, an unreadable answer - each is a named refusal, exit 1. Pre-release versions compare by semver order: a `2.0.0-alpha.1` build reports `2.0.0` and `2.0.0-alpha.2` as updates and `2.0.0-alpha.1` or older as current |
| show-process PID | focused process view: the pid's subtree from /proc's parent map, runtime-annotated, tree-rendered (dead pid = loud refusal) | live |
| show-cgroup ID | focused cgroup view: the cgroup's live tasks (every task whose /proc/<pid>/cgroup names the cgroup's v2 path), each annotated with the runtime map's CPU time; on a host with no cgroup v2 hierarchy it falls back to the page-alloc map's hot rows and labels them; an id live nowhere is a loud refusal naming the fix | live |
| list-available-cgroups | the cgroup v2 tree from the cgroupfs walk: ID (the kernel's cgroup id, which is the cgroup directory's inode number), process count, path; needs no root and no oQs-ZADC; refuses by name on a host with no cgroup v2 hierarchy (a v1 or hybrid layout); -v traces on stderr only | live |
| help [topic], -h, --help | the reference (the family layout); with a topic or after a command, that command's block alone | live |
| -V, --version | the version report: build label, commit, signature, depth-matrix | live |

## flags

a flag rides before or after the command - `zyclanium
--print-json status` and `zyclanium status --print-json` are
the same line. `zyclanium help status` and `zyclanium status -h`
print the same block.

| flag | range/default | status |
|---|---|---|
| -v, --verbose | off | live (traces) |
| --realtime SECONDS | 1..30, default 1 | live: the tick interval of the table and of the interactive viewport |
| --depth N | 1..6, default 6 | live: the depth cap of the interactive tree view and of the focused views |
| --no-color | off | live: forces both output lanes plain (the report paint, the error line) |
| --reset-terminal | - | live: the emergency 5-layer recovery |
| --print-json | off | live: one sorted-key JSON object per one-shot command (status, doctor, sig, show-process, show-cgroup, list-available-cgroups, --check-update) and a one-shot snapshot for the default run; a refusal is a JSON error object with the error's own exit code |
| --precision | off | live: the interactive viewport renders the tick's exact page counts and SI byte rates on the rates row - the unit names its window: pages/s at the 1 s cadence, pages/Ns at --realtime N (a three-second total is never labelled per-second) - and the one-decimal gauges (SI byte pairs on the mem/swap gauges, one-decimal CPU), in every framework's head: oQs's bar strata, spaceship's labels, focus's hairline gauges, cyberblade's compact line, oQs-cosmic's decks; a host with no swap dashes the swap gauge (the cosmic swap deck reads `Swap -`), never a 0B/0B; pty-proven live by the capture battery at both cadences and across the five heads |
| --theme-colors NAME | 8 names, oQs default | parsed + validated |
| --theme-framework NAME | 5 names, oQs-cosmic default | parsed + validated |

## --reset-terminal (the emergency 5-layer recovery)

the rescue surface for a terminal a dead TUI left broken (SIGKILL
mid-frame: alternate screen stuck, raw mode still on, mouse
reporting armed, cursor hidden). `zyclanium --reset-terminal`
fires five best-effort layers, in order:

1. ANSI restore — every optional mode OFF (mouse 1000/1002/1003/
   1006/1015, bracketed paste, focus events, kitty keyboard pop,
   synchronized output, alternate-screen leave gated on TERM)
   plus scroll region, charset, autowrap, cursor show, SGR reset
2. ANSI reset — layer 1 plus cursor home, clear screen, purge
   scrollback, home again (the destructive wipe)
3. cooked-termios imposition — zyclanium's own nix code imposes
   the cooked sane flags on fd 0 (the no-crossterm law)
4. `stty sane` — the kernel's own line-discipline definition
5. `reset`, then `tput reset` — the external terminfo utilities

semantics: it is an early return (the cosmostrix lineage) — the
flag wins over any command on the same line, works without a
planted oQs-ZADC, without root, and under a redirect; the tty-gated
layers (3, 4, 5) self-skip when no terminal is on the other side
of the pipe. NOTHING prints after the layers — the clean screen
is the message.

## exit codes

- 0: success
- 1: runtime failure (attach refused, pin unreadable, honest
  refusal of an unimplemented surface); the doctor report also
  answers 1 when a hard verdict fails - its JSON answers 0, the
  verdicts ride in the document; the sig report answers 1 on every
  non-authentic class (the report itself is the verdict surface)
- 2: usage error (unknown flag, bad value, missing argument)

## the JSON shapes (hand-rolled writer, no serde)

The writer (`src/json/`) has two laws: every object's keys are
written in sorted order whatever order the code built them, and
numbers are unsigned integers only (no float formatting exists).
So the same facts always render the same bytes, and a script can
pin a whole object. Each surface wraps its facts in one named
envelope; the bytes below are real output shapes (long values
shortened with `...`).

```
$ zyclanium status --print-json                      # detached oQs-ZADC
{"status":{"oqs_zadc":"detached"}}

$ zyclanium status --print-json                      # attached (sorted keys)
{"status":{"block":{"offers":40,"overflow":1},"dropped":1,"invariant_holds":true,
 "loss":{"drop":1,"overflow":3},"offered":10,"page":{"offers":900,"overflow":0},
 "runtime":{"offers":500,"overflow":0},"submitted":9,"oqs_zadc":"attached",
 "wait":{"offers":300,"overflow":2}}}

$ zyclanium doctor --print-json
{"doctor":{"build":{"built":"...","commit":"...","profile":"...","rustc":"...",
            "variant":"...","version":"2.0.0-alpha.1"},
           "verdicts":[{"check":"kernel","evidence":"...","pass":true},...],
           "warnings":[...]}}

$ zyclanium --print-json                            # the default run: ONE snapshot, then exit 0
{"snapshot":{"block":{...},"interval_ms":1000,
             "loss":{"drop":0,"evict":0,"overflow":0},"page":{...},"ring_error":null,
             "rows":[{"comm":"bash","pid":1834,"runtime_ns":1500000,"wait_ns":250000},...],
             "runtime":{...},"wait":{...}}}

$ zyclanium --check-update --print-json               # a completed exchange
{"check_update":{"latest":"2.0.0","status":"up_to_date","this":"2.0.0-alpha.1",
                 "url":"https://api.github.com/repos/oxyzenQ-systems/zyclanium/releases/latest"}}

$ zyclanium --check-update --print-json               # inside the hourly window: no fetch
{"check_update":{"retry_in_secs":3600,"status":"throttled","this":"2.0.0-alpha.1",
                 "url":"https://github.com/oxyzenQ-systems/zyclanium/releases/latest"}}

$ zyclanium show-process 1 --print-json
{"show_process":{"depth":6,"pid":1,"root":{"children":[...],"comm":"systemd","pid":1,"runtime_ns":...}}}

$ zyclanium show-cgroup 4521 --print-json
{"show_cgroup":{"attribution":"members","cgroup_id":4521,"depth":6,
                "members":[{"children":[],"comm":"alacritty","pid":1834,"runtime_ns":...},...]}}

$ zyclanium list-available-cgroups --print-json
{"cgroups":{"cgroups":[{"cgroup_id":4521,"path":"/user.slice","procs":42},...],
            "count":12,"root":"/sys/fs/cgroup"}}
```

`invariant_holds` is the loss certificate's cross-check: `offered == submitted + dropped`. The kernel counts an offer before it reserves and submits (or drops) the event, so a read landing inside that window sees the offer one ahead - a torn read across three separate counters, not an accounting bug. `status` settles it: up to eight re-reads two milliseconds apart, answering the first snapshot that balances; one that never balances is reported as it is (the settle never hides a real kernel-side accounting bug).

`--print-json` turns the default run into a one-shot: one
interval is read, one `snapshot` object is printed (with or
without a terminal), and the process exits 0 - never the TUI.
The snapshot's `rows` keep the table's order (CPU time
descending, at most 20 rows); the focused views keep the tree's
sibling order (runtime descending, pid ascending on a tie).

`show-cgroup`'s `attribution` says what `members` are: "members"
when the id resolved to a path of the host's cgroup v2 tree (every
live task of that cgroup), "hot-rows" when the host carries no v2
tree and the rows are the tasks the runtime map saw instead.

A refusal under `--print-json` is still JSON: stdout carries
`{"error":{"exit_code":1,"message":"..."}}`, stderr stays empty,
and the exit code is the error's own (1 for a refusal such as a
dead pid or a detached oQs-ZADC, 2 for a usage error, which the
parser reports as prose before the flag is honored).

## the interactive viewport (the terminal lifecycle)

on a terminal (stdout is a tty, no --print-json) the default run
is the interactive viewport: the tree through the diff renderer,
refreshed every --realtime seconds; a pipe keeps the byte-clean
table, and that stream exits on Ctrl-C (SIGINT, exit 130), the
universal convention. The terminal contract, proven byte for
byte by the pty capture battery (`cargo test --all-features
--locked --bin zyclanium tui::pty_capture`; the tests re-execute
the test binary on a pty slave in a new session and read the
frames back):

- enter: the terminal's writer seat first (one zyclanium session
  per terminal - a second one is refused by the holder's pid
  before it touches a byte), then the alternate screen, the cursor
  hidden, raw mode (echo and line buffering off, ISIG kept), the
  clear, the signal handlers. frame 0 is a full redraw over that
  clean slate, never a diff against the shell prompt that was
  there, and the host sampler's first read precedes it: the
  no-interval gauges (mem/swap, load, runqueue, uptime) are real
  on frame 0, only the delta gauges (cpu, the cores) dash until
  the first tick. the cosmic: a header of host gauges (cpu, mem, load,
  runqueue, the page-alloc and block-io rates, the loss line;
  spaceship wears bar gauges, oQs-cosmic wears the luxury deck -
  the cpu line with the thread count and the per-thread pipe
  grid on top, the memory and swap decks in SI under them with
  the swap kinds zram / partition / file the kernel reports,
  the rates row, the uptime on the title's right edge) and a
  footer (the loss certificate,
  the schedstats verdict - "schedstats off - WAIT unavailable"
  when the kernel does not offer the events - the theme and the
  keys). the header's and the footer's segments land whole
  behind their separators or not at all - a label, its gauge
  and its value ride together, and no separator ever lands
  without the value it promises; a narrow terminal drops the
  tail segments whole (the help door goes before the theme,
  the theme before the verdicts) while the loss
  certificate's and the verdict's accent color ride through
  the clip (never flattened to one style).
- keys paint the moment they land (the loop waits for keys
  between ticks, never once per tick): t cycles theme colors, f
  cycles the framework, s cycles the sort metric (cpu, mem, time,
  wait - the tree's sibling lists and the table's rows take the
  metric at once, the highest first; cpu is the default; an
  unread RSS or an unmeasured wait sinks below the measured rows,
  never posing as a zero; the footer names the metric behind the
  help door and the table's sorted column wears the accent),
  up/down scroll (the window floors at the data's tail - the
  last row is always reachable),
  h toggles the help overlay (c closes it too), q quits (exit 0).
- exit: q, Ctrl-C, SIGTERM, SIGHUP and SIGQUIT all leave through
  the same door - SGR reset, cursor visible, alternate screen
  left, the shell's termios back. The signal exits are 130
  (Ctrl-C), 143 (SIGTERM), 129 (SIGHUP) and 131 (SIGQUIT); a
  failing tick restores the same way, and a panic restores before
  its message lands on the shell's screen (exit 101). A second
  exit signal while the loop sits wedged inside a tick restores
  and leaves from the signal's own stack.
- Ctrl-Z hands the terminal back and stops (the shell's screen
  and termios while stopped); `fg` continues the session, which
  retakes the terminal and repaints whole. A resize (SIGWINCH)
  clears and repaints whole.
- TERM=dumb or an unset TERM gets no alternate-screen bytes
  (there they would be noise, not a restore); everything else
  holds.

Only an outside kill can leave a terminal broken (SIGKILL skips
every handler); `zyclanium --reset-terminal` is the recovery.

### the viewport's sizes (the owner's law)

the standard reference is the medium window: 900x600 pixels, which
is 112 columns by 37 rows at the standard 8x16 px terminal cell.
Everything inside the monitor adapts to the terminal it runs in,
in both directions:

- every deck row ends flush with the terminal's right edge when
  the width allows: a deck bar takes its row's whole slack, the
  thread grid grows its gauges with the slack and shares the rest
  between its columns (the cores sit near the left border and the
  last one lands on the right border - no trailing gap);
- a narrow terminal drops whole pieces first (the swap kinds, then
  the free remainder), then shrinks the bar to its floor, then
  falls back to the bare used / total pair; under 24 columns the
  deck degrades to the compact metric line;
- a short terminal folds the thread grid to a one-line summary
  (the count, the hottest thread, the average) and, shorter still,
  drops it so the tree keeps its rows.

the dynamic ambient: when a value jumps hard within ONE tick - a
core going from ten to ninety percent between two ticks, a rise of
40 points or more landing at 50 or above - that value alone changes
color for the tick it bursts: the warning yellow when the burst
lands hot, the error red when it lands at 90 or above. The next
tick without a new rise, the value wears the theme's colors again
(a core that stays at ninety without rising further is hot, not
bursting). The aggregate cpu share follows the same law. Nothing
else on the screen changes color - the theme stays the theme.

the floor is the owner's 700x400 px window: 87 columns by 25 rows
at the same cell. Under either side the frame still paints what
fits and a small floating window rides over it, centered both
ways - `ups the screen, too small` - until the terminal grows
back. The classic 80x24 terminal (640x384 px at the cell) rides
the notice; the medium reference and up never does. Nothing else
changes: the keys keep working, nothing is written, nothing is
signaled.

## the package lane (build a release package, end to end)

the release template's single package command builds, verifies,
proves, packages, checksums, and self-verifies.

```
./scripts/build.sh package        # or: ./scripts/release/package-release.sh
```

what the lane does, in order, refusing loudly at every step that
does not hold:

1. preflight: the pinned toolchain, the musl target, bpf-linker
2. SOURCE_DATE_EPOCH derived from the HEAD commit - one commit,
   one set of build stamps, forever
3. the musl static-pie release build (the embedded eBPF object
   rides the canonical nested pipeline)
4. the binary answers `-V` and `--reset-terminal`
5. the eBPF object byte-identity proof: the nested-route object
   is rebuilt through the direct route and cmp'd - identical
   bytes or the package refuses to ship
6. the flat tarball: the binary, LICENSE, README.md, proof/ (the
   package manifest with provenance + digests incl. the binary's
   BLAKE3 self-hash `binary_b3`, the claims ledger, the
   byte-identity record) - the member list pinned by a tripwire;
   the archive is deterministic (sorted members, the commit's
   mtime, owner 0/0, `gzip -n`), so two package runs of one
   commit build the same tarball
7. checksums: SHA-512 + SHAKE256 always, BLAKE3 (b3sum) when
   installed
8. the detached GPG signature when key material is configured
   (the ZYCLANIUM_GPG_SEC secret or the pinned maintainer key
   locally); otherwise checksums-only - a release is never
   blocked on signing configuration, and the fallback is loud
9. self-verification: the tarball is extracted to a temp dir, the
   sha512 is re-checked, the packaged binary's `-V` runs from
   inside the extraction, and its `sig --expect-b3` accepts the
   manifest's published hash

the release workflow calls the SAME script (the one-writer law:
one recipe, two entry points), after wait-for-ci.sh serializes
against the branch CI of the tagged SHA.

related lanes:

- `./scripts/package/uninstall.sh` - kernel enforcement first
  (sweep the pins before the files), then the artifacts
- `./scripts/dev/generate-evidence-manifests.sh` - the one writer
  of IP-EVIDENCE/manifests/SHA256SUMS
- `bash scripts/ci/cla-dco-gate.sh --self-test` - the CLA/DCO
  verdict matrix (11 cases + the live-mode rehearsal)
- `bash scripts/gates/check-commit-gate.sh` - the commit-message
  law (prefix + sign-off + language), live as the commit-msg hook
  (`.githooks/commit-msg`); `--self-test` runs the verdict matrix
  and the live hook rehearsals (both hook gates) in a throwaway
  repository
- `bash scripts/gates/check-language.sh` - the English-only law over
  the tracked tree (non-Latin scripts behind the
  `NON_LATIN_FIXTURE:` marker only, Indonesian vocabulary never);
  `--self-test` plants both leak classes
- `bash scripts/gates/check-tracked-names.sh` - the second wall
  behind .gitignore: no tracked file carries a secret or junk name;
  `--self-test` force-adds both classes in scratch repositories
- `python3 scripts/gates/check-timeout-caps.py` - the CI runtime
  law over the workflows (every job capped, the floor and the
  ceilings, no schedule on a test lane); `--self-test` walks the
  verdict matrix over scratch workflows
- `bash scripts/gates/check-commit-trailers.sh --check [<range>]` -
  the attribution law (a tool vendor's `Co-Authored-By:` line never
  rides a commit), live as the second gate of the same hook;
  `--self-test` runs the fixture matrix and the range scan
