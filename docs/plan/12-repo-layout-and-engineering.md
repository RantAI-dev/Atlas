# 12 — Repository layout and engineering

Atlas follows the RantAI engineering guidelines (https://github.com/RantAI-dev/guidelines): one gate script, protected paths, a contracts-first structure, a fixed error and API convention sheet, a file-size limit, and evidence over claims. This document applies them to this codebase. Where a rule here is stricter than the guidelines, this document wins for Atlas.

## 1. Repositories

| Repository | Contents | Why separate |
|---|---|---|
| `Atlas` (monorepo) | Control plane, agent, device crates and contracts, tools, UI, host image definition, docs | One gate, one history, atomic cross-cutting changes. |
| `atlas-vmm` | Upstream Cloud Hypervisor at a pinned tag + Atlas patch series | Must keep upstream history to rebase; different licence headers; long build. Consumed by `Atlas` as a pinned commit in `third_party/vmm.lock`. |
| Upstream CubeSandbox | Not forked by default. Pinned commit in `third_party/cube.lock`, patches in `third_party/patches/cube/` | "Attributed upstream dependency, not copy-and-own" ([04](04-sandboxes.md) §1). A fork is created only if the patch series cannot be upstreamed and grows beyond what a patch directory carries cleanly. |

## 2. Monorepo layout

```
Atlas/
├─ AGENTS.md  CLAUDE.md  CODEOWNERS  README.md  LICENSE  NOTICE
├─ Cargo.toml  Cargo.lock  rust-toolchain.toml  deny.toml  clippy.toml
├─ .agents/            protected-paths · risky-paths · error-codes.tsv · ratchet.tsv · skills/
├─ .githooks/          pre-commit (check.sh --staged) · commit-msg
├─ .github/            workflows/ci.yml · pull_request_template.md
├─ scripts/            check.sh · guard-diff.sh · merge-lane.sh · error-codes.sh · file-size.sh
│                      deps-direction.sh · release-features.sh · provenance.sh · setup-worktree.sh
├─ api/                openapi.json (generated, committed)
├─ crates/             control plane and host software (§3)
├─ vmm-devices/        atlas-device-api · atlas-dev-{nvme,fb,i8042,uefivars,inputabs} · atlas-dev-host
├─ contracts/          one crate per device contract (protected)
├─ fuzz/               cargo-fuzz targets (devices, parsers, saved state)
├─ tools/              replay · trace-diff · bisect · simscan · sbxbench · faultctl
├─ tests/              contract/ (protected) · compat-e2b/ · integration/ · kvm/ · fault/ · isolation/ · lab/
├─ third_party/        cube.lock · vmm.lock · patches/ · licenses/
├─ provenance/         ledger.jsonl · vmm-delta.tsv · sources.toml · references.tsv
├─ compat/             e2b-sdk.lock · s3-tests.lock · qemu-oracle.lock
├─ image/              mkosi definitions, kernel config, AppArmor profiles, unit files
├─ ui/                 Vite app (PRODUCT.md · DESIGN.md · src/ · tests/)
└─ docs/               plan/ (this plan + adr/) · conventions.md · gates/ · runbooks/ · compat/ (generated)
```

## 3. Rust workspace

| Crate | Layer | Purpose |
|---|---|---|
| `atlas-contracts` | 0 | Everything that crosses a boundary: resource schemas, IDs (branded newtypes: `TenantId`, `SandboxUid`, …), API request/response types, generated error codes, etcd value schemas. Depends on nothing else in the repo. |
| `atlas-core` | 1 | Pure logic with no I/O: lifecycle state machines, placement filter/score, quota arithmetic, compatibility classes, policy-to-BPF-row compilation. |
| `atlas-store` | 2 | etcd access behind a `Store` trait: key builders, transaction builders, watches, leases, leader election with fencing tokens. An in-memory implementation of the same trait backs simulation tests. |
| `atlas-authz` | 2 | Cedar schema generation, policy store, evaluator, decision records. |
| `atlas-secrets` · `atlas-audit` · `atlas-telemetry` | 2 | Envelope encryption; audit segments; metrics registry, tracing, log fields. |
| `atlas-ops` · `atlas-reconcile` | 3 | Operation engine; reconciler framework. |
| `atlas-scheduler` · `atlas-controllers` | 3 | Admission/placement; one module per reconciler. |
| `atlas-sandbox-runtime` · `atlas-snapstore` · `atlas-vmm-driver` | 3 | Node-side sandbox lifecycle; delta export; VMM driver trait and capability matrix. |
| `atlas-net-bpf` · `atlas-net-ovn` · `atlas-egress` · `atlas-proxy` | 3 | eBPF loader and maps; OVN projection; egress proxy; ingress proxy. |
| `atlas-storage` (+ `-lvm`, `-xfs`, `-drbd`, `-ceph`, `-s3gw`, `-nfs`) · `atlas-backup` | 3 | Storage backend trait and one crate per backend; backup engine. |
| `atlas-hostproto` · `atlas-hostexec-proto` | 0 | Protobuf definitions for the agent session and the privileged executor. |
| `atlas-api` · `atlas-api-e2b` | 4 | axum routers and middleware; one module per resource kind that registers its own routes, Cedar actions and OpenAPI paths. Handlers decode, call one service method, map the error. |
| `atlas-agent` · `atlas-hostexec` · `atlas-console` | 4 | Host binaries. |
| `atlasd` · `atlas-cli` | 5 | Composition roots. |

**Dependency direction:** `contracts ← core ← infrastructure (2) ← services (3) ← transports (4) ← binaries (5)`. `scripts/deps-direction.sh` reads `cargo metadata` and fails on an upward edge; its message names the edge and says where the type should move. Small crates are deliberate: a change rebuilds little, and each crate is a CI part.

**Rules the gate enforces for Rust:**

- `clippy` with `-D warnings`; `unwrap`/`expect`/`panic!` denied outside tests; `unsafe` denied by default and allowed only in crates listed in `.agents/risky-paths` with a `// SAFETY:` comment (lint-checked);
- every suppression carries `reason = "…"` on the same line;
- no JSON built by hand in a handler; a contract test fails on any response key containing `_` on the native API;
- domain functions return typed errors (`Result<T, E>`); `anyhow` only in binaries and tests;
- no sleeps or wall-clock timeouts in tests — wait on events; time is injected;
- file size: a Rust source file stays under 1,000 lines counted up to its inline test module (600 for other languages; test files get twice that);
- `cargo deny` for licences (allowlist; GPL-family denied in linked dependencies) and advisories; `cargo machete` for unused dependencies;
- no new dependency without an approved row in `third_party/licenses/APPROVED.md`.

## 4. The gate

`scripts/check.sh` is the only gate. The pre-commit hook runs its `--staged` subset, workers run `--changed` before handoff, the lead runs it again, CI runs it again. If CI needs a step, the step goes into the script.

| Budget | Command | Contents |
|---|---|---|
| ≤ 2 min | `scripts/check.sh --changed` | Format, lint, unit tests and contract tests for the parts the changed files belong to. |
| ≤ 10 min | `scripts/check.sh` | Everything in the gate, all parts. |
| ≤ 15 min per job | CI | One job per part, in parallel; `ci-required` passes only if every selected part passed. |

**Parts** are: each crate group above, `vmm-devices` (per device), `ui`, `image`, `docs`. Part selection fails closed: the workspace manifest, lock file, `scripts/`, `.github/`, `atlas-contracts` and anything no part claims run every part; documentation-only paths run none. `main`, the nightly run and the `ci:all-parts` label run everything.

**In the gate:** format, lint, type-check, dependency direction, file size, error-code registry, OpenAPI freshness and stability diff, unit tests, property tests with bounded cases, contract tests, simulation tests, UI unit/contract/detector checks, provenance ledger completeness for touched device files, release-feature check.

**Out of the gate, scheduled, by the owner's decision:** KVM integration suite, E2B compatibility suite, S3 conformance, three-way replay full corpus, fuzzing, visual regression full matrix, benchmark harness, fault-injection suite, lab suites, similarity scan full-tree run, image build and install matrix. A failure on `main` opens a backlog item **and blocks release**: a release candidate must have a passing run of every scheduled suite recorded **for its exact commit** (§4.1); "it passed last night on a different commit" is not evidence.

`check: SLOW` is treated as a defect to fix by caching or splitting, never by removing tests. `scripts/guard-diff.sh` blocks removed or skipped tests, edits to protected paths, new suppressions without reasons, and secrets.

### 4.1 Who checks the checker

A gate that runs from the tree it is judging can be edited by the change it is judging. An agent under pressure to make a check pass will, sooner or later, weaken the check, forge the "PASS" line, or write the provenance row it wishes were true. The controls do not rely on the candidate tree:

| Control | Rule |
|---|---|
| Trusted tools revision | The orchestrator and CI run `scripts/**`, `.agents/**`, lint configuration and the job definitions from the **protected base revision** (the merge base on `main`), checked out read-only beside the candidate — never the candidate's copies. A change to those paths takes effect only after it has itself merged through human review. |
| Evidence is produced, not reported | The pass/fail result is the exit status observed by the orchestrator, recorded in a signed **attestation**: `{candidate commit, tools revision, job name, toolchain and container image digests, result, counts, log digest, time}`. A worker's `CHECK` line in its handoff is compared against the attestation and is never the evidence. Attestations are appended to a log kept outside the candidate commit (a separate evidence repository whose only writer is the orchestrator's key) and referenced from the pull request. |
| Server-side enforcement | Branch protection on `main` in **both** repositories (the monorepo and `atlas-vmm`): required status checks from the trusted runner, required code-owner review for protected and risky paths (https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners), no direct pushes, no bypass for administrators. Local hooks are a convenience; the server is the control. |
| Dependency-aware coverage | "Touched device files" is computed from the build graph, not from paths: a change to a `build.rs`, a generated file, a vendored dependency, a patch under `third_party/patches/` or a workspace manifest counts as touching every crate that depends on it. |
| Pin promotion | Moving the `atlas-vmm` pin in the monorepo requires the attestations (gate, replay, similarity, provenance) for that exact `atlas-vmm` commit; the pin file is a protected path. |
| Protected-path self-test | The planted-violation tests of M0 ([14](14-milestones.md)) run weekly against the live configuration. |

