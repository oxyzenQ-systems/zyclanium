// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The frame's flesh, split under the size-cap law: this file
//! carries the style ramp and the footer; the header builders
//! live in headers.rs (one per framework). The footer is the
//! honesty line: the loss certificate, the schedstats verdict
//! (WAIT is claimed only when the kernel offers the events), the
//! theme, the help door - and the dynamic version line on the
//! right (the Cargo manifest's version, build.rs's commit chain;
//! never a hardcoded string). Mono (NO_COLOR, --no-color, a dumb
//! pipe) registers no styles.

mod headers;

pub use headers::header_lines;

use super::line::{Line, text_width};
use super::render::DiffGrid;
use super::stats::{HostStats, TickStats};

/// The style indexes cosmic registers (0 stays the grid's plain).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Styles {
    /// The palette ramp's full anchor (the title, the hot values).
    pub accent: u8,
    /// Two steps down the ramp (the separators, the footer).
    pub dim: u8,
    /// One step down (the rule line).
    pub rule: u8,
    /// The dynamic-ambient burst colors (tui::burst): the warning
    /// color a hot burst wears, the error color an extreme one
    /// wears - for the tick it bursts, then the palette again.
    pub burst_warn: u8,
    pub burst_hot: u8,
}

impl Styles {
    /// The mono register: every style maps to plain.
    pub fn mono() -> Self {
        Self {
            accent: 0,
            dim: 0,
            rule: 0,
            burst_warn: 0,
            burst_hot: 0,
        }
    }

    /// The style a bursting value wears (plain when there is no
    /// burst: the caller's heat style answers instead).
    pub fn burst_style(&self, burst: crate::tui::burst::Burst) -> u8 {
        use crate::tui::burst::Burst;
        match burst {
            Burst::None => 0,
            Burst::Warn => self.burst_warn,
            Burst::Hot => self.burst_hot,
        }
    }
}

/// Register the palette ramp on the grid. Mono when `color` is
/// false (NO_COLOR, --no-color, or a dumb pipe).
pub fn apply(grid: &mut DiffGrid, palette: &str, color: bool) -> Styles {
    if !color {
        return Styles::mono();
    }
    let Some(ramp) = crate::theme::colors::ramp(palette) else {
        return Styles::mono();
    };
    Styles {
        accent: grid.register_style(&ramp[0]),
        rule: grid.register_style(&ramp[1]),
        dim: grid.register_style(&ramp[2]),
        // The burst colors are the owner's semantic tiers, not the
        // palette's: a spike must read the same under every theme.
        burst_warn: grid.register_style(&crate::theme::colors::paint_sgr(
            crate::theme::colors::BURST_WARN,
        )),
        burst_hot: grid.register_style(&crate::theme::colors::paint_sgr(
            crate::theme::colors::BURST_HOT,
        )),
    }
}

/// The dynamic version line the footer carries on the right: the
/// manifest's version, the build's commit sha (the three-step
/// chain), the maintainer's mark. Derived, never hardcoded.
pub fn version_line() -> String {
    format!(
        "zyclanium {} {} by rezky_nightky (oxyzenQ)",
        env!("CARGO_PKG_VERSION"),
        crate::info::build_hash()
    )
}

