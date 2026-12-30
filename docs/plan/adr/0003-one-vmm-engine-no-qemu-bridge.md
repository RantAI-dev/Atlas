# ADR-0003: One VMM engine for sandboxes and classic VMs; no QEMU bridge

- Status: superseded by [ADR-0019](0019-qemu-over-qmp-for-v1.md) for v1; still the direction after it
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Atlas runs two workload shapes on KVM: microVM sandboxes that must start from a snapshot in tens of milliseconds, and classic VMs that must install stock Windows and Linux from ISO with UEFI Secure Boot, TPM 2.0 and a graphical console. Should Atlas use one VMM for both, two VMMs, or an existing full-featured VMM for the classic case until its own is ready?

## Decision drivers

- One set of device code to secure, fuzz and review.
- One snapshot, migration and saved-state model.
- Rust and a permissive licence for all shipped VMM code.
- The team's capacity to certify a VMM is finite.

## Considered options

1. QEMU for classic VMs and a microVM engine for sandboxes, permanently.
2. QEMU as a temporary bridge for classic VMs, replaced later.
3. One engine ("Atlas VMM") for both; classic VMs ship only when it passes its gates.

## Decision outcome

Option 3. Atlas VMM is based on the Cloud Hypervisor fork used by the sandbox project (v28-based), forward-ported onto current upstream Cloud Hypervisor (v55 at the time of writing, https://github.com/cloud-hypervisor/cloud-hypervisor/releases), with the classic-VM devices added: NVMe (plus an AHCI CD-ROM for install media if the M0 installer spike shows Windows Setup cannot use an NVMe-attached ISO), a linear framebuffer with an out-of-process authenticated console, i8042 and absolute-pointer input, a host-side UEFI variable service, persistent and migratable vTPM state, CPU profiles and VFIO GPU support ([03](../03-atlas-vmm.md)).

Sandboxes ship first. The sandbox device profile never includes classic devices. QEMU is used only as an external test oracle ([ADR-0012](0012-device-contracts-and-differential-oracle.md)) and is never shipped.

### Consequences

- Good: one engine, one driver trait, one security boundary, one licence family.
- Good: classic devices are built against a VMM-independent device API, so they can be tested outside the engine.
- Bad: **classic VMs do not exist as a product until gate G3/G4** — months after sandboxes. Customers who need Windows VMs before then are not served. There is no bridge.
- Bad: hostile-tenant readiness for VMs is 13–18 months out by the milestone arithmetic (the brief's range is 9–18) and bounded by wall-clock testing, not by coding ([03](../03-atlas-vmm.md) §9).
- Bad: Atlas owns device emulation that QEMU has had decades to harden; the compensating controls are contracts, differential testing, fuzzing and external review.
- Bad: Atlas carries a fork and must keep rebasing it ([15](../15-risks-and-open-questions.md) R-V7).
- A development-only driver for the unported v28 fork may exist behind a compile-time feature for comparison testing; release builds refuse to compile with it ([12](../12-repo-layout-and-engineering.md) §8). It is a test instrument, not a bridge.

## Pros and cons of the options

**Two engines permanently.** Fastest route to Windows VMs. Two device models to secure, two snapshot formats, GPL code in the product's most sensitive process, and no path to sandbox-speed restore for VMs.

**Temporary bridge.** Gives early VMs but creates a migration of running customer VMs between engines later, and in practice temporary bridges stay. Ruled out by the owner.

**One engine.** Chosen, with the delay to classic VMs accepted explicitly.
