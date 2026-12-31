<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# zyclanium FAQ - Q/A

The questions a first-time user actually asks, answered once and
pointed at the doc that owns the full story (the tell-once law).
For licensing questions see [LICENSING_FAQ.md](LICENSING_FAQ.md).

## Root and privileges

### Q: does zyclanium need root?

Only `attach` and `detach` do - they load the eBPF object and plant
the pins under `/sys/fs/bpf/zyclanium`. After attach, the pins are
chowned to the invoking user, so every read surface (`status`,
`doctor`, `sig`, the default run) works unprivileged. `doctor`
names the current posture in its `Root:` row; a non-root host is a
valid read posture, not a failure.

## Kernel and distro support

### Q: which kernels and distros work?

Linux only, kernel 5.15 or newer, BTF present
(`/sys/kernel/btf/vmlinux`), and a mounted BPF filesystem for
attach. The 5.15 floor is the helper set the oQs-ZADC's object needs;
the record offsets it reads are fixed and verified against the kernel
sources - [KERNEL_COMPATIBILITY.md](KERNEL_COMPATIBILITY.md) holds the
full story. `doctor` answers for the running host by
name, including the kernel release, and never guesses.

## Read-only and the never-be fences

### Q: can zyclanium kill, renice, or signal anything?

No - and not as a promise but as a structure. The oQs-ZADC calls no
helper that writes kernel or user memory, so the kernel verifier itself
refuses any
future drift toward control. The full list of never-calls is the
proof document: [SAFETY_ANALYSIS.md](SAFETY_ANALYSIS.md). This is
why an operator can run zyclanium on a production host and an SRE
can hand the binary to a junior engineer without a runbook
paragraph about what it might do ([PHILOSOPHY.md](PHILOSOPHY.md)).

### Q: why no GPU monitoring?

Scope discipline. zyclanium watches CPU, memory, and the runqueue
through the kernel's own counters; GPU awareness would pull in
vendor-specific counters, a second provenance chain, and a
dependency surface the skinny-diet law does not want. The estate
splits the domains by tool - network monitoring belongs to the
sibling projects; zyclanium stays the read-only resource monitor
([RULES.md](RULES.md)).

## The build and its dependencies

### Q: why no serde / tokio / clap? Isn't that unmaintained hipsterism?

It is the skinny-diet law ([DEPENDENCY_AUDIT.md](DEPENDENCY_AUDIT.md)):
every direct dependency must earn its place against real code this
repo would otherwise carry. The JSON lane is hand-written
(`src/json/`, one typed line, no derive stack); the CLI parser is
hand-rolled (`src/cli/`, usage errors exit 2 with a near-miss
message); the terminal layer is custom termios + ANSI
(`src/terminal/`). The result is 3 runtime dependencies and a graph
a person can actually audit - and the ban is enforced by gates, not
by taste: `deny.toml` and the dep-ban gate fail the build if any of
the family comes back.

### Q: what do FULL-LIFE and HALF-LIFE mean in `doctor` output?

The BUILD flavor names the eBPF lane: FULL-LIFE carries the
compiled-in kernel object (the default build); HALF-LIFE is the
dormant lane (`cargo build --no-default-features`) - the honest
refusal build for hosts without the eBPF toolchain, whose surfaces
say what is missing instead of pretending. A registry install embeds
the maintainer-built object tracked in `ebpf-prebuilt/` (no eBPF
toolchain needed); a checkout with the `ebpf/` sources builds from
source, the release lane included - its two build routes must agree
byte for byte and the tracked object is pinned to that source build
by test, so both lanes carry the same bytes
([ARCHITECTURE.md](ARCHITECTURE.md)).

## Colors

### Q: can I turn the purple off?

