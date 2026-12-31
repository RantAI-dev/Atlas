#!/usr/bin/env bash
# Builds this checkout and serves it for the flows, each time with an empty store. Until the first
# feature is there, what it serves is the example: the notes service and its console.
#
#   verify/serve.sh build    before the flows, so that a failed build says so at once
#   verify/serve.sh          serve; playwright.config.ts sets WEB_PORT and API_PORT
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
if [ "${1:-}" = build ]; then
  scripts/get-tools.sh
  (cd rust && cargo build --quiet --locked -p platform --example notes)
  cd web && exec node_modules/.bin/vite build --mode example --logLevel warn
fi

ATLAS_ETCD_ENDPOINTS="$(scripts/dev-etcd.sh)"
export ATLAS_ETCD_ENDPOINTS API_URL="http://127.0.0.1:$API_PORT"
key_file="$(mktemp)"
"${CARGO_TARGET_DIR:-rust/target}/debug/examples/notes" "127.0.0.1:$API_PORT" "$key_file" & service=$!
trap 'kill "$service" 2>/dev/null; rm -f "$key_file"' EXIT
for _ in $(seq 100); do [ -s "$key_file" ] && break; sleep 0.1; done
[ -s "$key_file" ] || { echo "serve: the service did not start (its reason is above)." >&2; exit 1; }
API_KEY="$(cat "$key_file")"; export API_KEY
cd web && node_modules/.bin/vite preview --mode example --host 127.0.0.1 --port "$WEB_PORT" --strictPort
