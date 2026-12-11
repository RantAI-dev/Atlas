# 13 — AI development process

Atlas is built mostly by coding agents, supervised by people who do not read every diff. That only works if "done" is defined before the work starts, by someone other than the implementer, and decided by scripts and held-out tests rather than by a model's opinion of its own output.

## 1. Principles

1. **Tests and oracles first.** A contract, an acceptance test or a differential oracle exists before the implementation task is issued ([03](03-atlas-vmm.md) §7).
2. **Independence.** The implementer does not write its own held-out expectations. The reviewer and the tester are from a **different model family** than the implementer and never see the implementer's reasoning.
3. **Scripts decide, models advise.** Scope, protected paths, removed tests and the gate result are decided by `guard-diff.sh` and `check.sh`.
4. **Evidence, not claims.** "Green" is a quoted command and its count, run after the last edit. Anything not run is written `not verified`.
5. **Humans own what cannot be delegated** (§7).
6. **High or medium reasoning effort only.** No role runs at the two highest effort settings; a task that seems to need them is split or escalated to a person.

## 2. Roles, models and effort

Models available: **Claude Opus 5.5**, **Muse Ember 1.1** and **DeepSeek V4.1 Flash** (the latter two through the same coding-agent subscription).

| Role | Model | Effort | Notes |
|---|---|---|---|
| Spec / contract author | Opus 5.5 | high | Device contracts, API contracts, acceptance tests, plans. Output lands in protected paths. |
| Critical-path implementer | Ember 1.1 | high | VMM and device crates, scheduler, store transactions, authz, hostexec, eBPF loader, egress proxy, HA and membership reconcilers, storage promotion. |
| Routine implementer | DeepSeek V4.1 Flash | high | CRUD kinds, API modules, CLI commands, metrics, runbook-backed tooling, test scaffolding. Never without planner-written acceptance tests. |
| Independent tester — critical code | Opus 5.5 | high | Writes held-out tests and adversarial sequences from the contract only. |
| Independent tester — routine code | Ember 1.1 | high | Same, for routine slices. |
| First-pass reviewer | Cross-family: Ember reviews DeepSeek's code; DeepSeek reviews Ember's | high | Sees the plan and the diff only. Findings go back to the author to reproduce and fix. |
| Security-sensitive reviewer | Opus 5.5 | high | In addition to the first pass, for everything in `.agents/risky-paths`. A fresh task, never the planning thread. |
| Triage stage 1 | DeepSeek V4.1 Flash | high | Reads failures, produces a failure card ([03](03-atlas-vmm.md) §7.4): symptom, first divergence, minimal reproducer, suspected clause. |
| Triage stage 2 (escalation) | Opus 5.5 | high | Only for cards stage 1 could not attribute, disputed divergences, and anything touching a contract. |
| Orchestrator | DeepSeek V4.1 Flash | high | Routes tasks, starts workers in worktrees, runs gate scripts, dispatches build jobs, tracks the backlog. Holds no plans or diffs. |
| UI designer/implementer | Opus 5.5 | high | Under the craft rules in [10](10-ui.md) §8. |
| UI reviewer | Ember 1.1 | high | Different family; reviews against [10](10-ui.md) with captures in hand. |

Medium effort is used where a role's task is mechanical (re-running a gate, applying a reviewed rename, regenerating a client); high is the default.

**Family rule check:** Opus-authored work (specs, UI) is reviewed by Ember; Ember-authored code is reviewed by DeepSeek and, on risky paths, Opus; DeepSeek-authored code is reviewed by Ember and tested by Ember. No artefact is tested or reviewed only by the family that wrote it.

### 2.1 Why this assignment

A calibration run on 2026-12-11 used four tasks: a hostile-input parser, a blind test-writing task scored against 18 seeded mutants, a seeded security review, and a log-triage task. Opus and Ember were perfect on all four; Opus additionally validated its own work and found a bug that had not been planted. DeepSeek killed 17 of 18 mutants in the testing task, missing one rule that was stated explicitly. That is why DeepSeek implements routine code and triages but does not write held-out tests, and why it never runs without planner-written acceptance tests.

The calibration kit is committed as `tools/calib/` in M0 and is re-run whenever a model, a brief template or a rule changes. Model names expire; the role table is a result, not a preference.

### 2.2 Data terms (open caveat)

Before any proprietary Atlas source is sent to Ember or DeepSeek, the data-use terms of the subscription tier in use must be read and recorded — free or promotional tiers can permit training on inputs and change without notice. Until that is done, those models work only on code that is already public or on synthetic tasks. Since the repository is intended to be public, the practical exposure is the pre-publication window, secrets (which must never be in prompts regardless), and anything under embargo such as unpatched security findings — those go to models with reviewed terms only. A second provider route for each role is configured and tested, because one subscription is one point of failure.

