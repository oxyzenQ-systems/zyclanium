// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Theme definitions: the dragon's skin (colors) and bones
//! (frameworks). The CLI validates both sets and the interactive
//! viewport renders them.
//!
//! The two axes are independent by design (the owner's law):
//!   --theme-colors    = the palette (kulit naga / the skin)
//!   --theme-framework = the layout metaphor (tulang naga / the
//!                       bones): what goes where, which shapes the
//!                       data takes — NOT what hue it wears.
//!
//! Colors: 8 locked palettes. Frameworks: 5 locked layouts.
#![allow(dead_code)]

/// One color palette: the accent hex + the vibe line. The hex is
/// the anchor the oklab pipeline blends from.
pub mod colors;
pub mod framework;

pub struct Palette {
    pub name: &'static str,
    /// The anchor accent, #rrggbb.
    pub accent: &'static str,
    pub vibe: &'static str,
}

/// The 8 locked palettes (the owner's set; the brand mark `oQs`
/// opens - the one palette name the lowercase law exempts, with its
/// capital Q, by the owner's brand law).
pub const PALETTES: [Palette; 8] = [
    Palette {
        name: "oQs",
        accent: "#a855f7",
        vibe: "brand purple, the default",
    },
    Palette {
        name: "nightrunner",
        accent: "#22d3ee",
        vibe: "cold cyan, high contrast",
    },
    Palette {
        name: "neon-purple",
        accent: "#c084fc",
        vibe: "magenta violet",
    },
    Palette {
        name: "cyberneon",
        accent: "#f472b6",
        vibe: "pink-cyan cyber",
    },
    Palette {
        name: "netrunner",
        accent: "#4ade80",
        vibe: "green on black",
    },
    Palette {
        name: "caffee",
        accent: "#d97706",
        vibe: "warm amber",
    },
    Palette {
        name: "deepsea",
        accent: "#38bdf8",
        vibe: "deep blue",
    },
    Palette {
        name: "mono",
        accent: "#d4d4d8",
        vibe: "greyscale",
    },
];

/// One framework: the layout metaphor (the bones), not the colors.
pub struct Framework {
    pub name: &'static str,
    pub layout: &'static str,
}

/// The 5 locked frameworks (oQs-cosmic default, the owner's law of
/// night-cybermaster-1; the night-zyclanium-tui-2
/// set: the old deepsea/sci-fi/pro/boring layouts retired; oQs-2
/// joined with night-kafe-1 and was replaced by oQs-cosmic with
/// night-cybermaster-1 - the owner's luxury deck over the same
/// hadal tree).
pub const FRAMEWORKS: [Framework; 5] = [
    Framework {
        name: "oQs",
        layout: "hadal: zero decoration, hairline strata, depth-of-field tree dimming (OKLab lightness by depth), micro-block bars, accent only at focal points",
    },
    Framework {
        name: "spaceship",
        layout: "orrery: radial arc gauges for CPU/MEM in the header grid, satellites for load/runqueue/page/block/loss, per-core orbit segments, table below",
    },
    Framework {
        name: "focus",
        layout: "vellum: editorial ledger, double-rule masthead, hairline gauges over baselines, right-aligned numbers, no block bars",
    },
    Framework {
        name: "cyberblade",
        layout: "spire: twin-spire split, the tree left (~62%), a vertical telemetry spire right with per-metric micro-strips; collapses below 100 columns",
    },
    Framework {
        name: "oQs-cosmic",
        layout: "cosmic: the luxury deck - the title with the uptime, the cpu line with the thread count, the per-thread pipe grid (flush with the right edge, folded on a short terminal), the memory and swap decks in SI under it (used / total, free, the share, the swap kinds), the rates row, the oQs tree below (the default)",
    },
];

/// Look up one palette by name (None when the name is not in the
/// locked set — the CLI already validated it; this is the
/// render-side lookup).
pub fn palette(name: &str) -> Option<&'static Palette> {
    PALETTES.iter().find(|p| p.name == name)
}

/// Look up one framework by name.
pub fn framework(name: &str) -> Option<&'static Framework> {
    FRAMEWORKS.iter().find(|f| f.name == name)
}

/// The default palette (oQs, #a855f7 - the owner's brand mark).
pub const DEFAULT_PALETTE: &str = "oQs";
/// The default framework (oQs-cosmic, the luxury deck - the
/// owner's law of night-cybermaster-1).
pub const DEFAULT_FRAMEWORK: &str = "oQs-cosmic";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_locked_sets_are_complete() {
        assert_eq!(PALETTES.len(), 8);
        assert_eq!(FRAMEWORKS.len(), 5);
    }

    #[test]
    fn defaults_resolve() {
        assert_eq!(palette(DEFAULT_PALETTE).unwrap().name, "oQs");
        assert_eq!(palette("oQs").unwrap().accent, "#a855f7");
        assert_eq!(framework(DEFAULT_FRAMEWORK).unwrap().name, "oQs-cosmic");
        // The CLI's default is the theme constant's twin (the fuzz
        // targets compile the CLI without this module, so the CLI
        // carries a literal): the two never drift.
        assert_eq!(
            crate::cli::Cli::default().theme_framework,
            DEFAULT_FRAMEWORK
        );
        // The palette set and the framework set are independent: the
        // name "spaceship" rides only the framework axis now.
        assert!(palette("spaceship").is_none());
        assert!(framework("oQs").is_some());
        assert!(
            framework("oQs-cosmic").is_some(),
            "the fifth framework resolves"
        );
        // The retired oQs-2 and the near misses resolve to nothing:
        // neither the lowercase form nor a digit successor exists.
        assert!(
            framework("oQs-2").is_none(),
            "oQs-2 was replaced by oQs-cosmic"
        );
        assert!(
            framework("oqs-cosmic").is_none(),
            "the brand mark keeps its Q"
        );
        assert!(framework("oQs-3").is_none());
    }

    #[test]
    fn names_match_the_cli_validator() {
        for p in &PALETTES {
            assert!(
                crate::cli::THEME_COLORS.contains(&p.name),
                "{} must be in the CLI set",
                p.name
            );
        }
        for f in &FRAMEWORKS {
            assert!(
                crate::cli::THEME_FRAMEWORKS.contains(&f.name),
                "{} must be in the CLI set",
                f.name
            );
        }
    }

    #[test]
    fn accents_are_wellformed_hex() {
        for p in &PALETTES {
            assert!(
                p.accent.starts_with('#') && p.accent.len() == 7,
                "{} accent {accent}",
                p.name,
                accent = p.accent
            );
        }
    }
}
