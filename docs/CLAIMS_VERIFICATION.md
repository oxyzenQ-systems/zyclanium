<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# claims verification

every capability claim and the command that proves it. if a claim
is not in this table, it is not a claim. if a row says pending,
the capability does not exist yet and the binary says so.

## verified (a real command proves each row)

| claim | the proof command | where it was proven |
|---|---|---|
| the eBPF object builds from pure Rust | `cargo build` (nested bpfel cross-build) | sandbox + CI |
| the object parses under aya-obj with 1 program + 2 maps | `cargo test --test integration` (embedded_object tests) | sandbox + CI |
| the object is ELF64 BPF little-endian | same test (magic/class/machine pinned) | sandbox + CI |
| the CLI parses the full M0a surface | `cargo test` (19 parser tests) | sandbox + CI |
| range enforcement (realtime 1..30, depth 1..6) | `zyclanium --realtime 0` -> exit 2 | sandbox, live |
| theme names validated against the locked sets | `zyclanium --theme-colors nope status` -> exit 2 | sandbox, live |
| the focused views are live and refuse honestly | `zyclanium show-process 1` -> exit 0, the rendered subtree; a dead pid -> exit 1, "is not live"; `show-cgroup <id>` lists the cgroup's live tasks, an id live nowhere -> exit 1 with the fix named | sandbox, live + CI |
| list-available-cgroups lists the cgroup v2 tree, and a cgroup id is the cgroup directory's inode number | the kernel witness lane (run 51823320848, commit a1cd562) mounts the hierarchy in its guest and builds a child cgroup with a live member: on 5.15.0-25 the child's listed id is 22 and its inode is 22, on 6.8.0-31 both are 28, on 7.4.0-070400 both are 31; on each kernel every id the attached tap's page-alloc map holds is a row of the listing (2 ids), the root's process count equals the kernel's `cgroup.procs` (53, 56 and 65), the row count equals `find`'s directory count, and `show-cgroup <id>` resolves the child to its live members | CI (three kernel generations) |
| a cgroup v1 or hybrid host refuses the listing by name | `zyclanium list-available-cgroups` on a hybrid v1 host -> exit 1, "no cgroup v2 hierarchy is mounted" | sandbox, live |
| --verbose never writes to stdout | `zyclanium list-available-cgroups -v 2>/dev/null` carries the table and nothing else | CI |
| --check-update is a real, honest release check | `zyclanium --check-update` as root -> exit 1, "running as root" (the witness battery, root); unprivileged against the live host -> exit 1, "requires TLS" (GitHub answers plain HTTP with a 301 to https; `git ls-remote --tags` shows no release tags yet); the unit suite drives the whole lane against a loopback listener: a 200 release body, a same-scheme redirect, the https redirect, a 404, an unreadable body, a closed port, and the root law as a pure function | sandbox + CI |
| doctor names kernel floor violations | `zyclanium doctor` on a 5.10 host -> the kernel row names the 5.15 minimum, `eBPF: NOT SUPPORTED`, a kernel warning, exit 1 | sandbox, live |
| status reports detached honestly | `zyclanium status` -> "detached", exit 0 | sandbox, live |
| --print-json emits valid, sorted-key JSON (status, doctor, show-process, show-cgroup, the default run's one-shot snapshot) | the writer's unit laws (keys sorted whatever the insertion order; byte-exact pins of every shape); the integration battery parses each rootless surface with Python's json and asserts sorted keys at every depth; the witness battery runs jq filters on the live-tap surfaces (snapshot, show-process subtree, the JSON error object) | sandbox + CI |
| --reset-terminal: the 5-layer recovery answers standalone | `zyclanium --reset-terminal` -> exit 0, both ANSI layers on stdout, no fall-through | sandbox, live + integration test |
| the interactive viewport hands the terminal back on every exit path | the pty capture battery: `cargo test --all-features --locked --bin zyclanium tui::pty_capture` (the test binary is re-executed on a pty slave in a new session and the frames are read back through a miniature VT). frame 0 lands on a cleared alternate screen over a terminal left dirty (enter bytes before the clear, the clear before the first text, no ghost of the shell); q (exit 0), Ctrl-C (130), SIGTERM (143), SIGHUP (129), SIGQUIT (131), a panic mid-tick (101) and a second signal into a wedged tick all end with the restore bytes and the shell's termios back; a resize to 300x100 and to 20x5 clears and repaints whole inside the new bounds; a second session on the same terminal is refused by the holder's pid without touching a byte and the seat frees with the holder; Ctrl-Z stops with the terminal handed back and SIGCONT retakes it; a key paints within 700ms (the next tick is a second away) | sandbox, live |
| a shrunk row or estate erases its own tail (no ghosting), and the columns stay fixed under a clipped or wide comm | the unit laws (the back buffer starts blank every frame; the shrunk-value digits are erased; the metric cells of a CJK-comm row and an ASCII-comm row land at the same indices) + the pty battery's shrink test: tick 1 paints 150 long-named children, tick 2 is 3 short names - nothing of the old rows survives on the live terminal | sandbox, live |
| dormant lane refuses eBPF commands | `cargo build --no-default-features` + run | sandbox + CI |
| lowercase law in renders | -V/--help output greps (test: version_report_never_capitalizes_the_name) | sandbox + CI |
| both lanes clippy -D warnings clean | `cargo clippy --all-targets --all-features/-no-default-features` | sandbox + CI |
| CI workflows parse as valid YAML | `scripts/gate-keepers.sh` (yaml gate) | sandbox + CI |
| a patched binary is refused by name (the published-hash witness) | `zyclanium sig --expect-b3 <binary_b3>`: the D3 row compares the running image against the hash the package manifest publishes; the integration battery flips one byte of the built binary and the flipped copy answers `SIGNATURE: TAMPERED (D3 binary-self-hash ...)`, exit 1, while the pristine binary answers `= the published hash`; the unit suite pins every arm of the pure D3 row | sandbox, live + CI (cargo test) |
| the eBPF object is path-independent (the same bytes on another machine) | ebpf/Cargo.toml `trim-paths = "object"` + ebpf/.cargo/config.toml `-Zremap-cwd-prefix=/zyclanium/ebpf`; before: one source built a 179616-byte object on one machine and 180760 on another (`.debug_str`, `.BTF`, `.debug_line` carried `$CARGO_HOME`, `$RUSTUP_HOME` and checkout paths; code sections identical). Integration battery: `embedded_object_carries_no_host_path` refuses `/home/`, `/Users/`, `/root/`, `/tmp/`, `.cargo/registry`, `.rustup/toolchains` in the built object | sandbox, live (two checkouts at different paths: identical sha256 4cf51d0f, 170728 bytes; the tracked prebuilt object equals a build from another path) + CI (cargo test) |
| the package lane ships end to end | `./scripts/release/package-release.sh` -> dist tarball + sha512/shake256 + proof pack, extraction self-verified | sandbox, live |
| the release package is the amd64-v3 shape its name claims | `cargo build -v --target x86_64-unknown-linux-musl` carries `target-cpu=x86-64-v3`; the shipped manifest's `platform_flags` row; `file` says static-pie | sandbox, live |
| the owner's pro-* aliases build | `cargo pro-linux-amd64-v3-musl` -> `target/x86_64-unknown-linux-musl/pro-linux-amd64-v3-musl/zyclanium`, static-pie | sandbox, live |
| the pure families are UB-free under Miri | `./scripts/build.sh miri` -> 40 tests interpreted, stamp `target/miri-stamp`; the miri.yml lane rides CI | sandbox, live |
| the fuzz lane proves the pure cores | `cargo fuzz run` x3 targets, 25s+ clean; 2 real findings (DEL + C1 leak in escape) found, fixed, pinned as tests + seeds | sandbox, live |
| the resource contract holds | `python3 scripts/bench/resource-contract.py` -> RRC-VERDICT: PASS (10 checks: cold 0.32ms, RSS 10.3MB<16MB, slope 4kB, 3660/s) | sandbox, live |
| the refusal direction is proven | `./scripts/netrunner/critical-sim.sh` non-root leg -> NETRUNNER-M0A: PASS (6 checks); the root leg rides CI's sudo | sandbox, live |
| the supply-chain sentinel is fail-closed | `security-sweep.py verdict` without cargo-audit -> RED, exit path named; with cargo-audit 0.23.0 -> green per lockfile | sandbox, live |
| the mirrors are a tested pool | every entry in repos-for-ci/apt-mirrors.txt probed 200 on 2026-12-24 against dists/noble/InRelease | sandbox, live |
| the two-route eBPF byte-identity ships with every package | the package lane's cmp (and the reproducible CI lane) | sandbox, live + CI |
| wait-for-ci serializes against the branch CI | the gate against a green push-run -> pass; a red/missing run -> fail/pass honestly | sandbox, live |
| the CLA/DCO verdict is fixture-proven | `bash scripts/ci/cla-dco-gate.sh --self-test` -> 11/11 + the rehearsal | sandbox, live |
| the commit law holds at commit time | `.githooks/commit-msg` (self-installed) judges the message file git hands the hook; `bash scripts/gates/check-commit-gate.sh --self-test` -> 8 verdict cases + 4 live rehearsals (a lawless first commit in a fresh repository is refused and leaves no HEAD, a lawful one is accepted, a lawless amend is refused) | sandbox, live + CI (gate-keepers section 18) |
| uninstall sweeps kernel enforcement first | `bash scripts/package/uninstall.sh` on a pinless host -> clean exit 0 | sandbox, live |
| the toolchain pins agree on every surface | `bash scripts/gates/check-rust-version-sync.sh` | sandbox + CI (gate-keepers) |
| the GPG pin, the armored key, and every reference agree | `bash scripts/gates/check-signature-assets.sh` (proven red under a tampered pin) | sandbox + CI (gate-keepers) |
| the depth-matrix signature ladder (sig) | the six depths collect and render; the unit suite pins the rows (the zyntralium row geometry), the facts block, the verdict classes, and the D4 seam's every arm; the masked layers verify (fp=7e9ff677aac06508, status=verified); the -V Depth-matrix line carries the d5 field (commit-sig=verified on a maintainer-signed HEAD, commit-sig=unsigned on a research HEAD - a script gating on full provenance checks status= AND commit-sig=); the sig report prints once and the exit code carries the class (the verdict surface, no second error line) | sandbox + CI (unit suite, live run) |
| file size caps hold (rust 600, scripts 500) | `bash scripts/gates/check-loc.sh` | sandbox + CI (gate-keepers) |
| the runtime probe's tracepoint ABI is source-verified | the sched_stat_runtime record offsets (comm@0, pid@16, runtime@24) compared byte-for-byte against the real kernel sources v5.15, v6.8, v6.12, v7.4 (kernel.org tarballs + the torvalds tree); 5.15's trailing vruntime field is never read | sandbox, live (the sources) |
| the runtime map is the honest shape | `cargo test` (the aya-obj parse lane): runtime_ns is BPF_MAP_TYPE_LRU_PERCPU_HASH (10), pinning ByName, 2 programs in the object | sandbox + CI |
| the runtime aggregator's laws hold | `cargo test ebpf::runtime`: per-CPU sum, interval diff, vanished-pid absence, wrap-safety, render + JSON shapes (101 tests both lanes) | sandbox + CI |
| the runtime probe plants and counts on a real kernel | the witness battery (scripts/supermassive/legs/low.sh): 7 pins, a busy `yes` shows non-zero RUNTIME(ms), status runtime offers > 0 | CI (the kernel-witnesses lane, jammy/noble/mainline-7.4) |
| the wait probe's ABI and gating are source-verified | sched_stat_wait's record (comm@0, pid@16, delay@24) byte-compared across v5.15/v6.8/v6.12/v7.4; the family compiles to a NOP without CONFIG_SCHEDSTATS (DEFINE_EVENT_NOP in the kernel source) and is static-key gated by kernel.sched_schedstats - the probe's zero-offer footer reports both cases by name | sandbox, live (the sources) |
| the wait lane shows real wait under contention | the witness battery: 16 CPU burners on the VM's 4 cores -> total WAIT > 100ms across the table, status wait offers > 0; the offers==0 row reports the gated-off kernel honestly instead of faking | CI (the kernel-witnesses lane) |
| the lifecycle lane (fork/exit) is source-verified and ABI-pinned | the fork record (parent_pid@16, child_comm@20, child_pid@36) and exit record (comm@0, pid@16) byte-compared across v5.15/v6.8/v6.12/v7.4; the 48-byte TaskEvent ring record layout is unit-pinned (kind@0, ts@8, cgroup@16, tgid@24, pid@28, comm@32) | sandbox, live (the sources) + CI |
| the lifecycle stream shows real forks and exits | the witness battery: a `bash -c 'a & b & wait'` session yields >= 2 fork and >= 2 exit events on the -v stream | CI (the kernel-witnesses lane) |
| the page lane's ABI is source-verified | mm_page_alloc's order field sits at offset 8 across v5.15/v6.12/v7.4 (pfn u64@0 first; the gfp field after order WIDENED u32->u64 in v7.4 and is never read); the probe counts 2^order pages per hit | sandbox, live (the sources) |
| the page map is the honest shape | `cargo test` (aya-obj parse lane): page_alloc is BPF_MAP_TYPE_LRU_PERCPU_HASH (10) with ByName pinning; 6 programs in the object | sandbox + CI |
| the page lane shows real allocation under load | the witness battery: a 64MiB dd moves the page offers counter (offers > 0); the footer's silent/overflow verdicts unit-pinned | CI (the kernel-witnesses lane) |
| the block lane's ABI and attribution are source-verified | block_bio_queue's record (nr_sector u32@16, rwbs[8]@20) byte-compared across v5.15/v6.8/v6.12/v7.4; rq_complete REJECTED with both reasons pinned (IRQ-context cgroup = fabricated attribution; ioprio field shifted the layout in v6.12) | sandbox, live (the sources) |
| the block map is the honest shape | `cargo test` (aya-obj parse lane): block_bytes is BPF_MAP_TYPE_LRU_PERCPU_HASH (10) with ByName pinning; 7 programs in the object | sandbox + CI |
| the block lane shows real I/O under a dd workload | the witness battery: an 8MiB dd moves the block offers counter and the block_io line shows non-zero w-bytes; the read/write packing law is unit-pinned (lossless unpack, u32 saturation bound) | CI (the kernel-witnesses lane) |
| the loss certificate counts all three blindness classes | drop (ring DROPPED) + overflow (the four *_OVERFLOW slots) are kernel-exact; evict is userspace key-set detection vs the exit-event exclusion set - a stated LOWER BOUND (eBPF has no eviction hook; a kernel-side evict counter would be fabricated) | sandbox + CI |
| the certificate renders on every surface | the tick footer's `loss: drop=N evict=M overflow=K` line (unit-pinned: live, overloaded, and lower-bound-note shapes); status's `loss:` line; --print-json's loss block | sandbox + CI |
| a ring overload is reported, never hidden | the witness battery's burst row: the `loss:` line must render; drop>0 shown when the ring lagged, drop=0 also a pass when it kept up - the reporting is the assertion | CI (the kernel-witnesses lane) |
| the evict set law holds | `cargo test` (evict_set_law): a vanished pid with an exit is NOT an eviction; without an exit it is; no exits observed counts both (the conservative direction - over-count, never hide) | sandbox + CI |
| the sizing ladder is honest math | `cargo test` (ebpf::sizing): the aim (cpus x 64, floor 1024), the halving ladder under the 64 MiB budget, the hard refusal only when one slot/CPU busts it, the "tracking top N procs/CPU" wording below the comfort floor | sandbox + CI |
| the sizing simulates huge machines | the ZYCLANIUM_PROC_FLOOR seam: 100000 CPUs resolve to 3 proc slots / 2 cgroup slots at 43 MiB worst-case, the report names it; u32::MAX CPUs refuse loudly | sandbox (live run) + CI |
| the resolution rides every surface | attach's banner, status's maps: line, doctor's sizing verdict (verified by hand on the debug binary: 2 CPUs -> 1024/1024 slots; JSON carries the same evidence) | sandbox (live run) |
| the scale claim is tested, not asserted | scripts/supermassive/stress-scale.sh in the kernel-witnesses CI lane: 10k live processes, the loss certificate rendered, 3 bounded ticks completing inside the 120s hang bound (the wall time and the sleep-excluded per-tick read cost both print as measurements, not budgets), RSS under 512 MiB, all 10k fork+execs offered | CI (the kernel-witnesses lane, every matrix kernel) |
| every scale number in the docs carries its qualifier | "design target" vs "tested at" greppable in README.md and docs/ARCHITECTURE.md: the 100M-core figure is always the design target; the tested figures (10k procs, 100k-CPU simulated sizing) name their lanes | sandbox (the docs gate's own grep) |
| the stat aggregator's laws hold (both lanes) | `cargo test ebpf::runtime`: per-CPU sum, interval diff, vanished-pid, wrap-safety, both-lane join, footer verdicts (live/silent/overflow), render + JSON shapes | sandbox + CI |

## pending (design exists, capability does not; the binary refuses honestly)

| surface | status |
|---|---|
| live attach on a 5.15+ host | PROVEN, recorded: the netrunner root leg attached live on the hosted 5.15 runner (7/7 arbitration) and the witness battery planted/streamed/detached on 5.15.0-25, 6.8.0-31, and 7.4.0-070400 - three kernel generations, 23/23 rows each |
| a release version --check-update can read over plain HTTP | the lane is live and verified against a loopback release host; GitHub redirects plain HTTP to https and the build carries no TLS stack, so today the command exits 1 and names that limit. an owner decision: a plain-HTTP release endpoint, or a TLS dependency. Pre-release versions compare by semver order, proven against a loopback host with the `2.0.0-alpha.1` build (alpha.2, beta.1, stable = update; same or older = current) |
| multi-kernel KVM witness runs | GREEN, recorded: jammy GA 5.15.0-25, noble GA 6.8.0-31, mainline 7.4.0-070400 - each 23/23 battery rows with the live attach, stream (29 event lines), and detach (run 51636879597 on 522217b; CROSS_DISTRO_RESULTS.md carries the table) |
| the release tarball is deterministic (two package runs of one commit, two checkout paths, identical bytes) | `./scripts/release/package-release.sh` twice (the second in a copy of the tree at another path with empty build directories), then `cmp` the tarballs and the checksum sidecars: sorted members, the commit's mtime, owner 0/0, normalized modes, `gzip -n` | sandbox, live (the workflow's steps rehearsed verbatim on one tree: REPRO-VERDICT PASS, object 4cf51d0f identical, both legs one tarball sha256 - a new one per commit, the manifest carries the git sha) + CI (the reproducible lane, every push) |
| release identity across machines with different toolchain paths | NOT claimed - the binary embeds the cargo registry path of its build machine (panic-location strings); cargo's `trim-paths` profile is unstable on the pinned 1.98.1. named in docs/VERIFY_RELEASE.md | - |
| the registry package builds (crates.io readiness) | `cargo publish --dry-run --locked`: cargo packs the crate, extracts it as crates.io would and builds it; the crates-io lane asserts the inventory first and runs the dry run on every `v*` tag | sandbox + CI lane on tag | the upload itself: owner's manual step, not claimed |
| crates.io publication | owner-owned, manual, not yet done | - |

## explicitly not claimed

- "handles 100M cores / trillions of events": this is the design
  GOAL of the adaptive engine (no hardcoded limit, memory-bounded,
  honest resolution reporting). no machine of that size exists to
  test on; no performance claim is made beyond what the table
  above proves.
- any benchmark number: none has been measured; none is quoted.
