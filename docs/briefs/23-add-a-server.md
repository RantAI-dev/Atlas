# Brief: Add a server

Product map: 23
Depends on: 3, 4, 5, 22

## Problem

The first server is full. The second one must become more room for the same projects, and not a second island with its
own users and its own console.

## What it brings

- Join a server with one command and a code that works once. It appears in the console and takes VMs.
- See servers with their health and what runs on them. Stop giving a server new work.
- Remove a server safely; and forget one that will never come back.
- Private networks reach over all servers.

## Not in it

Copies of data on other servers: feature 24. Restart elsewhere: feature 25. Moving VMs that are on: feature 27. After
this feature a dead server still takes its VMs down, and the console says so.

## Screens

Servers; "Add a server" with the command to copy and what it is doing; one server; the first page with all of them.

```
Servers                                                        [ Add a server ]
atlas-1    Healthy      18 VMs    CPU 40%   memory 71%
atlas-2    Joining      copying the state, step 3 of 5
Two servers: if atlas-1 dies, the console is away too.   [ Why, and what helps ]
```

## How it is built

`atlasd` and the agent already talk over a protocol, today over a local socket; here it goes over the network with a
certificate for each server ([ADR-0004](../plan/adr/0004-agent-initiated-host-protocol.md)). A server joins etcd first as
a learner. Networks over servers are OVN with Geneve. Steps: [02](../plan/02-architecture.md) §9.

## Risks, and what to try first

- **Two servers are not safer than one**: with two votes, losing either stops the control plane. Until there is a third
  vote (feature 26), one server holds the state and the page says what that means.
- Whoever joins sees everything. The code works once, for one hour, and the new server is confirmed in the console.
- Networks with a smaller packet size between servers lose data in silence. The join tests it.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 23.1 | Must servers be alike | No, but the console says what a difference costs, such as moving a VM that is on | open |
| 23.2 | How many servers we vouch for | Up to 16 at first: what we can test | open |
| 23.3 | A separate cable for traffic between servers | Recommended by the check, not required | open |
