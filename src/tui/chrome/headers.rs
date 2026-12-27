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
//!   oQs-2 (tubruk)  - the btop-style gauge stack (oqs2.rs): the
//!                     per-core pipe gauges in columns, the
//!                     mem/swap bars with the tasks/load/uptime
//!                     band, the rates row.
//!
//! Every builder owns its own budget: a segment that does not fit
//! the terminal's width is dropped whole, never overlapped. The
//! heat law rides the values: hot wears the accent, cool wears
//! the dim step, warm stays plain.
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

mod oqs2;
mod parts;

use oqs2::tubruk;
use parts::{
    Piece, core_ribbon, gauge_text, heat_style, micro_bar, push_metric_line, push_piece,
    rate_pieces,
};

/// The metrics one header names (the dispatch per framework).
#[allow(clippy::too_many_arguments)]
pub fn header_lines(
    framework: &str,
    title: &str,
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
) -> Vec<Line> {
    match framework {
        "oQs" => hadal(title, host, ticks, interval_secs, cols, st, precision),
        "spaceship" => orrery(host, ticks, interval_secs, cols, st, precision),
        "focus" => vellum(title, host, ticks, interval_secs, cols, st, precision),
        "oQs-2" => tubruk(host, ticks, interval_secs, cols, st, precision),
        _ => spire(title, host, ticks, interval_secs, cols, st, precision),
    }
}

// ── oQs (hadal): the two strata ─────────────────────────────────

fn hadal(
    title: &str,
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
) -> Vec<Line> {
    // Stratum 1: the name, then CPU and MEM micro-bars, swap,
    // load, runqueue. The name rides the head so the screen
    // always names itself (the identity contract), clipped first
    // when narrow.
    let mut first = Line::new();
    first.push_str(title, st.dim);
    {
        let sep = Piece {
            text: " · ".to_string(),
            style: st.dim,
        };
        let _ = push_piece(&mut first, &sep, cols);
    }
    // The gauges' values speak the shared precision language
    // (gauge_text): the integer percent, or under --precision the
    // one-decimal share and the SI byte pair on the byte gauges.
    let cpu_val = host
        .cpu_pct
        .map(|p| format!(" {}", gauge_text(p, None, precision)))
        .unwrap_or_else(|| " -".to_string());
    {
        let label = Piece {
            text: "CPU ".to_string(),
            style: st.dim,
        };
        let _ = push_piece(&mut first, &label, cols);
        if host.cpu_pct.is_some() {
            micro_bar(&mut first, host.cpu_pct.unwrap_or(0.0), st);
        }
        let value = Piece {
            text: cpu_val,
            style: heat_style(heat(host.cpu_pct.unwrap_or(0.0), HEAT_HOT_CPU), st),
        };
        let _ = push_piece(&mut first, &value, cols);
    }
    let mem_val = host
        .mem_pct
        .map(|p| format!(" {}", gauge_text(p, host.mem_bytes, precision)))
        .unwrap_or_else(|| " -".to_string());
    {
        let sep = Piece {
            text: " · ".to_string(),
            style: st.dim,
        };
        let label = Piece {
            text: "MEM ".to_string(),
            style: st.dim,
        };
        let _ = push_piece(&mut first, &sep, cols);
        let _ = push_piece(&mut first, &label, cols);
        if host.mem_pct.is_some() {
            micro_bar(&mut first, host.mem_pct.unwrap_or(0.0), st);
        }
        let value = Piece {
            text: mem_val,
            style: heat_style(heat(host.mem_pct.unwrap_or(0.0), HEAT_HOT_MEM), st),
        };
        let _ = push_piece(&mut first, &value, cols);
    }
    let swap_val = host
        .swap_pct
        .map(|p| gauge_text(p, host.swap_bytes, precision))
        .unwrap_or_else(|| "-".to_string());
    {
        let sep = Piece {
            text: " · swap ".to_string(),
            style: st.dim,
        };
        let _ = push_piece(&mut first, &sep, cols);
        let value = Piece {
            text: swap_val,
            style: heat_style(heat(host.swap_pct.unwrap_or(0.0), HEAT_HOT_MEM), st),
        };
        let _ = push_piece(&mut first, &value, cols);
    }
    if let (Some(l1), Some(l5), Some(l15)) = (host.load1, host.load5, host.load15) {
        let sep = Piece {
            text: " · load ".to_string(),
            style: st.dim,
        };
        let _ = push_piece(&mut first, &sep, cols);
        let value = Piece {
            text: format!("{l1:.2} {l5:.2} {l15:.2}"),
            style: 0,
        };
        let _ = push_piece(&mut first, &value, cols);
    }
    if let Some((running, total)) = host.runqueue {
        let sep = Piece {
            text: " · rq ".to_string(),
            style: st.dim,
        };
        let _ = push_piece(&mut first, &sep, cols);
        let value = Piece {
            text: format!("{running}/{total}"),
            style: 0,
        };
        let _ = push_piece(&mut first, &value, cols);
    }

    // Stratum 2: the rates, the loss certificate, the verdict,
    // the per-core ribbon.
    let mut second = Line::new();
    for (i, piece) in rate_pieces(ticks, interval_secs, precision)
        .into_iter()
        .enumerate()
    {
        if i > 0 {
            let sep = Piece {
                text: " · ".to_string(),
                style: st.dim,
            };
            let _ = push_piece(&mut second, &sep, cols);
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
        let _ = push_piece(&mut second, &styled, cols);
    }
    if host.knob != crate::tui::stats::Knob::On {
        let sep = Piece {
            text: " · ".to_string(),
            style: st.dim,
        };
        let _ = push_piece(&mut second, &sep, cols);
        let verdict = Piece {
            text: host.knob.verdict().to_string(),
            style: st.accent,
        };
        let _ = push_piece(&mut second, &verdict, cols);
    }
    core_ribbon(&mut second, host, st);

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
        push_metric_line(&mut line, host, ticks, interval_secs, cols, st, precision);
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
        cols,
        st,
        precision,
    );
    // Row 4: the per-core orbit dots (one dot per core, the heat
    // law its fill), collapsing past 64 cores.
    let mut orbits = Line::new();
    let cores = host.per_core.len();
    if cores > 0 && cores <= 64 {
        let label = Piece {
            text: "cores ".to_string(),
            style: st.dim,
        };
        let _ = push_piece(&mut orbits, &label, cols);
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
        let label = Piece {
            text: format!("cores hot {hot}/{cores}"),
            style: st.dim,
        };
        let _ = push_piece(&mut orbits, &label, cols);
        micro_bar(&mut orbits, hot as f64 / cores as f64 * 100.0, st);
    }
    vec![
        arcs.truncate_cells(cols),
        labels.truncate_cells(cols),
        satellites.truncate_cells(cols),
        orbits.truncate_cells(cols),
    ]
}

