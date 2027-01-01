// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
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
    // The M0a+ZX5..ZX9 contract: seven programs, all tracepoints —
    // exec, fork, exit, runtime, wait, page-alloc, block-io.
    assert_eq!(
        parsed.programs.len(),
        7,
        "the embedded tap must contain exactly seven programs, found: {:?}",
        parsed.programs.keys().collect::<Vec<_>>()
    );
    assert!(
        parsed.programs.contains_key("sched_process_exec"),
        "the exec program must be present"
    );
    assert!(
        parsed.programs.contains_key("sched_stat_runtime"),
        "the runtime program must be present"
    );
    assert!(
        parsed.programs.contains_key("sched_stat_wait"),
        "the wait program must be present"
    );
    assert!(
        parsed.programs.contains_key("sched_process_fork"),
        "the fork program must be present"
    );
    assert!(
        parsed.programs.contains_key("sched_process_exit"),
        "the exit program must be present"
    );
    assert!(
        parsed.programs.contains_key("mm_page_alloc"),
        "the page-alloc program must be present"
    );
    assert!(
        parsed.programs.contains_key("block_bio_queue"),
        "the block program must be present"
    );
    // The six maps, by their ELF names - exactly six, no silent
    // seventh: a pin dir holds programs + links + maps, and the
    // witness battery names all twenty pins one by one.
    assert_eq!(
        parsed.maps.len(),
        6,
        "the embedded tap must carry exactly six maps, found: {:?}",
        parsed.maps.keys().collect::<Vec<_>>()
    );
    let map_names: Vec<&str> = parsed.maps.keys().map(|s| s.as_str()).collect();
    assert!(
        map_names.contains(&"exec_events"),
        "exec_events map missing, found: {map_names:?}"
    );
    assert!(
        map_names.contains(&"loss_stats"),
        "loss_stats map missing, found: {map_names:?}"
    );
    assert!(
        map_names.contains(&"runtime_ns"),
        "runtime_ns map missing, found: {map_names:?}"
    );
    assert!(
        map_names.contains(&"wait_ns"),
        "wait_ns map missing, found: {map_names:?}"
    );
    assert!(
        map_names.contains(&"page_alloc"),
        "page_alloc map missing, found: {map_names:?}"
    );
    assert!(
        map_names.contains(&"block_bytes"),
        "block_bytes map missing, found: {map_names:?}"
    );
}

/// The attach-pin contract (night-masterzen-2): every map must
/// declare `pinning = LIBBPF_PIN_BY_NAME` in the shipped ELF. The
/// loader's `default_map_pin_directory` only pins maps that carry
/// the BY_NAME stamp — a map built with a plain constructor stamps
/// `PinningType::None`, aya creates it unpinned, and every attach on
/// every kernel dies at the verification door ("map did not land").
/// This assertion reads the real shipped bytes, so the constructor
/// regression cannot land again silently. Every map in the object
/// is judged - the four the lane started with and the two the page
/// and block lanes added; a hand-kept name list is how a new map
/// ships unpinned.
#[test]
fn all_maps_declare_pinning_by_name() {
    let bytes = embedded_object();
    let parsed = Object::parse(bytes).expect("the embedded eBPF object must parse under aya-obj");
    assert!(!parsed.maps.is_empty(), "the object carries maps");
    for (name, map) in &parsed.maps {
        assert_eq!(
            map.pinning(),
            PinningType::ByName,
            "map {name} must declare LIBBPF_PIN_BY_NAME - a None stamp means aya never pins it and attach refuses on every host"
        );
    }
}

/// The ZX5..ZX9 map-type contract: every rate map (runtime_ns,
/// wait_ns, page_alloc, block_bytes) must be an LRU PERCPU hash —
/// the shape the aggregator's per-CPU sum and the honesty lane's
/// overflow semantics depend on. A plain hash or a plain percpu
/// hash here is a silent-undercount regression.
#[test]
fn stat_maps_are_lru_percpu_hash() {
    let bytes = embedded_object();
    let parsed = Object::parse(bytes).expect("the embedded eBPF object must parse under aya-obj");
    for name in ["runtime_ns", "wait_ns", "page_alloc", "block_bytes"] {
        let map = parsed.maps.get(name).unwrap_or_else(|| panic!("{name}"));
        let kind = map.map_type();
        // bpf_map_type::BPF_MAP_TYPE_LRU_PERCPU_HASH == 10 (the
        // UAPI stable enum value: UNSPEC 0, HASH 1, ARRAY 2,
        // PROG_ARRAY 3, PERF_EVENT_ARRAY 4, PERCPU_HASH 5,
        // PERCPU_ARRAY 6, STACK_TRACE 7, CGROUP_ARRAY 8, LRU_HASH
        // 9, LRU_PERCPU_HASH 10; aya-obj's map_type() answers the
        // raw u32).
        assert_eq!(
            kind, 10,
            "{name} must be BPF_MAP_TYPE_LRU_PERCPU_HASH (10), got {kind}"
        );
    }
}

/// The block accumulator's shape (night-oQs-1): read and write ride
/// their own 64-bit word, so the shipped map's value is two words
/// wide - never the retired eight-byte pair of 32-bit halves whose
/// read overflow carried into the write column. Read from the real
/// shipped bytes, so a regression to the packed shape fails here
/// before any host loads it.
#[test]
fn the_block_map_carries_two_64_bit_words() {
    let bytes = embedded_object();
    let parsed = Object::parse(bytes).expect("the embedded eBPF object must parse under aya-obj");
    let block = parsed
        .maps
        .get("block_bytes")
        .expect("the block map is present");
    assert_eq!(
        block.key_size(),
        8,
        "the block map is keyed by the 64-bit cgroup id"
    );
    assert_eq!(
        block.value_size(),
        16,
        "read and write each ride their own 64-bit word"
    );
}

/// night-focus-6: the object is path-independent. rustc embeds
/// absolute host paths (the cargo registry, the rust-src of the
/// build-std core, the checkout) in its debug info and BTF - on this
/// tree, two machines built objects of different sizes from one
/// source. The build trims them (ebpf/Cargo.toml trim-paths +
/// .cargo/config.toml remap-cwd-prefix); a surviving host path
/// means the trimming fell off a build route.
#[test]
fn embedded_object_carries_no_host_path() {
    let bytes = embedded_object();
    for needle in [
        "/home/",
        "/Users/",
        "/root/",
        "/tmp/",
        ".cargo/registry",
        ".rustup/toolchains",
    ] {
        assert!(
            !bytes.windows(needle.len()).any(|w| w == needle.as_bytes()),
            "the object embeds the host path {needle}"
        );
    }
    // The trimmed forms ride instead: the fixed checkout prefix.
    assert!(
        bytes
            .windows(b"/zyclanium/ebpf".len())
            .any(|w| w == b"/zyclanium/ebpf".as_slice()),
        "the checkout prefix is remapped to /zyclanium/ebpf"
    );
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
