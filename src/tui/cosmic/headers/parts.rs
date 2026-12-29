// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The header builders' shared parts (split from headers.rs under
//! the size-cap law, a pure move): the segment law (a pen), the
//! micro-block gauge runs, the per-core ribbon, and the generic
//! metric run every fallback shape shares. Everything here paints
//! through the caller's styles; nothing dispatches.

use crate::theme::colors::{HEAT_HOT_CPU, HEAT_HOT_MEM, Heat, heat};
use crate::tui::cosmic::Styles;
use crate::tui::line::{Line, text_width};
use crate::tui::stats::{HostStats, TickStats};

/// One pushable piece: the text and the style it wears.
pub(super) struct Piece {
    pub(super) text: String,
    pub(super) style: u8,
}

/// How a builder writes its line: the budget a segment must fit,
/// the separator joining the segments, and the precision lane the
/// values speak.
pub(super) struct Pen<'a> {
    /// The line's budget (the terminal's columns, or less when a
    /// row anchors something at its right edge).
    pub budget: usize,
    /// The separator between segments.
    pub sep: &'a str,
    /// The separator's style.
    pub sep_style: u8,
    /// --precision: the exact-counter lane (gauge_text's third
    /// argument).
    pub precision: bool,
}

impl Pen<'_> {
    /// One segment of a header line: styled runs that land
    /// together (a label, its gauge, its value) behind the
    /// separator. The segment lands whole or not at all - a
    /// separator promises a value, and a promise never kept is
    /// noise (the orphan " · load " a narrow terminal used to
    /// print). The separator rides only behind something already
    /// on the line. Answers whether it landed.
    pub fn push(&self, line: &mut Line, runs: &[(&str, u8)]) -> bool {
        let width: usize = runs.iter().map(|(text, _)| text_width(text)).sum();
        let lead = if line.width() == 0 {
            0
        } else {
            text_width(self.sep)
        };
        if line.width() + lead + width > self.budget {
            return false;
        }
        if lead > 0 {
            line.push_str(self.sep, self.sep_style);
        }
        for (text, style) in runs {
            line.push_str(text, *style);
        }
        true
    }

    /// Pieces joined by the separator, each landing whole: a
    /// piece that does not fit is skipped whole (a later, shorter
    /// piece may still fit), so no orphan separator ever lands.
    pub fn push_pieces(&self, line: &mut Line, pieces: Vec<Piece>) {
        for piece in pieces {
            self.push(line, &[(piece.text.as_str(), piece.style)]);
        }
    }
}

/// The value's heat style: hot wears the accent, cool the dim
/// step, warm stays plain (0).
pub(super) fn heat_style(h: Heat, st: &Styles) -> u8 {
    match h {
        Heat::Hot => st.accent,
        Heat::Cool => st.dim,
        Heat::Warm => 0,
    }
}

/// An 8-cell bar as two static runs (no churn per frame): the
/// filled prefix of the `filled` glyph run, the empty tail of the
/// `empty` run. Both runs carry eight cells of one glyph each.
pub(super) fn bar_runs<'a>(pct: f64, filled: &'a str, empty: &'a str) -> (&'a str, &'a str) {
    const CELLS: usize = 8;
    let n = (pct / 100.0 * CELLS as f64)
        .round()
        .clamp(0.0, CELLS as f64) as usize;
    let filled_cell = filled.len() / CELLS;
    let empty_cell = empty.len() / CELLS;
    (&filled[..n * filled_cell], &empty[n * empty_cell..])
}

/// The micro-block bar's glyph runs (the hadal shape): the filled
/// cells, the empty tail.
const MICRO_FILLED: &str = "\u{25b0}\u{25b0}\u{25b0}\u{25b0}\u{25b0}\u{25b0}\u{25b0}\u{25b0}";
const MICRO_EMPTY: &str = "\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}";

/// The micro-block bar as two static runs.
pub(super) fn micro_bar_runs(pct: f64) -> (&'static str, &'static str) {
    bar_runs(pct, MICRO_FILLED, MICRO_EMPTY)
}

/// The 8-cell micro-block bar (the hadal shape): filled cells in
/// the accent, the empty tail in the dim step. Paints unguarded -
/// a builder that budgets by the segment composes `micro_bar_runs`
/// into its runs instead.
pub(super) fn micro_bar(line: &mut Line, pct: f64, st: &Styles) {
    let (fill, rest) = micro_bar_runs(pct);
    line.push_str(fill, st.accent);
    line.push_str(rest, st.dim);
}

/// The per-core ribbon: one height glyph per core (the last
/// tick's instantaneous share), hottest to the right of the
/// cursor's eye - kernel order, the honest layout. Cores past 32
/// collapse to the count (a 128-cell ribbon is noise, not data).
/// One piece, so the caller lands it whole behind its separator;
/// None when the sampler has no interval yet.
pub(super) fn core_ribbon(host: &HostStats, st: &Styles) -> Option<Piece> {
    let cores = host.per_core.len();
    if cores == 0 {
        return None;
    }
    let text = if cores > 32 {
        format!("cores {cores}")
    } else {
        let mut text = String::from("cores ");
        for pct in &host.per_core {
            text.push(match *pct {
                p if p >= 75.0 => '\u{2588}',
                p if p >= 50.0 => '\u{2586}',
                p if p >= 25.0 => '\u{2584}',
                _ => '\u{2581}',
            });
        }
        text
    };
    Some(Piece {
        text,
        style: st.dim,
    })
}

