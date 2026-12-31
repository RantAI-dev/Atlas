# Brief: Dedicated pools

Product map: 29
Depends on: 2, 23, 28

## Problem

One division paid for its servers itself, or may not share them with anybody by law. A quota is not enough for either.

## What it brings

- Group servers into pools. Give a pool to one or several projects, alone.
- A project has its room in the shared pool, in its own, or in both, with a quota for each.
- Show an auditor that nothing foreign ran there.

## Not in it

Users who see servers: a project sees pools by name. Sharing a pool only at night (later).

## Screens

Pools with their servers and projects; "Where" in the form of a VM, only when there is a choice.

```
Pools
Shared       6 servers    all projects                    58% used
Research     2 servers    only Research, Lab              91% used
             If one of these dies, 7 VMs have no place    [ What helps ]
```

## How it is built

A pool is one more thing by which the placement of feature 28 strikes servers out. Storage and networks stay shared
and kept apart by project, and the page says so.

## Risks, and what to try first

- A small pool cannot carry the loss of a server. Say it when the pool is made, not in the night it happens.
- "Alone" is understood as "everything apart". The storage is shared: decision 29.1 must be clear before the first
  division signs.
- Changing a pool with VMs in it: Atlas shows what moves, before it does.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 29.1 | Does a dedicated pool have its own storage | Not at first: the same storage, kept apart by project | open |
| 29.2 | When a server in the pool dies | VMs do not go to the shared pool, unless the pool allows it | open |
| 29.3 | Sandboxes in pools | Yes, the same way. It is how to keep agents away from the VMs | open |
