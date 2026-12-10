#!/usr/bin/env bash
# M3 step 5's corpus case (PLAN.md §12.2, ADR 0031): CloudNativePG's
# release manifest, unchanged, against `kubemu up --executor real`. Run as
# root after building as the user:
#   cargo build -q -p kubemu-cli
#   sudo -E KUBECTL="$(mise which kubectl)" scripts/cloudnative-pg-check.sh
# Checks: the manifest (sha256-pinned) server-side applies and the operator
# rolls out with its HTTPS probes; a three-instance Cluster (Postgres image
# pinned by digest) admitted through the operator's webhooks becomes
# healthy; a row written through `pg-rw` is read on `pg-ro` from a replica;
# a switchover and a deleted primary pod recover with the row intact;
# deleting the Cluster leaves nothing in its namespace, no PVs and no
# volume directories; the operator never restarted (it loses its Lease if
# pods cannot reach the API server).
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/compat.sh

if [[ $(id -u) != 0 ]]; then
  echo "needs root: sudo -E $0" >&2
  exit 1
fi
KUBECTL=${KUBECTL:-kubectl}
KUBEMU=${KUBEMU:-target/debug/kubemu}
case_dir=testing/corpus/cloudnative-pg
VERSION=$(cat "$case_dir/VERSION")
work=$(mktemp -d)
state="$work/state"
volumes="$work/volumes"
log="$work/up.log"
export KUBECONFIG="$work/kubeconfig"
export KUBECACHEDIR="$work/kube-cache"
# CIDRs of its own, so it runs beside the other privileged checks.
"$KUBEMU" up --executor real --state-dir "$state" --volume-dir "$volumes" --port 0 \
  --cluster cnpg --pod-cidr 10.86.0.0/16 --service-cidr 10.87.0.0/16 \
  --kubeconfig "$KUBECONFIG" 2>"$log" &
pid=$!
cleanup() {
  kill -INT $pid 2>/dev/null || true
  wait $pid 2>/dev/null || true
  for _ in $(seq 40); do pgrep -x kubemu-zygote >/dev/null || break; sleep 0.25; done
  rm -rf "$work"
}
trap 'compat_finish $?; cleanup' EXIT
for _ in $(seq 100); do grep -q serving "$log" && break; sleep 0.1; done
grep -q serving "$log" || { cat "$log"; exit 1; }

k() { "$KUBECTL" "$@"; }
fail() {
  exec >&2 # Also from psql's command substitutions.
  echo "CLOUDNATIVE-PG FAIL: $*"
  cat "$log"
  k get pods,jobs,pvc,svc -A -o wide || true
  k -n app get cluster pg -o yaml 2>/dev/null | sed -n '/^status:/,$p' || true
  k get events -A --sort-by=.lastTimestamp 2>/dev/null | tail -40 || true
  k -n cnpg-system logs deploy/cnpg-controller-manager --tail 80 || true
  exit 1
}
wait_for() {
  local secs=$1 what=$2
  shift 2
  for _ in $(seq $((secs * 4))); do "$@" >/dev/null 2>&1 && return; sleep 0.25; done
  fail "timed out waiting for $what"
}
cluster() { k -n app get cluster pg -o jsonpath="{$1}"; }
healthy() {
  [ "$(cluster .status.readyInstances)" = 3 ] &&
    [ "$(cluster .status.phase)" = "Cluster in healthy state" ] &&
    { [ -z "${1:-}" ] || [ "$(cluster .status.currentPrimary)" = "$1" ]; }
}
image=$(sed -n 's/^  imageName: //p' "$case_dir/cluster.yaml")
# Runs SQL in a throwaway pod as the app user; prints psql's output.
psql() {
  local host=$1 sql=$2 pw name
  pw=$(k -n app get secret pg-app -o jsonpath='{.data.password}' | base64 -d)
  # Called in command substitutions, so no counter: a random name.
  name="psql-$RANDOM$RANDOM"
  k -n app run "$name" --image="$image" --restart=Never --env="PGPASSWORD=$pw" \
    --command -- psql -h "$host" -U app app -v ON_ERROR_STOP=1 -Atc "$sql" >/dev/null
  wait_for 120 "$name to finish" eval "k -n app get pod $name -o jsonpath='{.status.phase}' | grep -qE 'Succeeded|Failed'"
  [ "$(k -n app get pod "$name" -o jsonpath='{.status.phase}')" = Succeeded ] ||
    fail "psql against $host: $(k -n app logs "$name" 2>&1)"
  k -n app logs "$name"
  k -n app delete pod "$name" --wait=false >/dev/null
}

