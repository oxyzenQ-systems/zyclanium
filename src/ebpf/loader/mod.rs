// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The privileged one-shot: attach and detach.
//!
//! `attach` (root): verify the kernel floor and bpffs, load the
//! embedded object, attach the tracepoint program, pin the link
//! FIRST (the pin is what keeps the tap alive after this process
//! exits — the daemonless contract), then the program, with the
//! maps pinned by aya's LIBBPF_PIN_BY_NAME at load. Every pin
//! lands under [`PIN_DIR`], chowned to the invoking user (the
//! `$SUDO_USER` contract: run attach once with sudo, then read
//! everything unprivileged), and the process exits. After `attach`
//! returns, nothing of zyclanium is resident in userspace.
//!
//! The aya 0.16 pin chain (the lineage-proven shape): `take_link`
//! hands the link over from the program's registry (dropping the
//! wrapper would detach it), the TracePointLink converts into its
//! FdLink backing, and `FdLink::pin` consumes the fd link into a
//! PinnedLink — which has NO detach-on-drop: once pinned, the link
//! stays attached for exactly as long as the pin file exists.
//! Unlinking the pin (detach's sweep) is what detaches the tap.
//!
//! Idempotence and self-heal: a complete pin set is
//! already-attached (a success shape); a partial pin set (a crashed
//! attach, a manual rm) is swept and replanted. A failed attach
//! cleans every pin it planted — the fail protocol — so the
//! filesystem never carries a half-attached tap.
//!
//! `detach` (root): unpin everything; the link pin goes FIRST so an
//! interrupted cleanup leaves a DETACHED probe, never a
//! half-attached one. A partial detach can be re-run to completion.

use std::path::Path;

use aya::EbpfLoader;
use aya::maps::MapData;
use aya::programs::{TracePoint, links::FdLink};

use super::{PIN_DIR, event, pins};
use crate::error::{Error, Result};

