// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The kernel.sched_schedstats knob's WRITE lane: the wait probe's
//! events are gated by this sysctl (CONFIG_SCHEDSTATS compiles the
//! tracepoint family in, the static key turns it on and off at
//! runtime) while sched_stat_runtime is emitted unconditionally.
//! Attach ensures the knob reads 1 - a write needs CAP_SYS_ADMIN
//! and attach already runs as root - and records the previous
//! value, so detach restores exactly what was there (the
//! charter's read-only law bent ONCE here, by the owner's order,
//! reversibly and reported). The knob's READ side lives with the
//! TUI's stats (one source of truth); the doctor and status
//! render its verdicts, and the TUI footer carries the same
//! verdict. A failed write is never fatal to attach: the verdict
//! states the truth loudly and names the fix.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
#[cfg(test)]
use crate::tui::stats::knob_of;
use crate::tui::stats::{KNOB, Knob, read_knob};

/// The marker directory (root's runtime space; detach runs as
/// root too, so the marker is findable on the way out).
pub(crate) const MARKER_DIR: &str = "/run/zyclanium";
/// The marker file: the knob's value before attach touched it -
/// "0" or "absent".
const MARKER: &str = "schedstats-previous";

/// The verdict line attach prints, from the knob's state and the
/// write's outcome (None = the write succeeded, Some = its error
/// text). Pure, so the unit laws pin every wording.
pub fn ensure_line(knob: Knob, write_error: Option<&str>) -> String {
    match knob {
        Knob::On => "schedstats: on (the kernel offers the wait events)".to_string(),
        Knob::Off => match write_error {
            None => "schedstats: enabled (kernel.sched_schedstats was 0; detach restores it) - WAIT events ride".to_string(),
            Some(e) => format!(
                "schedstats: NOT enabled ({e}) - WAIT unavailable. fix: sysctl kernel.sched_schedstats=1"
            ),
        },
        Knob::Absent => {
            "schedstats: absent (the kernel predates the sysctl) - WAIT unavailable".to_string()
        }
    }
}

/// Attach's ensure: read the knob, write 1 when it reads 0,
/// record the previous value for the restore. The line is the
/// report; attach never fails on this step.
pub fn ensure_enabled() -> String {
    let knob = read_knob();
    let write_error = if knob == Knob::Off {
        write_knob("1").err().map(|e| format!("{e}"))
    } else {
        None
    };
    if knob == Knob::Off && write_error.is_none() {
        // The write landed: record what the knob was.
        let _ = record_previous("0");
    }
    ensure_line(knob, write_error.as_deref())
}

/// The verdict line detach prints, from the marker's word (None =
/// no marker: attach never touched the knob) and the write's
/// outcome. Pure, so the unit laws pin every wording.
pub fn restore_line(marker: Option<&str>, write_error: Option<&str>) -> String {
    match marker {
        None => "schedstats: nothing to restore (attach did not touch the knob)".to_string(),
        Some("0") => match write_error {
            None => "schedstats: restored (kernel.sched_schedstats back to 0)".to_string(),
            Some(e) => format!(
                "schedstats: restore FAILED ({e}) - the knob stays 1; the marker remains; sysctl kernel.sched_schedstats=0 puts it back"
            ),
        },
        Some("absent") => "schedstats: nothing to restore (the knob was absent)".to_string(),
        Some(_) => "schedstats: the marker was unreadable - the knob is left as found".to_string(),
    }
}

/// Detach's restore: read the marker, put the knob back the way
/// attach found it, remove the marker. The line is the report.
pub fn restore_previous() -> String {
    let word = read_marker(&marker_path());
    let write_error = if word.as_deref() == Some("0") {
        write_knob("0").err().map(|e| format!("{e}"))
    } else {
        None
    };
    let line = restore_line(word.as_deref(), write_error.as_deref());
    // The marker's job is done (or its content was meaningless).
    let _ = std::fs::remove_file(marker_path());
    line
}

/// Write the sysctl (CAP_SYS_ADMIN required - attach and detach
/// run as root).
fn write_knob(value: &str) -> Result<()> {
    std::fs::write(KNOB, value).map_err(|e| {
        Error::runtime(format!(
            "cannot write kernel.sched_schedstats: {e} (CAP_SYS_ADMIN required)"
        ))
    })
}

/// Record the knob's previous value for the restore.
fn record_previous(word: &str) -> Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = PathBuf::from(MARKER_DIR);
    // The marker directory is created root-owned 0755 by explicit
    // mode, never by the caller's umask: no unprivileged hand can
    // plant a link or a file under it. One level under /run, which
    // every Linux host carries.
    if !dir.is_dir() {
        std::fs::DirBuilder::new()
            .mode(0o755)
            .create(&dir)
            .map_err(|e| Error::runtime(format!("cannot create {MARKER_DIR}: {e}")))?;
    }
    let path = marker_path();
    write_marker(&path, word)?;
    Ok(path)
}

