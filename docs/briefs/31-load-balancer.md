# Brief: Load balancer

Product map: 31
Depends on: 3, 17, 23

## Problem

Three web servers need one address, and one that is broken must get no visitors. Today every division builds this from
two VMs of its own.

## What it brings

- One address in front of several VMs, for TCP and for HTTP and HTTPS.
- Atlas asks each VM whether it is well, and leaves out the ones that are not.
- Certificates: upload one, or have one renewed by itself.
- For HTTP: to different VMs by name or path.
- VMs belong to it by a group of feature 17, so that a new one in the group takes part by itself. Not by tag: a tag
  gives nobody anything (D22 of feature 1).

## Not in it

A firewall for the content of requests. Balancing between clusters. Making new VMs under load (later).

## Screens

Load balancers; one with its VMs and their state; the form with "Where from", "Where to" and "How do we know it is
well".

```
shop.example.com :443    →   group "web" :8080        212 requests/s
web-01  well     web-02  well     web-03  left out: answered 503 at 09:14
```

## How it is built

OVN's own balancer for TCP; for HTTP a known proxy, Envoy or HAProxy, on two servers with one address that moves. The
gateway of the plan ([06](../plan/06-networking.md) §5) is for sandboxes; decide whether both can be one.

## Risks, and what to try first

- It holds the private keys of certificates. They are never shown again, and never in a log.
- If it dies, everything behind it is away. Test the change of server under load.
- Certificates that renew themselves need a way to the internet or a certificate authority inside. Many have neither.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 31.1 | Which proxy for HTTP | The same one that brings users to sandboxes. One thing to secure and to update | open |
| 31.2 | TCP and HTTP together | TCP first. It covers most and needs no proxy | open |
| 31.3 | Certificates | Upload first, then ACME, also from an authority inside the company | open |
