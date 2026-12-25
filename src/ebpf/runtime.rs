// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX5+ZX6 stat lane: the userspace aggregator over the pinned
//! `runtime_ns` and `wait_ns` LRU per-CPU hashes. The kernel taps
//! accumulate per-pid CPU-time and runqueue-wait nanoseconds, one
//! row per CPU per pid; this module sums the per-CPU rows into one
//! per-pid total per lane, keeps the previous read to compute
//! interval deltas, and renders the table the default run prints
//! (PID, CPU%, RUNTIME(ms), WAIT(ms), COMM). COMM comes from
//! /proc/<pid>/comm — a read-only lookup, one per distinct pid per
//! session, cached; a pid that died between the kernel's count and
//! the render shows its last known name or a dash, never a wrong
//! name.
//!
//! The honesty core: the kernel counts the events it handed each
//! probe (RUNTIME_OFFERS / WAIT_OFFERS) and the map inserts that
//! could not land (RUNTIME_OVERFLOW / WAIT_OVERFLOW). A zero offer
//! count on a busy host is reported as "the kernel is not firing
//! the tracepoint" (CONFIG_SCHEDSTATS off, or
//! kernel.sched_schedstats=0 where the static key gates it) — the
//! footer then says so instead of rendering a silent zero column.

use crate::ebpf::page::{aggregate_u64, read_block_map, read_page_map};
use crate::error::Result;

// The page-rate renderer is page.rs's public face; re-exported so
// the run command has one import surface. The dormant lane never
// renders (its run arm refuses), so the re-export rides the full
// lane only.
#[cfg(feature = "ebpf")]
pub use crate::ebpf::page::render_pages;

// The dormant lane compiles this module without the loader: the
// map/counter readers below are feature-gated, so the PIN_DIR and
// Error imports ride inside them (the top-level import would be
// unused in the dormant build).

/// One row of the aggregated stat table.
/// (The dormant lane never constructs one — its run arm refuses
/// before the aggregator — so the allow keeps the dormant build's
/// dead-code lint quiet while the unit tests keep pinning the
/// shape in every lane that can run them.)
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatRow {
    /// The pid the kernel counted (task id, not thread-group).
    pub pid: u32,
    /// CPU time in this interval, nanoseconds.
    pub runtime_ns: u64,
    /// Runqueue wait in this interval, nanoseconds (the /proc-less
    /// differentiator; zero on a kernel with schedstats off).
    pub wait_ns: u64,
    /// The process name at render time (from /proc/<pid>/comm,
    /// cached across intervals; None when the pid is already gone
    /// and never was seen alive).
    pub comm: Option<String>,
}

/// One aggregator tick's result: the render rows plus the honesty
/// counters of both lanes.
#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct Tick {
    /// The interval's rows, descending by CPU time.
    pub rows: Vec<StatRow>,
    /// sched_stat_runtime events the kernel offered since attach.
    pub runtime_offers: u64,
    /// Runtime map inserts that could not land (LRU at capacity).
    pub runtime_overflow: u64,
    /// sched_stat_wait events the kernel offered since attach.
    pub wait_offers: u64,
    /// Wait map inserts that could not land.
    pub wait_overflow: u64,
    /// mm_page_alloc events the kernel offered since attach.
    pub page_offers: u64,
    /// Page map inserts that could not land.
    pub page_overflow: u64,
    /// Pages allocated in this interval, per cgroup (the RATE
    /// lane: pages/s rendered against the tick length).
    pub pages: Vec<(u64, u64)>,
    /// block_bio_queue events the kernel offered since attach.
    pub block_offers: u64,
    /// Block map inserts that could not land.
    pub block_overflow: u64,
    /// Block I/O queued this interval, per cgroup, read/write
    /// split (the QUEUED lane: completion-context attribution would
    /// be fabricated - see event::block_offsets' doc).
    pub block: Vec<(u64, crate::ebpf::page::BlockBytes)>,
}

/// The per-pid map snapshot the pure core consumes: pid -> one u64
/// per CPU (the LRU per-CPU hash's natural userspace shape).
pub type PerPidCpus = Vec<(u32, Vec<u64>)>;

