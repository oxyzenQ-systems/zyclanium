// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The prebuilt eBPF lane (NIGHT-ask-2, the zyntralium and zejtron
//! `ebpf-prebuilt/` shape): the maintainer-built eBPF object tracked
//! under `ebpf-prebuilt/` beside its provenance manifest
//! (`manifest.toml`). A registry tarball carries no `ebpf/` tree
//! (cargo's package walk skips the detached nested workspace), so the
//! tarball ships this object instead, and the release lane opts into
//! the same tracked bytes through `ZYCLANIUM_USE_PREBUILT_EBPF=1`.
//! A checkout that has the `ebpf/` sources always builds them from
//! source - the prebuilt object is never a silent local substitute.
//!
//! This module is the READER: it parses the manifest, pins the live
//! `ebpf/` tree, and holds the parity tests every `cargo test` run
//! enforces. The WRITER is the ignored test
//! [`tests::write_the_lane`], the one command behind
//! `scripts/release/refresh-prebuilt.sh` - writer and reader share
//! this file's hash recipe, so the two can never drift apart.
//!
//! Both pins are BLAKE3 over the crate's own std-only implementation
//! (build/blake3.rs through the provenance anchor's include - the same
//! family the sig matrix's D4 row rides), so the lane needs no external
//! digest tool.

use crate::info::provenance::blake3;
use std::path::PathBuf;
use std::process::Command;

/// The lane directory, relative to the manifest root.
pub(crate) const LANE_DIR: &str = "ebpf-prebuilt";

/// The object's name (the manifest row's stem; the file appends `.o`).
pub(crate) const OBJECT: &str = "zyclanium-ebpf";

/// The bpf-linker pin the lane was linked with (the build script's
/// own prerequisite pin).
pub(crate) const BPF_LINKER: &str = "0.11.1";

/// One `[[object]]` row: the pin a build verifies its staged bytes
/// against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectPin {
    pub name: String,
    pub blake3: String,
    pub size: u64,
}

/// The manifest: the provenance header and the object rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub toolchain: String,
    pub bpf_linker: String,
    pub ebpf_tree_blake3: String,
    pub built_by: String,
    pub objects: Vec<ObjectPin>,
}

fn quoted(line: &str, key: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix(key)?;
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Parse the generator-controlled manifest. The anchors are
/// line-start-exact, so the header's `ebpf_tree_blake3` key can never
/// satisfy an object row's `blake3` anchor. A manifest without the
/// four header facts and at least one well-formed object row is not a
/// lane; the caller refuses it by name.
pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let mut header = (String::new(), String::new(), String::new(), String::new());
    let mut objects: Vec<ObjectPin> = Vec::new();
    let mut row: Option<ObjectPin> = None;
    for line in text.lines() {
        let line = line.trim_start();
        if line.starts_with("[[object]]") {
            if let Some(row) = row.take() {
                objects.push(row);
            }
            row = Some(ObjectPin {
                name: String::new(),
                blake3: String::new(),
                size: 0,
            });
            continue;
        }
        if let Some(pin) = row.as_mut() {
            if let Some(v) = quoted(line, "name = \"") {
                pin.name = v;
            }
            if let Some(v) = quoted(line, "blake3 = \"") {
                pin.blake3 = v;
            }
            if let Some(v) = line
                .strip_prefix("size = ")
                .and_then(|r| r.trim().parse().ok())
            {
                pin.size = v;
            }
            continue;
        }
        if let Some(v) = quoted(line, "toolchain = \"") {
            header.0 = v;
        }
        if let Some(v) = quoted(line, "bpf_linker = \"") {
            header.1 = v;
        }
        if let Some(v) = quoted(line, "ebpf_tree_blake3 = \"") {
            header.2 = v;
        }
        if let Some(v) = quoted(line, "built_by = \"") {
            header.3 = v;
        }
    }
    if let Some(row) = row.take() {
        objects.push(row);
    }
    objects.retain(|pin| !pin.name.is_empty());
    let malformed = objects
        .iter()
        .any(|pin| !is_hex64(&pin.blake3) || pin.size == 0);
    if header.0.is_empty()
        || header.1.is_empty()
        || !is_hex64(&header.2)
        || header.3.is_empty()
        || objects.is_empty()
        || malformed
    {
        return Err(
            "the manifest needs toolchain, bpf_linker, ebpf_tree_blake3 (64 hex), built_by, \
             and one [[object]] row carrying name, blake3 (64 hex), and size"
                .to_owned(),
        );
    }
    Ok(Manifest {
        toolchain: header.0,
        bpf_linker: header.1,
        ebpf_tree_blake3: header.2,
        built_by: header.3,
        objects,
    })
}

