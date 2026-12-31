# Atlas

A self-hosted platform for virtual machines, AI-agent sandboxes and storage, for companies that run their own
servers. It starts on one server and grows to many clusters under one console, without Kubernetes. Atlas is its
own control plane over engines that already exist, such as QEMU/KVM. The first feature, *Run a VM*, is being built.

## Add a feature

A spec comes first (see Roles). Then **do not start from an empty file**: two folders are the example,
and they are one feature. **The service**: copy `rust/crates/platform/tests/notes/` to `rust/crates/features/src/<plural>/`,
add it to `features/src/lib.rs`, and copy how it does things:

| You need | Use, and do not write your own |
|---|---|
| Who is calling, what they may do | `caller: Caller` in the handler, then `caller.require(Role::Developer)?` before anything that changes something |
| To keep something | `impl Record` for its type. `unique()` names the values only one may have; a second one is a 409 |
| To read | `state.store.get`, `state.store.list` with `PageQuery` and `Page` |
| To change | `transact!(state.store, async \|tx\| { … })?`: read with `tx.get`, apply the rule, then `tx.update` |
| A request that is wrong | `Check` in `types.rs`. It reports every bad field at once |
| Not found, a wrong state | `?` on a read gives 404. `AppError::conflict("…")` for a rule of yours |
| A field that must be sent and may be null | `Nullable<T>`. A plain `Option` lets a forgotten field erase the value |
| The time | `state.clock.now()`. A test lets it pass with `app.state.clock.advance(…)` |
| A rule two callers can race for | Test it with `post_at_once` |

Then `scripts/gen-api.sh`: it writes the types the console uses. **The console**: copy `web/src/example/notes/` to
`web/src/features/<plural>/`, take `api` and `Schema` from `../../contracts/client`, and add its `nav` and `routes` to
`web/src/app/router.tsx`. How it looks and which words it uses: the images in the spec, then `web/DESIGN.md`.

| You need | Use, and do not write your own |
|---|---|
| A screen | `Screen` with `title`, `parent` and `actions`. One `primary` action |
| A list | `usePages` in `queries.ts`, shown with `PagedTable`. It has the loading, empty, failed and "more" states |
| One thing | `useQuery` in `queries.ts`, shown with `Loaded` and `Facts` |
| A form | `Form` with `action={mutation}` and `input`, which makes the request. It shows the errors and sends once |
| A change without a form | `ActionButton` with `action={mutation}`, and one `ActionError` for all of them |
| Fresh data after a change | `onSuccess: () => client.invalidateQueries({ queryKey: [KEY] })` in the mutation |
| A test | `openPage(feature, "/address", { "GET /v1/…": page([…]) })`, then `press` and `fill` |
| A flow in the browser | `verify/<name>.spec.ts`, with `look(page, info, "state")` in every state: both themes, contrast, names |
| A part that is not there | Add it to `web/src/ui/`, with every state, and a line in `web/DESIGN.md` |

## Commands

| What | Command |
|---|---|
| Once, in a new checkout | `scripts/setup-worktree.sh` |
| Everything, before any handoff | `scripts/check.sh` (budget: 10 minutes) |
| Only the parts your change can affect, while iterating | `scripts/check.sh --changed` (budget: 2 minutes) |
| One feature's tests | `cd rust && ATLAS_ETCD_ENDPOINTS=$(../scripts/dev-etcd.sh) cargo test -p features <name>` |
| Run the service here | `cd rust && export ATLAS_ETCD_ENDPOINTS=$(../scripts/dev-etcd.sh)`, then `cargo run -p atlasd`. A key for it: `cargo run -p atlasd key admin me` |
| The console and the service here | `scripts/dev.sh` (it says how to sign in), or `scripts/dev.sh example` for the example feature |
| A whole server, with VMs that are real | `scripts/dev-server.sh start`, then `scripts/dev-server.sh atlasd account admin me <<< "a long password"`. It needs KVM and docker |
| One screen's tests | `cd web && bun test <name>` |
| Does it work when the product runs | `scripts/verify.sh` (drives the flows, keeps evidence in `.evidence/`) |
| What "done" means for a feature | `scripts/spec.sh list` · `scripts/spec.sh examples <slug>` · `scripts/feature-map.sh list` |
| How far each spec is, and which slices can start now | `scripts/board.py` |
| Every feature Atlas will have, in order, and what each needs first | `scripts/product-map.sh list` |
| What the owner still has to decide | `scripts/product-map.sh decisions` |

## Where code lives

- `rust/crates/platform/` — what every feature needs: caller, store, errors, checks, lists. Knows no feature.
- `rust/crates/features/src/<name>/` — one folder per feature: `types.rs` what is stored and what goes in and out,
  `routes.rs` the handlers, `tests.rs` over HTTP on a real etcd.
- `rust/crates/atlasd/` — settings, start-up, the routes put together. Uses features and platform.
- `rust/crates/agent/` — runs the VMs of one server, without root and without the store. `agent-protocol/` is what it
  and `atlasd` say to each other, `logs/` how both write a log line.
- `packaging/` — the accounts, units and rules of a server: what confines a VM.
- `web/src/` — the console. A folder uses only the ones before it: `contracts/` the typed API, `lib/`, `ui/` every part of
  a screen, `features/<name>/`, `app/` colours, menu and routes. `example/` is the feature to copy, and never shipped.
