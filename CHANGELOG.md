# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

# changelog

all notable changes to zyclanium are documented here. the format
follows keep-a-changelog (https://keepachangelog.com); the versioning
is owner-owned (no agent bumps versions or tags).

## [Unreleased]

(the next cycle lands here; `v1.0.0` is not released - the owner decides when it ships)

## [Released]

v2.0.0-alpha.1

## [v2.0.0-alpha.1] — the registry rehearsal alpha — 2026-12-25

(the masterzen-1 sections live under [v1.0.0] - the landing is one
version, one tag, when the owner cuts it)

### changed

- `-V`'s Depth-matrix line carries the d5 commit-signature state
  as its own field (`commit-sig=verified|unsigned`, the bare state
  word): `status=` covers the runtime depths only, so a script
  gating on full provenance now checks both fields (the zyntralium
  night-focus-1 honesty fix, ported; the hint names the d4 lane
  now that d5 has its own field) (night-focus-1).
- `sig` renders the zyntralium row geometry (the name field pads
  to column 21, the status word rides column 23 - one column wider
  than the old combined pad) and the report is the verdict surface:
  it prints once and the exit code carries the class, with no
  second labeled error line repeating the verdict (night-focus-1).
- the D5 verdict sentences are byte-identical to zyntralium's
  (the one pass sentence and the seven refusal sentences, em
  dashes included); a lineage comment in src/info/signature.rs and
  src/info/commit_sig.rs names the diff against the reference
  (night-focus-1).

- `--help` renders the family reference layout (the zyntralium
  shape): the banner, the pitch, usage, examples, the commands
  grouped by role, the global options table, the read-only
  contract, the scripting and rescue pairs - hand-rolled, clap
  stays banned. Global flags now ride after the command too
  (`zyclanium status --print-json`), `help <topic>` and
  `<command> -h` print that command's block alone, and the long
  reports print pipe-safe (`zyclanium --help | head` no longer
  panics with exit 101) (night-masterzen-3).
- `doctor` renders the family diagnostics report: the BUILD block
  (build flavor, eBPF lane, version, commit, variant, built, the
  rustc that compiled the binary, the profile verdict), the
  kernel/BTF/BPF fs/root/tap rows (the kernel row names the 5.15
  floor on either side of it), the `eBPF:` verdict and a warnings
  block; the JSON document gains the same `build` facts
  and `warnings` (additive). The exit contract is unchanged: the
  report answers 1 on a failing hard verdict (night-masterzen-3).

### fixed

- the version moves to `2.0.0-alpha.1` (owner-authorized, the
  registry rehearsal alpha; every lane mirrored by
  `./scripts/dev/version-to.sh`, the prebuilt eBPF object regenerated
  with it). `v1.0.0` is not released (night-focus-6).
- `--check-update` reads pre-release versions: a `2.0.0-alpha.1` build
  no longer calls its own version unreadable, and compares by semver
  order (numeric core, then the label) (night-focus-6).
- the registry package ships the build and nothing else
  (night-focus-6, ZX29): `publish = true` and an `include` list in
  Cargo.toml. With no include list `cargo publish` packed 163 files -
  scripts, docs, evidence manifests and the gitignored `dist/`
  release tarball. The crates-io lane is a readiness lane now: on
  every `v*` tag it asserts the inventory, runs
  `cargo publish --dry-run --locked` and asserts the size; it never
  uploads (the upload is the owner's manual step,
  PUBLISH-CHECKLIST.md). release.yml marks a tag with a hyphen as a
  GitHub pre-release.

### added

- the proofs lane (`.github/workflows/proofs.yml`) and the
  detached `proofs/` package (the zejtron night-datapath-1 /
  zyntralium night-frontier-Z6 shape, the property tier):
  proptest exhaustion of the pure cores' laws on the pinned
  stable toolchain - 4096 shrinkable cases per law per run,
  rootless. The cores are #[path] wirings of the tree's own
  bytes (src/util/mod.rs, build/blake3.rs), so a law the lane
  verifies is a law the binary runs: no escape byte or raw JSON
  metacharacter ever crosses the comm sanitizer, the bounded
  parser is Ok exactly inside its named range, the digest is
  always 64 deterministic lowercase hex and pins the b3sum
  reference vectors (night-focus-1).
- scripts/gates/check-evidence-manifest.sh (gate-keepers
  section 17): the evidence manifest is enforced, not advised -
  the guard verifies the committed manifest covers the tree
  (sha256sum -c all OK) and that the generator reproduces it
  byte for byte. Verified against all three drift shapes: a
  drifted file, a corrupted row, and a stale manifest after a
  new tracked file each fail by name with the heal spelled out
  (night-focus-1).
- docs/FAQ.md (the family shape): the questions a first-time user
  asks - root and privileges, the 5.15 kernel floor, the read-only
  fences, why no GPU, why no serde, FULL-LIFE vs HALF-LIFE, the
  color ladder, verifying with sig, the telemetry answer
  (night-focus-1).
- docs/LICENSING_FAQ.md: the licensing questions in one place - the
  AGPL path, the four tiers with their prices, the retired $99
  grandfathering, the CLA/DCO contribution terms, the rebrand and
  enforcement answers (night-focus-1).
- docs/MAINTENANCE.md: the owner's playbook - the two build lanes
  (full and dormant), the gates and the two-minute check-all cap,
  the evidence-manifest and prebuilt-lane rituals, the toolchain
  pins, docs hygiene, and the wake-up checklist for picking the
  repo back up (night-focus-1).
- scripts/gates/check-doc-links.sh (gate-keepers section 16): every
  relative Markdown link in the tracked docs must resolve to a
  tracked file or directory. Its first run caught four pre-existing
  dead links, fixed in the same pass: the zyntralium-only research
  note and COSMIC_DRAGON doc name, the THREAT_MODEL pointer (the
  enforcement boundary lives in SAFETY_ANALYSIS.md here), and the
  BRAND_ORIGIN.md references that never existed in this repo (the
  origin record is GENESIS.md); the README's IP-EVIDENCE vault
  links now point at the vault's own README (night-focus-1).
- docs/BRANDING.md (the family shape): the brand contract - the
  #A855F7 law with the capability-tier encodings, the five semantic
  color tiers, the 8 locked palettes and 5 locked frameworks with
  their defaults, the per-surface color map, the lowercase law, and
  the logo's provenance (night-focus-1).
- docs/DEPENDENCY_AUDIT.md: the skinny-diet audit - every direct
  dependency's live call-site justification (aya, libc, nix, the
  dev-only aya-obj, the exact-pinned aya-ebpf), the ban enforcement
  (deny.toml + the dep-ban gate), the accepted risks, and the
  policy for adding anything new (night-focus-1).
