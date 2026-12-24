// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The not-implemented-in-M0a family: every surface the owner's
//! CLI names that M0a does not carry yet answers here — non-zero
//! exit, honest message naming the milestone. NEVER a silent
//! no-op, never a fake success. The wording is the help text's
//! wording (single authority).

use crate::cli::Cli;
use crate::error::{Error, Result};

/// The honest refusal for M0b surfaces.
pub fn not_implemented(cli: &Cli) -> Result<i32> {
    let which = match &cli.command {
        Some(crate::cli::Command::ShowProcess { .. }) => "show-process",
        Some(crate::cli::Command::ShowCgroup { .. }) => "show-cgroup",
        Some(crate::cli::Command::ListAvailableCgroups) => "list-available-cgroups",
        _ => "this surface",
    };
    Err(Error::runtime(format!(
        "{which}: not implemented in M0a (the vision-tree TUI lands in M0b). \
         refusing honestly instead of pretending"
    )))
}
