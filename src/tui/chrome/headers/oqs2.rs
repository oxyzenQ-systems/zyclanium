// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The oQs-2 header (the tubruk gauge stack, night-kafe-1): the
//! owner's btop-style dashboard head. Per-core pipe gauges pack
//! the top in columns (filled pipes in the core's own heat, empty
//! cells as dim dots), the mem/swap bars and the three-line info
//! band (tasks, load average, uptime) ride under the grid, the
//! tap's rates close the band. The body below stays the oQs
//! hadal tree - only the head differs (the session paints both).
//!
//! The ladder (every step honest, nothing overlapped):
//!   - under 24 columns the stack degrades to the shared compact
//!     metric line (the resize law, the orrery's precedent);
//!   - an empty per-core sample (the first frames: no interval
//!     yet) renders the honest `cores -` dash, never a fabricated
//!     zero grid;
//!   - the grid packs up to four cores per column (btop's column
//!     law), the column count capped by the terminal's width;
//!     past eight core rows it collapses to the count + hottest +
//!     the average micro-bar (the 32-core law the hadal ribbon
//!     carries - a grid that eats the screen is noise, not data);
//!   - the info band rides beside the bars while the width
//!     carries both (right-anchored, btop's shape); under that
//!     the band stacks under the bars whole - a value is never
//!     truncated to squeeze beside another.

use super::Styles;
use super::parts::{
    Piece, gauge_text, heat_style, micro_bar, push_metric_line, push_piece, rate_pieces,
};
use crate::theme::colors::{HEAT_HOT_CPU, HEAT_HOT_MEM, heat};
use crate::tui::line::{Line, text_width};
use crate::tui::stats::{HostStats, TickStats};

/// The core gauge's width: six pipes.
const CORE_GAUGE: usize = 6;
/// One core cell: " 12" + "[" + gauge + "] " + " 10.2%" = 18 cells.
const CORE_CELL: usize = 18;
/// The gap between the grid's columns.
const CORE_GAP: usize = 2;
/// The most core rows the grid paints before collapsing (the
/// 32-core law: a taller grid is a screen-eater, not a gauge).
const CORE_ROWS_MAX: usize = 8;
/// The bar gauges' width floor and ceiling.
const BAR_MIN: usize = 6;
const BAR_MAX: usize = 16;

/// The tubruk head: the core grid, then the band.
pub(super) fn tubruk(
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
) -> Vec<Line> {
    if cols < 24 {
        // The resize law: the stack's shapes cannot fit a narrow
        // window - the shared compact metric line answers.
        let mut line = Line::new();
        push_metric_line(&mut line, host, ticks, interval_secs, cols, st, precision);
        return vec![line];
    }
    let mut lines = core_grid(host, cols, st, precision);
    band(host, ticks, interval_secs, cols, st, precision, &mut lines);
    lines
}

/// The per-core gauge grid (column-major, btop's shape: core i at
/// column i / rows, row i % rows).
fn core_grid(host: &HostStats, cols: usize, st: &Styles, precision: bool) -> Vec<Line> {
    let cores = &host.per_core;
    if cores.is_empty() {
        // The first sample carries no interval: the honest dash.
        let mut line = Line::new();
        line.push_str("cores -", st.dim);
        return vec![line];
    }
    let width_cols = (cols / (CORE_CELL + CORE_GAP)).max(1);
    let wanted = cores.len().div_ceil(4);
    let columns = wanted.min(width_cols);
    let rows = cores.len().div_ceil(columns);
    if rows > CORE_ROWS_MAX {
        return vec![collapsed_core_summary(cores, st)];
    }
    let mut out = Vec::with_capacity(rows);
    for r in 0..rows {
        let mut line = Line::new();
        for c in 0..columns {
            let idx = c * rows + r;
            if idx >= cores.len() {
                break;
            }
            core_cell(idx, cores[idx], st, precision, &mut line);
            if c + 1 < columns {
                line.push_str("  ", st.dim);
            }
        }
        out.push(line.truncate_cells(cols));
    }
    out
}