// ── focus (vellum): the masthead and the hairline gauges ────────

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
    // light baseline. No block bars (the vellum charter). The value
    // under --precision: the one-decimal share, and on the byte
    // gauges the SI byte pair (the same exact counters every other
    // framework's precision lane carries).
    let mut gauges = Line::new();
    let hair =
        |label: &str, pct: Option<f64>, bytes: Option<(u64, u64)>, hot: f64, gauges: &mut Line| {
            let label_piece = Piece {
                text: format!("{label} "),
                style: st.dim,
            };
            let _ = push_piece(gauges, &label_piece, cols);
            if let Some(p) = pct {
                let filled = (p / 100.0 * 8.0).round().clamp(0.0, 8.0) as usize;
                for _ in 0..filled {
                    gauges.push('\u{2501}', st.accent);
                }
                for _ in 0..8 - filled {
                    gauges.push('\u{2500}', st.dim);
                }
                let value = Piece {
                    text: format!(" {}", gauge_text(p, bytes, precision)),
                    style: heat_style(heat(p, hot), st),
                };
                let _ = push_piece(gauges, &value, cols);
            } else {
                let value = Piece {
                    text: " -".to_string(),
                    style: st.dim,
                };
                let _ = push_piece(gauges, &value, cols);
            }
        };
    hair("cpu", host.cpu_pct, None, HEAT_HOT_CPU, &mut gauges);
    {
        let sep = Piece {
            text: " · ".to_string(),
            style: st.dim,
        };
        let _ = push_piece(&mut gauges, &sep, cols);
    }
    hair(
        "mem",
        host.mem_pct,
        host.mem_bytes,
        HEAT_HOT_MEM,
        &mut gauges,
    );
    if host.swap_pct.is_some() {
        let sep = Piece {
            text: " · ".to_string(),
            style: st.dim,
        };
        let _ = push_piece(&mut gauges, &sep, cols);
        hair(
            "swap",
            host.swap_pct,
            host.swap_bytes,
            HEAT_HOT_MEM,
            &mut gauges,
        );
    }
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
    push_metric_line(&mut line, host, ticks, interval_secs, cols, st, precision);
    vec![line.truncate_cells(cols)]
}

#[cfg(test)]
mod tests;
