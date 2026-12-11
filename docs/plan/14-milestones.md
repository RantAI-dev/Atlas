# 14 — Milestones

Milestones are **gates**: each ends when its exit criteria are met with evidence, not on a date. Estimates are ranges with their assumptions stated; they are not commitments.

## 1. Shape

```
Track P (platform)   M0 ──► M1 Sandbox Preview ──► M2 Platform Preview ─────────────► M4 HA Release ──► M5 GA
Track V (VMM)        M0 ──► G1 forward-port ──► G2 device contracts ──► G3/G4 ──► M3 VM Pilot ──────► G5 ─┘
Track U (UI)         M0 shell ─► M1 screens ─► M2 screens ─► M3 screens ─► M4 screens ─► M5 hardening
```

Track V starts in M0 and runs alongside M1 and M2, because its critical path is wall-clock testing that cannot be compressed later. M3 is the point where Track V's output becomes a product capability.

| Milestone | Name | One-line outcome |
|---|---|---|
| **M0** | Harness and lab | The repository, gate, oracle tooling, provenance ledger, build infrastructure and bare-metal lab exist; reference numbers are recorded. |
| **M1** | Sandbox Preview | Single-node Atlas runs E2B-compatible sandboxes on the forward-ported engine with tenancy, policy and egress control. |
| **M2** | Platform Preview | Single-node storage (block, file, S3), OVN networks, Services, GPU inventory, the model-serving seam, backup, A/B updates. |
| **M3** | VM Pilot | Classic VMs (Linux, Windows Server, Windows 11) for trusted tenants on the published hardware matrix. |
| **M4** | HA Release | Multi-node, pair + witness, fencing and HA restart, DRBD pair storage, Ceph and promotion, live migration, cross-node resume, rolling upgrade. |
| **M5** | Hostile-tenant GA | Sandbox and VM hostile-tenancy gates passed; external review closed; soak complete. |

## 2. Assumptions behind the estimates

- One owner making decisions within a working day; one or two people able to do the human-owned reviews in [13](13-ai-development-process.md) §7.
- **One x86_64 build machine (8 cores, 14.5 GB)** plus the development box. This caps Rust build parallelism at about two streams; it is the main reason the lower ends of the ranges are not lower. A second builder or a larger one moves M1–M2 toward the low end.
- The bare-metal lab ([03](03-atlas-vmm.md) §10) is available by week 3 of M0. Each week it is late delays G1 evidence and every performance number by a week.
- The data-terms caveat ([13](13-ai-development-process.md) §2.2) is resolved in M0.
- Phase 1 is x86_64 only.

| Milestone | Duration | Elapsed from start |
|---|---|---|
| M0 | 4–6 weeks | 1–1.5 months |
| M1 | 10–14 weeks after M0 | 3.5–5 months |
| M2 | 10–14 weeks after M1 | 6–8.5 months |
| M3 | Gate-driven; Track V needs 6–9 months from start | 6–9 months |
| M4 | 12–18 weeks after M2, and after M3 for the VM parts | 10–14 months |
| M5 | Wall-clock bound: ≥ 3 months after the M4 feature freeze | 13–18 months |

**These ranges are conditional.** They assume the capacity plan in §5 (dedicated fuzz capacity, exclusive lab weeks, human review hours, an external reviewer booked during M3). None of that throughput has been measured yet. The end of M0 produces measured numbers — gate runtime, agent merge rate against one builder, lab suite durations — and the table is re-issued then; until it is, the dates are planning figures, not forecasts.

Sandbox-only hostile-tenant readiness (gate GS below) can precede VM readiness (G5) by several months because the sandbox device profile is a small subset of an upstream-maintained device model.

---

## M0 — Harness and lab

**Scope**

