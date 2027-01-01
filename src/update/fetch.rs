// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The one fetch of `--check-update` (split out of update/mod.rs at
//! the size cap): the curl exchange, the status and exit-code
//! phrases, and the tag judged as a version.

use std::process::Command;

use crate::error::{Error, Result};

use super::unreadable;
use super::version::is_version;

/// The one fetch's ceiling, on curl's own clock.
const MAX_TIME_SECS: u64 = 15;

/// The one answer's ceiling (night-oQs-1): the release record is a
/// few KiB of JSON, so a server that sends more is not answering
/// the question. curl refuses the body past this bound (exit 63)
/// before it is buffered - by the Content-Length up front, mid-stream
/// when the size is unknown - so the untrusted network input can
/// never grow the process.
const MAX_BODY_BYTES: u64 = 1 << 20;

/// The one curl exchange: curl's exit code mapped to its refusal
/// (no exchange completed), else the body and the HTTP status. The
/// URL rides behind the option terminator (`--`): a value that
/// starts with a dash is a malformed URL to curl, never one of its
/// own options.
pub(super) fn exchange(url: &str) -> Result<(String, u16)> {
    let output = Command::new("curl")
        .args([
            "--silent",
            // --location follows the record's 301 when a repository
            // moves (owner rename, org transfer), so the probe
            // survives both.
            "--location",
            "--max-time",
            &MAX_TIME_SECS.to_string(),
            "--max-filesize",
            &MAX_BODY_BYTES.to_string(),
            "--header",
            "Accept: application/vnd.github+json",
            "--header",
            "User-Agent: zyclanium",
            "--write-out",
            "\n%{http_code}",
            "--",
            url,
        ])
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::runtime(
                    "--check-update: curl is not available on PATH (this lane carries no TLS stack of its own)",
                )
            } else {
                Error::runtime(format!("--check-update: failed to run curl: {e}"))
            }
        })?;
    if !output.status.success() {
        // No exchange completed, no stamp: a transient failure must
        // not suppress the retry the throttle would deny.
        return Err(Error::runtime(format!(
            "--check-update: {}",
            curl_failure(output.status.code().unwrap_or(-1))
        )));
    }
    let raw = String::from_utf8(output.stdout)
        .map_err(|_| Error::runtime("--check-update: the answer was not valid UTF-8"))?;
    let (body, status) = split_status(&raw)?;
    Ok((body.to_string(), status))
}

/// Judge a completed exchange: the status mapped to its refusal,
/// then the tag read out and judged as a version.
pub(super) fn judge(body: &str, status: u16) -> Result<String> {
    if status != 200 {
        return Err(Error::runtime(format!(
            "--check-update: {}",
            http_failure(status)
        )));
    }
    let tag = tag_from_body(body).ok_or_else(|| unreadable(body))?;
    let version = tag.trim().trim_start_matches('v').to_string();
    if !is_version(&version) {
        return Err(unreadable(body));
    }
    Ok(version)
}

/// curl's exit code to the one phrase a script can grep.
fn curl_failure(code: i32) -> &'static str {
    match code {
        6 => "DNS resolution failed",
        7 => "connection refused",
        28 => "network request timed out",
        35 => "SSL/TLS handshake failed",
        63 => "the answer exceeded the size cap",
        _ => "network request failed",
    }
}

/// The HTTP status off the record: the one GitHub answers with.
fn http_failure(status: u16) -> &'static str {
    match status {
        403 => "GitHub API request was rate-limited or forbidden",
        404 => "no latest GitHub release found for oxyzenQ-systems/zyclanium",
        _ => "GitHub API returned an unexpected error",
    }
}

/// The answer's two parts: the body, and the status curl appended
/// on its own last line.
fn split_status(raw: &str) -> Result<(&str, u16)> {
    let (body, status) = raw
        .rsplit_once('\n')
        .ok_or_else(|| Error::runtime("--check-update: GitHub API response was malformed"))?;
    let status = status.trim().parse::<u16>().unwrap_or(0);
    if status == 0 {
        return Err(Error::runtime(
            "--check-update: GitHub API response was malformed",
        ));
    }
    Ok((body, status))
}

