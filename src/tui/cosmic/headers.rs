// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The per-framework header builders (the deep designs of
//! night-zyclanium-tui-2). One builder per locked framework, all
//! painting the SAME data:
//!
//!   oQs (hadal)     - two strata: the micro-block bar line (CPU
//!                     and MEM as 8-cell dbar gauges, swap, load,
//!                     runqueue) and the rates line (page, block,
//!                     loss, the schedstats verdict, the per-core
//!                     ribbon);
//!   spaceship (orrery) - four rows: two radial arc gauges (a
//!                     9-cell block silhouette each, filled from
//!                     the left in the accent), their labels, the
//!                     satellite line, and the per-core orbit
//!                     dots; below 24 columns the arcs degrade to
//!                     the compact text line (the resize law);
//!   focus (vellum)  - two rows: the masthead (the title left,
//!                     load and runqueue right-aligned) and the
//!                     hairline gauges (an 8-cell heavy-hairline
//!                     fill over the light baseline; no block
//!                     bars, the vellum charter);
//!   cyberblade (spire) - one line: the title, then the metrics
//!                     (the split body paints through the spire
//!                     panel);
//!   oQs-cosmic      - the luxury deck (cosmic.rs, the default):
//!                     the title with the uptime, the cpu line with
//!                     the thread count, the per-thread pipe grid,
//!                     the memory and swap decks in SI (used /
//!                     total, free, the share, the swap kinds), the
//!                     rates row - every row flush with the right
//!                     edge, the grid folding on a short terminal.
//!
//! Every builder owns its own budget and writes through the one
//! segment law (parts::Pen): a label, its gauge and its value
//! land together behind their separator, or not at all - a
//! segment that does not fit the terminal's width is dropped
//! whole, never overlapped, and no separator ever lands without
//! its value (night-caffeine-1). The heat law rides the values:
//! hot wears the accent, cool wears the dim step, warm stays
//! plain.
//!
//! --precision is every builder's lane, in one language
//! (night-caffeine-1): the gauges speak `gauge_text` (the integer
//! percent by default; the one-decimal share and the SI byte pair
//! on the byte gauges under precision), the rates name their tick
//! window (parts::rate_pieces). A head that ignored the flag would
//! be a silent no-op - the honesty law forbids it.

use super::super::line::{Line, text_width};
use super::super::stats::{HostStats, TickStats};
use super::Styles;
use crate::theme::colors::{HEAT_HOT_CPU, HEAT_HOT_MEM, heat};

mod cosmic;
mod parts;

use cosmic::cosmic;
use parts::{
    Pen, Piece, bar_runs, core_ribbon, gauge_text, heat_style, micro_bar_runs, push_metric_line,
    rate_pieces,
};

/// The metrics one header names (the dispatch per framework).
/// `rows` is the terminal's row count: the cosmic deck's height
/// law reads it (the other builders are width-only).
#[allow(clippy::too_many_arguments)]
pub fn header_lines(
    framework: &str,
    title: &str,
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    rows: usize,
    st: &Styles,
    precision: bool,
) -> Vec<Line> {
    match framework {
        "oQs" => hadal(title, host, ticks, interval_secs, cols, st, precision),
        "spaceship" => orrery(host, ticks, interval_secs, cols, st, precision),
        "focus" => vellum(title, host, ticks, interval_secs, cols, st, precision),
        "oQs-cosmic" => cosmic(title, host, ticks, interval_secs, cols, rows, st, precision),
        _ => spire(title, host, ticks, interval_secs, cols, st, precision),
    }
}

// ── oQs (hadal): the two strata ─────────────────────────────────

/// The middot pen: hadal's and vellum's segments join behind it.
fn dot_pen(cols: usize, st: &Styles, precision: bool) -> Pen<'static> {
    Pen {
        budget: cols,
        sep: " · ",
        sep_style: st.dim,
        precision,
    }
}

