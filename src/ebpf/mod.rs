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
    let names = [pins::PROGRAM, pins::LINK, pins::EVENTS, pins::LOSS];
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
pub mod pins {
    /// The eBPF program pin.
    pub const PROGRAM: &str = "tap";
    /// The bpf_link pin (what keeps the tap firing after attach
    /// exits — the daemonless contract).
    pub const LINK: &str = "tap_link";
    /// The events ringbuf pin.
    pub const EVENTS: &str = "exec_events";
    /// The loss-certificate array pin.
    pub const LOSS: &str = "loss_stats";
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

/// The lane stamp from the build (source-built or dormant), for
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
        .map(|table| {
            table
                .lines()
                .any(|line| line.split_whitespace().nth(2) == Some("/sys/fs/bpf"))
        })
        .unwrap_or(false)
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

    #[test]
    fn pin_names_are_stable() {
        // The pin contract: these names are the detach sweep's and
        // status's world. Changing one is a protocol break.
        assert_eq!(pins::PROGRAM, "tap");
        assert_eq!(pins::LINK, "tap_link");
        assert_eq!(pins::EVENTS, "exec_events");
        assert_eq!(pins::LOSS, "loss_stats");
    }
}
