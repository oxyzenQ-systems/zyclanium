// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! status: the oQs-ZADC's own state. Pin estate, event counters, and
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
            crate::outln!("{json}");
        } else {
            crate::outln!(
                "oQs-ZADC: detached (no pins under {})",
                crate::ebpf::PIN_DIR
            );
        }
        return Ok(0);
    }

    // Counters: the loss certificate triple (full lane only — a
    // dormant build has no loader; the pin estate check above is
    // filesystem-only and works everywhere).
    if crate::ebpf::lane() == crate::ebpf::Lane::Dormant {
        if cli.print_json {
            crate::outln!("{}", crate::json::status_json_detached());
        } else {
            crate::outln!(
                "oQs-ZADC: pins present under {} but this is a dormant build; \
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

    // The stat lanes' honesty pairs (ZX5+ZX6): offers and map
    // overflows per lane. The same read-error degradation as the
    // table: a broken counter read renders 0 and the invariant
    // line stays honest about what it could read.
    let (rt_offers, rt_overflow) = read_stat_counters();
    let (wait_offers, wait_overflow) = read_wait_counters();
    let (page_offers, page_overflow) = read_page_counters();
    let (block_offers, block_overflow) = read_block_counters();

    // The consolidated overflow sum (the four map lanes).
    let overflow_total = rt_overflow + wait_overflow + page_overflow + block_overflow;

    if cli.print_json {
        let json = crate::json::status_json(
            offered,
            dropped,
            submitted,
            invariant,
            state,
            rt_offers,
            rt_overflow,
            wait_offers,
            wait_overflow,
            page_offers,
            page_overflow,
            block_offers,
            block_overflow,
            overflow_total,
        );
        crate::outln!("{json}");
    } else {
        crate::outln!("oQs-ZADC: attached (pins under {})", crate::ebpf::PIN_DIR);
        // The ZX11 resolution report: what THIS machine's maps were
        // sized to. Re-resolved live (pure math, no kernel state);
        // a machine whose nproc cannot fit the budget is named
        // here too - status never hides a sizing refusal.
        match crate::ebpf::sizing::effective_cpus().and_then(|c| {
            crate::ebpf::sizing::resolve_for_host(c, crate::ebpf::sizing::read_mem_total())
        }) {
            Ok(r) => crate::outln!("{}", r.report_line()),
            Err(e) => crate::outln!("maps: sizing refuses on this machine: {e}"),
        }
        crate::outln!("events: offered={offered} submitted={submitted} dropped={dropped}");
        crate::outln!("runtime: offers={rt_offers} overflow={rt_overflow}");
        crate::outln!("wait: offers={wait_offers} overflow={wait_overflow}");
        // The WAIT gate's verdict, loudly (the knob is the only
        // runtime-tunable of the family: runtime itself is emitted
        // unconditionally).
        crate::outln!("schedstats: {}", crate::tui::stats::read_knob().verdict());
        crate::outln!("page: offers={page_offers} overflow={page_overflow}");
        crate::outln!("block: offers={block_offers} overflow={block_overflow}");
        // The complete loss certificate (ZX10): one line, all
        // three blindness classes. `evict` is the reader-session
        // detection's lower bound (status cannot see the running
        // reader's session count - the default run's footer and
        // --print-json carry the live number; here it is the map
        // evidence: 0 until a reader reports otherwise).
        crate::outln!(
            "loss: drop={dropped} evict=<reader-session> overflow={overflow_total} (evict is the running reader's lower-bound count; the tick footer reports it live)"
        );
        if dropped > 0 {
            crate::outln!(
                "loss certificate: {dropped} events were dropped (the reader lagged the kernel); \
                 counts are exact, coverage is not"
            );
        } else {
            crate::outln!("loss certificate: no drops");
        }
        if !invariant {
            crate::outln!(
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

/// The runtime honesty pair (full lane); a broken read degrades to
/// (0, 0) with the table still rendered — the counters are the
/// footer, not the gate.
#[cfg(feature = "ebpf")]
fn read_stat_counters() -> (u64, u64) {
    (
        crate::ebpf::loader::read_loss_slot(loss_slots::RUNTIME_OFFERS).unwrap_or(0),
        crate::ebpf::loader::read_loss_slot(loss_slots::RUNTIME_OVERFLOW).unwrap_or(0),
    )
}

#[cfg(not(feature = "ebpf"))]
fn read_stat_counters() -> (u64, u64) {
    unreachable!("the dormant lane returned before the runtime counters")
}

/// The wait honesty pair (full lane); same degradation law.
#[cfg(feature = "ebpf")]
fn read_wait_counters() -> (u64, u64) {
    (
        crate::ebpf::loader::read_loss_slot(loss_slots::WAIT_OFFERS).unwrap_or(0),
        crate::ebpf::loader::read_loss_slot(loss_slots::WAIT_OVERFLOW).unwrap_or(0),
    )
}

#[cfg(not(feature = "ebpf"))]
fn read_wait_counters() -> (u64, u64) {
    unreachable!("the dormant lane returned before the wait counters")
}

/// The page-alloc honesty pair (full lane); same degradation law.
#[cfg(feature = "ebpf")]
fn read_page_counters() -> (u64, u64) {
    (
        crate::ebpf::loader::read_loss_slot(loss_slots::PAGE_OFFERS).unwrap_or(0),
        crate::ebpf::loader::read_loss_slot(loss_slots::PAGE_OVERFLOW).unwrap_or(0),
    )
}

#[cfg(not(feature = "ebpf"))]
fn read_page_counters() -> (u64, u64) {
    unreachable!("the dormant lane returned before the page counters")
}

/// The block honesty pair (full lane); same degradation law.
#[cfg(feature = "ebpf")]
fn read_block_counters() -> (u64, u64) {
    (
        crate::ebpf::loader::read_loss_slot(loss_slots::BLOCK_OFFERS).unwrap_or(0),
        crate::ebpf::loader::read_loss_slot(loss_slots::BLOCK_OVERFLOW).unwrap_or(0),
    )
}

#[cfg(not(feature = "ebpf"))]
fn read_block_counters() -> (u64, u64) {
    unreachable!("the dormant lane returned before the block counters")
}
