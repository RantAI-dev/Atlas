# Brief: Networks

Product map: 3
Depends on: 1, 2

## Problem

After feature 1 a VM can reach out, and nobody can reach it. A company server has to be on the company's network, and
the parts of an application need a network that others cannot see.

## What it brings

- A company network: an administrator connects a VLAN of the office and says which projects may use it.
- A private network for a project: its own range, addresses given out by Atlas, a route out that can be switched off.
- Several network cards for a VM, each on its own network; add and remove one.
- A fixed address for a VM. A limit on the speed of a network card.

## Not in it

Rules for who reaches whom, and publishing a port: feature 17. A private network over several servers: feature 23.
VPN between sites (later). IPv6 (later, decision 3.3).

## Screens

Networks of a project; one network with the addresses in use; the administrator's page that ties VLANs to the cables
of the server; "Network" in the form of a VM and on its page.

```
Networks                                                     [ Create network ]
app-private     Private   10.20.0.0/24   route out: on    14 addresses in use
office-120      Company   VLAN 120       given by office   3 VMs
```

## How it is built

[ADR-0008](../plan/adr/0008-networking-ovn-and-ebpf.md): OVN and Open vSwitch, with etcd as the truth and OVN as a
copy that can be made again. Detail: [06](../plan/06-networking.md) §1 and §2. The agent has no root
([ADR-0025](../plan/adr/0025-how-a-vm-runs.md)), and a network card needs it: slices S3 and S4 of feature 1 decide
what the small part with root is, and this feature uses it.

## Risks, and what to try first

- A wrong change to the server's own network cuts off the console. A change is taken back by itself when nobody
  confirms it within 60 seconds.
- Moving from the simple network of feature 1 to OVN while VMs are on. Try it on a server with running VMs first.
- The office switch must let the VLAN through. The page has to say what it sees on the cable, or support will be
  asked.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 3.1 | OVN from the first server, or a Linux bridge until there are more | OVN from here. Changing the network under running VMs later is worse than its weight now | yes, 31 December 2026 |
| 3.2 | Who may put a VM on a company network | Only projects that the administrator allowed for that VLAN | open |
| 3.3 | IPv6 | Not in stage 1, but every field and table can hold one | open |
| 3.4 | Two private networks with the same range | Allowed, as long as they are in different projects | open |
