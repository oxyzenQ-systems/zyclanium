// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The -V version report and --help reference: the single authority
//! for both, rendered from the same constants the rest of the crate
//! uses (no drift between -V, help, and docs).
//!
//! The -V shape is the estate's masterclass layout (the zyntralium/
//! zejtron sibling contract, bit to bit): the `zyclanium: vX.Y.Z`
//! header, the description, then plain build facts a script can grep -
//! Build (the canonical build label + the commit), Build-time, the
//! Signature line (the eBPF claim, the em dash, the materialized
//! identity manifest from the masked provenance layers), the
//! Depth-matrix line (fingerprint, status, anchor, layers), the
//! Copyright line (the holder materialized from the masked layers,
//! never contiguous rodata a grep-and-strip rebrand can find), the
//! License line, the Source line. The retired `Architecture:` line
//! moved its story into the Signature line (the sibling's own law:
//! the claim is what the artifact proves, and the depth matrix
//! verifies it - the identifier lives on in the docs).

pub(crate) mod build;
pub(crate) mod commit_sig;
pub mod help;
pub(crate) mod provenance;
pub(crate) mod signature;

/// The crate version (Cargo's stamp).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The LTS description (the owner's exact text, lowercase law).
pub const DESCRIPTION: &str = env!("CARGO_PKG_DESCRIPTION");

/// The source URL.
pub const SOURCE_URL: &str = "https://github.com/oxyzenQ-systems/zyclanium";

/// The `License:` line as ONE contiguous literal (the estate's
/// NIGHT-blade-4 discipline). Release lanes verify artifacts WITHOUT
/// executing them by grepping `strings` output, so a line the
/// pipeline greps must never ride a format! inline capture - the
/// template would keep the prefix and the bare id would land
/// elsewhere in rodata. This const IS the whole line, so the bytes
/// stay contiguous by construction.
const LICENSE_LINE: &str = "License: AGPL-3.0-only OR LicenseRef-Commercial";

/// The `Signature:` line for the version report as ONE contiguous
/// literal: the claim "Pure eBPF builtin" is true of the full-lane
/// build (the object rides inside the binary through include_bytes! -
/// no toolchain, no separate object files ever touch the target
/// machine). The identity rides the masked provenance layers: a
/// plaintext identity here would hand a thief the exact grep target
/// the masked scheme exists to deny, so the const carries the eBPF
/// claim only. The rendered line restores the identity clause at
/// render time - the same single unmask pass the Copyright line and
/// the `sig` report render from.
const SIGNATURE_LINE: &str = "Signature: Pure eBPF builtin";

/// The degraded Signature: the guard arm of the claims discipline.
/// build.rs stamps ZYCLANIUM_EBPF_LANE on the full lane
/// ("source-built"); a dormant build stamps its own honest state and
/// the report says so instead of claiming purity - a build that
/// cannot attach must not wear the full-life claim.
const SIGNATURE_DORMANT_LINE: &str =
    "Signature: eBPF dormant (this build refuses attach; build with the ebpf feature)";

/// The eBPF lane this binary was built with: the full lane carries
/// the embedded object; the dormant lane compiles the honest refusal
/// instead of the loader.
pub(crate) fn ebpf_lane() -> &'static str {
    option_env!("ZYCLANIUM_EBPF_LANE").unwrap_or("")
}

/// The Signature line this binary's version report carries: the
/// full-life claim followed by the materialized identity manifest
/// when the lane stamp proves embedded objects - the exact shape the
/// sibling reports render - built from the caller's single unmask
/// pass (no second materialization). The honest dormant line when
/// the lane is not full: a dormant build never quotes a manifest.
fn signature_line(manifest: &str) -> String {
    match ebpf_lane() {
        "source-built" | "release-prebuilt" | "registry-prebuilt" => {
            format!("{SIGNATURE_LINE} — {manifest}")
        }
        _ => SIGNATURE_DORMANT_LINE.to_owned(),
    }
}

/// The compile-time arch+os+libc detection - the fallback ingredient
/// of the canonical label, not the label itself. Returns e.g.
/// "linux-amd64-gnu" (glibc, dynamic) or "linux-amd64-musl" (static)
/// for x86_64 Linux builds.
fn detected_build_target() -> &'static str {
    if cfg!(all(
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "musl"
    )) {
        "linux-amd64-musl"
    } else if cfg!(all(
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    )) {
        "linux-amd64-gnu"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "linux-amd64"
    } else if cfg!(all(
        target_os = "linux",
        target_arch = "aarch64",
        target_env = "musl"
    )) {
        "linux-aarch64-musl"
    } else if cfg!(all(
        target_os = "linux",
        target_arch = "aarch64",
        target_env = "gnu"
    )) {
        "linux-aarch64-gnu"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "linux-aarch64"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "unknown"
    }
}

