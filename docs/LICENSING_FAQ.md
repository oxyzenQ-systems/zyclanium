<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# zyclanium licensing FAQ

The questions the [COMMERCIAL_LICENSE.md](../COMMERCIAL_LICENSE.md)
contract answers in one place. Nothing here adds or removes a term;
it explains the ones that exist.

## Can I use this at my company for free?

Yes, if you can satisfy AGPL-3.0-only - including releasing your
modifications, integrations, and the corresponding source code to
anyone you distribute to. The GPL path is complete, free, and
first-class; it is not a trial and there is no feature gate inside
the binary. The Commercial License exists only for the uses GPL
cannot honestly cover: keeping modifications proprietary, embedding
zyclanium in a closed product, or redistributing it under different
terms.

## Which tier do I need?

The tiers are self-declared by the buyer in good faith (see the
full table and terms in
[COMMERCIAL_LICENSE.md](../COMMERCIAL_LICENSE.md)):

| Tier | Price | For |
|---|---|---|
| Professional | $1,899/year | solo devs, freelancers, revenue < $100K/year |
| Business | $9,999/year | SMB, revenue $100K-$10M/year |
| Enterprise Internal | $49,999/year | enterprise (>$10M/year), unlimited nodes, internal use only, no redistribution |
| OEM / Redistribution | $99,999/year annual, or $169,999 one-time + $34,000/year maintenance | embedding or reselling in a shipped product |

The $99 Individual tier is retired (the 2026 repricing); buyers who
purchased it remain grandfathered at $99 for the term they bought.

## Why does zyclanium start at $1,899, not $99?

Because the tool is infrastructure, not a widget: a kernel-truth
monitor an operator can run on production hosts without a runbook
paragraph about what it might do. The entry tier carries the same
audience the $99 tier served. The reasoning lives in the license
document's own pricing section.

## Is Enterprise Internal really "unlimited nodes"?

Unlimited internal nodes, yes - and no redistribution. The moment
the product ships outside your organization (an appliance, a hosted
service that is not fully internal, a bundled agent), that is the
OEM tier, because that is what the OEM tier exists to license.

## Can I mix annual and perpetual across different products?

The perpetual option (one-time + maintenance) is an OEM-tier
shape; annual tiers renew on their own clock. The terms are per
license, not per fleet - the license document is the contract.

## Do contributors need to sign anything?

Not a separate document. Contributing rides on the
[CLA.md](../CLA.md) terms, accepted the DCO way: the
`Signed-off-by:` trailer every commit carries, plus `I have read
the CLA and I agree` on the pull request. A CI gate holds it. Your
contribution is yours until the CLA's grant does its work - the
full terms and exemptions live in the CLA.

## Do I need a license for hobby use?

No. AGPL-3.0-only covers personal, educational, and open-source
use completely. If you are not distributing a closed product built
on zyclanium, you are not the Commercial License's audience.

## Can I rebrand and sell it?

Not under AGPL. Selling a rebranded, closed build is exactly the
OEM / Redistribution tier - that is what it prices. Selling an
AGPL-compliant open build (source open, license intact) is the GPL
path and needs no commercial license.

## What if I just take it - fork it, close the source, and sell it?

AGPL-3.0-only is enforceable copyright law, the commit-signature
chain (`zyclanium sig`, [VERIFY_RELEASE.md](VERIFY_RELEASE.md))
makes the true origin of any artifact checkable, and the masked
identity layers make a quiet rebrand refuse by name. The honest
answer: buy the tier your use actually is.

## How do I pay?

Through the owner's payment channel named in
[COMMERCIAL_LICENSE.md](../COMMERCIAL_LICENSE.md) - prices are
pegged to USD.

## More questions?

Email [oxyzenQ@proton.me](mailto:oxyzenQ@proton.me) or open an
issue on [GitHub](https://github.com/oxyzenQ-systems/zyclanium).
