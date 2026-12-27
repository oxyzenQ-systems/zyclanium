// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The single help authority for `zyclanium --help` (the zyntralium
//! reference layout, hand-rolled - clap stays banned): the banner,
//! the one-line pitch, the usage grammar, the examples, the commands
//! grouped by role, the global options table, the read-only contract,
//! and the scripting and rescue pairs.
//!
//! Four ink tiers, one law each (the family's tier law): the banner
//! and every section heading ride BOLD brand purple; every command
//! synopsis, every flag spelling, and every placeholder token ride
//! calm grey (grammar is context, not content); every runnable
//! example line rides status green (the "this is what you type"
//! tier); prose stays the terminal default. A pipe renders the plain
//! bytes - the ink is applied per line at print time, so the text
//! itself (what the tests pin) carries no escape bytes.
//!
//! The per-command doors ride the same data: `help status` and
//! `status -h` print the status block exactly as the reference
//! carries it, so a door can never drift from the reference.

use crate::cli::{THEME_COLORS, THEME_FRAMEWORKS};
use crate::output::{brand_bold_out, grey_out, ok_out};

/// The ink of one rendered segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ink {
    /// The terminal default (prose).
    Plain,
    /// BOLD brand purple (the banner, the section headings).
    Heading,
    /// Calm grey (synopses, flag spellings, placeholder tokens).
    Grey,
    /// Status green (runnable example lines).
    Green,
}

/// One rendered line as ink spans. An empty line is one empty span.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line(Vec<(String, Ink)>);

fn plain(text: &str) -> Line {
    Line(vec![(text.to_owned(), Ink::Plain)])
}

fn heading(text: &str) -> Line {
    Line(vec![(text.to_owned(), Ink::Heading)])
}

fn grey(text: &str) -> Line {
    Line(vec![(text.to_owned(), Ink::Grey)])
}

/// A runnable example line at the reference margin (the two-space
/// indent of the top Examples block).
fn green_row(cmd: &str) -> Line {
    Line(vec![
        ("  ".to_owned(), Ink::Plain),
        (cmd.to_owned(), Ink::Green),
    ])
}

/// The description column of the options table: the widest spelling
/// (`--theme-framework NAME`) plus the one-space gap, measured from the
/// line start (the reference's 19-wide column, widened for the longer
/// spellings) - computed here
/// so the column cannot drift per row.
const OPTION_COLUMN: usize = 25;

/// One row of the options table: the flag spelling in grey, the
/// description in default prose, continuations aligned to the column.
fn option_row(flag: &str, desc: &str) -> Line {
    let pad = OPTION_COLUMN.saturating_sub(2 + flag.len()).max(1);
    Line(vec![
        ("  ".to_owned(), Ink::Plain),
        (flag.to_owned(), Ink::Grey),
        (" ".repeat(pad), Ink::Plain),
        (desc.to_owned(), Ink::Plain),
    ])
}

/// A continuation line under an options row, aligned to the column.
fn option_more(desc: &str) -> Line {
    plain(&format!("{}{desc}", " ".repeat(OPTION_COLUMN)))
}

/// One runnable example: the `#` annotation on its own line ABOVE the
/// command line (the family's annotated pair - one helper, so the
/// layout cannot drift per section).
fn example(indent: &str, note: &str, cmd: &str) -> Vec<Line> {
    vec![
        plain(&format!("{indent}# {note}")),
        Line(vec![
            (indent.to_owned(), Ink::Plain),
            (cmd.to_owned(), Ink::Green),
        ]),
    ]
}

/// One command block of the reference: the synopsis, its description
/// lines, and its examples. `topic` is the door word (`help <topic>`);
/// the default run has none.
struct Block {
    topic: Option<&'static str>,
    synopsis: &'static str,
    lines: &'static [&'static str],
    examples: &'static [(&'static str, &'static str)],
}

