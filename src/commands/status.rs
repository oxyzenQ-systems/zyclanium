// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! status: the tap's own state. Pin estate, event counters, and
//! the loss certificate — the honesty surface: when the kernel had
//! to drop events, status says so with the exact numbers.

use crate::cli::Cli;
#[cfg(feature = "ebpf")]
use crate::ebpf::event::loss_slots;
use crate::error::Result;

/// The status command.
pub fn status(cli: &Cli) -> Result<i32> {
    let state = crate::ebpf::pin_state();
    use crate::ebpf::PinState;

    if state == PinState::Empty {
        if cli.print_json {
            let json = crate::json::status_json_detached();
            println!("{json}");
        } else {
            println!("tap: detached (no pins under {})", crate::ebpf::PIN_DIR);
        }
        return Ok(0);
    }

    // Counters: the loss certificate triple (full lane only — a
    // dormant build has no loader; the pin estate check above is
    // filesystem-only and works everywhere).
    if crate::ebpf::lane() == crate::ebpf::Lane::Dormant {
        if cli.print_json {
            println!("{}", crate::json::status_json_detached());
        } else {
            println!(
                "tap: pins present under {} but this is a dormant build; \
                 counters need the eBPF lane",
                crate::ebpf::PIN_DIR
            );
        }
        return Ok(0);
    }
    let (offered, dropped, submitted) = read_counters()?;

    // The invariant: offered == submitted + dropped. A violation is
    // a kernel-side accounting bug — reported, never hidden.
    let invariant = offered == submitted.wrapping_add(dropped);

    if cli.print_json {
        let json = crate::json::status_json(offered, dropped, submitted, invariant, state);
        println!("{json}");
    } else {
        println!("tap: attached (pins under {})", crate::ebpf::PIN_DIR);
        println!("events: offered={offered} submitted={submitted} dropped={dropped}");
        if dropped > 0 {
            println!(
                "loss certificate: {dropped} events were dropped (the reader lagged the kernel); \
                 counts are exact, coverage is not"
            );
        } else {
            println!("loss certificate: no drops");
        }
        if !invariant {
            println!(
                "WARNING: offered != submitted + dropped - the counters disagree; report this"
            );
        }
    }
    Ok(0)
}

/// The loss-certificate triple from the pinned array (full lane).
#[cfg(feature = "ebpf")]
fn read_counters() -> Result<(u64, u64, u64)> {
    let read = |slot| {
        crate::ebpf::loader::read_loss_slot(slot)
            .map_err(|e| crate::error::Error::runtime(format!("status: {e}")))
    };
    Ok((
        read(loss_slots::OFFERED)?,
        read(loss_slots::DROPPED)?,
        read(loss_slots::SUBMITTED)?,
    ))
}

/// The dormant arm: unreachable (the dormant early-return above
/// owns that lane); exists so the module compiles without aya.
#[cfg(not(feature = "ebpf"))]
fn read_counters() -> Result<(u64, u64, u64)> {
    unreachable!("the dormant lane returned before the counters")
}