/// Attach: plant the tap. See the module doc for the contract.
pub fn attach(verbose: bool) -> Result<String> {
    // The refusal ladder, fail-closed, run FIRST before any probe,
    // mount, or pin.
    let (release, meets) = super::kernel_check();
    if !meets {
        return Err(Error::runtime(format!(
            "attach refused: kernel {release} is below the {}.{}, floor",
            super::KERNEL_FLOOR.0,
            super::KERNEL_FLOOR.1
        )));
    }
    if !super::bpffs_mounted() {
        return Err(Error::runtime(
            "attach refused: /sys/fs/bpf is not mounted (bpffs). mount it: mount -t bpf bpf /sys/fs/bpf",
        ));
    }
    if !nix::unistd::getuid().is_root() {
        return Err(Error::runtime(
            "attach refused: not running as root. use: sudo zyclanium attach",
        ));
    }

    // Idempotence: a complete pin set IS attached. A partial set is
    // swept first (the pre-clean) so the replant starts from zero.
    let pin_dir = Path::new(PIN_DIR);
    match pin_state(pin_dir) {
        PinState::Complete => {
            return Ok("already attached (complete pin set present; nothing to do)".to_string());
        }
        PinState::Partial => {
            if verbose {
                eprintln!(
                    "zyclanium: partial pin set found (crashed attach or manual rm) - sweeping before replant"
                );
            }
            sweep_pins(pin_dir);
        }
        PinState::Empty => {}
    }

    // Load the embedded object. The pin directory is set BEFORE
    // load so aya's LIBBPF_PIN_BY_NAME contract pins the maps at
    // their creation, atomically with the load.
    std::fs::create_dir_all(pin_dir)
        .map_err(|e| Error::runtime(format!("attach refused: cannot create {PIN_DIR}: {e}")))?;

    let object = embedded_object();
    let mut ebpf = EbpfLoader::new()
        .default_map_pin_directory(pin_dir)
        .load(object)
        .map_err(|e| {
            fail(pin_dir);
            Error::runtime(format!(
                "attach refused: the eBPF object failed to load: {e}"
            ))
        })?;

    // Take the program by its ELF name, load, attach, pin the link
    // first, then the program (the chain's proven order).
    let program: &mut TracePoint = ebpf
        .program_mut(event::PROGRAM_NAME)
        .ok_or_else(|| {
            fail(pin_dir);
            Error::runtime(format!(
                "attach refused: the object carries no '{}' program",
                event::PROGRAM_NAME
            ))
        })
        .and_then(|p| {
            p.try_into().map_err(|e| {
                fail(pin_dir);
                Error::runtime(format!(
                    "attach refused: '{}' is not a tracepoint program: {e}",
                    event::PROGRAM_NAME
                ))
            })
        })?;
    program.load().map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!(
            "attach refused: the verifier rejected the program: {e}"
        ))
    })?;
    let link_id = program
        .attach(event::TRACEPOINT_CATEGORY, event::TRACEPOINT_EVENT)
        .map_err(|e| {
            fail(pin_dir);
            Error::runtime(format!(
                "attach refused: cannot attach to {}:{}: {e}",
                event::TRACEPOINT_CATEGORY,
                event::TRACEPOINT_EVENT
            ))
        })?;
    let link = program.take_link(link_id).map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!("attach refused: cannot take the link: {e}"))
    })?;
    let fd_link: FdLink = link.try_into().map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!(
            "attach refused: the tracepoint link is not fd-backed (cannot pin): {e}"
        ))
    })?;
    let link_pin = pin_dir.join(pins::LINK);
    fd_link.pin(&link_pin).map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!("attach refused: the link pin failed: {e}"))
    })?;
    let prog_pin = pin_dir.join(pins::PROGRAM);
    program.pin(&prog_pin).map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!("attach refused: the program pin failed: {e}"))
    })?;

    // The maps are already pinned (default_map_pin_directory +
    // PIN_BY_NAME); verify they landed, or fail the whole plant.
    for (name, pin) in [
        (event::map_names::EVENTS, pins::EVENTS),
        (event::map_names::LOSS, pins::LOSS),
    ] {
        if !pin_dir.join(pin).exists() {
            fail(pin_dir);
            return Err(Error::runtime(format!(
                "attach refused: map {name} did not land at {PIN_DIR}/{}",
                pin
            )));
        }
    }

    // The unprivileged-read contract: chown every pin to the
    // invoking user ($SUDO_USER, uid 1000 fallback), so `status`
    // and the default run never need sudo.
    chown_pins_to_invoking_user(pin_dir);

    Ok(format!(
        "attached: {}:{} tap pinned under {PIN_DIR} (program, link, 2 maps)",
        event::TRACEPOINT_CATEGORY,
        event::TRACEPOINT_EVENT
    ))
}

/// Detach: sweep every pin, link first. Interrupt-safe by ordering:
/// once the link pin is gone the tap is detached; a re-run finishes
/// the sweep.
pub fn detach(verbose: bool) -> Result<String> {
    if !nix::unistd::getuid().is_root() {
        return Err(Error::runtime(
            "detach refused: not running as root. use: sudo zyclanium detach",
        ));
    }
    let pin_dir = Path::new(PIN_DIR);
    if !pin_dir.exists() {
        return Ok("already detached (no pin directory)".to_string());
    }
    // Link first: the ordering contract.
    let link_pin = pin_dir.join(pins::LINK);
    let link_was = link_pin.exists();
    let _ = std::fs::remove_file(&link_pin); // best effort; the sweep finishes
    if verbose && link_was {
        eprintln!("zyclanium: link pin removed first (the detached-tap guarantee)");
    }
    sweep_pins(pin_dir);
    Ok("detached: every pin swept; the tap is offline".to_string())
}

/// Open the pinned events ring for reading (the default run and
/// status). Reopening is safe across runs: the consumer position
/// lives in the kernel map itself.
pub fn open_events_ring() -> Result<aya::maps::RingBuf<MapData>> {
    use aya::maps::Map;
    let map_data = MapData::from_pin(pin_path(pins::EVENTS)).map_err(|e| {
        Error::runtime(format!(
            "cannot open the pinned events ring: {e}. is the tap attached? (sudo zyclanium attach)"
        ))
    })?;
    aya::maps::RingBuf::try_from(Map::RingBuf(map_data))
        .map_err(|e| Error::runtime(format!("the events pin is not a ringbuf: {e}")))
}