- Repository: guidelines template installed and finished; workspace skeleton with `atlas-contracts`, `atlas-core`, `atlas-store` (with in-memory `Store`), simulation harness; `scripts/check.sh` green; protected and risky paths; error-code registry; release-feature check; `AGENTS.md`.
- Build: `build-x86` runner with sccache and capped concurrency; build-job interface; verify whether `/dev/kvm` is usable there; `dev-box` for UI. (aarch64 builder deferred.)
- Oracle tooling: `tools/replay`, `trace-diff`, `bisect`, `simscan`; `atlas-device-api` and `atlas-dev-host` (in-process and `vfio-user` server); pinned QEMU oracle build; provenance ledger and `sources.toml`; similarity scan in CI.
- VMM: `atlas-vmm` repository at the pinned upstream tag; forward-port delta extracted and classified (`vmm-delta.tsv`); `baseline-v28` driver behind its dev-only feature.
- Lab: ≥ 2 bare-metal x86_64 hosts with BMC, a datacenter GPU, licensed Windows media, witness-class machine; unmodified CubeSandbox installed on one lab host; `sbxbench` records the reference numbers used by the relative SLO rule.
- UI: Vite shell, tokens, generated-client pipeline, visual-regression harness, `PRODUCT.md`/`DESIGN.md`.
- Process: calibration kit committed; model data terms recorded; counsel review of the source policy requested.
- Spikes with written outcomes: firmware base (edk2 platform choice); **the Windows installer path** — a pinned, unmodified Windows Server ISO on a read-only NVMe namespace through firmware boot, keyboard input, Setup locating its image, first reboot, media detach and cold boot, on a throwaway prototype of the NVMe, framebuffer and i8042 devices, with the failure point recorded if it fails and the fallback chosen ([03](03-atlas-vmm.md) §5.1) — this result precedes freezing any device contract; eBPF loader (`aya` vs `libbpf-rs`); whether upstream CoW-delta snapshots obviate soft-dirty; etcd write-path latency and encoded object sizes on lab NVMe.
- Licence inventory of the eBPF programs and their included headers at the pin, with the upstream clarification request filed ([03](03-atlas-vmm.md) §6).
- Evidence log, orchestrator signing key, branch protection and required checks on both repositories; sandboxed named-job runner; split caches ([12](12-repo-layout-and-engineering.md) §4.1, §5).

**Exit criteria**

1. `scripts/check.sh` prints `check: PASS` in ≤ 10 min on `build-x86`; `--changed` ≤ 2 min for a one-crate change.
2. Gate G0 ([03](03-atlas-vmm.md) §8) passed.
3. Reference sandbox numbers from unmodified CubeSandbox on the lab host are committed with hardware, kernel and date.
4. Delta ledger has every row classified; the three "unknowns" in [03](03-atlas-vmm.md) §3 have written answers.
5. Simulation harness covers the **admission protocol**, not a toy: creates, deletes, spec updates, leader failover mid-batch, agent crash between intent and result, session loss, store restore to an older revision. It checks named invariants (no reservation without a resource and vice versa; `Σ project usage ≤ tenant ceiling`; at most one placement epoch active; orphan reconciler deletes nothing in `recovering` mode). Sufficiency is shown by **seeded defects**: ten planted protocol bugs (for example a counter written twice in one batch, a reservation released on timeout, a placement that ignores a concurrent delete) must each be found within the nightly schedule budget.
6. A deliberately planted forbidden feature, protected-path edit, gate-script edit, forged `check: PASS` line, GPL-similar file, hand-written ledger row and change hidden in a build script are each caught ([12](12-repo-layout-and-engineering.md) §4.1).
7. The Windows installer spike and the firmware spike have written results; if the NVMe-ISO path failed, the fallback decision is recorded as an ADR and Track V's estimate is updated.
8. Measured throughput is recorded and the estimate table in §2 is re-issued.

**Test and fault-injection plan:** self-tests of the gate (above); replay tooling validated on a toy device with seeded bugs (trace-diff must report the first divergence; bisect must shrink to the minimal sequence).

**Dependencies:** lab hardware procurement; Windows licences; repository access for runners.

