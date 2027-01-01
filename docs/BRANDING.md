<!--
  SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# zyclanium brand guidelines

This document defines the visual identity and communication
standards for the zyclanium project: the one brand color, the
semantic color tiers, the theme axes, the lowercase law, and the
logo. It is the zyntralium BRANDING.md shape adapted to zyclanium's
own surfaces; the gate `scripts/gates/check-branding-law.sh` holds
this file's palette rows against the code constants so the doc can
never drift stale.

---

## 1. brand identity

**zyclanium** is a read-only native Linux resource monitor via pure
eBPF. Boring and serious. The brand reflects:

- **Read-only by design** - the monitor observes; it never signals
  another process, never renices, never writes to the tasks it
  watches (one kernel knob, kernel.sched_schedstats, is bent on
  attach and restored on detach - PHILOSOPHY.md says it once)
- **Professionalism** - a clean hand-rolled CLI, honest diagnostics,
  no decorative noise
- **Clarity** - one value column per report, lowercase furniture,
  verdicts that name their evidence
- **Restraint** - a skinny dependency diet, a custom termios + ANSI
  terminal layer, no TUI framework

The voice is the PHILOSOPHY.md law: every refusal is a feature, and
the prose never oversells. The name is always lowercase (section 6).

## 2. brand color

**zyclanium brand purple: `#A855F7` (RGB 168, 85, 247)** - the
owner's estate color, the same value every sibling project carries.

