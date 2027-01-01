<!--
  SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# zyclanium Q&A Record

The claims-discipline companion: the questions a serious reader asks,
answered once, with the source of truth named for every claim. The
sibling project's QA.md owns the format; the answers here are
zyclanium-honest — no borrowed feature claims.

## Q1 - What exactly is zyclanium?

A professional-grade read-only native Linux resource monitor via
pure eBPF: host readiness (`doctor` - kernel version, BTF presence,
bpffs mount, privileges, the schedstats knob and the map-sizing
verdict, all evidence-named), the attach lifecycle (the default run
streams the stat table off a pinned, daemonless kernel tap, and
`-v` adds the exec/fork/exit events; `status` reads the pin state,
event counter, and the loss certificate back), binary identification
(`sig`), and the
emergency terminal restoration (`--reset-terminal`). One static
musl binary, no config files, no daemons, read-only by design —
the kernel writes events, zyclanium prints them. The tagline is
the contract: "Boring and serious."

## Q2 - Is zyclanium suitable for a crates.io release?

`2.0.0-alpha.1` is on the registry (the owner's hand, 2026-12-26)
and the next version walks the same path. The manifest
carries `publish = true`, an include list (the build and nothing
else - no scripts, docs or release tarballs ride the crate) and the
ship-shape metadata (description, repository, keywords, categories,
MSRV pinned at 1.101.0). The registry lane (crates-io.yml) is a
readiness lane: on every `v*` tag it asserts the inventory and runs
`cargo publish --dry-run --locked` - it never uploads. The manual
upload steps live in [PUBLISH-CHECKLIST.md](PUBLISH-CHECKLIST.md).

## Q3 - Why do the commits read "Internal research: ..." instead of conventional commits (feat:/fix:)?

Because this repository is a research workspace, not a product
backlog: every task is an experiment with a verdict, and the prefix
keeps the history honest about that. The full convention: pure
English, no emoji, one task = one commit (micro-commit-push), and
the `Signed-off-by` trailer pins authorship. Enforced by
`scripts/gates/check-commit-gate.sh` on every commit.

## Q4 - How can I trust the performance and resource numbers?

They are measured, not promised. The resource contract
(`scripts/bench/resource-contract.py`, driven by
resource-contract.yml) measures cold start, warmup, resident
memory, run-to-run RSS stability, and throughput on a real runner kernel and
prints an `RRC-VERDICT: PASS|FAIL` line against calibrated bounds;
the report is uploaded as an artifact on every run. The bounds in
the script carry their provenance comment (which run calibrated
them). The KVM witness lane has recorded attach, stream, and detach
on 5.15, 6.8, and 7.4; see
[docs/CROSS_DISTRO_RESULTS.md](docs/CROSS_DISTRO_RESULTS.md) for
the run IDs and kernel versions.

## Q5 - What is the minimum kernel, and what happens below it?

5.15 LTS — the owner's law, stated in `src/ebpf/mod.rs` as the
floor constant. The attach path parses the running kernel release
and REFUSES below the floor with the release named in the refusal
(`src/ebpf/loader/mod.rs`); unit tests pin the parser's behavior.
Older kernels are not "best effort" — they are refused, loudly, by
name.

## Q6 - Where does the supply-chain discipline live?

Three layers, one law: `deny.toml` (cargo-deny: the banned-crate
list, yanked denial, source restriction), `scripts/gates/check-dep-bans.sh`
(the gate-keepers arm — serde, tokio, clap, crossterm, ratatui,
anyhow, chrono never enter the graph), and the weekly maintenance
lane (security-sweep pre/post/verdict + update-deps over every
committed lockfile, scope-locked to lockfiles by the diff gate).
The diet law: every dependency must earn its place; the JSON
parser, the terminal layer, and the CLI parser are hand-rolled for
exactly this reason.

## Q7 - Is the eBPF object the same bytes everywhere?

It is now, and it was not until night-focus-6: back then the honest
answer was "the same bytes on the machine that built it". rustc
embedded absolute host paths in the object's debug info and BTF (the
cargo registry under `CARGO_HOME`, the build-std sources under
`RUSTUP_HOME`, the checkout directory), so one source built a
179616-byte object on one machine and a 180760-byte object on
another, with identical code sections and different string sections.
The ebpf crate trims those paths now (`trim-paths = "object"` in
ebpf/Cargo.toml, `-Zremap-cwd-prefix` in ebpf/.cargo/config.toml),
and the integration suite refuses any surviving host path in the
built object.

The proofs: two checkouts at different paths build the same 170728
bytes; the tracked `ebpf-prebuilt/` object equals a source build
from another path; and the package lane's two-route byte-identity
(nested build.rs route vs direct `cd ebpf && cargo build --release`,
`cmp`
clean, a mismatch refuses the package) still rides every package
run. The reproducible lane goes further on every push: the release
recipe runs twice, the second time in a copy of the tree at another
path with empty build directories, and `cmp` judges the eBPF
object, the musl binary and the whole release tarball.

## Q8 - What does zyclanium NOT do (yet), honestly?

- No arm64 shape ships (the release lane is amd64-v3 musl only;
  the platform law names this).
- The KVM micro-VM kernel-floor lane is proven on 5.15.0-25, with
  additional witnesses on 6.8.0-31 and 7.4.0-070400;
  docs/CROSS_DISTRO_RESULTS.md records the results.
- No fuzz corpus ships beyond the committed seed anchors (the fuzz
  lane runs 60 s per target per push; a grown corpus is deliberately
  NOT committed).
- `--check-update` is implemented and tested against a loopback
  release host through the real `curl` (a 200 release body, a
  redirect, a 404, a 403, an unreadable body, a forged tag, a
  closed port); the live host answers with the real record - a
  verdict when a release exists, the named reason when none does.

Every one of these is a decision with a name, not an accident —
and none of them is claimed as done anywhere in the tree.
