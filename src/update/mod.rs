// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! --check-update: the ONE outbound surface zyclanium carries.
//! A plain-HTTP client over std's TcpStream (no HTTP crate, no
//! TLS stack - the skinny-diet law): one time-boxed exchange with
//! the release host, then the branded Update Check report (the
//! zyntralium layout - the banner frame, then the Current / Latest /
//! Status / Source field rows). The contract:
//!
//!   - REFUSED AS ROOT: a release check needs no privilege, so a
//!     root invocation (a `sudo` still in the shell) refuses with
//!     the reason and exit 1 rather than open a socket as root.
//!   - TIME-BOXED: a 5s connect and a 5s read ceiling, a 64 KiB
//!     body cap, at most 3 same-scheme redirects. Nothing here
//!     can hang a shell.
//!   - HONEST ABOUT TLS: the release host (GitHub) answers plain
//!     HTTP with `301` to the `https://` URL. This lane cannot
//!     follow that (it carries no TLS stack by design), so it
//!     says so and exits 1 - a check that cannot read the version
//!     never reports "up to date".
//!   - NOTHING INVENTED: the latest version is read from the
//!     answer body (`tag_name` in the release JSON, or the first
//!     line of a plain body); an unreadable answer is a refusal.
//!
//! The default endpoint rides `RELEASE_URL`; `ZYCLANIUM_UPDATE_URL`
//! overrides it for the tests (a loopback listener) - production
//! never sets it.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::cli::Cli;
use crate::error::{Error, Result};
use crate::jobj;
use crate::output::{banner, field, ok_bold_out, println_safe, warn_bold_out};

/// The release host: the latest-release record of the project.
pub const RELEASE_URL: &str =
    "http://api.github.com/repos/oxyzenQ-systems/zyclanium/releases/latest";

/// The connect and the read ceiling (one exchange, never a hang).
const TIMEOUT: Duration = Duration::from_secs(5);
/// The most body this lane will hold.
const MAX_BODY: usize = 64 * 1024;
/// Redirects followed, all of them same-scheme.
const MAX_HOPS: usize = 3;

mod version;

use version::{compare, is_version};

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
         privilege and this lane opens no socket as root - retry without sudo"
            .to_string()
    })
}

/// The --check-update command.
pub fn check_update(cli: &Cli) -> Result<i32> {
    let this = crate::info::VERSION;
    if let Some(reason) = root_refusal(nix::unistd::geteuid().as_raw()) {
        return Err(Error::runtime(reason));
    }
    let url = std::env::var("ZYCLANIUM_UPDATE_URL").unwrap_or_else(|_| RELEASE_URL.to_string());
    let verdict = latest_version(&url).and_then(|latest| compare(this, &latest))?;
    let (status, latest) = match &verdict {
        Verdict::UpToDate { latest } => ("up_to_date", latest),
        Verdict::UpdateAvailable { latest } => ("update_available", latest),
    };
    if cli.print_json {
        crate::outln!(
            "{}",
            crate::json::envelope(
                "check_update",
                jobj! {
                    "this" => this,
                    "latest" => latest.as_str(),
                    "status" => status,
                    "url" => url.as_str(),
                },
            )
            .render()
        );
        return Ok(0);
    }
    for line in report(&verdict, &url) {
        println_safe(&line);
    }
    Ok(0)
}

/// The human report (the zyntralium Update Check layout): the family
/// banner frame, then the field rows - Current, Latest, Status (the
/// semantic ink: bold green up to date, bold yellow update available),
/// Source (the effective URL, the env override included). Returned as
/// plain bytes, one line per String - the ink wrappers render
/// identity in Mono and NO_COLOR, so the tests pin the exact surface.
fn report(verdict: &Verdict, url: &str) -> Vec<String> {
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
        field("Source:", url),
    ]
}

/// One parsed URL: scheme, host, port, path.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Url {
    https: bool,
    host: String,
    port: u16,
    path: String,
}

