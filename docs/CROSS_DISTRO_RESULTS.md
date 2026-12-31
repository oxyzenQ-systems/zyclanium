<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# cross-distro results (the witness record)

the matrix. no row exists until a real run on a real host is
recorded; the kernel-witness CI lane (supermassive-kernel-witnesses)
and the owner's hosts own the entries. a fabricated green table
would violate the honesty law - the rows below are the recorded
CI runs, each with its run id and commit.

the netrunner canary note (closed, and both sides recorded): the
root leg's arbitration read PASS (7 checks) run after run while its
canary row FAILed - two sim defects, found and closed in
night-cybermaster-17. the reader invoked `zyclanium run`, a command
the grammar never had (exit 2, an empty capture), and the row's
FAIL was counted inside a subshell the arbitration never saw, so a
red row rode a green verdict. the reader is now the `-v` default
run (the exec lines follow each 1s tick; an 8s bounded reader, a
1s head start, a 3s tail) and the note lands in the arbitration's
own shell. the last pre-fix run is the recorded defect: run
52927194539 on e9b139d, the row FAIL and the verdict PASS (7 checks);
the first post-fix run is the recorded close: run 52929431016 on
4af2695, the canary row PASS and NETRUNNER-M0A: PASS (8 checks).
the root leg has since grown two block rows (one dd through the
block layer: the stream's block_io line and the status certificate);
their first run is recorded in the 6.8.0-1077-azure row below - the
block lane's live-I/O direction is claimed on that kernel and only
there; the witness guests have no block device.

| distro | kernel | arch | attach | stream | detach | notes |
|---|---|---|---|---|---|---|
| ubuntu:22.04 base (witness micro-VM) | 5.15.0-25-generic (jammy GA) | x86_64 | PASS | PASS (31 event lines) | PASS | the kernel-witnesses lane, 52/52 battery rows, run 52929431005 on 4af2695 (the first green record: 23 rows, run 51636879597 on 522217b); the guest has no block device, so its two block rows pass by the honest verdict |
| ubuntu:22.04 base (witness micro-VM) | 6.8.0-31-generic (noble GA) | x86_64 | PASS | PASS (31 event lines) | PASS | the kernel-witnesses lane, 52/52 battery rows, run 52929431005 on 4af2695; the guest has no block device, so its two block rows pass by the honest verdict |
| ubuntu:22.04 base (witness micro-VM) | 7.4.0-070400-generic (mainline 7.4 GA) | x86_64 | PASS | PASS (31 event lines) | PASS | the kernel-witnesses lane, 52/52 battery rows, run 52929431005 on 4af2695 - the owner's asked-for kernel; the guest has no block device, so its two block rows pass by the honest verdict |
| ubuntu-22.04 hosted runner | 6.8.0-1077-azure | x86_64 | PASS | PASS (the canary's exec in the -v stream; the block_io line non-zero under a dd) | PASS | the netrunner root leg, 10/10 rows incl. both block rows on the runner's real block device, run 52931334776 on 8a94501 - the 2026-12-31 runner image's kernel (the 8-row record before the block rows: run 52929431016 on 4af2695) |
| ubuntu-22.04 hosted runner | 5.15.0-x-generic | x86_64 | PASS | (the canary row FAILed - the sim's own defect, closed; see the note) | PASS | the netrunner root leg when the lane landed: 7/7 arbitration, run 51634771183 on bb8e01b |

Each recorded entry names the distro, exact kernel release,
attach/stream/detach verdicts, and the CI run that produced it.
Future entries should preserve that same evidence in the notes.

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

## the hosted-runner span (recorded evidence)

- ubuntu-22.04 hosted runner: the netrunner root leg runs here. it
  attached live on the 5.15.0-x-generic kernel when the lane landed
  (the pinning bug refused it too, until the night-masterzen-2 fix);
  the 2026-12-31 image carries 6.8.0-1077-azure and the leg's 10
  rows are green there, the two block rows against the runner's
  real block device (run 52931334776 on 8a94501). the kernel under a
  runner label is the runner's to move - every run prints its own
  (`netrunner: binary ..., kernel $(uname -r)`), and no floor is
  claimed from this leg: the 5.15 floor's live record is the
  witnesses lane's jammy row.
- ubuntu-24.04 hosted runner, kernel 7.0.0-1020-azure: the netrunner
  non-root leg - attach refuses by name (exit 1), the detached
  evidence answers, 6/6 rows (run 52929431016 on 4af2695), and the
  supermassive M0a harness runs rootless here (6/6 green, run
  52929430864 on 4af2695). doctor 6/6 green (after the bpffs-verdict
  fix), root available, BTF present, bpffs mountable. a live attach
  on this kernel is not a recorded row: the pinning bug refused it
  in the night-masterzen-1 record, and the root leg has not run on
  this label since the fix.

## the kernel-witness lane (night-masterzen-2, the owner's ask)

`.github/workflows/supermassive-kernel-witnesses.yml` boots KVM
micro-VMs per push on the witness span - jammy GA 5.15.0 (at the
floor), noble GA 6.8.0 (above the floor), mainline-7.4 GA (the
newest kernel, the owner's explicit ask) - running the full witness
battery (doctor, attach, the live event stream, status, the depth
matrix, detach, the refusal family) as root on the booted kernel.
the packer resolved all three kernels live at port time (jammy
5.15.0-XX, noble 6.8.0-XX, mainline 7.4.0-070400). Their green
witness runs are recorded in the table above; future kernel rows
still require their own witnessed runs.
