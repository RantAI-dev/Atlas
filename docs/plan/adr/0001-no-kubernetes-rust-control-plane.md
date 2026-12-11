# ADR-0001: No Kubernetes; a Rust control plane as roles of one binary

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Atlas must run on one server and grow to many, be installed by a small team on premises, and manage VMs, microVM sandboxes, storage and networks as first-class resources. What hosts and structures the control plane?

## Decision drivers

- Smallest deployment is one server; a two-node HA shape is required.
- The owner rules out Kubernetes as substrate or control plane.
- Workloads are KVM guests, not containers; density and start latency targets are in the tens of milliseconds.
- A previous design with a single manager process and a single relational database was a single point of failure.
- Operators need one thing to install, upgrade and reason about.

## Considered options

1. Kubernetes with operators and a VM add-on.
2. A set of independently deployed microservices with a message bus.
3. One versioned Rust binary whose roles (`api`, `scheduler`, `controller`) are enabled per node under systemd, plus a node agent and a narrow privileged executor.

## Decision outcome

Option 3. `atlasd` is one binary (tokio, axum, tonic). Roles are selected by configuration; every control-plane node can run every role; leader election in the state store picks the active scheduler and controller. Supervision, resource limits and restart are systemd's job.

### Consequences

- Good: one artefact and one version to upgrade; a single node runs the whole platform; no container runtime is required on the host.
- Good: roles can be separated onto different nodes later without a redesign.
- Bad: Atlas must implement what an orchestrator would otherwise provide — leader election, reconciliation, scheduling, rolling upgrade, membership ([02](../02-architecture.md)).
- Bad: no ecosystem of ready-made operators; integrations are written against the Atlas API.
- Constraint that follows: reconcilers and resource identity are designed in from the first milestone, not added later ([02](../02-architecture.md) §5).

## Pros and cons of the options

**Kubernetes.** Mature orchestration and ecosystem. Excluded by the owner; also a poor fit for a one-server appliance, for sub-100 ms sandbox creation through an API server and kubelet path, and for fencing semantics the platform must own.

**Microservices with a bus.** Independent scaling. Adds a broker and several deployables to a one-server install, with version-skew combinations that a small team cannot test.

**One binary with roles.** Chosen. Its cost is the control-plane machinery Atlas must write and test; simulation testing ([12](../12-repo-layout-and-engineering.md) §6) is the main control for that cost.
