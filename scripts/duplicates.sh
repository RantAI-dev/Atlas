#!/usr/bin/env bash
# Fails on a block of code that is written twice. Features have the same shape on purpose, so a
# block counts from 120 tokens, which is longer than any one part of the example feature.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
web/node_modules/.bin/jscpd rust/crates web/src --min-tokens 120 \
  --ignore '**/*.gen.ts,**/error_codes.rs,**/tests.rs,**/tests/**,**/example/**,**/*.test.tsx,**/target/**' \
  --reporters console --exit-code=1 \
  || { echo "duplicates: a block of code is written twice (above). Move it to crates/platform, web/src/lib or web/src/ui and use it from there."; exit 1; }