What an agent would try, and what stops it: editing `check.sh` or the path lists (trusted tools revision); printing `check: PASS` (attestation from observed exit status); marking tests ignored or deleting them (`guard-diff.sh` from the trusted revision); adding the missing ledger row by hand (§9: rows are written by the orchestrator); moving code into a path no part claims (fail-closed part selection); putting the change in a generated file or build script (dependency-aware coverage).

## 5. Build and CI infrastructure

Phase 1 is **x86_64 only**. The design stays architecture-portable (no x86-only assumptions outside `cfg`-gated modules in the VMM and device crates; the device API and control plane are architecture-neutral), and an aarch64 builder joins the matrix later for sandbox-profile builds and tests. Classic-VM devices, Windows and certification gates are x86_64-only by scope.

| Machine role | Hardware (as provided) | Used for | Not used for |
|---|---|---|---|
| `build-x86` | x86_64 desktop, 8 cores, 14.5 GB RAM | All Rust builds and tests; self-hosted CI runner; KVM **correctness** suites if `/dev/kvm` is present (verified in M0); short fuzz smoke runs only — fuzzing campaigns run on dedicated fuzz capacity ([03](03-atlas-vmm.md) §8) | Any performance, density, migration, HA or Windows-certification evidence |
| `dev-box` | x86_64, nested KVM guest, 8 vCPU, 12.5 GB RAM | UI (Vite) builds and tests, docs, light Rust checks, orchestration; correctness-only KVM | Same exclusions; heavy Rust builds |
| `build-arm` *(deferred)* | aarch64 workstation, large memory, shared | Later: aarch64 builds and sandbox-profile correctness | x86 guests; anything certified |
| Bare-metal lab | [03](03-atlas-vmm.md) §10 | The only source of gate evidence for performance, migration, HA, fencing, GPU and Windows | — |

