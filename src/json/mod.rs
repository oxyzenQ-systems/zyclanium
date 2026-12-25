// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The hand-rolled JSON writer: no serde, no serde_json — the
//! estate's supply-chain law. Exact escaping, tested; one shape
//! per surface (doctor, status, sig). Numbers are u64/u32/bool
//! only, so no float formatting exists at all.

mod escape;
pub use escape::escape;

use crate::commands::doctor::Report;
use crate::ebpf::PinState;

/// The doctor JSON: the verdict array, the BUILD block, and the
/// warnings - the same facts the human report renders, so the two
/// surfaces cannot drift (the verdict array keeps its shape; the
/// build and warnings keys are additive).
pub fn doctor_json(report: &Report) -> String {
    let items: Vec<String> = report
        .verdicts
        .iter()
        .map(|v| {
            format!(
                "{{\"check\":{},\"evidence\":{},\"pass\":{}}}",
                escape(v.check),
                escape(&v.evidence),
                v.pass
            )
        })
        .collect();
    let warnings: Vec<String> = report.warnings.iter().map(|w| escape(w)).collect();
    let build = &report.build;
    format!(
        "{{\"doctor\":{{\"verdicts\":[{}],\"warnings\":[{}],\"build\":{{\"version\":{},\"commit\":{},\"variant\":{},\"built\":{},\"rustc\":{},\"profile\":{}}}}}}}",
        items.join(","),
        warnings.join(","),
        escape(build.version),
        escape(build.git_sha),
        escape(&build.variant),
        escape(build.build_time),
        escape(build.rustc_version),
        escape(&build.profile),
    )
}

/// The status JSON (attached shape).
#[allow(clippy::too_many_arguments)]
pub fn status_json(
    offered: u64,
    dropped: u64,
    submitted: u64,
    invariant: bool,
    state: PinState,
    runtime_offers: u64,
    runtime_overflow: u64,
    wait_offers: u64,
    wait_overflow: u64,
    page_offers: u64,
    page_overflow: u64,
    block_offers: u64,
    block_overflow: u64,
    overflow_total: u64,
) -> String {
    let state_str = match state {
        PinState::Complete => "attached",
        PinState::Partial => "partial",
        PinState::Empty => "detached",
    };
    // escape() wraps in quotes itself, so the framing is built by
    // concatenation (no format-string escaping games with it).
    let mut out = String::with_capacity(192);
    out.push_str("{\"status\":{\"tap\":");
    out.push_str(&escape(state_str));
    // The lane pairs are appended by concatenation (one brace
    // mismatch in a format string cost a session; never again).
    out.push_str(&format!(
        ",\"offered\":{offered},\"dropped\":{dropped},\"submitted\":{submitted},\
         \"invariant_holds\":{invariant},\
         \"runtime\":{{\"offers\":{runtime_offers},\"overflow\":{runtime_overflow}}},\
         \"wait\":{{\"offers\":{wait_offers},\"overflow\":{wait_overflow}}},\
         \"page\":{{\"offers\":{page_offers},\"overflow\":{page_overflow}}},\
         \"block\":{{\"offers\":{block_offers},\"overflow\":{block_overflow}}},\
         \"loss\":{{\"drop\":{dropped},\"overflow\":{overflow_total}}}}}}}"
    ));
    out
}

/// The status JSON (detached shape).
pub fn status_json_detached() -> String {
    "{\"status\":{\"tap\":\"detached\"}}".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doctor_shape() {
        // fixed facts, never the live host (the miri lane reads this test)
        let mut report = crate::commands::doctor::report_from(&crate::commands::doctor::Facts {
            kernel_release: "6.12.0".to_string(),
            kernel_meets: true,
            btf: true,
            bpffs: true,
            is_root: false,
            tap: crate::ebpf::PinState::Empty,
            sizing_ok: true,
        });
        report.verdicts = vec![crate::commands::doctor::Verdict {
            check: "kernel",
            evidence: "6.12.0".to_string(),
            pass: true,
        }];
        report.warnings = vec!["one warning".to_string()];
        let json = doctor_json(&report);
        assert!(json.starts_with("{\"doctor\":{\"verdicts\":["));
        assert!(json.contains("\"check\":\"kernel\""));
        assert!(json.contains("\"pass\":true"));
        assert!(json.contains("\"warnings\":[\"one warning\"]"), "{json}");
        assert!(json.contains("\"build\":{\"version\":\""), "{json}");
        assert!(json.contains("\"rustc\":\"rustc "), "{json}");
    }

    #[test]
    fn status_shapes() {
        let attached = status_json(
            10,
            1,
            9,
            true,
            PinState::Complete,
            500,
            0,
            300,
            2,
            900,
            0,
            40,
            1,
            3,
        );
        assert!(attached.contains("\"tap\":\"attached\""));
        assert!(attached.contains("\"offered\":10"));
        assert!(attached.contains("\"dropped\":1"));
        assert!(attached.contains("\"invariant_holds\":true"));
        assert!(
            attached.contains("\"runtime\":{\"offers\":500,\"overflow\":0}"),
            "the runtime honesty pair rides the status JSON: {attached}"
        );
        assert!(
            attached.contains("\"wait\":{\"offers\":300,\"overflow\":2}"),
            "the wait honesty pair rides the status JSON: {attached}"
        );
        assert!(
            attached.contains("\"page\":{\"offers\":900,\"overflow\":0}"),
            "the page honesty pair rides the status JSON: {attached}"
        );
        assert!(
            attached.contains("\"block\":{\"offers\":40,\"overflow\":1}"),
            "the block honesty pair rides the status JSON: {attached}"
        );
        assert!(
            attached.contains("\"loss\":{\"drop\":1,\"overflow\":3}"),
            "the consolidated loss certificate rides the status JSON: {attached}"
        );
        let detached = status_json_detached();
        assert_eq!(detached, "{\"status\":{\"tap\":\"detached\"}}");
    }
}
