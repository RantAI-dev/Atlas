# ADR-0025: How a VM runs: an agent without root, and systemd as the one that starts it

- Status: accepted by merging it. Changes ADR-0004 for VMs on one server, and fills in ADR-0019
- Date: 2026-12-31
- Deciders: owner

## Context

Slice S1 of [Run a VM](../../specs/run-a-vm.md) is the first to start QEMU. ADR-0004 has two parts of our own for
that: `atlas-agent` without root, and `atlas-hostexec`, a program with root that does what the agent may not. It
also has commands with a journal. Before building them we tried what is needed, on a Debian 13 with systemd.

## Decision

**Two programs.** `atlasd` holds the state and serves the API. `atlas-agent` runs VMs on its server and has no root.
VMs belong to neither, so either can stop, crash or be updated while the VMs stay on.

**systemd starts QEMU, not we.** The package installs one unit, `atlas-vm@.service`, and a polkit rule: the agent may
start and stop units with that name and an id, and nothing else. The unit, which only root can change, holds the
confinement: an account of its own for each VM, no network, no capabilities, only `/dev/kvm` and the folder of that VM, and a
filter on system calls, beside QEMU's own filter. So for this there is no program of ours with root.

**The agent is told what should be, not what to do.** It calls `atlasd` and gets the VMs that should be on this server,
each with a generation. It compares that with what systemd and QEMU say, makes up the difference, and reports what it
sees. Doing it twice changes nothing, so a restart half way needs no journal. Three rules:

- No report means Unknown. Nothing is ever taken to be off because nobody said that it is on.
- A VM on the server that `atlasd` did not name is reported and left alone.
- Whatever destroys data will need more than this. The slice that deletes for good (S16) decides what.

The two talk gRPC, as in ADR-0004: on one server over a Unix socket that checks which account calls, and with
certificates on both sides when there is a second server.

**The disk** is a raw file with holes, in a folder for each VM. LVM-thin (ADR-0009) needs root and a disk of its own; it
is decided in *Disks and snapshots*, behind the same interface.

**QEMU** is the 10.0 branch, at least 10.0.16. It is the oldest one that still got a release in December 2026, when
10.1 and 10.2 no longer did, and the one Debian 13 has. How long it goes on is not announced. Until *Install* builds
our own package, development and tests use Debian's.

## New crates and libraries

| Name | Why a folder is not enough |
|---|---|
| `agent` | Another process, with other rights |
| `agent-protocol` | The messages, used by both `atlasd` and `agent` |

`tonic` and `prost` become direct dependencies; `etcd-client` already brings them. `sha-crypt` makes the hash of a
VM's password in the form that Linux reads. `xorriso`, from Debian, writes the small disc that sets a VM up.

## What we measured

By hand, 31 December 2026: a server in a container on a busy machine with 8 threads, QEMU 10.0.13, and a VM
of 2 CPUs and 1 GiB from the Debian 13 image with a disk of 20 GiB. The time is of three runs, the rest of one.

| What | Result |
|---|---|
| From nothing to Running; the target is 15 seconds | 3.9 to 4.3 seconds, nearly all of it copying the disk |
| Inside | The chosen account, the host name and a file system of 20 GiB are there |
| The password | In no log, setting or disk; its hash is in the disc that sets the VM up |
| The agent's account starts another unit, runs a command as root, or reloads systemd | Refused each time |
| Interfaces that the VM's process sees | Only its own `lo` |
| QEMU is killed | systemd knows within a second |

Two things we would have got wrong: `x86-64-v2` is a name that Proxmox added, so *Standard* has to be put together
from `qemu64` and its flags; and with `PrivatePIDs=` systemd 257 says that it may not notice when QEMU ends.

## Consequences

- S1 can come without a network in the VM. The network needs root, and arrives with the VM's address in S3; closing
  it off is S4. A part with root of our own is decided there, if systemd and polkit cannot do it.
- Every VM has a Linux account of its own, which systemd makes when the VM starts (`DynamicUser=`). In the first build
  they shared one, and the review of S1 showed what that allows: whoever breaks out of QEMU reads and writes the disks
  of the other VMs through `/proc/<pid>/root`. The account is named after the VM and may have 31 characters, so on the
  server a VM is called by its id written with 26 digits (0-9a-v).
- The agent writes the arguments of QEMU to a file. In the trial systemd read it as root; in S1 the unit's own shell
  reads it, as the account of the VMs and already confined. The review of S1 has to attack that.
- Tests need systemd and KVM. `scripts/dev-server.sh` will start the same container as in this trial, also in CI.
- Without systemd there is no Atlas. Both ways to install (ADR-0020) have it.

## What we did not choose

- **The agent starts QEMU itself.** Its VMs then live in the agent's own unit, with the agent's rights.
- **`systemd-run`.** An account that may make any unit can make one that runs as root.
- **All of ADR-0004 now.** Grants, certificates and the journal protect against stale commands between servers.
  With one server nothing uses them, and code that nothing uses is not tested by anything.
