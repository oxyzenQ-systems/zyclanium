// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX8 page lane: the per-cgroup page-allocation aggregation
//! (mm_page_alloc -> pages/s), split from the stat module to keep
//! the file-size law. The laws are the stat lane's laws, keyed by
//! cgroup id instead of pid.

use crate::error::Result;

/// The u64-keyed aggregate (the page lane is keyed by cgroup id):
/// sum the per-CPU rows, diff against the previous totals, keep
/// the cgroups that moved. Same wrapping-safety law as the stat
/// core.
pub(crate) fn aggregate_u64(
    per_cpu: &[(u64, Vec<u64>)],
    previous: &[(u64, u64)],
) -> Vec<(u64, u64)> {
    use std::collections::HashMap;
    let mut totals: HashMap<u64, u64> = HashMap::with_capacity(per_cpu.len());
    for (key, cpus) in per_cpu {
        let sum: u64 = cpus.iter().fold(0u64, |acc, v| acc.wrapping_add(*v));
        totals.insert(*key, sum);
    }
    let prev: HashMap<u64, u64> = previous.iter().copied().collect();
    totals
        .into_iter()
        .map(|(key, now)| {
            let before = prev.get(&key).copied().unwrap_or(0);
            (key, now.wrapping_sub(before))
        })
        .filter(|(_, delta)| *delta > 0)
        .collect()
}

/// Read the pinned page map: per-cgroup rows with per-CPU values.
/// The pin must exist (the honest error names the fix).
#[cfg(feature = "ebpf")]
pub(crate) fn read_page_map() -> Result<Vec<(u64, Vec<u64>)>> {
    use crate::ebpf::PIN_DIR;
    use crate::error::Error;
    use aya::maps::Map;
    use aya::maps::PerCpuHashMap;
    let map_data = aya::maps::MapData::from_pin(format!("{PIN_DIR}/page_alloc")).map_err(|e| {
        Error::runtime(format!(
            "cannot open the pinned page_alloc map: {e}. is the tap attached? (sudo zyclanium attach)"
        ))
    })?;
    let map: PerCpuHashMap<_, u64, u64> = PerCpuHashMap::try_from(Map::PerCpuLruHashMap(map_data))
        .map_err(|e| Error::runtime(format!("the page_alloc pin is not a per-cpu hash: {e}")))?;
    let mut out = Vec::new();
    for item in map.iter() {
        let (key, values) =
            item.map_err(|e| Error::runtime(format!("the page_alloc read failed: {e}")))?;
        out.push((key, values.to_vec()));
    }
    Ok(out)
}

/// The dormant arm: unreachable (dispatch refuses the dormant lane
/// before run).
#[cfg(not(feature = "ebpf"))]
pub(crate) fn read_page_map() -> Result<Vec<(u64, Vec<u64>)>> {
    unreachable!("dispatch refuses the dormant lane before the page reader")
}

/// The page-rate line the table appends: the cgroups that
/// allocated this interval, pages/s against the tick length.
pub fn render_pages(pages: &[(u64, u64)], interval_ms: u64) -> String {
    if pages.is_empty() {
        return "page_alloc: none this interval".to_string();
    }
    let secs = (interval_ms / 1000).max(1);
    let mut parts: Vec<String> = pages
        .iter()
        .take(5)
        .map(|(cg, p)| format!("cgroup {cg}: {}/s", p / secs))
        .collect();
    if pages.len() > 5 {
        parts.push(format!("... +{} more", pages.len() - 5));
    }
    format!("page_alloc: {}", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_u64_sums_and_diffs() {
        let per_cpu = vec![(7, vec![100, 200]), (8, vec![50])];
        let previous = vec![(7, 150)];
        // HashMap iteration order is arbitrary: sort before the
        // equality, the aggregate never promises an order.
        let mut got = aggregate_u64(&per_cpu, &previous);
        got.sort();
        assert_eq!(got, vec![(7, 150), (8, 50)]);
    }

    #[test]
    fn render_shapes() {
        assert!(render_pages(&[(7, 1200)], 1000).contains("cgroup 7: 1200/s"));
        assert!(render_pages(&[], 1000).contains("none this interval"));
    }
}