/// The pipe pen: the generic metric run's segments join behind
/// it (the fallback shapes, the spire, the orrery's satellites).
fn pipe_pen(budget: usize, st: &Styles, precision: bool) -> Pen<'static> {
    Pen {
        budget,
        sep: " | ",
        sep_style: st.dim,
        precision,
    }
}

/// A hot loss certificate wears the accent (the honesty line's
/// own law, on the rates pieces).
fn stain_loss(pieces: &mut [Piece], ticks: &TickStats, st: &Styles) {
    if ticks.drop + ticks.evict + ticks.overflow > 0
        && let Some(loss) = pieces.last_mut()
    {
        loss.style = st.accent;
    }
}

/// One micro-block gauge (CPU, MEM) as a segment: the dim label,
/// the 8-cell bar, the share in its heat - or the honest dash
/// glued to the label when the read never answered. Lands whole
/// behind the pen's separator or not at all.
fn micro_gauge(
    line: &mut Line,
    pen: &Pen,
    label: &str,
    pct: Option<f64>,
    bytes: Option<(u64, u64)>,
    hot: f64,
    st: &Styles,
) {
    match pct {
        Some(p) => {
            let (fill, rest) = micro_bar_runs(p);
            let value = format!(" {}", gauge_text(p, bytes, pen.precision));
            pen.push(
                line,
                &[
                    (label, st.dim),
                    (fill, st.accent),
                    (rest, st.dim),
                    (value.as_str(), heat_style(heat(p, hot), st)),
                ],
            );
        }
        None => {
            let dash = format!("{label}-");
            pen.push(line, &[(dash.as_str(), st.dim)]);
        }
    }
}

fn hadal(
    title: &str,
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
) -> Vec<Line> {
    let pen = dot_pen(cols, st, precision);
    // Stratum 1: the name, then CPU and MEM micro-bars, swap,
    // load, runqueue - every segment whole behind its middot (a
    // label never rides without its value). The name rides the
    // head so the screen always names itself (the identity
    // contract).
    let mut first = Line::new();
    first.push_str(title, st.dim);
    micro_gauge(
        &mut first,
        &pen,
        "CPU ",
        host.cpu_pct,
        None,
        HEAT_HOT_CPU,
        st,
    );
    micro_gauge(
        &mut first,
        &pen,
        "MEM ",
        host.mem_pct,
        host.mem_bytes,
        HEAT_HOT_MEM,
        st,
    );
    // The swap gauge: the share (or the byte pair under
    // --precision), the honest dash glued to the label on a host
    // with no swap - the read never answered, the segment still
    // names the gauge.
    let swap = match host.swap_pct {
        Some(p) => (
            gauge_text(p, host.swap_bytes, precision),
            heat_style(heat(p, HEAT_HOT_MEM), st),
        ),
        None => ("-".to_string(), st.dim),
    };
    pen.push(&mut first, &[("swap ", st.dim), (swap.0.as_str(), swap.1)]);
    if let (Some(l1), Some(l5), Some(l15)) = (host.load1, host.load5, host.load15) {
        let loads = format!("{l1:.2} {l5:.2} {l15:.2}");
        pen.push(&mut first, &[("load ", st.dim), (loads.as_str(), 0)]);
    }
    if let Some((running, total)) = host.runqueue {
        let rq = format!("{running}/{total}");
        pen.push(&mut first, &[("rq ", st.dim), (rq.as_str(), 0)]);
    }

    // Stratum 2: the rates, the loss certificate, the verdict,
    // the per-core ribbon.
    let mut second = Line::new();
    let mut pieces = rate_pieces(ticks, interval_secs, precision);
    stain_loss(&mut pieces, ticks, st);
    pen.push_pieces(&mut second, pieces);
    if host.knob != crate::tui::stats::Knob::On {
        pen.push(&mut second, &[(host.knob.verdict(), st.accent)]);
    }
    if let Some(ribbon) = core_ribbon(host, st) {
        pen.push(&mut second, &[(ribbon.text.as_str(), ribbon.style)]);
    }

    vec![first.truncate_cells(cols), second.truncate_cells(cols)]
}

