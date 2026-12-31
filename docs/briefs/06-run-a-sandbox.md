# Brief: Run a sandbox

Product map: 6
Depends on: 1, 2, 4

## Problem

An AI agent writes code, and somebody has to run it. On a laptop it can do harm; in a cloud service the company's data
leaves the house. A VM is safe but takes seconds, and an agent wants hundreds.

## What it brings

- Start a sandbox with the E2B SDK as it is, only with another address and key; or from the console, `atlas` and MCP.
- Commands with live output, files, and an interactive terminal.
- A port of the sandbox at an address of its own: for everybody, or only with a token, on the company's domain.
- CPU and memory for each sandbox. Labels, and a list filtered by them. Logs and numbers.
- The company's network, the server itself and other sandboxes are closed off from the first one on (decision 6.1).
- An end: after a time without use, or at a fixed time. A limit on how many a project runs at once.

## Not in it

Own templates: feature 7, until then one that comes with Atlas. Pause and copy: feature 8. Rules for what it may
reach: feature 9, until then decision 6.1. A GPU, SSH and a desktop (later). Windows (no).

## Screens

The list, live and with thousands of rows; one sandbox with terminal, files, ports, logs; "Connect" with the few lines
of code to copy.

```
Sandboxes      running 128 of 200        label: agent=billing  ×
sbx_7f2k   python   Running   2 min   2 CPUs, 1 GiB   agent=billing   :8000 ↗
sbx_9q1m   python   Running  14 s     2 CPUs, 1 GiB   agent=billing
```

## How it is built

The parts of CubeSandbox that run a sandbox, pinned, under our own control plane
([ADR-0011](../plan/adr/0011-sandbox-reuse-of-upstream-components.md)), with its own hypervisor and not QEMU. The API,
the limits and what each failure looks like: [04](../plan/04-sandboxes.md). The way in to a port:
[06](../plan/06-networking.md) §5. A table says which calls of the SDK work, made by tests and not by hand.

## Risks, and what to try first

- **The largest risk of stage 1.** The engine was made to run under its own cluster software. Before the spec: start
  its hypervisor and guest without that software, on Debian 13, and measure from request to first command.
- What the engine does not do of the SDK (numbers, listing and stopping commands, volumes) is ours to add.
- The engine's own network rules let more through than ours may. Closing the company's network is part of this feature
  and not of 9; attack it from inside a sandbox ([ADR-0008](../plan/adr/0008-networking-ovn-and-ebpf.md)).
- The agent without root has to give it a network and a disk. The same answer as for VMs, or a second one.
- Probably two specs: the sandbox itself, and ports with addresses.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 6.1 | What a new sandbox may reach until feature 9 | The internet, never the company's network or other sandboxes. `pip install` works, as in E2B; the administrator can close it for a project | yes, 31 December 2026 |
| 6.2 | An own domain for sandbox ports, apart from the console's | Required for open ports. Code from an agent must not share a domain with the console | yes, 31 December 2026 |
| 6.3 | How fast | From request to first command under 1 second on the reference server, then improve. No promise in writing before we measured | open |
| 6.4 | Limit for one project | 100 at once and 24 hours for each, to be changed by the administrator | open |
