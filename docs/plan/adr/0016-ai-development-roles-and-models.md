# ADR-0016: AI development roles, models and independence rules

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Most Atlas code is written, tested and reviewed by AI agents. Which model does which job, at what reasoning effort, and which rules keep the agents from marking their own work?

## Decision drivers

- A model reviewing its own family's output shares its blind spots.
- Cost is dominated by triage and by re-doing work, not by specification.
- Some decisions cannot be delegated to a model.
- The assignment should rest on measurement.

## Decision outcome

Three models, effort **high or medium only** ([13](../13-ai-development-process.md)).

| Role | Model |
|---|---|
| Specification and contracts | Claude Opus 5.5 |
| Critical-path implementer | Muse Ember 1.1 |
| Routine implementer | DeepSeek V4.1 Flash |
| Independent tester | Opus (critical code), Ember (routine code) |
| First-pass review | Cross-family: Ember ↔ DeepSeek |
| Security-sensitive review | Opus |
| Triage | DeepSeek first; Opus on escalation |
| Orchestration | DeepSeek |
| UI | Opus, reviewed by Ember |

Rules:

1. The reviewer and the tester of a change are from a different model family than its implementer.
2. Implementers cannot write or edit held-out expectations, contracts or acceptance tests; those paths are protected.
3. Humans own the threat model, review of `unsafe` and guest-memory access, key custody, disputed oracle divergences and release authorisation.
4. Roles are assigned by a calibration kit, re-run when a model changes. The calibration of 2026-12-11 (a hostile parser, blind tests against 18 mutants, a seeded security review, log triage) had Opus and Ember find everything and DeepSeek catch 17 of 18 mutants in testing.
5. Triage and review are two-stage so the expensive model sees only what the cheap one could not close. Expected token share by role: triage 30–40 %, routine implementation 20–25 %, critical implementation, testing and review 10–15 % each, specification about 5 %, orchestration under 5 %.

### Consequences

- Good: independent failure modes between writer and checker; costs concentrated where they buy most.
- Good: the gate (`scripts/check.sh`), not an agent's claim, decides whether work is done.
- The gate is only as trustworthy as the thing that runs it. Gate scripts, policy and protected-path lists are taken from the protected base revision, never from the change under test; results are attestations signed by the orchestrator in a log outside the candidate commit; branch protection is enforced server-side on both repositories; workers build through named jobs in a sandbox and cannot run arbitrary commands on the builder ([12](../12-repo-layout-and-engineering.md) §4.1, §5).
- Bad: three providers mean three sets of terms, limits and outages. Data terms for two of them are unverified and must be settled before non-public material is sent ([15](../15-risks-and-open-questions.md) R-X2, Q-9).
- Bad: the human-owned duties are a bottleneck by design (R-X4).
- Bad: calibration on small kits may not predict behaviour on large device code; seeded-fault catch rates are tracked continuously.
- Bad: build capacity, not model capacity, bounds parallelism in phase 1 (R-X1); fuzzing and soak need separate capacity that the builder cannot supply ([14](../14-milestones.md) §5).

## Considered options

Single-model development (simplest, no independence); model choice per task by the orchestrator (flexible, unmeasured); the fixed, calibrated role table above (chosen).
