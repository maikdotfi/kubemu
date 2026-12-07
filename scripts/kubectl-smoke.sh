#!/usr/bin/env bash
# M1 exit criterion: kubectl get/apply/delete/watch against
# `kubemu up`, kubectl logs/exec/attach/port-forward, plus the typed clients that send protobuf bodies (kubectl's
# typed commands, a Helm install; ADR 0014). Uses the kubectl and helm
# pinned in mise.toml.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/compat.sh

KUBECTL=${KUBECTL:-$(mise which kubectl)}
HELM=${HELM:-$(mise which helm)}
cargo build -q -p kubemu-cli
work=$(mktemp -d)
log="$work/up.log"
export KUBECONFIG="$work/kubeconfig"
target/debug/kubemu up --executor sim --port 0 --cluster smoke --kubeconfig "$KUBECONFIG" \
  --pod-cidr 10.201.0.0/24 --service-cidr 10.200.0.0/24 --ingress-port 0 2>"$log" &
pid=$!
trap 'compat_finish $?; kill $pid 2>/dev/null || true; rm -rf "$work"' EXIT
for _ in $(seq 100); do grep -q serving "$log" && break; sleep 0.1; done
grep -q serving "$log" || { cat "$log"; exit 1; }

k() { "$KUBECTL" "$@"; }
fail() { echo "SMOKE FAIL: $*"; cat "$log"; exit 1; }
expect() { [ "$1" = "$2" ] || fail "$3: got '$1', want '$2'"; }

compat_scenario api-discovery
k version >/dev/null
grep -q '^pods ' <<<"$(k api-resources)" || fail "api-resources lists pods"
expect "$(k get ns -o name | sort | tr '\n' ' ')" "namespace/default namespace/kube-node-lease namespace/kube-public namespace/kube-system " "system namespaces"

compat_scenario apply-reapply
cat >"$work/app.yaml" <<'YAML'
apiVersion: v1
kind: Namespace
metadata: {name: smoke}
---
apiVersion: v1
kind: ConfigMap
metadata: {name: settings, namespace: smoke}
data: {mode: fast}
---
apiVersion: v1
kind: Pod
metadata: {name: web, namespace: smoke, labels: {app: web}}
spec:
  containers: [{name: web, image: nginx, ports: [{name: http, containerPort: 80}]}]
---
apiVersion: v1
kind: Service
metadata: {name: web, namespace: smoke}
spec:
  selector: {app: web}
  ports: [{port: 8080, targetPort: http}]
YAML
k apply -f "$work/app.yaml" >/dev/null
# Cluster IPs come from --service-cidr; the `kubernetes` Service has the first.
expect "$(k get svc kubernetes -o jsonpath='{.spec.clusterIP}')" "10.200.0.1" "kubernetes Service"
svcip=$(k -n smoke get svc web -o jsonpath='{.spec.clusterIP}')
[[ $svcip == 10.200.0.* ]] || fail "Service IP $svcip outside --service-cidr"
sed -i.bak 's/mode: fast/mode: slow/' "$work/app.yaml"
expect "$(k apply -f "$work/app.yaml" | grep settings)" "configmap/settings configured" "re-apply"
expect "$(k -n smoke get cm settings -o jsonpath='{.data.mode}')" "slow" "apply updated data"
expect "$(k -n smoke get svc web -o jsonpath='{.spec.clusterIP}')" "$svcip" "re-apply keeps the cluster IP"

compat_scenario watch-writes
# Watch while writing.
# One ConfigMap: the namespace also holds kube-root-ca.crt (ADR 0020).
k -n smoke get cm settings -w --output-watch-events --no-headers >"$work/watch" 2>&1 &
wpid=$!
sleep 1
k -n smoke patch cm settings --type=merge -p '{"data":{"mode":"patched"}}' >/dev/null
k -n smoke get cm settings -o json | sed 's/"patched"/"replaced"/' | k replace -f - >/dev/null
k -n smoke delete cm settings >/dev/null
for _ in $(seq 50); do grep -q DELETED "$work/watch" && break; sleep 0.1; done
kill $wpid 2>/dev/null || true
expect "$(awk '{print $1}' "$work/watch" | tr '\n' ' ')" "ADDED MODIFIED MODIFIED DELETED " "watch events"

