# Brief: Audit log and usage

Product map: 20
Depends on: 1, 2

## Problem

The auditor asks who opened a server in March, and finance asks which division uses how much. The answers are recorded
and nobody can get at them.

## What it brings

- Who did what, when, from where, with a person or an agent as the one who did it. Search, filter, export.
- The same sent on to a syslog server or a SIEM.
- What each division used in a month: CPUs, memory, disk, GPUs, sandboxes. As a table, a graph and a file.

## Not in it

Prices and invoices (no). What people did inside a VM. The recording itself: it is there from feature 1.

## Screens

Activity for the whole installation; one entry with everything known about it; usage by month and project; where
entries are sent.

```
Activity         from 1 Mar to 31 Mar     who: anybody     what: opened a screen
12 Mar 14:02   budi           opened the screen of   hr-db-01     10.1.4.22
12 Mar 14:05   agent "ops"    shut down              hr-db-01     for budi
```

## How it is built

The records of feature 1 (D19), kept for 365 days. [ADR-0017](../plan/adr/0017-observability-and-audit.md) also wants
each entry tied to the one before, so that a missing one shows. Usage is added up from what was asked for, not from
what was used, as the quota is.

## Risks, and what to try first

- An administrator who can delete entries. Sending them on at once is the real protection; the page says so.
- Millions of entries, mostly from sandboxes. ADR-0017 keeps them out of etcd, in files that only grow. The slice of
  feature 1 that records the first entry has to begin that way.
- An entry must never hold a password or a key.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 20.1 | When the system that gets a copy of the entries is away | Atlas works on, keeps them and sends them later. Only when it cannot record an entry itself does it refuse a change, as ADR-0017 says | open |
| 20.2 | What usage counts | What was set aside for the VM while it was on, and the disk always | open |
| 20.3 | Who sees the activity of a project | Its administrators, and a new role that may only read it: auditor | open |
