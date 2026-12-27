// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The depth-matrix signature (the zejtron night-signature-1 design,
//! ported to the zyclanium estate): the binary's own anti-theft /
//! anti-fake-claim verification. The estate already states its
//! identity (the -V `Copyright:` line, the trademark and licensing
//! layers); this module makes the claim CHECKABLE, at six depths, by
//! the binary itself and by anyone holding the artifact:
//!
//! - **D0 runtime identity** - the masked manifest materializes to
//!   the owner's claim, `Official Build by rezky_nightky (oxyzenQ)`
//!   (the claim carries no year tail - years render at the front, in
//!   the Copyright line's range). At rest the claim exists only as
//!   opaque masked words, so a grep over the artifact finds nothing.
//! - **D1 embedded marker** - the masked authors layer materializes
//!   and binds to the manifest identity (the coherent-pair check):
//!   two independent encodings of one identity, patching one still
//!   leaves the other reconstructing the owner.
//! - **D2 anchor integrity** - the runtime recomputes the BLAKE3
//!   anchor over the framed masked payload and the FNV-64
//!   fingerprints over both layers; any mismatch - a hand-patched
//!   -V line, a patched word, an incoherent layer pair - breaks the
//!   chain and the verdict refuses by name.
//! - **D3 binary self-hash** - BLAKE3 over the running image
//!   (`/proc/self/exe`), b3sum-verifiable outside the binary: the
//!   owner pins one hash per release and `sig --expect-b3 <hash>`
//!   compares the running bytes against it (a mismatch refuses the
//!   row, TAMPERED, exit 1); without an expectation the row only
//!   reports the fingerprint.
//! - **D4 object integrity** - BLAKE3 over the embedded eBPF probe
//!   object, the one artifact that executes at ring 0, compared
//!   against the digest the build stamped over the same bytes as it
//!   staged them (build.rs): a binary whose oQs-engine was patched after the
//!   build refuses by name, from the binary alone - the D3 self-hash
//!   needs a published hash to compare against, D4 needs nothing but
//!   itself.
//! - **D5 commit signature** - the commit the `commit` line claims
//!   carries a GPG signature by the PINNED maintainer key, verified
//!   at build time by build/gpg.rs against the repo's own pinned
//!   public key in an isolated keyring (the policy lives in
//!   [`super::commit_sig`]). This is the row that binds the
//!   provenance claim to the release channel: with the maintainer
//!   key verified out-of-band and releases cut from signed tags, D5
//!   closes the key -> tag -> commit -> binary chain. Fail-closed by
//!   design: every state except a verified match against the pin
//!   REFUSES the row (an unsigned dev HEAD is the honest refusal,
//!   named as the incomplete chain), so the row can never pass by
//!   saying nothing. The verdict CLASS splits the unsigned shape out
//!   of tampering: an unsigned dev HEAD reads `SIGNATURE: UNSIGNED
//!   (5/6 depths verified)` - a missing provenance link, not a
//!   modification, exit 1 unchanged - while every integrity break
//!   stays `SIGNATURE: TAMPERED`.
//!
//! The honesty law runs through every depth: an unverifiable depth is
//! `unavailable` with the reason named, a contradicting depth is
//! `refused`, and the verdict never claims more than it proved.

use super::provenance;

// The estate's std-only BLAKE3, included once in the provenance
// module; the D3 self-hash and the D4 object re-hash reach it through
// there.
use provenance::blake3;

/// One depth's verdict on this binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DepthStatus {
    /// The depth verified against this binary.
    Pass,
    /// The depth cannot run here - named, never guessed.
    Unavailable,
    /// The depth ran and contradicted the claim - the fake-build arm.
    Refused,
}

impl DepthStatus {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Unavailable => "unavailable",
            Self::Refused => "refused",
        }
    }
}

/// The verdict class of the whole matrix. The unsigned class splits
/// out of the tamper class: an unsigned commit is a missing
/// provenance link, not a modification - every integrity depth above
/// it verifies. Both non-authentic classes exit 1 (the
/// any-failed-depth contract); only AUTHENTIC exits 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SigVerdict {
    /// Every depth that could run here passed (unavailable depths
    /// named in the verdict line, never counted as refusals).
    Authentic,
    /// The commit-signature depth is the ONE refusal and its stamp
    /// state is `unsigned` - the pristine-no-GPG build's truth.
    Unsigned,
    /// At least one depth contradicted the claim - the fake-build
    /// arm. The verdict names the first contradicting depth.
    Tampered,
}

/// One row of the matrix: the depth id, its name, the status, and the
/// one-line fact or reason the row renders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DepthRow {
    pub id: &'static str,
    pub name: &'static str,
    pub status: DepthStatus,
    pub detail: String,
}

