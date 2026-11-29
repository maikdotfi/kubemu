#!/usr/bin/env bash
# Real pods (README §12.3 step 5, ADR 0016, 0017): `kubemu up --executor real`
# runs busybox pods as containers. Run as root after building as the user:
#   cargo build -q -p kubemu-cli
#   sudo -E KUBECTL="$(mise which kubectl)" scripts/real-pod-check.sh
# Checks: a run-to-completion pod goes Running, Ready (exec probe), then
# Succeeded with its output in a CRI log; a failing one reports its exit
# code; a server pod gets Ready through httpGet and tcpSocket probes and
# shares an emptyDir; deleting a pod whose container ignores SIGTERM kills
# it after the grace period; unsupported fields fail with
# CreateContainerConfigError; and nothing (mounts, pod dirs, cgroups) is
# left after the pods are deleted and after shutdown.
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
state="$work/state"
log="$work/up.log"
export KUBECONFIG="$work/kubeconfig"
"$KUBEMU" up --executor real --state-dir "$state" --port 0 --cluster real \
  --kubeconfig "$KUBECONFIG" 2>"$log" &
pid=$!
cleanup() {
  kill -INT $pid 2>/dev/null || true
  wait $pid 2>/dev/null || true
  # The zygote cleans up after the main process exits.
  for _ in $(seq 40); do pgrep -x kubemu-zygote >/dev/null || break; sleep 0.25; done
  rm -rf "$work"
}
trap cleanup EXIT
for _ in $(seq 100); do grep -q serving "$log" && break; sleep 0.1; done
grep -q serving "$log" || { cat "$log"; exit 1; }

k() { "$KUBECTL" "$@"; }
fail() { echo "REAL POD FAIL: $*"; cat "$log"; k get pods -o yaml || true; exit 1; }
expect() { [ "$1" = "$2" ] || fail "$3: got '$1', want '$2'"; }
# wait_for <seconds> <description> <command...>: until the command succeeds.
wait_for() {
  local secs=$1 what=$2
  shift 2
  for _ in $(seq $((secs * 4))); do "$@" >/dev/null 2>&1 && return; sleep 0.25; done
  fail "timed out waiting for $what"
}
jp() { k get pod "$1" -o jsonpath="$2"; }
is() { [ "$(jp "$1" "$2")" = "$3" ]; }

k apply -f - <<YAML
apiVersion: v1
kind: Pod
metadata: {name: once}
spec:
  restartPolicy: Never
  containers:
  - name: main
    image: $IMAGE
    command: ["sh", "-c", "echo hello from \$(hostname); sleep 3; echo bye >&2"]
    readinessProbe: {exec: {command: ["true"]}, periodSeconds: 1}
---
apiVersion: v1
kind: Pod
metadata: {name: fail}
spec:
  restartPolicy: Never
  containers: [{name: main, image: $IMAGE, command: ["sh", "-c", "exit 3"]}]
---
apiVersion: v1
kind: Pod
metadata: {name: web}
spec:
  terminationGracePeriodSeconds: 3
  volumes: [{name: scratch, emptyDir: {}}]
  containers:
  - name: http
    image: $IMAGE
    command: ["sh", "-c", "mkdir -p /www && echo ok > /www/index.html && echo shared > /data/f && exec httpd -f -p 8080 -h /www"]
    volumeMounts: [{name: scratch, mountPath: /data}]
    ports: [{name: web, containerPort: 8080}]
    readinessProbe: {httpGet: {path: /, port: web}, periodSeconds: 1}
    livenessProbe: {tcpSocket: {port: 8080}, periodSeconds: 1}
  - name: stubborn
    image: $IMAGE
    command: ["sh", "-c", "trap '' TERM; while [ ! -f /data/f ]; do sleep 0.2; done; cat /data/f; while true; do sleep 1; done"]
    volumeMounts: [{name: scratch, mountPath: /data}]
---
apiVersion: v1
kind: Pod
metadata: {name: unsupported}
spec:
  containers:
  - name: main
    image: $IMAGE
    env: [{name: X, valueFrom: {fieldRef: {fieldPath: status.podIP}}}]
YAML

wait_for 120 "once Running and Ready" is once '{.status.phase}/{.status.containerStatuses[0].ready}' Running/true
wait_for 30 "once Succeeded" is once '{.status.phase}' Succeeded
expect "$(jp once '{.status.containerStatuses[0].state.terminated.exitCode}')" 0 "once exit code"
logs=$(cat "$state"/clusters/real/logs/default_once_*/main/0.log)
grep -Eq '^[0-9T:.-]+Z stdout F hello from once$' <<<"$logs" || fail "stdout in the CRI log: $logs"
grep -Eq '^[0-9T:.-]+Z stderr F bye$' <<<"$logs" || fail "stderr in the CRI log: $logs"

wait_for 30 "fail Failed" is fail '{.status.phase}' Failed
expect "$(jp fail '{.status.containerStatuses[0].state.terminated.exitCode}')" 3 "fail exit code"

wait_for 30 "web Ready" is web '{.status.conditions[?(@.type=="Ready")].status}' True
wait_for 10 "the emptyDir shared" grep -q shared "$state"/clusters/real/logs/default_web_*/stubborn/0.log
expect "$(jp unsupported '{.status.containerStatuses[0].state.waiting.reason}')" CreateContainerConfigError "unsupported reason"

# stubborn ignores SIGTERM: the delete ends with SIGKILL after the 3 s grace.
start=$(date +%s)
k delete pod web --wait=true --timeout=30s >/dev/null
took=$(($(date +%s) - start))
[ "$took" -ge 2 ] && [ "$took" -le 15 ] || fail "deleting web took ${took}s, want about the 3 s grace"

k delete pod --all --wait=true --timeout=30s >/dev/null
# Sandboxes are removed in the background once their containers are reaped.
no_pod_dirs() { [ -z "$(ls "$state/clusters/real/pods")" ]; }
no_mounts() { ! grep -q " $state" /proc/self/mountinfo; }
wait_for 20 "pod directories removed ($(ls "$state/clusters/real/pods" | tr '\n' ' '))" no_pod_dirs
wait_for 20 "mounts under $state removed" no_mounts

kill -INT $pid
wait $pid || true
[ -z "$(ls -d /sys/fs/cgroup/kubemu-$pid 2>/dev/null)" ] || fail "cgroup kubemu-$pid left"
zygote_gone() { ! pgrep -x kubemu-zygote; }
wait_for 10 "the zygote to exit after shutdown" zygote_gone
echo "real pod check passed: run to completion, exit codes, logs, probes, emptyDir, SIGKILL after grace, cleanup"