// ── spaceship (orrery): the arcs, the labels, the satellites ────

/// One arc gauge: a 9-cell block silhouette (the semicircle's
/// heights), filled from the left in the accent, the empty tail
/// in the dim step. Static per tick - the orrery does not
/// animate.
fn arc_gauge(line: &mut Line, pct: f64, st: &Styles) {
    const ARC: [char; 9] = [
        '\u{2581}', '\u{2583}', '\u{2585}', '\u{2587}', '\u{2588}', '\u{2587}', '\u{2585}',
        '\u{2583}', '\u{2581}',
    ];
    let filled = (pct / 100.0 * 9.0).round().clamp(0.0, 9.0) as usize;
    for (i, glyph) in ARC.iter().enumerate() {
        line.push(*glyph, if i < filled { st.accent } else { st.dim });
    }
}

fn orrery(
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
) -> Vec<Line> {
    // The arcs degrade below 24 columns: two 9-cell gauges plus
    // their labels cannot share one row with honesty.
    if cols < 24 {
        let mut line = Line::new();
        push_metric_line(
            &mut line,
            host,
            ticks,
            interval_secs,
            &pipe_pen(cols, st, precision),
            st,
        );
        return vec![line];
    }
    // Row 1: the two arcs, a three-cell gap between.
    let mut arcs = Line::new();
    arc_gauge(&mut arcs, host.cpu_pct.unwrap_or(0.0), st);
    for _ in 0..3 {
        arcs.push(' ', 0);
    }
    arc_gauge(&mut arcs, host.mem_pct.unwrap_or(0.0), st);
    // Row 2: the labels under the arcs (the one-decimal shares
    // under --precision - the lane every builder speaks).
    let mut labels = Line::new();
    let cpu = match host.cpu_pct {
        Some(p) => format!("cpu {}", gauge_text(p, None, precision)),
        None => "cpu -".to_string(),
    };
    labels.push_str(
        &cpu,
        heat_style(heat(host.cpu_pct.unwrap_or(0.0), HEAT_HOT_CPU), st),
    );
    for _ in 0..(12usize.saturating_sub(text_width(&cpu))) {
        labels.push(' ', 0);
    }
    let mem = match host.mem_pct {
        Some(p) => format!("mem {}", gauge_text(p, None, precision)),
        None => "mem -".to_string(),
    };
    labels.push_str(
        &mem,
        heat_style(heat(host.mem_pct.unwrap_or(0.0), HEAT_HOT_MEM), st),
    );
    // Row 3: the satellites (load, runqueue, rates, loss).
    let mut satellites = Line::new();
    push_metric_line(
        &mut satellites,
        host,
        ticks,
        interval_secs,
        &pipe_pen(cols, st, precision),
        st,
    );
    // Row 4: the per-core orbit dots (one dot per core, the heat
    // law its fill), collapsing past 64 cores.
    let pen = dot_pen(cols, st, precision);
    let mut orbits = Line::new();
    let cores = host.per_core.len();
    if cores > 0 && cores <= 64 {
        pen.push(&mut orbits, &[("cores ", st.dim)]);
        for pct in &host.per_core {
            let glyph = match *pct {
                p if p >= 50.0 => '\u{25cf}',
                p if p >= 15.0 => '\u{25c9}',
                _ => '\u{00b7}',
            };
            let style = heat_style(heat(*pct, HEAT_HOT_CPU), st);
            orbits.push(glyph, style);
        }
    } else if cores > 64 {
        let hot = host.per_core.iter().filter(|p| **p >= 50.0).count();
        let label = format!("cores hot {hot}/{cores} ");
        let (fill, rest) = micro_bar_runs(hot as f64 / cores as f64 * 100.0);
        pen.push(
            &mut orbits,
            &[(label.as_str(), st.dim), (fill, st.accent), (rest, st.dim)],
        );
    }
    vec![
        arcs.truncate_cells(cols),
        labels.truncate_cells(cols),
        satellites.truncate_cells(cols),
        orbits.truncate_cells(cols),
    ]
}