/// The collected matrix - the data both renderers speak. The identity
/// facts ride the materialized masked layers (one unmask pass per
/// call site; see the provenance module's single-pass invariant).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SigMatrix {
    pub rows: Vec<DepthRow>,
    /// The owner's claim as the manifest materializes it.
    pub identity: String,
    /// The contact the authors layer carries, the bracket form
    /// stripped. Empty when the layers do not bind - an absent fact
    /// renders absent, never guessed.
    pub contact: String,
    /// The authors string as the masked layer materializes it.
    pub authors: String,
    /// The embedded manifest fingerprint (the `fp=` value).
    pub fingerprint: u64,
    pub commit: String,
    pub build_time: String,
    /// The runtime-recomputed anchor hex (equals the embedded
    /// `DEPTH_ANCHOR` exactly when the layers verify).
    pub anchor: String,
    /// The D3 self-hash of the running image (`None` when the image
    /// lane is unavailable).
    pub binary_self_hash: Option<String>,
    /// The published release hash the D3 row was told to compare
    /// against (`sig --expect-b3`); None = the row only reports.
    pub expected_b3: Option<String>,
    /// The first refused depth (the Tampered verdict names it in the
    /// line and the JSON); None on the authentic and unsigned
    /// classes' render paths.
    pub refused: Option<(&'static str, String)>,
    /// The verdict class: Authentic, Unsigned (the lone-D5-unsigned
    /// shape), or Tampered. Computed once in [`collect`] and consumed
    /// by every renderer - the text line, the JSON lane, and the exit
    /// code cannot disagree.
    pub verdict: SigVerdict,
    /// The unavailable depth ids, in row order.
    pub unavailable_ids: Vec<&'static str>,
    /// How many of the six depths verified.
    pub verified: usize,
}

/// Read the running executable's own bytes. Linux-only by the
/// estate's shape; every other target names the unavailability
/// instead of pretending. Under Miri (the UB interpreter) the
/// isolated sysroot cannot serve `/proc/self/exe`, and the miri
/// lane's own law (scripts/lib/miri.sh: isolation is deliberately
/// NOT disabled) makes that an honest unavailability - the D3 row
/// reports it by name, never a test bug.
fn read_self_image() -> Result<Vec<u8>, &'static str> {
    if cfg!(miri) {
        return Err(
            "the self-image lane is unavailable under miri (the interpreter's isolated sysroot)",
        );
    }
    if !cfg!(target_os = "linux") {
        return Err("non-linux host - the self-image lane is linux-only");
    }
    std::fs::read("/proc/self/exe").map_err(|_| "the running image could not be read")
}

