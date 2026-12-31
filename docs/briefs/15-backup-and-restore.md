# Brief: Backup and restore

Product map: 15
Depends on: 1, 2, 10, 12

## Problem

One server, one fire, one ransom note. Without a copy elsewhere, everything is gone; and a copy that was never
restored is a hope.

## What it brings

- A plan: which VMs (by tag too), when, how many to keep, where to: the company's S3 or NFS.
- Only what changed is sent, encrypted before it leaves the server.
- On an S3 that can lock objects: copies that nobody can change or delete for a time, not even an administrator.
- The whole VM: all its disks at one moment, its settings, and what UEFI and the TPM keep.
- Restore a VM beside the old one or in its place. A restore that Atlas tries by itself and reports.
- The same for Atlas itself: its settings, projects and keys, and a new server from them.

## Not in it

Restoring one file (later). Copies to a second site that is ready to take over: feature 36. Sandboxes: their volumes
yes, the running ones no.

## Screens

Plans; a calendar of what worked; one VM with its copies; restore; targets with "Test"; on the first page, VMs that no
plan covers.

```
Nightly           02:00 · 34 VMs · keep 7 days, 4 weeks, 12 months
Last night        33 ✓   1 ✕ db-02: the target was not reached    [ Try again ]
Tried a restore   web-01, 3 days ago, it started ✓
Without a plan    2 VMs                                              [ Show ]
```

## How it is built

QEMU knows which blocks changed since the last copy. The plan of December has a format of our own
([05](../plan/05-storage.md) §7); v1 takes what exists where it can, so first try restic and kopia, which already
split, encrypt and lock. Neither reads QEMU's list of changed blocks: the part between the two is ours, and the trial
has to show it. Consistent copies come from feature 12.

## Risks, and what to try first

- The list of changed blocks can be lost or wrong. Now and then everything is read and compared.
- The key to the copies must outlive the server. It is in the recovery kit, and set-up does not end without it.
- A Windows disk with BitLocker needs its TPM. Whichever of this and feature 13 comes second tests that restore.
- What a night takes: 10 TB in 8 hours is 350 MB/s. Measure with an existing tool before anything is decided.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 15.1 | An existing format, or one of our own | An existing one, if the trial reaches the speed. A company can then read its copies without Atlas | yes, 31 December 2026 |
| 15.2 | Copies that nobody can delete | Offered for S3 with Object Lock. For NFS the page says that it cannot be promised | open |
| 15.3 | Who may restore | Developers beside the old VM; only administrators in its place | open |
| 15.4 | How often Atlas tries a restore by itself | One VM a week for each plan, if there is room | open |
