#!/usr/bin/env bash
# NetworkPolicy (ADR 0037) under `kubemu up --executor real`: what the
# Service proxy and cluster DNS enforce, and what NFQUEUE enforces on the
# other connections pods open. Run as root after building as the
# user:
#   cargo build -q -p kubemu-cli
#   sudo -E KUBECTL="$(mise which kubectl)" scripts/netpol-check.sh
# Checks, with a web pod behind a Service, a client pod and an HTTP
# server on the host: without policies the client reaches web by name and
# by IP, the API server on the node, and the host; a default-deny ingress
# policy on web makes the client's connections through the Service time
# out at connect, as on kind, and drops them by IP, and kubemu logs both denials; allowing the client's
# label on web's named port lets them through again; a default-deny
# egress policy on the client breaks its DNS too, and cuts it off web by
# IP, the node and the host; allowing egress to kube-system's kube-dns
# pods and to web restores those two, but not the node or the host,
# which an ipBlock then allows; and `--network-policy off` enforces
# nothing.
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
www=""
cleanup() {
  [ -n "$pid" ] && { kill -INT "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; }
  [ -n "$www" ] && { kill "$www" 2>/dev/null || true; wait "$www" 2>/dev/null || true; }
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
# The client's connections that bypass the proxy and DNS (NFQUEUE).
by_ip() { reaches "http://$web_ip:8080/"; }
to_node() { get "http://$gateway:6443/version" | grep -q gitVersion; }
to_host() { [ "$(get "http://$host_end:18080/hi")" = host-says-hi ]; }
resolves() { k exec -n app client -- nslookup -timeout=2 -retry=1 web.app.svc.cluster.local >/dev/null 2>&1; }
policy() { k apply -n app -f - >/dev/null; }

up netpol
cluster_ip=$(k -n app get svc web -o jsonpath='{.spec.clusterIP}')
web_ip=$(k -n app get pod web -o jsonpath='{.status.podIP}')
client_ip=$(k -n app get pod client -o jsonpath='{.status.podIP}')
gateway=$(k get endpoints kubernetes -o jsonpath='{.subsets[0].addresses[0].ip}')
# A server on the host end of the cluster's uplink: outside the cluster.
host_end=$(ip -4 -o addr show "kmu${pid}u0" | awk '{print $4}' | cut -d/ -f1)
mkdir -p "$work/www" && echo host-says-hi >"$work/www/hi"
python3 -m http.server 18080 --bind "$host_end" --directory "$work/www" >/dev/null 2>&1 &
www=$!
grep -q 'NetworkPolicies are enforced on connections through Services, on cluster DNS queries, and through NFQUEUE' "$log" || fail "startup line"
nft list table bridge kubemu-netpol >/dev/null 2>&1 && fail "the queue table belongs in the cluster's namespace, not the host's"
wait_for 20 "the client reaches web by name" reaches http://web/
by_ip || fail "no policy: web by IP"
to_node || fail "no policy: the API server on the node"
connects() { k exec -n app client -- nc -z -w 2 "$cluster_ip" 80 >/dev/null 2>&1; }
connects || fail "no policy: no handshake with web's Service"
wait_for 10 "the client reaches the host" to_host
echo "no policy: reached web by name and IP, the node, the host"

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
[ $(($(date +%s) - start)) -ge 3 ] || fail "a denied connection should time out, not fail fast"
# Dropped on its SYN, so the connect itself fails (ADR 0037, amended).
if connects; then fail "a denied Service connection completed its handshake"; fi
grep -q "NetworkPolicy denied (no ingress rule of app/web's policies allows it)" "$log" || fail "no denial in the log"
if by_ip; then fail "default-deny ingress let the client reach web by IP"; fi
grep -qF "NetworkPolicy denied (no ingress rule of app/web's policies allows it): $client_ip -> $web_ip:8080/TCP" "$log" || fail "no NFQUEUE denial in the log"
echo "default-deny ingress: connects through the Service time out, dropped by IP, logged"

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
by_ip || fail "web allows the client, but not by IP"
echo "allow by label and named port: reached through the Service and by IP"

policy <<'YAML'
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata: {name: deny-egress}
spec: {podSelector: {matchLabels: {app: client}}, policyTypes: [Egress]}
YAML
wait_for 10 "the client's DNS denied" sh -c "! $KUBECTL exec -n app client -- nslookup -timeout=2 -retry=1 web.app.svc.cluster.local"
if reaches "http://$cluster_ip/"; then fail "default-deny egress let the client reach web"; fi
grep -q "DNS query from" "$log" || fail "no DNS denial in the log"
if by_ip; then fail "default-deny egress let the client reach web by IP"; fi
if to_node; then fail "default-deny egress let the client reach the node"; fi
if to_host; then fail "default-deny egress let the client reach the host"; fi
grep -qF "NetworkPolicy denied (no egress rule of app/client's policies allows it): $client_ip -> $host_end:18080/TCP" "$log" || fail "no egress denial in the log"
echo "default-deny egress: DNS, web, the node and the host denied"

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
by_ip || fail "web by IP after allowing egress to web"
# Selectors never match the node or the host; an ipBlock does.
if to_node; then fail "a pod selector let the client reach the node"; fi
if to_host; then fail "a pod selector let the client reach the host"; fi
echo "allow DNS and web: reached by name and IP; the node and the host still denied"

policy <<YAML
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata: {name: client-to-node-and-host}
spec:
  podSelector: {matchLabels: {app: client}}
  policyTypes: [Egress]
  egress:
  - to: [{ipBlock: {cidr: $gateway/32}}]
    ports: [{port: 6443}]
  - to: [{ipBlock: {cidr: 100.64.0.0/10}}]
    ports: [{port: 18080}]
YAML
wait_for 10 "the node allowed by ipBlock" to_node
to_host || fail "the host allowed by ipBlock"
echo "ipBlock: reached the node and the host"
down
kill "$www" 2>/dev/null || true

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
web_ip=$(k -n app get pod web -o jsonpath='{.status.podIP}')
by_ip || fail "--network-policy off still enforced by IP"
echo "--network-policy off: not enforced"
down

echo "netpol check passed: Service connections, DNS, and pod connections by IP, to the node and out of the cluster follow NetworkPolicies (logged), allow by label, named port, kube-dns and ipBlock, --network-policy off"
