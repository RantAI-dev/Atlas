# 07 — GPU and the model-serving seam

Atlas does not build an inference engine. It provides the five things an existing engine needs to run on Atlas without Kubernetes: GPU inventory and allocation, a long-running workload type, model-artifact storage with a node-local cache, an L7 gateway, and metrics/health hooks. This document defines those interfaces and the boundary.

## 1. Boundary

| Atlas provides | The model-serving engine provides |
|---|---|
| Which GPUs exist, their state, and an API to claim and release them | Which model runs on which GPU; batching; scheduling of requests |
| Running and restarting a `Service` instance on a host with its claimed GPUs | The server process (router, workers), its configuration, its scaling decisions |
| Storing model files and making them present on a node before start | Model formats, loading, quantisation, warm-up |
| Routing external HTTP(S)/gRPC to healthy instances with auth and limits | Request-level routing between models and replicas, token accounting |
| Scraping declared metrics endpoints; health-gated traffic; usage records | The metrics themselves; SLO logic; autoscaling policy |

The engine drives Atlas through the same public API as any client, with a service account and Cedar policy. There is no private integration path.

## 2. GPU inventory

`GpuDevice` is a cluster-scoped, read-mostly resource created by the `gpu` reconciler from agent inventory.

```jsonc
{ "kind": "gpudevice",
  "metadata": { "uid": "gpu_…", "labels": {"vendor": "nvidia", "model": "…"} },
  "spec":   { "mode": "passthrough" },          // passthrough | host | disabled   (operator-set)
  "status": { "nodeId": "node_…", "pciAddress": "0000:65:00.0",
              "vendorId": "10de", "deviceId": "…", "memoryBytes": 85899345920,
              "numaNode": 1, "iommuGroup": 42,
              "iommuGroupMembers": ["0000:65:00.0","0000:65:00.1"],
              "driver": "vfio-pci",               // current binding
              "sriov": {"totalVfs": 0},
              "health": "ok", "claim": null,
              "conditions": [ {"type": "isolatable", "status": true} ] } }
```

- Discovery: PCI class, vendor data, NUMA node, IOMMU group membership, SR-IOV capability, current driver, and (in `host` mode) vendor telemetry — temperature, ECC errors, utilisation — via the vendor's management library in a small, separately confined helper.
- `isolatable` is false when the IOMMU group contains devices that cannot all be assigned together; such a GPU cannot be used in `passthrough` mode and the UI says why.
- Mode changes rebind drivers through `atlas-hostexec` (`vfio.bind` / `vfio.unbind`) and are refused while the device is claimed.

## 3. Allocation: `GpuClaim`

```jsonc
{ "kind": "gpuclaim",
  "spec": { "selector": {"model": "…", "minMemoryBytes": 42949672960},
            "mode": "passthrough",              // must match the consumer's runtime class
            "group": "gcg_…",                    // optional: claims that must land together
            "consumer": {"kind": "serviceinstance", "uid": "sin_…"},   // null for a reservation
            "ttl": null },
  "status": { "phase": "bound", "device": "gpu_…", "nodeId": "node_…", "numaNode": 1 } }
```

- **One claim is one device** (one physical GPU, or one SR-IOV virtual function where the vendor provides them). A workload that needs several GPUs holds several claims that share a `group`; the group carries the topology constraint (`same-node` or `same-numa` — there is no `any`, because one instance runs on one node) and the scheduler binds a group all-or-nothing. No time-slicing or mediated devices in this plan.
- **The consumer is an instance, not a Service.** A `Service` with *n* instances and `gpu.count = g` owns *n* claim groups of *g* claims each; each group's consumer is one `ServiceInstance` UID (§4.2). A VM consumes claims the same way.
- Claims are bound by the scheduler in the same transaction as the consumer's placement, so a workload is never placed on a node without its GPUs ([02](02-architecture.md) §4.4). GPUs are counted in `cap/<node>` and in project quota (`gpu.count`, optionally per model).
- **Reservation.** A claim group can exist before its consumer, with a TTL, so an engine can hold capacity while it loads a model. A reservation is converted by creating an instance that names the group: one transaction sets the consumer and clears the TTL. An unconverted reservation expires and releases; conversion after expiry fails with `409 reservation_expired`.
- **Release** happens on consumer deletion or explicit release, and a device returns to the pool only through the reset procedure below. A device that fails it is marked `health: quarantine` and is not schedulable.

### 3.1 Reset and sanitization

Reading "clean" memory from one probe workload does not show that all of the previous tenant's state is gone, and a reset can reach further than the device that was claimed. The release criterion is therefore a **published procedure per supported device**, not a generic probe:

