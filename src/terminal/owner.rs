// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! One active TUI writer per tty. While a session runs it owns the
//! terminal's screen, cursor and termios; a second session on the
//! same terminal would interleave two frame streams - two diff
//! renderers each believing the screen is its own - and race each
//! other's restore bytes. `acquire` takes an exclusive `flock` on
//! a lock file named by the terminal's device number:
//!
//!   `{XDG_RUNTIME_DIR | /tmp}/zyclanium-tui-{uid}-{rdev}.lock`
//!
//! The uid rides in the name and the lock is taken only on a file
//! the invoking user owns (night-oQs-1): the `/tmp` fallback is a
//! sticky world-writable directory where another user can pre-create
//! any predictable name, so a file another user owns at this
//! session's lock name is never locked or written - the holder's pid
//! never lands in a foreign file - and the session degrades to the
//! unguarded shape the next paragraph describes.
//!
//! A refused second session is told who holds the terminal and
//! leaves the terminal untouched (no byte, no termios change: the
//! refusal lands before anything is entered). A stdout that is not
//! a terminal owns nothing. A lock that cannot be established at
//! all (a read-only runtime dir, a full tmpfs, a foreign file in
//! the sticky dir) degrades to an unguarded session: the viewport
//! still renders, only the second-writer guard is absent. The lock
//! lives exactly as long as the returned owner - the kernel closes
//! the descriptor when the session ends, crashed or not, so no
//! stale lock survives a dead session. The per-user runtime dir
//! sees that user's sessions only (the `su` cross-user case is out
//! of the lock's reach by design).

use std::fs::{File, OpenOptions};
use std::io::{IsTerminal, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// The tty's writer seat: holds the lock file open for as long as
/// the session lives (the drop releases the tty).
pub struct TtyOwner {
    file: File,
    path: PathBuf,
}

impl TtyOwner {
    /// The lock file behind this ownership.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Why a lock is not ours.
#[derive(Debug)]
enum Holder {
    /// Another session holds it (its pid, when its file names one).
    Busy(Option<u32>),
    /// The lock could not be taken at all (os error).
    Os(std::io::Error),
}

/// Take the tty's writer seat (the module doc carries the rules).
/// None when stdout is not a terminal or no lock could be made; a
/// refusal when another session already holds this terminal.
pub fn acquire() -> Result<Option<TtyOwner>> {
    if !std::io::stdout().is_terminal() {
        return Ok(None);
    }
    let Some(rdev) = stdout_rdev() else {
        return Ok(None);
    };
    let uid = nix::unistd::geteuid().as_raw();
    let path = lock_dir().join(format!("zyclanium-tui-{uid}-{rdev}.lock"));
    // An unmakeable lock is an unguarded session, never a dead one.
    let Ok(mut file) = open_lock(&path) else {
        return Ok(None);
    };
    // A file another user owns at this name is no seat of ours: a
    // planted file in the sticky fallback is neither locked nor
    // written (the pid stays out of a foreign file).
    if !owned_by_us(&file) {
        return Ok(None);
    }
    match lock(&file) {
        Ok(()) => {}
        Err(Holder::Busy(holder)) => {
            let holder = holder
                .map(|pid| format!("pid {pid}"))
                .unwrap_or_else(|| "pid unknown".to_string());
            return Err(Error::runtime(format!(
                "refused: this terminal already has a zyclanium session ({holder}); \
                 one writer per tty - quit that session (q) or run this one on another terminal"
            )));
        }
        Err(Holder::Os(_)) => return Ok(None),
    }
    // The pid is what a refusal quotes; a file that refuses the
    // write still locks (the holder is then simply unknown).
    let _ = announce(&mut file);
    Ok(Some(TtyOwner { file, path }))
}

/// The lock's directory: XDG_RUNTIME_DIR when it names an
/// absolute, existing directory (per-user, mode 0700 on a compliant
/// host); /tmp otherwise.
fn lock_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        let dir = PathBuf::from(dir);
        if dir.is_absolute() && dir.is_dir() {
            return dir;
        }
    }
    PathBuf::from("/tmp")
}

