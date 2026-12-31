# Brief: Pause, snapshot and fork

Product map: 8
Depends on: 6, 7

## Problem

An agent waits hours for a person, and its sandbox holds memory all that time. Or it wants to try three ways from the
same point, and has to do everything before that three times.

## What it brings

- Sleep after a time without use, and wake when a request comes. The programs run on; open
  connections are cut and the clock jumps.
- A snapshot of a running sandbox, with its memory. New sandboxes start from it.
- Fork: several copies of one running sandbox at once.
- Go back: the same sandbox at an earlier snapshot.

## Not in it

Waking on another server: feature 30. The same for VMs (later).

## Screens

On the page of a sandbox: the line of its life with pauses and snapshots, "Fork" and "Go back"; snapshots of a project
with their size.

```
sbx_7f2k   Running
09:10 started ── 09:42 slept ── 13:05 woke ── ◆ before-refactor ── now
                                               [ Fork ]  [ Go back here ]
```

## How it is built

[04](../plan/04-sandboxes.md) §5: a snapshot is a copy that shares its unchanged parts, committed by one file at the
end; what must be new in a copy (tokens, random numbers, names) is replaced before its programs run on.

## Risks, and what to try first

- **Losing work silently.** A chain of snapshots that leaves out one changed page is found weeks later. Test with a
  program that checks its own memory, and by cutting the power at every step.
- Two copies share the secrets and random numbers that were in the memory of their programs. The console says so where
  a copy is made.
- The kernel has to track changed memory. Check that those of Debian 13 and Ubuntu 26.04 do.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 8.1 | What happens after a time without use | It sleeps, and does not end. The program that starts it can choose otherwise | open |
| 8.2 | How long a sleeping sandbox is kept | 30 days, then it is removed after a warning. The project can change it | open |
| 8.3 | Who may start from a snapshot | The project it was made in, nobody else, because it holds what was in memory | open |
