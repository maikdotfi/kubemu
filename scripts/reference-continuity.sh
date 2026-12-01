#!/usr/bin/env bash
# App continuity across a Helm configuration change (issue #6), timed, on
# kubemu or kind with the same chart, images and assertions:
#   helm install testing/corpus/reference-app; wait for GET /info through
#   the ingress (PostgREST answers only once it has read Postgres); write a
#   row; record the app Service's UID and cluster IP; `helm upgrade
#   --reuse-values --set app.motd=...` (PostgREST's app.settings.motd, served
#   by /info); after the rollout, /info serves the new setting, the row reads
#   back and the Service's UID and IP are unchanged.
#
# Both as root (kubemu's real executor needs it; the memory sampler reads
# every process's smaps_rollup), with the tools pinned in mise.toml:
#   cargo build -q --release -p kubemu-cli
#   sudo KUBECTL="$(mise which kubectl)" HELM="$(mise which helm)" scripts/reference-continuity.sh kubemu [RUNS]
#   sudo KUBECTL="$(mise which kubectl)" HELM="$(mise which helm)" KIND="$(mise which kind)" scripts/reference-continuity.sh kind [RUNS]
#
# Each run gets a fresh cluster (kubemu: a new `kubemu up --executor real`
# on a shared --state-dir, so pulled images stay cached; kind: a new
# cluster with the images loaded from the host's Docker and ingress-nginx
# installed). One untimed priming run first fills the image caches, then
# RUNS (default 3) warm runs. Per run, in ms (monotonic clock) unless noted:
#   cluster_ready  start of the cluster until it can take the app: API up
#                  and the ingress controller serving (kind: plus image load)
#   app_ready      `helm install` until /info answers through the ingress
#   upgrade        `helm upgrade` until every assertion after it passed
#   total          start of the cluster until the last assertion
#   peak_mem_mib   peak of the summed PSS of every process on the host
#                  (0.5 s samples) above the sum before the first run: kubemu,
#                  its pods, or kind's node with dockerd and containerd;
#                  kernel memory and page cache are not counted
#   reset          tearing the cluster down (the isolation cost per run)
# Results go to stdout and to target/reference-continuity/TARGET.txt.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/compat.sh

target=${1:-}
runs=${2:-3}
case $target in
  kubemu) KUBEMU=${KUBEMU:-target/release/kubemu} ;;
  kind) KIND=${KIND:-$(mise which kind)} ;;
  *) echo "usage: $0 kubemu|kind [RUNS]" >&2; exit 2 ;;
esac
# Results for the compatibility report come from kubemu's runs; kind's is the baseline.
[[ $target == kubemu ]] || COMPAT_RESULTS=
compat_scenario helm-upgrade-continuity
[[ $(id -u) == 0 ]] || { echo "needs root: sudo $0 $target" >&2; exit 1; }
KUBECTL=${KUBECTL:-$(mise which kubectl)}
HELM=${HELM:-$(mise which helm)}
CHART=testing/corpus/reference-app
INGRESS_NGINX=https://raw.githubusercontent.com/kubernetes/ingress-nginx/controller-v1.15.1/deploy/static/provider/kind/deploy.yaml
KIND_HTTP_PORT=${KIND_HTTP_PORT:-18080}
out_dir=target/reference-continuity
mkdir -p "$out_dir"
out="$out_dir/$target.txt"
: >"$out"

work=$(mktemp -d)
export KUBECONFIG="$work/kubeconfig"
# Run as root with the user's $HOME: keep kubectl's and helm's caches out of it.
export KUBECACHEDIR="$work/kube-cache" HELM_CACHE_HOME="$work/helm-cache" \
  HELM_CONFIG_HOME="$work/helm-config" HELM_DATA_HOME="$work/helm-data"
