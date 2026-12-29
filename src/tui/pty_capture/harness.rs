// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The pty harness of the capture battery (tests only): the parent
//! side's pseudoterminal, the child spawn (this very test binary,
//! on the slave, in a new session that takes the slave as its
//! controlling terminal - the seat a shell gives a TUI), and the
//! probes' engine on the child side.
//!
//! The parent holds the slave open for the whole test, so it never
//! blocks on a master read (that read would never see an end): it
//! polls, and reads only what is there.

use std::fs::File;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use nix::pty::{Winsize, openpty};
use nix::sys::termios::{LocalFlags, tcgetattr};

use super::vt::Screen;
use crate::tui::session::{SessionTick, TuiOptions};
use crate::tui::stats::TickStats;
use crate::tui::view_table::TableRow;
use crate::tui::view_tree::TreeNode;

/// The env var that turns a probe test into its child-side act.
pub(super) const PROBE: &str = "ZYCLANIUM_PTY_PROBE";
/// The env var that turns the shell helper into its act (the job
/// seat's direct child); its value names the probe it runs.
pub(super) const SHELL: &str = "ZYCLANIUM_PTY_SHELL";
/// Where the shell helper notes its job's pid, inside the runtime
/// dir.
pub(super) const JOB_PID: &str = "job.pid";
/// The generous ceiling of any wait: a wedged child fails its
/// test instead of hanging the battery.
pub(super) const CEILING: Duration = Duration::from_secs(8);
/// The entry's bytes: alternate screen, cursor hidden.
pub(super) const ENTER: &[u8] = b"\x1b[?1049h\x1b[?25l";
/// The clear before frame 0.
pub(super) const CLEAR: &[u8] = b"\x1b[0m\x1b[2J\x1b[H";
/// The restore's bytes: SGR reset, cursor shown, main screen.
pub(super) const RESTORE: &[u8] = b"\x1b[0m\x1b[?25h\x1b[?1049l";

/// The pseudoterminal: the raw capture and the screen grow with
/// every byte read off the master.
pub(super) struct Pty {
    master: OwnedFd,
    slave: OwnedFd,
    /// The flags the terminal was opened with (the shell's).
    cooked: (bool, bool, bool),
    pub(super) screen: Screen,
    pub(super) raw: Vec<u8>,
}

