#!/usr/bin/env bash
# The example BDD suite (testing/bdd, ADR 0035) under
# `kubemu up --executor real`: godog runs the reference app's features,
# each scenario on its own fork with a FaultSchedule, and writes JUnit;
# `kubemu report --junit` then joins each scenario with the faults that
# hit its fork, into OUT/report.json, OUT/report.xml and the summary.
# Build as the user, run as root:
#   cargo build -q -p kubemu-cli
#   (cd testing/bdd && go test -c -o ../../target/bdd.test .)
#   sudo -E KUBECTL="$(mise which kubectl)" HELM="$(mise which helm)" scripts/bdd-check.sh
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $(id -u) != 0 ]]; then
  echo "needs root: sudo -E $0" >&2
  exit 1
fi
KUBECTL=${KUBECTL:-kubectl}
HELM=${HELM:-helm}
KUBEMU=$(realpath "${KUBEMU:-target/debug/kubemu}")
BDD_TEST=$(realpath "${BDD_TEST:-target/bdd.test}")
OUT=$(realpath -m "${OUT:-target/bdd}")
mkdir -p "$OUT"
work=$(mktemp -d)
log="$work/up.log"
export KUBECONFIG="$work/kubeconfig"
export KUBECACHEDIR="$work/kube-cache" HELM_CACHE_HOME="$work/helm-cache" \
  HELM_CONFIG_HOME="$work/helm-config" HELM_DATA_HOME="$work/helm-data"
# CIDRs of its own, so it runs beside the other privileged checks.
"$KUBEMU" up --executor real --state-dir "$work/state" --volume-dir "$work/volumes" --port 0 \
  --cluster bdd --ingress-port 0 --pod-cidr 10.84.0.0/16 --service-cidr 10.85.0.0/16 \
  --kubeconfig "$KUBECONFIG" 2>"$log" &
pid=$!
cleanup() {
  kill -INT $pid 2>/dev/null || true
  wait $pid 2>/dev/null || true
  for _ in $(seq 40); do pgrep -x kubemu-zygote >/dev/null || break; sleep 0.25; done
  cp "$log" "$OUT/kubemu-up.log" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT
for _ in $(seq 100); do grep -q serving "$log" && break; sleep 0.1; done
grep -q serving "$log" || { cat "$log"; exit 1; }
port=$(sed -n 's|^kubemu: cluster "bdd" ready, serving on https://[0-9.]*:\([0-9]*\) .*|\1|p' "$log")

status=0
(cd testing/bdd && KUBEMU="$KUBEMU" KUBEMU_SERVER_PORT="$port" KUBEMU_CLUSTER=bdd \
  KUBECTL="$KUBECTL" HELM="$HELM" BDD_JUNIT="$OUT/junit.xml" "$BDD_TEST" -test.v -test.timeout 30m) || status=$?
junit=()
[[ -s $OUT/junit.xml ]] && junit=(--junit "$OUT/junit.xml")
"$KUBEMU" report "${junit[@]}" --json "$OUT/report.json" --junit-out "$OUT/report.xml" \
  --server-port "$port" | tee "$OUT/summary.txt"
exit $status
