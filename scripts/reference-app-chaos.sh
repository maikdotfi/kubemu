#!/usr/bin/env bash
# M4's chaos exit criterion (ADR 0034): the reference chart
# (testing/corpus/reference-app) under `kubemu up --executor real` runs
# the same FaultSchedule twice, each run on a fork of one snapshot taken
# before any fault: connection resets and latency at the ingress, refused
# connections to the app's Service through the Service proxy (requests
# sent to its cluster IP from inside the fork's network namespace), DNS
# failures for the database's name, and scripted kills of the database
# pod. PostgREST reaches Postgres through a headless Service, pod to pod,
# which M4 cannot fault (ADR 0034).
# Checks: faults fire at every point the schedule names; the two runs'
# fault logs agree decision by decision (`kubemu faults diff`: the same
# point, target and n get the same fault; a run that made more database
# connections does not diverge by that alone); the client sees the same
# outcome for each of its sequential requests in both runs; the app
# serves again once the schedule is cleared; `kubemu replay` of a run's
# log against a third fork finds no divergence. Fault injection is not
# DST: PostgREST's own timing is not reproduced, only the decisions.
# Run as root after building as the user:
#   cargo build -q -p kubemu-cli
#   sudo -E KUBECTL="$(mise which kubectl)" HELM="$(mise which helm)" scripts/reference-app-chaos.sh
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
REQUESTS=${REQUESTS:-60}
work=$(mktemp -d)
state="$work/state"
log="$work/up.log"
export KUBECONFIG="$work/kubeconfig"
export KUBECACHEDIR="$work/kube-cache" HELM_CACHE_HOME="$work/helm-cache" \
  HELM_CONFIG_HOME="$work/helm-config" HELM_DATA_HOME="$work/helm-data"
# CIDRs of its own, so it runs beside the other privileged checks.
"$KUBEMU" up --executor real --state-dir "$state" --volume-dir "$work/volumes" --port 0 \
  --cluster chaos --ingress-port 0 --pod-cidr 10.82.0.0/16 --service-cidr 10.83.0.0/16 \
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
aport=$(sed -n 's|^kubemu: cluster "chaos" ready, serving on https://[0-9.]*:\([0-9]*\) .*|\1|p' "$log")
iport=$(sed -n 's/^kubemu: ingress on [0-9.]*:\([0-9]*\).*/\1/p' "$log")
C=(--server-port "$aport")

fail() {
  echo "REFERENCE APP CHAOS FAIL: $*"
  cat "$log" "$work"/*.err 2>/dev/null || true
  for f in "$work"/run*.jsonl; do [ -e "$f" ] && { echo "== $f"; cat "$f"; }; done
  exit 1
}
wait_for() {
  local secs=$1 what=$2
  shift 2
  for _ in $(seq $((secs * 4))); do "$@" >/dev/null 2>&1 && return; sleep 0.25; done
  fail "timed out waiting for $what"
}
serving() { curl -fsS --max-time 5 -H 'Host: app.test' "http://127.0.0.1:$1/info" | grep -q '"greeting":"hello from postgres"'; }

compat_scenario reference-app-chaos
"$HELM" install ref "$CHART" --set "postgres.password=$(head -c 12 /dev/urandom | base64 | tr -d '/+=')" >/dev/null ||
  fail "helm install"
wait_for 300 "the app to answer through the ingress" serving "$iport"
"$KUBEMU" snapshot save base --cluster chaos "${C[@]}" 2>"$work/save.err" || fail "snapshot save"

cat >"$work/schedule.yaml" <<YAML
apiVersion: kubemu.dev/v1alpha1
kind: FaultSchedule
seed: 7
generators:
  - fault: connection-reset
    target: {host: app.test}
    probability: 0.15
  - fault: latency
    target: {host: app.test}
    delay: [50ms, 200ms]
    probability: 0.2
  - fault: refuse
    target: {service: default/ref-app, port: 80}
    probability: 0.3
  - fault: dns
    target: {name: "ref-db.default.svc.cluster.local"}
    answer: servfail
    probability: 0.3
scripted:
  - {at: 5s, fault: pod-kill, target: {namespace: default, name: ref-db-0}}
  - {at: 10s, fault: pod-kill, target: {namespace: default, name: ref-db-0}}
YAML

svc_ip=$("$KUBECTL" get svc ref-app -o jsonpath='{.spec.clusterIP}')
[ -n "$svc_ip" ] || fail "no cluster IP for ref-app"

# One run: a fork of base with the schedule, REQUESTS sequential requests
# alternating between its ingress and the app's Service (each one's
# outcome recorded), then the fault log. A fork keeps its parent's
# addresses (ADR 0032), each in its own network namespace.
run() {
  local n=$1 port
  "$KUBEMU" snapshot fork base --to "run$n" --wait "${C[@]}" >/dev/null 2>"$work/fork$n.err" ||
    fail "fork run$n: $(cat "$work/fork$n.err")"
  port=$(sed -n "s/.*cluster run$n forked.*, ingress on [0-9.]*:\([0-9]*\).*/\1/p" "$work/fork$n.err")
  wait_for 120 "run$n serving" serving "$port"
  "$KUBEMU" faults apply -f "$work/schedule.yaml" --cluster "run$n" "${C[@]}" 2>>"$work/fork$n.err" ||
    fail "faults apply run$n"
  : >"$work/outcomes$n"
  for i in $(seq "$REQUESTS"); do
    # A reset or refusal leaves the request unanswered; anything the app
    # answers, even an error, is "answered".
    if ((i % 2)); then
      req=(curl -sS -o /dev/null --max-time 10 -H 'Host: app.test' "http://127.0.0.1:$port/info")
    else
      req=(nsenter "--net=/run/kubemu/netns/$pid-run$n" curl -sS -o /dev/null --max-time 10 "http://$svc_ip/info")
    fi
    if "${req[@]}" 2>/dev/null; then
      echo "$i answered" >>"$work/outcomes$n"
    else
      echo "$i reset" >>"$work/outcomes$n"
    fi
    sleep 0.2
  done
  # Past the scripted kill; the app comes back once the schedule is gone.
  sleep 2
  "$KUBEMU" faults log --json --cluster "run$n" "${C[@]}" >"$work/run$n.jsonl" || fail "faults log run$n"
  "$KUBEMU" faults get --cluster "run$n" "${C[@]}" >"$work/status$n.err" || fail "faults get run$n"
  "$KUBEMU" faults clear --cluster "run$n" "${C[@]}" 2>/dev/null || fail "faults clear run$n"
  wait_for 120 "run$n serving again after the faults" serving "$port"
  cmp -s "$work/run$n.jsonl" "$state/clusters/run$n/faults.jsonl" ||
    fail "run$n: faults.jsonl differs from kubemu faults log"
}
run 1
run 2

