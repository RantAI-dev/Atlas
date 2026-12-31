# Architecture decision records

Format: MADR (https://adr.github.io/madr/). One decision per file. A record is changed only by a new record that supersedes it; `docs/plan/adr/**` is a protected path.

Status values: `accepted` (decided by the owner), `proposed` (recommended by the plan, awaiting the owner), `superseded by ADR-NNNN`.

| # | Decision | Status |
|---|---|---|
| [0001](0001-no-kubernetes-rust-control-plane.md) | No Kubernetes; a Rust control plane as roles of one binary | accepted |
| [0002](0002-etcd-as-state-store.md) | Bundled etcd as the only control-plane state store | accepted |
| [0003](0003-one-vmm-engine-no-qemu-bridge.md) | One VMM engine for sandboxes and classic VMs; no QEMU bridge | superseded by 0019 for v1 |
| [0004](0004-agent-initiated-host-protocol.md) | Agent-initiated gRPC host protocol and a narrow privileged executor | accepted, changed for VMs by 0025 |
| [0005](0005-fencing-before-ha-restart.md) | Confirmed fencing before any HA restart | accepted |
| [0006](0006-api-resource-model-operations-idempotency.md) | REST resource model, durable Operations, idempotency keys | accepted |
| [0007](0007-identity-and-authorization-oidc-cedar.md) | OIDC federation, hashed API keys, Cedar authorization | accepted, extended by 0021; v1 has fixed roles in place of Cedar |
| [0008](0008-networking-ovn-and-ebpf.md) | OVN/OVS for VPCs, eBPF at the sandbox TAP, L7 egress proxy | accepted |
| [0009](0009-storage-tiers-and-explicit-promotion.md) | Storage tiers by deployment size with explicit promotion | accepted |
| [0010](0010-two-node-storage-ha-drbd.md) | Two-node storage HA with DRBD 9 and a diskless tiebreaker | accepted, if its trial passes |
| [0011](0011-sandbox-reuse-of-upstream-components.md) | Reuse CubeSandbox data-plane components as pinned upstreams | accepted |
| [0012](0012-device-contracts-and-differential-oracle.md) | Executable device contracts and a differential oracle | superseded by 0019 for v1 |
| [0013](0013-source-licensing-and-provenance.md) | Source licensing policy and provenance ledger | accepted, pending counsel |
| [0014](0014-console-stack-and-visual-style.md) | Vite + React console with borrowed visual tokens only | accepted |
| [0015](0015-appliance-image-and-ab-updates.md) | Debian appliance image with signed A/B updates | accepted, extended by 0020 |
| [0016](0016-ai-development-roles-and-models.md) | AI development roles, models and independence rules | accepted |
| [0017](0017-observability-and-audit.md) | OpenTelemetry, Prometheus metrics, separate audit log | accepted |
| [0018](0018-model-serving-seam.md) | Model serving is integrated through a seam, not built | accepted |
| [0019](0019-qemu-over-qmp-for-v1.md) | QEMU for virtual machines in v1, driven directly over QMP | accepted |
| [0020](0020-one-package-set-iso-and-installer.md) | One set of packages, delivered as an ISO and as an installer | accepted |
| [0021](0021-direct-ldap-sign-in.md) | LDAP and Active Directory as a second way to sign in | accepted |
| [0022](0022-one-api-console-cli-mcp.md) | One public API behind the console, the command line and MCP | accepted |
| [0023](0023-code-layout-features-over-platform.md) | Features as folders over one platform crate; records as JSON in etcd | accepted by merging it |
| [0024](0024-console-foundation.md) | The console's foundation: one example feature, parts that cannot be used wrongly | accepted by merging it |
| [0025](0025-how-a-vm-runs.md) | How a VM runs: an agent without root, and systemd as the one that starts it | accepted by merging it |
