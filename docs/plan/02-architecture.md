# 02 — Architecture

This document fixes the components, the process model, the state layout, the reconcilers, the failure and security models, and how a deployment grows from one node to many. Workload-specific detail lives in [03](03-atlas-vmm.md)–[07](07-gpu-and-model-serving-seam.md).

## 1. Components

```
                         clients: console SPA · CLI · Atlas SDK · E2B SDK · S3/NFS clients
                                          │
        ┌─────────────────────────────────┼─────────────────────────────────────────┐
        │ control node(s)                 ▼                                         │
        │   atlasd api ──────── atlasd scheduler (leader) ── atlasd controller (leader)
        │      │  │                         │                       │               │
        │      │  └──────────────► etcd (bundled, 1 → 3 voters) ◄───┘               │
        │      │ agent sessions (gRPC bidi, mTLS, agent-initiated)                  │
        └──────┼────────────────────────────────────────────────────────────────────┘
               │
        ┌──────┼───────────────────────────── every host ────────────────────────────┐
        │   atlas-agent (unprivileged) ──unix socket──► atlas-hostexec (privileged, narrow)
        │      │                                             │                       │
        │      ├─ sandbox runtime ─► atlas-vmm (1 per sandbox/VM, own cgroup + jail) │
        │      ├─ net: eBPF maps, OVN chassis        atlas-console (1 per VM with a display)
        │      ├─ storage: cubecow, LVM-thin, DRBD, Ceph client                      │
        │      ├─ atlas-egress (L7 egress proxy)     atlas-proxy (ingress data plane) │
        │      └─ local journal (redb) + metrics endpoint                            │
        └────────────────────────────────────────────────────────────────────────────┘
```

| Component | Binary / unit | Privilege | Role |
|---|---|---|---|
| API | `atlasd` role `api`, unit `atlas-api.service` | user `atlas-cp` | REST + OpenAPI, E2B-compatible endpoint, authn, Cedar authz, idempotency, console/WebSocket proxying, terminates agent sessions, serves the UI's static files. Stateless; any number of instances. |
| Scheduler | `atlasd` role `scheduler`, `atlas-scheduler.service` | user `atlas-cp` | Admission (quota) and placement. Single writer, elected by etcd lease. |
| Controllers | `atlasd` role `controller`, `atlas-controller.service` | user `atlas-cp` | All reconcilers (§5). Single active set, elected by etcd lease. |
| State | `etcd` (bundled, pinned minor), `atlas-etcd.service` | user `etcd` | The only source of truth for desired and observed resource state. |
| Host agent | `atlas-agent`, `atlas-agent.service` | user `atlas` | Dials the control plane, executes commands, journals results, reports inventory and status. Holds no long-lived cluster credentials beyond its host certificate. |
| Host executor | `atlas-hostexec`, `atlas-hostexec.service` | root, capability-bounded, seccomp | The only root process Atlas adds. Fixed set of typed verbs (§8.3). No shell, no arbitrary paths. |
| VMM | `atlas-vmm`, transient unit `atlas-vm-<uid>.scope` | per-workload uid, jailed | One process per sandbox or VM ([03](03-atlas-vmm.md)). |
| Console helper | `atlas-console`, transient unit | per-workload uid | Out-of-process RFB server over a Unix socket, reading the framebuffer through shared memory ([03](03-atlas-vmm.md) §5.3). |
| Egress proxy | `atlas-egress`, per host | user `atlas-egress`, `CAP_NET_ADMIN` for TPROXY | Tenant-aware L7 egress ([06](06-networking.md) §4). |
| Ingress proxy | `atlas-proxy`, on ingress-role hosts | user `atlas-proxy` | Sandbox port routing, gateway routes, WebSocket; node-to-node hop over mTLS ([06](06-networking.md) §5). |
| Third-party daemons | OVS/OVN, swtpm, nfsd or NFS-Ganesha, VersityGW, DRBD, Ceph | their own users | Managed by Atlas as systemd units; configuration is generated, never hand-edited. |

`atlasd` is **one versioned binary**; roles are separate processes of it so that a scheduler crash does not take the API down, and so that a single-node install is three small units rather than one opaque one. Role selection is a command-line argument set by the unit file, not a runtime toggle.

### Why these boundaries

- **Agent-initiated sessions.** Hosts open the connection; the control plane never needs inbound access to a root-owned listener on a host. A host behind NAT or a firewall still works.
- **Unprivileged agent, narrow root executor.** The component that parses network input (the agent) does not hold root. The component that holds root (`atlas-hostexec`) parses only a small, typed, local protocol from one authenticated peer.
- **Single-writer scheduler.** Quota and placement are decided by one elected writer that batches etcd transactions (§4.4), which removes hot-key contention on node capacity at high sandbox create rates.

## 2. Request paths

### 2.1 Sandbox create (hot path)

```
SDK ─► atlasd api: authn (API key) → Cedar → audit intent (group-committed)
         └─► scheduler leader: create + admit + place (1 batched etcd txn)
                └─► api instance holding the node session
                       └─► atlas-agent: CreateSandbox{cmdId, uid, generation, placementEpoch, issuerToken, deadline}
                              ├─ cubecow clone (rootfs, memory)        FICLONE, no data copy
                              ├─ TAP from pool, eBPF policy loaded, then attached
                              ├─ atlas-vmm restore from template snapshot
                              └─ envd ready over vsock probe
         ◄── 201 {sandboxId, …}        status=running is written to etcd asynchronously
```

Exactly one etcd write is on the synchronous path, plus one group-committed audit append ([09](09-observability-and-operations.md) §4); both are inside the latency budget in [04-sandboxes.md](04-sandboxes.md) §7. A successful fast create does not produce an `Operation` object; a create that outlives its deadline is converted to one.

If any process dies after the etcd write, the sandbox controller sees a placement without a `running` status past the deadline. It then **observes before it decides** (§3, "Ambiguous outcomes"): it asks the agent what exists for that UID and epoch, and only then re-issues the command, adopts the running sandbox, or releases the reservation. A reservation is never released on a timeout alone.

### 2.2 Long-running actions

Everything that is not a tens-of-milliseconds call (VM create, volume promotion, node drain, upgrade, HA recovery) returns `202` with an `Operation` (§4.3). The controller advances it step by step; each step is idempotent and records its result before the next begins.

## 3. Host protocol

Transport: gRPC over HTTP/2, mTLS, **dialled by the agent**. Crate `atlas-hostproto` holds the protobuf definitions.