// ── focus (vellum): the masthead and the hairline gauges ────────

/// One hairline gauge (cpu, mem, swap): the dim label, the 8-cell
/// heavy-hairline fill over the light baseline, the value in its
/// heat - or the honest dash glued to the label when the read
/// never answered. Lands whole behind the pen's separator or not
/// at all. No block bars (the vellum charter).
fn hairline(
    gauges: &mut Line,
    pen: &Pen,
    label: &str,
    pct: Option<f64>,
    bytes: Option<(u64, u64)>,
    hot: f64,
    st: &Styles,
) {
    const HAIR_FILLED: &str = "\u{2501}\u{2501}\u{2501}\u{2501}\u{2501}\u{2501}\u{2501}\u{2501}";
    const HAIR_EMPTY: &str = "\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}";
    match pct {
        Some(p) => {
            let (fill, base) = bar_runs(p, HAIR_FILLED, HAIR_EMPTY);
            let value = format!(" {}", gauge_text(p, bytes, pen.precision));
            pen.push(
                gauges,
                &[
                    (label, st.dim),
                    (fill, st.accent),
                    (base, st.dim),
                    (value.as_str(), heat_style(heat(p, hot), st)),
                ],
            );
        }
        None => {
            let dash = format!("{label}-");
            pen.push(gauges, &[(dash.as_str(), st.dim)]);
        }
    }
}

fn vellum(
    title: &str,
    host: &HostStats,
    _ticks: &TickStats,
    _interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
) -> Vec<Line> {
    // The masthead: the title left, load and runqueue right.
    let mut masthead = Line::new();
    masthead.push_str(title, st.accent);
    let mut right = Line::new();
    if let (Some(l1), Some(l5), Some(l15)) = (host.load1, host.load5, host.load15) {
        right.push_str(&format!("{l1:.2} {l5:.2} {l15:.2}"), 0);
    }
    if let Some((running, total)) = host.runqueue {
        right.push_str(&format!("  rq {running}/{total}"), st.dim);
    }
    if masthead.width() + right.width() + 2 <= cols {
        masthead.pad_to(cols - right.width(), st.dim);
        for &(ch, style) in right.cells() {
            masthead.push_raw(ch, style);
        }
    }
    // The hairline gauges: an 8-cell heavy-hairline fill over the
    // light baseline, each one whole. The value under --precision:
    // the one-decimal share, and on the byte gauges the SI byte
    // pair (the same exact counters every other framework's
    // precision lane carries).
    let pen = dot_pen(cols, st, precision);
    let mut gauges = Line::new();
    hairline(
        &mut gauges,
        &pen,
        "cpu ",
        host.cpu_pct,
        None,
        HEAT_HOT_CPU,
        st,
    );
    hairline(
        &mut gauges,
        &pen,
        "mem ",
        host.mem_pct,
        host.mem_bytes,
        HEAT_HOT_MEM,
        st,
    );
    // The swap hairline rides on every host: the share (the byte
    // pair under --precision), or the honest dash on a host with no
    // swap - the same law the hadal gauge speaks.
    hairline(
        &mut gauges,
        &pen,
        "swap ",
        host.swap_pct,
        host.swap_bytes,
        HEAT_HOT_MEM,
        st,
    );
    vec![masthead.truncate_cells(cols), gauges.truncate_cells(cols)]
}

// ── cyberblade (spire): the one-line header over the split body ─

fn spire(
    title: &str,
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
) -> Vec<Line> {
    let mut line = Line::new();
    line.push_str(title, st.accent);
    push_metric_line(
        &mut line,
        host,
        ticks,
        interval_secs,
        &pipe_pen(cols, st, precision),
        st,
    );
    vec![line.truncate_cells(cols)]
}

#[cfg(test)]
mod tests;
