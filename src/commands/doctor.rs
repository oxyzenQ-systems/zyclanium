// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! doctor: the environment verdicts. Every check names its
//! evidence; a verdict never guesses. The JSON shape mirrors the
//! human lines (json/ owns the writer, this module owns the
//! facts).

use crate::cli::Cli;
use crate::error::Result;

/// One doctor verdict: the check, the evidence, the pass/fail.
pub struct Verdict {
    pub check: &'static str,
    pub evidence: String,
    pub pass: bool,
}

/// Run every doctor check, return the verdicts (in print order).
pub fn verdicts() -> Vec<Verdict> {
    let mut out = Vec::new();

    // Kernel floor.
    let (release, meets) = crate::ebpf::kernel_check();
    out.push(Verdict {
        check: "kernel",
        evidence: format!(
            "{release} (floor {}.{})",
            crate::ebpf::KERNEL_FLOOR.0,
            crate::ebpf::KERNEL_FLOOR.1
        ),
        pass: meets,
    });

    // BTF.
    let btf = crate::ebpf::btf_present();
    out.push(Verdict {
        check: "btf",
        evidence: if btf {
            "/sys/kernel/btf/vmlinux present".to_string()
        } else {
            "/sys/kernel/btf/vmlinux MISSING".to_string()
        },
        pass: btf,
    });

    // bpffs.
    let bpffs = crate::ebpf::bpffs_mounted();
    out.push(Verdict {
        check: "bpffs",
        evidence: if bpffs {
            "/sys/fs/bpf mounted".to_string()
        } else {
            "/sys/fs/bpf NOT mounted (mount -t bpf bpf /sys/fs/bpf)".to_string()
        },
        pass: bpffs,
    });

    // Privileges.
    let is_root = nix::unistd::getuid().is_root();
    out.push(Verdict {
        check: "privileges",
        evidence: if is_root {
            "running as root (attach/detach allowed)".to_string()
        } else {
            "not root (reads work after attach chowns pins; attach/detach need sudo)".to_string()
        },
        pass: true, // informational: unprivileged is a valid read posture
    });

    // eBPF lane.
    let lane = crate::ebpf::lane_stamp();
    out.push(Verdict {
        check: "ebpf-lane",
        evidence: lane.to_string(),
        pass: crate::ebpf::lane() == crate::ebpf::Lane::Full,
    });

    // Pin estate.
    let state = crate::ebpf::pin_state();
    out.push(Verdict {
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

    out
}

/// The doctor command.
pub fn doctor(cli: &Cli) -> Result<i32> {
    let verdicts = verdicts();
    if cli.print_json {
        let json = crate::json::doctor_json(&verdicts);
        println!("{json}");
    } else {
        // The family report frame: the banner opens every report
        // surface (the estate law), and the verdict marks ride the
        // tier seats - ok on status green, FAIL on error red - bold,
        // the verdict-word law. A pipe renders the plain bytes.
        println!(
            "{}",
            crate::output::banner("zyclanium doctor — environment verdicts")
        );
        for v in &verdicts {
            let mark = if v.pass {
                crate::output::ok_bold_out("ok")
            } else {
                crate::output::error_bold_out("FAIL")
            };
            println!("  [{mark:>4}] {:<11} {}", v.check, v.evidence);
        }
        let failed = verdicts.iter().filter(|v| !v.pass).count();
        println!("{} checks, {failed} failed", verdicts.len());
        if failed > 0 {
            return Ok(1);
        }
    }
    Ok(0)
}