/// One core cell: the number (width 3), the bracketed pipe gauge,
/// the right-aligned percent (one decimal under --precision).
fn core_cell(idx: usize, pct: f64, st: &Styles, precision: bool, line: &mut Line) {
    line.push_str(&format!("{idx:>3}"), st.dim);
    line.push('[', st.dim);
    let filled = (pct / 100.0 * CORE_GAUGE as f64)
        .round()
        .clamp(0.0, CORE_GAUGE as f64) as usize;
    let hot = heat_style(heat(pct, HEAT_HOT_CPU), st);
    for _ in 0..filled {
        line.push('|', hot);
    }
    for _ in 0..CORE_GAUGE - filled {
        line.push('\u{b7}', st.dim);
    }
    line.push_str("] ", st.dim);
    let pct_text = if precision {
        format!("{pct:>5.1}%")
    } else {
        format!("{pct:>5.0}%")
    };
    line.push_str(&pct_text, 0);
}

/// The honest collapse past the row cap: the count, the hottest
/// core, the average as the hadal micro-bar.
fn collapsed_core_summary(cores: &[f64], st: &Styles) -> Line {
    let hottest = cores.iter().copied().fold(0.0_f64, f64::max);
    let avg = cores.iter().sum::<f64>() / cores.len() as f64;
    let mut line = Line::new();
    line.push_str(&format!("cores {} ", cores.len()), st.dim);
    line.push_str(
        &format!("hot {hottest:.0}% "),
        heat_style(heat(hottest, HEAT_HOT_CPU), st),
    );
    micro_bar(&mut line, avg, st);
    line
}

/// The band under the grid: the bars and the info lines, beside
/// each other while the width carries both, stacked otherwise.
fn band(
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
    lines: &mut Vec<Line>,
) {
    let tasks = match host.runqueue {
        Some((running, total)) => format!("Tasks: {total}, {running} running"),
        None => "Tasks: -".to_string(),
    };
    let load = match (host.load1, host.load5, host.load15) {
        (Some(l1), Some(l5), Some(l15)) => format!("Load average: {l1:.2} {l5:.2} {l15:.2}"),
        _ => "Load average: -".to_string(),
    };
    let uptime = format!(
        "Uptime: {}",
        match host.uptime_secs {
            Some(secs) => fmt_uptime(secs),
            None => "-".to_string(),
        }
    );
    let mem_val = gauge_value(host.mem_pct, host.mem_bytes, precision);
    let swp_val = gauge_value(host.swap_pct, host.swap_bytes, precision);
    let val_w = text_width(&mem_val).max(text_width(&swp_val));
    let info_w = text_width(&tasks)
        .max(text_width(&load))
        .max(text_width(&uptime));
    // The bar line is 6 cells (label + brackets + gap) plus the
    // value and the gauge; beside-shape needs those plus the gap
    // and the band's widest line, with the gauge at its floor.
    let side_by_side = cols >= 14 + val_w + info_w;
    let gauge = if side_by_side {
        (cols - 14 - val_w - info_w).min(BAR_MAX)
    } else {
        cols.saturating_sub(8 + val_w).clamp(BAR_MIN, BAR_MAX)
    };
    // Row 1: the mem bar, the tasks line beside it; row 2: the
    // swap bar, the load line beside it; row 3: the rates with
    // the uptime anchored right (btop's band shape).
    bar_line(host.mem_pct, "Mem", gauge, &mem_val, st, lines);
    if side_by_side {
        beside(lines, &tasks, cols, st);
        bar_line(host.swap_pct, "Swp", gauge, &swp_val, st, lines);
        beside(lines, &load, cols, st);
        rates_line(
            host,
            ticks,
            interval_secs,
            cols,
            st,
            precision,
            &uptime,
            lines,
        );
    } else {
        bar_line(host.swap_pct, "Swp", gauge, &swp_val, st, lines);
        rates_line(host, ticks, interval_secs, cols, st, precision, "", lines);
        lines.push(plain_line(&tasks, st, cols));
        lines.push(plain_line(&load, st, cols));
        lines.push(plain_line(&uptime, st, cols));
    }
}

/// One bar row: the label, the bracketed pipe gauge (filled in the
/// value's heat, empty cells as dim dots), the value. Bytes ride
/// under --precision, the percent otherwise, the dash when the
/// read never answered - never a fabricated 0.
fn bar_line(
    pct: Option<f64>,
    label: &str,
    gauge: usize,
    value: &str,
    st: &Styles,
    lines: &mut Vec<Line>,
) {
    let mut line = Line::new();
    line.push_str(label, st.dim);
    line.push('[', st.dim);
    let filled = pct
        .map(|p| (p / 100.0 * gauge as f64).round().clamp(0.0, gauge as f64) as usize)
        .unwrap_or(0);
    let hot = heat_style(heat(pct.unwrap_or(0.0), HEAT_HOT_MEM), st);
    for _ in 0..filled {
        line.push('|', hot);
    }
    for _ in 0..gauge - filled {
        line.push('\u{b7}', st.dim);
    }
    line.push_str("] ", st.dim);
    line.push_str(value, hot);
    lines.push(line);
}

