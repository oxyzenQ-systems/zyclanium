// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! sig: the provenance report. M0a carries the honest minimal
//! shape — the binary's identity stamps (version, build hash,
//! build time, eBPF lane) and the commit-signature policy
//! declaration. The depth-matrix signature ladder (the lineage's
//! six-depth report) is a later milestone, claimed as pending
//! here, never faked.

use crate::cli::Cli;
use crate::error::Result;

/// The sig command.
pub fn sig(cli: &Cli) -> Result<i32> {
    let report = crate::info::version_report();
    println!("{report}");
    println!(
        "signature ladder: pending (the depth-matrix report is a later milestone; \
         M0a ships identity stamps only, honestly)"
    );
    if cli.print_json {
        // sig's JSON shape: the identity fields, flat.
        let json = crate::json::sig_json();
        println!("{json}");
    }
    Ok(0)
}