/// Canonical build label for the `Build:` line of the version report
/// (the estate-wide build-label contract).
///
/// Source of truth: the `ZYCLANIUM_BUILD` env var forwarded at compile
/// time by build.rs - set by the cargo aliases
/// (`local-pro-linux-amd64-v3-musl` and its siblings: the alias name
/// under the `local-` marker, so `-V` names the exact alias that
/// produced the binary) and by the release lane (`pro-` + the
/// platform id - a downloaded release binary names its shape with the
/// estate `pro-` prefix and never the `local-` one). When unset (a
/// plain `cargo build`, a crates.io install), it falls back to the
/// `local-` prefixed compile-time arch+libc detection: the build ran
/// on the machine that runs it, and the label says so.
pub(crate) fn build_label() -> String {
    match option_env!("ZYCLANIUM_BUILD") {
        Some(label) if !label.is_empty() => label.to_string(),
        _ => format!("local-{}", detected_build_target()),
    }
}

/// The compile-time build-time stamp (the estate-wide format):
/// stamped by build.rs from SystemTime via Howard Hinnant's
/// civil_from_days algorithm - UTC-only, so no timezone database is
/// pulled into the binary and the stamp is identical across build
/// hosts. Shape: `YYYY-MM-DD HH:MMZ` (ISO 8601, UTC, minute
/// precision).
pub(crate) fn build_time() -> &'static str {
    option_env!("ZYCLANIUM_BUILD_TIME").unwrap_or("unknown")
}

/// The compile-time commit sha, stamped by build.rs's three-step
/// chain (git rev-parse, then GITHUB_SHA, then the registry's
/// .cargo_vcs_info.json) and normalized to one canonical lowercase
/// 7-char shape.
pub(crate) fn build_hash() -> &'static str {
    option_env!("ZYCLANIUM_GIT_HASH").unwrap_or("unknown")
}

/// The D5 commit-signature stamp: the build-time verdict on "does the
/// commit this binary claims carry a GPG signature by the pinned
/// maintainer key?" - verified by build/gpg.rs against the repo's
/// pinned public key in an isolated keyring, `<state>[:<evidence-hex>]`
/// grammar, consumed by the `sig` matrix's D5 row. "unstamped" is the
/// fail-closed fallback (a build whose script never stamped cannot
/// claim a signature verdict - the runtime row refuses on it, never
/// a silent pass).
pub(crate) fn vcs_commit_sig() -> &'static str {
    option_env!("ZYCLANIUM_VCS_COMMIT_SIG").unwrap_or("unstamped")
}

/// The body of the version report (everything after the brand
/// header). Separated from the render so tests can assert the full
/// line set without capturing stdout.
///
/// The Copyright line renders the holder from the masked provenance
/// layers at runtime (the anti-grep contract): the at-rest bytes
/// carry the prefix and the year range only - the holder exists in
/// the artifact as masked words, never contiguous rodata a
/// grep-and-strip rebrand can find. The holder is the D0 identity
/// core (the manifest's tail), the masterclass form: no colon after
/// the Copyright word (the Linux kernel and Rust compiler
/// convention), no email (the contact rides the sig facts block).
/// An empty core (the manifest lost the marker shape - tampering)
/// renders the holder absent: the fact is never guessed.
fn version_body() -> String {
    let view = provenance::provenance_view();
    let copyright = if view.identity.is_empty() {
        "Copyright (c) 2025-2026".to_owned()
    } else {
        format!("Copyright (c) 2025-2026 {}", view.identity)
    };
    [
        format!("Build: {} ({})", build_label(), build_hash()),
        format!("Build-time: {}", build_time()),
        signature_line(&view.manifest),
        view.depth_line,
        copyright,
        LICENSE_LINE.to_owned(),
        format!("Source: {SOURCE_URL}"),
    ]
    .join("\n")
}

/// The full version report as ONE plain string: the exact bytes the
/// pipe receives - the capability ladder's plain rung (the shipped
/// binary paints the header and the Depth-matrix line on a terminal;
/// a pipe gets plain bytes, so scripts stay grep-clean).
pub fn version_report() -> String {
    format!("zyclanium: v{VERSION}\n{DESCRIPTION}\n{}", version_body())
}

/// The -V render: the header (the first two lines - the name line
/// and the description) in brand purple on a terminal, the body
/// plain, and the Depth-matrix line on the status-green tier (the
/// strongest provenance tag in the report). One authority:
/// [`version_report`] builds the bytes, this render paints them - no
/// second builder can drift. Paint decisions anchor on the STDOUT
/// lane, so piped output renders plain bytes and ANSI codes never
/// leak into scripts or log files; the mono override (`--no-color`)
/// and `NO_COLOR` force the plain shape everywhere.
pub fn print_version_report() {
    let report = version_report();
    let mut lines = report.lines();
    let header = format!(
        "{}\n{}",
        lines.next().unwrap_or_default(),
        lines.next().unwrap_or_default()
    );
    println!("{}", crate::output::brand_out(&header));
    for line in lines {
        if line.starts_with("Depth-matrix: ") {
            println!("{}", crate::output::ok_out(line));
        } else {
            println!("{line}");
        }
    }
}

