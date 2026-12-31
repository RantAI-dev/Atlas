# Brief: Firewall and a way in

Product map: 17
Depends on: 2, 3

## Problem

In a private network every VM reaches every port of the others, and from the office nobody reaches any. Both ends need
a rule.

## What it brings

- Rules for a VM or for a group: who may reach which port. A group can be named in a rule.
- Publish one port of a VM on an address of the server.
- Give a VM an address of the office for itself.
- See for a connection which rule lets it through or stops it.

## Not in it

Rules for what is inside a connection. Sharing load over VMs: feature 31. Sandboxes: features 6 and 9.

## Screens

Groups with their rules in sentences; "Reachable from" on the page of a VM; the pool of office addresses for the
administrator; "Why can it not connect?".

```
Group "web"                                               7 VMs   [ Add rule ]
Allow   everybody            → 443
Allow   group "monitoring"   → 9100
Nothing else comes in. Everything may go out.
```

## How it is built

Groups and rules of OVN, and its address translation ([06](../plan/06-networking.md) §2). The rule sits at the network
card of the VM, so it holds in the same network too.

## Risks, and what to try first

- A rule that opens more than meant. Every rule is shown as a sentence with how many VMs it touches, before it is
  saved.
- Open connections when a rule is taken away: they must end.
- Company networks have a rule for the same thing. The page says what Atlas does and what the company's firewall must.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 17.1 | What a new VM lets in | VMs of the same project, and nothing else | open |
| 17.2 | Who may publish a port | Developers on the server's address; only administrators give out office addresses | open |
| 17.3 | Limits for outgoing traffic of a VM | Rules for both directions; at first everything may go out | open |
