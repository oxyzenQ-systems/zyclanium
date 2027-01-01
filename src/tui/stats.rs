// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The header's host metrics (the TUI's first lines): a small
//! sampler over /proc/stat, /proc/meminfo, /proc/swaps and
//! /proc/loadavg, plus the oQs-ZADC's own counters for one tick. The parsers are pure
//! (unit-pinned on injected text); the sampler keeps the previous
//! /proc/stat sample so the CPU gauge is a real interval delta.
//! The schedstats knob's state rides here too - the footer's WAIT
//! verdict and (with the attach lane) the doctor/status verdicts
//! share one read.

/// The kernel.sched_schedstats knob's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Knob {
    /// The kernel offers sched_stat_wait: WAIT is real.
    On,
    /// The knob is 0: the kernel emits runtime but no wait events.
    Off,
    /// The knob file is absent (a pre-4.16 kernel).
    #[default]
    Absent,
}

impl Knob {
    /// The verdict text (the honesty law: WAIT is claimed only
    /// when the kernel offers the events).
    pub fn verdict(self) -> &'static str {
        match self {
            Knob::On => "schedstats on",
            Knob::Off => "schedstats off - WAIT unavailable",
            Knob::Absent => "schedstats absent - WAIT unavailable",
        }
    }
}

/// The knob's sysctl path.
pub const KNOB: &str = "/proc/sys/kernel/sched_schedstats";

/// Classify the knob's file content.
pub fn knob_of(text: &str) -> Knob {
    match text.trim() {
        "1" => Knob::On,
        "0" => Knob::Off,
        _ => Knob::Absent,
    }
}

/// Read the knob (Absent when the file is unreadable - the
/// honest answer, never a guess).
pub fn read_knob() -> Knob {
    std::fs::read_to_string(KNOB)
        .map(|t| knob_of(&t))
        .unwrap_or(Knob::Absent)
}

/// The oQs-ZADC counters one tick carries (the loss certificate and
/// the rates the header renders).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TickStats {
    /// Pages allocated this interval, summed over the cgroups.
    pub page_pages: u64,
    /// Bytes queued this interval, read + write.
    pub block_bytes: u64,
    /// Ring events the kernel dropped since attach.
    pub drop: u64,
    /// Evictions detected this session (the lower bound).
    pub evict: u64,
    /// Map inserts that could not land, all lanes summed.
    pub overflow: u64,
    /// sched_stat_wait events offered since attach.
    pub wait_offers: u64,
    /// sched_stat_runtime events offered since attach.
    pub runtime_offers: u64,
}

impl TickStats {
    /// The footer's loss certificate: the three counters that
    /// name what the kernel could not deliver.
    pub fn loss_text(&self) -> String {
        format!(
            "drop={} evict={} overflow={}",
            self.drop, self.evict, self.overflow
        )
    }
}

/// The backing kind of one active swap device (/proc/swaps's
/// Type column, with the zram devices named for what they are).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwapKind {
    /// A compressed RAM device (`/dev/zramN`).
    Zram,
    /// A disk or partition.
    Partition,
    /// A swap file.
    File,
    /// A type the file names but this sampler does not know.
    Unknown,
}

impl SwapKind {
    /// The label the header renders.
    pub fn label(self) -> &'static str {
        match self {
            SwapKind::Zram => "zram",
            SwapKind::Partition => "partition",
            SwapKind::File => "file",
            SwapKind::Unknown => "unknown",
        }
    }
}

/// Parse /proc/swaps: one (kind, total bytes, used bytes) per
/// active device, in file order. The header line ("Filename ...")
/// and a malformed line are skipped - the devices before a torn
/// line still ride (the renderer owns the honesty).
pub fn parse_swaps(text: &str) -> Vec<(SwapKind, u64, u64)> {
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let mut parts = line.split_whitespace();
        let path = parts.next().unwrap_or("");
        let kind = match parts.next() {
            Some("partition") => SwapKind::Partition,
            Some("file") => SwapKind::File,
            _ => continue,
        };
        let (Some(total), Some(used)) = (
            parts.next().and_then(|v| v.parse::<u64>().ok()),
            parts.next().and_then(|v| v.parse::<u64>().ok()),
        ) else {
            continue;
        };
        // The kernel reports swap sizes in kB (1024 bytes).
        let kind = if path
            .rsplit('/')
            .next()
            .is_some_and(|p| p.starts_with("zram"))
        {
            SwapKind::Zram
        } else {
            kind
        };
        out.push((kind, total * 1024, used * 1024));
    }
    out
}

