// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The hand-rolled JSON lane: no serde, no serde_json - the
//! estate's supply-chain law. `writer` is the one value type and
//! renderer (sorted keys, deterministic bytes, u64-only numbers);
//! this module builds each surface's shape on it, so every
//! `--print-json` surface speaks the same dialect. One envelope
//! per surface (doctor, status, snapshot, show_process,
//! show_cgroup, error): the facts are the human surface's facts.

mod escape;
mod writer;
pub use escape::escape;
pub use writer::envelope;
pub use writer::{Json, error_json};

use crate::jobj;

use crate::commands::doctor::Report;
use crate::ebpf::PinState;

/// The doctor JSON: the verdict array, the BUILD block, and the
/// warnings - the same facts the human report renders, so the two
/// surfaces cannot drift.
pub fn doctor_json(report: &Report) -> String {
    let verdicts: Vec<Json> = report
        .verdicts
        .iter()
        .map(|v| {
            jobj! {
                "check" => v.check,
                "evidence" => v.evidence.as_str(),
                "pass" => v.pass,
            }
        })
        .collect();
    let warnings: Vec<Json> = report
        .warnings
        .iter()
        .map(|w| Json::from(w.as_str()))
        .collect();
    let build = &report.build;
    envelope(
        "doctor",
        jobj! {
            "verdicts" => Json::Array(verdicts),
            "warnings" => Json::Array(warnings),
            "build" => jobj! {
                "version" => build.version,
                "commit" => build.git_sha,
                "variant" => build.variant.clone(),
                "built" => build.build_time,
                "rustc" => build.rustc_version,
                "profile" => build.profile.as_str(),
            },
        },
    )
    .render()
}

/// The status JSON (attached shape): the loss certificate triple,
/// the invariant flag, and every lane's offers/overflow pair.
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
    status_body(
        state_str,
        Some(jobj! {
            "offered" => offered,
            "dropped" => dropped,
            "submitted" => submitted,
            "invariant_holds" => invariant,
            "runtime" => lane_pair(runtime_offers, runtime_overflow),
            "wait" => lane_pair(wait_offers, wait_overflow),
            "page" => lane_pair(page_offers, page_overflow),
            "block" => lane_pair(block_offers, block_overflow),
            "loss" => jobj! { "drop" => dropped, "overflow" => overflow_total },
        }),
    )
}

/// The status JSON (detached shape): the oQs-engine state is the one
/// fact a detached oQs-engine carries.
pub fn status_json_detached() -> String {
    status_body("detached", None)
}

/// One lane's offers/overflow pair (the honesty pair's JSON).
fn lane_pair(offers: u64, overflow: u64) -> Json {
    jobj! { "offers" => offers, "overflow" => overflow }
}

/// The status envelope: the oQs-engine state plus, when attached, the
/// counters object merged at the same level.
fn status_body(oqs_engine: &str, counters: Option<Json>) -> String {
    let mut body = jobj! { "oqs_engine" => oqs_engine };
    if let Some(Json::Object(counters)) = counters
        && let Json::Object(target) = &mut body
    {
        target.extend(counters);
    }
    envelope("status", body).render()
}

