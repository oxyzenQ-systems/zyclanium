<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# zyclanium Commercial License

zyclanium is dual-licensed:

- **AGPL-3.0-only** for open-source use (see [LICENSE](LICENSE)).
- **Commercial License** for proprietary and commercial use (this document).

If your use of zyclanium can satisfy the copyleft obligations of the
AGPL-3.0-only — including releasing your modifications, integrations, and
the corresponding source code to anyone you distribute to — you do not
need to pay anything. The GPL path is complete, free, and first-class;
it is not a trial. The Commercial License exists for the uses GPL
cannot honestly cover: keeping your modifications proprietary,
embedding zyclanium in a closed product, or redistributing it under
different terms.

## The capability a license buys

zyclanium is a read-only resource monitor: kernel-truth process and
cgroup attribution via eBPF, with zero control-plane risk. What the
commercial seat buys is not a feature the AGPL build withholds — it
is the right to run the same binary inside a proprietary fleet,
appliance, or hosted service without the AGPL's source-disclosure
obligations reaching your product. The capability is the license
itself: the monitor is identical under both doors, and it will never
grow a kill switch, a rate limit, or any write-side feature that
would make the paid door a different tool.

---

## 1. Who Needs a Commercial License

You need a Commercial License if any of the following describe your use:

- **Production use at a company** — running zyclanium to shape, limit, or
  monitor traffic on commercial infrastructure, where the AGPL's
  copyleft obligations (open-sourcing your modifications and
  integrations) cannot or will not be met.
- **SaaS offerings** — providing a hosted service whose value depends on
  zyclanium, where you would otherwise be obligated to release your
  service's zyclanium-related source code.
- **Internal business tools** — shipping zyclanium inside a closed
  internal tool, appliance, or image beyond what the AGPL permits
  without disclosure.
- **Redistribution under different terms** — distributing zyclanium (or a
  derivative) under terms other than AGPL-3.0-only.
- **Any use that cannot meet AGPL-3.0 copyleft obligations** — when in
  doubt about whether your use complies, that doubt is the signal to
  either study [LICENSE](LICENSE) carefully or buy the license that
  removes the question.

## 2. Who Does NOT Need One

The following uses are fully covered by AGPL-3.0-only and cost nothing:

- **Personal use** — monitoring your own machines.
- **Hobby projects** — experiments, home labs, self-hosted setups.
- **Non-commercial research** — academic study, benchmarking,
  measurement, and publication of results.
- **Education** — teaching, coursework, and learning.
- **Open-source contributions back to upstream** — forking, fixing,
  extending, and opening PRs against this repository. The
  [trademark policy](TRADEMARK.md) governs the Marks, not this
  license; contribution forks keep the name unchanged and are welcome
  without permission or payment.

## 3. Pricing

