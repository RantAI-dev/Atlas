#!/usr/bin/env bash
# Builds this checkout and serves it for the flows, each time with an empty store: Atlas on a whole server
# of its own with real VMs, and the example feature.
#
#   verify/serve.sh build      before the flows, so that a failed build says so at once
#   verify/serve.sh atlas      a server from scripts/dev-server.sh; playwright.config.ts sets SERVER_PORT
#   verify/serve.sh example    the notes service and its console; it sets WEB_PORT and API_PORT
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

case "${1:-}" in
  build)
    scripts/get-tools.sh
    (cd rust && cargo build --quiet --locked -p atlasd -p agent -p platform --example notes --bins)
    cd web
    node_modules/.bin/vite build --logLevel warn
    exec node_modules/.bin/vite build --mode example --logLevel warn ;;
  atlas)
    trap 'scripts/dev-server.sh stop' EXIT
    trap 'exit 0' TERM INT
    scripts/dev-server.sh start
    sleep infinity & wait ;;
  example)
    ATLAS_ETCD_ENDPOINTS="$(scripts/dev-etcd.sh)"
    export ATLAS_ETCD_ENDPOINTS API_URL="http://127.0.0.1:$API_PORT"
    key_file="$(mktemp)"
    "${CARGO_TARGET_DIR:-rust/target}/debug/examples/notes" "127.0.0.1:$API_PORT" "$key_file" & service=$!
    trap 'kill "$service" 2>/dev/null; rm -f "$key_file"' EXIT
    for _ in $(seq 100); do [ -s "$key_file" ] && break; sleep 0.1; done
    [ -s "$key_file" ] || { echo "serve: the service did not start (its reason is above)." >&2; exit 1; }
    API_KEY="$(cat "$key_file")"; export API_KEY
    cd web && node_modules/.bin/vite preview --mode example --host 127.0.0.1 --port "$WEB_PORT" --strictPort ;;
  *) echo "usage: verify/serve.sh build | atlas | example" >&2; exit 2 ;;
esac
