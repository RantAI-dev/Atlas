# Brief: Disaster recovery

Product map: 36
Depends on: 15, 25, 34, 35

## Problem

The building burns down. The backup exists, and restoring sixty VMs from it takes three days. Management asks for
hours, and for proof that it works.

## What it brings

- VMs are copied to a second site on a schedule, down to every few minutes.
- A plan: which VMs, in what order, on which networks there.
- A failover by a person's decision, and the way back when the first site lives again.
- A practice run beside the real thing that harms nothing, with a report for the auditor.
- How old the copy is, all the time, and a warning when it gets older than allowed.

## Not in it

A copy that is never behind (later). A failover by itself: decision 36.1.

## Screens

Plans with "How much would be lost now"; the practice run; the failover, which says what it does and asks for the
name of the plan to be typed.

```
Plan "Core"           14 VMs     Jakarta → Surabaya
Lost if it happens now     at most 6 min (allowed: 15)
Last practice              12 Nov, all 14 started in 9 min      [ Practise ]
                                                                [ Fail over ]
```

## How it is built

The copying of feature 35, again and again, with the last few versions kept at the other site. A practice run starts
copies of the copies in a network that is closed off.

## Risks, and what to try first

- **Both sites live**, because only the line between them was cut. A failover demands that the first site is off or
  that a person signs for it, and a site that comes back starts nothing before it has asked.
- A practice run that reaches the real world: mails sent twice, orders placed. The closed network is tested first.
- VMs that belong together are copied at different moments. To copy them at one moment, all have to hold their writes
  together. Try what that costs; without it the page says that each VM is right only for itself.
- A line that is slower than the VMs write never catches up. Atlas measures it and says what the plan can keep.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 36.1 | Who starts a failover | A person, always. The cost of a wrong one is too high | open |
| 36.2 | How often it is copied | Every 15 minutes at first; the shortest is 5, once we measured it | open |
| 36.3 | Going back, after both sites have written | The second site is right. What the first one wrote last is kept as a snapshot for a person to look at, never mixed in | open |
| 36.4 | Room at the second site | Kept free or used by VMs that may be shut down. The plan says if there is enough | open |