/// The footer's honesty line: the loss certificate, the
/// schedstats verdict, the theme, the help door on the left; the
/// dynamic version line on the right. The certificate and the
/// verdict are the honesty head - a narrow terminal clips them
/// cell-verbatim and never the other way round; the theme and the
/// help door behind them land whole or drop (the help door drops
/// first, the theme before the verdicts).
pub fn footer_line(
    palette: &str,
    host: &HostStats,
    ticks: &TickStats,
    cols: usize,
    st: &Styles,
    sort_key: super::SortKey,
) -> Line {
    let mut line = Line::new();
    line.push_str(
        &ticks.loss_text(),
        if ticks.drop + ticks.evict + ticks.overflow > 0 {
            st.accent
        } else {
            st.dim
        },
    );
    line.push_str(" | ", st.dim);
    line.push_str(
        host.knob.verdict(),
        if host.knob == crate::tui::stats::Knob::On {
            st.dim
        } else {
            st.accent
        },
    );
    // The theme and the help door: whole segments behind their
    // pipes, or nothing (a clipped "h (h" promised a key it never
    // named - night-caffeine-1). The theme rides first, the help
    // door behind it.
    let theme_sep = " | theme ";
    if line.width() + text_width(theme_sep) + text_width(palette) <= cols {
        line.push_str(theme_sep, st.dim);
        line.push_str(palette, 0);
    }
    let help = " | h (help)";
    if line.width() + text_width(help) <= cols {
        line.push_str(help, st.dim);
    }
    // The sort metric (the s key's cycle) rides behind the help
    // door: the door is the discovery path and keeps its place;
    // the metric is the newest optional piece and drops first.
    let sort = format!(" | sort {}", sort_key.label());
    if line.width() + text_width(&sort) <= cols {
        line.push_str(&sort, st.dim);
    }
    // The version line rides the right edge when both halves fit.
    let ver = version_line();
    let ver_width = text_width(&ver);
    if line.width() + ver_width + 2 <= cols {
        line.pad_to(cols - ver_width, st.dim);
        line.push_str(&ver, st.dim);
    }
    line.truncate_cells(cols)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st() -> Styles {
        Styles::mono()
    }

    fn host() -> HostStats {
        HostStats {
            cpu_pct: Some(23.0),
            mem_pct: Some(41.0),
            swap_pct: None,
            mem_bytes: None,
            swap_bytes: None,
            load1: Some(0.42),
            load5: Some(0.31),
            load15: Some(0.28),
            runqueue: Some((2, 8)),
            per_core: Vec::new(),
            per_core_burst: Vec::new(),
            cpu_burst: crate::tui::burst::Burst::None,
            uptime_secs: None,
            cores: 0,
            swap_kinds: Vec::new(),
            knob: crate::tui::stats::Knob::On,
        }
    }

    fn ticks() -> TickStats {
        TickStats {
            page_pages: 3,
            block_bytes: 0,
            ..TickStats::default()
        }
    }

    /// The footer: the loss certificate, the schedstats verdict,
    /// the theme, the help door; the WAIT-off verdict is loud.
    #[test]
    fn the_footer_names_the_verdicts_and_the_help_door() {
        let mut h = host();
        h.knob = crate::tui::stats::Knob::Off;
        let footer = footer_line("oQs", &h, &ticks(), 120, &st(), crate::tui::SortKey::Cpu).text();
        assert!(footer.contains("drop=0 evict=0 overflow=0"), "{footer:?}");
        assert!(
            footer.contains("schedstats off - WAIT unavailable"),
            "{footer:?}"
        );
        assert!(footer.contains("theme oQs"));
        assert!(footer.contains("h (help)"));
        let lossy = TickStats {
            drop: 3,
            ..TickStats::default()
        };
        let footer = footer_line("oQs", &h, &lossy, 120, &st(), crate::tui::SortKey::Cpu).text();
        assert!(footer.contains("drop=3"), "{footer:?}");
    }

    /// The version line rides the right edge on a wide terminal:
    /// the manifest version, the commit sha, the maintainer mark.
    /// It is DERIVED - a hardcoded line would drift from -V.
    #[test]
    fn the_footer_carries_the_dynamic_version_line() {
        let footer = footer_line(
            "oQs",
            &host(),
            &ticks(),
            200,
            &st(),
            crate::tui::SortKey::Cpu,
        );
        let text = footer.text();
        assert!(text.contains("by rezky_nightky (oxyzenQ)"), "{text:?}");
        assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text:?}");
        assert!(
            text.contains(crate::info::build_hash()),
            "the commit sha rides: {text:?}"
        );
        // The version sits at the right edge (padded, not glued).
        let trimmed = text.trim_end();
        assert!(
            trimmed.ends_with("by rezky_nightky (oxyzenQ)"),
            "the version closes the footer: {trimmed:?}"
        );
    }

    /// A narrow footer clips the version first and keeps the head
    /// (the verdicts) - the honesty law's own order.
    #[test]
    fn a_narrow_footer_clips_the_version_first() {
        let footer = footer_line(
            "oQs",
            &host(),
            &ticks(),
            40,
            &st(),
            crate::tui::SortKey::Cpu,
        );
        assert!(footer.width() <= 40);
        let text = footer.text();
        assert!(text.contains("drop=0"), "the cert rides: {text:?}");
        assert!(
            !text.contains("by rezky_nightky"),
            "the version yielded: {text:?}"
        );
    }

    /// The clip is cell-verbatim: on a narrow terminal the loss
    /// certificate keeps its accent and the WAIT-off verdict
    /// keeps its accent - the style never flattens to one.
    #[test]
    fn a_narrow_footer_keeps_every_cell_style() {
        // Two styles distinct from dim (0): accent = 1, dim = 2.
        let st = Styles {
            accent: 1,
            dim: 2,
            rule: 2,
            burst_warn: 0,
            burst_hot: 0,
        };
        let mut h = host();
        h.knob = crate::tui::stats::Knob::Off;
        let lossy = TickStats {
            drop: 3,
            ..TickStats::default()
        };
        // 60 columns: the cert and the WAIT verdict both ride,
        // the version is cut.
        let footer = footer_line("oQs", &h, &lossy, 60, &st, crate::tui::SortKey::Cpu);
        assert!(footer.width() <= 60);
        let text = footer.text();
        assert!(text.contains("drop=3"), "the cert rides: {text:?}");
        assert!(
            text.contains("schedstats off"),
            "the verdict rides: {text:?}"
        );
        // The accent cells: the drop count's digits and the
        // verdict's own cells carry style 1, not the dim's 2.
        let cells = footer.cells();
        let drop_at = footer
            .text()
            .find("drop=")
            .expect("the cert is at the head");
        assert_eq!(
            cells[drop_at + 5].1,
            1,
            "the loss digit keeps its accent through the clip"
        );
        let verdict_at = text.find("schedstats off").expect("the verdict rides");
        assert_eq!(
            cells[verdict_at].1, 1,
            "the WAIT-off verdict keeps its accent through the clip"
        );
        // The ' | ' separator between the cert and the verdict
        // stays dim (style 2), not the accent.
        let sep_at = text.find(" | ").expect("the separator rides");
        assert_eq!(cells[sep_at].1, 2, "the separator stays dim");
    }

    /// The theme and the help door are whole segments: at exactly
    /// the theme's width it rides and the help door drops whole
    /// (never a clipped "h (h" - a key half-named is a promise
    /// broken), one column under the theme drops before the
    /// verdicts, which never yield.
    #[test]
    fn the_theme_and_the_help_door_land_whole_or_drop() {
        let mut h = host();
        h.knob = crate::tui::stats::Knob::Off;
        let theme = " | theme oQs";
        let head = footer_line("oQs", &h, &ticks(), 200, &st(), crate::tui::SortKey::Cpu)
            .text()
            .find(" | theme ")
            .expect("the theme rides a wide footer");
        let just = footer_line(
            "oQs",
            &h,
            &ticks(),
            head + theme.len(),
            &st(),
            crate::tui::SortKey::Cpu,
        );
        assert!(just.width() <= head + theme.len());
        let text = just.text();
        assert!(
            text.trim_end().ends_with(" | theme oQs"),
            "the theme rides at its own width: {text:?}"
        );
        assert!(!text.contains("h ("), "the help door drops whole: {text:?}");
        let under = footer_line(
            "oQs",
            &h,
            &ticks(),
            head + theme.len() - 1,
            &st(),
            crate::tui::SortKey::Cpu,
        );
        let text = under.text();
        assert!(
            !text.contains("theme"),
            "one column under, the theme drops: {text:?}"
        );
        assert!(
            text.contains("schedstats off - WAIT unavailable"),
            "the verdicts never yield: {text:?}"
        );
    }
}