compat_scenario sim-pod-lifecycle
# Controllers: the node, default ServiceAccounts, scheduling, the
# simulated kubelet and endpoints.
expect "$(k get nodes -o name)" "node/smoke-node" "logical node"
k -n smoke wait --for=condition=Ready pod/web --timeout=10s >/dev/null
expect "$(k -n smoke get sa default -o name)" "serviceaccount/default" "default ServiceAccount"
ip=$(k -n smoke get pod web -o jsonpath='{.status.podIP}')
[[ $ip == 10.201.0.* ]] || fail "pod IP $ip outside --pod-cidr"
expect "$(k -n smoke get endpoints web -o jsonpath='{.subsets[0].addresses[0].ip}:{.subsets[0].ports[0].port}')" "$ip:80" "endpoints"
expect "$(k -n smoke get endpointslices -l kubernetes.io/service-name=web -o jsonpath='{.items[0].endpoints[0].addresses[0]}')" "$ip" "endpointslice"

compat_scenario sim-pod-streams
# Pod streams (ADR 0021) with kubectl's own clients:
# WebSocket by default, SPDY with the fallback forced. Under the sim they
# are synthetic: lifecycle log lines, exec builtins, echoing attach and
# port-forward.
expect "$(k -n smoke logs web)" "kubemu sim: container web started; the sim executor runs no processes (use --executor real)" "kubectl logs"
k -n smoke logs web --timestamps --tail=1 | grep -Eq '^[0-9-]{10}T[0-9:]{8}\.[0-9]{9}Z kubemu sim: ' || fail "kubectl logs --timestamps --tail=1"
expect "$(k -n smoke logs web --tail=0)" "" "kubectl logs --tail=0"
expect "$(k -n smoke exec web -- echo hello world 2>&1)" "hello world" "kubectl exec (WebSocket)"
expect "$(echo piped | k -n smoke exec -i web -- cat 2>&1)" "piped" "kubectl exec -i (WebSocket)"
expect "$(echo spdy-in | KUBECTL_REMOTE_COMMAND_WEBSOCKETS=false k -n smoke exec -i web -- cat 2>&1)" "spdy-in" "kubectl exec -i (SPDY)"
set +e
k -n smoke exec web -- sh -c 'exit 3' 2>/dev/null; rc=$?
out=$(KUBECTL_REMOTE_COMMAND_WEBSOCKETS=false k -n smoke exec web -- ls / 2>&1); rc2=$?
set -e
expect "$rc" "3" "kubectl exec exit code"
expect "$rc2" "127" "kubectl exec of a command the sim lacks (SPDY)"
grep -q 'kubemu sim: ls /: the sim executor runs no processes' <<<"$out" || fail "sim exec message: $out"
expect "$(echo attached-in | k -n smoke attach -i web 2>/dev/null | tail -1)" "attached-in" "kubectl attach -i"
# port-forward: an echo server under the sim, over the WebSocket tunnel and plain SPDY.
pf_echo() {
  python3 -c '
import socket, sys
s = socket.create_connection(("127.0.0.1", int(sys.argv[1])), timeout=5)
s.sendall(sys.argv[2].encode()); s.shutdown(socket.SHUT_WR)
d = b""
while (b := s.recv(4096)): d += b
print(d.decode())' "$@"
}
for mode in true false; do
  KUBECTL_PORT_FORWARD_WEBSOCKETS=$mode k -n smoke port-forward pod/web :80 >"$work/pf" 2>&1 &
  pfpid=$!
  for _ in $(seq 50); do grep -q 'Forwarding from 127' "$work/pf" && break; sleep 0.1; done
  port=$(sed -n 's/^Forwarding from 127.0.0.1:\([0-9]*\) .*/\1/p' "$work/pf")
  [ -n "$port" ] || fail "port-forward did not start: $(cat "$work/pf")"
  expect "$(pf_echo "$port" "ping-$mode")" "ping-$mode" "kubectl port-forward (websockets=$mode)"
  expect "$(pf_echo "$port" "again-$mode")" "again-$mode" "second port-forward connection (websockets=$mode)"
  kill $pfpid 2>/dev/null || true
  wait $pfpid 2>/dev/null || true
