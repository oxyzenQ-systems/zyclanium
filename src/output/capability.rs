// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The capability ladder - environment detection and the two lane
//! caches (the zejtron night-improve-37/night-weekly-maintenance-2
//! ladder, ported whole so every sibling tool renders the same
//! answer to the same environment).
//!
//! Capability ladder, the estate's table sized honestly:
//!
//! | Capability | Detection | Encoding |
//! |---|---|---|
//! | TrueColor | `COLORTERM=truecolor/24bit`, `TERM` contains `-direct`/`-truecolor`, or `TERM` names a truecolor-native terminal (alacritty, kitty, ghostty, wezterm, foot, contour) | 24-bit RGB escape |
//! | Color256 | `TERM` contains `256color` | nearest xterm-256 cube index |
//! | Color16 | `CLICOLOR_FORCE=1` with `TERM=dumb`/unset/unrecognized - the forced lane's floor, never a probe verdict | classic ANSI slots, the netrunner SGRs (the palette renders back to VT100) |
//! | Mono | `NO_COLOR`, `CLICOLOR=0`, `TERM=dumb`/unset, or the stream not a TTY (unless `CLICOLOR_FORCE=1`) | plain text |
//!
//! There is still no probe-driven 16-color rung: an unrecognized
//! `TERM` would make a 16-color guess a lie on the very terminals
//! the rung claims to serve, and Mono (plain text) is the only
//! honest output there. The one Color16 seat is the forced lane's
//! floor: `CLICOLOR_FORCE=1` is a promise, and the classic slots
//! render on every terminal back to VT100, so the forced lane never
//! garbles and never lands Mono.
//!
//! Two lanes, one ladder: zyclanium renders through two output
//! streams, and each lane anchors the ladder on its own stream. The
//! STDERR lane (main's labeled error line) anchors on stderr's
//! TTY-ness: a `zyclanium ... | grep` pipe on stdout must not cost
//! the error lane its color. The STDOUT lane (every data surface:
//! doctor, status, sig, -V) anchors on stdout's TTY-ness through
//! [`stdout_capability`], so a piped stdout renders plain bytes even
//! when stderr keeps its lane - the zero-escape invariant holds on
//! both streams, in both piped combinations. `CLICOLOR_FORCE=1`
//! re-arms either lane for the wrapper scripts and CI logs that
//! capture a stream away from a terminal.
//!
//! The test build's hermeticity law (the TTY-vs-suite defect): the
//! two lane caches below return Mono unconditionally under `cfg(test)`,
//! so the test binary renders the exact plain bytes the unit pins
//! assert whatever host it runs on - the owner's truecolor TTY, a
//! piped CI runner, `NO_COLOR=1`, or `CLICOLOR_FORCE=1`. `cfg(test)`
//! exists only in test compilations, so the shipped binary probes
//! the environment exactly as the ladder documents: product output
//! behavior is untouched.

use std::io::IsTerminal;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// The color capability this process renders with, detected once.
/// `Color16` is the forced lane's floor only (see the module doc): a
/// probe verdict never lands there, so a plain `TERM` stays Mono and
/// only `CLICOLOR_FORCE=1` over a probe-dead `TERM` reaches the
/// classic palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColorCapability {
    TrueColor,
    Color256,
    Color16,
    Mono,
}

/// Pure capability classification: the ladder as data, testable
/// without env mutation. Production reads the real environment once
/// through [`capability`] (the stderr lane) and [`stdout_capability`]
/// (the stdout lane) - the stream's own TTY-ness is the only input
/// that differs between the two lanes.
pub(crate) fn classify(
    no_color: bool,
    clicolor_zero: bool,
    clicolor_force: bool,
    colorterm: Option<&str>,
    term: Option<&str>,
    stream_tty: bool,
) -> ColorCapability {
    if no_color {
        return ColorCapability::Mono;
    }
    if clicolor_zero {
        return ColorCapability::Mono;
    }
    if !clicolor_force && !stream_tty {
        return ColorCapability::Mono;
    }
    let term = term.unwrap_or("");
    if term == "dumb" || term.is_empty() {
        // The forced lane's floor: CLICOLOR_FORCE=1 promised color, so
        // a probe-dead TERM must not veto the promise. The classic
        // palette renders on every terminal back to VT100 - the
        // forced lane lands Color16, never Mono.
        if clicolor_force {
            return ColorCapability::Color16;
        }
        return ColorCapability::Mono;
    }
    let colorterm_truecolor =
        matches!(colorterm, Some(c) if c.eq_ignore_ascii_case("truecolor") || c == "24bit");
    let term_native_truecolor = [
        "alacritty",
        "kitty",
        "ghostty",
        "wezterm",
        "foot",
        "contour",
    ]
    .iter()
    .any(|name| term.contains(name));
    if colorterm_truecolor
        || term.contains("-direct")
        || term.contains("-truecolor")
        || term_native_truecolor
    {
        return ColorCapability::TrueColor;
    }
    if term.contains("256color") {
        return ColorCapability::Color256;
    }
    // Unrecognized non-dumb TERM: the non-forced ladder keeps the
    // documented Mono stance (a 16-color guess would be a lie on the
    // very terminals it claims to serve); the forced lane takes the
    // classic-palette floor instead.
    if clicolor_force {
        return ColorCapability::Color16;
    }
    ColorCapability::Mono
}

