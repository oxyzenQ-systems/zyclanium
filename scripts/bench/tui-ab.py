#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# PLATFORM: UNIX-only (Linux). zyclanium is a Linux-only tool.
#
# THE TUI A/B BENCH (night-zyclanium-tui-2): the five locked
# frameworks measured on a real pty, one window each, the same
# synthetic estate. One 10-second window per framework (the
# owner's A/B law), the session cycled with the f key between
# windows - the LIVE session loop renders every frame, the byte
# stream is the evidence.
#
# What each window reports (all measured, none invented):
#   bytes          - the raw diff-emit bytes the renderer wrote
#                    (the diff renderer's cost is the bytes: an
#                    idle frame emits zero, a frame costs its
#                    changed cells' jumps + spans)
#   dirty cells    - glyphs the stream painted (a mini VT replays
#                    the stream; each written glyph is a cell the
#                    diff decided was dirty)
#   frames         - cursor-home jumps that start a frame's
#                    leading edge (an approximation: the repaint
#                    waves per window)
#   density        - non-space cells / total cells of the window's
#                    final screen
#   entropy        - Shannon entropy of the final screen's glyph
#                    histogram (bits/cell)
#   gini           - the Gini coefficient of per-column occupancy
#                    (how unevenly the frame uses its width; 0 =
#                    uniform, 1 = one column)
#   rss drift      - VmHWM at window start vs session end (the
#                    leak proxy; the ring and the buffers are
#                    preallocated, so the honest number is ~0)
#
# The verdict is the TABLE, not a gate: this lane is evidence for
# docs/CLAIMS_VERIFICATION.md, never a CI pass/fail. Proof
# command: cargo test --all-features --locked --no-run && python3
# scripts/bench/tui-ab.py --seconds 10
#
# The report lands under scratch/ (gitignored host state - the
# dirty-state law: measurements are machine-local, the documented
# numbers live in the claims ledger).

from __future__ import annotations

import argparse
import fcntl
import json
import math
import os
import pty
import signal
import struct
import subprocess
import sys
import termios
import time
from collections import Counter
from pathlib import Path

PROBE = "ZYCLANIUM_PTY_PROBE"
ROWS, COLS = 24, 80
FRAMEWORKS = ["oQs", "spaceship", "focus", "cyberblade", "oQs-cosmic"]


