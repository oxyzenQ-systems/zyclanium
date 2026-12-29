// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The oQs-cosmic header (night-cybermaster-1): the owner's
//! luxury deck - the host's whole truth in one glance, every size
//! in SI. It replaced the oQs-2 gauge stack; the body below stays
//! the oQs hadal tree (only the head differs). The rows:
//!   - the title line, the uptime anchored on its right edge
//!     (when the width carries both; else the uptime rides its
//!     own stacked line under the rates - never a clipped clock);
//!   - the memory deck: `Mem` used / total, the free remainder,
//!     the share, the bar in the share's heat;
//!   - the swap deck: the same shape, plus the backing kinds the
//!     kernel reports (/proc/swaps, re-read every tick: zram,
//!     partition, file) - a host without swap wears the honest
//!     dash, never a fabricated 0B / 0B;
//!   - the cpu line: the busy share, the thread count the kernel
//!     reports, the load trio, the runqueue pair;
//!   - the thread grid: one pipe gauge per logical CPU in the
//!     core's own heat, columns of four (htop's shape), collapsing
//!     past eight core rows to the count, the hottest and the
//!     average bar (a grid that eats the screen is noise, not
//!     data);
//!   - the rates row: the block-io and page-alloc rates, the loss
//!     certificate, the schedstats verdict when the knob is off.
//!
//! The ladder (every step honest, nothing overlapped):
//!   - under 24 columns the deck degrades to the shared compact
//!     metric line (the resize law, the orrery's precedent);
//!   - a deck row drops its swap kinds first, then the free
//!     remainder, then shrinks its bar to the floor, and only
//!     then falls back to the bare used / total pair - a value is
//!     never truncated to squeeze beside another;
//!   - an empty per-thread sample (the first frames: no interval
//!     yet) renders the honest `threads -` dash, never a
//!     fabricated zero grid.

use super::Styles;
use super::parts::{Pen, gauge_text, heat_style, micro_bar, push_metric_line, rate_pieces};
use crate::theme::colors::{HEAT_HOT_CPU, HEAT_HOT_MEM, heat};
use crate::tui::line::{Line, text_width};
use crate::tui::stats::{HostStats, SwapKind, TickStats};
use crate::util::fmt_si_bytes;

/// One thread cell's pipe gauge: six pipes.
const CORE_GAUGE: usize = 6;
/// One thread cell: " 12" + "[" + gauge + "] " + " 10.2%" = 18 cells.
const CORE_CELL: usize = 18;
/// The gap between the grid's columns.
const CORE_GAP: usize = 2;
/// The most thread rows the grid paints before collapsing.
const CORE_ROWS_MAX: usize = 8;
/// The deck bars' width floor and ceiling.
const BAR_MIN: usize = 6;
const BAR_MAX: usize = 16;
/// The deck label column: "Mem  " / "Swap ".
const DECK_LABEL: usize = 5;

/// The cosmic head: the title, the two decks, the cpu line, the
/// thread grid, the rates.
pub(super) fn cosmic(
    title: &str,
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
) -> Vec<Line> {
    if cols < 24 {
        // The resize law: the deck's shapes cannot fit a narrow
        // window - the shared compact metric line answers.
        let mut line = Line::new();
        push_metric_line(
            &mut line,
            host,
            ticks,
            interval_secs,
            &Pen {
                budget: cols,
                sep: " | ",
                sep_style: st.dim,
                precision,
            },
            st,
        );
        return vec![line];
    }
    let uptime = host
        .uptime_secs
        .map(fmt_uptime)
        .unwrap_or_else(|| "-".to_string());
    let (title_row, uptime_anchored) = title_line(title, &uptime, cols, st);
    let mut lines = vec![title_row];
    deck_line(
        host.mem_pct,
        host.mem_bytes,
        "Mem",
        &[],
        cols,
        st,
        precision,
        &mut lines,
    );
    deck_line(
        host.swap_pct,
        host.swap_bytes,
        "Swap",
        &host.swap_kinds,
        cols,
        st,
        precision,
        &mut lines,
    );
    cpu_line(host, cols, st, precision, &mut lines);
    lines.extend(thread_grid(host, cols, st, precision));
    rates_line(host, ticks, interval_secs, cols, st, precision, &mut lines);
    if !uptime_anchored {
        // Neither row could carry the uptime whole: it rides its
        // own stacked line, never a clipped clock.
        lines.push(plain_line(&format!("up {uptime}"), st, cols));
    }
    lines
}

