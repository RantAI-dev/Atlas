# Brief: Storage on several servers

Product map: 24
Depends on: 10, 16, 19, 23

## Problem

A disk that is in one server dies with it. As long as that is so, a cluster is several single servers in one console.

## What it brings

- Disks of VMs with copies on several servers. Losing a disk or a server loses no data.
- Choose for each disk whether it has copies; turn an existing disk into one with copies.
- Move a disk between storages while the VM is on.
- Shares and buckets with copies. See how healthy the copies are, and what a failure now would mean.

## Not in it

Two servers with a witness: feature 26 has its own storage. Copies to another site: feature 36.

## Screens

Storage of the cluster: disks, copies, what is being repaired; "Replace a disk" step by step; "Copies" at each disk.

```
Storage                     3 copies of everything · 41 of 96 TiB used
Repairing                   atlas-3, disk 2 died 14 min ago · 62% · about 9 min
One more server may fail    after the repair
Room for a repair           yes, until 72 TiB
```

## How it is built

Ceph from three servers on, set up by Atlas and not by the administrator ([05](../plan/05-storage.md) §3,
[ADR-0009](../plan/adr/0009-storage-tiers-and-explicit-promotion.md)). QEMU copies a disk while the VM is on;
Atlas compares both, records the change-over and keeps the old one for 7 days (05 §5).

## Risks, and what to try first

- **Running Ceph for somebody is the hardest promise in the plan.** Build a cluster of three from old machines first,
  pull disks and cables for two weeks, and write down what a person had to do by hand.
- It takes memory and CPU from the VMs: about 4 GiB for each disk. The room that is offered counts it.
- A cluster that is too full to repair itself. Atlas refuses new disks before that point.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 24.1 | Ceph that Atlas sets up, or one that the company runs | Set up by Atlas. Connecting an existing one is the way out if the trial fails | open |
| 24.2 | How many copies | Three. Fewer cannot be chosen; saving room in other ways comes later | open |
| 24.3 | Is a new disk copied unless somebody chooses | Yes, as soon as the cluster can | open |
| 24.4 | The network it needs | 10 Gbit/s at least, 25 recommended. The check refuses less | open |
