# ADR-0007: OIDC federation, hashed API keys, Cedar authorization

- Status: accepted; [ADR-0021](0021-direct-ldap-sign-in.md) adds LDAP. For v1 the spec
  [Sign in and projects](../../specs/sign-in-and-projects.md) puts four fixed roles in place of Cedar (D18), which comes
  when a customer needs own rules, and gives local administrators a second factor with recovery codes (D14, D25)
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Atlas is multi-tenant. People sign in through their organisation's identity provider; automation and SDKs use keys; decisions must be enforced consistently at the API, the console, the sandbox proxy and the storage credential issuer.

## Decision drivers

- No password database to operate in normal use; setup should need only an issuer URL.
- A way in when the identity provider is down.
- One policy language for every enforcement point, analysable and testable.
- Keys that are useless if the store leaks.

## Considered options

1. Built-in users and role tables.
2. An external policy service.
3. OIDC federation, a local recovery administrator, scoped hashed API keys, and embedded Cedar policies.

## Decision outcome

Option 3 ([08](../08-api-sdk-auth-tenancy.md) §3–§5).

- **People** authenticate with OpenID Connect. Configuration is by issuer discovery (https://openid.net/specs/openid-connect-discovery-1_0.html); the console uses the authorization-code flow with PKCE through the API as a backend-for-frontend, and holds a session cookie, not tokens. A user is the pair (`iss`, `sub`); `sub` alone is not unique across providers.
- **Recovery.** One local administrator created at install, usable when federation is unavailable; its use is audited and alerts.
- **API keys** are scoped to a project and a role, shown once, and stored only as a keyed hash.
- **Authorization** is evaluated by the Cedar engine (https://www.cedarpolicy.com/) embedded in `atlas-authz`. Built-in roles are Cedar policies; operator guardrails are `forbid` policies that tenant policies cannot override, which Cedar's semantics guarantee because an explicit forbid wins over any permit (https://docs.cedarpolicy.com/auth/authorization.html).
- **Tenant isolation does not rest on tenant-written policy.** A platform scope check in Rust runs before Cedar (principal and every referenced resource must be in the resource's tenant unless an operator-only grant exists), and a tenant's policies are evaluated only for that tenant's resources. Any Cedar evaluation diagnostic is treated as a deny.
- **Freshness is Atlas's job.** Policies and entity data are published as one authorization revision; an enforcement point that loses its feed fails closed after a bounded staleness; open streams are re-evaluated; credentials already issued to a storage backend are revoked at the backend.
- **Enforcement points** call the same library with the same entity model: API handlers, console session actions, `atlas-proxy` for sandbox ingress, and the storage credential issuer.

### Consequences

- Good: no user-password lifecycle; identity-provider groups map to roles.
- Good: one policy model with a generated authorization matrix test per route.
- Bad: Cedar is one more language for operators who write custom policy; the console offers roles first and raw policy only as an advanced view.
- Bad: policy evaluation is on the sandbox hot path; policies are compiled and cached per tenant with invalidation by revision.
- Bad: the recovery administrator is a standing high-privilege credential and must be handled as part of key custody.

## Pros and cons of the options

**Built-in users and roles.** Self-contained. Reinvents federation badly and produces hard-coded role checks scattered through handlers.

**External policy service.** Centralised decisions. A network hop on every request and another service on a one-server install.
