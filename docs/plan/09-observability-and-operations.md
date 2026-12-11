# 09 — Observability and operations

## 1. Signals and where they go

| Signal | Produced by | Local default | Optional bundled backend | External |
|---|---|---|---|---|
| Metrics | Every Atlas process exposes Prometheus text format; the agent also exposes per-workload metrics | Each host keeps a small ring of recent samples for the console's live views | VictoriaMetrics (https://docs.victoriametrics.com/) as a managed `Service` | Any Prometheus-compatible scraper or remote-write target |
| Traces | OpenTelemetry SDK in `atlasd`, agent, proxies; W3C trace context propagated API → scheduler → agent → VMM launch | Off by default beyond head-sampled errors | — | Any OTLP endpoint (https://opentelemetry.io/docs/specs/otlp/) |
| Logs | Structured JSON lines to journald | journald with bounded size (per-unit rate limits, 2 GiB or 7 days, whichever first) | VictoriaLogs (https://docs.victoriametrics.com/victorialogs/) | OTLP logs or syslog forwarder |
| Audit | API, enforcement points, egress proxy, `atlas-hostexec` | Append-only segment files (§4) | Queryable through the same VictoriaLogs instance when enabled | Export to an S3 bucket or SIEM webhook |
| Events | Resource condition changes, Operation transitions | Kept on the resource (last 20) and in the event stream (24 h) | — | Signed webhooks |
| Usage | Scheduler and agents | Hourly usage records per project | — | Export API / bucket |

Nothing in this table is stored in etcd except the last few conditions on each resource.

The bundled backends are optional and off on small installs: a single node with 16 GiB of RAM should not be forced to run a TSDB. The console works without them using live host-side data and shows "enable metrics history" where a chart would need them.

## 2. Logging conventions

- JSON lines with fixed field names: `ts`, `level`, `msg`, `component`, `request_id`, `trace_id`, `op_id`, `tenant_id`, `project_id`, `resource_uid`, `node_id`, `error_code`, `error` (internal detail — never returned to clients).
- A client error (`4xx`) is logged at `info`. `warn` and `error` are reserved for conditions an operator should act on.
- No secrets, tokens, or request bodies in logs; a lint denies logging types marked sensitive.
- Guest console output and envd/exec output are **tenant data**, not platform logs: they are stored per sandbox/VM with the tenant's retention and are reachable only through the authorized API.

## 3. Metrics that define health

| Area | Key metrics |
|---|---|
| API | Request rate, latency histogram and error ratio per route and tenant; authn/authz decision latency; idempotency replays; rate-limit rejections |
| Scheduler | Admission latency, batch size, placement failures by reason, quota refusals, leader changes |
| etcd | Commit and fsync latency, DB size vs quota, leader changes, proposal failures, member health |
| Agent session | Connected hosts, reconnects, command latency, journal backlog, clock offset |
| Sandboxes | Create→ready and request→first-command histograms, restore mode used, pool depths (VMM, TAP), pause/resume/snapshot durations, idle memory per sandbox, failures by `errorReason` |
| VMs | State counts, migration duration and downtime, dirty rate, console sessions |
| VMM | Exits by reason, device error counters, dirty-tracking mode, seccomp violations (must be zero) |
| Network | Per-sandbox drops by reason, SNAT port use, BPF map occupancy, OVN convergence lag, tunnel BFD state, egress decisions by action |
| Storage | Pool capacity (allocated and committed), thin metadata use, DRBD connection/resync state, Ceph health and recovery, promotion progress, backup age and last verification |
| GPU | Claim state, utilisation/memory/temperature/ECC (host mode), reset failures, quarantined devices |
| Platform | Certificate days-to-expiry, update slot state, time sync, disk SMART |

Each metric is defined once in `crates/atlas-metrics` with name, unit, labels and cardinality class; a gate check rejects unbounded label values (resource UIDs are allowed only on per-workload metrics exposed by the agent, never on control-plane aggregates).

### 3.1 Service-level objectives for the platform itself

| SLO | Target |
|---|---|
| API availability (HA shapes) | 99.9 % monthly for successful or correctly-refused requests |
| Sandbox create success | ≥ 99.9 % excluding quota/policy refusals |
| Sandbox latency | [04](04-sandboxes.md) §7.3 |
| Policy propagation | 99 % within 2 s |
| Time to detect an unreachable host | ≤ 20 s |
| Time to restart an HA VM after host loss with working BMC | ≤ 3 min |
| Backup freshness | Per plan; alert when a plan misses its window or its verification |

Alert rules ship with the product (as Prometheus-format rule files and built-in evaluation for installs without a TSDB) for every condition that needs action; each alert links to a runbook page in the console.

## 4. Audit log

Separate from operational logs in storage, retention, access control and format.

| Aspect | Design |
|---|---|
| Events | Authentication (success/failure), every mutating API call, every authorization denial, sensitive reads (console open, exec, secret use, credential issue), policy changes with diff, egress proxy decisions, fencing actions and operator attestations, break-glass account use, `atlas-hostexec` verbs |
| Record | `{id, at, tenant, project, actor {type, id, authMethod, sourceIp}, action, resource, decision, policyIds, requestId, opId, outcome, details}` |
| Producers | Every process that emits audit records (each API instance, each `atlas-egress`, each `atlas-hostexec`) is a **producer** with its own ID and its own stream: records carry `{producerId, seq}` with `seq` strictly increasing and gap-free per producer. There is no single per-tenant chain that several writers would have to agree on; a tenant's view is the merge of producer streams filtered by tenant, ordered by time with `(producerId, seq)` as tie-break. |
| Write path | **Intent before effect, outcome after.** For a mutating request the API appends an `intent` record (actor, action, resource, request hash, authorization revision) to its local write-ahead segment and fsyncs it — group-committed, one fsync per ≤ 2 ms batch, inside the request latency budget — **before** the state mutation is attempted. After the mutation it appends an `outcome` record that references the intent (`intentSeq`, result, resulting resource revision). An intent with no outcome means "attempted, result unknown" and is reported as such; it is never silently dropped. A mutation can therefore exist without an outcome record (crash in between) but never without an intent record. |
| Chain and anchoring | Within a producer stream each record carries the hash of the previous. A hash chain that its own writer holds can be truncated or rewritten by that writer, so chains are **anchored**: every 10 s (and at segment seal) each producer submits `{producerId, seq, chainHash}` to the controller leader, which signs it with the audit checkpoint key. etcd holds only the **latest** checkpoint per producer (`audit/ckpt/<producerId>`, one small key overwritten in place — about 0.1 write/s per producer, outside the per-sandbox budget of [02](02-architecture.md) §4.1); the full checkpoint history is appended to the controller's own audit stream, shipped with the segments and, when configured, sent to an external endpoint. A stream is verifiable up to its last checkpoint against a key the producer does not hold. **10 s is the cadence when everything is healthy, not a loss bound.** If the controller or the store is unreachable, records keep accumulating unanchored until the fail-closed rule below stops mutations, so the worst-case unanchored tail is 30 s of records per producer. The verifier reports three separate things per producer: the last **verified** sequence number, the **unanchored tail** (records after it — on a lost host their number is unknown, because nothing signed counted them), and the **shipping backlog** (sealed or open segments not yet in the bucket). |
| Gap detection | The controller tracks the last checkpointed `seq` per producer. A producer that reappears with a lower `seq`, a missing range, or a chain hash that does not extend its last checkpoint raises `audit_gap` and is shown in the console; shipped segments are checked against checkpoints on arrival. |
| Shipping | Segments are sealed at 64 MiB or 5 min and shipped to a system bucket on the storage platform, with retention lock where the backend supports it. |
| When requests fail closed | If a producer cannot append and fsync an intent (disk full, I/O error), it refuses mutating requests with `503 audit_unavailable`; reads continue. The audit partition has a reserved quota separate from other logs, alarms at 70 %, and unshipped segments are never deleted to make room. If a producer has had no anchored checkpoint for **30 s** (three missed checkpoints: controller or store unavailable), it refuses mutating requests by the same rule — which mostly coincides with the store being unavailable for mutations anyway. A controller failover completes well inside that. |
| Test | Kill a producer's host while the checkpoint destination and the bucket are unreachable; the verifier must report the last verified sequence, an unknown tail and the backlog, and must not report the stream as complete. |
| Tenancy | Tenant auditors can read only their tenant's records; operators' access to tenant records is itself audited. |
| Durability gap | Unshipped segments on a host that is lost are recoverable only if its disk is. Signed checkpoints then show how many **anchored** records are missing from which producer, not their content; records the lost host wrote after its last checkpoint (up to 30 s) are not even countable. The amount lost is whatever had not been shipped, which during a shipping outage can be several sealed segments, not one. Nothing in etcd substitutes for the content: idempotency records live 24 hours and Operations 30 days, far less than the audit retention. Sites that need better configure external shipping with a short seal interval. This limitation is documented. |
| Query | Time-ordered listing with filters (actor, action, resource, decision) through the API and console; export as JSON lines; an integrity verification command that walks each producer's chain, checks every signed checkpoint, and reports gaps and unanchored tails. It needs only the audit checkpoint **public** key, so an auditor can run it outside the platform. |
| Retention | Default 400 days, configurable per tenant upward; deletion before retention is not available through the API. |

Egress audit volume can be high; per-request egress records are sampled or aggregated per (sandbox, destination, rule) window by tenant policy, while denials and secret uses are always recorded individually.

## 5. Usage records

Hourly, per project: vCPU-seconds and memory-byte-seconds by workload kind, sandbox count and create count, GPU-seconds by model, storage byte-hours by class, snapshot and backup bytes, egress/ingress bytes, gateway requests. Records are immutable, exported through `GET /v1/usage` and optionally to a bucket. Atlas does not price them.

## 6. Day-2 operations

Every operation below is an `Operation` with preflight, visible steps and a blocked state ([02](02-architecture.md) §6). CLI and console call the same API.

| Operation | Preflight | Steps | Rollback / safety |
|---|---|---|---|
| Add node | Version skew, clock, KVM/IOMMU, NIC and disk proposal | Enroll → inventory → network roles → storage roles → schedulable | Node stays unschedulable until the operator confirms the preview |
| Drain node | Capacity elsewhere for HA workloads; storage redundancy after drain | Cordon → migrate VMs → move Services → pause-and-export or leave sandboxes per policy → verify empty | Cancelable between workloads |
| Remove node | Drained; storage data-safe; not the last voter | Storage removal → etcd member removal → certificate revocation | Refuses when redundancy would be violated |
| Replace disk | Identify by slot/serial with an LED verb where supported | Mark out → wait for redundancy or report loss → replace → re-add | Never auto-wipes a disk that lacks an Atlas marker |
| Fence / recover node | See [02](02-architecture.md) §7.1 | | |
| Add witness / change voters | See [02](02-architecture.md) §9 | | |
| Upgrade cluster | See [11](11-appliance-install-upgrade.md) §5 | | |
| Rotate CA / KEK | Backup of recovery bundle confirmed | Two-phase trust / rewrap | Old material retained until verification |
| Promote storage resource | See [05](05-storage.md) §5 | | |
| Restore control plane | See [05](05-storage.md) §7 | | |
| Support bundle | Scope selection (cluster, node, workload) | Collect versions, redacted config, recent logs, Operation histories, health | Redaction is tested; bundle is encrypted to a support key or downloaded locally |

### 6.1 Runbooks

Runbooks live in the repository (`docs/runbooks/`), are rendered in the console next to the alert or blocked Operation that references them, and are tested: each runbook names the fault-injection scenario in the test suite that exercises it ([14](14-milestones.md), fault-injection plans).

### 6.2 Maintenance mode

A node in maintenance is cordoned and its alerts are suppressed, with an expiry and an owner; a cluster-wide maintenance window suppresses nothing by default but annotates timelines.

## 7. Diagnostics for a single workload

For one sandbox or VM the console and CLI can show: its Operation history, the placement decision and why (filter/score trace kept for the last placement), its host and scope, recent VMM structured logs, network counters and recent policy drops, storage attachments, and a trace of its creation. "Why is this slow / why did this fail" should be answerable from one page without shell access to a host.

## 8. Verification

| Test | Proves |
|---|---|
| Log redaction | A corpus of secrets seeded through every API never appears in logs, traces or support bundles. |
| Audit completeness | For each mutating route, a request produces exactly one audit record; a crash between the audit append and the response leaves a record. |
| Audit integrity | Tampering with a segment is detected by the chain verifier. |
| Alert rules | Each shipped alert fires under its fault-injection scenario and clears afterwards. |
| No-TSDB mode | Console live views and built-in alert evaluation work with the bundled backends disabled. |
| Cardinality | Synthetic load of 10 k sandboxes does not create control-plane series proportional to sandbox count. |
