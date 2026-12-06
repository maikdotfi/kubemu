#!/usr/bin/env bash
# NetworkPolicy (ADR 0037) under `kubemu up --executor real`: what the
# Service proxy and cluster DNS enforce. Run as root after building as the
# user:
#   cargo build -q -p kubemu-cli
#   sudo -E KUBECTL="$(mise which kubectl)" scripts/netpol-check.sh
# Checks, with a web pod behind a Service and a client pod: without
# policies the client reaches web by name; a default-deny ingress policy
# on web stalls the client's connections through the Service, and kubemu
# logs the denial; allowing the client's label on web's named port lets
# them through again; a default-deny egress policy on the client breaks
# its DNS too; allowing egress to kube-system's kube-dns pods and to web
# restores both; and `--network-policy off` enforces nothing.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $(id -u) != 0 ]]; then
  echo "needs root: sudo -E $0" >&2
  exit 1
fi
KUBECTL=${KUBECTL:-kubectl}
KUBEMU=${KUBEMU:-target/debug/kubemu}
IMAGE=ghcr.io/containerd/busybox:1.36
work=$(mktemp -d)
export KUBECONFIG="$work/kubeconfig"
export KUBECACHEDIR="$work/kube-cache"
pid=""
cleanup() {
  [ -n "$pid" ] && { kill -INT "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; }
  rm -rf "$work"
}
trap cleanup EXIT

k() { "$KUBECTL" "$@"; }
log=""
fail() { echo "NETPOL FAIL: $*"; cat "$log"; k get pods -A -o wide || true; exit 1; }
wait_for() {
  local secs=$1 what=$2
  shift 2
  for _ in $(seq $((secs * 4))); do "$@" >/dev/null 2>&1 && return; sleep 0.25; done
  fail "timed out waiting for $what"
}

# up <name> [args]: a kubemu with the cluster's web and client pods Ready.
up() {
  local name=$1
  shift
  log="$work/$name.log"
  "$KUBEMU" up --executor real --state-dir "$work/$name" --port 0 --cluster "$name" \
    --kubeconfig "$KUBECONFIG" "$@" 2>"$log" &
  pid=$!
  wait_for 30 "$name serving" grep -q 'ready, serving' "$log"
  k apply -f - >/dev/null <<YAML
apiVersion: v1
kind: Namespace
metadata: {name: app}
---
apiVersion: v1
kind: Pod
metadata: {name: web, namespace: app, labels: {app: web}}
spec:
  terminationGracePeriodSeconds: 1
  containers:
  - name: http
    image: $IMAGE
    command: ["sh", "-c", "mkdir -p /www && echo web-says-hi > /www/index.html && exec httpd -f -p 8080 -h /www"]
    ports: [{name: http, containerPort: 8080}]
    readinessProbe: {tcpSocket: {port: http}, periodSeconds: 1}
---
apiVersion: v1
kind: Service
metadata: {name: web, namespace: app}
spec:
  selector: {app: web}
  ports: [{port: 80, targetPort: http}]
---
apiVersion: v1
kind: Pod
metadata: {name: client, namespace: app, labels: {app: client}}
spec:
  terminationGracePeriodSeconds: 1
  containers:
  - {name: main, image: $IMAGE, command: ["sleep", "3600"]}
YAML
  wait_for 90 "web Ready" sh -c "[ \"\$($KUBECTL -n app get pod web -o jsonpath='{.status.conditions[?(@.type==\"Ready\")].status}')\" = True ]"
  wait_for 90 "client Running" sh -c "[ \"\$($KUBECTL -n app get pod client -o jsonpath='{.status.phase}')\" = Running ]"
}
down() {
  kill -INT "$pid"
  wait "$pid" 2>/dev/null || true
  pid=""
}

# get <url>: the client fetches it, 4 s at most.
get() { k exec -n app client -- wget -qO- -T 4 "$1" 2>&1; }
reaches() { [ "$(get "$1")" = web-says-hi ]; }
resolves() { k exec -n app client -- nslookup -timeout=2 -retry=1 web.app.svc.cluster.local >/dev/null 2>&1; }
policy() { k apply -n app -f - >/dev/null; }

up netpol
cluster_ip=$(k -n app get svc web -o jsonpath='{.spec.clusterIP}')
grep -q 'NetworkPolicies are enforced on connections through Services' "$log" || fail "startup line"
wait_for 20 "the client reaches web by name" reaches http://web/
echo "no policy: reached by name"

policy <<'YAML'
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata: {name: deny-ingress}
spec: {podSelector: {}, policyTypes: [Ingress]}
YAML
# Policies reach the proxy with the next controller round.
wait_for 10 "web's default-deny ingress applied" sh -c "! $KUBECTL exec -n app client -- wget -qO- -T 2 http://$cluster_ip/"
start=$(date +%s)
if reaches "http://$cluster_ip/"; then fail "default-deny ingress let the client through"; fi
[ $(($(date +%s) - start)) -ge 3 ] || fail "a denied connection should stall, not fail fast"
grep -q "NetworkPolicy denied (no ingress rule of app/web's policies allows it)" "$log" || fail "no denial in the log"
echo "default-deny ingress: stalled, logged"

policy <<'YAML'
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata: {name: web-from-client}
spec:
  podSelector: {matchLabels: {app: web}}
  ingress:
  - from: [{podSelector: {matchLabels: {app: client}}}]
    ports: [{port: http}]
YAML
wait_for 10 "web allows the client" reaches http://web/
echo "allow by label and named port: reached"

policy <<'YAML'
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata: {name: deny-egress}
spec: {podSelector: {matchLabels: {app: client}}, policyTypes: [Egress]}
YAML
wait_for 10 "the client's DNS denied" sh -c "! $KUBECTL exec -n app client -- nslookup -timeout=2 -retry=1 web.app.svc.cluster.local"
if reaches "http://$cluster_ip/"; then fail "default-deny egress let the client reach web"; fi
grep -q "DNS query from" "$log" || fail "no DNS denial in the log"
echo "default-deny egress: DNS and web denied"

policy <<'YAML'
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata: {name: client-egress}
spec:
  podSelector: {matchLabels: {app: client}}
  policyTypes: [Egress]
  egress:
  - to: [{namespaceSelector: {matchLabels: {kubernetes.io/metadata.name: kube-system}}, podSelector: {matchLabels: {k8s-app: kube-dns}}}]
    ports: [{port: 53, protocol: UDP}, {port: 53, protocol: TCP}]
  - to: [{podSelector: {matchLabels: {app: web}}}]
YAML
wait_for 10 "DNS and web allowed again" reaches http://web/
resolves || fail "DNS after allowing kube-dns"
echo "allow DNS and web: reached by name"
down

up off --network-policy off
grep -q 'WARNING: NetworkPolicies are stored but not enforced (--network-policy off' "$log" || fail "off: startup warning"
policy <<'YAML'
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata: {name: deny-all}
spec: {podSelector: {}, policyTypes: [Ingress, Egress]}
YAML
sleep 2
reaches http://web/ || fail "--network-policy off still enforced"
echo "--network-policy off: not enforced"
down

echo "netpol check passed: Service connections and DNS follow NetworkPolicies (stall on deny, logged), allow by label, named port and kube-dns, --network-policy off"
