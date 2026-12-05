#!/usr/bin/env bash
# M2's exit criterion: the reference chart
# (testing/corpus/reference-app: PostgREST over a Postgres StatefulSet with
# a PVC, credentials from a Secret, an Ingress) installs with Helm against
# `kubemu up --executor real` and serves traffic through the built-in
# ingress. Run as root after building as the user:
#   cargo build -q -p kubemu-cli
#   sudo -E KUBECTL="$(mise which kubectl)" HELM="$(mise which helm)" scripts/reference-app-check.sh
# Checks: a request through the ingress port is answered by Postgres (its
# version and start time, a row the init script wrote); a row written
# through the ingress is read back with psql in the database pod (kubectl
# exec), survives the database pod being recreated (the PVC), and is
# served over kubectl port-forward; kubectl logs shows the app's schema
# cache; a fork of a snapshot (ADR 0032, 0033, #35) serves the app beside
# its parent on the same addresses, through its own ingress, from its own
# copy of the data, and `kubemu down` removes it; `helm uninstall` leaves
# no object, volume, volume directory, pod directory or mount behind.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/compat.sh

if [[ $(id -u) != 0 ]]; then
  echo "needs root: sudo -E $0" >&2
  exit 1
fi
KUBECTL=${KUBECTL:-kubectl}
HELM=${HELM:-helm}
KUBEMU=${KUBEMU:-target/debug/kubemu}
CHART=testing/corpus/reference-app
# CIDRs of its own, so it runs beside scripts/real-pod-check.sh and the
# bench (`mise run ci` runs them at once).
work=$(mktemp -d)
state="$work/state"
vols="$work/volumes"
log="$work/up.log"
export KUBECONFIG="$work/kubeconfig"
# Run as root with the user's $HOME: keep kubectl's and helm's caches out
# of it, or they are left root-owned.
export KUBECACHEDIR="$work/kube-cache" HELM_CACHE_HOME="$work/helm-cache" \
  HELM_CONFIG_HOME="$work/helm-config" HELM_DATA_HOME="$work/helm-data"
"$KUBEMU" up --executor real --state-dir "$state" --volume-dir "$vols" --port 0 \
  --cluster ref --ingress-port 0 --pod-cidr 10.80.0.0/16 --service-cidr 10.81.0.0/16 \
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
iport=$(sed -n 's/^kubemu: ingress on [0-9.]*:\([0-9]*\).*/\1/p' "$log")
aport=$(sed -n 's|^kubemu: cluster "ref" ready, serving on https://[0-9.]*:\([0-9]*\) .*|\1|p' "$log")

k() { "$KUBECTL" "$@"; }
fail() {
  echo "REFERENCE APP FAIL: $*"
  cat "$log" "$work/fork.log" 2>/dev/null
  k get pods -o yaml || true
  for p in $(k get pods -o name 2>/dev/null); do k logs "$p" --all-containers || true; done
  exit 1
}
expect() { [ "$1" = "$2" ] || fail "$3: got '$1', want '$2'"; }
wait_for() {
  local secs=$1 what=$2
  shift 2
  for _ in $(seq $((secs * 4))); do "$@" >/dev/null 2>&1 && return; sleep 0.25; done
  fail "timed out waiting for $what"
}
app() { curl -fsS --max-time 5 -H 'Host: app.test' "$@"; }
psql() { k exec ref-db-0 -- psql -U app -d app -tAc "$1"; }

compat_scenario reference-app-serve
password=$(head -c 12 /dev/urandom | base64 | tr -d '/+=')
"$HELM" install ref "$CHART" --set "postgres.password=$password" >/dev/null ||
  fail "helm install"
expect "$(k get secret ref-db -o jsonpath='{.data.password}' | base64 -d)" "$password" "the Secret"
serving() { app "http://127.0.0.1:$iport/info" | grep -q '"greeting":"hello from postgres"'; }
wait_for 300 "the app to answer through the ingress" serving

