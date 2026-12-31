# Brief: External storage

Product map: 16
Depends on: 4, 10

## Problem

The company has bought storage that is in its racks and half empty. A platform that cannot use it asks to buy twice.

## What it brings

- Connect an NFS share or an iSCSI target, check it, and see how full it is.
- Choose for each disk where it goes; move a disk to another storage while the VM is off.
- Say which projects may use which storage.

## Not in it

Moving a disk while the VM is on: feature 24. Fibre Channel, NVMe over the network, SMB (later). Managing the storage
itself, or using its own snapshots.

## Screens

Storage of the server, own and connected; "Connect" with a check that says what it tried; "Where" at each disk.

```
Storage                                                          [ Connect ]
This server       LVM      2.1 of 7 TiB free     fast
nas-01            NFS     14 of 40 TiB free      nas-01:/export/vms
san-01            iSCSI   not reachable for 3 min     6 VMs wait     [ Details ]
```

## How it is built

A second and a third kind behind the interface of feature 10. NFS holds disks as files. An iSCSI target becomes a
volume group, used by one server.

## Risks, and what to try first

- **The storage goes away while VMs write.** They must wait and go on, and not lose data or be started twice. Pull the
  cable, for a minute and for an hour, before the design.
- Two servers on one iSCSI target destroy it without care. Feature 25 depends on this; keep it to one server until
  then.
- Storage that does not answer often gives no error at all: reads and writes just hang, and with them commands to
  QEMU. Atlas has to notice it by itself, and stopping such a VM may need the server to be restarted.
- Speed over NFS. Say what we measured, and on what.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 16.1 | NFS or iSCSI first | NFS. Easier, and nearly every company has one | open |
| 16.2 | When the storage is away | VMs wait and are never stopped by Atlas; the page says since when and why. Feature 25 decides what may end the waiting | open |
| 16.3 | Which products we vouch for | Two that a first customer has. The rest can be tried | open |
