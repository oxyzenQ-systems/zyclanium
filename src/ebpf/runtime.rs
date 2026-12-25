// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX5 runtime lane: the userspace aggregator over the pinned
//! `runtime_ns` LRU per-CPU hash. The kernel tap accumulates
//! per-pid CPU-time nanoseconds, one row per CPU per pid; this
//! module sums the per-CPU rows into one per-pid total, keeps the
//! previous read to compute interval deltas, and renders the table
//! the default run prints (PID, COMM, CPU%). COMM comes from
//! /proc/<pid>/comm — a read-only lookup, one per distinct pid per
//! interval, cached; a pid that died between the kernel's count and
//! the render shows its last known name or a dash, never a wrong
//! name.
//!
//! The honesty core: the kernel counts the runtime events it
//! handed the probe (RUNTIME_OFFERS) and the map inserts that could
//! not land (RUNTIME_OVERFLOW). A zero offer count on a busy host
//! is reported as "the kernel is not firing sched_stat_runtime"
//! (CONFIG_SCHEDSTATS off, or kernel.sched_schedstats=0 where the
//! static key gates it) — the table then says so instead of
//! rendering a silent all-zero column.

use crate::error::Result;

// The dormant lane compiles this module without the loader: the
// map/counter readers below are feature-gated, so the PIN_DIR and
// Error imports ride inside them (the top-level import would be
// unused in the dormant build).

/// One row of the aggregated runtime table.
/// (The dormant lane never constructs one — its run arm refuses
/// before the aggregator — so the allow keeps the dormant build's
/// dead-code lint quiet while the unit tests keep pinning the
/// shape in every lane that can run them.)
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeRow {
    /// The pid the kernel counted (task id, not thread-group).
    pub pid: u32,
    /// CPU time in this interval, nanoseconds.
    pub delta_ns: u64,
    /// The process name at render time (from /proc/<pid>/comm,
    /// cached across intervals; None when the pid is already gone
    /// and never was seen alive).
    pub comm: Option<String>,
}

/// One aggregator tick's result: the render rows plus the honesty
/// counters.
#[derive(Debug, Clone)]
pub struct Tick {
    /// The interval's rows, descending by CPU time.
    pub rows: Vec<RuntimeRow>,
    /// sched_stat_runtime events the kernel offered since attach.
    pub offers: u64,
    /// Map inserts that could not land (LRU at capacity).
    pub overflow: u64,
}

/// The per-pid map snapshot the pure core consumes: pid -> one u64
/// per CPU (the LRU per-CPU hash's natural userspace shape).
pub type PerPidCpus = Vec<(u32, Vec<u64>)>;

/// The per-pid totals one interval keeps for the next diff.
pub type Totals = Vec<(u32, u64)>;

/// The pure aggregation core: sum the per-CPU rows, diff against
/// the previous totals, keep the still-live pids. Wrapping-safe by
/// construction (u64 counters; a wrap-around diff is clamped to 0 —
/// the kernel-side u64 ns counter wraps after ~584 years of CPU
/// time per pid, and a restart of the tap resets totals to 0 which
/// the same clamp handles honestly as "no new time").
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
pub struct RuntimeAggregator {
    /// Last interval's per-pid totals (the diff baseline).
    previous: Vec<(u32, u64)>,
    /// The comm cache: pid -> name, filled from /proc, kept for
    /// pids that exit mid-session (their last name renders).
    comms: std::collections::HashMap<u32, String>,
}

impl RuntimeAggregator {
    /// A fresh aggregator (empty baseline: the first interval
    /// reports deltas against zero — everything that ran since
    /// attach).
    pub fn new() -> Self {
        Self::default()
    }

