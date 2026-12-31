# ADR-0010: Two-node storage HA with DRBD 9 and a diskless tiebreaker

- Status: accepted by the owner on 31 December 2026, if the trial with cut cables passes (feature 26 on the product map)
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Two-node HA is a required deployment shape, with a small witness machine. VM disks must survive the loss of either node and must never be written by both. Which replication technology serves the pair?

## Decision drivers

- Exactly two data copies with a third vote, matching the hardware.
- Continuity with the single-node stack (LVM thin volumes) and with the cluster stack (Ceph).
- A storage-level exclusion that the fencing logic can verify ([ADR-0005](0005-fencing-before-ha-restart.md)).
- Memory left for workloads on two GPU hosts.

## Considered options

A. Ceph on two OSD hosts with a monitor on the witness.
B. DRBD 9 on the two nodes with a diskless tiebreaker on the witness, driven directly by Atlas.
C. No storage HA on a pair (node-local disks, backups only).

## Decision outcome

Option B, as analysed in [05](../05-storage.md) §4.

- One DRBD resource per replicated volume, layered on the same LVM thin volumes the single node uses, synchronous replication, `quorum majority`, `on-no-quorum suspend-io`.
- The witness joins each resource without a disk. The DRBD guide states that quorum "requires at least three nodes but a third node which acts as an arbitrator can be diskless" (https://linbit.com/drbd-user-guide/drbd-guide-9_0-en/).
- Atlas generates resource configuration from its own state and drives DRBD through executor verbs. No separate DRBD management plane.
- **Dual-primary is never enabled.** The destination VMM defers opening block backends until the source has released them, so a live migration is an ordinary demote-then-promote inside the paused window.
- Making an existing local volume replicated is an explicit Operation with a brief freeze (the VM must reopen the volume through the DRBD device); the volume counts as replicated only once the peer is up to date.
- File and object services on a pair are active/passive on replicated devices and move only after confirmed fencing; their service identity (NFS recovery records and server identity, gateway IAM and multipart state) is replicated with the data.
- At three or more nodes, volumes leave DRBD through ordinary promotion to Ceph ([ADR-0009](0009-storage-tiers-and-explicit-promotion.md)).

### Consequences

- Good: two copies and a tiebreaker, 50 % usable capacity.
- **The tiebreaker is a vote, not a copy.** With one data node down, the survivor keeps writing to a single copy by default, and a second failure before resync loses what was written since. This is shown as `degraded (1 of 2 copies)`; a per-volume `degradedWrites: block` setting is meant to stop writes instead (`quorum-minimum-redundancy`), but it is offered only if the pair gate proves on the pinned DRBD version that no write is acknowledged with one copy after an abrupt replica loss; the option by itself does not certify that.
- Good: adding the second node adds replication under existing volumes instead of introducing a different storage system.
- Good: a node without quorum cannot continue as a writable primary, which gives fencing a verifiable storage exclusion.
- Bad: DRBD 9 is an out-of-tree GPL-2.0 kernel module (still so in December 2026: https://lists.openwall.net/linux-kernel/2026/12/06/1521) that the appliance must build and sign for its own kernel; this is a standing maintenance cost ([15](../15-risks-and-open-questions.md) R-S1). As a separately loaded kernel module it does not affect the licence of Atlas's user-space code.
- Bad: a second replication technology exists beside Ceph, with its own failure handling (resync, split-brain reporting).
- Bad: the witness must run the kernel module and have network paths to both nodes on the replication network.
- Bad: no native file or object replication; those services fail over as a unit.

## Pros and cons of the options

**A — Ceph with a witness monitor.** Reuses the cluster technology. On two hosts it means either `size=2` (I/O blocks on any host loss with `min_size=2`, or continues on one copy with `min_size=1`) or stretch mode, which keeps four copies for two zones and "is restricted to two zones" (https://docs.ceph.com/en/latest/rados/operations/stretch-mode/). It also brings the full daemon set to the smallest HA deployment.

**C — No storage HA.** Simplest and honest. It fails the requirement that a pair with a witness survives a node loss with VM disks intact. It remains the fallback if the pair gate cannot be passed.
