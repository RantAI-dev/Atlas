# Brief: Two servers and a witness

Product map: 26
Depends on: 10, 23, 25

## Problem

A branch or a small company has room and money for two servers, and still wants one of them to be allowed to die.

## What it brings

- Two servers with every disk on both, and a small third machine that only votes.
- The console, the VMs and the storage survive the loss of any one of the three.
- Go from one server to two, and later to three, without installing anew.
- See which copy is behind, and what must not be switched off now.

## Not in it

Two servers without a third vote: that is feature 23, and it is not safe.

## Screens

The pair as a picture with its state; "Add a witness"; what happens now if one of them fails.

```
atlas-1  ●━━━━━ both copies the same ━━━━━●  atlas-2
              ╲                      ╱
                 witness: votes
You can switch off any one of the three now.
```

## How it is built

[ADR-0010](../plan/adr/0010-two-node-storage-ha-drbd.md), still a proposal: DRBD 9 copies every write to the other
server; the witness votes and holds no data of VMs. It votes three times: for etcd, for OVN and for DRBD. Failure
cases: [05](../plan/05-storage.md) §4.

## Risks, and what to try first

- **Two halves that both think they are alone.** The witness decides, and without a majority nothing writes. Cut every
  cable in every order, automatically, before anything else is built.
- DRBD 9 is a kernel module from outside the kernel. We have to build and sign it for every kernel of Debian and
  Ubuntu that we support.
- A witness that is slow makes everything slow. It needs an SSD and less than 10 ms to both servers, and the check
  refuses less ([02](../plan/02-architecture.md) §9.2).
- While one server is away there is one copy. The page says so in red until the second has caught up.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 26.1 | DRBD 9 with a witness, as ADR-0010 proposes | Yes, if the trial with cut cables passes. Otherwise two servers get backups only | yes, 31 December 2026 |
| 26.2 | May the last copy go on writing | Yes, with a warning. Stopping would make two servers less available than one | open |
| 26.3 | What may be a witness | A small Linux machine near by with an SSD, or a VM on other hardware that passes the same check. Never on the pair, never far away | open |
| 26.4 | Before or after three servers | After, as on the map. If the first customers have two, feature 25 is built on this storage and 24 comes later | open |