The standard env ladder is the control surface: `NO_COLOR=1` forces
plain bytes everywhere, `CLICOLOR=0` disables colors, a pipe renders
plain so ANSI codes never leak into scripts and logs, and only
`CLICOLOR_FORCE=1` promises color over a dead probe
([BRANDING.md](BRANDING.md)). The CLI also accepts `--no-color` - the
interactive viewport consumes it too: mono registers no SGR. There
is no force flag any more (the retired `--force-color` word is an
unknown command, exit 2). There is one pipeline only - the OKLab
blend emitted as 24-bit SGR - so nothing names a rung: a
256-color or 16-color fallback does not exist.

### Q: the colors blinked and changed while the theme name stayed - why?

That was a renderer bug, fixed with night-cybermaster-1: the style
table grew by the palette ramp on every frame until its index
wrapped, and after about half a minute cells wore each other's
colors. The table now registers each sequence once - a long run
keeps it at ten entries and every emitted color on the palette's
anchored hue, by test. If a color still looks wrong on your
terminal: the engine emits one paint only (24-bit SGR) and never
guesses a shallower encoding, so a terminal or multiplexer that
does not render 24-bit color shows its own nearest color - check
`COLORTERM`, and inside tmux its `terminal-overrides`.

## The interactive viewport

**How do I sort the process tree?**
Press `s`. The metric cycles cpu, mem, time, wait - the highest
first - and every framework rides the same law: the tree's sibling
lists, the table (spaceship), the leader marker, the footer's
`sort` word. CPU is the default. A value the engine did not read
(an RSS, a wait) sinks below the measured rows instead of posing
as a zero. `io` is not a sort metric: the engine counts block-io
and page-alloc per cgroup, never per process, and a sort key
without a per-process truth behind it would be a fabricated
metric.

**Why is there an empty row between the thread grid and the
memory deck?**
It is the breathing gap: the sections of the oQs-cosmic deck never
stand glued together on a screen that has the row to spare, and
the gap yields only on a terminal where it would push a process
row off the tree. The thread grid sizes itself the same way - as
many rows as the terminal can spare, never a hardcoded cap - so a
tall screen shows every thread and a short one folds the grid to
the one-line summary.

## Verifying a release

### Q: how do I prove the binary is authentic?

`zyclanium sig` - the six-depth matrix: the masked identity layers,
the BLAKE3 anchor, the binary self-hash, the embedded object's
digest, and the commit-signature verdict. AUTHENTIC exits 0; an
unsigned research HEAD honestly reads UNSIGNED (5/6 depths) and
exits 1 - a missing provenance link, not a modification.

To check a downloaded or installed binary against the release, take
`binary_b3` from the package's `proof/package-manifest.toml` and run
`zyclanium sig --expect-b3 <that hash>`: the binary hashes its own
image and compares it against the published hash, so a rebuilt or
patched binary answers `SIGNATURE: TAMPERED (D3 binary-self-hash
...)` and exits 1. Without `--expect-b3` the self-hash row only
reports the fingerprint - a binary cannot embed its own digest, so
the comparison needs the hash from outside. The full verifier's
recipe, including the out-of-band key verification, is
[VERIFY_RELEASE.md](VERIFY_RELEASE.md).

## Privacy and telemetry

### Q: does zyclanium phone home?

No. There is no telemetry, no crash reporting, and the monitor
itself makes no network call. `zyclanium --check-update` is the one
outbound surface, and it runs only when that command is typed: one
GET against the GitHub release record of this project (a
`zyclanium` user agent, a 15s ceiling), nothing else. The binary
carries no HTTP or TLS stack of its own - the fetch rides the
system's `curl`, and a host without it is told so by name. It
refuses to run as root, and it runs at most one exchange per hour
per user: an agent looped into the command gets one fetch, then a
disclosed `throttled` verdict. The tag it reads must be a version
or the answer is refused, so a compromised response cannot put an
escape sequence on the terminal. The read-only
proof covers the network surface too
([SAFETY_ANALYSIS.md](SAFETY_ANALYSIS.md)).

## More questions?

Email [oxyzenQ@proton.me](mailto:oxyzenQ@proton.me) or open an
issue on [GitHub](https://github.com/oxyzenQ-systems/zyclanium).
