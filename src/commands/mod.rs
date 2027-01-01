// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The command dispatch: argv (already parsed by cli) to handler.
//! Every handler returns an exit code; main only renders errors.

pub mod cgroups;
pub mod doctor;
pub mod focused;
pub mod run;
pub mod sig;
pub mod status;

use crate::cli::{Cli, Command};
use crate::error::Result;

/// Dispatch the parsed command line. Returns the process exit code.
pub fn dispatch(cli: &Cli) -> Result<i32> {
    // --no-color is a promise to the pipe: force BOTH lanes Mono
    // before any surface renders (the estate law - a promise beats a
    // probe). Idempotent; there is no re-arm.
    if cli.no_color {
        crate::output::disable_color();
    }

    // help/version short-circuits (already stripped by the parser).
    if cli.help_requested {
        crate::info::help::print_reference(cli.help_topic.as_deref());
        return Ok(0);
    }
    if cli.version_requested {
        crate::info::print_version_report();
        return Ok(0);
    }

    // --reset-terminal: the emergency lane, an early return (the
    // cosmostrix lineage semantics). A broken terminal gets its
    // recovery FIRST — the flag never falls through to another
    // surface (a user pasting the rescue command into an
    // unusable terminal must not receive an event stream, a
    // doctor report, or a refusal). The reset itself prints
    // nothing after its layers: the clean screen is the message.
    if cli.reset_terminal {
        crate::terminal::reset::reset_terminal_emergency();
        return Ok(0);
    }

    // The dormant lane refuses every eBPF-touching command before
    // dispatch — the honest refusal, never a silent no-op.
    let dormant = crate::ebpf::lane() == crate::ebpf::Lane::Dormant;
    match &cli.command {
        None if dormant => Err(crate::error::Error::runtime(
            "the event stream needs the eBPF lane; this is a dormant build \
             (--no-default-features). refusing honestly",
        )),
        None => run::run(cli),
        Some(Command::Attach) if dormant => Err(crate::error::Error::runtime(
            "attach needs the eBPF lane; this is a dormant build \
             (--no-default-features). refusing honestly",
        )),
        #[cfg(feature = "ebpf")]
        Some(Command::Attach) => {
            let summary = crate::ebpf::loader::attach(cli.verbose)?;
            crate::outln!("{summary}");
            Ok(0)
        }
        #[cfg(not(feature = "ebpf"))]
        Some(Command::Attach) => Err(crate::error::Error::runtime(
            "attach needs the eBPF lane; this is a dormant build",
        )),
        Some(Command::Detach) if dormant => Err(crate::error::Error::runtime(
            "detach needs the eBPF lane; this is a dormant build \
             (--no-default-features). refusing honestly",
        )),
        #[cfg(feature = "ebpf")]
        Some(Command::Detach) => {
            let summary = crate::ebpf::loader::detach(cli.verbose)?;
            crate::outln!("{summary}");
            Ok(0)
        }
        #[cfg(not(feature = "ebpf"))]
        Some(Command::Detach) => Err(crate::error::Error::runtime(
            "detach needs the eBPF lane; this is a dormant build",
        )),
        Some(Command::Doctor) => doctor::doctor(cli),
        Some(Command::Status) => status::status(cli),
        Some(Command::Sig) => sig::sig(cli),
        Some(Command::CheckUpdate) => crate::update::check_update(cli),
        Some(Command::ShowProcess { pid }) => {
            focused::show_process(*pid, cli.depth, cli.print_json)
        }
        Some(Command::ShowCgroup { cgroup_id }) => {
            focused::show_cgroup(*cgroup_id, cli.depth, cli.print_json)
        }
        // Filesystem reads only: the listing answers in a dormant
        // build too (it names the ids show-cgroup takes).
        Some(Command::ListAvailableCgroups) => cgroups::list(cli),
    }
}