def find_test_binary() -> Path:
    """The test binary the battery rides (cargo's own answer)."""
    out = subprocess.run(
        ["cargo", "test", "--all-features", "--locked", "--no-run", "--message-format=json"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    for line in out.splitlines():
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if msg.get("reason") == "compiler-artifact":
            exe = msg.get("executable")
            # cargo's own answer: the unit-test binary of the bin
            # target itself. Never a path shape - cargo 1.101 moved
            # the test executables under build/<pkg>/<hash>/out/,
            # and a "/deps/" guess went blind with the 1.101.0 pin.
            target = msg.get("target", {})
            if (
                exe
                and target.get("name") == "zyclanium"
                and "bin" in target.get("kind", [])
                and msg.get("profile", {}).get("test")
            ):
                return Path(exe)
    raise SystemExit("tui-ab: no test binary answered cargo's manifest")


def rss_hwm_kb(pid: int) -> int:
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmHWM:"):
                return int(line.split()[1])
    except FileNotFoundError:
        return 0
    return 0


class MiniVT:
    """Just enough VT to replay the renderer's dialect: cursor
    jumps, the clear, SGR runs, printable glyphs. Everything else
    (alt-screen flips, cursor hide) is consumed and ignored."""

    def __init__(self, rows: int, cols: int) -> None:
        self.rows, self.cols = rows, cols
        self.grid = [[" "] * cols for _ in range(rows)]
        self.row = self.col = 0
        self.dirty = 0
        self.frames = 0

    def feed(self, data: bytes) -> None:
        i, n = 0, len(data)
        while i < n:
            b = data[i]
            if b == 0x1B and i + 1 < n and data[i + 1 : i + 2] == b"[":
                j = i + 2
                while j < n and not (0x40 <= data[j] <= 0x7E):
                    j += 1
                if j >= n:
                    break
                final = chr(data[j])
                params = data[i + 2 : j].decode("ascii", "replace")
                if final == "H":
                    parts = params.split(";")
                    r = int(parts[0]) if parts and parts[0].isdigit() else 1
                    c = int(parts[1]) if len(parts) > 1 and parts[1].isdigit() else 1
                    if r == 1 and c == 1:
                        self.frames += 1
                    self.row = max(0, min(self.rows - 1, r - 1))
                    self.col = max(0, min(self.cols - 1, c - 1))
                elif final == "J":
                    if params in ("2", ""):
                        self.grid = [[" "] * self.cols for _ in range(self.rows)]
                i = j + 1
                continue
            if b == 0x1B:
                # A non-CSI escape (SGR is CSI m; alt screen, cursor
                # hide): skip its introducer, the rest rides text.
                i += 1
                continue
            ch = chr(b)
            if ch.isprintable() and self.row < self.rows and self.col < self.cols:
                if self.grid[self.row][self.col] != ch:
                    self.dirty += 1
                self.grid[self.row][self.col] = ch
                self.col += 1
                if self.col >= self.cols:
                    self.col = 0
                    self.row = min(self.rows - 1, self.row + 1)
            i += 1

    def screen(self) -> list[str]:
        return ["".join(row) for row in self.grid]

    def last_bytes(self) -> list[str]:
        # The screen's rows joined (a diagnostic, not a metric).
        return self.screen()


def shannon(cells: list[str]) -> float:
    hist = Counter(cells)
    total = len(cells)
    return -sum((c / total) * math.log2(c / total) for c in hist.values())


def gini(occupancy: list[int]) -> float:
    vals = sorted(occupancy)
    n = len(vals)
    s = sum(vals)
    if s == 0:
        return 0.0
    cum = sum((i + 1) * v for i, v in enumerate(vals))
    return (2 * cum) / (n * s) - (n + 1) / n


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seconds", type=int, default=10, help="window length")
    args = ap.parse_args()

    binary = find_test_binary()
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLS, 0, 0))
    env = dict(os.environ)
    env[PROBE] = "tui"
    child = subprocess.Popen(
        [
            str(binary),
            "--exact",
            "tui::pty_capture::probes::probe_tui",
            "--nocapture",
            "--test-threads",
            "1",
        ],
        stdin=slave,
        stdout=slave,
        stderr=slave,
        start_new_session=True,
        env=env,
        close_fds=True,
    )
    os.close(slave)

    # The session enters on the pty (setsid made it the session
    # leader; the slave is its controlling terminal through the
    # harness-free spawn - the probe's own mount_stdout does the
    # raw-mode seat).
    time.sleep(1.5)
    os.set_blocking(master, False)
    vt = MiniVT(ROWS, COLS)
    rss_start = rss_hwm_kb(child.pid)
    windows: dict[str, dict] = {}
    name_at = 0
    deadline = time.monotonic() + args.seconds * len(FRAMEWORKS) + 2.0
    window_start = time.monotonic()
    window_bytes = 0
    window_vt = MiniVT(ROWS, COLS)
    try:
        while time.monotonic() < deadline:
            # The window boundary: cycle the framework with f.
            if time.monotonic() - window_start >= args.seconds:
                windows[FRAMEWORKS[name_at]] = {
                    "bytes": window_bytes,
                    "dirty_cells": window_vt.dirty,
                    "frames": window_vt.frames,
                }
                name_at += 1
                if name_at >= len(FRAMEWORKS):
                    break
                os.write(master, b"f")
                window_start = time.monotonic()
                window_bytes = 0
                window_vt = MiniVT(ROWS, COLS)
            try:
                data = os.read(master, 65536)
            except BlockingIOError:
                time.sleep(0.05)
                continue
            if not data:
                sys.stderr.write("[tui-ab] the session stream closed early\n")
                sys.stderr.write("captured tail: " + repr(vt.screen()) + "\n")
                break
            window_bytes += len(data)
            vt.feed(data)
            window_vt.feed(data)
        # Close the last window (the boundary branch already closed
        # every window when the cycle broke on the framework count).
        if name_at < len(FRAMEWORKS):
            windows[FRAMEWORKS[name_at]] = {
                "bytes": window_bytes,
                "dirty_cells": window_vt.dirty,
                "frames": window_vt.frames,
            }
    finally:
        os.write(master, b"q")
        try:
            child.wait(timeout=10)
        except subprocess.TimeoutExpired:
            child.send_signal(signal.SIGTERM)
            child.wait(timeout=5)

    rss_end = rss_hwm_kb(child.pid)
    screen = vt.screen()
    cells = [c for row in screen for c in row]
    occupancy = [sum(1 for c in row if c != " ") for row in screen]
    shared = {
        "density": round(1 - cells.count(" ") / len(cells), 4),
        "entropy_bits": round(shannon(cells), 4),
        "gini_columns": round(gini(occupancy), 4),
        "rss_start_kb": rss_start,
        "rss_end_kb": rss_end,
        "rss_drift_kb": rss_end - rss_start,
        "screen_rows": ROWS,
        "screen_cols": COLS,
    }
    report = {"windows": windows, "screen": shared, "seconds_per_window": args.seconds}

    out = Path("scratch")
    out.mkdir(exist_ok=True)
    (out / "tui-ab-report.json").write_text(json.dumps(report, indent=2) + "\n")

    print(f"tui-ab: {args.seconds}s per framework at {ROWS}x{COLS}")
    print(f"{'framework':<12} {'bytes':>8} {'dirty':>8} {'frames':>7}")
    for name in FRAMEWORKS:
        w = windows[name]
        print(f"{name:<12} {w['bytes']:>8} {w['dirty_cells']:>8} {w['frames']:>7}")
    print(
        f"screen: density={shared['density']} entropy={shared['entropy_bits']}bits "
        f"gini={shared['gini_columns']} rss drift={shared['rss_drift_kb']}kB"
    )
    print("report: scratch/tui-ab-report.json")
    return 0


if __name__ == "__main__":
    sys.exit(main())
