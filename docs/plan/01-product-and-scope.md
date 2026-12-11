# 01 — Product and scope

## 1. What Atlas is

Atlas is a self-hosted platform that one team can install on a single server and grow to a rack, without Kubernetes. It combines three things that AI-era teams today assemble from separate products:

| Pillar | What the user gets |
|---|---|
| **Sandboxes** | KVM microVM sandboxes for AI agents: start from a snapshot in tens of milliseconds, E2B-SDK-compatible API, pause/resume, snapshot/clone/rollback, default-deny egress with L7 allowlists and credential injection. |
| **Virtual machines** | Classic VMs: Windows and Linux from ISO, UEFI + Secure Boot, TPM 2.0, browser console, live migration, HA restart, GPU passthrough. |
| **Storage** | Block volumes for VMs, NFS file shares, S3 buckets. |

Plus one **seam**: Atlas exposes GPU inventory and allocation, a long-running `Service` workload type, model-artifact storage with a node-local cache, an L7 gateway and metrics/health hooks, so that an existing model-serving engine can run on Atlas. Atlas does not build an inference engine.

All workloads run on **one VMM engine** ("Atlas VMM"). Sandboxes ship first. Classic VMs ship only when Atlas VMM passes the certification gates in [03-atlas-vmm.md](03-atlas-vmm.md); there is no interim second hypervisor ([ADR-0003](adr/0003-one-vmm-engine-no-qemu-bridge.md)).

## 2. Who it is for

| Persona | Job to be done | What they touch |
|---|---|---|
| **Agent developer** | Run untrusted, model-written code safely and fast; fork a state; keep secrets out of the sandbox. | E2B SDK or Atlas SDK, API keys, templates, egress policy. |
| **Platform operator** | Install on owned hardware, add nodes, upgrade, replace a failed disk or host, answer "what happened". | Installer, console, CLI, Operations list, audit log. |
| **Infrastructure user** | Run Windows/Linux VMs, attach volumes, connect them to a private network. | Console, API, VNC console. |
| **ML engineer** | Get GPUs for a model server, store model weights, expose an endpoint. | `Service`, `GpuClaim`, `ModelArtifact`, gateway routes. |
| **Security / compliance owner** | Prove tenant isolation, review who did what, control egress. | Cedar policies, audit log, egress audit, fencing records. |

Target market: GPU-heavy teams running on-prem or in sovereign environments, where a public sandbox service or a public cloud is not an option.

## 3. Deployment shapes

| Shape | Nodes | Control plane | Storage | HA | Notes |
|---|---|---|---|---|---|
| **Single** | 1 | 1 etcd voter | LVM-thin, NFS on XFS, VersityGW; sandbox data on XFS reflink | None. Workloads restart after reboot. | The smallest supported deployment. Everything in the product must work here. |
| **Pair** | 2 | 1 voter + 1 learner | Same as Single, per node | None (documented). Second node adds capacity and a warm copy of control-plane state. | A stepping stone. The UI says plainly that this shape has no automatic failover. |
| **Pair + witness** | 2 + witness | 3 etcd voters (one on the witness) | Replicated block on DRBD with the witness as diskless tiebreaker ([05-storage.md](05-storage.md) §4) | Control-plane HA; VM HA restart with confirmed fencing | The required 2-node HA shape. |
| **Cluster** | ≥ 3 | 3 voters (5 optional at ≥ 5 nodes) | Ceph RBD / CephFS / RGW after explicit promotion | Control-plane HA; VM HA restart after a confirmed power fence (recovery without one is an opt-in with a narrower guarantee, [02-architecture.md](02-architecture.md) §7.1); live migration | Host is the Ceph failure domain. |

The witness is a small machine or VM outside the two nodes. It holds three votes and no data or workloads: an etcd member, the storage tiebreaker and a network-database member ([02-architecture.md](02-architecture.md) §9.5). It serves no API and runs no tenant workload.

## 4. Scope by release

Releases are defined by gates, not dates ([14-milestones.md](14-milestones.md)).

| Capability | Sandbox Preview (M1) | Platform Preview (M2) | VM Pilot (M3) | HA Release (M4) | Hostile-tenant GA (M5) |
|---|---|---|---|---|---|
| Sandboxes, E2B API, templates, pause/resume, snapshot/clone/rollback | ● single node | ● | ● | ● cross-node resume | ● |
| eBPF sandbox policy, L7 egress + credential injection | ● | ● | ● | ● | ● |
| Tenants, projects, OIDC, API keys, Cedar | ● | ● | ● | ● | ● |
| Console UI | ● sandboxes, templates, keys, audit | ● + storage, networks | ● + VMs, console | ● + HA, cluster ops | ● |
| Block volumes, NFS shares, S3 buckets | — | ● single node | ● | ● Ceph promotion, DRBD pair | ● |
| OVN VPCs, subnets, routers, floating IPs | — | ● | ● | ● | ● |
| `Service` workload, GPU inventory, gateway, model cache | — | ● (host class + microVM class without GPU passthrough) | ● GPU passthrough to VMs/Services | ● | ● |
| Classic VMs (Linux, Windows Server) | — | — | ● trusted tenants | ● live migration, HA restart | ● untrusted tenants |
| Windows 11 (Secure Boot + TPM) | — | — | ● | ● | ● |
| Multi-node, 2-node+witness HA, fencing | — | — | — | ● | ● |
| Appliance image, A/B upgrade, air-gap bundle | ● image + manual upgrade | ● A/B | ● | ● rolling cluster upgrade | ● |

