<!-- SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# zyclanium project laws

<!-- name-case-law: this file names the illegal forms -->
these are contracts, not preferences. a violation is a bug even
when the code compiles and the tests pass. the skeleton is the
zyntralium rules template; the laws below it are zyclanium's own.

## the read-only contract (never-be)

zyclanium NEVER implements kill, renice, signal, write,
sched_setscheduler, setrlimit, ptrace writes, or ANY
process-control feature. this is a never-be fence, not a TODO.
no BPF program zyclanium loads ever holds a write-side helper. a
feature request for control-plane capability is closed, not
roadmapped. read-only is the product. the daemon fence is the
same family: no daemon, no background service, no systemd unit,
no config file, no REST API, no network listener - attach plants
pins and exits; the kernel holds the oQs-ZADC. zero config: CLI flags
only.

## source tree layout

`src/` carries exactly one file at its root: `main.rs`. every
other module lives in a directory with a `mod.rs`. no loose
`src/foo.rs` files, ever. the tree is the architecture:

```text
src/cli        the hand-rolled parser (mod.rs) + the near-miss suggester (suggest.rs)
src/commands   the dispatch + the command bodies (run, status, doctor,
               sig, the focused views, the cgroup listing)
src/ebpf       the loader (parse, load, attach, pin, sweep), the stat-lane
               readers, the sizing law, the prebuilt lane's reader
src/error      the one error type
src/info       -V, sig, the depth-matrix signature, the help authority
src/json       the hand-rolled writer (+ the pure escaper core)
src/output     the ink tiers + the terminal capability ladder
src/terminal   the TUI terminal lifecycle (alt screen, raw mode, signals, one writer per tty), the 5-layer rescue
src/test_alloc the test-build counting allocator behind the
               steady-state churn pins (the renderer's per-frame
               allocation count stays constant over identical data -
               a measured constant, never claimed as zero)
src/theme      8 palettes, 5 frameworks (the oklab engine)
src/tui        the interactive viewport: the session loop, the table and
               tree renderers, the overlays, the header deck, the pty
               capture battery
src/update     the --check-update lane (the system's curl, the swarm bound)
src/util       the shared small knives
ebpf/          the no_std datapath, its own Cargo.lock
```

### enforcement

`scripts/gates/check-src-root.sh` fails the commit on any loose
file at `src/` root.

## file size

### Rust sources (hard cap 600, no mercy)

a source file past 600 lines is a design bug: split the concern,
do not raise the cap. the scope is EVERY tracked `.rs` file
ANYWHERE in the tree (synced with the zyntralium
NIGHT-improve-44 shape): the checker autodetects the file type
and walks the whole git index - `src/**`, `ebpf/src/**`,
`build.rs` + `build/*.rs`, `fuzz/**`, `proofs/**`, `test/**`,
and any future `.rs` home is covered the day it lands.
untracked-but-present `.rs` files are checked too (respecting
.gitignore), so a new over-cap file fails BEFORE the commit.
no exemptions: a file over the cap is split into modules the
same hour - a pure move, precision kept, gates green in between.
the honest current shape: the largest file
(`src/ebpf/runtime.rs`) is 600; the headroom is for growth
inside the law, not for sloppiness. a file that cannot be split
at 600 is a file whose concern was never named.

### Scripts (hard cap 1000, the marker IOU)

the shell and python scripts cap at 1000 lines each (the
zyntralium NIGHT-lts-2 law; the wider budget is on purpose: a
one-shot harness legitimately bundles its constants, its stage
table, and its verdict plumbing in one self-contained file - but
no script grows unbounded). the largest today is rootfs-pack.py
at 990. past the cap, the concern splits into a lib/ module or
a second script - never a megafile. a script that cannot split
the same hour self-declares with a marker comment:

```bash
# LOC_EXEMPT: <one-line justification>
```

the marker is tracked migration debt: the exemption lives WITH
the file it exempts, removing it means deleting the comment, and
the justification is visible at the top of the exempt file. no
hardcoded allowlist anywhere.

### enforcement

