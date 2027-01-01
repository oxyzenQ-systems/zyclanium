// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The root build script: version/provenance stamps (the build
//! label, the three-step commit-sha chain, the minute-precision UTC
//! build time, the D5 commit-signature verdict, the D4 object
//! digest) + the nested eBPF cross-build driver (the lineage
//! pipeline, M0a scale).
//!
//! The eBPF object is cross-compiled for bpfel-unknown-none by a
//! NESTED cargo invocation with cwd inside ebpf/. The nested build
//! resolves ebpf/rust-toolchain.toml (the dated nightly pin) and
//! ebpf/.cargo/config.toml (target + build-std), and compiles into
//! ebpf/target — its own target directory, because the crate is a
//! detached workspace on purpose: no package-graph or lock overlap
//! with this root build, so a stable-toolchain cargo can drive a
//! nightly sub-build safely. The artifact is copied into OUT_DIR,
//! where the loader embeds it via include_bytes!.
//!
//! Prerequisites (one-time per machine, one command —
//! scripts/dev/bootstrap-ebpf.sh): the dated nightly with
//! rust-src, and the bpf-linker 0.11.1 prebuilt binary on PATH.
//! The preflight fails fast, naming the exact missing piece.
//!
//! A dormant build (feature off — `--no-default-features`) never
//! enters the nightly path at all.
//!
//! The prebuilt lane (NIGHT-ask-2, the family's ebpf-prebuilt/ shape):
//! a registry tarball carries no ebpf/ tree, so it stages the
//! manifest-pinned object tracked in ebpf-prebuilt/ (build/prebuilt.rs
//! verifies the pins before anything is embedded); an opt-in through
//! ZYCLANIUM_USE_PREBUILT_EBPF=1 stages the same tracked bytes. A
//! checkout that has the ebpf/ sources - the release lane included -
//! builds them from source, and the parity tests pin the tracked
//! object to that source build, so both lanes embed identical bytes.

use std::path::{Path, PathBuf};
use std::process::Command;

// The D5 commit-signature stamp lane (the zejtron night-netrunner-Z1
// design, ported whole): verifies at build time that the commit being
// built from carries a GPG signature by the pinned maintainer key,
// and stamps the verdict the runtime `sig` matrix's D5 row reports.
// A degraded host (no git, no gpg) stamps its honest state and the
// runtime row refuses fail-closed.
#[path = "build/gpg.rs"]
mod gpg;

// The estate's std-only BLAKE3 (the zejtron build/blake3.rs, ported
// whole): the D4 object-integrity stamp hashes the staged eBPF object
// here at build time, the runtime provenance anchor includes the
// same module through src/info/provenance.rs, and build.rs stays
// dependency-free (the Cargo.toml comment block's law).
#[path = "build/blake3.rs"]
mod blake3;

#[path = "build/prebuilt.rs"]
mod prebuilt;

/// The dated nightly pin driving the nested cross-build — mirrors
/// ebpf/rust-toolchain.toml and the pin bootstrap-ebpf.sh installs.
/// Bump all three together.
const EBPF_TOOLCHAIN: &str = "nightly-2026-09-18";

fn main() {
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs/");
    stamp_identity();
    stamp_toolchain();
    stamp_vcs_commit_signature();

    build_ebpf_objects();
}

/// The toolchain stamps the doctor's BUILD block renders (the
/// zyntralium build/identity.rs parity): the exact rustc that
/// compiled this binary and the profile facts cargo itself hands to
/// build scripts. `RUSTC` is the compiler cargo drives, so
/// `--version` is the toolchain truth, not a PATH guess; the
/// fallback "unknown" only fires on a compiler that cannot answer.
fn stamp_toolchain() {
    println!("cargo:rerun-if-env-changed=RUSTC");
    let rustc_bin = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
    let rustc_version = Command::new(&rustc_bin)
        .arg("--version")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|stdout| stdout.lines().next().map(str::to_owned))
        .unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=ZYCLANIUM_RUSTC_VERSION={rustc_version}");

    println!("cargo:rerun-if-env-changed=PROFILE");
    println!("cargo:rerun-if-env-changed=OPT_LEVEL");
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "unknown".to_owned());
    let opt_level = std::env::var("OPT_LEVEL").unwrap_or_else(|_| "?".to_owned());
    println!("cargo:rustc-env=ZYCLANIUM_PROFILE={profile}");
    println!("cargo:rustc-env=ZYCLANIUM_OPT_LEVEL={opt_level}");
}