impl Pty {
    pub(super) fn open(rows: usize, cols: usize) -> Self {
        let size = Winsize {
            ws_row: rows as u16,
            ws_col: cols as u16,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        let pair = openpty(Some(&size), None).expect("the pty pair opens");
        let cooked = termios_flags(&pair.master);
        Self {
            master: pair.master,
            slave: pair.slave,
            cooked,
            screen: Screen::new(rows, cols),
            raw: Vec::new(),
        }
    }

    /// The child: this very test binary, one probe test, on the
    /// slave, in a new session that takes the slave as its
    /// controlling terminal - the direct child of the test.
    pub(super) fn spawn(&self, mode: &str, runtime: &Path) -> Child {
        self.launch(mode, runtime, false)
    }

    /// A job behind a session shell: the direct child is the
    /// `probe_shell` helper (the session's leader), and the probe
    /// runs in a process group of its own, as the foreground job -
    /// exactly the seat an interactive shell gives a program. It
    /// takes that seat for a stop to be real: the kernel discards
    /// the stop signals sent to an ORPHANED process group (no
    /// member has a parent in another group of the session), and a
    /// direct child of the test always is one.
    pub(super) fn spawn_job(&self, mode: &str, runtime: &Path) -> Child {
        self.launch(mode, runtime, true)
    }

    /// One spawn on the slave. fd 1 starts as /dev/null: the
    /// harness's own opening lines (running N tests, the test's
    /// name) land there, never on the captured screen - the probe
    /// puts the terminal on fd 1 itself ([`mount_stdout`]) before
    /// it writes a byte.
    fn launch(&self, mode: &str, runtime: &Path, as_job: bool) -> Child {
        let name = if as_job {
            "tui::pty_capture::probes::probe_shell".to_string()
        } else {
            format!("tui::pty_capture::probes::probe_{mode}")
        };
        let mut command = Command::new(std::env::current_exe().expect("the test binary path"));
        command
            .args([
                "--exact",
                name.as_str(),
                "--nocapture",
                "--test-threads",
                "1",
            ])
            .env(if as_job { SHELL } else { PROBE }, mode)
            .env("TERM", "xterm-256color")
            .env("XDG_RUNTIME_DIR", runtime)
            .env_remove("NO_COLOR")
            .stdin(File::from(self.slave.try_clone().expect("slave stdin")))
            .stdout(File::create("/dev/null").expect("/dev/null opens"))
            .stderr(File::from(self.slave.try_clone().expect("slave stderr")));
        // SAFETY: pre_exec runs on the child's single thread
        // between fork and exec, where async-signal-safety is the
        // only law and the calls below obey it.
        unsafe {
            command.pre_exec(|| {
                // SAFETY: stdio is already the slave; setsid, the
                // ioctl and signal() touch no memory beyond the
                // kernel's own session and signal bookkeeping. The
                // signals go to their defaults: the clean seat an
                // interactive shell hands a foreground program,
                // whatever the battery's own runner inherited.
                let _ = libc::setsid();
                let _ = libc::ioctl(0, libc::TIOCSCTTY, 0);
                for sig in [
                    libc::SIGINT,
                    libc::SIGTERM,
                    libc::SIGHUP,
                    libc::SIGQUIT,
                    libc::SIGWINCH,
                    libc::SIGTSTP,
                    libc::SIGCONT,
                ] {
                    let _ = libc::signal(sig, libc::SIG_DFL);
                }
                Ok(())
            });
        }
        command.spawn().expect("the probe spawns")
    }

    /// Read the master until `quiet` passes with no new byte.
    pub(super) fn drain(&mut self, quiet: Duration) {
        loop {
            let mut pfd = libc::pollfd {
                fd: self.master.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: pfd is a fully initialized pollfd behind the
            // pointer; poll writes revents only.
            let ready =
                unsafe { libc::poll(&mut pfd, 1, quiet.as_millis().min(i32::MAX as u128) as i32) };
            if ready <= 0 {
                return;
            }
            let mut buf = [0u8; 65536];
            // SAFETY: read writes at most buf.len() bytes into
            // the array, and only when the master has them.
            let n =
                unsafe { libc::read(self.master.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                return;
            }
            let fresh = &buf[..n as usize];
            self.raw.extend_from_slice(fresh);
            self.screen.feed(fresh);
        }
    }

    /// Poll until `done` holds (true), or the ceiling (false).
    pub(super) fn wait_until(&mut self, done: &dyn Fn(&Pty) -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < CEILING {
            self.drain(Duration::from_millis(15));
            if done(self) {
                return true;
            }
        }
        false
    }

    /// Bytes into the slave's input (what a keyboard does).
    pub(super) fn send(&self, bytes: &[u8]) {
        // SAFETY: write only reads `bytes`; the descriptor is the
        // master of this pty.
        let _ = unsafe { libc::write(self.master.as_raw_fd(), bytes.as_ptr().cast(), bytes.len()) };
    }

    /// A window resize, as a terminal emulator performs it.
    pub(super) fn resize(&mut self, rows: usize, cols: usize) {
        let size = Winsize {
            ws_row: rows as u16,
            ws_col: cols as u16,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: TIOCSWINSZ reads a fully initialized winsize
        // behind the pointer; the descriptor is ours.
        let _ = unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &size) };
        self.screen.resize(rows, cols);
    }

    /// (ECHO, ICANON, ISIG): the three flags raw mode turns and
    /// the restore puts back (termios is shared by both ends).
    pub(super) fn flags(&self) -> (bool, bool, bool) {
        termios_flags(&self.master)
    }

    /// The terminal is the shell's again: the flags the pty was
    /// opened with are back.
    pub(super) fn cooked_again(&self, what: &str) {
        let now = self.flags();
        self.checked(
            now == self.cooked,
            &format!(
                "{what}: the flags are {now:?}, the shell's were {:?}",
                self.cooked
            ),
        );
    }

    /// Raw mode is on: echo and canon off, signals as they were.
    pub(super) fn raw_mode(&self, what: &str) {
        let now = self.flags();
        self.checked(
            !now.0 && !now.1 && now.2 == self.cooked.2,
            &format!("{what}: the flags are {now:?}"),
        );
    }

    /// A failing assertion names its capture and its screen.
    pub(super) fn checked(&self, ok: bool, what: &str) {
        if !ok {
            let tail = &self.raw[self.raw.len().saturating_sub(3000)..];
            panic!(
                "{what} - the capture tail:\n{}\n--- the screen ---\n{}",
                String::from_utf8_lossy(tail),
                self.screen.text()
            );
        }
    }
}

/// (ECHO, ICANON, ISIG) of the pty behind `fd` (termios is shared
/// by the master and the slave).
fn termios_flags<Fd: std::os::fd::AsFd>(fd: Fd) -> (bool, bool, bool) {
    let attrs = tcgetattr(fd).expect("the pty termios reads");
    (
        attrs.local_flags.contains(LocalFlags::ECHO),
        attrs.local_flags.contains(LocalFlags::ICANON),
        attrs.local_flags.contains(LocalFlags::ISIG),
    )
}

/// The probe's first act: the terminal (stdin's slave) goes on
/// fd 1, where the session writes and the parent reads. The
/// harness's buffered opening line goes to the /dev/null fd 1 was.
pub(super) fn mount_stdout() {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    // SAFETY: dup2 copies our own stdin onto our own fd 1.
    unsafe {
        libc::dup2(0, 1);
    }
}

/// The exit code of a finished probe. The master is drained while
/// the child runs: a child writing past the pty's buffer would
/// block on its own output if nobody read the other end. A probe
/// that never leaves is killed at the ceiling and answers -1.
pub(super) fn finish(pty: &mut Pty, child: &mut Child) -> i32 {
    let start = Instant::now();
    loop {
        pty.drain(Duration::from_millis(15));
        if let Some(status) = child.try_wait().expect("the probe is polled") {
            pty.drain(Duration::from_millis(80));
            return status.code().unwrap_or(-1);
        }
        if start.elapsed() > CEILING {
            let _ = child.kill();
            let _ = child.wait();
            pty.drain(Duration::from_millis(80));
            return -1;
        }
    }
}

/// True once the job (the probe the shell helper runs) is stopped:
/// the state letter of /proc/<pid>/stat (a stop is not a reap,
/// and the job is not the test's own child to wait for).
pub(super) fn is_stopped(job: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{job}/stat"))
        .ok()
        .and_then(|stat| {
            stat.rsplit_once(')')
                .and_then(|(_, rest)| rest.trim_start().chars().next())
        })
        == Some('T')
}

/// The job's pid, once the shell helper notes it (the job runs
/// before the note lands; the note is one short write).
pub(super) fn the_job(runtime: &Path) -> u32 {
    let note = runtime.join(JOB_PID);
    let start = Instant::now();
    while start.elapsed() < CEILING {
        if let Ok(pid) = std::fs::read_to_string(&note).map(|s| s.trim().parse::<u32>())
            && let Ok(pid) = pid
            && pid != 0
        {
            return pid;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the shell helper never named its job");
}

/// A signal, as a `kill` from the shell.
pub(super) fn deliver(pid: u32, number: libc::c_int) {
    // SAFETY: kill addresses one pid the caller names (a child of
    // the test, or the job the helper noted).
    let _ = unsafe { libc::kill(pid as libc::pid_t, number) };
}

/// A private runtime dir per test (the tty lock lives there) and
/// a fresh 80x24 pty.
pub(super) fn opened(tag: &str) -> (Pty, PathBuf) {
    let runtime = std::env::temp_dir().join(format!("zyclanium-pty-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&runtime).expect("the runtime dir");
    (Pty::open(24, 80), runtime)
}

/// The exit any ordinary probe takes: q, then code 0, the restore
/// closing the stream, the shell's termios back.
pub(super) fn quit(pty: &mut Pty, child: &mut Child) {
    pty.send(b"q");
    let code = finish(pty, child);
    pty.checked(code == 0, "q leaves with 0");
    pty.checked(pty.raw.ends_with(RESTORE), "the restore closes the stream");
    pty.checked(!pty.screen.in_alt, "the shell's screen is back");
    pty.cooked_again("the termios is the shell's again");
}

/// Wait for the first frame: the alternate screen with the header
/// on it.
pub(super) fn the_first_frame(pty: &mut Pty) {
    let landed =
        pty.wait_until(&|p: &Pty| p.screen.in_alt && p.screen.text().contains("zyclanium"));
    pty.checked(landed, "the first frame never landed");
}

// ---------------------------------------------------------------------------
// the probes' engine (the child side)
// ---------------------------------------------------------------------------

pub(super) fn probe_is(mode: &str) -> bool {
    std::env::var(PROBE).ok().as_deref() == Some(mode)
}

/// A synthetic estate: one root and 150 named children - taller
/// than any viewport of the battery, stable between ticks.
pub(super) fn synthetic() -> SessionTick {
    let mut children = Vec::new();
    let mut rows = Vec::new();
    for i in 1..=150u32 {
        children.push(TreeNode::leaf(i, &format!("proc{i}"), 1.0));
        rows.push(TableRow {
            pid: i,
            cgroup: String::new(),
            cpu_pct: 1.0,
            runtime_ms: 1,
            wait_ms: Some(1),
            rss_bytes: None,
            state: 'S',
            name: format!("proc{i}"),
        });
    }
    let mut tree = TreeNode::leaf(1, "PIDONE-ROOT", 0.0);
    tree.children = children;
    SessionTick {
        rows,
        tree,
        stats: TickStats::default(),
    }
}

/// The probe's session: the real loop on the synthetic estate,
/// one tick a second (the default cadence), `tick` answering tick
/// number n. The exit is always process::exit - the libtest
/// summary never lands on the captured terminal.
pub(super) fn probe_run(mut tick: impl FnMut(u64) -> SessionTick, refusal_code: i32) -> ! {
    run_probe(false, Duration::from_secs(1), &mut tick, refusal_code)
}

/// The precision twin: the same real loop with --precision on
/// (the exact-counter header - the battery's precision lane; the
/// host gauges still come from the real /proc sampler).
pub(super) fn probe_run_precise(mut tick: impl FnMut(u64) -> SessionTick, refusal_code: i32) -> ! {
    run_probe(true, Duration::from_secs(1), &mut tick, refusal_code)
}

/// The precision lane at a longer cadence (--realtime N, N > 1):
/// the same real loop, its tick `cadence` long - the rates row must
/// name that window, never a per-second unit over an N-second total.
pub(super) fn probe_run_precise_at(
    cadence: Duration,
    mut tick: impl FnMut(u64) -> SessionTick,
    refusal_code: i32,
) -> ! {
    run_probe(true, cadence, &mut tick, refusal_code)
}

/// The body every probe runner shares: mount, run the real loop at
/// the given cadence, leave through process::exit with the
/// session's code.
fn run_probe(
    precision: bool,
    cadence: Duration,
    tick: &mut dyn FnMut(u64) -> SessionTick,
    refusal_code: i32,
) -> ! {
    mount_stdout();
    let options = TuiOptions {
        depth: 6,
        precision,
        framework: "oQs".to_string(),
        palette: "oQs".to_string(),
        color: false, // mono: the byte assertions stay deterministic
        tick: cadence,
    };
    let mut number = 0;
    let code = match crate::tui::session::run_interactive(&options, || {
        number += 1;
        Ok(tick(number))
    }) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("PROBE-REFUSED: {error}");
            refusal_code
        }
    };
    std::process::exit(code);
}
