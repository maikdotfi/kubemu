#!/usr/bin/env bash
# M5's exit criterion (ADR 0036, E1): upstream's [sig-auth] [Conformance]
# tests from e2e.test v1.37.3 against `kubemu up --executor real`. Every
# test not in testing/conformance/sig-auth.skip must pass. Run as root
# after building as the user:
#   cargo build -q -p kubemu-cli
#   sudo -E KUBECTL="$(mise which kubectl)" scripts/conformance-auth.sh
# Downloads the pinned kubernetes-test tarball once into target/conformance
# (about 130 MB) and writes its JUnit and a summary there.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $(id -u) != 0 ]]; then
  echo "needs root: sudo -E $0" >&2
  exit 1
fi
KUBECTL=${KUBECTL:-kubectl}
KUBEMU=${KUBEMU:-target/debug/kubemu}
VERSION=v1.37.3
SHA256=57a065c5e43fb40a7cc8976290dee761b5563921f5b6641fe774814d28ba9b33
out=target/conformance
E2E=$out/e2e-$VERSION.test
mkdir -p "$out"
if [ ! -x "$E2E" ]; then
  tgz=$(mktemp)
  curl -fsSL -o "$tgz" "https://dl.k8s.io/$VERSION/kubernetes-test-linux-amd64.tar.gz"
  echo "$SHA256  $tgz" | sha256sum -c --quiet
  tar -xzf "$tgz" -O kubernetes/test/bin/e2e.test >"$E2E.tmp"
  rm -f "$tgz"
  chmod +x "$E2E.tmp" && mv "$E2E.tmp" "$E2E"
fi

# The skip list's regexes, joined.
skip=$(sed -e 's/[[:space:]]*#.*//' -e '/^$/d' testing/conformance/sig-auth.skip | paste -sd'|')

work=$(mktemp -d)
log="$work/up.log"
export KUBECONFIG="$work/kubeconfig"
export KUBECACHEDIR="$work/kube-cache"
# CIDRs of its own, so it runs beside the other real-executor checks.
"$KUBEMU" up --executor real --state-dir "$work/state" --port 0 --cluster conformance \
  --pod-cidr 10.84.0.0/16 --service-cidr 10.85.0.0/16 --kubeconfig "$KUBECONFIG" 2>"$log" &
pid=$!
cleanup() {
  kill -INT $pid 2>/dev/null || true
  wait $pid 2>/dev/null || true
  for _ in $(seq 40); do pgrep -x kubemu-zygote >/dev/null || break; sleep 0.25; done
  rm -rf "$work"
}
trap cleanup EXIT
for _ in $(seq 100); do grep -q serving "$log" && break; sleep 0.1; done
grep -q serving "$log" || { cat "$log"; exit 1; }

rm -rf "$out/report"
status=0
"$E2E" --kubeconfig "$KUBECONFIG" --provider skeleton --kubectl-path "$KUBECTL" \
  --report-dir "$out/report" --ginkgo.no-color --ginkgo.timeout 30m \
  --ginkgo.focus '\[sig-auth\].*\[Conformance\]' --ginkgo.skip "$skip" \
  >"$out/e2e.log" 2>&1 || status=$?

# The summary: ginkgo's counts and the failed tests.
grep -E '^Ran [0-9]+ of|^(SUCCESS|FAIL)!|^  \[FAIL\] ' "$out/e2e.log" | tee "$out/summary.txt" || true
if [ $status != 0 ]; then
  echo "CONFORMANCE FAIL: [sig-auth] tests failed (log: $out/e2e.log)"
  tail -n 200 "$log"
  exit 1
fi
echo "conformance: [sig-auth] passed"