/// The identity stamps `zyclanium -V` renders: the canonical build
/// label, the commit sha (the three-step chain), and the UTC build
/// time (Hinnant's civil-from-days algorithm, std only — the
/// no-chrono law).
fn stamp_identity() {
    // The build-label forward (the estate-wide build-label contract):
    // the ZYCLANIUM_BUILD env is set by the cargo aliases through
    // `--config env.ZYCLANIUM_BUILD="local-pro-<alias>"` and by the
    // release lane (`pro-<platform>`). Unset (a plain `cargo build`,
    // a crates.io install): the crate falls back to the `local-`
    // prefixed compile-time arch+libc detection.
    println!("cargo:rerun-if-env-changed=ZYCLANIUM_BUILD");
    if let Ok(label) = std::env::var("ZYCLANIUM_BUILD") {
        println!("cargo:rustc-env=ZYCLANIUM_BUILD={label}");
    }

    // Commit-sha resolution chain, first hit wins:
    //   1. `git rev-parse --short=7 HEAD` - local/git checkouts.
    //   2. `GITHUB_SHA` env - CI environments (full 40-hex sha,
    //      normalized to the same 7-char short shape).
    //   3. `.cargo_vcs_info.json` - registry tarball builds
    //      (`cargo install zyclanium`): cargo embeds this file in
    //      the published package with the sha1 of the commit the
    //      crate was packaged from, so builds without a .git
    //      directory still recover the real commit.
    // The normalizer rejects anything that is not 7..=40 ASCII hex,
    // so every source renders one canonical lowercase 7-char shape.
    let hash = git_short_sha()
        .or_else(|| env_short_sha("GITHUB_SHA"))
        .or_else(packaged_vcs_sha)
        .unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=ZYCLANIUM_GIT_HASH={hash}");
    println!("cargo:rerun-if-changed=.cargo_vcs_info.json");

    // Build timestamp, minute precision, the family ISO 8601
    // `YYYY-MM-DD HH:MMZ` contract (the estate-wide format). When
    // SOURCE_DATE_EPOCH is set (reproducible builds), that instant is
    // the stamp instead - byte-identical rebuilds stay
    // byte-identical.
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let build_time = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|raw| raw.trim().parse::<i64>().ok())
        .filter(|secs| *secs >= 0)
        .map(format_unix_secs_as_build_time)
        .unwrap_or_else(format_build_time_utc);
    println!("cargo:rustc-env=ZYCLANIUM_BUILD_TIME={build_time}");
}

/// The D5 commit-signature stamp lane: build/gpg.rs verifies the
/// commit this build rides (HEAD, the same object the sha chain
/// above resolved) against the pinned maintainer key in an isolated
/// keyring, and stamps ZYCLANIUM_VCS_COMMIT_SIG for the runtime
/// `sig` matrix's D5 row.
fn stamp_vcs_commit_signature() {
    gpg::stamp_commit_signature();
}

/// The D4 object-integrity stamp: BLAKE3 over the staged eBPF
/// object's exact bytes, the digest the runtime sig matrix's D4 row
/// re-verifies from the embedded bytes alone.
fn stamp_ebpf_object_digest(data: &[u8]) {
    println!(
        "cargo:rustc-env=ZYCLANIUM_EBPF_OBJECT_B3={}",
        blake3::blake3_hex(data)
    );
}

