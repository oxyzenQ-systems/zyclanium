// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The hand-rolled JSON writer: no serde, no serde_json — the
//! estate's supply-chain law. Exact escaping, tested; one shape
//! per surface (doctor, status, sig). Numbers are u64/u32/bool
//! only, so no float formatting exists at all.

mod escape;
pub use escape::escape;

use crate::commands::doctor::Verdict;
use crate::ebpf::PinState;

/// The doctor JSON: one array of verdict objects.
pub fn doctor_json(verdicts: &[Verdict]) -> String {
    let items: Vec<String> = verdicts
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
    format!("{{\"doctor\":{{\"verdicts\":[{}]}}}}", items.join(","))
}

/// The status JSON (attached shape).
#[allow(clippy::too_many_arguments)]
pub fn status_json(
    offered: u64,
    dropped: u64,
    submitted: u64,
    invariant: bool,
    state: PinState,
) -> String {
    let state_str = match state {
        PinState::Complete => "attached",
        PinState::Partial => "partial",
        PinState::Empty => "detached",
    };
    // escape() wraps in quotes itself, so the framing is built by
    // concatenation (no format-string escaping games with it).
    let mut out = String::with_capacity(128);
    out.push_str("{\"status\":{\"tap\":");
    out.push_str(&escape(state_str));
    out.push_str(&format!(
        ",\"offered\":{offered},\"dropped\":{dropped},\"submitted\":{submitted},\"invariant_holds\":{invariant}}}}}"
    ));
    out
}

/// The status JSON (detached shape).
pub fn status_json_detached() -> String {
    "{\"status\":{\"tap\":\"detached\"}}".to_string()
}

/// The sig JSON: identity fields, flat.
pub fn sig_json() -> String {
    format!(
        "{{\"sig\":{{\"version\":{},\"architecture\":{},\"license\":{}}}}}",
        escape(crate::info::VERSION),
        escape(crate::info::ARCHITECTURE),
        escape("AGPL-3.0-only OR LicenseRef-Commercial")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doctor_shape() {
        let v = [Verdict {
            check: "kernel",
            evidence: "6.12.0 (floor 5.15)".to_string(),
            pass: true,
        }];
        let json = doctor_json(&v);
        assert!(json.starts_with("{\"doctor\":{\"verdicts\":["));
        assert!(json.contains("\"check\":\"kernel\""));
        assert!(json.contains("\"pass\":true"));
    }

    #[test]
    fn status_shapes() {
        let attached = status_json(10, 1, 9, true, PinState::Complete);
        assert!(attached.contains("\"tap\":\"attached\""));
        assert!(attached.contains("\"offered\":10"));
        assert!(attached.contains("\"dropped\":1"));
        assert!(attached.contains("\"invariant_holds\":true"));
        let detached = status_json_detached();
        assert_eq!(detached, "{\"status\":{\"tap\":\"detached\"}}");
    }
}
