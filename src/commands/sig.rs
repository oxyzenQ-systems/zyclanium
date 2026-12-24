// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! sig: the depth-matrix self-check (the zejtron
//! night-signature-1 surface, ported to the zyclanium estate). The
//! verb collects the six depths from the running binary (see
//! [`crate::info::signature`]) and renders the matrix - human text
//! or one JSON line - then maps the verdict class to the exit code:
//! AUTHENTIC exits 0 (the unavailable depths named in the verdict,
//! never counted as refusals); UNSIGNED and TAMPERED both exit 1 as
//! a runtime failure with the labeled error line - the unsigned
//! class names the missing provenance link (the integrity depths all
//! green), the tamper class names the contradicting depth. Usage
//! errors stay exit 2 above this module, help/version stay 0 - the
//! estate's exit-code law is untouched.

use crate::cli::Cli;
use crate::error::{Error, Result};

/// The sig command.
pub fn sig(cli: &Cli) -> Result<i32> {
    let matrix = crate::info::signature::collect();
    if cli.print_json {
        println!("{}", crate::info::signature::matrix_json(&matrix));
    } else {
        println!("{}", crate::info::signature::matrix_report(&matrix));
    }
    // The exit law rides its named predicate: only the authentic
    // class exits 0. The match below names the failing class's own
    // truth - never a panic, never a silent pass.
    if !matrix.is_authentic() {
        let message = match matrix.verdict {
            crate::info::signature::SigVerdict::Unsigned => format!(
                "SIGNATURE: UNSIGNED ({}/6 depths verified) - a missing provenance link, \
                 not a modification; releases still bind to signed commits/tags",
                matrix.verified
            ),
            crate::info::signature::SigVerdict::Tampered => match matrix.refused {
                Some((depth, reason)) => format!("SIGNATURE: TAMPERED ({depth}: {reason})"),
                None => "SIGNATURE: TAMPERED (no depth named - report the shape)".to_owned(),
            },
            crate::info::signature::SigVerdict::Authentic => {
                "SIGNATURE: AUTHENTIC reached the error surface".to_owned()
            }
        };
        return Err(Error::runtime(message));
    }
    Ok(0)
}