/// UTC date-time from the epoch clock, std only (the lineage
/// no-chrono law: Howard Hinnant's civil_from_days algorithm,
/// http://howardhinnant.github.io/date_algorithms.html).
fn format_build_time_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    format_unix_secs_as_build_time(secs)
}

/// Pure formatting function - takes unix-epoch seconds and returns
/// `YYYY-MM-DD HH:MMZ` (ISO 8601, UTC, minute precision). Separated
/// from [`format_build_time_utc`] so the algorithm is unit-testable
/// without depending on the wall clock.
fn format_unix_secs_as_build_time(total_secs: i64) -> String {
    let days = total_secs.div_euclid(86_400);
    let secs_of_day = total_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}Z")
}

/// Hinnant's civil_from_days: days since 1970-01-01 to (y, m, d).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097); // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ── The commit-sha chain (the zejtron build.rs lineage) ───────────

/// First step of the chain: `git rev-parse --short=7 HEAD`. Returns
/// `None` when git is absent, fails (no `.git` - a registry extract),
/// or answers something other than usable hex.
fn git_short_sha() -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "--short=7", "HEAD"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let sha = String::from_utf8(out.stdout).ok()?;
    normalize_short_sha(sha.trim())
}

/// Second step of the chain: a full sha from CI env (`GITHUB_SHA`),
/// normalized to the same 7-char short shape.
fn env_short_sha(var: &str) -> Option<String> {
    normalize_short_sha(&std::env::var(var).ok()?)
}

/// Parses the `sha1` field out of a `.cargo_vcs_info.json` document.
/// Pure string extraction - build.rs stays dependency-free (std
/// only), so there is no JSON crate here. The document shape is
/// stable: `{"git":{"sha1":"<40 hex>","dirty":bool},"path_in_vcs":""}`
/// (field order is not guaranteed, so the parse anchors on the
/// `"sha1"` key, not on byte offsets).
fn parse_vcs_sha_json(text: &str) -> Option<String> {
    let key = "\"sha1\"";
    let key_at = text.find(key)?;
    let after_key = &text[key_at + key.len()..];
    let colon_at = after_key.find(':')?;
    let value = after_key[colon_at + 1..].trim_start();
    let value = value.strip_prefix('"')?;
    let end = value.find('"')?;
    normalize_short_sha(&value[..end])
}

/// Third step of the chain: read `.cargo_vcs_info.json` from the
/// package root (cargo materializes the file beside the manifest when
/// it packs the crate). Returns `None` when the file is missing
/// (ordinary dev builds - the normal case) or unusable.
fn packaged_vcs_sha() -> Option<String> {
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(manifest_dir.join(".cargo_vcs_info.json")).ok()?;
    parse_vcs_sha_json(&text)
}

/// Shared chain normalizer: a sha is usable when it is 7..=40 ASCII
/// hex characters; the short form is the first 7, lowercased - one
/// canonical shape across all three chain sources. Rejects everything
/// else (`HEAD`, empty, truncated, non-hex noise).
fn normalize_short_sha(s: &str) -> Option<String> {
    let n = s.trim();
    let len = n.len();
    if !(7..=40).contains(&len) || !n.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let short: String = n.chars().take(7).collect();
    Some(short.to_ascii_lowercase())
}