| Element | Rule |
|---|---|
| Hardware matrix entry | For each supported model and firmware version, and each assignment mode: the reset method that is trusted (function-level reset, vendor reset, or secondary-bus reset), what the vendor documents it clears, the additional sanitization step if any (for example a scrub guest that overwrites device memory through the driver), and the expected time. A model without an entry cannot be offered in `passthrough` mode. |
| Reset domain | Computed from PCI topology, not from the IOMMU group alone (an IOMMU group describes isolation, not what a bus reset disturbs: https://docs.kernel.org/driver-api/vfio.html). If the trusted method is a bus reset, **every function behind that bridge** — audio functions, other GPUs, unrelated devices — is part of the reset domain. A GPU whose reset domain includes a device in use by another workload or by the host is not `isolatable`, and the inventory says why. |
| Reservation | A claim reserves the whole reset domain; nothing else in it can be assigned while the claim exists. |
| Sequence on release | Stop the consumer → wait for DMA to drain and unmap the IOMMU domain → reset → sanitize → verify (device responds, firmware version unchanged, vendor health query clean, scrub pattern reads back) → rebind to the pool driver → return. |
| Ambiguous results | Any step that times out or reports an unexpected state quarantines the device. Leaving quarantine requires a host reboot or power cycle and a passed verification. |
| Driver transitions | Moving a device between the host driver (for `host`-class Services) and `vfio-pci` goes through the same sequence in both directions. |

Tests (§9) include continuity of an adjacent device during reset and both driver-transition directions.

## 4. The `Service` workload

A `Service` is a long-running workload with N instances, health checks, a restart policy and optional GPU claims.

```jsonc
{ "kind": "service",
  "spec": { "runtimeClass": "microvm",          // microvm | host
            "image": {"ref": "registry/…@sha256:…"},
            "instances": 2,
            "resources": {"vcpus": 16, "memoryBytes": 68719476736, "hugepages": "1Gi"},
            "gpu": {"count": 1, "selector": {…}, "topology": "same-numa"},   // per instance
            "ports": [ {"name": "http", "port": 8000, "protocol": "http"} ],
            "env": [...], "secrets": [...],
            "volumes": [ {"modelArtifact": "mdl_…", "mountPath": "/models/x", "readOnly": true} ],
            "health": {"http": {"path": "/health", "port": 8000}, "intervalSeconds": 5, "startupGraceSeconds": 600},
            "metrics": {"path": "/metrics", "port": 8000},
            "restartPolicy": "always", "updateStrategy": {"type": "rolling", "maxUnavailable": 1},
            "placement": {"spread": "node", "nodeSelector": {}} } }
```

### 4.1 Runtime classes

| Class | Isolation | GPU access | When available | For |
|---|---|---|---|---|
| `microvm` | Atlas VMM microVM, cold-booted with direct kernel boot from an OCI-derived rootfs, own kernel. Without a GPU it uses the `sandbox` device profile. With a GPU it uses a third, explicit profile, **`service-gpu`**: the sandbox device set plus VFIO, with the larger MMIO windows VFIO needs, no firmware and no other classic device ([03](03-atlas-vmm.md) §2). It is never snapshot-restored. | VFIO passthrough | Without GPU: M2. With GPU: when the VFIO gate passes (M3) | Tenant code; any workload from an untrusted image. The default. |
| `host` | Host process tree in a systemd transient unit: OCI bundle run by an OCI runtime, user namespace, seccomp, cgroup limits, read-only root | Host driver with device nodes injected into the unit | M2 | **Operator-installed platform services only** — for example the owner's model-serving engine before the VFIO gate, or where passthrough overhead or driver constraints make a VM unsuitable. Creating a `host`-class Service requires a cluster-level Cedar permission that tenant roles do not carry; images must be signed by a key the operator trusts. The same permission and signature check apply to **every** change that can alter what runs — `PATCH` of image, command, environment, secrets, volumes, GPU or runtime class — and the agent re-verifies the image signature at each (re)start, so a restart cannot pick up an unsigned image. Changing `runtimeClass` on an existing Service is refused; it is a new Service. |

The `host` class is a deliberate, narrow exception to "everything runs in a VM": it exists so the model-serving integration does not wait for classic-VM certification. Whether to keep it after M3 is an owner decision ([15](15-risks-and-open-questions.md) Q-4).

### 4.2 Lifecycle

Each replica is a **`ServiceInstance`** — a resource with its own UID, placement and epoch, owned by the Service. It is what holds GPU claims, what the agent runs, and what fencing and re-placement act on. The `service` reconciler maintains `instances` of them: places each with its claim group, starts it, gates traffic on health, restarts with backoff, performs rolling updates (new instance healthy before an old one stops, subject to GPU availability — when no spare GPU exists the strategy degrades to stop-then-start and the Operation says so before it begins). Instances on a failed node are re-placed only after confirmed fencing, like VMs.

### 4.3 NUMA and performance placement

For GPU Services the agent pins vCPUs (or the host cgroup's cpuset) and memory to the GPU's NUMA node, backs guest memory with hugepages when requested, and reserves the cores exclusively. The scheduler treats (GPU, same-NUMA cores, same-NUMA memory) as one resource vector.

## 5. Gateway

`atlas-proxy` serves `Route` resources:

```jsonc
{ "kind": "route",
  "spec": { "host": "models.example.internal", "pathPrefix": "/v1/",
            "backend": {"service": "svc_…", "port": "http"},
            "auth": {"mode": "api-key"},        // api-key | oidc | none (explicit)
            "limits": {"requestsPerSecond": 50, "concurrent": 200, "maxBodyBytes": 33554432},
            "timeouts": {"idleSeconds": 600}, "streaming": true } }
```

- Load-balances across healthy instances (least-connections by default; consistent hashing on a header as an option for cache affinity).
- Passes through streaming responses (server-sent events, chunked, gRPC streaming) without buffering.
- Authenticates with Atlas API keys or OIDC and authorizes with Cedar (`route:invoke`); forwards the authenticated principal and tenant to the backend in signed headers so the engine can do its own accounting.
- Emits per-route metrics (requests, latency histograms, time-to-first-byte, active streams, errors by class) and usage records.
- If the engine has its own router, that router is simply the Service behind the Route; Atlas does not need to understand models.

## 6. Model artifacts and node-local cache

| Piece | Design |
|---|---|
| `ModelArtifact` | An immutable, content-addressed set of files: `{files: [{path, sizeBytes, blake3}], totalBytes, source}`. Created by upload (multipart, resumable) or by import from an S3 URL or registry with digest verification. Stored in the object store under a system-managed prefix in the owning project's bucket. |
| Node cache | Directory on node-local XFS (`/var/lib/atlas/models/<digest>/…`), populated by chunked, resumable, verified download. Multiple Services on a node share one copy (reflink/bind, read-only). |
| Cache control | `POST /v1/model-artifacts/{id}/prefetch {nodes|selector}` warms nodes ahead of placement. Eviction is LRU above a watermark; artifacts referenced by a running Service or pinned are never evicted. |
| Scheduling | The scheduler scores nodes that already hold the artifact higher; a Service does not start until its artifacts are present and verified, and its status shows download progress. |
| Mounting | `host` class: read-only bind mount. `microvm` class: read-only virtio-fs or a read-only block image built from the artifact (chosen per artifact size; block image for very large files to avoid FUSE overhead). |
| Integrity | Files are verified against their digests on download and on a periodic scrub. |

## 7. Metrics, health and usage hooks

- **Health:** per-instance probes run by the agent; results gate gateway traffic and drive restarts. Startup grace is long by default for model loading.
- **Metrics:** a Service declares a Prometheus-format endpoint; the agent scrapes it and relabels with `tenant`, `project`, `service`, `instance`, `node`. GPU telemetry (utilisation, memory, temperature, power, ECC) is exported by the agent in `host` mode; in `passthrough` mode the guest owns the device and Atlas exports only host-visible data (power state, bus errors).
- **Events:** Service and claim transitions are emitted as webhooks (signed) and on a watch API, so the engine can react to instance loss or new capacity.
- **Usage records:** GPU-seconds by device model, vCPU-seconds, memory, storage bytes and gateway request counts per project, written to the usage stream ([09](09-observability-and-operations.md) §5).

Atlas does not autoscale Services on model metrics. It exposes `PATCH /v1/services/{id}` (`instances`) and `GpuClaim` reservations; the engine or an operator decides.

## 8. Milestone placement

| Item | Milestone |
|---|---|
| `GpuDevice` inventory, `GpuClaim`, quota, `Service` (`host` class), `Route`, `ModelArtifact` + cache, metrics hooks | M2 |
| `Service` `microvm` class without GPU | M2 |
| VFIO gate (large BAR, reset, NUMA) → GPU passthrough for VMs and `microvm` Services | M3 |
| Multi-node GPU scheduling, re-placement after fencing, rolling updates across nodes | M4 |
| GPU live migration | Not planned; separate release decision |

## 9. Verification

| Test | Proves |
|---|---|
| Claim/placement atomicity under concurrent requests | A GPU is never double-bound; a consumer is never placed without its GPUs. |
| Reset and sanitization | For each hardware-matrix entry: the documented sequence runs; a scrub pattern written by one tenant's workload is not readable by the next; a device in the same reset domain keeps working or was correctly reserved; host-driver → VFIO and VFIO → host-driver transitions both pass; an injected timeout quarantines the device. |
| Claim model | A two-GPU instance gets both devices on one node or none; a reservation converts exactly once; an expired reservation cannot be converted. |
| `host`-class privilege | A tenant role cannot create, patch or restart-into an unsigned or altered `host`-class Service. |
| IOMMU-group integrity | Assignment is refused when group members would be split. |
| NUMA placement | vCPUs and memory are on the GPU's node; on the lab GPU, tokens per second of a fixed inference benchmark (model, batch size and driver version recorded) in a `microvm` Service is ≥ 95 % of the same benchmark on the bare host, and time-to-first-token is within 10 %. |
| Gateway streaming | Long server-sent-event streams survive without buffering; back-pressure and client disconnects propagate. |
| Artifact cache | Corrupted chunk is detected and re-fetched; eviction never removes an in-use artifact. |
| End-to-end seam | The owner's engine, packaged as a Service, serves a model through a Route on the lab GPU host, using only public APIs. This is an M2 exit criterion. |