Prices are pegged to USD, payable through the owner's payment channel
(see [Payment](#5-payment) below). Tiers are self-declared by the buyer in
good faith — pick the tier that honestly matches your situation; nobody
audits you, but misrepresenting revenue to underpay is a breach of the
license terms.

| Tier                 | Price          | Target                                                        |
| -------------------- | -------------- | ------------------------------------------------------------- |
| Personal             | Free (AGPL-3.0) | Hobby, personal, non-commercial, contributions                |
| Professional         | $1,899/year    | Solo devs, freelancers, revenue < $100K/year                  |
| Business             | $9,999/year    | SMB, revenue $100K – $10M/year                                |
| Enterprise Internal  | $49,999/year   | Enterprise (>$10M/year), unlimited nodes, internal use only, NO redistribution |
| OEM / Redistribution | $99,999/year (annual) OR $169,999 one-time + $34,000/year maintenance (perpetual) | Embedding or reselling in a shipped product; redistribution rights |

### Why zyclanium starts at $1,899, not $99.

zyclanium is not a hobbyist tool. It ships honest verification
documents (safety analysis, kernel compatibility, claims
verification — every claim traceable to a command you can run),
a pure eBPF read-only core with a daemonless attach/detach
lifecycle, and a real CI leg on Ubuntu Server — and every claim in
it is verifiable per byte. Its commercial buyer is an SRE, a fleet
operator, or a capacity planner whose incident response value pays
off the Professional license in one shift, not a hobbyist whose
commercial use is small and personal —
the Personal tier (Free, AGPL-3.0) already covers hobby, learning,
and open-source contributions completely. The Professional tier
($1,899/year) is the entry point for commercial use, carrying the
same target the $99 Individual tier served (solo devs, freelancers,
revenue under $100K/year).

The anchor matches the owner's forensic tool
[zejtron](https://github.com/oxyzenQ-systems/zejtron), whose entry paid
tier is Professional at $1,899/year: the two tools are the same
rigour class — audit trails, measured claims, frozen contracts —
and they price it identically. The $99 Individual tier is retired
as of this revision, the revision that made zyclanium's claims
auditable per byte.

The standing grandfather pattern covers the retirement: any
Individual-tier customer who bought before this revision is
grandfathered at $99 for the term they bought — no existing
customer pays more than they agreed to. A buyer who needs the
capability without a commercial license still has the AGPL-3.0
path — read the source, learn from it, contribute back.

**OEM pricing note:** the OEM tier offers two equivalent paths —
annual ($99,999/year) for buyers who prefer opex, and perpetual
($169,999 one-time + $34,000/year maintenance; the one-time fee
includes year 1's maintenance) for buyers who prefer capex and
want to cap long-term risk. Total cost comparison over multi-year
horizons (annual figures undiscounted):

- 1 year: annual = $99,999; perpetual = $203,999
- 3 years: annual = $299,997; perpetual = $271,999
- 5 years: annual = $499,995; perpetual = $339,999
- 10 years: annual = $999,990; perpetual = $509,999

The perpetual path becomes the cheaper door from year 3 onward and
stays cheaper from there; the two paths are not stackable.

Notes:

- **Revenue thresholds** refer to your total annual revenue (company or
  individual, whichever applies), not your zyclanium-specific revenue.
- **Multi-year discount** (owner discretion): 20% off a 2-year term,
  30% off a 3-year term. The OEM perpetual path is a single payment
  plus maintenance — the discount does not stack on it.
- **2026-12-24 price move** (night-masterzen-1, current revision,
  effective from the first release tag after that date): the OEM
  tier aligns with the owner's forensic tool zejtron — the two
  tools are the same rigour class and price identically — so OEM
  annual lands at $99,999/year and the perpetual path at $169,999
  one-time + $34,000/year maintenance. The Enterprise Node bridge
  tier ($2,499/node/year) is retired; its buyers are grandfathered
  at their purchased price for their purchased term, and Enterprise
  Internal remains the enterprise door. Grandfathering unchanged:
  buyers who paid before the move keep the price they paid, for
  the term they bought.
- **2026-11-10 price move** (night-price-1,
  effective from the first release tag after that date): the $99
  Individual tier is retired; the entry paid tier is Professional
  at $1,899/year, matching the owner's forensic tool zejtron.
  Existing Individual-tier customers are grandfathered at $99 for
  the term they bought. All other tiers unchanged. Grandfathering
  unchanged: buyers who paid before the move keep the price they
  paid, for the term they bought.
- **2026-10-30 price move** (effective from the
  first release tag after that date): OEM annual $110,199 →
  $149,999/year (+36%); the OEM perpetual path added at $249,999
  one-time + 20%/year maintenance; the Enterprise Node bridge tier
  added at $2,499/node/year (min 5, max 19 nodes). Enterprise
  Internal unchanged at $49,999. Business and Individual unchanged.
  Grandfathering unchanged: buyers who paid before the move keep
  the price they paid, for the term they bought.
- **OEM grandfathering**: existing OEM-tier customers at
  $110,199/year keep their purchased price for their purchased
  term. New OEM licenses follow the current table. Existing
  Business-tier grandfathering ($5,199) stands unchanged.
- **2026-10-10 price move** (NIGHT-dinner-31, effective from the
  first release tag after that date): Business $2,199 →
  $5,199/year, Company $20,199 → $110,199/year; Individual holds
  at $99/year. The rationale is the owner's, unchanged and
  compounding: zyclanium's value increases
  year by year, and the business end of the ladder keeps climbing
  with it. Grandfathering unchanged: buyers who paid before the
  move keep the price they paid, for the term they bought.
- **2026-09-30 price move** (NIGHT-dinner-25, effective from the
  first release tag after that date): Business $1,990 →
  $2,199/year, Company $14,990 → $20,199/year; Individual holds
  at $99/year. The rationale is the owner's, not the
  comparables': zyclanium's value
  increases year by year — the price follows the value, and the
  business end of the ladder will keep rising as the work
  compounds. Grandfathering unchanged: buyers who paid before
  the move keep the price they paid, for the term they bought.
- **2026-09-28 price move** (effective from the first release tag
  after that date): Business $1,000 → $1,990/year, Company
  $9,900 → $14,990/year; Individual holds at $99/year. Buyers who
  paid before the move are grandfathered — the price you paid
  stands for the term you bought. Rationale record:
  [docs/research/NIGHT_DINNER_14_PRICING_RESEARCH.md](docs/research/NIGHT_DINNER_14_PRICING_RESEARCH.md)
  (section 7: the owner's executed decision).
- **Redistribution rights** are granted at the OEM / Redistribution
  tier only. Trademark licensing is separate — see
  [TRADEMARK.md](TRADEMARK.md).
- No free tier above Personal is granted without explicit owner
  approval.

### What You're Actually Licensing

Companies that buy the Enterprise Internal or OEM / Redistribution
tiers are not just getting a monitor binary. They are licensing
the **read-only observation core** — the oxyzenQ-77ADC engine
(Adaptive Dynamic Curiosity) and the discipline around it —
summarized by the patterns below:

1. **The daemonless lifecycle** — pinned bpf_links and maps keep
   the tap alive with zero resident userspace; attach plants,
   detach sweeps, nothing lingers.
2. **The cgroup attribution spine** — every event carries its
   cgroup identity from the kernel, never guessed in userspace.
3. **The loss certificate** — when the kernel must drop, the drop
   is counted and reported; the monitor never silently lies by
   omission.
4. **The adaptive sizing law** — map fan-out derives from the host
   (nproc-driven, memory-capped), so scale changes resolution, not
   correctness.
5. **The read-only contract** — no write-side helper ever loads;
   the monitor cannot disrupt what it watches, by construction.
6. **The honest-refusal CLI** — surfaces that do not exist yet say
   so and exit non-zero; nothing silently no-ops.

**Enterprise Internal** licenses these patterns for internal use
only. **OEM / Redistribution** licenses them for embedding in a
shipped product. For a redistribution license, the OEM tier is the
entry price; contact <oxyzenQ@proton.me> for the agreement.

### Why "just a top clone" is the wrong comparison

A buyer who sees `zyclanium` and thinks "just another top" is
comparing the wrong thing. That one line hides the **observation
core**: kernel-truth attribution via the sched tracepoint family,
cgroup identity from the kernel (never a /proc race), ringbuf
streaming with a loss certificate, adaptive map sizing, the
vision-tree renderer (M0b), and a read-only contract enforced by
what the program never loads — each probe pinned by rootless unit
tests, each claim traceable to a command you can run.

Building this yourself means:

- **Months** of senior kernel engineer time to reach the same
  attribution quality (an estimate from the R&D shape, not a
  measurement).
- **High risk of kernel-side bugs** — eBPF is a discipline, not a
  feature.
- **The verification discipline** (claims verification, release
  parity, kernel floor) that takes the longest to get right.

zyclanium licenses the core and the production discipline around
it at a fraction of what an enterprise would spend to rebuild it
with the same rigor.

The simplicity of the CLI **is the product**, not a discount. You
attach once, you watch, you detach. Nothing resident, nothing
writing, nothing lying.

— *the honest framing: if you only need a glance at load averages,
keep using top. If you need kernel-truth process and cgroup
attribution on a fleet — without a daemon, without a config file,
and without a single control-plane syscall — you are licensing
zyclanium's patterns, not a top clone.*

### Why the Ladder Splits at Enterprise

The Company tier split into two because the two buyers it used to
bundle have different economics:

- **Enterprise Internal** ($49,999/year): a $50M–$10B company that
  runs zyclanium on its own infrastructure (servers, containers,
  multi-tenant SaaS internal to the company). No redistribution.
  Priced against the enterprise IT budget for observability/compliance
  tooling, not against the cost of replicating the observation core
  in-house (an order-of-magnitude estimate, not a formal ledger
  entry).

- **OEM / Redistribution** ($99,999/year annual, or the perpetual
  path at $169,999 one-time + $34,000/year maintenance): a company that
  embeds the architectural patterns (daemonless pinned lifecycle,
  cgroup attribution spine, loss certificate, adaptive sizing,
  read-only contract) in a product it ships or sells. Priced
  against the value of the embedded patterns in a commercial product,
  not against the binary license.

Both tiers are self-declared in good faith. If your case sits at the
boundary, contact <oxyzenQ@proton.me> — the pricing philosophy
favors honest conversations over silent mis-tier.

### Business tier note

The Business tier moved from $5,199 to $9,999 effective
2026-10-27. Pre-existing Business licenses are grandfathered at
$5,199 for the term they bought; renewals and new licenses are
$9,999.

### Unauthorized Use

zyclanium's code is open to read, learn from, and build on — under
AGPL-3.0-only's honest terms, or under a paid Commercial License.
What is NOT open is taking it: stealing the code, forking it
illegally, stripping or ignoring the license, or shipping it
inside a closed-source commercial product — whether done by a
company or by an individual — without contacting the owner
(rezky_nightky / oxyzenQ,
[oxyzenQ@proton.me](mailto:oxyzenQ@proton.me)) and paying
for the license first. It is theft — not a gray area, not a
loophole, not a clever business move: the theft of one person's
years of work, a breach of AGPL-3.0-only and of this Commercial
License. If closed source is what you need, the commercial
tiers exist precisely for that; buy the one that matches your
use. If you cannot or will not pay, the AGPL path is complete and
free — open-source what you build. There is no third path that
leaves you clean.

## 4. What Each Tier Grants

Every paid tier grants, for the license term:

- **Use without GPL copyleft** — the right to use, modify, and integrate
  zyclanium in your products and infrastructure without the obligation to
  open-source your modifications.
- **Priority support** — your licensing and integration questions are
  answered ahead of the free queue.
- **Internal modification rights** — private forks and patches for your
  own use, with no disclosure requirement.

The **OEM / Redistribution** tier additionally grants:

- **Redistribution rights** — the right to distribute zyclanium (or your
  derivative of it) as part of your own offering, under your own terms,
  to your customers. This is the only tier that carries it.
- Rebranding and redistribution of the Marks still requires separate
  trademark permission — see [TRADEMARK.md](TRADEMARK.md).

## 5. Payment

Payment is USD-pegged and runs through the owner's single payment
channel: [Open Collective](https://opencollective.com/oxyzenQ-systems)
carries the USD tier price at
purchase time, and the licensing inquiry to
[oxyzenQ@proton.me](mailto:oxyzenQ@proton.me) names the tier and term
that the payment covers.

There is **no public crypto payment address**. A crypto receive address
previously listed in this file and in the README was the wrong hot
wallet, set up by mistake; the owner has deleted that wallet entirely —
the keys are gone, the wallet is gone, it has zero owner.

**Never send money to any crypto address found in an old copy, mirror,
screenshot, or fork of this project**, however small the amount:
nothing sent there can be recovered and nobody receives it. If you
specifically want to pay (or donate) in cryptocurrency, say so in the
licensing inquiry — a payment path is arranged directly with the owner
for that conversation, never published in this repository.

## 6. Verification Process

1. **Send a licensing inquiry** to [oxyzenQ@proton.me](mailto:oxyzenQ@proton.me)
   (or open a GitHub issue in the project repository at
   [oxyzenQ-systems/zyclanium](https://github.com/oxyzenQ-systems/zyclanium/issues))
   naming your chosen tier and term.
2. **Pay** the USD-pegged amount through the channel agreed in the
   inquiry thread (Open Collective by default; crypto only by direct
   arrangement with the owner — never a published address).
3. **Reply to the inquiry thread** with the payment reference (the
   Open Collective receipt, or the transfer reference of an arranged
   channel).
4. **Owner verifies the payment** — amount, reference, and tier.
5. **License PDF issued within 48 hours** of verification, sent to
   your inquiry email.

The license PDF names the licensee, the tier, the term, and the grant
scope. Keep it; it is the proof of your commercial rights.

## 7. Contact

- **Licensing email**: [oxyzenQ@proton.me](mailto:oxyzenQ@proton.me)
- **GitHub**: [@oxyzenQ-systems](https://github.com/oxyzenQ-systems)

For frequently asked questions, see
[docs/LICENSING_FAQ.md](docs/LICENSING_FAQ.md). For trademark matters,
see [TRADEMARK.md](TRADEMARK.md) — commercial licensing and trademark
licensing are separate.

<!-- ZYCLANIUM-DISCLAIMER -->
<!--
  Documentation Disclaimer — read before relying on any data point.

  This document may contain stale data, hardcoded counts, or outdated
  file paths and symbol names. Maintainers update source code but may
  forget to sync every doc — perfect sync across every .md file is a
  known maintenance burden with diminishing returns.

  Source code (`src/**/*.rs`, `ebpf/src/**/*.rs`) is the single source of
  truth. Always cross-check against the actual source files before
  relying on any specific number (target count, LOC, rate bound),
  file path, function name, or config key.

  If you find a discrepancy, please open a PR — the doc is wrong, not
  the source.
-->
