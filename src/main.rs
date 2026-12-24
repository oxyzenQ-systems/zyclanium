// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! zyclanium — the entry point. M0a stage: the module tree is being
//! wired; this file grows with each commit until it is the full
//! dispatch surface.

mod cli;
mod ebpf;
mod error;
mod util;

fn main() {
    println!("zyclanium: skeleton boot (M0a in progress)");
}
