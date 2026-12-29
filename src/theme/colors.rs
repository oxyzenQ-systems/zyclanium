// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX20 color engine: the palette anchor -> the ramp. ONE
//! pipeline, hardcoded forever (the owner's decision): perceptual
//! blending in OkLab space, emitted as 24-bit SGR.
//!
//!   oklab - the anchor hue stays ANCHORED (the owner's brand
//!           color does not drift brown when dimmed, the classic
//!           HSL disease); only lightness moves.
//!
//! There is no 256-color cube rung and no 16-color classic rung:
//! a terminal that cannot render 24-bit SGR shows its own nearest
//! color, and the engine never guesses a shallower encoding for
//! it. The capability ladder (src/output/capability.rs) decides
//! only whether a stream may carry escapes at all (NO_COLOR or
//! --no-color -> nothing, ever).

use super::PALETTES;

/// One RGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// The dynamic-ambient burst colors (tui::burst): the owner's
/// warning and error tiers, painted through the one paint's
/// 24-bit shape. A bursting value wears one for the tick it
/// bursts and returns to the palette the tick it calms down.
pub const BURST_WARN: Rgb = Rgb(255, 235, 60);
pub const BURST_HOT: Rgb = Rgb(255, 90, 90);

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
/// anchor hue carried at the depth's lightness, emitted as the one
/// paint (24-bit SGR).
pub fn depth_ramp(palette_name: &str) -> Option<Vec<String>> {
    let p = PALETTES.iter().find(|p| p.name == palette_name)?;
    let anchor = parse_hex(p.accent)?;
    let mut out = Vec::with_capacity(DEPTH_LIGHTNESS.len());
    for target in DEPTH_LIGHTNESS {
        out.push(truecolor_sgr(oklab_at_lightness(anchor, target)));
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

/// The one paint: a color's 24-bit SGR (the only encoding the
/// engine emits).
fn truecolor_sgr(c: Rgb) -> String {
    format!("\x1b[38;2;{};{};{}m", c.0, c.1, c.2)
}

/// A fixed color's one-paint SGR (the burst colors ride here:
/// the same 24-bit shape as every palette color).
pub fn paint_sgr(c: Rgb) -> String {
    truecolor_sgr(c)
}

/// Resolve a palette's accent at an emphasis level (0 = the full
/// anchor, 1..=3 = progressively dimmer) to the one paint.
pub fn resolve(palette_name: &str, emphasis: u8) -> Option<String> {
    let p = PALETTES.iter().find(|p| p.name == palette_name)?;
    let anchor = parse_hex(p.accent)?;
    // The emphasis ladder: 0 full, 1 -0.18L, 2 -0.36L, 3 -0.54L
    // (perceptual steps, the deepsea rows' gradient).
    let dim = -0.18 * emphasis as f64;
    Some(truecolor_sgr(oklab_dim(anchor, dim)))
}

/// The palette's full ramp: emphasis levels 0-3 (the renderers take
/// ramp[emphasis]).
pub fn ramp(palette_name: &str) -> Option<Vec<String>> {
    let mut out = Vec::with_capacity(4);
    for e in 0..4u8 {
        out.push(resolve(palette_name, e)?);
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
        let ramp = depth_ramp("oQs").unwrap();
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

/// Every palette carries a depth ramp, and every style it holds
/// is the one paint: a 24-bit SGR, never a cube index or a classic
/// slot (the no-fallback law, pinned on the bytes).
#[test]
fn every_palette_carries_a_depth_ramp_in_the_one_paint() {
    for p in &PALETTES {
        let ramp = depth_ramp(p.name).unwrap();
        assert_eq!(ramp.len(), 6);
        for sgr in &ramp {
            assert!(is_truecolor_sgr(sgr), "{}: {sgr:?}", p.name);
        }
    }
    assert!(depth_ramp("coffee").is_none());
}

/// The one-paint shape: `ESC[38;2;r;g;bm` with three 0..=255
/// fields - nothing shallower (no cube index, no classic slot).
fn is_truecolor_sgr(sgr: &str) -> bool {
    let Some(body) = sgr
        .strip_prefix("\x1b[38;2;")
        .and_then(|rest| rest.strip_suffix('m'))
    else {
        return false;
    };
    let mut parts = body.split(';');
    (0..3).all(|_| {
        parts
            .next()
            .is_some_and(|v| v.parse::<u8>().is_ok() && !v.is_empty())
    }) && parts.next().is_none()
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
        // The SGR names the anchor #a855f7 exactly.
        assert_eq!(r, "\x1b[38;2;168;85;247m");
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
        let r = ramp("oQs").unwrap();
        assert_eq!(r.len(), 4);
        assert_ne!(r[0], r[1]);
        assert_ne!(r[1], r[2]);
        assert_ne!(r[2], r[3]);
    }

    /// The one paint answers for every palette and emphasis, and no
    /// emphasis of any palette ever emits a shallower encoding.
    #[test]
    fn every_palette_every_emphasis_resolves_in_the_one_paint() {
        for p in &PALETTES {
            let ramp = ramp(p.name).unwrap();
            assert_eq!(ramp.len(), 4);
            for sgr in &ramp {
                assert!(is_truecolor_sgr(sgr), "{}: {sgr:?}", p.name);
                assert!(!sgr.contains("38;5;"), "no cube index: {sgr:?}");
            }
        }
    }

    /// The one-paint shape check itself: the cube index and the
    /// classic slot are refused, the 24-bit form is accepted.
    #[test]
    fn the_one_paint_shape_check_refuses_the_retired_rungs() {
        assert!(is_truecolor_sgr("\x1b[38;2;168;85;247m"));
        assert!(!is_truecolor_sgr("\x1b[38;5;135m"), "the cube index");
        assert!(!is_truecolor_sgr("\x1b[35m"), "the classic slot");
        assert!(!is_truecolor_sgr("\x1b[38;2;168;85m"), "two fields");
        assert!(!is_truecolor_sgr("\x1b[38;2;168;85;247;1m"), "four fields");
        assert!(!is_truecolor_sgr("\x1b[38;2;168;85;256m"), "out of range");
    }

    /// A missing palette is None (the caller refuses loudly).
    #[test]
    fn unknown_palette_is_none() {
        assert!(resolve("coffee", 0).is_none());
    }
}
