# ADR-0011: Reuse CubeSandbox data-plane components as pinned upstreams

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

CubeSandbox (Apache-2.0, https://github.com/TencentCloud/CubeSandbox) demonstrates the sandbox behaviour Atlas wants: KVM microVMs restored from snapshots in tens of milliseconds, low idle memory, an E2B-compatible in-guest agent, eBPF networking. Atlas has its own control plane, tenancy and API. What is reused, and how?

## Decision drivers

- The fast-restore data path is the hard, already-solved part.
- Atlas's scheduler, state store, tenancy, policy and API must be the only control plane.
- Upstream fixes should stay easy to take.
- Licence notices and origin must remain clear.

## Considered options

1. Deploy CubeSandbox whole and put Atlas in front of it.
2. Copy the useful code into the Atlas tree and own it.
3. Reuse selected data-plane components as attributed, pinned upstream dependencies with a small patch series; replace the control plane.

## Decision outcome

Option 3 ([04](../04-sandboxes.md) §1).

| Reused | Not reused |
|---|---|
| The hypervisor fork (as the base of Atlas VMM, [ADR-0003](0003-one-vmm-engine-no-qemu-bridge.md)) | The cluster manager and node daemon (Go) |
| VM boot and restore logic from the shim (as a library behind `VmmDriver`) | Redis-held state |
| `cubecow` (XFS reflink copy-on-write store) | The OpenResty-based proxy |
| `cube-envd` (E2B-compatible in-guest agent) and guest init | The containerd shim path |
| The eBPF network programs | |
| The egress-control pattern and snapshot-store ideas (re-implemented) | |

Components are pinned by commit in `third_party/cube.lock`, built from source, and changed only through patches in `third_party/patches/` with a stated reason each. Atlas files do not copy upstream code outside that mechanism.

### Consequences

- Good: the measured upstream latency and density are the starting point, and the M0 reference run on the same lab host makes the comparison direct.
- Good: upstream improvements arrive by moving a pin and re-running the gates.
- Bad: Atlas depends on one vendor's project (R-B4); the mitigation is vendored source at the pin.
- Bad: reused components were written for a different control plane; glue (`VmmDriver`, the runtime in `atlas-agent`) must absorb the mismatch.
- Bad: the eBPF programs' licence notices are inconsistent at the inspected revision (GPL-2.0 source identifiers with a dual BSD/GPL declaration in the loaded object); they are treated as GPL-2.0, stay separate kernel objects with their notices, and the question goes to upstream and to counsel ([ADR-0013](0013-source-licensing-and-provenance.md)).
- Snapshot, fork and network-update routes exist in the current upstream E2B specification; the E2B face follows the upstream shapes for them and Atlas-only semantics live on the native API.
- **Found during planning:** the guest boot chain also depends on a container-runtime agent derived from the Kata Containers agent, which the reuse list did not name. It is reused in M1 and tracked as an open decision ([15](../15-risks-and-open-questions.md) Q-3, R-B3).
- Compatibility is measured, not assumed: pinned upstream E2B SDK suites gate releases, and the pin records the protocol revision as well as the SDK versions.
- A full snapshot or clone carries the source's application state; Atlas refreshes only what the platform and kernel own, restricts use of such copies to the snapshot's project (promotion to a template does not widen that), and enforces a restore barrier before any workload thread or packet ([04](../04-sandboxes.md) §5.4).

## Pros and cons of the options

**Front the whole system.** Quickest demonstration. Two control planes, two sources of truth, and no tenancy or policy inside the part that does the work.

**Copy and own.** Full freedom. Loses upstream fixes and blurs provenance immediately.