/// The title row: the name (dim) on the left, the uptime on the
/// right edge when the width carries both ("up 2 days, 07:36:34").
/// Answers whether the uptime landed here (else the rates row or
/// the stacked line carries it).
fn title_line(title: &str, uptime: &str, cols: usize, st: &Styles) -> (Line, bool) {
    let mut line = Line::new();
    line.push_str(title, st.dim);
    let up = format!("up {uptime}");
    if line.width() + text_width(&up) + 2 <= cols {
        line.pad_to(cols - text_width(&up), st.dim);
        push_labelled(&mut line, &up, st);
        return (line, true);
    }
    (line, false)
}

/// One deck row (memory, swap): the dim label, the bracketed pipe
/// gauge in the value's heat, used / total in SI, the free
/// remainder, the share, the swap kinds. Whole segments drop in
/// the ladder's order before any value is truncated; a read that
/// never answered wears the honest dash glued to the label.
#[allow(clippy::too_many_arguments)]
fn deck_line(
    pct: Option<f64>,
    bytes: Option<(u64, u64)>,
    label: &str,
    kinds: &[SwapKind],
    cols: usize,
    st: &Styles,
    precision: bool,
    lines: &mut Vec<Line>,
) {
    let Some((p, (used, total))) = pct.zip(bytes.filter(|(_, total)| *total > 0)) else {
        let mut line = Line::new();
        line.push_str(&format!("{label} -"), st.dim);
        lines.push(line);
        return;
    };
    let pair = format!("{}/{}", fmt_si_bytes(used), fmt_si_bytes(total));
    let free = format!(" free {}", fmt_si_bytes(total - used));
    let share = format!("  {}", gauge_text(p, None, precision));
    let kinds_text = if kinds.is_empty() {
        String::new()
    } else {
        format!(
            " {}",
            kinds
                .iter()
                .map(|k| k.label())
                .collect::<Vec<_>>()
                .join("+")
        )
    };
    // The ladder: kinds, then the free remainder, then the bar's
    // width down to its floor; the pair and the share always ride.
    // The row's fixed cells: the label, the bracket pair, the gap
    // after it, the pair and the share.
    let fixed = DECK_LABEL + 3 + text_width(&pair) + text_width(&share);
    let (gauge, free, kinds_text) =
        if fixed + text_width(&free) + text_width(&kinds_text) + BAR_MAX <= cols {
            (BAR_MAX, Some(free), Some(kinds_text))
        } else if fixed + text_width(&free) + BAR_MAX <= cols {
            (BAR_MAX, Some(free), None)
        } else {
            let room = cols.saturating_sub(fixed).clamp(BAR_MIN, BAR_MAX);
            if fixed + room <= cols {
                (room, None, None)
            } else {
                // The narrowest honest shape: the bare pair.
                let mut line = Line::new();
                line.push_str(&format!("{label:<width$} ", width = DECK_LABEL - 1), st.dim);
                line.push_str(&pair, heat_style(heat(p, HEAT_HOT_MEM), st));
                lines.push(line.truncate_cells(cols));
                return;
            }
        };
    let hot = heat_style(heat(p, HEAT_HOT_MEM), st);
    let mut line = Line::new();
    line.push_str(&format!("{label:<width$} ", width = DECK_LABEL - 1), st.dim);
    line.push('[', st.dim);
    let filled = (p / 100.0 * gauge as f64).round().clamp(0.0, gauge as f64) as usize;
    for _ in 0..filled {
        line.push('|', hot);
    }
    for _ in 0..gauge - filled {
        line.push('\u{b7}', st.dim);
    }
    line.push_str("] ", st.dim);
    line.push_str(&pair, hot);
    if let Some(free) = free {
        line.push_str(&free, st.dim);
    }
    line.push_str(&share, hot);
    if let Some(kinds) = kinds_text {
        line.push_str(&kinds, st.dim);
    }
    lines.push(line);
}

/// The cpu line: the busy share in its heat, the thread count the
/// kernel reports, the load trio, the runqueue pair - every
/// segment whole behind its middot or not at all.
fn cpu_line(host: &HostStats, cols: usize, st: &Styles, precision: bool, lines: &mut Vec<Line>) {
    let pen = Pen {
        budget: cols,
        sep: " · ",
        sep_style: st.dim,
        precision,
    };
    let mut line = Line::new();
    let cpu = match host.cpu_pct {
        Some(p) => format!("cpu {}", gauge_text(p, None, precision)),
        None => "cpu -".to_string(),
    };
    pen.push(
        &mut line,
        &[(
            cpu.as_str(),
            heat_style(heat(host.cpu_pct.unwrap_or(0.0), HEAT_HOT_CPU), st),
        )],
    );
    if host.cores > 0 {
        let threads = host.cores.to_string();
        pen.push(&mut line, &[("threads ", st.dim), (threads.as_str(), 0)]);
    }
    if let (Some(l1), Some(l5), Some(l15)) = (host.load1, host.load5, host.load15) {
        let loads = format!("{l1:.2} {l5:.2} {l15:.2}");
        pen.push(&mut line, &[("load ", st.dim), (loads.as_str(), 0)]);
    }
    if let Some((running, total)) = host.runqueue {
        let rq = format!("{running}/{total}");
        pen.push(&mut line, &[("rq ", st.dim), (rq.as_str(), 0)]);
    }
    lines.push(line);
}

