# ADR-0014: Vite + React console with borrowed visual tokens only

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Atlas needs a web console for operators and tenants that ships inside the appliance, works air-gapped, and looks like part of the owner's product family without inheriting another product's application stack.

## Decision drivers

- Served as static files by the API binary; no Node.js runtime on the appliance.
- A typed client generated from the OpenAPI description.
- Visual consistency with the owner's existing design language.
- Operator software: scanning, density and predictable behaviour matter more than expression.

## Considered options

1. A server-rendered framework application.
2. Reuse an existing product's frontend codebase and stack.
3. A Vite + React single-page application with TanStack Router and Query, shadcn-style components, a generated client, and only the visual tokens taken from the existing design system.

## Decision outcome

Option 3 ([10](../10-ui.md)).

- **Stack:** Vite, React, TypeScript, TanStack Router and Query, components in the shadcn style owned in the repository, client generated from `api/openapi.json`.
- **Style:** tokens only — OKLCH blue and navy palette, Geist and Geist Mono, 0.45 rem radius, dark default with a light theme, the three motion curves at 150–250 ms. No components, layouts or framework code are taken from the source design system.
- **Auth:** the console never holds tokens; it uses the API's cookie session ([ADR-0007](0007-identity-and-authorization-oidc-cedar.md)).
- **Process:** UI work is done by the UI role under the owner's craft rules (design skills loaded before any edit, deterministic detection on touched files) and reviewed by a different model family ([ADR-0016](0016-ai-development-roles-and-models.md)).
- **Honesty rules:** no dead controls, no placeholder data, every list has loading, empty, error and permission-denied states; long actions surface as Operations.

### Consequences

- Good: static assets with no server runtime; works offline; one binary serves everything.
- Good: API changes break the build of the console rather than its behaviour at run time.
- Bad: no server-side rendering; first load depends on bundle size, which is budgeted and tested.
- Bad: tokens copied from another design system can drift from it; the token file records its source revision and is updated deliberately.
- Bad: the console is a second consumer of every API and makes API gaps visible early — a cost during development and a benefit afterwards.

## Pros and cons of the options

**Server-rendered framework.** Good first-paint and routing. Needs a JavaScript server process in the appliance and a second deployable.

**Reuse an existing frontend.** Fast start. Imports a stack and information architecture designed for a different product.