const DEFAULT_RUN: Block = Block {
    topic: None,
    synopsis: "zyclanium",
    lines: &[
        "The default run: the stat table (ZX5-ZX9) - per-task CPU",
        "time and runqueue wait (the data /proc does not carry) plus",
        "the per-cgroup page-allocation and queued block-I/O rates,",
        "from sched_stat_runtime + sched_stat_wait + mm_page_alloc +",
        "block_bio_queue every --realtime seconds: PID, CPU%,",
        "RUNTIME(ms), WAIT(ms), COMM, the page_alloc and block_io",
        "lines, and the honesty footer. -v adds the lifecycle stream",
        "(exec/fork/exit) after each tick. Needs the tap attached.",
        "Ctrl-C stops (exit 130).",
    ],
    examples: &[
        ("the stat table + cgroup rates, 1s ticks", "zyclanium"),
        ("5s ticks with the exec stream", "zyclanium -v --realtime 5"),
    ],
};

const TAP_BLOCKS: &[Block] = &[
    Block {
        topic: Some("attach"),
        synopsis: "zyclanium attach",
        lines: &[
            "Plant the eBPF tap once, as root. The pins land under",
            "/sys/fs/bpf/zyclanium, owned by the sudo user - every later",
            "read runs unprivileged. Idempotent: a second attach reports",
            "already-attached; a crashed partial pin set is swept and replanted.",
        ],
        examples: &[("plant the tap (once per boot)", "sudo zyclanium attach")],
    },
    Block {
        topic: Some("detach"),
        synopsis: "zyclanium detach",
        lines: &[
            "Sweep the tap: every pin under /sys/fs/bpf/zyclanium is",
            "unpinned, the link first - an interrupted detach leaves a",
            "detached tap, never a half-attached one.",
        ],
        examples: &[("leave cleanly", "sudo zyclanium detach")],
    },
    DEFAULT_RUN,
];

const MONITOR_BLOCKS: &[Block] = &[
    Block {
        topic: Some("status"),
        synopsis: "zyclanium status",
        lines: &[
            "Pin state, the event counter, and the loss certificate - the",
            "count of events the ring buffer dropped, never hidden.",
        ],
        examples: &[
            ("pin state, counters, loss certificate", "zyclanium status"),
            ("the same, for scripts", "zyclanium status --print-json"),
        ],
    },
    Block {
        topic: Some("show-process"),
        synopsis: "zyclanium show-process <pid>",
        lines: &[
            "The process tree under one pid, from /proc's parent map,",
            "each task annotated with the CPU time the runtime map",
            "holds for it. Needs the tap attached. A pid that is not",
            "live is refused by name (exit 1), never a silent no-op.",
        ],
        examples: &[
            (
                "the subtree under pid 1, depth 3",
                "zyclanium show-process 1 --depth 3",
            ),
            (
                "the same tree as one JSON object",
                "zyclanium show-process 1 --print-json",
            ),
        ],
    },
    Block {
        topic: Some("show-cgroup"),
        synopsis: "zyclanium show-cgroup <cgroup_id>",
        lines: &[
            "The tasks of one cgroup, each annotated with the CPU time",
            "the runtime map holds for it. The id is the kernel's own",
            "cgroup id; list-available-cgroups names the live ones.",
            "An id that is live nowhere is refused by name (exit 1).",
        ],
        examples: &[
            ("the tasks of one cgroup", "zyclanium show-cgroup 4521"),
            (
                "the same rows as one JSON object",
                "zyclanium show-cgroup 4521 --print-json",
            ),
        ],
    },
    Block {
        topic: Some("list-available-cgroups"),
        synopsis: "zyclanium list-available-cgroups",
        lines: &[
            "The cgroup v2 tree of this host, read from the cgroupfs",
            "walk: the id show-cgroup takes, the process count, and",
            "the path. No root and no tap needed; works in a dormant",
            "build. A host with no cgroup v2 hierarchy is refused by",
            "name (exit 1). --verbose adds a trace on stderr only.",
        ],
        examples: &[
            (
                "the live cgroup ids and paths",
                "zyclanium list-available-cgroups",
            ),
            (
                "the same tree as one JSON object",
                "zyclanium list-available-cgroups --print-json",
            ),
        ],
    },
];