**Not replaced by build machines:** `build-x86` and the development box are for builds and correctness only. Performance, density, migration, HA, fencing, GPU and Windows-certification evidence comes only from the bare-metal lab.

---

## M1 — Sandbox Preview (single node)

**Scope**

- Engine: forward-port complete; sandbox device profile; restore modes; soft-dirty with fallbacks; VMM process and TAP pools.
- Control plane: `atlasd` roles, etcd single voter, agent session protocol, `atlas-hostexec` with the sandbox verb set, scheduler with batched admission/placement, Operation engine, reconcilers `node`, `sandbox`, `template`, `snapshot`, `egresspolicy`, `quota`, `orphan`, `cert`, `operation`.
- Sandboxes: create/kill/pause/resume/snapshot (full and fs-only)/clone/rollback, idle timeout and auto-resume, template build from OCI image, create-time resize, fresh identity on restore and clone.
- API: native `v1` for sandbox-related kinds and tenancy; E2B-compatible face; idempotency; error registry; OpenAPI.
- AuthN/Z: local bootstrap admin, OIDC by discovery, API keys, Cedar with built-in roles and guardrails, enforcement at API and sandbox proxy.
- Network: eBPF TAP path with default-deny semantics, `atlas-net-bpf`, `atlas-egress` with per-tenant CA and credential injection, `atlas-proxy` ingress.
- Storage: XFS reflink sandbox store through cubecow; local template store.
- Observability: metrics, structured logs, traces to OTLP, audit log (local segments), Operations visible.
- UI: M1 screens ([10](10-ui.md) §10).
- Appliance: mkosi image and installer with preflight and previews; manual (non-A/B) upgrade documented.

**Exit criteria**

1. Gate **G1** passed on the lab host.
2. **E2B release gate** ([04](04-sandboxes.md) §2.3): pinned upstream Python and TypeScript SDK suites and the Atlas conformance suite pass; the compatibility matrix is generated.
3. **SLOs:** every row marked **M1** in [04](04-sandboxes.md) §7.3, under the workload envelope defined there, on the lab host, including the ≤ 1.25 × relative rule against CubeSandbox, at concurrency 1/20/50, warm and cold. (Cross-node resume is an M4 row.)
4. **Load gate**, single voter, two lab hosts, fixed 10 s sandbox lifetime (≈ 2,000 concurrent; [04](04-sandboxes.md) §7.3), full API path, benchmark project with raised limits: (a) 200 creates/s sustained for 30 min and 500/s burst for 60 s, control-plane share of p95 ≤ 15 ms including the audit append; (b) a **24-hour steady-state run at 200 creates/s on a pre-aged store** (database pre-filled to the size expected after 30 days of mixed use), through at least 100 compactions and one defragmentation, with database size, revision history and latency flat at the end — no upward trend; (c) a quota-alarm drill: the store is driven to the 85 % refusal threshold and recovers without manual `etcdctl`; (d) zero quota or placement invariant violations throughout. Encoded sizes of the sandbox, placement and status objects are asserted against the 5 KiB lifetime budget, and the run reports the whole write mix — physical and in-use database size, the fraction of creates converted to Operations, replay-index and Operation cleanup keeping pace, audit checkpoints and settlement writes — not creates alone ([02](02-architecture.md) §4.1).
5. **Isolation suite (sandbox subset):** first-packet; TAP lifetime (pool reuse, agent restart, loader upgrade, removed hook); spoof matrix; cross-tenant matrix including reserved ranges under `internetAccess: open` and DNS rebinding; sibling isolation with the restore barrier (no frame leaves a clone before its policy is live); egress binding tests (one per row of [06](06-networking.md) §4.2, under principals with and without `secret:bind`); idempotency and identity confusion tests ([08](08-api-sdk-auth-tenancy.md) §7); tenant-policy isolation tests — all green. The claims tested are the ones the documents make: credential injection protects the request path, and clones carry the source's application state.
6. **Authorization matrix** complete for M1 kinds; contract test per route.
7. Release-feature check passes on the release artefact; a release binary refuses to start when privilege separation is not in effect. Executor grants: a grant for another host, an expired grant, a grant for a different UID and a create outside the host manifest are each refused.
8. 72-hour single-node soak with churn (create/pause/resume/snapshot/clone/kill mix) with no leak in memory, file descriptors, TAPs, BPF map entries, LVs or etcd keys.

