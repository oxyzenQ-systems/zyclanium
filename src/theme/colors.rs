// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX20 color engine: the palette anchor -> the ramp the
//! terminal can carry. THREE pipelines, one ladder:
//!
//!   oklab (default)  - perceptual blending in OkLab space: the
//!                      anchor hue stays ANCHORED (the owner's
//!                      brand color does not drift brown when
//!                      dimmed, the classic HSL disease);
//!   rgb256 (fallback) - the 6x6x6 cube's nearest slot;
//!   legacy (last)     - the 16-color ANSI set's nearest of 8.
//!
//! The capability ladder decides the rung (truecolor terminal ->
//! oklab direct SGR; 256-color -> the cube; anything else ->
//! legacy; NO_COLOR or --no-color -> nothing, ever). --force-color
//! names its pipeline EXPLICITLY and wins over NO_COLOR (the
//! owner's forced-explicit-beats-implicit law).

use super::PALETTES;
use crate::cli::ColorMode;

/// One RGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// Parse #rrggbb (the palette anchors' form).
pub fn parse_hex(hex: &str) -> Option<Rgb> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some(Rgb(r, g, b))
}

/// sRGB -> linear (the oklab pipeline's front door).
fn srgb_to_linear(c: u8) -> f64 {
    let c = c as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// linear -> sRGB (the back door).
fn linear_to_srgb(c: f64) -> u8 {
    let c = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Linear RGB -> OkLab (Björn Ottosson's reference transform).
fn rgb_to_oklab(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;
    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();
    (
        0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
        1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
        0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
    )
}

/// OkLab -> linear RGB.
fn oklab_to_rgb(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    (
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    )
}

/// The OkLab blend: mix `amount` toward white (dim, amount in
/// 0..=1: 0 = the anchor itself) or toward black when negative.
/// Perceptual: the hue stays put, only lightness moves.
fn oklab_dim(anchor: Rgb, amount: f64) -> Rgb {
    let (l, a, b) = rgb_to_oklab(
        srgb_to_linear(anchor.0),
        srgb_to_linear(anchor.1),
        srgb_to_linear(anchor.2),
    );
    // The target lightness: toward white (1.0) or black (0.0).
    let target = if amount >= 0.0 {
        l + (1.0 - l) * amount
    } else {
        l * (1.0 + amount)
    };
    let (r, g, bl) = oklab_to_rgb(target.clamp(0.0, 1.0), a, b);
    Rgb(
        linear_to_srgb(r.clamp(0.0, 1.0)),
        linear_to_srgb(g.clamp(0.0, 1.0)),
        linear_to_srgb(bl.clamp(0.0, 1.0)),
    )
}

/// Set the OKLab lightness DIRECTLY (the hadal depth-of-field
/// law): the hue's ANGLE stays anchored, L moves to the target,
/// and the chroma yields first - the standard OKLCH gamut clamp
/// (a binary search for the largest chroma scale that still fits
/// sRGB). Without it a saturated anchor at high lightness clamps
/// per-channel and the lightness drifts off its target.
fn oklab_at_lightness(anchor: Rgb, target_l: f64) -> Rgb {
    let (_, a, b) = rgb_to_oklab(
        srgb_to_linear(anchor.0),
        srgb_to_linear(anchor.1),
        srgb_to_linear(anchor.2),
    );
    let l = target_l.clamp(0.0, 1.0);
    let in_gamut = |scale: f64| -> bool {
        let (r, g, b) = oklab_to_rgb(l, a * scale, b * scale);
        (0.0..=1.0).contains(&r) && (0.0..=1.0).contains(&g) && (0.0..=1.0).contains(&b)
    };
    // The neutral axis (scale 0) is always in gamut; search up
    // for the largest scale that still is (monotone in scale).
    let mut lo = 0.0f64;
    let mut hi = 1.0f64;
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if in_gamut(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let (r, g, bl) = oklab_to_rgb(l, a * lo, b * lo);
    Rgb(
        linear_to_srgb(r.clamp(0.0, 1.0)),
        linear_to_srgb(g.clamp(0.0, 1.0)),
        linear_to_srgb(bl.clamp(0.0, 1.0)),
    )
}

/// The hadal depth-of-field ladder: the OKLab lightness target
/// per tree depth (depth 0 = the root, brightest; depth 5 the
/// deepest, dimmest). The owner's locked values.
pub const DEPTH_LIGHTNESS: [f64; 6] = [1.0, 0.84, 0.70, 0.60, 0.54, 0.50];

/// The depth-dim styles of a palette, one per depth 0..=5: the
/// anchor hue carried at the depth's lightness, resolved through
/// the same three-rung ladder as the emphasis ramp.
pub fn depth_ramp(palette_name: &str, mode: ColorMode) -> Option<Vec<String>> {
    let p = PALETTES.iter().find(|p| p.name == palette_name)?;
    let anchor = parse_hex(p.accent)?;
    let mut out = Vec::with_capacity(DEPTH_LIGHTNESS.len());
    for target in DEPTH_LIGHTNESS {
        let blended = oklab_at_lightness(anchor, target);
        out.push(
            ResolvedColor {
                truecolor: Some(format!(
                    "\x1b[38;2;{};{};{}m",
                    blended.0, blended.1, blended.2
                )),
                rgb256: rgb256_nearest(blended),
                legacy: legacy_nearest(blended),
            }
            .sgr(mode),
        );
    }
    Some(out)
}

/// The heat law's ladder: where a value's percent sits. The
/// thresholds are the owner's locked document: hot at 80 (cpu)
/// and 85 (mem/swap), cool below 15 (the dim step), warm between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heat {
    /// Below 15: the dim step (an idle process is not worth the
    /// eye's attention).
    Cool,
    /// 15..hot: the plain step (the body's default).
    Warm,
    /// At or above the hot threshold: the accent step.
    Hot,
}

/// The cpu heat threshold (the accent step).
pub const HEAT_HOT_CPU: f64 = 80.0;
/// The memory/swap heat threshold (the accent step).
pub const HEAT_HOT_MEM: f64 = 85.0;
/// The cool threshold (the dim step) - shared by every metric.
pub const HEAT_COOL: f64 = 15.0;

/// Map a percent to its heat step by the metric's hot threshold.
pub fn heat(pct: f64, hot: f64) -> Heat {
    if pct >= hot {
        Heat::Hot
    } else if pct < HEAT_COOL {
        Heat::Cool
    } else {
        Heat::Warm
    }
}

/// The rgb256 cube's nearest slot for a color (xterm 16-231).
fn rgb256_nearest(c: Rgb) -> u8 {
    let cube = |v: u8| -> u8 {
        // The cube levels: 0, 95, 135, 175, 215, 255.
        let levels = [0u8, 95, 135, 175, 215, 255];
        let mut best = 0;
        let mut best_d = i32::MAX;
        for (i, lv) in levels.iter().enumerate() {
            let d = (v as i32 - *lv as i32).abs();
            if d < best_d {
                best_d = d;
                best = i as u8;
            }
        }
        best
    };
    16 + 36 * cube(c.0) + 6 * cube(c.1) + cube(c.2)
}

/// The legacy 16-color set's nearest of the 8 ANSI colors.
fn legacy_nearest(c: Rgb) -> u8 {
    // The ANSI 8 (SGR 30-37): black, red, green, yellow, blue,
    // magenta, cyan, white - nominal RGBs.
    let ansi = [
        (0, 0, 0),
        (205, 0, 0),
        (0, 205, 0),
        (205, 205, 0),
        (0, 0, 238),
        (205, 0, 205),
        (0, 205, 205),
        (229, 229, 229),
    ];
    let mut best = 0;
    let mut best_d = i64::MAX;
    for (i, (r, g, b)) in ansi.iter().enumerate() {
        let d = (c.0 as i64 - *r as i64).pow(2)
            + (c.1 as i64 - *g as i64).pow(2)
            + (c.2 as i64 - *b as i64).pow(2);
        if d < best_d {
            best_d = d;
            best = i as u8;
        }
    }
    best
}

/// The resolved style for one emphasis level of a palette's
/// anchor: the SGR sequence per pipeline rung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedColor {
    /// TrueColor: the direct 24-bit SGR (None when the pipeline
    /// is a lower rung).
    pub truecolor: Option<String>,
    /// The rgb256 cube index.
    pub rgb256: u8,
    /// The legacy ANSI index (0-7).
    pub legacy: u8,
}

impl ResolvedColor {
    /// The SGR sequence for the pipeline the caller carries.
    pub fn sgr(&self, mode: ColorMode) -> String {
        match mode {
            ColorMode::Oklab => self
                .truecolor
                .clone()
                .unwrap_or_else(|| format!("\x1b[38;5;{}m", self.rgb256)),
            ColorMode::Rgb256 => format!("\x1b[38;5;{}m", self.rgb256),
            ColorMode::Legacy => format!("\x1b[{}m", 30 + self.legacy),
        }
    }
}

/// Resolve a palette's accent at an emphasis level (0 = the full
/// anchor, 1..=3 = progressively dimmer). The oklab pipeline
/// computes the dim; the fallback rungs cube/quantize the RESULT
/// (one blend, three rungs - the ladder never re-blends).
pub fn resolve(palette_name: &str, emphasis: u8) -> Option<ResolvedColor> {
    let p = PALETTES.iter().find(|p| p.name == palette_name)?;
    let anchor = parse_hex(p.accent)?;
    // The emphasis ladder: 0 full, 1 -0.18L, 2 -0.36L, 3 -0.54L
    // (perceptual steps, the deepsea rows' gradient).
    let dim = -0.18 * emphasis as f64;
    let blended = oklab_dim(anchor, dim);
    Some(ResolvedColor {
        truecolor: Some(format!(
            "\x1b[38;2;{};{};{}m",
            blended.0, blended.1, blended.2
        )),
        rgb256: rgb256_nearest(blended),
        legacy: legacy_nearest(blended),
    })
}

/// The palette's full ramp: emphasis levels 0-3, pipeline-aware
/// SGRs (the renderers take ramp[emphasis]).
pub fn ramp(palette_name: &str, mode: ColorMode) -> Option<Vec<String>> {
    let mut out = Vec::with_capacity(4);
    for e in 0..4u8 {
        out.push(resolve(palette_name, e)?.sgr(mode));
    }
    Some(out)
}

/// The hadal depth law: the lightness lands on the target,
/// the hue stays anchored (a/b barely move), every depth.
#[test]
fn depth_ramp_hits_the_lightness_targets_and_keeps_the_hue() {
    let anchor = parse_hex("#a855f7").unwrap();
    let (_, a0, b0) = rgb_to_oklab(
        srgb_to_linear(anchor.0),
        srgb_to_linear(anchor.1),
        srgb_to_linear(anchor.2),
    );
    for (depth, target) in DEPTH_LIGHTNESS.iter().enumerate() {
        let ramp = depth_ramp("oQs", ColorMode::Oklab).unwrap();
        let sgr = &ramp[depth];
        // The truecolor SGR names an RGB we can turn back into
        // OKLab: its L sits at the target (within a rounding
        // step), its a/b stay close to the anchor's.
        let body = sgr
            .strip_prefix("\x1b[38;2;")
            .and_then(|rest| rest.strip_suffix('m'))
            .unwrap();
        let parts: Vec<f64> = body.split(';').map(|v| v.parse().unwrap()).collect();
        assert_eq!(parts.len(), 3);
        let (l, a, b) = rgb_to_oklab(
            srgb_to_linear(parts[0] as u8),
            srgb_to_linear(parts[1] as u8),
            srgb_to_linear(parts[2] as u8),
        );
        assert!(
            (l - target).abs() < 0.02,
            "depth {depth}: L {l} vs target {target}"
        );
        // The hue is the a/b ANGLE: the chroma may yield at the
        // gamut's edge, the angle may not drift. A degenerate
        // neutral (the chroma fully yielded - white, black) has
        // no hue to drift, so the angle law only binds when the
        // chroma is still meaningful.
        let chroma = (a * a + b * b).sqrt();
        if chroma > 0.05 {
            let angle0 = b0.atan2(a0);
            let angle = b.atan2(a);
            let drift = (angle - angle0)
                .abs()
                .min((angle - angle0 + core::f64::consts::TAU).abs())
                .min((angle - angle0 - core::f64::consts::TAU).abs());
            assert!(
                drift < 0.15,
                "depth {depth}: the hue angle drifted {drift} rad"
            );
        }
    }
    // The ladder descends: each depth is dimmer than the last
    // (its SGR differs, and the L order is the locked order).
    assert!(DEPTH_LIGHTNESS.windows(2).all(|w| w[0] > w[1]));
}

/// Every palette carries a depth ramp on every rung.
#[test]
fn every_palette_carries_a_depth_ramp() {
    for p in &PALETTES {
        for mode in [ColorMode::Oklab, ColorMode::Rgb256, ColorMode::Legacy] {
            let ramp = depth_ramp(p.name, mode).unwrap();
            assert_eq!(ramp.len(), 6);
        }
    }
    assert!(depth_ramp("coffee", ColorMode::Oklab).is_none());
}

/// The heat law's thresholds: hot at the metric's threshold,
/// cool below 15, warm between.
#[test]
fn the_heat_ladder_follows_the_thresholds() {
    assert_eq!(heat(90.0, HEAT_HOT_CPU), Heat::Hot);
    assert_eq!(heat(80.0, HEAT_HOT_CPU), Heat::Hot);
    assert_eq!(heat(79.9, HEAT_HOT_CPU), Heat::Warm);
    assert_eq!(heat(85.0, HEAT_HOT_MEM), Heat::Hot);
    assert_eq!(heat(5.0, HEAT_HOT_CPU), Heat::Cool);
    assert_eq!(heat(14.9, HEAT_HOT_MEM), Heat::Cool);
    assert_eq!(heat(50.0, HEAT_HOT_CPU), Heat::Warm);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The anchors parse (all 8 palettes).
    #[test]
    fn all_anchors_parse() {
        for p in &PALETTES {
            let c = parse_hex(p.accent).expect(p.name);
            assert!(p.accent.starts_with('#'));
            let _ = c;
        }
    }

    /// The oklab round trip: blending level 0 returns the anchor
    /// itself (dim 0 = identity).
    #[test]
    fn oklab_identity_at_zero_emphasis() {
        let r = resolve("oQs", 0).unwrap();
        // The truecolor SGR names the anchor #a855f7 exactly.
        assert!(r.truecolor.as_deref() == Some("\x1b[38;2;168;85;247m"));
    }

    /// The oklab hue law: dimming moves LIGHTNESS, the hue
    /// stays anchored (the a/b channels barely move).
    #[test]
    fn dimming_keeps_the_hue() {
        let anchor = parse_hex("#a855f7").unwrap();
        let (l0, a0, b0) = rgb_to_oklab(
            srgb_to_linear(anchor.0),
            srgb_to_linear(anchor.1),
            srgb_to_linear(anchor.2),
        );
        let dimmed = oklab_dim(anchor, 0.5);
        let (l1, a1, b1) = rgb_to_oklab(
            srgb_to_linear(dimmed.0),
            srgb_to_linear(dimmed.1),
            srgb_to_linear(dimmed.2),
        );
        assert!(l1 > l0, "toward white: lightness rises");
        // OkLab dimming is not a/b-exact (the transform couples
        // lightness slightly); the LAW is the hue stays CLOSE -
        // a 50% white blend keeps the color family (an HSL dim
        // slides halfway to gray).
        assert!(
            (a1 - a0).abs() < 0.1,
            "the a channel stays close: {a0} -> {a1}"
        );
        assert!(
            (b1 - b0).abs() < 0.1,
            "the b channel stays close: {b0} -> {b1}"
        );
    }

    /// The ramp descends in emphasis: each level's truecolor SGR
    /// differs from the previous (the gradient is real).
    #[test]
    fn the_ramp_descends() {
        let r = ramp("oQs", ColorMode::Oklab).unwrap();
        assert_eq!(r.len(), 4);
        assert_ne!(r[0], r[1]);
        assert_ne!(r[1], r[2]);
        assert_ne!(r[2], r[3]);
    }

    /// The three rungs answer for every palette and emphasis.
    #[test]
    fn every_palette_every_rung_resolves() {
        for p in &PALETTES {
            for e in 0..4u8 {
                let r = resolve(p.name, e).unwrap();
                assert!(r.truecolor.is_some());
                assert!(r.rgb256 >= 16 && r.rgb256 <= 231, "the cube's range");
                assert!(r.legacy < 8, "the ANSI 8");
                // All three pipelines produce distinct-capable SGRs.
                assert!(r.sgr(ColorMode::Oklab).starts_with("\x1b[38;2;"));
                assert!(r.sgr(ColorMode::Rgb256).starts_with("\x1b[38;5;"));
                assert!(r.sgr(ColorMode::Legacy).starts_with("\x1b[3"));
            }
        }
    }

    /// The cube's nearest: primary colors land on themselves.
    #[test]
    fn the_cube_snaps_primaries() {
        assert_eq!(rgb256_nearest(Rgb(0, 0, 0)), 16);
        assert_eq!(rgb256_nearest(Rgb(255, 255, 255)), 231);
        assert_eq!(rgb256_nearest(Rgb(255, 0, 0)), 196);
        assert_eq!(rgb256_nearest(Rgb(0, 255, 0)), 46);
        assert_eq!(rgb256_nearest(Rgb(0, 0, 255)), 21);
    }

    /// The legacy nearest: the primary names map to themselves.
    #[test]
    fn legacy_snaps_primaries() {
        assert_eq!(legacy_nearest(Rgb(205, 0, 205)), 5, "magenta");
        assert_eq!(legacy_nearest(Rgb(0, 0, 0)), 0, "black");
        assert_eq!(legacy_nearest(Rgb(229, 229, 229)), 7, "white");
    }

    /// A missing palette is None (the caller refuses loudly).
    #[test]
    fn unknown_palette_is_none() {
        assert!(resolve("coffee", 0).is_none());
    }
}