- scripts/gates/check-branding-law.sh (gate-keepers section 15):
  docs/BRANDING.md's palette rows are pinned against the code
  constants - the brand color, the five semantic tiers, the 8
  palettes, the 5 frameworks, and the defaults - so the doc and the
  code cannot drift apart (night-focus-1).

- the `ebpf-prebuilt/` lane (the family shape): the maintainer-built
  eBPF object with its provenance manifest (BLAKE3 pins for the
  object and the ebpf/ source tree). A registry tarball and the
  release lane (`ZYCLANIUM_USE_PREBUILT_EBPF=1`) stage the tracked
  object after build/prebuilt.rs verifies its pins; a checkout with
  the ebpf/ sources always builds from source, with an advisory
  warning when the built object no longer matches the lane. Writer:
  scripts/release/refresh-prebuilt.sh; the parity tests ride every
  cargo test and scripts/gates/check-prebuilt-parity.sh carries the
  structural rows (night-masterzen-3).

### fixed

- the release tarball was not reproducible: `tar -czf` embedded the
  clock twice (the members' mtimes and the gzip header timestamp),
  so two package runs of one commit never produced the same bytes
  while the docs called full-binary reproducibility pending. The
  archive is now built from sorted members with the commit's
  SOURCE_DATE_EPOCH as their mtime, owner 0/0, normalized modes,
  through `gzip -n`. The reproducible workflow (inert until now: it
  compared the eBPF object only) runs the release recipe twice on
  every push - leg alpha in the checkout, leg beta in a copy of the
  tree at another path with empty build directories - and `cmp`s the
  object, the binary, the tarball and its checksum sidecars.
  Measured locally, the workflow's steps rehearsed verbatim: two
  package runs at two paths, one tarball sha256 on both legs. Claimed exactly that far: identity across
  machines with different toolchain install paths is NOT claimed
  (the binary embeds its build machine's cargo registry path;
  cargo's `trim-paths` profile is unstable on the pinned 1.98.1).
  The same run caught a defect in the `binary_b3` staging added
  above: `sig` exits 1 on an unsigned tree, and under `pipefail`
  that ended the recipe at staging with no message - the hash and
  the self-verification now read the D3 row, not the exit code
  (night-focus-6).
- the commit-message gate works at commit time: it rode the
  `pre-commit` hook, which git runs BEFORE the message of a `-m`/`-F`
  commit exists, so in a fresh clone every commit was refused ("no
  staged message to verify") and wherever a stale COMMIT_EDITMSG
  lingered the gate judged the previous commit's message instead of
  the one being written (reproduced in a scratch clone). The gate now
  rides the `commit-msg` hook with the real message file as its
  argument, its emoji rule matches the tree-wide gate's class (the
  check-mark emoji at U+2705 passed the old U+3000 threshold), and
  `check-commit-gate.sh --self-test` (gate-keepers section 18, CI on
  every push) runs 8 verdict cases plus 4 live hook rehearsals in a
  throwaway repository: a lawless first commit is refused and leaves
  no HEAD, a lawful one is accepted, a lawless amend is refused.
  docs/CONTRIBUTING.md's gate, CI and release paragraphs are rewritten
  to this tree's real inventory (they described sibling gates and
  lanes that do not exist here) (night-focus-6).
- the eBPF object embedded absolute host paths, so "the same bytes
  everywhere" was true only on the machine that built it: rustc
  wrote the cargo registry path (`CARGO_HOME`), the build-std source
  path (`RUSTUP_HOME`) and the checkout directory into `.debug_str`,
  `.BTF` and `.debug_line` - one source, two machines, a 179616-byte
  and a 180760-byte object with identical code sections (measured;
  the tracked prebuilt object against a fresh build). The ebpf crate
  opts into `trim-paths = "object"` and adds
  `-Zremap-cwd-prefix=/zyclanium/ebpf`, both in files every build
  route reads (build.rs's nested build and `cd ebpf && cargo build`
  alike). Proof: two checkouts at different paths now build the
  same 170728 bytes, and the tracked `ebpf-prebuilt/` object is
  regenerated to those bytes. The integration battery refuses a
  surviving host path in the built object. Not fixed here, and
  named: the root binary still carries the registry paths of its
  build machine (panic-location strings; cargo's `trim-paths`
  profile is unstable on the pinned stable 1.98.1) (night-focus-6).
- the D3 binary-self-hash depth was a fingerprint without a
  comparison: `sig` printed the hash of the running image, and the
  one-byte tamper sweep over the release binary proved the gap (168
  probes: 3 caught by the D4 object digest, 165 flipped images still
  reported every integrity depth green, 2 crashed at startup). `sig
  --expect-b3 <64-hex>` names the published release hash; the D3
  row then compares the running image against it and a mismatch
  answers `SIGNATURE: TAMPERED (D3 binary-self-hash ...)`, exit 1,
  while an expectation over an unreadable image fails closed. The
  package recipe publishes the hash as `binary_b3` in
  proof/package-manifest.toml (read from the packaged binary itself)
  and its self-verification runs `sig --expect-b3` on the extracted
  binary. The integration battery flips one byte of the built
  binary: the flipped copy is refused with D3 named, the pristine
  binary answers `= the published hash` (night-focus-6).
- the dirty-state law (`.gitignore`): three compiled python modules
  (`__pycache__/*.pyc` under scripts/dev and scripts/supermassive)
  were tracked tree members; they are untracked, and the rule now
  precedes the next leak instead of following it - interpreter
  bytecode and virtualenvs, node_modules, kani/coverage scratch,
  profiler and core dumps, editor and OS noise, merge/backup/log
  junk, and the wider credential shapes are invisible to `git add`.
  Every rule is checked against the tracked tree (`git ls-files -i
  -c --exclude-standard` prints nothing, so no rule can hide a real
  member; `build/` and the prebuilt object stay tracked). The first
  proof of the rule was not designed: a core dump from a one-byte
  tamper probe landed in the checkout during this task, and the new
  `core` rule held it out of the tree (night-focus-6).
- the eBPF maps now declare `pinning = LIBBPF_PIN_BY_NAME` in the
  shipped ELF: the plain constructors stamped `PinningType::None`, so
  aya never pinned the maps and every attach on every host refused at
  the verification door ("map exec_events did not land"). the aya-obj
  parse test now pins the contract over the shipped bytes
  (night-masterzen-2).
- the embedded eBPF object truly embeds: the loader read the build-time
  OUT_DIR path at runtime, so a binary only attached on the machine
  that compiled it; the object now rides inside the executable via
  include_bytes! and installs onto any host (night-masterzen-2).
- the one-click install and the package lane verify the estate -V
  shape: the installer and scripts/release/package-release.sh grepped
  the retired `eBPF lane:` line (and the pre-estate header shape), so
  a healthy source-built install was refused at its own verify step
  (the owner's 2026-12-24 live run). The checks now gate the estate
  header (`zyclanium: vX.Y.Z`) and the full-lane Signature claim,
  per the zyntralium installer template, with the sig verdict printed
  informationally - the dormant lane is still refused by name.

### added

- the depth-matrix signature ladder (sig): six depths (runtime
  identity, embedded marker, anchor integrity, binary self-hash,
  object integrity, commit signature), the masked provenance layers
  with the BLAKE3 anchor, the D5 build-time GPG verification against
  the pinned maintainer key, the verdict classes (AUTHENTIC /
  UNSIGNED / TAMPERED), the estate -V report (build label, signature
  line, depth-matrix line, copyright holder materialized from the
  masked layers), and the runtime color tier (the capability ladder,
  the report banner, the verdict seats) - the zejtron/zyntralium
  lineage shape, bit to bit (night-masterzen-2).
- the canonical build label: the cargo aliases stamp
  ZYCLANIUM_BUILD = "local-pro-<alias>" so -V names the exact alias
  that produced the binary (the estate-wide build-label contract).

### added (the kernel witnesses)

- the supermassive kernel-witnesses CI lane (the owner's explicit
  ask: a supermassive test on kernel 7.4, as proof): KVM micro-VMs
  per push on the witness span - jammy GA 5.15.0 (at the floor),
  noble GA 6.8.0 (above the floor), mainline-7.4 GA (the frozen
  7.4.0-070400 build) - each booting the rootless-built initramfs
  and running the full M0a battery (doctor, attach, the live event
  stream, status, the depth matrix, detach, the refusal family) as
  root on the booted kernel. the sandbox machinery ports whole
  from the zejtron lineage (the packer, the init, the entrypoint,
  the AXP1-ZnQ mirror fallback with its missing probe module
  repaired); all three witness kernels resolved live at port time.
  FIRST GREEN RUN RECORDED on 522217b (run 51636879597): 23/23
  battery rows on each of the three kernels, 29 event lines
  streamed per boot, the pins planted and swept clean -
  CROSS_DISTRO_RESULTS.md carries the table.

## [v1.0.0] - the M0a landing - pending tag