/// The detected capability, cached for the process lifetime. The
/// environment cannot change mid-run in any honest terminal session,
/// so one detection is one truth. Test builds short-circuit to Mono
/// before the probe - the hermeticity law in the module doc.
pub(crate) fn capability() -> ColorCapability {
    static CAPABILITY: OnceLock<ColorCapability> = OnceLock::new();
    *CAPABILITY.get_or_init(|| {
        // The hermeticity law: the test binary renders Mono, period -
        // whatever the host TTY, NO_COLOR, or CLICOLOR_FORCE say. The
        // suite pins plain bytes; a real terminal must not repaint
        // them. The shipped binary never sees cfg(test).
        if cfg!(test) {
            return ColorCapability::Mono;
        }
        let env_flag = |key: &str| std::env::var_os(key).is_some_and(|v| !v.is_empty());
        let env_value = |key: &str| std::env::var(key).ok();
        classify(
            env_flag("NO_COLOR"),
            env_flag("CLICOLOR") && std::env::var("CLICOLOR").is_ok_and(|v| v == "0"),
            color_forced(),
            env_value("COLORTERM").as_deref(),
            env_value("TERM").as_deref(),
            std::io::stderr().is_terminal(),
        )
    })
}

/// The detected capability for the STDOUT lane, cached for the
/// process lifetime. The data surfaces speak through stdout, so their
/// paint decisions anchor on stdout's own TTY-ness - the same env
/// ladder, the stream's own verdict. A piped stdout renders plain
/// bytes even when stderr keeps its lane, so piped output carries
/// zero escape bytes regardless of what stderr is doing. Test builds
/// short-circuit to Mono before the probe - the same hermeticity law
/// as [`capability`].
pub(crate) fn stdout_capability() -> ColorCapability {
    static CAPABILITY: OnceLock<ColorCapability> = OnceLock::new();
    *CAPABILITY.get_or_init(|| {
        // The hermeticity law: see [`capability`] - the test binary
        // renders Mono, the shipped binary probes as always.
        if cfg!(test) {
            return ColorCapability::Mono;
        }
        let env_flag = |key: &str| std::env::var_os(key).is_some_and(|v| !v.is_empty());
        let env_value = |key: &str| std::env::var(key).ok();
        classify(
            env_flag("NO_COLOR"),
            env_flag("CLICOLOR") && std::env::var("CLICOLOR").is_ok_and(|v| v == "0"),
            color_forced(),
            env_value("COLORTERM").as_deref(),
            env_value("TERM").as_deref(),
            std::io::stdout().is_terminal(),
        )
    })
}

/// The process-wide mono override: an explicit in-band ask for plain
/// bytes - the `--no-color` flag - forces BOTH lanes Mono no matter
/// what the ladders detected or cached. The flag is a promise to the
/// pipe, and a promise beats a probe: paint points consult this
/// switch before any tier opens.
static MONO_OVERRIDE: AtomicBool = AtomicBool::new(false);

/// Force plain bytes for the rest of the process: every tier wrapper
/// on both lanes becomes the identity, and no paint gate reports
/// paintable. Idempotent; there is no re-arm (an explicit ask for
/// plain output stays plain).
pub(crate) fn disable_color() {
    MONO_OVERRIDE.store(true, Ordering::Relaxed);
}

/// The mono override's read side: the wrappers and the paint gate in
/// the output root consult this before any tier opens.
pub(crate) fn mono_overridden() -> bool {
    MONO_OVERRIDE.load(Ordering::Relaxed)
}