fn parse_url(raw: &str) -> Result<Url> {
    let (scheme, rest) = raw.split_once("://").ok_or_else(|| {
        Error::runtime(format!(
            "--check-update: '{raw}' is not a URL the lane can read (want http://host/path)"
        ))
    })?;
    let https = match scheme {
        "http" => false,
        "https" => true,
        other => {
            return Err(Error::runtime(format!(
                "--check-update: scheme '{other}' is not supported (http only)"
            )));
        }
    };
    let (authority, path) = match rest.split_once('/') {
        Some((a, p)) => (a, format!("/{p}")),
        None => (rest, "/".to_string()),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (
            h,
            p.parse::<u16>()
                .map_err(|_| Error::runtime(format!("--check-update: bad port in '{raw}'")))?,
        ),
        None => (authority, if https { 443 } else { 80 }),
    };
    if host.is_empty() {
        return Err(Error::runtime(format!(
            "--check-update: '{raw}' names no host"
        )));
    }
    Ok(Url {
        https,
        host: host.to_string(),
        port,
        path,
    })
}

/// One HTTP answer: the status code, the Location header, the body.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Answer {
    status: u16,
    location: Option<String>,
    body: String,
}

/// Fetch the latest release version: follow same-scheme redirects
/// (at most MAX_HOPS), then read the version out of the answer.
fn latest_version(url: &str) -> Result<String> {
    let mut current = url.to_string();
    for _ in 0..MAX_HOPS {
        let parsed = parse_url(&current)?;
        if parsed.https {
            return Err(Error::runtime(format!(
                "--check-update: the release host requires TLS ('{current}'). this lane is \
                 plain HTTP by design and carries no TLS stack, so it cannot read the latest \
                 version - check {current} by hand"
            )));
        }
        let answer = exchange(&parsed)?;
        match answer.status {
            200 => return version_from_body(&answer.body),
            301 | 302 | 303 | 307 | 308 => {
                let Some(location) = answer.location else {
                    return Err(Error::runtime(format!(
                        "--check-update: the release host answered {} with no Location",
                        answer.status
                    )));
                };
                current = resolve_location(&parsed, &location);
            }
            other => {
                return Err(Error::runtime(format!(
                    "--check-update: the release host answered {other} (not 200) for {current}"
                )));
            }
        }
    }
    Err(Error::runtime(format!(
        "--check-update: more than {MAX_HOPS} redirects from {url} - refusing to keep following"
    )))
}

/// A relative Location rides against the URL that answered.
fn resolve_location(base: &Url, location: &str) -> String {
    if location.contains("://") {
        return location.to_string();
    }
    let path = if location.starts_with('/') {
        location.to_string()
    } else {
        format!("/{}", location.trim_start_matches("./"))
    };
    format!("http://{}:{}{}", base.host, base.port, path)
}

