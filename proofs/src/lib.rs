// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! night-focus-1 (the proven datapath): the proof-harness package's
//! root. The pure cores compile here from their own files (#[path]
//! wirings - the fuzz harnesses' include law), and the instrument
//! attaches as a cfg-gated module:
//!
//!  * `property_tests` - #[cfg(test)]: proptest exhaustion of the
//!    cores' laws on stable, 4096 shrinkable cases per law per run
//!    (the standing lane: `cargo test --manifest-path
//!    proofs/Cargo.toml --locked`, rootless by construction).
//!
//! The cores are law libraries: the instrument uses the slice of
//! each core its laws name, so dead-code silence is the honest
//! crate posture here (every unused fn is pinned by another tree -
//! the root crate compiles the same bytes into the binary).

#![allow(dead_code)]

// -- The included law files (the SAME bytes the binary builds -
// wired the fuzz-harness way, one inclusion per file per binary).
// The harness modules consume these, never their own copies.

/// The userspace tree's shared helpers: the comm-bytes sanitizer
/// (every kernel string that crosses into the terminal goes
/// through it) and the bounded integer parser.
#[path = "../../src/util/mod.rs"]
pub mod util_core;

/// The estate's std-only BLAKE3 (the same file build.rs and the
/// provenance module include - one implementation, three binaries).
#[path = "../../build/blake3.rs"]
pub mod blake3_core;

/// The JSON string escaper (the writer's one gate for every
/// string that enters a JSON lane).
#[path = "../../src/json/escape.rs"]
pub mod escape_core;

#[cfg(test)]
mod property_tests;