/// The per-pid totals one interval keeps for the next diff.
pub type Totals = Vec<(u32, u64)>;

/// The pure aggregation core: sum the per-CPU rows, diff against
/// the previous totals, keep the pids that moved. Wrapping-safe by
/// construction (u64 counters; a wrap-around diff is defined
/// arithmetic — the kernel-side u64 ns counter wraps after ~584
/// years per pid, and a restart of the tap resets totals to 0,
/// which the same wrapping diff handles as "since restart").
pub fn aggregate(per_cpu: &PerPidCpus, previous: &Totals) -> Totals {
    use std::collections::HashMap;
    let mut totals: HashMap<u32, u64> = HashMap::with_capacity(per_cpu.len());
    for (pid, cpus) in per_cpu {
        let sum: u64 = cpus.iter().fold(0u64, |acc, v| acc.wrapping_add(*v));
        totals.insert(*pid, sum);
    }
    let prev: HashMap<u32, u64> = previous.iter().copied().collect();
    totals
        .into_iter()
        .map(|(pid, now)| {
            let before = prev.get(&pid).copied().unwrap_or(0);
            let delta = now.wrapping_sub(before);
            (pid, delta)
        })
        .filter(|(_, delta)| *delta > 0)
        .collect()
}

/// The interval state the default run carries between ticks.
#[derive(Debug, Default)]
pub struct StatAggregator {
    /// Last interval's per-pid runtime totals (the diff baseline).
    previous_runtime: Totals,
    /// Last interval's per-pid wait totals.
    previous_wait: Totals,
    /// Last interval's per-cgroup page totals.
    previous_pages: Vec<(u64, u64)>,
    /// Last interval's per-cgroup packed block totals.
    previous_block: Vec<(u64, u64)>,
    /// The comm cache: pid -> name, filled from /proc, kept for
    /// pids that exit mid-session (their last name renders).
    comms: std::collections::HashMap<u32, String>,
}

impl StatAggregator {
    /// A fresh aggregator (empty baseline: the first interval
    /// reports deltas against zero — everything that ran since
    /// attach).
    pub fn new() -> Self {
        Self::default()
    }