/// A gauge's value text, the one precision language every builder
/// speaks: the integer percent by default; under --precision the
/// one-decimal share - or, on a byte gauge (mem, swap) whose byte
/// read answered with a real total, the SI byte pair used/total (a
/// zero total is no read - the sampler's law: a host without swap
/// never wears a fabricated 0B/0B).
pub(super) fn gauge_text(pct: f64, bytes: Option<(u64, u64)>, precision: bool) -> String {
    if precision && let Some((used, total)) = bytes.filter(|(_, total)| *total > 0) {
        return format!(
            "{}/{}",
            crate::util::fmt_si_bytes(used),
            crate::util::fmt_si_bytes(total)
        );
    }
    if precision {
        format!("{pct:.1}%")
    } else {
        format!("{pct:.0}%")
    }
}

/// The rates line's pieces: the page count rate, the block byte
/// rate (SI), the loss certificate. The default lane divides by the
/// tick's length (a true per-second rate); the precision lane
/// prints the tick's exact page count and its byte count in SI
/// (the owner's SI law - no raw byte figure past a kilo), and an
/// exact count names its
/// window - "pages/s" at the one-second cadence, "pages/3s" at a
/// three-second one (a three-second total is not a per-second
/// rate, and the unit must not claim it). The loss piece wears
/// plain here; the builders re-style a hot loss with the accent.
pub(super) fn rate_pieces(ticks: &TickStats, interval_secs: f64, precision: bool) -> Vec<Piece> {
    let page = if interval_secs > 0.0 && precision {
        format!("pg {} pages/{}", ticks.page_pages, window(interval_secs))
    } else if interval_secs > 0.0 {
        format!(
            "pg {}/s",
            crate::util::fmt_si_count(ticks.page_pages as f64 / interval_secs)
        )
    } else {
        "pg 0/s".to_string()
    };
    let io = if interval_secs > 0.0 && precision {
        format!(
            "io {}/{}",
            crate::util::fmt_si_bytes(ticks.block_bytes),
            window(interval_secs)
        )
    } else if interval_secs > 0.0 {
        format!(
            "io {}/s",
            crate::util::fmt_si_bytes((ticks.block_bytes as f64 / interval_secs) as u64)
        )
    } else {
        "io 0B/s".to_string()
    };
    vec![
        Piece {
            text: page,
            style: 0,
        },
        Piece { text: io, style: 0 },
        Piece {
            text: format!(
                "loss drop={} evict={} overflow={}",
                ticks.drop, ticks.evict, ticks.overflow
            ),
            style: 0,
        },
    ]
}

/// The window an exact count covers: the per-second shape ("s")
/// at the one-second cadence, else the tick's own seconds ("3s").
fn window(interval_secs: f64) -> String {
    if interval_secs == 1.0 {
        "s".to_string()
    } else if interval_secs.fract() == 0.0 {
        format!("{interval_secs:.0}s")
    } else {
        format!("{interval_secs:.1}s")
    }
}

/// The generic metric run (cpu, mem, swap, load, rq, pg, io,
/// loss) - the fallback shape the compact degrade and the one-line
/// frameworks share. A line that already carries the title gets
/// the separator before the first piece; every piece lands whole
/// behind " | ".
pub(super) fn push_metric_line(
    line: &mut Line,
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    pen: &Pen,
    st: &Styles,
) {
    let cpu = match host.cpu_pct {
        Some(p) => format!("cpu {}", gauge_text(p, None, pen.precision)),
        None => "cpu -".to_string(),
    };
    let mem = match host.mem_pct {
        Some(p) => format!("mem {}", gauge_text(p, host.mem_bytes, pen.precision)),
        None => "mem -".to_string(),
    };
    let swap = match host.swap_pct {
        Some(p) => format!("swap {}", gauge_text(p, host.swap_bytes, pen.precision)),
        None => "swap -".to_string(),
    };
    let mut pieces = vec![
        Piece {
            text: cpu,
            style: heat_style(heat(host.cpu_pct.unwrap_or(0.0), HEAT_HOT_CPU), st),
        },
        Piece {
            text: mem,
            style: heat_style(heat(host.mem_pct.unwrap_or(0.0), HEAT_HOT_MEM), st),
        },
        Piece {
            text: swap,
            style: heat_style(heat(host.swap_pct.unwrap_or(0.0), HEAT_HOT_MEM), st),
        },
    ];
    if let (Some(l1), Some(l5), Some(l15)) = (host.load1, host.load5, host.load15) {
        pieces.push(Piece {
            text: format!("load {l1:.2} {l5:.2} {l15:.2}"),
            style: 0,
        });
    }
    if let Some((running, total)) = host.runqueue {
        pieces.push(Piece {
            text: format!("rq {running}/{total}"),
            style: 0,
        });
    }
    pieces.extend(rate_pieces(ticks, interval_secs, pen.precision));
    pen.push_pieces(line, pieces);
}