- `verify/` — the flows in a browser: Atlas on a whole server with real VMs, and the example.
- `docs/specs/` — what is to be built, as examples of done. Approved by merging.
- `docs/briefs/` — one page for each feature without a spec. A spec starts from it; nothing is built from it.
- `docs/features/` — the feature map: where each feature is and what must be true.
- `docs/plan/v1.md` — what v1 is. `docs/plan/product-map.md` — all its features, in the order of building. The rest of `docs/plan/`: see Traps.
- `CubeSandbox/` is somebody else's code, read for reference. It is not part of this repository.

## Rules the gate enforces

`scripts/check.sh` and CI fail on these. A rule that exists only as a sentence here will be broken.

1. The product map adds up, every capability in `docs/plan/coverage.tsv` has a decision, and every spec names its
   feature on the map. A feature without a spec has one brief (`scripts/product-map.sh check`).
2. Every spec has checkable examples, an answer for each risk and no open question (`scripts/spec.sh check`).
3. `.git/info/private-words`, if this machine has one, lists words that must not be committed. The
   pre-commit hook fails on them.
4. Rust: no `unwrap`, `panic!`, indexing or `unsafe` outside tests; functions up to 60 lines.
5. The shape above, a caller on every handler, etcd only in platform, no helper written twice:
   `rust/crates/architecture/`.
6. Every endpoint is attacked by `platform::testing::sweep`, a new one too: no key, a viewer, another project, a
   missing field, bodies that do not fit, a list that costs more with more records.

**When a rule is wrong for one case**, first do what its message says. If that cannot work, write why at the line and
go on; the pull request then waits for a person (`scripts/merge-lane.sh`). Never add the `owner-approved` label yourself.
A message that ends in `[rule]`: `// shape-allow <rule>: <why>` on the line above. A lint:
`#[expect(clippy::…, reason = "…")]`. `unsafe`: no comment lifts it; it goes in a small crate of its own, which the
owner allows in `rust/crates/architecture/tests/crates.rs`.

## Conventions

The same in every RantAI repository. The full list is `docs/conventions.md`; read it before you add
an endpoint, an error, a log line, a config variable or a table. The ones broken most often:

- Every error response is `{ "error": { "code", "message", "requestId" } }`, built by one function.
- A `code` is a row of `.agents/error-codes.tsv`. New code: add a row, run
  `scripts/error-codes.sh --write`. Never rename or remove a row. Its status comes from the table.
- No internal text in a message: no exception text, SQL or upstream response. Log it instead.
- JSON fields are `camelCase`; times are `2026-11-11T08:30:00.000Z` in fields ending `At`.
- A list returns `{ "data": [...], "nextCursor": ... }`, never a bare array.
- Tests assert on the status and the `code`, not on message text.
- Commit subject: `type(scope): summary`.

## Working agreements

1. **Evidence, not claims.** "Green" means you ran `scripts/check.sh` after your last edit and can
   quote its last line. Anything you did not run is `not verified`.
2. **Never weaken a gate to get green.** No deleted or skipped tests, no suppression without a reason
   on the same line, no edits to anything in `.agents/protected-paths`. If a test is wrong, say so
   and stop.
3. **When the plan and the code disagree, do not pick a side silently.** Stop and report, or follow
   the code or contract test and list it under DEVIATIONS in your handoff.
4. **Stay in scope.** Change only the paths your task names. Everything else you noticed goes in the
   handoff.
5. **Proof depends on the change.** Logic or data: a test that failed before and passes now, in
   the module's existing test file. Visual: before and after captures. Server only: the test plus a
   short runtime transcript. Nobody will read your diff; the proof is what gets read.
6. **Comments say why, or nothing.** One line for a constraint the code cannot show. If a line looks
   wrong but is right, say why at that line, or the next reader will "fix" it.
7. **Search before you write.** Look for an existing helper first. A second copy is a review finding.
   New code goes in a file named for what it does, not at the bottom of the nearest big one. The
   gate fails a source file over 600 lines (1,000 for Rust), and a file already over that may only
   shrink.
8. **No new dependency** without the owner's approval. Say why you need it in the handoff.
9. **Keep the gate fast.** If it prints `check: SLOW`, or your change makes it slower, say so in the
   handoff. Speed comes from caching and from smaller crates or packages, never from removing tests.

## Traps

Things that went wrong in this repo. Add a line when the same mistake happens twice. Delete the line
once a lint rule or a test catches it.

- Most of `docs/plan/` is from 11 December 2026 and builds an own VMM first. `docs/plan/v1.md` says what still
  holds. Where they differ, `v1.md` is right, and a spec in `docs/specs/` is right over both.

## Roles

- You were asked to take a feature from an idea to a merged change, or do not know which step is
  next: load the `feature` skill. Its steps are `spec`, `slice`, `orchestrate`, `verify`, `improve`.
- A person wants something that has no spec yet: read its brief in `docs/briefs/`, then load the `spec` skill.
  Build nothing.
- You were asked to check that a change works in the running product: you are the **verifier**.
  Load the `verify` skill. You do not verify code you wrote.
- The owner or a reviewer corrected something: log it with `scripts/corrections.sh add`. When it
  says the correction is due, load the `improve` skill.
- You are the long-lived thread connected to the tracker: you are the **desk**. Load the `desk` skill.
- Another agent gave you a brief: you are the **worker**. Follow the brief and end with its handoff.
- The desk, or a person, asked you to plan, delegate or review one feature: you are the **lead**.
  Load the `orchestrate` skill first.
- You were asked to bring this repository up to the guidelines, or to clean it up: load the
  `adopt-guidelines` skill.
- You were asked to move code to another language: load the `port-code` skill.