/// stdout's device number when stdout is a terminal (a console, a
/// pty slave - two paths to one pty share it); None otherwise.
fn stdout_rdev() -> Option<u64> {
    // SAFETY: fstat writes into the fully sized `stat` local for
    // this process's own stdout descriptor; nothing else is read.
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: as above; the pointer names the initialized local.
    let rc = unsafe { libc::fstat(1, &mut stat) };
    if rc == 0 {
        Some(stat.st_rdev as u64)
    } else {
        None
    }
}

/// The lock file, created 0600, never truncated, never through a
/// symlink (a planted link in the sticky dir must not aim the pid
/// write at somebody's file).
fn open_lock(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
}

/// True when the open file belongs to the effective user.
fn owned_by_us(file: &File) -> bool {
    use std::os::unix::fs::MetadataExt;
    file.metadata()
        .map(|meta| meta.uid() == nix::unistd::geteuid().as_raw())
        .unwrap_or(false)
}

/// flock(2): exclusive, never waiting. The holder's pid comes back
/// when someone else has the lock.
fn lock(file: &File) -> std::result::Result<(), Holder> {
    // SAFETY: flock reads the descriptor's open file description
    // only; a plain fd on a file this process opened.
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    match error.raw_os_error() {
        Some(libc::EWOULDBLOCK) => Err(Holder::Busy(read_holder(file))),
        _ => Err(Holder::Os(error)),
    }
}

/// The pid the lock file names (None when it names none).
fn read_holder(mut file: &File) -> Option<u32> {
    let mut text = String::new();
    file.seek(SeekFrom::Start(0)).ok()?;
    file.read_to_string(&mut text).ok()?;
    text.trim().parse().ok()
}

/// Name this process as the holder.
fn announce(file: &mut File) -> std::io::Result<()> {
    file.set_len(0)?;
    file.seek(SeekFrom::Start(0))?;
    writeln!(file, "{}", std::process::id())
}

// Miri's isolation forbids every op these tests need (create,
// flock, symlink, unlink) - the same ignore-with-reason idiom the
// prebuilt tests carry, so the miri run still counts them.
#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "zyclanium-owner-{name}-{}.lock",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        path
    }

    /// One open file description holds the lock: a second open of
    /// the same file is refused and names the first holder's pid;
    /// the lock dies with the first owner.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "miri's isolation forbids create/flock/unlink on the lock file"
    )]
    fn a_second_writer_is_refused_by_pid() {
        let path = scratch("second");
        let mut first = open_lock(&path).expect("the first open creates the lock file");
        lock(&first).expect("the first takes the lock");
        announce(&mut first).expect("the first names its pid");
        let second = open_lock(&path).expect("a second open is plain");
        match lock(&second) {
            Err(Holder::Busy(Some(pid))) => {
                assert_eq!(pid, std::process::id(), "the refusal names the holder")
            }
            other => panic!("expected a busy refusal naming a pid, got {other:?}"),
        }
        drop(first);
        lock(&second).expect("the lock died with the first owner");
        drop(second);
        let _ = std::fs::remove_file(&path);
    }

    /// The seat is taken only on a file the invoking user owns.
    #[test]
    #[cfg_attr(miri, ignore = "miri's isolation forbids create/open on the lock file")]
    fn an_owned_lock_file_is_ours() {
        let path = scratch("owned");
        let file = open_lock(&path).expect("the open creates the lock file");
        assert!(
            owned_by_us(&file),
            "a file this user created is this user's"
        );
        drop(file);
        let _ = std::fs::remove_file(&path);
    }

    /// A lock file that is a symlink is never followed: the pid
    /// write can never land on the link's target.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "miri's isolation forbids symlink/unlink on the lock file"
    )]
    fn a_symlinked_lock_file_is_not_followed() {
        let target = scratch("target");
        let link = scratch("link");
        std::fs::write(&target, b"do not clobber").expect("the target exists");
        std::os::unix::fs::symlink(&target, &link).expect("the link points at the target");
        assert!(open_lock(&link).is_err(), "O_NOFOLLOW refuses the link");
        assert_eq!(
            std::fs::read(&target).unwrap(),
            b"do not clobber",
            "the target is untouched"
        );
        let _ = std::fs::remove_file(&link);
        let _ = std::fs::remove_file(&target);
    }
}