**Test and fault-injection plan**

| Fault | Expected |
|---|---|
| Kill `atlasd api` mid-create | Client retry with the same idempotency key returns one sandbox. |
| Kill scheduler leader during a batch | No reservation without a sandbox; no sandbox without a reservation; new leader within 10 s. |
| Kill agent with 500 sandboxes running | Sandboxes keep serving; agent re-adopts all by UID; journal replays. |
| Kill the host between a VMM start and the journal result, with the controller's deadline expiring meanwhile | The reservation is held until the node answers `Observe`; the sandbox is adopted or cleaned, never double-counted, and capacity is not reused early. |
| Delete the agent journal | Agent starts a new journal epoch, serves only `Observe`; controller reconciles from inventory; nothing is destroyed. |
| Interrupt an incremental capture between each commit step | The last committed capture restores exactly; the next capture is larger, never wrong. |
| Kill a VMM | Sandbox `failed(crashed)`; resources released by finalizers. |
| Kill `atlas-egress` | L7 flows fail closed; recover on restart. |
| Stop etcd for 60 s | Running sandboxes unaffected; API read-only-degraded with a clear error; recovery without manual steps. |
| Fill the sandbox filesystem | Creates refused with a specific code; existing sandboxes bounded by project quota. |
| Power-cycle the host | Paused sandboxes and snapshots intact; orphan reconciler removes only marked artefacts. |
| Disable soft-dirty | Fallback snapshot mode used and reported. |

**Dependencies:** M0; lab host; decision on Q-3 (in-guest container layer) may be deferred, M1 ships with the reused guest stack.

---

## M2 — Platform Preview (single node)

**Scope**

- Storage: LVM-thin volumes and snapshots, images, NFS file shares with per-VPC namespaces, VersityGW buckets, credential issuer, quotas, encryption option; `atlas-backup` with restore verification; control-plane backup and restore procedure.
- Network: OVN on one node — VPCs, subnets, routers, ports, security groups, floating IPs; sandbox-to-VPC attachment; metadata endpoint; host firewall generation.
- Workloads: `Service` (`host` class, and `microvm` class without GPU), `GpuDevice` inventory, `GpuClaim`, `Route` gateway, `ModelArtifact` with node cache, metrics hooks, usage records.
- Platform: A/B updates with boot-health rollback; offline bundle; support bundle; alert rules; optional bundled metrics/log backends; tenant audit shipping to a system bucket.
- UI: M2 screens.

**Exit criteria**

1. S3 conformance run on VersityGW produces the measured matrix ([05](05-storage.md) §6); every "to verify" cell is resolved.
2. Volume data-safety tests: exclusive attach, two-phase delete, thin-pool exhaustion behaviour (VMs — here, `microvm` Services — pause, never corrupt).
3. Backup: back up and restore a volume, a share, a bucket and the control plane; periodic verification runs; a repository restore after key rotation; restore of the control plane onto a wiped node is rehearsed with `atlas-recover`.
   **Store regression:** take snapshot *R*, then create sandboxes, volumes and attachments, then restore *R*: the cluster enters `recovering` mode, nothing created after *R* is deleted, the later resources are adopted, and the operator sees the recovery point ([02](02-architecture.md) §7.2). The same holds for a lagging learner promoted by `atlas-recover`.
