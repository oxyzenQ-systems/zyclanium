// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The depth-matrix render-surface pins: the verdict classes' arms,
//! the report's byte shape, and the JSON lane - the zejtron
//! two-sibling test shape, split at the render boundary when the
//! 600-line no-mercy gate drew the line. Included from
//! src/info/signature.rs via #[path]; `use super::*` speaks to that
//! module.

use super::*;

/// The pristine binary's matrix: every artifact-byte depth passes,
/// and the D5 row follows the build's own commit-signature stamp
/// (an unsigned dev tree is the honest refusal, the UNSIGNED
/// class - never a silent pass).
#[test]
fn the_pristine_matrix_collects_six_rows() {
    let matrix = collect_with(None);
    assert_eq!(matrix.rows.len(), 6, "six depths, always");
    let ids: Vec<&str> = matrix.rows.iter().map(|r| r.id).collect();
    assert_eq!(ids, ["D0", "D1", "D2", "D3", "D4", "D5"]);
    // The identity facts the layers materialize.
    assert_eq!(matrix.identity, "rezky_nightky (oxyzenQ)");
    assert_eq!(matrix.contact, "oxyzenQ@proton.me");
    assert_eq!(matrix.fingerprint, 0x7E9F_F677_AAC0_6508);
}

/// The verdict class law: the matrix computes its class from the
/// rows, and the class decides the exit code - one derivation,
/// every renderer.
#[test]
fn the_unsigned_shape_is_not_the_tamper_shape() {
    let stamp = "unsigned";
    assert_eq!(
        super::super::commit_sig::commit_signature_state(stamp),
        "unsigned"
    );
    let (status, _) = super::super::commit_sig::commit_signature_verdict(stamp, "a0885bd");
    assert_eq!(status, DepthStatus::Refused);
}

/// The D4 seam is pure over (stamped, embedded): every arm
/// pinnable without patching a real artifact.
#[test]
fn the_object_row_names_every_arm() {
    // no stamp: the unavailable age signal
    let (status, detail) = object_row(None, b"bytes");
    assert_eq!(status, DepthStatus::Unavailable);
    assert!(detail.contains("did not stamp"), "{detail}");
    // empty object: the dormant lane's own named absence
    let (status, detail) = object_row(Some("abc"), &[]);
    assert_eq!(status, DepthStatus::Unavailable);
    assert!(detail.contains("dormant"), "{detail}");
    // the pristine pair: pass
    let digest = blake3::blake3_hex(b"the tap");
    let (status, _) = object_row(Some(&digest), b"the tap");
    assert_eq!(status, DepthStatus::Pass);
    // a flipped byte: refuse, naming both digests
    let (status, detail) = object_row(Some(&digest), b"the tao");
    assert_eq!(status, DepthStatus::Refused);
    assert!(detail.contains("patched after the build"), "{detail}");
}

/// The render shape: the banner, the row labels, the facts block,
/// the verdict - the byte-deterministic contract every sibling
/// tool renders.
#[test]
fn the_report_renders_the_estate_shape() {
    let matrix = collect_with(None);
    let report = matrix_report(&matrix);
    assert!(
        report.starts_with("━━━ zyclanium signature — depth matrix ━━━"),
        "the banner must open the report: {report}"
    );
    for (label, name) in [
        ("D0", "runtime-identity"),
        ("D1", "embedded-marker"),
        ("D2", "anchor-integrity"),
        ("D3", "binary-self-hash"),
        ("D4", "object-integrity"),
        ("D5", "commit-signature"),
    ] {
        assert!(report.contains(&format!("{label} {name}")), "{label} row");
    }
    // night-focus-1 (the zyntralium row geometry): `D<n> ` then the
    // name left-padded to column 21 (`{:<18}` + the separator
    // space), status word at column 23 - the estate's shared
    // columns, byte-identical structure across the siblings.
    for (index, row) in matrix.rows.iter().enumerate() {
        let line = report
            .lines()
            .nth(index + 1)
            .unwrap_or_else(|| panic!("row {index} missing: {report}"));
        assert!(line.starts_with(&format!("D{index} ")), "{line}");
        assert_eq!(
            &line[3..21],
            &format!("{:<18}", row.name),
            "the name field pads to column 21: {line}"
        );
        assert_eq!(line.as_bytes()[21], b' ', "the separator: {line}");
        assert!(
            line[22..].starts_with(&format!("{} — ", row.status.word())),
            "the status word rides column 23: {line}"
        );
    }
    assert!(report.contains("identity    rezky_nightky (oxyzenQ)"));
    assert!(report.contains("contact     oxyzenQ@proton.me"));
    assert!(report.contains("fingerprint fp=7e9ff677aac06508 (fnv1a64, dual-layer)"));
    assert!(report.contains(&format!("anchor      b3:{}", matrix.anchor)));
    assert!(report.contains("verdict: SIGNATURE:"), "{report}");
    assert!(
        report.ends_with("`sig --expect-b3 <hash>` does the comparison."),
        "the self-hash note closes the report: {report}"
    );
}

