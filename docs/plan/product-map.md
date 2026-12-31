# Product map: everything Atlas should have

Accepted by the owner on 30 December 2026, with sandboxes before the features that replace an old platform, and
widened the same day after a [comparison with others](benchmark.md). The
decisions behind it are in [v1.md](v1.md). `scripts/product-map.sh check` keeps the numbers right, and
[coverage.tsv](coverage.tsv) says for each thing that other platforms offer whether it is in, later or not planned.

Creating a VM is the first of 36 features. This page shows the other 35, so that a spec is always read as one
piece of a known whole. One line is about one spec; an interview may show that a line is two.

## The areas

| Area | What a customer gets from it | Stage 1 | Stage 2 | Stage 3 |
|---|---|---|---|---|
| Virtual machines | Run Linux and Windows servers | 4 | 2 | |
| AI sandboxes | Run code written by an AI, closed off, started from a snapshot | 4 | 1 | |
| Storage | Disks, shared folders and S3 buckets from the same servers | 3 | 1 | |
| Networks | Company VLANs, private networks, firewall, a way in | 2 | 1 | |
| GPU and model serving | GPUs for VMs, then for a model engine | 1 | 1 | |
| Protection | Backup, restore, a second site | 1 | | 1 |
| Moving in | Bring VMs from the old platform | 1 | | |
| Organisation and access | Divisions, projects, roles, quotas, audit | 2 | 1 | |
| Cluster | Several servers that cover for each other | | 3 | |
| Many clusters | All sites under one console | | | 2 |
| Operations | Install, watch, warn, update | 3 | 1 | |
| Integrations | Terraform, webhooks, Prometheus, next to the console, `atlas` and MCP | 1 | | |
| **Total** | | **22** | **11** | **3** |

## Stage 1: one server a company can really use

Four waves. After each one there is something to show and try.

**Wave A: a server you can use**

| # | Feature | Area | What a user can do after it |
|---|---|---|---|
| 1 | Run a VM | Virtual machines | Create, open the screen, change, stop, delete and recover a Linux VM; see its CPU, memory, disk and network graphs; tag it |
| 2 | Sign in and projects | Organisation and access | OIDC, LDAP and Active Directory, a second factor, projects, roles, quotas, API keys |
| 3 | Networks | Networks | Company VLAN and private networks, several network cards for a VM, addresses given out by Atlas, a limit on a VM's speed |
| 4 | Install | Operations | From the ISO or on Debian and Ubuntu, also without internet, with a check of the machine first; mirrored disks, so that one may fail; encrypted if wanted |
| 5 | Monitoring and alerts | Operations | A dashboard, the health of the server and its disks, a warning by email or webhook before something fills up |

**Wave B: sandboxes for AI agents**

| # | Feature | Area | What a user can do after it |
|---|---|---|---|
| 6 | Run a sandbox | AI sandboxes | Start one with the E2B SDK, run commands, use files and a terminal, open a port to everybody or only with a token, see and filter them in the console |
| 7 | Sandbox templates | AI sandboxes | Build one from a container image, with versions and build logs; one that keeps variables between runs and draws charts |
| 8 | Pause, snapshot and fork | AI sandboxes | Sleep when idle and wake on a request; copy a running state; go back to an earlier one |
| 9 | What a sandbox may reach | AI sandboxes | An allow list of sites, a log of what was refused, secrets that are used without being seen inside, and a way to chosen VMs |

**Wave C: replace the old platform**