/// The illegal spellings of the name, held by the one module that
/// may spell them so every render test can assert their absence.
#[cfg(test)]
pub(crate) const ILLEGAL_FORMS: [&str; 2] = ["Zyclanium", "ZYCLANIUM"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_report_carries_the_estate_contract() {
        let report = version_report();
        assert!(
            report.starts_with("zyclanium: v"),
            "the estate header shape (name, colon, v-prefixed version): {report}"
        );
        assert!(
            report.contains("Build: local-"),
            "the canonical build label (the local- fallback at minimum): {report}"
        );
        assert!(
            report.contains("Signature: Pure eBPF builtin — ")
                || report.contains("Signature: eBPF dormant"),
            "the Signature line with its honest two states: {report}"
        );
        assert!(
            report.contains("Depth-matrix: fp="),
            "the depth-matrix status line: {report}"
        );
        assert!(
            report.contains("Copyright (c) 2025-2026 rezky_nightky (oxyzenQ)"),
            "the holder materialized from the masked layers: {report}"
        );
        assert!(
            report.contains("License: AGPL-3.0-only OR LicenseRef-Commercial"),
            "the license line: {report}"
        );
    }

    // name-case-law: this file names the illegal forms (the test
    // below must be able to spell them to assert their absence)
    #[test]
    fn version_report_never_capitalizes_the_name() {
        // the lowercase law: the capitalized form must not appear in any render
        let report = version_report();
        let help = help::plain_text(None);
        for form in ILLEGAL_FORMS {
            assert!(!report.contains(form), "the report spells {form}");
            assert!(!help.contains(form), "the help spells {form}");
        }
    }

    /// night-focus-1 (the zyntralium parity, its own night-focus-1
    /// honesty fix): the Depth-matrix line carries the d5
    /// commit-signature state as its own field, appended after the
    /// pinned layers suffix so the line's leading shape stays
    /// byte-stable for the token parsers. `status=` covers the
    /// runtime depths (d0-d3) only; `commit-sig=` is the d5
    /// build-time verdict - without it, status=verified read as a
    /// full-provenance pass while `sig` exited 1 on an unsigned
    /// commit. The pin takes the FIELD SHAPE, not one environment's
    /// value: a maintainer-signed HEAD stamps commit-sig=verified,
    /// an unsigned research HEAD stamps commit-sig=unsigned - both
    /// must pass here.
    #[test]
    fn the_depth_line_carries_the_commit_sig_field() {
        let view = provenance::provenance_view();
        let depth = &view.depth_line;
        let fp_pos = depth.find(" fp=").expect("fp token");
        let status_pos = depth.find(" status=").expect("status token");
        let anchor_pos = depth.find(" anchor=b3:").expect("anchor token");
        let layers_pos = depth.find(" layers=").expect("layers token");
        let commit_sig_pos = depth.find(" commit-sig=").expect("commit-sig token");
        assert!(
            fp_pos < status_pos
                && status_pos < anchor_pos
                && anchor_pos < layers_pos
                && layers_pos < commit_sig_pos,
            "token order: fp, status, anchor, layers, commit-sig: {depth}"
        );
        assert!(depth.contains(
            "layers=d0:masked-words,d1:masked-words,d2:dual-fingerprint,d3:blake3-anchor"
        ));
        assert!(
            depth.contains("(runtime depths; d4 rides zyclanium sig)"),
            "the hint names the d4 lane now that d5 has its own field: {depth}"
        );
        // The field carries ONE bare stamp word - build/gpg.rs's
        // states, never the evidence fpr.
        let commit_sig = &depth[commit_sig_pos + " commit-sig=".len()..];
        assert!(
            !commit_sig.is_empty() && !commit_sig.contains(' ') && !commit_sig.contains(':'),
            "the d5 field carries one bare state word: {commit_sig}"
        );
        assert_eq!(
            commit_sig,
            commit_sig::commit_signature_state(vcs_commit_sig()),
            "the field is the stamp's own state word"
        );
        assert!(
            depth.starts_with("Depth-matrix: fp="),
            "the leading shape stays byte-stable: {depth}"
        );
        assert!(
            version_report().lines().any(|l| l == depth),
            "the -V report carries the line whole"
        );
    }

    /// The retired Architecture line stays retired (the sibling's
    /// law: its story moved into the Signature line).
    #[test]
    fn the_architecture_line_stays_retired() {
        let report = version_report();
        assert!(!report.contains("Architecture:"), "{report}");
    }

    #[test]
    fn help_names_every_m0a_surface() {
        let help = help::plain_text(None);
        for token in [
            "attach",
            "detach",
            "status",
            "doctor",
            "sig",
            "--check-update",
            "show-process",
            "show-cgroup",
            "list-available-cgroups",
            "--realtime",
            "--depth",
            "--no-color",
            "--force-color",
            "--reset-terminal",
            "--print-json",
            "--theme-colors",
            "--theme-framework",
            "-v",
            "--verbose",
        ] {
            assert!(help.contains(token), "help must name {token}");
        }
    }

    /// The build-label fallback: the detection names the host shape
    /// under the local- marker; the env stamp (the alias lane) wins
    /// when present at compile time.
    #[test]
    fn the_build_label_falls_back_honestly() {
        let label = build_label();
        assert!(
            label.starts_with("local-"),
            "every build names its shape: {label}"
        );
    }
}
