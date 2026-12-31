#!/usr/bin/env bash
# Fails when a dependency has a known vulnerability. Not part of the gate: a new advisory would turn
# every open pull request red. CI runs it each night and when a lockfile changes.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
command -v bun >/dev/null || { echo "audit-deps: install bun: https://bun.sh" >&2; exit 2; }
command -v cargo-audit >/dev/null || { echo "audit-deps: install it once: cargo install cargo-audit --locked" >&2; exit 2; }
{ (cd rust && cargo audit) && (cd web && bun audit); } || { echo "audit-deps: FAIL. Update the dependency. If there is no fixed version, the owner decides."; exit 1; }
echo "audit-deps: ok"