done
# --previous after a crash, and -f ending when the container does.
printf 'apiVersion: v1\nkind: Pod\nmetadata: {name: crash, annotations: {kubemu.dev/sim-exit.main: "3"}}\nspec: {containers: [{name: main, image: busybox}]}\n' | k -n smoke apply -f - >/dev/null
k -n smoke wait --for=jsonpath='{.status.containerStatuses[0].restartCount}'=1 pod/crash --timeout=30s >/dev/null || fail "crash pod restarts"
expect "$(k -n smoke logs crash --previous | tail -1)" "kubemu sim: container main exited with code 3 (Error)" "kubectl logs --previous"
k -n smoke run once --image=busybox --restart=Never >/dev/null
k -n smoke wait --for=condition=Ready pod/once --timeout=10s >/dev/null
timeout 20 "$KUBECTL" -n smoke logs -f once >"$work/follow" || fail "kubectl logs -f did not end with its container"
expect "$(tail -1 "$work/follow")" "kubemu sim: container once exited with code 0 (Completed)" "kubectl logs -f"
k -n smoke delete pod crash once --wait=false >/dev/null

compat_scenario table-output
k -n smoke label pod web tier=fe >/dev/null
expect "$(k -n smoke get pods -l tier=fe -o name)" "pod/web" "label selector"
k get cm -A --field-selector metadata.namespace=kube-system >/dev/null
# Server-side Table output: upstream's columns, wide ones and labels too.
expect "$(k -n smoke get pod web -o wide --show-labels | head -1 | tr -s ' ')" "NAME READY STATUS RESTARTS AGE IP NODE NOMINATED NODE READINESS GATES LABELS" "table columns"
expect "$(k -n smoke get pod web --no-headers | awk '{print $2, $3}')" "1/1 Running" "table cells"
compat_scenario pod-update-validation
# Pod specs are immutable but for images and a few fields (ValidatePodUpdate).
k -n smoke set image pod web web=nginx:2 >/dev/null || fail "pod image update"
if out=$(k -n smoke patch pod web -p '{"spec":{"restartPolicy":"Never"}}' 2>&1); then fail "pod spec update accepted"; fi
grep -q "pod updates may not change fields other than" <<<"$out" || fail "pod spec update message: $out"
k -n smoke delete pod web >/dev/null
expect "$(k -n smoke get pods -o name)" "" "pod deleted"
compat_scenario typed-create
# Typed commands send protobuf bodies (ADR 0014).
k -n smoke create configmap typed --from-literal=a=b >/dev/null
expect "$(k -n smoke get cm typed -o jsonpath='{.data.a}')" "b" "typed create configmap"
k -n smoke create secret generic typed --from-literal=p=q >/dev/null
expect "$(k -n smoke get secret typed -o jsonpath='{.data.p}')" "cQ==" "typed create secret"
expect "$(k auth can-i create pods)" "yes" "auth can-i"
compat_scenario deployment-rollout
# apps/v1 and batch/v1: typed creates, the scale
# subresource, a generated Job selector, category `all`.
k -n smoke create deployment web --image=nginx --replicas=2 >/dev/null
expect "$(k -n smoke get deploy web -o jsonpath='{.spec.replicas}/{.metadata.generation}')" "2/1" "typed create deployment"
k -n smoke scale deploy web --replicas=3 >/dev/null
expect "$(k -n smoke get deploy web -o jsonpath='{.spec.replicas}/{.metadata.generation}')" "3/2" "kubectl scale"
# Workload controllers (step 2b): a rollout finishes, history lists both
# revisions, undo goes back to the first template as revision 3.
k -n smoke rollout status deploy web --timeout=30s >/dev/null || fail "rollout status"
k -n smoke set image deploy web nginx=nginx:2 >/dev/null
k -n smoke rollout status deploy web --timeout=30s >/dev/null || fail "rollout status after set image"
expect "$(k -n smoke rollout history deploy web | awk 'NR>2 && NF {print $1}' | tr '\n' ' ')" "1 2 " "rollout history"
k -n smoke rollout undo deploy web >/dev/null || fail "rollout undo"
k -n smoke rollout status deploy web --timeout=30s >/dev/null || fail "rollout status after undo"
expect "$(k -n smoke get deploy web -o jsonpath='{.spec.template.spec.containers[0].image}/{.metadata.annotations.deployment\.kubernetes\.io/revision}/{.status.readyReplicas}')" "nginx/3/3" "rollout undo"
compat_scenario hpa-bounds
# ADR 0039: autoscaling/v2 HPAs, kept within their bounds, no metrics.
k -n smoke autoscale deploy web --min=4 --max=5 >/dev/null || fail "kubectl autoscale"
k -n smoke wait --for=jsonpath='{.spec.replicas}'=4 deploy/web --timeout=30s >/dev/null || fail "hpa raises to minReplicas"
k -n smoke wait --for=condition=ScalingActive=False hpa/web --timeout=30s >/dev/null || fail "hpa reports missing metrics"
expect "$(k -n smoke get hpa web -o jsonpath='{.status.conditions[?(@.type=="ScalingActive")].reason}')" "FailedGetResourceMetric" "hpa without metrics"
grep -q 'cpu: <unknown>/80%' <<<"$(k -n smoke get hpa web)" || fail "kubectl get hpa targets column"
k -n smoke delete hpa web >/dev/null
compat_scenario job-completion
k -n smoke create job pi --image=perl -- perl -e 1 >/dev/null
expect "$(k -n smoke get job pi -o jsonpath='{.spec.template.metadata.labels.job-name}')" "pi" "generated job labels"
k -n smoke wait --for=condition=complete job/pi --timeout=30s >/dev/null || fail "job completes"
grep -q '^deployment.apps/web$' <<<"$(k -n smoke get all -o name)" || fail "get all lists deployments"
compat_scenario pvc-dir-provisioning
# Dir-backed PVCs (ADR 0018): the default class provisions and binds.
expect "$(k get sc standard -o jsonpath='{.provisioner}')" "kubemu.dev/dir" "default storage class"
printf 'apiVersion: v1\nkind: PersistentVolumeClaim\nmetadata: {name: data}\nspec: {accessModes: [ReadWriteOnce], resources: {requests: {storage: 1Gi}}}\n' | k -n smoke apply -f - >/dev/null
k -n smoke wait --for=jsonpath='{.status.phase}'=Bound pvc/data --timeout=30s >/dev/null || fail "pvc binds"
expect "$(k get pv "$(k -n smoke get pvc data -o jsonpath='{.spec.volumeName}')" -o jsonpath='{.spec.hostPath.type}/{.status.phase}')" "DirectoryOrCreate/Bound" "provisioned pv"
compat_scenario sim-ingress-routing
# Built-in ingress (ADR 0022): pods are simulated, so a routed request
# answers 503 naming its route; HTTP and HTTPS share the one port.
iport=$(sed -n 's/^kubemu: ingress on [0-9.]*:\([0-9]*\).*/\1/p' "$log")
[ -n "$iport" ] || fail "ingress port in the log"
expect "$(k get ingressclass kubemu -o jsonpath='{.spec.controller}/{.metadata.annotations.ingressclass\.kubernetes\.io/is-default-class}')" "kubemu.dev/ingress/true" "default ingress class"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -subj /CN=web.smoke.test \
  -addext subjectAltName=DNS:web.smoke.test -keyout "$work/tls.key" -out "$work/tls.crt" 2>/dev/null