/// The value a bar carries: the shared gauge text (the integer
/// percent; under --precision the SI byte pair, or the one-decimal
/// share without a byte read), the honest dash without a read - a
/// host with no swap shows no fabricated 0B/0B, whatever the lane.
fn gauge_value(pct: Option<f64>, bytes: Option<(u64, u64)>, precision: bool) -> String {
    match pct {
        Some(p) => gauge_text(p, bytes, precision),
        None => "-".to_string(),
    }
}

/// The info text beside a bar: the bar's own row (the last
/// pushed line) padded out, the info right-anchored on the
/// terminal's edge - the label dim, the value plain.
fn beside(lines: &mut [Line], info: &str, cols: usize, st: &Styles) {
    if let Some(last) = lines.last_mut() {
        let w = text_width(info);
        last.pad_to(cols - w, st.dim);
        push_labelled(last, info, st);
    }
}

/// Push "Label: value" with the label in the dim step and the
/// value plain (the band's one style law, both shapes).
fn push_labelled(line: &mut Line, info: &str, st: &Styles) {
    if let Some((label, value)) = info.split_once(": ") {
        line.push_str(&format!("{label}: "), st.dim);
        line.push_str(value, 0);
    } else {
        line.push_str(info, 0);
    }
}

/// A plain left-packed info line (the stacked shape), clipped to
/// the terminal's width (a long uptime never overflows).
fn plain_line(info: &str, st: &Styles, cols: usize) -> Line {
    let mut line = Line::new();
    push_labelled(&mut line, info, st);
    line.truncate_cells(cols)
}

/// The rates row: the tap's counters (page, block-io, the loss
/// certificate, the schedstats verdict when the knob is off),
/// the uptime anchored right when the shape is the beside one.
#[allow(clippy::too_many_arguments)]
fn rates_line(
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
    uptime: &str,
    lines: &mut Vec<Line>,
) {
    let mut line = Line::new();
    // The uptime keeps its whole width at the right edge; the
    // rates drop whole pieces that do not fit the rest.
    let budget = cols.saturating_sub(text_width(uptime)).saturating_sub(2);
    for (i, piece) in rate_pieces(ticks, interval_secs, precision)
        .into_iter()
        .enumerate()
    {
        if i > 0 {
            let sep = Piece {
                text: " · ".to_string(),
                style: st.dim,
            };
            let _ = push_piece(&mut line, &sep, budget);
        }
        let styled = Piece {
            style: if piece.text.starts_with("loss")
                && ticks.drop + ticks.evict + ticks.overflow > 0
            {
                st.accent
            } else {
                piece.style
            },
            ..piece
        };
        let _ = push_piece(&mut line, &styled, budget);
    }
    if host.knob != crate::tui::stats::Knob::On {
        let sep = Piece {
            text: " · ".to_string(),
            style: st.dim,
        };
        let verdict = Piece {
            text: host.knob.verdict().to_string(),
            style: st.accent,
        };
        // The separator rides only when the verdict behind it
        // fits too: an orphan middot is noise, not data.
        if line.width() + text_width(&sep.text) + text_width(&verdict.text) <= budget {
            let _ = push_piece(&mut line, &sep, budget);
            let _ = push_piece(&mut line, &verdict, budget);
        }
    }
    if !uptime.is_empty() {
        // The anchor on the same row (the beside shape's law): the
        // pieces left, the uptime flush against the right edge.
        line.pad_to(cols - text_width(uptime), st.dim);
        push_labelled(&mut line, uptime, st);
    }
    lines.push(line.truncate_cells(cols));
}

/// The uptime as btop writes it: "2 days, 07:36:34"; under a day
/// the clock alone ("07:36:34").
fn fmt_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    if days > 0 {
        let unit = if days == 1 { "day" } else { "days" };
        format!("{days} {unit}, {h:02}:{m:02}:{s:02}")
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}
