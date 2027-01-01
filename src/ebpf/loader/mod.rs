// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The privileged one-shot: attach and detach.
//!
//! `attach` (root): verify the kernel floor and bpffs, load the
//! embedded object, attach the tracepoint program, pin the link
//! FIRST (the pin is what keeps the oQs-ZADC alive after this process
//! exits — the daemonless contract), then the program, with the
//! maps pinned by aya's LIBBPF_PIN_BY_NAME at load. Every pin
//! lands under [`PIN_DIR`], chowned to the invoking user (the
//! `$SUDO_USER` contract, or the owner of the tty attach runs on
//! when sudo named nobody - never a guessed account: run attach
//! once with sudo, then read everything unprivileged), and the
//! process exits. After `attach`
//! returns, nothing of zyclanium is resident in userspace.
//!
//! The aya 0.16 pin chain (the lineage-proven shape): `take_link`
//! hands the link over from the program's registry (dropping the
//! wrapper would detach it), the TracePointLink converts into its
//! FdLink backing, and `FdLink::pin` consumes the fd link into a
//! PinnedLink — which has NO detach-on-drop: once pinned, the link
//! stays attached for exactly as long as the pin file exists.
//! Unlinking the pin (detach's sweep) is what detaches the oQs-ZADC.
//!
//! Idempotence and self-heal: a complete pin set is
//! already-attached (a success shape); a partial pin set (a crashed
//! attach, a manual rm) is swept and replanted. One mutation at a
//! time: both entries take the flock seat of [`PrivilegeSeat`], so
//! a concurrent attach or detach refuses by name instead of racing
//! the sweep. A failed attach
//! cleans every pin it planted — the fail protocol — so the
//! filesystem never carries a half-attached oQs-ZADC.
//!
//! `detach` (root): unpin everything; the link pin goes FIRST so an
//! interrupted cleanup leaves a DETACHED probe, never a
//! half-attached one. A partial detach can be re-run to completion.

use std::path::Path;

use aya::EbpfLoader;
use aya::maps::MapData;
use aya::programs::{TracePoint, links::FdLink};

use super::{PIN_DIR, PinState, event, pins};
use crate::error::{Error, Result};

