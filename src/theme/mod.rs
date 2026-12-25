// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Theme scaffolds: the dragon's skin (colors) and bones
//! (frameworks). M0a parses and validates both; the TUI render
//! lane is M0b — nothing here pretends to render.
//!
//! The two axes are independent by design (the owner's law):
//!   --theme-colors    = the palette (kulit naga / the skin)
//!   --theme-framework = the layout metaphor (tulang naga / the
//!                       bones): what goes where, which shapes the
//!                       data takes — NOT what hue it wears.
//!
//! Colors: 8 locked palettes. Frameworks: 5 locked layouts.
//! (M0a scaffold state: the CLI validates names, the lookup and
//! anchor tables ship now, the renderer arrives in M0b — the
//! allow below names that state.)
#![allow(dead_code)]

/// One color palette: the accent hex + the vibe line. The hex is
/// the anchor the oklab/rgb256/legacy pipelines blend from (M0b's
/// renderer derives the full ramp from it; M0a pins the anchors).
pub mod colors;
pub mod framework;

pub struct Palette {
    pub name: &'static str,
    /// The anchor accent, #rrggbb.
    pub accent: &'static str,
    pub vibe: &'static str,
}

/// The 8 locked palettes (the owner's set, spaceship default).
pub const PALETTES: [Palette; 8] = [
    Palette {
        name: "spaceship",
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

/// The 5 locked frameworks (deepsea default).
pub const FRAMEWORKS: [Framework; 5] = [
    Framework {
        name: "deepsea",
        layout: "dense, dark, single accent, table-heavy; one-line header, full tree body, no decorative borders (the default)",
    },
    Framework {
        name: "spaceship",
        layout: "dashboard: header gauges (CPU/MEM bars, load, runqueue), sectioned panels, table below",
    },
    Framework {
        name: "sci-fi",
        layout: "double-line box borders, terminal-style header accents, monospace-heavy",
    },
    Framework {
        name: "pro",
        layout: "clean tables, thin dividers, right-aligned numbers, zero decoration",
    },
    Framework {
        name: "boring",
        layout: "plain text columns, no bars, no borders, no accent color",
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

/// The default palette (spaceship, #a855f7 — the owner's brand).
pub const DEFAULT_PALETTE: &str = "spaceship";
/// The default framework (deepsea).
pub const DEFAULT_FRAMEWORK: &str = "deepsea";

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
        assert_eq!(palette(DEFAULT_PALETTE).unwrap().name, "spaceship");
        assert_eq!(palette("spaceship").unwrap().accent, "#a855f7");
        assert_eq!(framework(DEFAULT_FRAMEWORK).unwrap().name, "deepsea");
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
