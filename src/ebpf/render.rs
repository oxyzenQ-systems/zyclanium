// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The stat-lane renderers (ZX5-ZX9): the table, the honesty
//! footer, and the JSON lane, split from the aggregator module to
//! keep the file-size law. One shape per surface, built by
//! concatenation (a mismatched format-string brace cost a session;
//! the concat builders make that bug class impossible).

use crate::ebpf::runtime::{StatRow, Tick};

/// Render the interval table (the default run's stat view):
/// PID, CPU%, RUNTIME(ms), WAIT(ms), COMM. `interval_ms` is the
/// tick length, used for the CPU% column.
pub fn render_table(rows: &[StatRow], interval_ms: u64) -> String {
    let mut out = String::with_capacity(64 + rows.len() * 56);
    out.push_str("PID       CPU%   RUNTIME(ms)  WAIT(ms)  COMM\n");
    for row in rows.iter().take(20) {
        let rt_ms = row.runtime_ns / 1_000_000;
        let wait_ms = row.wait_ns / 1_000_000;
        // CPU% is capped at 100.0 (one core): the FIRST tick's
        // delta spans everything since attach, which can dwarf one
        // interval - the raw RUNTIME(ms) column carries the truth,
        // the percentage column stays physically meaningful.
        let pct = if interval_ms == 0 {
            0.0
        } else {
            ((row.runtime_ns as f64 / 1_000_000.0) / (interval_ms as f64) * 100.0).min(100.0)
        };
        let comm = row.comm.clone().unwrap_or_else(|| "-".to_string());
        out.push_str(&format!(
            "{:<9} {:>5.1} {:>12} {:>9}  {}\n",
            row.pid, pct, rt_ms, wait_ms, comm
        ));
    }
    out
}

/// The honesty footer: both lanes' verdict lines.
pub fn render_footer(tick: &Tick) -> String {
    let mut lines: Vec<String> = Vec::with_capacity(2);
    // The runtime lane.
    if tick.runtime_offers == 0 {
        lines.push(
            "runtime: the kernel fired no sched_stat_runtime events - CONFIG_SCHEDSTATS or kernel.sched_schedstats may be off"
                .to_string(),
        );
    } else if tick.runtime_overflow > 0 {
        lines.push(format!(
            "runtime: {} map inserts overflowed the LRU capacity - rows undercount",
            tick.runtime_overflow
        ));
    } else {
        lines.push(format!(
            "runtime: {} events counted, 0 lost",
            tick.runtime_offers
        ));
    }
    // The wait lane (the family the kernel can compile out
    // entirely: the silent-zero verdict is the differentiator's
    // honesty).
    if tick.wait_offers == 0 {
        lines.push(
            "wait: the kernel fired no sched_stat_wait events - CONFIG_SCHEDSTATS or kernel.sched_schedstats may be off"
                .to_string(),
        );
    } else if tick.wait_overflow > 0 {
        lines.push(format!(
            "wait: {} map inserts overflowed the LRU capacity - rows undercount",
            tick.wait_overflow
        ));
    } else {
        lines.push(format!("wait: {} events counted, 0 lost", tick.wait_offers));
    }
    // The page lane's verdict (ZX8).
    if tick.page_offers == 0 {
        lines.push("page: the kernel fired no mm_page_alloc events".to_string());
    } else if tick.page_overflow > 0 {
        lines.push(format!(
            "page: {} map inserts overflowed the LRU capacity - rows undercount",
            tick.page_overflow
        ));
    } else {
        lines.push(format!("page: {} events counted, 0 lost", tick.page_offers));
    }
    // The block lane's verdict (ZX9).
    if tick.block_offers == 0 {
        lines.push(
            "block: the kernel fired no block_bio_queue events (no I/O queued, or no block device)"
                .to_string(),
        );
    } else if tick.block_overflow > 0 {
        lines.push(format!(
            "block: {} map inserts overflowed the LRU capacity - rows undercount",
            tick.block_overflow
        ));
    } else {
        lines.push(format!(
            "block: {} events counted, 0 lost",
            tick.block_offers
        ));
    }
    // The complete loss certificate (ZX10), the live reader line:
    // drop (the ring), evict (this session's lower bound),
    // overflow (this interval's map inserts that could not land).
    let overflow_now =
        tick.runtime_overflow + tick.wait_overflow + tick.page_overflow + tick.block_overflow;
    lines.push(format!(
        "loss: drop={} evict={} overflow={} (evict is a lower bound - an evicted-then-reinserted key looks alive)",
        if tick.drop_count > 0 { tick.drop_count } else { 0 },
        tick.evictions,
        overflow_now
    ));
    lines.join("\n")
}

