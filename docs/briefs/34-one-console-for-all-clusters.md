# Brief: One console for all clusters

Product map: 34
Depends on: 2, 20, 23, 33

## Problem

Jakarta, Surabaya and the factory each have a cluster. Each has its own users and quotas, and nobody sees the whole.

## What it brings

- One place with all clusters: their health, what runs, what is free.
- Organisations, projects, roles and total quotas defined once and valid everywhere.
- Create a VM and choose the site, or let Atlas choose among the allowed ones.
- A cluster that is cut off works on, with its own console, and catches up afterwards.

## Not in it

Networks between sites (later). Moving VMs: feature 35. One storage over several sites.

## Screens

Clusters, as a list and a map if it helps; "Site" in forms and lists; how a quota is shared out.

```
Clusters
Jakarta       8 servers    healthy          61% used
Surabaya      3 servers    healthy          34% used
Factory       2 servers    not reached for 12 min · it works on by itself
```

## How it is built

A layer above clusters that can be missing: each has its own state, and gets organisations and its share of the quota
from above. A cluster calls the layer, never the other way round, as an agent calls `atlasd`.

## Risks, and what to try first

- **A quota over sites that cannot always talk.** Each site gets a share that it may give out alone; the layer moves
  shares. Simple, and never more than the total. Try it on paper against ten cut connections first.
- The layer dies with the cluster it runs on. What it knows has to be copied to a second cluster all the time, and a
  person moves it there; by itself it could end up running twice.
- Somebody who was dismissed can still sign in at a site that is cut off. Decision 34.3.
- Two clusters that already exist, with the same names for different things, are joined. Atlas shows them and asks.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 34.1 | Where the layer runs | As a role on one of the clusters, with a copy on a second one that a person can switch to. No extra machine | yes, 31 December 2026 |
| 34.2 | How a total quota is shared out | By hand at first, with a suggestion | open |
| 34.3 | How long a cut-off site believes what it knows about people | A choice between safety and work going on: 24 hours, to be shortened by the administrator; then only its local administrator | open |
| 34.4 | Do projects span sites | Yes. A project is the same everywhere, and each thing in it has one site | open |
