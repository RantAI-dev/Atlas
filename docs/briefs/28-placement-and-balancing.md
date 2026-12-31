# Brief: Placement and balancing

Product map: 28
Depends on: 23, 25, 27

## Problem

Both copies of a database are on the server that just died. And one server sweats while the next one is idle.

## What it brings

- Rules: keep these VMs apart, keep these together. "Must", or "if possible".
- Atlas chooses the server so that the cluster stays even and one failure can be carried.
- Suggestions to even things out; carried out by themselves if the administrator wants it.
- Why a VM is where it is, and why one finds no place.

## Not in it

Switching servers off to save power (later). Tying a VM to cores (later). Choosing the server by hand in a project.

## Screens

Rules in the settings of a VM and as a list; suggestions with what they would bring; "Why here?".

```
db-01 and db-02 are kept apart                            Must
3 moves would even out the cluster      atlas-1  88% → 71%      [ Show ] [ Do it ]
```

## How it is built

The choice of the server exists since feature 1, with one answer. Here it gets rules: first strike out what cannot be,
then compare the rest. The restart of feature 25 and the moves of 27 ask the same code, so the rules hold there too.
Always in one transaction with the room it takes ([02](../plan/02-architecture.md) §4.4).

## Risks, and what to try first

- Moving back and forth forever. A move has to bring more than it costs, and a VM rests after one.
- "Must" rules that leave no place when a server dies. The rule says so when it is made.
- Test it with thousands of made-up clusters: no rule broken, no room given twice.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 28.1 | Balance by itself | Off at first. Atlas suggests, and a person decides | open |
| 28.2 | Spread out or fill up | Spread out. A failure then hits fewer | open |
| 28.3 | A "must" rule when a server died | Still holds: the VM stays down and the console says why | open |
