# ADR-0002: Bundled etcd as the only control-plane state store

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

The control plane needs a store that survives node loss, supports compare-and-swap transactions for quota, placement, idempotency and ownership, and can start as one member on one server and grow without a migration.

## Decision drivers

- One server first; two nodes plus witness; three or more.
- No external database for the operator to run.
- Linearizable transactions and leases; watch streams for reconcilers.
- Membership changes that Atlas can drive safely itself.

## Considered options

1. PostgreSQL with streaming replication and an external failover manager.
2. An embedded Raft library with a custom state machine.
3. Bundled etcd managed by Atlas.
4. A distributed SQL database.

## Decision outcome

Option 3. Atlas ships and manages etcd: one voter on the first node; a second node joins as a learner; with a witness, members are promoted one at a time to three voters. etcd learners are non-voting members intended for exactly this kind of safe growth (https://etcd.io/docs/v3.6/learning/design-learner/), and membership is reconfigured one member at a time (https://etcd.io/docs/v3.6/op-guide/runtime-configuration/).

Only control-plane state lives in etcd. Logs, metrics, blobs, images, audit segments and high-churn runtime status do not ([02](../02-architecture.md) §4.1). All access goes through `atlas-store`, which exposes typed transactions and hides etcd types.

### Consequences

- Good: one consensus system, well understood, with learners, leases, watches and multi-key transactions.
- Good: the same store from one node to many; no data migration at any topology step.
- Bad: **size and request limits, and above all retention.** The default storage quota is 2 GiB with 8 GiB as the suggested maximum, and requests are limited to 1.5 MiB (https://etcd.io/docs/v3.6/dev-guide/limit/). At 200 creates/s a day is 17.28 million creates, which leaves about 497 bytes per create for the whole database: nothing may be retained per create. Hence sandbox create stores no 24-hour idempotency record (only a compact replay-index entry for the sandbox's lifetime plus ten minutes) and no Operation, the lifetime write budget per sandbox is 5 KiB over four transactions, and Atlas compacts explicitly every minute to keep ten minutes of history (etcd's periodic auto-compaction at that retention can leave nearly twenty) ([02](../02-architecture.md) §4.1).
- Bad: **one writer per key.** To stop a writer overwriting another's fields from a stale read, each resource is three keys (`res/` by the API, `place/` by the scheduler, `stat/` by the controller), and counters are aggregated per key within a batch because etcd rejects a transaction that writes one key twice.
- Bad: **two nodes are not highly available** for the control plane; the pair needs the witness. A two-node cluster without a witness is supported only as "one voter plus one learner" and is described to the operator as not HA.
- Bad: **write latency is on the sandbox hot path.** The design limits a sandbox to four small transactions in its lifetime (one on the synchronous create path) and batches placements through a single-writer scheduler ([02](../02-architecture.md) §4.4). The M1 load gate (200 creates/s sustained, 500/s burst, and a 24-hour run on a pre-aged store through compaction and defragmentation) confirms it; etcd's published benchmarks are a different workload and are not evidence for this one.
- **Fallback if the load gate fails:** node-local admission. The scheduler grants each node a capacity lease (a reserved slice of quota and resources, with a fencing token and expiry) in one transaction; the node agent admits sandboxes against its lease without a per-sandbox write, and reports them in batches. This trades exact global quota at every instant for bounded over-admission (never beyond the lease). It is designed in `atlas-store`'s interface from the start so adopting it is not a rewrite, but it is not built unless the gate requires it.
- **A store can go backwards.** A restored snapshot or a promoted learner may predate work that hosts have already done. Every restore goes through snapshot-restore, which gives the store a new identity (a forced restart of the old data directory does not), and starts a new recovery generation in which the old authority is fenced first, destructive reconcilers are disabled, newer host artifacts are adopted rather than deleted, and revocations made after the snapshot are replayed from the audit log ([02](../02-architecture.md) §7.2).
- The `Store` trait has an in-memory implementation used by simulation tests; it is the only other implementation.

## Pros and cons of the options

**PostgreSQL.** Rich queries. Needs an external failover manager and fencing of its own; that is a second HA system to get right, and it reproduces the single-database failure mode the plan is avoiding.

**Embedded Raft.** No separate process. Atlas would own snapshotting, membership change and storage-engine correctness — years of hardening that etcd already has.

**Distributed SQL.** Scales further than needed and does not run sensibly on one small server or a two-node pair.