| Aspect | Design |
|---|---|
| Enrollment | Operator creates a single-use enrollment token (TTL 15 min, bound to an expected host fingerprint if supplied). The agent presents it once with a CSR and receives a host certificate (SPIFFE-style URI SAN `spiffe://<cluster-id>/node/<nodeId>`) and the cluster CA bundle. The token is consumed in the same etcd transaction that creates the `Node`. |
| Certificate rotation | Host certificates live 24 h and are renewed at half-life over the existing session. A host that misses renewal for longer than the certificate lifetime must re-enroll. Cluster CA rotation is a two-phase Operation (trust new → issue new → distrust old). |
| Endpoints | At enrollment the agent receives the list of API endpoints (every control node, plus the management VIP when one is configured, §9.5); the list is refreshed over the session. The agent tries them in order with jittered backoff. |
| Session | One bidirectional stream per agent: `Hello{nodeId, incarnation, bootId, journalEpoch, agentVersion, capabilities, journalHighWater, highestStoreRevisionSeen, recoveryGeneration}` → the server assigns a `sessionGeneration` (monotonic per node, stored in etcd) and replies with the commands it believes outstanding. A new session invalidates the previous one: results arriving on an older `sessionGeneration` are rejected. Keepalive 5 s; the API instance that holds the stream renews the node's liveness lease in etcd (TTL 15 s). |
| Command envelope | `{cmdId = (opId, stepId), resourceUid, expectedGeneration, placementEpoch, nodeIncarnation, issuerRole, issuerToken, issuedAtRevision, deadline, grant?, payload}`. The agent rejects a command when: `nodeIncarnation` is not its own; `issuerToken` is lower than the highest it has journaled for that `issuerRole` (a deposed leader); `placementEpoch` is older than the one journaled for the resource; or the deadline has passed. `grant` is the signed operation grant required by destructive verbs (§8.3). |
| Journal: intent before effect | For every command the agent appends `intent{cmdId, uid, epoch}` and fsyncs **before** the first side effect, then `result{cmdId, outcome}` after the last. The journal is a redb file under `/var/lib/atlas/agent/journal`. An intent without a result after a crash is an *ambiguous* command. |
| Effect identity | Every side effect is keyed by `(resourceUid, placementEpoch)` and leaves an identity marker (§5). Re-executing a command first observes the markers and converges; it never creates a second instance. |
| Ambiguous outcomes | A command whose result is unknown (deadline passed, session lost, intent without result) is resolved by `Observe{uid, epoch}`, which returns what exists on the host from the markers, not from the journal. `Observe` takes the agent's per-resource lock, so it cannot interleave with a command for the same UID that is still executing: it waits for it (bounded) or answers `in-progress`. An empty observation alone is not grounds to free capacity, because a command the agent accepted may still be queued or retried. Before releasing, the controller sends `Revoke{cmdId}`, which the agent journals; a revoked command that later reaches execution is refused. Capacity is freed only after the `Revoke` is acknowledged **and** a following `Observe` is empty. If the node cannot be asked, the reservation stays held until the node answers or is fenced (§7.1). |
| Result delivery | Results are acknowledged by the server with the etcd revision at which they were recorded. The agent keeps a result until acknowledged and for 24 h after; it replays unacknowledged results on reconnect. |
| Journal loss | If the journal is missing or fails its checksum, the agent starts a new `journalEpoch`, refuses all commands except `Observe` and inventory, and reports every marked artifact. The controller treats all commands outstanding for that node as ambiguous and reconciles from the inventory before normal service resumes. |
| Inventory | On connect and every 60 s, plus on udev/netlink change: CPUs, memory, NUMA, hugepages, NICs, disks, GPUs and IOMMU groups, KVM capabilities, kernel/image version, and the set of resource UIDs it is running. |
| Version skew | Agent and control plane must be within one minor version (N / N−1). `Hello` carries a capability list; the control plane sends only commands the agent advertises. |
| Session routing | The API instance writes `/atlas/v1/sessions/<nodeId> → <apiInstanceAddr>` under the node lease. Other instances forward commands to it over an internal mTLS gRPC service. |

## 4. State

### 4.1 What lives where

| Data | Store | Why |
|---|---|---|
| Resource spec/status, operations, idempotency records, quota counters, placement, leases, policies | etcd | Needs linearizable compare-and-swap. |
| Secrets (ciphertext only) | etcd, envelope-encrypted | Small; needs the same consistency as the resources that reference them. |
| Agent command results, in-flight step state | Host-local journal (redb) | Must survive control-plane loss and agent restart. |
| Metrics | Prometheus-compatible TSDB (optional VictoriaMetrics) | High-volume, lossy-tolerant. Never in etcd. |
| Logs | journald (bounded) → optional VictoriaLogs | Same. |
| Tenant audit log | Append-only segment files, shipped to a system bucket ([09](09-observability-and-operations.md) §4) | Must not share fate or retention with debug logs. |
| Images, templates, snapshots, backups, model artifacts | Storage platform ([05](05-storage.md)) | Blobs. etcd holds only their metadata and content digests. |

