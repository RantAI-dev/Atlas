#!/usr/bin/env bash
# Makes a fresh checkout or worktree ready to work in. T3 Code runs it for every new worktree
# (see t3.json); a person runs it once after cloning. Safe to run again.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

git config core.hooksPath .githooks

# Worktrees do not get gitignored files. Link the env file from the main checkout instead of copying
# it, so there is one place to rotate a secret.
main_root="${T3CODE_PROJECT_ROOT:-$(git worktree list --porcelain | awk '/^worktree /{print $2; exit}')}"
for f in .env .env.local; do
  [ -e "$f" ] || { [ -f "$main_root/$f" ] && [ "$main_root" != "$PWD" ] && ln -s "$main_root/$f" "$f"; } || true
done

scripts/get-tools.sh

# A stale lockfile must fail here, not be rewritten by an agent halfway through a task.
if command -v bun >/dev/null; then (cd web && bun install --frozen-lockfile)
else echo "setup: no bun here, so web/ is not ready. Install it: https://bun.sh"; fi
[ -f rust/Cargo.toml ] && (cd rust && cargo fetch --locked)

echo "setup: ready"