/// Collect the six depths from this running binary. One unmask pass
/// (inside the provenance view) feeds D0, D1, and D2; one image read
/// feeds D3; the build-time object stamp and the embedded probe
/// object feed D4; the build-time commit-signature stamp feeds D5.
/// Given the published release hash, the D3 row compares the running
/// image against it.
#[must_use]
pub(crate) fn collect_with(expected: Option<&str>) -> SigMatrix {
    let view = provenance::provenance_view();
    let commit = super::build_hash();
    let build_time = super::build_time();

    // D0 - the runtime identity surface. The masked manifest
    // materialized and still carries the marker shape; the row
    // renders the owner claim it reconstructs.
    let d0 = if view.identity_shape_ok {
        (DepthStatus::Pass, view.identity.clone())
    } else {
        (
            DepthStatus::Refused,
            "the manifest no longer carries the identity shape - tampered".to_owned(),
        )
    };
    let rows = vec![DepthRow {
        id: "D0",
        name: "runtime-identity",
        status: d0.0,
        detail: d0.1,
    }];

    // D1 - the embedded marker. The masked authors layer materialized
    // and binds to the manifest identity: two independent encodings
    // of one identity must agree, so a single-layer rebrand refuses
    // by name.
    let d1 = if view.binding_ok {
        (
            DepthStatus::Pass,
            "the masked authors layer binds to the manifest identity".to_owned(),
        )
    } else {
        (
            DepthStatus::Refused,
            "the authors layer does not bind to the manifest identity - incoherent rebrand"
                .to_owned(),
        )
    };
    let rows = push_row(rows, "D1", "embedded-marker", d1);

    // D2 - the anchor integrity. The runtime recomputes the anchor
    // over the framed masked payload from the SAME bytes the rows
    // display (the single-pass invariant); a mismatch means the layers
    // were edited after the anchor was embedded (the fake-claim arm).
    let d2 = if view.anchor_ok {
        (
            DepthStatus::Pass,
            format!("b3:{} recomputes from the masked payload", view.anchor_hex),
        )
    } else if view.fingerprints_ok {
        (
            DepthStatus::Refused,
            "the masked payload does not recompute the anchor - tampered or fake build".to_owned(),
        )
    } else {
        (
            DepthStatus::Refused,
            "the fingerprint fold disagrees with the compile-time digests - the masked layers are tampered"
                .to_owned(),
        )
    };
    let rows = push_row(rows, "D2", "anchor-integrity", d2);

    // D3 - the binary self-hash: the same BLAKE3 family as the
    // release checksum files, over the exact bytes this process runs
    // from. Given the published hash the row is a real comparison.
    let image = read_self_image().map(|bytes| blake3::blake3_hex(&bytes));
    let binary_self_hash = image.as_ref().ok().cloned();
    let d3 = self_hash_row(image.as_deref().map_err(|e| *e), expected);
    let rows = push_row(rows, "D3", "binary-self-hash", d3);

    // D4 - the object integrity. The seam takes the stamped digest
    // and the embedded bytes as inputs so the tamper arm is pinnable
    // without patching a real artifact: the pristine build feeds the
    // real stamp and the real embedded object.
    let stamped_digest = option_env!("ZYCLANIUM_EBPF_OBJECT_B3");
    let rows = push_row(
        rows,
        "D4",
        "object-integrity",
        object_integrity_row(stamped_digest),
    );

    // D5 - the commit signature. The stamp is the build's own verified
    // verdict over the claimed commit; the policy (pinned fingerprint,
    // honest sentences for every state) lives in the commit_sig
    // module. Fail-closed: only a verified match against the pin
    // passes - the row that closes the key -> tag -> commit -> binary
    // chain, so it can never pass by saying nothing.
    let rows = push_row(
        rows,
        "D5",
        "commit-signature",
        super::commit_sig::commit_signature_verdict(super::vcs_commit_sig(), commit),
    );

    let refused = rows.iter().find_map(|row| match row.status {
        DepthStatus::Refused => Some((row.id, row.detail.clone())),
        _ => None,
    });
    let unavailable_ids: Vec<&'static str> = rows
        .iter()
        .filter(|row| row.status == DepthStatus::Unavailable)
        .map(|row| row.id)
        .collect();
    let verified = rows
        .iter()
        .filter(|row| row.status == DepthStatus::Pass)
        .count();

    // The verdict class: an unsigned commit is a missing provenance
    // link, not a modification. UNSIGNED fires only when the
    // commit-signature depth is the ONE refusal and its stamp state
    // says `unsigned` - a foreign key, a failed cryptographic check,
    // or any integrity-depth refusal stays TAMPERED (tampering-class,
    // not absent-provenance-class). An unavailable row is a named
    // absence, never tampering evidence.
    let refused_rows: Vec<&DepthRow> = rows
        .iter()
        .filter(|row| row.status == DepthStatus::Refused)
        .collect();
    let verdict = if refused_rows.is_empty() {
        SigVerdict::Authentic
    } else if refused_rows.len() == 1
        && refused_rows[0].id == "D5"
        && super::commit_sig::commit_signature_state(super::vcs_commit_sig()) == "unsigned"
    {
        SigVerdict::Unsigned
    } else {
        SigVerdict::Tampered
    };

    SigMatrix {
        rows,
        identity: view.identity,
        contact: view.contact,
        authors: view.authors,
        fingerprint: provenance::manifest_fingerprint(),
        commit: commit.to_owned(),
        build_time: build_time.to_owned(),
        anchor: view.anchor_hex,
        binary_self_hash,
        expected_b3: expected.map(str::to_owned),
        refused,
        verdict,
        unavailable_ids,
        verified,
    }
}

/// The D3 row over (computed self-hash, published hash) is pure, so
/// every arm is pinnable without patching a real artifact. No
/// expectation: the row reports the fingerprint; an expectation: the
/// bytes must hash to it (an unreadable image fails closed).
pub(crate) fn self_hash_row(got: Result<&str, &str>, want: Option<&str>) -> (DepthStatus, String) {
    match (got, want) {
        (Ok(hash), None) => (DepthStatus::Pass, format!("b3:{hash}")),
        (Ok(hash), Some(pinned)) if hash == pinned => {
            (DepthStatus::Pass, format!("b3:{hash} = the published hash"))
        }
        (Ok(hash), Some(pinned)) => (
            DepthStatus::Refused,
            format!("b3:{hash} is not the published hash b3:{pinned} - not the published build"),
        ),
        (Err(reason), None) => (DepthStatus::Unavailable, reason.to_owned()),
        (Err(reason), Some(_)) => (DepthStatus::Refused, format!("{reason}; fail-closed")),
    }
}

