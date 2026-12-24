<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# claims verification

every capability claim and the command that proves it. if a claim
is not in this table, it is not a claim. if a row says pending,
the capability does not exist yet and the binary says so.

## verified (a real command proves each row)

| claim | the proof command | where it was proven |
|---|---|---|
| the eBPF object builds from pure Rust | `cargo build` (nested bpfel cross-build) | sandbox + CI |
| the object parses under aya-obj with 1 program + 2 maps | `cargo test --test integration` (embedded_object tests) | sandbox + CI |
| the object is ELF64 BPF little-endian | same test (magic/class/machine pinned) | sandbox + CI |
| the CLI parses the full M0a surface | `cargo test` (19 parser tests) | sandbox + CI |
| range enforcement (realtime 1..30, depth 1..6) | `zyclanium --realtime 0` -> exit 2 | sandbox, live |
| theme names validated against the locked sets | `zyclanium --theme-colors nope status` -> exit 2 | sandbox, live |
| honest refusal: show-process/show-cgroup/list | `zyclanium show-process 1` -> exit 1, refusal text | sandbox, live |
| honest refusal: --check-update | `zyclanium --check-update` -> exit 1 | sandbox, live |
| doctor names kernel floor violations | `zyclanium doctor` on a 5.10 host -> FAIL, exit 1 | sandbox, live |
| status reports detached honestly | `zyclanium status` -> "detached", exit 0 | sandbox, live |
| --print-json emits valid JSON (doctor/status/sig) | `zyclanium --print-json doctor` | jq-parsable | sandbox, live |
| --reset-terminal: the 5-layer recovery answers standalone | `zyclanium --reset-terminal` -> exit 0, both ANSI layers on stdout, no fall-through | sandbox, live + integration test |
| dormant lane refuses eBPF commands | `cargo build --no-default-features` + run | sandbox + CI |
| lowercase law in renders | -V/--help output greps (test: version_report_never_capitalizes_the_name) | sandbox + CI |
| both lanes clippy -D warnings clean | `cargo clippy --all-targets --all-features/-no-default-features` | sandbox + CI |
| CI workflows parse as valid YAML | `scripts/gate-keepers.sh` (yaml gate) | sandbox + CI |

## pending (design exists, capability does not; the binary refuses honestly)

| surface | status |
|---|---|
| live attach on a 5.15+ host | blocked in this sandbox (kernel 5.10, no root, no bpffs); the supermassive CI lane or the owner's host owns the first live proof |
| the vision-tree TUI (themes render, arrows, t, q) | M0b |
| show-process / show-cgroup / list-available-cgroups | M0b |
| --check-update network fetch | later milestone |
| the depth-matrix signature ladder (sig) | later milestone |
| multi-kernel KVM supermassive matrix | named pending; CROSS_DISTRO_RESULTS.md stays empty until real runs |
| reproducible-build byte-identity proof pack | later milestone (VERIFY_RELEASE.md carries the seed) |
| crates.io publication | owner-owned, after ~10 commits, not yet |

## explicitly not claimed

- "handles 100M cores / trillions of events": this is the design
  GOAL of the adaptive engine (no hardcoded limit, memory-bounded,
  honest resolution reporting). no machine of that size exists to
  test on; no performance claim is made beyond what the table
  above proves.
- any benchmark number: none has been measured; none is quoted.