ONE PAINT, FOREVER: every color the brand renders - the semantic
tiers below and the theme ramps of section 5 - goes through the
OKLab pipeline (`src/theme/colors.rs`) and is emitted as 24-bit
SGR. There is no 256-color cube fallback and no 16-color classic
fallback (the owner's decision: one default, hardcoded forever); a
terminal that cannot render 24-bit SGR shows its own nearest color,
and zyclanium never guesses a shallower encoding for it. The
capability ladder (source of truth `src/output/capability.rs`)
therefore answers one question only - may the stream carry escapes
at all:

| Capability | Detection | Encoding |
|---|---|---|
| TrueColor | a TTY over any non-dumb `TERM`, or `CLICOLOR_FORCE=1` | `ESC[38;2;168;85;247m` |
| Mono | `NO_COLOR`, `CLICOLOR=0`, `TERM=dumb`/unset without a force, or not a TTY (unless `CLICOLOR_FORCE=1`) | plain text |

The env ladder is the only control surface for the CLI reports:
`NO_COLOR` beats everything, `CLICOLOR=0` beats the TTY probe, a
pipe renders plain bytes (ANSI codes never leak into scripts or
logs), and only `CLICOLOR_FORCE=1` promises color over a dead probe.

The CLI also accepts `--no-color`. The interactive viewport and
report output apply it through the shared color capability layer.
There is no force flag: the promise over a dead probe is the env
ladder's own (`CLICOLOR_FORCE=1`), and the one paint needs no
rung to name.

## 3. semantic colors

Every user-facing surface speaks the same five semantic tiers
(source of truth `src/output/mod.rs`):

| Semantic | RGB (24-bit SGR) | Used for |
|---|---|---|
| brand purple | `168,85,247` | banners, the `-V` header, help section headings, the `sig` banner |
| status green | `80,250,123` | affirmative verdicts (YES, SUPPORTED), runnable help examples, the `-V` Depth-matrix line |
| error red | `255,90,90` | `error:` labels and error bodies, a value bursting extreme in the viewport (the dynamic ambient) |
| warning yellow | `255,235,60` | the doctor warnings block, `HALF-LIFE`, the `!` marks, a value bursting hot in the viewport (the dynamic ambient) |
| calm grey | `139,139,139` | help synopses, option spellings, the grammar tier, subordinate report prose |

All styled output degrades to plain text when piped, and every
user-facing print rides the broken-pipe-safe `outln!` macro
(`src/output/mod.rs`, the `println_safe` write under it), so
`zyclanium --help | head -2`, `zyclanium status | head -1` or a
witness row's `grep -q` truncates cleanly instead of panicking
with exit 101 (the built-binary battery pins it).

Exit-code contract: usage errors exit 2, runtime failures exit 1,
success exits 0 (USAGE.md holds the full table).

## 4. usage surfaces

- `-V` / `--version` - the two-line header (name + version, then the
  description) in brand purple on a terminal; the body stays the
  terminal's default color except the one line the owner marked: the
  Depth-matrix line rides status green (the strongest provenance tag
  in the report)
- `--help` / `help [topic]` - the family reference: the `━━━` banner
  and the command-group headings in bold brand, runnable examples in
  green, every command synopsis and option spelling in the grammar
  grey, prose in the terminal default
- `doctor` - the `━━━ zyclanium diagnostics report · doctor ━━━`
  banner in bold brand, the BUILD flavor marks (`FULL-LIFE` /
  `HALF-LIFE`) in their bold tiers, the warnings block in bold
  warning yellow
- `sig` - the `━━━ zyclanium signature — depth matrix ━━━` banner in
  bold brand; the depth rows, the facts block and the verdict stay
  plain so `zyclanium sig | grep "D5 commit-signature"` greps cleanly
- errors - the label in bold error red, the body in regular error
  red, usage errors exit 2

## 5. theme axes (the skin and the bones)

Two independent axes, both live (the CLI validates the names;
the interactive viewport renders them - the ramp is the skin,
the frame is the bones):

- `--theme-colors <name>` - the palette (the skin)
- `--theme-framework <name>` - the layout metaphor (the bones):
  what goes where, NOT what hue it wears

The 8 locked palettes (source of truth `src/theme/mod.rs`,
`PALETTES`; default `oQs` - the brand mark keeps its capital Q,
the lowercase law's brand exception):

| # | Palette | Accent | Vibe |
|---|---|---|---|
| 1 | `oQs` (default) | `#a855f7` | brand purple |
| 2 | `nightrunner` | `#22d3ee` | cold cyan, high contrast |
| 3 | `neon-purple` | `#c084fc` | magenta violet |
| 4 | `cyberneon` | `#f472b6` | pink-cyan cyber |
| 5 | `netrunner` | `#4ade80` | green on black |
| 6 | `caffee` | `#d97706` | warm amber |
| 7 | `deepsea` | `#38bdf8` | deep blue |
| 8 | `mono` | `#d4d4d8` | greyscale |

The 5 locked frameworks (source of truth `src/theme/mod.rs`,
`FRAMEWORKS`; default `oQs-cosmic` (the owner's law of
night-cybermaster-1); the night-zyclanium-tui-2 set, the
oQs-2 gauge stack replaced by oQs-cosmic with night-cybermaster-1):

| # | Framework | Layout metaphor |
|---|---|---|
| 1 | `oQs` | hadal: zero decoration, hairline strata, depth-of-field tree dimming (OKLab lightness by depth), micro-block bars, accent only at focal points |
| 2 | `spaceship` | orrery: radial arc gauges for CPU/MEM, satellites for load/runqueue/page/block/loss, per-core orbit segments, table below |
| 3 | `focus` | vellum: editorial ledger, double-rule masthead, hairline gauges over baselines, right-aligned numbers, no block bars |
| 4 | `cyberblade` | spire: twin-spire split, the tree left (~62%), a vertical telemetry spire right; collapses below 100 columns |
| 5 | `oQs-cosmic` (default) | cosmic: the luxury deck - the title with the uptime, the cpu line with the thread count, the per-thread pipe grid in each thread's own heat (flush with the right edge at every width, folded on a short terminal), the memory and swap decks in SI under it (used/total, the free remainder, the share, the swap kinds zram/partition/file the kernel reports, the bar filling its row), the rates row, the oQs tree below; under the 87x25-cell floor the floating notice `ups the screen, too small` rides, centered |

An unknown name on either axis is a usage error (exit 2) that names
the token and the near-miss.

## 6. the lowercase law

The name is always `zyclanium` - lowercase in every render, every
doc, every commit message, every log line. The capitalized and
all-caps forms never appear in the binary's output or the tracked
files; `scripts/gates/check-name-case.py` holds the law across the
tree (the one legitimate spelling lives in that gate's own test
const). Verdict VALUES keep their case (`FULL-LIFE`, `SUPPORTED`,
`AUTHENTIC`) - furniture is lowercase, states are states.

## 7. logo

The official logo is
[`assets/zyclanium-original-logo-2026.png`](../assets/zyclanium-original-logo-2026.png)
(1254x1254 RGBA, the rounded-square treatment baked in, LTS-locked
by the 2026-12-30 logo pass: the owner-supplied LTS peak
masterclass master, rounded with the sandbox recipe in
[tools.md](../assets/tools.md)). The previous logo lock was
reopened for the owner's upgrade and re-established on this
revision. It carries a detached GPG signature by the owner's
signing subkey (`assets/zyclanium-original-logo-2026.png.asc`),
cut over the 2026-12-30 bytes and verified Good against the pinned
armored key, and the whole
`assets/` tree answers to the checksum records described in
[signature-assets.md](../assets/signature-assets.md) (SHA-512,
SHAKE256, BLAKE3).

The README renders it from the repository URL:
`https://raw.githubusercontent.com/oxyzenQ-systems/zyclanium/main/assets/zyclanium-original-logo-2026.png`.
The raw un-rounded master is deliberately not tracked - one file,
one truth.
