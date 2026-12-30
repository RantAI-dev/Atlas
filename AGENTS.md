# Atlas

A self-hosted platform for virtual machines, AI-agent sandboxes and storage, for companies that run their own
servers. It starts on one server and grows to many clusters under one console, without Kubernetes. Atlas is its
own control plane over engines that already exist, such as QEMU/KVM. There is no product code yet: specs come first.

## Commands

| What | Command |
|---|---|
| Everything, before any handoff | `scripts/check.sh` (budget: 10 minutes) |
| Only the parts your change can affect, while iterating | `scripts/check.sh --changed` (budget: 2 minutes) |
| Does it work when the product runs | `scripts/verify.sh` (drives the flows, keeps evidence in `.evidence/`) |
| What "done" means for a feature | `scripts/spec.sh list` · `scripts/spec.sh examples <slug>` · `scripts/feature-map.sh list` |
| Every feature Atlas will have, in order | `scripts/product-map.sh list` |

## Where code lives

- `docs/specs/` — what is to be built, as examples of done. Approved by merging.
- `docs/features/` — the feature map: where each feature is and what must be true.
- `docs/plan/v1.md` — what v1 is. `docs/plan/product-map.md` — all its features, in the order of building. The rest of `docs/plan/`: see Traps.
- `CubeSandbox/` is somebody else's code, read for reference. It is not part of this repository.

## Rules the gate enforces

`scripts/check.sh` and CI fail on these. A rule that exists only as a sentence here will be broken.

1. The product map adds up, every capability in `docs/plan/coverage.tsv` has a decision, and every spec names its
   feature on the map (`scripts/product-map.sh check`).
2. Every spec has checkable examples, an answer for each risk and no open question (`scripts/spec.sh check`).
3. `.git/info/private-words`, if this machine has one, lists words that must not be committed. The
   pre-commit hook fails on them.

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
- A person wants something that is not written down yet: load the `spec` skill. Build nothing.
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