/// The published-hash witness, every arm of the pure D3 row: the
/// fingerprint alone passes and reports; the published hash equal to
/// the bytes passes; a foreign published hash refuses; an expectation
/// over an unreadable image fails closed instead of answering
/// `unavailable`.
#[test]
fn the_self_hash_row_compares_against_the_published_hash() {
    let pinned = "ab".repeat(32);
    let (status, detail) = self_hash_row(Ok(&pinned), None);
    assert_eq!(status, DepthStatus::Pass);
    assert_eq!(detail, format!("b3:{pinned}"));
    let (status, detail) = self_hash_row(Ok(&pinned), Some(&pinned));
    assert_eq!(status, DepthStatus::Pass);
    assert_eq!(detail, format!("b3:{pinned} = the published hash"));
    let (status, detail) = self_hash_row(Ok("0000"), Some(pinned.as_str()));
    assert_eq!(status, DepthStatus::Refused);
    assert_eq!(
        detail,
        format!("b3:0000 is not the published hash b3:{pinned} - not the published build")
    );
    let (status, _) = self_hash_row(Err("unreadable"), None);
    assert_eq!(status, DepthStatus::Unavailable);
    let (status, detail) = self_hash_row(Err("unreadable"), Some(&pinned));
    assert_eq!(status, DepthStatus::Refused);
    assert_eq!(detail, "unreadable; fail-closed");
}

/// The witness over this test binary's own image: its own hash answers
/// a passing D3 row and carries the expectation into both renderers;
/// a foreign published hash refuses the row, the verdict turns
/// TAMPERED, and D3 is the named contradicting depth.
#[test]
fn a_foreign_published_hash_refuses_the_matrix() {
    // Miri (and a host whose /proc/self/exe cannot be read) has no image
    // to hash: the environment half has nothing to witness here. The
    // row law itself is covered by
    // the_self_hash_row_compares_against_the_published_hash.
    let Some(own) = collect_with(None).binary_self_hash else {
        return;
    };
    let matrix = collect_with(Some(own.as_str()));
    assert_eq!(matrix.expected_b3.as_deref(), Some(own.as_str()));
    assert!(
        matrix
            .rows
            .iter()
            .any(|r| r.id == "D3" && r.status == DepthStatus::Pass)
    );
    assert!(
        !matrix_report(&matrix).contains("cannot embed"),
        "{matrix:?}"
    );
    let foreign = "00".repeat(32);
    let matrix = collect_with(Some(foreign.as_str()));
    assert_eq!(matrix.verdict, SigVerdict::Tampered);
    assert_eq!(matrix.refused.as_ref().map(|(id, _)| *id), Some("D3"));
    assert!(matrix_report(&matrix).contains("D3 binary-self-hash"));
    let json = matrix_json(&matrix);
    assert!(
        json.contains(&format!("\"expected_b3\":\"{foreign}\"")),
        "{json}"
    );
}

/// The JSON lane: the facts, the depth array, and the verdict in
/// one typed line - absent facts ride null.
#[test]
fn the_json_lane_carries_the_facts() {
    let matrix = collect_with(None);
    let json = matrix_json(&matrix);
    // Sorted keys: the anchor rides first, identity further in.
    assert!(json.starts_with("{\"anchor\":"));
    assert!(json.contains("\"identity\":\"rezky_nightky (oxyzenQ)\""));
    assert!(json.contains("\"fingerprint\":\"7e9ff677aac06508\""));
    assert!(json.contains("\"depths\":[{\"depth\":\"D0\""));
    assert!(json.contains("\"verdict\":\""));
    assert!(json.contains("\"verified\":\""));
    assert!(json.contains("\"payload_tag\":\"zyclanium/depth-matrix/v1\""));
}

/// The verdict text names the class with the verified count - the
/// exact grammar the exit code consumes.
#[test]
fn the_verdict_text_grammar() {
    let matrix = collect_with(None);
    let text = matrix.verdict_text();
    assert!(
        text.starts_with("SIGNATURE: AUTHENTIC (")
            || text.starts_with("SIGNATURE: UNSIGNED (")
            || text.starts_with("SIGNATURE: TAMPERED ("),
        "the verdict line must name its class: {text}"
    );
    assert!(text.contains("depths verified"), "{text}");
}
