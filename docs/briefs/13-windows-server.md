# Brief: Windows Server

Product map: 13
Depends on: 1, 3, 10, 12

## Problem

Most companies have Windows Server for their directory, their files and old applications. Its installer does not find
a disk or a network that was made for Linux.

## What it brings

- Install Windows Server from its ISO without looking for drivers.
- Secure Boot and a virtual TPM, for Windows and for Linux, so that BitLocker works.
- The right settings for Windows chosen by Atlas: clock, disk, network, a clean shutdown.
- A template from an installed Windows, with its own identity in each copy.

## Not in it

Windows 11 (later). Licences: the company has its own, and Atlas gives out neither Windows nor keys. Virtual desktops.

## Screens

"Windows Server" as a choice in the form, with what it changes; the step in the installer at which the drivers are
found, explained beside the screen.

```
What will run on it      ( ) Linux     (•) Windows Server
Set for you              Secure Boot, TPM 2.0, drivers on a second CD
Your ISO                 windows-server-2025.iso          [ Choose another ]
```

## How it is built

QEMU with UEFI and `swtpm`; the drivers of the virtio project on a second disc. The state of the TPM and of UEFI
belongs to the VM: it goes into its backups, and a clone or a VM from a template gets a new, empty TPM.

## Risks, and what to try first

- **The TPM is part of the data.** A backup without it is a BitLocker disk that nobody can open. Test the restore.
- A clone of a disk with BitLocker asks for the recovery key, because its TPM is new. Atlas warns before.
- Which signed drivers we may hand on, and in which form. Read the licence before the design.
- Installing Windows takes long, so tests need a prepared image and a machine of their own.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 13.1 | Which versions we vouch for | 2022 and 2025, with and without a desktop | open |
| 13.2 | Where the drivers come from | Part of Atlas, if the licence allows it; otherwise the administrator uploads the disc once | yes, 31 December 2026 |
| 13.3 | Secure Boot for new VMs | On for Windows. For Linux a choice, off at first | open |
