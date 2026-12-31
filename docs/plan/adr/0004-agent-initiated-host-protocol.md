# ADR-0004: Agent-initiated gRPC host protocol and a narrow privileged executor

- Status: accepted. For VMs on one server, changed by ADR-0025
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

The control plane must command every host. How do the two sides connect, how are commands made safe against retries, partitions and stale leaders, and which process holds root?

## Decision drivers

- A root-privileged agent that accepts inbound HTTP requests from a manager is a wide privileged surface.
- Hosts may sit behind firewalls; the control plane should not need to reach in.
- Commands must be idempotent and must not be applied by a host that has been superseded.
- A host must keep its workloads running without the control plane.

## Considered options

1. Control plane calls an inbound REST API on a root agent.
2. Agents poll a queue.
3. Agents open a long-lived bidirectional gRPC stream to the control plane over mutual TLS; privileged actions go through a separate, narrow executor.

## Decision outcome

Option 3.

- **Enrollment.** A node joins with a single-use, expiring token; it receives a host certificate that rotates automatically. The token cannot be replayed.
- **Session.** `atlas-agent` dials `atlasd` and holds one bidirectional stream. The agent listens on no network port for control.
- **Commands** carry a command ID, the expected resource generation, the placement epoch, the node incarnation, the issuer's role and fencing token, and a deadline. The agent rejects a command whose epoch or incarnation is stale or whose issuer token is older than one it has seen for that role.
- **Journal: intent before effect.** The agent records the intent before the first side effect and the result after the last. Every effect is keyed by resource UID and epoch and leaves an identity marker, so an intent without a result is resolved by **observing the host**, not by guessing. The control plane never releases a reservation on a timeout alone: it asks, and if the node cannot answer, it waits for the node or for fencing. An empty answer is not enough either, since an accepted command may still be queued: the controller first revokes the command, which the agent journals, and frees capacity only after the revocation is acknowledged and a second observation is empty.
- **Journal loss** starts a new journal epoch in which the agent only reports; the control plane reconciles from inventory.
- **Privilege split.** `atlas-agent` runs unprivileged. `atlas-hostexec` runs as root, exposes a fixed set of typed verbs over a Unix socket with peer-credential checks, validates every argument against an allowlist, and has no general "run command" verb ([02](../02-architecture.md) §8.3). Peer credentials show that the caller is the agent, not that the control plane asked: destructive verbs additionally require a short-lived **grant** signed by the controller and verified by the executor itself. A grant names the verb, a digest of its exact arguments, the object and its placement epoch, the step, the host and its incarnation; it is single-use — the executor journals its consumption before the effect and refuses a second presentation. New objects may be created only on devices listed in the signed host manifest written at install.

### Consequences

- Good: no inbound privileged listener on hosts; one outbound connection per host.
- Good: retries are safe by construction; a deposed leader cannot act.
- Good: workloads survive control-plane outages; state converges on reconnect.
- Bad: the stream must be routed to whichever `atlasd` instance holds it; multi-instance deployments need session routing ([02](../02-architecture.md) §3).
- Bad: every new host capability needs a new executor verb with validation and tests, which is slower than shelling out. That slowness is intended.
- Bad: the journal is a second place state lives; its replay logic needs simulation coverage.

## Pros and cons of the options

**Inbound REST to a root agent.** Simple to build and debug. The agent becomes a network-reachable root service; this is the pattern being replaced.

**Polling.** No long-lived connection. Adds latency that the sandbox hot path cannot afford and still needs the same idempotency rules.
