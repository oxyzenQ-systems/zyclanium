// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The runtime color tier - the branded escape sequences every
//! runtime surface renders: main's labeled error line through the
//! STDERR lane's red wrappers, and every data surface (the doctor
//! verdict rows, the sig report, the -V version report) through the
//! STDOUT lane's role wrappers below. The capability ladder
//! underneath - the environment probe, the two lane caches, the mono
//! override - lives in [`capability`] (one concern per file, the
//! estate's split law).
//!
//! Owner color contract (the estate's output law, the zejtron
//! night-weekly-maintenance-2 palette): error red #FF5A5A
//! (255,90,90), warning yellow #FFEB3C (255,235,60), status green
//! #50FA7B (80,250,123). Brand purple #A855F7 carries the report
//! frame: every report surface opens with the `━━━ ... ━━━` banner
//! in bold purple, and the `-V` version-report header keeps its
//! seat. The bold wrappers are the verdict seats: status tokens and
//! verdict words ride the bold tiers, keys stay plain - keys are the
//! frame, never the paint.
//!
//! Every wrapper short-circuits Mono to the plain message - no
//! escape concatenation, no styled bytes that would never render,
//! piped output stays byte-clean for grep.

mod capability;

pub(crate) use capability::{
    ColorCapability, capability, disable_color, mono_overridden, stdout_capability,
};

/// Error red RGB: #FF5A5A (255,90,90) - the owner's error tier.
#[cfg(test)]
const ERROR_RGB: (u8, u8, u8) = (255, 90, 90);

/// Status green RGB: #50FA7B (80,250,123) - affirmative verdicts.
#[cfg(test)]
const OK_RGB: (u8, u8, u8) = (80, 250, 123);

/// Brand purple RGB: #A855F7 (168,85,247) - the report frame tier
/// (the banner, the -V header).
#[cfg(test)]
const BRAND_RGB: (u8, u8, u8) = (168, 85, 247);

/// Calm grey RGB: #8B8B8B (139,139,139) - the grammar tier (the
/// help's synopses, flag spellings, and placeholder tokens).
#[cfg(test)]
const GREY_RGB: (u8, u8, u8) = (139, 139, 139);

/// Warning yellow RGB: #FFEB3C (255,235,60) - the advisory tier (the
/// doctor's "Root: NO" posture, the warning mark).
#[cfg(test)]
const WARN_RGB: (u8, u8, u8) = (255, 235, 60);

/// The owner's color tiers on the runtime lane. Each tier carries its
/// RGB constant (the source of truth) and its static 24-bit escape
/// strings - the consistency test below pins them together. Grey and Warn arrived with the zyntralium
/// help/doctor parity (the grammar tier and the advisory tier the
/// reference's reports ride).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tier {
    Error,
    Ok,
    Warn,
    Brand,
    Grey,
}

impl Tier {
    /// Test-side accessors: the constants above are cfg(test), so
    /// these ride the same gate (the consistency test reads the
    /// source-of-truth values through them).
    #[cfg(test)]
    fn rgb(self) -> (u8, u8, u8) {
        match self {
            Tier::Error => ERROR_RGB,
            Tier::Ok => OK_RGB,
            Tier::Warn => WARN_RGB,
            Tier::Brand => BRAND_RGB,
            Tier::Grey => GREY_RGB,
        }
    }

    /// The foreground escape prefix for this tier at this capability,
    /// bold or regular. Enumerated as static strings - no runtime
    /// formatting, no allocation, and the RGB/256 constants above
    /// stay pinned to the literals by the consistency test.
    fn open(self, cap: ColorCapability, bold: bool) -> &'static str {
        match (cap, self, bold) {
            (ColorCapability::TrueColor, Tier::Error, false) => "\x1b[38;2;255;90;90m",
            (ColorCapability::TrueColor, Tier::Error, true) => "\x1b[1;38;2;255;90;90m",
            (ColorCapability::TrueColor, Tier::Ok, false) => "\x1b[38;2;80;250;123m",
            (ColorCapability::TrueColor, Tier::Ok, true) => "\x1b[1;38;2;80;250;123m",
            (ColorCapability::TrueColor, Tier::Brand, false) => "\x1b[38;2;168;85;247m",
            (ColorCapability::TrueColor, Tier::Brand, true) => "\x1b[1;38;2;168;85;247m",
            (ColorCapability::TrueColor, Tier::Warn, false) => "\x1b[38;2;255;235;60m",
            (ColorCapability::TrueColor, Tier::Warn, true) => "\x1b[1;38;2;255;235;60m",
            (ColorCapability::TrueColor, Tier::Grey, false) => "\x1b[38;2;139;139;139m",
            (ColorCapability::TrueColor, Tier::Grey, true) => "\x1b[1;38;2;139;139;139m",
            (ColorCapability::Mono, _, _) => "",
        }
    }
}

