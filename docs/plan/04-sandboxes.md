# 04 — Sandboxes

A sandbox is a KVM microVM restored from a template snapshot, reachable through an E2B-compatible API, with default-deny networking. This document fixes the API surface, templates, lifecycle operations, cross-node resume, the SLOs, and what is reused from CubeSandbox.

## 1. What is reused and what is replaced

CubeSandbox (Apache-2.0: https://github.com/TencentCloud/CubeSandbox) is consumed as **pinned, attributed upstream**: a `third_party/cube.lock` file records the upstream commit per component; the build fetches that commit; local changes are a patch series under `third_party/patches/cube/<component>/`, each patch with a reason and an upstream-PR link when one exists. Nothing is copied into Atlas crates and silently diverged.

| Cube component | Language | Atlas decision | Notes |
|---|---|---|---|
| CubeHypervisor | Rust | **Forward-ported** into `atlas-vmm` ([03](03-atlas-vmm.md) §3) | The engine. |
| cubecow | Rust library | **Reused** as a dependency | XFS-reflink volume engine with an `Engine` trait; "volumes and snapshots *are* files", index rebuilt by directory scan. |
| cube-envd | Rust | **Reused** as the default in-guest data-plane daemon | Implements the envd HTTP/Connect interfaces on port 49983. Its README states that "the envd compatibility version does not imply complete coverage of every upstream feature" — the compatibility gate (§2.3) decides what Atlas claims. |
| guest-init (`cube-init`) | Rust | **Reused** | Guest PID 1: mounts base filesystems and execs the guest agent. |
| cube-agent | Rust (derived from the Kata Containers agent, Apache-2.0) | **Reused in M1, under review** | `cube-init` execs it; it creates the workload container inside the guest and speaks ttrpc over vsock. It is not on the brief's reuse list but the shipped guest boot chain depends on it. Whether to keep the in-guest container layer is open question Q-3 ([15](15-risks-and-open-questions.md)). |
| CubeVS eBPF programs | C (`GPL-2.0-only OR BSD-2-Clause`) | **Reused with patches** | The three TC programs and their map layout. Policy semantics change to default-deny and tenant-aware ([06](06-networking.md) §3). The Go control library around them is **not** reused; `atlas-agent` loads and manages the maps from Rust. |
| CubeShim VM boot/restore logic | Rust, inside a containerd shim | **Reused as extracted logic** | The sequencing of volume preparation, VMM launch, restore, vsock readiness and in-place snapshot is ported into `atlas-sandbox-runtime` against the `VmmDriver` trait; the containerd Shim v2 framing is dropped. Because the engine API changes with the forward-port, this is an adaptation, tracked file-by-file in the provenance ledger. |
| CubeEgress | OpenResty + Lua | **Pattern only** | TPROXY interception, per-SNI leaf minting, first-match rules, header injection, audit lines. Re-implemented as `atlas-egress` in Rust ([06](06-networking.md) §4). |
| Cubestor | Rust | **Ideas only** | Local hot path + background delta upload + `remote_status` state machine + on-demand prepare. Atlas implements the delta export in `atlas-snapstore` (§6). |
| CubeMaster, Cubelet | Go | **Not reused** | Replaced by the Atlas scheduler, controllers and agent. |
| Redis state | — | **Not reused** | etcd. |
| CubeProxy | OpenResty | **Not reused** | `atlas-proxy`. |
| containerd, Buildkit | — | **Not reused** | Template build is Atlas's own pipeline (§4). |

## 2. API surface

### 2.1 Two faces, one implementation

| Face | Where | Shape |
|---|---|---|
| **Native** | `https://api.<domain>/v1/…` | Atlas conventions: camelCase, `{"error": {code, message, requestId}}`, `{data, nextCursor}`, Operations, idempotency keys ([08](08-api-sdk-auth-tenancy.md)). |
| **E2B-compatible** | `https://e2b.<domain>/…` (also reachable as `E2B_API_URL`) | Exactly the upstream shapes, field names, status codes and error bodies. "Someone else's protocol is followed exactly." |

Both call the same service methods in `atlas-sandbox-svc`; the E2B router is a thin decoding/encoding layer (`crates/atlas-api-e2b`). The upstream definitions are the E2B OpenAPI and envd specifications (`spec/openapi.yml`, `spec/envd/`: https://github.com/e2b-dev/E2B/tree/main/spec; API reference: https://docs.e2b.dev/api-reference/sandboxes/create-sandbox.md).

### 2.2 Compatibility surface

| Area | Operations | Target for M1 |
|---|---|---|
| Sandbox control | create, get, list (with state/metadata filters and pagination), kill, set timeout, refresh, connect, pause, resume, logs, metrics | Compatible. |
| Templates | list, get, delete, aliases; build from OCI image; build status and logs | Compatible for the request/response shapes; the build pipeline is Atlas's (§4). The upstream Dockerfile-upload build flow is supported through the same endpoints where the pinned SDK uses them, otherwise reported `not_implemented` and listed in the matrix. |
| In-sandbox (envd) | process start/connect/list/signal/stdin, PTY; filesystem stat/list/mkdir/move/remove/watch; file upload/download; `/health`, `/init`, `/metrics` | As provided by cube-envd; gaps listed in the matrix. |
| Routing | `https://<port>-<sandboxId>.<domain>` to a port in the sandbox; envd access token header | Compatible ([06](06-networking.md) §5). |
| Auth | `X-API-Key` for control; per-sandbox envd access token | Compatible; keys are Atlas API keys ([08](08-api-sdk-auth-tenancy.md) §3). |
| Snapshot, fork, network update | `POST /sandboxes/{id}/snapshots`, `POST /sandboxes/{id}/fork`, `PUT /sandboxes/{id}/network` | These are **upstream routes** in the current E2B specification (https://github.com/e2b-dev/E2B/blob/main/spec/openapi.yml), not extensions. On the E2B face they follow the pinned upstream request and response shapes exactly — including fork's array of per-child results, where each entry is either a created sandbox or the error that prevented it — so an unmodified SDK works. |
| **Atlas-only semantics** | fs-only snapshots, snapshot TTL, rollback, volume attach, egress rules with secret references, clone with a per-child spec override | **Native API only.** Nothing Atlas-specific is placed on an upstream path with a different shape. A route that upstream later defines takes the upstream shape at the next pin. |
| Not offered | Upstream team/billing/admin endpoints, hosted-only features | `404` on the E2B face; listed. |

The pin (`compat/e2b-sdk.lock`) records **both** the SDK versions and the commit of the upstream protocol definitions (`spec/openapi.yml`, `spec/envd/`); one route-and-response mapping is published per pin. The matrix is a generated document (`docs/compat/e2b-matrix.md`): rows are SDK methods and routes, columns are pins, cells come from test results — nobody edits it by hand.

**Partial success and quota.** A fork of *n* reserves quota for *n* in one admission transaction and settles each child separately: a child that fails to start releases its share when its failure is recorded. A retried fork with the same idempotency key returns the recorded per-child results and creates nothing new.

### 2.3 Release gate

1. The **pinned upstream E2B Python and TypeScript SDKs**, unmodified, run their own integration tests that apply to self-hosted targets against an Atlas single-node install. The pin (`compat/e2b-sdk.lock`) moves by an explicit PR that re-runs the gate.
2. Atlas's conformance suite (`tests/compat-e2b/`): one test per matrix row, asserting status codes, field names and stream framing byte-for-byte where the SDK depends on it (for example, multi-byte UTF-8 split across stream chunks, and the Connect stream error framing — both were real defects fixed in CubeSandbox v0.9.0 per its changelog). It includes partial fork success, retries of every mutating call, and errors delivered mid-stream.
3. A release may not claim a cell it did not pass.

## 3. Guest contract

| Aspect | Decision |
|---|---|
| Control channel | **vsock only** between host and guest agent. No dependence on the guest's IP address. |
| Guest-visible network identity | Fixed: the guest always sees the same link-local address and gateway (CubeVS model: sandbox `169.254.68.6`, gateway `169.254.68.5`), so restore and clone never re-address the guest. The per-sandbox host-side address is allocated by Atlas ([06](06-networking.md) §3). |
| Kernel | Atlas-built guest kernel (config derived from the Cube guest configuration), versioned and signed; one kernel per template family. |
| Boot chain (M1) | direct kernel boot → `cube-init` (PID 1) → guest agent → workload container with `cube-envd`. |
| Readiness | Host probes envd `/health` over the routed path and the agent over vsock; "ready" means **the first command can run**, which is what the SLO measures. |
| Clock | On restore the guest clock is stepped from the host through the paravirtual clock before readiness. |
| Memory reclaim | Free-page reporting and (per template) DAMON-based reclaim, as in CubeSandbox v0.9.0; idle sandboxes return memory to the host. |

## 4. Templates

A template is an immutable, content-addressed bundle: `{rootfs image, memory snapshot, VMM state, kernel ref, guest metadata, compatibility class}`.

### 4.1 Build pipeline

```
OCI image ref ──pull (digest-pinned)──► unpack to ext4 rootfs image (deterministic)
        └─► inject guest components (envd, agent plane, tenant CA bundle hook)
        └─► cold boot under atlas-vmm (sandbox profile, target CPU profile)
        └─► run start command; wait for readiness probe (port/path, timeout)
        └─► optional warm-up hook (import heavy modules, JIT)
        └─► guest signals "ready to snapshot" → pause → full checkpoint
        └─► hash rootfs + memory + state → Template{digest, compatClass, sizes}
        └─► distribute to nodes (§4.3)
```

- Builds run in a sandbox themselves (network default-deny except the registry allowlist), on a build-capable node, as an Operation with streamed logs.
- A template records the **compatibility class** it can restore on (§6): CPU profile ID and contents digest, VMM saved-state schema versions, device set and backend features, guest kernel, host image major.
- **Templates are secret-free by rule, snapshots are not.** A template is built from an image and a start command by the build pipeline, under the build's own identity, and may be shared across a project or published to a tenant. A full snapshot of a *running* sandbox contains whatever that sandbox had in memory and on disk — see §5.4 for who may use it. Promoting a snapshot of a running sandbox to a template does not launder it: the result is a **live-state template**, which keeps `containsSourceState: true`, stays inside the snapshot's project, needs `snapshot:use_live` to start from, and cannot be published to a tenant. Only templates produced by the build pipeline are shareable beyond the project.
- Rebuild triggers: new host image major, new VMM version without restore compatibility, new guest kernel. The `template` reconciler rebuilds affected templates ahead of a rolling upgrade ([11](11-appliance-install-upgrade.md) §5) and keeps the old build until no sandbox references it.
- Artifact fingerprints cover only inputs that change rootfs bytes, so changing environment variables or resource sizes does not rebuild the rootfs (a v0.9.0 lesson).

### 4.2 Sizing at create time

CPU and memory can be raised at create time relative to the template (hotplug after restore, x86_64), and the root filesystem can be grown online at create time, so one template serves several sizes. Bounds are template fields; requests outside them fail with `400` and a specific code.

### 4.3 Distribution and cache

- Each node keeps templates in its XFS sandbox store. A template is `ready` on a node when its files are present, verified against the digest, and (optionally) page-cache warmed.
- Distribution is pull-based from the cluster's object store (single node: local only). The scheduler places a sandbox only on a node where the template is `ready`; a create for a template not yet ready anywhere it fits returns `503` with `Retry-After` and triggers distribution.
- Cache policy: pinned templates never evict; others evict least-recently-used above a disk watermark, never while referenced by a sandbox, snapshot or paused package.

## 5. Lifecycle operations

### 5.1 States

`creating → running ⇄ pausing → paused → (resuming) → running → killed`, plus `failed` with an `errorReason` (`completed`, `error`, `oom_killed`, `crashed`, `pause_failed`). On the E2B face these map onto the upstream state names; transient phases answer `503` with `Retry-After` where the upstream SDK expects it.

### 5.2 Operations

| Operation | Mechanism | Consistency point | Notes |
|---|---|---|---|
| **Create** | FICLONE rootfs + CoW-map template memory + restore | — | [02](02-architecture.md) §2.1. |
| **Pause** | Freeze vCPUs, flush block devices, write the memory delta onto a reflink clone of **this sandbox's previous complete memory image** (the template baseline only for the first capture), save VMM state, clone rootfs, commit the manifest, destroy the VMM | vCPU freeze | Frees CPU and RAM. Rejected while an interactive exec session is open unless forced. |
| **Resume** | Restore from the pause package on the same node; elsewhere only if remote-ready (§6) | — | Auto-resume: an authorized request for a paused sandbox with `autoResume` triggers resume; the caller gets `503` + `Retry-After` until ready. |
| **Snapshot (full)** | Same capture as pause without destroying the VMM; the sandbox resumes immediately | vCPU freeze (tens of ms) | Snapshot is independent of the sandbox's life; can be a `template` argument for create. Optional TTL. |
| **Snapshot (fs-only)** | FICLONE of the rootfs after an in-guest `fsfreeze` | fs freeze | No memory; restores cold-boot. |
| **Clone (n)** | One capture, then n creates from it | vCPU freeze | Each clone gets fresh identity (§5.4) before it is reported ready. |
| **Rollback** | Stop the VMM, re-clone rootfs and memory from the chosen full snapshot, restore; **same sandbox ID** | — | Open connections drop; the sandbox's NAT sessions are invalidated by a generation bump in the eBPF metadata. |
| **Kill** | Destroy the VMM and release storage, network and reservation through finalizers | — | Deleting a paused sandbox does not wake it. |
| **Idle timeout** | Node-local idle detection on mapped inbound traffic and exec activity; on expiry `onTimeout = kill | pause` | — | Detection is local to the node (no central lifecycle manager). |

All mutating calls accept an idempotency key; clone and snapshot return the same result on replay.

**Incremental capture chain.** Dirty tracking reports pages written *since the last capture*, so a delta is only meaningful on top of the image that capture produced. Overlaying it on the template baseline would silently revert every page that changed before the previous capture and not since. The rule, which the reused engine also enforces by refusing a delta without an existing base image:

| Element | Rule |
|---|---|
| Parent | Every capture manifest names its `parentDigest` (the previous complete image of the same sandbox, or the template baseline) and its `trackingEpoch`. |
| Write | The new image is a reflink clone of the parent with the dirty pages overlaid; the parent is immutable and stays referenced until no capture depends on it. |
| Commit order | (1) write and fsync the new image files; (2) write and fsync **one manifest** that names them, under a temporary name — the manifest is the only commit point and is published after everything it names is durable; (3) rename it into place and **fsync the directory**, since a rename is not durable until its directory is (https://man7.org/linux/man-pages/man2/fsync.2.html); (4) **only then** clear the dirty bits and increment the tracking epoch. A crash between (3) and (4) leaves bits set: the next delta is larger than necessary, never wrong. A crash before (3) leaves the previous capture valid and the new files unreferenced. |
| Fallback | If the tracking epoch recorded in the VMM does not match the manifest's (a restart, a mode change, a failed clear), the next capture is taken against the template baseline using the anonymous-page set, or as a full image. The mode used is recorded. |
| Zero and discard | A page the guest zeroed or discarded since the parent is written as zero (or a hole punched) in the new image; it must not be skipped as "clean". |

Gate G1(d) runs successive captures with disjoint writes, zeroed pages, discards and a kill between each commit step ([03](03-atlas-vmm.md) §8).

### 5.3 Storage layout on a node

```
/var/lib/atlas/sbx/                         dedicated XFS, reflink=1
  templates/<tplDigest>/{rootfs.img,mem.img,state.json}
  volumes/<sandboxUid>/{rootfs,mem-delta,…}            cubecow volume dirs
  snapshots/<snapUid>/{rootfs,mem,state.json}
  pause/<sandboxUid>/{rootfs,mem,state.json}
```

Every directory carries the `user.atlas.uid` xattr ([02](02-architecture.md) §5). Sandbox disk usage is bounded per sandbox by XFS project quota.

### 5.4 Identity, secrets and the restore barrier

**What a platform can and cannot refresh.** A full snapshot is a copy of a running machine. Atlas replaces what the platform issued and what the kernel owns. It cannot find or replace state inside applications: a process's own PRNG state, open TLS sessions, tokens the workload fetched, keys in files. Two clones of one snapshot start with **identical application memory**. The plan therefore makes no "fresh secrets" promise for application state; it controls who may create and use such copies.

| Kind of copy | Who may use it | Treated as |
|---|---|---|
| Resume of a pause | The same sandbox (same UID) | The same instance continuing. |
| Rollback | The same sandbox | The same instance at an earlier point. |
| Clone / fork / create-from-snapshot | Principals with `snapshot:use_live` on that snapshot, **within the snapshot's project** | A secret-bearing copy of the source. The API reference and the console say so at the point of use. Cross-project use is refused; there is no tenant-wide sharing of snapshots. |
| Template from the build pipeline | Anyone the template is shared with | Secret-free by construction (§4.1). |
| Live-state template (promoted from a snapshot) | As for clones: `snapshot:use_live`, within the project | A secret-bearing copy; promotion changes its name and lifecycle, not its contents. |

Full snapshots are stored encrypted, are listed and deleted under their own permissions, and count as sensitive data in the audit log.

**What Atlas does refresh, before any workload thread can run:**

| Item | Action |
|---|---|
| Kernel entropy | VMM re-seeds virtio-rng; the guest agent, on the "restored" signal, writes fresh entropy and triggers a CRNG reseed (the reused agent does this in its `random` module); VM generation ID changes so generation-aware software reseeds. |
| Platform credentials | New envd access token; new per-sandbox credentials for any attached volume; egress secret bindings are evaluated for the new sandbox identity. The source's tokens are not valid for the copy. |
| Network identity | New host-side address, MAC, vsock CID. Guest-visible address is unchanged by design. |
| Hostname and machine identity | Hostname, `/etc/hostname`, `/etc/hosts`, machine-id refreshed by the guest agent. |
| Time | Clock stepped. |
| Policy | eBPF policy and egress rules are those of the **new** sandbox's spec. |

**Restore barrier.** Reporting "ready" later does not stop restored application threads from running earlier. The order is enforced, not advisory:

1. The VMM restores with vCPUs stopped. The TAP is attached with a **deny-all** policy generation.
2. The host installs the new sandbox's policy maps, proxy rule set, envd token and volume credentials, all keyed by the new sandbox UID and generation ([06](06-networking.md) §3.3).
3. vCPUs start with the workload **frozen**: at capture time the guest agent freezes the workload's cgroup (cgroup v2 freezer) before signalling "ready to snapshot" — an Atlas patch to the guest agent, carried in `third_party/patches/` — so on restore only the agent runs. It reseeds, refreshes identity and steps the clock. For a snapshot that leaves the source running, the source is thawed as soon as its capture commits.
4. The agent thaws the workload and reports over vsock; the host switches the TAP from deny-all to the sandbox's policy; the sandbox is `running`.

If the template or snapshot was captured without the freeze (older captures, fallbacks), step 3 cannot be guaranteed and the capture is marked `barrier: none`; such captures may be resumed by the same sandbox but not cloned.

**Tests.** G1 sibling isolation ([03](03-atlas-vmm.md) §8). A sandbox-level conformance test with three parts: two clones generate kernel random bytes — outputs must differ; a packet capture shows no frame leaves a clone before step 4; and a **deliberately planted application credential** in the source's memory is present in both clones — the test asserts that the documentation and the API response field `containsSourceState: true` say so, so the behaviour is specified rather than discovered.

## 6. Cross-node resume

"Cross-node" means restoring a pause package or starting from a snapshot on another node. It is not live migration.

**Conditions (all required):** the artifact's `remoteStatus` is `ready`; the target node satisfies the artifact's compatibility manifest; attached volumes are reachable from the target; and the target holds an **atomic claim** on the paused generation (below). The scheduler prefers the origin node when it is healthy.

**Claim before resume.** A healthy origin that is "simply not chosen" can still auto-resume the same pause on an inbound request while the target is restoring it. Resume anywhere is therefore a two-step ownership change in the store, the same shape as every other ownership move ([02](02-architecture.md) §4.4):

1. **Claim.** The scheduler leader reserves the pause generation once, without moving the placement: `If(leader token ∧ mod_revision(place/<uid>) == seen [epoch N, no resumeClaim, lastResumed ≠ G] ∧ mod_revision(stat/<uid>) == the revision at which it read {phase: paused, pauseGeneration: G}) Then(place.resumeClaim = {claimId, G, origin, candidate})`. One key is written ([02](02-architecture.md) §4.2). The placement still names the **origin** at epoch N, so it remains clear whose release is required, and a second claimant fails the compare because a claim exists. Auto-resume on the origin is the same transaction with `candidate = origin`.
2. **Release or fence.** Before anything is restored, the origin must either acknowledge release — it journals that it will not run epoch N, drops its envd token and volume attachments, keeps the pause package read-only, and the controller records `release/<uid>/<N>` naming this `claimId` — or be fenced ([02](02-architecture.md) §7.1). Without one of the two the resume blocks; it does not proceed on a timeout. (When the candidate is the origin this step is empty.)
3. **Commit.** `If(leader token ∧ mod_revision(place/<uid>) == the claim's revision ∧ evidence) Then(place = {candidate, epoch N + 1, lastResumed: G}, move idx/node, adjust cap, delete release)` — placement, node index and capacity move together, in the ownership-move transaction of [02](02-architecture.md) §4.4. `lastResumed: G` means generation G cannot be claimed again even while the status key still says `paused`.
4. The restore command to the candidate carries the `claimId` and epoch N + 1; volume attachments, the envd token and policy are issued for that epoch only. A candidate that cannot restore reports failure, and the claim is cleared by a transaction that leaves the sandbox paused at G with the origin (if released, at whichever node holds the package) so it can be claimed again.

**`atlas-snapstore`:**

- After a pause or snapshot commits locally (the API call returns at that point, `remoteStatus = pending`), a background job exports the capture as content-addressed, compressed chunks plus a manifest to the cluster object store: rewritten rootfs extents and the memory pages that differ **from the template baseline** (a cumulative delta, computed from the committed local image, so the remote copy never depends on the local capture chain of §5.2). `pending → uploading → ready | failed`.
- A target node already holds the template baseline (or pulls it), fetches the delta, reconstructs the files locally with reflink from the baseline, verifies digests, and restores.
- v1 fetches the delta **eagerly** before restore. Lazy, on-demand block and page fetch (userspace block device plus `userfaultfd` restore, which upstream supports as `memory_restore_mode=ondemand`) is a later optimisation, adopted only if the SLO below is missed.
- Until `ready`, the artifact is usable on its origin node only and the API says so (`remoteStatus` is a field, and a cross-node request fails with `409 snapshot_not_remote_ready`).

**Compatibility manifest.** Every capture carries an immutable manifest of everything needed to restore it:

| Field | Why |
|---|---|
| Template digest and the full dependency chain (baseline, parent captures) | A rebuilt template cannot regenerate a user's old paused memory; the exact baseline must still exist. Baselines referenced by any pause or snapshot are never garbage-collected. |
| CPU profile ID **and a digest of its contents** | A profile name whose definition changed is a different profile. |
| VMM saved-state schema version per device; device set; backend features (dirty-tracking mode, restore mode) | An upgrade can change any of these independently. |
| Guest kernel build; host image major | CubeSandbox gates cross-node restore on equality of a CPUID hash and of the host kernel release, and v0.9 groups some kernel minor versions into one machine type (its changelog). Atlas uses named CPU profiles ([03](03-atlas-vmm.md) §5.7) and host-image version instead. |

All nodes run the same appliance image except during a rolling upgrade. The release pipeline runs a restore-compatibility test in both directions that matter: a capture taken on image N−1 restores on N, and — because an upgrade can be rolled back — a capture taken on N restores on N−1 **or** is refused with `409 capture_requires_newer_host` rather than attempted. Paused user state taken on N−1 is part of the M4 upgrade gate: pause on N−1, upgrade, resume remotely, roll back, resume again ([14](14-milestones.md) M4). If an upgrade cannot restore N−1 captures, the upgrade preflight lists the affected paused sandboxes and requires the operator to choose: resume them before upgrading, or accept that they become unrestorable after finalise.

## 7. SLOs and measurement

### 7.1 Reference numbers from CubeSandbox

| Source | Metric | Value |
|---|---|---|
| Earlier benchmark (`docs/blog/posts/2026-06-01-cubesandbox-perf-benchmark.md` in the CubeSandbox tree; sample counts and method are in the report) | Warm create | ~47.8 ms average; p95 57.4 ms serial; p95 508.4 ms at 50 concurrent |
| Same report | Idle memory | ~25 MB amortized whole-host per idle sandbox at 500 |
| CubeBench v0.7.3 (`docs/blog/posts/2026-10-28-cubebench-073.md` in the CubeSandbox tree) | Create latency | c=1: 41.0 ms avg, 52.3 ms p95 · c=10: 47.9 / 56.6 · c=20: 56.0 / 66.0 · c=50: 92.4 / 121.9 |
| Cubestor benchmark (`docs/architecture/cubestor-storage.md`) | Same-node restore | 175.4 ms at 1 concurrent, 244.9 ms at 5, 315.6 ms at 10 |

These measure server-side create or restore, on the upstream project's hardware; the two create benchmarks are different runs. The v0.7.3 run used a host with 96 logical CPUs and 375 GiB of memory, with benchmark quotas set permissively (same report). They are references, not Atlas results, and they do not transfer to a smaller host; the M0 reference run on the lab host records sample count, metric boundary, hardware and revision.

### 7.2 What Atlas measures

Primary metric: **SDK request → first successful command** — wall time from the E2B Python SDK's `Sandbox.create()` call to the return of `commands.run("true")`, measured at the client on the same L2 network. Reported p50/p95/p99 at concurrency 1, 20 and 50, for warm (template page cache hot) and cold (page cache dropped) caches. Secondary: server-side create→ready, pause, resume, snapshot, clone, rollback; idle memory per sandbox at 100/500/1000; create throughput.

### 7.3 Targets

Targets are set on the lab's reference host and are **re-baselined in M0** by running unmodified CubeSandbox on the same host; the relative rule is the binding one. The **Gate** column says which milestone a row belongs to: M1 exits on the M1 rows only.

**Workload envelope** (fixed in `tools/sbxbench/envelope.toml`; a result without it is not comparable):

| Parameter | Value |
|---|---|
| Lab reference host | ≥ 32 physical cores, ≥ 256 GiB RAM, 2 NVMe; exact model recorded. If the lab host is smaller, absolute targets are rescaled in M0 and the relative rule still binds. |
| Reference template | The upstream benchmark's base image; 2 vCPU, 512 MiB configured guest memory; allocated (touched) memory at idle recorded separately. |
| Client | Same L2 network; closed-loop clients at the stated concurrency; one project and one API key per 10 concurrent clients, with rate limits raised for the benchmark project (the defaults in §8 are lower than the load gate on purpose). |
| Samples | ≥ 2,000 creates per concurrency level after a 200-create warm-up; p99 reported only with ≥ 5,000. |
| Sandbox lifetime | 5 s for latency runs. For the **M1** load gate the envelope is frozen: two lab hosts, a fixed 10 s lifetime, hence ≈ 2,000 concurrent sandboxes at 200/s and ≈ 5,000 at the 500/s burst. The 60 s mean lifetime (≈ 12,000 concurrent) and the three-voter runs belong to **M4**, on three hosts, and are stated with the host count actually used. |
| Dirty working set | Stated per operation row; produced by a fixed in-guest writer. |
| Cold cache | Page cache dropped on the host, template files not pre-read, VMM pool warm. |
| Errors | Denominator is all attempted creates; any non-2xx or a first command that fails counts. |

| Metric | Target (absolute) | Binding relative rule | Gate |
|---|---|---|---|
| Server-side create→ready, warm | c=1: p50 ≤ 60 ms, p95 ≤ 90 ms · c=20: p95 ≤ 150 ms · c=50: p95 ≤ 300 ms | ≤ 1.25 × CubeSandbox on the same host, per concurrency level | M1 |
| SDK request → first command, warm | c=1: p50 ≤ 120 ms, p95 ≤ 200 ms, p99 ≤ 300 ms · c=20: p95 ≤ 350 ms · c=50: p95 ≤ 700 ms | ≤ 1.25 × CubeSandbox measured the same way | M1 |
| SDK request → first command, cold cache | c=1: p95 ≤ 1.5 s | — | M1 |
| Pause (≤ 256 MiB dirty) | p95 ≤ 500 ms | ≤ 1.25 × | M1 |
| Same-node resume | c=1: p95 ≤ 250 ms · c=10: p95 ≤ 450 ms | ≤ 1.25 × | M1 |
| Full snapshot, sandbox frozen time (≤ 64 MiB dirty) | p95 ≤ 100 ms frozen; ≤ 300 ms to API return | — | M1 |
| Clone n=1 / rollback | p95 ≤ 200 ms / ≤ 250 ms | ≤ 1.25 × | M1 |
| Idle memory per sandbox at 500 (reference template) | ≤ 30 MiB amortized whole-host | ≤ 1.2 × | M1 |
| Control-plane share of create latency | p95 ≤ 15 ms (API + audit append + scheduler + etcd + dispatch), on one voter; ≤ 25 ms on three voters | — | M1 (one voter), M4 (three) |
| Create error rate under the c=50 run | < 0.1 % | — | M1 |
| Cross-node resume (≤ 256 MiB delta, 10 GbE, baseline present) | p95 ≤ 2 s | — | **M4** |

### 7.4 Harness

`tools/sbxbench` (Rust driver + the pinned Python SDK for the client-side metric) runs nightly on the lab host and on demand; results are stored as JSON and compared against the last accepted baseline. A regression over 10 % at p95 fails the nightly and opens a triage item. The same harness runs against the `baseline-v28` driver and against a stock CubeSandbox install for the relative rule. Published numbers always name hardware, kernel, template and date.

## 8. Limits and quotas

| Limit | Default | Scope |
|---|---|---|
| Concurrent running sandboxes | 100 | project |
| vCPU / memory per sandbox | 8 vCPU / 16 GiB | project policy |
| Sandbox max lifetime (running) | 24 h | project policy |
| Paused sandboxes / snapshots storage | 100 GiB | project |
| Create rate | 50/s burst, 20/s sustained | API key |
| Templates | 50 | project |

Quotas are enforced in the admission transaction ([02](02-architecture.md) §4.4, [08](08-api-sdk-auth-tenancy.md) §5); a refusal is `429` or `403` with a code naming the dimension. The defaults are per-project safety limits and are deliberately below the platform's load gate; the gate uses a project whose limits have been raised.

## 9. Failure behaviour

| Failure | Behaviour |
|---|---|
| VMM exits unexpectedly | Sandbox → `failed(crashed)`; no automatic restart unless the template declares a restart policy (cold restart with backoff). |
| Guest OOM | `failed(oom_killed)` with the cgroup's memory events attached. |
| Node reboot | Running sandboxes are gone (state `failed(node_restarted)`) unless their template opts into local auto-restart; paused sandboxes and snapshots survive because node state is on persistent disk. |
| Pause fails midway | Sandbox stays `running`; `pause_failed` condition; partial files are removed by finalizer logic keyed on the Operation. |
| Template cache lost | Node marks templates not ready; the scheduler stops placing; distribution repairs. |
| Snapshot upload fails | `remoteStatus = failed` with reason; local use unaffected; retry with backoff; visible in the UI. |
| Agent down, VMM alive | Sandboxes keep running and serving traffic; lifecycle calls return `503`; on agent restart, VMMs are re-adopted by UID. |
