#!/usr/bin/env bash
# Makes sure this checkout has its etcd running in a container, and prints its address. Tests and a
# development server use it. Its data is in memory, so it is gone when the container stops, and the next one has another port.
#
#   scripts/dev-etcd.sh          start it if needed, print the address
#   scripts/dev-etcd.sh stop     remove the container
#
# With ATLAS_ETCD_ENDPOINTS set, it starts nothing and prints that.
set -euo pipefail
[ "${1:-}" != stop ] && [ -n "${ATLAS_ETCD_ENDPOINTS:-}" ] && { echo "$ATLAS_ETCD_ENDPOINTS"; exit 0; }
image="quay.io/coreos/etcd:v3.7.5@sha256:9d4c55d4ff7ba40f5571860249f505982eedbc35e8e652bc3e986d6e2cb09275"
root="$(git rev-parse --show-toplevel)"
name="atlas-etcd-$(printf %s "$root" | cksum | cut -d' ' -f1)"
engine="$(command -v podman || command -v docker)" || { echo "dev-etcd: install podman or docker, or set ATLAS_ETCD_ENDPOINTS" >&2; exit 1; }
if [ "${1:-}" = stop ]; then "$engine" rm -f "$name" >/dev/null; exit 0; fi

if [ "$("$engine" inspect -f '{{.State.Running}}' "$name" 2>/dev/null)" != true ]; then
  # The containers of worktrees that were deleted.
  "$engine" ps -a --filter label=atlas-etcd.checkout --format '{{.Names}}' | while read -r old; do
    [ -d "$("$engine" inspect -f '{{index .Config.Labels "atlas-etcd.checkout"}}' "$old")" ] || "$engine" rm -f "$old" >/dev/null
  done
  # Another process may start it at the same moment; the loop below waits for whichever came first.
  "$engine" start "$name" >/dev/null 2>&1 || "$engine" run -d --name "$name" --label "atlas-etcd.checkout=$root" \
    -p 127.0.0.1::2379 --tmpfs /data "$image" etcd --data-dir /data/etcd --unsafe-no-fsync --log-level warn \
    --listen-client-urls http://0.0.0.0:2379 --advertise-client-urls http://127.0.0.1:2379 \
    --auto-compaction-mode revision --auto-compaction-retention 10000 >/dev/null 2>&1 || true
fi
for _ in $(seq 60); do
  "$engine" exec "$name" etcdctl endpoint health >/dev/null 2>&1 && { echo "http://$("$engine" port "$name" 2379/tcp | head -1)"; exit 0; }
  sleep 0.5
done
echo "dev-etcd: $name is not ready after 30 seconds. Its log: $engine logs $name" >&2; exit 1