/// The reset sequence for a known capability: the same bytes the lane
/// wrappers pair with their opens, so one capability governs the
/// whole painted segment. Empty in Mono and under the mono override,
/// so piped output never carries stray escape bytes.
fn reset_for(cap: ColorCapability) -> &'static str {
    match cap {
        ColorCapability::Mono => "",
        _ if mono_overridden() => "",
        _ => "\x1b[0m",
    }
}

/// Wrap `msg` in the tier's color (regular weight) on the STDERR
/// lane. Plain text when color is off.
fn wrap(msg: &str, tier: Tier) -> String {
    wrap_on(msg, tier, capability())
}

/// Wrap `msg` in the tier's color for a known capability - the one
/// paint point every lane's wrapper rides. Plain text in Mono and
/// under the mono override; the open and the reset always ride the
/// same capability, so a painted segment never mixes rungs.
fn wrap_on(msg: &str, tier: Tier, cap: ColorCapability) -> String {
    match cap {
        ColorCapability::Mono => msg.to_owned(),
        _ if mono_overridden() => msg.to_owned(),
        _ => format!("{}{msg}{}", tier.open(cap, false), reset_for(cap)),
    }
}

/// Wrap `msg` in error red (regular weight) on the STDERR lane.
/// main's labeled error line is the seat.
pub(crate) fn error(msg: &str) -> String {
    wrap(msg, Tier::Error)
}

/// Wrap `msg` in BOLD error red for the STDOUT lane - the negative
/// verdict token seat (the doctor's FAIL).
pub(crate) fn error_bold_out(msg: &str) -> String {
    let cap = stdout_capability();
    match cap {
        ColorCapability::Mono => msg.to_owned(),
        _ if mono_overridden() => msg.to_owned(),
        _ => format!("{}{msg}{}", Tier::Error.open(cap, true), reset_for(cap)),
    }
}

/// Wrap `msg` in status green (regular weight) for the STDOUT lane -
/// the affirmative verdict seat.
pub(crate) fn ok_out(msg: &str) -> String {
    wrap_on(msg, Tier::Ok, stdout_capability())
}

/// Wrap `msg` in BOLD status green for the STDOUT lane - the verdict
/// word seat (the Depth-matrix line on the -V report).
pub(crate) fn ok_bold_out(msg: &str) -> String {
    let cap = stdout_capability();
    match cap {
        ColorCapability::Mono => msg.to_owned(),
        _ if mono_overridden() => msg.to_owned(),
        _ => format!("{}{msg}{}", Tier::Ok.open(cap, true), reset_for(cap)),
    }
}

/// Wrap `msg` in brand purple (regular weight) for the STDOUT lane -
/// the `-V` version-report header's seat.
pub(crate) fn brand_out(msg: &str) -> String {
    wrap_on(msg, Tier::Brand, stdout_capability())
}

/// Wrap `msg` in BOLD brand purple for the STDOUT lane - the report
/// banner seat. The banner is the family's report frame: one title
/// line, one purple, every report surface.
pub(crate) fn brand_bold_out(msg: &str) -> String {
    let cap = stdout_capability();
    match cap {
        ColorCapability::Mono => msg.to_owned(),
        _ if mono_overridden() => msg.to_owned(),
        _ => format!("{}{msg}{}", Tier::Brand.open(cap, true), reset_for(cap)),
    }
}

/// Wrap `msg` in calm grey (regular weight) for the STDOUT lane - the
/// grammar tier: the help's synopses, flag spellings, and placeholder
/// tokens ("grammar is grey, content stays default").
pub(crate) fn grey_out(msg: &str) -> String {
    wrap_on(msg, Tier::Grey, stdout_capability())
}

/// Wrap `msg` in BOLD warning yellow for the STDOUT lane - the
/// advisory verdict seat (the doctor's "NO" on a non-fatal posture).
pub(crate) fn warn_bold_out(msg: &str) -> String {
    let cap = stdout_capability();
    match cap {
        ColorCapability::Mono => msg.to_owned(),
        _ if mono_overridden() => msg.to_owned(),
        _ => format!("{}{msg}{}", Tier::Warn.open(cap, true), reset_for(cap)),
    }
}

