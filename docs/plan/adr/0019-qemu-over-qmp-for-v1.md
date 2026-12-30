# ADR-0019: QEMU for virtual machines in v1, driven directly over QMP

- Status: accepted. Supersedes ADR-0003 and ADR-0012 for v1
- Date: 2026-12-30
- Deciders: owner

## Context

v1 needs VMs that install stock Linux and Windows Server now. An engine of our own would take many months to
reach that. QEMU does it today. It can be driven through libvirt, or directly over its own control socket (QMP).

## Decision

QEMU runs every classic VM in v1. The host agent starts one QEMU process for each VM and controls it over QMP.
Everything above goes through one `VmmDriver` interface, so that another engine can come later. Sandboxes keep
the CubeSandbox engine behind the same interface.

We build and ship one pinned QEMU version, from a release branch that still gets fixes, in our own path. The
distribution's QEMU is not used: Debian 13 has the 10.0 branch and Ubuntu 26.04 has 10.2, and Ubuntu may move to
newer ones within the release. The exact version is chosen when the first slice is built, and recorded here.

## Why not libvirt

libvirt keeps its own record of each VM. With our control plane that makes two records that can disagree, and a
way of working that sandboxes do not share. We give up its ready-made confinement and its long testing.

## What we now owe

- **Confinement** of each QEMU process: its own user, cgroup, seccomp filter and AppArmor profile.
- **Restarting the agent leaves VMs running.** On start it finds the running processes and takes them over.
- **Security fixes** in QEMU: we watch its announcements and ship a new package ourselves.
- **The licence:** QEMU is GPL-2.0. It stays a separate program, and we offer its source with each release.
- **Upgrades:** a running VM keeps the QEMU it started with until it is restarted, and the console says so.
