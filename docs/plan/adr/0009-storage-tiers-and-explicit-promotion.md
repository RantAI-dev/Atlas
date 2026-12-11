# ADR-0009: Storage tiers by deployment size with explicit promotion

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Atlas offers block, file and S3 object storage from one server upward. A distributed store is the right answer at three or more nodes and the wrong one on a single server. How does the platform provide all three services at every size, and how does data move when the deployment grows?

## Decision drivers

- A single server must run all three services with little overhead.
- Distributed storage must have real failure domains before it holds data.
- Data must never move, change durability or change semantics without the operator asking.
- The S3 surface that is supported must be stated, not implied.

## Considered options

1. Ceph at every size, including one node.
2. External storage only (adapters to systems the operator already has).
3. Tiered backends chosen by deployment size, behind one resource model, with explicit promotion between them.

## Decision outcome

Option 3 ([05](../05-storage.md)).

| Service | One node | Three or more nodes |
|---|---|---|
| VM block | LVM thin volumes | Ceph RBD |
| File | NFSv4 exports on XFS | CephFS behind NFS gateways |
| Object | VersityGW (Apache-2.0 S3 gateway over a POSIX filesystem, https://github.com/versity/versitygw) | Ceph RGW |
| Sandbox rootfs and memory | XFS reflink copy-on-write, node-local | Same, plus a snapshot store for cross-node resume |

Ceph is used only with at least three hosts as failure domains, in line with its recommendation of "at least three Ceph Monitors to ensure high availability" (https://docs.ceph.com/en/latest/rados/configuration/mon-config-ref/). Two nodes are covered by [ADR-0010](0010-two-node-storage-ha-drbd.md).

**Promotion is explicit and per resource**: copy → verify → switch → retain the old copy until the operator deletes it (a reminder after seven days; never an automatic deletion). Nothing is promoted automatically when nodes are added.

The switch has one durable **decision record**. Before it, the source is authoritative and abort is free. After it, the target is authoritative, the source is a point-in-time copy at cutover, and going back is a new promotion in the other direction — not a pointer flip — because the source is stale from the target's first write. Live volumes use a persistent block-write bitmap and a quiesce, flush and source-fence before the record is written; shares and buckets are verified against a manifest of content digests and metadata, not ETags ([05](../05-storage.md) §5).

The supported S3 operation matrix is published per backend and generated from conformance runs.

### Consequences

- Good: a single server is not burdened with a distributed store; a cluster gets one.
- Good: resource APIs are the same at every size; the backend is a `class`.
- Good: growth never silently rewrites data.
- Bad: two implementations per service, with different feature sets — most visibly for S3, where the single-node gateway supports fewer operations (R-S3).
- Bad: promotion is a substantial feature with its own failure modes (R-S4); clients of a promoted share must remount, and some bucket credentials may need rotation.
- Bad: Atlas operates the storage daemons itself rather than adopting their orchestrators (R-S2).

## Pros and cons of the options

**Ceph everywhere.** One backend. On one host it has no failure domain, takes memory and CPU from GPU workloads, and invites operators to believe they have redundancy.

**External storage only.** Least to build. It makes Atlas an adapter layer rather than a storage platform, which the product definition rules out.