state=${STATE_DIR:-/tmp/kubemu-continuity}
pid="" sampler=""
teardown() {
  if [[ $target == kubemu ]]; then
    [[ -n $pid ]] && { kill -INT "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; }
    for _ in $(seq 40); do pgrep -x kubemu-zygote >/dev/null || break; sleep 0.25; done
  else
    "$KIND" delete cluster --name continuity >/dev/null 2>&1 || true
  fi
  pid=""
}
cleanup() {
  [[ -n $sampler ]] && kill "$sampler" 2>/dev/null || true
  teardown
  rm -rf "$work"
}
trap 'compat_finish $?; cleanup' EXIT

# ms since boot: monotonic, unlike date (CI runners' clocks get stepped).
now() { awk '{ printf "%d", $1 * 1000 }' /proc/uptime; }
# cat fails on processes that exit while it reads.
mem_used_kib() { { cat /proc/[0-9]*/smaps_rollup 2>/dev/null || true; } | awk '/^Pss:/ { s += $2 } END { print s }'; }
k() { "$KUBECTL" "$@"; }
fail() {
  echo "CONTINUITY FAIL ($target): $*"
  [[ -f $work/up.log ]] && tail -50 "$work/up.log"
  k get pods -A -o wide || true
  for p in $(k get pods -o name 2>/dev/null); do k logs "$p" --all-containers --tail 30 || true; done
  exit 1
}
wait_for() {
  local secs=$1 what=$2
  shift 2
  for _ in $(seq $((secs * 10))); do "$@" >/dev/null 2>&1 && return; sleep 0.1; done
  fail "timed out waiting for $what"
}
app() { curl -fsS --max-time 5 -H 'Host: app.test' "$@"; }

images=(docker.io/postgrest/postgrest:v12.2.12 docker.io/library/postgres:17.6-alpine)
if [[ $target == kind ]]; then
  # Tags, not digests: `kind load` imports by tag.
  curl -fsSL "$INGRESS_NGINX" | sed -E 's/@sha256:[0-9a-f]+//' >"$work/ingress-nginx.yaml"
  mapfile -t ingress_images < <(sed -n 's/^ *image: //p' "$work/ingress-nginx.yaml" | sort -u)
  for i in "${images[@]}" "${ingress_images[@]}"; do docker pull -q --platform linux/amd64 "$i" >/dev/null; done
  # One platform: `kind load docker-image` fails on multi-platform images
  # in Docker's containerd image store.
  docker save --platform linux/amd64 -o "$work/images.tar" "${images[@]}" "${ingress_images[@]}"
  cat >"$work/kind.yaml" <<YAML
kind: Cluster
apiVersion: kind.x-k8s.io/v1alpha4
nodes:
- role: control-plane
  labels: {ingress-ready: "true"}
  extraPortMappings:
  - {containerPort: 80, hostPort: $KIND_HTTP_PORT, listenAddress: 127.0.0.1}
YAML
fi

# Starts the cluster; sets $base (the ingress URL).
start_cluster() {
  local run=$1
  if [[ $target == kubemu ]]; then
    rm -rf "$state/clusters/cont$run" # a fresh cluster; only the images are shared
    "$KUBEMU" up --executor real --state-dir "$state" --volume-dir "$work/volumes" --port 0 \
      --cluster "cont$run" --ingress-port 0 --pod-cidr 10.82.0.0/16 --service-cidr 10.83.0.0/16 \
      --kubeconfig "$KUBECONFIG" 2>"$work/up.log" &
    pid=$!
    wait_for 30 "kubemu serving" grep -q serving "$work/up.log"
    base="http://127.0.0.1:$(sed -n 's/^kubemu: ingress on [0-9.]*:\([0-9]*\).*/\1/p' "$work/up.log")"
    wait_for 30 "the default ServiceAccount" k get sa default
  else
    "$KIND" create cluster --name continuity --config "$work/kind.yaml" --kubeconfig "$KUBECONFIG" >"$work/create.log" 2>&1 ||
      fail "kind create cluster: $(cat "$work/create.log")"
    "$KIND" load image-archive --name continuity "$work/images.tar" >"$work/load.log" 2>&1 ||
      fail "kind load image-archive: $(cat "$work/load.log")"
    k apply -f "$work/ingress-nginx.yaml" >/dev/null
    k -n ingress-nginx rollout status deploy/ingress-nginx-controller --timeout=180s >/dev/null ||
      fail "ingress-nginx controller"
    # The chart names no class; kubemu's built-in class is the default.
    k annotate ingressclass nginx ingressclass.kubernetes.io/is-default-class=true >/dev/null
    base="http://127.0.0.1:$KIND_HTTP_PORT"
    wait_for 30 "the ingress controller answering" sh -c "curl -s -o /dev/null -w '%{http_code}' $base/ | grep -q 404"
    wait_for 30 "the default ServiceAccount" k get sa default
  fi
}

run_once() {
  local run=$1 cache=$2
  local t0 t1 t2 t3 t4 t5
  echo "$mem0" >"$work/peak"
  (
    set +e
    peak=$mem0
    while :; do
      m=$(mem_used_kib)
      [[ $m =~ ^[0-9]+$ ]] && ((m > peak)) && peak=$m && echo "$peak" >"$work/peak"
      sleep 0.5
    done
  ) &
  sampler=$!
  t0=$(now)
  start_cluster "$run"
  t1=$(now)

  local password motd
  password=$(head -c 12 /dev/urandom | base64 | tr -d '/+=')
  "$HELM" install ref "$CHART" --server-side=false --set "postgres.password=$password" >/dev/null ||
    fail "helm install"
  healthy() { app "$base/info" | grep -q '"greeting":"hello from postgres"'; }
  wait_for 300 "the app to answer through the ingress" healthy
  t2=$(now)
  app "$base/info" | grep -q '"motd":"hello"' || fail "initial setting: $(app "$base/info")"
  local row="written before the upgrade at $(date +%s%N)"
  app -X POST -H 'Content-Type: application/json' -d "{\"text\": \"$row\"}" "$base/greetings" >/dev/null ||
    fail "POST /greetings"
  local svc
  svc=$(k get svc ref-app -o jsonpath='{.metadata.uid} {.spec.clusterIP}')

  t3=$(now)
  motd="upgraded in run $run"
  "$HELM" upgrade ref "$CHART" --server-side=false --reuse-values --set "app.motd=$motd" >/dev/null ||
    fail "helm upgrade"
  k rollout status deploy/ref-app --timeout=180s >/dev/null || fail "rollout after the upgrade"
  new_setting() { app "$base/info" | grep -qF "\"motd\":\"$motd\""; }
  wait_for 30 "the new setting through the app" new_setting
  app "$base/greetings?id=eq.2" | grep -qF "$row" || fail "the row after the upgrade: $(app "$base/greetings")"
  [[ $(k get svc ref-app -o jsonpath='{.metadata.uid} {.spec.clusterIP}') == "$svc" ]] ||
    fail "Service identity changed: $svc -> $(k get svc ref-app -o jsonpath='{.metadata.uid} {.spec.clusterIP}')"
  [[ $(k get deploy ref-app -o jsonpath='{.metadata.annotations.deployment\.kubernetes\.io/revision}') == 2 ]] ||
    fail "Deployment revision after the upgrade"
  t4=$(now)
  kill "$sampler" 2>/dev/null || true
  wait "$sampler" 2>/dev/null || true
  sampler=""
  local peak=$(( ($(cat "$work/peak") - mem0) / 1024 ))

  teardown
  t5=$(now)
  local line="target=$target run=$run cache=$cache cluster_ready=$((t1 - t0)) app_ready=$((t2 - t1)) upgrade=$((t4 - t3)) total=$((t4 - t0)) peak_mem_mib=$peak reset=$((t5 - t4))"
  echo "$line" | tee -a "$out"
}

# Measured once: right after a teardown the last run's processes may still
# be exiting.
mem0=$(mem_used_kib)
# Priming run: pulls (kubemu) into the shared state dir; not reported as warm.
cache=warm
[[ $target == kubemu && ! -d $state/images ]] && cache=cold
run_once 0 "$cache"
for r in $(seq "$runs"); do run_once "$r" warm; done

# Medians of the warm runs.
summary="median of $runs warm runs: target=$target"
for key in cluster_ready app_ready upgrade total peak_mem_mib reset; do
  summary+=" $key=$(grep -v ' run=0 ' "$out" | grep -o " $key=[0-9]*" | cut -d= -f2 | sort -n |
    awk '{ a[NR] = $1 } END { print (NR % 2) ? a[(NR + 1) / 2] : int((a[NR / 2] + a[NR / 2 + 1]) / 2) }')"
done
echo "$summary" | tee -a "$out"
echo "reference continuity ($target) passed: install, a row written, helm upgrade of app.motd, the new setting served, the row read back, the Service UID and IP unchanged"
