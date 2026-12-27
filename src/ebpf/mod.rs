// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The userspace eBPF lane: the pin-directory contract, the kernel
//! floor, the lane stamp, and the loader. The dormant lane
//! (--no-default-features) compiles the honest refusal instead of
//! the loader — every eBPF-touching command checks
//! [`lane`] first and refuses loudly rather than no-op silently.

pub mod event;
#[cfg(feature = "ebpf")]
pub mod loader;
// The dormant lane never drives the aggregator (its run arm
// refuses before the first tick), so the whole module is test-only
// there — the attr keeps the dormant dead-code lint quiet while
// every lane still compiles and runs the unit tests.
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub mod runtime;
// The page lane rides the runtime module's Tick; same dormant note.
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub mod page;
// The stat-lane renderers; same dormant note.
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub mod render;
// The ZX11 sizing law: map capacities from the machine, under the
// budget. The dormant lane compiles it too (the math is pure and
// the surfaces report the refusal, not just the plant).
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub mod sizing;
// The kernel.sched_schedstats knob's write lane (attach ensures,
// detach restores). No aya use: both lanes compile it, the attach
// command just refuses in the dormant one before it gets here.
#[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
pub mod schedstats;

/// The public pin-state triage (filesystem-only: no aya needed, so
/// it lives outside the feature gate — doctor/status must work in
/// the dormant lane too).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinState {
    /// All four pins present: attached.
    Complete,
    /// Some pins present: a crashed attach; sweep and replant.
    Partial,
    /// Nothing present: detached.
    Empty,
}

/// Triage the pin estate.
pub fn pin_state() -> PinState {
    let pin_dir = std::path::Path::new(PIN_DIR);
    if !pin_dir.exists() {
        return PinState::Empty;
    }
    let names = [
        pins::PROGRAM,
        pins::LINK,
        pins::EVENTS,
        pins::LOSS,
        pins::RUNTIME,
        pins::WAIT,
        pins::FORK_PROGRAM,
        pins::EXIT_PROGRAM,
        pins::PAGE,
        pins::BLOCK,
    ];
    let present = names.iter().filter(|n| pin_dir.join(n).exists()).count();
    match present {
        0 => PinState::Empty,
        n if n == names.len() => PinState::Complete,
        _ => PinState::Partial,
    }
}

/// The kernel release floor: 5.15 LTS (the owner's law; the
/// tracepoint + ringbuf + BTF feature set zyclanium needs is
/// complete there).
pub const KERNEL_FLOOR: (u32, u32) = (5, 15);

/// The bpffs pin directory: every pin zyclanium plants lives under
/// this one directory, so `detach` can sweep it whole and `status`
/// can enumerate it.
pub const PIN_DIR: &str = "/sys/fs/bpf/zyclanium";

/// The pin names (files under PIN_DIR).
#[cfg(test)]
mod prebuilt;

pub mod pins {
    /// The eBPF program pins (one per attached program; the exec
    /// oQs-engine keeps its M0a name).
    pub const PROGRAM: &str = "oqs_engine";
    /// The bpf_link pins (what keeps each oQs-engine firing after attach
    /// exits — the daemonless contract).
    pub const LINK: &str = "oqs_engine_link";
    /// The runtime probe's program pin (ZX5). The loader is the
    /// one reader; the dormant lane compiles this module without
    /// it, so the allow keeps that lane's dead-code lint quiet.
    #[allow(dead_code)]
    pub const RUNTIME_PROGRAM: &str = "runtime_oqs_engine";
    /// The runtime probe's link pin (ZX5); same dormant-lane note.
    #[allow(dead_code)]
    pub const RUNTIME_LINK: &str = "runtime_oqs_engine_link";
    /// The wait probe's program pin (ZX6); same dormant-lane note.
    #[allow(dead_code)]
    pub const WAIT_PROGRAM: &str = "wait_oqs_engine";
    /// The wait probe's link pin (ZX6); same dormant-lane note.
    #[allow(dead_code)]
    pub const WAIT_LINK: &str = "wait_oqs_engine_link";
    /// The events ringbuf pin.
    pub const EVENTS: &str = "exec_events";
    /// The loss-certificate array pin.
    pub const LOSS: &str = "loss_stats";
    /// The runtime per-CPU hash pin (ZX5); same dormant-lane note.
    #[allow(dead_code)]
    pub const RUNTIME: &str = "runtime_ns";
    /// The wait per-CPU hash pin (ZX6); same dormant-lane note.
    #[allow(dead_code)]
    pub const WAIT: &str = "wait_ns";
    /// The fork probe's program pin (ZX7); same dormant-lane note.
    #[allow(dead_code)]
    pub const FORK_PROGRAM: &str = "fork_oqs_engine";
    /// The fork probe's link pin (ZX7); same dormant-lane note.
    #[allow(dead_code)]
    pub const FORK_LINK: &str = "fork_oqs_engine_link";
    /// The exit probe's program pin (ZX7); same dormant-lane note.
    #[allow(dead_code)]
    pub const EXIT_PROGRAM: &str = "exit_oqs_engine";
    /// The exit probe's link pin (ZX7); same dormant-lane note.
    #[allow(dead_code)]
    pub const EXIT_LINK: &str = "exit_oqs_engine_link";
    /// The page-alloc probe's program pin (ZX8); same note.
    #[allow(dead_code)]
    pub const PAGE_PROGRAM: &str = "page_oqs_engine";
    /// The page-alloc probe's link pin (ZX8); same note.
    #[allow(dead_code)]
    pub const PAGE_LINK: &str = "page_oqs_engine_link";
    /// The page-alloc per-cgroup hash pin (ZX8); same note.
    #[allow(dead_code)]
    pub const PAGE: &str = "page_alloc";
    /// The block probe's program pin (ZX9); same note.
    #[allow(dead_code)]
    pub const BLOCK_PROGRAM: &str = "block_oqs_engine";
    /// The block probe's link pin (ZX9); same note.
    #[allow(dead_code)]
    pub const BLOCK_LINK: &str = "block_oqs_engine_link";
    /// The block-I/O per-cgroup hash pin (ZX9); same note.
    #[allow(dead_code)]
    pub const BLOCK: &str = "block_bytes";
}