# The answer comes from this Postgres: its version and start time.
info=$(app "http://127.0.0.1:$iport/info")
started=$(psql "select pg_postmaster_start_time()" | tr ' ' 'T')
grep -q '"server_version":"17\.' <<<"$info" || fail "server version in $info"
grep -q '"database":"app"' <<<"$info" || fail "database in $info"
grep -q "\"started\":\"${started:0:19}" <<<"$info" || fail "start time $started in $info"
# A write through the ingress, read back by psql in the database pod.
row="written through the ingress at $(date +%s%N)"
app -X POST -H 'Content-Type: application/json' -d "{\"text\": \"$row\"}" \
  "http://127.0.0.1:$iport/greetings" >/dev/null || fail "POST /greetings"
expect "$(psql "select text from greetings where id = 2")" "$row" "psql reads the row"
# Kept on the PVC across a new database pod.
uid=$(k get pod ref-db-0 -o jsonpath='{.metadata.uid}')
k delete pod ref-db-0 --wait=false >/dev/null
recreated() { [ "$(k get pod ref-db-0 -o jsonpath='{.metadata.uid}')" != "$uid" ] && serving; }
wait_for 120 "the database pod recreated and serving again" recreated
has_row() { app "http://127.0.0.1:$iport/greetings?id=eq.2" | grep -qF "$row"; }
wait_for 30 "the row through the ingress after the restart" has_row
# kubectl logs and port-forward on the app.
# Captured first: piped into `grep -q`, kubectl can get SIGPIPE on a long
# log and pipefail fails the check although the line is there (#26).
logs=$(k logs deploy/ref-app -c postgrest) || fail "kubectl logs"
grep -q 'Schema cache loaded' <<<"$logs" || fail "kubectl logs: $logs"
k port-forward deploy/ref-app :3000 >"$work/pf" 2>&1 &
pfpid=$!
for _ in $(seq 50); do grep -q 'Forwarding from 127' "$work/pf" && break; sleep 0.1; done
port=$(sed -n 's/^Forwarding from 127.0.0.1:\([0-9]*\) .*/\1/p' "$work/pf")
[ -n "$port" ] || fail "port-forward did not start: $(cat "$work/pf")"
curl -fsS --max-time 5 "http://127.0.0.1:$port/greetings?id=eq.2" | grep -qF "$row" || fail "port-forward"
kill $pfpid 2>/dev/null || true
wait $pfpid 2>/dev/null || true

compat_scenario reference-app-fork
# Save the cluster, then write in the parent: the fork must not see it.
wait_for 60 "the app serving before the snapshot" serving
"$KUBEMU" snapshot save base --cluster ref --server-port "$aport" 2>>"$work/fork.log" ||
  fail "snapshot save: $(cat "$work/fork.log")"
wait_for 60 "the app serving after the snapshot" serving
later="written after the snapshot at $(date +%s%N)"
app -X POST -H 'Content-Type: application/json' -d "{\"text\": \"$later\"}" \
  "http://127.0.0.1:$iport/greetings" >/dev/null || fail "POST /greetings after the snapshot"
"$KUBEMU" snapshot fork base --to s1 --wait --kubeconfig "$work/s1.kubeconfig" \
  --server-port "$aport" >/dev/null 2>>"$work/fork.log" || fail "snapshot fork: $(cat "$work/fork.log")"
fport=$(sed -n 's/.*cluster s1 forked.*, ingress on [0-9.]*:\([0-9]*\).*/\1/p' "$work/fork.log")
[ -n "$fport" ] || fail "no ingress port for the fork: $(cat "$work/fork.log")"
f() { KUBECONFIG="$work/s1.kubeconfig" "$KUBECTL" "$@"; }
fork_serving() { app "http://127.0.0.1:$fport/greetings?id=eq.2" | grep -qF "$row"; }
wait_for 120 "the fork serving the snapshot's row through its own ingress" fork_serving
# Same pod, IP and Service address as the parent: one network, twice.
for jp in '{.metadata.uid}' '{.status.podIP}'; do
  expect "$(f get pod ref-db-0 -o jsonpath="$jp")" "$(k get pod ref-db-0 -o jsonpath="$jp")" "the fork's ref-db-0 $jp"