    /// Read both pinned maps, aggregate, and produce the render
    /// rows, descending by CPU time (wait breaks ties). The
    /// honesty counters ride along for the footer.
    pub fn tick(&mut self) -> Result<Tick> {
        let runtime_cpu = read_stat_map("runtime_ns")?;
        let wait_cpu = read_stat_map("wait_ns")?;
        let (runtime_offers, runtime_overflow) = read_stat_counters(
            crate::ebpf::event::loss_slots::RUNTIME_OFFERS,
            crate::ebpf::event::loss_slots::RUNTIME_OVERFLOW,
        );
        let (wait_offers, wait_overflow) = read_stat_counters(
            crate::ebpf::event::loss_slots::WAIT_OFFERS,
            crate::ebpf::event::loss_slots::WAIT_OVERFLOW,
        );
        let (page_offers, page_overflow) = read_stat_counters(
            crate::ebpf::event::loss_slots::PAGE_OFFERS,
            crate::ebpf::event::loss_slots::PAGE_OVERFLOW,
        );
        let page_cpu = read_page_map()?;
        let (block_offers, block_overflow) = read_stat_counters(
            crate::ebpf::event::loss_slots::BLOCK_OFFERS,
            crate::ebpf::event::loss_slots::BLOCK_OVERFLOW,
        );

        let runtime_deltas = aggregate(&runtime_cpu, &self.previous_runtime);
        let wait_deltas = aggregate(&wait_cpu, &self.previous_wait);

        // Index the wait deltas for the row join (both lanes are
        // pid-keyed; the join is exact, no guessing).
        use std::collections::HashMap;
        let wait_map: HashMap<u32, u64> = wait_deltas.iter().copied().collect();

        let mut rows: Vec<StatRow> = Vec::with_capacity(runtime_deltas.len());
        for (pid, runtime_ns) in &runtime_deltas {
            let wait_ns = wait_map.get(pid).copied().unwrap_or(0);
            let comm = self
                .comms
                .entry(*pid)
                .or_insert_with(|| read_proc_comm(*pid))
                .clone();
            rows.push(StatRow {
                pid: *pid,
                runtime_ns: *runtime_ns,
                wait_ns,
                comm: if comm.is_empty() { None } else { Some(comm) },
            });
        }
        // Pids that ONLY waited (no runtime in the interval — a
        // pure sleeper) still deserve their row: the wait lane's
        // differentiator is exactly the starved task.
        for (pid, wait_ns) in &wait_deltas {
            if rows.iter().any(|r| r.pid == *pid) {
                continue;
            }
            let comm = self
                .comms
                .entry(*pid)
                .or_insert_with(|| read_proc_comm(*pid))
                .clone();
            rows.push(StatRow {
                pid: *pid,
                runtime_ns: 0,
                wait_ns: *wait_ns,
                comm: if comm.is_empty() { None } else { Some(comm) },
            });
        }
        rows.sort_by(|a, b| {
            b.runtime_ns
                .cmp(&a.runtime_ns)
                .then(b.wait_ns.cmp(&a.wait_ns))
                .then(a.pid.cmp(&b.pid))
        });

        // The new baselines: the CURRENT totals, not the deltas.
        let sum_rows = |per: &PerPidCpus| -> Totals {
            per.iter()
                .map(|(pid, cpus)| (*pid, cpus.iter().fold(0u64, |acc, v| acc.wrapping_add(*v))))
                .collect()
        };
        self.previous_runtime = sum_rows(&runtime_cpu);
        self.previous_wait = sum_rows(&wait_cpu);

        // The page lane: per-cgroup interval deltas (pages), the
        // same aggregate law, keyed by cgroup id.
        let pages = aggregate_u64(&page_cpu, &self.previous_pages);
        self.previous_pages = page_cpu
            .iter()
            .map(|(key, cpus)| (*key, cpus.iter().fold(0u64, |acc, v| acc.wrapping_add(*v))))
            .collect();

        // The block lane: diff the packed per-CPU-summed totals
        // against the previous tick, then unpack for rendering. The
        // packing halves are u32-bounded at the source, so a
        // per-interval half-wrap is impossible for any real device
        // rate; the wrapping diff stays exact.
        let block = {
            let totals = read_block_map()?;
            let prev: std::collections::HashMap<u64, u64> =
                self.previous_block.iter().copied().collect();
            let out: Vec<(u64, crate::ebpf::page::BlockBytes)> = totals
                .iter()
                .map(|(cg, packed)| {
                    let before = prev.get(cg).copied().unwrap_or(0);
                    (
                        *cg,
                        crate::ebpf::page::unpack_block(packed.wrapping_sub(before)),
                    )
                })
                .filter(|(_, b)| b.read > 0 || b.write > 0)
                .collect();
            self.previous_block = totals;
            out
        };

        Ok(Tick {
            rows,
            runtime_offers,
            runtime_overflow,
            wait_offers,
            wait_overflow,
            page_offers,
            page_overflow,
            pages,
            block_offers,
            block_overflow,
            block,
        })
    }
}

/// Read one pinned stat map (runtime_ns / wait_ns): every pid row
/// with its per-CPU values. The pin must exist (the honest error
/// names the fix).
#[cfg(feature = "ebpf")]
fn read_stat_map(map_pin: &str) -> Result<PerPidCpus> {
    use crate::ebpf::PIN_DIR;
    use crate::error::Error;
    use aya::maps::Map;
    use aya::maps::PerCpuHashMap;
    let map_data = aya::maps::MapData::from_pin(format!("{PIN_DIR}/{map_pin}")).map_err(|e| {
        Error::runtime(format!(
            "cannot open the pinned {map_pin} map: {e}. is the tap attached? (sudo zyclanium attach)"
        ))
    })?;
    let map: PerCpuHashMap<_, u32, u64> = PerCpuHashMap::try_from(Map::PerCpuLruHashMap(map_data))
        .map_err(|e| Error::runtime(format!("the {map_pin} pin is not a per-cpu hash: {e}")))?;
    let mut out = Vec::new();
    for item in map.iter() {
        let (pid, values) =
            item.map_err(|e| Error::runtime(format!("the {map_pin} read failed: {e}")))?;
        out.push((pid, values.to_vec()));
    }
    Ok(out)
}