/// Which eBPF lane this binary carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    /// The full lane: the loader is compiled in, the object
    /// embedded. `attach`/`detach`/the default run are live.
    Full,
    /// The dormant lane: no aya, no object. Every eBPF-touching
    /// command answers its honest refusal.
    Dormant,
}

/// The lane this binary was built with.
pub fn lane() -> Lane {
    if cfg!(feature = "ebpf") {
        Lane::Full
    } else {
        Lane::Dormant
    }
}

/// The lane stamp from the build (source-built, release-prebuilt,
/// registry-prebuilt, or dormant), for
/// `-V` and `sig`.
pub fn lane_stamp() -> &'static str {
    option_env!("ZYCLANIUM_EBPF_LANE").unwrap_or("unknown (not stamped)")
}

/// Read the kernel release from uname and compare against the
/// floor. Returns (release_string, meets_floor).
pub fn kernel_check() -> (String, bool) {
    let release = nix::sys::utsname::uname()
        .map(|u| u.release().to_string_lossy().into_owned())
        .unwrap_or_else(|_| "unknown".to_string());
    let meets = parse_kernel_version(&release)
        .map(|(maj, min)| (maj, min) >= KERNEL_FLOOR)
        .unwrap_or(false);
    (release, meets)
}

/// Parse "5.15.0-rc2-something" into (5, 15). Returns None when the
/// string does not start with a recognizable major.minor.
fn parse_kernel_version(release: &str) -> Option<(u32, u32)> {
    let mut parts = release.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    Some((major, minor))
}

/// The tracepoint attach pair for one program name — the loader's
/// single mapping from an ELF symbol to its (category, event).
/// Unknown names are a programming error and refuse loudly.
/// (The dormant lane compiles the module without the loader: the
/// allow keeps the dormant build's dead-code lint quiet.)
#[allow(dead_code)]
#[cfg(feature = "ebpf")]
pub fn attach_pair(prog_name: &str) -> (&'static str, &'static str) {
    match prog_name {
        event::PROGRAM_NAME => (event::TRACEPOINT_CATEGORY, event::TRACEPOINT_EVENT),
        "sched_stat_runtime" => ("sched", "sched_stat_runtime"),
        "sched_stat_wait" => ("sched", "sched_stat_wait"),
        "sched_process_fork" => ("sched", "sched_process_fork"),
        "sched_process_exit" => ("sched", "sched_process_exit"),
        "mm_page_alloc" => ("kmem", "mm_page_alloc"),
        "block_bio_queue" => ("block", "block_bio_queue"),
        other => panic!("attach_pair: no tracepoint pair for program {other:?}"),
    }
}

/// BTF presence: /sys/kernel/btf/vmlinux (the tracepoint program
/// loads without BTF, but the doctor verdict reports it and future
/// probes need it).
pub fn btf_present() -> bool {
    std::path::Path::new("/sys/kernel/btf/vmlinux").exists()
}

