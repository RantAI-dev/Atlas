# Brief: Live migration and maintenance

Product map: 27
Depends on: 1, 23, 24

## Problem

A server needs a new part, and twelve divisions would have to agree on an hour in which their VMs may be off.

## What it brings

- Move a VM that is on to another server. The people who use it do not notice.
- Maintenance: Atlas empties a server, says what cannot move and why, and says when it may be switched off.
- Bring the server back, and the VMs too if wanted.

## Not in it

Moving between clusters: feature 35 does it with the VM off. VMs with a GPU: they are shut down, after asking.

## Screens

"Move" on a VM, with the servers that fit and the reason why others do not; "Maintenance" on a server.

```
Maintenance: atlas-2
9 VMs move by themselves           about 6 min
1 VM must be shut down             gpu-train-01 (it holds a GPU)
[ ] Shut it down and start it again afterwards
                                                             [ Empty atlas-2 ]
```

## How it is built

QEMU's own migration, driven over QMP, with TLS between the servers. The disk has copies already, so only memory
moves. The two sides agree with the store on who owns the VM
([ADR-0005](../plan/adr/0005-fencing-before-ha-restart.md)).

## Risks, and what to try first

- **CPUs that differ.** A program that uses what the new server lacks crashes. VMs get a common CPU type for the
  cluster, decided in feature 1 (D23) for this reason.
- A VM that writes memory faster than the network carries it. QEMU slows it down; there is a limit, after which the
  move is given up and nothing has happened.
- The connection is lost at the last moment. Exactly one side may go on; test it at every step.
- Between two versions of QEMU: feature 33 lives from it.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 27.1 | How long a VM may stand still at the end | 300 ms as the goal, for a usual VM on 10 Gbit/s. Measured, not promised, at first | open |
| 27.2 | Who may move a VM | Administrators. A project does not see servers | open |
| 27.3 | Disks without copies | Can move too, with the disk, slowly. In a second step | open |