compat_scenario cloudnative-pg-install
curl -fsSL -o "$work/cnpg-$VERSION.yaml" \
  "https://github.com/cloudnative-pg/cloudnative-pg/releases/download/v$VERSION/cnpg-$VERSION.yaml" ||
  fail "downloading the release manifest"
(cd "$work" && sha256sum -c --quiet "$OLDPWD/$case_dir/cnpg-$VERSION.yaml.sha256") ||
  fail "the release manifest's sha256 changed"
k apply --server-side -f "$work/cnpg-$VERSION.yaml" >/dev/null || fail "applying the manifest"
# 10 minutes: ghcr.io can take minutes per image.
k -n cnpg-system rollout status deploy/cnpg-controller-manager --timeout 10m >/dev/null ||
  fail "the operator did not roll out"

compat_scenario cloudnative-pg-cluster
k create namespace app >/dev/null
# The operator's webhooks answer once its certificate is injected; retry
# until they admit the Cluster.
wait_for 120 "the webhooks to admit the Cluster" k apply -f "$case_dir/cluster.yaml"
# 15 minutes: the Postgres image is about 260 MB compressed.
wait_for 900 "a healthy three-instance Cluster" healthy
[ "$(psql pg-rw 'create table t(x int); insert into t values (42)')" = "$(printf 'CREATE TABLE\nINSERT 0 1')" ] ||
  fail "writing through pg-rw"
# A replica applies the write within the streaming lag.
read_replica() { [ "$(psql pg-ro 'select x, pg_is_in_recovery() from t')" = "42|t" ]; }
for _ in $(seq 10); do read_replica && break; sleep 1; done
read_replica || fail "the row is not on a replica through pg-ro"

compat_scenario cloudnative-pg-failover
primary=$(cluster .status.currentPrimary)
target=$( [ "$primary" = pg-2 ] && echo pg-3 || echo pg-2 )
# What `kubectl cnpg promote` does.
now=$(date -u +%Y-%m-%dT%H:%M:%S.000000Z)
k -n app patch cluster pg --subresource=status --type merge -p "{\"status\":{\"targetPrimary\":\"$target\",\"targetPrimaryTimestamp\":\"$now\",\"phase\":\"Switchover in progress\",\"phaseReason\":\"Switching over to $target\"}}" >/dev/null ||
  fail "requesting a switchover"
wait_for 180 "the switchover to $target" healthy "$target"
k -n app delete pod "$target" --wait=false >/dev/null
wait_for 30 "a failover away from $target" eval "[ \"\$(cluster .status.currentPrimary)\" != $target ]"
wait_for 300 "the Cluster to recover from the deleted primary" healthy
[ "$(psql pg-rw 'select count(*) from t where x = 42')" = 1 ] || fail "the row did not survive the failover"

compat_scenario cloudnative-pg-delete
k -n app delete cluster pg --timeout 120s >/dev/null || fail "deleting the Cluster"
left() {
  k api-resources --verbs=list --namespaced -o name | grep -vE '^events(\.events\.k8s\.io)?$' |
    xargs -n1 "$KUBECTL" -n app get --ignore-not-found -o name 2>/dev/null |
    grep -vE '^(configmap/kube-root-ca.crt|serviceaccount/default|pod/psql-[0-9]+)$' || true
  k get pv -o name
  ls "$volumes/cnpg" 2>/dev/null | grep '^pvc-' || true
}
nothing_left() { [ -z "$(left)" ]; }
for _ in $(seq 240); do nothing_left && break; sleep 0.25; done
nothing_left || fail "left after deleting the Cluster: $(left | tr '\n' ' ')"
restarts=$(k -n cnpg-system get pods -l app.kubernetes.io/name=cloudnative-pg \
  -o jsonpath='{range .items[*]}{.status.containerStatuses[*].restartCount}{"\n"}{end}' | sort -u)
[ "$restarts" = 0 ] || fail "the operator restarted ($restarts times)"
echo "cloudnative-pg check passed: the operator with its webhooks and HTTPS probes, a healthy three-instance Cluster, a write read on a replica, a switchover and a failover, a clean deletion"
