# ADR-0024: The console's foundation: one example feature, parts that cannot be used wrongly

- Status: accepted by merging it. Follows [ADR-0014](0014-console-stack-and-visual-style.md) and changes details of [10](../10-ui.md)
- Date: 2026-12-30
- Deciders: owner

## Context

Plan 10 was written before the screens of *Run a VM* were approved. Those screens now say what the console looks
like. What is left to settle is the shape of the code, for agents that are often small models: the same question as
[ADR-0023](0023-code-layout-features-over-platform.md), with the same answer.

## Decision

- The console is in `web/`. A folder may use only the ones before it: `contracts`, `lib`, `ui`, `features`, `app`.
- `web/src/example/notes/` is the feature to copy. It runs against the example service of `platform`, is tested like
  a feature, and is in no build that ships.
- The parts in `web/src/ui/` hold the states. A list cannot be made without its empty text. A form shows every error
  of the server, also one about a field it does not have, and sends once on a double click. A feature may not use a bare
  control, an effect, a colour or a size of its own.
- The types come from the Rust code (`scripts/gen-api.sh`), and a link to an address that does not exist does not compile.
- `verify/look.ts` captures a state in both themes and checks it against WCAG 2.2 AA with axe.

## What differs from plan 10

| Plan 10 | Now | Why |
|---|---|---|
| `ui/`, Vitest | `web/`, `bun test` | As in the RantAI starter, one tool less |
| React Hook Form with a schema from the API | The browser's own form data, and the checks of the server | One place for each rule. A form that needs live checks can still get them |
| Radix, TanStack Table, a chart library at once | Added with the slice that needs one | Nothing uses them yet |
| A theme picker | The theme of the system | No approved screen has a picker |
| A message catalogue from the start | English text where it is shown | v1 is English only. A second language means moving the texts once, which is work for a script |

## Not here yet

`atlasd` serves the console's files, with a content security policy, and the cookie session: both with the first
slices of *Run a VM*. Until then the development server adds an API key, and the browser never sees it.
