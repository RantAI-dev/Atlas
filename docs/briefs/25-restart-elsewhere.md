# Brief: Restart elsewhere

Product map: 25
Depends on: 23, 24

## Problem

A server dies at night. Its VMs have to be back before anybody wakes up, and never may one run twice: two of them
writing to one disk destroy it.

## What it brings

- VMs of a dead server start on others, the important ones first.
- Before that, Atlas makes sure that the server is off, through its management port.
- Room kept free for it, and a warning when the rest of the cluster could not carry a failure.
- When it cannot be sure: the reason, and a way for a person to say "it is off, I looked".

## Not in it

VMs that go on without a break. What was in memory is lost; a VM starts as after a power cut. VMs with a GPU or a disk
without copies stay down, and the console says so beforehand.

## Screens

"If a server dies" for the cluster; the test of each management port; priority of a VM; the course of a real failure.

```
atlas-2 does not answer since 02:14:07
✓ Turned off through its management port      02:14:41
✓ 11 of 12 VMs run on other servers           02:16:20
✕ gpu-train-01 needs the GPU in atlas-2                        [ Details ]
```

## How it is built

[ADR-0005](../plan/adr/0005-fencing-before-ha-restart.md): that a server does not answer is no proof that it is off.
It is turned off over Redfish or IPMI, and that is read back; only then the VM belongs to another server. The disks may
be on any storage that keeps copies: feature 24, or the pair of feature 26. Detail:
[02](../plan/02-architecture.md) §7.1.

## Risks, and what to try first

- The management port hangs on the same power as the server. Then nobody can prove anything and a person must look.
- A fault in a switch looks like the death of many servers. Atlas acts on one at a time and stops when most are gone.
- Each kind of management port behaves differently. Try three makes before the design.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 25.1 | Servers without a management port | No automatic restart. A watchdog in the server alone is not accepted as proof | yes, 31 December 2026 |
| 25.2 | Proof through the storage instead: the server is locked out of it | Later and off at first, for VMs whose disks and networks all allow it | open |
| 25.3 | Which VMs come back | All that can, unless switched off for one | open |
| 25.4 | How long a server may be silent | 30 seconds before Atlas turns it off. Measure it against false alarms | open |
