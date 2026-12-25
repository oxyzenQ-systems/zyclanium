// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The build facts the doctor's BUILD block reports (the zyntralium
//! night-improve-66 parity): version, commit, variant, build time,
//! the rustc that compiled the binary, and the profile verdict. One
//! struct feeds both the human report and the JSON document, so the
//! two surfaces cannot drift apart.

/// The [profile.release] contract as ONE composed literal: the four
/// facts cargo exposes no env for, read off Cargo.toml's pinned
/// section and drift-guarded by the
/// `release_profile_consts_pin_the_manifest_contract` test below. If
/// the manifest changes, the test fails before the doctor can report
/// a stale contract.
const RELEASE_PROFILE_CONTRACT: &str = "lto=fat, codegen-units=1, panic=unwind, strip=true";

/// The cargo profile mode this binary was built through (cargo's own
/// PROFILE env, stamped by build.rs - compile-time truth).
fn profile_mode() -> &'static str {
    option_env!("ZYCLANIUM_PROFILE").unwrap_or("unknown")
}

/// The actual optimization level cargo used (cargo's OPT_LEVEL env),
/// so a RUSTFLAGS override shows up honestly.
fn opt_level() -> &'static str {
    option_env!("ZYCLANIUM_OPT_LEVEL").unwrap_or("?")
}

/// The one-line profile verdict. Release builds state the full
/// contract; every other mode must not claim it.
fn profile_line() -> String {
    match profile_mode() {
        "release" => format!(
            "release, opt-level={}, {RELEASE_PROFILE_CONTRACT}",
            opt_level()
        ),
        other => format!(
            "{other}, opt-level={} (not the release contract)",
            opt_level()
        ),
    }
}

/// The build facts of this binary (the doctor's BUILD block).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildInfo {
    /// The crate version this binary was cut from (raw semver - the
    /// human report adds the "v" prefix).
    pub version: &'static str,
    /// The commit this binary was built from (the version report's
    /// own three-step chain; "unknown" only when every lane failed).
    pub git_sha: &'static str,
    /// The canonical build label (`local-` prefixed when the build
    /// lane stamped nothing).
    pub variant: String,
    /// The UTC build time, minute precision.
    pub build_time: &'static str,
    /// The exact rustc that compiled this binary.
    pub rustc_version: &'static str,
    /// The one-line profile verdict (see [`profile_line`]).
    pub profile: String,
}

impl BuildInfo {
    /// Collect this binary's build facts.
    pub fn collect() -> Self {
        Self {
            version: crate::info::VERSION,
            git_sha: crate::info::build_hash(),
            variant: crate::info::build_label(),
            build_time: crate::info::build_time(),
            rustc_version: option_env!("ZYCLANIUM_RUSTC_VERSION").unwrap_or("unknown"),
            profile: profile_line(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A release build claims the release contract; any other mode
    /// never does.
    #[test]
    fn profile_line_claims_the_release_contract_only_in_release() {
        let line = profile_line();
        match profile_mode() {
            "release" => {
                assert!(line.starts_with("release, opt-level="), "{line}");
                for fact in ["lto=fat", "codegen-units=1", "panic=unwind", "strip=true"] {
                    assert!(line.contains(fact), "{line} lacks {fact}");
                }
            }
            other => {
                assert!(line.starts_with(other), "{line}");
                assert!(line.ends_with("(not the release contract)"), "{line}");
            }
        }
    }

    /// Drift guard: the hand-pinned contract literal must match the
    /// manifest's [profile.release] section.
    #[test]
    fn release_profile_consts_pin_the_manifest_contract() {
        let manifest = include_str!("../../Cargo.toml");
        let section = manifest
            .split("[profile.release]")
            .nth(1)
            .and_then(|rest| rest.split("\n[").next())
            .expect("the [profile.release] section exists");
        for pair in [
            ("lto", "lto=fat"),
            ("codegen-units", "codegen-units=1"),
            ("panic", "panic=unwind"),
            ("strip", "strip=true"),
        ] {
            let line = section
                .lines()
                .find(|l| l.trim_start().starts_with(pair.0))
                .unwrap_or_else(|| panic!("the manifest pins {}", pair.0));
            let value = line.split('=').nth(1).unwrap().trim().trim_matches('"');
            assert!(pair.1.ends_with(value), "{line} vs {}", pair.1);
            assert!(RELEASE_PROFILE_CONTRACT.contains(pair.1));
        }
    }

    /// The BUILD block carries every fact, none empty.
    #[test]
    fn the_build_block_is_complete() {
        let info = BuildInfo::collect();
        assert!(info.version.contains('.'), "{}", info.version);
        assert!(!info.git_sha.is_empty());
        assert!(info.variant.starts_with("local-") || info.variant.starts_with("pro-"));
        assert!(!info.build_time.is_empty());
        assert!(!info.rustc_version.is_empty());
        assert!(!info.profile.is_empty());
    }
}