| # | Feature | Area | What a user can do after it |
|---|---|---|---|
| 10 | Disks and snapshots | Storage | Add, grow, detach and move disks, also while the VM runs; snapshots by hand or on a schedule, and back |
| 11 | Templates and clones | Virtual machines | Turn a VM into a template; make many VMs from it; act on several at once; protect one from deletion |
| 12 | Terminal and guest agent | Virtual machines | A text terminal in the browser; the VM's address and real memory use; copies that are consistent; a VM that waits for another at the start |
| 13 | Windows Server | Virtual machines | Install it from its ISO without hunting for drivers, with Secure Boot and a TPM |
| 14 | Import a VM | Moving in | Upload a VMDK, OVA or qcow2 and start it; download a VM to take it elsewhere |
| 15 | Backup and restore | Protection | A schedule, a target on S3 or NFS, copies on S3 that nobody can delete for a time, and a restore that has been tried; the same for Atlas itself |
| 16 | External storage | Storage | Use the NFS or iSCSI storage the company already owns |
| 17 | Firewall and a way in | Networks | Rules for each VM or group; publish a port or give a VM an office address |

**Wave D: ready for a first customer**

| # | Feature | Area | What a user can do after it |
|---|---|---|---|
| 18 | GPU for a VM | GPU and model serving | See the GPUs, give whole ones to a VM, count them in the quota |
| 19 | File shares and buckets | Storage | An NFS share and an S3 bucket for a project, with a size limit |
| 20 | Audit log and usage | Organisation and access | Who did what, with export and to a syslog server; what each division uses in a month |
| 21 | Integrations | Integrations | Webhooks, a Terraform provider, metrics for Prometheus |
| 22 | Update Atlas | Operations | One button or command, also without internet, and a way back |

Activity is recorded and access is checked from feature 1. Features 2 and 20 add the screens and the outside
systems, not the checking.

## Stage 2: one cluster

| # | Feature | Area | What a user can do after it |
|---|---|---|---|
| 23 | Add a server | Cluster | Join a server, see it in the console, remove it safely; private networks reach over both |
| 24 | Storage on several servers | Storage | Lose a disk or a server without losing data |
| 25 | Restart elsewhere | Cluster | A VM comes back on another server after its own died, once that server is confirmed off |
| 26 | Two servers and a witness | Cluster | The same with only two servers |
| 27 | Live migration and maintenance | Virtual machines | Move a running VM; empty a server before work on it |
| 28 | Placement and balancing | Virtual machines | Keep two VMs apart or together; spread the load |
| 29 | Dedicated pools | Organisation and access | Give a division its own servers |
| 30 | Sandboxes on any server | AI sandboxes | Pause on one server, continue on another |
| 31 | Load balancer | Networks | One address in front of several VMs |
| 32 | Services and model files | GPU and model serving | Run a model engine on GPUs, keep its weights close, give it an address |
| 33 | Update without stopping | Operations | One server after the other, while VMs keep running |

## Stage 3: many clusters

| # | Feature | Area | What a user can do after it |
|---|---|---|---|
| 34 | One console for all clusters | Many clusters | Organisations, projects and total quotas over every site |
| 35 | Move between clusters | Many clusters | Move a VM that is off to another site |
| 36 | Disaster recovery | Protection | Copies to a second site on a schedule, a failover, and a practice run that harms nothing |

## Later, when a customer asks

The rows marked `later` in [coverage.tsv](coverage.tsv), each with its reason. The largest are an import straight
from VMware, SAML, Windows 11 and restoring a single file.

## Not planned

Kubernetes inside Atlas. Containers and serverless functions as their own products: a sandbox or a Service covers
the main need. Billing with prices: Atlas exports usage. Virtual desktops. An inference engine of our own.

## Compared with others

[benchmark.md](benchmark.md) compares this map with Proxmox VE, VMware, Nutanix, XCP-ng with Xen Orchestra and
Harvester, and the sandboxes with E2B, Daytona, Modal, Vercel and CubeSandbox, with its sources and what we could not read.
No whole feature was missing. Parts were, and the lines above now hold them.

What we found nowhere else is the combination: VMs, sandboxes that work with the E2B SDK, and storage, on one server of
your own and without Kubernetes. A sandbox or an MCP server alone does not set Atlas apart: others have one or have
announced one. That is a reason to keep wave B early.
