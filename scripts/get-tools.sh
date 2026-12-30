#!/usr/bin/env bash
# Puts the tools that a build needs and cargo cannot fetch in .tools/, each at one version with a checked
# digest. Safe to run again: it does nothing when they are there.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

# protoc, for etcd-client. See rust/.cargo/config.toml.
version=37.1
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64)  file="protoc-$version-linux-x86_64.zip";  sha=46f17ec11a31c78aee697c1e588924b8a3c85d72ffbd10690f6b617a331e4bd8 ;;
  Linux-aarch64) file="protoc-$version-linux-aarch_64.zip"; sha=9a7af4dd2e1fbfd72d84cf8c98733198d0aae28966871e57dca5e90236cc7462 ;;
  *) echo "get-tools: no pinned protoc for $(uname -s) $(uname -m). Install protoc $version and set PROTOC to its path." >&2; exit 1 ;;
esac
[ "$(cat .tools/protoc/version 2>/dev/null)" = "$file" ] && [ -x .tools/protoc/bin/protoc ] && exit 0
new="$(mktemp -d)"; trap 'rm -rf "$new"' EXIT
curl -fsSL --retry 3 -o "$new/protoc.zip" "https://github.com/protocolbuffers/protobuf/releases/download/v$version/$file"
echo "$sha  $new/protoc.zip" | sha256sum --check --quiet
mkdir -p "$new/protoc" .tools
python3 -I -m zipfile -e "$new/protoc.zip" "$new/protoc"
chmod +x "$new/protoc/bin/protoc"
echo "$file" > "$new/protoc/version"
rm -rf .tools/protoc && mv "$new/protoc" .tools/protoc
echo "get-tools: protoc $version"
