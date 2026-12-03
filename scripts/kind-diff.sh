#!/usr/bin/env bash
# Trace differential against kind (README §10, §12.4, issue #5): runs the same
# short kubectl workflows against `kubemu up` and a kind cluster and compares
# what a client sees. Each step records one normalized observation as
#   scenario | step | value
# and the traces are compared in order; a mismatch names the scenario, the
# step, kind's value (expected) and kubemu's (observed).
#
#   scripts/kind-diff.sh                    # kubemu vs a fresh kind cluster
#   KIND_KUBECONFIG=FILE scripts/kind-diff.sh   # vs an existing cluster
#   KIND_TRACE=FILE scripts/kind-diff.sh    # vs a saved kind trace (no Docker)
#   scripts/kind-diff.sh --kubemu-only      # print kubemu's trace only
#
# Traces are written to $TRACE_DIR (default target/kind-diff). Needs kubectl,
# kind and jq; kind needs Docker. Uses the kubectl and kind pinned in mise.toml.
set -euo pipefail
cd "$(dirname "$0")/.."

KUBECTL=${KUBECTL:-$(mise which kubectl)}
TRACE_DIR=${TRACE_DIR:-target/kind-diff}
kubemu_only=false
[[ ${1:-} == --kubemu-only ]] && kubemu_only=true
mkdir -p "$TRACE_DIR"
work=$(mktemp -d)
cleanup=("rm -rf '$work'")
trap 'for c in "${cleanup[@]}"; do eval "$c" || true; done' EXIT

# Generated values: UIDs, timestamps, IPs (the CIDRs differ by design).
normalize() {
  sed -E \
    -e 's/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/<uid>/g' \
    -e 's/[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:]{8}(\.[0-9]+)?Z/<time>/g' \
    -e 's/\b[0-9]{1,3}(\.[0-9]{1,3}){3}\b/<ip>/g' |
    tr '\n' ';' | sed 's/;$//'
}

