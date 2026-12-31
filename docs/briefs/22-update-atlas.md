# Brief: Update Atlas

Product map: 22
Depends on: 1, 4, 5

## Problem

A platform that is feared to be updated is not updated, and its holes stay open. In stage 1 there is one server, and
no second to fall back on.

## What it brings

- The console says that there is a new version, what changes, and whether VMs have to stop for it.
- One button or command. A check before, a copy of the state, and the way back when something does not start.
- Without internet: upload one file, whose signature is checked.
- VMs stay on when only Atlas itself is new.
- A report for support, that shows what is in it before anybody sends it.

## Not in it

Several servers one after the other: feature 33. Updating what is in the VMs.

## Screens

"Updates" with what is new; the steps while it runs, also when the console itself starts again; the report.

```
Atlas 1.4 is ready                                  You have 1.3
VMs stay on. The console is away for about a minute.
✓ Everything healthy   ✓ State copied   ✓ Room for the way back   [ Update now ]
```

## How it is built

Signed packages ([ADR-0020](../plan/adr/0020-one-package-set-iso-and-installer.md)). VMs already live apart from Atlas
([ADR-0025](../plan/adr/0025-how-a-vm-runs.md)) and stay on; a new QEMU counts for a VM from its next start. Detail:
[11](../plan/11-appliance-install-upgrade.md) §4.

## Risks, and what to try first

- **The way back.** New code changes what is stored, and the old code must still read it. Every version is tested both
  ways, from this feature on, with real state from the one before.
- With encrypted disks a new kernel can make the TPM keep its key back. The key is tied anew before the restart, and
  the recovery key is asked for first.
- A power cut in the middle. Test one at every step.
- The key that signs updates is worth more than any server. Decide who holds it before the first release.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 22.1 | How many versions can be skipped | None at first: one step at a time, done by itself in a row | open |
| 22.2 | Does Atlas look for new versions by itself | Only when the administrator switched it on; it sends nothing about the company | open |
| 22.3 | Who holds the signing key | Two people, on hardware, never in CI alone | open |
| 22.4 | How long a version gets security fixes | The last two versions, at least 12 months. Say it before the first customer | open |
