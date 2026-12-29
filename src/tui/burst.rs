// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The dynamic-ambient burst law (night-cybermaster-1, the
//! owner's): when a value jumps hard within ONE tick - a core
//! going from ten to ninety percent in the blink of a tick - that
//! value alone changes color for the tick it bursts: yellow when
//! the burst lands hot, red when it lands extreme. The next tick
//! without a new rise, the value wears the theme's colors again.
//! Only the bursting value changes - never the whole theme.

/// How hard a rise must be within one tick to count as a burst,
/// in percent points.
pub const BURST_RISE: f64 = 40.0;
/// The level a burst must land at to wear the warning color.
pub const BURST_WARN_FLOOR: f64 = 50.0;
/// The level a burst must land at to wear the error color.
pub const BURST_HOT_FLOOR: f64 = 90.0;

/// One value's burst verdict for a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Burst {
    /// No burst: the theme's colors.
    #[default]
    None,
    /// A burst landing hot: the warning color.
    Warn,
    /// A burst landing extreme: the error color.
    Hot,
}

/// The burst verdict of one value against its previous tick
/// (`None` before the first interval: no delta, no verdict).
pub fn burst(prev: Option<f64>, now: f64) -> Burst {
    let Some(prev) = prev else {
        return Burst::None;
    };
    if now - prev < BURST_RISE {
        return Burst::None;
    }
    if now >= BURST_HOT_FLOOR {
        Burst::Hot
    } else if now >= BURST_WARN_FLOOR {
        Burst::Warn
    } else {
        Burst::None
    }
}

/// The per-core verdicts of one interval (the cores the previous
/// tick does not carry answer `None` - a core that appeared or
/// vanished between samples has no delta).
pub fn bursts(prev: &[f64], now: &[f64]) -> Vec<Burst> {
    now.iter()
        .enumerate()
        .map(|(i, p)| burst(prev.get(i).copied(), *p))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The owner's example: a core at ten percent jumps to ninety
    /// within one tick - extreme, the error color.
    #[test]
    fn a_hard_rise_lands_hot() {
        assert_eq!(burst(Some(10.0), 90.0), Burst::Hot);
        assert_eq!(burst(Some(10.0), 89.9), Burst::Warn, "hot but not extreme");
        assert_eq!(burst(Some(10.0), 60.0), Burst::Warn);
    }

    /// A rise that lands low, a slow climb, a fall, or a missing
    /// previous value is no burst - the theme keeps the value.
    #[test]
    fn everything_else_stays_the_themes() {
        assert_eq!(
            burst(Some(10.0), 49.9),
            Burst::None,
            "lands under the floor"
        );
        assert_eq!(
            burst(Some(85.0), 90.0),
            Burst::None,
            "already high: no rise"
        );
        assert_eq!(
            burst(Some(80.0), 30.0),
            Burst::None,
            "a fall is not a burst"
        );
        assert_eq!(
            burst(None, 95.0),
            Burst::None,
            "the first sample has no delta"
        );
    }

    /// The rise law is inclusive at its edges.
    #[test]
    fn the_edges_are_inclusive() {
        assert_eq!(burst(Some(10.0), 50.0), Burst::Warn, "rise 40 lands 50");
        assert_eq!(burst(Some(10.1), 50.0), Burst::None, "rise 39.9");
        assert_eq!(burst(Some(9.9), 50.0), Burst::Warn, "rise 40.1");
        assert_eq!(burst(Some(50.0), 90.0), Burst::Hot, "rise 40 lands 90");
    }

    /// Per-core verdicts: the spiking core alone bursts; a core
    /// without a previous value stays quiet.
    #[test]
    fn per_core_verdicts_follow_each_core() {
        let verdicts = bursts(&[10.0, 10.0, 10.0], &[90.0, 12.0, 95.0, 99.0]);
        assert_eq!(
            verdicts,
            vec![Burst::Hot, Burst::None, Burst::Hot, Burst::None],
            "the fourth core has no previous value"
        );
    }
}