# run_scenarios KUBECONFIG TRACE
run_scenarios() {
  local kc=$1 out=$2 scenario=""
  : >"$out"
  k() { KUBECONFIG=$kc "$KUBECTL" "$@" 2>&1; }
  # obs STEP VALUE: one observation; a failed command records its message.
  obs() { printf '%s | %s | %s\n' "$scenario" "$1" "$(normalize <<<"$2")" >>"$out"; }
  same() { if [[ $1 == "$2" ]]; then echo same; else echo changed; fi; }

  # ConfigMap reapply: apply, unchanged apply, changed apply.
  scenario=configmap-reapply
  local ns=diff-cm
  cat >"$work/cm.yaml" <<YAML
apiVersion: v1
kind: Namespace
metadata: {name: $ns}
---
apiVersion: v1
kind: ConfigMap
metadata: {name: settings, namespace: $ns, labels: {app: diff}}
data: {mode: fast}
YAML
  obs "first apply" "$(k apply -f "$work/cm.yaml")"
  local uid rv
  uid=$(k -n $ns get cm settings -o jsonpath='{.metadata.uid}')
  rv=$(k -n $ns get cm settings -o jsonpath='{.metadata.resourceVersion}')
  obs "unchanged apply" "$(k apply -f "$work/cm.yaml")"
  obs "resourceVersion after unchanged apply" "$(same "$rv" "$(k -n $ns get cm settings -o jsonpath='{.metadata.resourceVersion}')")"
  sed -i 's/mode: fast/mode: slow/' "$work/cm.yaml"
  obs "changed apply" "$(k apply -f "$work/cm.yaml")"
  obs "data after changed apply" "$(k -n $ns get cm settings -o jsonpath='{.data}')"
  obs "uid after changed apply" "$(same "$uid" "$(k -n $ns get cm settings -o jsonpath='{.metadata.uid}')")"
  obs "resourceVersion after changed apply" "$(same "$rv" "$(k -n $ns get cm settings -o jsonpath='{.metadata.resourceVersion}')")"
  obs "last-applied data" "$(k -n $ns apply view-last-applied cm settings -o json | jq -c .data)"
  obs "metadata keys" "$(k -n $ns get cm settings -o json | jq -c '.metadata | keys')"
  obs "labels" "$(k -n $ns get cm settings -o jsonpath='{.metadata.labels}')"
  obs "replace with a stale resourceVersion" "$(k -n $ns get cm settings -o json | jq --arg rv "$rv" '.metadata.resourceVersion = $rv | .data.mode = "stale"' | k replace -f -)"
  obs "get missing" "$(k -n $ns get cm missing)"

  # Service IP retention: reapply, replace and a rejected IP change.
  scenario=service-ip
  ns=diff-svc
  cat >"$work/svc.yaml" <<YAML
apiVersion: v1
kind: Namespace
metadata: {name: $ns}
---
apiVersion: v1
kind: Service
metadata: {name: web, namespace: $ns}
spec:
  selector: {app: web}
  ports: [{name: http, port: 8080, targetPort: 80}]
YAML
  obs "apply" "$(k apply -f "$work/svc.yaml")"
  local ip
  ip=$(k -n $ns get svc web -o jsonpath='{.spec.clusterIP}')
  obs "clusterIP is clusterIPs[0]" "$(same "$ip" "$(k -n $ns get svc web -o jsonpath='{.spec.clusterIPs[0]}')")"
  obs "defaulted spec" "$(k -n $ns get svc web -o json | jq -c '.spec | del(.clusterIP, .clusterIPs)')"
  sed -i 's/port: 8080/port: 9090/' "$work/svc.yaml"
  obs "changed apply" "$(k apply -f "$work/svc.yaml")"
  obs "clusterIP after apply" "$(same "$ip" "$(k -n $ns get svc web -o jsonpath='{.spec.clusterIP}')")"
  obs "ports after apply" "$(k -n $ns get svc web -o jsonpath='{.spec.ports}')"
  obs "replace" "$(k -n $ns get svc web -o json | jq '.metadata.labels = {tier: "fe"}' | k replace -f -)"
  obs "clusterIP after replace" "$(same "$ip" "$(k -n $ns get svc web -o jsonpath='{.spec.clusterIP}')")"
  obs "replace without clusterIP" "$(k -n $ns get svc web -o json | jq 'del(.spec.clusterIP, .spec.clusterIPs)' | k replace -f -)"
  obs "clusterIP after replace without it" "$(same "$ip" "$(k -n $ns get svc web -o jsonpath='{.spec.clusterIP}')")"
  obs "patch clusterIP" "$(k -n $ns patch svc web --type=merge -p '{"spec":{"clusterIP":"10.0.0.250","clusterIPs":["10.0.0.250"]}}')"
  obs "clusterIP after rejected patch" "$(same "$ip" "$(k -n $ns get svc web -o jsonpath='{.spec.clusterIP}')")"

  # Deployment image change and rollback. Pause images: kind's nodes have one,
  # and they run without a command.
  scenario=deployment-rollback
  ns=diff-deploy
  k create ns $ns >/dev/null
  obs "create" "$(k -n $ns create deployment web --image=registry.k8s.io/pause:3.9 --replicas=2)"
  obs "rollout status" "$(k -n $ns rollout status deploy web --timeout=120s >/dev/null && echo ok)"
  local dj='{.spec.template.spec.containers[0].image} gen={.metadata.generation} observed={.status.observedGeneration} rev={.metadata.annotations.deployment\.kubernetes\.io/revision} replicas={.status.replicas} updated={.status.updatedReplicas} ready={.status.readyReplicas} available={.status.availableReplicas}'
  obs "after create" "$(k -n $ns get deploy web -o jsonpath="$dj")"
  obs "set image" "$(k -n $ns set image deploy web pause=registry.k8s.io/pause:3.10)"
  obs "rollout status after set image" "$(k -n $ns rollout status deploy web --timeout=120s >/dev/null && echo ok)"
  obs "after set image" "$(k -n $ns get deploy web -o jsonpath="$dj")"
  obs "replicasets after set image" "$(k -n $ns get rs -o json | jq -c '[.items[] | {image: .spec.template.spec.containers[0].image, replicas: .spec.replicas, rev: .metadata.annotations["deployment.kubernetes.io/revision"]}] | sort_by(.rev)')"
  obs "rollout history" "$(k -n $ns rollout history deploy web | awk 'NR>2 && NF {print $1}')"
  obs "rollout undo" "$(k -n $ns rollout undo deploy web)"
  obs "rollout status after undo" "$(k -n $ns rollout status deploy web --timeout=120s >/dev/null && echo ok)"
  obs "after undo" "$(k -n $ns get deploy web -o jsonpath="$dj")"
  obs "replicasets after undo" "$(k -n $ns get rs -o json | jq -c '[.items[] | {image: .spec.template.spec.containers[0].image, replicas: .spec.replicas, rev: .metadata.annotations["deployment.kubernetes.io/revision"]}] | sort_by(.rev)')"
  obs "rollout history after undo" "$(k -n $ns rollout history deploy web | awk 'NR>2 && NF {print $1}')"
  obs "conditions" "$(k -n $ns get deploy web -o json | jq -c '[.status.conditions[] | {type, status, reason}] | sort_by(.type)')"

  # Server-side apply: two managers, a conflict, force, ownership moving,
  # diff, dry run, and kubectl's client-side to server-side migration.
  scenario=server-side-apply-sequence
  ns=diff-ssa
  k create ns $ns >/dev/null
  cat >"$work/ssa.yaml" <<YAML
apiVersion: v1
kind: ConfigMap
metadata: {name: owned, namespace: $ns}
data: {a: "1", b: "2"}
YAML
  mf() { k -n $ns get cm owned -o json --show-managed-fields | jq -c '[.metadata.managedFields[] | {manager, operation, fieldsV1}] | sort_by(.manager)'; }
  obs "apply as alice" "$(k apply --server-side --field-manager=alice -f "$work/ssa.yaml")"
  rv=$(k -n $ns get cm owned -o jsonpath='{.metadata.resourceVersion}')
  obs "reapply as alice" "$(k apply --server-side --field-manager=alice -f "$work/ssa.yaml")"
  obs "resourceVersion after reapply" "$(same "$rv" "$(k -n $ns get cm owned -o jsonpath='{.metadata.resourceVersion}')")"
  sed 's/a: "1"/a: "9"/' "$work/ssa.yaml" >"$work/ssa-bob.yaml"
  obs "conflicting apply as bob" "$(k apply --server-side --field-manager=bob -f "$work/ssa-bob.yaml")"
  obs "dry-run force as bob" "$(k apply --server-side --field-manager=bob --force-conflicts --dry-run=server -o jsonpath='{.data}' -f "$work/ssa-bob.yaml")"
  obs "data after dry run" "$(k -n $ns get cm owned -o jsonpath='{.data}')"
  obs "diff" "$(k diff --server-side --field-manager=bob --force-conflicts -f "$work/ssa-bob.yaml" | grep '^[-+] ' || true)"
  obs "force apply as bob" "$(k apply --server-side --field-manager=bob --force-conflicts -f "$work/ssa-bob.yaml")"
  obs "managed fields after force" "$(mf)"
  printf 'apiVersion: v1\nkind: ConfigMap\nmetadata: {name: owned, namespace: %s}\ndata: {a: "9"}\n' $ns >"$work/ssa-bob.yaml"
  obs "shared apply as bob" "$(k apply --server-side --field-manager=bob -f "$work/ssa-bob.yaml")"
  printf 'apiVersion: v1\nkind: ConfigMap\nmetadata: {name: owned, namespace: %s}\n' $ns >"$work/ssa-alice.yaml"
  obs "alice drops her fields" "$(k apply --server-side --field-manager=alice -f "$work/ssa-alice.yaml")"
  obs "data after alice drops" "$(k -n $ns get cm owned -o jsonpath='{.data}')"
  obs "update by kubectl-edit" "$(k -n $ns patch cm owned --type=merge -p '{"data":{"c":"3"}}')"
  obs "managed fields after update" "$(mf)"
  cat >"$work/csa.yaml" <<YAML
apiVersion: v1
kind: ConfigMap
metadata: {name: migrated, namespace: $ns}
data: {x: "1"}
YAML
  obs "client-side apply" "$(k apply -f "$work/csa.yaml")"
  obs "server-side apply after client-side" "$(k apply --server-side -f "$work/csa.yaml")"
  obs "migrated managers" "$(k -n $ns get cm migrated -o json --show-managed-fields | jq -c '[.metadata.managedFields[] | {manager, operation}] | sort_by(.manager)')"
  printf 'apiVersion: apps/v1\nkind: Deployment\nmetadata: {name: web, namespace: %s}\nspec: {replicas: 3}\n' $ns >"$work/ssa-deploy.yaml"
  obs "apply creating an invalid object" "$(k apply --server-side -f "$work/ssa-deploy.yaml")"

  # Watch order: one ConfigMap's history replayed from a list's
  # resourceVersion, so the events are fixed whatever the timing.
  scenario=watch-order
  ns=diff-watch
  k create ns $ns >/dev/null
  local from
  from=$(k get --raw "/api/v1/namespaces/$ns/configmaps" | jq -r .metadata.resourceVersion)
  k -n $ns create cm settings --from-literal=mode=fast >/dev/null
  k -n $ns patch cm settings --type=merge -p '{"data":{"mode":"patched"}}' >/dev/null
  k -n $ns get cm settings -o json | jq '.data.mode = "replaced"' | k replace -f - >/dev/null
  k -n $ns delete cm settings >/dev/null
  k get --raw "/api/v1/namespaces/$ns/configmaps?watch=1&fieldSelector=metadata.name%3Dsettings&resourceVersion=$from&timeoutSeconds=3" >"$work/watch" || true
  local i=0 prev=$from line
  while IFS= read -r line; do
    i=$((i + 1))
    local rvn
    rvn=$(jq -r '.object.metadata.resourceVersion' <<<"$line")
    obs "event $i" "$(jq -c '{type, name: .object.metadata.name, mode: .object.data.mode}' <<<"$line" 2>/dev/null || echo "$line") rv:$( ((rvn > prev)) && echo increasing || echo "not increasing")"
    prev=$rvn
  done <"$work/watch"
  obs "event count" "$i"
}

