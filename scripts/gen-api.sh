#!/usr/bin/env bash
# Writes the console's types from the service's routes: rust -> OpenAPI -> TypeScript.
#
#   scripts/gen-api.sh           write the files
#   scripts/gen-api.sh --check   fail if they are out of date (the gate runs this)
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
scripts/get-tools.sh
new="$(mktemp -d)"; trap 'rm -rf "$new"' EXIT
mkdir -p "$new/web/src/contracts" "$new/web/src/example"
(cd rust && cargo run --quiet --locked -p atlasd -- openapi) > "$new/web/openapi.json"
(cd rust && cargo run --quiet --locked -p platform --example notes -- openapi) > "$new/example.json"
web/node_modules/.bin/openapi-typescript "$new/web/openapi.json" --output "$new/web/src/contracts/api.gen.ts" >/dev/null
web/node_modules/.bin/openapi-typescript "$new/example.json" --output "$new/web/src/example/api.gen.ts" >/dev/null

for file in web/openapi.json web/src/contracts/api.gen.ts web/src/example/api.gen.ts; do
  cmp -s "$new/$file" "$file" && continue
  [ "${1:-}" != --check ] || { echo "gen-api: $file does not match the service. Run scripts/gen-api.sh and commit what it writes."; exit 1; }
  cp "$new/$file" "$file"; echo "gen-api: wrote $file"
done
echo "gen-api: ok"