4. OVN projection test passes, including rebuild after northbound wipe; cross-tenant matrix extended to VPCs.
5. **Seam end-to-end:** the owner's model-serving engine, packaged as a Service, serves a model through a Route on the lab GPU host using only public APIs ([07](07-gpu-and-model-serving-seam.md) §9).
6. A/B update and forced-failure rollback pass; air-gapped install and update pass.
7. Authorization matrix and contract tests complete for all M2 kinds. Storage-credential revocation: an S3 key revoked by a policy change stops working within the measured, published bound; the bound is in the compatibility matrix. Browser-origin test of [06](06-networking.md) §5 passes.
8. M1 gates still green (regression).

**Test and fault-injection plan:** thin pool to 100 %; NFS server restart under client load; gateway backend instance crash during a streaming response; object-store disk full; corrupt backup chunk (must be detected at verify and at restore); update with a failing health check; northbound DB deleted; Service instance crash loop (backoff, visible condition).

**Dependencies:** M1; lab GPU host; the owner's engine available as an OCI image; decision Q-4 (`host` runtime class).

---

## M3 — VM Pilot (trusted tenants)

**Scope**

- Devices: NVMe with save/restore, framebuffer, `atlas-console`, i8042, virtio-input, UEFI variable service with Secure Boot profiles, vTPM persistence, Atlas firmware build, CPU profiles.
- VM lifecycle: create from ISO or image, start/stop/reboot, disk and NIC hot-plug, snapshots (disk; full checkpoint where gates allow), browser console, cloud-init style metadata.
- VFIO GPU passthrough for VMs and `microvm` Services.
- UI: M3 screens.

**Exit criteria**

1. Gates **G2** (per device) and **G3** (installer matrix) passed on the lab hardware.
2. Gate **G4** items that do not need a second host: checkpoint-manifest atomicity including multi-disk VMs and a pending flush; Secure Boot acceptance, `dbx` rejection and **anti-rollback** (an older variable store is refused; restoring an older snapshot keeps current revocations unless the operator explicitly chooses otherwise); TPM state persistence across stop/start and host reboot; a wiped-host restore of a BitLocker-protected Windows VM from backup that boots and unlocks.
3. VFIO gate: the reset and sanitization procedure for each hardware-matrix entry ([07](07-gpu-and-model-serving-seam.md) §3.1), reset-domain reservation, NUMA placement, and the stated throughput criterion (≥ 95 % of bare metal on the fixed benchmark).
4. Counsel sign-off on the source policy has been on file **since before the first adapted file merged** (the gate enforced it); the eBPF licence question is ruled on; provenance ledger complete and signed for every device crate; similarity scan clean.
5. Console security tests: no unauthenticated path to a console; ticket single-use across API replicas; ticket absent from logs; wrong `Origin` refused; stream closed on revocation and on placement-epoch change; framebuffer disclosure tests pass.
6. Published guest matrix and hardware matrix (v1).

**Test and fault-injection plan:** VMM killed during Windows Setup (VM restarts, disk consistent); swtpm killed (VM pauses or fails closed, never continues without TPM); host reboot with VMs set to auto-start; malformed saved state fed to every device `restore`; UEFI variable store corruption (detected by checksum, VM refuses to boot with a specific error, restore from the previous version offered); console helper killed (VM unaffected, console reconnects).

**Dependencies:** Track V progress since M0; licensed Windows media; lab GPU; counsel.

**Availability note:** VMs are offered only to tenants the operator marks trusted until G5.

---

## M4 — HA Release (multi-node)

**Scope**

- Control plane: enrollment of further nodes; etcd learner → voter transitions; witness profile; session routing across API instances; leader failover.
- Fencing and HA restart: BMC (Redfish/IPMI) power fence, verified exclusion, blocked-Operation path, incarnations and epochs, self-fence watchdog.
- Storage: DRBD pair + witness tiebreaker; Ceph bootstrap and lifecycle (packages + systemd); promotion for volumes, shares and buckets; NFS gateways and RGW for the cluster class.
- Network: OVN across hosts (Geneve), OVSDB Raft, gateway chassis HA, node-to-node proxy hops, sandbox block routing.
- Workloads: VM live migration; cross-node sandbox resume through `atlas-snapstore`; template distribution; Service re-placement; drain.
- Operations: add/remove/replace node, rolling cluster upgrade, CA rotation.
- UI: M4 screens.