/// The manifest root (the crate directory, stamped at compile time).
fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The crate directory's absolute path at run time - the same root
/// the build script reads the lane from.
pub fn lane_path(relative: &str) -> PathBuf {
    manifest_dir().join(relative)
}

/// The ebpf/ tree pin: BLAKE3 over the git-tracked `ebpf/` files,
/// byte-sorted by path - for each file its path, a NUL, the hex
/// BLAKE3 of its content, a NUL, all framed into one buffer and
/// hashed once. The path rides the stream, so a content-preserving
/// rename still stales the pin (the pin describes the tree, not just
/// its content). `None` when git cannot list the tree (no checkout,
/// no git) - the parity test then refuses, it never waives.
pub fn ebpf_tree_blake3() -> Option<String> {
    let out = Command::new("git")
        .args(["ls-files", "-z", "--", "ebpf/"])
        .current_dir(manifest_dir())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let mut paths: Vec<&[u8]> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .collect();
    paths.sort_unstable();
    let mut framed = Vec::new();
    for path in paths {
        let path = String::from_utf8(path.to_vec()).ok()?;
        let content = std::fs::read(manifest_dir().join(&path)).ok()?;
        framed.extend_from_slice(path.as_bytes());
        framed.push(0);
        framed.extend_from_slice(blake3::blake3_hex(&content).as_bytes());
        framed.push(0);
    }
    Some(blake3::blake3_hex(&framed))
}

/// The toolchain pin the ebpf/ crate declares (its rust-toolchain
/// channel), the fact the manifest's toolchain row must equal.
pub fn ebpf_toolchain_pin() -> Option<String> {
    let text = std::fs::read_to_string(manifest_dir().join("ebpf/rust-toolchain.toml")).ok()?;
    text.lines()
        .find(|l| l.trim_start().starts_with("channel = "))
        .and_then(|l| quoted(l, "channel = \""))
}

/// The manifest text of the tracked lane.
pub fn tracked_manifest() -> Option<String> {
    std::fs::read_to_string(lane_path(&format!("{LANE_DIR}/manifest.toml"))).ok()
}

/// The tracked object's bytes.
pub fn tracked_object() -> Option<Vec<u8>> {
    std::fs::read(lane_path(&format!("{LANE_DIR}/{OBJECT}.o"))).ok()
}

pub(crate) mod tests {
    use super::*;