/// Write the marker without following a planted link: O_NOFOLLOW
/// refuses a symlink at the marker's name (the lock-file law of
/// terminal/owner.rs), and the explicit 0600 mode never rides the
/// caller's umask.
fn write_marker(path: &Path, word: &str) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| Error::runtime(format!("cannot write the schedstats marker: {e}")))?;
    file.write_all(word.as_bytes())
        .map_err(|e| Error::runtime(format!("cannot write the schedstats marker: {e}")))
}

/// The marker's word: `None` when the marker is absent, a link, or
/// unreadable (the restore then leaves the knob as found).
fn read_marker(path: &Path) -> Option<String> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .ok()?;
    let mut word = String::new();
    file.read_to_string(&mut word).ok()?;
    Some(word.trim().to_string())
}

/// The marker's path.
fn marker_path() -> PathBuf {
    PathBuf::from(MARKER_DIR).join(MARKER)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ensure verdicts: on is a no-op, a landed write reports
    /// the enablement and the restore, a failed write names the
    /// fix, an absent knob names its era.
    #[test]
    fn the_ensure_verdicts_are_pinned() {
        assert_eq!(
            ensure_line(Knob::On, None),
            "schedstats: on (the kernel offers the wait events)"
        );
        assert_eq!(
            ensure_line(Knob::Off, None),
            "schedstats: enabled (kernel.sched_schedstats was 0; detach restores it) - WAIT events ride"
        );
        let line = ensure_line(
            Knob::Off,
            Some(
                "cannot write kernel.sched_schedstats: permission denied (CAP_SYS_ADMIN required)",
            ),
        );
        assert!(line.contains("NOT enabled"), "{line:?}");
        assert!(line.contains("WAIT unavailable"), "{line:?}");
        assert!(
            line.contains("sysctl kernel.sched_schedstats=1"),
            "{line:?}"
        );
        assert_eq!(
            ensure_line(Knob::Absent, None),
            "schedstats: absent (the kernel predates the sysctl) - WAIT unavailable"
        );
    }

    /// The restore verdicts: no marker means nothing was touched;
    /// a "0" restores; "absent" needs nothing; garbage is honest.
    #[test]
    fn the_restore_verdicts_are_pinned() {
        assert_eq!(
            restore_line(None, None),
            "schedstats: nothing to restore (attach did not touch the knob)"
        );
        assert_eq!(
            restore_line(Some("0"), None),
            "schedstats: restored (kernel.sched_schedstats back to 0)"
        );
        let line = restore_line(
            Some("0"),
            Some(
                "cannot write kernel.sched_schedstats: permission denied (CAP_SYS_ADMIN required)",
            ),
        );
        assert!(line.contains("restore FAILED"), "{line:?}");
        assert!(line.contains("the marker remains"), "{line:?}");
        assert_eq!(
            restore_line(Some("absent"), None),
            "schedstats: nothing to restore (the knob was absent)"
        );
        assert!(
            restore_line(Some("junk"), None).contains("left as found"),
            "an unreadable marker says so"
        );
    }

    /// The knob classifier answers the attach lane's words (the
    /// sysctl file's own form: "0\n" and "1\n").
    #[test]
    fn the_knob_words_round_trip() {
        assert_eq!(knob_of("1\n"), Knob::On);
        assert_eq!(knob_of("0\n"), Knob::Off);
        assert_eq!(crate::tui::stats::KNOB, "/proc/sys/kernel/sched_schedstats");
    }

    /// The marker write never follows a planted link (night-oQs-1),
    /// and the marker reads back only as a plain file.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "miri's isolation forbids create/symlink/unlink on the marker file"
    )]
    fn the_marker_never_follows_a_planted_link() {
        let dir = std::env::temp_dir();
        let pid = std::process::id();
        let target = dir.join(format!("zyclanium-marker-target-{pid}.txt"));
        let link = dir.join(format!("zyclanium-marker-link-{pid}.txt"));
        let plain = dir.join(format!("zyclanium-marker-plain-{pid}.txt"));
        let _ = std::fs::remove_file(&link);
        std::fs::write(&target, b"do not clobber").expect("the target exists");
        std::os::unix::fs::symlink(&target, &link).expect("the link points at the target");
        assert!(
            write_marker(&link, "0").is_err(),
            "O_NOFOLLOW refuses the link"
        );
        assert_eq!(
            std::fs::read(&target).unwrap(),
            b"do not clobber",
            "the target is untouched"
        );
        assert_eq!(read_marker(&link), None, "a link is no marker");
        write_marker(&plain, "0").expect("a plain marker writes");
        assert_eq!(read_marker(&plain).as_deref(), Some("0"));
        assert_eq!(
            read_marker(&dir.join(format!("zyclanium-marker-absent-{pid}"))),
            None
        );
        for path in [target, link, plain] {
            let _ = std::fs::remove_file(path);
        }
    }
}
