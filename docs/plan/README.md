# Atlas — implementation plan

> **Read [v1.md](v1.md) first.** It says what is being built now, and which parts of the plan of 11 December 2026
> below no longer hold. Where they differ, v1.md is right.

Atlas is a self-hosted platform, installable on one server and growing to a rack without Kubernetes, that combines AI-agent **sandboxes** (KVM microVMs restored from snapshots in tens of milliseconds, E2B-SDK compatible), **classic virtual machines** (Windows and Linux from ISO, Secure Boot, TPM 2.0, browser console, live migration, HA), and a **storage platform** (block, NFS, S3) — plus a seam that lets an existing model-serving engine run on it.

This directory is the plan. It is written to be executed mostly by AI agents under human ownership of a small set of decisions, and every milestone ends at a gate with evidence, not at a date.

## Executive summary

1. **One control plane, one binary.** `atlasd` (Rust) runs API, scheduler and controllers as roles under systemd, with bundled etcd as the only state store, an unprivileged node agent that dials in over mutual-TLS gRPC, and a narrow root executor with typed verbs. No Kubernetes. ([02](02-architecture.md))
2. **One VMM engine.** Atlas VMM is the sandbox project's Cloud Hypervisor fork (v28-based) forward-ported to current upstream (v55), with classic-VM devices added. There is **no QEMU bridge**: sandboxes ship first; classic VMs ship when the engine passes gates G2–G4, and are offered to untrusted tenants only after G5. ([03](03-atlas-vmm.md))
3. **Tests and an oracle before features.** Each device has an executable contract; the same operation sequences are replayed against the contract model, the Atlas device and QEMU as a black box. QEMU source is never read by agents or copied; a provenance ledger and similarity scan enforce it. ([03](03-atlas-vmm.md) §6–§7)
4. **Sandboxes reuse a proven data plane** (reflink copy-on-write store, in-guest agent, eBPF programs, restore logic) under Atlas's own scheduler, tenancy, policy and API. The binding performance target is relative: within 1.25 × the unmodified reference on the same lab host. ([04](04-sandboxes.md))
5. **Storage is tiered by size and never moves data silently.** One node: LVM-thin, NFS on XFS, an S3 gateway. Two nodes + witness: DRBD 9 with a diskless tiebreaker (recommended, awaiting the owner); the tiebreaker is a vote, not a copy, so a degraded pair writes to one copy and says so. Three or more: Ceph, entered per resource by explicit promotion. ([05](05-storage.md))
6. **Lease expiry is not fencing, and an epoch is not an action.** HA restart happens only after a confirmed power fence (or, where the operator opts in, a per-workload storage-and-network exclusion proof) that the ownership transaction consumes; otherwise recovery is a visible blocked Operation. The invariant everywhere — recovery, migration, promotion, cross-node resume — is at most one active owner. ([02](02-architecture.md) §7.1)
7. **Honest timeline.** Sandbox Preview at roughly 3.5–5 months; hostile-tenant GA at roughly 13–18 months (sandbox-only readiness earlier), conditional on the capacity plan and re-estimated from measured throughput at the end of M0, bounded by wall-clock testing (fuzzing, soak, Windows test content, external review) and, early on, by a single build machine. ([14](14-milestones.md))

## Reading order

| # | Document | Read it for |
|---|---|---|
| 01 | [Product and scope](01-product-and-scope.md) | Pillars, personas, deployment shapes, what ships when, non-goals |
| 02 | [Architecture](02-architecture.md) | Components, state layout, transactions, reconcilers, failure and fencing model, topology transitions |
| 03 | [Atlas VMM](03-atlas-vmm.md) | Forward-port, classic-VM devices, licensing, contracts and oracle, gates G0–G5, lab |
| 04 | [Sandboxes](04-sandboxes.md) | Reuse map, E2B compatibility, lifecycle, cross-node resume, SLOs |
| 05 | [Storage](05-storage.md) | Backends per size, two-node analysis, promotion, S3 matrix, backup |
| 06 | [Networking](06-networking.md) | OVN mapping, sandbox eBPF path, egress proxy, ingress |
| 07 | [GPU and the model-serving seam](07-gpu-and-model-serving-seam.md) | `GpuDevice`, `GpuClaim`, `Service`, `Route`, `ModelArtifact` |
| 08 | [API, SDK, auth, tenancy](08-api-sdk-auth-tenancy.md) | API rules, OIDC, API keys, Cedar, quotas, secrets |
| 09 | [Observability and operations](09-observability-and-operations.md) | Signals, SLOs, audit log, day-2 operations |
| 10 | [UI](10-ui.md) | Console stack, tokens, information architecture, craft rules |
| 11 | [Appliance, install, upgrade](11-appliance-install-upgrade.md) | Image, installer, air gap, A/B updates |
| 12 | [Repository layout and engineering](12-repo-layout-and-engineering.md) | Crates, the gate, build infrastructure, protected and risky paths. The code layout is now in [ADR-0023](adr/0023-code-layout-features-over-platform.md) |
| 13 | [AI development process](13-ai-development-process.md) | Roles and models, independence rules, token strategy, human ownership |
| 14 | [Milestones](14-milestones.md) | M0–M5 scope, exit criteria, fault-injection plans, estimates |
| 15 | [Risks and open questions](15-risks-and-open-questions.md) | Risk register, decisions waiting for the owner |
| — | [ADRs](adr/README.md) | One record per major decision |
| — | [DISCUSSION](DISCUSSION.md) | The critique rounds and how each point was resolved |

