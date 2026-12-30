# ADR-0020: One set of packages, delivered as an ISO and as an installer

- Status: accepted. Supersedes ADR-0015 where it refuses an existing distribution
- Date: 2026-12-30
- Deciders: owner

## Context

The owner wants both an Atlas ISO and an installer on top of Debian or Ubuntu. Two separate builds would drift
apart, and every fault would have to be looked for twice.

## Decision

Everything Atlas needs that is not in the base system is built once, as signed `.deb` packages: the control
plane, the agent, QEMU, the sandbox engine. The ISO is Debian 13 with these packages. The installer adds the same
packages to a clean Debian 13 or Ubuntu 26.04 LTS.

| | ISO | Installer |
|---|---|---|
| Kernel | Ours to choose and test | The distribution's |
| Update | The whole system, with a way back to the version before | The packages. A way back for Atlas, not for the rest of the system |
| Other software on the server | None | Possible, and a risk |
| Best for | Production | A pilot, or a company that must use its own base image |

The installer checks the machine first and changes nothing if it finds a problem: no KVM, another tool that runs
VMs, a port in use, too little disk. It says what it found and what to do.

## Consequences

- Every release is tested on three systems: the ISO, Debian 13 and Ubuntu 26.04 LTS.
- Older releases of Debian and Ubuntu are refused, not half supported.
- The console shows which of the two an installation is, because support begins with that question.