# kubemu
cargo build -q -p kubemu-cli
kubemu_kc="$work/kubemu.kubeconfig"
target/debug/kubemu up --executor sim --port 0 --cluster kind-diff --kubeconfig "$kubemu_kc" 2>"$work/up.log" &
kpid=$!
cleanup+=("kill $kpid")
for _ in $(seq 100); do grep -q serving "$work/up.log" && break; sleep 0.1; done
grep -q serving "$work/up.log" || { cat "$work/up.log"; exit 1; }
run_scenarios "$kubemu_kc" "$TRACE_DIR/kubemu.trace"
if $kubemu_only; then
  cat "$TRACE_DIR/kubemu.trace"
  exit 0
fi

# kind
if [[ -n ${KIND_TRACE:-} ]]; then
  [[ $KIND_TRACE -ef $TRACE_DIR/kind.trace ]] || cp "$KIND_TRACE" "$TRACE_DIR/kind.trace"
else
  kind_kc=${KIND_KUBECONFIG:-}
  if [[ -z $kind_kc ]]; then
    KIND=${KIND:-$(mise which kind)}
    kind_kc="$work/kind.kubeconfig"
    "$KIND" create cluster --name kubemu-diff --kubeconfig "$kind_kc" --wait 120s
    cleanup+=("'$KIND' delete cluster --name kubemu-diff --kubeconfig '$kind_kc'")
  fi
  run_scenarios "$kind_kc" "$TRACE_DIR/kind.trace"
