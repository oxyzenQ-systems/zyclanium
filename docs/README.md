<!-- SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# zyclanium docs - the master index

zyclanium's papers. read in this order for the full picture:

| document | what it holds |
|---|---|
| [RULES.md](RULES.md) | the laws: the template skeleton (tree layout, size caps, toolchain pin, tell once, test discipline) over zyclanium's never-be, lowercase, diet, commit, honesty, platform laws |
| [BRANDING.md](BRANDING.md) | the brand contract: the #A855F7 law, the semantic color tiers, the 8 palettes and 5 frameworks, the lowercase law, the logo |
| [DEPENDENCY_AUDIT.md](DEPENDENCY_AUDIT.md) | the skinny-diet audit: every direct dependency's justification, the ban enforcement, the accepted risks |
| [PHILOSOPHY.md](PHILOSOPHY.md) | boring and serious; why every refusal is a feature |
| [ARCHITECTURE.md](ARCHITECTURE.md) | oQs-ZADC: the eBPF chain, probe family, interactive render stack, and adaptive sizing |
| [USAGE.md](USAGE.md) | every command and flag, exit codes, examples |
| [KERNEL_COMPATIBILITY.md](KERNEL_COMPATIBILITY.md) | the 5.15 floor and why; per-feature kernel needs |
| [SAFETY_ANALYSIS.md](SAFETY_ANALYSIS.md) | the read-only proof: what the program never calls |
| [CLAIMS_VERIFICATION.md](CLAIMS_VERIFICATION.md) | every claim and its proof command; the product status ledger |
| [VERIFY_RELEASE.md](VERIFY_RELEASE.md) | how to verify a release: the package lane's own proof + the verifier's recipe |
| [CROSS_DISTRO_RESULTS.md](CROSS_DISTRO_RESULTS.md) | the recorded runs: the KVM witnesses across three kernel generations and the hosted runner's kernels, each with its run id |
| [FAQ.md](FAQ.md) | the questions a first-time user asks: root, kernels, read-only, no GPU, no serde, colors, verifying |
| [LICENSING_FAQ.md](LICENSING_FAQ.md) | the licensing questions: the AGPL path, the tiers, the CLA terms, the payment |
| [MAINTENANCE.md](MAINTENANCE.md) | the owner's playbook: the two build lanes, the gates and the two-minute cap, the manifest and prebuilt rituals, the wake-up checklist |
| [PROOFS.md](PROOFS.md) | the decidable instruments: the proptest exhaustion lane over the pure law cores, the same-bytes wirings, the SKIP verdicts |

the audits/ directory carries real audit records only - empty is
honest, fabricated is not.

the root's policy papers - [TRADEMARK.md](../TRADEMARK.md) for the
Marks, [COMMERCIAL_LICENSE.md](../COMMERCIAL_LICENSE.md) for the
tiers, [PUBLICATION_POLICY.md](../PUBLICATION_POLICY.md) for the
channels and the declined-by-design list - complete the map.

## the standing disclaimer rule - capture assets

A screenshot of the rendered TUI is capture-dependent: terminal
geometry, theme choices, the live cgroup population, the host's
own gauges. No capture is the product's proof - the text contract
(USAGE.md's sample blocks and the pinned test family) is the
source of truth, and the same rule the ZYCLANIUM-DISCLAIMER
marker holds over the docs holds over captures. Every capture
asset under assets/ carries its provenance in two places: the
comment where it renders (the README's Demo) names the capture
session and its era, and assets/signature-assets.md names how the
bytes were produced. A capture is superseded by the next capture
session; its checksums (the three signature sums and the
IP-EVIDENCE manifest) move with every refresh. The recipe lives
in assets/tools.md.
