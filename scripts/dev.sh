#!/usr/bin/env bash
# Runs the service and the console here, until you stop it. Sign in to Atlas as `dev`, an administrator.
#
#   scripts/dev.sh            Atlas, with what it stored before
#   scripts/dev.sh example    the example feature, with an empty store
#
# WEB_PORT and API_PORT choose other ports.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
api="127.0.0.1:${API_PORT:-18080}"; mode="${1:-atlas}"
if (exec 3<>"/dev/tcp/${api%:*}/${api#*:}") 2>/dev/null; then
  echo "dev: something else already listens on $api. Choose another port with API_PORT." >&2; exit 1
fi
scripts/get-tools.sh
ATLAS_ETCD_ENDPOINTS="$(scripts/dev-etcd.sh)"
export ATLAS_ETCD_ENDPOINTS API_URL="http://$api"
bin="${CARGO_TARGET_DIR:-rust/target}/debug"

case "$mode" in
  atlas)
    (cd rust && cargo build --quiet --locked -p atlasd)
    # It is the same one each time, for a service that only this machine can reach.
    password="atlas on this machine"
    made="$("$bin/atlasd" account admin dev <<<"$password" 2>&1)" || case "$made" in
      *"with this name already"*) ;;
      *) echo "$made" >&2; exit 1 ;;
    esac
    # The socket for an agent, which is not here: VMs stay Creating. scripts/dev-server.sh has real ones.
    ATLAS_AGENT_SOCKET="$PWD/.tools/agent.sock" ATLAS_AGENT_ACCOUNT="$(id -un)" ATLAS_LISTEN="$api" \
      "$bin/atlasd" & service=$!
    trap 'kill "$service" 2>/dev/null' EXIT
    until curl --silent --output /dev/null "$API_URL"; do
      kill -0 "$service" 2>/dev/null || { echo "dev: the service did not start (its reason is above)." >&2; exit 1; }
      sleep 0.1
    done ;;
  example)
    (cd rust && cargo build --quiet --locked -p platform --example notes)
    key_file="$(mktemp)"
    "$bin/examples/notes" "$api" "$key_file" & service=$!
    trap 'kill "$service" 2>/dev/null; rm -f "$key_file"' EXIT
    for _ in $(seq 100); do [ -s "$key_file" ] && break; sleep 0.1; done
    [ -s "$key_file" ] || { echo "dev: the service did not start (its reason is above)." >&2; exit 1; }
    API_KEY="$(cat "$key_file")"; export API_KEY ;;
  *) echo "usage: scripts/dev.sh [example]" >&2; exit 2 ;;
esac
[ "$mode" = example ] || echo "dev: sign in as dev, with the password: $password"
cd web && node_modules/.bin/vite --mode "$mode" --host 127.0.0.1 --port "${WEB_PORT:-5173}" --strictPort
