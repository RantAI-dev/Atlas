#!/usr/bin/env bash
# A server with Atlas on it, in a container: Debian 13 with systemd, QEMU, etcd, and the programs of this
# checkout, set up with the files in packaging/. VMs in it are real, so this machine needs KVM and docker.
#
#   scripts/dev-server.sh start        build it and the console, start a new one with an empty store, print its address
#   scripts/dev-server.sh run <cmd>    run a command on it as root
#   scripts/dev-server.sh atlasd <…>   run `atlasd <…>` on it as its own account: atlasd key admin me
#   scripts/dev-server.sh stop         remove it, and its VMs
#
# SERVER_PORT chooses the port on 127.0.0.1. Each checkout has its own server.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
root="$PWD"
name="atlas-server-$(printf %s "$root" | cksum | cut -d' ' -f1)"
command -v docker >/dev/null || { echo "dev-server: install docker. podman is not tried yet." >&2; exit 1; }

case "${1:-}" in
  start) ;;
  run) shift; exec docker exec -i "$name" "$@" ;;
  atlasd) shift
    exec docker exec -i "$name" systemd-run --quiet --pipe --wait --collect --uid=atlas \
      --property=EnvironmentFile=/etc/atlas/atlasd.env --property=UMask=0027 /usr/bin/atlasd "$@" ;;
  stop) docker rm --force --volumes "$name" >/dev/null 2>&1 || true; exit 0 ;;
  *) sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac

[ -c /dev/kvm ] || { echo "dev-server: this machine has no /dev/kvm, so it cannot run a VM." >&2; exit 1; }

# The image that VMs start from: Debian's own, at one version with a checked digest.
version=20261217-2695
sha=95353a3ba8480eb3560ccbb6cff82738d9d0fb066cc30fff9ce8d6978468f8cb82d5b935b8f150d3f481f33dba62be6b2236e7a79111e33569762269867a2e42
images="${XDG_CACHE_HOME:-$HOME/.cache}/atlas/images"; debian="debian-13-genericcloud-amd64-$version.qcow2"
if [ ! -f "$images/$debian" ]; then
  mkdir -p "$images"
  curl -fsSL --retry 3 -o "$images/$debian.part" "https://cloud.debian.org/images/cloud/trixie/$version/$debian"
  echo "$sha  $images/$debian.part" | sha512sum --check --quiet
  mv "$images/$debian.part" "$images/$debian"
fi

scripts/get-tools.sh >&2
(cd rust && cargo build --quiet --locked -p atlasd -p agent)
bin="$(realpath "${CARGO_TARGET_DIR:-rust/target}")/debug"
(cd web && node_modules/.bin/vite build --logLevel warn) >&2
docker build --quiet --file packaging/dev-server/Dockerfile --tag atlas-dev-server packaging >/dev/null

# The one of before, and those of worktrees that were deleted.
docker ps -a --filter label=atlas-server.checkout --format '{{.Names}}' | while read -r old; do
  [ "$old" != "$name" ] && [ -d "$(docker inspect -f '{{index .Config.Labels "atlas-server.checkout"}}' "$old")" ] \
    || docker rm --force --volumes "$old" >/dev/null
done
# What systemd needs to run units and to confine them. It is not --privileged: the devices of this machine
# stay outside, except KVM. SYS_PTRACE: root can look into a VM's process, as on a real server.
docker run -d -t --name "$name" --hostname atlas --label "atlas-server.checkout=$root" \
  --device /dev/kvm --cgroupns private --cap-add SYS_ADMIN --cap-add NET_ADMIN --cap-add SYS_PTRACE \
  --security-opt seccomp=unconfined --security-opt apparmor=unconfined --security-opt writable-cgroups=true \
  --tmpfs /run --tmpfs /run/lock --tmpfs /tmp --volume /var/lib/atlas \
  --volume "$bin/atlasd:/opt/atlas/atlasd:ro" --volume "$bin/atlas-agent:/opt/atlas/atlas-agent:ro" \
  --volume "$root/web/dist:/usr/share/atlas/console:ro" --volume "$images/$debian:/opt/debian-13.qcow2:ro" \
  --publish "127.0.0.1:${SERVER_PORT:-}:8080" atlas-dev-server >/dev/null

failed() {
  echo "dev-server: $1. What the server says:" >&2
  docker logs --tail 5 "$name" >&2 || true
  docker exec "$name" journalctl --no-pager --lines 40 --unit atlasd --unit atlas-agent --unit etcd >&2 || true
  exit 1
}
for _ in $(seq 100); do docker exec "$name" systemctl is-active --quiet multi-user.target 2>/dev/null && break; sleep 0.2; done
# The device keeps the group of this machine, and in here the group kvm has another number.
docker exec "$name" sh -c 'chgrp kvm /dev/kvm && chmod 0660 /dev/kvm' || failed "it did not start"
address="http://$(docker port "$name" 8080/tcp | head -1)"
for _ in $(seq 100); do curl --silent --fail --output /dev/null "$address/ready" && break; sleep 0.2; done
curl --silent --fail --output /dev/null "$address/ready" || failed "Atlas did not start"
scripts/dev-server.sh atlasd image "Debian 13" /opt/debian-13.qcow2 >/dev/null || failed "the Debian image was not added"
echo "$address"
