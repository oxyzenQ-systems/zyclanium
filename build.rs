// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The root build script: version/provenance stamps + the nested
//! eBPF cross-build driver (the lineage pipeline, M0a scale).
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

use std::path::{Path, PathBuf};
use std::process::Command;

/// The dated nightly pin driving the nested cross-build — mirrors
/// ebpf/rust-toolchain.toml and the pin bootstrap-ebpf.sh installs.
/// Bump all three together.
const EBPF_TOOLCHAIN: &str = "nightly-2026-09-18";

fn main() {
    // Version/provenance stamps ride every build.
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs/");
    stamp_identity();

    build_ebpf_objects();
}

/// The identity stamps `zyclanium -V` renders: the git short hash
/// and the UTC build time (Hinnant's civil-from-days algorithm, std
/// only — the no-chrono law).
fn stamp_identity() {
    let hash = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=ZYCLANIUM_GIT_HASH={hash}");

    let build_time = format_build_time_utc();
    println!("cargo:rustc-env=ZYCLANIUM_BUILD_TIME={build_time}");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
}

/// UTC date-time from the epoch clock, std only (the lineage
/// no-chrono law: Howard Hinnant's civil_from_days algorithm,
/// http://howardhinnant.github.io/date_algorithms.html). When
/// SOURCE_DATE_EPOCH is set (reproducible builds), that instant is
/// the stamp instead — byte-identical rebuilds stay byte-identical.
fn format_build_time_utc() -> String {
    let secs = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0)
        });

    let days = secs.div_euclid(86_400);
    let secs_of_day = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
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

    // Only the ebpf feature needs the object.
    if std::env::var_os("CARGO_FEATURE_EBPF").is_none() {
        println!("cargo:rustc-env=ZYCLANIUM_EBPF_LANE=dormant (not compiled)");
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
    let dst = out_dir.join("zyclanium-ebpf.o");
    std::fs::write(&dst, &data)
        .unwrap_or_else(|e| panic!("failed to stage {} into OUT_DIR: {e}", dst.display()));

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
