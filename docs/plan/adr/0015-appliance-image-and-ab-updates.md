# ADR-0015: Debian appliance image with signed A/B updates

- Status: accepted for the ISO; [ADR-0020](0020-one-package-set-iso-and-installer.md) adds an installer
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

Atlas depends on a specific kernel configuration, kernel modules, eBPF behaviour, AppArmor policy and exact versions of storage and network daemons. Operators are small teams, often air-gapped. How is the host software delivered and updated?

## Decision drivers

- The host is part of the product's security boundary; its contents must be known.
- Updates must be atomic and must roll back by themselves when the node is unhealthy.
- Installation must work without Internet access.
- Mistakes at install time (wrong disk, wrong NIC) are destructive and must be prevented by showing the plan first.

## Considered options

1. Packages installed on an operator-managed distribution.
2. A container-based installer on any Linux.
3. An appliance image built with mkosi on a Debian base, with signed A/B updates through systemd-sysupdate.

## Decision outcome

Option 3 ([11](../11-appliance-install-upgrade.md)).

- **Image:** built reproducibly with mkosi (https://github.com/systemd/mkosi) from a pinned Debian snapshot; read-only, integrity-protected `/usr`; unified kernel image signed for Secure Boot; AppArmor enforcing with Atlas-shipped profiles.
- **Updates:** two versioned copies of the system; systemd-sysupdate installs the new version beside the old (https://www.freedesktop.org/software/systemd/man/latest/systemd-sysupdate.html); the boot loader counts boot attempts and a health unit marks the boot good only when the node's **local** health criteria are met. Because boot counting alone never reboots a machine that stays up unhealthy, the health unit has a deadline after which it reboots the node, consuming a try; exhausted tries select the previous version. A cluster-wide outage does not fail a slot: when only control-plane reachability is missing, the node compares once against the previous slot before blaming the new one.
- **Install:** preflight (KVM, IOMMU groups, NICs, disks, fsync latency, BMC reachability), a preview of disk and network assignment that must be confirmed, and a recovery kit. The remote installer is paired with a code shown only on the machine's own console, and the confirmed disk assignment becomes a signed host manifest that bounds what the privileged executor may ever format.
- **Air gap:** one signed offline bundle contains image, firmware, templates and package set.
- **Cluster upgrade** is an Operation that drains, updates and verifies one node at a time.
- Installing onto an existing distribution is deferred.

### Consequences

- Good: every node runs a known, tested combination of kernel, modules and daemons.
- Good: failed updates of the host software undo themselves.
- Bad: a slot rollback restores software, not shared on-disk formats (etcd, Ceph, DRBD, OVN, TPM state). Upgrades therefore keep every irreversible step for an explicit finalise — including the store's own minor-version switch, for which the image carries both binaries — and each release publishes a version-pair matrix with the downgrade procedure per component.
- Good: confinement stays enforced because the policy ships with the binaries it confines.
- Bad: Atlas maintains an operating-system image: kernel builds, out-of-tree modules ([ADR-0010](0010-two-node-storage-ha-drbd.md)), security updates and their cadence.
- Bad: operators cannot install arbitrary host software; that is a support boundary some will dislike.
- Bad: hardware enablement (NIC, HBA, GPU drivers) becomes Atlas's job and defines the supported hardware matrix.

## Pros and cons of the options

**Packages on any distribution.** Familiar to operators. The kernel, eBPF and AppArmor combinations multiply beyond what can be tested; deferred, not rejected.

**Container installer.** Portable. Puts a container runtime on a host that otherwise has none and still depends on the host kernel.