Short paths: an **operator** reads 01, 05, 11, 09. A **VMM engineer** reads 03, ADR-0003, ADR-0012, ADR-0013. An **agent starting work** reads 12, 13 and the document for its area.

## Decisions at a glance

| Area | Decision | Record |
|---|---|---|
| Control plane | Rust, roles of one binary under systemd; no Kubernetes | [ADR-0001](adr/0001-no-kubernetes-rust-control-plane.md) |
| State | Bundled etcd: 1 voter → learner → 3 voters; pair needs a witness | [ADR-0002](adr/0002-etcd-as-state-store.md) |
| VMM | One engine, no bridge; classic VMs gated | [ADR-0003](adr/0003-one-vmm-engine-no-qemu-bridge.md) |
| Host protocol | Agent-initiated bidirectional gRPC, mTLS, journaled commands; narrow root executor | [ADR-0004](adr/0004-agent-initiated-host-protocol.md) |
| HA | Confirmed fencing or a visible blocked Operation | [ADR-0005](adr/0005-fencing-before-ha-restart.md) |
| API | REST + OpenAPI, spec/status/generation, Operations, idempotency keys; E2B-compatible face | [ADR-0006](adr/0006-api-resource-model-operations-idempotency.md) |
| Identity | OIDC by discovery, recovery admin, hashed API keys, Cedar at every enforcement point | [ADR-0007](adr/0007-identity-and-authorization-oidc-cedar.md) |
| Network | OVN/OVS for VPCs; eBPF at the sandbox TAP, default-deny; L7 egress proxy with credential injection | [ADR-0008](adr/0008-networking-ovn-and-ebpf.md) |
| Storage | Tiered backends, explicit promotion, published S3 matrix | [ADR-0009](adr/0009-storage-tiers-and-explicit-promotion.md) |
| Two-node storage | DRBD 9 + diskless tiebreaker (**proposed**) | [ADR-0010](adr/0010-two-node-storage-ha-drbd.md) |
| Sandboxes | Pinned upstream data-plane components; Atlas control plane | [ADR-0011](adr/0011-sandbox-reuse-of-upstream-components.md) |
| Method | Device contracts and a differential oracle | [ADR-0012](adr/0012-device-contracts-and-differential-oracle.md) |
| Licensing | Source policy, provenance ledger, similarity scan, counsel sign-off | [ADR-0013](adr/0013-source-licensing-and-provenance.md) |
| Console | Vite + React SPA; visual tokens only from the existing design system | [ADR-0014](adr/0014-console-stack-and-visual-style.md) |
| Host OS | mkosi Debian appliance, signed A/B updates with health rollback | [ADR-0015](adr/0015-appliance-image-and-ab-updates.md) |
| Process | Calibrated model roles; cross-family review; human-owned duties | [ADR-0016](adr/0016-ai-development-roles-and-models.md) |
| Observability | OTLP, Prometheus metrics, separate hash-chained audit log | [ADR-0017](adr/0017-observability-and-audit.md) |
| Model serving | A seam, not an engine | [ADR-0018](adr/0018-model-serving-seam.md) |

## Milestones

| | Name | Outcome | Estimate (elapsed) |
|---|---|---|---|
| M0 | Harness and lab | Gate, oracle tooling, provenance ledger, lab, reference numbers | 1–1.5 months |
| M1 | Sandbox Preview | Single-node E2B-compatible sandboxes with tenancy, policy, egress control | 3.5–5 months |
| M2 | Platform Preview | Single-node block/file/S3, OVN networks, Services and the GPU seam, backup, A/B updates | 6–8.5 months |
| M3 | VM Pilot | Classic VMs incl. Windows 11 for trusted tenants on a published matrix | 6–9 months (gate-driven) |
| M4 | HA Release | Multi-node, pair + witness, fencing, DRBD, Ceph and promotion, live migration | 10–14 months |
| M5 | Hostile-tenant GA | Hostile-tenancy gates, external review, soak | 13–18 months |

The VMM track runs in parallel from M0. Phase 1 builds, CI and every gate are x86_64 only; the design stays architecture-portable. Development machines are for builds and correctness; performance, migration, HA, GPU and Windows evidence comes only from the bare-metal lab.

## What the owner must decide

Open questions are listed in [15](15-risks-and-open-questions.md) §2, each with the default the plan uses meanwhile. The ones that change the plan most: the two-node storage recommendation (Q-1), fencing without a BMC (Q-2), the in-guest container layer (Q-3), who holds the human-owned duties (Q-6), model-provider data terms (Q-9), lab and build hardware and the capacity the gates assume (Q-11, Q-23), the licence of Atlas itself (Q-13), what a degraded pair does with writes (Q-19), and whether recovery without a power fence is offered (Q-18).

## Conventions in these documents

- Every external factual claim carries its URL. Numbers quoted from other projects are reference points, re-measured on Atlas's lab before they are used as targets.
- URLs that point at a moving branch or a "latest" page describe what the source said on 2026-12-11. Anything a gate or a contract depends on is pinned to a release or commit in `provenance/references.tsv` during M0, and the pinned form is what the evidence cites.
- "Gate" means a named set of pass/fail criteria with recorded evidence. "Operation" means the durable API resource for long-running work.
- Machines are named by role (`build-x86`, `dev-box`, lab hosts), not by hostname.
- Status: draft revised after two review rounds recorded in [DISCUSSION](DISCUSSION.md). Nothing here has been built or measured; where a number is a target or an assumption, the text says so.