fi

# Compare step by step, keyed by scenario and step, in kind's order.
mismatches=$(awk -F' \\| ' '
  NR == FNR { key = $1 " | " $2; kind[key] = $3; order[++n] = key; next }
  { key = $1 " | " $2; kubemu[key] = $3; seen[key] = 1 }
  END {
    for (i = 1; i <= n; i++) {
      key = order[i]; split(key, p, " \\| ")
      got = (key in seen) ? kubemu[key] : "<step missing>"
      if (got != kind[key]) printf "MISMATCH scenario=%s step=%s\n  expected (kind):   %s\n  observed (kubemu): %s\n", p[1], p[2], kind[key], got
    }
    for (key in seen) if (!(key in kind)) { split(key, p, " \\| "); printf "MISMATCH scenario=%s step=%s\n  expected (kind):   <step missing>\n  observed (kubemu): %s\n", p[1], p[2], kubemu[key] }
  }' "$TRACE_DIR/kind.trace" "$TRACE_DIR/kubemu.trace")
steps=$(wc -l <"$TRACE_DIR/kind.trace")
# Per-scenario verdicts for the compatibility report (scripts/compat.sh).
if [[ -n ${COMPAT_RESULTS:-} ]]; then
  for s in $(awk -F' \\| ' '!seen[$1]++ { print $1 }' "$TRACE_DIR/kind.trace"); do
    if grep -q "^MISMATCH scenario=$s " <<<"$mismatches"; then v=diverged; else v=passed; fi
    echo "$s $v" >>"$COMPAT_RESULTS"
  done
fi
if [[ -n $mismatches ]]; then
  echo "$mismatches"
  echo "kind diff: $(grep -c '^MISMATCH' <<<"$mismatches") of $steps steps differ (traces in $TRACE_DIR)"
  exit 1
fi
echo "kind diff: ok ($steps steps agree; traces in $TRACE_DIR)"