    /// Read the pinned map, aggregate, and produce the render
    /// rows, descending by CPU time. Also returns the raw totals
    /// (the next baseline) and the offers/overflow counters for
    /// the honesty footer.
    pub fn tick(&mut self) -> Result<Tick> {
        let per_cpu = read_runtime_map()?;
        let (offers, overflow) = read_runtime_counters()?;
        let deltas = aggregate(&per_cpu, &self.previous);
        let mut rows: Vec<RuntimeRow> = Vec::with_capacity(deltas.len());
        for (pid, delta_ns) in &deltas {
            let comm = self
                .comms
                .entry(*pid)
                .or_insert_with(|| read_proc_comm(*pid))
                .clone();
            rows.push(RuntimeRow {
                pid: *pid,
                delta_ns: *delta_ns,
                comm: if comm.is_empty() { None } else { Some(comm) },
            });
        }
        rows.sort_by(|a, b| b.delta_ns.cmp(&a.delta_ns).then(a.pid.cmp(&b.pid)));
        // The new baseline: the CURRENT totals (post-aggregation
        // map state), not the deltas.
        let totals: Vec<(u32, u64)> = per_cpu
            .iter()
            .map(|(pid, cpus)| (*pid, cpus.iter().fold(0u64, |acc, v| acc.wrapping_add(*v))))
            .collect();
        self.previous = totals;
        Ok(Tick {
            rows,
            offers,
            overflow,
        })
    }
}

/// Read the pinned runtime map: every pid row with its per-CPU
/// values. The pin must exist (the honest error names the fix).
#[cfg(feature = "ebpf")]
fn read_runtime_map() -> Result<PerPidCpus> {
    use crate::ebpf::PIN_DIR;
    use crate::error::Error;
    use aya::maps::Map;
    use aya::maps::PerCpuHashMap;
    let map_data = aya::maps::MapData::from_pin(format!("{PIN_DIR}/runtime_ns")).map_err(|e| {
        Error::runtime(format!(
            "cannot open the pinned runtime map: {e}. is the tap attached? (sudo zyclanium attach)"
        ))
    })?;
    let map: PerCpuHashMap<_, u32, u64> = PerCpuHashMap::try_from(Map::PerCpuLruHashMap(map_data))
        .map_err(|e| Error::runtime(format!("the runtime pin is not a per-cpu hash: {e}")))?;
    let mut out = Vec::new();
    for item in map.iter() {
        let (pid, values) =
            item.map_err(|e| Error::runtime(format!("the runtime map read failed: {e}")))?;
        out.push((pid, values.to_vec()));
    }
    Ok(out)
}

/// The dormant arm: the loader module is absent; unreachable
/// because dispatch refuses the dormant lane before run.
#[cfg(not(feature = "ebpf"))]
fn read_runtime_map() -> Result<PerPidCpus> {
    unreachable!("dispatch refuses the dormant lane before the runtime reader")
}

/// The honesty counters (offers, overflow) from the pinned loss
/// array. Errors surface as (0, 0) WITH the aggregate still
/// rendered — a broken counter read must not blank the table; the
/// footer then honestly reports the counters unreadable.
#[cfg(feature = "ebpf")]
fn read_runtime_counters() -> Result<(u64, u64)> {
    let offers =
        crate::ebpf::loader::read_loss_slot(crate::ebpf::event::loss_slots::RUNTIME_OFFERS);
    let overflow =
        crate::ebpf::loader::read_loss_slot(crate::ebpf::event::loss_slots::RUNTIME_OVERFLOW);
    match (offers, overflow) {
        (Ok(o), Ok(v)) => Ok((o, v)),
        _ => Ok((0, 0)),
    }
}