**Fitting an 8-core, 14.5 GB builder:**

- `sccache` with a local disk cache on each machine (cache keyed by toolchain and flags), shared across worktrees; one `CARGO_TARGET_DIR` per worktree to avoid lock contention.
- Memory is the constraint, not cores: `mold` as linker, `split-debuginfo=unpacked`, debug info limited to line tables in CI profiles, `codegen-units` tuned per profile, and link concurrency capped (a job-server limit so at most two links run at once). The orchestrator runs at most **two heavy build jobs** on `build-x86` at a time and queues the rest.
- The `atlas-vmm` build is the heaviest unit; it is built once per pinned commit, and its artefact is cached and reused by every job that needs a VMM binary.
- `cargo nextest` for test execution with per-test timeouts and partitioning.

**Remote build orchestration:** each build machine runs one long-lived build agent that accepts jobs from the orchestrator and returns the last lines of output plus artefact paths. Coding agents do not need shell access to the builder; they request a job and read its result. One agent per machine for now; the job interface does not assume that.

A fresh worktree on a persistent machine is not isolation: the build runs repository-controlled programs (`build.rs`, proc macros, test binaries) that could read other jobs' outputs, poison a shared cache, or find credentials. The job protocol is therefore:

| Aspect | Rule |
|---|---|
| Job request | `{repo, commit, part, job}` where `job` is a **name** from the list in the trusted tools revision (`check`, `check-changed`, `test:<part>`, `replay:<device>`, `fuzz:<target>`, `bench:<name>`, `heldout:<feature>`). There is no free-form command field. |
| Worker | Each job runs in a disposable sandbox (rootless container or `bubblewrap`): source mounted read-only at the requested commit, a private writable target directory, no host home directory, no agent credentials, no network except the vendored-crates mirror (`cargo --offline` against vendored dependencies). The sandbox is destroyed after the job. |
| Caches by trust domain | Two `sccache` stores: **trusted** (written only by jobs on protected-branch commits; mounted read-only into every other job) and **candidate** (per branch, writable, discarded with the branch). A candidate job can never write an object that a `main` build or a release build will read. Release builds use no cache. |
| Held-out tests | Run as `heldout:<feature>` in a separate sandbox that mounts the tester's suite from a repository the implementer's jobs never mount; only failure cards leave it. |
| Credentials | Lab (BMC, Windows licences), signing and evidence-log keys exist only on the lab agent and the release machine, and are usable only by jobs for commits on protected branches. A candidate job cannot reach the lab. |
| Provenance-sensitive jobs | Device-crate jobs run with no network at all; the only readable roots are those listed in the brief, mounted by the orchestrator (§9). |

