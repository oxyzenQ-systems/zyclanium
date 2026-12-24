// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The embedded-object parse lane: the shipped eBPF bytes parse
//! under aya-obj — the same parser crate aya 0.16 compiles in. A
//! dormant build (--no-default-features) has no object and no aya;
//! the parse lane is feature-gated to match, honestly absent rather
//! than failing.
#![cfg(feature = "ebpf")]

use aya_obj::Object;
use aya_obj::maps::PinningType;

/// The embedded object is where build.rs staged it for this test
/// target: cargo's OUT_DIR for the root crate's build script.
fn embedded_object() -> &'static [u8] {
    // OUT_DIR at test runtime points at the TEST harness's own
    // OUT_DIR, not the root build script's — so the object is
    // located relative to the manifest via CARGO_MANIFEST_DIR and
    // the known nested-build output path. This is the same byte
    // stream the loader embeds (the nested build is deterministic
    // for a given toolchain pin).
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let path = std::path::Path::new(&manifest)
        .join("ebpf/target/bpfel-unknown-none/release/zyclanium-ebpf");
    std::fs::read(path)
        .expect("the eBPF object must exist (build the ebpf feature first)")
        .leak()
}

#[test]
fn embedded_object_parses_with_aya() {
    let bytes = embedded_object();
    let parsed = Object::parse(bytes).expect("the embedded eBPF object must parse under aya-obj");
    // The M0a contract: exactly one program, the tracepoint.
    assert_eq!(
        parsed.programs.len(),
        1,
        "M0a ships exactly one program, found: {:?}",
        parsed.programs.keys().collect::<Vec<_>>()
    );
    assert!(
        parsed.programs.contains_key("sched_process_exec"),
        "the one program must be sched_process_exec"
    );
    // The two maps, by their ELF names.
    let map_names: Vec<&str> = parsed.maps.keys().map(|s| s.as_str()).collect();
    assert!(
        map_names.contains(&"exec_events"),
        "exec_events map missing, found: {map_names:?}"
    );
    assert!(
        map_names.contains(&"loss_stats"),
        "loss_stats map missing, found: {map_names:?}"
    );
}

/// The attach-pin contract (night-masterzen-2): both maps must
/// declare `pinning = LIBBPF_PIN_BY_NAME` in the shipped ELF. The
/// loader's `default_map_pin_directory` only pins maps that carry
/// the BY_NAME stamp — a map built with a plain constructor stamps
/// `PinningType::None`, aya creates it unpinned, and every attach on
/// every kernel dies at the verification door ("map did not land").
/// This assertion reads the real shipped bytes, so the constructor
/// regression cannot land again silently.
#[test]
fn both_maps_declare_pinning_by_name() {
    let bytes = embedded_object();
    let parsed = Object::parse(bytes).expect("the embedded eBPF object must parse under aya-obj");
    for name in ["exec_events", "loss_stats"] {
        let map = parsed
            .maps
            .get(name)
            .unwrap_or_else(|| panic!("map {name} missing, found: {:?}", parsed.maps.keys()));
        assert_eq!(
            map.pinning(),
            PinningType::ByName,
            "map {name} must declare LIBBPF_PIN_BY_NAME - a None stamp means aya never pins it and attach refuses on every host"
        );
    }
}

#[test]
fn embedded_object_is_elf64_bpfel() {
    let bytes = embedded_object();
    assert!(bytes.len() > 64, "object suspiciously small");
    assert_eq!(&bytes[..4], &[0x7f, b'E', b'L', b'F'], "ELF magic");
    assert_eq!(bytes[4], 2, "ELF64");
    assert_eq!(bytes[5], 1, "little-endian");
    let machine = u16::from_le_bytes([bytes[18], bytes[19]]);
    assert_eq!(machine, 247, "e_machine must be BPF (247), got {machine}");
}