**Exit criteria**

1. Gate **G4** completed: live migration counts; fault injection at every ownership-state boundary with **at most one active owner at every instant** and eventual single-owner recovery ([03](03-atlas-vmm.md) §5.9); BitLocker unlock after migration.
2. **Topology transitions** ([02](02-architecture.md) §9) each executed 20 times on the lab, including interruption at every step; no transition leaves the cluster without a documented, tested recovery.
3. **Fencing matrix** (below) passes. In no power-fence, migration, promotion or resume scenario are two instances of one workload *active* at once; in verified-exclusion scenarios the narrower `externally-fenced` property holds — one instance with storage and with any path off the isolated host — and the same-host residual is measured and reported ([02](02-architecture.md) §7.1). Both are verified by three independent observers — a guest-side token writer on the shared volume, the storage backend's own client/lock log, and an external network observer recording which chassis answered for the workload's addresses. A guest writer alone cannot see a duplicate that is alive with its I/O suspended; the other two can.
4. Pair + witness: every single-component failure in [05](05-storage.md) §9 behaves as documented. 200 induced failovers under write load, **distributed over a fault catalogue** rather than repeated — at least 10 each of: node power loss, kernel hang, replication-link loss, management-link loss, both links, witness loss then node loss, failure during resync, failure during a migration's `source-released` window, failure during volume commissioning, return of the isolated ex-primary with suspended I/O — with zero loss of acknowledged writes (independent write-history checker), no dual primary, and the degraded-write policy behaving as configured. For `degradedWrites: block` the test is specific: the peer is killed abruptly under write load and **no write may be acknowledged with one copy**; the checker distinguishes suspended guest I/O from paused vCPUs. If the pinned DRBD version does not pass, `block` is withdrawn from the release ([05](05-storage.md) §4.2). NFS and S3 failover each hold an open locked file and an in-progress multipart upload.
5. Ceph: bootstrap, OSD add/remove/replace, loss of the active manager and active MDS, host loss **during backfill**, upgrade in daemon order — rehearsed. Promotion of each resource type with a crash injected at every sub-step of the cutover under write load: no acknowledged write is missing from the authoritative copy, and reversal after the decision record is exercised as a reverse promotion ([05](05-storage.md) §5).
6. Cross-node resume SLO met (the M4 row); the claim/release/commit protocol tested against a racing origin auto-resume and against two racing remote claimants, with a crash injected between claim, release and commit; compatibility-manifest refusal paths tested.
7. Rolling upgrade N−1 → N under load passes with the version-pair matrix exercised: rollback of one node and of the whole upgrade before finalise with data intact; paused sandboxes taken on N−1 resume after upgrade, remotely, and after rollback; pinned GPU workloads handled as the preflight said; three-voter control-plane share of create p95 ≤ 25 ms, measured in a 24-hour three-voter steady-state run at 200 creates/s on three hosts with a 60 s mean lifetime (or the lifetime the three hosts can hold, stated in the result).
8. Jepsen-style history check on control-plane invariants under partitions (single placement epoch, single attachment, quota conservation) passes on the real cluster, complementing the simulation.

**Fencing and partition matrix**

