# Brief: Move between clusters

Product map: 35
Depends on: 15, 34

## Problem

A site closes, or is full. Its VMs have to go to another one with everything that belongs to them, and not through a
file on somebody's laptop.

## What it brings

- Move a VM that is off to another cluster: disks, settings, tags, TPM.
- First most of it is copied while the VM is on; then it is off only for the rest.
- Before the start: what will be different there, such as its network and address.
- The old one stays, off and locked, until somebody says that the new one works.

## Not in it

Moving while it is on (later). Keeping the address: it depends on the company's network. Moving GPUs or shares.

## Screens

"Move to another site" in three steps: where, what changes, when; the course of it with the time it will be off.

```
hr-db-01      Jakarta → Surabaya
Copied while it is on      182 of 200 GiB
Will be off for            about 4 min, tonight at 22:00
Network                    office-120  →  [ office-40 ▾ ]
```

## How it is built

The same as a backup and a restore (feature 15), straight from one cluster to the other: first everything, then only
what changed. The layer of feature 34 says who owns the VM, and only one site can start it.

## Risks, and what to try first

- **The VM starts at both.** The old one is locked in the store of its cluster before the new one may start, and only a
  person unlocks it.
- The connection is lost in the middle of the change of owner. Then it belongs to the old site; test every step.
- A slow line: 200 GiB at 100 Mbit/s are almost five hours. It is calculated and shown first.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 35.1 | How long the old one stays | 7 days, like a deleted VM | open |
| 35.2 | Who may move | Administrators of the organisation. A project may ask for it later | open |
| 35.3 | Do snapshots and backups come along | Snapshots no, and it says so. Backups stay where they are and can be restored at both | open |
