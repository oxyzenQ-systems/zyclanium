// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The header's host metrics (the TUI's first lines): a small
//! sampler over /proc/stat, /proc/meminfo and /proc/loadavg, plus
//! the tap's own counters for one tick. The parsers are pure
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

/// The tap counters one tick carries (the loss certificate and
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

/// One host sample (the header's gauges).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HostStats {
    /// The host's CPU busy share, percent of the whole machine
    /// (None on the first sample: no interval to diff yet).
    pub cpu_pct: Option<f64>,
    pub mem_pct: Option<f64>,
    pub load1: Option<f64>,
    pub load5: Option<f64>,
    pub load15: Option<f64>,
    /// The loadavg's runnable/total tasks.
    pub runqueue: Option<(u32, u32)>,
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

/// Parse /proc/meminfo's MemTotal and MemAvailable (kB -> bytes).
pub fn parse_meminfo(text: &str) -> Option<(u64, u64)> {
    let mut total = None;
    let mut avail = None;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("MemTotal:") {
            total = field_bytes(v);
        }
        if let Some(v) = line.strip_prefix("MemAvailable:") {
            avail = field_bytes(v);
        }
    }
    Some((total?, avail?))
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

/// The sampler: the previous /proc/stat sample rides inside, so
/// every call answers the interval's delta.
pub struct Sampler {
    prev: Option<(u64, u64)>,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Sampler {
    pub fn new() -> Self {
        Self { prev: None }
    }

    /// One sample of the host's truth. Every read failure stays
    /// None (the header renders `-`) - never a fabricated value.
    pub fn sample(&mut self) -> HostStats {
        let cpu = std::fs::read_to_string("/proc/stat")
            .ok()
            .and_then(|t| parse_stat(&t));
        let cpu_pct = match (self.prev, cpu) {
            (Some((pb, pt)), Some((b, t))) if t > pt => {
                Some(((b - pb) as f64 / (t - pt) as f64 * 100.0).clamp(0.0, 100.0))
            }
            _ => None,
        };
        if let Some(c) = cpu {
            self.prev = Some(c);
        }
        let mem = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|t| parse_meminfo(&t))
            .map(|(total, avail)| {
                if total == 0 {
                    None
                } else {
                    Some(((total - avail) as f64 / total as f64 * 100.0).clamp(0.0, 100.0))
                }
            })
            .unwrap_or(None);
        let load = std::fs::read_to_string("/proc/loadavg")
            .ok()
            .and_then(|t| parse_loadavg(&t));
        HostStats {
            cpu_pct,
            mem_pct: mem,
            load1: load.map(|l| l.0),
            load5: load.map(|l| l.1),
            load15: load.map(|l| l.2),
            runqueue: load.map(|l| l.3),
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

    /// meminfo and loadavg parse; the knob classifies.
    #[test]
    fn meminfo_loadavg_and_knob_parse() {
        let text = "MemTotal:       16384000 kB\nMemHuge: 1 kB\nMemAvailable:   8192000 kB\n";
        let (total, avail) = parse_meminfo(text).unwrap();
        assert_eq!(total, 16_384_000 * 1024);
        assert_eq!(avail, 8_192_000 * 1024);
        let (l1, l5, l15, rq) = parse_loadavg("0.42 0.31 0.28 2/8 1234\n").unwrap();
        assert_eq!((l1, l5, l15), (0.42, 0.31, 0.28));
        assert_eq!(rq, (2, 8));
        assert_eq!(knob_of("1\n"), Knob::On);
        assert_eq!(knob_of("0\n"), Knob::Off);
        assert_eq!(knob_of("junk"), Knob::Absent);
        assert_eq!(Knob::Off.verdict(), "schedstats off - WAIT unavailable");
        assert_eq!(
            TickStats::default().loss_text(),
            "drop=0 evict=0 overflow=0"
        );
    }
}
