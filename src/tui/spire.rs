// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The spire (cyberblade's right panel): the twin-spire split's
//! telemetry column. The left spire is the process tree; this is
//! the right one: a vertical divider and one micro-strip per
//! metric - the last N ticks' history as height glyphs, held in
//! an in-memory ring (strict live-only: nothing ever touches the
//! disk, the ring dies with the session).
//!
//! The strips' scale law is honest by kind: the percentages
//! (cpu, mem, swap) plot against their own 0..=100; the rates
//! (pg, io) plot against the ring's own maximum (a relative
//! shape - the strip names the SCALE it uses, never an absolute
//! it cannot prove). Below 100 columns the panel collapses to
//! the two hot metrics (cpu, mem); below 60 it hides entirely
//! (the framework.rs margins own those thresholds).

use std::collections::VecDeque;

use crate::tui::cosmic::Styles;
use crate::tui::line::Line;
use crate::tui::render::DiffGrid;
use crate::tui::stats::{HostStats, TickStats};

/// The ring's depth: 64 ticks in memory, then the oldest slides
/// out. Session-only by the no-history law.
const RING: usize = 64;

/// One tick's telemetry (the strip's raw material).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Entry {
    pub cpu: f64,
    pub mem: f64,
    pub swap: f64,
    /// The tick's page-alloc rate, pages/s.
    pub pg: f64,
    /// The tick's block rate, bytes/s.
    pub io: f64,
}

impl Entry {
    /// From one tick's truth (the host gauges + the oQs-engine counters
    /// over the tick's length).
    pub fn from_tick(host: &HostStats, ticks: &TickStats, interval_secs: f64) -> Self {
        Self {
            cpu: host.cpu_pct.unwrap_or(0.0),
            mem: host.mem_pct.unwrap_or(0.0),
            swap: host.swap_pct.unwrap_or(0.0),
            pg: if interval_secs > 0.0 {
                ticks.page_pages as f64 / interval_secs
            } else {
                0.0
            },
            io: if interval_secs > 0.0 {
                ticks.block_bytes as f64 / interval_secs
            } else {
                0.0
            },
        }
    }
}

/// The in-memory telemetry ring (the spire's history; dies with
/// the session, never a byte on the disk). A plain VecDeque,
/// oldest at the front - the push is once a tick, the slide is
/// O(1) amortized, and the order invariant is the type's own.
#[derive(Debug, Clone, Default)]
pub struct SpireHistory {
    ring: VecDeque<Entry>,
}

impl SpireHistory {
    pub fn new() -> Self {
        Self {
            ring: VecDeque::with_capacity(RING),
        }
    }

    /// Push one tick (the oldest slides out past 64).
    pub fn push(&mut self, entry: Entry) {
        self.ring.push_back(entry);
        if self.ring.len() > RING {
            self.ring.pop_front();
        }
    }

    /// The ticks oldest-first (the strip's plotting order).
    fn ordered(&self) -> Vec<Entry> {
        self.ring.iter().copied().collect()
    }

    /// The strip's cells oldest-first: one height glyph per tick,
    /// the value scaled by the metric's kind (absolute for the
    /// percents, the ring's own max for the rates).
    fn strip(&self, pick: impl Fn(&Entry) -> f64, absolute: bool, cells: usize) -> Vec<char> {
        let ticks = self.ordered();
        let max = if absolute {
            100.0
        } else {
            ticks.iter().map(&pick).fold(1.0f64, |m, v| m.max(v))
        };
        let start = ticks.len().saturating_sub(cells);
        ticks[start..]
            .iter()
            .map(|e| {
                let frac = (pick(e) / max).clamp(0.0, 1.0);
                match frac {
                    f if f >= 0.75 => '\u{2588}',
                    f if f >= 0.5 => '\u{2586}',
                    f if f >= 0.25 => '\u{2584}',
                    f if f > 0.0 => '\u{2581}',
                    _ => '\u{00b7}',
                }
            })
            .collect()
    }
}

/// One metric's value picker (the strip's data source).
type Pick = Box<dyn Fn(&Entry) -> f64>;