done
expect "$(f get svc ref-db -o jsonpath='{.spec.clusterIP}')" "$(k get svc ref-db -o jsonpath='{.spec.clusterIP}')" "the fork's clusterIP"
expect "$(f get pv -o jsonpath='{.items[0].spec.hostPath.path}')" \
  "$vols/s1/$(f get pv -o jsonpath='{.items[0].metadata.name}')" "the fork's volume path"
app "http://127.0.0.1:$fport/greetings" | grep -qF "$later" && fail "the fork sees a row written after its snapshot"
# Writes stay on their side.
mine="written in the fork at $(date +%s%N)"
app -X POST -H 'Content-Type: application/json' -d "{\"text\": \"$mine\"}" \
  "http://127.0.0.1:$fport/greetings" >/dev/null || fail "POST /greetings in the fork"
app "http://127.0.0.1:$fport/greetings" | grep -qF "$mine" || fail "the fork lost its own row"
app "http://127.0.0.1:$iport/greetings" | grep -qF "$mine" && fail "the parent sees the fork's row"
app "http://127.0.0.1:$iport/greetings" | grep -qF "$later" || fail "the parent lost its row"
# kubemu down removes the fork: its pods, overlays, namespace and ports.
"$KUBEMU" down --cluster s1 --server-port "$aport" 2>>"$work/fork.log" || fail "kubemu down: $(cat "$work/fork.log")"
fork_gone() {
  ! curl -fsS --max-time 2 "http://127.0.0.1:$fport/" >/dev/null 2>&1 &&
    [ ! -e "$vols/s1" ] && [ -z "$(ls -A "$state/clusters/s1/pods" 2>/dev/null)" ] &&
    ! ls /run/kubemu/netns | grep -q -- "-s1$" && ! grep -q " $vols/s1" /proc/self/mountinfo
}
wait_for 30 "the fork removed" fork_gone
"$KUBEMU" snapshot delete base --server-port "$aport" 2>>"$work/fork.log" || fail "snapshot delete"
serving || fail "the parent stopped serving after the fork went"

compat_scenario reference-app-uninstall
# helm uninstall leaves nothing: objects, the claim, its volume and its
# directory (ADR 0018), the pods' directories and mounts.
"$HELM" uninstall ref --wait >/dev/null || fail "helm uninstall"
kinds=all,secrets,configmaps,ingresses,persistentvolumeclaims,endpointslices,controllerrevisions
nothing_left() {
  [ -z "$(k get "$kinds" -l app.kubernetes.io/instance=ref -o name)" ] &&
    [ -z "$(k get secrets,configmaps -o name | grep -v kube-root-ca.crt)" ] &&
    [ -z "$(k get pods,persistentvolumeclaims,persistentvolumes -o name)" ]
}
wait_for 60 "every object of the release gone ($(k get "$kinds",pv -o name | tr '\n' ' '))" nothing_left
no_dirs() { [ -z "$(ls -A "$vols/ref")" ] && [ -z "$(ls -A "$state/clusters/ref/pods")" ]; }
wait_for 20 "volume and pod directories removed ($(ls -A "$vols/ref" "$state/clusters/ref/pods" | tr '\n' ' '))" no_dirs
no_mounts() { ! grep -q " $work" /proc/self/mountinfo; }
wait_for 20 "mounts under $work removed" no_mounts
echo "reference app check passed: helm install, ingress to PostgREST to Postgres, a write read back with psql, data kept across a new pod, kubectl logs/exec/port-forward, a fork serving beside its parent on its own data and removed by kubemu down, helm uninstall leaving nothing"