const SYSTEM_BLOCKS: &[Block] = &[
    Block {
        topic: Some("doctor"),
        synopsis: "zyclanium doctor",
        lines: &[
            "The environment verdicts (kernel floor, BTF, BPF fs, root) and this binary's build facts - the BUILD block (version, commit, variant, rustc, profile) follows.",
        ],
        examples: &[],
    },
    Block {
        topic: Some("sig"),
        synopsis: "zyclanium sig",
        lines: &[
            "Render the six-depth provenance signature (runtime-identity, embedded-marker, anchor-integrity, binary-self-hash, object-integrity, commit-signature) - exits 1 on any failed depth.",
            "--expect-b3 <64-hex> names the published release hash: the binary-self-hash row then compares the running image against it (a mismatch is TAMPERED, exit 1); without it the row only reports the fingerprint.",
        ],
        examples: &[],
    },
    Block {
        topic: None,
        synopsis: "zyclanium help [topic]",
        lines: &[
            "The reference again, or one command's block - 'help status' prints exactly what 'zyclanium status -h' prints. Bare, the whole reference.",
        ],
        examples: &[],
    },
    Block {
        topic: Some("--check-update"),
        synopsis: "zyclanium --check-update",
        lines: &[
            "One plain-HTTP exchange with the release host; says in words",
            "whether a newer release exists. Refuses as root (retry without",
            "sudo), and exits 1 when it cannot read the version - the",
            "release host requires TLS, which this build does not carry.",
        ],
        examples: &[],
    },
];

const GROUPS: &[(&str, &[Block])] = &[
    ("tap — plant and sweep the kernel tap", TAP_BLOCKS),
    ("monitor — what the tap sees", MONITOR_BLOCKS),
    ("system — support", SYSTEM_BLOCKS),
];

/// The static rows of the options table: the spelling, the
/// description, and an optional continuation line aligned to the
/// description column.
const OPTION_SPECS: &[(&str, &str, Option<&str>)] = &[
    (
        "-h, --help",
        "This end-to-end reference (usage, commands, examples)",
        Some("each command carries its own: 'zyclanium status -h' (or 'zyclanium help status')"),
    ),
    ("-V, --version", "Version and build information", None),
    (
        "--reset-terminal",
        "Emergency 5-layer terminal reset: recover a screen broken by",
        Some("a kill -9 TUI death (sudo-safe, works blind-typed)"),
    ),
    (
        "--check-update",
        "Check for a newer release (plain HTTP; refuses as root)",
        None,
    ),
    ("-v, --verbose", "Verbose traces", None),
    (
        "--print-json",
        "One sorted-key JSON object for status, doctor, show-process,",
        Some("show-cgroup, list-available-cgroups, and a one-shot snapshot of the default run"),
    ),
    (
        "--expect-b3 <64-hex>",
        "sig only: compare the running image against the published",
        Some("release hash (a mismatch is TAMPERED, exit 1)"),
    ),
    ("--no-color", "Disable color", None),
    (
        "--force-color M",
        "Force the color pipeline: rgb256, oklab (default), or legacy",
        None,
    ),
    (
        "--realtime SEC",
        "The refresh cadence: 1s..30s, default 1s (the table and the",
        Some("interactive viewport both tick at this rate)"),
    ),
    (
        "--depth N",
        "The tree depth: 1..6, default 6 (the interactive tree view",
        Some("and the focused views both cap at it)"),
    ),
    (
        "--precision",
        "The live viewport renders exact tick counts (the rates",
        Some("name their window) and one-decimal gauges: SI byte pairs"),
    ),
    (
        "--theme-colors NAME",
        "The palette (the names ride the next line): default oQs",
        None,
    ),
    (
        "--theme-framework NAME",
        "The layout (the names ride the next line): default oQs",
        None,
    ),
];

