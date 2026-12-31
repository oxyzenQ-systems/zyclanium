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

/// The report: the build facts, the host facts the rows render, the
/// verdicts (in print order), and the warnings a human should act on.
pub struct Report {
    pub build: BuildInfo,
    pub is_root: bool,
    pub verdicts: Vec<Verdict>,
    pub warnings: Vec<String>,
}

impl Report {
    /// True when this host and this binary can run the kernel oQs-ZADC:
    /// every hard verdict passes and the eBPF lane is compiled in.
    pub fn ebpf_supported(&self) -> bool {
        crate::ebpf::lane() == crate::ebpf::Lane::Full && self.verdicts.iter().all(|v| v.pass)
    }

    /// The count of failing verdicts.
    pub fn failed(&self) -> usize {
        self.verdicts.iter().filter(|v| !v.pass).count()
    }
}

/// The host facts the report is built from.
pub(crate) struct Facts {
    pub kernel_release: String,
    pub kernel_meets: bool,
    pub btf: bool,
    pub bpffs: bool,
    pub is_root: bool,
    pub oqs_zadc: crate::ebpf::PinState,
    /// The ZX11 sizing verdict: pass when the machine's CPU count
    /// resolves under the budget (the evidence carries the
    /// resolution line).
    pub sizing_ok: bool,
    /// kernel.sched_schedstats' state (the WAIT lane's gate - not
    /// a hard verdict: WAIT degrades honestly when it is off).
    pub schedstats: crate::tui::stats::Knob,
}

/// Read the live host facts - the one step that touches the host.
pub(crate) fn facts() -> Facts {
    let (kernel_release, kernel_meets) = crate::ebpf::kernel_check();
    Facts {
        kernel_release,
        kernel_meets,
        btf: crate::ebpf::btf_present(),
        bpffs: crate::ebpf::bpffs_mounted(),
        is_root: nix::unistd::getuid().is_root(),
        oqs_zadc: crate::ebpf::pin_state(),
        sizing_ok: crate::ebpf::sizing::effective_cpus()
            .and_then(crate::ebpf::sizing::resolve)
            .is_ok(),
        schedstats: crate::tui::stats::read_knob(),
    }
}

/// Run every doctor check, return the report.
pub fn report() -> Report {
    report_from(&facts())
}

