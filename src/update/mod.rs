// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! --check-update: the ONE outbound surface zyclanium carries.
//!
//! The exchange is the system's `curl` (the zyntralium contract):
//! the binary itself ships no HTTP or TLS stack (the skinny-diet
//! law) and the release host speaks https only - so the one fetch is
//! delegated to the tool every Linux distribution ships with TLS,
//! and a host without curl is told so by name, never left guessing a
//! version. Then the branded Update Check report (the family layout:
//! the banner frame, then the Current / Latest / Status / Source
//! field rows). The contract:
//!
//!   - REFUSED AS ROOT: a release check needs no privilege, so a
//!     root invocation (a `sudo` still in the shell) refuses with
//!     the reason and exit 1 rather than open a socket as root.
//!   - TIME-BOXED: curl's own 15s ceiling bounds the whole exchange.
//!     Nothing here can hang a shell.
//!   - SIZE-BOXED (night-oQs-1): curl refuses an answer past 1 MiB
//!     before it is buffered, so the untrusted body can never grow
//!     the process, and the URL rides behind curl's option
//!     terminator, so no value can become one of its flags.
//!   - NOTHING INVENTED: the latest version is read from the
//!     release record's `tag_name` and must BE a version (dotted
//!     digits with an optional pre-release label) - any other answer
//!     is a refusal, so a control byte or escape sequence from a
//!     compromised answer can never reach the terminal.
//!   - THE SWARM BOUND (cooldown.rs): at most one completed
//!     exchange per hour per user. Inside the window the report
//!     says "throttled" and no second fetch happens.
//!
//! The default endpoint rides `RELEASE_URL`; `ZYCLANIUM_UPDATE_URL`
//! overrides it for the tests (a loopback listener) - production
//! never sets it.

use crate::cli::Cli;
use crate::error::{Error, Result};
use crate::jobj;
use crate::output::{banner, field, ok_bold_out, println_safe, warn_bold_out};

mod cooldown;
mod fetch;
mod version;

use cooldown::{cooldown_remaining, read_stamp, stamp_path, write_stamp};
use fetch::{exchange, judge};
use version::compare;

/// The release record: the latest-release JSON of the project.
pub const RELEASE_URL: &str =
    "https://api.github.com/repos/oxyzenQ-systems/zyclanium/releases/latest";
/// The releases page, the human address the report names as its source.
pub const RELEASES_PAGE: &str = "https://github.com/oxyzenQ-systems/zyclanium/releases/latest";

/// What the check concluded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The latest release is this build's version (or older).
    UpToDate { latest: String },
    /// A newer release exists.
    UpdateAvailable { latest: String },
}

/// The root law, as a pure function of the effective uid: 0
/// refuses with the reason.
fn root_refusal(euid: u32) -> Option<String> {
    (euid == 0).then(|| {
        "--check-update refused: running as root (uid 0). a release check needs no \
         privilege and this lane runs no network fetch as root - retry without sudo"
            .to_string()
    })
}

/// The --check-update command: the root law, the swarm bound, the
/// one exchange, the report.
pub fn check_update(cli: &Cli) -> Result<i32> {
    let this = crate::info::VERSION;
    if let Some(reason) = root_refusal(nix::unistd::geteuid().as_raw()) {
        return Err(Error::runtime(reason));
    }
    let (url, source) = effective_urls();

    // The swarm bound: inside the hour window no second fetch
    // happens - a disclosed throttle, exit 0. A missing or broken
    // stamp fails open: the check proceeds.
    let now_secs = unix_now();
    let stamp = stamp_path(
        std::env::var("XDG_RUNTIME_DIR").ok().as_deref(),
        nix::unistd::geteuid().as_raw(),
    );
    if let Some(last_fetch) = read_stamp(&stamp)
        && let Some(remaining) = cooldown_remaining(now_secs, last_fetch)
    {
        return report_throttled(cli, &source, remaining);
    }

    // The window starts on a completed exchange and only there:
    // success or HTTP error, so a rate-limited storm throttles itself
    // after one round trip, while a transient failure (DNS, timeout,
    // refused - the Err arm, before the stamp) never suppresses the
    // retry the throttle would deny.
    let (body, status) = exchange(&url)?;
    write_stamp(&stamp, now_secs);
    let verdict = judge(&body, status).and_then(|latest| compare(this, &latest))?;
    let (status, latest) = match &verdict {
        Verdict::UpToDate { latest } => ("up_to_date", latest),
        Verdict::UpdateAvailable { latest } => ("update_available", latest),
    };
    if cli.print_json {
        print_json(jobj! {
            "this" => this,
            "latest" => latest.as_str(),
            "status" => status,
            "url" => url.as_str(),
        });
        return Ok(0);
    }
    for line in report(&verdict, &source) {
        println_safe(&line);
    }
    Ok(0)
}