/// The default run's `--print-json` snapshot: ONE object for one
/// interval - the top rows by CPU time (the table's 20-row cap),
/// every lane's offers/overflow pair, the per-cgroup page and
/// block rows, and the complete loss certificate. Rows are the
/// table's order (CPU time descending, as read); every object key
/// is sorted by the writer. (Dormant builds never reach the
/// reader: the one arm the dead-code lint cannot see.)
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub fn snapshot_json(tick: &crate::ebpf::runtime::Tick, interval_ms: u64) -> String {
    let rows: Vec<Json> = tick
        .rows
        .iter()
        .take(20)
        .map(|r| {
            jobj! {
                "pid" => r.pid,
                "runtime_ns" => r.runtime_ns,
                "wait_ns" => r.wait_ns,
                "comm" => r.comm.clone().unwrap_or_default(),
            }
        })
        .collect();
    let pages: Vec<Json> = tick
        .pages
        .iter()
        .take(10)
        .map(|(cg, p)| jobj! { "cgroup" => *cg, "pages" => *p })
        .collect();
    let block: Vec<Json> = tick
        .block
        .iter()
        .take(10)
        .map(|(cg, b)| {
            jobj! {
                "cgroup" => *cg,
                "read_bytes" => b.read,
                "write_bytes" => b.write,
            }
        })
        .collect();
    let overflow_now =
        tick.runtime_overflow + tick.wait_overflow + tick.page_overflow + tick.block_overflow;
    envelope(
        "snapshot",
        jobj! {
            "interval_ms" => interval_ms,
            "rows" => Json::Array(rows),
            "runtime" => lane_pair(tick.runtime_offers, tick.runtime_overflow),
            "wait" => lane_pair(tick.wait_offers, tick.wait_overflow),
            "page" => jobj! {
                "offers" => tick.page_offers,
                "overflow" => tick.page_overflow,
                "rows" => Json::Array(pages),
            },
            "block" => jobj! {
                "offers" => tick.block_offers,
                "overflow" => tick.block_overflow,
                "rows" => Json::Array(block),
            },
            "loss" => jobj! {
                "drop" => tick.drop_count,
                "evict" => tick.evictions,
                "overflow" => overflow_now,
            },
            "ring_error" => tick.ring_error.clone().map(Json::Str).unwrap_or(Json::Null),
        },
    )
    .render()
}

/// One tree node as JSON: the pid, its name, its runtime for the
/// interval, and its children (siblings in the tree's sorted
/// order - CPU time descending, pid ascending on a tie). The
/// runtime is the node's own `runtime_ns` (cumulative since
/// attach in the focused views - the shape the release surfaces
/// pin).
pub fn node_json(node: &crate::tui::view_tree::TreeNode) -> Json {
    let children: Vec<Json> = node.children.iter().map(node_json).collect();
    jobj! {
        "pid" => node.pid,
        "comm" => node.name.as_str(),
        "runtime_ns" => node.runtime_ns,
        "children" => Json::Array(children),
    }
}

/// `show-process --print-json`: the target pid, the depth cap,
/// and the subtree rooted at the target.
pub fn show_process_json(pid: u32, depth: u8, root: &crate::tui::view_tree::TreeNode) -> String {
    envelope(
        "show_process",
        jobj! { "pid" => pid, "depth" => depth, "root" => node_json(root) },
    )
    .render()
}