/// Attach: plant the oQs-ZADC. See the module doc for the contract.
pub fn attach(verbose: bool) -> Result<String> {
    // The refusal ladder, fail-closed, run FIRST before any probe,
    // mount, or pin.
    let (release, meets) = super::kernel_check();
    if !meets {
        return Err(Error::runtime(format!(
            "attach refused: kernel {release} is below the {}.{} floor",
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
    // One privileged mutation at a time (see [`PrivilegeSeat`]).
    let _seat = PrivilegeSeat::take()?;

    // Idempotence: a complete pin set IS attached. A partial set is
    // swept first (the pre-clean) so the replant starts from zero.
    let pin_dir = Path::new(PIN_DIR);
    match super::pin_state() {
        PinState::Complete => {
            let schedstats = crate::ebpf::schedstats::ensure_enabled();
            return Ok(format!(
                "already attached (complete pin set present; nothing to do)\n{schedstats}"
            ));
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

    // The ZX11 sizing gate: resolve the map capacities from the
    // machine (or the ZYCLANIUM_PROC_FLOOR test override) under
    // the machine's budget (MemTotal / 256, the 67.1 MB floor),
    // BEFORE the load - a sizing refusal plants nothing. The resolution is returned to the caller so
    // status/doctor can report what was planted, not what the
    // object's defaults were.
    let sizing = super::sizing::effective_cpus()
        .and_then(|c| super::sizing::resolve_for_host(c, super::sizing::read_mem_total()))
        .inspect_err(|_| fail(pin_dir))?;
    let object = embedded_object();
    let mut ebpf = EbpfLoader::new()
        .default_map_pin_directory(pin_dir)
        // The adaptive capacities override the object's compile-
        // time defaults (the object ships MAX capacity constants;
        // the loader sizes down per machine - aya's
        // map_max_entries replaces the map's max_entries BEFORE
        // the kernel allocates it, so the footprint is the
        // resolved one, not the default one).
        .map_max_entries(event::map_names::RUNTIME, sizing.proc_slots)
        .map_max_entries(event::map_names::WAIT, sizing.proc_slots)
        .map_max_entries(event::map_names::PAGE, sizing.cg_slots)
        .map_max_entries(event::map_names::BLOCK, sizing.cg_slots)
        .load(object)
        .map_err(|e| {
            fail(pin_dir);
            Error::runtime(format!(
                "attach refused: the eBPF object failed to load: {e}"
            ))
        })?;

    // The probe family: (program name, pin stem for link+program).
    // Every probe rides the same load-attach-pin chain; a failure
    // of any one fails the whole plant (the fail protocol sweeps).
    let probes = [
        (event::PROGRAM_NAME, "oqs_zadc", "oqs_zadc_link"),
        (
            "sched_stat_runtime",
            pins::RUNTIME_PROGRAM,
            pins::RUNTIME_LINK,
        ),
        ("sched_stat_wait", pins::WAIT_PROGRAM, pins::WAIT_LINK),
        ("sched_process_fork", pins::FORK_PROGRAM, pins::FORK_LINK),
        ("sched_process_exit", pins::EXIT_PROGRAM, pins::EXIT_LINK),
        ("mm_page_alloc", pins::PAGE_PROGRAM, pins::PAGE_LINK),
        ("block_bio_queue", pins::BLOCK_PROGRAM, pins::BLOCK_LINK),
    ];
    for (prog_name, prog_pin, link_pin) in probes {
        attach_one(&mut ebpf, prog_name, pin_dir, prog_pin, link_pin)?;
    }

    // The maps are already pinned (default_map_pin_directory +
    // PIN_BY_NAME); verify they landed, or fail the whole plant.
    for (name, pin) in [
        (event::map_names::EVENTS, pins::EVENTS),
        (event::map_names::LOSS, pins::LOSS),
        (event::map_names::RUNTIME, pins::RUNTIME),
        (event::map_names::WAIT, pins::WAIT),
        (event::map_names::PAGE, pins::PAGE),
        (event::map_names::BLOCK, pins::BLOCK),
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
    // invoking user, so `status` and the default run never need
    // sudo. The owner is never guessed (night-oQs-1): sudo's own
    // record of the invoking user, else the owner of the terminal
    // attach runs on, else nobody.
    match pin_owner_uid() {
        Some(uid) => chown_pins_to(pin_dir, uid),
        None if verbose => eprintln!(
            "zyclanium: no invoking user known (no SUDO_USER, no owning tty) - the pins stay root-owned; read them with sudo"
        ),
        None => {}
    }

    let schedstats = crate::ebpf::schedstats::ensure_enabled();
    Ok(format!(
        "attached: sched+kmem+block oQs-ZADC (exec, fork, exit, runtime, wait, page-alloc, block-io) pinned under {PIN_DIR} (7 programs, 7 links, 6 maps); {}\n{schedstats}",
        sizing.report_line()
    ))
}

/// One probe's load-attach-pin chain: take the program by ELF name,
/// load it, attach the tracepoint, pin the link FIRST, then the
/// program. Shared by every probe in the family so the order law
/// cannot drift between them.
fn attach_one(
    ebpf: &mut aya::Ebpf,
    prog_name: &str,
    pin_dir: &Path,
    prog_pin: &str,
    link_pin: &str,
) -> Result<()> {
    let (category, event_name) = super::attach_pair(prog_name);
    let program: &mut TracePoint = ebpf
        .program_mut(prog_name)
        .ok_or_else(|| {
            fail(pin_dir);
            Error::runtime(format!(
                "attach refused: the object carries no '{prog_name}' program"
            ))
        })
        .and_then(|p| {
            p.try_into().map_err(|e| {
                fail(pin_dir);
                Error::runtime(format!(
                    "attach refused: '{prog_name}' is not a tracepoint program: {e}"
                ))
            })
        })?;
    program.load().map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!(
            "attach refused: the verifier rejected {prog_name}: {e}"
        ))
    })?;
    let link_id = program.attach(category, event_name).map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!(
            "attach refused: cannot attach {prog_name} to {category}:{event_name}: {e}"
        ))
    })?;
    let link = program.take_link(link_id).map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!(
            "attach refused: cannot take the {prog_name} link: {e}"
        ))
    })?;
    let fd_link: FdLink = link.try_into().map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!(
            "attach refused: the {prog_name} link is not fd-backed (cannot pin): {e}"
        ))
    })?;
    fd_link.pin(pin_dir.join(link_pin)).map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!(
            "attach refused: the {prog_name} link pin failed: {e}"
        ))
    })?;
    program.pin(pin_dir.join(prog_pin)).map_err(|e| {
        fail(pin_dir);
        Error::runtime(format!(
            "attach refused: the {prog_name} program pin failed: {e}"
        ))
    })?;
    Ok(())
}

