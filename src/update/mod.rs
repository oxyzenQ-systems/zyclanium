// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! --check-update: the honest pending stub. The network fetch lane
//! (one time-boxed exchange, root-refused, throttled) is a later
//! milestone; M0a refuses honestly instead of pretending to check.
//! This is the ONE outbound surface zyclanium will ever carry, and
//! even it does not exist yet.

use crate::cli::Cli;
use crate::error::{Error, Result};

/// The --check-update command: honest refusal, non-zero exit.
pub fn check_update(_cli: &Cli) -> Result<i32> {
    Err(Error::runtime(
        "--check-update: not implemented in M0a (the network fetch lane is a later \
         milestone; refusing honestly instead of pretending to check)",
    ))
}
