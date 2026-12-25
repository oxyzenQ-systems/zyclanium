<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# usage

## the lifecycle

```
sudo zyclanium attach        # once, as root: plant the tap
zyclanium                   # the runtime table every 1s (Ctrl-C to stop)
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
| (none) | the stat table (ZX5-ZX9): per-task CPU time AND runqueue wait (PID, CPU%, RUNTIME(ms), WAIT(ms), COMM) plus the per-cgroup page_alloc and block_io (queued r/w bytes) rate lines, refreshed every --realtime seconds; -v adds the lifecycle event stream (exec/fork/exit) after each tick | live |
| attach | plant the tap (root) | live |
| detach | sweep the tap (root) | live |
| status | pin estate, counters, the complete loss certificate (drop/evict/overflow), the ZX11 map-sizing resolution line | live |
| ZYCLANIUM_PROC_FLOOR=<cpus> | the ZX11 test seam: override the CPU count the map sizing sees (simulates huge machines; production never sets it) | env |
| doctor | the diagnostics report: the BUILD block, the kernel/BTF/BPF fs/root/tap rows, the eBPF verdict, the warnings | live |
| sig | the depth-matrix self-check: six depths, the provenance report. The report is the verdict surface (the zyntralium shape): it prints once and the exit code carries the class - AUTHENTIC exits 0, UNSIGNED and TAMPERED exit 1, no second error line | live |
| --check-update | release check | honest refusal |
| show-process PID | focused process view: the pid's subtree from /proc's parent map, runtime-annotated, tree-rendered (dead pid = loud refusal) | live |
| show-cgroup ID | focused cgroup view: the id's page-alloc activity + hot rows (dead id names the fix) | live |
| list-available-cgroups | cgroup listing | refusal (pending) |
| help [topic], -h, --help | the reference (the family layout); with a topic or after a command, that command's block alone | live |
| -V, --version | the version report: build label, commit, signature, depth-matrix | live |

## flags

a flag rides before or after the command - `zyclanium
--print-json status` and `zyclanium status --print-json` are
the same line. `zyclanium help status` and `zyclanium status -h`
print the same block.

| flag | range/default | M0a |
|---|---|---|
| -v, --verbose | off | live (traces) |
| --realtime SECONDS | 1..30, default 1 | live: the runtime table's tick interval (the TUI cadence rides the same flag at M0b) |
| --depth N | 1..6, default 6 | parsed; the tree render is M0b |
| --no-color | off | live: forces both output lanes plain (the report paint, the error line) |
| --force-color MODE | rgb256, oklab (default), legacy | parsed |
| --reset-terminal | - | live: the emergency 5-layer recovery |
| --print-json | off | live on doctor, status, sig, the run |
| --theme-colors NAME | 8 names, spaceship default | parsed + validated |
| --theme-framework NAME | 5 names, deepsea default | parsed + validated |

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
planted tap, without root, and under a redirect; the tty-gated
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

```
$ zyclanium --print-json status
{"status":{"tap":"detached"}}

$ zyclanium --print-json doctor
{"doctor":{"verdicts":[{"check":"kernel","evidence":"...","pass":true},...],
            "warnings":["..."],"build":{"version":"...","commit":"...",
            "variant":"...","built":"...","rustc":"...","profile":"..."}}}

$ zyclanium --print-json            # the run: one object per line
{"event":{"tgid":42,"pid":42,"cgroup_id":1234,"comm":"ls"}}
```

## Ctrl-C

the M0a stream exits on Ctrl-C (SIGINT), the universal
convention. the M0b TUI adds q as the in-app quit; Ctrl-C keeps
working there.

## the package lane (build a release package, end to end)

the zyntralium release template at M0a scale: one command builds,
verifies, proves, packages, checksums, and self-verifies.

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
   package manifest with provenance + digests, the claims
   ledger, the byte-identity record) - the member list pinned by
   a tripwire
7. checksums: SHA-512 + SHAKE256 always, BLAKE3 (b3sum) when
   installed
8. the detached GPG signature when key material is configured
   (the ZYCLANIUM_GPG_SEC secret or the pinned maintainer key
   locally); otherwise checksums-only - a release is never
   blocked on signing configuration, and the fallback is loud
9. self-verification: the tarball is extracted to a temp dir, the
   sha512 is re-checked, and the packaged binary's `-V` runs
   from inside the extraction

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
  law (prefix + sign-off + language), live as the pre-commit hook