## 3. Who may write what

| Artefact | Written by | Protected from |
|---|---|---|
| Device contracts (`contracts/**`) | Spec author; reviewed by a human for the standard's reading | Implementers |
| Acceptance tests for a feature (`tests/contract/**`, plan-named files) | Planner (spec author or lead) before the build | The implementer of that feature |
| Held-out tests and adversarial corpora | Independent tester, from the contract only, in a directory the implementer's worktree does not contain | Implementers (not visible until after the gate) |
| Implementation | Implementer | — |
| Unit tests inside the implementation | Implementer (useful, never sufficient) | — |
| Gate scripts, lint config, CI, protected/risky path lists | Humans, or an agent with human sign-off | Everyone else |
| Oracle traces | Generated by tools from QEMU-as-a-binary and from recorded guests | Hand edits |

An implementer that believes a contract or test is wrong stops and reports; it does not edit the test. That report is the cheapest signal in the system and is rewarded, not penalised.

## 4. The loop for one feature

1. **Route.** One dependent chain (debugging an unknown cause, a migration, a change under ~50 lines) is done by one model in one thread. Delegation is for slices that can be specified completely and touch different files.
2. **Plan.** Every behaviour is one checkable sentence: exact error codes, order of checks, which side of a boundary is included, an example wherever a value is formatted.
3. **Write "done" first.** Contract changes and acceptance tests are committed and added to protected paths before any worker starts.
4. **Brief.** The worker gets the brief only: repository, task, scope (path regex), done criteria, allowed input roots ([12](12-repo-layout-and-engineering.md) §9), the fixed handoff shape (`CHECK`, `DEVIATIONS`, `NOTES FOR REVIEWER`). The orchestrator mounts exactly those roots into the worker's sandbox and records them; the worker does not report its own inputs.
5. **Build.** In its own worktree. Builds and tests are requested as **named jobs** on the build machine ([12](12-repo-layout-and-engineering.md) §5).
6. **Gate.** `guard-diff.sh <base> --scope '<regex>'` and `check.sh` **from the protected base revision**, run by the orchestrator against the worker's commit in a disposable sandbox; a failure goes straight back with the first failing lines. The orchestrator's signed attestation is the evidence; the handoff's `CHECK` line is compared with it and a mismatch is itself a finding ([12](12-repo-layout-and-engineering.md) §4.1).
7. **Held-out tests.** The independent tester's suite runs. Failures return as failure cards, not as test source.
8. **Review.** Fresh task, cross-family, plan + diff only. Risky paths get the additional Opus security review. Two rounds at most; then the lead takes over or a person is asked.
9. **Integrate.** One writer merges branches one at a time and runs the gate after each.
10. **Close.** What the handoff notes and review revealed is folded back into the plan, a lint rule, a test, or `AGENTS.md` traps — in that order of preference.

For VMM device work, steps 5–7 are replaced by the contract/replay loop: implement → three-way replay → trace-diff first divergence → fix → repeat, with fuzzing continuously in the background and its crashes entering triage.

## 5. Machines and who uses them

| Machine role | Agents that run there | Work |
|---|---|---|
| `dev-box` (x86_64, nested KVM, 8 vCPU / 12.5 GB) | Orchestrator; UI designer/implementer and UI reviewer; spec authors; reviewers (reading diffs needs no build) | UI builds and tests, docs, plans, light checks, dispatching build jobs |
| `build-x86` (x86_64, 8 cores / 14.5 GB) | One build agent executing jobs for implementers, testers and triage | All Rust builds and tests, CI runner, KVM correctness suites, short fuzz smoke runs (campaigns run on dedicated fuzz capacity). At most two heavy jobs at once ([12](12-repo-layout-and-engineering.md) §5). |
| `build-arm` (aarch64) — **deferred** | Later: one build agent | Later: aarch64 builds and sandbox-profile correctness |
| Bare-metal lab | A lab agent that only runs named suites and returns results | Performance, migration, HA, fencing, GPU, Windows gates |

Implementers and testers do not hold shells on the build machine or the lab; they submit `{commit, part, job}` — a job name from a fixed list, never a command — and receive the output tail and artefact paths. That keeps the builder's queue visible, keeps lab credentials (BMC, Windows licences) out of coding agents' contexts, and makes every piece of evidence reproducible from a commit and a command. With one builder of modest size, **build capacity — not model availability — bounds parallelism in phase 1**: the orchestrator plans for two concurrent Rust build streams and keeps other agents on work that needs no build (specs, contracts, reviews, UI).

## 6. Token strategy

Expected distribution by role, from the calibration and early runs:

