#!/usr/bin/env bash
# Real Helm charts launched, scaled and torn down, timed on kubemu or kind:
# runs the steps of testing/bench/workloads/lifecycle.feature (Gherkin) in
# order and times each one. A small benchmark for a manual comparison, not
# a CI gate; the numbers are in testing/bench/README.md.
#
# As root (kubemu's real executor needs it), with the tools pinned in mise.toml:
#   cargo build -q --release -p kubemu-cli
#   sudo KUBECTL="$(mise which kubectl)" HELM="$(mise which helm)" scripts/workload-bench.sh kubemu [RUNS]
#   sudo KUBECTL="$(mise which kubectl)" HELM="$(mise which helm)" KIND="$(mise which kind)" scripts/workload-bench.sh kind [RUNS]
#
# Each run starts a fresh cluster (kubemu: `kubemu up --executor real` on a
# shared --state-dir, so pulled images stay cached; kind: `kind create
# cluster`, then the charts' images loaded from the host's Docker), runs
# every scenario on it and tears it down. An untimed priming run fills the
# image caches, then RUNS (default 3) warm runs. Prints one line per step
# and run, in ms (monotonic clock), and the medians of the warm runs, to
# stdout and target/workload-bench/TARGET.txt.
set -euo pipefail
cd "$(dirname "$0")/.."

target=${1:-}
runs=${2:-3}
case $target in
  kubemu) KUBEMU=${KUBEMU:-target/release/kubemu} ;;
  kind) KIND=${KIND:-$(mise which kind)} ;;
  *) echo "usage: $0 kubemu|kind [RUNS]" >&2; exit 2 ;;
esac
[[ $(id -u) == 0 ]] || { echo "needs root: sudo $0 $target" >&2; exit 1; }
KUBECTL=${KUBECTL:-$(mise which kubectl)}
HELM=${HELM:-$(mise which helm)}
FEATURE=testing/bench/workloads/lifecycle.feature
PODINFO=oci://ghcr.io/stefanprodan/charts/podinfo PODINFO_VERSION=6.9.4
NATS_REPO=https://nats-io.github.io/k8s/helm/charts/ NATS_VERSION=2.15.3
images=(ghcr.io/stefanprodan/podinfo:6.9.4 docker.io/library/nats:2.15.3-alpine
  docker.io/natsio/nats-box:0.20.2)
out_dir=target/workload-bench
mkdir -p "$out_dir"
out="$out_dir/$target.txt"
: >"$out"

work=$(mktemp -d)
export KUBECONFIG="$work/kubeconfig"
# Run as root with the user's $HOME: keep kubectl's and helm's caches out of it.
export KUBECACHEDIR="$work/kube-cache" HELM_CACHE_HOME="$work/helm-cache" \
  HELM_CONFIG_HOME="$work/helm-config" HELM_DATA_HOME="$work/helm-data"
state=${STATE_DIR:-/tmp/kubemu-workload-bench}
pid="" up=""
teardown() {
  if [[ $target == kubemu ]]; then
    [[ -n $pid ]] && { kill -INT "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; }
    for _ in $(seq 40); do pgrep -x kubemu-zygote >/dev/null || break; sleep 0.25; done
  else
    "$KIND" delete cluster --name workload-bench >/dev/null 2>&1 || true
  fi
  pid="" up=""
}
trap 'teardown; rm -rf "$work"' EXIT

# ms since boot: monotonic, unlike date.
now() { awk '{ printf "%d", $1 * 1000 }' /proc/uptime; }
k() { "$KUBECTL" "$@"; }
fail() {
  echo "WORKLOAD BENCH FAIL ($target): $*"
  [[ -f $work/up.log ]] && tail -30 "$work/up.log"
  k get pods -A -o wide 2>/dev/null | tail -40 || true
  exit 1
}
wait_for() {
  local secs=$1 what=$2
  shift 2
  for _ in $(seq $((secs * 10))); do "$@" >/dev/null 2>&1 && return; sleep 0.1; done
  fail "timed out after ${secs}s waiting for $what"
}

# The charts, pulled once so runs do not time the chart download.
"$HELM" pull "$PODINFO" --version "$PODINFO_VERSION" -d "$work" >/dev/null
"$HELM" pull nats --repo "$NATS_REPO" --version "$NATS_VERSION" -d "$work" >/dev/null
chart() { case $1 in podinfo) echo "$work/podinfo-$PODINFO_VERSION.tgz" ;; nats) echo "$work/nats-$NATS_VERSION.tgz" ;; esac; }
if [[ $target == kind ]]; then
  for i in "${images[@]}"; do docker pull -q --platform linux/amd64 "$i" >/dev/null; done
  # One platform: `kind load` fails on multi-platform images in Docker's containerd store.
  docker save --platform linux/amd64 -o "$work/images.tar" "${images[@]}"
fi