/// Paint the spire panel: the vertical divider at `left`, then a
/// labeled micro-strip per metric (the full set when the panel
/// is wide, cpu+mem when it collapsed). Clips at the grid (the
/// panel never paints past the terminal).
pub fn paint(
    grid: &mut DiffGrid,
    left: usize,
    rows: usize,
    cols: usize,
    history: &SpireHistory,
    st: &Styles,
) {
    if left >= cols {
        return;
    }
    // The divider runs the body's height.
    for r in 0..rows {
        let mut line = Line::new();
        line.push('\u{2502}', st.rule);
        grid.put_line(r, left, &line);
    }
    let strip_width = cols - left - 1 - 5; // divider + label
    if strip_width < 4 {
        return;
    }
    let full = strip_width >= 8;
    let mut metrics: Vec<(&str, bool, Pick)> = Vec::new();
    metrics.push(("cpu", true, Box::new(|e| e.cpu)));
    metrics.push(("mem", true, Box::new(|e| e.mem)));
    if full {
        metrics.push(("swap", true, Box::new(|e| e.swap)));
        metrics.push(("pg", false, Box::new(|e| e.pg)));
        metrics.push(("io", false, Box::new(|e| e.io)));
    }
    for (i, (label, absolute, pick)) in metrics.iter().enumerate() {
        if 2 * i + 1 >= rows.saturating_sub(1) {
            break;
        }
        // The label row (dim), then the strip row.
        let mut label_line = Line::new();
        label_line.push_str(label, st.dim);
        grid.put_line(2 * i + 1, left + 1, &label_line);
        let strip = history.strip(|e| pick(e), *absolute, strip_width);
        let mut strip_line = Line::new();
        for glyph in strip {
            strip_line.push(glyph, 0);
        }
        grid.put_line(2 * i + 2, left + 1, &strip_line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(cpu: f64, pg: f64) -> Entry {
        Entry {
            cpu,
            mem: 41.0,
            swap: 0.0,
            pg,
            io: 0.0,
        }
    }

    /// The ring slides its oldest out past 64 and answers the
    /// window oldest-first.
    #[test]
    fn the_ring_slides_and_orders() {
        let mut h = SpireHistory::new();
        for i in 0..70 {
            h.push(entry(i as f64, 0.0));
        }
        let ticks = h.ordered();
        assert_eq!(ticks.len(), 64);
        assert_eq!(ticks[0].cpu, 6.0, "the oldest survivor is tick 6");
        assert_eq!(ticks[63].cpu, 69.0, "the newest is last");
    }

    /// The percent strips plot against 0..=100; the rate strips
    /// against the ring's own max (the relative-shape law).
    #[test]
    fn the_strip_scales_by_the_metric_kind() {
        let mut h = SpireHistory::new();
        for c in [10.0, 50.0, 90.0] {
            h.push(entry(c, 0.0));
        }
        let strip: String = h.strip(|e| e.cpu, true, 3).into_iter().collect();
        assert_eq!(
            strip, "\u{2581}\u{2586}\u{2588}",
            "absolute scale: {strip:?}"
        );
        let mut h = SpireHistory::new();
        for p in [100.0, 300.0, 900.0] {
            h.push(entry(0.0, p));
        }
        let strip: String = h.strip(|e| e.pg, false, 3).into_iter().collect();
        assert_eq!(
            strip, "\u{2581}\u{2584}\u{2588}",
            "900/300/100 against their own max: the 300 third fills: {strip:?}"
        );
    }

    /// The panel paints the divider and the labeled strips inside
    /// its bounds, and clips at a short body.
    #[test]
    fn the_panel_paints_inside_its_bounds() {
        let mut h = SpireHistory::new();
        for i in 0..10 {
            h.push(entry(i as f64 * 10.0, i as f64 * 100.0));
        }
        let mut grid = DiffGrid::new(24, 80);
        paint(&mut grid, 50, 22, 80, &h, &Styles::mono());
        let _ = grid.flush();
        let div = grid.painted_row(0).chars().nth(50).unwrap();
        assert_eq!(div, '\u{2502}', "the divider rides at column 50");
        let joined = (0..22).map(|r| grid.painted_row(r)).collect::<String>();
        assert!(joined.contains("cpu"), "{joined:?}");
        assert!(joined.contains("io"), "the full set rides: {joined:?}");
        // Nothing past the divider's column.
        for r in 0..22 {
            assert!(
                grid.painted_row(r).chars().count() <= 80,
                "row {r} overflows"
            );
        }
        // A short body clips: no panic, nothing out of bounds.
        let mut grid = DiffGrid::new(4, 80);
        paint(&mut grid, 50, 3, 80, &h, &Styles::mono());
        let _ = grid.flush();
    }
}