for point in ingress connection dns pod; do
  for n in 1 2; do
    grep -q "\"point\":\"$point\"" "$work/run$n.jsonl" || fail "run$n: no $point fault fired"
  done
done
# The ingress decisions are per request, and the requests are the same.
diff "$work/outcomes1" "$work/outcomes2" >"$work/outcomes.diff" ||
  fail "the client saw different outcomes: $(cat "$work/outcomes.diff")"
grep -q reset "$work/outcomes1" || fail "no request was reset"
"$KUBEMU" faults diff "$work/run1.jsonl" "$work/run2.jsonl" >"$work/diff.out" 2>&1 ||
  fail "the runs' fault logs diverge: $(cat "$work/diff.out")"

# Replay run 1's log against a third run: no divergence.
"$KUBEMU" snapshot fork base --to run3 --wait "${C[@]}" >/dev/null 2>"$work/fork3.err" || fail "fork run3"
port=$(sed -n 's/.*cluster run3 forked.*, ingress on [0-9.]*:\([0-9]*\).*/\1/p' "$work/fork3.err")
wait_for 120 "run3 serving" serving "$port"
"$KUBEMU" replay --schedule "$work/schedule.yaml" --log "$work/run1.jsonl" --cluster run3 \
  --for $((REQUESTS / 5 + 10)) "${C[@]}" 2>"$work/replay.err" &
rpid=$!
sleep 1
for i in $(seq "$REQUESTS"); do
  if ((i % 2)); then
    curl -sS -o /dev/null --max-time 10 -H 'Host: app.test' "http://127.0.0.1:$port/info" 2>/dev/null || true
  else
    nsenter "--net=/run/kubemu/netns/$pid-run3" curl -sS -o /dev/null --max-time 10 "http://$svc_ip/info" 2>/dev/null || true
  fi
  sleep 0.2
done
wait $rpid || fail "replay diverged: $(cat "$work/replay.err")"

for n in 1 2 3; do "$KUBEMU" down --cluster "run$n" "${C[@]}" 2>/dev/null || fail "down run$n"; done
"$KUBEMU" snapshot delete base "${C[@]}" 2>/dev/null || fail "snapshot delete"
echo "reference app chaos check passed: $(wc -l <"$work/run1.jsonl") and $(wc -l <"$work/run2.jsonl") faults at the ingress, Service proxy, DNS and pod points; identical decisions per point, target and n; the same outcome for each request; replay without divergence"