/// `show-cgroup --print-json`: the cgroup id, the depth cap, and
/// the member rows. `attribution` names what the members are:
/// "members" (every live task of the cgroup, resolved through the
/// v2 tree) or "hot-rows" (the tasks the runtime map saw, when the
/// host has no v2 tree to resolve the id against).
pub fn show_cgroup_json(
    cgroup_id: u64,
    depth: u8,
    attribution: &str,
    members: &[crate::tui::view_tree::TreeNode],
) -> String {
    let rows: Vec<Json> = members.iter().map(node_json).collect();
    envelope(
        "show_cgroup",
        jobj! {
            "cgroup_id" => cgroup_id,
            "depth" => depth,
            "attribution" => attribution,
            "members" => Json::Array(rows),
        },
    )
    .render()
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
            oqs_engine: crate::ebpf::PinState::Empty,
            sizing_ok: true,
            schedstats: crate::tui::stats::Knob::On,
        });
        report.verdicts = vec![crate::commands::doctor::Verdict {
            check: "kernel",
            evidence: "6.12.0".to_string(),
            pass: true,
        }];
        report.warnings = vec!["one warning".to_string()];
        let json = doctor_json(&report);
        // Sorted keys: the build block rides before verdicts.
        assert!(json.starts_with("{\"doctor\":{\"build\":{\"built\":"));
        assert!(json.contains("\"check\":\"kernel\""));
        assert!(json.contains("\"pass\":true"));
        assert!(json.contains("\"warnings\":[\"one warning\"]"), "{json}");
        assert!(json.contains("\"build\":{\"built\":\""), "{json}");
        assert!(json.contains("\"rustc\":\"rustc "), "{json}");
    }

    /// The snapshot shape: sorted keys at every level, the rows
    /// in the table's order, null for an absent ring error.
    #[test]
    fn snapshot_shape() {
        let mut tick = crate::ebpf::runtime::Tick {
            rows: vec![
                crate::ebpf::runtime::StatRow {
                    pid: 7,
                    runtime_ns: 500,
                    wait_ns: 20,
                    comm: Some("a \"quoted\" name".to_string()),
                },
                crate::ebpf::runtime::StatRow {
                    pid: 8,
                    runtime_ns: 400,
                    wait_ns: 0,
                    comm: None,
                },
            ],
            ..crate::ebpf::runtime::Tick::default()
        };
        tick.pages = vec![(1, 10)];
        tick.block = vec![(1, crate::ebpf::page::BlockBytes { read: 4, write: 9 })];
        tick.runtime_overflow = 2;
        tick.evictions = 3;
        let json = snapshot_json(&tick, 1000);
        assert_eq!(
            json,
            "{\"snapshot\":{\"block\":{\"offers\":0,\"overflow\":0,\"rows\":[{\"cgroup\":1,\"read_bytes\":4,\"write_bytes\":9}]},\"interval_ms\":1000,\"loss\":{\"drop\":0,\"evict\":3,\"overflow\":2},\"page\":{\"offers\":0,\"overflow\":0,\"rows\":[{\"cgroup\":1,\"pages\":10}]},\"ring_error\":null,\"rows\":[{\"comm\":\"a \\\"quoted\\\" name\",\"pid\":7,\"runtime_ns\":500,\"wait_ns\":20},{\"comm\":\"\",\"pid\":8,\"runtime_ns\":400,\"wait_ns\":0}],\"runtime\":{\"offers\":0,\"overflow\":2},\"wait\":{\"offers\":0,\"overflow\":0}}}"
        );
    }

    /// The focused shapes: a nested subtree keeps its order, the
    /// envelope names the surface and its arguments.
    #[test]
    fn focused_shapes() {
        use crate::tui::view_tree::TreeNode;
        let leaf = |pid: u32| TreeNode {
            pid,
            name: format!("p{pid}"),
            cpu_pct: 0.0,
            runtime_ns: 10,
            wait_ns: 0,
            rss_bytes: None,
            state: ' ',
            children: Vec::new(),
        };
        let mut root = TreeNode::leaf(1, "init", 0.0);
        root.runtime_ns = 5;
        root.children = vec![leaf(3), leaf(2)];
        assert_eq!(
            show_process_json(1, 2, &root),
            "{\"show_process\":{\"depth\":2,\"pid\":1,\"root\":{\"children\":[{\"children\":[],\"comm\":\"p3\",\"pid\":3,\"runtime_ns\":10},{\"children\":[],\"comm\":\"p2\",\"pid\":2,\"runtime_ns\":10}],\"comm\":\"init\",\"pid\":1,\"runtime_ns\":5}}}"
        );
        let members = vec![leaf(9)];
        assert_eq!(
            show_cgroup_json(42, 1, "hot-rows", &members),
            "{\"show_cgroup\":{\"attribution\":\"hot-rows\",\"cgroup_id\":42,\"depth\":1,\"members\":[{\"children\":[],\"comm\":\"p9\",\"pid\":9,\"runtime_ns\":10}]}}"
        );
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
        assert!(attached.contains("\"oqs_engine\":\"attached\""));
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
        assert_eq!(detached, "{\"status\":{\"oqs_engine\":\"detached\"}}");
        // The whole attached object, byte for byte: the sorted
        // order is the contract a script can pin.
        assert_eq!(
            attached,
            "{\"status\":{\"block\":{\"offers\":40,\"overflow\":1},\"dropped\":1,\"invariant_holds\":true,\"loss\":{\"drop\":1,\"overflow\":3},\"offered\":10,\"oqs_engine\":\"attached\",\"page\":{\"offers\":900,\"overflow\":0},\"runtime\":{\"offers\":500,\"overflow\":0},\"submitted\":9,\"wait\":{\"offers\":300,\"overflow\":2}}}"
        );
    }
}
