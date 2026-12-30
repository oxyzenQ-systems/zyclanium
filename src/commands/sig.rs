// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
// OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.

//! sig: the depth-matrix self-check (the zejtron
//! night-signature-1 surface, ported to the zyclanium estate). The
//! verb collects the six depths from the running binary (see
//! [`crate::info::signature`]) and renders the matrix - human text
//! or one JSON line. night-focus-1 (the zyntralium parity, its
//! sig_report::run shape): the report IS the verdict surface - it
//! prints and the exit code carries the class, with no second
//! labeled error line repeating what the verdict line just said
//! (zyclanium's old runtime-error lane printed the verdict twice on
//! every non-authentic host). AUTHENTIC exits 0 (the unavailable
//! depths named in the verdict, never counted as refusals); UNSIGNED
//! and TAMPERED both exit 1 - the unsigned class names the missing
//! provenance link (the integrity depths all green), the tamper
//! class names the contradicting depth. Usage errors stay exit 2
//! above this module, help/version stay 0 - the estate's exit-code
//! law is untouched.

use crate::cli::Cli;
use crate::error::Result;

/// The sig command.
pub fn sig(cli: &Cli) -> Result<i32> {
    let matrix = crate::info::signature::collect_with(cli.expect_b3.as_deref());
    if cli.print_json {
        crate::outln!("{}", crate::info::signature::matrix_json(&matrix));
    } else {
        crate::outln!("{}", crate::info::signature::matrix_report(&matrix));
    }
    // The exit law rides its named predicate: only the authentic
    // class exits 0, and the report above already named the class.
    Ok(i32::from(!matrix.is_authentic()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// night-focus-1: the report is the verdict surface. The command
    /// answers Ok on every verdict class (a second labeled error line
    /// would repeat the verdict the report just printed - the
    /// zyntralium shape prints once and lets the exit code speak).
    #[test]
    fn the_report_is_the_verdict_surface() {
        let cli = crate::cli::Cli {
            print_json: false,
            ..crate::cli::Cli::default()
        };
        let matrix = crate::info::signature::collect_with(None);
        let want = i32::from(!matrix.is_authentic());
        assert_eq!(sig(&cli).unwrap(), want);
    }
}
