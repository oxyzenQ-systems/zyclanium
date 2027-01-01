// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The update-check cooldown (the agent-swarm bound, the family's
//! one implemented mitigation).
//!
//! The scenario that motivated this: an autonomous agent with
//! zyclanium in its executable allowlist but WITHOUT raw shell
//! access can still be prompt-injected into a check-update loop.
//! Before the cooldown, every iteration was a full fetch against
//! api.github.com - a request storm the host's IP answers for, and
//! the one place where agent scale changes the harm class (every
//! local surface serializes or bounds; the outbound fetch was the
//! only unbounded one).
//!
//! The contract, in one paragraph: the update check performs at
//! most ONE completed network exchange per hour per user. A per-user
//! timestamp records when the last exchange completed; an invocation
//! inside the window answers with a disclosed throttle verdict and
//! exit 0, never a second fetch. Every failure fails OPEN - an
//! unreadable, absent, or garbage stamp means the check proceeds. The
//! stamp is runtime throttle state, not configuration: XDG_RUNTIME_DIR
//! (the per-user 0700 tmpfs systemd provides) is the primary lane;
//! the /tmp fallback (uid-suffixed) is opened link-proof and
//! ownership-checked (night-oQs-1): a planted symlink is refused by
//! the kernel (O_NOFOLLOW) instead of being followed into another
//! user's file, and a stamp another user owns is neither read nor
//! written, so a pre-planted future timestamp no longer suppresses
//! this user's checks. The stamp is written only
//! after a real exchange completed - so transient infra failures
//! (DNS, timeout) never suppress a retry.

use std::path::PathBuf;

/// One completed exchange per hour per user - the window matches the
/// GitHub API's own hourly unauthenticated rate-limit unit: the
/// throttle is sized to the remote's cadence, not to a guess.
pub(crate) const UPDATE_COOLDOWN_SECS: u64 = 3600;

/// The per-user stamp path (pure - unit-pinned).
///
/// XDG_RUNTIME_DIR (set by systemd/logind on modern Linux) is a
/// per-user 0700 tmpfs: only the invoking user can read or plant the
/// stamp, which makes it the correct trust boundary for per-user
/// runtime state. When it is unset (containers, non-session
/// contexts), the /tmp fallback carries the uid in the name so
/// different users never share each other's throttle.
#[must_use]
pub(crate) fn stamp_path(xdg_runtime_dir: Option<&str>, uid: u32) -> PathBuf {
    match xdg_runtime_dir {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir).join("zyclanium-update.stamp"),
        _ => PathBuf::from(format!("/tmp/.zyclanium-update-{uid}")),
    }
}

/// Seconds remaining in the cooldown window, or `None` when the
/// window has elapsed and a new fetch is allowed (pure).
///
/// `Some(remaining)` strictly means `remaining > 0` - the boundary
/// instant (age exactly one window) and everything past it read
/// `None`, so the caller's `if let` arm is the whole throttle
/// decision. A stamp in the future (clock skew, or the documented
/// /tmp plant) saturates the age to zero - the full window remains,
/// and the throttle verdict discloses it.
#[must_use]
pub(crate) fn cooldown_remaining(now_secs: u64, last_fetch_secs: u64) -> Option<u64> {
    let age = now_secs.saturating_sub(last_fetch_secs);
    UPDATE_COOLDOWN_SECS
        .checked_sub(age)
        .filter(|remaining| *remaining > 0)
}

/// Read the last-fetch timestamp from the stamp file. Any failure -
/// absent, unreadable, non-numeric, torn write, a planted link, a
/// file another user owns - is `None`: the cooldown fails open, a
/// broken or foreign stamp never blocks a check.
pub(crate) fn read_stamp(path: &std::path::Path) -> Option<u64> {
    use std::io::Read;
    let mut text = String::new();
    open_own_stamp(path, false)?
        .read_to_string(&mut text)
        .ok()?;
    text.trim().parse::<u64>().ok()
}

/// Record `now_secs` as the last completed exchange. Write errors
/// are ignored (fail-open): an unwritable stamp costs a redundant
/// fetch, never a suppressed check.
pub(crate) fn write_stamp(path: &std::path::Path, now_secs: u64) {
    use std::io::Write;
    let Some(mut file) = open_own_stamp(path, true) else {
        return;
    };
    let _ = file.write_all(now_secs.to_string().as_bytes());
}

/// Open the stamp without following a planted link (O_NOFOLLOW) and
/// only when it is the invoking user's own file. The /tmp fallback
/// lives in a sticky world-writable directory: another user can
/// plant a link there, which a plain write would follow and clobber
/// the target of, or a file of their own, which they could later
/// rewind to suppress this user's checks. The kernel refuses the
/// link (ELOOP); this function refuses the foreign owner. `None`
/// when the stamp cannot be opened as this user's own.
fn open_own_stamp(path: &std::path::Path, write: bool) -> Option<std::fs::File> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let mut options = std::fs::OpenOptions::new();
    options.read(true).custom_flags(libc::O_NOFOLLOW);
    if write {
        options.write(true).create(true).truncate(true).mode(0o600);
    }
    let file = options.open(path).ok()?;
    let owned = file
        .metadata()
        .map(|meta| meta.uid() == nix::unistd::geteuid().as_raw())
        .unwrap_or(false);
    owned.then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("zyclanium-stamp-{name}-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    /// The stamp lands as this user's own 0600 file and reads back.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "miri's isolation forbids create/open/unlink on the stamp file"
    )]
    fn a_stamp_lands_private_and_reads_back() {
        use std::os::unix::fs::PermissionsExt;
        let path = scratch("own");
        write_stamp(&path, 1_735_689_600);
        assert_eq!(read_stamp(&path), Some(1_735_689_600));
        let mode = std::fs::metadata(&path)
            .expect("the stamp exists")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "the stamp is private to its user");
        let _ = std::fs::remove_file(&path);
    }

    /// A planted symlink at the stamp's name is never followed: the
    /// write is refused and the link's target keeps its bytes (the
    /// /tmp fallback is a sticky world-writable directory).
    #[test]
    #[cfg_attr(
        miri,
        ignore = "miri's isolation forbids create/open/unlink on the stamp file"
    )]
    fn a_planted_link_is_not_followed() {
        let target = scratch("target");
        let link = scratch("link");
        std::fs::write(&target, b"do not clobber").expect("the target exists");
        std::os::unix::fs::symlink(&target, &link).expect("the link points at the target");
        write_stamp(&link, 1_735_689_600);
        assert_eq!(
            std::fs::read(&target).unwrap(),
            b"do not clobber",
            "the target is untouched"
        );
        assert_eq!(read_stamp(&link), None, "a link is no stamp");
        let _ = std::fs::remove_file(&link);
        let _ = std::fs::remove_file(&target);
    }

    /// An absent stamp fails open.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "miri's isolation forbids create/open/unlink on the stamp file"
    )]
    fn an_absent_stamp_fails_open() {
        assert_eq!(read_stamp(&scratch("absent")), None);
    }
}
