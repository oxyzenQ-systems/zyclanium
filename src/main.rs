// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! zyclanium - the entry point. Parses, dispatches, renders
//! errors: the dispatch-only law (the zyntralium entry shape,
//! hand-rolled where the template uses anyhow/clap - the skinny
//! diet bans both, so the one error type carries its own exit
//! code and the render is a single labeled line).
//!
//! The one file at src/ root (the source-root law); every module
//! lives in its directory below.

mod cli;
mod commands;
mod ebpf;
mod error;
mod info;
mod json;
mod output;
mod terminal;
mod theme;
mod tui;
mod update;
mod util;

#[cfg(test)]
mod test_alloc;

fn main() {
    match try_main() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            // The single render path: usage errors (exit 2) and
            // runtime failures (exit 1) both exit here, through the
            // one branded line - the error's own exit code decides
            // which, never a second render implementation. The
            // message rides the stderr lane's error red on a
            // terminal; a pipe receives the plain bytes. A usage
            // error quotes argv, and argv is untrusted input: the
            // message passes the terminal gate here, at the one
            // sink, so an escape sequence riding a flag value
            // reaches the terminal as replacement marks, never as
            // a terminal command (night-oQs-1).
            eprintln!(
                "zyclanium: {}",
                output::error(&util::terminal_safe(e.message()))
            );
            std::process::exit(e.exit_code());
        }
    }
}

fn try_main() -> Result<i32, error::Error> {
    let cli = cli::Cli::parse(std::env::args().skip(1))?;
    match commands::dispatch(&cli) {
        // The JSON lane's refusal: a script that asked for JSON
        // gets JSON on stdout even when the answer is a refusal,
        // and the exit code stays the error's own.
        Err(e) if cli.print_json => {
            println!("{}", json::error_json(e.exit_code(), e.message()));
            Ok(e.exit_code())
        }
        other => other,
    }
}