# Given a running cluster: started once per run, on first use.
start_cluster() {
  [[ -n $up ]] && return
  if [[ $target == kubemu ]]; then
    rm -rf "$state/clusters/bench" # a fresh cluster; only the images are shared
    "$KUBEMU" up --executor real --state-dir "$state" --volume-dir "$work/volumes" --port 0 \
      --cluster bench --kubeconfig "$KUBECONFIG" 2>"$work/up.log" &
    pid=$!
    wait_for 30 "kubemu serving" grep -q serving "$work/up.log"
  else
    "$KIND" create cluster --name workload-bench --kubeconfig "$KUBECONFIG" >"$work/create.log" 2>&1 ||
      fail "kind create cluster: $(cat "$work/create.log")"
    "$KIND" load image-archive --name workload-bench "$work/images.tar" >/dev/null 2>&1 ||
      fail "kind load image-archive"
  fi
  wait_for 60 "the default ServiceAccount" k get sa default
  up=1
}

available() { [[ $(k -n "$2" get deploy "$1" -o jsonpath='{.status.availableReplicas}') == "$3" ]]; }
# A failing kubectl must not count as zero pods or no namespaces.
pod_count() { local p; p=$(k -n "$1" get pods -o name) && [[ $(grep -c . <<<"$p") == "$2" ]]; }
answers() {
  local port=19898
  k -n "$2" port-forward "svc/$1" "$port:$4" >"$work/pf.log" 2>&1 &
  local pf=$!
  wait_for 30 "port-forward to $1" curl -fsS --max-time 2 "http://127.0.0.1:$port$3"
  kill "$pf" 2>/dev/null || true
  wait "$pf" 2>/dev/null || true
}
nats_stream() {
  local replicas=$1 box=$2 ns=$3
  # The stream needs a JetStream meta leader, elected once the routes are up.
  wait_for 120 "a stream with $replicas replicas" \
    k -n "$ns" exec "$box" -- nats stream add bench --subjects bench --defaults --replicas "$replicas"
  k -n "$ns" exec "$box" -- nats pub bench hello >/dev/null || fail "nats pub"
  [[ $(k -n "$ns" exec "$box" -- nats stream info bench --json | grep -o '"messages": [0-9]*') == '"messages": 1' ]] ||
    fail "the stream did not store the message"
}