/// The JSON lane for one tick: an array of row objects plus every
/// lane's honesty counters. Hand-rolled (the estate's no-serde
/// law, and the repo's own rule: built by push_str concatenation,
/// never by brace-escaping a format string — a mismatched `}`
/// here once cost a whole session); the comm escaping goes through
/// the same util the exec lane uses.
pub fn render_json(tick: &Tick) -> String {
    let items: Vec<String> = tick
        .rows
        .iter()
        .take(20)
        .map(|r| {
            let comm = match r.comm.as_deref() {
                Some(c) => crate::util::comm_to_json_string(c.as_bytes()),
                None => "\"\"".to_string(),
            };
            format!(
                "{{\"pid\":{},\"runtime_ns\":{},\"wait_ns\":{},\"comm\":{}}}",
                r.pid, r.runtime_ns, r.wait_ns, comm
            )
        })
        .collect();
    let page_rows: Vec<String> = tick
        .pages
        .iter()
        .take(10)
        .map(|(cg, p)| format!("{{\"cgroup\":{cg},\"pages\":{p}}}"))
        .collect();
    let mut out = String::with_capacity(256 + items.len() * 48);
    out.push_str("{\"stats\":{\"rows\":[");
    out.push_str(&items.join(","));
    let block_rows: Vec<String> = tick
        .block
        .iter()
        .take(10)
        .map(|(cg, b)| {
            format!(
                "{{\"cgroup\":{cg},\"read_bytes\":{},\"write_bytes\":{}}}",
                b.read, b.write
            )
        })
        .collect();
    out.push_str("],\"runtime\":{\"events_offered\":");
    out.push_str(&tick.runtime_offers.to_string());
    out.push_str(",\"map_overflow\":");
    out.push_str(&tick.runtime_overflow.to_string());
    out.push_str("},\"wait\":{\"events_offered\":");
    out.push_str(&tick.wait_offers.to_string());
    out.push_str(",\"map_overflow\":");
    out.push_str(&tick.wait_overflow.to_string());
    out.push_str("},\"page\":{\"events_offered\":");
    out.push_str(&tick.page_offers.to_string());
    out.push_str(",\"map_overflow\":");
    out.push_str(&tick.page_overflow.to_string());
    out.push_str(",\"rows\":[");
    out.push_str(&page_rows.join(","));
    out.push_str("]},\"block\":{\"events_offered\":");
    out.push_str(&tick.block_offers.to_string());
    out.push_str(",\"map_overflow\":");
    out.push_str(&tick.block_overflow.to_string());
    out.push_str(",\"rows\":[");
    out.push_str(&block_rows.join(","));
    out.push_str("]}}}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The renderer: header, the CPU% math, the dash for a dead
    /// pid, and the 20-row cap.
    #[test]
    fn render_shapes() {
        let rows: Vec<StatRow> = (0..25u64)
            .map(|i| StatRow {
                pid: i as u32,
                runtime_ns: (25 - i) * 1_000_000,
                wait_ns: i * 1_000_000,
                comm: if i == 3 { None } else { Some(format!("p{i}")) },
            })
            .collect();
        let table = render_table(&rows, 1000);
        assert!(table.starts_with("PID       CPU%   RUNTIME(ms)  WAIT(ms)  COMM"));
        assert!(table.contains("p0"));
        assert!(table.contains("  -"), "a dead pid renders a dash");
        assert_eq!(table.lines().count(), 21, "header + 20 rows");
    }

    /// The cap law: a first-tick backlog (30s of runtime in a 1s
    /// interval = 3000%) renders as 100.0 - one core, never a
    /// physically impossible percentage - while RUNTIME(ms)
    /// carries the raw truth.
    #[test]
    fn cpu_percent_caps_at_one_core() {
        let rows = vec![StatRow {
            pid: 1,
            runtime_ns: 30_000_000_000,
            wait_ns: 0,
            comm: Some("backlog".to_string()),
        }];
        let table = render_table(&rows, 1000);
        assert!(
            table.contains(" 100.0 "),
            "the capped percentage: {}",
            table
        );
        assert!(
            table.contains("30000"),
            "the raw ms survives the cap: {table}"
        );
    }

    /// The footer's every verdict shape: both live, both silent
    /// (the schedstats-off kernel), both overflowing.
    #[test]
    fn footer_shapes() {
        let both_live = Tick {
            rows: vec![],
            runtime_offers: 100,
            runtime_overflow: 0,
            wait_offers: 80,
            wait_overflow: 0,
            page_offers: 60,
            page_overflow: 0,
            pages: vec![(7, 1200)],
            block_offers: 25,
            block_overflow: 0,
            block: vec![],
            evictions: 2,
            drop_count: 0,
            lifecycle: vec![],
            ring_error: None,
        };
        let footer = render_footer(&both_live);
        assert!(footer.contains("runtime: 100 events counted, 0 lost"));
        assert!(footer.contains("wait: 80 events counted, 0 lost"));

        let silent = Tick::default();
        let footer = render_footer(&silent);
        assert!(footer.contains("no sched_stat_runtime events"));
        assert!(footer.contains("no sched_stat_wait events"));

        let overflowing = Tick {
            rows: vec![],
            runtime_offers: 100,
            runtime_overflow: 5,
            wait_offers: 80,
            wait_overflow: 2,
            page_offers: 60,
            page_overflow: 1,
            pages: vec![],
            block_offers: 25,
            block_overflow: 3,
            block: vec![],
            evictions: 5,
            drop_count: 7,
            lifecycle: vec![],
            ring_error: None,
        };
        let footer = render_footer(&overflowing);
        assert!(footer.contains("runtime: 5 map inserts overflowed"));
        assert!(footer.contains("wait: 2 map inserts overflowed"));
        let live_footer = render_footer(&both_live);
        assert!(live_footer.contains("page: 60 events counted"));
        let overflow_footer = render_footer(&overflowing);
        assert!(overflow_footer.contains("block: 3 map inserts overflowed"));
        assert!(live_footer.contains("block: 25 events counted"));
        assert!(crate::ebpf::page::render_pages(&[(7, 1200)], 1000).contains("cgroup 7: 1200/s"));
        assert!(crate::ebpf::page::render_pages(&[], 1000).contains("none this interval"));
        // The complete loss certificate line (ZX10): live session.
        assert!(
            live_footer.contains("loss: drop=0 evict=2 overflow=0"),
            "the live certificate renders all three classes: {live_footer}"
        );
        assert!(
            overflow_footer.contains("loss: drop=7 evict=5 overflow=11 (evict is a lower bound"),
            "the overloaded certificate renders drop+evict+overflow: {overflow_footer}"
        );
    }

    /// The JSON lane: the exact shape (rows array with both lanes,
    /// both lanes' honesty counters) and the comm escaping.
    #[test]
    fn json_shapes() {
        let tick = Tick {
            rows: vec![
                StatRow {
                    pid: 10,
                    runtime_ns: 1_500_000,
                    wait_ns: 250_000,
                    comm: Some("bash".to_string()),
                },
                StatRow {
                    pid: 11,
                    runtime_ns: 0,
                    wait_ns: 2_500_000,
                    comm: None,
                },
            ],
            runtime_offers: 99,
            runtime_overflow: 1,
            wait_offers: 40,
            wait_overflow: 0,
            page_offers: 30,
            page_overflow: 0,
            pages: vec![(7, 500)],
            block_offers: 12,
            block_overflow: 0,
            block: vec![(
                9,
                crate::ebpf::page::BlockBytes {
                    read: 1024,
                    write: 2048,
                },
            )],
            evictions: 0,
            drop_count: 0,
            lifecycle: vec![],
            ring_error: None,
        };
        let json = render_json(&tick);
        assert!(
            json.starts_with("{\"stats\":{\"rows\":["),
            "the framing shape: {json}"
        );
        assert!(
            json.contains("\"pid\":10,\"runtime_ns\":1500000,\"wait_ns\":250000,\"comm\":\"bash\"")
        );
        assert!(
            json.contains("\"comm\":\"\""),
            "a dead pid's comm is empty: {json}"
        );
        assert!(json.contains("\"runtime\":{\"events_offered\":99,\"map_overflow\":1}"));
        assert!(json.contains("\"page\":{\"events_offered\":30,\"map_overflow\":0,\"rows\":[{\"cgroup\":7,\"pages\":500}]}"));
        assert!(json.contains("\"wait\":{\"events_offered\":40,\"map_overflow\":0}"));
    }
}
