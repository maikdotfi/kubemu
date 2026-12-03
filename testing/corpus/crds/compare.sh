#!/usr/bin/env bash
# Install the pinned CRDs into two fresh disposable clusters, then compare the
# documented objects and invalid variants, then a server-side apply sequence
# on a custom resource. Requires kubectl, curl, yq and jq.
set -euo pipefail
if [[ $# != 2 ]]; then echo "usage: $0 KUBEMU_KUBECONFIG KIND_KUBECONFIG" >&2; exit 2; fi
script_dir=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -fsSL https://github.com/cert-manager/cert-manager/releases/download/v1.19.1/cert-manager.crds.yaml >"$work/cert.yaml"
curl -fsSL https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/v1.27.1/releases/cnpg-1.27.1.yaml >"$work/cnpg.yaml"
yq -N -o=json -I=0 'select(.kind == "CustomResourceDefinition")' "$work/cert.yaml" "$work/cnpg.yaml" |
  jq -sc '{apiVersion:"v1",kind:"List",items:.}' >"$work/crds.json"
jq -e '.items | length == 16' "$work/crds.json" >/dev/null
run() {
  export KUBECONFIG=$1
  kubectl create -f "$work/crds.json" >&2
  kubectl wait --for=condition=Established --timeout=60s -f "$work/crds.json" >&2
  "$script_dir/admission.sh"
  "$script_dir/ssa.sh"
}
run "$2" >"$work/kind"
run "$1" >"$work/kubemu"
diff -u "$work/kind" "$work/kubemu"
