<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# cross-distro results (empty and honest)

the matrix. no row exists until a real run on a real host is
recorded; the supermassive CI lane (pending) and the owner's
hosts own the entries. a fabricated green table would violate the
honesty law, so this file ships empty on purpose.

| distro | kernel | arch | attach | stream | detach | notes |
|---|---|---|---|---|---|---|
| (none yet) | | | | | | |

the first real entry will carry: the distro and version, the
exact kernel release, the build lane (which binary), the
attach/stream/detach verdicts, and the loss certificate numbers
from status.

## the hosted-runner attach span (night-masterzen-1, recorded evidence)

- ubuntu-24.04 hosted runner, kernel 7.0.0-1020-azure: doctor 6/6
  green (after the bpffs-verdict fix), root available, BTF present,
  bpffs mountable - but the live attach of the aya 0.16-built object
  refuses on this kernel. The refusal's own evidence is captured in
  the netrunner lane's output from this commit forward. Until a
  loader-side cause is named and fixed, the attach span is recorded
  as: 5.15 (the floor, via the 22.04 runner leg) through the tested
  6.x span; 7.0-azure is named-pending, never green-washed.
- ubuntu-22.04 hosted runner, kernel 5.15.0-x-generic: the netrunner
  root leg runs HERE by design - the live attach proof lands on the
  oldest promised kernel, which is the proof the lane exists for.