/// The per-thread gauge grid (column-major, htop's shape: thread
/// i at column i / rows, row i % rows); the honest collapse past
/// the row cap; the honest dash before the first interval.
fn thread_grid(host: &HostStats, cols: usize, st: &Styles, precision: bool) -> Vec<Line> {
    let cores = &host.per_core;
    if cores.is_empty() {
        let mut line = Line::new();
        line.push_str("threads -", st.dim);
        return vec![line];
    }
    let width_cols = (cols / (CORE_CELL + CORE_GAP)).max(1);
    let wanted = cores.len().div_ceil(4);
    let columns = wanted.min(width_cols);
    let rows = cores.len().div_ceil(columns);
    if rows > CORE_ROWS_MAX {
        return vec![collapsed_thread_summary(cores, st)];
    }
    let mut out = Vec::with_capacity(rows);
    for r in 0..rows {
        let mut line = Line::new();
        for c in 0..columns {
            let idx = c * rows + r;
            if idx >= cores.len() {
                break;
            }
            thread_cell(idx, cores[idx], st, precision, &mut line);
            if c + 1 < columns {
                line.push_str("  ", st.dim);
            }
        }
        out.push(line.truncate_cells(cols));
    }
    out
}

/// One thread cell: the number (width 3), the bracketed pipe gauge
/// in the thread's own heat, the right-aligned percent (one
/// decimal under --precision).
fn thread_cell(idx: usize, pct: f64, st: &Styles, precision: bool, line: &mut Line) {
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
    line.push_str(&pct_text, hot);
}

/// The honest collapse past the row cap: the count, the hottest
/// thread, the average as the hadal micro-bar.
fn collapsed_thread_summary(cores: &[f64], st: &Styles) -> Line {
    let hottest = cores.iter().copied().fold(0.0_f64, f64::max);
    let avg = cores.iter().sum::<f64>() / cores.len() as f64;
    let mut line = Line::new();
    line.push_str(&format!("threads {} ", cores.len()), st.dim);
    line.push_str(
        &format!("hot {hottest:.0}% "),
        heat_style(heat(hottest, HEAT_HOT_CPU), st),
    );
    micro_bar(&mut line, avg, st);
    line
}

/// The rates row: the oQs-ZADC's counters (page, block-io, the loss
/// certificate, the schedstats verdict when the knob is off), every
/// piece whole behind its middot.
fn rates_line(
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
    lines: &mut Vec<Line>,
) {
    let pen = Pen {
        budget: cols,
        sep: " · ",
        sep_style: st.dim,
        precision,
    };
    let mut line = Line::new();
    let mut pieces = rate_pieces(ticks, interval_secs, precision);
    if ticks.drop + ticks.evict + ticks.overflow > 0
        && let Some(loss) = pieces.last_mut()
    {
        loss.style = st.accent;
    }
    pen.push_pieces(&mut line, pieces);
    if host.knob != crate::tui::stats::Knob::On {
        pen.push(&mut line, &[(host.knob.verdict(), st.accent)]);
    }
    lines.push(line.truncate_cells(cols));
}

/// A plain left-packed line clipped to the terminal's width.
fn plain_line(text: &str, st: &Styles, cols: usize) -> Line {
    let mut line = Line::new();
    line.push_str(text, st.dim);
    line.truncate_cells(cols)
}

/// Push "label value" with the label in the dim step and the value
/// plain (the one style law of the anchored segments).
fn push_labelled(line: &mut Line, text: &str, st: &Styles) {
    if let Some((label, value)) = text.split_once(' ') {
        line.push_str(&format!("{label} "), st.dim);
        line.push_str(value, 0);
    } else {
        line.push_str(text, 0);
    }
}

/// The uptime clock: whole days and the clock over a day ("2 days,
/// 07:36:34"), the clock alone under a day ("07:36:34").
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