/// Drain the pinned lifecycle ring ONCE per tick: all records
/// since the previous drain, classified. Non-blocking; the
/// consumer position lives in the ring's own map state. A read
/// failure yields an empty batch AND the error (the caller
/// reports it - never silently, the lesson this very function's
/// predecessor taught).
pub fn drain_lifecycle() -> (crate::ebpf::event::LifecycleBatch, Option<String>) {
    let mut batch = crate::ebpf::event::LifecycleBatch::default();
    let mut ring = match open_events_ring() {
        Ok(r) => r,
        Err(e) => return (batch, Some(e.message().to_string())),
    };
    while let Some(frame) = ring.next() {
        // A frame shorter than the 48-byte TaskEvent layout is
        // skipped before any copy (the layout itself is pinned by
        // the test in event.rs; the copy never reads past the frame).
        if frame.len() < core::mem::size_of::<crate::ebpf::event::TaskEvent>() {
            continue;
        }
        // SAFETY: the frame is 48-byte aligned-padded TaskEvent
        // bytes written by the kernel oQs-ZADC, and its length was
        // just checked; read_unaligned copies them without
        // alignment assumptions.
        let record: crate::ebpf::event::TaskEvent =
            unsafe { core::ptr::read_unaligned(frame.as_ptr() as *const _) };
        if record.kind == crate::ebpf::event::task_kinds::EXIT {
            batch.exited.insert(record.pid);
        }
        batch.events.push(record);
    }
    (batch, None)
}

/// Detach: sweep every pin, link first. Interrupt-safe by ordering:
/// once the link pin is gone the oQs-ZADC is detached; a re-run finishes
/// the sweep.
pub fn detach(verbose: bool) -> Result<String> {
    if !nix::unistd::getuid().is_root() {
        return Err(Error::runtime(
            "detach refused: not running as root. use: sudo zyclanium detach",
        ));
    }
    // One privileged mutation at a time (see [`PrivilegeSeat`]).
    let _seat = PrivilegeSeat::take()?;
    let pin_dir = Path::new(PIN_DIR);
    if !pin_dir.exists() {
        let schedstats = crate::ebpf::schedstats::restore_previous();
        return Ok(format!("already detached (no pin directory)\n{schedstats}"));
    }
    // Link first: the ordering contract.
    let link_pin = pin_dir.join(pins::LINK);
    let link_was = link_pin.exists();
    let _ = std::fs::remove_file(&link_pin); // best effort; the sweep finishes
    if verbose && link_was {
        eprintln!("zyclanium: link pin removed first (the detached-oqs_zadc guarantee)");
    }
    sweep_pins(pin_dir);
    let schedstats = crate::ebpf::schedstats::restore_previous();
    Ok(format!(
        "detached: every pin swept; the oqs_zadc is offline\n{schedstats}"
    ))
}

