#!/usr/bin/env bash
# Server-side apply on a custom resource: two managers, a conflict, a list
# key's default, empty maps, /status reset fields, /scale through
# specReplicasPath and a refused unconditional update. Prints a normalized
# trace to compare between kubemu and kind. Run with KUBECONFIG set.
set -euo pipefail
: "${KUBECONFIG:?provide the disposable cluster kubeconfig}"
log=$(mktemp)
kubectl proxy --port=0 >"$log" 2>&1 &
proxy=$!
trap 'kill $proxy 2>/dev/null; rm -f "$log"' EXIT
for _ in $(seq 50); do grep -q 'Starting to serve' "$log" && break; sleep 0.1; done
port=$(sed -n 's/.*127.0.0.1:\([0-9]*\).*/\1/p' "$log")
B=http://127.0.0.1:$port
req() { # method path content-type body
  local out code
  out=$(curl -s -w '\n%{http_code}' -X "$1" -H "Content-Type: $3" --data-binary "$4" "$B$2")
  code=$(tail -n1 <<<"$out")
  body=$(sed '$d' <<<"$out")
  jq -cS --arg c "$code" --arg step "$1 $2" '{step:$step,code:($c|tonumber),message:(if .kind=="Status" then .message else null end),spec:(if .kind=="Status" then null else .spec end),status:(if .kind=="Status" then null else .status end),labels:.metadata.labels,mf:([.metadata.managedFields[]? | {manager,operation,subresource,fieldsV1}] | sort_by(.manager,.subresource))}' <<<"$body"
}
crd='{"apiVersion":"apiextensions.k8s.io/v1","kind":"CustomResourceDefinition","metadata":{"name":"gadgets.example.org"},"spec":{"group":"example.org","names":{"kind":"Gadget","plural":"gadgets"},"scope":"Namespaced","versions":[{"name":"v1","served":true,"storage":true,"subresources":{"status":{},"scale":{"specReplicasPath":".spec.size","statusReplicasPath":".status.size"}},"schema":{"openAPIV3Schema":{"type":"object","properties":{"spec":{"type":"object","properties":{"size":{"type":"integer"},"labels":{"type":"object","additionalProperties":{"type":"string"}},"ports":{"type":"array","x-kubernetes-list-type":"map","x-kubernetes-list-map-keys":["name","protocol"],"items":{"type":"object","required":["name"],"properties":{"name":{"type":"string"},"protocol":{"type":"string","default":"TCP"},"port":{"type":"integer"}}}}}},"status":{"type":"object","properties":{"ready":{"type":"boolean"},"size":{"type":"integer"}}}}}}}]}}'
curl -s -X POST -H 'Content-Type: application/json' --data-binary "$crd" "$B/apis/apiextensions.k8s.io/v1/customresourcedefinitions" >/dev/null
for _ in $(seq 50); do curl -sf "$B/apis/example.org/v1/namespaces/default/gadgets" >/dev/null && break; sleep 0.2; done
sleep 2
P=/apis/example.org/v1/namespaces/default/gadgets/g
A=application/apply-patch+yaml
g() { echo "{\"apiVersion\":\"example.org/v1\",\"kind\":\"Gadget\",\"metadata\":{\"name\":\"g\"${2:-}},\"spec\":$1${3:-}}"; }
req PATCH "$P?fieldManager=alice" $A "$(g '{"size":1,"labels":{},"ports":[{"name":"http","port":80}]}')"
req PATCH "$P?fieldManager=alice" $A "$(g '{"size":1,"labels":{},"ports":[{"name":"http","port":80}]}')"
req PATCH "$P?fieldManager=bob" $A "$(g '{"ports":[{"name":"http","port":81}]}')"
req PATCH "$P?fieldManager=bob" $A "$(g '{"ports":[{"name":"dns","protocol":"UDP","port":53}]}')"
req PATCH "$P?fieldManager=alice" $A "$(g '{"size":1,"labels":{},"ports":[{"name":"http","port":80}]}' '' ',"status":{"ready":true}')"
req PATCH "$P/status?fieldManager=ctrl" $A "$(g '{"size":9}' ',"labels":{"x":"y"}' ',"status":{"ready":true}')"
req PATCH "$P/scale?fieldManager=hpa" application/merge-patch+json '{"spec":{"replicas":3}}' | jq -c '{step,code,message}'
req GET "$P" application/json '' 
req PUT "$P" application/json "$(g '{"size":4}')"
