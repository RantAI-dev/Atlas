# ADR-0006: REST resource model, durable Operations, idempotency keys

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Clients (console, CLI, SDKs, automation, AI agents) create and change resources whose realisation takes from milliseconds to hours and can fail halfway. The API must make retries safe, long work observable, and client generation mechanical.

## Decision drivers

- Retries after timeouts must not create duplicates.
- Long actions (promotion, migration, upgrade) need durable progress, cancellation and blocked states.
- One description of the API should generate the UI client, SDKs and contract tests.
- The sandbox API must be compatible with existing E2B SDKs.

## Considered options

1. RPC-style endpoints returning final results synchronously.
2. gRPC as the public API.
3. REST with OpenAPI, declarative resources (`spec` / `status` / `generation`), durable Operation resources, and idempotency keys.

## Decision outcome

Option 3 ([08](../08-api-sdk-auth-tenancy.md)).

- **Resources** have `metadata` (UID, name, tenant, project, generation, resourceVersion), a client-owned `spec` and a controller-owned `status` with conditions. Writes use optimistic concurrency, and each part is stored under its own key with one writer ([ADR-0002](0002-etcd-as-state-store.md)).
- **Operations** are stored resources: any action that is not complete when the request returns produces one, with steps, progress, a terminal result, and the non-terminal state `blocked` with a machine-readable reason.
- **Idempotency.** Mutating requests accept `Idempotency-Key`. A key is unique per tenant, project and principal and is stored with a hash of the canonical request including the effective project. A replay is answered only for the same principal, the same request and a current authorization; a different request with the same key is rejected; a replay never re-delivers a one-time secret. Sandbox create keeps only a compact replay-index entry for the sandbox's lifetime plus ten minutes instead of a 24-hour record; identity is never derived from the key, so every sandbox has a fresh UID, and a replay re-evaluates the create authorization. This follows the pattern in the IETF idempotency-key draft (https://datatracker.ietf.org/doc/draft-ietf-httpapi-idempotency-key-header/).
- **Description.** OpenAPI is generated from the Rust handlers with `utoipa` and committed; removals from it are a protected change. TypeScript, Python and CLI clients are generated from it.
- **Errors** use one envelope with a registered code and the request ID.
- **Sandbox compatibility** is a separate API face that maps the E2B SDK protocol onto the same resources; pinned upstream SDK test suites are a release gate ([04](../04-sandboxes.md) §2).

### Consequences

- Good: safe retries; every long action is inspectable and resumable; clients are generated.
- Good: reconcilers and the API share one resource model.
- Bad: the hot sandbox path must still return in tens of milliseconds, so it is the one synchronous create that does not go through an Operation when it succeeds quickly ([02](../02-architecture.md) §2.1).
- Bad: idempotency records and Operations consume state-store space and need retention rules.
- Bad: two API faces for sandboxes must be kept consistent; the compatibility matrix is generated from tests to keep that honest.

## Pros and cons of the options

**Synchronous RPC.** Easy for clients until something takes ten minutes or the connection drops.

**Public gRPC.** Strong typing and streaming. Poor fit for browsers and for the many tools that expect HTTP and JSON; gRPC remains the internal host protocol.