**etcd budget.** The default backend quota is 2 GiB and the suggested maximum is 8 GiB, with a default request limit of 1.5 MiB (https://etcd.io/docs/v3.6/dev-guide/limit/). Atlas sets the quota to 8 GiB and caps any single object at 256 KiB (enforced in `atlas-store`). Throughput is not the binding constraint; **retention is**. At the design load of 200 creates/s:

| Quantity | Arithmetic | Consequence for the design |
|---|---|---|
| Creates per day | 200 × 86,400 = 17.28 million | Nothing may be retained per create for a day. 8 GiB ÷ 17.28 M ≈ 497 bytes per create for the *whole* database. |
| Per-create idempotency records | would be 17.28 M live keys at a 24 h TTL | Sandbox create keeps a compact replay-index entry (≈ 150 bytes) only for the sandbox's lifetime plus 10 minutes (§6). Its population is bounded by the live sandboxes plus a 10-minute tail: 200/s × 600 s = 120,000 entries ≈ 18 MiB. |
| Per-create Operations | would be 518 M objects at 30-day retention | Fast creates produce no Operation (§2.1). A create that outlives its deadline is converted to one; those are kept **1 hour** after completion, not 30 days (at a 0.1 % conversion rate, 30 days would retain 518,400 objects; 1 hour retains 720), and a conversion rate above 0.1 % raises an alert. |
| Bytes written per sandbox lifetime | Four transactions. **Create-and-place** ≈ 2.1 KiB (object 1.0, placement 0.2, node index 0.1, one node-capacity key 0.2, two quota keys 0.3, and when used a replay-index entry 0.15 and a name index 0.1 — at 200/s most batches hold one item, so the counter keys are rewritten per create, not amortized). **Status** ≈ 0.2 KiB. **Deletion request** ≈ 1.0 KiB (the object is rewritten with `deletionRequestedAt`). **Removal** ≈ 1.1 KiB (key deletions, the three counter keys, the replay-index entry rewritten as `deleted`, and later its lease-expiry deletion). Total ≈ 4.4 KiB → budget **≤ 5 KiB** | 200/s × 5 KiB ≈ 1 MiB/s of new revisions. |
| MVCC history between compactions | 1 MiB/s × retained history | etcd's periodic auto-compaction with a 10-minute retention compacts only every 10 minutes, so history can approach **20** minutes (≈ 1.2 GiB) (https://etcd.io/docs/v3.6/op-guide/maintenance/). Atlas does not use it: the controller issues an explicit compaction every 60 s to the revision it recorded 10 minutes earlier, which bounds history at 11 minutes ≈ 660 MiB at design load. List and watch cursors older than that return `410 cursor_expired`. |
| Live sandbox objects | bounded by host capacity, not by rate | 100,000 live sandboxes ≈ 150 MiB. |
| Other steady writers, budgeted separately | Audit checkpoints: one ≈ 0.3 KiB key per producer overwritten every 10 s. Console tickets: two small writes per console open. Measured-quota settlement: at most one write per project per 60 s. Idempotency records for non-sandbox mutations: 24 h each, bounded by the mutation rate limits (design figure 20/s cluster-wide → ≤ 1.73 M records ≈ 350 MiB). Sandbox lifecycle verbs (pause, resume, kill, timeout) are idempotent by target state and store no record. | Each has its own alarm; the M1 gate measures the whole mix, not only creates. |

Defragmentation is scheduled one member at a time; alarms fire at 60 % of quota and the API refuses new creates at 85 % (existing workloads and deletes continue), so the `NOSPACE` alarm is never reached in normal operation. A defragmentation blocks the member it runs on, so it is done on followers first and on the leader after a leadership move. These figures are budgets to be **measured** — both the logical in-use size and the physical file size, which differ until defragmentation: encoded object sizes are asserted in tests, and M1 includes a pre-aged 24-hour steady-state run through compaction, defragmentation and a quota-alarm drill ([14](14-milestones.md) M1).

### 4.2 Resource model

Every resource is `{apiVersion, kind, metadata, spec, status}`:

```jsonc
{
  "kind": "sandbox",
  "metadata": {
    "uid": "sbx_01jh…",            // immutable, prefix + 26-char lowercase ULID
    "name": "optional-human-name", // unique within project when present
    "tenant": "ten_…", "project": "prj_…",
    "generation": 7,               // bumped on every spec change
    "resourceVersion": "184467",   // etcd mod_revision, opaque to clients
    "createdAt": "2026-12-11T08:30:00.000Z",
    "deletionRequestedAt": null,   // set → finalizers run → object removed
    "finalizers": ["network", "storage"],
    "labels": {}
  },
  "spec":   { /* desired */ },
  "status": { "observedGeneration": 7, "phase": "running",
              "placement": {"nodeId": "node_…", "epoch": 3},
              "conditions": [ {"type": "ready", "status": true, "reason": "…", "at": "…"} ] }
}
```

The API presents one object; the store holds it as **three keys with one writer each**, so that no writer can overwrite another's fields from a stale read:

| Part | Key | Sole writer | Concurrency rule |
|---|---|---|---|
| `metadata` + `spec` | `res/…/<uid>` | API (on behalf of clients) | CAS on its own `mod_revision` (the `resourceVersion`). |
| `status.placement` and the reservation | `place/…/<uid>` | Scheduler leader | Leader token compare plus CAS on its own `mod_revision`. |
| The rest of `status` | `stat/…/<uid>` | Controller leader (from agent reports) | Leader token compare; carries the `observedGeneration` and placement epoch it describes. |

The three keys live under disjoint prefixes, so a read is one read-only transaction of three range requests, answered at a single revision; a list is the same three ranges over the same UID bounds. `status.observedGeneration < metadata.generation` means "not yet converged" and the UI shows it as such. Deletion is requested by the API on `res/` (`deletionRequestedAt`); the scheduler releases the reservation in `place/` only after the controller has recorded that finalizers ran.

Two numbers must not be confused. `metadata.resourceVersion` is the `mod_revision` of `res/` and is the precondition for **spec updates** only. List and watch **cursors** are the store revision of the read; a watch covers all three prefixes from that revision, so it advances through placement-only and status-only changes, which never touch `res/`.

The one-writer rule has two stated exceptions, both in the scheduler's own transactions and both guarded by an exact compare: it **creates** `res/` for a sandbox from the object the API validated (compare: the key does not exist), and it **deletes** `res/` and `stat/` at removal (compare: the deletion-marked revision). It never rewrites another writer's key. Status writes are conditional on the object still existing at the epoch they describe (§4.4), so a late agent result cannot recreate the status of a removed resource.

### 4.3 Key layout

Prefix `/atlas/v1/`. Values are protobuf with a one-byte schema version prefix (JSON only for human-edited cluster config).

| Key | Value | Notes |
|---|---|---|
| `cluster/config` | cluster settings, feature gates | CAS on revision. |
| `cluster/ca/<serial>` | CA certificate (public) | Private key is not in etcd (§8.4). |
| `cluster/members/<memberId>` | etcd member intent (voter / learner / witness) | Drives the membership reconciler (§9). |
| `leader/<role>` | leader identity | Created under a lease; its `create_revision` is the **fencing token** every leader-only txn compares against. |
| `nodes/<nodeId>` | `Node` spec/status | `status.incarnation` bumps on enrollment and on fence. |
| `nodes/<nodeId>/alive` | empty | Under a 15 s lease renewed by the API instance holding the session. |
| `sessions/<nodeId>` | API instance address | Same lease. |
| `tenants/<ten>` · `projects/<ten>/<prj>` | tenancy objects | |
| `res/<kind>/<ten>/<prj>/<uid>` | metadata + spec | Written by the API only. Cluster-scoped kinds use `res/<kind>/_/_/<uid>`. |
| `place/<kind>/<ten>/<prj>/<uid>` | `{nodeId, epoch, attachmentRevision, reservationId, reserved amounts, resumeClaim?}` | Written by the scheduler leader only. `attachmentRevision` increases on every volume or NIC attach and detach; fencing and release evidence is bound to it (§7.1). |
| `release/<kind>/<uid>/<epoch>` | `{opId, source, target, attachmentRevision}` | The source's acknowledged release for one named operation (migration, resume). Consumed by the ownership transaction or deleted by the abort transaction; never both (§4.4). |
| `stat/<kind>/<ten>/<prj>/<uid>` | status other than placement | Written by the controller leader only. |
| `idx/name/<kind>/<ten>/<prj>/<name>` | `uid` | Written in the same txn as the resource; guarantees name uniqueness. |
| `idx/node/<nodeId>/<kind>/<uid>` | placement epoch | What should be on a node. Written only by the scheduler leader. |
| `cap/<nodeId>` | allocated CPU / memory / GPU / disk counters | Written only by the scheduler leader. |
| `quota/<ten>/<prj>` · `quota/<ten>/_` | per dimension: `reserved`, `committed` | Project and tenant ceilings are separate keys. Written only by the scheduler leader ([08](08-api-sdk-auth-tenancy.md) §5). The quota reconciler detects drift and *requests* a repair from the scheduler; it does not write these keys. |
| `lease/cap/<nodeId>/<leaseId>` | capacity lease (fallback mode only, ADR-0002) | Charged to `reserved` when granted; settled or expired only after the node reports or is fenced. |
| `ops/<ten>/<opId>` | `Operation` | Steps, state, error, owner controller, blocking reason. Retained 30 days after completion; 1 hour for Operations converted from a sandbox create (§4.1). |
| `idem/<ten>/<prj>/<sha256(principal ‖ key)>` | `{requestHash, opId or resource ref}` | Under a 24 h lease. Not used for sandbox create (§6). |
| `idem/sbx/<ten>/<prj>/<sha256(principal ‖ key)>` | `{uid, requestHash, state: live \| deleted}` | Replay index for sandbox create. Written in the create transaction; kept while the sandbox exists; rewritten as `deleted` under a 10-minute lease at removal (§6). |
| `policy/<ten>/<policyId>` | Cedar policy text + compiled hash | `policy/_/…` for cluster policies. |
| `apikeys/<keyId>` | `{hash, tenant, project, scopes, expiresAt}` | Key ID is the public half of the key. |
| `secrets/<ten>/<prj>/<secretId>` | envelope-encrypted blob | |
| `fence/host/<hostId>/<incarnation>` | power-fence proof: method, BMC identity, read-back evidence, actor, time | Keyed by the **physical host identity** (system UUID recorded at enrollment), not the node name. Immutable once `confirmed`. |
| `excl/<kind>/<uid>/<epoch>` | per-workload exclusion proof: the `attachmentRevision` it covers, the complete attachment set and one proof per attachment | Valid only for that workload, placement epoch and attachment revision (§7.1). |
| `cluster/recovery` | `{generation, mode, restoredRevision}` | Bumped by every store restore (§7.2). |
| `audit/ckpt/<producerId>` | latest signed audit checkpoint `{seq, chainHash, signature}` | Overwritten every 10 s by the controller leader; history lives in the audit log ([09](09-observability-and-operations.md) §4). |
| `ticket/console/<ticketId>` | single-use console ticket | 30 s lease; deleted by the redeeming transaction ([03](03-atlas-vmm.md) §5.3). |
| `net/…` · `stor/…` | allocator state (IP blocks, VNI, host ports, DRBD minors/ports) | CAS allocators. |

Listing is by prefix with etcd pagination; `nextCursor` in the API is an opaque encoding of the last key and the snapshot revision.

### 4.4 Transactions

| Use | Transaction shape |
|---|---|
| Create with unique name | `If(version(idx/name/…)==0) Then(put res/…, put idx/name/…)` |
| Spec update | `If(mod_revision(res/…)==resourceVersion) Then(put res/… with generation+1)` |
| Idempotent mutation | `If(version(idem/…)==0) Then(put idem/…, put ops/…, mutation…) Else(get idem/…)` → same request hash, same principal and still authorized returns the stored result; anything else is rejected (§6). |
| Sandbox create + admission + placement | Scheduler leader only. One transaction per batch: `If(create_revision(leader/scheduler)==myToken ∧ for each item: version(res/<uid>)==0 ∧ [version(idem/sbx/…)==0] ∧ [version(idx/name/…)==0]) Then(for each item: put res/…, put place/…, put idx/node/…, [put idem/sbx/…], [put idx/name/…]; one put per touched cap/<node> and quota/… key carrying the **summed** deltas of the batch)`. etcd rejects a transaction that writes one key twice, so counters are aggregated per key before the transaction is built, and items are **coalesced** first: two submissions with the same replay fingerprint or the same name never enter one transaction — the later one waits for the earlier one's outcome and is then answered as a replay or a name conflict. |
| Placement of an existing resource (VM, Service instance, re-placement) | `If(leader token ∧ mod_revision(place/<uid>)==seen ∧ mod_revision(res/<uid>)==seen) Then(put place/…, put idx/node/…, aggregated cap/quota puts)`. The `res/` compare makes a concurrent spec change or deletion request fail the placement instead of being ignored. |
| Sandbox removal | Scheduler leader only, after the agent's teardown result has been relayed by the controller: `If(leader token ∧ mod_revision(res/<uid>)==the deletion-marked revision ∧ mod_revision(place/<uid>)==seen) Then(delete res/…, place/…, stat/…, idx/…; rewrite idem/sbx/… as `deleted` under a 10-minute lease when the sandbox was created with an idempotency key; aggregated cap/quota puts)`. Removing keys is the one case where the scheduler touches `res/` and `stat/`; it is safe because the compare pins the exact deletion-marked revision, so nothing can be lost from a stale read. Kinds with data-bearing finalizers (VMs, volumes) go through the Operation path instead. |
| Leader-only controller write | `If(leader token ∧ version(res/<uid>) > 0 ∧ mod_revision(place/<uid>) == the placement the report describes ∧ CAS on stat/<uid>)`. A deposed leader's writes fail atomically, and a result that arrives after removal or after a re-placement writes nothing. |
| Ownership move (migration, HA restart, cross-node resume) | `If(leader token ∧ mod_revision(place/<uid>) == seen [epoch N, attachmentRevision A] ∧ evidence) Then(place = {target, epoch N+1}, move idx/node, aggregated cap puts, delete release/<uid>/<N>)`. *Evidence* is a compare on exactly one of: `release/<uid>/<N>` naming **this** operation, source, target and A; `fence/host/<hostId>/<incarnation>` confirmed; or `excl/<uid>/<N>` complete for A (§7.1). A hot-plug after the evidence was gathered changes A and fails the transaction. |
| Abort of an ownership move | `If(leader token ∧ mod_revision(place/<uid>) == seen) Then(delete release/<uid>/<N>, record abort on the Operation)`. Commit and abort both compare the same placement revision and both remove the release key, so exactly one of them can succeed, and a release from an aborted attempt can never satisfy a later move. The source re-acquires storage and resumes only after it has **seen** the abort. |

**Batching.** Up to 32 creates per transaction, flushed every 2 ms or when full. A full batch is at most 32 × 4 puts plus the aggregated counter keys; Atlas runs etcd with `--max-txn-ops=512` (the default is 128: https://etcd.io/docs/v3.6/op-guide/configuration/).

**Per-item failures.** The leader admits from an in-memory view, so the only expected compare failures are loss of leadership and a UID or name that already exists (an idempotent replay or a name race). On a failed batch the leader re-reads the items' keys, answers replays from the existing objects, drops the conflicting items and resubmits the rest; it never retries blindly.

**Leader view.** A new leader builds its view from one consistent range read at revision *R* of `place/`, `cap/`, `quota/`, `lease/` and `nodes/`, then watches from *R + 1*. It serves no admission until the watch is established. A watch that is cancelled by compaction forces a rebuild.

**Design load.** 200 sandbox creates/s sustained and 500/s burst cluster-wide, at four small etcd transactions per sandbox lifetime (create-and-place, status, deletion request, removal), of which only the first is on the synchronous create path. etcd's published benchmarks (https://etcd.io/docs/v3.6/op-guide/performance/) use a different workload and are not evidence for this one; the serialized transaction is tested against a real etcd in CI, and capacity is confirmed by the M1 load gate on one voter and, separately, on three. If the gate fails, the fallback is node-local admission against capacity leases granted by the scheduler ([ADR-0002](adr/0002-etcd-as-state-store.md), "consequences").

## 5. Reconcilers

All reconcilers live in crate `atlas-controllers`, run in the `controller` role, and share one framework (`atlas-reconcile`): a watch-driven work queue keyed by resource UID, level-triggered `reconcile(uid) → Result<Requeue>`, exponential backoff with jitter, per-kind concurrency limits, and a full resync every 10 minutes.

| Reconciler | Watches | Converges |
|---|---|---|
| `node` | `nodes/*`, `alive` leases, inventory | Node conditions (`ready`, `unreachable`, `draining`, `fenced`); capability matrix; schedulability. |
| `sandbox` | `res/sandbox` | Lifecycle phases, idle timeout → pause/kill, auto-resume requests, stuck `Scheduled`, finalizers. |
| `template` | `res/template`, node template caches | Build pipeline, per-node distribution, `templateReady` per node, GC of unreferenced baselines. |
| `snapshot` | `res/sandboxsnapshot`, `res/volumesnapshot` | Remote upload status, TTL expiry, reference-counted deletion. |
| `vm` | `res/vm` | Create/start/stop/migrate state machine, firmware and TPM state objects, console tickets. |
| `volume` | `res/volume`, attachments | Provision, attach/detach with exclusive-attach enforcement, resize, promotion between backends. |
| `fileshare` · `bucket` | storage resources | Exports, quotas, credentials, promotion. |
| `network` | `res/vpc|subnet|router|port|floatingip|securitygroup` | OVN northbound DB contents; IPAM; port bindings. |
| `egresspolicy` | `res/egresspolicy`, `res/secret` | Per-host eBPF policy maps and proxy rule sets (pushed via agents). |
| `service` · `gpu` | `res/service`, `res/gpuclaim`, GPU inventory | Service placement and restart; GPU binding state; claims. |
| `ha` | node conditions, `fence/*` | `ha.recover` Operations: fence → verify → re-place (§7). |
| `membership` | `cluster/members/*`, etcd member list | etcd learner add / promote / remove (§9). |
| `cert` | certificate expiries | Host, service and CA rotation. |
| `quota` | `quota/*`, resources | Recompute usage from resources hourly; on drift, alert and submit a repair request to the scheduler leader, which applies it in its own serialized stream. |
| `orphan` | agent inventory vs `idx/node/*` | See below. |
| `backup` | `res/backupplan`, `res/backuprun` | Schedules, retention, restore verification. |
| `upgrade` | `cluster/config.targetVersion` | Rolling upgrade Operation ([11](11-appliance-install-upgrade.md) §5). |
| `operation` | `ops/*` | Step execution, timeouts, blocked-state surfacing, retention (30 days after completion). |

**Orphan handling uses recorded identity, never inference.** Every host artifact Atlas creates carries the owning resource UID and generation, and resolves to a marker record with tenant, project, epoch and store revision (§7.2): systemd unit names (`atlas-vm-<uid>.scope`), an `user.atlas.uid` xattr on files and directories, an LVM tag `atlas:uid=<uid>`, a BPF map pin path containing the UID, an OVS `external_ids:atlas-uid`. The orphan reconciler acts only on artifacts that carry an Atlas identity marker whose UID is absent or tombstoned in etcd for longer than a grace period (10 min), and it destroys them through the same finalizer code path as a normal delete. Anything without a marker is reported as `unknown-artifact` and never touched.

Absence from the store is evidence only if the store has not gone backwards. The orphan reconciler is **disabled** whenever `cluster/recovery.mode` is not `normal` (§7.2), and it skips any artifact whose marker records a store revision higher than the current store's — such an artifact was created by a later history than the one now loaded.

## 6. Operations

An `Operation` is a durable resource:

```jsonc
{ "uid": "op_…", "kind": "vm.create", "target": "vm_…", "requestedBy": "user:…",
  "state": "running",        // pending | running | blocked | succeeded | failed | cancelling | cancelled
  "steps": [ {"id": "reserve", "state": "succeeded", "at": "…"},
             {"id": "provision-volume", "state": "running", "attempt": 2} ],
  "blocked": null,           // or {"reason": "fencing_unconfirmed", "detail": "…", "actions": ["confirm-power-off","retry-bmc"]}
  "error": null,             // or {code, message}
  "deadline": "…" }
```

- Each step is idempotent and keyed `{opId, stepId}`; retries carry the same key to the agent journal.
- `blocked` is a first-class state: the Operation is waiting for something only a person or an external system can provide, and it lists the allowed actions. The console shows blocked Operations in the global header.
- Cancellation is cooperative: steps declare whether they are cancellable and what their compensation is.
- **Idempotency.** Keys are supplied in the `Idempotency-Key` header and are unique per tenant, project and principal. The stored record holds a hash of the canonical request: method, path, **effective project**, and body. A replay is answered from the record only if the hash matches **and** the caller is the same principal **and** the caller is still authorized for the action now; otherwise it is rejected (`409 idempotency_key_reuse`, or the ordinary `403`/`404`). A replay never re-delivers a secret: responses that carry a one-time credential (API key creation, storage credentials, console tickets) replay as the resource without the secret and `secretDelivered: true`.
- **Sandbox create** cannot afford a 24-hour record per create (§4.1), and it must not derive the sandbox's identity from the key either: an identity derived from the key would be *reused* by a later create with the same key, so stale handles, grants and journal entries would address the successor. Replay lookup and identity are therefore separate:
  - the sandbox UID is always freshly generated; no two sandboxes ever share one;
  - when a key is supplied, the create transaction also writes a **replay-index entry** `idem/sbx/<ten>/<prj>/<sha256(principal ‖ key)>` → `{uid, requestHash}` (compare: the entry does not exist). The fingerprint is the full digest, scoped by tenant and project in the key path; it involves no cluster secret, so there is nothing to rotate;
  - a replay finds the entry and is answered with the existing sandbox only if the request hash matches (otherwise `409 idempotency_key_reuse`) **and** the caller would be allowed to make the same create now — the `sandbox:create` decision is re-evaluated, including every resource the request references — **and** may read that sandbox; otherwise the ordinary `403`/`404`;
  - a replayed create never returns the envd access token again; the client obtains one through the connect call, which is authorized at that moment;
  - at removal the entry is rewritten as `{uid, deleted}` under a 10-minute lease; a replay in that window gets `409 idempotency_target_deleted` with the UID, and only if the caller passes the same checks;
  - the window is therefore the sandbox's lifetime plus 10 minutes, not 24 hours. A retry that arrives later creates a new sandbox **with a new UID**. This is documented in the API reference, and clients that need a longer window put their own unique value in a metadata label and look the sandbox up by it before retrying.

## 7. Failure model

| Failure | Detection | Behaviour |
|---|---|---|
| API instance dies | systemd restart; agents reconnect to another instance | In-flight sync requests fail with `503` + `Retry-After`; idempotency keys make retry safe. |
| Scheduler or controller leader dies | lease expiry (10 s) | Another instance is elected; rebuilds its view from a consistent read at revision *R* and a watch from *R + 1* (§4.4). Writes from the old leader fail the fencing compare; commands it already sent are rejected by agents once they have seen the new leader's token. |
| etcd loses quorum | health check | Control plane is read-only-degraded: running workloads keep running, agents keep executing journaled work, no new placements. The console shows a cluster banner with the cause. |
| Agent crashes | systemd restart | VMM processes are in their own scopes and are not children of the agent; they survive. The agent re-adopts them by UID marker, resolves journal intents without results by observation (§3), and replays unacknowledged results. |
| Host reboots | new `bootId` in `Hello` | **Nothing starts by itself.** The agent starts a workload after boot only when the control plane confirms the placement at its current epoch for this node incarnation (§7.1, "Return to service"). |
| `atlas-hostexec` crashes | systemd restart | Verbs are idempotent; the agent retries the in-flight verb. |
| VMM process crashes | agent sees scope exit | Reported with exit reason; restart policy per workload. Sandbox: `errorReason` set. VM: restart if policy says so. |
| Host unreachable (control plane cannot see it) | `alive` lease expires → `unreachable` | Scheduler stops placing there. Nothing is restarted elsewhere until fencing is **confirmed** (§7.1). |
| Host isolated from control plane but still up | Agent side: no session for `selfFenceAfter` (default 60 s) | Agent stops HA-protected workloads and stops accepting new work; a hardware watchdog armed by the agent reboots the host if the agent itself is hung. This is defence in depth and is **not** treated as confirmation by the control plane. |
| Disk failure | SMART, I/O errors, backend health | Volume/pool condition degraded; on Ceph/DRBD the redundancy absorbs it; on single-node backends affected resources are marked failed with the device named. |
| Partial network failure between hosts | OVN BFD, agent probes | Node condition `degraded-network`; no automatic fencing on data-plane loss alone. |

### 7.1 Fencing and HA restart

**Lease expiry is never fencing.** A workload is restarted on another host only after its previous placement is confirmed dead or excluded. Writing a new placement epoch records who *should* own a workload; it stops nothing. Every recovery path therefore has two separate facts, both required: **evidence** that the old instance cannot act, and the **ownership CAS** that consumes that evidence (§4.4).

**Fault model.** Fencing in this section covers crash, hang, omission and partition faults of a host that was running Atlas software honestly. A host believed to be **compromised** is outside it: the response is power fence plus revocation of its certificates and storage credentials, and re-installation before readmission; verified exclusion (step 2) is not offered for a compromised host.

The `ha` reconciler runs this ladder inside an `ha.recover` Operation:

1. **Power fence (default and preferred).** Issue power-off through the host's BMC (Redfish first, IPMI fallback: https://www.dmtf.org/standards/redfish), then read power state back until it reports off for three consecutive reads. The proof is stored as `fence/host/<hostId>/<incarnation>` with the BMC's identity; the BMC address and credentials are bound to the host's system UUID at enrollment so a mis-cabled or re-addressed BMC cannot produce a proof for the wrong machine. A BMC that accepts the command while the state reads "on" is *unconfirmed*. Atlas also sets the host's power-restore policy to "stay off" where the BMC supports it.
2. **Verified exclusion (opt-in per cluster, off by default).** Used only when step 1 is unavailable, and only per workload. The proof `excl/<kind>/<uid>/<epoch>` lists the workload's **complete attachment set** — every volume and every NIC — at a stated `attachmentRevision`, and holds one proof per attachment. The ownership transaction compares that revision (§4.4), so a hot-plug after the proof was gathered invalidates it. One missing proof means no exclusion. A proof for one workload authorizes nothing for another on the same host.
   - *Storage*, enforced by the backend and **sustained until the host is readmitted**:
     - Ceph: the host's cephx key is disabled (so a new client instance cannot authenticate), the old client instances are blocklisted, and the blocklist is observed in the OSD map epoch acknowledged by the OSDs before the image lock is taken (the sequence Ceph documents for exclusive locks: https://docs.ceph.com/en/latest/rbd/rbd-exclusive-locks/). Host keys are per (host, tenant namespace) ([05](05-storage.md) §3), which bounds what a stale key could reach. Disabling a key does not invalidate service tickets already issued under it; they remain usable until they expire (https://docs.ceph.com/en/latest/rados/configuration/auth-config-ref/#time-to-live). The blocklist is therefore what excludes, and it must cover every client address and instance the host registered, be renewed until readmission instead of being left to its default expiry, and outlive the ticket lifetime; readmission issues a **new** key. Which addresses are covered, the ticket lifetime in force and the renewal are part of the recorded proof.
     - DRBD: the surviving node holds quorum with the tiebreaker **and** the peer's connection is administratively disconnected (dual-primary is never configured, [05](05-storage.md) §4.3); the peer, without quorum, has its I/O suspended and cannot be promoted ([05](05-storage.md) §4.3).
     - Local (unreplicated) volumes cannot be excluded; such workloads are power-fence-only.
   - *Network*: every NIC is on an OVN overlay network; the chassis is removed from the southbound database; every remaining chassis and gateway has acknowledged a drop rule for the fenced host's tunnel endpoints. A workload with a NIC on a provider (VLAN/flat) network is power-fence-only.
   - *Host condition.* Exclusion is offered for a workload only if **no** workload on that host has a provider-network NIC and no `host`-class Service runs there. Otherwise a co-located workload could relay the old instance's traffic off the host, and the whole host is power-fence-only.
   - *What it guarantees — narrower than a power fence, and named differently.* A workload recovered this way is **externally fenced**: the old instance can no longer read or write its volumes and can no longer reach anything outside the isolated host. It may still be running, and it can still exchange packets over a local logical switch with other workloads on that same host, all of which are themselves isolated and marked `unknown` (tenants see it). The agent self-fence (below) is the only thing that ends them before readmission. This is weaker than "at most one active instance", and the API, the console and the gate reports use the word `externally-fenced` for it, never `fenced`. Operators who cannot accept that leave the option off and get step 3.
3. **Blocked.** Otherwise the Operation enters `blocked(fencing_unconfirmed)`. It names the host, lists what was tried and why each step did not qualify, and offers: retry BMC, or a typed, audited operator attestation that the host is powered off (recorded as a power proof with the attesting principal).

**Agent self-fence.** An agent without a control-plane session for `selfFenceAfter` (default 60 s) stops HA-protected workloads; a hardware watchdog armed by the agent reboots the host if the agent is hung. This shortens the time an isolated instance lives. It is the failed host's own promise and is **never** counted as evidence.

**Ownership.** After evidence exists, the controller bumps the node's `incarnation` and the scheduler re-places each workload with `epoch + 1` in a transaction that compares the evidence key (§4.4).

**Return to service.** A fenced or excluded host cannot start anything by itself: after boot the agent holds every workload stopped until its `Hello` (carrying the stale incarnation and its inventory) has been answered. The controller tells it to destroy every workload whose epoch has moved, verifies the destruction by `Observe`, re-enables its storage credentials and overlay membership, and only then issues the new incarnation. Auto-start of VMs after an ordinary reboot goes through the same confirmation, so a host that was fenced while down cannot resurrect stale placements.

**Invariant and how it is tested.** With a power fence (and in migration, promotion and resume, which never use exclusion): at most one instance of a workload is *active* (vCPUs running with storage or network attached) at any time. With verified exclusion: at most one instance can read or write the workload's storage or reach anything outside the isolated host — the narrower `externally-fenced` property above; the same-host residual is measured and reported, not claimed away. The M4 fencing matrix checks this with three independent observers: a guest-side writer of a monotonic token on the shared volume, a storage-side log of which client held the image, and an external network observer on the overlay and the provider network recording which chassis answered for the workload's addresses ([14](14-milestones.md) M4).

Sandboxes are not HA-restarted (they are cheap and stateful only through snapshots); paused sandboxes and snapshots whose data has reached shared storage can be resumed elsewhere on request ([04](04-sandboxes.md) §6).

### 7.2 Store loss, restore and regression

A restored etcd snapshot, or a learner promoted after the voter is lost, can be **older** than what hosts have already done: creates that succeeded after the snapshot exist on hosts and are absent from the store. Treated naively, those are exactly what the orphan reconciler deletes.

| Mechanism | Design |
|---|---|
| Recovery generation | Every restore goes through etcd's snapshot-restore path into fresh data directories with a new cluster token, which gives the store a new cluster ID and new member IDs ("the member loses its former identity": https://etcd.io/docs/v3.6/op-guide/recovery/). `--force-new-cluster` is **not** relied on for this: it keeps the cluster ID recorded in the write-ahead log. Independently of etcd, the first write is `cluster/recovery = {generation + 1, recoveryId: 128 random bits, mode: recovering, restoredRevision}`. Leader tokens, agent sessions and cursors from the previous generation are invalid (cursors carry the `recoveryId` and return `410`); agents persist the highest generation they have accepted and refuse a control plane presenting a lower one. |
| Regression detection | Agents record the highest store revision they have seen (`issuedAtRevision` on commands, acknowledgements on results) and report it in `Hello`. A report higher than the store's current revision for the same recovery generation puts the cluster into `recovering` mode automatically, even if nobody declared a restore. |
| `recovering` mode | Destructive reconcilers (`orphan`, snapshot and volume GC, tombstone expiry, quota repair, HA re-placement) are disabled. Reads work; creates are refused; running workloads are untouched. |
| Inventory and adoption | Every node reports all marked artifacts. A UID tag alone cannot reconstruct ownership, so each artifact's marker resolves to a record in the agent's root-owned marker store: `{uid, kind, tenant, project, placementEpoch, specDigest, storeRevision, recoveryGeneration}`, written from the command that created it. Artifacts whose UID is absent from the store and whose marker record is complete are **adopted** in phase `recovered` under that tenant and project, never deleted; an artifact with an incomplete record is `unknown-artifact`, held and shown to the operator. Adopted resources are quarantined — visible, running, immutable — until the operator or an admin of the owning tenant confirms them. Volume attachments and placements newer than the store are reinstated from host evidence. Conflicts (two hosts claim one UID) become blocked Operations. |
| Revocations and high-water marks | A restore must not resurrect authority. Revocations recorded in the audit log after the restored revision — API keys, sessions, policy removals, secret rotations, storage credentials, fence proofs — are **replayed** from the audit log before the API accepts requests (revocations are replayed; grants are not). Monotonic security values (a VM's UEFI security epoch and TPM state generation, [03](03-atlas-vmm.md) §5.5) are rebuilt as the maximum of the restored value, the value sealed in the VM's host-side state and the last audited value; a VM whose mark is known only from the restored store stays `blocked(security_epoch_unverified)` until an operator decides. If the audit log for the gap is itself unavailable, the recovery report says so and the operator chooses between rotating all credentials and accepting the gap. |
| Leaving the mode | An operator action, enabled only when every non-fenced node has reported under the new generation. The Operation shows the recovery point (snapshot revision and time), what was adopted and what could not be reconciled. |
| Old authority | Fenced first: any host that might still run a member or a leader of the previous cluster is power-fenced or its removal is attested **before** the restored store admits work. The new membership and the agents' refusal of an older generation then keep it out. |

Test: take snapshot *R*, create sandboxes and attach volumes, restore *R*, and verify that nothing created after *R* is deleted ([14](14-milestones.md) M2).

## 8. Security model

### 8.1 Trust boundaries

| Boundary | Untrusted side | Enforcement |
|---|---|---|
| Guest ↔ host | Guest kernel and everything in it | KVM + `atlas-vmm` device model (fuzzed, contract-tested), seccomp, per-workload uid, namespaces, cgroup limits; no host filesystem sharing with sandboxes except explicit read-only volumes. |
| Sandbox ↔ network | All guest traffic | eBPF at the TAP, attached before the vCPU runs: default-deny, anti-spoofing, per-tenant policy; L7 proxy for allowed HTTP(S). |
| Tenant ↔ tenant | Other tenants' API calls and workloads | Tenant in every key path; Cedar on every request; separate OVN logical networks; per-tenant egress CA and secrets; per-VPC NFS network namespaces; S3 credentials scoped per project. |
| Client ↔ API | Any network client | TLS, OIDC or API key, Cedar, rate limits, request-size limits. Another tenant's resource answers `404` with the same body as a missing one. |
| Host ↔ control plane | A compromised host | mTLS host identity; a host can only report on and act for resources placed on it (`idx/node/<nodeId>`); it never receives other hosts' secrets; it cannot write etcd; its storage credentials cover only what is placed on it. A compromised host can still read the data of workloads running on it — that is inherent — and is handled by power fence, credential revocation and re-installation (§7.1). |
| Agent ↔ root | A compromised agent | `atlas-hostexec` validates every argument against Atlas-owned paths, names and UID markers, and requires a controller-signed grant for destructive verbs (§8.3). |
| Installer ↔ network | Anyone who can reach the installer's address before an admin exists | Pairing code shown only on the machine's own console; see [11](11-appliance-install-upgrade.md) §2. |

### 8.2 Workload jail

Each `atlas-vmm` runs in a transient systemd scope with: its own uid/gid (allocated per workload from a reserved range), private mount namespace exposing only its disk/memory files and device nodes, private network namespace holding only its TAP end, `NoNewPrivileges`, seccomp allowlist per thread role (inherited from the upstream VMM and extended per device), cgroup v2 limits for CPU, memory (including the VMM's own overhead budget) and I/O, and `/dev/kvm` opened by `atlas-hostexec` and passed in. swtpm and `atlas-console` run under the same uid in sibling scopes with their own shipped AppArmor profiles, enforced.

### 8.3 Privileged executor verbs

`atlas-hostexec` listens on `/run/atlas/hostexec.sock` (mode 0600, owner `atlas`), checks `SO_PEERCRED`, and exposes a closed set of verbs in `atlas-hostexec-proto`, for example: `tap.create`, `bpf.attach`, `scope.start_vmm`, `lvm.create_thin`, `lvm.snapshot`, `mount.xfs_volume`, `vfio.bind`, `drbd.apply`, `nfs.export`, `netns.create`, `sysupdate.apply`, `power.reboot`. Every verb:

- takes typed arguments only (resource UID, sizes, enumerations) and derives paths itself from the UID;
- refuses to touch an object that lacks the matching Atlas identity marker;
- is idempotent and returns the observed end state;
- is logged to the host audit stream with the `opId` that caused it.

There is no "run command" verb, and none can be added without a change to a protected path that requires human review ([12](12-repo-layout-and-engineering.md) §7).

**Operation grants.** Peer credentials prove that the caller is the agent process; they do not prove that the control plane asked for this action. Verbs that destroy or expose data, or take a host out of service — delete and wipe of volumes, snapshots and sandbox stores, `vfio.bind`/unbind, `drbd` role and disconnect changes, `ceph.osd.destroy`, `sysupdate.apply`, `power.reboot`, firewall replacement — require a **grant**: `{grantId, verb, argsDigest, resourceUid, placementEpoch, opId, stepId, hostId, nodeIncarnation, notAfter (≤ 10 min)}` signed with the controller's Ed25519 grant key. `argsDigest` is the SHA-256 of the verb's normalized arguments, so a grant authorizes one exact call, not a verb on an object. `atlas-hostexec` holds the public key (installed at enrollment, rotated by a grant signed with the previous key), verifies the signature itself, checks that the grant names this host and incarnation, this exact object and epoch and these exact arguments, and **journals the `grantId` as consumed before the effect**. A grant is single-use: a second presentation is refused, and a retry of a failed step needs a new grant from the controller. Replay matters even for verbs that look idempotent — a reboot or a demotion repeated after the situation has changed is a new action — so none is allowed.

**Creating new objects.** A create verb cannot rely on a marker that does not exist yet. It may create only inside the storage and network assignment recorded at install in the root-owned, signed host manifest (`/etc/atlas/host-manifest.json`: disks by WWN/serial, volume groups, filesystems, NICs). A device that is not in the manifest is never formatted, added to a volume group or given to a storage daemon; adding one is a grant-bearing Operation that updates the manifest.

Tests: a grant for another host, an expired grant, a grant for a different UID and a device absent from the manifest are each refused ([14](14-milestones.md) M1, M2).

### 8.4 Keys and secrets

| Key | Custody |
|---|---|
| Cluster CA private key | On control nodes only, sealed to the host TPM where present, otherwise file-encrypted under the cluster root key. Offline backup at install (recovery kit). Humans own custody ([13](13-ai-development-process.md) §7). |
| Cluster root key (KEK) | Wraps data-encryption keys for secrets in etcd. Same custody as the CA key; optional external KMS (PKCS#11 / Vault transit) behind one trait. |
| Tenant egress CA keys | Per tenant, wrapped by the KEK, unwrapped only inside `atlas-egress` on hosts that run that tenant's sandboxes. |
| Injected credentials (`Secret`) | Wrapped by the KEK; delivered only to `atlas-egress` on the placing host, never to the guest. |
| Release signing keys | Offline; the appliance trusts only the release public keys ([11](11-appliance-install-upgrade.md) §4). |
| Recovery admin | A local break-glass account created at install; one-time recovery codes; every use is audited and alerts. |

Threat model ownership, review of `unsafe` and DMA code, and disputed-divergence rulings belong to named humans ([13](13-ai-development-process.md) §7).

## 9. Topology transitions

Transitions are Operations driven by the `membership` and storage reconcilers. Each has preflight checks and can be resumed after interruption.

### 9.1 One node → two nodes

1. Second host enrolls; becomes a compute node.
2. `membership` adds it as an etcd **learner** — a non-voting member that receives the log (https://etcd.io/docs/v3.6/learning/design-learner/). Quorum is unchanged (1 of 1).
3. Result: more capacity and a continuously replicated copy of control-plane state. **No HA.**

The learner is deliberately not promoted. One voter and two voters both tolerate **zero** voter failures, but with two voters the loss of *either* host stalls writes, which doubles the exposure for no gain ("adding a member to reach an even size doesn't buy additional fault tolerance": https://etcd.io/docs/v3.6/faq/).

**Losing the only voter.** With the voter gone there is no store, so no Operation can drive the repair. Recovery is an offline procedure run on the surviving node with `atlas-recover`, a local tool that needs root on that node's console **and** a recovery code from the recovery kit:

1. It shows the learner's last applied revision and its age (the learner may lag; this is the recovery point the operator accepts or rejects), and verifies the database's integrity hash.
2. The operator attests that the old voter is powered off (or it is power-fenced if its BMC is reachable).
3. The tool restores the learner's database as a snapshot into a fresh data directory with a new cluster token (etcd's disaster-recovery procedure: https://etcd.io/docs/v3.6/op-guide/recovery/), which gives the new single-member cluster a new cluster ID and member ID, and writes a new recovery generation and `recoveryId` (§7.2). It does not use `--force-new-cluster`, which would keep the old cluster ID.
4. Agents and clients re-bootstrap against the new endpoint; the cluster stays in `recovering` mode until the inventory pass completes.

The same tool restores from a control-plane backup when no learner exists ([05](05-storage.md) §7).

### 9.2 Two nodes → two nodes + witness

The witness runs the appliance in the `witness` profile. Its complete inventory is in §9.5: an etcd voter, the DRBD diskless tiebreaker and an OVN database member — three independent quorum roles — and no workloads, no API, no tenant data. Minimum: 2 vCPU, 4 GiB RAM, 40 GiB SSD with fsync p99 < 10 ms, round-trip time to both nodes < 10 ms at p99.

etcd keeps the number of learners small (one in the original design: https://etcd.io/docs/v3.6/learning/design-learner/) and requires membership changes one at a time (https://etcd.io/docs/v3.6/op-guide/runtime-configuration/), so the sequence never needs two learners:

| Step | Voters | Learners | Failure tolerance |
|---|---|---|---|
| start | node1 | node2 | 0 |
| promote node2 (it is already caught up) | node1, node2 | — | 0 (**window**: loss of either voter stalls writes) |
| add witness as learner, wait for catch-up | node1, node2 | witness | 0 |
| promote witness | node1, node2, witness | — | 1 |

Preflight shortens and protects the window: the witness is reachable and has passed its disk test before step 2 starts; the control-plane database is small, so catch-up is seconds. If a voter fails inside the window, writes stall but workloads keep running; the Operation resumes when the voter returns, and a documented recovery covers permanent loss.

Storage moves to the replicated pair layout in a separate, per-volume promotion ([05](05-storage.md) §4–5).

### 9.3 Three or more nodes

A third full node replaces the witness as the third voter, or is added alongside it. Replacement order, one membership call at a time, each recorded as an Operation step before and after the call:

| Step | Voters | Quorum | Tolerates | If interrupted here |
|---|---|---|---|---|
| start | node1, node2, witness | 2 | 1 | — |
| add node3 as learner; wait for catch-up | same | 2 | 1 | Remove the learner or resume. |
| promote node3 | node1, node2, witness, node3 | 3 | 1 | Safe to stay; resume removes the witness. |
| remove witness member | node1, node2, node3 | 2 | 1 | — |

The witness is never removed first: that would pass through two voters. Its **other** roles move separately and later: the OVN database member is replaced by node3 through the same add-then-remove order, and the DRBD tiebreaker role stays on the witness until every replicated volume has either been promoted to Ceph or been given node3 as its third (diskless or diskful) peer. The Operation refuses to decommission the witness while any of its three roles is still needed and lists which.

At ≥ 5 nodes the operator may choose 5 voters. Ceph is bootstrapped only when three hosts with eligible disks exist, and each volume, share and bucket is promoted explicitly ([05](05-storage.md) §5).

### 9.4 Shrinking

Removing a node is: drain (migrate or stop workloads) → remove from storage backends with data safety checks → remove etcd member → revoke certificate. A cluster cannot be shrunk below the redundancy its promoted storage requires; the Operation blocks and says which resources prevent it.

### 9.5 Roles, processes and the API endpoint

One inventory per appliance profile, used by the installer, the firewall generator and the documentation:

| Profile | Processes | Listens on (management network unless noted) | Durable state | Credentials held |
|---|---|---|---|---|
| `node` (control + compute) | `atlasd` (api, scheduler, controller), etcd, `atlas-agent`, `atlas-hostexec`, `atlas-proxy`, `atlas-egress`, OVN databases and `ovn-controller`, storage daemons for its tier, workloads | 443 (API, console, ingress), 2379/2380 (etcd, peers only), OVN 6641/6642 (peers only), storage and Geneve on their own networks | etcd data, agent journal, audit segments, workload data | Host certificate, CA intermediate (control nodes), grant public key, tier storage keys |
| `compute` | `atlas-agent`, `atlas-hostexec`, `atlas-proxy`, `atlas-egress`, `ovn-controller`, storage clients or OSDs, workloads | Ingress and data-plane ports only; no API, no etcd | Agent journal, workload data | Host certificate, grant public key, storage keys scoped to its placements |
| `witness` | etcd voter, DRBD (diskless), OVN database member, a reduced `atlas-agent` (membership, tiebreaker, update verbs only) | 2380, OVN 6643/6644 peers, DRBD ports on the replication network | etcd data, OVN databases | Host certificate. **No** CA key, **no** tenant secrets, no API |

**API endpoint.** Clients and agents must reach the API when either node of a pair is down, and the witness serves no API:

- Every control node runs the API. Agents hold the full endpoint list (§3) and need nothing else.
- For people and SDKs, Atlas manages an optional **management virtual IP**: the API instance holding the `leader/vip` lease has the address assigned by a hostexec verb and announces it with gratuitous ARP / unsolicited NA; on lease loss the address is removed before another instance may take it (the lease TTL bounds the overlap, and the API is stateless, so a brief double answer is harmless). The VIP is required for the pair shape and recommended above it. Sites that prefer their own load balancer or DNS point it at the per-node health endpoint instead.
- The M4 gate enrolls a node, reconnects agents and propagates a policy change through the endpoint with each node absent in turn.

## 10. Lessons applied

| Lesson | Where it is applied |
|---|---|
| A single manager with a single relational database is a single point of failure. | etcd with a defined 1 → 3 voter path; stateless API; elected leaders (§1, §9). |
| A control plane that calls into a root agent over inbound REST widens the privileged surface. | Agent-initiated mTLS sessions; unprivileged agent; narrow root executor (§3, §8.3). |
| A reconciler added late misidentifies what it finds on disk. | Reconcilers from the first milestone; recorded identity markers; unknown artifacts are reported, not deleted (§5). |
| Metrics in the primary database hurt both. | Metrics and logs never enter etcd (§4.1). |
| A guest agent reached over TCP needs the guest's IP. | Guest control is over vsock only ([04](04-sandboxes.md) §3). |
| Confinement profiles for helper daemons get disabled when they break. | Atlas ships and tests the AppArmor profiles for swtpm and helpers; enforcement stays on (§8.2). |
| Development escape hatches leak into production. | Release-artifact feature check ([12](12-repo-layout-and-engineering.md) §8). |
| Storage as a set of adapters to external systems is not a platform. | Storage is an integrated subsystem with promotion paths ([05](05-storage.md)). |
| Worth keeping: a VMM driver trait with a per-backend capability matrix; per-VM systemd/cgroup limits with atomic host reservation; an air-gapped installer; chunked, encrypted, deduplicated backup. | [03](03-atlas-vmm.md) §2, §4.4 here, [11](11-appliance-install-upgrade.md), [05](05-storage.md) §7. |
