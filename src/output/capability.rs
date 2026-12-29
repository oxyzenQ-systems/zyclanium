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
//! | TrueColor | any stream that may carry escapes: a TTY over a non-dumb `TERM`, or `CLICOLOR_FORCE=1` | 24-bit RGB escape |
//! | Mono | `NO_COLOR`, `CLICOLOR=0`, `TERM=dumb`/unset without a force, or the stream not a TTY (unless `CLICOLOR_FORCE=1`) | plain text |
//!
//! ONE PAINT, FOREVER: the OKLab color pipeline (src/theme/colors.rs)
//! emits 24-bit SGR and nothing else. There is no 256-color cube
//! rung and no 16-color classic rung - the owner's decision: one
//! default, hardcoded forever. A terminal that cannot render 24-bit
//! SGR shows its own nearest color; the ladder never guesses a
//! shallower encoding for it. The only remaining question the
//! ladder answers is whether the stream may carry escapes at all:
//! a pipe, a dumb terminal, or an explicit NO_COLOR gets plain
//! bytes, always.
//!
use std::io::IsTerminal;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// The color capability this process renders with, detected once.
/// Two rungs: the one paint (24-bit SGR) or plain bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColorCapability {
    TrueColor,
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
    term: Option<&str>,
    stream_tty: bool,
) -> ColorCapability {
    if no_color || clicolor_zero {
        return ColorCapability::Mono;
    }
    if !clicolor_force && !stream_tty {
        return ColorCapability::Mono;
    }
    let term = term.unwrap_or("");
    if term == "dumb" || term.is_empty() {
        // A probe-dead TERM paints only under the force promise
        // (CLICOLOR_FORCE=1 promised color, and a promise beats a
        // probe); otherwise a dumb terminal gets plain bytes.
        if clicolor_force {
            return ColorCapability::TrueColor;
        }
        return ColorCapability::Mono;
    }
    ColorCapability::TrueColor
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
            classify(true, false, false, Some("xterm"), true),
            ColorCapability::Mono
        );
        // CLICOLOR=0 wins over a TTY.
        assert_eq!(
            classify(false, true, false, Some("xterm-256color"), true),
            ColorCapability::Mono
        );
        // No TTY, no force: Mono (the zero-escape pipe invariant).
        assert_eq!(
            classify(false, false, false, Some("xterm-256color"), false),
            ColorCapability::Mono
        );
        // Any non-dumb TERM over a TTY paints the one paint - the
        // 256-color terminal included (no cube rung exists).
        assert_eq!(
            classify(false, false, false, Some("xterm-256color"), true),
            ColorCapability::TrueColor
        );
        assert_eq!(
            classify(false, false, false, Some("weirdterm"), true),
            ColorCapability::TrueColor
        );
        // A dumb or unset TERM stays plain without a promise.
        assert_eq!(
            classify(false, false, false, Some("dumb"), true),
            ColorCapability::Mono
        );
        assert_eq!(
            classify(false, false, false, None, true),
            ColorCapability::Mono
        );
        // The forced lane's promise: color over a probe-dead TERM
        // and over a pipe - the same one paint, never a shallower rung.
        assert_eq!(
            classify(false, false, true, Some("dumb"), false),
            ColorCapability::TrueColor
        );
        assert_eq!(
            classify(false, false, true, None, false),
            ColorCapability::TrueColor
        );
    }

    /// The whole matrix: every combination of the three flags, nine
    /// TERM values and both stream states - 144 rows - against an
    /// oracle written as plain precedence rules, plus the three
    /// invariants that make the ladder a ladder. A change to
    /// `classify` that breaks any row fails here by row.
    #[test]
    fn the_full_environment_matrix_matches_the_ladder() {
        let flags = [false, true];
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
                    for term in terms {
                        for tty in flags {
                            rows += 1;
                            let got = classify(no_color, clicolor_zero, force, term, tty);
                            // The oracle: the ladder read top to bottom.
                            let term_s = term.unwrap_or("");
                            let want = if no_color || clicolor_zero || (!tty && !force) {
                                ColorCapability::Mono
                            } else if term_s == "dumb" || term_s.is_empty() {
                                if force {
                                    ColorCapability::TrueColor
                                } else {
                                    ColorCapability::Mono
                                }
                            } else {
                                ColorCapability::TrueColor
                            };
                            assert_eq!(
                                got, want,
                                "NO_COLOR={no_color} CLICOLOR=0={clicolor_zero} FORCE={force} \
                                 TERM={term:?} TTY={tty}"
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
                        }
                    }
                }
            }
        }
        assert_eq!(rows, 2 * 2 * 2 * 9 * 2, "the matrix is exhaustive");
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