/// The D4 object-integrity input: the embedded zyclanium-ebpf object
/// in the full lane; the dormant lane names its own absence (no
/// object compiled, nothing to seal - an honest unavailability, never
/// a silent pass).
#[cfg(feature = "ebpf")]
fn embedded_object_bytes() -> &'static [u8] {
    crate::ebpf::loader::embedded_object()
}

#[cfg(not(feature = "ebpf"))]
fn embedded_object_bytes() -> &'static [u8] {
    &[]
}

/// The D4 object-integrity row (pure over (stamped, embedded) so all
/// three arms are pinnable without patching a real artifact - the
/// pristine build passes with the real stamp and the real bytes, a
/// flipped byte refuses naming both digests, and a build without the
/// stamp (an older build.rs, an out-of-tree compile, the dormant
/// lane) names the unavailability instead of guessing.
#[must_use]
pub(crate) fn object_row(stamped: Option<&str>, embedded: &[u8]) -> (DepthStatus, String) {
    let Some(stamped) = stamped else {
        return (
            DepthStatus::Unavailable,
            "the build did not stamp the eBPF object digest".to_owned(),
        );
    };
    if embedded.is_empty() {
        return (
            DepthStatus::Unavailable,
            "this build carries no eBPF object (the dormant lane compiles none)".to_owned(),
        );
    }
    let recomputed = blake3::blake3_hex(embedded);
    if recomputed == stamped {
        (
            DepthStatus::Pass,
            format!("b3:{recomputed} recomputes from the embedded probe object"),
        )
    } else {
        (
            DepthStatus::Refused,
            format!(
                "the embedded probe object hashes to b3:{recomputed}, the build stamped \
                 b3:{stamped} - the oQs-engine was patched after the build"
            ),
        )
    }
}

fn object_integrity_row(stamped: Option<&str>) -> (DepthStatus, String) {
    object_row(stamped, embedded_object_bytes())
}

fn push_row(
    rows: Vec<DepthRow>,
    id: &'static str,
    name: &'static str,
    (status, detail): (DepthStatus, String),
) -> Vec<DepthRow> {
    let mut rows = rows;
    rows.push(DepthRow {
        id,
        name,
        status,
        detail,
    });
    rows
}

impl SigMatrix {
    /// The verdict line's tail: AUTHENTIC with the verified count
    /// (naming the unavailable depths when a lane cannot run here),
    /// UNSIGNED for the lone-unsigned-D5 shape, or TAMPERED naming
    /// the first contradicting depth.
    pub(crate) fn verdict_text(&self) -> String {
        match self.verdict {
            SigVerdict::Authentic => {
                let mut line = format!("SIGNATURE: AUTHENTIC ({}/6 depths verified", self.verified);
                if !self.unavailable_ids.is_empty() {
                    line.push_str(&format!(
                        "; {} unavailable on this host",
                        self.unavailable_ids.join(", ")
                    ));
                }
                line.push(')');
                line
            }
            SigVerdict::Unsigned => {
                format!("SIGNATURE: UNSIGNED ({}/6 depths verified)", self.verified)
            }
            SigVerdict::Tampered => match &self.refused {
                Some((id, reason)) => {
                    let name = self
                        .rows
                        .iter()
                        .find(|row| row.id == *id)
                        .map(|row| row.name)
                        .unwrap_or("unknown");
                    format!("SIGNATURE: TAMPERED ({id} {name} — {reason})")
                }
                None => "SIGNATURE: TAMPERED (no depth named - report the shape)".to_owned(),
            },
        }
    }

    /// True when every depth that could run here verified and none
    /// refused. The sig surface maps this to the exit code: only the
    /// authentic class exits 0 - the unsigned class is still a failed
    /// depth (the any-failed-depth contract), exit 1.
    pub(crate) fn is_authentic(&self) -> bool {
        self.verdict == SigVerdict::Authentic
    }
}

