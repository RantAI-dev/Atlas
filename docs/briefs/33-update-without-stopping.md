# Brief: Update without stopping

Product map: 33
Depends on: 22, 25, 27, 30

## Problem

With ten servers an update by hand takes a weekend, and halfway nobody knows which server has what.

## What it brings

- One start, and Atlas updates one server after the other: empty it, update, restart, look whether it is well, go on.
- VMs move away and stay on. It says beforehand which cannot.
- Stop it after any server, and take back a server or all of them.
- Only in the hours that were chosen.
- Updates of the operating system in the same round.

## Not in it

Skipping versions. Several clusters at once: later, on top of feature 34.

## Screens

The plan before the start; the round while it runs; "Finish", after which there is no way back.

```
Atlas 2.1 → 2.2                             3 of 8 servers    [ Stop after this one ]
atlas-3   ✓ new      atlas-4   emptying, 5 VMs left      atlas-5   waits
The way back is open until you choose "Finish".
```

## How it is built

[11](../plan/11-appliance-install-upgrade.md) §5 has the order and what can be taken back in each part, written for
whole system images; for packages ([ADR-0020](../plan/adr/0020-one-package-set-iso-and-installer.md)) the way back of
a server is that of feature 22.

## Risks, and what to try first

- Old and new work together for hours. Each version is tested in a mixed cluster, with VMs moving both ways.
- Encrypted servers must start alone after each restart: the step of feature 22 for the TPM, on every server.
- Storage that is still repairing itself when the next server goes. The round waits for full copies, always.
- Some things cannot be taken back: the formats of etcd, Ceph and OVN. They change only at "Finish".

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 33.1 | When something is not well | The round stops by itself and calls somebody. It never goes on alone | open |
| 33.2 | Who updates Debian or Ubuntu beneath Atlas | Atlas, in the same round, from the versions we tested | open |
| 33.3 | VMs that cannot move | The administrator decides before the start; without an answer the round leaves out that server | open |