/// One plain-HTTP exchange: connect, send, read to EOF (the
/// server is asked to close), under the time and size ceilings.
fn exchange(url: &Url) -> Result<Answer> {
    let addrs = (url.host.as_str(), url.port)
        .to_socket_addrs()
        .map_err(|e| unreachable(&format!("{}:{} does not resolve: {e}", url.host, url.port)))?;
    let mut last: Option<std::io::Error> = None;
    let mut stream: Option<TcpStream> = None;
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, TIMEOUT) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last = Some(e),
        }
    }
    let mut stream = stream.ok_or_else(|| {
        unreachable(&format!(
            "{}:{} refused the connection: {}",
            url.host,
            url.port,
            last.map(|e| e.to_string())
                .unwrap_or_else(|| "no address".to_string())
        ))
    })?;
    stream
        .set_read_timeout(Some(TIMEOUT))
        .map_err(|e| unreachable(&format!("the socket refused its read timeout: {e}")))?;
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: zyclanium/{}\r\nAccept: */*\r\nConnection: close\r\n\r\n",
        url.path,
        url.host,
        crate::info::VERSION
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|e| unreachable(&format!("the request could not be sent: {e}")))?;
    let mut raw = Vec::with_capacity(4096);
    let mut buf = [0u8; 4096];
    loop {
        let n = stream
            .read(&mut buf)
            .map_err(|e| unreachable(&format!("the answer could not be read: {e}")))?;
        if n == 0 {
            break;
        }
        let room = MAX_BODY.saturating_sub(raw.len());
        raw.extend_from_slice(&buf[..n.min(room)]);
        if n > room {
            break;
        }
    }
    parse_answer(&raw)
}

/// The unreachable wording, one helper (every socket failure
/// shares it, so a script can grep one phrase).
fn unreachable(reason: &str) -> Error {
    Error::runtime(format!(
        "--check-update: the release host is unreachable ({reason})"
    ))
}

/// Split a raw response into status, headers, body. Headless or
/// malformed answers are refused by name.
fn parse_answer(raw: &[u8]) -> Result<Answer> {
    let text = String::from_utf8_lossy(raw);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| Error::runtime("--check-update: the answer carried no header terminator"))?;
    let mut lines = head.split("\r\n");
    let status = status_from(lines.next())?;
    let location = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("location")
            .then(|| value.trim().to_string())
    });
    Ok(Answer {
        status,
        location,
        body: body.to_string(),
    })
}

fn status_from(line: Option<&str>) -> Result<u16> {
    let line = line.ok_or_else(|| Error::runtime("--check-update: the answer was empty"))?;
    line.split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| {
            Error::runtime(format!(
                "--check-update: the status line is unreadable: '{line}'"
            ))
        })
}

/// The version out of a body: `tag_name` in release JSON, else
/// the first non-empty line. A leading `v` is dropped.
fn version_from_body(body: &str) -> Result<String> {
    let candidate = match body.find("\"tag_name\"") {
        Some(at) => {
            let after = &body[at + "\"tag_name\"".len()..];
            let start = after.find('"').ok_or_else(|| unreadable(body))? + 1;
            let rest = &after[start..];
            let end = rest.find('"').ok_or_else(|| unreadable(body))?;
            &rest[..end]
        }
        None => body
            .lines()
            .find(|l| !l.trim().is_empty())
            .ok_or_else(|| unreadable(body))?,
    };
    let version = candidate.trim().trim_start_matches('v').to_string();
    if !is_version(&version) {
        return Err(unreadable(body));
    }
    Ok(version)
}

fn unreadable(body: &str) -> Error {
    let shown: String = body.chars().take(80).collect();
    Error::runtime(format!(
        "--check-update: the answer carries no readable version (starts: '{shown}')"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A loopback listener answering one request with canned bytes;
    /// returns the port. The socket lane is unreachable under
    /// miri's isolation: the socket tests skip there.
    #[cfg(not(miri))]
    fn serve(response: String) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("loopback bind");
        let port = listener.local_addr().expect("addr").port();
        std::thread::spawn(move || {
            if let Ok((mut socket, _)) = listener.accept() {
                let mut sink = [0u8; 2048];
                let _ = socket.read(&mut sink);
                let _ = socket.write_all(response.as_bytes());
                let _ = socket.shutdown(std::net::Shutdown::Both);
            }
        });
        port
    }

    #[cfg(not(miri))]
    #[test]
    fn a_release_json_answer_names_the_latest_tag() {
        let port = serve(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"tag_name\":\"v1.0.1\",\"name\":\"x\"}\n"
                .to_string(),
        );
        let url = format!("http://127.0.0.1:{port}/repos/x/releases/latest");
        assert_eq!(latest_version(&url).unwrap(), "1.0.1");
    }

    #[cfg(not(miri))]
    #[test]
    fn a_same_scheme_redirect_is_followed() {
        let target = serve("HTTP/1.1 200 OK\r\n\r\n2.0.0\n".to_string());
        let redirect = serve(format!(
            "HTTP/1.1 301 Moved Permanently\r\nLocation: http://127.0.0.1:{target}/latest\r\nContent-Length: 0\r\n\r\n"
        ));
        let url = format!("http://127.0.0.1:{redirect}/old");
        assert_eq!(latest_version(&url).unwrap(), "2.0.0");
    }

    #[cfg(not(miri))]
    #[test]
    fn an_https_redirect_is_refused_by_name() {
        // The shape the real release host answers with on port 80.
        let redirect = serve(
            "HTTP/1.1 301 Moved Permanently\r\nContent-Length: 0\r\nLocation: https://api.github.com/repos/oxyzenQ-systems/zyclanium/releases/latest\r\n\r\n"
                .to_string(),
        );
        let url = format!("http://127.0.0.1:{redirect}/releases/latest");
        let msg = format!("{}", latest_version(&url).unwrap_err());
        assert!(msg.contains("requires TLS"), "{msg}");
        assert!(msg.contains("api.github.com"), "{msg}");
    }

    #[cfg(not(miri))]
    #[test]
    fn a_non_200_answer_is_refused_by_its_status() {
        let port = serve("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_string());
        let url = format!("http://127.0.0.1:{port}/nope");
        let msg = format!("{}", latest_version(&url).unwrap_err());
        assert!(msg.contains("answered 404"), "{msg}");
    }

    #[cfg(not(miri))]
    #[test]
    fn an_unreadable_body_is_refused() {
        let port = serve("HTTP/1.1 200 OK\r\n\r\n<html>maintenance</html>\n".to_string());
        let url = format!("http://127.0.0.1:{port}/");
        let msg = format!("{}", latest_version(&url).unwrap_err());
        assert!(msg.contains("no readable version"), "{msg}");
    }

    #[cfg(not(miri))]
    #[test]
    fn a_closed_port_is_unreachable() {
        // Bind, read the port, drop the listener: nothing listens.
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let url = format!("http://127.0.0.1:{port}/");
        let msg = format!("{}", latest_version(&url).unwrap_err());
        assert!(msg.contains("unreachable"), "{msg}");
    }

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

    /// URL and answer parsing: the shapes, and the refusals.
    #[test]
    fn urls_and_answers_parse_or_refuse() {
        let u = parse_url("http://example.org/a/b?x=1").unwrap();
        assert_eq!((u.https, u.port, u.path.as_str()), (false, 80, "/a/b?x=1"));
        assert_eq!(parse_url("http://example.org").unwrap().path, "/");
        assert_eq!(parse_url("http://h:8080/x").unwrap().port, 8080);
        assert!(parse_url("https://h/x").unwrap().https);
        assert!(parse_url("ftp://h/x").is_err());
        assert!(parse_url("h/x").is_err());
        assert!(parse_url("http://").is_err());

        let a = parse_answer(b"HTTP/1.1 301 Moved\r\nlocation: https://x/y\r\n\r\n").unwrap();
        assert_eq!(
            (a.status, a.location.as_deref()),
            (301, Some("https://x/y"))
        );
        assert!(parse_answer(b"garbage").is_err());
        assert!(parse_answer(b"HTTP/1.1 x\r\n\r\n").is_err());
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

    /// The body reader's two shapes and the `v` prefix.
    #[test]
    fn the_body_reader() {
        assert_eq!(
            version_from_body("{\"tag_name\":\"v9.8.7\"}").unwrap(),
            "9.8.7"
        );
        assert_eq!(version_from_body("\n  2.0.0\n").unwrap(), "2.0.0");
        assert!(version_from_body("").is_err());
        assert!(version_from_body("nightly").is_err());
    }

    /// The human report: the branded Update Check layout - the banner
    /// frame, the blank, the Current / Latest / Status / Source rows
    /// (the field geometry, the value column at 14), the status ink
    /// an identity in the Mono test build.
    #[test]
    fn the_human_report_is_the_branded_update_check_layout() {
        let url = "http://api.github.com/repos/oxyzenQ-systems/zyclanium/releases/latest";
        let lines = report(
            &Verdict::UpToDate {
                latest: "2.0.0".to_string(),
            },
            url,
        );
        assert_eq!(lines[0], "━━━ zyclanium Update Check ━━━");
        assert_eq!(lines[1], "");
        assert_eq!(
            lines[2],
            format!("  {:<11} {}", "Current:", crate::info::VERSION)
        );
        assert_eq!(lines[3], "  Latest:     2.0.0");
        assert_eq!(lines[4], "  Status:     up to date");
        assert_eq!(lines[5], format!("  {:<11} {}", "Source:", url));
        let newer = report(
            &Verdict::UpdateAvailable {
                latest: "2.0.1".to_string(),
            },
            "http://h/x",
        );
        assert_eq!(newer[4], "  Status:     update available");
        assert_eq!(newer[5], "  Source:     http://h/x");
    }
}
