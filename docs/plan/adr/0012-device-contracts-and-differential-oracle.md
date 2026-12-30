# ADR-0012: Executable device contracts and a differential oracle

- Status: superseded by [ADR-0019](0019-qemu-over-qmp-for-v1.md) for v1; returns with an engine of our own
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Atlas must add emulated devices (NVMe, framebuffer, i8042, UEFI variable service and others) that are correct enough for stock operating-system installers and safe against a hostile guest. Most of the code will be written by AI agents. What tells an agent, cheaply and precisely, that a device is wrong?

## Decision drivers

- Prose specifications do not fail a build.
- Agents work best against a fast, deterministic pass/fail signal that points at the first error.
- A mature implementation exists (QEMU) but its source may not be used ([ADR-0013](0013-source-licensing-and-provenance.md)).
- Failures in a whole-VM test are expensive to localise.

## Considered options

1. Write prose specifications, implement, then test by installing operating systems.
2. Unit tests written alongside each device by its implementer.
3. One executable contract per device, three-way differential replay against a contract model, the Atlas device and QEMU as a black box, plus an isolation harness that runs one Atlas device inside an otherwise-QEMU machine.

## Decision outcome

Option 3 ([03](../03-atlas-vmm.md) §7).

- **Contract.** For each device: the specification revision, the capabilities claimed, the allowed outcomes of each operation (including where the standard permits more than one), reset behaviour and the saved-state version. The contract is code: a reference model plus properties.
- **Three-way replay.** The same operation sequence is applied to the contract model, the Atlas device (hosted by `atlas-dev-host`) and a pinned QEMU through its QTest protocol (https://www.qemu.org/docs/master/devel/testing/qtest.html). A disagreement is resolved against the standard, not by majority; unresolved ones go to a person.
- **Isolation harness.** An Atlas device is served over `vfio-user` to a QEMU machine in which every other device is QEMU's (QEMU has a `vfio-user` client from release 10.1, https://qemu.readthedocs.io/en/stable-10.1/system/devices/vfio-user.html). A failing installer then implicates one device. This applies the oracle technique Anthropic described for parallel agents building a C compiler, where a known-good implementation handles everything except the part under test (https://www.anthropic.com/engineering/building-c-compiler).
- **Tooling built first:** replay, a trace differ that prints only the first divergence, a bisecting minimiser, snapshot-before-failure.
- **The tests are themselves tested.** Each tool and each device suite must detect seeded defects; a contract's state inventory is finite and enumerated so that "100 % coverage" has a denominator.
- **Who writes what:** contracts and held-out expectations are written by the spec and tester roles; implementers cannot edit them ([ADR-0016](0016-ai-development-roles-and-models.md)).

### Consequences

- Good: a device is developed and fuzzed without booting a VM; failures are short and local.
- Good: agents can work on different devices in parallel without interfering.
- Good: contracts become the regression suite and the saved-state compatibility record.
- Bad: tooling comes before features; M0 produces no user-visible capability.
- Bad: the oracle can be wrong or more permissive than the standard; a contract that merely copies oracle behaviour inherits its bugs. Contracts cite the standard for every rule.
- Bad: the `vfio-user` harness covers PCI devices; legacy port-I/O devices (i8042) and firmware services are covered by replay only. It shows nothing about saved state, Atlas's own firmware and ACPI wiring, or the display path, which have their own gates.
- Bad: QEMU must be built and pinned for the lab; it is a test dependency and is never shipped.

## Pros and cons of the options

**Prose then installers.** Familiar. A failed Windows install says almost nothing about which register write was wrong, and costs minutes per attempt.

**Implementer-written unit tests.** Cheap. They encode the implementer's misunderstanding along with the implementation.
