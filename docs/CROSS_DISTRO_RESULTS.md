<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# cross-distro results (the witness record)

the matrix. no row exists until a real run on a real host is
recorded; the kernel-witness CI lane (supermassive-kernel-witnesses)
and the owner's hosts own the entries. a fabricated green table
would violate the honesty law - the rows below are the recorded
CI runs, each with its run id and commit.

the netrunner canary note (recorded honestly): the root leg's
arbitration passed 7/7 while its canary row missed - the sim's own
2-second canary window did not catch the stream (the sim's reading
pattern, under investigation as a sim-side issue), while the
witness battery's stream check - a 6-second reader with eight
generated execs - passed 3/3 kernels including the same 5.15 GA
kernel. the stream proof rests on the witness rows.

| distro | kernel | arch | attach | stream | detach | notes |
|---|---|---|---|---|---|---|
| ubuntu:22.04 base (witness micro-VM) | 5.15.0-25-generic (jammy GA) | x86_64 | PASS | PASS (29 event lines) | PASS | the kernel-witnesses lane, 23/23 battery rows, run 51636879597 on 522217b |
| ubuntu:22.04 base (witness micro-VM) | 6.8.0-31-generic (noble GA) | x86_64 | PASS | PASS (29 event lines) | PASS | the kernel-witnesses lane, 23/23 battery rows, run 51636879597 on 522217b |
| ubuntu:22.04 base (witness micro-VM) | 7.4.0-070400-generic (mainline 7.4 GA) | x86_64 | PASS | PASS (29 event lines) | PASS | the kernel-witnesses lane, 23/23 battery rows, run 51636879597 on 522217b - the owner's asked-for kernel |
| ubuntu-22.04 hosted runner | 5.15.0-x-generic (the live root host) | x86_64 | PASS | (canary row miss, see note) | PASS | the netrunner root leg, 7/7 arbitration, run 51634771183 on bb8e01b |

the first real entry will carry: the distro and version, the
exact kernel release, the build lane (which binary), the
attach/stream/detach verdicts, and the loss certificate numbers
from status.

## the loader-side cause is named and fixed (night-masterzen-2)

the night-masterzen-1 record below pinned a live refusal with no
named cause: "the live attach of the aya 0.16-built object refuses
on this kernel... until a loader-side cause is named and fixed."
the cause is now named, from upstream source, and fixed: the eBPF
source built both maps with the plain constructors
(RingBuf::with_byte_size, Array::with_max_entries), which stamp
`PinningType::None` into the ELF map definitions; aya 0.16's loader
only honors `default_map_pin_directory` for maps carrying
`PinningType::ByName` (bpf.rs: None -> MapData::create, no pin), so
no map pin ever landed and attach's verification door refused every
plant on every kernel - the owner's 6.18 host and the 7.0-azure
runner refused for the identical reason. the fix (the `pinned`
constructors) and an aya-obj regression test that reads the shipped
bytes landed in this commit series; the kernel-witness lane above
exists to record the post-fix attach evidence per kernel.

## the hosted-runner attach span (night-masterzen-1, recorded evidence)

- ubuntu-24.04 hosted runner, kernel 7.0.0-1020-azure: doctor 6/6
  green (after the bpffs-verdict fix), root available, BTF present,
  bpffs mountable - but the live attach of the aya 0.16-built object
  refused on this kernel (the refusal's own evidence is captured in
  the netrunner lane's output). CAUSE NAMED AND FIXED above (the
  pinning bug, night-masterzen-2); 7.0-azure moves out of
  named-pending with the witnesses lane's first green record.
- ubuntu-22.04 hosted runner, kernel 5.15.0-x-generic: the netrunner
  root leg runs HERE by design - the live attach proof lands on the
  oldest promised kernel, which is the proof the lane exists for
  (the same pinning bug refused every attach here too; the
  witnesses lane's jammy leg now owns the first post-fix record).

## the kernel-witness lane (night-masterzen-2, the owner's ask)

`.github/workflows/supermassive-kernel-witnesses.yml` boots KVM
micro-VMs per push on the witness span - jammy GA 5.15.0 (at the
floor), noble GA 6.8.0 (above the floor), mainline-7.4 GA (the
newest kernel, the owner's explicit ask) - running the full M0a
battery (doctor, attach, the live event stream, status, the depth
matrix, detach, the refusal family) as root on the booted kernel.
the packer resolved all three kernels live at port time (jammy
5.15.0-XX, noble 6.8.0-XX, mainline 7.4.0-070400); the first green
runs record the table rows above, and until they land the table
stays empty - the lane shipping is not the lane passing.
