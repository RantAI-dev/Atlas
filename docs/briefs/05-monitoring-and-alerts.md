# Brief: Monitoring and alerts

Product map: 5
Depends on: 1, 2, 4

## Problem

The administrator learns that a disk is full, or dying, when the VMs stop. With one server there is nobody else to
notice.

## What it brings

- A first page for each project and one for the server: what needs attention, then what runs. Not a wall of numbers.
- The health of the server: CPU, memory, disks with their wear and errors, temperature, network, certificates, clock.
- Graphs of the server, like those of a VM, for longer than 7 days.
- Warnings by e-mail or webhook, before something fills up; quiet for a while; a note when it is over.

## Not in it

Numbers for Prometheus: feature 21. Logs and audit to another system: feature 20. Numbers from inside a VM: feature
12.

## Screens

Home of a project; the server with its disks; alerts now and before; where warnings go, with "Send a test".

```
Needs attention                                                          2
! Disk is 82% full, and full in about 9 days at this rate     [ What uses it ]
✕ Disk 2 of the mirror reports errors. Data is still safe     [ Replace ]
Running   34 VMs · 210 of 256 GiB memory · 41 of 64 CPUs
```

## How it is built

The numbers of a VM are measured and kept in feature 1 (D21); this adds the server and a longer, coarser history in
the same place. Rules come with Atlas; each has a page that says what to do. Detail:
[09](../plan/09-observability-and-operations.md) §3 and [ADR-0017](../plan/adr/0017-observability-and-audit.md).

## Risks, and what to try first

- Too many warnings, and then none is read. Start with about ten that each need an action.
- "Full in 9 days" must be right often enough. Try the estimate on recorded data first.
- Whoever watches must not fall with what it watches: a server that is off sends nothing. Say so, and offer a sign of
  life that another system can watch.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 5.1 | How long the numbers of the server are kept | 13 months, coarser with age, so that a year can be compared | open |
| 5.2 | May an administrator write own rules | Change limits and switch rules off. Own rules belong in Prometheus | open |
| 5.3 | Ways to be warned | E-mail and webhook. Chat tools take a webhook | open |