/// The human matrix. Byte-deterministic: fixed row labels, fixed
/// padding, the facts block, and the verdict plus the self-hash note
/// as the closing lines - the estate's exact render shape, every
/// sibling tool byte-identical in structure.
///
/// The row geometry is the zyntralium law (night-focus-1, the
/// lineage diff against src/info/signature.rs + commit_sig.rs of
/// github.com/oxyzenQ-systems/zyntralium): `D<n> ` then the name
/// left-padded to column 21 (`{:<18}` + the one separator space),
/// so the status word starts at column 23 - zyclanium's rows rode a
/// `{:<21}` combined pad, one column tighter, before this parity.
/// What deliberately stays zyclanium's own: the status word set is
/// three-voiced (pass / unavailable / refused - the honest
/// unavailable split, so a dormant lane or the miri lane names its
/// absence instead of zyntralium's flat FAIL), and the authentic
/// verdict's `; <ids> unavailable on this host` tail carries the
/// same law on the verdict line.
#[must_use]
pub(crate) fn matrix_report(matrix: &SigMatrix) -> String {
    let mut out = crate::output::banner("zyclanium signature — depth matrix");
    out.push('\n');
    for (index, row) in matrix.rows.iter().enumerate() {
        out.push_str(&format!(
            "D{} {:<18} {} — {}\n",
            index,
            row.name,
            row.status.word(),
            row.detail
        ));
    }
    out.push('\n');
    out.push_str(&format!("{:<12}{}\n", "identity", matrix.identity));
    // The contact line rides only when the layers bound: an absent
    // fact renders absent, never an empty row.
    if !matrix.contact.is_empty() {
        out.push_str(&format!("{:<12}{}\n", "contact", matrix.contact));
    }
    out.push_str(&format!(
        "{:<12}fp={:016x} (fnv1a64, dual-layer)\n",
        "fingerprint", matrix.fingerprint
    ));
    out.push_str(&format!("{:<12}b3:{}\n", "anchor", matrix.anchor));
    out.push_str(&format!("{:<12}{}\n", "commit", matrix.commit));
    out.push_str(&format!("{:<12}{}\n", "build-time", matrix.build_time));
    out.push('\n');
    out.push_str(&format!("verdict: {}", matrix.verdict_text()));
    out.push('\n');
    // The unsigned class carries its own note: the verdict names the
    // missing link honestly, and the self-hash note below stays the
    // closing line for every verdict.
    if matrix.verdict == SigVerdict::Unsigned {
        out.push_str(
            "note: an unsigned commit is a missing provenance link, not a\n\
             modification — every integrity depth above verifies; releases\n\
             still bind to signed commits/tags.\n",
        );
    }
    if matrix.expected_b3.is_none() {
        out.push_str("note: the self-hash is a fingerprint to compare against a\n");
        out.push_str("published release hash; `sig --expect-b3 <hash>` does the comparison.\n");
    }
    let trimmed = out.trim_end_matches('\n');
    trimmed.to_owned()
}

/// The one-line JSON lane (the estate's universal JSON law: the text
/// matrix's facts, one typed line). Built on the json writer, so
/// the keys ride in sorted order and the same matrix always
/// renders the same bytes. Absent facts ride JSON null, never an
/// empty string.
#[must_use]
pub(crate) fn matrix_json(matrix: &SigMatrix) -> String {
    use crate::jobj;
    use crate::json::Json;
    let depths: Vec<crate::json::Json> = matrix
        .rows
        .iter()
        .map(|row| {
            jobj! {
                "depth" => row.id,
                "name" => row.name,
                "status" => row.status.word(),
                "detail" => row.detail.as_str(),
            }
        })
        .collect();
    // The absence law: an empty contact rides null, not "".
    let contact = if matrix.contact.is_empty() {
        Json::Null
    } else {
        Json::from(matrix.contact.as_str())
    };
    let fingerprint = format!("{:016x}", matrix.fingerprint);
    let verified = format!("{}/6", matrix.verified);
    jobj! {
        "identity" => matrix.identity.as_str(),
        "contact" => contact,
        "authors" => matrix.authors.as_str(),
        "commit" => matrix.commit.as_str(),
        "build_time" => matrix.build_time.as_str(),
        "payload_tag" => std::str::from_utf8(provenance::ANCHOR_DOMAIN).unwrap_or(""),
        "fingerprint" => fingerprint,
        "anchor" => matrix.anchor.as_str(),
        "binary_self_hash" => matrix.binary_self_hash.clone().map(Json::Str).unwrap_or(Json::Null),
        "expected_b3" => matrix.expected_b3.clone().map(Json::Str).unwrap_or(Json::Null),
        "depths" => depths,
        "verdict" => match matrix.verdict {
            SigVerdict::Authentic => "AUTHENTIC",
            SigVerdict::Unsigned => "UNSIGNED",
            SigVerdict::Tampered => "TAMPERED",
        },
        "verified" => verified,
    }
    .render()
}

// The render-surface pins (the two-sibling test shape, split at the
// render boundary when the 600-line no-mercy gate drew the line -
// the zejtron signature_tests precedent).
#[cfg(test)]
#[path = "../../test/info/signature_tests.rs"]
mod tests;
