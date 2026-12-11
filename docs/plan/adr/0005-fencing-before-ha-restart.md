# ADR-0005: Confirmed fencing before any HA restart

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

When a host stops responding, its VMs may still be running and writing to shared storage. Restarting them elsewhere without proof that the originals are gone risks two writers on one disk and two machines with one network identity.

## Decision drivers

- Data corruption is worse than downtime.
- A missed heartbeat cannot distinguish a dead host from an isolated one.
- Many sites have incomplete out-of-band management.
- The operator must always be able to see why recovery has not happened.

## Considered options

1. Restart after the host's lease expires.
2. Restart after lease expiry plus a self-fencing watchdog on the host.
3. Restart only after confirmed fencing; otherwise block visibly.

## Decision outcome

Option 3. **Lease expiry is never treated as fencing.** Recovery of a workload proceeds only when one of the following is confirmed ([02](../02-architecture.md) §7.1):

1. **Power fence** (default): power-off through the host's BMC (Redfish, IPMI fallback) and a read-back of the power state. The proof is recorded against the **physical host identity** and incarnation.
2. **Verified exclusion** (opt-in per cluster, off by default), **per workload**: a proof for the workload's complete attachment set — every volume on a backend that revokes the old client and sustains the revocation until readmission, **and** every NIC on an overlay from which the host has been removed, acknowledged by the remaining hosts. One workload's proof authorizes nothing for another, and a proof is bound to the workload's attachment revision, so a hot-plug after it was gathered invalidates it. Workloads with a local volume or a provider-network NIC are power-fence-only, and so is every workload on a host where any workload has a provider-network NIC.

If neither is confirmed, the recovery Operation enters `blocked(fencing_unconfirmed)` and stays visible in the API and console with what was tried and what the operator can do, including a typed, audited attestation that the host is powered off.

Writing a new epoch stops nothing, so evidence and ownership are separate: the transaction that moves ownership **compares the evidence key**. Each confirmed fence increments the node's incarnation; re-placed workloads get a higher placement epoch. A returning host starts nothing by itself: it holds every workload stopped until the control plane has answered, destroys superseded workloads, and only then gets its storage credentials and overlay membership back.

The fault model is crash, hang, omission and partition. A host believed compromised gets power fence and credential revocation; exclusion is not offered for it. Exclusion gives a narrower property than a power fence and is named differently for that reason: a workload recovered that way is **externally fenced** — the old instance has no storage and no path off the isolated host, but may still run and talk to co-located, equally isolated workloads. "At most one active instance" is claimed only for power fence, migration, promotion and resume.

### Consequences

- Good: no split-brain restart by design; the fencing matrix in [14](../14-milestones.md) M4 tests it with three independent observers (guest-side token writer, storage client log, external network observer).
- Good: operators see a named, actionable blocked state rather than silent non-recovery.
- Bad: sites without a reachable BMC, and workloads on provider networks, do not get automatic restart. Preflight tells the operator this before the cluster is used ([15](../15-risks-and-open-questions.md) R-C3).
- Bad: Atlas must hold BMC credentials, which are high-value secrets ([02](../02-architecture.md) §8.4).
- Open: whether a watchdog-based self-fence combined with verified storage exclusion may count as confirmed ([15](../15-risks-and-open-questions.md) Q-2). The default is no, because a watchdog is the failed host's own promise.

## Pros and cons of the options

**Lease expiry.** Simple and fast. Unsafe under partition.

**Lease plus watchdog.** Common in practice. Depends on the failed host behaving correctly while it is failing; acceptable only with an independent storage exclusion, which is what option 3's second rule already requires.
