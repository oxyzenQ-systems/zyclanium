#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# PLATFORM: UNIX-only (Linux). zyclanium is a Linux-only tool.
#
# THE SUPERMASSIVE HARNESS, M0A EDITION (honest scope)
#
# Runs what M0a can actually prove on this host, rootless:
#   1. the static gates (gate-keepers.sh)
#   2. the full test suite, both lanes
#   3. the CLI battery against the built binary (live -V/doctor/
#      status/refusals/exit codes)
#   4. attach smoke test ONLY when the environment allows it
#      (root + bpffs + kernel >= 5.15); otherwise the skip is
#      REPORTED, never hidden
#
# The multi-kernel KVM supermassive matrix (the lineage's distro
# battery) is NAMED PENDING and never faked: no lane here claims
# to test what it does not test.

import os
import platform
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent.parent
RESULTS: list[tuple[str, str, bool]] = []


def record(name: str, verdict: str, ok: bool) -> None:
    RESULTS.append((name, verdict, ok))
    mark = "PASS" if ok else "FAIL"
    print(f"[{mark:>4}] {name}: {verdict}")


def run(cmd: list[str], cwd: Path | None = None, env: dict | None = None) -> tuple[int, str]:
    merged = dict(os.environ)
    if env:
        merged.update(env)
    # The cargo PATH: rustup's shims live in ~/.cargo/bin, which a
    # bare cron/CI environment may not carry.
    merged["PATH"] = os.path.expanduser("~/.cargo/bin") + os.pathsep + merged.get("PATH", "")
    merged["PATH"] = os.path.expanduser("~/.local/bin") + os.pathsep + merged["PATH"]
    proc = subprocess.run(cmd, cwd=cwd or REPO, capture_output=True, text=True, env=merged)
    return proc.returncode, (proc.stdout + proc.stderr).strip()


def main() -> int:
    print("zyclanium supermassive harness - M0a edition")
    print(f"host: {platform.system()} {platform.release()} ({platform.machine()})")
    print()

    # 1. static gates
    code, out = run(["bash", "scripts/gate-keepers.sh"])
    record("gate-keepers", "all sections green" if code == 0 else out[-400:], code == 0)

    # 2. tests, both lanes
    for lane, flags in [
        ("tests-full", ["--all-features"]),
        ("tests-dormant", ["--no-default-features"]),
    ]:
        code, out = run(["cargo", "test", "--locked"] + flags)
        record(lane, "suite green" if code == 0 else out[-400:], code == 0)

    # 3. the CLI battery (build first; the battery asserts the binary exists)
    code, out = run(["cargo", "build", "--locked"])
    if code != 0:
        record("cli-battery", f"build failed: {out[-300:]}", False)
    else:
        binary = REPO / "target" / "debug" / "zyclanium"
        checks = [
            (["-V"], 0, "Signature: Pure eBPF builtin"),
            (["--help"], 0, "attach"),
            (
                ["doctor"],
                None,
                "5.15",
            ),  # exit 0 or 1 (env verdict), never 2; the kernel row names the floor
            (["status"], 0, "oQs-ZADC:"),
            (
                ["sig"],
                None,
                "D4 object-integrity",
            ),  # exit 0 (authentic) or 1 (unsigned/tampered), never 2; the depth row renders
            # ZX19 shipped the focused modes: a live target
            # renders (0) when the oQs-ZADC is attached, refuses its
            # own honest text when detached (1) - both pass the
            # None (either-exit) contract; a dead pid always
            # refuses (1).
            (["show-process", "4000000"], 1, "is not live"),
            # ZX24: the cgroup v2 tree (the runner is a v2 host) and
            # the typo tip (edit distance 2, exit 2).
            (["list-available-cgroups"], 0, "PROCS"),
            (["shw-process"], 2, "did you mean 'show-process'?"),
            (["--realtime", "0"], 2, "out of range"),
        ]
        battery_ok = True
        for args, want_code, want_text in checks:
            proc = subprocess.run([str(binary)] + args, capture_output=True, text=True)
            text = proc.stdout + proc.stderr
            ok = want_text in text and (want_code is None or proc.returncode == want_code)
            if not ok:
                battery_ok = False
                record(
                    f"cli: {' '.join(args)}",
                    f"exit={proc.returncode} (want {want_code}), text-miss: {want_text}",
                    False,
                )
        # --check-update is a real fetch (the system's curl against the
        # release record): a disclosed verdict (exit 0 - up to date,
        # update available, or throttled inside the hourly window, the
        # Update Check banner) or a named refusal (exit 1, a
        # "--check-update:" reason: no release published yet, a rate
        # limit, curl absent) both pass; a crash or a silent exit
        # never does.
        if battery_ok:
            proc = subprocess.run([str(binary), "--check-update"], capture_output=True, text=True)
            text = proc.stdout + proc.stderr
            verdict = proc.returncode == 0 and "zyclanium Update Check" in text
            refusal = proc.returncode == 1 and "--check-update:" in text
            if verdict or refusal:
                record("cli: --check-update", "a named verdict or a named refusal", True)
            else:
                battery_ok = False
                record(
                    "cli: --check-update",
                    f"exit={proc.returncode}, neither verdict nor named refusal",
                    False,
                )
        if battery_ok:
            record("cli-battery", f"{len(checks) + 1} live checks green", True)

    # 4. attach smoke - only when the environment can honestly run it
    release = platform.release()
    try:
        major, minor = (int(x) for x in release.split(".")[:2])
    except ValueError:
        major, minor = 0, 0
    kernel_ok = (major, minor) >= (5, 15)
    is_root = os.geteuid() == 0
    bpffs = Path("/sys/fs/bpf").is_dir() and any(
        line.split()[1] == "/sys/fs/bpf" if len(line.split()) > 1 else False
        for line in Path("/proc/mounts").read_text().splitlines()
    )
    if kernel_ok and is_root and bpffs:
        code, out = run([str(REPO / "target" / "debug" / "zyclanium"), "attach"])
        record("attach-smoke", out[-300:], code == 0)
        if code == 0:
            code, out = run([str(REPO / "target" / "debug" / "zyclanium"), "detach"])
            record("detach-smoke", out[-300:], code == 0)
    else:
        why = []
        if not kernel_ok:
            why.append(f"kernel {release} < 5.15")
        if not is_root:
            why.append("not root")
        if not bpffs:
            why.append("bpffs not mounted")
        record(
            "attach-smoke",
            "SKIPPED and reported: "
            + "; ".join(why)
            + ". the live proof stays with a 5.15+ root host (the owner's machine or the future KVM lane)",
            True,  # a reported skip is an honest pass of the harness's own contract
        )

    print()
    failed = [r for r in RESULTS if not r[2]]
    print(f"supermassive M0a: {len(RESULTS) - len(failed)}/{len(RESULTS)} green")
    if failed:
        for name, verdict, _ in failed:
            print(f"  FAILED: {name}: {verdict}")
        return 1
    print()
    print(
        "multi-kernel KVM matrix: the kernel-witnesses lane owns it "
        "(supermassive-kernel-witnesses.yml - jammy/noble/mainline-7.4, per push)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