k -n smoke create secret tls web-tls --cert "$work/tls.crt" --key "$work/tls.key" >/dev/null
cat <<'YAML' | k -n smoke apply -f - >/dev/null
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata: {name: web}
spec:
  defaultBackend: {service: {name: kubernetes-none, port: {number: 1}}}
  tls: [{hosts: [web.smoke.test], secretName: web-tls}]
  rules:
  - host: web.smoke.test
    http:
      paths:
      - {path: /app, pathType: Prefix, backend: {service: {name: web, port: {number: 8080}}}}
YAML
expect "$(k -n smoke get ing web -o jsonpath='{.spec.ingressClassName}')" "kubemu" "ingress class defaulted"
k -n smoke wait --for=jsonpath='{.status.loadBalancer.ingress[0].ip}'=127.0.0.1 ing/web --timeout=30s >/dev/null || fail "ingress status"
icurl() { curl -s -o /dev/null -w '%{http_code} %header{x-kubemu-backend}' "$@"; }
expect "$(icurl -H 'Host: web.smoke.test' "http://127.0.0.1:$iport/app/x")" "503 smoke/web:8080" "ingress routes by host and path"
expect "$(icurl -H 'Host: web.smoke.test' "http://127.0.0.1:$iport/other")" "503 " "ingress default backend (missing Service)"
expect "$(icurl -H 'Host: elsewhere.test' "http://127.0.0.1:$iport/app")" "503 " "ingress default backend for other hosts"
expect "$(icurl --cacert "$work/tls.crt" --resolve "web.smoke.test:$iport:127.0.0.1" "https://web.smoke.test:$iport/app")" "503 smoke/web:8080" "ingress TLS from the Secret"
k -n smoke delete ing web >/dev/null
expect "$(icurl "http://127.0.0.1:$iport/")" "404 " "no ingress, no route"
compat_scenario self-subject-access-review
expect "$(printf '%s' '{"apiVersion":"authorization.k8s.io/v1","kind":"SelfSubjectAccessReview","spec":{"resourceAttributes":{"verb":"create","resource":"pods"}}}' \
  | k create -f - -o jsonpath='{.status.allowed}')" "true" "self-subject access review"