the caps are checked by `scripts/gates/check-loc.sh` (the rust
cap, tree-wide by type) and `scripts/gates/check-scripts-loc.sh`
(the scripts cap with the marker) at commit time - both wired
into `scripts/gate-keepers.sh`, which the CI gatekeepers job
runs wholesale on every push; a violation is a red gate, never
a warning.

## CI runtime caps

every workflow job declares `timeout-minutes` - a lane that hangs
must die on its own. the floor is 5 minutes (the short gate seats;
a cap below it kills honest work on runner jitter rather than on
real failures); the ordinary ceiling is 25 (the package lane); two
lanes carry 45 by the law's own exception and are still bound by
that hard ceiling - miri (an interpreted run is the point of the
lane) and reproducible (two clean builds plus the byte compare).
nothing rides past 45. only the maintenance lanes ride a
`schedule:` trigger (the advisory watch, codeql, the weekly
dependency sentinel, the daily lane janitor): every test lane is
trigger-by-commit on main. the 2-minute local cap (the manual
workflow) keeps the developer side fast and CI owns the heavy
lifting. `scripts/gates/check-timeout-caps.py` holds all three laws
on every push; its `--self-test` walks the verdict matrix over
scratch workflows.

## the rust toolchain pin

one stable (`1.101.0` - the minimum and the default: rust-toolchain.toml,
the Cargo.toml `rust-version` floor, every CI lane, every doc that names a
version) and one dated nightly
(`nightly-2026-09-18` - ebpf/rust-toolchain.toml, the bpf-linker
0.11.1 prerequisite). the pins are held in sync by
`scripts/gates/check-rust-version-sync.sh`, not by memory: a
version string edited in one place and forgotten in another fails
the gate, and the minimum is read against the default directly -
a `rust-version` that is not the stable pin fails by name. the
gate's own `--self-test` walks the verdict matrix over a throwaway
tree on every gate-keepers run, the rust-version row included.
bootstrap-ebpf.sh is the one ladder that installs both
rootless.

## build law - a warning is a failure

`cargo clippy --all-targets --all-features -- -D warnings` and
the dormant lane `-no-default-features` twin must be clean, and
`cargo fmt --check` must pass. a warning is a failed build even
when it compiles - and not only under clippy: `.cargo/config.toml`
carries `-D warnings` in its `[build]` rustflags and in the musl
target block (a target block replaces the build flags, it does
not join them), so every cargo build and test inside this tree
fails on its first compiler warning, on the host and on the musl
lanes alike, with no CI job having to remember the flag. the
nested eBPF build holds the same law through its own
`ebpf/.cargo/config.toml`. `./scripts/build.sh check-all` runs the
whole set under the strict 2-minute local cap.

## the dependency diet