/// `tag_name` out of a release JSON body: the raw quoted value.
fn tag_from_body(body: &str) -> Option<String> {
    let key = "\"tag_name\"";
    let rest = body.get(body.find(key)? + key.len()..)?;
    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A loopback listener answering one request with canned bytes;
    /// returns the port. Spawning curl is unreachable under miri's
    /// isolation: the fetch tests skip there.
    #[cfg(not(miri))]
    fn serve(response: String) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("loopback bind");
        let port = listener.local_addr().expect("addr").port();
        std::thread::spawn(move || {
            if let Ok((mut socket, _)) = listener.accept() {
                let mut sink = [0u8; 2048];
                let _ = std::io::Read::read(&mut socket, &mut sink);
                let _ = std::io::Write::write_all(&mut socket, response.as_bytes());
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
        let (body, status) = exchange(&url).unwrap();
        assert_eq!(judge(&body, status).unwrap(), "1.0.1");
    }

    #[cfg(not(miri))]
    #[test]
    fn a_redirect_is_followed() {
        let target = serve("HTTP/1.1 200 OK\r\n\r\n{\"tag_name\":\"v2.0.0\"}\n".to_string());
        let redirect = serve(format!(
            "HTTP/1.1 301 Moved Permanently\r\nLocation: http://127.0.0.1:{target}/latest\r\nContent-Length: 0\r\n\r\n"
        ));
        let url = format!("http://127.0.0.1:{redirect}/old");
        let (body, status) = exchange(&url).unwrap();
        assert_eq!(judge(&body, status).unwrap(), "2.0.0");
    }

    #[cfg(not(miri))]
    #[test]
    fn a_404_is_refused_by_name() {
        let port = serve("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_string());
        let url = format!("http://127.0.0.1:{port}/nope");
        let (body, status) = exchange(&url).unwrap();
        let msg = format!("{}", judge(&body, status).unwrap_err());
        assert!(msg.contains("no latest GitHub release found"), "{msg}");
    }

    #[cfg(not(miri))]
    #[test]
    fn a_403_is_the_rate_limit_verdict() {
        let port = serve("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n".to_string());
        let url = format!("http://127.0.0.1:{port}/");
        let (body, status) = exchange(&url).unwrap();
        let msg = format!("{}", judge(&body, status).unwrap_err());
        assert!(msg.contains("rate-limited or forbidden"), "{msg}");
    }

    #[cfg(not(miri))]
    #[test]
    fn an_unreadable_body_is_refused() {
        let port = serve("HTTP/1.1 200 OK\r\n\r\n<html>maintenance</html>\n".to_string());
        let url = format!("http://127.0.0.1:{port}/");
        let (body, status) = exchange(&url).unwrap();
        let msg = format!("{}", judge(&body, status).unwrap_err());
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
        let msg = format!("{}", exchange(&url).unwrap_err());
        assert!(msg.contains("connection refused"), "{msg}");
    }

    /// A body past the size cap is refused by name before it is
    /// buffered: the untrusted answer can never grow the process
    /// (night-oQs-1).
    #[cfg(not(miri))]
    #[test]
    fn an_oversized_answer_is_refused_by_name() {
        let body = "a".repeat(2 * 1024 * 1024);
        let port = serve(format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ));
        let url = format!("http://127.0.0.1:{port}/");
        let msg = format!("{}", exchange(&url).unwrap_err());
        assert!(msg.contains("exceeded the size cap"), "{msg}");
    }

    /// The URL rides behind the option terminator: a value that
    /// starts with a dash is never one of curl's own options, so
    /// the override env var cannot steer the exchange
    /// (night-oQs-1).
    #[cfg(not(miri))]
    #[test]
    fn a_leading_dash_url_is_never_an_option() {
        let probe =
            std::env::temp_dir().join(format!("zyclanium-curl-probe-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&probe);
        let msg = format!(
            "{}",
            exchange(&format!("-o{}", probe.display())).unwrap_err()
        );
        assert!(msg.starts_with("--check-update:"), "{msg}");
        assert!(!probe.exists(), "the dash value never became an -o option");
    }

    /// The tag is judged, never trusted: a tag that is not a version
    /// is refused, control bytes and forged lines included.
    #[cfg(not(miri))]
    #[test]
    fn a_forged_tag_is_refused() {
        // raw ESC, BEL and a newline inside the quoted value: an
        // OSC 52 clipboard rewrite and a forged verdict line
        let port = serve(
            "HTTP/1.1 200 OK\r\n\r\n{\"tag_name\":\"\u{1b}]52;p;SGVsbG8=\u{7}\nv99.0.0\"}\n"
                .to_string(),
        );
        let url = format!("http://127.0.0.1:{port}/");
        let (body, status) = exchange(&url).unwrap();
        let msg = format!("{}", judge(&body, status).unwrap_err());
        assert!(msg.contains("no readable version"), "{msg}");
        assert!(
            !msg.contains('\u{1b}') && !msg.contains('\n'),
            "no control byte rides the refusal: {msg:?}"
        );
    }
    /// The exit-code phrases and the status phrases.
    #[test]
    fn failures_map_to_their_phrases() {
        assert_eq!(curl_failure(6), "DNS resolution failed");
        assert_eq!(curl_failure(7), "connection refused");
        assert_eq!(curl_failure(28), "network request timed out");
        assert_eq!(curl_failure(35), "SSL/TLS handshake failed");
        assert_eq!(curl_failure(63), "the answer exceeded the size cap");
        assert_eq!(curl_failure(1), "network request failed");
        assert_eq!(
            http_failure(403),
            "GitHub API request was rate-limited or forbidden"
        );
        assert_eq!(
            http_failure(404),
            "no latest GitHub release found for oxyzenQ-systems/zyclanium"
        );
        assert_eq!(http_failure(500), "GitHub API returned an unexpected error");
        assert_eq!(split_status("{}\n200").unwrap(), ("{}", 200));
        assert!(split_status("no status line").is_err());
        assert!(split_status("{}\nabc").is_err());
        assert_eq!(
            tag_from_body(r#"{"tag_name":"v2.6.0"}"#),
            Some("v2.6.0".to_string())
        );
        assert_eq!(tag_from_body(r#"{"name":"x"}"#), None);
    }
}