/// The option rows of the global options table.
fn option_rows() -> Vec<Line> {
    let mut rows = Vec::new();
    for (flag, desc, more) in OPTION_SPECS {
        rows.push(option_row(flag, desc));
        if let Some(more) = more {
            rows.push(option_more(more));
        }
        let names = match *flag {
            "--theme-colors NAME" => Some(THEME_COLORS.join("|")),
            "--theme-framework NAME" => Some(THEME_FRAMEWORKS.join("|")),
            _ => None,
        };
        if let Some(names) = names {
            rows.push(option_more(&names));
        }
    }
    rows.push(option_more(
        "Color output follows the terminal — NO_COLOR=1 forces mono",
    ));
    rows
}

/// The whole reference as ink lines. `topic` narrows it to one
/// command's door: that block's synopsis, description, and examples,
/// exactly as the reference carries them.
fn reference(topic: Option<&str>) -> Vec<Line> {
    if let Some(topic) = topic {
        return door(topic);
    }
    let mut out = vec![
        heading("━━━ zyclanium — read-only Linux resource monitor ━━━"),
        plain(""),
        plain(crate::info::DESCRIPTION),
        plain(""),
        heading("Usage:"),
        grey("  zyclanium <command> [options]"),
        plain(""),
        heading("Examples:"),
        green_row("sudo zyclanium attach"),
        green_row("zyclanium"),
        green_row("zyclanium doctor"),
        green_row("zyclanium -V"),
        plain(""),
        heading("Commands:"),
    ];
    for (group, blocks) in GROUPS {
        out.push(plain(""));
        out.push(Line(vec![
            ("  ".to_owned(), Ink::Plain),
            (group.to_string(), Ink::Heading),
        ]));
        for block in blocks.iter() {
            out.extend(block_lines(block));
        }
    }
    out.push(plain(""));
    out.push(heading("Global options:"));
    out.extend(option_rows());
    out.push(plain(""));
    out.push(heading("Read-only contract:"));
    for line in [
        "  • Read-only by design: no kill, no renice, no signal, no write",
        "  • Kernel floor 5.15 LTS: older kernels are refused by name",
        "  • Loss certificate: every dropped event is counted, never hidden",
        "  • No daemon, no config file, no network listener, no GPU or network monitoring",
        "  • Exit codes: 0 ok, 1 runtime failure, 2 usage error",
        &format!("  • Source: {}", crate::info::SOURCE_URL),
    ] {
        out.push(plain(line));
    }
    out.push(plain(""));
    out.push(heading("Scripting and rescue:"));
    out.extend(example(
        "  ",
        "Pin state as JSON for scripts",
        "zyclanium status --print-json",
    ));
    out.push(plain(""));
    out.extend(example(
        "  ",
        "Environment verdicts, the same report as JSON",
        "zyclanium doctor --print-json",
    ));
    out.push(plain(""));
    out.extend(example(
        "  ",
        "Rescue a terminal broken by a kill -9 TUI death",
        "zyclanium --reset-terminal",
    ));
    out
}

/// One command block: a blank line, the grey synopsis, the
/// description lines, then the annotated example pairs.
fn block_lines(block: &Block) -> Vec<Line> {
    let mut out = vec![plain(""), grey(&format!("  {}", block.synopsis))];
    for line in block.lines {
        out.push(plain(&format!("    {line}")));
    }
    for (note, cmd) in block.examples {
        out.extend(example("    ", note, cmd));
    }
    out
}

/// One command's door: the block alone (no banner, no groups). An
/// unknown topic opens the whole reference instead - help never errors.
fn door(topic: &str) -> Vec<Line> {
    for (_, blocks) in GROUPS {
        if let Some(block) = blocks.iter().find(|b| b.topic == Some(topic)) {
            // The leading blank of the in-reference block is spacing
            // between blocks; a door opens on its synopsis.
            return block_lines(block).into_iter().skip(1).collect();
        }
    }
    reference(None)
}