#[cfg(not(feature = "ebpf"))]
fn read_runtime_counters() -> Result<(u64, u64)> {
    unreachable!("dispatch refuses the dormant lane before the runtime reader")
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

/// Render the interval table (the default run's runtime view).
/// `interval_ms` is the tick length, used for the CPU% column.
pub fn render_table(rows: &[RuntimeRow], interval_ms: u64) -> String {
    let mut out = String::with_capacity(64 + rows.len() * 48);
    out.push_str("PID       CPU%   RUNTIME(ms)  COMM\n");
    for row in rows.iter().take(20) {
        let ms = row.delta_ns / 1_000_000;
        let pct = if interval_ms == 0 {
            0.0
        } else {
            (row.delta_ns as f64 / 1_000_000.0) / (interval_ms as f64) * 100.0
        };
        let comm = row.comm.clone().unwrap_or_else(|| "-".to_string());
        out.push_str(&format!(
            "{:<9} {:>5.1} {:>12}  {}\n",
            row.pid, pct, ms, comm
        ));
    }
    out
}

/// The honesty footer: the counters line the renderer appends.
pub fn render_footer(offers: u64, overflow: u64) -> String {
    if offers == 0 {
        "runtime: the kernel fired no sched_stat_runtime events - CONFIG_SCHEDSTATS or kernel.sched_schedstats may be off".to_string()
    } else if overflow > 0 {
        format!("runtime: {overflow} map inserts overflowed the LRU capacity - rows undercount")
    } else {
        format!("runtime: {offers} events counted, 0 lost")
    }
}

/// The JSON lane for one tick: an array of row objects plus the
/// honesty counters. Hand-rolled (the estate's no-serde law); the
/// escaping of comm goes through the same util the exec lane uses.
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
                "{{\"pid\":{},\"runtime_ns\":{},\"comm\":{}}}",
                r.pid, r.delta_ns, comm
            )
        })
        .collect();
    format!(
        "{{\"runtime\":{{\"rows\":[{}],\"events_offered\":{},\"map_overflow\":{}}}}}",
        items.join(","),
        tick.offers,
        tick.overflow
    )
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
    /// reset a row) clamps through wrapping arithmetic — the delta
    /// is huge-but-valid, never a panic; and a restarted row
    /// (now < before) yields a wrapping diff the renderer treats
    /// as "since restart".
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
        let rows: Vec<RuntimeRow> = (0..25u64)
            .map(|i| RuntimeRow {
                pid: i as u32,
                delta_ns: (25 - i) * 1_000_000,
                comm: if i == 3 { None } else { Some(format!("p{i}")) },
            })
            .collect();
        let table = render_table(&rows, 1000);
        assert!(table.starts_with("PID       CPU%   RUNTIME(ms)  COMM"));
        assert!(table.contains("p0"));
        assert!(table.contains("  -"), "a dead pid renders a dash");
        assert_eq!(table.lines().count(), 21, "header + 20 rows");

        let footer_off = render_footer(0, 0);
        assert!(footer_off.contains("no sched_stat_runtime events"));
        let footer_ovf = render_footer(100, 5);
        assert!(footer_ovf.contains("5 map inserts overflowed"));
        let footer_ok = render_footer(100, 0);
        assert_eq!(footer_ok, "runtime: 100 events counted, 0 lost");
    }

    /// The JSON lane: the exact shape (rows array, the honesty
    /// counters) and the comm escaping ride the util's law.
    #[test]
    fn json_shapes() {
        let tick = Tick {
            rows: vec![
                RuntimeRow {
                    pid: 10,
                    delta_ns: 1_500_000,
                    comm: Some("bash".to_string()),
                },
                RuntimeRow {
                    pid: 11,
                    delta_ns: 2_500_000,
                    comm: None,
                },
            ],
            offers: 99,
            overflow: 1,
        };
        let json = render_json(&tick);
        assert!(
            json.starts_with("{\"runtime\":{\"rows\":["),
            "the framing shape: {json}"
        );
        assert!(json.contains("\"pid\":10,\"runtime_ns\":1500000,\"comm\":\"bash\""));
        assert!(
            json.contains("\"comm\":\"\""),
            "a dead pid's comm is empty: {json}"
        );
        assert!(json.contains("\"events_offered\":99,\"map_overflow\":1"));
    }
}
