# ADR-0008: OVN/OVS for VPCs, eBPF at the sandbox TAP, L7 egress proxy

- Status: accepted
- Date: 2026-12-11
- Deciders: owner

## Context and problem statement

VMs need tenant networks with subnets, routers, security groups and floating IPs. Sandboxes need a network path that is ready before the guest can send its first packet, adds almost nothing to start latency, denies by default, and can control outbound HTTP(S) including injecting credentials the sandbox must never see.

## Decision drivers

- Proven virtual networking for VMs across hosts.
- Per-sandbox network setup in well under a millisecond of critical-path work.
- Default-deny with anti-spoofing enforced outside the guest.
- Secrets used for outbound calls never enter a sandbox.

## Considered options

1. Linux bridges, VXLAN and nftables written by Atlas for everything.
2. OVN for everything, including one logical port per sandbox.
3. OVN/OVS for VM networks; eBPF programs on the sandbox TAP with a routed per-host sandbox subnet; a tenant-aware L7 egress proxy.

## Decision outcome

Option 3 ([06](../06-networking.md)).

- **VM networks** are OVN logical switches, routers, ports, ACLs and NAT (https://www.ovn.org/), written by a single reconciler that owns the northbound projection. Geneve between hosts.
- **Sandbox networks** use pre-created TAP devices with eBPF programs attached before the VMM starts the guest: anti-spoofing, policy lookup, connection tracking, SNAT/DNAT. Each host has a routed sandbox block. The programs are those of the reused sandbox project with Atlas changes, chiefly policy evaluation in the order **reserved ranges denied first, then default-deny** where upstream defaults to allow, and identity by an immutable sandbox generation rather than by interface index, so pooled interfaces and recycled addresses cannot inherit policy or sessions.
- **Egress control** is `atlas-egress`: allowlists by domain, per-tenant certificate authority, credential injection, and an audit record per request. Injection protects the **request path**: a secret carries its own approved origins, set by someone with authority over the secret (a different permission from using it), and is sent only over HTTPS to an upstream whose certificate the proxy verified. The approved origin is a trusted recipient; Atlas does not claim to stop an upstream from reflecting what it receives. Each request and each HTTP/2 stream is authorized separately over a canonical destination. L7 rules inspect TLS; a rule may instead be marked pass-through, matching on SNI only, for clients that pin certificates — such a rule cannot match on method or path and cannot inject.
- **Sandbox to VPC** attachment is an explicit routed connection, not membership of the overlay.

### Consequences

- Good: mature SDN for VMs without Atlas writing a distributed virtual router.
- Good: sandbox network cost stays off the OVN control path; first-packet policy is guaranteed by attach order.
- Good: credentials stay on the host side of the boundary on the request path.
- Bad: the eBPF programs' source licence notices are inconsistent upstream; they are treated as GPL-2.0 kernel programs kept as separate objects until clarified ([ADR-0013](0013-source-licensing-and-provenance.md)).
- Bad: two data-plane technologies to operate and test; their interaction (sandbox ↔ VPC) needs its own contract tests.
- Bad: OVN brings two databases and per-host controllers ([15](../15-risks-and-open-questions.md) R-N1).
- Bad: eBPF programs depend on the kernel; Atlas pins and tests its appliance kernel (R-B5).
- Bad: TLS inspection breaks certificate-pinned clients unless the rule is pass-through (R-N2).

## Pros and cons of the options

**Bridges and nftables throughout.** Fewest dependencies. Atlas would build routers, distributed NAT, security groups and gateway failover itself.

**OVN for sandboxes too.** One model. Creating and binding a logical port per sandbox puts database writes and controller convergence on a path with a tens-of-milliseconds budget and thousands of short-lived ports.