/// One labeled field row of a banner report (the zyntralium doctor
/// geometry): a two-space indent and the label (colon included)
/// left-padded so the value column always starts at column 14. Every
/// banner field surface renders through this one primitive, so the
/// rows cannot drift apart and a label longer than the column degrades
/// gracefully (one space after the longest label, never swallowed
/// whitespace).
pub(crate) fn field(label: &str, value: &str) -> String {
    format!("  {label:<11} {value}")
}

/// Like `println!` but never panics on a broken or closed stdout
/// pipe (the family's `println_safe!` law). Rust ignores SIGPIPE, so
/// a reader exiting early (`zyclanium --help | head -2`) would turn
/// `println!` into a panic with exit 101; here the write error is
/// discarded, the report is cut at the pipe boundary, and the process
/// keeps its intended exit code.
pub(crate) fn println_safe(line: &str) {
    use std::io::Write as _;
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(line.as_bytes());
    let _ = out.write_all(b"\n");
    let _ = out.flush();
}

/// The report println - ONE spelling for every shipped surface
/// (night-cybermaster-3): it formats like `println!` and writes
/// through [`println_safe`], so a reader that leaves early (a
/// witness row's `grep -q`, `zyclanium status | head -1`) cuts the
/// report at the pipe boundary. The raw `println!` still panics on
/// that closed pipe with exit 101, which is exactly how the
/// kernel-witness lane caught the status report.
#[macro_export]
macro_rules! outln {
    ($($arg:tt)*) => {
        $crate::output::println_safe(&format!($($arg)*))
    };
}

/// The report banner: the family's one title-line shape, the
/// `━━━ <title> ━━━` in bold purple. Every report surface opens
/// with this exact frame - doctor, sig, every future report - so the
/// family reads as one family.
pub(crate) fn banner(title: &str) -> String {
    brand_bold_out(&format!("━━━ {title} ━━━"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hermeticity law: the test binary renders Mono, so every
    /// wrapper is the identity here, whatever the host terminal.
    #[test]
    fn the_test_build_renders_plain_bytes() {
        assert_eq!(
            banner("zyclanium signature — depth matrix"),
            "━━━ zyclanium signature — depth matrix ━━━"
        );
        assert_eq!(brand_out("header"), "header");
        assert_eq!(ok_out("ok"), "ok");
        assert_eq!(error("boom"), "boom");
        assert_eq!(error_bold_out("FAIL"), "FAIL");
        assert_eq!(grey_out("grammar"), "grammar");
        assert_eq!(warn_bold_out("NO"), "NO");
        // The field row geometry: value column at 14 (2 + 11 + 1).
        assert_eq!(field("Kernel:", "6.8.0"), "  Kernel:     6.8.0");
        assert_eq!(
            field("A-label-over-11:", "x"),
            "  A-label-over-11: x",
            "a long label degrades to one space, never swallowed"
        );
    }

    /// The tier table's pins: every static escape is the documented
    /// encoding of its tier's RGB constant - the consistency test that
    /// keeps the literals and the constants from drifting apart - and
    /// the ONE-PAINT law: no tier ever opens a shallower rung.
    #[test]
    fn the_tier_literals_match_the_constants() {
        let build = |rgb: (u8, u8, u8)| format!("\x1b[38;2;{};{};{}m", rgb.0, rgb.1, rgb.2);
        let build_bold = |rgb: (u8, u8, u8)| format!("\x1b[1;38;2;{};{};{}m", rgb.0, rgb.1, rgb.2);
        for tier in [Tier::Error, Tier::Ok, Tier::Warn, Tier::Brand, Tier::Grey] {
            assert_eq!(
                tier.open(ColorCapability::TrueColor, false),
                build(tier.rgb()),
                "truecolor regular: {tier:?}"
            );
            assert_eq!(
                tier.open(ColorCapability::TrueColor, true),
                build_bold(tier.rgb()),
                "truecolor bold: {tier:?}"
            );
            // Mono paints nothing: a pipe never carries an escape.
            assert_eq!(tier.open(ColorCapability::Mono, false), "");
            assert_eq!(tier.open(ColorCapability::Mono, true), "");
        }
    }

    /// The banner shape: the exact family frame.
    #[test]
    fn the_banner_is_the_family_frame() {
        assert_eq!(banner("doctor"), "━━━ doctor ━━━");
    }
}