/// The nested eBPF cross-build (see the module doc). The ebpf
/// feature gates it; a dormant build stamps the honest lane instead.
fn build_ebpf_objects() {
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ebpf_dir = manifest_dir.join("ebpf");

    // Rerun triggers: the ebpf crate's sources and its build wiring.
    // ebpf/target is deliberately NOT watched — the nested cargo
    // owns its own freshness, and watching build output would loop.
    for rel in [
        "src",
        "Cargo.toml",
        ".cargo/config.toml",
        "rust-toolchain.toml",
    ] {
        println!("cargo:rerun-if-changed={}", ebpf_dir.join(rel).display());
    }

    println!("cargo:rerun-if-env-changed=ZYCLANIUM_USE_PREBUILT_EBPF");
    // The prebuilt lane's two files, watched on every lane: the
    // source-built lane reads the manifest for its freshness arm.
    for file in [
        "ebpf-prebuilt/manifest.toml",
        "ebpf-prebuilt/zyclanium-ebpf.o",
    ] {
        println!(
            "cargo:rerun-if-changed={}",
            manifest_dir.join(file).display()
        );
    }

    // Only the ebpf feature needs the object.
    if std::env::var_os("CARGO_FEATURE_EBPF").is_none() {
        println!("cargo:rustc-env=ZYCLANIUM_EBPF_LANE=dormant (not compiled)");
        return;
    }

    // The registry lane: a tarball extract carries no nested ebpf/
    // workspace, and cargo stamps a registry package with
    // .cargo_vcs_info.json. Either sign stages the tracked object.
    let packaged = manifest_dir.join(".cargo_vcs_info.json").is_file();
    if !ebpf_dir.join("Cargo.toml").is_file() || packaged {
        prebuilt::stage_prebuilt_object(&manifest_dir, "registry-prebuilt");
        return;
    }

    // The opt-in lane: the same tracked bytes without the eBPF
    // toolchain. No workflow sets it - the release lane builds from
    // source, and the parity tests keep the two the same bytes.
    if std::env::var_os("ZYCLANIUM_USE_PREBUILT_EBPF").as_deref() == Some(std::ffi::OsStr::new("1"))
    {
        prebuilt::stage_prebuilt_object(&manifest_dir, "release-prebuilt");
        return;
    }

    // NIGHT-host-1's lesson, M0a scale: preflight the two host
    // prerequisites BEFORE the nested build, so a failure names the
    // exact missing piece and the one-command fix instead of
    // surfacing rustup's or the linker's raw error text after the
    // dependency tree has already compiled.
    preflight_ebpf_prerequisites();

    // Invoke the nested build through `rustup run <pin> cargo` —
    // the lineage lesson: the CARGO env var handed to build scripts
    // points at the RESOLVED toolchain cargo (stable here), which
    // bypasses rustup's toolchain-file resolution and would
    // silently drop the nightly-only -Z build-std flag. cwd inside
    // ebpf/ keeps the crate's own .cargo/config.toml in effect;
    // target and build-std are ALSO passed explicitly so the
    // invocation is correct even without the config.
    // The lineage workaround: the parent cargo exports RUSTC
    // pointing at the ROOT build's (stable) rustc — without
    // removing it, the nightly sub-build would compile
    // build-std core with the stable compiler and fail on its
    // missing rust-src. The sub-build must resolve its own
    // rustc.
    // The rustflags shadow (night-init-engine-1, the
    // reproducibility fix): the parent cargo ALSO exports
    // CARGO_ENCODED_RUSTFLAGS (its own target's flags — e.g. the
    // root musl crt-static), and any RUSTFLAGS from CI or the
    // invoking shell rides along; the nested cargo lets that env
    // SHADOW the ebpf crate's own .cargo/config.toml rustflags.
    // Two consequences, both real: the nested object compiled
    // with the PARENT's flags (no target-cpu=v3, so the loss
    // counters' 64-bit atomic RMW missed the BPF_ATOMIC path; no
    // debuginfo=2/--btf), and the nested object could never be
    // byte-identical to the direct `cd ebpf && cargo build`
    // route — the reproducible lane's cmp caught it. The nested
    // build is hermetic: only the ebpf crate's own config speaks.
    let status = Command::new("rustup")
        .args(["run", EBPF_TOOLCHAIN, "cargo"])
        .current_dir(&ebpf_dir)
        .args([
            "build",
            "--release",
            "--locked",
            "--target",
            "bpfel-unknown-none.json",
        ])
        .args(["-Z", "build-std=core"])
        .args(["-Z", "json-target-spec"])
        .env_remove("RUSTC")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .env_remove("RUSTC_WRAPPER")
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .status()
        .unwrap_or_else(|e| panic!("failed to launch `rustup run {EBPF_TOOLCHAIN} cargo` — rustup is a hard prerequisite of the pure-Rust eBPF build: {e}"));
    if !status.success() {
        panic!(
            "the pure-Rust eBPF build failed with prerequisites present \
             ({EBPF_TOOLCHAIN} and bpf-linker were both verified by the \
             preflight) — the nested cargo output above is the actual error"
        );
    }

    // Stage the object into OUT_DIR under the loader's expected
    // name (the .o suffix is the staged-object convention the
    // loader's include_bytes! path names). The loader includes the
    // staged bytes at compile time via
    // include_bytes!(concat!(env!("OUT_DIR"), "/zyclanium-ebpf.o"))
    // - the object rides inside the binary, so no runtime path
    // stamp exists (night-masterzen-2: the old env-stamp + fs::read
    // shape only worked on the build machine).
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let release_dir = ebpf_dir
        .join("target")
        .join("bpfel-unknown-none")
        .join("release");
    let src = release_dir.join("zyclanium-ebpf");
    let data = std::fs::read(&src)
        .unwrap_or_else(|e| panic!("eBPF object {} unreadable: {e}", src.display()));
    // Structural validation: a BPF ELF begins with the ELF magic
    // and is at least a minimal object (the aya-obj parse tests in
    // the test tree carry the deeper proof).
    validate_ebpf_object(&data, &src);
    // The D4 object-integrity stamp: the digest over the exact bytes
    // being staged, the same digest the runtime sig matrix's D4 row
    // recomputes from the embedded object.
    stamp_ebpf_object_digest(&data);
    let dst = out_dir.join("zyclanium-ebpf.o");
    std::fs::write(&dst, &data)
        .unwrap_or_else(|e| panic!("failed to stage {} into OUT_DIR: {e}", dst.display()));
    // The advisory arm of the prebuilt lane's freshness contract.
    prebuilt::check_lane_freshness(&manifest_dir, &data);

    println!("cargo:rustc-env=ZYCLANIUM_EBPF_LANE=source-built");
}

