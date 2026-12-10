#!/usr/bin/env bash
# M3 step 4's corpus case (PLAN.md §12.2, ADR 0028): cert-manager v1.19.1's
# published chart installs with Helm 4's defaults against
# `kubemu up --executor real` and issues certificates through its own
# admission webhooks. Run as root after building as the user:
#   cargo build -q -p kubemu-cli
#   sudo -E KUBECTL="$(mise which kubectl)" HELM="$(mise which helm)" scripts/cert-manager-check.sh
# Checks: `helm install` (CRDs included) succeeds, which needs the chart's
# startupapicheck hook Job to create a Certificate with dryRun through the
# webhook once cainjector has put the webhook's CA into both webhook
# configurations; a self-signed ClusterIssuer, a CA Certificate from it, a
# CA Issuer from that, and Certificates from each become Ready with Secrets
# that `openssl verify` against their CA; a Certificate the validating
# webhook refuses is refused with its message; `helm uninstall` and
# deleting the CRDs leave nothing of the release.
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
VERSION=$(cat testing/corpus/cert-manager/VERSION)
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
  --cluster cm --pod-cidr 10.82.0.0/16 --service-cidr 10.83.0.0/16 \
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
  echo "CERT-MANAGER FAIL: $*"
  cat "$log"
  k get pods,jobs -A -o wide || true
  k get certificates,certificaterequests,issuers,clusterissuers -A -o yaml || true
  for p in $(k -n cert-manager get pods -o name 2>/dev/null); do
    echo "--- $p"
    k -n cert-manager logs "$p" --all-containers --tail 60 || true
  done
  exit 1
}
wait_for() {
  local secs=$1 what=$2
  shift 2
  for _ in $(seq $((secs * 4))); do "$@" >/dev/null 2>&1 && return; sleep 0.25; done
  fail "timed out waiting for $what"
}
ready() { [ "$(k -n "$1" get certificate "$2" -o jsonpath='{.status.conditions[?(@.type=="Ready")].status}')" = True ]; }
secret_pem() { k -n "$1" get secret "$2" -o jsonpath="{.data.${3//./\\.}}" | base64 -d; }

compat_scenario cert-manager-install
# Helm 4's defaults: server-side apply, no --wait. The startupapicheck
# post-install hook makes `helm install` wait for the webhook to answer;
# 10 minutes, as quay.io can take minutes per image.
"$HELM" install cert-manager cert-manager --repo https://charts.jetstack.io --version "$VERSION" \
  --namespace cert-manager --create-namespace --set crds.enabled=true --timeout 10m >"$work/helm.log" 2>&1 ||
  fail "helm install: $(cat "$work/helm.log")"
for w in validating mutating; do
  bundle=$(k get "${w}webhookconfiguration" cert-manager-webhook -o jsonpath='{.webhooks[0].clientConfig.caBundle}')
  [ -n "$bundle" ] || fail "cainjector left the $w webhook's caBundle empty"
done

compat_scenario cert-manager-issue
k apply -f - >/dev/null <<'EOF' || fail "issuers"
apiVersion: cert-manager.io/v1
kind: ClusterIssuer
metadata:
  name: selfsigned
spec:
  selfSigned: {}
---
apiVersion: cert-manager.io/v1
kind: Certificate
metadata:
  name: root-ca
  namespace: cert-manager
spec:
  isCA: true
  commonName: kubemu-test-ca
  secretName: root-ca
  privateKey:
    algorithm: ECDSA
    size: 256
  issuerRef:
    name: selfsigned
    kind: ClusterIssuer
---
apiVersion: v1
kind: Namespace
metadata:
  name: app
---
apiVersion: cert-manager.io/v1
kind: Certificate
metadata:
  name: self
  namespace: app
spec:
  secretName: self-tls
  dnsNames: [self.app.svc]
  issuerRef:
    name: selfsigned
    kind: ClusterIssuer
EOF
wait_for 120 "the CA certificate" ready cert-manager root-ca
k apply -f - >/dev/null <<'EOF' || fail "CA issuer"
apiVersion: cert-manager.io/v1
kind: ClusterIssuer
metadata:
  name: ca
spec:
  ca:
    secretName: root-ca
---
apiVersion: cert-manager.io/v1
kind: Certificate
metadata:
  name: web
  namespace: app
spec:
  secretName: web-tls
  dnsNames: [web.app.svc, web.example.com]
  issuerRef:
    name: ca
    kind: ClusterIssuer
EOF
wait_for 120 "the CA-issued certificate" ready app web
wait_for 60 "the self-signed certificate" ready app self
secret_pem cert-manager root-ca tls.crt >"$work/ca.crt"
secret_pem app web-tls tls.crt >"$work/web.crt"
secret_pem app web-tls ca.crt >"$work/web-ca.crt"
openssl verify -CAfile "$work/ca.crt" "$work/web.crt" >/dev/null || fail "web's certificate does not verify against the CA"
cmp -s "$work/ca.crt" "$work/web-ca.crt" || fail "web's ca.crt is not the CA"
openssl x509 -in "$work/web.crt" -noout -ext subjectAltName | grep -q 'DNS:web.example.com' ||
  fail "web's certificate lacks its DNS name"
secret_pem app self-tls tls.crt >"$work/self.crt"
openssl verify -CAfile "$work/self.crt" "$work/self.crt" >/dev/null || fail "the self-signed certificate does not verify against itself"
# The validating webhook refuses what the CRD's schema allows.
invalid=$(cat <<'EOF'
apiVersion: cert-manager.io/v1
kind: Certificate
metadata:
  name: invalid
  namespace: app
spec:
  secretName: invalid-tls
  issuerRef:
    name: ca
    kind: ClusterIssuer
EOF
)
out=$(k apply -f - 2>&1 <<<"$invalid") && fail "an invalid Certificate was accepted: $out"
grep -q 'admission webhook "webhook.cert-manager.io" denied the request' <<<"$out" ||
  fail "the invalid Certificate was refused, but not by the webhook: $out"

compat_scenario cert-manager-uninstall
k delete namespace app --wait=false >/dev/null
k delete clusterissuers --all >/dev/null
"$HELM" uninstall cert-manager --namespace cert-manager --wait >/dev/null || fail "helm uninstall"
k delete crd -l app.kubernetes.io/instance=cert-manager >/dev/null || fail "deleting the CRDs"
# What any cluster keeps after the uninstall: the webhook's own CA Secret
# (not part of the release) and the CA Certificate's Secret (cert-manager
# sets no owner on certificate Secrets unless enableCertificateOwnerRef).
# Deleting the namespace, as cert-manager's uninstall docs do, removes them.
left() {
  k get all,secrets,configmaps,serviceaccounts,roles,rolebindings,leases -n cert-manager -o name |
    grep -vE '^(configmap/kube-root-ca.crt|serviceaccount/default|secret/cert-manager-webhook-ca|secret/root-ca)$' || true
  k get crd,clusterroles,clusterrolebindings,validatingwebhookconfigurations,mutatingwebhookconfigurations -o name |
    grep -i cert-manager || true
  k get namespace app -o name 2>/dev/null || true
}
nothing_left() { [ -z "$(left)" ]; }
for _ in $(seq 240); do nothing_left && break; sleep 0.25; done
nothing_left || fail "left after the uninstall: $(left | tr '\n' ' ')"
k delete namespace cert-manager --wait=false >/dev/null
wait_for 60 "the cert-manager namespace gone" eval '! k get namespace cert-manager'
echo "cert-manager check passed: helm install with startupapicheck, cainjector, self-signed and CA issuers whose certificates verify, a webhook refusal, a clean uninstall"