    /// The manifest parses and names exactly this crate's object.
    #[cfg_attr(
        miri,
        ignore = "reads the tracked ebpf-prebuilt/manifest.toml from disk"
    )]
    #[test]
    fn the_manifest_is_a_lane() {
        let text = tracked_manifest().expect("ebpf-prebuilt/manifest.toml is tracked");
        let manifest = parse_manifest(&text).expect("the manifest parses");
        assert_eq!(manifest.bpf_linker, BPF_LINKER);
        assert!(
            manifest.objects.iter().any(|pin| pin.name == OBJECT),
            "the manifest names {OBJECT}"
        );
        assert!(manifest.built_by.contains("rezky_nightky"));
    }

    /// The object on disk matches its manifest row (size + BLAKE3)
    /// and is a structurally sane ELF - a tampered or partially
    /// refreshed lane fails here instead of shipping.
    #[cfg_attr(miri, ignore = "reads the tracked object and manifest from disk")]
    #[test]
    fn the_object_matches_its_manifest_row() {
        let manifest = parse_manifest(&tracked_manifest().expect("the manifest")).unwrap();
        let pin = manifest
            .objects
            .iter()
            .find(|pin| pin.name == OBJECT)
            .expect("the object row");
        let data = tracked_object().expect("the tracked object");
        assert_eq!(data.len() as u64, pin.size, "size drift");
        assert_eq!(blake3::blake3_hex(&data), pin.blake3, "blake3 drift");
        assert_eq!(&data[..4], b"\x7fELF", "the ELF magic");
        assert!(data.len() >= 64, "an ELF64 header fits");
    }

    /// The lane pins the live ebpf/ tree: any change under ebpf/
    /// stales the pin until the lane is refreshed.
    #[cfg_attr(miri, ignore = "runs git and reads the tracked ebpf/ tree from disk")]
    #[test]
    fn the_lane_pins_the_live_ebpf_tree() {
        let manifest = parse_manifest(&tracked_manifest().expect("the manifest")).unwrap();
        let live = ebpf_tree_blake3().expect("git lists the ebpf/ tree");
        assert_eq!(
            live, manifest.ebpf_tree_blake3,
            "ebpf/ changed after the prebuilt lane was generated - run \
             ./scripts/release/refresh-prebuilt.sh and commit ebpf-prebuilt/"
        );
        let pin = ebpf_toolchain_pin().expect("ebpf/rust-toolchain.toml");
        assert_eq!(pin, manifest.toolchain, "the toolchain row lags the pin");
    }

    /// A malformed manifest is refused by name, never half-parsed.
    #[test]
    fn a_malformed_manifest_is_refused() {
        let bad = "toolchain = \"x\"\nbpf_linker = \"0.11.1\"\nebpf_tree_blake3 = \"abc\"\n\
                   built_by = \"someone\"\n[[object]]\nname = \"o\"\nblake3 = \"zz\"\nsize = 1\n";
        assert!(parse_manifest(bad).is_err());
        assert!(parse_manifest("").is_err());
    }

    /// The ignored writer: rebuild the lane from the object the build
    /// just staged. One command behind
    /// scripts/release/refresh-prebuilt.sh; never part of a plain
    /// `cargo test`.
    #[cfg(feature = "ebpf")]
    #[test]
    #[ignore = "the lane writer: run through scripts/release/refresh-prebuilt.sh"]
    fn write_the_lane() {
        let object = include_bytes!(concat!(env!("OUT_DIR"), "/zyclanium-ebpf.o"));
        let dir = lane_path(LANE_DIR);
        std::fs::create_dir_all(&dir).expect("the lane directory");
        std::fs::write(dir.join(format!("{OBJECT}.o")), object).expect("the object");

        let stamp = Command::new("date")
            .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_else(|| "unknown".to_owned());
        let text = format!(
            "# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)\n\
             # SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial\n\
             #\n\
             # zyclanium prebuilt eBPF object manifest (NIGHT-ask-2). Generated by\n\
             # scripts/release/refresh-prebuilt.sh - the ONE WRITER of the lane;\n\
             # regenerate after any change under ebpf/ (the parity tests fail\n\
             # until the refresh lands). ebpf_tree_blake3 pins the exact ebpf/\n\
             # source tree the object was built from (src/ebpf/prebuilt.rs owns\n\
             # the recipe). built_by records the identity that drove the build.\n\
             \n\
             toolchain = \"{toolchain}\"\n\
             bpf_linker = \"{BPF_LINKER}\"\n\
             generated = \"{stamp}\"\n\
             ebpf_tree_blake3 = \"{tree}\"\n\
             built_by = \"rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>\"\n\
             \n\
             [[object]]\n\
             name = \"{OBJECT}\"\n\
             blake3 = \"{digest}\"\n\
             size = {size}\n",
            toolchain = ebpf_toolchain_pin().expect("ebpf/rust-toolchain.toml"),
            tree = ebpf_tree_blake3().expect("git lists the ebpf/ tree"),
            digest = blake3::blake3_hex(object),
            size = object.len(),
        );
        std::fs::write(dir.join("manifest.toml"), text).expect("the manifest");
    }
}
