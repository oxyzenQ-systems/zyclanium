#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
"""CI runtime law (docs/RULES.md "CI runtime caps" is the rule's home).

Three laws, one gate:

1. Every workflow job must declare a timeout-minutes cap - an uncapped
   job hangs to the platform default (hours) instead of failing loudly.
2. No cap may sit below the sanctioned floor (a too-tight cap kills
   honest work on runner jitter rather than on real failures), above
   the ordinary ceiling, or above the hard ceiling even by exception.
   Two lanes carry the exception's larger cap and are still bound by
   the hard ceiling: miri (an interpreted run is the point of the
   lane) and reproducible (two clean builds plus the byte compare).
3. No test lane rides a schedule: every test is trigger-by-commit on
   main. Only the maintenance lanes may keep a `schedule:` trigger -
   the advisory watch, codeql, the weekly dependency sentinel, the
   daily lane janitor - state no commit event carries.

The parser is deliberately dependency-free (the estate's other
workflow gate, check-actions-pins.sh, reads the same files with plain
tools): jobs are the two-space indented keys under `jobs:`, each
job's block ends at the next two-space key or the first dedent, and
the cap is the job block's `timeout-minutes:` line; a schedule
trigger is the two-space `schedule:` key. The tree's yamllint config
holds the workflows to that shape.

Usage:
   python3 scripts/gates/check-timeout-caps.py              # the tree
   python3 scripts/gates/check-timeout-caps.py --self-test  # the verdict matrix
"""

from __future__ import annotations

import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WF_DIR = ROOT / ".github" / "workflows"
MIN_CAP = 5
MAX_CAP = 25
HARD_CAP = 45
# The lanes the law exempts from the ordinary ceiling: each keeps
# its larger cap and is still bound by the hard ceiling.
EXEMPT_WORKFLOWS = {
    "miri.yml": HARD_CAP,
    "reproducible.yml": HARD_CAP,
}
# The maintenance lanes: the only workflows a schedule may ride.
SCHEDULE_OK = {
    "audit.yml",
    "codeql.yml",
    "maintenance.yml",
    "lane-janitor.yml",
}

JOBS_RE = re.compile(r"^jobs:\s*$")
JOB_RE = re.compile(r"^  ([A-Za-z0-9_-]+):\s*$")
CAP_RE = re.compile(r"^\s+timeout-minutes:\s*(\d+)\s*$", re.MULTILINE)
SCHEDULE_RE = re.compile(r"^  schedule:\s*$", re.MULTILINE)


def parse_jobs(text: str) -> dict[str, str]:
    """Return {job_id: job_block_text} for the keys under `jobs:`."""
    jobs: dict[str, str] = {}
    current: str | None = None
    block: list[str] = []
    in_jobs = False
    for line in text.splitlines():
        if JOBS_RE.match(line):
            in_jobs = True
            current = None
            block = []
            continue
        if not in_jobs:
            continue
        m = JOB_RE.match(line)
        if m:
            if current is not None:
                jobs[current] = "\n".join(block)
            current, block = m.group(1), []
        elif line and not line.startswith(" "):
            # dedent to column zero - the jobs: mapping is over
            if current is not None:
                jobs[current] = "\n".join(block)
            current, block, in_jobs = None, [], False
        elif current is not None:
            block.append(line)
    if current is not None:
        jobs[current] = "\n".join(block)
    return jobs