/// The preflight: both prerequisites present, or a named refusal
/// with the one-command fix. A warm ebpf/target cache makes a
/// missing bpf-linker invisible until the next clean build, so the
/// check runs every time, not only on cold builds.
fn preflight_ebpf_prerequisites() {
    let rustup_ok = Command::new("rustup")
        .args(["toolchain", "list"])
        .output()
        .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains(EBPF_TOOLCHAIN))
        .unwrap_or(false);
    if !rustup_ok {
        panic!(
            "the eBPF build needs the dated nightly pin {EBPF_TOOLCHAIN} \
             (rust-src component included). one-command fix: \
             ./scripts/dev/bootstrap-ebpf.sh"
        );
    }
    let linker_ok = std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join("bpf-linker").is_file()))
        .unwrap_or(false);
    if !linker_ok {
        panic!(
            "the eBPF build needs bpf-linker (pin 0.11.1) on PATH. \
             one-command fix: ./scripts/dev/bootstrap-ebpf.sh"
        );
    }
}

/// Structural validation of the staged object: ELF magic, 64-bit,
/// little-endian, at least large enough to carry sections. The
/// aya-obj parse test in the test tree is the deeper proof; this
/// check exists so a corrupted artifact cannot be staged silently.
fn validate_ebpf_object(data: &[u8], path: &Path) {
    let name = path.display();
    assert!(
        data.len() >= 64,
        "eBPF object {name} too small: {} bytes",
        data.len()
    );
    assert!(
        data[..4] == [0x7f, b'E', b'L', b'F'],
        "eBPF object {name} is not an ELF (bad magic)"
    );
    assert_eq!(
        data[4], 2,
        "eBPF object {name} is not ELF64 (class {})",
        data[4]
    );
    assert_eq!(
        data[5], 1,
        "eBPF object {name} is not little-endian (encoding {})",
        data[5]
    );
}
