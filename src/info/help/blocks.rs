// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The help reference's data blocks (split from help.rs under
//! the size-cap law: a pure move - the pinned strings are byte
//! for byte the ones the tests and the doors carry).

/// One command block of the reference: the synopsis, its description
/// lines, and its examples. `topic` is the door word (`help <topic>`);
/// the default run has none.
pub(crate) struct Block {
    pub(crate) topic: Option<&'static str>,
    pub(crate) synopsis: &'static str,
    pub(crate) lines: &'static [&'static str],
    pub(crate) examples: &'static [(&'static str, &'static str)],
}

pub(crate) const DEFAULT_RUN: Block = Block {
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
        "(exec/fork/exit) after each tick. Needs the oQs-ZADC attached.",
        "Ctrl-C stops (exit 130).",
    ],
    examples: &[
        ("the stat table + cgroup rates, 1s ticks", "zyclanium"),
        ("5s ticks with the exec stream", "zyclanium -v --realtime 5"),
    ],
};

pub(crate) const OQS_ENGINE_BLOCKS: &[Block] = &[
    Block {
        topic: Some("attach"),
        synopsis: "zyclanium attach",
        lines: &[
            "Plant the eBPF oQs-ZADC once, as root. The pins land under",
            "/sys/fs/bpf/zyclanium, owned by the sudo user - every later",
            "read runs unprivileged. Idempotent: a second attach reports",
            "already-attached; a crashed partial pin set is swept and replanted.",
        ],
        examples: &[(
            "plant the oQs-ZADC (once per boot)",
            "sudo zyclanium attach",
        )],
    },
    Block {
        topic: Some("detach"),
        synopsis: "zyclanium detach",
        lines: &[
            "Sweep the oQs-ZADC: every pin under /sys/fs/bpf/zyclanium is",
            "unpinned, the link first - an interrupted detach leaves a",
            "detached oQs-ZADC, never a half-attached one.",
        ],
        examples: &[("leave cleanly", "sudo zyclanium detach")],
    },
    DEFAULT_RUN,
];

pub(crate) const MONITOR_BLOCKS: &[Block] = &[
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
            "holds for it. Needs the oQs-ZADC attached. A pid that is not",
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
            "the path. No root and no oQs-ZADC needed; works in a dormant",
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

pub(crate) const SYSTEM_BLOCKS: &[Block] = &[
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
            "The Update Check report against the GitHub release record:",
            "current, latest, up to date or update available. The fetch",
            "rides the system's curl; refuses as root (retry without sudo);",
            "one exchange per hour, then 'throttled'. An answer that is not",
            "a release exits 1 and names the reason.",
        ],
        examples: &[],
    },
];