/// The effective endpoint and the source row: the overrides when
/// `ZYCLANIUM_UPDATE_URL` is set (the tests), the release record
/// and the releases page otherwise.
fn effective_urls() -> (String, String) {
    match std::env::var("ZYCLANIUM_UPDATE_URL") {
        Ok(url) => (url.clone(), url),
        Err(_) => (RELEASE_URL.to_string(), RELEASES_PAGE.to_string()),
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn print_json(inner: crate::json::Json) {
    crate::outln!("{}", crate::json::envelope("check_update", inner).render());
}

fn report_throttled(cli: &Cli, source: &str, remaining: u64) -> Result<i32> {
    if cli.print_json {
        print_json(jobj! {
            "this" => crate::info::VERSION,
            "status" => "throttled",
            "url" => source,
            "retry_in_secs" => remaining,
        });
        return Ok(0);
    }
    for line in throttled_report(remaining, source) {
        println_safe(&line);
    }
    Ok(0)
}

/// The human report (the family's Update Check layout): the banner
/// frame, then the field rows in order (Current, Latest, Status with
/// the semantic ink - bold green up to date, bold yellow update
/// available - and Source). Returned as plain bytes, one line per
/// String: the ink wrappers render identity in Mono and NO_COLOR, so
/// the tests pin the exact surface.
fn report(verdict: &Verdict, source: &str) -> Vec<String> {
    let (latest, status_line) = match verdict {
        Verdict::UpToDate { latest } => (latest, ok_bold_out("up to date")),
        Verdict::UpdateAvailable { latest } => (latest, warn_bold_out("update available")),
    };
    vec![
        banner("zyclanium Update Check"),
        String::new(),
        field("Current:", crate::info::VERSION),
        field("Latest:", latest),
        field("Status:", &status_line),
        field("Source:", source),
    ]
}

/// The throttled report: no Current / Latest rows - no exchange
/// happened, so no version was read - the disclosed verdict with the
/// window's remaining time, and the source.
fn throttled_report(remaining: u64, source: &str) -> Vec<String> {
    let countdown = if remaining < 60 {
        "under a minute".to_string()
    } else {
        format!("{} minute(s)", remaining / 60)
    };
    vec![
        banner("zyclanium Update Check"),
        String::new(),
        field(
            "Status:",
            &format!(
                "{} — the hourly window closes in {countdown}",
                warn_bold_out("throttled")
            ),
        ),
        field("Source:", source),
    ]
}

/// The unreadable answer's refusal. The quoted head is sanitized the
/// way the comm boundary sanitizes: every control byte becomes `?`,
/// so an answer carrying escape sequences cannot reach the terminal
/// even through its own refusal.
fn unreadable(body: &str) -> Error {
    let shown: String = body
        .chars()
        .take(80)
        .map(|c| if c.is_control() { '?' } else { c })
        .collect();
    Error::runtime(format!(
        "--check-update: the answer carries no readable version (starts: '{shown}')"
    ))
}

#[cfg(test)]
mod tests {
    use super::version::is_version;
    use super::*;

    /// The root law is pure: uid 0 refuses, any other uid does not.
    #[test]
    fn root_is_refused_with_the_reason() {
        let reason = root_refusal(0).expect("root refuses");
        assert!(
            reason.starts_with("--check-update refused: running as root"),
            "{reason}"
        );
        assert!(reason.contains("without sudo"), "{reason}");
        assert!(root_refusal(1).is_none());
        assert!(root_refusal(1000).is_none());
    }

    /// The comparison: newer, same, older, and the unreadable.
    #[test]
    fn versions_compare_numerically() {
        assert_eq!(
            compare("1.0.0", "1.0.1").unwrap(),
            Verdict::UpdateAvailable {
                latest: "1.0.1".into()
            }
        );
        assert_eq!(
            compare("1.0.0", "1.0.0").unwrap(),
            Verdict::UpToDate {
                latest: "1.0.0".into()
            }
        );
        // A host that somehow reports an OLDER tag: not an update.
        assert_eq!(
            compare("1.10.0", "1.9.9").unwrap(),
            Verdict::UpToDate {
                latest: "1.9.9".into()
            }
        );
        assert!(compare("1.0.0", "not-a-version").is_err());
    }

    /// A pre-release build or answer is a version, and it sorts
    /// before the release it leads to (the 2.0.0-alpha.1 bump made
    /// the old comparator answer 'unreadable' for its own version).
    #[test]
    fn pre_release_versions_compare_by_semver_order() {
        let update = |latest: &str| Verdict::UpdateAvailable {
            latest: latest.into(),
        };
        let current = |latest: &str| Verdict::UpToDate {
            latest: latest.into(),
        };
        // the stable release is newer than its pre-releases
        assert_eq!(compare("2.0.0-alpha.1", "2.0.0").unwrap(), update("2.0.0"));
        assert_eq!(
            compare("2.0.0", "2.0.0-alpha.1").unwrap(),
            current("2.0.0-alpha.1")
        );
        assert_eq!(
            compare("2.0.0-alpha.1", "2.0.0-alpha.2").unwrap(),
            update("2.0.0-alpha.2")
        );
        assert_eq!(
            compare("2.0.0-alpha.1", "2.0.0-alpha.1").unwrap(),
            current("2.0.0-alpha.1")
        );
        assert_eq!(
            compare("2.0.0-alpha.1", "2.0.0-alpha.10").unwrap(),
            update("2.0.0-alpha.10")
        );
        assert_eq!(
            compare("2.0.0-alpha", "2.0.0-alpha.1").unwrap(),
            update("2.0.0-alpha.1")
        );
        assert_eq!(compare("2.0.0-alpha.1", "1.9.9").unwrap(), current("1.9.9"));
        assert!(compare("2.0.0-alpha.1", "2.0.0-alpha..1").is_err());
        assert!(!is_version("not-a-version"));
        assert!(is_version("2.0.0-alpha.1"));
        assert!(!is_version("2.0.0-"));
    }

    /// The human report: the branded Update Check layout - the banner
    /// frame, the blank, the Current / Latest / Status / Source rows
    /// (the field geometry, the value column at 14), the status ink
    /// an identity in the Mono test build.
    #[test]
    fn the_human_report_is_the_branded_update_check_layout() {
        let lines = report(
            &Verdict::UpToDate {
                latest: "2.0.0".to_string(),
            },
            RELEASES_PAGE,
        );
        assert_eq!(lines[0], "━━━ zyclanium Update Check ━━━");
        assert_eq!(lines[1], "");
        assert_eq!(
            lines[2],
            format!("  {:<11} {}", "Current:", crate::info::VERSION)
        );
        assert_eq!(lines[3], "  Latest:     2.0.0");
        assert_eq!(lines[4], "  Status:     up to date");
        assert_eq!(lines[5], format!("  {:<11} {}", "Source:", RELEASES_PAGE));
        let newer = report(
            &Verdict::UpdateAvailable {
                latest: "2.0.1".to_string(),
            },
            "http://h/x",
        );
        assert_eq!(newer[4], "  Status:     update available");
        assert_eq!(newer[5], "  Source:     http://h/x");
    }

    /// The throttled report discloses the verdict and the window.
    #[test]
    fn the_throttled_report_names_the_window() {
        let lines = throttled_report(3600, RELEASES_PAGE);
        assert_eq!(lines[0], "━━━ zyclanium Update Check ━━━");
        assert_eq!(lines[1], "");
        assert_eq!(
            lines[2],
            "  Status:     throttled — the hourly window closes in 60 minute(s)"
        );
        assert_eq!(lines[3], format!("  {:<11} {}", "Source:", RELEASES_PAGE));
        let under = throttled_report(59, RELEASES_PAGE);
        assert!(under[2].ends_with("under a minute"), "{}", under[2]);
    }

    /// The stamp arithmetic: the window, its boundary, and the skew.
    #[cfg(not(miri))]
    #[test]
    fn the_cooldown_window() {
        assert_eq!(
            cooldown_remaining(0, 0),
            Some(cooldown::UPDATE_COOLDOWN_SECS)
        );
        assert_eq!(cooldown_remaining(3599, 0), Some(1));
        assert_eq!(cooldown_remaining(3600, 0), None);
        assert_eq!(cooldown_remaining(9999, 0), None);
        // a stamp in the future (clock skew): the full window remains
        assert_eq!(
            cooldown_remaining(0, 500),
            Some(cooldown::UPDATE_COOLDOWN_SECS)
        );
        let stamp = std::env::temp_dir().join(format!("zyclanium-cooldown-{}", std::process::id()));
        let _ = std::fs::remove_file(&stamp);
        assert_eq!(read_stamp(&stamp), None, "an absent stamp fails open");
        write_stamp(&stamp, 42);
        assert_eq!(read_stamp(&stamp), Some(42));
        let _ = std::fs::remove_file(&stamp);
        let path = cooldown::stamp_path(Some("/run/user/1000"), 1000);
        assert_eq!(path.to_str(), Some("/run/user/1000/zyclanium-update.stamp"));
        assert_eq!(
            cooldown::stamp_path(None, 1000).to_str(),
            Some("/tmp/.zyclanium-update-1000")
        );
    }
}