/// One host sample (the header's gauges).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HostStats {
    /// The host's CPU busy share, percent of the whole machine
    /// (None on the first sample: no interval to diff yet).
    pub cpu_pct: Option<f64>,
    pub mem_pct: Option<f64>,
    /// Swap use, percent of swap total (None: no swap, or the
    /// read failed - the honest dash).
    pub swap_pct: Option<f64>,
    /// Memory (used, total) in bytes, for the precision mode's
    /// exact values (None when meminfo did not answer).
    pub mem_bytes: Option<(u64, u64)>,
    /// Swap (used, total) in bytes, same contract.
    pub swap_bytes: Option<(u64, u64)>,
    pub load1: Option<f64>,
    pub load5: Option<f64>,
    pub load15: Option<f64>,
    /// The loadavg's runnable/total tasks.
    pub runqueue: Option<(u32, u32)>,
    /// Per-core CPU busy share, percent of one core each, in the
    /// kernel's cpu0..cpuN order (empty on the first sample: no
    /// interval to diff yet - the ribbons render the honest dash).
    pub per_core: Vec<f64>,
    /// The burst verdict of each core (aligned with `per_core`:
    /// the tick a core spikes hard, its value alone changes
    /// color - tui::burst).
    pub per_core_burst: Vec<super::burst::Burst>,
    /// The aggregate busy share's burst verdict.
    pub cpu_burst: super::burst::Burst,
    /// The host's uptime, whole seconds (None: /proc/uptime would
    /// not answer - the honest dash, never a guess).
    pub uptime_secs: Option<u64>,
    /// The thread count the kernel reports (the `cpuN` lines of
    /// /proc/stat: the logical CPUs a scheduler can run on), known
    /// from the first sample on (0: the stat read never answered).
    pub cores: usize,
    /// The backing kinds of the host's active swap devices
    /// (/proc/swaps, re-read every sample: a zram device added or
    /// swapped out mid-session shows up on the next tick), unique,
    /// in file order. Empty on a host without swap or when the
    /// file would not answer.
    pub swap_kinds: Vec<SwapKind>,
    pub knob: Knob,
}

/// Parse /proc/stat's aggregate cpu line into (busy, total). The
/// kernel counts the guest columns inside user/nice, so the total
/// is the FIRST EIGHT values; busy is everything but idle+iowait.
pub fn parse_stat(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().next()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let vals: Vec<u64> = parts
        .take(8)
        .map(|p| p.parse().ok())
        .collect::<Option<Vec<_>>>()?;
    if vals.len() < 8 {
        return None;
    }
    let total: u64 = vals.iter().sum();
    let idle = vals[3] + vals[4];
    Some((total - idle, total))
}

/// Parse /proc/stat's per-core `cpuN` lines into (busy, total)
/// pairs, in kernel order. The same first-eight-fields law the
/// aggregate line carries; a malformed line ends the walk (the
/// cores before it still ride - the renderer owns the honesty).
pub fn parse_stat_cores(text: &str) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let mut parts = line.split_whitespace();
        let head = parts.next().unwrap_or("");
        if !head.starts_with("cpu") || head.len() == 3 {
            break;
        }
        let vals: Vec<u64> = parts
            .take(8)
            .map(|p| p.parse().ok())
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default();
        if vals.len() < 8 {
            break;
        }
        let total: u64 = vals.iter().sum();
        let idle = vals[3] + vals[4];
        out.push((total - idle, total));
    }
    out
}

/// Parse /proc/meminfo's memory and swap fields (kB -> bytes):
/// (mem total, mem available, swap total, swap free).
pub fn parse_meminfo(text: &str) -> Option<(u64, u64, u64, u64)> {
    let mut total = None;
    let mut avail = None;
    let mut swap_total = None;
    let mut swap_free = None;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("MemTotal:") {
            total = field_bytes(v);
        }
        if let Some(v) = line.strip_prefix("MemAvailable:") {
            avail = field_bytes(v);
        }
        if let Some(v) = line.strip_prefix("SwapTotal:") {
            swap_total = field_bytes(v);
        }
        if let Some(v) = line.strip_prefix("SwapFree:") {
            swap_free = field_bytes(v);
        }
    }
    Some((
        total?,
        avail?,
        swap_total.unwrap_or(0),
        swap_free.unwrap_or(0),
    ))
}

