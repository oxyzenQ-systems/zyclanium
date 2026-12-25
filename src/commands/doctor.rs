// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! doctor: the diagnostics report. Every check names its evidence; a
//! verdict never guesses. The human report rides the zyntralium
//! layout (the BUILD block, the field rows, the eBPF verdict, the
//! warnings) and the JSON document carries the same facts (json/
//! owns the writer, this module owns the facts).
//!
//! The exit code keeps zyclanium's own contract (the one difference
//! from the reference's report, which always answers 0): the human
//! report answers 1 when a hard verdict fails, so `zyclanium doctor &&
//! zyclanium attach` refuses early; the JSON document answers 0 - the
//! verdicts are in the document itself.

use crate::cli::Cli;
use crate::error::Result;
use crate::info::build::BuildInfo;
use crate::output::{error_bold_out, field, ok_bold_out, warn_bold_out};

/// One doctor verdict: the check, the evidence, the pass/fail.
pub struct Verdict {
    pub check: &'static str,
    pub evidence: String,
    pub pass: bool,
}

/// The doctor report: the build facts, the verdicts (in print
/// order), and the warnings a human should act on.
pub struct Report {
    pub build: BuildInfo,
    pub verdicts: Vec<Verdict>,
    pub warnings: Vec<String>,
}

impl Report {
    /// True when this host and this binary can run the kernel tap:
    /// every hard verdict passes and the eBPF lane is compiled in.
    pub fn ebpf_supported(&self) -> bool {
        crate::ebpf::lane() == crate::ebpf::Lane::Full && self.verdicts.iter().all(|v| v.pass)
    }

    /// The count of failing verdicts.
    pub fn failed(&self) -> usize {
        self.verdicts.iter().filter(|v| !v.pass).count()
    }
}

/// Run every doctor check, return the report.
pub fn report() -> Report {
    let mut verdicts = Vec::new();
    let mut warnings = Vec::new();
    let floor = format!(
        "{}.{}",
        crate::ebpf::KERNEL_FLOOR.0,
        crate::ebpf::KERNEL_FLOOR.1
    );

    // Kernel floor.
    let (release, meets) = crate::ebpf::kernel_check();
    verdicts.push(Verdict {
        check: "kernel",
        evidence: if meets {
            release.clone()
        } else {
            format!("{release} (below the {floor} minimum \u{2014} attach is refused)")
        },
        pass: meets,
    });
    if !meets {
        warnings.push(format!(
            "kernel {release} is below the {floor} minimum \u{2014} the kernel tap rides BTF and the 5.15 helper set. Upgrade the kernel (any current LTS qualifies) and re-run this command"
        ));
    }

    // BTF.
    let btf = crate::ebpf::btf_present();
    verdicts.push(Verdict {
        check: "btf",
        evidence: if btf {
            "/sys/kernel/btf/vmlinux present".to_string()
        } else {
            "/sys/kernel/btf/vmlinux MISSING".to_string()
        },
        pass: btf,
    });
    if !btf {
        warnings.push(
            "BTF is missing at /sys/kernel/btf/vmlinux \u{2014} the tap's object is compiled \
             against the running kernel's BTF and cannot load without it"
                .to_string(),
        );
    }

    // bpffs.
    let bpffs = crate::ebpf::bpffs_mounted();
    verdicts.push(Verdict {
        check: "bpffs",
        evidence: if bpffs {
            "/sys/fs/bpf mounted".to_string()
        } else {
            "/sys/fs/bpf NOT mounted (mount -t bpf bpf /sys/fs/bpf)".to_string()
        },
        pass: bpffs,
    });
    if !bpffs {
        warnings.push(
            "BPF filesystem not mounted at /sys/fs/bpf \u{2014} mount it: sudo mount -t bpf bpf /sys/fs/bpf"
                .to_string(),
        );
    }

    // Privileges.
    let is_root = nix::unistd::getuid().is_root();
    verdicts.push(Verdict {
        check: "privileges",
        evidence: if is_root {
            "running as root (attach/detach allowed)".to_string()
        } else {
            "not root (reads work after attach chowns pins; attach/detach need sudo)".to_string()
        },
        pass: true, // informational: unprivileged is a valid read posture
    });
    if !is_root {
        warnings.push(
            "Not running as root. attach and detach need root (sudo zyclanium attach).".to_string(),
        );
    }

    // eBPF lane.
    let lane = crate::ebpf::lane_stamp();
    verdicts.push(Verdict {
        check: "ebpf-lane",
        evidence: lane.to_string(),
        pass: crate::ebpf::lane() == crate::ebpf::Lane::Full,
    });

    // Pin estate.
    let state = crate::ebpf::pin_state();
    verdicts.push(Verdict {
        check: "tap",
        evidence: match state {
            crate::ebpf::PinState::Complete => {
                format!("attached (complete pin set under {})", crate::ebpf::PIN_DIR)
            }
            crate::ebpf::PinState::Partial => format!(
                "PARTIAL pin set under {} (a crashed attach? run: sudo zyclanium attach)",
                crate::ebpf::PIN_DIR
            ),
            crate::ebpf::PinState::Empty => {
                format!("detached (no pins under {})", crate::ebpf::PIN_DIR)
            }
        },
        pass: true, // informational: both attached and detached are healthy states
    });
    if state == crate::ebpf::PinState::Partial {
        warnings.push(format!(
            "partial pin set under {} \u{2014} a crashed attach. replant it: sudo zyclanium attach",
            crate::ebpf::PIN_DIR
        ));
    }

    Report {
        build: BuildInfo::collect(),
        verdicts,
        warnings,
    }
}

