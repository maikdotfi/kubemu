#!/usr/bin/env bash
# Upstream e2e.test v1.37.3 against `kubemu up --executor real`, one suite
# at a time. Every test of the suite not in its skip list must pass:
#   auth    M5's RBAC exit criterion (ADR 0036, E1): the [sig-auth]
#           [Conformance] tests minus testing/conformance/sig-auth.skip
#   netpol  M5's NetworkPolicy exit criterion (ADR 0037, E1): the
#           [sig-network] Netpol tests minus testing/conformance/netpol.skip
# Run as root after building as the user:
#   cargo build -q -p kubemu-cli
#   sudo -E KUBECTL="$(mise which kubectl)" scripts/conformance.sh auth
# FOCUS=REGEX runs only the matching tests.
# Downloads the pinned kubernetes-test tarball once into target/conformance
# (about 130 MB) and writes the suite's log, JUnit and summary to
# target/conformance/<suite>.
set -euo pipefail
cd "$(dirname "$0")/.."

suite=${1:-}
case $suite in
  auth)
    focus='\[sig-auth\].*\[Conformance\]'
    skipfile=testing/conformance/sig-auth.skip
    name='[sig-auth]'
    cidrs=(--pod-cidr 10.84.0.0/16 --service-cidr 10.85.0.0/16)
    ;;
  netpol)
    focus='\[sig-network\] Netpol '
    skipfile=testing/conformance/netpol.skip
    name='[sig-network] Netpol'
    cidrs=(--pod-cidr 10.86.0.0/16 --service-cidr 10.87.0.0/16)
    ;;
  *)
    echo "usage: $0 auth|netpol" >&2
    exit 2
    ;;
esac
# FOCUS narrows the run to some of the suite's tests while debugging.
focus=${FOCUS:-$focus}

if [[ $(id -u) != 0 ]]; then
  echo "needs root: sudo -E $0 $suite" >&2
  exit 1
fi
KUBECTL=${KUBECTL:-kubectl}
KUBEMU=${KUBEMU:-target/debug/kubemu}
VERSION=v1.37.3
SHA256=57a065c5e43fb40a7cc8976290dee761b5563921f5b6641fe774814d28ba9b33
dl=target/conformance
out=$dl/$suite
E2E=$dl/e2e-$VERSION.test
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
skip=$(sed -e 's/[[:space:]]*#.*//' -e '/^$/d' "$skipfile" | paste -sd'|')

work=$(mktemp -d)
log="$work/up.log"
export KUBECONFIG="$work/kubeconfig"
export KUBECACHEDIR="$work/kube-cache"
# CIDRs of its own per suite, so it runs beside the other real-executor checks.
"$KUBEMU" up --executor real --state-dir "$work/state" --port 0 --cluster "conformance-$suite" \
  "${cidrs[@]}" --kubeconfig "$KUBECONFIG" 2>"$log" &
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
  --report-dir "$out/report" --ginkgo.no-color --ginkgo.timeout 3h \
  --ginkgo.focus "$focus" ${skip:+--ginkgo.skip "$skip"} \
  >"$out/e2e.log" 2>&1 || status=$?
cp "$log" "$out/up.log"

# The summary: ginkgo's counts and the failed tests.
grep -E '^Ran [0-9]+ of|^(SUCCESS|FAIL)!|^  \[FAIL\] ' "$out/e2e.log" | tee "$out/summary.txt" || true
# The suite's size before the skip list, from a dry run, for COMPAT.md's
# "N of M" (only on a full run).
if [[ -z ${FOCUS:-} ]]; then
  tests=$("$E2E" --provider skeleton --ginkgo.dry-run --ginkgo.no-color --ginkgo.focus "$focus" 2>/dev/null |
    sed -nE 's/^Ran ([0-9]+) of .*/\1/p') || true
  echo "Suite: ${tests:-?} tests before the skip list" | tee -a "$out/summary.txt"
fi
if [ $status != 0 ]; then
  echo "CONFORMANCE FAIL: $name tests failed (log: $out/e2e.log, kubemu's: $out/up.log)"
  tail -n 200 "$log"
  exit 1
fi
echo "conformance: $name passed"