/// Build the report from host facts: every verdict names its
/// evidence and every failing fact raises its warning. The kernel
/// row names the floor on either side of it.
pub(crate) fn report_from(facts: &Facts) -> Report {
    let mut verdicts = Vec::new();
    let mut warnings = Vec::new();
    // The ZX11 sizing row: the machine's CPU count must resolve
    // the four rate maps under the machine's budget (MemTotal / 256,
    // the 67.1 MB floor); the evidence is
    // the resolution line (or the refusal text).
    let sizing_evidence = match crate::ebpf::sizing::effective_cpus().and_then(|c| {
        crate::ebpf::sizing::resolve_for_host(c, crate::ebpf::sizing::read_mem_total())
    }) {
        Ok(r) => r.report_line(),
        Err(e) => format!("{e}"),
    };
    verdicts.push(Verdict {
        check: "map sizing (the memory-scaled budget)",
        evidence: sizing_evidence,
        pass: facts.sizing_ok,
    });
    // The WAIT lane's gate: not a hard verdict (the stat table
    // degrades honestly), but the truth is stated loudly and the
    // fix is named. sched_stat_runtime is emitted unconditionally;
    // only sched_stat_wait answers to this knob.
    let sched_evidence = match facts.schedstats {
        crate::tui::stats::Knob::On => {
            "on - the kernel offers the wait events".to_string()
        }
        crate::tui::stats::Knob::Off => {
            "off - WAIT unavailable (sudo zyclanium attach enables it as root, or: sysctl kernel.sched_schedstats=1)".to_string()
        }
        crate::tui::stats::Knob::Absent => {
            "absent (the kernel predates the sysctl) - WAIT unavailable".to_string()
        }
    };
    verdicts.push(Verdict {
        check: "schedstats (the WAIT lane)",
        evidence: sched_evidence,
        pass: true,
    });
    if facts.schedstats == crate::tui::stats::Knob::Off {
        warnings.push(
            "kernel.sched_schedstats=0 - the WAIT column stays - until the knob is on: sudo zyclanium attach (it enables the knob and records the old value; detach restores it) or sysctl kernel.sched_schedstats=1"
                .to_string(),
        );
    }
    let floor = format!(
        "{}.{}",
        crate::ebpf::KERNEL_FLOOR.0,
        crate::ebpf::KERNEL_FLOOR.1
    );

    // Kernel floor.
    let meets = facts.kernel_meets;
    let release = &facts.kernel_release;
    verdicts.push(Verdict {
        check: "kernel",
        evidence: if meets {
            format!("{release} (floor {floor})")
        } else {
            format!("{release} (below the {floor} minimum \u{2014} attach is refused)")
        },
        pass: meets,
    });
    if !meets {
        warnings.push(format!(
            "kernel {release} is below the {floor} minimum \u{2014} the kernel oQs-ZADC rides the 5.15 helper set. Upgrade the kernel (any current LTS qualifies) and re-run this command"
        ));
    }

    // BTF.
    let btf = facts.btf;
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
            "BTF is missing at /sys/kernel/btf/vmlinux \u{2014} today's probes load without it \
             (their record offsets are fixed and source-verified), but the support matrix is \
             BTF-present kernels: a kernel built without CONFIG_DEBUG_INFO_BTF is outside what \
             this doctor calls green"
                .to_string(),
        );
    }

    // bpffs.
    let bpffs = facts.bpffs;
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
    let is_root = facts.is_root;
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
    let state = &facts.oqs_zadc;
    verdicts.push(Verdict {
        check: "oqs_zadc",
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
    if *state == crate::ebpf::PinState::Partial {
        warnings.push(format!(
            "partial pin set under {} \u{2014} a crashed attach. replant it: sudo zyclanium attach",
            crate::ebpf::PIN_DIR
        ));
    }

    Report {
        build: BuildInfo::collect(),
        is_root,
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
    out.push(field("Root:", yes_no(report.is_root)));
    let oqs_zadc = report
        .verdicts
        .iter()
        .find(|v| v.check == "oqs_zadc")
        .map(|v| v.evidence.as_str())
        .expect("the oQs-ZADC verdict exists");
    out.push(field("oQs-ZADC:", oqs_zadc));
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

/// The exit contract: the human report answers 1 when a hard verdict
/// fails, the JSON document always answers 0 (the verdicts ride in it).
fn exit_code(report: &Report, print_json: bool) -> i32 {
    if print_json || report.failed() == 0 {
        0
    } else {
        1
    }
}

/// The doctor command.
pub fn doctor(cli: &Cli) -> Result<i32> {
    let report = report();
    if cli.print_json {
        let json = crate::json::doctor_json(&report);
        crate::outln!("{json}");
    } else {
        for line in report_lines(&report) {
            crate::output::println_safe(&paint(&line));
        }
    }
    Ok(exit_code(&report, cli.print_json))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixed host facts for the tests: a capable host, or one below
    /// the kernel floor. No test reads the live host, so the report
    /// tests are deterministic and run under the interpreter too.
    fn fixed(kernel_meets: bool) -> Facts {
        Facts {
            kernel_release: "6.8.0-test".to_string(),
            kernel_meets,
            btf: true,
            bpffs: true,
            is_root: false,
            oqs_zadc: crate::ebpf::PinState::Empty,
            sizing_ok: true,
            schedstats: crate::tui::stats::Knob::On,
        }
    }

    /// The kernel row names the floor on either side of it.
    #[test]
    fn the_kernel_row_always_names_the_floor() {
        let floor = format!(
            "{}.{}",
            crate::ebpf::KERNEL_FLOOR.0,
            crate::ebpf::KERNEL_FLOOR.1
        );
        let row = |meets: bool| {
            report_from(&fixed(meets))
                .verdicts
                .iter()
                .find(|v| v.check == "kernel")
                .expect("the kernel row always exists")
                .evidence
                .clone()
        };
        assert_eq!(row(true), format!("6.8.0-test (floor {floor})"));
        assert!(row(false).contains(&format!("below the {floor} minimum")));
    }

    /// The report frame: the family banner, the BUILD block, the
    /// field rows, the verdict, the check count - in that order.
    #[test]
    fn the_report_rides_the_family_frame() {
        let report = report_from(&fixed(true));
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
        for label in ["Kernel:", "BTF:", "BPF fs:", "Root:", "oQs-ZADC:", "eBPF:"] {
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
        let report = report_from(&fixed(true));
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
        let mut report = report_from(&fixed(true));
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
        let mut report = report_from(&fixed(true));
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
    /// it).
    #[test]
    fn the_exit_code_follows_the_hard_verdicts() {
        // A dormant build fails its lane verdict even on a healthy host.
        let dormant_fails = usize::from(crate::ebpf::lane() != crate::ebpf::Lane::Full);
        let healthy = report_from(&fixed(true));
        assert_eq!(healthy.failed(), dormant_fails);
        assert_eq!(exit_code(&healthy, false), i32::from(dormant_fails > 0));
        assert_eq!(exit_code(&healthy, true), 0);
        let below_floor = report_from(&fixed(false));
        assert_eq!(below_floor.failed(), 1 + dormant_fails);
        assert_eq!(exit_code(&below_floor, false), 1);
        assert_eq!(exit_code(&below_floor, true), 0);
    }

    /// The lowercase law holds on the report and its JSON.
    #[test]
    fn the_report_keeps_the_lowercase_law() {
        let report = report_from(&fixed(true));
        let text = report_lines(&report).join("\n");
        let json = crate::json::doctor_json(&report);
        for form in crate::info::ILLEGAL_FORMS {
            assert!(!text.contains(form), "the report spells {form}");
            assert!(!json.contains(form), "the JSON spells {form}");
        }
    }
}