**CI:** GitHub Actions with the self-hosted runner on `build-x86` for Rust parts and a hosted runner (or `dev-box`) for UI and docs. Because the repository is public, self-hosted runners execute only for branches in the repository and never for pull requests from forks without explicit maintainer approval — GitHub's own guidance is that self-hosted runners on public repositories are a risk because forks can run code on them (https://docs.github.com/en/actions/hosting-your-own-runners/managing-self-hosted-runners/about-self-hosted-runners#self-hosted-runner-security). Runner jobs run in an unprivileged, ephemeral workspace; KVM suites run in a dedicated group with only `/dev/kvm` added.

## 6. Testing pyramid

| Level | Where it runs | What |
|---|---|---|
| Unit and property | Gate | Pure logic in `atlas-core`; parsers; state machines with `proptest` (lifecycle transitions never reach an invalid state; quota arithmetic never goes negative). |
| Contract | Gate (protected paths) | API error/shape contract per route; authorization matrix; device contracts' own model tests; host protocol compatibility N/N−1. |
| Simulation | Gate | Control plane against the in-memory `Store`, simulated agents and a fake clock: randomised schedules with crashes, partitions, leader changes and duplicated/reordered messages. Invariants: a workload has at most one placement epoch live; a volume has at most one read-write attachment; quota usage equals the sum of resources; an Operation reaches a terminal or blocked state; a deposed leader's write never commits. |
| Integration | Gate (fast subset) + nightly | Real etcd; agent + hostexec in a network namespace; OVN projection; storage backends on loop devices. |
| KVM | Nightly on `build-x86` (correctness) | Sandbox lifecycle, sibling isolation, first-packet policy, device scenarios, three-way replay corpus. |
| Compatibility | Nightly + release gate | E2B SDK suites; S3 conformance on both backends; guest installer matrix (lab). |
| Fault injection | Nightly (single host) + lab (multi-host) | `tools/faultctl` kills processes, drops links, fills disks, corrupts chunks, pauses etcd members, cuts power through the BMC. Each scenario asserts the documented behaviour in [02](02-architecture.md) §7 and the matching runbook. |
| Performance | Lab only | `sbxbench`, migration downtime, storage throughput; compared against accepted baselines. |
| Soak | Lab only | 30-day mixed workload before G5. |

