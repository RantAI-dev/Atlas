# 03 — Atlas VMM

Atlas VMM is the single engine for sandboxes and classic VMs. This document covers its lineage, the forward-port, the sandbox fast-restore path, the classic-VM devices, licensing and provenance, the contract-and-oracle method, the certification gates, and the lab.

## 1. Lineage and starting point

| Fact | Source |
|---|---|
| The sandbox VMM in CubeSandbox ("CubeHypervisor") is a fork of Cloud Hypervisor **v28.0.0**. | `hypervisor/Cargo.toml` (`version = "28.0.0"`) and `hypervisor/release-notes.md` in the CubeSandbox tree (https://github.com/TencentCloud/CubeSandbox). |
| The fork tree is ~140 k lines of Rust. Eleven files carry a Tencent copyright header — `vmm/src/soft_dirty.rs` (834 lines), `vmm/src/pagemap_anon.rs` (815), `arch/src/x86_64/cpuid_filter.rs`, `devices/src/legacy/sys_ctrl.rs`, `devices/src/pvpanic.rs`, `devices/src/ivshmem.rs`, `vmm/src/api/service.rs`, `log_json`, `src/common.rs`, a CPUID tool and a benchmark — plus modifications inside upstream files (not yet measured; see §3). | Local inspection of the fork. |
| Upstream Cloud Hypervisor is at **v55.0**. Since v52 it has gained `memory_restore_mode` with `userfaultfd` on-demand restore (v52), background prefault (v53), an offloaded snapshot/restore daemon (v53), `memory_restore_mode=copyonwrite` (v54), and in v55 "snapshots of VMs restored with `memory_restore_mode=copyonwrite` only write the pages changed since the restore", `ondemand_no_background_fetch_pages`, and **experimental, x86_64-only CPU profiles** loaded with `--cpus profile=path:<file>` "to migrate VMs between hosts with different CPUs". | https://github.com/cloud-hypervisor/cloud-hypervisor/releases and https://raw.githubusercontent.com/cloud-hypervisor/cloud-hypervisor/main/release-notes.md |
| Upstream TPM: "emulated using `swtpm` as the backend"; "only supports TPM `2.0`"; "only `CRB Interface` is implemented". | https://raw.githubusercontent.com/cloud-hypervisor/cloud-hypervisor/main/docs/tpm.md |
| Upstream has no display: "As Cloud Hypervisor doesn't implement a VGA adaptor, SAC is an important instrument for the Windows guest management", and Windows images need "Virtio drivers integrated". No NVMe, AHCI, USB or PS/2 keyboard appears in the v52–v55 notes. | https://raw.githubusercontent.com/cloud-hypervisor/cloud-hypervisor/main/docs/windows.md |
| In the fork, `devices/src/legacy/i8042.rs` is 45 lines and "emulates just enough to shutdown the machine". | Local inspection. |
| Upstream licences: Apache-2.0 and BSD-3-Clause. | https://github.com/cloud-hypervisor/cloud-hypervisor/tree/main/LICENSES |

Consequence: a large part of what the fork added on v28 for fast restore now exists upstream in a different form. The work is a **forward-port by behaviour**, not a mechanical rebase.

## 2. Repository shape and the driver trait

| Repo / crate | Contents | Licence |
|---|---|---|
| `atlas-vmm` (separate repository) | Upstream Cloud Hypervisor at a pinned tag plus an ordered, minimal patch series (branch `atlas/<upstream-tag>`). Patches are either forward-ported Tencent behaviour, upstreamable fixes, or thin registration glue for Atlas device crates. | Apache-2.0 / BSD-3-Clause (unchanged). |
| `vmm-devices/atlas-device-api` (monorepo) | The small trait surface new devices are written against: PIO/MMIO/PCI-config access, DMA through a bounds-checked guest-memory handle, interrupt lines/MSI-X, reset, `save() → VersionedState`, `restore(VersionedState)`. No dependency on the VMM. | Apache-2.0 |
| `vmm-devices/atlas-dev-nvme`, `-fb`, `-i8042`, `-uefivars`, `-inputabs` (monorepo) | One crate per new device, written against `atlas-device-api`. | Apache-2.0, with MIT-attributed portions where adapted from OpenVMM (§6). |
| `vmm-devices/atlas-dev-host` (monorepo) | Test host: runs a device crate in-process, as a `vfio-user` server, or under the fuzzer. | Apache-2.0 |
| `crates/atlas-vmm-driver` (monorepo) | The control plane's `VmmDriver` trait and capability matrix. | Apache-2.0 |

Writing devices against `atlas-device-api` rather than directly against VMM internals is what makes them testable in isolation, fuzzable without booting a guest, and attachable to another machine model for differential testing (§7.3).

```rust
// crates/atlas-vmm-driver — shape, not final signatures
pub trait VmmDriver: Send + Sync {
    fn capabilities(&self) -> &Capabilities;
    async fn create(&self, spec: &MachineSpec) -> Result<Handle, VmmError>;
    async fn restore(&self, spec: &MachineSpec, from: &CheckpointRef, mode: RestoreMode) -> Result<Handle, VmmError>;
    async fn pause(&self, h: &Handle) -> Result<(), VmmError>;
    async fn resume(&self, h: &Handle) -> Result<(), VmmError>;
    async fn checkpoint(&self, h: &Handle, dest: &CheckpointDest, kind: CheckpointKind) -> Result<CheckpointInfo, VmmError>;
    async fn hotplug(&self, h: &Handle, dev: DeviceSpec) -> Result<(), VmmError>;
    async fn migrate_send(&self, h: &Handle, to: MigrationTarget) -> Result<MigrationOutcome, VmmError>;
    async fn migrate_receive(&self, spec: &MachineSpec, from: MigrationSource) -> Result<Handle, VmmError>;
    async fn destroy(&self, h: Handle) -> Result<(), VmmError>;
}
```

`Capabilities` is a versioned struct reported by each host (device set, dirty-tracking modes, restore modes, CPU profiles, migration protocol version, firmware build). The scheduler filters on it; the API refuses a request the cluster cannot place with a specific error code rather than failing later.

Three device **profiles** are compiled into the one binary and selected per machine:

| Profile | Devices | Used by |
|---|---|---|
| `sandbox` | virtio-blk/pmem, virtio-net (TAP), virtio-vsock, virtio-fs (explicit volumes), virtio-rng, virtio-balloon/mem, serial, the snapshot-coordination port, pvpanic. **No classic devices, no VFIO, no firmware, direct kernel boot.** | Sandboxes, microVM-class Services without a GPU. |
| `service-gpu` | The `sandbox` set plus VFIO, with 64-bit MMIO windows sized for the device's BARs. Direct kernel boot, no firmware, no other classic device. Cold boot only: no snapshot restore, no live migration. | GPU Services of the `microvm` class ([07](07-gpu-and-model-serving-seam.md) §4.1). |
| `classic` | OVMF firmware, NVMe, virtio-blk/net/rng, framebuffer, i8042, virtio-input absolute pointer, UEFI variable service, TPM 2.0 CRB, VFIO, serial. | VMs. |

A machine built with the `sandbox` or `service-gpu` profile cannot instantiate a classic device, and a `sandbox` machine cannot instantiate VFIO: the device registry is keyed by profile and the check is a contract test.

A third driver backend, `baseline-v28`, wraps the unmodified fork binary. It exists only under the cargo feature `baseline-oracle`, is used to record reference behaviour and latency (§4, G1), and is forbidden in release artifacts by the release-feature check ([12](12-repo-layout-and-engineering.md) §8).

## 3. Step 0 — forward-port onto upstream v55

Procedure (owner: Track V lead; first task of M0/M1):

1. **Extract the delta.** Diff the fork against the upstream `v28.0` tag (https://github.com/cloud-hypervisor/cloud-hypervisor/releases/tag/v28.0). Produce `provenance/vmm-delta.tsv`: one row per hunk group with file, purpose, size, Tencent commit if identifiable.
2. **Classify every row.**

   | Class | Meaning | Expected examples | Action |
   |---|---|---|---|
   | A | Superseded upstream | CoW restore mapping, zero/unmapped page skipping, delta snapshot after CoW restore | Drop; prove parity with the G1 tests. |
   | B | Still needed, generic | Soft-dirty incremental snapshot, `pagemap_anon` fallback, pvpanic/ivshmem changes, startup-latency patches | Re-implement on v55 structures as small patches; propose upstream. |
   | C | Still needed, Atlas-specific | Snapshot-coordination port (`sys_ctrl`), JSON logging, API service glue | Carry as Atlas patches, or move behind `atlas-device-api`. |
   | D | Replaced by a different upstream mechanism | CPUID filtering → v55 CPU profiles | Adopt upstream; keep the fork's filter list as test input. |

3. **Port in dependency order**, each patch with its own test, and run the G1 gate after each.
4. **Pin and track.** `atlas-vmm` records the upstream tag and the CubeSandbox release it was compared against. A scheduled job diffs new upstream and CubeSandbox releases and opens a triage item. Upstream rebases are planned every second upstream release; security fixes are cherry-picked immediately.

Unknowns to close in the first two weeks: the size of in-file modifications in `vmm/src/memory_manager.rs`, `vm.rs` and `device_manager.rs`; whether v55's copy-on-write delta snapshot makes soft-dirty tracking unnecessary for the repeated-snapshot case (the fork's own comment says soft-dirty exists because the anonymous-page method "records every CoW-anonymous page ever touched since restore"); and whether upstream's experimental CPU profiles are stable enough to build templates against ([15](15-risks-and-open-questions.md) R-V1, R-V2).

## 4. Sandbox fast-restore path

Behaviour required of the engine (measured in G1 and in [04](04-sandboxes.md) §7):

| Requirement | Mechanism |
|---|---|
| Restore without copying guest memory | Template memory file mapped copy-on-write (`memory_restore_mode=copyonwrite`); pages shared through the host page cache across sandboxes from the same template. |
| Incremental snapshot proportional to pages written since the last snapshot | Each delta is overlaid on the **previous complete image of the same sandbox**, never on the template baseline; the chain rule is in [04](04-sandboxes.md) §5.2. Primary: soft-dirty bits (`/proc/self/clear_refs` + pagemap bit 55; kernel documentation: https://docs.kernel.org/admin-guide/mm/soft-dirty.html). Fallback 1: anonymous-page scan. Fallback 2: upstream CoW delta. The mode used is recorded on every checkpoint; a host without `CONFIG_MEM_SOFT_DIRTY` reports that in `Capabilities` and the fallback is visible, not silent. The appliance kernel enables it. |
| Disk clone without copying data | Raw files on XFS with reflink, cloned with `FICLONE`, which makes the destination share the source's extents copy-on-write (https://man7.org/linux/man-pages/man2/ioctl_ficlone.2.html), through cubecow ([05](05-storage.md) §2). The call copies no data but its cost grows with the file's extent count; clone time is measured per template and bounded by keeping baselines defragmented at build time. |
| Guest knows it was restored | Snapshot-coordination port: guest signals "ready to snapshot"; on restore the VMM raises "restored" so the guest agent can refresh identity ([04](04-sandboxes.md) §5.4). |
| No device state leaks between siblings | Per-clone regeneration of virtio-rng seed state, vsock CID, MAC, and VM generation ID; verified by the sibling-isolation test. |
| Start latency | Pre-spawned VMM process pool in idle scopes; pre-created TAP pool; pre-opened memory file descriptors. Pool sizes are derived from host capacity. |
| Cross-host restore | Template and checkpoint are tagged with CPU profile, VMM version and firmware/kernel build; the scheduler restores only on hosts with a matching compatibility class ([04](04-sandboxes.md) §6). |

## 5. Classic-VM devices

Each device below is a crate under `vmm-devices/`, has an executable contract (§7), and ships only after its gates.

### 5.1 NVMe controller (`atlas-dev-nvme`)

- **Why:** Windows installs from ISO and boots from the system disk with its inbox NVMe driver, so no driver injection is needed. Linux uses its in-kernel `nvme` driver.
- **Scope:** NVMe 1.4-level PCI controller: admin queue, up to 64 I/O queue pairs, MSI-X, namespaces backed by raw block (LVM-thin LV, RBD via `krbd`, file), read-only namespace for ISO, flush, dataset management (deallocate), write zeroes, AER for namespace change, volatile write cache reporting that matches the backend.
- **Basis:** adapted from OpenVMM's NVMe emulator (`vm/devices/storage/nvme`, MIT: https://github.com/microsoft/openvmm/tree/main/vm/devices/storage/nvme). OpenVMM's controller does not support save/restore — `type SavedState = SavedStateNotSupported` and `save` returns `SaveError::NotSupported` (https://raw.githubusercontent.com/microsoft/openvmm/main/vm/devices/storage/nvme/src/pci.rs). **Atlas builds save/restore**: quiesce queues, drain or journal in-flight commands, serialise controller registers, queue state, namespace attachments and pending AERs with a versioned schema.
- **Hard parts:** in-flight I/O at checkpoint (§5.9, G4), guest-controlled queue sizes and PRP lists (fuzz target), write-cache and flush semantics matching the backend, hot-add/remove of namespaces.
- **Unverified assumption, resolved in M0 before the contract is frozen:** that Windows Setup, booted from an ISO presented as a read-only NVMe namespace, can find its installation source again once WinPE is running. The inbox driver gives access to NVMe namespaces (https://learn.microsoft.com/en-us/windows-hardware/drivers/storage/stornvme-command-set-support), and edk2 parses El Torito on non-optical block devices but rejects block sizes above 2 KiB on that path (https://github.com/tianocore/edk2/blob/master/MdeModulePkg/Universal/Disk/PartitionDxe/ElTorito.c), so the namespace is presented with 512-byte blocks. Neither fact shows that WinPE treats such a namespace as install media; upstream's own Windows instructions prepare the image differently (https://github.com/cloud-hypervisor/cloud-hypervisor/blob/v55.0/docs/windows.md). The M0 spike runs a pinned, unmodified ISO through firmware boot, keyboard input, WinPE locating its image file, target selection, first reboot, media detach and cold boot, and records where enumeration fails if it does. It also proves that a second ISO (drivers) is readable by the same route.
- **Fallbacks if the spike fails**, in order: (1) add an AHCI controller with one ATAPI CD-ROM as an install-media-only device (`atlas-dev-ahci`; Windows has an inbox AHCI driver and documents installation from DVD media: https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/boot-and-install-windows?view=windows-11; the firmware build must then include the AHCI, ATAPI and El Torito boot drivers) — a sixth classic device with its own contract and gates, about two months on Track V; (2) host-side repackaging of the operator's ISO into a bootable installer disk image, without changing any file inside it. The choice is recorded as an ADR ([15](15-risks-and-open-questions.md) R-V11).

### 5.2 Framebuffer (`atlas-dev-fb`)

- **Interface:** a PCI display device with a linear framebuffer in BAR0 and a small MMIO register block for mode setting in BAR2, register-compatible with the "bochs dispi" interface at PCI ID `1234:1111` ("PCI Region 0: Framebuffer memory"; "PCI Region 2: MMIO bar, 4096 bytes"; "`0500 - 0515` bochs dispi interface registers": https://www.qemu.org/docs/master/specs/standard-vga.html). No legacy VGA ports, no VGA text mode, no VBE BIOS.
- **Why this interface:** stock OVMF's `QemuVideoDxe` already lists `0x1234/0x1111` as `QEMU_VIDEO_BOCHS_MMIO` for both `PCI_CLASS_DISPLAY_VGA` and `PCI_CLASS_DISPLAY_OTHER` (https://raw.githubusercontent.com/tianocore/edk2/master/OvmfPkg/QemuVideoDxe/Driver.c, BSD-2-Clause-Patent), so the firmware provides GOP without Atlas writing a UEFI driver; Linux has an in-kernel DRM driver for the same ID; Windows uses its basic display driver on the GOP framebuffer. The interface is a dozen registers, which keeps the contract and the attack surface small.
- **Implementation:** written by Atlas from the public register description (not from any GPL source). Framebuffer memory is a `memfd` shared read-only with `atlas-console`.
- **Hard parts:** guest-controlled geometry (width × height × bpp must be validated against the BAR size on every mode set); never exposing host memory beyond the framebuffer; zeroing on reset so no stale pixels cross a reboot or tenant boundary.

### 5.3 Console (`atlas-console`)

- **Design:** a separate process per VM. It maps the framebuffer `memfd`, receives dirty-rectangle hints over a `eventfd`/ring from the VMM, speaks RFB 3.8 on a **Unix socket only**, and injects input into the VMM over a second Unix socket (keyboard scancodes → i8042, absolute pointer → virtio-input).
- **Authentication:** there is no TCP listener. RFB runs inside a channel that the API has authenticated, authorized and audited. A native-VNC listener with VeNCrypt X.509 is a later, optional feature.

  | Aspect | Rule |
  |---|---|
  | Ticket | Issued by `POST /v1/vms/{id}/console`. Bound to the browser session ID, principal, project, VM UID, the VM's **placement epoch** and the access mode (`view` or `control`). 30 s to redeem. |
  | Redemption | Atomic and single-use across API replicas: the ticket is an etcd key deleted in the redeeming transaction (`If(version>0) Then(delete)`); a second redemption finds nothing. |
  | Transport | The ticket travels in the `Sec-WebSocket-Protocol` header, never in the URL, so it does not appear in the request line or browser history. The client offers two subprotocols — the real one (`atlas.console.v1`) and a carrier (`atlas.ticket.<base64url>`, which stays within the token characters a subprotocol name allows: https://www.rfc-editor.org/rfc/rfc6455#section-4.2.2); the server selects only the real one and never echoes the carrier. A header is not kept out of logs by being a header: `atlas-proxy` and the API redact `Sec-WebSocket-Protocol` from access logs and traces, and a test greps both for a known ticket. The upgrade is refused unless `Origin` is the console origin (WebSocket connections are not subject to the same-origin policy, so the server must check: https://www.rfc-editor.org/rfc/rfc6455#section-10.2) and the session cookie matches the ticket's session. |
  | Stream lifetime | The API re-evaluates authorization every 30 s and on any policy revision change, and closes the stream when the decision becomes deny, the session ends, the VM's placement epoch changes (migration: the client reconnects with a new ticket), or after 12 h. |
  | Data path | Console frames do not ride the agent control stream. The API opens a **separate** mTLS stream to the owning host's agent, which splices it to the Unix socket; it has its own flow control and a per-console bandwidth cap, so a busy console cannot delay control messages. |
  | Audit | Open, close, mode and closing reason are audit events; keystrokes and pixels are not recorded. |
- **Why out of process:** an RFB encoder parsing nothing from the guest but pixels still handles hostile client input; isolating it means a console bug is not a VMM bug. OpenVMM's VNC worker is a useful structural reference but offers only RFB security type `None` (`socket.write_all(&[rfb::SECURITY_TYPE_NONE])`: https://raw.githubusercontent.com/microsoft/openvmm/main/workers/vnc_worker/vnc/src/server.rs), so Atlas's transport and authentication are its own.
- **Browser client:** noVNC ("Licensed mainly under the MPL 2.0": https://github.com/novnc/noVNC), bundled unmodified.

### 5.4 Input (`atlas-dev-i8042`, `atlas-dev-inputabs`)

- Full i8042 controller with PS/2 keyboard and mouse (command set, scancode set 2 with translation, A20/reset lines, IRQ1/IRQ12), adapted from OpenVMM (`vm/devices/chipset/src/i8042`, MIT: https://github.com/microsoft/openvmm/tree/main/vm/devices/chipset/src/i8042). Needed because Windows Setup and the firmware setup UI expect a keyboard before any driver is installed.
- A virtio-input absolute pointer for guests that have the driver (pointer stays aligned with the browser cursor); PS/2 relative mouse as the universal fallback.

### 5.5 Secure Boot and UEFI variables (`atlas-dev-uefivars`)

- **Design:** variables are managed on the host, not by privileged guest code. This follows the published design in which "the UEFI variable management [moves] from privileged guest code … to the host" and the guest firmware is built with a paravirtual variable driver (`QEMU_PV_VARS`) instead of the SMM stack (https://www.qemu.org/docs/master/devel/uefi-vars.html; https://github.com/tianocore/edk2/blob/master/OvmfPkg/QEMU_PV_VARS.md). Atlas VMM therefore needs no SMM emulation.
- **Implementation:** Atlas implements the device side from the protocol as defined by the edk2 guest driver headers (BSD-2-Clause-Patent) and the UEFI specification. Authenticated-variable verification (PK/KEK/db/dbx, time-based authenticated writes) is implemented against the UEFI specification, with OpenVMM's host-side NVRAM services (`vm/devices/firmware/firmware_uefi`, `uefi_nvram_storage`, MIT: https://github.com/microsoft/openvmm/tree/main/vm/devices/firmware) as a permissively licensed reference. **No QEMU source is read for this.**
- **State:** the variable store is a per-VM object owned by the control plane, written atomically, included in checkpoints and migration. Secure Boot profiles (`microsoft-uefi-ca-2023`, `custom`, `disabled`) are templates of enrolled keys.
- **Firmware phases and locks.** The service distinguishes the phases the firmware signals (before and after `EndOfDxe`/`ReadyToBoot`, after `ExitBootServices`) and enforces variable-lock and boot-service-only access rules on the host side; requests that are illegal in the current phase are refused. Phase is reset only by a VM reset.
- **Anti-rollback.** A checksum and a version accept an authentic *older* store — including one from before a `dbx` revocation — so they are not enough. Each store carries a **monotonic security epoch** that increases on every authenticated write to `PK`, `KEK`, `db`, `dbx` or `dbt`. The control plane records the highest epoch ever committed for the VM in etcd (`stat/vm/…`, bound to the VM UID), and the VMM refuses to start with a store whose epoch is lower. The mark must survive a restore of the control plane itself, or restoring an old VM together with an old store would defeat it: every change is also written to the audit log and sealed in the VM's host-side state, and after a store restore the mark is rebuilt as the maximum of the three; a VM whose mark is known only from the restored store is held `blocked(security_epoch_unverified)` until an operator decides ([02](02-architecture.md) §7.2). The store also embeds the VM UID, so a store cannot be attached to another VM.
- **Restoring older state is a decision, not an accident.** Restoring a snapshot or backup whose store has a lower security epoch requires one of two explicit choices, both audited: *keep current security variables* (the default: the restored store's `PK`/`KEK`/`db`/`dbx` are replaced by the current ones; boot entries and other variables come from the snapshot), or *restore revoked state* (operator-only permission; the VM is flagged `secureBootRolledBack` until a newer `dbx` is applied). The same rule covers the TPM: see §5.9.
- **Gates** use real signed media and key sets: a boot loader signed under the 2011 and the 2023 Microsoft CAs, a `dbx` update that revokes a specific loader, then cold boot, snapshot rollback, migration and host crash during a variable write — each must leave the revocation in force (Microsoft's key-management guidance: https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/windows-secure-boot-key-creation-and-management-guidance?view=windows-11).
- **Firmware:** Atlas builds its own OVMF from edk2 with Secure Boot enabled, the paravirtual variable driver, `QemuVideoDxe`, NVMe and virtio drivers, and the TPM2 stack. Whether to base this on the Cloud Hypervisor edk2 platform or on `OvmfPkgX64` is an M0 spike ([15](15-risks-and-open-questions.md) R-V4).

### 5.6 vTPM

- Upstream CRB front end with swtpm (https://github.com/stefanberger/swtpm) per VM, under Atlas's AppArmor profile.
- Added by Atlas: TPM state as a control-plane-owned object (encrypted at rest under the tenant key); state included in the checkpoint manifest (§5.9); migration via swtpm's state export/import with the VM paused; a rule that a TPM state blob is never attached to two running VMs (enforced by placement epoch).
- If swtpm exits, the VM is paused; it resumes only when swtpm is restarted on the same state. A VM never runs without its TPM.

### 5.7 CPU model and migration

- Templates and VMs are created against a named CPU profile (v55 mechanism). The cluster computes the usable profile set from host inventory. A VM pinned to `host` passthrough is marked non-migratable in its status.
- Migration protocol: upstream pre-copy between the two hosts, with Atlas adding the device states above and the ownership handoff of §5.9. Upstream's migration interface also works without TLS (https://github.com/cloud-hypervisor/cloud-hypervisor/blob/v55.0/docs/live_migration.md); `atlas-vmm-driver` always supplies per-migration mTLS credentials and refuses to start a migration without them (contract test).

### 5.8 VFIO GPU

- Upstream VFIO with Atlas work on: large 64-bit BAR placement and guest address-space sizing, device reset before and after assignment (bus reset / FLR and verification that the device is clean), NUMA-aware vCPU and memory placement, ROM handling, IOMMU-group integrity checks, hugepage-backed pinned memory. Details and the allocation API: [07](07-gpu-and-model-serving-seam.md).
- VFIO machines are excluded from on-demand restore and from live migration (upstream: on-demand restore "VFIO devices are not supported"; postcopy "is not supported with" VFIO: https://raw.githubusercontent.com/cloud-hypervisor/cloud-hypervisor/main/docs/snapshot_restore.md, https://raw.githubusercontent.com/cloud-hypervisor/cloud-hypervisor/main/docs/live_migration.md).

### 5.9 Checkpoint manifest and ownership handoff

A VM's durable state is several objects on different backends: one or more disks, guest RAM and device state, the UEFI variable store, the TPM state. A checkpoint is valid only as a set.

**Quiesce order** (`VmmDriver::pause` for checkpoint, and the stop-and-copy phase of migration):

1. Stop vCPUs.
2. For each NVMe controller: stop fetching from submission queues; wait for every command already handed to the backend to complete (bounded, default 5 s; on timeout the checkpoint fails and the VM resumes); post completions to the completion queues **in guest memory** and latch interrupt state, but deliver nothing. A command is therefore either not yet fetched (it is still in the guest's submission queue and will be fetched after restore) or completed with its completion recorded in saved state. No backend write is ever issued twice, and no completion is lost. The same rule applies to virtio-blk.
3. Flush each backend (`fsync`/`BLKFLSBUF`/RBD flush) so that completed writes are durable before any disk snapshot is taken.
4. Stop swtpm's command processing and export its permanent and volatile state.
5. Take disk snapshots (all disks of the VM, backend-atomic per disk; the vCPUs are stopped, so the set is consistent).
6. Serialize RAM and device state (including the UEFI store and its security epoch).
7. Publish the **manifest** atomically (write, fsync, rename; then record its digest in etcd).

**Manifest** (`checkpoint.json`, signed with the cluster's checkpoint key):

| Field | Purpose |
|---|---|
| `vmUid`, `ownerEpoch`, `createdAtRevision` | Binds the set to one VM and the placement epoch that produced it. |
| `disks[]: {volumeUid, snapshotId, backend, digest?}` | Exact disk snapshots. |
| `memory`, `deviceState: {path, digest, savedStateVersions{device → n}}` | RAM and per-device saved-state versions. |
| `uefi: {digest, securityEpoch}` · `tpm: {digest, wrappedKeyRef}` | Firmware and TPM state. |
| `machine: {cpuProfileId + contents digest, vmmVersion, firmwareBuild, deviceSet}` | What can restore it. |
| `encryption: {keyRefs[]}` | Key references (never key material). |

A restore opens nothing until every referenced object exists and matches its digest. A checkpoint with a missing member is unusable and is reported as such. Restoring an old checkpoint **while the original VM still exists** always creates a new VM (new UID, new TPM endorsement hierarchy seed unless the operator explicitly chooses "replace", which destroys the original first); two VMs never share one TPM state or one disk lineage as writers.

**Migration ownership states.** The decision authority is the ownership CAS in etcd ([02](02-architecture.md) §4.4); the hosts never decide between themselves.

| State | Source | Destination | Recovery if interrupted here |
|---|---|---|---|
| `prepared` | running | receiving RAM, paused | Abort: destroy destination. Source keeps running. |
| `source-paused` | vCPUs stopped, devices quiesced | has full state, paused | Abort: resume source. |
| `source-released` | storage and TPM released, release journaled and acknowledged | acquires storage (promote / lock) and opens backends, still paused | Either side may be given ownership; neither runs until the controller decides. If the destination cannot acquire storage (its replica is not up to date, the lock is refused), the controller records an abort, the destination releases, and the source re-acquires and resumes — the VM was paused throughout, so this costs downtime only. |
| `ownership-committed` | (epoch N is dead) must destroy | may start | Controller starts destination; retried idempotently. |
| `destination-running` | destroyed | running | Done. |

The source's release is one key, `release/<uid>/<N>`, naming this operation, the source, the target and the attachment revision. Commit consumes it and abort deletes it, in transactions that compare the same placement revision, so exactly one of the two can happen and a release left over from an aborted attempt can never authorize a later one ([02](02-architecture.md) §4.4). The destination starts vCPUs **only** after it has seen the committed epoch N + 1; the source re-acquires storage and resumes **only** after it has seen the abort. If the controller cannot reach a host whose state it needs, the VM stays paused on both sides and the Operation is `blocked` — downtime, never two owners. The invariant is **at most one active owner at all times**; "exactly one resumes" is an eventual property that holds once the store has quorum and both hosts have answered or the silent one has been fenced.

### 5.10 Machine contract for classic guests

Device registers are not the whole interface a guest sees. The `classic` profile has one published machine contract, versioned with the firmware build, and G3 tests it as a whole:

| Area | Contract content |
|---|---|
| Firmware | The edk2 platform chosen by the M0 spike (R-V4), its exact driver list (the display driver must be in the build — the upstream Cloud Hypervisor platform has its own driver selection: https://github.com/tianocore/edk2/blob/master/OvmfPkg/CloudHv/CloudHvX64.dsc), Secure Boot and TPM2 configuration. |
| PCI | Root bridge, 32- and 64-bit MMIO windows (sized for VFIO BARs), fixed device/function assignment per device class, interrupt routing (MSI-X preferred; legacy INTx routing table for devices that need it), hot-plug slots. |
| Display | PCI class, attributes and BAR geometry that the firmware driver's start routine accepts (the ID match alone is not sufficient: https://github.com/tianocore/edk2/blob/master/OvmfPkg/QemuVideoDxe/Driver.c); the mode, stride and pixel format handed over at `ExitBootServices`; Windows then uses its basic display driver on that framebuffer (https://learn.microsoft.com/en-us/windows-hardware/drivers/display/microsoft-basic-display-driver). |
| ACPI | DSDT/FADT/MADT/MCFG/HPET-or-not/TPM2 tables; the i8042 keyboard and mouse as ACPI devices with their PNP IDs and IRQ 1 / IRQ 12; power button; CPU and memory hot-plug objects if offered. |
| Interrupts and time | LAPIC/x2APIC and IOAPIC model, timer sources presented to the guest, TSC behaviour across pause, snapshot and migration (frequency recorded in the checkpoint; migration only between hosts that can present the same frequency or scale it), RTC and time continuity after resume. |
| Hyper-V enlightenments | The exact set enabled for Windows guests (upstream exposes them through its `kvm_hyperv` CPU option) is part of the CPU profile and therefore of the compatibility class. |
| TPM | TPM 2.0 CRB at the standard address, TPM2 ACPI table, and a TCG event log produced by the firmware so that measured boot and BitLocker work. |

**Named test media for G3** (exact builds are pinned in `compat/guest-media.lock`): Windows Server 2025 Standard, both *Desktop Experience* and *Server Core* installation options; Windows 11 Enterprise (current release) with Secure Boot and TPM; Ubuntu LTS, Debian stable, one RHEL-family release. Windows editions whose first-run experience requires a network connection before a driver can be installed are listed as **not yet supported** until the load-driver-during-Setup path from second media is in the gate. After installation the gate checks, inside the guest, that every Atlas device is enumerated without error and that keyboard and pointer input work.

## 6. Licensing and provenance

| Source | Licence | Rule |
|---|---|---|
| Cloud Hypervisor, rust-vmm crates | Apache-2.0 / BSD-3-Clause | Fork and modify; keep notices. |
| CubeSandbox components (other than eBPF) | Apache-2.0 (repo `LICENSE`) | Use as attributed upstream; keep notices. |
| CubeSandbox eBPF programs | **Inconsistent at the inspected revision.** The three production TC programs (`mvmtap.bpf.c`, `nodenic.bpf.c`, `localgw.bpf.c`) begin with `SPDX-License-Identifier: GPL-2.0` while declaring `"Dual BSD/GPL"` in their `license` section; other files in the directory carry `(GPL-2.0-only OR BSD-2-Clause)`. The section string governs which kernel helpers a program may call (https://www.kernel.org/doc/html/latest/bpf/bpf_licensing.html); it does not settle the source notice. | Treated as **GPL-2.0** until upstream clarifies or counsel rules. BPF objects are built from the pinned source with notices preserved, loaded into the kernel as separate programs, and never linked into Atlas's Apache-licensed binaries; the loader crate contains no code derived from them. Atlas patches to these files are published under the same licence as the file. An inventory of every file and included header at the pin, with its notice, is an M0 deliverable, and an upstream issue asks for clarification. |
| OpenVMM | MIT (https://raw.githubusercontent.com/microsoft/openvmm/main/LICENSE) | May be adapted; each adapted file keeps the MIT notice and records the upstream path and commit. |
| edk2 | BSD-2-Clause-Patent | Build and modify firmware; ship with notices. |
| **QEMU** | **GPL-2.0** (https://www.qemu.org/docs/master/about/license.html) | **Never copied, never translated, never given to a model as input.** Used only as a running black box (differential oracle) and as documentation of observable behaviour, restated in our own words. QEMU binaries are never shipped. |
| Linux kernel sources | GPL-2.0 | Same rule as QEMU for device-model code. Kernel UAPI headers are used through the normal syscall-interface exception. |
| Specifications (NVMe, UEFI, TCG, PCI, RFB) | Published standards | Primary authority for every contract. |

Apache-2.0 code cannot be combined with GPL-2.0-only code in one work — the Apache Software Foundation and the FSF both treat the licences as incompatible in that direction (https://www.apache.org/licenses/GPL-compatibility.html) — which is why the QEMU rule is absolute rather than "prefer not to".

**AI-specific rule.** A model-produced rewrite of a copyleft work is legally unsettled: in March 2026 the `chardet` maintainers released an LLM-assisted rewrite and relicensed it from LGPL to MIT; the original author disputed the right to do so, and commentators noted the model had likely been trained on the original (https://lwn.net/Articles/1061534/, https://www.theregister.com/2026/03/06/ai_kills_software_licensing/). Atlas does not rely on any outcome of that question:

1. Agent task inputs for device work may contain: specifications, Apache/BSD/MIT sources, our contracts, oracle traces (register-level inputs and outputs), and behaviour notes written by a person or an agent that has not been given QEMU source. They may not contain GPL source. The orchestrator enforces this with an allowlist of input roots; the brief template has no free-form "reference code" field.
2. Every merged change to `vmm-devices/` and `atlas-vmm` appends a row to the **provenance ledger** (`provenance/ledger.jsonl`): commit, files, model and role, the input roots granted, upstream sources adapted (path, commit, licence), and reviewer.
3. CI runs a **similarity scan** of Atlas device sources against a pinned QEMU tree (token-winnowing fingerprints and identifier overlap). The scanner runs in an isolated job that outputs only scores and file pairs; any match above threshold blocks the merge and goes to a human.
4. Counsel signs off this source policy **before the first task that adapts third-party source** — that is, before any adapted file lands in `vmm-devices/` and before any patch to the eBPF programs — and again if the policy changes ([13](13-ai-development-process.md) §7). Work that adapts nothing (contracts, the harness, the forward-port of Apache-licensed code, the framebuffer written from its register description) may proceed earlier. The gate tooling enforces the trigger: a ledger row of type `adapted` cannot merge while `provenance/policy-signoff.json` is absent.

## 7. Method: contracts and a differential oracle

Tests and an oracle come first; prose specifications are secondary. The order is: write the contract → generate operation sequences → run them against three implementations → resolve disagreements against the standard → only then tune the implementation.

### 7.1 One executable contract per device

A contract is a Rust crate `contracts/<device>` containing:

| Part | Content |
|---|---|
| Identity | Specification and revision implemented; capability bits; PCI/ACPI identity. |
| Model | A small, obviously-correct reference state machine (no performance concerns, no `unsafe`). |
| Operations | A typed operation alphabet: register reads/writes, DMA buffer contents, interrupts observed, time steps, resets, backend events (I/O completion, error injection). |
| Allowed outcomes | For each operation in each state: the set of permitted observable results. Where the standard allows several behaviours, the set has several members. |
| Reset rules | What every reset kind must clear. |
| Saved state | Versioned schema; invariants a restored state must satisfy; `save ∘ restore` identity property. |
| Negative space | Inputs that must be rejected without side effects (guest-controlled lengths and indices out of range, re-entrant MMIO from a DMA callback, malformed saved state). |

Contracts are written by the spec role and are protected paths: an implementer cannot edit them ([13](13-ai-development-process.md) §3).

### 7.2 Three-way replay

`tools/replay` runs the same operation sequence against:

1. the contract model,
2. the Atlas device crate (in-process through `atlas-dev-host`),
3. a pinned QEMU build driven through QTest — "a device emulation testing framework" with a line-based protocol (`readl`, `writel`, `inb`, `clock_step`: https://www.qemu.org/docs/master/devel/testing/qtest.html) — for devices QEMU also implements (NVMe, the display register block, i8042, the UEFI variable device).

Sequences come from hand-written scenarios, property-based generators, recorded guest traces (firmware boot, Windows Setup, Linux boot), and fuzzer corpora. A disagreement is triaged as: Atlas bug, contract bug, QEMU quirk (recorded as an allowed divergence with the spec clause that justifies it), or **disputed** — which goes to a human with the spec text.

### 7.3 System-level isolation: one Atlas device in an otherwise-QEMU machine

To let many agents work in parallel on different devices, failures must be attributable to one device. The same idea made a parallel agent team productive on a C compiler: compile most files with a known-good compiler and only a subset with the one under test, so each failure points at a small area (https://www.anthropic.com/engineering/building-c-compiler).

- For PCI devices (NVMe, framebuffer): `atlas-dev-host` serves the device over `vfio-user`, and QEMU attaches it with its built-in client — "QEMU includes a `vfio-user` client", `--device '{"driver": "vfio-user-pci","socket": {…}}'` (https://www.qemu.org/docs/master/system/devices/vfio-user.html). The client arrived in **QEMU 10.1** (https://qemu.readthedocs.io/en/stable-10.1/system/devices/vfio-user.html), whose documentation describes an out-of-process NVMe server as the use case; the oracle build is pinned at or above that release. A full guest (firmware, Windows Setup, Linux) then runs on a machine where everything except the device under test is QEMU's.
- What this harness does **not** show: saved-state behaviour, Atlas's own firmware and ACPI wiring (§5.10), or anything about the framebuffer's display and input path, which needs its own observation (frame hashes and injected input checked through `atlas-console`). G0 proves the harness itself by exercising BAR access, DMA, MSI-X and reset on a candidate device.
- For non-PCI devices (i8042, UEFI variables): register-level replay (§7.2) plus full-system runs on Atlas VMM with all other new devices disabled or replaced by already-certified ones.

QEMU runs only in CI and the lab, as an unmodified binary.

### 7.4 Token-saving infrastructure (built in M0)

| Tool | Purpose |
|---|---|
| `tools/trace-diff` | Compares two operation/response traces and prints **only the first divergence** with N lines of context and the contract clause involved. |
| `tools/bisect` | Given a failing sequence, shrinks it (delta debugging) and bisects the patch series. Output is a minimal reproducer file. |
| Structured logs | Every device logs operation index, register, value, state transition as JSON lines; log level per device at runtime. |
| Snapshot-before-failure | Long scenarios (Windows Setup) checkpoint every N seconds; a failure is retried from the last checkpoint, not from boot. |
| Small files | Device crates follow the 1,000-line Rust limit; one concern per file, so an agent loads only what it needs. |
| Failure cards | Triage stage 1 emits a fixed-format card (symptom, first divergence, minimal reproducer path, suspected clause) that later stages read instead of raw logs. |

### 7.5 Fuzz targets drawn from known VMM failure classes

Each device has `cargo-fuzz` targets (https://github.com/rust-fuzz/cargo-fuzz) for stateful operation sequences, with the contract model as the oracle. Standing targets:

| Class | What the fuzzer drives |
|---|---|
| Guest-controlled lengths and indices | Queue sizes, PRP/SGL lists, framebuffer geometry, variable names and sizes. |
| MMIO/DMA re-entrancy | A DMA buffer that overlaps the device's own MMIO region; a completion that triggers another access. |
| Untrusted saved state | Arbitrary bytes into `restore()` — must reject or produce a state satisfying the invariants, never panic or index out of bounds. |
| Host-memory disclosure | Reads beyond initialised framebuffer or buffer regions must return zeros, never stale host data. |
| Stale state across reset or tenants | After any reset, no register, queue, buffer or pixel from before is observable. |

## 8. Certification gates

A gate is passed when its checks are green on the lab hardware and the evidence is attached to the gate record in `docs/gates/`. Classic VMs are not available to any tenant before G3, and not to untrusted tenants before G5.

| Gate | Scope | Exit criteria |
|---|---|---|
| **G0 — Harness** | M0 | Replay, trace-diff, bisect, similarity scan and provenance ledger run in CI; **each tool is shown to detect seeded defects** (ten planted device bugs: replay must flag all ten, trace-diff must name the first divergent operation, bisect must reduce each to a reproducer of ≤ 20 operations); the `vfio-user` harness exercises BAR access, DMA, MSI-X and reset on a toy device under the pinned QEMU; the `baseline-v28` driver records reference traces and latency; lab hosts provisioned. |
| **G1 — Forward-port baseline** | Sandbox engine | (a) Restored guest memory is byte-identical to the checkpoint for 1,000 restores across 3 templates — hashed **while the restored VM is still frozen**, before identity refresh and clock update; (b) restored disk equals source; (c) two siblings from one checkpoint cannot observe each other's writes (memory and disk), and have distinct kernel entropy, MAC, CID; (d) successive incremental checkpoints with disjoint writes, zeroed pages, discards and an interrupted commit each restore to exactly the last committed state ([04](04-sandboxes.md) §5.2); (e) with soft-dirty disabled the fallback path produces a correct checkpoint and reports its mode; (f) restore latency and idle memory per sandbox are within 10 % of the `baseline-v28` driver on the same host and day; (g) delta ledger complete — every row classified and closed. |
| **G2 — Device contracts** | Each classic device | Contract exists and is reviewed. Its model has a **finite, enumerated** state and transition inventory (the abstraction is part of the contract; unbounded quantities such as queue contents are abstracted to classes), and the generator covers 100 % of those transitions, including every reset and every error-injection edge. Three-way replay agrees on the full scenario corpus with every allowed divergence justified by a spec clause. A **mutation check** passes: of ≥ 30 seeded defects per device written by the tester role, the suite detects ≥ 95 %, and each miss is explained or closed. Fuzzers run ≥ 200 CPU-hours per device with zero open crashes and edge coverage reported. Saved-state round-trip property holds. |
| **G3 — Installer path** | Classic profile | From the browser console only, on the named media of §5.10: the stock ISO installs to NVMe with no injected storage or display drivers, media is detached, the VM cold-boots to a logged-in desktop or shell, every Atlas device enumerates without error, input works. 20 unattended passes per medium, **varied** across the matrix {1, 4, 16 vCPUs} × {4, 16 GiB} × {two host CPU generations} × {with and without a second data disk}, not 20 identical runs. Windows 11 runs with Secure Boot and TPM 2.0 (the Windows 11 minimums: "UEFI, Secure Boot capable", "TPM version 2.0": https://learn.microsoft.com/windows/whats-new/windows-11-requirements). |
| **G4 — Persistence and migration** | Classic profile | The checkpoint manifest of §5.9 restores all-or-nothing, including multi-disk VMs, a pending flush, and a source crash immediately after a completion was recorded. Signed bootloader accepted; image revoked through `dbx` rejected, and the revocation survives cold boot, snapshot rollback, migration and a host crash during the variable write (§5.5). BitLocker-protected Windows unlocks from the TPM after migration without recovery key. 1,000 live migrations under I/O and memory load with zero guest-visible corruption (checksummed workload). Fault injection at **every state boundary** of the §5.9 table and every protocol message (≥ 50 injections each, including loss of the final acknowledgement and loss of the store's quorum mid-handoff): **at most one active owner at every instant**, verified by independent observers (vCPU-run attestations from both hosts' VMM logs, the storage-side client log, an external network observer); and once quorum and both hosts — or fencing evidence — are available, exactly one VM runs and no acknowledged guest write is lost. |
| **G5 — Hostile tenancy** | Whole VMM | kvm-unit-tests pass list recorded and stable (https://gitlab.com/kvm-unit-tests/kvm-unit-tests); a **versioned HLK playlist** for the device classes Atlas emulates (storage controller, keyboard/pointer, display fallback, TPM, system fundamentals subset), with required results and explicit, justified exclusions recorded in `docs/gates/hlk-playlist.md`, run in-guest with results archived (https://learn.microsoft.com/windows-hardware/test/hlk/); fuzzers ≥ 2,000 CPU-hours per device with no new crash in the last 500 and coverage reported per device; isolation suite (cross-tenant memory, disk, framebuffer, network, timing-channel smoke) green; external security review complete with no open high-severity finding; rollback of a VMM release rehearsed on the lab cluster; 30-day soak with mixed workloads and no unexplained VMM exit. |

**Evidence invalidation.** A change to a device crate or to shared VMM code after evidence was recorded invalidates: that device's replay and mutation results (re-run, minutes), the "last 500 clean hours" of that device's fuzzing (not its cumulative total), and the soak only if the change is in the sandbox or shared path. Each gate record lists the commit it was measured at and the commits it remains valid for under this rule.

**Where the fuzzing hours come from.** Device fuzzers drive the device crates in-process through `atlas-dev-host`; they need CPU, not KVM or bare metal. Six campaigns at 2,000 CPU-hours (five classic devices plus the sandbox profile) are 12,000 CPU-hours — 62 days on the 8-core build machine if it did nothing else, which it cannot. The campaigns therefore run on dedicated fuzz capacity (owned or rented; 64 cores complete them in about 8 days of machine time, spread across M3–M4), never on the build machine and never on lab hosts that are running timing-sensitive gates ([14](14-milestones.md) §5).

Notes on G5: Microsoft's HLK documentation states that test systems are "not supported in a virtual PC or any third-party Hypervisor environment" for certification of physical devices (https://learn.microsoft.com/windows-hardware/test/hlk/getstarted/windows-hlk-prerequisites); official validation of a hypervisor is a separate programme (SVVP, referenced in https://techcommunity.microsoft.com/blog/windowshardwarecertification/hlk-feb-refresh-release-for-windows-11-version-24h2-and-windows-server-2025/4382661). Atlas uses HLK test content as an engineering gate. Seeking SVVP validation is a business decision outside this plan ([15](15-risks-and-open-questions.md) Q-7).

## 9. Honest timeline for the VMM track

| Stage | Meaning | Estimate | What bounds it |
|---|---|---|---|
| Prototype | Sandboxes restore on the forward-ported engine; Windows Server installs once through the console on lab hardware. | Weeks (6–10 from lab availability). | Coding and the forward-port unknowns. |
| Controlled pilot | G1–G3 passed, G4 partly; trusted tenants on the published hardware matrix. | Months (6–9 from start). | Installer-matrix wall-clock, migration bring-up. |
| Hostile-tenant production | G5 passed. | 13–18 months from start for VMs, on a narrow published hardware matrix (the brief's range is 9–18; the milestone arithmetic in [14](14-milestones.md) puts M4 at 10–14 months and requires at least three more). Sandbox-only readiness (gate GS) comes earlier. **Conditional** on the capacity assumptions in [14](14-milestones.md) §5 (dedicated fuzz capacity, lab weeks, human review hours); re-estimated at the end of M0 from measured throughput. | **Wall-clock testing**: HLK runs, 2,000 CPU-hour fuzzing per device, 30-day soak, external review scheduling and re-test. More agents do not shorten these. |

GPU live migration is a separate release decision and is not on this timeline.

## 10. Lab

| Need | Minimum | Used for |
|---|---|---|
| Bare-metal x86_64 KVM hosts | 2 (3 for Ceph and HA work in M4), same CPU family, with BMC (Redfish), ≥ 2 NVMe each, 10/25 GbE | Performance baselines, migration, fencing, soak. |
| A host from a second CPU generation or vendor | 1, from M3 | CPU-profile and cross-host restore testing. |
| Datacenter GPU | ≥ 1 | VFIO gates, the model-serving seam. |
| Licensed Windows media | Windows Server 2025, Windows 11 | G3–G5. Evaluation media are not used for archived gate evidence. |
| HLK controller | 1 Windows Server VM or host | G5. |
| Witness-class small machine | 1 | 2-node HA testing. |
| Fuzz capacity | ≈ 64 x86_64 cores, owned or rented, from M3; no KVM needed | Device and parser fuzzing campaigns (§8). |
| External observers | 1 small machine on the overlay/provider networks and storage network | Independent evidence for the fencing and migration invariants. |

The development machine is a nested KVM guest and the x86_64 build machine may expose `/dev/kvm`; both are valid for **correctness** runs (replay, fuzzing, functional sandbox tests) and invalid for latency, density, migration, HA and Windows certification evidence. Gate evidence is accepted only from the bare-metal lab ([14](14-milestones.md) M0).
