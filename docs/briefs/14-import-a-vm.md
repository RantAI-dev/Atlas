# Brief: Import a VM

Product map: 14
Depends on: 1, 3, 10, 13

## Problem

Nobody starts empty. A company leaves its old platform only when its VMs come along, and come along starting.

## What it brings

- Upload a VMDK, an OVA or a qcow2 and get a VM that starts, with the size it had.
- Atlas looks at what is inside, says what it will change, and puts in the drivers that are missing, also in Windows.
- Several files in a row, with progress and a way to go on after a lost connection.
- Download a VM, to take it elsewhere.

## Not in it

Fetching VMs straight from vCenter or ESXi: the first thing after this one. Physical servers (later). Moving a VM that
is on: the old one is off meanwhile.

## Screens

Import in three steps: files, what was found, network and size; the list of imports; "Download" on a VM that is off.

```
app-server.ova         Windows Server 2019 · 4 CPUs · 16 GiB · 2 disks
Will change            drivers for disk and network, VMware Tools switched off
Network                "VM Network"  →  [ office-120 ▾ ]
```

## How it is built

`virt-v2v`, which has done this work for years, in a closed-off place of its own without a network: the file comes
from outside and is read by complicated programs.

## Risks, and what to try first

- A disk that names another file, or unpacks to a thousand times its size. Feature 1 has the first examples of it.
- Old systems without drivers. Try ten real VMs, among them Windows Server 2012 R2 and an old CentOS, before the
  design, and publish the list of what works.
- Room for two copies during the change. It is checked first.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 14.1 | `virt-v2v`, or our own | `virt-v2v`. Its age is its worth | open |
| 14.2 | Which old systems we promise | Those that passed our test, in a public list. The rest can be tried | open |
| 14.3 | May developers import | Yes, within their quota. Straight from vCenter later only for administrators | open |
