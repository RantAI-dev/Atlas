# 08 — API, SDK, authentication, authorization and tenancy

## 1. API shape

| Aspect | Rule |
|---|---|
| Style | REST over HTTPS, JSON, OpenAPI 3.1 generated from the Rust handlers with `utoipa` (https://github.com/juhaku/utoipa). The generated document is committed (`api/openapi.json`); the gate fails if it is stale or if a diff against the last release removes or changes anything published. |
| Versioning | Path prefix `/v1`. Additive changes only within a version. |
| Resources | `GET/POST /v1/<kind-plural>`, `GET/PATCH/DELETE /v1/<kind-plural>/{id}`, actions as `POST /v1/<kind-plural>/{id}/<verb>` (`pause`, `resume`, `snapshot`, `clone`, `rollback`, `migrate`, `promote`, …). Project scope comes from the credential or an `Atlas-Project` header; cross-project listing is explicit. |
| Bodies | `{metadata, spec, status}` ([02](02-architecture.md) §4.2). Fields are camelCase; enum values and error codes are lower snake_case; instants are RFC 3339 UTC with exactly three decimals in fields ending `At`; IDs are opaque strings. |
| Concurrency | `PATCH` requires `If-Match: <resourceVersion>` (or the version in the body). Mismatch → `409 conflict`. |
| Lists | `{"data": [...], "nextCursor": "…" | null}` from the first release; `limit` default 50, max 500 (larger values are coerced down; negative is an error); filters by label and by status phase. |
| Watch | `GET …?watch=true&cursor=…` as server-sent events; the cursor is the store revision of a list or of the last event, not an object's `resourceVersion`, so a watch also delivers placement-only and status-only changes ([02](02-architecture.md) §4.2). Delivered for list views and Operations; the console uses it instead of polling. |
| Long-running | `202` with an `Operation` and `Location: /v1/operations/{id}`; `Operation` supports watch and `POST …/cancel`, and exposes `blocked.actions` ([02](02-architecture.md) §6). |
| Idempotency | `Idempotency-Key` header on every `POST`. A key is unique per tenant, project and principal; the record (24 h) holds a hash of the canonical request including the **effective project**. A replay is answered only for the same principal, the same canonical request and a **current** authorization; a different request with the same key returns `409 idempotency_key_reuse`. A replay never re-delivers a one-time secret. Sandbox create has a shorter window (the sandbox's lifetime plus 10 min): it keeps a compact replay-index entry instead of a 24 h record, a replay re-evaluates the create authorization as well as read access, and every sandbox has a fresh UID ([02](02-architecture.md) §6). |
| Errors | One body, built by one function: `{"error": {"code", "message", "requestId", "errors"?, "details"?}}`. Codes come from `.agents/error-codes.tsv`; handlers can only return a registered code. No internal text in messages. Statuses from the fixed table: `400` for any malformed or invalid request (no `422`), `401` with `WWW-Authenticate`, `403`, `404` (also for another tenant's resource, with an identical body), `409`, `429` and `503` always with `Retry-After`, `502`/`504` for a failing dependency. |
| Request identity | Every request has an `X-Request-Id` (accepted or generated), returned in the response header, in the error body, and in every log line and trace. |
| Health | `/health` (process only) and `/ready` (dependencies; `503` when etcd is unreachable). |
| Limits | Per-key and per-tenant rate limits (token bucket, cluster-approximate through per-instance shares); body size limits per route; pagination caps. |

The E2B-compatible face is a separate router that follows the upstream shapes exactly and does not use these conventions ([04](04-sandboxes.md) §2).

### 1.1 Resource catalogue (v1)

`tenants` · `projects` · `members` · `api-keys` · `policies` · `identity-providers` · `nodes` · `operations` · `audit-events` · `sandboxes` · `templates` · `sandbox-snapshots` · `egress-policies` · `secrets` · `vms` · `images` · `volumes` · `volume-snapshots` · `file-shares` · `buckets` · `storage-credentials` · `storage-pools` · `vpcs` · `subnets` · `routers` · `ports` · `floating-ips` · `security-groups` · `services` · `routes` · `gpu-devices` · `gpu-claims` · `model-artifacts` · `backup-plans` · `backup-runs` · `quotas` · `usage` · `cluster` (settings, members, upgrade).

Each kind lives in its own module that registers its routes, its Cedar actions and its reconciler, so adding a kind does not edit a shared table ([12](12-repo-layout-and-engineering.md) §3).

## 2. SDKs and CLI

| Client | Source | Notes |
|---|---|---|
| Console API client (TypeScript) | Generated from `api/openapi.json` | Used by the UI; never hand-written ([10](10-ui.md) §2). |
| `atlas` CLI (Rust) | Generated client + hand-written commands | Device-code OIDC login or API key; `atlas op watch`; `--output json`; talks only to the public API. Ships in the appliance and as a standalone binary. |
| Atlas SDKs (Python, TypeScript) | Generated core + a thin hand-written sandbox layer for the Atlas extensions (snapshot, clone, rollback, egress rules) | Published after M1; for the E2B-compatible surface users can keep the upstream E2B SDKs. |
| Terraform/OpenTofu provider | Later (after `v1` is frozen) | Not in this plan's milestones. |

## 3. Authentication

### 3.1 Users: federated OIDC

- An operator adds an identity provider by **issuer URL only**. Atlas fetches `/.well-known/openid-configuration` (OpenID Connect Discovery: https://openid.net/specs/openid-connect-discovery-1_0.html), validates it, and shows what it found (endpoints, supported scopes and claims, signing algorithms) with a "test sign-in" step before saving. Manual endpoint entry exists only behind an "advanced" disclosure for non-conforming providers.
- Flow: authorization code with PKCE (RFC 7636: https://www.rfc-editor.org/rfc/rfc7636), handled entirely by the API role (backend-for-frontend). The browser never holds tokens: the session is an opaque, `HttpOnly`, `Secure`, `SameSite=Lax` cookie referencing server-side session state; state-changing requests also require a CSRF token header.
- Claims mapping: the user identity is the pair **(`iss`, `sub`)** from a validated ID token — `sub` is only unique within one issuer (https://openid.net/specs/openid-connect-core-1_0.html#ClaimStability), so two providers issuing the same `sub` are two different Atlas users, and e-mail is never used as an identifier. A configurable groups claim → Atlas groups, namespaced by provider; mapping rules assign tenants and roles. A sign-in that matches no mapping gets a clear "no access assigned" page, not an empty console.
- Session lifetime follows the provider's refresh; sign-out is local plus RP-initiated logout where the provider supports it. Sessions are revocable per user by an administrator.
- CLI: OAuth 2.0 device authorization grant against the same provider (RFC 8628: https://www.rfc-editor.org/rfc/rfc8628).

### 3.2 Bootstrap and recovery

At install, a local administrator is created with a password and one-time recovery codes; it exists so the cluster can be configured before OIDC and recovered if the provider is unreachable. Once an OIDC provider is active, the local account is restricted to recovery actions (identity provider configuration, policy repair), each use raises an alert, and it can be disabled only together with a tested second recovery path.

### 3.3 API keys

- Format: `atl_<keyId>_<secret>` — `keyId` (public, 16 chars) addresses the record; `secret` is 32 random bytes, shown once.
- Storage: `apikeys/<keyId>` holds a keyed hash (HMAC-SHA-256 under a server-side key) of the secret, plus tenant, project, scopes, optional source-CIDR restriction, expiry, creator and last-used time. High-entropy secrets make a fast keyed hash the right primitive; password hashing is used only for the local administrator.
- Scope: a key is bound to one project and carries a role or an explicit action list; Cedar evaluates the key as its own principal type.
- Presentation: `Authorization: Bearer …` on the native API; `X-API-Key: …` on the E2B face. The E2B face accepts Atlas keys unchanged.
- Rotation: create-then-revoke with overlap; keys can be listed by last use; revocation takes effect cluster-wide within the watch propagation delay (target < 2 s).

### 3.4 Workload and service identity

- Hosts: mTLS certificates ([02](02-architecture.md) §3).
- Service accounts: project-scoped principals with API keys, for automation and for the model-serving engine.
- Sandbox data plane: per-sandbox envd access token, minted at create, checked by `atlas-proxy` and envd. A replayed create does not return it again; a client that lost the response obtains a token through the connect call under its current authorization.
- Console sessions for VNC: single-use console tickets ([03](03-atlas-vmm.md) §5.3).

## 4. Authorization: Cedar

Authorization decisions are made by Cedar (https://www.cedarpolicy.com/; Rust implementation https://github.com/cedar-policy/cedar), embedded in-process through crate `atlas-authz`.

### 4.1 Model

| Element | Definition |
|---|---|
| Principals | `User`, `Group`, `ApiKey`, `ServiceAccount`, `Node` |
| Resources | One entity type per kind, each with parents `Project` → `Tenant` → `Cluster` |
| Actions | `<kind>:<verb>` — for example `sandbox:create`, `sandbox:exec`, `sandbox:connect_port`, `vm:console`, `volume:attach`, `secret:use`, `secret:bind` (set a secret's approved origins — separate from using it, [06](06-networking.md) §4.1), `fileshare:attach_vpc`, `snapshot:use_live` (start a sandbox from a capture or live-state template that carries another sandbox's memory, [04](04-sandboxes.md) §5.4), `bucket:issue_credential`, `route:invoke`, `gpuclaim:create`, `service:create_host_class`, `node:fence_attest` |
| Context | Request attributes: source IP, authentication method and age, MFA claim if present, requested resource attributes (size, runtime class, network exposure) |
| Schema | A Cedar schema generated from the resource registry; policies are validated against it on write |

### 4.2 Policy layers

1. **Built-in role policies** (`owner`, `admin`, `developer`, `viewer`, `auditor`, `billing`) shipped with the release, readable, not editable.
2. **Tenant policies** written by tenant administrators.
3. **Cluster guardrails** written by the operator as `forbid` policies that no tenant policy can override (for example: `host`-class Services, provider networks, fencing attestation, public sandbox ports).

Default is deny. Policies are versioned resources (`policy/<ten>/<id>`); changes are audited with a diff; a dry-run endpoint (`POST /v1/policies:evaluate`) answers "would principal P be allowed action A on resource R, and which policy decided".

**Tenant isolation does not depend on what tenant policies say.** Validating that a tenant policy "references only its own entities" is not enough: a broad `permit(principal, action, resource)` names no foreign entity and still matches foreign requests. Isolation is enforced outside the tenant-editable layer, in two ways that each suffice:

- **Scoped evaluation.** A tenant's policies are stored and evaluated only in that tenant's policy set. The enforcement point selects the policy set by the **resource's** tenant; a request whose principal belongs to another tenant is evaluated against the resource tenant's set with that foreign principal, and no built-in role grants anything to a principal outside the tenant. Tenant A's policies are never loaded for a decision about tenant B's resource.
- **A platform scope check before Cedar.** `atlas-authz` first verifies, in Rust and not in policy, that the principal's tenant equals the resource's tenant or that an explicit cross-tenant grant resource exists (an operator-only kind). It also checks every **referenced** resource in the request — the secret named in an egress rule, the snapshot named in a create, the volume named in an attach, the route's target — with the same rule and its own action. A reference to another project's or tenant's resource fails here regardless of policy.

**Evaluation errors.** Cedar skips a policy whose evaluation errors and reports a diagnostic (https://docs.cedarpolicy.com/auth/authorization.html). A skipped `permit` only denies, but a skipped `forbid` could allow. Atlas therefore treats **any** diagnostic as a deny for that request and raises an alert naming the policy; guardrail `forbid` policies are validated against the schema in strict mode so that they cannot error at run time, and a guardrail that fails validation cannot be saved.

**Consistency of what is enforced.** Policies and the entity data they are evaluated over (group membership, resource parents, attributes) are published together as one **authorization revision**. An enforcement point evaluates a request against a single revision; it never mixes policies from one revision with entities from another.

### 4.3 Enforcement points

| Point | What is checked | Where |
|---|---|---|
| API | Every request, after authentication and before any state read that could leak existence | `atlas-api` middleware; a route without a declared action fails to compile into the router |
| Console and exec channels | `vm:console`, `sandbox:exec` at ticket issue, at connect, and periodically while the stream is open ([03](03-atlas-vmm.md) §5.3) | API role |
| Sandbox ingress | `sandbox:connect_port` for non-public ports; envd token | `atlas-proxy` |
| Egress secrets | `secret:use` by the rule's author and `secret:bind` for the origin binding — two different permissions ([06](06-networking.md) §4.1) — at create/update and when the proxy loads rules | API + `atlas-egress` |
| Storage credentials | `bucket:issue_credential`, `fileshare:attach_vpc`, `volume:attach` | `atlas-storage` credential issuer |
| Gateway | `route:invoke` | `atlas-proxy` |

Each data-plane component holds a read-only, watch-fed copy of the authorization revision and entity slice it needs; decisions are local (no per-request call to the API). Components expose the revision they are enforcing, and the API reports convergence.

**Staleness and partitions.** Propagation is a distributed-system property that Atlas must provide; it does not follow from Cedar.

| Situation | Behaviour |
|---|---|
| Normal | Target: a change is enforced everywhere within 2 s (measured; reported per component). |
| Enforcement point loses its watch | It keeps serving on its last revision for at most `maxAuthzStaleness` (default 30 s), then **fails closed**: the proxy rejects new connections, the egress proxy rejects new requests, the storage issuer stops issuing. The bound is the published worst-case revocation delay for a partitioned component. |
| Already-open streams (exec, console, proxied connections, WebSockets) | Re-evaluated on every revision change and at least every 30 s; closed when the decision becomes deny or when the component goes stale. |
| Credentials already issued to a backend (S3 access keys, NFS exports) | Cedar authorizes issuance; the backend enforces afterwards. Revocation is therefore an action on the backend — delete the key, remove the export — performed by the issuer when the authorization revision changes the decision, with a measured bound per backend ([05](05-storage.md) §2). Where the backend enforces expiry itself (temporary credentials on the cluster object store), keys are issued with the shortest TTL the client can use, so an unreachable backend still converges. Where it does not (issuer-managed keys on the single-node gateway), the bound is the issuer's reachability of the backend and is published as that, not as a TTL. |
| Revoked API key | Same path: key records are part of the revision. |

Every decision on a mutating or sensitive action is written to the audit log with the determining policy IDs and the authorization revision.

## 5. Tenancy

| Level | Holds | Isolation |
|---|---|---|
| **Cluster** | Nodes, pools, GPU devices, identity providers, guardrails | Operator roles only |
| **Tenant** | Projects, members, tenant policies, tenant egress CA, quota ceiling | Key prefix; Cedar parent; separate egress CA and encryption context; separate RGW tenant / RADOS namespace; separate audit stream |
| **Project** | All workload and storage resources, API keys, secrets, quotas | The unit of quota, of API-key scope and of default network isolation (one default VPC per project) |

- A single-team install has one tenant (`default`) and one project; nothing in the UI forces the user to think about tenancy until a second tenant exists.
- Names are unique per project; IDs are globally unique.
- **Quotas** are per project with a tenant ceiling: vCPUs, memory, running sandboxes, sandbox create rate, VMs, volumes and bytes per storage class, snapshots bytes, buckets and bytes, file-share bytes, floating IPs, GPUs (count, per model), Services, secrets. The conservation rules are in §5.1.
- **Deletion** of a project or tenant is an Operation that enumerates and deletes contained resources through their own finalizers; it refuses to start while protected resources (volumes with deletion protection, buckets with object lock) exist and lists them.
- **Noisy-neighbour controls:** per-project CPU shares and I/O weights on workload cgroups, sandbox create rate limits, per-tenant egress and ingress rate limits.

### 5.1 Quota conservation

One authority changes counters: the scheduler leader, in its serialized transaction stream ([02](02-architecture.md) §4.4). Nothing else writes `quota/` keys — the hourly reconciler only *detects* drift and asks the scheduler to repair it.

| Element | Rule |
|---|---|
| Two ceilings | Every admission checks and updates **both** `quota/<ten>/<prj>` and `quota/<ten>/_` in the same transaction. A tenant active in several projects cannot exceed its ceiling by spreading load, because the tenant key is one key. |
| States | Each dimension has `reserved` (admitted, not yet confirmed) and `committed` (confirmed by observed state). A reservation has a durable `reservationId` recorded on the resource's `place/` key; confirmation and release are idempotent by that ID. Usage = reserved + committed. For fast-path sandboxes, confirmation costs no transaction of its own: the scheduler folds `reserved → committed` into the next write it makes to that counter key anyway, so the counters are written twice per sandbox lifetime (admit, release), as budgeted in [02](02-architecture.md) §4.1. |
| What is charged, by dimension | **Compute (vCPU, memory, GPUs, running counts):** the requested amount at admission; released when finalizers have run. **Provisioned storage (volumes, share and bucket quotas):** the provisioned size, not bytes used — a bucket or share cannot grow past its own quota because the backend enforces it (XFS project quota, RGW quota), so direct S3 uploads cannot exceed what was charged. **Measured storage (snapshots, paused sandboxes, backups):** these grow after creation; they are charged from measurement, settled every 60 s by the scheduler from agent reports. These are **admission thresholds, not hard limits**: usage can pass the ceiling by what running workloads write between two settlements. Hard limits are only those a backend enforces at write time (a volume's size, an XFS project quota). The cluster object store's bucket and user quotas are in between: each gateway caches usage, so several gateways can overshoot briefly (https://docs.ceph.com/en/squid/radosgw/admin/#quota-cache); the documentation states which kind each dimension is. When a project is over its ceiling on a measured dimension, **new** snapshots, pauses and clones are refused; existing data is never deleted to enforce a quota. |
| Multi-child operations | A clone or fork of *n* reserves *n* at once and settles per child ([04](04-sandboxes.md) §2.2). |
| Capacity leases (fallback mode only) | A lease's full amount is `reserved` from the moment it is granted. It returns to the pool only after the node reports what it used, or after the node is fenced. A lease is never reclaimed on a timeout. |
| Repair | Drift between counters and resources is logged with both values and repaired by the scheduler; a repair that would *lower* usage is applied only after two consecutive consistent reads, so a transient read cannot free capacity that is in use. |

Test: one tenant, several projects, concurrent admission at the ceiling while the repair job and a leader failover run — the invariant `Σ project usage ≤ tenant ceiling` and `usage == Σ resources` (after settlement) must hold in the simulation and on a real cluster.

## 6. Secrets

`Secret` values are write-only through the API (create, rotate, delete; never read back). They are envelope-encrypted with a per-tenant data key wrapped by the cluster KEK ([02](02-architecture.md) §8.4), delivered only to the component that needs them (egress proxy for injection, agent for volume encryption, backup engine for repository credentials), and referenced by ID in specs. Every use is audited by ID.

## 7. Verification

| Test | Proves |
|---|---|
| Contract test per route | Unauthenticated → `401`; broken body → `400`; response matches the error schema; no key contains `_`; another tenant's ID → `404` with the same body as a random ID. |
| Authorization matrix | Role × action × resource-ownership table generated from the registry; every cell asserted. A new route without a matrix row fails the gate. |
| Idempotency | Replays under concurrency return one result; key reuse with a different body is rejected; the same key and body from a **second principal or with a different effective project** does not return the first caller's response; a replay after the caller's permission was revoked is refused; a replayed credential-creating call does not return the secret again. |
| Identity | Two issuers presenting the same `sub` map to two users. |
| Tenant isolation without tenant cooperation | A tenant policy of `permit(principal, action, resource)` grants nothing outside the tenant; a request that references another tenant's secret, snapshot, volume or route target is refused; a guardrail whose evaluation errors denies. |
| OIDC conformance | Discovery against several providers' metadata fixtures; PKCE, nonce and state handling; token signature and audience validation; clock-skew bounds. |
| Policy propagation | A revoked key or a new `forbid` is enforced at every enforcement point within the target time. With one enforcement point **disconnected** from the control plane: it fails closed within `maxAuthzStaleness`, its open streams are closed, and an S3 key revoked meanwhile stops working within the backend's measured bound. |
| OpenAPI stability | Diff against the last released document allows additions only. |
