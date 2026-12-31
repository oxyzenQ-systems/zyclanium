<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# ai agents: read this first

<!-- name-case-law: this file names the illegal forms -->
this repository has laws. they are not suggestions. before you
write a single line, read docs/RULES.md; the short form:

1. read-only contract: zyclanium NEVER implements kill, renice,
   signal, write, sched_setscheduler, or ANY process-control
   feature. this is a never-be contract. an issue asking for one is
   closed, not implemented. the one sanctioned write is the owner's
   order: kernel.sched_schedstats (bent on attach, restored on
   detach, reported on every verdict line) - never add a second
   without the owner's order.
2. lowercase law: the name is `zyclanium` in code, docs, CLI, -V,
   TUI, commit subjects. `oQs-ZADC` is a proper identifier
   and keeps its spelling. `Zyclanium`/`ZYCLANIUM` fail the gate.
3. source-root law: `src/` carries exactly one file at its root
   (`main.rs`). every other module lives in a directory with a
   `mod.rs`.
4. dependency diet: serde, serde_json, serde_derive, tokio, clap,
   crossterm, ratatui, anyhow, chrono are BANNED (deny.toml and
   check-dep-bans.sh hold it). the CLI parser is hand-rolled, the
   JSON writer is hand-rolled, the terminal layer is custom.
5. commit law: one task = one commit, message starts with
   `Internal research:` (one space after the colon) + pure English,
   ends with the maintainer `Signed-off-by` trailer. a tool vendor's
   attribution line (`Co-Authored-By: <vendor AI>`) never rides a
   commit: the owner's own `oQs-` agent is the only co-author line
   (the commit-msg hook and scripts/gates/check-commit-trailers.sh
   refuse the rest). versions and tags are owner-owned: never bump,
   never tag, never publish.
6. honesty law: never claim something works that was not verified
   by a real command. unimplemented surfaces exit non-zero with an
   honest refusal, never a silent no-op. no fabricated checksums,
   no fake logos, no invented benchmark numbers.
7. Linux only, kernel >= 5.15, musl release lane, amd64-v3/v4
   local. no other OS is ever supported. no GPU. no network
   monitoring (zyntralium owns that).
8. gate law: `./scripts/build.sh check-all -q` (2-minute cap) and
   `./scripts/gate-keepers.sh` must pass before every commit.
9. docs law: after any change, update every doc that references
   what changed. stale docs are a bug.
10. emoji ban: no emoji in any repo file. pure English in repo
    files. (chat sessions may be mixed language.)

the reference structure is the mature sibling
github.com/oxyzenQ-systems/zyntralium (end-to-end shape), the eBPF
pipeline lineage is zylaxion/zejtron, the terminal patterns are
cosmostrix. mirror the discipline; never copy domain text.
