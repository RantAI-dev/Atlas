# Packaging

What an Atlas server has beside the two programs. *Install* will make Debian packages of it; until then
`scripts/dev-server.sh` puts it in a container, so that tests and people use the same files.

| File | What it does |
|---|---|
| `sysusers.d/atlas.conf` | The accounts: `atlas` for `atlasd`, `atlas-agent`, and `atlas-vm` for QEMU |
| `tmpfiles.d/atlas.conf` | The folders under `/var/lib/atlas`, and who may read them |
| `systemd/atlas-vm@.service` | One VM. It holds everything that confines QEMU |
| `polkit/50-atlas.rules` | Lets the agent start and stop units of that name, and nothing else |
| `systemd/atlasd.service`, `systemd/atlas-agent.service` | The two programs |
| `dev-server/` | Only for development: the container, and the etcd in it |

Why it is like this: [ADR-0025](../docs/plan/adr/0025-how-a-vm-runs.md).