/// Read one loss-certificate counter from the pinned array.
pub fn read_loss_slot(slot: u32) -> Result<u64> {
    use aya::maps::{Array, Map};
    let map_data = MapData::from_pin(pin_path(pins::LOSS))
        .map_err(|e| Error::runtime(format!("cannot open the pinned loss array: {e}")))?;
    let array = Array::<_, u64>::try_from(Map::Array(map_data))
        .map_err(|e| Error::runtime(format!("the loss pin is not an array: {e}")))?;
    array
        .get(&slot, 0)
        .map_err(|e| Error::runtime(format!("loss slot {slot} unreadable: {e}")))
}

/// The full pin path for one pin name.
pub fn pin_path(name: &str) -> String {
    format!("{PIN_DIR}/{name}")
}

/// The pin-state triage for idempotence, public for `status`.
pub fn pin_state_public() -> PinStatePublic {
    match pin_state(Path::new(PIN_DIR)) {
        PinState::Complete => PinStatePublic::Complete,
        PinState::Partial => PinStatePublic::Partial,
        PinState::Empty => PinStatePublic::Empty,
    }
}

/// The public mirror of the pin-state triage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinStatePublic {
    /// All four pins present: attached.
    Complete,
    /// Some pins present: a crashed attach; sweep and replant.
    Partial,
    /// Nothing present: detached.
    Empty,
}

/// The pin-state triage.
enum PinState {
    Empty,
    Partial,
    Complete,
}

fn pin_state(pin_dir: &Path) -> PinState {
    if !pin_dir.exists() {
        return PinState::Empty;
    }
    let names = [pins::PROGRAM, pins::LINK, pins::EVENTS, pins::LOSS];
    let present = names.iter().filter(|n| pin_dir.join(n).exists()).count();
    match present {
        0 => PinState::Empty,
        n if n == names.len() => PinState::Complete,
        _ => PinState::Partial,
    }
}

/// Remove the pin directory and everything in it. Detach's and the
/// fail protocol's shared sweeper.
fn sweep_pins(pin_dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(pin_dir) {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = std::fs::remove_dir(pin_dir);
}

/// The fail protocol: a failed attach cleans every pin it planted,
/// so the filesystem never carries a half-attached tap.
fn fail(pin_dir: &Path) {
    sweep_pins(pin_dir);
}

/// The embedded eBPF object, staged by build.rs into OUT_DIR. The
/// env stamp carries the absolute staged path (OUT_DIR is not
/// knowable at compile time).
fn embedded_object() -> &'static [u8] {
    let path = std::env!("ZYCLANIUM_EBPF_OBJECT");
    std::fs::read(path)
        .expect("the staged eBPF object must be readable")
        .leak()
}

/// chown the pins to the invoking user (the sudo contract: run
/// attach once as root, read everything unprivileged after).
fn chown_pins_to_invoking_user(pin_dir: &Path) {
    use nix::unistd::User;
    let target: Option<u32> = std::env::var("SUDO_USER")
        .ok()
        .and_then(|name| User::from_name(&name).ok().flatten())
        .map(|u| u.uid.as_raw())
        .or_else(|| Some(1000));
    let Some(uid) = target else { return };
    if uid == 0 {
        return; // a root session chowns to root: nothing to do
    }
    if let Ok(entries) = std::fs::read_dir(pin_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
                .expect("pin path is a valid CString");
            // SAFETY: chown(2) on a pin file this process just
            // created in a directory this process owns; the path is
            // NUL-terminated and there is no concurrent untruster.
            let rc = unsafe { libc::chown(c_path.as_ptr(), uid, libc::getgid()) };
            if rc != 0 {
                // Non-fatal by design: the pins still work for
                // root; the unprivileged contract just degrades.
                eprintln!(
                    "zyclanium: warning: chown of {} failed (unprivileged reads may need sudo)",
                    path.display()
                );
            }
        }
    }
}