/// The first whitespace field of "  16384 kB" as bytes.
fn field_bytes(value: &str) -> Option<u64> {
    value
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()
        .map(|kb| kb * 1024)
}

/// Parse /proc/loadavg: the three loads and the runnable/total
/// task pair.
pub fn parse_loadavg(text: &str) -> Option<(f64, f64, f64, (u32, u32))> {
    let mut parts = text.split_whitespace();
    let l1: f64 = parts.next()?.parse().ok()?;
    let l5: f64 = parts.next()?.parse().ok()?;
    let l15: f64 = parts.next()?.parse().ok()?;
    let rq = parts.next()?;
    let (running, total) = rq.split_once('/')?;
    Some((l1, l5, l15, (running.parse().ok()?, total.parse().ok()?)))
}

/// Parse /proc/uptime: the first field as whole seconds (the idle
/// column is the machine's, not a session's - not carried).
pub fn parse_uptime(text: &str) -> Option<u64> {
    let first = text.split_whitespace().next()?;
    let secs: f64 = first.parse().ok()?;
    Some(secs as u64)
}

/// The sampler: the previous /proc/stat samples ride inside (the
/// aggregate AND the per-core lines), so every call answers the
/// interval's delta.
pub struct Sampler {
    prev: Option<(u64, u64)>,
    prev_cores: Vec<(u64, u64)>,
    /// The previous tick's percents (the aggregate and the cores):
    /// the burst law's previous values.
    prev_pct: Option<f64>,
    prev_core_pcts: Vec<f64>,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

/// One interval's per-core delta: the percent of one core each
/// core spent busy (a core with no total advance answers None -
/// no interval, no guess).
fn core_pcts(prev: &[(u64, u64)], now: &[(u64, u64)]) -> Vec<f64> {
    prev.iter()
        .zip(now.iter())
        .filter_map(|(&(pb, pt), &(b, t))| {
            if t > pt {
                Some(((b - pb) as f64 / (t - pt) as f64 * 100.0).clamp(0.0, 100.0))
            } else {
                None
            }
        })
        .collect()
}

impl Sampler {
    pub fn new() -> Self {
        Self {
            prev: None,
            prev_cores: Vec::new(),
            prev_pct: None,
            prev_core_pcts: Vec::new(),
        }
    }