# One step of the feature, by its text.
step() {
  local s=$1
  if [[ $s == "a running cluster" ]]; then start_cluster
  elif [[ $s =~ ^chart\ \"([^\"]+)\"\ is\ installed\ as\ \"([^\"]+)\"\ in\ namespace\ \"([^\"]+)\"\ with\ \"([^\"]+)\"$ ]]; then
    "$HELM" install "${BASH_REMATCH[2]}" "$(chart "${BASH_REMATCH[1]}")" -n "${BASH_REMATCH[3]}" --create-namespace \
      --set "${BASH_REMATCH[4]}" >/dev/null || fail "helm install ${BASH_REMATCH[2]}"
  elif [[ $s =~ ^deployment\ \"([^\"]+)\"\ in\ namespace\ \"([^\"]+)\"\ has\ ([0-9]+)\ available\ replicas$ ]]; then
    wait_for 300 "$s" available "${BASH_REMATCH[@]:1:3}"
  elif [[ $s =~ ^service\ \"([^\"]+)\"\ in\ namespace\ \"([^\"]+)\"\ answers\ \"([^\"]+)\"\ on\ port\ ([0-9]+)$ ]]; then
    answers "${BASH_REMATCH[@]:1:4}"
  elif [[ $s =~ ^deployment\ \"([^\"]+)\"\ in\ namespace\ \"([^\"]+)\"\ is\ scaled\ to\ ([0-9]+)$ ]]; then
    k -n "${BASH_REMATCH[2]}" scale deploy "${BASH_REMATCH[1]}" --replicas "${BASH_REMATCH[3]}" >/dev/null
  elif [[ $s =~ ^namespace\ \"([^\"]+)\"\ has\ ([0-9]+)\ pods$ ]]; then
    wait_for 300 "$s" pod_count "${BASH_REMATCH[1]}" "${BASH_REMATCH[2]}"
  elif [[ $s =~ ^release\ \"([^\"]+)\"\ in\ namespace\ \"([^\"]+)\"\ is\ uninstalled$ ]]; then
    "$HELM" uninstall "${BASH_REMATCH[1]}" -n "${BASH_REMATCH[2]}" >/dev/null
  elif [[ $s =~ ^statefulset\ \"([^\"]+)\"\ in\ namespace\ \"([^\"]+)\"\ has\ ([0-9]+)\ ready\ replicas$ ]]; then
    ready() { [[ $(k -n "$2" get sts "$1" -o jsonpath='{.status.readyReplicas}') == "$3" ]]; }
    wait_for 300 "$s" ready "${BASH_REMATCH[@]:1:3}"
  elif [[ $s =~ ^a\ message\ published\ to\ a\ stream\ with\ ([0-9]+)\ replicas\ through\ \"([^\"]+)\"\ in\ namespace\ \"([^\"]+)\"\ is\ stored$ ]]; then
    nats_stream "${BASH_REMATCH[@]:1:3}"
  elif [[ $s =~ ^namespace\ \"([^\"]+)\"\ is\ deleted$ ]]; then
    k delete ns "${BASH_REMATCH[1]}" --wait=false >/dev/null
  elif [[ $s =~ ^namespace\ \"([^\"]+)\"\ is\ gone$ ]]; then
    wait_for 300 "$s" sh -c "'$KUBECTL' get ns '${BASH_REMATCH[1]}' 2>&1 | grep -q NotFound"
  elif [[ $s =~ ^chart\ \"([^\"]+)\"\ is\ installed\ ([0-9]+)\ times\ in\ parallel,\ each\ in\ its\ own\ namespace$ ]]; then
    local c i n=${BASH_REMATCH[2]} pids=()
    c=$(chart "${BASH_REMATCH[1]}")
    for i in $(seq "$n"); do "$HELM" install "p$i" "$c" -n "p$i" --create-namespace >/dev/null & pids+=($!); done
    for i in "${pids[@]}"; do wait "$i" || fail "a parallel helm install"; done
  elif [[ $s =~ ^every\ one\ of\ the\ ([0-9]+)\ podinfo\ deployments\ is\ available$ ]]; then
    for i in $(seq "${BASH_REMATCH[1]}"); do wait_for 300 "p$i-podinfo available" available "p$i-podinfo" "p$i" 1; done
  elif [[ $s =~ ^the\ ([0-9]+)\ namespaces\ are\ deleted$ ]]; then
    k delete ns $(seq -f 'p%g' "${BASH_REMATCH[1]}") --wait=false >/dev/null
  elif [[ $s =~ ^the\ ([0-9]+)\ namespaces\ are\ gone$ ]]; then
    gone() { local ns; ns=$(k get ns -o name) && ! grep -qE '^namespace/p[0-9]+$' <<<"$ns"; }
    wait_for 300 "$s" gone
  else
    fail "no step matches: $s"
  fi
}

run_once() {
  local run=$1 cache=$2 scenario="" n=0 line kw text t0 t1 total0 tags="" skip=""
  total0=$(now)
  while IFS= read -r line; do
    if [[ $line =~ ^\ *(@.*)$ ]]; then
      tags=${BASH_REMATCH[1]}
    elif [[ $line =~ ^\ *Scenario:\ (.*)$ ]]; then
      scenario=${BASH_REMATCH[1]} n=0 skip=""
      # @kubemu-gap: a scenario kubemu cannot pass yet; the comment above it names the issue.
      [[ $target == kubemu && " $tags " == *" @kubemu-gap "* ]] && skip=1
      tags=""
      echo "  Scenario: $scenario${skip:+ (skipped: @kubemu-gap)}"
    elif [[ -z $skip && $line =~ ^\ *(Given|When|Then|And)\ (.*)$ ]]; then
      kw=${BASH_REMATCH[1]} text=${BASH_REMATCH[2]} n=$((n + 1))
      t0=$(now)
      step "$text"
      t1=$(now)
      printf '    %-5s %s  (%d ms)\n' "$kw" "$text" $((t1 - t0))
      echo "target=$target run=$run cache=$cache step=\"$scenario/$n $kw $text\" ms=$((t1 - t0))" >>"$out"
    fi
  done <"$FEATURE"
  t0=$(now)
  teardown
  t1=$(now)
  echo "    teardown  ($((t1 - t0)) ms); run total $((t1 - total0)) ms"
  echo "target=$target run=$run cache=$cache step=\"teardown\" ms=$((t1 - t0))" >>"$out"
  echo "target=$target run=$run cache=$cache step=\"total\" ms=$((t1 - total0))" >>"$out"
}

cache=warm
[[ $target == kubemu && ! -d $state/images ]] && cache=cold
echo "run 0 (priming, $cache)"
run_once 0 "$cache"
for r in $(seq "$runs"); do echo "run $r (warm)"; run_once "$r" warm; done

# Medians of the warm runs, per step.
echo "median of $runs warm runs ($target), ms:" | tee -a "$out"
grep -v ' run=0 ' "$out" | sed -n 's/.* step="\(.*\)" ms=\([0-9]*\)$/\1\t\2/p' |
  awk -F'\t' '!($1 in seen) { seen[$1] = 1; order[++n] = $1 } { v[$1] = v[$1] " " $2 }
    END { for (i = 1; i <= n; i++) {
      c = split(v[order[i]], a, " "); asort(a)
      m = (c % 2) ? a[(c + 1) / 2] : int((a[c / 2] + a[c / 2 + 1]) / 2)
      printf "%8d  %s\n", m, order[i] } }' | tee -a "$out"
