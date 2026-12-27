// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The header builders' shared parts (split from headers.rs under
//! the size-cap law, a pure move): the piece-push budget helper,
//! the micro-block and arc gauges, the hairline pieces, the
//! per-core ribbon, and the generic metric run every fallback
//! shape shares. Everything here paints through the caller's
//! styles; nothing dispatches.

use crate::theme::colors::{HEAT_HOT_CPU, HEAT_HOT_MEM, Heat, heat};
use crate::tui::chrome::Styles;
use crate::tui::line::{Line, text_width};
use crate::tui::stats::{HostStats, TickStats};

/// One pushable piece: the text and the style it wears.
pub(super) struct Piece {
    pub(super) text: String,
    pub(super) style: u8,
}

/// Append a piece when it fits the budget (a segment that does
/// not fit is dropped whole, never overlapped).
pub(super) fn push_piece(line: &mut Line, piece: &Piece, budget: usize) -> bool {
    let width = text_width(&piece.text);
    if line.width() + width > budget {
        return false;
    }
    line.push_str(&piece.text, piece.style);
    true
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

/// The 8-cell micro-block bar (the hadal shape): filled cells in
/// the accent, the empty tail in the dim step.
pub(super) fn micro_bar(line: &mut Line, pct: f64, st: &Styles) {
    let filled = (pct / 100.0 * 8.0).round().clamp(0.0, 8.0) as usize;
    for _ in 0..filled {
        line.push('\u{25b0}', st.accent);
    }
    for _ in 0..8 - filled {
        line.push('\u{25b1}', st.dim);
    }
}

/// The per-core ribbon: one height glyph per core (the last
/// tick's instantaneous share), hottest to the right of the
/// cursor's eye - kernel order, the honest layout. Cores past 32
/// collapse to the count (a 128-cell ribbon is noise, not data).
pub(super) fn core_ribbon(line: &mut Line, host: &HostStats, st: &Styles) {
    let cores = host.per_core.len();
    if cores == 0 {
        return;
    }
    if cores > 32 {
        let piece = Piece {
            text: format!("cores {cores}"),
            style: st.dim,
        };
        let _ = push_piece(line, &piece, usize::MAX);
        return;
    }
    let mut text = String::from("cores ");
    for pct in &host.per_core {
        text.push(match *pct {
            p if p >= 75.0 => '\u{2588}',
            p if p >= 50.0 => '\u{2586}',
            p if p >= 25.0 => '\u{2584}',
            _ => '\u{2581}',
        });
    }
    let piece = Piece {
        text,
        style: st.dim,
    };
    let _ = push_piece(line, &piece, usize::MAX);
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
/// prints the tick's exact count, and an exact count names its
/// window - "pages/s" at the one-second cadence, "pages/3s" at a
/// three-second one (a three-second total is not a per-second
/// rate, and the unit must not claim it).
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
        format!("io {}B/{}", ticks.block_bytes, window(interval_secs))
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
            style: if ticks.drop + ticks.evict + ticks.overflow > 0 {
                // The caller passes the styles; the hot loss wears
                // plain 0 here and the builder re-styles below.
                0
            } else {
                0
            },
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
/// loss) with the ` | ` separators - the fallback shape the
/// compact degade and the one-line frameworks share.
pub(super) fn push_metric_line(
    line: &mut Line,
    host: &HostStats,
    ticks: &TickStats,
    interval_secs: f64,
    cols: usize,
    st: &Styles,
    precision: bool,
) {
    let cpu = match host.cpu_pct {
        Some(p) => format!("cpu {}", gauge_text(p, None, precision)),
        None => "cpu -".to_string(),
    };
    let mem = match host.mem_pct {
        Some(p) => format!("mem {}", gauge_text(p, host.mem_bytes, precision)),
        None => "mem -".to_string(),
    };
    let swap = match host.swap_pct {
        Some(p) => format!("swap {}", gauge_text(p, host.swap_bytes, precision)),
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
    pieces.extend(rate_pieces(ticks, interval_secs, precision));
    for (i, piece) in pieces.into_iter().enumerate() {
        if i > 0 {
            let sep = Piece {
                text: " | ".to_string(),
                style: st.dim,
            };
            let _ = push_piece(line, &sep, cols);
        }
        let _ = push_piece(line, &piece, cols);
    }
}