/// The human report as plain lines (no ink) - the shape the tests
/// pin; the printer paints the same lines.
fn report_lines(report: &Report) -> Vec<String> {
    let full = crate::ebpf::lane() == crate::ebpf::Lane::Full;
    let flavor = if full { "FULL-LIFE" } else { "HALF-LIFE" };
    let build = &report.build;
    let lane = crate::ebpf::lane_stamp();
    let mut out = vec![
        "━━━ zyclanium diagnostics report · doctor ━━━".to_string(),
        String::new(),
        field("Build:", &format!("{flavor} (eBPF objects: {lane})")),
        field("Version:", &format!("v{}", build.version)),
        field("Commit:", build.git_sha),
        field("Variant:", &build.variant),
        field("Built:", build.build_time),
        field("Rustc:", build.rustc_version),
        field("Profile:", &build.profile),
        String::new(),
    ];
    let verdict = |check: &str| {
        report
            .verdicts
            .iter()
            .find(|v| v.check == check)
            .map(|v| v.pass)
            .expect("the verdict exists")
    };
    let yes_no = |pass: bool| if pass { "YES" } else { "NO" };
    out.push(field(
        "Kernel:",
        report
            .verdicts
            .iter()
            .find(|v| v.check == "kernel")
            .map(|v| v.evidence.as_str())
            .expect("the kernel verdict exists"),
    ));
    out.push(field("BTF:", yes_no(verdict("btf"))));
    out.push(field("BPF fs:", yes_no(verdict("bpffs"))));
    out.push(field("Root:", yes_no(nix::unistd::getuid().is_root())));
    let tap = report
        .verdicts
        .iter()
        .find(|v| v.check == "tap")
        .map(|v| v.evidence.as_str())
        .expect("the tap verdict exists");
    out.push(field("Tap:", tap));
    out.push(field(
        "eBPF:",
        if report.ebpf_supported() {
            "SUPPORTED"
        } else {
            "NOT SUPPORTED"
        },
    ));
    out.push(format!(
        "  {} checks, {} failed",
        report.verdicts.len(),
        report.failed()
    ));
    if !report.warnings.is_empty() {
        out.push(String::new());
        out.push("Warnings:".to_string());
        for w in &report.warnings {
            out.push(format!("  ! {w}"));
        }
    }
    out
}

/// Paint one plain report line with its ink: the banner rides bold
/// brand, the Warnings heading and its marked lines ride bold warn,
/// and a field row's mark rides its tier (the flavor, YES/NO, the
/// eBPF verdict). Everything else stays prose. A pipe renders the
/// plain bytes - the wrappers answer the text unchanged on Mono.
fn paint(line: &str) -> String {
    if line.starts_with("\u{2501}\u{2501}\u{2501} ") {
        return crate::output::brand_bold_out(line);
    }
    if line == "Warnings:" {
        return warn_bold_out(line);
    }
    if let Some(rest) = line.strip_prefix("  ! ") {
        return format!("  {}", warn_bold_out(&format!("! {rest}")));
    }
    // A field row: two spaces, the label padded to 11, one space,
    // then the value at column 14. The mark is the value's first
    // word (what precedes " ("), the tail the parenthetical that
    // follows it.
    if line.starts_with("  ") && line.len() > 14 && line.as_bytes()[13] == b' ' {
        let (head, value) = line.split_at(14);
        let label = head.trim();
        let (mark, tail) = match value.split_once(" (") {
            Some((mark, rest)) => (mark, format!(" ({rest}")),
            None => (value, String::new()),
        };
        let painted = match (label.trim_end_matches(':'), mark) {
            ("Build", "FULL-LIFE") => ok_bold_out(mark),
            ("Build", "HALF-LIFE") => warn_bold_out(mark),
            (_, "YES") => ok_bold_out(mark),
            ("BTF" | "BPF fs", "NO") => error_bold_out(mark),
            ("Root", "NO") => warn_bold_out(mark),
            ("eBPF", "SUPPORTED") => ok_bold_out(mark),
            ("eBPF", "NOT SUPPORTED") => error_bold_out(mark),
            _ => return line.to_owned(),
        };
        return format!("{head}{painted}{tail}");
    }
    line.to_owned()
}

