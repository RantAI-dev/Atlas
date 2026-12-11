# 11 — Appliance, install and upgrade

Atlas ships as an operating-system image, not as packages to install on someone else's distribution. That is what makes the kernel configuration, the out-of-tree module, the confinement profiles and the upgrade path testable.

## 1. Host image

| Aspect | Decision |
|---|---|
| Base | Debian stable, built with **mkosi** (https://github.com/systemd/mkosi) from a pinned package snapshot, reproducibly. |
| Layout | GPT: EFI system partition · `usr-A` / `usr-B` (read-only, dm-verity, signed) · `root` (small, encrypted, mostly state symlinks) · `var` (state: etcd, agent journal, logs) · remaining space left unpartitioned for LVM (workload storage). Partitions are created and grown at first boot by systemd-repart. |
| Boot | Unified kernel images (kernel + initrd + command line, signed) loaded by systemd-boot; Secure Boot with Atlas's own key enrolled (or signed for a shim, decided in M0); measured boot into the TPM. |
| Kernel | Atlas-built from the Debian kernel source with a fixed configuration: KVM, `CONFIG_MEM_SOFT_DIRTY`, userfaultfd, XFS with reflink, eBPF/BTF, IOMMU and VFIO, dm-thin, io_uring; plus the out-of-tree DRBD 9 module built and signed against the same kernel. |
| Userspace | systemd, networkd, the Atlas binaries, etcd, OVS/OVN, swtpm, nfs utilities, VersityGW, LVM, DRBD utilities, Ceph packages (present but inactive until used), firmware blobs, guest kernels and the built-in sandbox template. No package manager at runtime; no compiler; no container engine except the OCI runtime used by `host`-class Services. |
| Confinement | AppArmor profiles for every helper daemon shipped and **enforcing**; tested in CI by running each feature with enforcement on. A profile that blocks a feature is a release blocker, not a reason to switch to complain mode. |
| Access | SSH is off by default; a local console and the web UI are the management surfaces. SSH can be enabled per node with key-only auth for a bounded time, audited. There is no default password anywhere. |
| Profiles | One image, three roles chosen at install: `node` (control + compute, the default), `compute` (no control-plane roles), `witness` (etcd voter, DRBD diskless tiebreaker and OVN database member; no API, no workloads, no tenant secrets). The process, port, disk and credential inventory per profile is in [02](02-architecture.md) §9.5. |
| Architecture | x86_64. The build is arranged so an aarch64 image can be added later without restructuring. |

## 2. Install

Boot the installer image (USB, virtual media, or PXE). It serves the same web UI flow on the management NIC (and a text-console fallback).

**Who may drive the installer.** Before the first administrator exists, anyone who can reach the installer's address could assign disks. A confirmation screen does not authenticate anyone, so the remote flow is **paired out of band**:

- The installer shows, only on the machine's own console (physical screen, serial, or the BMC's virtual console), its address, the SHA-256 fingerprint of its ephemeral TLS certificate, and an 8-word pairing code valid for 15 minutes and for one browser session.
- The web UI is unusable until the pairing code is entered; the browser shows the certificate fingerprint for comparison. Five wrong codes regenerate the code and the certificate.
- Everything can be done on the text console instead. An unattended install needs no pairing because its answer file is signed.
- After pairing, the session is bound to that browser; the installer accepts no second session.