/// The reference (or one door) as plain text - the bytes a pipe
/// carries and the tests pin.
#[cfg(test)]
pub fn plain_text(topic: Option<&str>) -> String {
    let mut out = String::new();
    for line in reference(topic) {
        out.push_str(&line_text(line));
        out.push('\n');
    }
    out
}

/// The text of one line, its spans concatenated.
#[cfg(test)]
fn line_text(line: Line) -> String {
    line.0.iter().map(|(text, _)| text.as_str()).collect()
}

/// The reference (or one door) printed to stdout with its ink: each
/// line painted per its spans (Mono and NO_COLOR render plain bytes).
pub fn print_reference(topic: Option<&str>) {
    for line in reference(topic) {
        let mut painted = String::new();
        for (text, ink) in &line.0 {
            painted.push_str(&match ink {
                Ink::Plain => text.clone(),
                Ink::Heading => brand_bold_out(text),
                Ink::Green => ok_out(text),
                Ink::Grey => grey_out(text),
            });
        }
        crate::output::println_safe(&painted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every current CLI surface is named on the reference.
    #[test]
    fn the_reference_names_every_surface() {
        let help = plain_text(None);
        for token in [
            "attach",
            "detach",
            "status",
            "doctor",
            "sig",
            "--check-update",
            "show-process",
            "show-cgroup",
            "list-available-cgroups",
            "--realtime",
            "--depth",
            "--no-color",
            "--force-color",
            "--reset-terminal",
            "--print-json",
            "--precision",
            "--theme-colors",
            "--theme-framework",
            "--verbose",
        ] {
            assert!(help.contains(token), "missing {token}");
        }
    }

    /// The family frame: banner first, then the sections in order.
    #[test]
    fn the_family_layout_in_order() {
        let help = plain_text(None);
        assert!(help.starts_with("━━━ zyclanium — "), "{help}");
        let order = [
            "Usage:",
            "Examples:",
            "Commands:",
            "Global options:",
            "Read-only contract:",
            "Scripting and rescue:",
        ];
        let mut last = 0;
        for section in order {
            let at = help.find(section).expect(section);
            assert!(at > last, "{section} out of order");
            last = at;
        }
    }

    /// The doors print the block the reference carries, nothing else.
    #[test]
    fn a_door_is_the_reference_block() {
        let status = plain_text(Some("status"));
        assert!(status.contains("  zyclanium status\n"), "{status}");
        assert!(!status.contains("━━━"), "a door carries no banner");
        assert!(plain_text(Some("zzz-not-a-topic")).starts_with("━━━"));
    }

    /// The options table has ONE description column: every spelling
    /// fits it, and the widest spelling is the one that defines it.
    #[test]
    fn the_options_table_has_one_description_column() {
        let widest = OPTION_SPECS
            .iter()
            .map(|(flag, _, _)| flag.len())
            .max()
            .expect("rows");
        assert_eq!(
            OPTION_COLUMN,
            2 + widest + 1,
            "the column tracks the widest spelling"
        );
        for (flag, desc, _) in OPTION_SPECS {
            let row = option_row(flag, desc);
            let text = line_text(row);
            assert_eq!(&text[..2 + flag.len()], &format!("  {flag}"), "{text}");
            assert!(text[OPTION_COLUMN..].starts_with(desc), "{text}");
        }
        // A continuation aligns to the same column.
        let more = line_text(option_more("x"));
        assert_eq!(&more[..OPTION_COLUMN], " ".repeat(OPTION_COLUMN));
    }

    /// The lowercase law holds on the reference and every door.
    #[test]
    fn the_reference_keeps_the_lowercase_law() {
        let whole = plain_text(None);
        let doors: Vec<String> = crate::cli::HELP_TOPICS
            .iter()
            .map(|topic| plain_text(Some(topic)))
            .collect();
        for form in crate::info::ILLEGAL_FORMS {
            assert!(!whole.contains(form), "the reference spells {form}");
            for door in &doors {
                assert!(!door.contains(form), "a door spells {form}");
            }
        }
    }
}
