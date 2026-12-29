// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX8+ZX9 cgroup-rate lanes: the per-cgroup aggregation for
//! page allocation (mm_page_alloc -> pages/s) and block I/O
//! (block_bio_queue -> read/write bytes per cgroup, split from one
//! packed u64: low 32 bits read bytes, high 32 write bytes), split
//! from the stat module to keep the file-size law. The laws are
//! the stat lane's laws, keyed by cgroup id instead of pid.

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
            "cannot open the pinned page_alloc map: {e}. is the oqs_zadc attached? (sudo zyclanium attach)"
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

/// One cgroup's block-I/O interval: read and write bytes, unpacked
/// from the map's single u64 (low half read, high half write).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BlockBytes {
    /// Read bytes queued this interval.
    pub read: u64,
    /// Write bytes queued this interval.
    pub write: u64,
}

/// Unpack one map value (read<<0 | write<<32) into the pair. The
/// halves are u32-bounded by the kernel-side packing; the sum can
/// never overflow u64.
pub(crate) fn unpack_block(packed: u64) -> BlockBytes {
    BlockBytes {
        read: packed & 0xFFFF_FFFF,
        write: packed >> 32,
    }
}

/// Read the pinned block map: per-cgroup PACKED totals (low 32
/// bits read bytes, high 32 write bytes, summed across CPUs). The
/// pin must exist (the honest error names the fix). The caller
/// diffs against its previous totals and unpacks for rendering.
#[cfg(feature = "ebpf")]
pub(crate) fn read_block_map() -> Result<Vec<(u64, u64)>> {
    use crate::ebpf::PIN_DIR;
    use crate::error::Error;
    use aya::maps::Map;
    use aya::maps::PerCpuHashMap;
    let map_data =
        aya::maps::MapData::from_pin(format!("{PIN_DIR}/block_bytes")).map_err(|e| {
            Error::runtime(format!(
                "cannot open the pinned block_bytes map: {e}. is the oqs_zadc attached? (sudo zyclanium attach)"
            ))
        })?;
    let map: PerCpuHashMap<_, u64, u64> = PerCpuHashMap::try_from(Map::PerCpuLruHashMap(map_data))
        .map_err(|e| Error::runtime(format!("the block_bytes pin is not a per-cpu hash: {e}")))?;
    let mut totals: Vec<(u64, u64)> = Vec::new();
    for item in map.iter() {
        let (key, values) =
            item.map_err(|e| Error::runtime(format!("the block_bytes read failed: {e}")))?;
        let sum = values.iter().fold(0u64, |acc, v| acc.wrapping_add(*v));
        totals.push((key, sum));
    }
    Ok(totals)
}

/// The dormant arm.
#[cfg(not(feature = "ebpf"))]
pub(crate) fn read_block_map() -> Result<Vec<(u64, u64)>> {
    unreachable!("dispatch refuses the dormant lane before the block reader")
}

/// The block-rate line the table appends: the cgroups that queued
/// I/O this interval, read/write bytes per second in SI (the
/// owner's SI law: no binary unit is rendered), against the tick
/// length.
pub fn render_block(rows: &[(u64, BlockBytes)], interval_ms: u64) -> String {
    if rows.is_empty() {
        return "block_io: none this interval".to_string();
    }
    let secs = (interval_ms / 1000).max(1);
    let mut parts: Vec<String> = rows
        .iter()
        .take(5)
        .map(|(cg, b)| {
            format!(
                "cgroup {cg}: r{}/s w{}/s",
                crate::util::fmt_si_bytes(b.read / secs),
                crate::util::fmt_si_bytes(b.write / secs)
            )
        })
        .collect();
    if rows.len() > 5 {
        parts.push(format!("... +{} more", rows.len() - 5));
    }
    format!("block_io: {}", parts.join(", "))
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

    /// The packing law: read rides the low 32 bits, write the high
    /// 32; the unpack is lossless for every u32-bounded half.
    #[test]
    fn block_packing_is_lossless() {
        let packed = (5u64 << 32) | 7u64;
        let got = unpack_block(packed);
        assert_eq!(got, BlockBytes { read: 7, write: 5 });
        // The kernel-side saturation bound: each half <= u32::MAX.
        let maxed = (u32::MAX as u64) | ((u32::MAX as u64) << 32);
        let got = unpack_block(maxed);
        assert_eq!(got.read, u32::MAX as u64);
        assert_eq!(got.write, u32::MAX as u64);
    }

    #[test]
    fn block_render_shapes() {
        let rows = vec![(
            9u64,
            BlockBytes {
                read: 2048,
                write: 4096,
            },
        )];
        assert!(
            render_block(&rows, 1000).contains("cgroup 9: r2.0KB/s w4.1KB/s"),
            "sizes in SI, one decimal past the base"
        );
        assert!(render_block(&[], 1000).contains("none this interval"));
    }
}
