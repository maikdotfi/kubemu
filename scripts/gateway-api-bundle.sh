#!/usr/bin/env bash
# Downloads Gateway API's standard bundle (testing/corpus/gateway-api:
# VERSION, sha256-pinned; ADR 0040) to DEST and checks it.
#   scripts/gateway-api-bundle.sh DEST
set -euo pipefail
dest=$1
corpus="$(cd "$(dirname "$0")/.." && pwd)/testing/corpus/gateway-api"
version=$(cat "$corpus/VERSION")
curl -fsSL -o "$dest" \
  "https://github.com/kubernetes-sigs/gateway-api/releases/download/$version/standard-install.yaml" || {
  echo "downloading Gateway API $version failed" >&2
  exit 1
}
want=$(cut -d' ' -f1 "$corpus/standard-install.yaml.sha256")
got=$(sha256sum "$dest" | cut -d' ' -f1)
[ "$got" = "$want" ] || {
  echo "Gateway API's $version bundle changed: sha256 $got, want $want" >&2
  exit 1
}
