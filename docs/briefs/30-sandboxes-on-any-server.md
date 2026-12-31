# Brief: Sandboxes on any server

Product map: 30
Depends on: 6, 7, 8, 23, 24

## Problem

A paused sandbox can wake up only where it fell asleep. If that server is full, in maintenance or dead, the work of the
agent waits or is gone.

## What it brings

- A sandbox that was paused on one server goes on on another, with its memory and files.
- New sandboxes start where there is room and where the template already is.
- Maintenance pauses sandboxes and lets them go on elsewhere.
- Snapshots and forks work over all servers.

## Not in it

Moving a sandbox that is on without a pause. Between clusters.

## Screens

Nothing new for those who use sandboxes: it works. For administrators: which templates are on which server, and how
long starts and wake-ups take.

```
Wake-up in the last hour        same server    another server
half are faster than                 …               …
95 of 100 are faster than            …               …
```

## How it is built

[04](../plan/04-sandboxes.md) §6. The saved memory lies in shared storage. A server first gets the right to wake the
sandbox and only then starts it, so that it never runs twice. The memory is loaded while it already runs.

## Risks, and what to try first

- **Waking up twice.** Two answers from one memory, with the same keys and random numbers. The right to wake is one
  transaction, and the test does it from two servers at once.
- CPUs that differ: saved memory runs only on a CPU of the same kind. Servers are put in classes.
- Wake-up over the network may be much slower. Measure it before promising a number.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 30.1 | Where saved memory goes | To its server at once and to shared storage right after; safe only then, and the API says which | open |
| 30.2 | A server without shared storage | Sandboxes stay on their server, and the page says it | open |
| 30.3 | A sandbox that was on when its server died | Gone, with a clear error. Whoever needs more makes snapshots | open |