| Step | What happens |
|---|---|
| **Preflight** | CPU virtualization extensions and `/dev/kvm`; IOMMU enabled and IOMMU groups (GPU isolation shown per device); memory; NICs with link speed, carrier, LLDP neighbours; disks with model, size, rotational/NVMe, SMART health, existing signatures; BMC presence and Redfish reachability; clock; firmware Secure Boot and TPM state. Each check is pass / warn / fail with the consequence in one sentence. |
| **Disk assignment preview** | A proposed role per disk (`system`, `vm-data`, `sandbox-data`, `object-file-data`, `ceph-osd`, `unused`) with resulting capacities. Disks are identified by WWN or serial as well as by name and size, and the preview shows both, so the disk confirmed is the disk written even if device names change. Disks with existing data are never selected by default and are labelled with what was found on them. Nothing is written until the operator confirms the preview. The confirmed assignment becomes the signed **host manifest** that bounds what the privileged executor may ever format or hand to a storage daemon ([02](02-architecture.md) §8.3). |
| **Network preview** | Proposed NIC roles, addresses (DHCP or static), VLANs, MTU test results across the cluster network. |
| **Mode** | *Create a new cluster* or *Join an existing cluster* (paste a single-use enrollment token or scan it). |
| **Identity** | New cluster: cluster name, domain, local administrator, recovery codes; the **recovery kit** (CA and root-key backup, encrypted to a passphrase) must be downloaded or written to removable media before install proceeds. |
| **Apply** | Write the image, create partitions, initialise LVM and filesystems, bootstrap etcd (single voter) and the control plane or enroll with the existing one, reboot into the installed system. |
| **First run** | The console's setup flow ([10](10-ui.md) §4). |

An unattended install takes the same choices from a signed answer file. The installer never downgrades a choice silently: if a requested role cannot be satisfied (for example no IOMMU for GPU passthrough), it stops and says so.

## 3. Air-gapped operation

- The **offline bundle** is one signed archive per release: host image (install and update artefacts), guest kernels, the built-in sandbox templates' rootfs, firmware builds, documentation and runbooks, and a manifest of digests.
- Nothing in normal operation needs the internet. Features that reach out (ACME, OIDC, registry pulls for template builds, external backup targets) are optional and say what they need.
- A local OCI registry mirror for template images is a documented `Service`, not a hidden requirement.
- Time: an internal NTP source is required and checked in preflight.

## 4. Updates

