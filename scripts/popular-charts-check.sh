#!/usr/bin/env bash
# Popular charts outside the other corpus cases (issue #62): ingress-nginx,
# Traefik and Argo CD at the chart versions in testing/corpus/*/VERSION
# install with Helm 4's defaults against `kubemu up --executor real`.
# ingress-nginx and Traefik once failed for a first-time user (711a583:
# capabilities, stdio owners, CEL formats). Run as root after building as
# the user:
#   cargo build -q -p kubemu-cli
#   sudo -E KUBECTL="$(mise which kubectl)" HELM="$(mise which helm)" scripts/popular-charts-check.sh
# Checks: each `helm install --wait` succeeds; an Ingress of class nginx
# and one of class traefik route a request with their host to a whoami backend through the
# controller's NodePort on the host, and a request with another host gets
# the controller's 404; every Argo CD Deployment and StatefulSet is ready
# and argocd-server answers /healthz; `helm uninstall` leaves no pods in
# the releases' namespaces.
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
version() { cat "testing/corpus/$1/VERSION"; }
WHOAMI=docker.io/traefik/whoami:v1.11.0
# CIDRs of its own, so it runs beside the other privileged checks.
work=$(mktemp -d)
state="$work/state"
log="$work/up.log"
export KUBECONFIG="$work/kubeconfig"
# Run as root with the user's $HOME: keep kubectl's and helm's caches out
# of it, or they are left root-owned.
export KUBECACHEDIR="$work/kube-cache" HELM_CACHE_HOME="$work/helm-cache" \
  HELM_CONFIG_HOME="$work/helm-config" HELM_DATA_HOME="$work/helm-data"
"$KUBEMU" up --executor real --state-dir "$state" --volume-dir "$work/volumes" --port 0 \
  --cluster popular --ingress-port 0 --pod-cidr 10.88.0.0/16 --service-cidr 10.89.0.0/16 \
  --kubeconfig "$KUBECONFIG" 2>"$log" &
pid=$!
pf=""
cleanup() {
  [[ -n $pf ]] && kill "$pf" 2>/dev/null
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
  echo "POPULAR CHARTS FAIL: $*"
  tail -60 "$log"
  k get pods,jobs,svc,ingress -A -o wide || true
  for ns in ingress-nginx traefik argocd; do
    for p in $(k -n $ns get pods -o name 2>/dev/null); do
      echo "--- $ns/$p"
      k -n $ns logs "$p" --all-containers --tail 40 || true
    done
  done
  exit 1
}
wait_for() {
  local secs=$1 what=$2
  shift 2
  for _ in $(seq $((secs * 4))); do "$@" >/dev/null 2>&1 && return; sleep 0.25; done
  fail "timed out waiting for $what"
}
# Helm 4's defaults (server-side apply) plus --wait, as a first-time user
# runs it. 10 minutes, as image pulls can take minutes.
install() {
  local release=$1 chart=$2 repo=$3 ns=$4
  "$HELM" install "$release" "$chart" --repo "$repo" --version "$(version "$chart")" \
    --namespace "$ns" --create-namespace --wait --timeout 10m >"$work/helm-$release.log" 2>&1 ||
    fail "helm install $chart: $(cat "$work/helm-$release.log")"
}
node_port() { k -n "$1" get svc "$2" -o jsonpath="{.spec.ports[?(@.name==\"$3\")].nodePort}"; }
# The whoami pod's answer to a request with Host: $2 through NodePort $1.
routes() { curl -fsS --max-time 5 -H "Host: $2" "http://127.0.0.1:$1/" | grep -q '^Hostname: web-'; }
# The controller's own 404 for a host no Ingress names.
refuses() { [[ $(curl -sS --max-time 5 -o /dev/null -w '%{http_code}' -H 'Host: nobody.test' "http://127.0.0.1:$1/") == 404 ]]; }
no_pods() { local p; p=$(k -n "$1" get pods -o name) && [[ -z $p ]]; }
uninstall() {
  "$HELM" uninstall "$1" --namespace "$2" --wait >/dev/null || fail "helm uninstall $1"
  wait_for 120 "no pods left in $2" no_pods "$2"
}

# The backend both ingress controllers route to.
k create namespace web >/dev/null
k -n web create deployment web --image "$WHOAMI" --port 80 >/dev/null
k -n web expose deployment web --port 80 >/dev/null

compat_scenario ingress-nginx-route
# The chart's admission webhook (its certgen hook Jobs fill in the CA)
# validates the Ingress; the controller runs as uid 101 with only
# NET_BIND_SERVICE and logs to /dev/stdout.
install ing ingress-nginx https://kubernetes.github.io/ingress-nginx ingress-nginx
k -n web create ingress web-nginx --class nginx --rule 'n.test/*=web:80' >/dev/null ||
  fail "an Ingress through ingress-nginx's admission webhook"
k -n web wait --for condition=Available deployment/web --timeout 120s >/dev/null || fail "whoami not available"
np=$(node_port ingress-nginx ing-ingress-nginx-controller http)
[[ -n $np ]] || fail "ingress-nginx's controller Service has no http NodePort"
wait_for 60 "ingress-nginx routing n.test to whoami on NodePort $np" routes "$np" n.test
refuses "$np" || fail "ingress-nginx served a host no Ingress names"
uninstall ing ingress-nginx

compat_scenario traefik-route
# Its CRDs carry CEL rules on `format: duration` strings.
install traefik traefik https://traefik.github.io/charts traefik
k -n web create ingress web-traefik --class traefik --rule 't.test/*=web:80' >/dev/null || fail "an Ingress of class traefik"
np=$(node_port traefik traefik web)
[[ -n $np ]] || fail "Traefik's Service has no web NodePort"
wait_for 60 "Traefik routing t.test to whoami on NodePort $np" routes "$np" t.test
refuses "$np" || fail "Traefik served a host no Ingress names"
uninstall traefik traefik

compat_scenario argo-cd-install
install argocd argo-cd https://argoproj.github.io/argo-helm argocd
for w in $(k -n argocd get deployments,statefulsets -o name); do
  [[ $(k -n argocd get "$w" -o jsonpath='{.status.readyReplicas}') == "$(k -n argocd get "$w" -o jsonpath='{.spec.replicas}')" ]] ||
    fail "$w is not ready"
done
k -n argocd port-forward svc/argocd-server 18443:443 >"$work/pf.log" 2>&1 &
pf=$!
wait_for 60 "argocd-server answering /healthz" sh -c "curl -fsSk --max-time 5 https://127.0.0.1:18443/healthz | grep -qx ok"
kill "$pf" 2>/dev/null
wait "$pf" 2>/dev/null || true
pf=""
# Its redis-secret-init hook Job is not part of the release; its TTL
# (60 s) removes it and its pod.
uninstall argocd argocd
echo "popular charts check passed: ingress-nginx and Traefik install and route an Ingress through their NodePorts, Argo CD installs and its server answers, each uninstalls"
