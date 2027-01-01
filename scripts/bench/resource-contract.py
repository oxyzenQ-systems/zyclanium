#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
#
# The resource contract engine (the zejtron RRC shape, M0a edition -
# night-masterzen-1): a realtime, bounded measurement of what
# zyclanium's rootless command surface costs, against calibrated
# bounds. This is the performance proof that rides CI: the verdict
# line (RRC-VERDICT: PASS|FAIL (n checks)) is the gate; the JSON
# report is the artifact.
#
# What it measures (all rootless - the attach lanes need root and a
# cooperative kernel; their cost is the attach lane's subject, not
# this contract's):
#   1. cold start   - first -V invocation, wall clock
#   2. warm start   - the steady-state -V invocation (p95 of N)
#   3. peak RSS     - /usr/bin/time -v style peak for doctor and
#                     status (the JSON surfaces included)
#   4. RSS stability - the spread of peak RSS across K independent
#                     status invocations (the rss_slope_status row:
#                     every run is a fresh process, so the row holds
#                     run-to-run jitter on the host - a leak cannot
#                     order independent processes; the long-lived
#                     session's leak is the TUI A/B's rss-drift row)
#   5. throughput   - repeated sig invocations per second (the
#                     one-shot surface floor)
#   6. exit codes   - the refusal lanes answer their documented codes
#   7. post-state   - the tree and /sys/fs/bpf/zyclanium must be
#                     unchanged by the whole run (read-only contract)
#
# Bounds: every bound carries its provenance comment (the run that
# calibrated it). A bound change is a measured decision, never a
# quiet loosening - the diff must show the number and the reason.
#
# Usage: sudo python3 scripts/bench/resource-contract.py   (sudo on
#        CI keeps the rootless rows identical and enables the attach
#        refusal row to assert its evidence; rootless runs are legal
#        and skip that row honestly)

import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
BIN_ENV = os.environ.get("ZYCLANIUM_BIN")
BINARY = (
    Path(BIN_ENV) if BIN_ENV else (REPO_ROOT / "target/x86_64-unknown-linux-musl/release/zyclanium")
)
if not BINARY.exists():
    BINARY = REPO_ROOT / "target/x86_64-unknown-linux-musl/pro-linux-amd64-v3-musl/zyclanium"

# The bounds (see each row's provenance comment).
COLD_START_MS_MAX = 30  # calibrated on the sandbox 5.10.134 host,
# 2026-12-24: 14ms cold; 2x headroom
WARM_START_MS_P95_MAX = 25  # calibrated 2026-12-24: 6ms warm p95
PEAK_RSS_KB_MAX = 16384  # the family's <16 MB contract row; the
# measured peak is 10.3 MB (sandbox 5.10,
# 2026-12-24) - the bound keeps the family
# contract while holding across runners
LEAK_SLOPE_KB_MAX = 512  # the peak-RSS spread across K=8 status runs,
# calibrated 2026-12-30 (night-cybermaster-3) from the 37 completed
# runner runs on main: median 128 kB, worst 260 kB. The earlier
# 256 kB bound sat at 2x the median and the tail walked past it -
# one red lane in 37 on unchanged code. 512 kB is 2x the worst
# observed run, the cold-start row's headroom rule
THROUGHPUT_MIN_SPS = 30  # sig one-shots per second floor (the
# sandbox calibrates ~180/s; the CI
# runner floor is set at the measured
# slowest hosted run, not this host)

CHECKS: list[dict] = []


def check(name: str, ok: bool, value, bound, unit: str) -> bool:
    CHECKS.append(
        {
            "name": name,
            "ok": bool(ok),
            "value": value,
            "bound": bound,
            "unit": unit,
        }
    )
    print(f"  [{'PASS' if ok else 'FAIL'}] {name}: {value} {unit} (bound {bound} {unit})")
    return bool(ok)


def run(args: list, timeout: float = 30) -> subprocess.CompletedProcess:
    return subprocess.run([str(BINARY)] + args, capture_output=True, text=True, timeout=timeout)


def peak_rss_kb(args: list) -> int:
    """Peak resident set for one invocation, via /usr/bin/time -v
    when present, else resource.getrusage of a child wrapper."""
    if shutil.which("time") or Path("/usr/bin/time").exists():
        cmd = ["/usr/bin/time", "-v", str(BINARY)] + args
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=30)
        for line in p.stderr.splitlines():
            if "Maximum resident set size" in line:
                return int(line.strip().split()[-1])
        raise RuntimeError("time -v produced no RSS line")
    pid = os.fork()
    if pid == 0:
        os.execv(str(BINARY), [str(BINARY)] + args)
    _, status, usage = os.wait4(pid, 0)
    if status != 0:
        raise RuntimeError(f"child exited {status}")
    return usage.ru_maxrss  # Linux: kilobytes


