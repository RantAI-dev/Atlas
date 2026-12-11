# ADR-0018: Model serving is integrated through a seam, not built

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

The target market runs inference on its own GPUs. The owner already has a model-serving engine (a router and serving stack that does not use Kubernetes). Atlas must make that engine a first-class tenant of the platform without becoming an inference product.

## Decision drivers

- One team cannot build a hypervisor and an inference engine.
- The engine needs GPUs, long-running processes, model files near the GPU, an HTTP entry point and health and metrics hooks — all of which are platform capabilities.
- Whatever the owner's engine uses, any other engine should be able to use.

## Considered options

1. Build model serving into Atlas.
2. Leave GPU workloads to be run in ordinary VMs with no platform support.
3. Provide a general seam: GPU inventory and claims, a long-running `Service` workload type, model artefact storage with a node-local cache, an L7 gateway, and metrics and health hooks.

## Decision outcome

Option 3 ([07](../07-gpu-and-model-serving-seam.md)).

| Atlas provides | The engine provides |
|---|---|
| `GpuDevice` inventory and `GpuClaim` allocation (one claim per device, grouped per workload instance) | Model loading, batching, scheduling of requests |
| `Service`: replicated long-running workload with health checks | The serving processes and router logic |
| `ModelArtifact` in object storage with a pinned node cache | Model formats and conversion |
| `Route`: L7 gateway with authentication and per-route limits | Token accounting, model-level routing |
| Metrics scrape and health contracts, usage records | The metrics themselves |

The seam is public API. The acceptance test is that the owner's engine, packaged as a `Service`, serves a model through a `Route` using only that API.

`Service` has two runtime classes: `microvm` (the default; with a GPU it uses a dedicated `service-gpu` device profile — the sandbox device set plus VFIO, cold boot only) and `host`, an operator-only class that runs the workload as a confined process on the host so GPU serving does not wait for VFIO certification.

### Consequences

- Good: Atlas stays a platform; the engine evolves separately.
- Good: the same primitives serve any GPU workload.
- Bad: the `host` class is an exception to "every workload runs in a VM". It is operator-only, off by default and audited, and the privilege and image-signature checks apply to every update and restart, not only to creation; whether it stays after M3 is open ([15](../15-risks-and-open-questions.md) Q-4).
- Bad: one physical GPU (or one vendor-provided SR-IOV virtual function) per claim; time-slicing and mediated devices are out of scope for this plan.
- Bad: GPU workloads are not live-migrated; maintenance needs replicas or downtime.
- Bad: a GPU is returned to the pool only through a published reset-and-sanitization procedure per model and firmware, reserving the whole reset domain; models without one cannot be offered for passthrough.

## Pros and cons of the options

**Build serving in.** A complete product. Doubles the scope and duplicates the owner's existing engine.

**No support.** Nothing to build. GPU users must solve allocation, caching and routing themselves, which is the gap the product exists to close.