## 5. Non-goals

These are out of scope for the plan as written. Each is a deliberate cut, not an omission.

- **No Kubernetes**, as substrate, control plane, or required integration ([ADR-0001](adr/0001-no-kubernetes-rust-control-plane.md)).
- **No inference engine, model router or autoscaler.** Atlas provides the seam only ([07-gpu-and-model-serving-seam.md](07-gpu-and-model-serving-seam.md)).
- **No second hypervisor.** No QEMU, Firecracker or Hyper-V backend in a shipped build.
- **No install on an existing distribution** in the first releases; Atlas ships as an appliance image ([11-appliance-install-upgrade.md](11-appliance-install-upgrade.md)).
- **No GPU live migration** until a separate release decision; VMs with passthrough devices are pinned and excluded from live migration.
- **No vGPU / mediated-device sharing** in the plan horizon; one physical GPU (or one SR-IOV VF where the vendor provides it) is assigned to one workload.
- **No GPU inside snapshot-restored sandboxes.** A sandbox that needs a GPU is a `Service` or a VM.
- **No aarch64 in phase 1.** Builds, CI and every milestone gate are x86_64-only. The code stays architecture-portable so that aarch64 can join the build matrix later as a sandbox target; classic VMs and Windows certification remain x86_64-only ([12-repo-layout-and-engineering.md](12-repo-layout-and-engineering.md) §5).
- **No multi-site / stretched clusters, no cross-cluster federation, no public-cloud bursting.**
- **No billing system.** Atlas exports usage records; pricing and invoicing live elsewhere.
- **No legacy BIOS guests, no IDE/AHCI, no USB device emulation, no audio.** Guests are UEFI with NVMe or virtio storage.
- **No hyperconverged storage on two nodes via Ceph** ([ADR-0010](adr/0010-two-node-storage-ha-drbd.md)).

## 6. Product principles

These come from the owner's engineering rules and bind every design in this plan.

1. **One server is a real deployment.** Nothing may require three nodes to function; features that need more nodes say so in the UI before the user tries them.
2. **Self-configuring first, expert controls second.** OIDC is set up by issuer URL and discovery, not by pasting endpoints. Disk and NIC roles are proposed by preflight and shown as a preview. Advanced fields sit behind progressive disclosure.
3. **Every long action is a visible Operation.** It has an owner, a state, steps, and a reason when blocked. Nothing fails silently and nothing "succeeds" on local state only.
4. **Never silently downgrade.** If fencing is unconfirmed, recovery is blocked and says why. If dirty-page tracking is unavailable, the fallback is recorded on the snapshot. If a storage promotion cannot verify, the old copy stays authoritative.
5. **Tenancy, authorization, idempotency and quotas are in the first version of each API**, not added later.
6. **Development escape hatches do not exist in release builds.** A release binary cannot run without privilege separation, with user-mode networking, or with authorization disabled; CI inspects the release artifact for forbidden features ([12](12-repo-layout-and-engineering.md) §8).
7. **Claims are measured.** Latency, density and compatibility numbers in documentation come from the benchmark harness on the published hardware matrix.

## 7. Compatibility commitments

| Surface | Commitment | Verified by |
|---|---|---|
| E2B SDKs | The pinned upstream E2B Python and TypeScript SDK versions run unmodified against Atlas for the operations in the compatibility matrix ([04-sandboxes.md](04-sandboxes.md) §2). | Release gate: upstream SDK test subset + Atlas conformance suite. |
| Native API | `v1` is stable once M1 ships: additive changes only; removals need `v2`. Error codes never change name or status. | OpenAPI diff check and the error-code registry check in the gate. |
| S3 | Only operations marked *portable* in the published matrix are promised across both backends ([05-storage.md](05-storage.md) §6). | Conformance run against VersityGW and RGW in CI. |
| Guests | A published guest matrix (OS versions × firmware profile × devices). | Installer and soak gates ([03](03-atlas-vmm.md) §8). |
| Hardware | A narrow published hardware matrix (CPU generations, NICs, BMCs, GPUs). Anything else is "may work, not certified". | Lab runs; matrix lives in the repo. |