    /// One sample of the host's truth. Every read failure stays
    /// None (the header renders `-`) - never a fabricated value.
    pub fn sample(&mut self) -> HostStats {
        let stat_text = std::fs::read_to_string("/proc/stat").ok();
        let cpu = stat_text.as_deref().and_then(parse_stat);
        let cores = stat_text.as_deref().map(parse_stat_cores);
        let cpu_pct = match (self.prev, cpu) {
            (Some((pb, pt)), Some((b, t))) if t > pt => {
                Some(((b - pb) as f64 / (t - pt) as f64 * 100.0).clamp(0.0, 100.0))
            }
            _ => None,
        };
        let per_core = match (&self.prev_cores, &cores) {
            (prev, Some(now)) if !prev.is_empty() => core_pcts(prev, now),
            _ => Vec::new(),
        };
        // The burst law: each value against the previous tick's
        // value (the tick it spikes hard, it alone changes color).
        let cpu_burst = super::burst::burst(self.prev_pct, cpu_pct.unwrap_or(0.0));
        let per_core_burst = super::burst::bursts(&self.prev_core_pcts, &per_core);
        if cpu_pct.is_some() {
            self.prev_pct = cpu_pct;
        }
        if !per_core.is_empty() {
            self.prev_core_pcts = per_core.clone();
        }
        // The thread count the kernel reports: known from the
        // first sample on (no interval needed).
        let core_count = cores.as_ref().map_or(0, Vec::len);
        if let Some(c) = cpu {
            self.prev = Some(c);
        }
        if let Some(now) = cores
            && !now.is_empty()
        {
            self.prev_cores = now;
        }
        let mem = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|t| parse_meminfo(&t));
        // One read, four truths: the percents render by default,
        // the byte pairs ride for the precision mode. Zero totals
        // (no swap configured, a meminfo that will not answer)
        // stay None - the honest dash, never a fabricated 0.
        let (mem_pct, swap_pct, mem_bytes, swap_bytes) = match mem {
            Some((total, avail, swap_total, swap_free)) => (
                if total == 0 {
                    None
                } else {
                    Some(((total - avail) as f64 / total as f64 * 100.0).clamp(0.0, 100.0))
                },
                if swap_total == 0 {
                    None
                } else {
                    Some(
                        ((swap_total - swap_free) as f64 / swap_total as f64 * 100.0)
                            .clamp(0.0, 100.0),
                    )
                },
                Some((total - avail, total)),
                Some((swap_total.saturating_sub(swap_free), swap_total)),
            ),
            None => (None, None, None, None),
        };
        let load = std::fs::read_to_string("/proc/loadavg")
            .ok()
            .and_then(|t| parse_loadavg(&t));
        let uptime_secs = std::fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|t| parse_uptime(&t));
        // The swap backing kinds: re-read every sample (the zram
        // device a session swaps in mid-run is named on the next
        // tick, never cached from the first).
        let mut swap_kinds: Vec<SwapKind> = Vec::new();
        if let Ok(text) = std::fs::read_to_string("/proc/swaps") {
            for (kind, _, _) in parse_swaps(&text) {
                if !swap_kinds.contains(&kind) {
                    swap_kinds.push(kind);
                }
            }
        }
        HostStats {
            cpu_pct,
            mem_pct,
            swap_pct,
            mem_bytes,
            swap_bytes,
            load1: load.map(|l| l.0),
            load5: load.map(|l| l.1),
            load15: load.map(|l| l.2),
            runqueue: load.map(|l| l.3),
            per_core,
            per_core_burst,
            cpu_burst,
            uptime_secs,
            cores: core_count,
            swap_kinds,
            knob: read_knob(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// /proc/stat's aggregate line: busy = the eight fields minus
    /// idle and iowait.
    #[test]
    fn the_stat_line_parses() {
        let text = "cpu  100 0 100 700 100 10 10 10 0 0\ncpu0 1 2 3 4 5 6 7 8 9 10\n";
        let (busy, total) = parse_stat(text).unwrap();
        assert_eq!(total, 100 + 100 + 700 + 100 + 10 + 10 + 10);
        assert_eq!(busy, total - 700 - 100);
        assert!(parse_stat("wrong 1 2 3 4 5 6 7 8").is_none());
        assert!(parse_stat("cpu 1 2 3").is_none(), "short lines refuse");
    }

    /// The CPU gauge needs an interval: the first sample answers
    /// None (miri's isolation has no /proc - skipped there).
    #[test]
    #[cfg(not(miri))]
    fn the_first_sample_has_no_cpu_gauge() {
        let mut s = Sampler::new();
        let first = s.sample();
        assert_eq!(first.cpu_pct, None, "no interval yet: honest dash");
        assert!(matches!(first.knob, Knob::On | Knob::Off | Knob::Absent));
    }

    /// meminfo and loadavg parse; the knob classifies. The swap
    /// fields ride the same read; a missing swap answers zeros
    /// (the honest None percent, never a fabricated 0).
    #[test]
    fn meminfo_loadavg_and_knob_parse() {
        let text = "MemTotal:       16384000 kB\nMemHuge: 1 kB\nMemAvailable:   8192000 kB\nSwapTotal: 4096000 kB\nSwapFree: 2048000 kB\n";
        let (total, avail, swap_total, swap_free) = parse_meminfo(text).unwrap();
        assert_eq!(total, 16_384_000 * 1024);
        assert_eq!(avail, 8_192_000 * 1024);
        assert_eq!(swap_total, 4_096_000 * 1024);
        assert_eq!(swap_free, 2_048_000 * 1024);
        let no_swap = parse_meminfo("MemTotal: 100 kB\nMemAvailable: 50 kB\n").unwrap();
        assert_eq!((no_swap.2, no_swap.3), (0, 0), "no swap configured: zeros");
        let (l1, l5, l15, rq) = parse_loadavg("0.42 0.31 0.28 2/8 1234\n").unwrap();
        assert_eq!((l1, l5, l15), (0.42, 0.31, 0.28));
        assert_eq!(rq, (2, 8));
        // uptime: the first field only, floored to whole seconds.
        assert_eq!(parse_uptime("200000.45 400000.90\n"), Some(200_000));
        assert_eq!(parse_uptime("59.99 119.98\n"), Some(59));
        assert_eq!(parse_uptime("junk"), None, "no number: no guess");
        assert_eq!(parse_uptime(""), None, "empty: no guess");
        assert_eq!(knob_of("1\n"), Knob::On);
        assert_eq!(knob_of("0\n"), Knob::Off);
        assert_eq!(knob_of("junk"), Knob::Absent);
        assert_eq!(Knob::Off.verdict(), "schedstats off - WAIT unavailable");
        assert_eq!(
            TickStats::default().loss_text(),
            "drop=0 evict=0 overflow=0"
        );
    }

    /// The per-core lines parse in kernel order and stop at the
    /// first non-core line (the aggregate walks first, the cores
    /// follow, the interrupt line ends the walk).
    #[test]
    fn the_per_core_lines_parse_in_order() {
        let text = "cpu  1 2 3 4 5 6 7 8 0 0\ncpu0 10 0 10 70 10 1 1 1 0 0\ncpu1 20 0 20 40 20 2 2 2 0 0\nintr 5\n";
        let cores = parse_stat_cores(text);
        assert_eq!(cores.len(), 2, "two cores ride");
        let (busy0, total0) = cores[0];
        assert_eq!(total0, 10 + 10 + 70 + 10 + 1 + 1 + 1);
        assert_eq!(busy0, total0 - 70 - 10);
        // A malformed core line ends the walk, the prefix rides.
        let torn = "cpu 1 2 3 4 5 6 7 8\ncpu0 10 0 10 70 10 1 1 1\ncpu1 junk\n";
        assert_eq!(parse_stat_cores(torn).len(), 1);
    }

    /// /proc/swaps parses device by device: zram is named for what
    /// it is whatever the kernel's Type column says, a partition and
    /// a file keep their types, sizes ride as bytes, and a torn line
    /// is skipped while the devices before it still ride.
    #[test]
    fn swaps_parse_device_by_device() {
        let text = "Filename\t\t\t\tType\t\tSize\tUsed\tPriority\n\
                    /dev/zram0                              partition\t8388604\t123456\t-2\n\
                    /swapfile                               file\t2097148\t0\t-3\n\
                    /dev/sda2                               partition\t4194300\t100\t-4\n\
                    /dev/nvme0n1p2                          torn line\n";
        let devs = parse_swaps(text);
        assert_eq!(devs.len(), 3, "the torn line is skipped, the rest ride");
        assert_eq!(devs[0], (SwapKind::Zram, 8_388_604 * 1024, 123_456 * 1024));
        assert_eq!(devs[1], (SwapKind::File, 2_097_148 * 1024, 0));
        assert_eq!(devs[2], (SwapKind::Partition, 4_194_300 * 1024, 100 * 1024));
        assert_eq!(SwapKind::Zram.label(), "zram");
        assert_eq!(SwapKind::Partition.label(), "partition");
        assert_eq!(SwapKind::File.label(), "file");
        // The header alone, or an unreadable shape, answers nothing.
        assert!(parse_swaps("Filename\t\t\t\tType\t\tSize\tUsed\tPriority\n").is_empty());
        assert!(parse_swaps("").is_empty());
    }

    /// The per-core percent is each core's own interval delta;
    /// a core whose total did not advance is skipped (no fake 0).
    #[test]
    fn core_pcts_are_per_core_deltas() {
        let prev = [(100, 1000), (0, 0)];
        let now = [(200, 2000), (0, 0)];
        let pcts = core_pcts(&prev, &now);
        assert_eq!(pcts.len(), 1, "the idle-advance core drops out");
        assert!((pcts[0] - (100.0 / 1000.0 * 100.0)).abs() < 1e-9);
        let none = core_pcts(&[(0, 0)], &[(0, 0)]);
        assert!(none.is_empty(), "no interval: no percent");
    }
}