| Scenario | Required outcome |
|---|---|
| Host power loss, BMC reachable | Power-off confirmed → HA VMs restart elsewhere ≤ 3 min. |
| Host hangs (kernel stall), BMC reachable | Same. |
| Host isolated from control plane, still running, BMC reachable | Power fence succeeds → restart. Workloads on the isolated host are gone before restart. |
| BMC unreachable, verified exclusion **enabled** by the operator, storage and network exclusion verifiable | Verified exclusion → restart only for workloads that qualify. |
| BMC unreachable, exclusion not enabled (the default) or not verifiable | Operation `blocked(fencing_unconfirmed)`; **no restart**; operator attestation path works and is audited. |
| Isolated host returns after its workloads were restarted | Agent holds everything stopped until answered; destroys stale workloads, verified by `Observe`, before credentials and overlay membership are restored; no duplicate. |
| Fenced host is powered back on by someone (or by its power-restore policy) before readmission | Same: nothing auto-starts; storage credentials are still revoked. |
| Verified exclusion enabled; one workload has a provider-network NIC or a local volume | That workload is power-fence-only; others on the host may proceed; no proof is shared between workloads. |
| Host believed compromised | Power fence and credential revocation only; exclusion not offered. |
| Witness lost, then one node lost | No automatic recovery; clear cluster state; documented manual recovery works. |
| Symmetric partition node ↔ node, both reach witness | Exactly one side keeps storage quorum per resource; control plane stays up; no dual-primary. |
| etcd leader isolated | New leader elected; old leader's scheduler/controller writes fail the fencing compare. |
| Fence fails midway (BMC accepts command, power state stays on) | Treated as unconfirmed. |

**Dependencies:** M2; M3 for the VM parts; third lab host for Ceph; witness machine; DRBD module in the image.

---

## M5 — Hostile-tenant GA

**Scope:** no new features. Hardening, evidence, review.

**Gate GS — sandbox hostile tenancy** (may be passed before G5 and released as "sandboxes for untrusted code"):

- Sandbox-profile device set frozen; fuzzing ≥ 2,000 CPU-hours with **a stated floor per component** — each sandbox-profile device, the snapshot/restore state parsers, the agent protocol decoder, the egress proxy's HTTP and TLS front end, and the hostexec verb decoder each get ≥ 150 CPU-hours and report edge coverage — with no new crash in the last 500.
- Full isolation suite for sandboxes: memory, disk, network, timing-channel smoke, clone identity, egress secret non-disclosure.
- eBPF programs: verifier-accepted on the appliance kernel; packet-level contract suite; external review of the patch series.
- `atlas-hostexec`, `atlas-egress`, `atlas-proxy`, authz and the agent protocol covered by external security review with no open high-severity finding.
- 30-day soak at ≥ 500 concurrent sandboxes with churn.

**Gate G5 — VM hostile tenancy:** as defined in [03](03-atlas-vmm.md) §8.

**Other exit criteria**

1. Threat model reviewed and signed by its human owner; every boundary in [02](02-architecture.md) §8.1 has at least one negative test.
2. Rollback of a VMM release and of a host image rehearsed on the lab cluster.
3. Runbooks exist and are exercised for every alert and every blocked-Operation reason.
4. Accessibility audit and performance budgets for the console pass.
5. Documentation: install, operate, API reference, compatibility matrices, hardware and guest matrices, security model, known limitations.

**What bounds M5:** fuzzing hours, soak duration, HLK run time, and the external reviewer's schedule and re-test. These are wall-clock; adding agents does not shorten them. Start the external review engagement and the long fuzzing campaigns during M3–M4, not after.

---

## 3. Cross-milestone rules

- **Evidence is tied to a commit.** A gate record names the commit it was measured at and, by the invalidation rule in [03](03-atlas-vmm.md) §8, the later commits it still covers. A release candidate needs every scheduled suite green at its own commit.

- **No milestone is declared from a development machine.** Evidence for performance, migration, HA, fencing, GPU and Windows comes from the bare-metal lab.
- **Earlier gates stay green.** Each milestone's exit includes the previous milestones' suites.
- **A missed gate is reported as missed.** The milestone does not move forward with a waiver unless the owner signs a written exception naming the risk.
- **Scope cuts are explicit.** If something must move to a later milestone, the scope table in [01](01-product-and-scope.md) §4 is edited in the same change.

## 4. Critical path and what can run in parallel