def check_dir(wf_dir: Path) -> tuple[list[str], list[str]]:
    """Check every workflow under wf_dir: (failures, rows)."""
    failures: list[str] = []
    rows: list[str] = []
    for wf in sorted(wf_dir.glob("*.yml")):
        text = wf.read_text(encoding="utf-8")
        jobs = parse_jobs(text)
        if not jobs:
            failures.append(f"{wf.name}: no jobs parsed - parser evidence needed")
            continue
        ceiling = EXEMPT_WORKFLOWS.get(wf.name, MAX_CAP)
        for name in sorted(jobs):
            m = CAP_RE.search(jobs[name])
            if m is None:
                failures.append(f"{wf.name}: job '{name}' declares no timeout-minutes cap")
                continue
            cap = int(m.group(1))
            rows.append(f"  {wf.name}:{name}: {cap}m")
            if cap < MIN_CAP:
                failures.append(
                    f"{wf.name}: job '{name}' cap {cap}m sits below the sanctioned floor {MIN_CAP}m"
                )
            elif cap > ceiling:
                failures.append(
                    f"{wf.name}: job '{name}' cap {cap}m exceeds its sanctioned ceiling "
                    f"{ceiling}m (split the lane, or the law names the exception)"
                )
        if SCHEDULE_RE.search(text) and wf.name not in SCHEDULE_OK:
            failures.append(
                f"{wf.name}: a test lane rides a schedule - the law is trigger-by-commit "
                f"on main only (drop the schedule: block)"
            )
    return failures, rows


def report(failures: list[str], rows: list[str]) -> int:
    print("\n".join(rows))
    if failures:
        print(f"\nFAIL: {len(failures)} runtime-law violation(s):")
        for f in failures:
            print(f"  - {f}")
        return 1
    print(
        f"\nOK: {len(rows)} jobs across the estate, every one capped, "
        f"no cap below the {MIN_CAP}-minute floor, no cap above its "
        f"sanctioned ceiling ({MAX_CAP} minutes, {HARD_CAP} by the law's "
        f"exception), no schedule on a test lane"
    )
    return 0


def self_test() -> int:
    passed = failed = 0
    base = "on:\n  push:\njobs:\n"

    def case(name: str, text: str, expect_fail: bool, file: str = "case.yml") -> None:
        nonlocal passed, failed
        with tempfile.TemporaryDirectory() as tmp:
            wf_dir = Path(tmp)
            # an ordinary lane unless the case names an exempt file
            (wf_dir / file).write_text(text, encoding="utf-8")
            failures, _ = check_dir(wf_dir)
        got = bool(failures)
        if got == expect_fail:
            passed += 1
            print(f"  PASS  {name}")
        else:
            failed += 1
            print(
                f"  FAIL  {name} (expected {'refused' if expect_fail else 'passed'}, "
                f"got {'refused' if got else 'passed'})"
            )

    case(
        "a capped job inside the band passes",
        base + "  build:\n    runs-on: ubuntu-24.04\n    timeout-minutes: 15\n",
        False,
    )
    case(
        "a capped job at the ordinary ceiling passes",
        base + "  package:\n    timeout-minutes: 25\n",
        False,
    )
    case(
        "an uncapped job is refused",
        base + "  build:\n    runs-on: ubuntu-24.04\n",
        True,
    )
    case(
        "a cap below the floor is refused",
        base + "  build:\n    timeout-minutes: 4\n",
        True,
    )
    case(
        "a cap above the ordinary ceiling is refused",
        base + "  build:\n    timeout-minutes: 45\n",
        True,
    )
    case(
        "the exempt lane at the hard ceiling passes",
        base + "  run:\n    timeout-minutes: 45\n",
        False,
        "miri.yml",
    )
    case(
        "the exempt lane past the hard ceiling is refused",
        base + "  run:\n    timeout-minutes: 46\n",
        True,
        "miri.yml",
    )
    case(
        "a schedule on a test lane is refused",
        "on:\n  push:\n  schedule:\n    - cron: '0 6 * * 1'\njobs:\n  build:\n    timeout-minutes: 15\n",
        True,
    )
    case(
        "a maintenance lane may keep its schedule",
        "on:\n  schedule:\n    - cron: '0 6 * * *'\njobs:\n  sweep:\n    timeout-minutes: 10\n",
        False,
        "lane-janitor.yml",
    )
    case(
        "a workflow without a jobs block is refused (parser evidence)",
        "on:\n  push:\n",
        True,
    )
    print(f"timeout-caps self-test: {passed} passed, {failed} failed")
    return 1 if failed else 0


def main(argv: list[str]) -> int:
    if argv and argv[0] == "--self-test":
        return self_test()
    failures, rows = check_dir(WF_DIR)
    return report(failures, rows)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
