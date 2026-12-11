# 05 — Storage

Atlas provides block volumes, file shares and S3 buckets as one subsystem with three backend tiers: single node, replicated pair, and Ceph cluster. Moving a resource between tiers is an explicit, verifiable **promotion**.

## 1. Resource model

| Kind | Meaning | Key spec fields | Key status fields |
|---|---|---|---|
| `StoragePool` | A backend instance on a set of hosts | `type` (`lvm-thin` · `xfs-reflink` · `xfs-file` · `drbd-pair` · `ceph-rbd` · `ceph-fs` · `ceph-rgw` · `versity`), `devices`, `failureDomain` | capacity, used, health, redundancy |
| `Volume` | Block device for a VM or Service | `sizeBytes`, `pool` or `class`, `encryption`, `source` (blank / image / snapshot) | `phase`, `attachment {workloadUid, nodeId, epoch}`, `backendRef`, `promotion` |
| `VolumeSnapshot` | Point-in-time copy of a volume | `volume`, `ttl` | `readyAt`, `sizeBytes` |
| `Image` | ISO or disk image | `source` (upload / URL with digest), `format` | `digest`, `sizeBytes`, per-node cache state |
| `FileShare` | NFS export | `quotaBytes`, `vpc`, `access` (rw/ro CIDRs or ports) | `endpoint`, used |
| `Bucket` | S3 bucket | `versioning`, `quotaBytes`, `objectLock` | `endpoint`, `backend`, used |
| `StorageCredential` | S3 key pair or volume attach token | `project`, `scope`, `ttl` | issued-at, last-used |
| `BackupPlan` / `BackupRun` | See §7 | | |

A storage `class` (`local`, `replicated`, `cluster`) lets users ask for a property rather than a pool; the API refuses a class the current topology cannot provide and names the missing requirement.

## 2. Single-node stack