compat_scenario rbac-enforced
# RBAC (ADR 0036): a ServiceAccount's token may do nothing until a binding
# grants it; then exactly what the bound role says.
tok=$(k -n smoke create token default)
expect "$(k --token="$tok" -n smoke auth can-i list pods || true)" "no" "a ServiceAccount's can-i before a binding"
out=$(k --token="$tok" -n smoke get pods 2>&1) && fail "a ServiceAccount listed pods without a binding: $out"
grep -q 'User "system:serviceaccount:smoke:default" cannot list resource "pods" in API group "" in the namespace "smoke"' <<<"$out" ||
  fail "RBAC denial: $out"
k -n smoke create rolebinding smoke-view --clusterrole=view --serviceaccount=smoke:default >/dev/null
expect "$(k --token="$tok" -n smoke auth can-i list pods)" "yes" "a ServiceAccount's can-i with view"
expect "$(k --token="$tok" -n smoke auth can-i create pods || true)" "no" "view does not create"
k --token="$tok" -n smoke get pods >/dev/null || fail "a ServiceAccount bound to view lists pods"
compat_scenario impersonation
# Impersonation (ADR 0036): the admin acts as the ServiceAccount and gets
# exactly its rights; the ServiceAccount may not act as anyone.
sa=system:serviceaccount:smoke:default
expect "$(k -n smoke auth can-i list pods --as "$sa")" "yes" "can-i --as a ServiceAccount bound to view"
expect "$(k -n smoke auth can-i create pods --as "$sa" || true)" "no" "can-i --as: view does not create"
out=$(k -n smoke create configmap as-sa --as "$sa" 2>&1) && fail "--as a ServiceAccount created a ConfigMap: $out"
grep -q "User \"$sa\" cannot create resource \"configmaps\"" <<<"$out" || fail "--as denial: $out"
expect "$(k auth whoami --as alice --as-group devs -o jsonpath='{.status.userInfo.username} {.status.userInfo.groups}')" \
  'alice ["devs","system:authenticated"]' "whoami --as --as-group"
out=$(k --token="$tok" -n smoke get pods --as alice 2>&1) && fail "a ServiceAccount impersonated alice: $out"
grep -q "User \"$sa\" cannot impersonate-on:user-info:list resource \"pods\"" <<<"$out" || fail "impersonation denial: $out"
compat_scenario server-side-apply
# Server-side apply (ADR 0025): two managers, a conflict, --force-conflicts,
# kubectl diff and a server dry run that change nothing.
printf 'apiVersion: v1\nkind: ConfigMap\nmetadata: {name: ssa, namespace: smoke}\ndata: {a: "1", b: "2"}\n' >"$work/ssa.yaml"
k apply --server-side --field-manager=alice -f "$work/ssa.yaml" >/dev/null || fail "server-side apply"
rv=$(k -n smoke get cm ssa -o jsonpath='{.metadata.resourceVersion}')
k apply --server-side --field-manager=alice -f "$work/ssa.yaml" >/dev/null || fail "server-side reapply"
expect "$(k -n smoke get cm ssa -o jsonpath='{.metadata.resourceVersion}')" "$rv" "unchanged reapply keeps the resourceVersion"
sed 's/a: "1"/a: "9"/' "$work/ssa.yaml" >"$work/ssa-bob.yaml"
out=$(k apply --server-side --field-manager=bob -f "$work/ssa-bob.yaml" 2>&1) && fail "conflicting apply succeeded"
grep -q 'conflict with "alice": .data.a' <<<"$out" || fail "conflict message: $out"
diffout=$(k diff --server-side --field-manager=bob --force-conflicts -f "$work/ssa-bob.yaml") && fail "kubectl diff found no change"
grep -q '^+  a: "9"' <<<"$diffout" || fail "kubectl diff: $diffout"
k apply --server-side --field-manager=bob --force-conflicts --dry-run=server -f "$work/ssa-bob.yaml" >/dev/null || fail "dry-run apply"
expect "$(k -n smoke get cm ssa -o jsonpath='{.data.a} {.metadata.resourceVersion}')" "1 $rv" "dry run changed nothing"
k apply --server-side --field-manager=bob --force-conflicts -f "$work/ssa-bob.yaml" >/dev/null || fail "--force-conflicts"
expect "$(k -n smoke get cm ssa -o jsonpath='{.data.a}')" "9" "forced apply"
expect "$(k -n smoke get cm ssa -o json --show-managed-fields | jq -c '[.metadata.managedFields[] | {manager, f: (.fieldsV1["f:data"] | keys)}] | sort_by(.manager)')" \
  '[{"manager":"alice","f":["f:b"]},{"manager":"bob","f":["f:a","f:b"]}]' "ownership after force"