| Role | Share of tokens |
|---|---|
| Triage (reading failures and logs) | 30–40 % — the largest cost |
| Routine implementation | 20–25 % |
| Critical implementation | 10–15 % |
| Independent testing | 10–15 % |
| Review | 10–15 % |
| Specification | ~5 % |
| Orchestration | < 5 % |

Measures, in order of effect:

1. **Make failures small before a model reads them.** trace-diff prints only the first divergence; bisect shrinks the reproducer; structured logs are filtered by operation index; long scenarios resume from the last checkpoint ([03](03-atlas-vmm.md) §7.4). These tools are an M0 deliverable for this reason.
2. **Two-stage triage.** The cheap model attributes most failures; the expensive model sees only failure cards that need it.
3. **Two-stage review.** Cross-family first pass on everything; the expensive security review only on risky paths.
4. **Isolate.** One Atlas device in an otherwise-reference machine ([03](03-atlas-vmm.md) §7.3) means a failure points at one crate, so the agent loads one crate.
5. **Small files and small crates.** The 1,000-line limit and the crate split are token controls as much as style.
6. **One feature per thread; scouts and scripts read.** The lead asks "where is X done" of a cheap read-only scout and gets forty lines with anchors rather than reading the tree.
7. **Cache what repeats.** Stable prefixes (AGENTS.md, conventions, the contract) first in every brief; build artefacts cached so agents never wait on, or re-read, a rebuild.
8. **Measure.** Tokens per merged change by role are recorded; a role drifting above its band is a process defect to fix.

## 7. Human ownership

| Owned by a named person | What that means |
|---|---|
| **Threat model** | The document, its trust boundaries and its changes. Agents propose; a person accepts. |
| **`unsafe` and DMA review** | Every `unsafe` block and every guest-memory access path in `atlas-vmm` patches and `vmm-devices/` is read by a human before merge, in addition to the Opus security review. |
| **Key custody** | CA, KEK, release-signing and Secure Boot keys. Agents never see private keys; signing is a human-triggered step on an offline or hardware-backed key. |
| **Disputed divergences** | When the contract model, Atlas and the oracle disagree and the standard does not settle it, a person rules and the ruling is recorded in the contract. |
| **Release authorization** | A release is cut only by a person, from gate records, never by an agent's judgement that things look ready. |
| **Source and licence policy** | Counsel signs the policy in [03](03-atlas-vmm.md) §6 once, **before the first task that adapts third-party source** (an adapted file in `vmm-devices/` or a patch to the eBPF programs), and rules on the eBPF source-notice inconsistency recorded there; the gate refuses `adapted` ledger rows until the sign-off file exists. Any similarity-scan hit is a human decision. |
| **Risky-path merges** | `merge-lane.sh` routes them to a person. |
| **Scope and numbers** | SLO targets, the hardware matrix, the guest matrix, milestone exit decisions. |
| **External review** | Selecting, scoping and accepting the external security review. |

What people read instead of diffs: the plan, the pull-request template's evidence section, gate records, failure cards that reached stage 2, and the provenance ledger.

## 8. Failure modes of the process and their controls

| Failure mode | Control |
|---|---|
| Implementer's tests encode its misreading | Planner-written acceptance tests and independent held-out tests. |
| Model edits a test to get green | Protected paths; `guard-diff.sh`; explicit permission to stop and report. |
| Model edits the gate, the path lists or its own evidence | Gate scripts and policy run from the protected base revision; evidence is an orchestrator-signed attestation outside the candidate commit; branch protection and code-owner review enforced server-side ([12](12-repo-layout-and-engineering.md) §4.1). |
| Build job reads another job's outputs, poisons a cache or reaches credentials | Named jobs in disposable sandboxes; caches split by trust domain; lab and signing credentials only for protected-branch commits ([12](12-repo-layout-and-engineering.md) §5). |
| Reviewer shares the author's blind spot | Cross-family review; fresh context; risky paths get a third reader. |
| Worker silently changes scope | Scope regex in `guard-diff.sh`; an empty `NOTES FOR REVIEWER` on a non-trivial change triggers a diff read. |
| Agent "fixes" a deliberate oddity | One-line reason at the line plus a pinning test. |
| Licence contamination | Input roots mounted and recorded by the orchestrator, signed provenance ledger, pre-merge similarity scan, human ruling ([03](03-atlas-vmm.md) §6). The scan screens; it does not prove independent origin. |
| Unreported gate skip | Evidence must quote the command and count; the orchestrator re-runs the gate rather than trusting the handoff. |
| Single-subscription outage | Second route per role configured and tested. |
| Calibration goes stale | Re-run `tools/calib/` on any model or brief change; results committed. |
| Agents outrun the builder | Orchestrator queue with a concurrency cap; work that needs no build is scheduled around it. |
