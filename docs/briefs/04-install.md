# Brief: Install

Product map: 4
Depends on: 1, 2, 3

## Problem

Until now only a developer can start Atlas. An administrator of the company has to do it alone, in a data centre that
may have no internet, and must not lose data because one disk fails.

## What it brings

- An ISO, and an installer for a clean Debian 13 or Ubuntu 26.04 LTS. Both also without internet.
- A check of the machine first. It changes nothing when something is missing, and says what to do.
- A preview of which disk and which cable gets which use, before anything is written.
- Two disks as a mirror, so that one may fail; replace a failed one from the console.
- Encryption of the disks, chosen here because it cannot be added afterwards.
- Two network cables used as one. The company's own certificate, or one made here.
- The first administrator, recovery codes, and a recovery kit that has to be saved.

## Not in it

Joining a second server: feature 23. Updates: feature 22. Installing on a server that already does something else.

## Screens

The installer, in the browser and as text on the machine itself; "Set up Atlas" in the console; "Disks" and
"Certificate" of the server.

```
Check of this machine                                      2 of 9 need you
✓ CPU can run VMs     ✓ Memory 256 GiB     ✓ Two disks of the same size
✕ Port 443 is used by nginx          Stop it, or use a clean system
! The clock is 4 minutes off         Name a time server
```

## How it is built

One set of signed packages, on the ISO and in the installer
([ADR-0020](../plan/adr/0020-one-package-set-iso-and-installer.md)); `packaging/` already has the accounts and units.
The way the installer is protected before there is an administrator: [11](../plan/11-appliance-install-upgrade.md) §2.
The disks: [05](../plan/05-storage.md) §2.

## Risks, and what to try first

- Three systems for every release: the ISO, Debian and Ubuntu. Automate installing all three in VMs before the
  screens.
- Writing to the wrong disk. The preview names a disk by model and serial number, not only by `sda`.
- A key in the TPM can be tied to the exact boot files, and then an update locks the server. Choose what it is tied to
  together with feature 22.
- A mirror for the disk that the server starts from is the fiddly part. Try pulling a disk out while VMs write.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 4.1 | ISO or installer first | The installer on Debian. A pilot can use it soonest, and the ISO is the same packages | yes, 31 December 2026 |
| 4.2 | How an encrypted server starts after a power cut | By itself with the server's TPM, and a recovery key on paper. Without a TPM somebody types it | open |
| 4.3 | The smallest server we support | The check warns and does not refuse. The number comes with feature 6, from measurements | open |
| 4.4 | Licence of Atlas: the repository is public and has none, so nobody may use it yet | Apache-2.0, as the plan proposed. Settle it before the first installation outside | yes, 31 December 2026 |
