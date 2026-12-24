// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! zyclanium — the entry point. Parses, dispatches, renders
//! errors. The one file at src/ root (the source-root law); every
//! module lives in its directory below.

mod cli;
mod commands;
mod ebpf;
mod error;
mod info;
mod json;
mod terminal;
mod theme;
mod update;
mod util;

fn main() {
    let cli = match cli::Cli::parse(std::env::args().skip(1)) {
        Ok(cli) => cli,
        Err(e) => {
            eprintln!("zyclanium: {}", e.message());
            std::process::exit(e.exit_code());
        }
    };

    match commands::dispatch(&cli) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("zyclanium: {}", e.message());
            std::process::exit(e.exit_code());
        }
    }
}