/// The CLICOLOR_FORCE contract: any non-empty value except "0".
/// One predicate, two consumers - the capability probe and the help
/// surface's stdout gate (the force flag promises color bytes even
/// when the stream is captured away from a terminal).
pub(crate) fn color_forced() -> bool {
    std::env::var("CLICOLOR_FORCE")
        .ok()
        .is_some_and(|v| !v.is_empty() && v != "0")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ladder as data: every documented rung, named.
    #[test]
    fn the_ladder_classifies_the_documented_rungs() {
        // NO_COLOR wins over everything.
        assert_eq!(
            classify(
                true,
                false,
                false,
                Some("truecolor"),
                Some("xterm-truecolor"),
                true
            ),
            ColorCapability::Mono
        );
        // CLICOLOR=0 wins over a TTY.
        assert_eq!(
            classify(false, true, false, None, Some("xterm-256color"), true),
            ColorCapability::Mono
        );
        // No TTY, no force: Mono (the zero-escape pipe invariant).
        assert_eq!(
            classify(false, false, false, None, Some("xterm-256color"), false),
            ColorCapability::Mono
        );
        // COLORTERM=truecolor over a TTY.
        assert_eq!(
            classify(false, false, false, Some("truecolor"), Some("xterm"), true),
            ColorCapability::TrueColor
        );
        // TERM names a truecolor-native terminal.
        assert_eq!(
            classify(false, false, false, None, Some("alacritty"), true),
            ColorCapability::TrueColor
        );
        // 256color rung.
        assert_eq!(
            classify(false, false, false, None, Some("xterm-256color"), true),
            ColorCapability::Color256
        );
        // The forced lane's floor: a probe-dead TERM under a force
        // promise lands Color16, never Mono.
        assert_eq!(
            classify(false, false, true, None, Some("dumb"), false),
            ColorCapability::Color16
        );
        assert_eq!(
            classify(false, false, true, None, None, false),
            ColorCapability::Color16
        );
        // An unrecognized TERM without force stays Mono (the honest
        // stance: no 16-color guesses).
        assert_eq!(
            classify(false, false, false, None, Some("weirdterm"), true),
            ColorCapability::Mono
        );
    }

    /// The whole matrix (ZX23): every combination of the three
    /// flags, five COLORTERM values, nine TERM values and both
    /// stream states - 1,440 rows - against an oracle written as
    /// plain precedence rules, plus the four invariants that make
    /// the ladder a ladder. A change to `classify` that breaks any
    /// row of the environment table above fails here by row.
    #[test]
    fn the_full_environment_matrix_matches_the_ladder() {
        let flags = [false, true];
        let colorterms = [
            None,
            Some("truecolor"),
            Some("24bit"),
            Some("TRUECOLOR"),
            Some("maybe"),
        ];
        let terms = [
            None,
            Some("dumb"),
            Some(""),
            Some("xterm-256color"),
            Some("xterm"),
            Some("weirdterm"),
            Some("xterm-direct"),
            Some("foot"),
            Some("screen-256color"),
        ];
        let mut rows = 0usize;
        for no_color in flags {
            for clicolor_zero in flags {
                for force in flags {
                    for colorterm in colorterms {
                        for term in terms {
                            for tty in flags {
                                rows += 1;
                                let got =
                                    classify(no_color, clicolor_zero, force, colorterm, term, tty);
                                // The oracle: the ladder read top to bottom.
                                let term_s = term.unwrap_or("");
                                let want = if no_color || clicolor_zero || (!tty && !force) {
                                    ColorCapability::Mono
                                } else if term_s == "dumb" || term_s.is_empty() {
                                    if force {
                                        ColorCapability::Color16
                                    } else {
                                        ColorCapability::Mono
                                    }
                                } else if matches!(
                                    colorterm,
                                    Some("truecolor") | Some("24bit") | Some("TRUECOLOR")
                                ) || ["-direct", "foot"]
                                    .iter()
                                    .any(|m| term_s.contains(m))
                                {
                                    ColorCapability::TrueColor
                                } else if term_s.contains("256color") {
                                    ColorCapability::Color256
                                } else if force {
                                    ColorCapability::Color16
                                } else {
                                    ColorCapability::Mono
                                };
                                assert_eq!(
                                    got, want,
                                    "NO_COLOR={no_color} CLICOLOR=0={clicolor_zero} FORCE={force} \
                                     COLORTERM={colorterm:?} TERM={term:?} TTY={tty}"
                                );
                                // Invariants 1 and 2: NO_COLOR and CLICOLOR=0
                                // each win over every other input.
                                if no_color || clicolor_zero {
                                    assert_eq!(got, ColorCapability::Mono);
                                }
                                // Invariant 3: a pipe without a promise is plain.
                                if !tty && !force && !no_color && !clicolor_zero {
                                    assert_eq!(got, ColorCapability::Mono);
                                }
                                // Invariant 4: the probe alone never guesses 16 colors.
                                if !force {
                                    assert_ne!(got, ColorCapability::Color16);
                                }
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(rows, 2 * 2 * 2 * 5 * 9 * 2, "the matrix is exhaustive");
    }

    /// The mono override beats a detected capability (the flag is a
    /// promise to the pipe).
    #[test]
    fn the_override_is_idempotent_and_sticky() {
        disable_color();
        assert!(mono_overridden());
        disable_color();
        assert!(mono_overridden());
    }
}