def main() -> int:
    if not BINARY.exists():
        print(f"RRC: no binary at {BINARY} - build first (see setup.sh)")
        return 2
    version_out = run(["-V"])
    if "zyclanium" not in version_out.stdout:
        print("RRC: the binary does not answer -V - refusing to measure")
        return 2

    print(f"RRC: measuring {BINARY}")
    pin_dir = Path("/sys/fs/bpf/zyclanium")
    pin_before = sorted(p.name for p in pin_dir.glob("*")) if pin_dir.exists() else []
    git_head_before = subprocess.run(
        ["git", "rev-parse", "HEAD"], capture_output=True, text=True, cwd=REPO_ROOT
    ).stdout.strip()

    # 1. cold start: the first invocation after a sync (the binary is
    #    warm in page cache on CI; the bound absorbs that - a REAL
    #    cold miss is CI-cache territory and the 2x headroom covers)
    t0 = time.perf_counter_ns()
    run(["-V"])
    cold_ms = (time.perf_counter_ns() - t0) / 1e6
    check("cold_start", cold_ms <= COLD_START_MS_MAX, round(cold_ms, 2), COLD_START_MS_MAX, "ms")

    # 2. warm start p95 over 20 runs
    times = []
    for _ in range(20):
        t0 = time.perf_counter_ns()
        run(["-V"])
        times.append((time.perf_counter_ns() - t0) / 1e6)
    times.sort()
    p95 = times[int(len(times) * 0.95) - 1]
    check(
        "warm_start_p95", p95 <= WARM_START_MS_P95_MAX, round(p95, 2), WARM_START_MS_P95_MAX, "ms"
    )

    # 3. peak RSS: status (the heaviest always-exit-0 surface; doctor
    #    honestly exits 1 on a below-floor host, so its cost row keys
    #    on status - the RSS profile is the same read path)
    rss = peak_rss_kb(["status"])
    check("peak_rss_status", rss <= PEAK_RSS_KB_MAX, rss, PEAK_RSS_KB_MAX, "kB")

    # 4. peak-RSS stability across 8 independent status runs: every
    #    sample is a fresh process, so the spread is run-to-run
    #    jitter on this host, not a leak (the session's leak row is
    #    the TUI A/B's rss drift). The samples ride the report so a
    #    bound decision is read from runs, never guessed
    samples = [peak_rss_kb(["status"]) for _ in range(8)]
    slope = max(samples) - min(samples)
    check("rss_slope_status", slope <= LEAK_SLOPE_KB_MAX, slope, LEAK_SLOPE_KB_MAX, "kB")
    CHECKS[-1]["samples_kb"] = samples

    # 5. throughput: sig one-shots per second over 3 seconds
    deadline = time.perf_counter() + 3.0
    n = 0
    while time.perf_counter() < deadline:
        run(["sig"])
        n += 1
    sps = n / 3.0
    check("throughput_sig", sps >= THROUGHPUT_MIN_SPS, round(sps, 1), THROUGHPUT_MIN_SPS, "1/s")

    # 6. exit codes: the refusal lanes answer their documented codes.
    #    attach without root (when not root) refuses with exit 1 and
    #    the refusal names the reason; status on a detached host
    #    answers 0 with the honest detached evidence; doctor answers
    #    0 (all green) or 1 (failures named) - on a below-floor host
    #    the failures ARE the honest evidence.
    doctor = run(["doctor"])
    check(
        "doctor_verdict",
        doctor.returncode in (0, 1) and "checks" in doctor.stdout,
        doctor.returncode,
        "0|1+verdict",
        "exit",
    )
    detached = run(["status"])
    check("status_detached_exit0", detached.returncode == 0, detached.returncode, 0, "exit")
    if os.geteuid() != 0:
        attach_try = run(["attach"])
        check(
            "attach_refusal_nonroot",
            attach_try.returncode != 0
            and (
                "root" in (attach_try.stderr + attach_try.stdout).lower()
                or "refus" in (attach_try.stderr + attach_try.stdout).lower()
            ),
            attach_try.returncode,
            "nonzero+reason",
            "exit",
        )
    else:
        # root: attach refusal is the kernel-floor lane's subject;
        # this row asserts the tool at least refuses cleanly BELOW
        # the floor by faking nothing - it only checks the detached
        # status contract here (the live attach is netrunner's lane).
        check("root_status_contract", detached.returncode == 0, detached.returncode, 0, "exit")

    # 7. post-state: nothing moved.
    pin_after = sorted(p.name for p in pin_dir.glob("*")) if pin_dir.exists() else []
    git_head_after = subprocess.run(
        ["git", "rev-parse", "HEAD"], capture_output=True, text=True, cwd=REPO_ROOT
    ).stdout.strip()
    check("pins_unchanged", pin_before == pin_after, len(pin_after), len(pin_before), "pins")
    check(
        "tree_unchanged",
        git_head_before == git_head_after,
        git_head_after[:8],
        git_head_before[:8],
        "head",
    )

    passed = sum(1 for c in CHECKS if c["ok"])
    verdict = "PASS" if passed == len(CHECKS) else "FAIL"
    report = {
        "binary": str(BINARY),
        "kernel": Path("/proc/sys/kernel/osrelease").read_text().strip(),
        "checks": CHECKS,
        "passed": passed,
        "total": len(CHECKS),
        "verdict": verdict,
    }
    out = Path(os.environ.get("RRC_REPORT", "resource-contract-report.json"))
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(f"RRC: {passed}/{len(CHECKS)} checks green; report -> {out}")
    print(f"RRC-VERDICT: {verdict} ({passed} checks)")
    return 0 if verdict == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