/// The dormant arm: the loader module is absent; unreachable
/// because dispatch refuses the dormant lane before run.
#[cfg(not(feature = "ebpf"))]
fn read_stat_map(_map_pin: &str) -> Result<PerPidCpus> {
    unreachable!("dispatch refuses the dormant lane before the stat reader")
}

/// One lane's honesty pair from the pinned loss array. Errors
/// surface as (0, 0) WITH the aggregate still rendered — a broken
/// counter read must not blank the table.
#[cfg(feature = "ebpf")]
fn read_stat_counters(offers_slot: u32, overflow_slot: u32) -> (u64, u64) {
    let offers = crate::ebpf::loader::read_loss_slot(offers_slot);
    let overflow = crate::ebpf::loader::read_loss_slot(overflow_slot);
    match (offers, overflow) {
        (Ok(o), Ok(v)) => (o, v),
        _ => (0, 0),
    }
}

#[cfg(not(feature = "ebpf"))]
fn read_stat_counters(_offers_slot: u32, _overflow_slot: u32) -> (u64, u64) {
    unreachable!("dispatch refuses the dormant lane before the stat counters")
}

/// The comm for one pid: /proc/<pid>/comm, read once per pid per
/// session. An empty string when the pid is gone (the renderer
/// shows a dash for it; a dead pid's last known name stays cached).
fn read_proc_comm(pid: u32) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Render the interval table (the default run's stat view):
/// PID, CPU%, RUNTIME(ms), WAIT(ms), COMM. `interval_ms` is the
/// tick length, used for the CPU% column.
pub fn render_table(rows: &[StatRow], interval_ms: u64) -> String {
    let mut out = String::with_capacity(64 + rows.len() * 56);
    out.push_str("PID       CPU%   RUNTIME(ms)  WAIT(ms)  COMM\n");
    for row in rows.iter().take(20) {
        let rt_ms = row.runtime_ns / 1_000_000;
        let wait_ms = row.wait_ns / 1_000_000;
        let pct = if interval_ms == 0 {
            0.0
        } else {
            (row.runtime_ns as f64 / 1_000_000.0) / (interval_ms as f64) * 100.0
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

    /// Two CPUs, two pids: the sum and the interval diff are exact.
    #[test]
    fn aggregate_sums_and_diffs() {
        let per_cpu = vec![
            (10, vec![100, 200]), // pid 10: cpu0 100ns, cpu1 200ns
            (20, vec![50, 60]),
        ];
        let previous = vec![(10, 150), (20, 60)];
        let mut got = aggregate(&per_cpu, &previous);
        got.sort();
        assert_eq!(got, vec![(10, 150), (20, 50)]);
    }

    /// A first-seen pid diffs against zero (everything since
    /// attach); a pid whose total did not move is filtered out.
    #[test]
    fn first_seen_and_idle() {
        let per_cpu = vec![(1, vec![42]), (2, vec![7])];
        let previous = vec![(2, 7)];
        assert_eq!(aggregate(&per_cpu, &previous), vec![(1, 42)]);
    }

    /// A pid gone from the map (LRU eviction or exit) contributes
    /// nothing; the aggregate never invents negative deltas.
    #[test]
    fn vanished_pid_is_absent() {
        let per_cpu = vec![(1, vec![42])];
        let previous = vec![(1, 42), (2, 99)];
        assert!(aggregate(&per_cpu, &previous).is_empty());
    }

    /// The wrap law: a total that wrapped (or a tap restart that
    /// reset a row) is defined arithmetic — never a panic; the
    /// restarted row's diff reads as "since restart".
    #[test]
    fn wrap_never_panics() {
        let per_cpu = vec![(1, vec![5])];
        let previous = vec![(1, u64::MAX - 2)];
        // 5 - (u64::MAX-2) wraps to 8: the arithmetic is defined,
        // monotonicity is the kernel's contract, and no input
        // combination panics.
        assert_eq!(aggregate(&per_cpu, &previous), vec![(1, 8)]);
    }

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
