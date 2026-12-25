// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
//
// The prebuilt lane's staging and verification (NIGHT-ask-2, the
// zyntralium build/prebuilt.rs shape): a registry tarball carries no
// ebpf/ tree (cargo's package walk skips the detached nested
// workspace), so the tap's object rides the tarball as the
// maintainer-built ebpf-prebuilt/zyclanium-ebpf.o with its provenance
// manifest. This module verifies the manifest pins against the staged
// bytes before anything is embedded.
//
// The hard rule: the manifest's object BLAKE3 and size MUST match the
// staged bytes before anything is staged - a stale or tampered lane
// panics naming both hashes, never silently embeds an object the
// manifest does not describe. The structural ELF validation (the same
// law the source-built lane applies) runs first, so a truncated object
// fails on its shape before its identity is questioned. The manifest is
// generator-controlled (scripts/release/refresh-prebuilt.sh - the ONE
// WRITER), so the parser anchors on that exact shape: no TOML crate,
// std only.
//
// The reader-side twin of the tree pin (the staleness guard: any
// change under ebpf/ fails the parity tests until the lane is
// refreshed) lives in src/ebpf/prebuilt.rs, which rides every
// `cargo test`.

use std::path::Path;

/// The object the lane carries (the manifest row's stem).
const OBJECT: &str = "zyclanium-ebpf";

/// The manifest row for [`OBJECT`]: its BLAKE3 and its size.
struct Pin {
    blake3: String,
    size: u64,
}

/// The quoted-string read behind the line anchors: `key` is the full
/// literal prefix, the value runs to the closing quote.
fn quoted<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(key)?;
    let end = rest.find('"')?;
    Some(&rest[..end])
}

/// Parse the manifest row for [`OBJECT`] out of the generator-written
/// text (header lines never start with `name = ` or `blake3 = `).
fn object_pin(text: &str) -> Option<Pin> {
    let mut name = None;
    let mut blake3 = None;
    let mut size = None;
    for line in text.lines() {
        let line = line.trim_start();
        if let Some(v) = quoted(line, "name = \"") {
            name = Some(v);
        }
        if let Some(v) = quoted(line, "blake3 = \"") {
            blake3 = Some(v);
        }
        if let Some(v) = line.strip_prefix("size = ") {
            size = v.trim().parse::<u64>().ok();
        }
    }
    if name? != OBJECT {
        return None;
    }
    Some(Pin {
        blake3: blake3?.to_owned(),
        size: size?,
    })
}

/// The tracked object and its manifest row, verified: the ELF law
/// first, then the size and the BLAKE3 against the manifest. The Err
/// text names the exact drift and rides the caller's panic.
fn read_verified(manifest_dir: &Path) -> Result<Vec<u8>, String> {
    let dir = manifest_dir.join("ebpf-prebuilt");
    let path = dir.join(format!("{OBJECT}.o"));
    let manifest_path = dir.join("manifest.toml");
    let text = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("{} is unreadable ({e})", manifest_path.display()))?;
    let pin = object_pin(&text).ok_or_else(|| {
        format!(
            "{} carries no parsable [[object]] row for {OBJECT} (name/blake3/size)",
            manifest_path.display()
        )
    })?;
    let data = std::fs::read(&path)
        .map_err(|e| format!("the object {} is unreadable ({e})", path.display()))?;
    crate::validate_ebpf_object(&data, &path);
    if data.len() as u64 != pin.size {
        return Err(format!(
            "object size drift: the manifest pins {} bytes but the staged object is {} bytes",
            pin.size,
            data.len()
        ));
    }
    let actual = crate::blake3::blake3_hex(&data);
    if actual != pin.blake3 {
        return Err(format!(
            "object blake3 drift: the manifest pins {} but the staged object hashes to {}",
            pin.blake3, actual
        ));
    }
    Ok(data)
}

/// Stage the manifest-pinned eBPF object for registry and release
/// builds. It lands in OUT_DIR under the exact name the loader's
/// include_bytes! path expects, so the embedding pipeline downstream of
/// this point is byte-for-byte the source-built lane's. A missing,
/// damaged, or stale lane panics with the honest diagnosis and the one
/// remedy (the refresh script).
pub(crate) fn stage_prebuilt_object(manifest_dir: &Path, lane: &str) {
    // The rerun triggers for the lane's two files are declared by the
    // caller, on every lane (the source-built lane reads the manifest
    // for its freshness arm too).
    let data = read_verified(manifest_dir).unwrap_or_else(|drift| {
        panic!(
            "the {lane} eBPF build requires the prebuilt object {OBJECT}, but the lane is \
             incomplete or stale: {drift}. Regenerate it with \
             ./scripts/release/refresh-prebuilt.sh; embedding unverified bytes is never \
             an option"
        )
    });
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let dst = out_dir.join(format!("{OBJECT}.o"));
    std::fs::write(&dst, &data)
        .unwrap_or_else(|e| panic!("failed to stage {} into OUT_DIR: {e}", dst.display()));
    // The D4 stamp: the digest over the EXACT bytes staged for embedding
    // (equal to the manifest's pin by construction).
    crate::stamp_ebpf_object_digest(&data);
    println!("cargo:rustc-env=ZYCLANIUM_EBPF_LANE={lane}");
}

/// The manifest's BLAKE3 for the object - the freshness arm's reference
/// for a source-built object. `None` when the lane is absent or
/// unreadable (the arm then stays silent: there is nothing to compare).
fn prebuilt_object_blake3(manifest_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(manifest_dir.join("ebpf-prebuilt/manifest.toml")).ok()?;
    object_pin(&text).map(|pin| pin.blake3)
}

/// The build-time arm of the freshness contract: a source-built object
/// that no longer matches the tracked lane means ebpf/ changed after
/// the lane was generated. Advisory here (a host's linker output may
/// differ byte-wise); the parity tests are the enforcement arm.
pub(crate) fn check_lane_freshness(manifest_dir: &Path, built: &[u8]) {
    if let Some(pinned) = prebuilt_object_blake3(manifest_dir) {
        let actual = crate::blake3::blake3_hex(built);
        if actual != pinned {
            println!(
                "cargo:warning=the prebuilt eBPF lane is stale: the source-built object \
                 hashes to {actual} but ebpf-prebuilt/manifest.toml pins {pinned}. Run \
                 ./scripts/release/refresh-prebuilt.sh and commit ebpf-prebuilt/"
            );
        }
    }
}