/// The doctor command.
pub fn doctor(cli: &Cli) -> Result<i32> {
    let report = report();
    if cli.print_json {
        let json = crate::json::doctor_json(&report);
        println!("{json}");
    } else {
        for line in report_lines(&report) {
            crate::output::println_safe(&paint(&line));
        }
        if report.failed() > 0 {
            return Ok(1);
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The report frame: the family banner, the BUILD block, the
    /// field rows, the verdict, the check count - in that order.
    #[test]
    fn the_report_rides_the_family_frame() {
        let report = report();
        let lines = report_lines(&report);
        assert_eq!(lines[0], "━━━ zyclanium diagnostics report · doctor ━━━");
        assert_eq!(lines[1], "");
        for label in [
            "Build:", "Version:", "Commit:", "Variant:", "Built:", "Rustc:", "Profile:",
        ] {
            assert!(
                lines
                    .iter()
                    .any(|l| l.starts_with(&format!("  {label:<11} "))),
                "missing the {label} row"
            );
        }
        for label in ["Kernel:", "BTF:", "BPF fs:", "Root:", "Tap:", "eBPF:"] {
            assert!(
                lines
                    .iter()
                    .any(|l| l.starts_with(&format!("  {label:<11} "))),
                "missing the {label} row"
            );
        }
        let count = lines
            .iter()
            .position(|l| l.ends_with(" failed") && l.contains(" checks, "))
            .expect("the check count");
        let ebpf = lines
            .iter()
            .position(|l| l.starts_with("  eBPF:"))
            .expect("the verdict");
        assert!(ebpf < count, "the verdict precedes the count");
    }

    /// Every field row puts its value at the family's column (14).
    #[test]
    fn the_rows_share_one_value_column() {
        let report = report();
        let mut rows = 0;
        for line in report_lines(&report) {
            let bytes = line.as_bytes();
            let is_row = line.starts_with("  ")
                && bytes.len() > 14
                && bytes[13] == b' '
                && line[..14].trim_end().ends_with(':');
            if !is_row {
                continue;
            }
            rows += 1;
            assert_ne!(bytes[14], b' ', "{line}");
        }
        assert!(rows >= 13, "the BUILD block and the fact rows: {rows}");
    }

    /// The verdict never claims support on a failing host fact.
    #[test]
    fn the_verdict_follows_the_facts() {
        let mut report = report();
        for v in report.verdicts.iter_mut() {
            v.pass = true;
        }
        assert_eq!(
            report.ebpf_supported(),
            crate::ebpf::lane() == crate::ebpf::Lane::Full
        );
        report.verdicts[0].pass = false;
        assert!(!report.ebpf_supported());
        assert_eq!(report.failed(), 1);
    }

    /// Warnings render as the reference's marked lines, under their
    /// heading, after the check count.
    #[test]
    fn warnings_ride_their_block() {
        let mut report = report();
        report.warnings = vec!["one".to_string(), "two".to_string()];
        let lines = report_lines(&report);
        let at = lines
            .iter()
            .position(|l| l == "Warnings:")
            .expect("the heading");
        assert_eq!(lines[at + 1], "  ! one");
        assert_eq!(lines[at + 2], "  ! two");
    }

    /// The exit contract: the human report answers 1 on a failing
    /// hard verdict, the JSON document answers 0 (the verdicts ride in
    /// it). Both are checked against the live host facts.
    #[test]
    fn the_exit_code_follows_the_hard_verdicts() {
        let report = report();
        let mut cli = Cli::default();
        let want = i32::from(report.failed() > 0);
        assert_eq!(doctor(&cli).unwrap(), want);
        cli.print_json = true;
        assert_eq!(doctor(&cli).unwrap(), 0);
    }

    /// The lowercase law holds on the report and its JSON.
    #[test]
    fn the_report_keeps_the_lowercase_law() {
        let report = report();
        let text = report_lines(&report).join("\n");
        let json = crate::json::doctor_json(&report);
        for form in crate::info::ILLEGAL_FORMS {
            assert!(!text.contains(form), "the report spells {form}");
            assert!(!json.contains(form), "the JSON spells {form}");
        }
    }
}
