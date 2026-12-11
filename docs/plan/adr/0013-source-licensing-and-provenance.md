# ADR-0013: Source licensing policy and provenance ledger

- Status: accepted; counsel sign-off pending ([15](../15-risks-and-open-questions.md) Q-10)
- Date: 2026-12-11
- Deciders: owner, counsel

## Context and problem statement

Atlas VMM is built from Apache-2.0 and BSD code, adapts MIT code, and is tested against a GPL-2.0 program. Much of the new code is produced by language models. What may be read, adapted and shipped, and how is that shown afterwards?

## Decision drivers

- Apache-2.0 code cannot be combined with GPL-2.0-only code in one work (https://www.apache.org/licenses/GPL-compatibility.html).
- Whether a model-produced rewrite of a copyleft work escapes its licence is disputed; the 2026 `chardet` LGPL-to-MIT relicensing is the current example (https://lwn.net/Articles/1061534/, https://www.theregister.com/2026/03/06/ai_kills_software_licensing/).
- Evidence of origin must exist at the time of writing, not be reconstructed later.

## Considered options

1. Rely on reviewers to notice copied code.
2. Forbid use of QEMU entirely, including as a test oracle.
3. A written source policy enforced by tooling: input allowlists, a provenance ledger, a similarity scan, and a single counsel sign-off.

## Decision outcome

Option 3 ([03](../03-atlas-vmm.md) §6, [12](../12-repo-layout-and-engineering.md) §9).

| Source | Rule |
|---|---|
| Cloud Hypervisor, rust-vmm (Apache-2.0 / BSD-3-Clause) | Fork and modify with notices. |
| CubeSandbox components other than eBPF (Apache-2.0) | Pinned upstream with notices ([ADR-0011](0011-sandbox-reuse-of-upstream-components.md)). |
| CubeSandbox eBPF programs (inconsistent notices: GPL-2.0 source identifiers, dual BSD/GPL declaration in the object) | Treated as GPL-2.0 until upstream or counsel resolves it: separate kernel objects, never linked into Atlas binaries, notices preserved, Atlas patches under the file's licence. |
| OpenVMM (MIT, https://github.com/microsoft/openvmm) | May be adapted; each adapted file keeps the notice and records upstream path and commit. |
| edk2 (BSD-2-Clause-Patent) | Built and modified as firmware with notices. |
| **QEMU, Linux kernel device code (GPL-2.0)** | **Never copied, never translated, never supplied to a model.** QEMU is run as a black box; its observable behaviour may be described in our own words. Its binaries are not shipped. |
| Published standards | Primary authority for every contract. |

Enforcement:

1. Agent task inputs for device work come only from allowlisted roots, **mounted by the orchestrator** into a sandbox with no other readable roots and no network; there is no free-form reference-code field.
2. Every merged device or VMM change has a ledger row **written and signed by the orchestrator** from what it mounted and ran — not self-reported by the worker — in an append-only evidence log outside the candidate commit.
3. A similarity scan against a pinned QEMU tree is a **required pre-merge check** for device and VMM changes (and runs nightly over the whole tree), in an isolated job that emits only scores and file pairs; a match blocks the merge.
4. Gate scripts and policy run from the protected base revision, not from the change under test.
5. Counsel reviews and signs this policy once, **before the first task that adapts third-party source**, and again on any change; the gate refuses `adapted` ledger rows until the sign-off exists.

### Consequences

- Good: the position does not depend on how the AI-rewrite question is eventually settled.
- Good: provenance is an artefact, queryable per file.
- Bad: agents may not look at the most complete reference implementation; some behaviour must be rediscovered from standards and black-box traces, which is slower.
- Bad: the similarity scan needs a QEMU source tree in CI; it is confined to one job whose output cannot carry source text.
- Bad: models may reproduce memorised code regardless of inputs; the scan is the control, and it is a screening signal with false negatives, not proof of independent origin. A flagged file is rewritten from its contract.
- Open: the licence of Atlas itself is an owner decision ([15](../15-risks-and-open-questions.md) Q-13).

## Pros and cons of the options

**Reviewer vigilance.** No tooling cost. Not evidence, and reviewers cannot recognise code they have not seen.

**No QEMU at all.** Cleanest. Gives up the differential oracle, which is the main source of fast, precise test signal ([ADR-0012](0012-device-contracts-and-differential-oracle.md)); running a GPL program as a separate process does not create a derivative work of it.