Acceptance tests for a feature are written by the planner before implementation and are protected from the implementer ([13](13-ai-development-process.md) §3). A bug fix starts with a failing test.

## 7. Protected and risky paths

`.agents/protected-paths` — a worker's diff that touches these is blocked by `guard-diff.sh` and needs a person:

```
contracts/**                  tests/contract/**            tests/isolation/**
scripts/**                    .github/**                   .agents/**
clippy.toml  deny.toml        api/openapi.json (removals)  ui/tests/visual/golden/**
third_party/*.lock            compat/*.lock                provenance/sources.toml
image/apparmor/**             docs/plan/adr/**
```

`.agents/risky-paths` — changes merge only with a human yes and an Opus security review:

```
crates/atlas-hostexec/**      crates/atlas-authz/**        crates/atlas-secrets/**
crates/atlas-store/src/txn/** crates/atlas-scheduler/**    crates/atlas-egress/**
crates/atlas-net-bpf/**       vmm-devices/**               crates/atlas-api/src/auth/**
crates/atlas-controllers/src/ha/**      crates/atlas-controllers/src/membership/**
any file containing `unsafe`  any DMA / guest-memory access any saved-state schema
image/**                      storage promotion and deletion paths
```

## 8. Release builds and forbidden features

Development conveniences live behind cargo features in dev-only crates: `baseline-oracle` (the v28 driver), `insecure-dev-auth`, `fake-hostexec`, `usermode-net`, `test-hooks`. Rules:

1. Release binaries are built from a fixed feature set in `scripts/release-features.sh`; the script fails if `cargo metadata` shows any forbidden feature reachable from a release binary.
2. The same script scans the built artefacts for marker symbols that each forbidden feature emits, so a feature enabled by a transitive default is caught in the binary, not only in the manifest.
3. A release binary refuses to start if privilege separation is not in effect (agent running as root, hostexec socket world-accessible, authorization disabled, or the VMM not jailed).
4. The check runs in the gate and again on the release artefact before signing.

## 9. Provenance ledger

