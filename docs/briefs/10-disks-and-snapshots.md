# Brief: Disks and snapshots

Product map: 10
Depends on: 1, 4

## Problem

A disk that is full stops an application, and an update that goes wrong cannot be taken back. Both are daily work on
the platforms that companies come from.

## What it brings

- Add a second disk, make one bigger, take one off, give it to another VM; also while the VM is on.
- Snapshots by hand or on a schedule with a number to keep; go back to one, or make a new disk from it.
- Limits on the speed of a disk. Put an ISO in a VM that exists, and choose what starts first.

## Not in it

A copy on other hardware: that is a backup, feature 15, and the page says so. Snapshots with the memory (later).
Moving a disk to other storage: features 16 and 24.

## Screens

"Disks" on the page of a VM; all disks of a project, also those that no VM uses; snapshots as a line in time.

```
Disks of web-01                                                   [ Add disk ]
system   20 GiB   11 used      snapshots 3     [ Make bigger ]
data    500 GiB   312 used     daily, keep 7   [ Take off ]
A snapshot is on the same disk. It is no backup.
```

## How it is built

Slice S1 keeps a disk as a file. LVM-thin ([ADR-0009](../plan/adr/0009-storage-tiers-and-explicit-promotion.md)) makes
snapshots cheap but needs root and a disk of its own, so this feature decides which it is, behind the interface that
exists. Changes while a VM is on go over QMP. Detail: [05](../plan/05-storage.md) §2 and §8.

## Risks, and what to try first

- **Files or LVM-thin** decides much of storage. Compare both first: speed, a snapshot under load, a full disk, a
  power cut.
- A thin pool that is full can damage every VM on it. Atlas never promises more than there is, and tests it full.
- Making a disk bigger does not make the file system in it bigger. Images from Atlas do it at the next start; for the
  rest the page says what to do.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 10.1 | May disks promise more than there is | No, as in D6 of feature 1. An administrator cannot switch it on either | open |
| 10.2 | Going back to a snapshot | Only when the VM is off, and Atlas first makes a snapshot of now | open |
| 10.3 | A disk that is taken off and deleted | Can be recovered for 7 days, like a VM | open |
