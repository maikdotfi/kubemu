#!/usr/bin/env bash
# Run against a disposable cluster with the two operators' CRDs installed.
# Compare the output from kubemu and kind. Writes are all dry-run.
set -euo pipefail
: "${KUBECONFIG:?provide the disposable cluster kubeconfig}"
probe() {
  local plural=$1 path=$2 specimen=$3
  local code=0
  local response
  response=$(kubectl create --raw "$path?dryRun=All" -f - <<<"$specimen" 2>&1) || code=$?
  if (( code == 0 )); then
    jq -cS --arg plural "$plural" '{resource:$plural,spec}' <<<"$response"
  elif [[ $response == *Invalid* || $response == *invalid* ]]; then
    jq -nc --arg plural "$plural" '{resource:$plural,error:"Invalid"}'
  else
    echo "$response" >&2
    return "$code"
  fi
}
# https://cert-manager.io/docs/configuration/selfsigned/#deployment
issuer='{"apiVersion":"cert-manager.io/v1","kind":"ClusterIssuer","metadata":{"name":"selfsigned-cluster-issuer"},"spec":{"selfSigned":{}}}'
# https://github.com/cloudnative-pg/cloudnative-pg/blob/v1.27.1/docs/src/samples/cluster-example.yaml
cluster='{"apiVersion":"postgresql.cnpg.io/v1","kind":"Cluster","metadata":{"name":"cluster-example"},"spec":{"instances":3,"storage":{"size":"1Gi"}}}'
probe clusterissuers /apis/cert-manager.io/v1/clusterissuers "$issuer"
probe clusterissuers /apis/cert-manager.io/v1/clusterissuers "$(jq '.spec.selfSigned = false' <<<"$issuer")"
probe clusters /apis/postgresql.cnpg.io/v1/namespaces/default/clusters "$cluster"
probe clusters /apis/postgresql.cnpg.io/v1/namespaces/default/clusters "$(jq '.spec.instances = 0' <<<"$cluster")"
