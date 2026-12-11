# ADR-0017: OpenTelemetry, Prometheus metrics, separate audit log

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Operators need metrics, logs and traces for the platform and its workloads; tenants need a record of who did what. Atlas runs from one server upward and must not make an observability stack a prerequisite, nor put telemetry in the control-plane state store.

## Decision drivers

- Telemetry volume must never threaten the state store.
- Operators often have their own monitoring; Atlas should feed it by standard protocols.
- An audit record has different integrity, retention and access rules from a debug log.
- A node must not fill its disk with logs.

## Considered options

1. Store metrics and events in the control-plane database.
2. Require a full bundled observability stack.
3. Standard emission (OpenTelemetry, Prometheus exposition) with optional bundled backends, and a separate audit log.

## Decision outcome

Option 3 ([09](../09-observability-and-operations.md)).

- **Emission:** traces and logs over OTLP (https://opentelemetry.io/docs/specs/otlp/); metrics in Prometheus exposition format on a scrape endpoint.
- **Backends:** none required. The appliance can enable bundled VictoriaMetrics and VictoriaLogs (https://docs.victoriametrics.com/) for sites with nothing else; otherwise Atlas exports to the operator's systems.
- **Local logs:** journald with a fixed size bound.
- **Audit:** separate append-only streams, one per producer (each API instance, egress proxy and privileged executor), with gap-free sequence numbers and a hash chain. An **intent** record is made durable before a mutation is attempted and an **outcome** record after, so a change never exists without a record of the attempt. Because a writer can rewrite its own chain, chains are **anchored**: every 10 seconds each producer's position and chain hash are signed by the controller with a key the producer does not hold. Segments are shipped to a system bucket and optionally to an external endpoint. It is not derived from debug logs and the content is not stored in etcd.
- **Usage records** for metering are a third stream with their own schema.

### Consequences

- Good: works with whatever the operator already runs; nothing extra on a single server unless enabled.
- Good: the state store holds no time series.
- Good: audit integrity can be verified up to the last signed checkpoint with only a public key; records newer than that are reported as unanchored (10 seconds of them when healthy, at most 30 before mutations fail closed), and missing ranges are detected.
- Bad: with no backend enabled, the console can show only current state and short local history; the console says so rather than showing empty charts.
- Bad: on a single node the audit log shares a failure domain with the data it describes unless external shipping is configured (R-S6). Checkpoints then show how much is missing, not what.
- Bad: mutating requests fail closed when an intent cannot be made durable; the audit partition is a new way for the API to become unavailable.
- Bad: three streams with three schemas to keep stable.

## Pros and cons of the options

**Database-stored metrics.** One store. Write volume and retention fight with control-plane data; a known failure pattern.

**Mandatory bundled stack.** Complete out of the box. Heavy on one server and redundant where monitoring exists.