/// Open the pinned events ring for reading (the default run and
/// status). Reopening is safe across runs: the consumer position
/// lives in the kernel map itself.
pub fn open_events_ring() -> Result<aya::maps::RingBuf<MapData>> {
    use aya::maps::Map;
    let map_data = MapData::from_pin(pin_path(pins::EVENTS)).map_err(|e| {
        Error::runtime(format!(
            "cannot open the pinned events ring: {e}. is the oqs_zadc attached? (sudo zyclanium attach)"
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
/// so the filesystem never carries a half-attached oQs-ZADC.
fn fail(pin_dir: &Path) {
    sweep_pins(pin_dir);
}

/// The embedded eBPF object: the exact bytes build.rs staged into
/// OUT_DIR, included into the binary AT COMPILE TIME — the object
/// travels inside the executable (the include_bytes! contract the
/// build module documents). The loader never touches the build tree
/// at runtime, so a binary installed onto any host carries its oQs-ZADC
/// with it (night-masterzen-2: the previous fs::read shape read the
/// builder's OUT_DIR path via an env stamp — it worked only on the
/// machine that compiled it, and a binary that left the build tree
/// died on a missing file; the "embedded" claim was a build-tree
/// dependency wearing the word's clothes). The sig matrix's D4 row
/// re-hashes these same bytes against the build-time stamp.
pub(crate) fn embedded_object() -> &'static [u8] {
    include_bytes!(concat!(env!("OUT_DIR"), "/zyclanium-ebpf.o"))
}
/// chown the pins to the invoking user (the sudo contract: run
/// attach once as root, read everything unprivileged after).
fn chown_pins_to(pin_dir: &Path, uid: u32) {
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

/// The uid the pins are chowned to (night-oQs-1): the user sudo
/// names in `SUDO_USER`, else the owner of the terminal attach runs
/// on (a root shell reached through `su -` still sits on the tty of
/// the human who logged in), else nobody - the pins stay
/// root-owned rather than being handed to a guessed account. Root
/// owns nothing to receive. Pure, so the law is unit-pinned.
fn pin_owner(sudo_uid: Option<u32>, tty_uid: Option<u32>) -> Option<u32> {
    sudo_uid.or(tty_uid).filter(|&uid| uid != 0)
}

/// `SUDO_USER` resolved to a uid, when sudo named a user.
fn sudo_uid() -> Option<u32> {
    use nix::unistd::User;
    std::env::var("SUDO_USER")
        .ok()
        .and_then(|name| User::from_name(&name).ok().flatten())
        .map(|u| u.uid.as_raw())
}

/// The owner of the terminal on stdin, when stdin is a terminal.
fn tty_uid() -> Option<u32> {
    // SAFETY: isatty only inspects this process's own stdin
    // descriptor.
    if unsafe { libc::isatty(0) } != 1 {
        return None;
    }
    // SAFETY: stat is plain integers; the zero bit pattern is a
    // valid value, replaced by the kernel's answer before any read.
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: fstat writes into the fully sized `stat` local for
    // this process's own stdin descriptor; nothing else is read.
    if unsafe { libc::fstat(0, &mut stat) } != 0 {
        return None;
    }
    Some(stat.st_uid)
}

/// The owner the pins are chowned to, resolved from the process's
/// own environment and terminal.
fn pin_owner_uid() -> Option<u32> {
    pin_owner(sudo_uid(), tty_uid())
}

/// The privileged-mutation seat (night-oQs-1): one attach or one
/// detach at a time, held for exactly the mutation. Two concurrent
/// attaches both read an empty pin state, both plant, and the
/// loser's load fails on the winner's pins - after which the loser's
/// fail protocol swept every pin in the directory, the winner's
/// included, and the host was left detached after two attaches that
/// each reported progress. The seat turns that race into a refusal
/// by name. The lock lives in the root-owned marker directory, is
/// opened link-proof, and dies with the process that holds it (the
/// kernel closes the descriptor, crashed or not), so no stale seat
/// outlives a dead attach.
struct PrivilegeSeat {
    _file: std::fs::File,
}

impl PrivilegeSeat {
    /// Take the seat, or refuse by name when another mutation
    /// holds it.
    fn take() -> Result<Self> {
        use std::os::unix::fs::DirBuilderExt;
        let dir = Path::new(crate::ebpf::schedstats::MARKER_DIR);
        if !dir.is_dir() {
            std::fs::DirBuilder::new()
                .mode(0o755)
                .create(dir)
                .map_err(|e| Error::runtime(format!("cannot create {dir:?}: {e}")))?;
        }
        Self::take_at(&dir.join("attach.lock"))
    }

    /// The seat at an explicit path (the law, separated from the
    /// location so a test can hold two seats on one file).
    fn take_at(path: &Path) -> Result<Self> {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::OpenOptionsExt;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(path)
            .map_err(|e| Error::runtime(format!("cannot open the attach seat: {e}")))?;
        // SAFETY: flock reads the descriptor's open file description
        // only; a plain fd on a file this process just opened.
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            return Err(Error::runtime(
                "refused: another attach or detach is in progress - wait for it to finish",
            ));
        }
        Ok(Self { _file: file })
    }
}

#[cfg(test)]
mod tests {
    use super::{PrivilegeSeat, pin_owner};

    /// The seat is exclusive and dies with its holder: a second
    /// taker is refused while the first lives, and takes the seat
    /// once the first is dropped.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "miri's isolation forbids create/flock on the seat file"
    )]
    fn the_privileged_seat_is_exclusive() {
        let path = std::env::temp_dir().join(format!("zyclanium-seat-{}.lock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let first = PrivilegeSeat::take_at(&path).expect("the first taker holds the seat");
        let err = PrivilegeSeat::take_at(&path)
            .err()
            .expect("the second taker is refused");
        assert!(err.message().contains("in progress"), "{err}");
        drop(first);
        let second =
            PrivilegeSeat::take_at(&path).expect("the seat is free once the holder drops it");
        drop(second);
        let _ = std::fs::remove_file(&path);
    }

    /// The owner law: sudo's user wins, the tty's owner stands in,
    /// nobody is ever guessed, and root receives nothing.
    #[test]
    fn the_pin_owner_is_never_guessed() {
        assert_eq!(pin_owner(Some(1000), Some(1001)), Some(1000));
        assert_eq!(pin_owner(None, Some(1001)), Some(1001));
        assert_eq!(pin_owner(None, None), None, "no owner is invented");
        assert_eq!(
            pin_owner(Some(0), Some(1001)),
            None,
            "a root session via sudo owns nothing to receive"
        );
        assert_eq!(pin_owner(None, Some(0)), None);
    }
}