k diff --server-side --field-manager=bob -f "$work/ssa-bob.yaml" >/dev/null || fail "kubectl diff after apply"
k -n smoke delete cm ssa >/dev/null
compat_scenario helm-install-uninstall
# Helm stores its release in a Secret through the typed client (protobuf),
# and applies the chart server-side (Helm 4's default).
mkdir -p "$work/chart/templates"
printf 'apiVersion: v2\nname: smoke\nversion: 0.1.0\n' >"$work/chart/Chart.yaml"
printf 'apiVersion: v1\nkind: ConfigMap\nmetadata: {name: from-helm}\ndata: {a: b}\n' >"$work/chart/templates/cm.yaml"
"$HELM" install rel "$work/chart" -n smoke >/dev/null || fail "helm install"
expect "$(k -n smoke get cm from-helm -o name)" "configmap/from-helm" "helm installed"
expect "$("$HELM" list -n smoke -q)" "rel" "helm list"
sed -i 's/{a: b}/{a: c}/' "$work/chart/templates/cm.yaml"
"$HELM" upgrade rel "$work/chart" -n smoke >/dev/null || fail "helm upgrade"
expect "$(k -n smoke get cm from-helm -o jsonpath='{.data.a}')" "c" "helm upgraded"
"$HELM" uninstall rel -n smoke >/dev/null || fail "helm uninstall"
expect "$(k -n smoke get cm from-helm --ignore-not-found -o name)" "" "helm uninstalled"
compat_scenario gateway-api-crds
# Gateway API's standard bundle (sha256-pinned; ADR 0040): ten CRDs whose
# CEL rules use the IP library, and an admission policy that is stored.
gw_version=$(cat testing/corpus/gateway-api/VERSION)
curl -fsSL -o "$work/standard-install.yaml" \
  "https://github.com/kubernetes-sigs/gateway-api/releases/download/$gw_version/standard-install.yaml" ||
  fail "downloading Gateway API $gw_version"
(cd "$work" && sha256sum -c --quiet "$OLDPWD/testing/corpus/gateway-api/standard-install.yaml.sha256") ||
  fail "Gateway API's bundle changed"
k apply --server-side -f "$work/standard-install.yaml" >/dev/null || fail "applying Gateway API's bundle"
expect "$(k get crd -o name | grep -c gateway.networking.k8s.io)" "10" "Gateway API CRDs"
expect "$(k get validatingadmissionpolicybinding -o name)" \
  "validatingadmissionpolicybinding.admissionregistration.k8s.io/safe-upgrades.gateway.networking.k8s.io" "the bundle's policy binding"
out=$(printf 'apiVersion: gateway.networking.k8s.io/v1\nkind: TLSRoute\nmetadata: {name: ip, namespace: smoke}\nspec: {hostnames: ["10.0.0.1"], parentRefs: [{name: gw}], rules: [{backendRefs: [{name: s, port: 443}]}]}\n' |
  k apply -f - 2>&1) && fail "a TLSRoute with an IP hostname was accepted"
grep -q 'Hostnames cannot contain an IP' <<<"$out" || fail "TLSRoute's isIP rule: $out"
k apply --server-side -f "$work/standard-install.yaml" >/dev/null || fail "reapplying Gateway API's bundle"
compat_scenario namespace-deletion
# Namespace deletion completes (namespace controller, GC of the slice).
k delete ns smoke --timeout=10s >/dev/null
expect "$(k get ns smoke --ignore-not-found -o name)" "" "namespace deleted"
echo "kubectl smoke: ok ($("$KUBECTL" version --client -o json | grep -m1 gitVersion | tr -d ' ",'), helm $("$HELM" version --short))"
