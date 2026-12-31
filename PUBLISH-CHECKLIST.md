<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# zyclanium publish checklist

The upload is the owner's hand, always - no agent and no CI lane
publishes. `2.0.0-alpha.1` landed on crates.io on 2026-12-26 by
this checklist (the owner's hand); this is the recipe for the next
version - bump the tree with `./scripts/dev/version-to.sh`, then walk
the steps again with the new number. `v1.0.0` is not released; the
owner decides when a stable lands.

## What the tree already proves

- `publish = true` in Cargo.toml and an `include` list: the registry
  package is the build and nothing else - `src/`, `build.rs` + `build/`,
  the pinned maintainer fingerprint in `assets/gpg/`, the tracked
  `ebpf-prebuilt/` object and its manifest, LICENSE and NOTICE.
  README.md and Cargo.lock ride along by cargo's own rule.
- The default pack walk was caught and fixed: with no include list the
  package carried 163 files - scripts, docs, evidence manifests and the
  gitignored `dist/` release tarball (740 KB). cargo cannot read a
  sha256-format repository through libgit2, so `.gitignore` is not
  honored on that walk; the include list is the law, and the crates-io
  lane refuses `dist/`, `scripts/`, `docs/`, `test/` or `target/` in
  the inventory.
- The registry lane needs no eBPF toolchain: a registry tarball has
  no `ebpf/` tree, so `build.rs` stages the tracked `ebpf-prebuilt/`
  object and verifies its manifest pins (BLAKE3 + size) before
  anything is embedded. `cargo install zyclanium` therefore works on
  a host with stable rust alone - proven live:
  `cargo install zyclanium --version 2.0.0-alpha.1 --locked` built
  from the registry and the installed binary answered `-V` (the
  registry route stages the tracked object; no nested build ran).
- `cargo publish --dry-run --locked` passes in the sandbox on this
  tree: 86 files, 1.1 MiB unpacked, 319.1 KiB compressed (the
  number moves with the tree; the lane cap is 5 MiB compressed, half
  of the crates.io 10 MiB cap). A dry run at an already-published
  version warns `already exists on crates.io index` - the bump comes
  first.
- `.github/workflows/crates-io.yml` runs on every `v*` tag and on
  manual dispatch: it validates the tag against Cargo.toml, asserts
  the inventory, runs the dry run and asserts the size. It never
  uploads.
- `.github/workflows/release.yml` marks a tag with a hyphen
  (`v2.0.0-alpha.1`) as a GitHub pre-release - an alpha never becomes
  the page's "Latest" release.

## The owner runs these commands (in order, on the personal laptop)

1. `cargo login` - paste a crates.io API token (crates.io, Account
   Settings, API Tokens). The token is personal: never committed,
   never pasted into an issue, a log or a chat.
2. `cd /path/to/zyclanium && git pull && git status` - the tree must
   be clean, `git log -1` must name the commit to tag, and
   `grep -m1 '^version = ' Cargo.toml` must read
   `version = "2.0.0-alpha.1"`. Every version surface was bumped
   together by `./scripts/dev/version-to.sh`.
3. Check the branch CI is green on that commit (push `main` first and
   let the lanes finish; the release lane waits on it).
4. Tag and push the tag:
   `git tag -a v2.0.0-alpha.1 -m "v2.0.0-alpha.1"`
   then `git push origin v2.0.0-alpha.1`. Two lanes start:
   release.yml (validate, package, GitHub pre-release) and
   crates-io.yml (the dry run).
5. Wait until both are green before step 6. The release lane
   refuses to proceed on a red or cancelled CI run for the tagged
   commit (scripts/release/wait-for-ci.sh); the dry-run lane fails if
   the package would not build.
6. `cargo publish --locked` - do NOT pass `--allow-dirty`; the tree
   must be clean. This is the only command that uploads.
7. Verify the registry:
   `curl -s https://crates.io/api/v1/crates/zyclanium` answers with
   the version in the JSON; the crate page is
   `https://crates.io/crates/zyclanium`.
8. Verify an install in a fresh directory (a pre-release version is
   not picked up by a bare `cargo install`; name it):
   `cargo install zyclanium --locked --version 2.0.0-alpha.1`
   then `zyclanium -V` (the version and the eBPF lane line) and
   `zyclanium doctor`. No nightly toolchain is needed.
9. Verify the binary against the GitHub release: the pre-release
   page carries the tarball and its `.sha512sum` and `.shake256`
   sidecars; the package manifest with `binary_b3` is inside the
   tarball (`proof/package-manifest.toml`). Run
   `zyclanium sig --expect-b3 <binary_b3 from the manifest>` on the
   extracted release binary: the D3 row must read
   `= the published hash`. The registry build is its own build with
   its own hash - the `--expect-b3` witness is for the release
   tarball's binary, not for the `cargo install` binary.

## What this checklist does NOT do

- It does NOT publish from any agent or CI lane, and it does NOT tag.
- It does NOT prove the upload: the token, the crate-name claim and
  any first-publish checks live only on crates.io, and only the
  owner's step 6 meets them. If crates.io refuses, the refusal text
  names the reason; nothing in this repository can clear it.
- A detached `.asc` signature on the tarball needs the two signing
  secrets in the owner's standard: `GPG_SUBKEY_SEC` (the armored
  private key) and `GPG_SUBKEY_PW` (its passphrase, when the subkey
  is passphrase-protected). The release lane maps them onto the
  script's `ZYCLANIUM_GPG_SEC` / `ZYCLANIUM_GPG_PW`. Without them the
  release ships checksums-only (SHA-512 + SHAKE256) and says so in
  the release log.
- `CRATES_IO_TOKEN` is the owner's manual-upload token (step 6, the
  only hand crates.io trusts). CI never publishes: the crates-io lane
  runs `--dry-run` only, so the token rides NO workflow, by law.
- Semver is one-way: `2.0.0-alpha.1` sorts above `1.0.0`, so after
  this upload a later stable is `2.0.0`, not `1.0.0`. The owner owns
  that numbering.
- It does NOT reopen pricing: the ladder lives in
  [COMMERCIAL_LICENSE.md](COMMERCIAL_LICENSE.md) and is aligned
  with zejtron; pricing rides independently of the release cadence.