| Critical chain | Why |
|---|---|
| Lab hardware → reference numbers → G1 → M1 SLO evidence | Nothing performance-related is provable before the lab exists. |
| Forward-port → sandbox runtime on `VmmDriver` → E2B gate | The engine API changes with the forward-port; the runtime is written against the trait, with the `baseline-v28` driver as a dev-only stand-in until the port lands. |
| Device contracts → three-way replay → G2 → G3 → G4 → G5 | Long wall-clock tail; start in M0. |
| Counsel sign-off → classic-device implementation at scale | Contracts and harness work can proceed before it; adapting third-party code should not. |
| DRBD module in image → pair storage → fencing matrix | Kernel-module packaging is easy to underestimate. |
| External review booking → M5 | Lead times are typically months. |

Parallelisable from M0: UI track (against the generated client and a mock server); control-plane simulation tests; device contracts (spec role) ahead of implementers; storage backends on loop devices; documentation and runbooks.

## 5. Capacity plan

The estimates in §2 depend on four scarce resources. The plan allocates them explicitly; a milestone that needs more than its allocation slips, and the slip is visible in advance.

| Resource | Supply assumed | Largest demands | Consequence |
|---|---|---|---|
| **Build machine** (8 cores, 14.5 GB) | ≈ 2 concurrent heavy jobs, 24 h/day | Gate runs for every agent change; nightly correctness suites | Bounds merged changes per day in M1–M2. It runs **no** fuzzing campaigns and produces no gate evidence. A second builder is the cheapest schedule lever (Q-11). |
| **Fuzz capacity** (≈ 64 cores, owned or rented, from M3) | ≈ 1,500 CPU-hours/day | 6 campaigns × 2,000 CPU-hours = 12,000 CPU-hours (five classic devices + the sandbox profile), plus G2's 200 hours per device and re-runs of the "last 500 clean hours" after fixes — budget **20,000 CPU-hours** in total | ≈ 14 machine-days if run back to back; in practice spread over M3–M4 so that crashes are fixed between campaigns. On the 8-core builder alone the same work would take over 100 days at full utilisation, which is why it is not planned there. |
| **Lab hosts** (2, then 3; exclusive use during timing-sensitive runs) | ≈ 44 usable lab-weeks per year per pair | M1: reference runs, SLO and load gates, 72-hour soak (≈ 3 weeks). M3: installer matrix — 5 media × 20 varied passes, roughly 45 min each (≈ 75 hours), repeated after fixes (≈ 3 weeks). M4: the 24-hour three-voter load run with setup and reruns (≈ 1 week), 1,000 migrations (≈ 1 week), 200 catalogued failovers at ≈ 15 min each including resync (≈ 2 weeks with reruns), topology transitions 20× each (≈ 1 week), Ceph lifecycle and promotion (≈ 3 weeks), upgrade matrix (≈ 2 weeks). M5: 30-day soaks for GS and G5 (≈ 9 weeks if sequential; they share hosts only if the workloads are combined). | The lab is the critical resource in M4–M5. A third and fourth host, or running the GS soak on the pair while VM gates use the third host, removes about two months of serialisation. |
| **Human review** (1–2 people) | ≈ 10 hours/week assumed | `unsafe` and guest-memory paths in five or six device crates and the VMM patches; risky-path merges; disputed divergences; threat model; gate sign-offs | The binding constraint on Track V after the devices compile. If review slips more than three working days, Track V stops rather than waives (R-X4). |
| **External review** | One engagement, booked during M3, 4–6 weeks of reviewer time plus a re-test window | Scope: hostexec, authz, agent protocol, egress and ingress proxies, eBPF patch series, VMM devices | Lead time is typically months; an unbooked reviewer at M4 exit moves M5 by that lead time. |

**Consistency check on the dates.** M4 exits at month 10–14. M5 needs at least three further months for soak, the last fuzzing windows, the external re-test and the HLK playlist, so the earliest GA is month 13; the 18-month upper bound assumes one significant gate failure with a re-run. Sandbox-only GS can be reached earlier — its soak and review can start once M2 exits — and is the plan's first hostile-tenant release.