| File | Content |
|---|---|
| `provenance/sources.toml` | Every external source root agents may be given, with licence and pinned revision: upstream Cloud Hypervisor, CubeSandbox, OpenVMM, edk2, rust-vmm, specifications. **QEMU and Linux kernel source roots are absent by construction.** |
| `provenance/ledger.jsonl` | One row per merged change to `vmm-devices/`, `atlas-vmm` patches or adapted third-party logic: commit, files, model and role, input roots granted, adapted upstream files (path, commit, licence), reviewer, similarity-scan result. |
| `provenance/vmm-delta.tsv` | The forward-port classification ([03](03-atlas-vmm.md) §3). |
| `provenance/references.tsv` | Every external document a gate or contract relies on, pinned to a release, commit or dated archive copy, with the claim it supports. Plan documents may link a moving page; evidence cites the pinned row. |
| `third_party/licenses/` | Licence texts and the `NOTICE` inputs; attribution for adapted MIT/Apache files. |

**Who writes the ledger.** A worker cannot be the source of truth about its own inputs. Ledger rows are written by the **orchestrator** from what it actually did: the input roots it mounted into the worker's sandbox for that task (the sandbox has no other readable roots and no network), the model and role it invoked, and the commit that resulted. Rows are signed with the orchestrator's key and appended to the evidence log (§4.1); `provenance/ledger.jsonl` in the tree is a mirror that the gate checks against the signed log. The ledger records what was *made available*; it cannot record what a model remembered from training, which is what the similarity scan is for.

`scripts/provenance.sh` (in the gate, from the trusted tools revision) fails when a file under the tracked paths — by build-graph dependency, §4.1 — has no signed ledger row for the change, when an adapted file lacks its notice, when a brief granted a root not in `sources.toml`, or when a row of type `adapted` exists without the counsel sign-off file ([03](03-atlas-vmm.md) §6).

**Similarity scan timing — one rule.** `tools/simscan` is a **required pre-merge check** for every change that touches device crates, `atlas-vmm` patches, or their build files and generated code: a match above threshold blocks the merge and goes to a human. A full-tree scan also runs nightly to catch threshold or corpus changes. Both run against the QEMU tree pinned in `compat/qemu-oracle.lock`, inside an isolated job that emits scores and file pairs only. A similarity score is a screening signal with false negatives; it is not proof of independent origin, and the policy ([ADR-0013](adr/0013-source-licensing-and-provenance.md)) says so.

## 10. Conventions

- `docs/conventions.md` is the guidelines' one-page sheet, copied in: error body, statuses, codes from `.agents/error-codes.tsv`, camelCase fields, three-decimal UTC instants, `{data, nextCursor}`, request IDs, `/health` and `/ready`, JSON-line logs with fixed fields, typed configuration parsed once at startup (prefix `ATLAS_`), opaque IDs.
- Commit subjects are Conventional Commits, `type(scope): summary`, from the fixed type list, checked by the `commit-msg` hook. Scope is the crate or area.
- `AGENTS.md` is hand-written, under 200 lines: commands, where code lives and which way dependencies point, the rules the gate enforces, traps. It is the only instruction file; nothing essential lives in a harness-specific directory.
- Comments say why or nothing. A line that looks wrong but is right gets a one-line reason and a test that pins it.
- `docs/` holds decisions: this plan, ADRs (MADR), conventions, gate records, runbooks. Per-feature step-by-step plans are not committed; the merged pull request is the record of how.
- Niche libraries whose APIs cheap models get wrong (Cedar, `aya`, `utoipa`, the vhost/vm-memory crates) have a read-only copy of their docs or source under `.repos/`, referenced from `AGENTS.md`.
- Pull requests use the template: intent, behaviour, evidence (quoted gate line and counts), rollback.

## 11. Initial setup (M0)

Run the guidelines installer in "new project" mode, then finish it: configure `scripts/check.sh` for the Rust and TypeScript parts until it prints `check: PASS`; fill `AGENTS.md` from verified facts; populate protected and risky paths as above; add the `@emit rust` line for error codes and copy the Rust error helper; set `CODEOWNERS`; run `scripts/setup-worktree.sh`. Three decisions are the owner's and are listed in [15](15-risks-and-open-questions.md): the risky-paths list, the code owner(s), and whether the project keeps a `BACKLOG.md` with a tracker copy.