/// bpffs mounted: /sys/fs/bpf is a bpf filesystem.
pub fn bpffs_mounted() -> bool {
    // The mount table read is std-only; a miss is an honest false.
    std::fs::read_to_string("/proc/mounts")
        .map(|table| bpffs_mounted_in(&table))
        .unwrap_or(false)
}

/// The parse half of the bpffs verdict, table-injected so the tests
/// pin it against real /proc/mounts shapes. The format is
/// `device mountpoint fstype options...` - the mountpoint is field
/// 1 and the fstype field 2 (night-masterzen-1: the CI netrunner
/// lane's evidence caught this row comparing the fstype column to
/// the path - a false negative on every host with bpffs mounted,
/// the doctor's verdict lying toward "not mounted").
fn bpffs_mounted_in(table: &str) -> bool {
    table.lines().any(|line| {
        let mut fields = line.split_whitespace();
        matches!(
            (fields.nth(1), fields.next()),
            (Some("/sys/fs/bpf"), Some("bpf"))
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_version_parses() {
        assert_eq!(parse_kernel_version("5.15.0-rc2"), Some((5, 15)));
        assert_eq!(
            parse_kernel_version("6.12.8-200.fc41.x86_64"),
            Some((6, 12))
        );
        assert_eq!(parse_kernel_version("garbage"), None);
        assert_eq!(parse_kernel_version("5"), None);
    }

    #[test]
    fn floor_is_5_15() {
        assert_eq!(KERNEL_FLOOR, (5, 15));
        assert!((5, 15) >= KERNEL_FLOOR);
        assert!((5, 14) < KERNEL_FLOOR);
    }

    /// The real /proc/mounts shapes the mount table reader meets
    /// (night-masterzen-1: the netrunner lane's evidence caught the
    /// column bug - these pins hold the fix).
    #[test]
    fn bpffs_table_parses() {
        // the live shape on a bpffs-mounted host
        let mounted = "proc /proc proc rw,nosuid,nodev,noexec,relatime 0 0\n\
                       none /sys/fs/bpf bpf rw,nosuid,nodev,noexec 0 0\n\
                       sysfs /sys sysfs rw 0 0\n";
        assert!(bpffs_mounted_in(mounted));
        // the fstype must MATCH, not just the path (a cgroup2 or
        // sysfs mount on the same path is not bpffs)
        let wrong_fs = "none /sys/fs/bpf sysfs rw 0 0\n";
        assert!(!bpffs_mounted_in(wrong_fs));
        // no bpffs anywhere: the honest false
        let absent = "proc /proc proc rw 0 0\nsysfs /sys sysfs rw 0 0\n";
        assert!(!bpffs_mounted_in(absent));
        // the old bug's shape, spelled out: the fstype column is
        // field 2, the path field 1 - a fstype never equals a path
        let old_bug_table = "none /sys/fs/bpf bpf rw 0 0\n";
        assert!(bpffs_mounted_in(old_bug_table));
        assert!(!bpffs_mounted_in("proc /proc proc rw 0 0\n"));
    }

    #[test]
    fn pin_names_are_stable() {
        // The pin contract: these names are the detach sweep's and
        // status's world. Changing one is a protocol break.
        assert_eq!(pins::PROGRAM, "oqs_engine");
        assert_eq!(pins::LINK, "oqs_engine_link");
        assert_eq!(pins::EVENTS, "exec_events");
        assert_eq!(pins::LOSS, "loss_stats");
        assert_eq!(pins::RUNTIME_PROGRAM, "runtime_oqs_engine");
        assert_eq!(pins::RUNTIME_LINK, "runtime_oqs_engine_link");
        assert_eq!(pins::RUNTIME, "runtime_ns");
        assert_eq!(pins::WAIT_PROGRAM, "wait_oqs_engine");
        assert_eq!(pins::WAIT_LINK, "wait_oqs_engine_link");
        assert_eq!(pins::WAIT, "wait_ns");
        assert_eq!(pins::FORK_PROGRAM, "fork_oqs_engine");
        assert_eq!(pins::FORK_LINK, "fork_oqs_engine_link");
        assert_eq!(pins::EXIT_PROGRAM, "exit_oqs_engine");
        assert_eq!(pins::EXIT_LINK, "exit_oqs_engine_link");
        assert_eq!(pins::PAGE_PROGRAM, "page_oqs_engine");
        assert_eq!(pins::PAGE_LINK, "page_oqs_engine_link");
        assert_eq!(pins::PAGE, "page_alloc");
        assert_eq!(pins::BLOCK_PROGRAM, "block_oqs_engine");
        assert_eq!(pins::BLOCK_LINK, "block_oqs_engine_link");
        assert_eq!(pins::BLOCK, "block_bytes");
    }
}