serde, serde_json, serde_derive, tokio, clap, crossterm, ratatui,
anyhow, chrono, async-trait, futures, reqwest, tracing are BANNED
(deny.toml + the gate; `log` is deliberately un-banned - aya 0.16
pulls it transitively, and a ban a legitimate dependency needs is
a ban that lies). the CLI parser is hand-rolled. the JSON writer
is hand-rolled. the terminal layer is custom termios + ANSI. a new
dependency must earn its place in the manifest comments with a
live call-site justification; anything with zero call sites gets
removed. the ban is PERMANENT (night-masterzen-1, the owner's
law). multiple versions of one crate in the graph are denied, and
the crate sources are restricted (deny.toml's sources section).

## the fuzz include law

every fuzz target reaches the code it protects through `#[path]`
includes of REAL tracked src/ files - the same bytes the binary
ships (check-fuzz-includes.sh holds it). a harness that copies
grammar proves nothing about the binary. the proofs and fuzz
harnesses are compiled only in their own CI lanes, so
`scripts/gates/check-harness-refs.py` holds the reference law before
every commit: an item a harness reaches through an included module
must still be a pub item of the included file. the pure cores must stay
std-only and crate-import-free; extracting a pure core
(src/json/escape.rs) is the pattern, inventing a lib target is
not. the grown corpus stays untracked (a seed is a contract, a
discovery is not); every crash input worth keeping lands in
fuzz/seeds/ as a named regression anchor.

## the dirty-state law

a source tree is the only thing that ships. cache, bytecode, scratch,
coverage, profiler dumps, editor noise and every credential shape are
host state - produced on the machine that builds, never riding a
commit. Two walls hold it: `.gitignore` stops a careless `git add`,
and `scripts/gates/check-tracked-names.sh` stops the path around it
(`git add -f`, a rename, a tool writing into the tree) by failing the
wholesale run on the tracked path itself, by name - a secret name
(`.env`, `.secret`, `*.pem`, `*.key`, `id_rsa*`, `id_ed25519*`) or a
junk name (`target/`, `*.o` outside `ebpf-prebuilt/`, `*.pyc`,
`__pycache__/`, `core`, `*.orig`, `.idea/`, `node_modules/`, and the
AI assistant scratch class - `agent/`, `codex/`, `.claude/`,
`tool-results/`, `upload/`, `worklog.md`, a rule that exists before
the first such tool writes beside this tree). The two lists mirror
.gitignore
by design: a pattern added there joins the gate in the same change.
Every pattern is checked against the tracked tree - `git ls-files -i
-c --exclude-standard` must print nothing, so no rule can ever hide
a real tree member.

## the supply-chain scope law

the weekly maintenance lane may only modify Cargo.lock files - the
scope lock is enforced at the diff (untracked additions count).
the RustSec sentinel is fail-closed: a scanner that cannot run is
a RED verdict, never a green; commit what can be fixed, then fail
hard. the lane ships as a reviewable PR (branch chore/deps-weekly-
YYYY-MM-DD), never straight to main, and the lane hygiene trio
keeps the queue clean.

## the pricing parity law

the commercial ladder lives in COMMERCIAL_LICENSE.md; the README
mirrors the tier table; the two files must read the same figures
(check-readme-prices.sh holds the parity, and a retired figure
echoed into README is the same drift class as a stale one). the
ladder is aligned with zejtron exactly: the OEM tier is $99,999/year
or $169,999 one-time + $34,000/year maintenance.

## documentation disclaimer

after any change, update every doc that references what changed.
stale docs are a bug. the CLAIMS_VERIFICATION.md table and the
code it describes cannot disagree. a capture-dependent asset
(screenshot, demo capture) carries its session stamp and the
standing disclaimer: the text contract is the source of truth.

## tell once (no duplication)

one fact, one home. the JSON shapes live in USAGE.md, not in
USAGE.md and the README; the claims live in the claims ledger,
not in the ledger and the changelog prose; the package recipe
lives in scripts/release/package-release.sh, and the release
workflow CALLS it, never re-implements it. a second copy of a
fact is a stale copy waiting to happen.

## language discipline

pure English everywhere: code, comments, docs, commit messages,
CLI output. no emoji in any repo file, and none in any commit
message (the commit gate checks both surfaces).

### enforcement

two gates hold the tree and one holds the message.
`scripts/gates/check-emoji.sh` (the zyntralium sweep's classes: the
astral emoji blocks, misc symbols and dingbats, misc technical, misc
symbols and arrows, both variation selectors, the zero-width joiner;
the typographic house style - prose arrows, box drawing, the dashes,
the ellipsis, the bullet, the math operators - never flags).
`scripts/gates/check-language.sh` holds English itself: non-Latin
scripts in any tracked text file, with one exemption - intentional
Unicode coverage data declares itself with a marker comment, and the
exemption lives with the file it exempts, never in an allowlist:

```rust
// NON_LATIN_FIXTURE: <one-line justification>
```

- and Indonesian vocabulary (the real-world leak: a directive quoted
verbatim into a comment), with no exemption at all. The commit-msg
hook (`.githooks/commit-msg`) holds the message to a stricter class
than the files - emoji and arrows alike, the history is read in
plain text.

## project name casing

the name is `zyclanium` - lowercase, always: code, docs, CLI
output, -V, the TUI, commit subjects, file paths. `Zyclanium` and
`ZYCLANIUM` are illegal in every context. the one exception
family: the identifier-attached form (`ZYCLANIUM_GIT_HASH` as an
env prefix) and banner comments opening with the all-caps name -
the nginx/curl convention. `oQs-ZADC` is a proper identifier
and keeps its exact spelling, capitals included. prose may start
a sentence with the lowercase name rather than capitalize it:
rewrite the sentence if it reads badly.

### enforcement

`scripts/gates/check-name-case.py` fails the commit on any
illegal casing; this file names the forms.

## the commit law

one task = one commit. the message starts with
`Internal research: night-<task>. <description>` in pure English,
and ends with the maintainer Signed-off-by trailer. no emoji in
any repo file. versions, tags, and publishes are owner-owned: an
agent never bumps, never tags, never publishes. the message law
is enforced at commit time (the commit-msg hook), not reviewed
after the fact.

### the attribution law

a tool vendor's attribution line never rides a commit: an AI the
owner built may co-author (the `oQs-` agent family is the owner's
own), a third-party vendor's AI may not - by name at the head of
the trailer value or by a vendor domain inside the address, under
every attribution key, wherever the line sits in the message.
`scripts/gates/check-commit-trailers.sh` holds it at two seats: the
commit-msg hook (the message file git hands it, right after the
message law) and the wholesale gate-keepers run (its fixture matrix
first, then the commits - the tip, or every commit of a push when
the CI lane hands over the range). history is never rewritten; a
vendor line already on `main` is reported for the owner's
decision, never amended away.

## manual workflow

the owner loop, before every commit: `./scripts/build.sh
check-all -q` (the 2-minute local cap) and
`./scripts/gate-keepers.sh` - a skipped gate is a failed gate.
the commit-msg hook self-installs on the first gate-keepers run
(core.hooksPath=.githooks) and holds the message law and the
attribution law - it judges the message file git hands it, where a
pre-commit hook runs before the message exists (the commit gate's
self-test, run by gate-keepers, proves the hook live in a
throwaway repository). the
package lane is one command (`./scripts/build.sh package`) and
carries its own proof.

## release honesty

never claim something works that was not verified by a real
command. unimplemented surfaces exit non-zero with an honest
refusal, never a silent no-op. no fabricated checksums, no fake
logos, no invented benchmark numbers, no "up to 87%" style
marketing claims without the measurement behind them. design
goals are labeled design goals, not capabilities. the claims
ledger (docs/CLAIMS_VERIFICATION.md) is the single source of
truth for what is verified, pending, and not claimed; a release
ships its proof pack (the manifest, the ledger, the
byte-identity record) so the artifact carries its own evidence.

## test discipline

### forbidden: tautological version assertions

a test that asserts the version equals a literal both the test
and the code read from the same constant proves nothing. read
the constant, compare against the source the constant came from
(Cargo.toml), or do not test it.

### forbidden: test-on-test meta-pattern

tests that test the test helper prove the helper, not the
product. a helper earns coverage by being used in real tests.

### allowed: dynamic version assertions

the version report test greps the RUNNING BINARY's `-V` output
for the Cargo.toml version read at test time - two independent
sources, one assertion.

### allowed: historical CHANGELOG assertions

a test may pin "the changelog names the current version" - it
catches the forgot-to-changelog class without duplicating prose.

### enforcement

the suite runs both feature lanes (`--all-features` and
`--no-default-features`) - the dormant lane's refusals are
tested as refusals, and CI runs both on every push.

## the platform law

Linux only, kernel >= 5.15 LTS, forever. no other OS, ever. no
GPU monitoring. no network monitoring (zyntralium owns that
domain). the release lane is amd64-v3 native musl (no glibc/GNU);
local builds may also target x86-64-v4; arm64 is not built. the
package platform field is `linux-amd64-v3-musl` - never the bare
triple (the zyntralium naming law); the -C target-cpu=x86-64-v3
flag lives in the musl target config, so the name is a build
fact.