| Service | Backend | Details |
|---|---|---|
| VM block | **LVM-thin** | One volume group per disk role, one thin pool; a `Volume` is a thin LV tagged `atlas:uid=<uid>`; snapshots are thin snapshots; attach is exclusive (LV activation tracked with the placement epoch). Overcommit is **off by default**: the sum of provisioned volume sizes plus a snapshot reserve (default 20 % of the pool) may not exceed the pool, so ordinary writes cannot exhaust it. With overcommit enabled by the operator, creates are refused at 85 % data / 70 % metadata, the pool auto-extends from reserved free extents, and if it still fills, the thin target fails writes with an error (`--errorwhenfull y`; the kernel's default is to queue them: https://docs.kernel.org/admin-guide/device-mapper/thin-provisioning.html), on which the VMM pauses the VM (§9). Metadata is sized for the pool's maximum and has a spare metadata LV. Optional per-volume LUKS2 with keys from the secret store, delivered to a host only while the volume is attached there. |
| Sandbox rootfs and memory | **XFS with reflink**, via cubecow | Dedicated XFS filesystem (`reflink=1`) on its own LV; clone and snapshot with `FICLONE` share extents instead of copying data (cost grows with the number of extents, not with the bytes); project quotas per sandbox ([04](04-sandboxes.md) §5.3). |
| Images, templates, model cache | XFS (same filesystem family, separate directories and quotas) | Content-addressed; reflink used for dedup between cache and consumers. |
| File | **NFSv4.2 on XFS** | One XFS filesystem for shares; one directory + XFS project quota per `FileShare`; exported by kernel `nfsd` running **inside a per-VPC network namespace** attached to the tenant's logical switch, so a share is reachable only from its VPC ([06](06-networking.md) §2.4). No `no_root_squash` by default. **Access model:** the grant is to a VPC and, within it, to client CIDRs (`AUTH_SYS`); there is no per-user authentication at the NFS layer (Kerberos is out of scope). Cedar decides who may create a share and attach it to a VPC, not each file operation. Revocation is removal of the export or of the VPC attachment; existing mounts then fail. |
| Object | **VersityGW**, POSIX backend on XFS | Apache-2.0 gateway that "translates object keys directly into filesystem paths" on "any generic POSIX file backend" (https://github.com/versity/versitygw). One gateway instance per node; bucket data lives under a dedicated XFS filesystem with xattrs. **Credentials:** the Atlas issuer is the only writer of the gateway's IAM store. Each `StorageCredential` is an access key bound to a project-scoped identity whose inline policy names exactly the buckets and actions granted; Atlas, not the gateway, owns expiry (the issuer deletes the key at `ttl`) and revocation (delete on policy change or request). An issuer-deleted key is only as prompt as the issuer's access to the gateway: the issuer runs beside the gateway and follows it on failover, but if it cannot reach the gateway the key stays valid. The bound Atlas publishes for this backend is therefore "until the issuer next reaches the gateway", not a TTL, unless M2 adopts credentials whose expiry the gateway enforces itself. The gateway's standalone IAM service is a single-account system with inline policies only, and serves `AssumeRole` and `AssumeRoleWithWebIdentity` but not `GetSessionToken` (https://github.com/versity/versitygw/wiki/Incompatibilities-With-AWS-S3); M2 selects the IAM backend, measures how long a deleted key remains usable (the revocation bound that Atlas publishes), and decides whether short-lived `AssumeRole` credentials replace issuer-managed expiry. |

Disk roles (`system`, `vm-data`, `sandbox-data`, `object-file-data`, `ceph-osd`, `unused`) are proposed by install preflight and shown as a preview before anything is written ([11](11-appliance-install-upgrade.md) §2). On a one-disk machine all roles share the disk through LVM with explicit size reservations.

## 3. Cluster stack (≥ 3 nodes): Ceph

| Service | Ceph component | Settings |
|---|---|---|
| Block | RBD | Replicated pools, `size=3`, `min_size=2`, CRUSH failure domain = host; exclusive-lock and object-map features on; one RADOS namespace per tenant; one cephx identity per **(host, tenant namespace)**, created when that tenant's first workload is placed on the host and deleted when the last leaves. Residual: such a key can reach every image in that tenant's namespace, not only those attached on the host; a compromised host is outside the fencing fault model ([02](02-architecture.md) §7.1), and per-volume encryption keys are delivered only where a volume is attached, so other images are not readable in clear. |
| File | CephFS + NFS gateway | One CephFS subvolume per `FileShare` with quota; exported over NFSv4 by a per-VPC gateway (NFS-Ganesha with the Ceph FSAL and the RADOS-backed recovery store, at least two gateways per VPC behind an OVN load-balancer VIP). |
| Object | RGW | One RGW realm; tenants map to RGW tenants; ≥ 2 RGW instances behind `atlas-proxy`. |
| Monitors | 3 (5 at ≥ 5 storage hosts) | Ceph recommends "at least three Ceph Monitors to ensure high availability" (https://docs.ceph.com/en/latest/rados/configuration/mon-config-ref/). |
| Managers | 2 (active + standby), on monitor hosts | Required for normal operation; Atlas reads health and capacity through the active manager. |
| Metadata servers | 1 active + 1 standby per filesystem, on different hosts | CephFS is unavailable without an active MDS (https://docs.ceph.com/en/latest/cephfs/mds-states/). |

**Deployment method.** Atlas deploys Ceph daemons from distribution packages as systemd units that it generates and supervises through `atlas-hostexec` verbs (`ceph.mon.create`, `ceph.osd.prepare`, …), with the Ceph version pinned per Atlas release. It does not use `cephadm`: cephadm needs a container engine on every host and runs its own SSH-based orchestrator (https://docs.ceph.com/en/latest/cephadm/install/), which would be a second control plane with its own inventory and a container runtime Atlas otherwise does not ship. The cost is that Atlas owns the daemon lifecycle logic; that work is scoped in M4 and is a named risk ([15](15-risks-and-open-questions.md) R-S2). The lifecycle Atlas must implement, following the manual-deployment procedure (https://docs.ceph.com/en/latest/install/manual-deployment/):

| Operation | Rule |
|---|---|
| Bootstrap order | Cluster ID and monitor keyring → first monitor → remaining monitors → managers → OSDs → pools and CRUSH rules → MDS → RGW and NFS gateways. Each step is an Operation step with an observed postcondition (`quorum_status`, `osd tree`, `fs status`). |
| Keys | Generated on a control node; the admin key never leaves control nodes and is wrapped by the cluster KEK; daemons and hosts get the narrowest key for their role; every key has a recorded owner and is deleted with it. |
| Add OSD | Only on a disk the host manifest assigns to `ceph-osd` ([02](02-architecture.md) §8.3); `prepare` then `activate`; wait for backfill within the configured limit before the next. |
| Remove / replace OSD | Mark out → wait until Ceph reports it safe to destroy → stop → destroy → wipe (grant-bearing verb). Never two OSDs on different hosts at once. |
| Capacity limits | Ceph's near-full, backfill-full and full ratios are left at their defaults and alarmed well below them; volume creation is refused when the projected post-recovery usage after losing one host would cross near-full. |
| Host loss with exactly three hosts | `size=3` across three host failure domains cannot re-create the third copy until the host returns or is replaced: the cluster runs degraded on two copies. Atlas says so in the cluster shape description and recommends four storage hosts where self-healing after a host loss is required. |
| Upgrade | One Ceph release at a time, in the documented daemon order (monitors, managers, OSDs, MDS, gateways), with `noout` set per host and health checked between hosts; the Ceph release is pinned per Atlas release and the pair (from, to) is part of the upgrade matrix ([11](11-appliance-install-upgrade.md) §5). |
| Rehearsed failure | Losing a host **during** backfill; losing the active manager; losing the active MDS under client load. |

**Eligibility.** Ceph bootstrap is offered only when: three hosts each have at least one unused disk assigned the `ceph-osd` role, a storage network of ≥ 10 GbE exists between them, and clocks are synchronised. The preflight says which condition fails.

**Sandbox data stays local.** Sandbox rootfs and memory remain on node-local XFS reflink at every cluster size; cross-node use goes through the delta export in [04](04-sandboxes.md) §6. Putting the sandbox hot path on network storage would forfeit the latency targets.

## 4. Two-node storage HA: analysis and recommendation

The brief leaves this open between Ceph with a witness monitor and DRBD with a diskless tiebreaker.

### 4.1 Options

| Criterion | A — Ceph, 2 OSD hosts + witness monitor | B — DRBD 9, 2 nodes + diskless tiebreaker on the witness |
|---|---|---|
| Redundancy model | Either replicated `size=2` (one copy per host; with `min_size=2` any host loss blocks I/O, with `min_size=1` writes continue on a single copy) or stretch mode with two zones of one host each. Stretch mode with `replica 2` keeps "two copies, in each zone … (The total `size` is 4)" and "is restricted to two zones" (https://docs.ceph.com/en/latest/rados/operations/stretch-mode/). Its documented layouts are two sites of several hosts each, with CRUSH placing copies on different hosts within a site; two single-host zones are not that topology, and would need two copies on one host's own disks (25 % usable). | Synchronous block replication (protocol C), two copies, 50 % usable. |
| Quorum with two data nodes | Monitor on the witness as third/tiebreaker; stretch mode's documented layout is five monitors (two per zone plus tiebreaker). | "DRBD quorum requires at least three nodes but a third node which acts as an arbitrator can be diskless" — "adding a third, diskless node … which will then act as a quorum tiebreaker" (https://linbit.com/drbd-user-guide/drbd-guide-9_0-en/). |
| Behaviour of the isolated node | Its OSDs cannot reach a monitor quorum; clients block. | With `quorum majority` and `on-no-quorum`, a primary that loses quorum has its I/O frozen (`suspend-io`) or failed (`io-error`) — a storage-level exclusion the surviving side can reason about. |
| Continuity from the single-node stack | None: LVM-thin volumes must be copied into RBD; a second storage system appears at node two. | High: the replicated device sits **on top of the same LVM-thin LVs** (external metadata), so the on-disk format of a volume does not change when it becomes replicated. |
| Path to ≥ 3 nodes | A cluster in stretch mode cannot simply become a normal three-host cluster; a `size=2` pool can be raised to 3, but the cluster would have been run for its whole two-node life in a configuration Ceph's own sizing guidance treats as the exception. | DRBD is retired per volume by the same promotion used everywhere (§5): copy to RBD → verify → switch → retain. |
| Resource overhead on two GPU-era hosts | Monitors, managers and OSD daemons with their memory targets on both hosts, plus gateways for file and object. | A kernel module and a few kernel threads per resource. |
| Operational surface Atlas must own | The Ceph daemon lifecycle (which Atlas needs anyway at ≥ 3) **plus** two-node special cases. | Resource files, minors/ports allocation, resync, split-brain policy, kernel module build and signing. |
| File and object | CephFS and RGW come with it. | Block only. File and object need an active/passive layer on a replicated device (§4.3). |
| Licence / packaging | Packages available; LGPL daemons as separate processes. | DRBD 9 is an out-of-tree GPL-2.0 kernel module (https://github.com/LINBIT/drbd); the appliance builds and signs it for its own kernel. The in-tree DRBD is the older 8.4 line. |

### 4.2 Recommendation

**Use option B: DRBD 9 with a diskless tiebreaker on the witness, managed directly by Atlas** ([ADR-0010](adr/0010-two-node-storage-ha-drbd.md)).

Reasons, in order of weight:

1. **It matches the failure model.** A two-node pair needs exactly two copies and a tiebreaker. DRBD's quorum does that natively; Ceph on two hosts needs either four copies or a single-copy write window.
2. **It keeps one storage format from one node to two.** The 1 → 2 step adds replication under an existing volume instead of introducing a second storage system for the smallest HA deployment.
3. **It gives a verifiable exclusion for fencing** ([02](02-architecture.md) §7.1): the survivor holds quorum with the tiebreaker, so the peer cannot be a writable primary.
4. **It leaves both hosts' memory for workloads.**

Atlas drives DRBD itself (resource files generated from etcd state, `drbdadm`/`drbdsetup` through `atlas-hostexec` verbs). It does not adopt a separate DRBD management plane, for the same reason it does not adopt cephadm: one inventory, one control plane.

Costs accepted: Atlas owns an out-of-tree kernel module in the appliance (build, signing under the appliance's Secure Boot key, per-kernel regression test; DRBD 9 is GPL-2.0 and, as of December 2026, still out of tree, with only the 8.4 line in mainline: https://github.com/LINBIT/drbd/blob/master/COPYING, https://lists.openwall.net/linux-kernel/2026/12/06/1521); file and object HA on a pair is active/passive; the witness must run the DRBD module too.

**What the tiebreaker does and does not give.** A diskless witness is a vote, not a copy. With one data node down, the survivor plus the witness has quorum and — by default — keeps accepting writes on **one** copy. That is what keeps VMs running through a node loss, and it means a second failure before resync completes loses everything written since the first. The plan states this instead of hiding it:

| Setting (`Volume.spec.degradedWrites`) | DRBD configuration | Behaviour with one data node down |
|---|---|---|
| `allow` (default) | `quorum majority` | Writes continue on one copy. The volume shows `redundancy: degraded (1 of 2 copies)`; the cluster banner says a second failure will lose data; backups keep running. |
| `block` | `quorum majority` + `quorum-minimum-redundancy 2` | Intended behaviour: writes stop until two up-to-date copies exist; the guest's I/O is suspended (the vCPUs are not paused by Atlas; the guest sees stalled I/O). **Offered only if proved.** The setting counts up-to-date disks in the ordinary quorum calculation, but at the inspected driver revision a node that already has quorum can keep it through the diskless-tiebreaker path without that check being repeated (https://github.com/LINBIT/drbd/blob/drbd-9.2.12/drbd/drbd_state.c#L1419-L1426), so the option alone does not certify that the next write after an abrupt replica loss is refused. The pair gate tests exactly that on the pinned DRBD version — kill the peer under write load and check that no write is acknowledged with one copy. If the property does not hold, `block` is not shipped and only `allow` exists, stated as such. |

### 4.3 Pair layout

| Service | Pair + witness design |
|---|---|
| VM block (`class: replicated`) | One DRBD resource per volume: backing LV on each node, external metadata LV, protocol C, quorum as above, `on-no-quorum suspend-io`, `on-io-error detach`, diskless on the witness. Primary follows the VM's placement. **Dual-primary is never enabled** (see "Migration" below). |
| File | The shares filesystem lives on one replicated resource; `nfsd` (per-VPC namespaces) runs on the node that is primary; failover moves primary + exports + the VPC endpoint, **only after confirmed fencing**. See "Service identity" below. |
| Object | Gateway data on a second replicated resource, same active/passive rule; `atlas-proxy` follows the active node. |
| Sandbox data | Local, not replicated. |
| Resync | After an outage the returning node resyncs in the background; a volume's `redundancy` condition is `degraded` until done; the console shows progress and refuses a second disruptive operation (upgrade, drain) on the healthy node until resync completes. |
| Split-brain policy | With quorum enforced, split brain should not occur. If DRBD nevertheless reports it, Atlas does **not** auto-resolve: the volume is frozen and a blocked Operation asks the operator to pick the survivor, showing both sides' last-write generation. |

**Promotion eligibility.** A node may become primary for a resource only if its disk is `UpToDate` and it has quorum; DRBD refuses promotion of an outdated or inconsistent disk, and Atlas checks the same before issuing the verb. An isolated ex-primary whose I/O is suspended must not resume old writes after its peer has taken over: the resource is configured so that a suspended primary which learns it is outdated is forced to secondary and its pending I/O fails (DRBD's `on-suspended-primary-outdated force-secondary`; the DRBD 9 guide's quorum chapter: https://linbit.com/drbd-user-guide/drbd-guide-9_0-en/). That behaviour is version-dependent and is proved in the pair gate, not assumed: isolate the primary under write load, fail over, reconnect, and check that no suspended write reaches either disk.

**Migration without dual-primary.** Live migration tools usually need the disk open on both hosts at once, hence DRBD's dual-primary mode — and the DRBD guide warns that an interrupted replication link in that mode leads to split brain. Atlas avoids the mode entirely: the destination VMM defers opening block backends until the migration reaches `source-released` ([03](03-atlas-vmm.md) §5.9). In that paused window the source closes the device and demotes; the destination promotes and opens; only then can ownership commit. Two primaries never exist, a link failure during migration leaves an ordinary primary/secondary pair, and the cost is the role switch added to migration downtime (measured in G4; budget ≤ 300 ms at p95).

**Commissioning a volume into the pair.** Placing DRBD over an LV that a VM already has open does not redirect that VM's I/O. Making a `local` volume `replicated` is therefore a short, explicit Operation, not a background change:

1. Preflight: peer has capacity; replication network healthy; witness connected.
2. Create the metadata LVs (external metadata, sized for the volume) and the backing LV on the peer.
3. **Freeze**: the VM is paused (or the volume is detached). The VMM closes the LV.
4. Create DRBD metadata, bring the resource up on both nodes and the witness, and force the node that holds the data to be the sync source (the only time `--force` primary is used; the Operation records which node and why).
5. The VMM reopens the volume **through the DRBD device** and the VM resumes. Typical freeze: seconds.
6. Initial sync runs in the background. `status.redundancy` is `syncing` and the class is reported as `replicated` **only when the peer is `UpToDate`**; until then the volume is not counted as HA and an HA restart for it would block.

**No bypass.** Backing LVs of a DRBD resource carry an LVM tag and are activated only by the `drbd.apply` verb; `atlas-hostexec` refuses to attach, snapshot, resize or mount a backing LV directly. Snapshots of a replicated volume are taken on **both** nodes at one point: suspend I/O on the primary, wait for the peer to be in sync, thin-snapshot both backing LVs, resume. Restoring a snapshot takes the resource down on both nodes, rolls back both backing LVs (or one, followed by a forced full resync of the other), and brings it up again. Discards are passed through to the thin pool.

**Exhaustion on one peer.** If one node's thin pool fails writes, DRBD detaches that node's disk (`on-io-error detach`); nothing is corrupted. What happens next follows the volume's policy: with `degradedWrites: allow` it continues on the peer as `degraded`; with `block` its I/O stops until the pool is extended and the disk has resynced. Expansion and re-attach trigger a resync. Exhaustion of a pool's **metadata** is a different failure — the pool needs an offline repair into spare metadata space (https://man7.org/linux/man-pages/man7/lvmthin.7.html) — so pools are created with a metadata spare, metadata usage has its own alarm at 70 %, and the repair is a rehearsed runbook. Both the error path and the recovery are in the pair gate, on each peer in turn.

**Service identity for file and object failover.** Replicating the data is not enough; the service must come back as the *same* server.

| State | Where it lives | Why |
|---|---|---|
| NFS export table with fixed `fsid` per export; filehandles | On the replicated shares filesystem (same XFS filesystem, same inodes) | Clients' filehandles stay valid. |
| NFSv4 client-recovery records (the client-tracking database used for reclaim: https://www.man7.org/linux/man-pages/man8/nfsdcltrack.8.html) | On the replicated filesystem, per VPC namespace | Without them the new server cannot tell which clients may reclaim state. |
| Server identity (the NFSv4 server owner and scope) | A fixed hostname in the UTS namespace of each per-VPC `nfsd`, identical on both nodes | Clients treat the new instance as the same server restarting and reclaim opens and locks during the grace period. |
| Gateway data root, the version-storage directory (outside the root, as the gateway requires: https://github.com/versity/versitygw/wiki/POSIX-versioning), IAM store, multipart staging | All on the object resource's filesystem | A failover that lost IAM or in-progress parts would look like data loss to clients. |

Start order on the new active node: promote → mount → restore client-tracking → start `nfsd` in grace → move the VPC endpoint → announce. Stop order is the reverse, and a node that cannot stop cleanly is fenced before the peer starts. What clients see: NFS operations pause for the failover plus the grace period and then continue, with opens and locks reclaimed; an S3 request in flight fails and is retried by the SDK, and a multipart upload continues with its already-uploaded parts intact. The pair gate holds a locked, open NFS file and an in-progress multipart upload across failover and requires both to complete.

## 5. Promotion

Promotion moves one resource from one backend to another. It is always per resource, never automatic, and has the same phases everywhere. The rule that shapes it: **after the target has accepted a write, the source is stale** — so there is one durable decision point, and what "rollback" means differs on each side of it.

### 5.1 Volumes

| Phase | What happens | Authoritative copy | If interrupted |
|---|---|---|---|
| 1. Prepare | Create the target; record `status.promotion = {target, phase}`. | Source | Delete target. |
| 2. Copy | The VMM's block layer mirrors the volume to the target and keeps a **persistent block-write bitmap** (its own file, fsynced before the write it covers is acknowledged) of blocks written since they were copied. This is separate from guest-RAM dirty tracking. Detached volumes are copied offline with no bitmap. | Source | Resume from the bitmap. If the bitmap is lost or fails its checksum, restart the copy. |
| 3. Verify | Each copied chunk's digest is recorded at copy time on both sides; rewritten chunks are re-verified as they converge. | Source | Mismatch → abort, delete target, report the chunk. |
| 4. Cutover | (a) Quiesce guest I/O as for a checkpoint ([03](03-atlas-vmm.md) §5.9: stop fetching, drain, flush source). (b) Copy and verify the last dirty chunks; flush target; compare the digest-of-digests. (c) **Fence the source:** the VMM closes it, every other opener is closed, and the backend makes it read-only (the LV is set read-only / the DRBD resource is demoted and disconnected / the RBD lock is released and the image protected); the controller verifies the fence at the backend and records it. (d) Write the **decision record** in etcd — `promotion.decision = switched` — in a transaction that compares the attachment revision and the recorded fence. (e) The VMM opens the target and resumes I/O. | Source until (d) commits; **target from (d) on** | Crash before (c): the source is intact and authoritative; reopen it and resume the copy or abort. Crash between (c) and (d): nothing is authoritative for writes yet, and the guest is still quiesced; the controller either completes (d), or records a durable **abort** and only then lifts the fence and reopens the source — the source is never reopened on a timeout or by the host on its own. Crash after (d): the target is authoritative; the controller completes (e) idempotently. At no point is the source writable while the target is authoritative. |
| 5. Retain | The source is kept read-only as a **point-in-time copy at cutover**, labelled with the cutover time. | Target | — |

**Reversal.** Before the decision record, abort is free. After it, going back is not a pointer flip: it is a new promotion in the opposite direction (target → a fresh copy on the old backend), with the same phases. The retained source can also be attached to a *new* volume to inspect or recover the state at cutover; doing so discards nothing but is a different lineage.

**Retention.** The source is deleted only by an explicit operator action. After 7 days the console reminds the operator that the retained copy is consuming space; nothing is deleted automatically ([ADR-0009](adr/0009-storage-tiers-and-explicit-promotion.md)).

The gate injects a crash at every lettered sub-step of the cutover under write load and checks that no acknowledged guest write is missing from the authoritative copy ([14](14-milestones.md) M4).

### 5.2 File shares and buckets

An S3 ETag is not a content digest in general (for multipart and some encrypted objects it is not an MD5 of the data: https://docs.aws.amazon.com/AmazonS3/latest/API/API_Object.html), and a tree copy can silently drop attributes. Verification is therefore against a **copy manifest** that Atlas builds itself.

| | FileShare | Bucket |
|---|---|---|
| Preflight | Features in use (ACLs, xattrs, hard links, sparse files, special files) are detected by a scan; any the target cannot represent stops the promotion and is named. | Features in use (versioning, delete markers, object lock/retention, tags, bucket policy, lifecycle, in-progress multipart uploads) are read from the bucket's recorded feature set (§6) and the backend; any the target handles differently stops the promotion and is named. |
| Manifest entry | Path, type, size, mode, owner, timestamps, xattrs and ACL digests, link count and link group, BLAKE3 of content. | Key, version ID and whether it is a delete marker, size, BLAKE3 of content computed by reading the object, user metadata, content headers, tags, retention and legal-hold state. |
| Copy | Initial pass plus incremental passes while clients keep working. | Same, per version, oldest first so version order is preserved. |
| Drain writers | The export is switched to read-only for all clients (existing writers get errors; this is the announced maintenance moment), then a final pass. | The bucket is switched to read-only at `atlas-proxy`; in-progress multipart uploads are listed and, by the operator's choice made at preflight, either completed first or aborted. Then a final pass. |
| Verify | Every manifest entry is recomputed on the target and compared. | Same, including versions and delete markers. |
| Transfer authority | The decision record is written; the export endpoint moves to the new gateway. | The decision record is written; `atlas-proxy` routes the bucket to the new backend. |
| What clients keep | The share's name and endpoint address. **Not** NFS filehandles: clients must remount (the Operation says so before it starts). | Bucket name, endpoint, object keys and version order. Credentials are re-issued on the target before cutover and existing access keys keep working if the key ID and secret can be imported, otherwise the Operation lists the credentials that must be rotated. Presigned URLs signed with a rotated key stop working. |

Retention and reversal follow the volume rules: the source stays read-only until the operator deletes it, and going back after the decision record is a new promotion.

## 6. S3 operation matrix

Atlas publishes one matrix covering both backends. A feature is **portable** only if it passes the conformance run on VersityGW *and* RGW; only portable features are promised to survive promotion.

The matrix is generated in CI from a conformance run (Ceph's `s3-tests` suite: https://github.com/ceph/s3-tests, plus Atlas-specific cases) and published at `docs/compat/s3-matrix.md`. The table below is the **expected** content from upstream documentation and must be replaced by measured results in M2.

| Feature group | VersityGW (POSIX) — expected | RGW — expected | Portable (expected) |
|---|---|---|---|
| SigV4 auth, path- and virtual-host-style | Yes | Yes | Yes |
| SigV2 | No — "only SigV4" (https://github.com/versity/versitygw/wiki/Incompatibilities-With-AWS-S3) | Yes | No |
| Bucket create/delete/list/head | Yes | Yes | Yes |
| Object put/get/head/delete, range reads, copy | Yes | Yes | Yes |
| Multipart upload | Yes (https://github.com/versity/versitygw/wiki/POSIX-Backend) | Yes | Yes |
| Presigned URLs | To verify | Yes | To verify |
| Object tagging | Yes | Yes | Yes |
| Bucket policy | Yes | Yes | Subset — to verify |
| Object ACLs | No — "does **not** support **object ACLs**" (same wiki page) | Yes | No |
| Bucket ACLs | Supported, "behavior differs from AWS S3 in some cases" | Yes | No |
| Versioning | Conditional and "currently experimental": needs `--versioning-dir` outside the gateway root and xattr support (https://github.com/versity/versitygw/wiki/POSIX-versioning) | Yes | Offered only after it passes; otherwise `Bucket.spec.versioning` requires class `cluster` |
| Object Lock / retention / legal hold | To verify | Yes | To verify |
| Server-side encryption (SSE-S3 / SSE-KMS) | To verify | Yes | To verify — Atlas's at-rest encryption is at the volume layer regardless |
| Lifecycle rules | To verify | Yes | To verify |
| Event notifications, replication, static website, Select | Out of scope | Varies | No |
| Temporary credentials | `GetSessionToken` and `GetFederationToken` unsupported; `AssumeRole` and `AssumeRoleWithWebIdentity` served by the gateway's standalone IAM service, single account, inline policies only (same wiki page) | Yes (STS) | To verify — not promised until both pass |

Features a bucket uses are recorded in its status; promotion preflight refuses to move a bucket to a backend that lacks a feature in use and names the feature.

## 7. Backup

One engine, `atlas-backup`, for every data type.

| Aspect | Design |
|---|---|
| Format | Content-defined chunking (FastCDC), BLAKE3 chunk identity, zstd compression, ChaCha20-Poly1305 encryption per chunk with keys derived from a per-repository key; manifests are signed. Deduplication is per repository. |
| Repositories | Any S3 endpoint (including another Atlas cluster) or an NFS path. Repository credentials are `Secret`s. |
| Sources | `Volume` (from a backend snapshot; incremental via thin-snapshot deltas or RBD diff), **`VM`** (all of a VM's disks, UEFI variable store, TPM state and key references, captured with the checkpoint quiesce of [03](03-atlas-vmm.md) §5.9 and tied together by the same signed manifest — a VM is restorable only as that set), `FileShare` (from a filesystem-consistent snapshot), `Bucket` (object listing + versions), sandbox templates and snapshots, **the control plane** (etcd snapshot + CA/KEK recovery bundle, encrypted to the recovery key). |
| Consistency, per source | Volume and VM: crash-consistent at one point across all disks; application-consistent when a guest agent freezes filesystems. FileShare: point-in-time (snapshot). Bucket: **not** point-in-time unless versioning is on — objects are individually consistent, and objects changed during the run may be captured before or after the change; the run records its start and end times and says so. Control plane: one etcd revision, recorded. |
| Dependency manifest | Every run writes a signed manifest naming each member object, its digest, the keys needed (by reference) and the software versions that can restore it. A restore refuses to start if a member is missing. |
| Repository ownership and keys | A repository belongs to one cluster ID and records it; a second cluster may open it read-only for restore. The repository key is wrapped by the cluster KEK **and** by the recovery key in the recovery kit, so a wiped cluster can still read its backups. Key rotation re-wraps the repository key and keeps old data-key generations until no retained run uses them. |
| Pruning safety | Mark-and-sweep with a repository lease: runs and restores hold a lease with a heartbeat; sweep deletes only chunks unreferenced by any manifest **and** older than the longest lease seen plus a safety delay, so a concurrent upload or restore cannot lose chunks. |
| Schedules and retention | `BackupPlan` with cron-like schedule and keep-daily/weekly/monthly; pruning is mark-and-sweep with a safety delay. |
| Restore | To a new resource by default; in-place restore is a separate, confirmed action. |
| Verification | Each plan runs a periodic restore test into a scratch resource and compares digests; a plan whose last verification is older than its policy window shows as `unverified`. A backup that has never been restore-tested is not reported as healthy. |

Control-plane restore is a documented, rehearsed procedure and an M2 exit criterion: a new single-node cluster from the latest etcd snapshot and recovery bundle using `atlas-recover` ([02](02-architecture.md) §9.1), entering `recovering` mode with a new recovery generation ([02](02-architecture.md) §7.2) so that workloads created after the snapshot are adopted rather than deleted, followed by agent re-bootstrap against the recovered CA.

"Restorable" is tested as a service, not as bytes: M3 adds a wiped-host restore of a BitLocker-protected Windows VM that must boot and unlock from its restored TPM, and M2 a repository restore performed after a key rotation ([14](14-milestones.md)).

## 8. Data safety rules

1. A volume is attached read-write to at most one running workload; the attachment epoch in etcd, the LV activation / DRBD primary role (one node at a time; dual-primary is never configured) / RBD exclusive lock on the host, and the VMM's open are all checked. Disagreement stops the attach.
2. Deletion is two-phase: `deletionRequestedAt` → finalizers → backend delete after a configurable grace (default 24 h for volumes and buckets, 0 for sandbox scratch). The grace is skippable only with an explicit flag and permission.
3. Thin provisioning is never allowed to overrun silently: pools have hard refusal thresholds, and the scheduler accounts committed as well as allocated capacity.
4. Every backend object carries the owning UID marker; cleanup acts only on marked objects ([02](02-architecture.md) §5).
5. Encryption keys are separate objects from data; deleting a key is its own audited action.

## 9. Failure matrix

| Failure | Single | Pair + witness | Ceph |
|---|---|---|---|
| One data disk fails | Resources on it are lost unless backed up; the UI names them. | Affected volumes continue on the peer; `degraded` until the disk is replaced and resynced. | OSD out; recovery to other hosts. |
| One host fails | Outage until it returns. | After confirmed fencing, VMs restart on the peer; file/object fail over. The survivor then holds the **only** copy: volumes show `degraded (1 of 2 copies)` and keep writing unless `degradedWrites: block` (§4.2); a second failure before resync loses those writes. | VMs restart elsewhere after fencing; pools stay active with two of three copies. |
| Witness fails | n/a | No impact while both nodes are up; a subsequent node failure cannot be survived automatically. Alert immediately. | n/a |
| Inter-node storage link fails | n/a | The node that still reaches the witness keeps quorum; the other freezes I/O. | Standard Ceph partition handling; monitors arbitrate. |
| Thin pool near full | Cannot happen by overcommit with the default (off). With overcommit enabled: creates refused at the threshold; alert; at exhaustion writes fail immediately (`--errorwhenfull y`) and the affected VMs are paused on the I/O error, not left queueing. | Same per node. | Pool full ratios enforced by Ceph. |