| Aspect | Design |
|---|---|
| Mechanism | **systemd-sysupdate** writes the new `usr` image and unified kernel image into the inactive slot — "multiple parallel installed versions … in an A/B … style" (https://www.freedesktop.org/software/systemd/man/devel/systemd-sysupdate.html) — from the cluster's own update store (populated from the internet or from an offline bundle). |
| Trust | Update manifests are signed with offline release keys; the image verifies signatures before writing and dm-verity verifies every block at runtime. Downgrade below a signed minimum version is refused. |
| Boot health | The new entry boots with a try counter (systemd-boot automatic boot assessment: https://systemd.io/AUTOMATIC_BOOT_ASSESSMENT/). The boot is marked good only after an Atlas health unit confirms the **local** criteria for the node's profile (below). |
| Health deadline | Boot assessment counts *boot attempts*; a machine that boots and then stays up without ever passing the health check would otherwise sit unblessed forever. The health unit therefore has a deadline (default 10 min after boot): if the **local** criteria are not met by then it **reboots the node** (a hardware watchdog covers a hung userspace), which consumes a try; when tries are exhausted the boot loader selects the previous slot. A node that fails in both slots — including the case where the previously blessed slot no longer boots — stops at a rescue target with networking for the management interface and the text console, and the cluster shows it as `needs-rescue`. The gate exercises both: a broken new slot, and a broken new slot **with** a broken previous slot. |
| Local versus cluster health | The criteria are things the node can establish about **itself**: Atlas units started; the VMM, eBPF objects and kernel modules load; AppArmor reports no denial for Atlas units; local storage activates; Reaching the control plane is a **separate** criterion, because the node cannot tell a slot that broke its networking from an outage elsewhere. If the local criteria pass but no control-plane endpoint is reachable, the slot is neither blessed nor failed and no try is consumed. After 30 min in that state the node runs one comparison: it boots the previous slot once. If the previous slot reaches the control plane, the new slot is at fault and is marked bad; if it cannot either, the outage is external, the node returns to the new slot and waits unblessed without rebooting again. A cluster-wide outage therefore never fails a slot and never causes a reboot loop. | 
| Kernel modules and both slots | Each slot's unified kernel image and its out-of-tree modules (DRBD) are built together. The kernel enforces module signatures (`module.sig_enforce=1`: https://docs.kernel.org/admin-guide/module-signing.html), but a signing key shared across releases would let one slot's module load into the other's kernel as far as the signature goes. Each kernel build therefore generates its own module-signing key, embeds only the public half, signs that build's modules and discards the private half, and carries a unique kernel release string; a module from another slot is rejected by signature as well as by version. The unified kernel image itself is signed with the release key for Secure Boot, and that key's rotation ships in an image trusted by the old key for one release. The gate boots both slots and loads DRBD in each, including after a rollback. |
| Atomicity of the slot pair | The `usr` image and its UKI are installed as one sysupdate transfer set with matching versions; the UKI is written last and is what makes the slot bootable. Power loss before that leaves the old slot as the only boot entry; power loss after leaves a complete new slot. Tested by cutting power between the two writes. |
| State compatibility | The `var` partition is shared between slots. Any on-disk state change is made backward-readable for one minor version so a rollback finds usable state; this is tested (§6). |
| Control | Hosts never update themselves on a timer. The `upgrade` reconciler stages and activates updates as part of a cluster Operation (§5). A single node can be updated the same way with one click. |

## 5. Cluster upgrade

One Operation, visible end to end, pausable between nodes.

**What a slot rollback can and cannot undo.** Booting the previous slot restores the previous *software*. It does not restore shared on-disk formats that other components have already moved forward: the etcd data and Atlas's stored-object schema, Ceph's on-disk and map formats, DRBD metadata, OVN database schemas, swtpm state. The upgrade is therefore ordered so that nothing irreversible happens until **finalise**, and each release publishes a version-pair matrix:

| Component | During the roll (reversible) | At finalise (irreversible without restore) | Downgrade procedure |
|---|---|---|---|
| Atlas stored objects | New code reads and writes the **old** schema version; new fields are not written. | Schema version bumped; new fields written. | Before finalise: reboot old slot. After: control-plane restore. |
| etcd | **No change.** A release that moves etcd to a new minor version ships **both** etcd binaries in its image, and every member keeps running the old minor from the new slot for the whole roll. | Members switch to the new minor one at a time; etcd raises its cluster version by itself once the last member has switched (https://etcd.io/docs/v3.6/upgrades/upgrade_3_6/), which is why the switch is inside finalise and not before it. A fresh snapshot is taken first. | Before finalise: nothing to undo. After: restore from the pre-finalise snapshot, or the version-specific downgrade if that pair's release notes provide and test one. |
| Ceph | Daemons upgraded in the documented order; `require-osd-release` and similar flags left at the old release. | Release flags raised. | Not supported by Ceph after flags are raised; before, per the release notes for that pair. |
| DRBD | Module and metadata format compatible across the pair (checked per release); protocol version negotiated per connection. | None unless a release changes the metadata format (then: listed, with its own step). | Reboot old slot. |
| OVN / OVS | Schema-compatible upgrade order: databases, then `ovn-northd`, then hosts. | Database schema conversion. | Before conversion: old binaries; after: rebuild the northbound projection from Atlas state. |
| VMM saved state | New VMM reads N−1 saved state. Captures taken by the new VMM are marked with its schema versions. | Old-schema writing dropped. | Captures taken on N may be unrestorable on N−1 and are refused with a specific error ([04](04-sandboxes.md) §6). |
| swtpm / UEFI stores | Format unchanged within a release pair, or converted lazily with the old copy kept. | Old copies dropped. | Reboot old slot. |

A release whose matrix has an irreversible step **during** the roll is not shippable as a rolling upgrade; it needs a documented maintenance window.

Steps:

1. **Preflight:** all nodes healthy and within one minor version; etcd healthy with a fresh snapshot taken; storage fully redundant (no resync or recovery in progress); enough spare capacity to drain the largest node (or an explicit acknowledgement that workloads will stop); templates have builds compatible with the target ([04](04-sandboxes.md) §4.1) — if not, they are rebuilt first; paused sandboxes and snapshots that the target cannot restore are listed with the operator's choice recorded; **workloads that cannot move are listed** — GPU-pinned VMs and Services (no live migration), VMs pinned to host CPU passthrough, anything on node-local volumes — each with what will happen to it (stop and restart on the same node after its reboot, or re-place onto a spare GPU if one exists).
2. **Stage:** every node downloads and verifies the update into its inactive slot.
3. **Hosts and control plane, one node at a time (or one failure domain at a time).** Software changes only by **booting the new slot**; there is no in-place restart of new binaries from an inactive slot. For each node: cordon → live-migrate VMs → move Services → handle sandboxes by policy (leave running until natural end with a deadline, or pause and resume after reboot) → stop or re-place the pinned workloads listed in preflight → set storage maintenance flags → reboot into the new slot → wait for boot health and storage resync → uncordon. Control-plane nodes go first, one at a time, so that leaders run the new version while agents may still be on the old one (the supported skew is control plane N with agents N or N−1; control-plane instances N and N−1 coexist during the roll and the leader lease is preferred to the **older** version until all are new, so no new-version leader issues commands an old instance cannot interpret).
4. **Component upgrades that need all nodes new and are reversible** (Ceph daemons in order, with release flags left alone) run as their own steps with health checks between hosts. Which version of a component with a cluster-wide format a slot starts is selected by `cluster/config.componentVersions`, not by which slot is booted; that value changes only in the component's own step or at finalise.
5. **Finalise:** an explicit operator action. Enables features gated on the new version and performs the irreversible steps of the matrix, in its order — the etcd minor-version switch among them. Nothing irreversible happens before the operator authorises this step.
6. **Rollback:** before finalise, any node can be returned to its previous slot by cordon → drain → reboot old slot; the Operation offers "roll back this node" and "roll back the upgrade". After finalise, rollback is a restore.

On a single node, steps collapse to: preflight → stage → stop or pause workloads by policy → reboot → health → resume.

A cluster in the pair + witness shape upgrades the witness last and never has two of its three voters down.

## 6. Verification

| Test | Proves |
|---|---|
| Image reproducibility | Two builds from the same inputs produce identical `usr` images. |
| Install matrix | Unattended installs on the lab hardware matrix and on VMs with varied disk/NIC layouts; the preview matches what is applied. |
| Preflight negative cases | Missing virtualization, IOMMU off, used disks, no link, clock skew — each produces the right message and no changes. |
| A/B rollback | An update whose health check is made to fail — including one that boots and **stays up** unhealthy — returns to the previous slot automatically within the deadline; state is intact and workloads return. A cluster-wide outage during the first boot does not cause a reboot loop. A slot that fails twice ends at the rescue target. |
| Installer pairing | The web flow is unusable without the console pairing code; a second browser cannot join; the disk written is the disk confirmed when device names are shuffled between preview and apply. |
| Module signing | DRBD loads in both slots; a module built for the other slot's kernel, or signed with an untrusted key, is refused. |
| Power loss during update | Cutting power between the `usr` write and the UKI write, and during the UKI write, leaves a bootable system. |
| Version-pair matrix | For each stateful component: roll forward, then back before finalise, with data intact; the listed irreversible steps happen only at finalise. |
| State compatibility | Version N state is readable by N−1 after a rollback, for every stateful component. |
| Rolling upgrade under load | Sandboxes and VMs keep serving (subject to policy) during an N−1 → N cluster upgrade; create latency stays within a stated bound; zero data loss on replicated storage. |
| Air-gap | A full install, template build from a local mirror, and upgrade with the network unplugged from the internet. |
| Confinement | Every feature test runs with AppArmor enforcing and fails on any denial for Atlas units. |
| Signed-update negative cases | Tampered manifest, wrong key, and downgrade below the minimum are all refused. |

## 7. Deferred

Install on an existing distribution; aarch64 images; cloud images for running Atlas nested for evaluation (useful, low priority); zero-downtime kernel live patching.
