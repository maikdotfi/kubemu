#!/usr/bin/env bash
# Real pods (ADR 0016, 0017): `kubemu up --executor real`
# runs busybox pods as containers. Run as root after building as the user:
#   cargo build -q -p kubemu-cli
#   (cd testing/informer-go && CGO_ENABLED=0 go build -o ../../target/incluster ./incluster)
#   sudo -E KUBECTL="$(mise which kubectl)" scripts/real-pod-check.sh
# Checks: a run-to-completion pod goes Running, Ready (exec probe), then
# Succeeded with its output in a CRI log; a failing one reports its exit
# code; a server pod gets Ready through httpGet and tcpSocket probes and
# shares an emptyDir; a non-root pod with an fsGroup writes its emptyDir
# and PVC and runs a 0750 binary it installed, a pod writes a generic
# ephemeral volume whose claim goes with it (ADR 0018), and a missing executable's
# StartError says why in terminated.message (ADR 0031); deleting a pod whose container ignores SIGTERM kills
# it after the grace period; RuntimeDefault seccomp runs with a
# SeccompNotApplied warning (ADR 0029); unsupported fields fail with
# CreateContainerConfigError; running pods add no threads to kubemu; kubectl logs (-f, --previous, --tail), exec,
# attach and port-forward over WebSocket and SPDY (ADR 0021), exec probes
# and kubectl exec as the container's user; env from
# ConfigMaps, Secrets and the downward API, and Secret, ConfigMap, downward
# API and the ServiceAccount's projected volume mounted with upstream's
# `..data` layout and modes, a ConfigMap update reaching the mounted file but
# not a subPath one, a missing key failing with CreateContainerConfigError,
# and `kubectl create token` (ADR 0020); pod networking (ADR
# 0003, 0032): the bridge in the cluster's network namespace and only its
# uplink on the host, two pods reach each other by IP, a pod reaches a Service by DNS
# name and by cluster IP, a reused pod IP drops its stale ARP entry,
# a NodePort works from the host, a hostNetwork pod serves on the node IP
# in the cluster's netns with upstream's DNS policy (ADR 0042), startup removes a
# dead kubemu's links but not a running one's; a pod pulling from a local
# registry that needs Basic auth waits in ImagePullBackOff while its
# imagePullSecret is missing and runs once it exists; a pod pulls an image
# from a registry Service by its clusterIP over plain HTTP
# (--insecure-registry, ADR 0043); an image piped into
# `kubemu image load -` runs with imagePullPolicy Never (ADR 0024); a kubemu killed with
# SIGKILL together with its zygote leaves a running container, pod dirs,
# mounts and its cgroup, which the next start in its state dir removes
# while a running kubemu's stay; concurrent kubemus all on the first
# default pair; and nothing (mounts, pod dirs, cgroups,
# links) is left after the pods are deleted and after shutdown. Ingress (ADR 0022): a request through the
# ingress host port reaches a real pod by host, by path, and over TLS
# with the certificate from a Secret. In-cluster API access
# (ADR 0027): the kubernetes Service's endpoints are the bridge
# gateway, and a client-go program in a pod lists, watches and holds a
# leader-election Lease through it over HTTPS, and a forged token gets 401.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/compat.sh

if [[ $(id -u) != 0 ]]; then
  echo "needs root: sudo -E $0" >&2
  exit 1
fi
KUBECTL=${KUBECTL:-kubectl}
KUBEMU=${KUBEMU:-target/debug/kubemu}
# The in-cluster client, built static as the user:
#   (cd testing/informer-go && CGO_ENABLED=0 go build -o ../../target/incluster ./incluster)
INCLUSTER=${INCLUSTER:-target/incluster}
[ -x "$INCLUSTER" ] || { echo "build the in-cluster client first: $INCLUSTER" >&2; exit 1; }
IMAGE=ghcr.io/containerd/busybox:1.36
work=$(mktemp -d)
state="$work/state"
log="$work/up.log"
export KUBECONFIG="$work/kubeconfig"
# Run as root with the user's $HOME: keep kubectl's cache out of ~/.kube, or
# it is left root-owned and breaks the unprivileged smoke test.
export KUBECACHEDIR="$work/kube-cache"
# A leftover of a kubemu that is gone: the startup sweep removes it.
stale=4194301
while kill -0 $stale 2>/dev/null; do stale=$((stale - 1)); done
ip link add "kmu$stale" type dummy
"$KUBEMU" up --executor real --state-dir "$state" --port 0 --cluster real \
  --ingress-port 0 --kubeconfig "$KUBECONFIG" --insecure-registry 10.128.0.0/16 2>"$log" &
pid=$!
# This run's zygote, by PID: other kubemus on the host (a concurrent
# reference-app check) have zygotes of their own.
zygote_of() {
  for _ in $(seq 40); do pgrep -x kubemu-zygote -P "$1" && return; sleep 0.05; done
}
zpid=$(zygote_of $pid)
cleanup() {
  kill -INT $pid 2>/dev/null || true
  wait $pid 2>/dev/null || true
  # The zygote cleans up after the main process exits.
  for _ in $(seq 40); do [ -d "/proc/$zpid" ] || break; sleep 0.25; done
  ip link del "kmu$stale" 2>/dev/null || true
  for p in ${pid2:-} ${pid2b:-} ${pid4:-}; do kill -INT "$p" 2>/dev/null || true; done
  [ -n "${rpid:-}" ] && kill "$rpid" 2>/dev/null || true
  rm -rf "$work"
}
trap 'compat_finish $?; cleanup' EXIT
for _ in $(seq 100); do grep -q serving "$log" && break; sleep 0.1; done
grep -q serving "$log" || { cat "$log"; exit 1; }

k() { "$KUBECTL" "$@"; }
# oci_layout <dir> <name> <file>: an OCI image layout named <name> whose one
# layer holds <file> at / as its entrypoint, for `kubemu image load`.
oci_layout() {
  local dir=$1 name=$2 file=$3 base arch diff layer cfg man
  base=$(basename "$file")
  case $(uname -m) in aarch64) arch=arm64 ;; *) arch=amd64 ;; esac
  mkdir -p "$dir/blobs/sha256" "$dir/root"
  cp "$file" "$dir/root/$base"
  tar -C "$dir/root" --owner=0 --group=0 --numeric-owner -cf "$dir/layer.tar" "$base"
  diff=$(sha256sum "$dir/layer.tar" | cut -d' ' -f1)
  gzip -n "$dir/layer.tar"
  layer=$(sha256sum "$dir/layer.tar.gz" | cut -d' ' -f1)
  mv "$dir/layer.tar.gz" "$dir/blobs/sha256/$layer"
  printf '{"architecture":"%s","os":"linux","config":{"Entrypoint":["/%s"]},"rootfs":{"type":"layers","diff_ids":["sha256:%s"]}}' \
    "$arch" "$base" "$diff" >"$dir/config.json"
  cfg=$(sha256sum "$dir/config.json" | cut -d' ' -f1)
  printf '{"schemaVersion":2,"mediaType":"application/vnd.oci.image.manifest.v1+json","config":{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"sha256:%s","size":%s},"layers":[{"mediaType":"application/vnd.oci.image.layer.v1.tar+gzip","digest":"sha256:%s","size":%s}]}' \
    "$cfg" "$(stat -c %s "$dir/config.json")" "$layer" "$(stat -c %s "$dir/blobs/sha256/$layer")" >"$dir/manifest.json"
  mv "$dir/config.json" "$dir/blobs/sha256/$cfg"
  man=$(sha256sum "$dir/manifest.json" | cut -d' ' -f1)
  printf '{"schemaVersion":2,"manifests":[{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:%s","size":%s,"annotations":{"io.containerd.image.name":"%s"}}]}' \
    "$man" "$(stat -c %s "$dir/manifest.json")" "$name" >"$dir/index.json"
  mv "$dir/manifest.json" "$dir/blobs/sha256/$man"
  echo '{"imageLayoutVersion":"1.0.0"}' >"$dir/oci-layout"
  rm -rf "$dir/root"
}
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
# pull_events <pod>: its Pulling and Pulled events, "<reason> <message>" per line.
pull_events() {
  k get events --field-selector "involvedObject.name=$1" \
    -o jsonpath='{range .items[*]}{.reason} {.message}{"\n"}{end}' | grep -E '^Pull(ing|ed) ' || true
}
is() { [ "$(jp "$1" "$2")" = "$3" ]; }

compat_scenario real-pod-lifecycle
k apply -f - <<YAML
apiVersion: v1
kind: Pod
metadata: {name: once}
spec:
  restartPolicy: Never
  containers:
  - name: main
    image: $IMAGE
    command: ["sh", "-c", "echo hello from \$(hostname); sleep 10; echo bye >&2"]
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
    # Exec probes and hooks run as the container's user, as runc's do.
    securityContext: {runAsUser: 1000, runAsGroup: 1000}
    readinessProbe: {exec: {command: ["sh", "-c", "[ \$(id -u):\$(id -g) = 1000:1000 ]"]}, periodSeconds: 1}
---
apiVersion: v1
kind: PersistentVolumeClaim
metadata: {name: nonroot}
spec: {accessModes: [ReadWriteOnce], resources: {requests: {storage: 1Mi}}}
---
apiVersion: v1
kind: Pod
metadata: {name: nonroot}
spec:
  restartPolicy: Never
  securityContext: {runAsUser: 26, runAsGroup: 26, fsGroup: 26, runAsNonRoot: true}
  volumes:
  - {name: scratch, emptyDir: {}}
  - {name: data, persistentVolumeClaim: {claimName: nonroot}}
  initContainers:
  - name: install
    image: $IMAGE
    command: ["sh", "-c", "cp /bin/busybox /scratch/sh && chmod 0750 /scratch/sh"]
    volumeMounts: [{name: scratch, mountPath: /scratch}]
  containers:
  - name: main
    image: $IMAGE
    command: ["/scratch/sh", "-c", "echo pg > /data/PG_VERSION && stat -c '%a %u:%g' /scratch /scratch/sh && echo ran > /dev/stdout"]
    volumeMounts: [{name: scratch, mountPath: /scratch}, {name: data, mountPath: /data}]
---
apiVersion: v1
kind: Pod
metadata: {name: eph}
spec:
  restartPolicy: Never
  volumes:
  - name: scratch
    ephemeral:
      volumeClaimTemplate:
        spec: {accessModes: [ReadWriteOnce], resources: {requests: {storage: 1Mi}}}
  containers:
  - name: main
    image: $IMAGE
    command: ["sh", "-c", "echo eph > /scratch/f && cat /scratch/f"]
    volumeMounts: [{name: scratch, mountPath: /scratch}]
---
apiVersion: v1
kind: Pod
metadata: {name: missing}
spec:
  restartPolicy: Never
  containers: [{name: main, image: $IMAGE, command: ["/nope"]}]
---
apiVersion: v1
kind: Pod
metadata: {name: unsupported}
spec:
  containers:
  - name: main
    image: $IMAGE
    securityContext: {seccompProfile: {type: Localhost, localhostProfile: profile.json}}
---
apiVersion: v1
kind: Pod
metadata: {name: seccomp}
spec:
  terminationGracePeriodSeconds: 1
  securityContext: {seccompProfile: {type: RuntimeDefault}}
  containers:
  - name: main
    image: $IMAGE
    command: ["sleep", "3600"]
---
apiVersion: v1
kind: ConfigMap
metadata: {name: app-config}
data: {greeting: hello, file.txt: v1}
---
apiVersion: v1
kind: Secret
metadata: {name: app-secret}
stringData: {password: s3cret}
---
apiVersion: v1
kind: Pod
metadata: {name: config, labels: {app: config}}
spec:
  terminationGracePeriodSeconds: 1
  volumes:
  - {name: cfg, configMap: {name: app-config}}
  - {name: sec, secret: {secretName: app-secret, items: [{key: password, path: db/pw, mode: 0400}]}}
  - {name: meta, downwardAPI: {items: [{path: labels, fieldRef: {fieldPath: metadata.labels}}]}}
  containers:
  - name: main
    image: $IMAGE
    resources: {limits: {memory: 64Mi}}
    env:
    - {name: GREETING, valueFrom: {configMapKeyRef: {name: app-config, key: greeting}}}
    - {name: PASSWORD, valueFrom: {secretKeyRef: {name: app-secret, key: password}}}
    - {name: POD_IP, valueFrom: {fieldRef: {fieldPath: status.podIP}}}
    - {name: MEM_MI, valueFrom: {resourceFieldRef: {resource: limits.memory, divisor: 1Mi}}}
    - {name: BOTH, value: "\$(GREETING)-\$(CFG_greeting)"}
    - {name: OPT, valueFrom: {configMapKeyRef: {name: nope, key: k, optional: true}}}
    envFrom: [{configMapRef: {name: app-config}, prefix: CFG_}]
    volumeMounts:
    - {name: cfg, mountPath: /cfg}
    - {name: cfg, mountPath: /pinned.txt, subPath: file.txt}
    - {name: sec, mountPath: /sec}
    - {name: meta, mountPath: /meta}
    command:
    - sh
    - -c
    - |
      echo "env greeting=\$GREETING password=\$PASSWORD ip=\$POD_IP mem=\$MEM_MI both=\$BOTH cfg=\$CFG_greeting opt=\${OPT-unset}"
      echo "data link \$(readlink /cfg/..data) file link \$(readlink /cfg/file.txt)"
      echo "modes cfg=\$(stat -L -c %a /cfg/greeting) pw=\$(stat -L -c %a /sec/db/pw) token=\$(stat -L -c %a /var/run/secrets/kubernetes.io/serviceaccount/token)"
      echo "pw \$(cat /sec/db/pw) labels \$(cat /meta/labels)"
      echo "ns \$(cat /var/run/secrets/kubernetes.io/serviceaccount/namespace)"
      head -1 /var/run/secrets/kubernetes.io/serviceaccount/ca.crt
      if echo x > /cfg/w 2>/dev/null; then echo "cfg writable"; fi
      while true; do echo "file=\$(cat /cfg/file.txt) pinned=\$(cat /pinned.txt)"; sleep 0.5; done
---
apiVersion: v1
kind: Pod
metadata: {name: missing-key}
spec:
  containers:
  - name: main
    image: $IMAGE
    env: [{name: X, valueFrom: {configMapKeyRef: {name: app-config, key: nope}}}]
YAML

wait_for 120 "once Running and Ready" is once '{.status.phase}/{.status.containerStatuses[0].ready}' Running/true
wait_for 30 "once Succeeded" is once '{.status.phase}' Succeeded
expect "$(jp once '{.status.containerStatuses[0].state.terminated.exitCode}')" 0 "once exit code"
image_id=$(jp once '{.status.containerStatuses[0].imageID}')
grep -Eqx 'ghcr\.io/containerd/busybox@sha256:[0-9a-f]{64}' <<<"$image_id" || fail "once imageID: $image_id"
# once is among the first pods on an empty image store: its pull downloads.
pulled=$(pull_events once)
grep -Eqx "Pulling Pulling image \"$IMAGE\"" <<<"$pulled" || fail "once Pulling: $pulled"
grep -Eqx "Pulled Successfully pulled image \"$IMAGE\" in [0-9.hms]+ \([0-9.hms]+ including waiting\)\. Image size: [0-9]{5,} bytes\." <<<"$pulled" || fail "once Successfully pulled: $pulled"
grep -q 'already present' <<<"$pulled" && fail "once already present after a download: $pulled"
logs=$(cat "$state"/clusters/real/logs/default_once_*/main/0.log)
grep -Eq '^[0-9T:.-]+Z stdout F hello from once$' <<<"$logs" || fail "stdout in the CRI log: $logs"
grep -Eq '^[0-9T:.-]+Z stderr F bye$' <<<"$logs" || fail "stderr in the CRI log: $logs"

wait_for 30 "fail Failed" is fail '{.status.phase}' Failed
expect "$(jp fail '{.status.containerStatuses[0].state.terminated.exitCode}')" 3 "fail exit code"

# A non-root pod writes its emptyDir and PVC and runs a 0750 binary it
# installed (ADR 0031, as CloudNativePG's instances do), and reopens its
# stdout through /dev/stdout, as nginx's logs do (its pipes are its own).
wait_for 60 "nonroot Succeeded" is nonroot '{.status.phase}' Succeeded
nlog=$(k logs nonroot)
expect "$nlog" "$(printf '2777 0:26\n750 26:26\nran')" "nonroot output"
# A generic ephemeral volume: a claim owned by the pod, deleted with it.
wait_for 60 "eph Succeeded" is eph '{.status.phase}' Succeeded
expect "$(k logs eph)" eph "eph output"
expect "$(k get pvc eph-scratch -o jsonpath='{.metadata.ownerReferences[0].name}')" eph "eph-scratch's owner"
k delete pod eph --wait=true --timeout=30s >/dev/null
no_eph_claim() { ! k get pvc eph-scratch >/dev/null 2>&1; }
wait_for 20 "eph-scratch deleted with its pod" no_eph_claim
wait_for 30 "missing StartError" is missing '{.status.containerStatuses[0].state.terminated.reason}' StartError
grep -q 'exec: "/nope": no such file or directory' <<<"$(jp missing '{.status.containerStatuses[0].state.terminated.message}')" ||
  fail "missing's terminated.message: $(jp missing '{.status.containerStatuses[0].state.terminated}')"

wait_for 30 "web Ready" is web '{.status.conditions[?(@.type=="Ready")].status}' True
wait_for 10 "the emptyDir shared" grep -q shared "$state"/clusters/real/logs/default_web_*/stubborn/0.log
wait_for 30 "unsupported refused" is unsupported '{.status.containerStatuses[0].state.waiting.reason}' CreateContainerConfigError
# RuntimeDefault runs unconfined, said with a warning (ADR 0029).
wait_for 30 "seccomp Running" is seccomp '{.status.phase}' Running
seccomp_warned() { k get events --field-selector involvedObject.name=seccomp,reason=SeccompNotApplied -o name | grep -q .; }
wait_for 10 "the SeccompNotApplied warning" seccomp_warned
# Running containers add no threads to kubemu (issue #55): their output is
# read on the runtime, not on a blocking thread per stream. Starting pods
# grows tokio's blocking pool to the startup's concurrency, so a first wave
# of 10 pods grows it and a second wave of 10 must not add 10 more.
threads() { awk '/^Threads/{print $2}' "/proc/$pid/status"; }
idle_pods() {
  for p in "$@"; do
    printf -- '---\napiVersion: v1\nkind: Pod\nmetadata: {name: %s}\nspec:\n  containers: [{name: main, image: %s, command: [sleep, "3600"]}]\n' "$p" "$IMAGE"
  done | k apply -f - >/dev/null
  for p in "$@"; do wait_for 60 "$p Running" is "$p" '{.status.phase}' Running; done
}
idle_pods $(printf 'idle-%s ' $(seq 10))
threads0=$(threads)
idle_pods $(printf 'idle-%s ' $(seq 11 20))
few_threads() { (($(threads) - threads0 < 10)); }
wait_for 30 "10 more running pods to add fewer than 10 threads (from $threads0)" few_threads
k delete pod $(printf 'idle-%s ' $(seq 20)) --grace-period=1 --wait=true --timeout=30s >/dev/null

compat_scenario real-config-env-volumes
# Config from the API (ADR 0020).
wait_for 30 "missing-key refused" is missing-key '{.status.containerStatuses[0].state.waiting.reason}' CreateContainerConfigError
expect "$(jp missing-key '{.status.containerStatuses[0].state.waiting.message}')" "couldn't find key nope in ConfigMap default/app-config" "missing-key message"
wait_for 60 "config Running" is config '{.status.phase}' Running
config_ip=$(jp config '{.status.podIP}')
clog() { cat "$state"/clusters/real/logs/default_config_*/main/0.log; }
has() { clog | grep -qF -- "$1"; }
wait_for 20 "config's first file line" has "file=v1 pinned=v1"
for want in \
  "env greeting=hello password=s3cret ip=$config_ip mem=64 both=hello-hello cfg=hello opt=unset" \
  "file link ..data/file.txt" \
  "modes cfg=644 pw=400 token=644" \
  "pw s3cret labels app=\"config\"" \
  "ns default" \
  "-----BEGIN CERTIFICATE-----"; do
  has "$want" || fail "config pod: want '$want' in $(clog)"
done
clog | grep -Eq 'data link \.\.[0-9_]{19}\.[0-9]+ ' || fail "config pod ..data link: $(clog)"
! has "cfg writable" || fail "config volumes must be read-only"
k patch configmap app-config --type merge -p '{"data": {"file.txt": "v2"}}' >/dev/null
wait_for 20 "the update reaching the mounted file (subPath pinned)" has "file=v2 pinned=v1"
token=$(k create token default --duration 10m) || fail "kubectl create token"
claims=$(cut -d. -f2 <<<"$token" | tr '_-' '/+' | base64 -d 2>/dev/null || true)
grep -q '"sub":"system:serviceaccount:default:default"' <<<"$claims" || fail "token claims: $claims"

compat_scenario real-pod-streams
# Pod streams (ADR 0021) with kubectl's own clients,
# WebSocket by default and SPDY with the fallback forced.
k apply -f - <<YAML
apiVersion: v1
kind: Pod
metadata: {name: crash}
spec:
  # Only the first instance fails; restarts find its marker in the emptyDir
  # and keep running, so the logs below are read while one is running.
  volumes: [{name: mark, emptyDir: {}}]
  containers:
  - name: main
    image: $IMAGE
    command: ["sh", "-c", "echo run \$(cat /proc/sys/kernel/random/uuid); trap 'exit 0' TERM; [ -e /mark/ran ] && { sleep 3600 & wait; }; touch /mark/ran; sleep 4; exit 1"]
    volumeMounts: [{name: mark, mountPath: /mark}]
---
apiVersion: v1
kind: Pod
metadata: {name: chat}
spec:
  restartPolicy: Never
  containers:
  - name: main
    image: $IMAGE
    stdin: true
    stdinOnce: true
    command: ["sh", "-c", "while read l; do echo got \$l; done; echo stdin closed"]
YAML
expect "$(k logs web -c stubborn)" "shared" "kubectl logs -c"
expect "$(k exec web -c http -- cat /www/index.html 2>&1)" "ok" "kubectl exec (WebSocket)"
expect "$(KUBECTL_REMOTE_COMMAND_WEBSOCKETS=false k exec web -c http -- cat /www/index.html 2>&1)" "ok" "kubectl exec (SPDY)"
expect "$(echo piped | k exec -i web -c http -- cat 2>&1)" "piped" "kubectl exec -i (WebSocket)"
expect "$(echo spdy-in | KUBECTL_REMOTE_COMMAND_WEBSOCKETS=false k exec -i web -c http -- cat 2>&1)" "spdy-in" "kubectl exec -i (SPDY)"
expect "$(k exec web -c http -- hostname 2>&1)" "web" "kubectl exec runs in the pod's UTS namespace"
expect "$(k exec web -c stubborn -- id -u 2>&1)" "1000" "kubectl exec runs as the container's user"
set +e
k exec web -c http -- sh -c 'exit 4' 2>/dev/null; rc=$?
set -e
expect "$rc" "4" "kubectl exec exit code"
for mode in true false; do
  KUBECTL_PORT_FORWARD_WEBSOCKETS=$mode k port-forward pod/web :8080 >"$work/pf" 2>&1 &
  pfpid=$!
  for _ in $(seq 50); do grep -q 'Forwarding from 127' "$work/pf" && break; sleep 0.1; done
  port=$(sed -n 's/^Forwarding from 127.0.0.1:\([0-9]*\) .*/\1/p' "$work/pf")
  [ -n "$port" ] || fail "port-forward did not start: $(cat "$work/pf")"
  expect "$(curl -fsS --max-time 5 "http://127.0.0.1:$port/")" "ok" "kubectl port-forward (websockets=$mode)"
  expect "$(curl -fsS --max-time 5 "http://127.0.0.1:$port/")" "ok" "second port-forward connection (websockets=$mode)"
  kill $pfpid 2>/dev/null || true
  wait $pfpid 2>/dev/null || true
done
# Created here, so it still runs when -f starts following it.
k apply -f - >/dev/null <<YAML
apiVersion: v1
kind: Pod
metadata: {name: ticker}
spec:
  restartPolicy: Never
  containers: [{name: main, image: $IMAGE, command: ["sh", "-c", "sleep 2; for i in 1 2 3; do echo tick \$i; sleep 1; done"]}]
YAML
wait_for 60 "ticker running" is ticker '{.status.phase}' Running
# Long after the first pull: no download.
pulls_are() { [ "$(pull_events "$1")" = "$2" ]; }
wait_for 10 "ticker's only pull event to be already present" \
  pulls_are ticker "Pulled Container image \"$IMAGE\" already present on machine"
timeout 30 "$KUBECTL" logs -f ticker >"$work/follow" || fail "kubectl logs -f did not end with its container"
expect "$(tr '\n' ' ' <"$work/follow")" "tick 1 tick 2 tick 3 " "kubectl logs -f"
expect "$(k logs ticker --tail=1)" "tick 3" "kubectl logs --tail=1"
k logs ticker --timestamps --tail=1 | grep -Eq '^[0-9-]{10}T[0-9:]{8}\.[0-9]{9}Z tick 3$' || fail "kubectl logs --timestamps"
# Compared while the second instance runs: in back-off, plain logs also show
# the last terminated instance, as upstream's kubelet, hence it never exits.
crash_rerun() { [ "$(jp crash '{.status.containerStatuses[0].restartCount}')" -ge 1 ] && [ -n "$(jp crash '{.status.containerStatuses[0].state.running.startedAt}')" ]; }
wait_for 90 "crash running again after a restart" crash_rerun
prev=$(k logs crash --previous)
grep -Eq '^run [0-9a-f-]{36}$' <<<"$prev" || fail "kubectl logs --previous: $prev"
[ "$prev" != "$(k logs crash)" ] || fail "--previous shows the current instance"
wait_for 60 "chat running" is chat '{.status.phase}' Running
out=$(printf 'hello\nthere\n' | timeout 30 "$KUBECTL" attach -i chat 2>/dev/null) || fail "kubectl attach -i: $out"
grep -q 'got hello' <<<"$out" && grep -q 'got there' <<<"$out" || fail "kubectl attach -i output: $out"
wait_for 30 "chat ends once attach closes its stdin (stdinOnce)" is chat '{.status.phase}' Succeeded

compat_scenario real-pod-networking
# Pod networking.
# ADR 0032: the bridge is in the cluster's netns, the uplink on the host.
netns=/run/kubemu/netns/$pid-real
in_ns() { nsenter --net="$1" "${@:2}"; }
in_ns "$netns" ip link show kmu0 >/dev/null || fail "bridge kmu0 missing in $netns"
ip link show "kmu${pid}u0" >/dev/null || fail "uplink kmu${pid}u0 missing"
! ip -o -4 addr show | grep -q ' 10\.64\.' || fail "the pod CIDR is on the host"
! ip link show "kmu$stale" >/dev/null 2>&1 || fail "the leftover kmu$stale was not swept"
k apply -f - <<YAML
apiVersion: v1
kind: Pod
metadata: {name: echo, labels: {app: echo}}
spec:
  terminationGracePeriodSeconds: 1 # httpd as PID 1 ignores SIGTERM
  containers:
  - name: http
    image: $IMAGE
    command: ["sh", "-c", "mkdir -p /www && echo echo-says-hi > /www/index.html && exec httpd -f -p 8080 -h /www"]
    ports: [{name: http, containerPort: 8080}]
    readinessProbe: {httpGet: {path: /, port: http}, periodSeconds: 1}
---
apiVersion: v1
kind: Service
metadata: {name: echo}
spec:
  type: NodePort
  selector: {app: echo}
  ports: [{name: web, port: 80, targetPort: http, nodePort: 30480}]
YAML
wait_for 60 "echo Ready (readiness probe to the pod IP)" is echo '{.status.conditions[?(@.type=="Ready")].status}' True
echo_ip=$(jp echo '{.status.podIP}')
cluster_ip=$(k get svc echo -o jsonpath='{.spec.clusterIP}')
[ -n "$echo_ip" ] && [ -n "$cluster_ip" ] || fail "echo has no pod IP ($echo_ip) or cluster IP ($cluster_ip)"
svc_ready() { k get endpointslices -l kubernetes.io/service-name=echo -o jsonpath='{.items[*].endpoints[*].addresses[*]}' | grep -qw "$echo_ip"; }
wait_for 20 "echo's EndpointSlice" svc_ready
# The client is a second pod; each check prints its name, so the log says which one failed.
k apply -f - <<YAML
apiVersion: v1
kind: Pod
metadata: {name: client}
spec:
  restartPolicy: Never
  containers:
  - name: main
    image: $IMAGE
    command:
    - sh
    - -c
    - |
      set -e
      cat /etc/resolv.conf
      echo "my IP \$(hostname -i)"
      wget -qO- -T 5 http://$echo_ip:8080/ | grep -q echo-says-hi && echo "pod IP ok"
      wget -qO- -T 5 http://$cluster_ip/ | grep -q echo-says-hi && echo "cluster IP ok"
      wget -qO- -T 5 http://echo.default.svc.cluster.local/ | grep -q echo-says-hi && echo "FQDN ok"
      wget -qO- -T 5 http://echo/ | grep -q echo-says-hi && echo "short name ok"
      if nslookup nope.default.svc.cluster.local >/dev/null 2>&1; then exit 7; fi
      echo "NXDOMAIN ok"
YAML
client_done() { jp client '{.status.phase}' | grep -Eq 'Succeeded|Failed'; }
wait_for 90 "client done" client_done
clog=$(cat "$state"/clusters/real/logs/default_client_*/main/0.log)
[ "$(jp client '{.status.phase}')" = Succeeded ] || fail "client checks failed: $clog"
grep -q 'nameserver 10.64.0.1' <<<"$clog" || fail "client resolv.conf: $clog"
grep -q 'search default.svc.cluster.local svc.cluster.local cluster.local' <<<"$clog" || fail "client resolv.conf: $clog"
# The NodePort, from the host.
body=$(curl -fsS --max-time 5 http://127.0.0.1:30480/) || fail "NodePort 30480 from the host"
[ "$body" = echo-says-hi ] || fail "NodePort body: $body"

# ADR 0042: hostNetwork pods share the cluster's netns, the node's network.
# The server listens on the node IP; pods reach it there and through a
# Service. ClusterFirst gives it the host's resolv.conf, ClusterFirstWithHostNet
# cluster DNS. Deleting it leaves the cluster's netns in place.
k apply -f - <<YAML
apiVersion: v1
kind: Pod
metadata: {name: hostnet, labels: {app: hostnet}}
spec:
  hostNetwork: true
  terminationGracePeriodSeconds: 1
  containers:
  - name: http
    image: $IMAGE
    command: ["sh", "-c", "mkdir -p /www && echo hostnet-says-hi > /www/index.html && exec httpd -f -p 9100 -h /www"]
    ports: [{name: http, containerPort: 9100}]
    readinessProbe: {httpGet: {path: /, port: http}, periodSeconds: 1}
---
apiVersion: v1
kind: Pod
metadata: {name: hostnet-dns}
spec:
  hostNetwork: true
  dnsPolicy: ClusterFirstWithHostNet
  restartPolicy: Never
  containers:
  - name: main
    image: $IMAGE
    command: ["cat", "/etc/resolv.conf"]
---
apiVersion: v1
kind: Service
metadata: {name: hostnet}
spec:
  selector: {app: hostnet}
  ports: [{port: 80, targetPort: http}]
YAML
wait_for 60 "hostnet Ready (readiness probe to the node IP)" is hostnet '{.status.conditions[?(@.type=="Ready")].status}' True
host_ip=$(jp hostnet '{.status.hostIP}')
expect "$(jp hostnet '{.status.podIP}')" "$host_ip" "hostnet's pod IP is the node's"
expect "$(in_ns "$netns" curl -fsS --max-time 5 "http://$host_ip:9100/")" hostnet-says-hi "hostnet from the cluster's netns"
expect "$(k exec hostnet -- hostname)" "$(k get nodes -o jsonpath='{.items[0].metadata.name}')" "hostnet's hostname"
hostnet_resolv=$(k exec hostnet -- cat /etc/resolv.conf)
! grep -q "nameserver $host_ip" <<<"$hostnet_resolv" || fail "ClusterFirst hostNetwork pod got cluster DNS: $hostnet_resolv"
wait_for 30 "hostnet-dns done" is hostnet-dns '{.status.phase}' Succeeded
grep -q "nameserver $host_ip" "$state"/clusters/real/logs/default_hostnet-dns_*/main/0.log \
  || fail "ClusterFirstWithHostNet resolv.conf: $(cat "$state"/clusters/real/logs/default_hostnet-dns_*/main/0.log)"
hostnet_svc_ready() { k get endpointslices -l kubernetes.io/service-name=hostnet -o jsonpath='{.items[*].endpoints[*].addresses[*]}' | grep -qw "$host_ip"; }
wait_for 20 "hostnet's EndpointSlice" hostnet_svc_ready
k run hostnet-client --image="$IMAGE" --restart=Never -- sh -c \
  "wget -qO- -T 5 http://$host_ip:9100/ | grep -q hostnet-says-hi && wget -qO- -T 5 http://hostnet/ | grep -q hostnet-says-hi" >/dev/null
hostnet_client_done() { jp hostnet-client '{.status.phase}' | grep -Eq 'Succeeded|Failed'; }
wait_for 60 "hostnet-client done" hostnet_client_done
expect "$(jp hostnet-client '{.status.phase}')" Succeeded "a pod reaches hostnet at the node IP and through its Service"
k delete pod hostnet hostnet-dns hostnet-client --grace-period=1 --wait=true --timeout=30s >/dev/null
k delete svc hostnet >/dev/null
in_ns "$netns" ip link show kmu0 >/dev/null || fail "deleting a hostNetwork pod took the cluster's netns with it"

# A /30 leaves exactly one pod IP after the gateway. Pin a stale entry
# before reusing the IP so the test cannot pass just by waiting for ARP.
(
  "$KUBEMU" up --executor real --state-dir "$state" --port 0 --cluster reuse \
    --pod-cidr 10.64.0.0/30 --kubeconfig "$work/reuse.kubeconfig" 2>"$work/reuse.log" &
  pid_reuse=$!
  trap 'kill -INT "$pid_reuse" 2>/dev/null || true; wait "$pid_reuse" 2>/dev/null || true' EXIT
  wait_for 20 "IP reuse cluster ready" grep -q 'ready, serving' "$work/reuse.log"
  export KUBECONFIG="$work/reuse.kubeconfig"
  reuse_ready='{.status.conditions[?(@.type=="Ready")].status}'
  reuse_netns=/run/kubemu/netns/$pid_reuse-reuse
  create_reuse_pod() {
    k apply -f - <<YAML
apiVersion: v1
kind: Pod
metadata: {name: reuse}
spec:
  terminationGracePeriodSeconds: 1
  containers:
  - name: http
    image: $IMAGE
    command: ["sh", "-c", "exec httpd -f -p 8080 -h /"]
    readinessProbe: {tcpSocket: {port: 8080}, periodSeconds: 1}
YAML
  }
  create_reuse_pod
  wait_for 60 "first pod Ready" is reuse "$reuse_ready" True
  reuse_ip=$(jp reuse '{.status.podIP}')
  reuse_uid=$(jp reuse '{.metadata.uid}')
  k delete pod reuse --timeout=15s
  wait_for 10 "first pod network removed" test ! -e "$state/clusters/reuse/pods/$reuse_uid/ns/net"
  in_ns "$reuse_netns" ip neigh replace "$reuse_ip" lladdr 02:00:00:00:00:fe nud permanent dev kmu0
  create_reuse_pod
  wait_for 15 "replacement pod Ready despite stale neighbor entry" is reuse "$reuse_ready" True
  expect "$(jp reuse '{.status.podIP}')" "$reuse_ip" "replacement pod IP"
)

compat_scenario real-ingress
# The built-in ingress, from the host: by host, by path, and over TLS.
iport=$(sed -n 's/^kubemu: ingress on [0-9.]*:\([0-9]*\).*/\1/p' "$log")
[ -n "$iport" ] || fail "ingress port in the log"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -subj /CN=echo.test \
  -addext subjectAltName=DNS:echo.test -keyout "$work/tls.key" -out "$work/tls.crt" 2>/dev/null
k create secret tls echo-tls --cert "$work/tls.crt" --key "$work/tls.key" >/dev/null
k apply -f - <<YAML
apiVersion: v1
kind: Pod
metadata: {name: other, labels: {app: other}}
spec:
  terminationGracePeriodSeconds: 1
  containers:
  - name: http
    image: $IMAGE
    command: ["sh", "-c", "mkdir -p /www/other && echo other-says-hi > /www/index.html && cp /www/index.html /www/other/ && exec httpd -f -p 8080 -h /www"]
    ports: [{name: http, containerPort: 8080}]
    readinessProbe: {httpGet: {path: /, port: http}, periodSeconds: 1}
---
apiVersion: v1
kind: Service
metadata: {name: other}
spec:
  selector: {app: other}
  ports: [{name: web, port: 80, targetPort: http}]
---
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata: {name: web}
spec:
  tls: [{hosts: [echo.test], secretName: echo-tls}]
  rules:
  - host: echo.test
    http:
      paths:
      - {path: /, pathType: Prefix, backend: {service: {name: echo, port: {name: web}}}}
      - {path: /other, pathType: Prefix, backend: {service: {name: other, port: {number: 80}}}}
  - host: other.test
    http:
      paths:
      - {path: /, pathType: Prefix, backend: {service: {name: other, port: {number: 80}}}}
YAML
wait_for 60 "other Ready" is other '{.status.conditions[?(@.type=="Ready")].status}' True
ing_ok() { [ "$(curl -fsS --max-time 5 -H 'Host: other.test' "http://127.0.0.1:$iport/")" = other-says-hi ]; }
wait_for 20 "the ingress to route other.test" ing_ok
expect "$(curl -fsS --max-time 5 -H 'Host: echo.test' "http://127.0.0.1:$iport/")" echo-says-hi "ingress by host"
expect "$(curl -fsS --max-time 5 -H 'Host: echo.test' "http://127.0.0.1:$iport/other/")" other-says-hi "ingress by path"
expect "$(curl -fsS --max-time 5 --cacert "$work/tls.crt" --resolve "echo.test:$iport:127.0.0.1" "https://echo.test:$iport/")" echo-says-hi "ingress over TLS"
expect "$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 -H 'Host: nope.test' "http://127.0.0.1:$iport/")" 404 "ingress without a rule"
expect "$(k get ing web -o jsonpath='{.status.loadBalancer.ingress[0].ip}')" 127.0.0.1 "ingress status"

compat_scenario real-gateway
# Gateway API (ADR 0040) on the same port: the upstream bundle, kubemu's
# class, a Gateway with HTTP and HTTPS listeners and an HTTPRoute with
# filters, next to the Ingress above.
scripts/gateway-api-bundle.sh "$work/gateway-api.yaml" || fail "Gateway API's bundle"
k apply --server-side -f "$work/gateway-api.yaml" >/dev/null || fail "applying Gateway API's bundle"
class_ok() { [ "$(k get gatewayclass kubemu -o jsonpath='{.status.conditions[?(@.type=="Accepted")].status}')" = True ]; }
wait_for 20 "GatewayClass kubemu accepted" class_ok
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -subj /CN=gw.test \
  -addext subjectAltName=DNS:gw.test -keyout "$work/gw.key" -out "$work/gw.crt" 2>/dev/null
k create secret tls gw-tls --cert "$work/gw.crt" --key "$work/gw.key" >/dev/null
k apply -f - <<YAML
apiVersion: gateway.networking.k8s.io/v1
kind: Gateway
metadata: {name: web}
spec:
  gatewayClassName: kubemu
  listeners:
  - {name: http, port: 80, protocol: HTTP}
  - {name: https, port: 443, protocol: HTTPS, hostname: gw.test, tls: {mode: Terminate, certificateRefs: [{name: gw-tls}]}}
---
apiVersion: gateway.networking.k8s.io/v1
kind: HTTPRoute
metadata: {name: web}
spec:
  parentRefs: [{name: web}]
  hostnames: [gw.test]
  rules:
  - matches: [{path: {type: PathPrefix, value: /o}}]
    filters: [{type: URLRewrite, urlRewrite: {path: {type: ReplacePrefixMatch, replacePrefixMatch: /other}}}]
    backendRefs: [{name: other, port: 80}]
  - matches: [{path: {type: PathPrefix, value: /old}}]
    filters: [{type: RequestRedirect, requestRedirect: {scheme: https, statusCode: 301}}]
  - filters: [{type: ResponseHeaderModifier, responseHeaderModifier: {add: [{name: X-Gw, value: "yes"}]}}]
    backendRefs: [{name: echo, port: 80}]
YAML
gw() { curl -sS --max-time 5 -H 'Host: gw.test' "$@"; }
gw_ok() { [ "$(gw -f "http://127.0.0.1:$iport/")" = echo-says-hi ]; }
wait_for 20 "the Gateway to route gw.test" gw_ok
expect "$(k get gateway web -o jsonpath='{.status.conditions[?(@.type=="Programmed")].status} {.status.addresses[0].value}')" \
  "True 127.0.0.1" "Gateway status"
expect "$(k get httproute web -o jsonpath='{.status.parents[0].conditions[?(@.type=="Accepted")].status}')" True "HTTPRoute accepted"
headers=$(gw -o /dev/null -D - "http://127.0.0.1:$iport/" | tr -d '\r' | tr 'A-Z' 'a-z')
for h in "x-kubemu-gateway: default/web/http" "x-kubemu-route: default/web/2" "x-kubemu-backend: default/echo:web" "x-gw: yes"; do
  grep -qx "$h" <<<"$headers" || fail "Gateway response header $h: $headers"
done
expect "$(gw -f "http://127.0.0.1:$iport/o/")" other-says-hi "HTTPRoute URLRewrite"
expect "$(gw -o /dev/null -w '%{http_code} %{redirect_url}' "http://127.0.0.1:$iport/old?a=b")" \
  "301 https://gw.test/old?a=b" "HTTPRoute RequestRedirect"
expect "$(curl -fsS --max-time 5 --cacert "$work/gw.crt" --resolve "gw.test:$iport:127.0.0.1" -D "$work/gw.h" "https://gw.test:$iport/")" \
  echo-says-hi "Gateway over TLS"
grep -qi '^x-kubemu-gateway: default/web/https' "$work/gw.h" || fail "HTTPS listener: $(cat "$work/gw.h")"
# The Ingress keeps its hosts.
expect "$(curl -fsS --max-time 5 -H 'Host: echo.test' "http://127.0.0.1:$iport/other/")" other-says-hi "ingress next to the Gateway"

compat_scenario real-concurrent-kubemus
# Two more kubemus at the same time, with the default CIDRs like the
# first: each gets the same first pair in a network namespace of its own
# (ADR 0032), their startup sweeps leave the first's alone, and each
# removes only its own.
log2="$work/up2.log" log2b="$work/up2b.log"
"$KUBEMU" up --executor real --state-dir "$work/state2" --port 0 --cluster second \
  --kubeconfig "$work/kubeconfig2" 2>"$log2" &
pid2=$!
"$KUBEMU" up --executor real --state-dir "$work/state2b" --port 0 --cluster third \
  --kubeconfig "$work/kubeconfig2b" 2>"$log2b" &
pid2b=$!
for l in "$log2" "$log2b"; do
  for _ in $(seq 100); do grep -q serving "$l" && break; sleep 0.1; done
  grep -q serving "$l" || { cat "$l"; fail "a concurrent kubemu with default CIDRs did not start"; }
done
cidrs() { sed -n 's/.*(seed [0-9]*; pods \(.*\), services \(.*\))$/\1 \2/p' "$1"; }
for l in "$log" "$log2" "$log2b"; do
  read -r p s < <(cidrs "$l")
  [ "$p $s" = "10.64.0.0/16 10.128.0.0/16" ] || fail "$l: $p $s, not the first default pair"
done
ns2=/run/kubemu/netns/$pid2-second ns2b=/run/kubemu/netns/$pid2b-third
for n in "$ns2" "$ns2b"; do in_ns "$n" ip link show kmu0 >/dev/null || fail "bridge missing in $n"; done
# Same gateway in every cluster, each answering in its own namespace.
for n in "$netns" "$ns2" "$ns2b"; do
  in_ns "$n" curl -s -o /dev/null --max-time 5 -k https://10.64.0.1:6443/version || fail "API server on the gateway in $n"
done
in_ns "$netns" ip link show kmu0 >/dev/null || fail "a concurrent kubemu removed $netns's bridge"
kill -INT $pid2 $pid2b; wait $pid2 $pid2b || true
gone2() { [ ! -e "$ns2" ] && [ ! -e "$ns2b" ] && ! ip -o link show | grep -Eq "kmu($pid2|$pid2b)[: uv@]"; }
wait_for 10 "the concurrent kubemus' namespaces and uplinks removed" gone2
in_ns "$netns" ip link show kmu0 >/dev/null || fail "$netns removed with the concurrent kubemus"
pid2= pid2b=

compat_scenario real-image-pull-secrets
# A registry on loopback that needs Basic auth, serving busybox's manifest
# from the store: the pull fails while the pod's imagePullSecret is
# missing, and is retried with it once it exists.
ref=$(grep -l '"manifest"' "$state"/images/refs/* | grep busybox | head -n1)
digest=$(sed -n 's/.*"manifest":"\([^"]*\)".*/\1/p' "$ref")
python3 scripts/basic-auth-registry.py "$state/images/blobs/sha256" "$digest" kubemu:s3cret "$work/registry.port" &
rpid=$!
wait_for 10 "the registry" test -s "$work/registry.port"
registry=127.0.0.1:$(cat "$work/registry.port")
k apply -f - <<YAML >/dev/null
apiVersion: v1
kind: Pod
metadata: {name: private}
spec:
  imagePullSecrets: [{name: regcred}]
  containers:
  - {name: c, image: $registry/private/busybox:1.36, imagePullPolicy: Always, command: [sleep, "3600"]}
YAML
pull_failed() {
  [[ $(jp private '{.status.containerStatuses[0].state.waiting.reason}') =~ ^(ErrImagePull|ImagePullBackOff)$ ]]
}
wait_for 30 "private to fail its pull without a secret" pull_failed
jp private '{.status.containerStatuses[0].state.waiting.message}' | grep -q credentials ||
  fail "pull error without credentials: $(jp private '{.status.containerStatuses[0].state.waiting.message}')"
k create secret docker-registry regcred --docker-server="$registry" \
  --docker-username=kubemu --docker-password=s3cret >/dev/null
wait_for 60 "private Running with its pull secret" is private '{.status.phase}' Running
k delete pod private --grace-period=1 --wait=true --timeout=30s >/dev/null
kill $rpid; rpid=

compat_scenario real-in-cluster-registry
# A registry inside the cluster (ADR 0043, issue #69): busybox httpd serves
# busybox's manifest and blobs from a hostPath behind a Service with a
# pinned clusterIP. A pod reads it at that address, as a build pushing to
# it would, and a pod's image at the same address is pulled from the
# cluster's network namespace, over plain HTTP (--insecure-registry
# 10.128.0.0/16 above).
www="$work/www"
mkdir -p "$www/v2/app/manifests" "$www/v2/app/blobs"
mblob="$state/images/blobs/sha256/${digest#sha256:}"
cp "$mblob" "$www/v2/app/manifests/1"
for d in "$digest" $(grep -o 'sha256:[0-9a-f]\{64\}' "$mblob"); do
  cp "$state/images/blobs/sha256/${d#sha256:}" "$www/v2/app/blobs/$d"
done
k apply -f - <<YAML >/dev/null
apiVersion: v1
kind: Pod
metadata: {name: registry, labels: {app: registry}}
spec:
  containers:
  - name: httpd
    image: $IMAGE
    imagePullPolicy: IfNotPresent
    command: [httpd, -f, -p, "80", -h, /www]
    volumeMounts: [{name: www, mountPath: /www}]
  volumes: [{name: www, hostPath: {path: $www}}]
---
apiVersion: v1
kind: Service
metadata: {name: registry}
spec:
  clusterIP: 10.128.0.50
  selector: {app: registry}
  ports: [{port: 5000, targetPort: 80}]
YAML
wait_for 60 "the registry pod Running" is registry '{.status.phase}' Running
k run reads --image=$IMAGE --image-pull-policy=IfNotPresent --restart=Never -- \
  wget -qO /dev/null http://10.128.0.50:5000/v2/app/manifests/1 >/dev/null
k run pulled --image=10.128.0.50:5000/app:1 --image-pull-policy=Always --restart=Never -- \
  sh -c 'echo pulled' >/dev/null
wait_for 60 "a pod reading the registry at its clusterIP" is reads '{.status.phase}' Succeeded
wait_for 60 "the image at the registry's clusterIP pulled and run" is pulled '{.status.phase}' Succeeded
expect "$(jp pulled '{.status.containerStatuses[0].imageID}')" "10.128.0.50:5000/app@$digest" "in-cluster imageID"
k delete pod registry reads pulled --grace-period=1 --wait=true --timeout=30s >/dev/null
k delete svc registry >/dev/null

compat_scenario real-image-load
# `kubemu image load -` (ADR 0024): busybox's stored manifest as an OCI
# layout piped in as a tar under a name no registry has; a pod with
# imagePullPolicy Never runs it and reports its imageID.
oci="$work/oci"
mkdir -p "$oci/blobs/sha256"
echo '{"imageLayoutVersion":"1.0.0"}' >"$oci/oci-layout"
mblob="$state/images/blobs/sha256/${digest#sha256:}"
for d in "$digest" $(grep -o 'sha256:[0-9a-f]\{64\}' "$mblob"); do
  cp "$state/images/blobs/sha256/${d#sha256:}" "$oci/blobs/sha256/"
done
printf '{"schemaVersion":2,"manifests":[{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"%s","size":%s,"annotations":{"io.containerd.image.name":"local.test/app:dev"}}]}' \
  "$digest" "$(stat -c %s "$mblob")" >"$oci/index.json"
loaded=$(tar -C "$oci" -c . | "$KUBEMU" image load --state-dir "$state" -) || fail "image load: $loaded"
expect "$loaded" "loaded local.test/app:dev (imageID local.test/app@$digest)" "image load output"
k run loaded --image=local.test/app:dev --image-pull-policy=Never --restart=Never -- sh -c 'echo loaded' >/dev/null
wait_for 60 "the loaded image's pod Succeeded" is loaded '{.status.phase}' Succeeded
expect "$(jp loaded '{.status.containerStatuses[0].imageID}')" "local.test/app@$digest" "loaded imageID"
k delete pod loaded --wait=true --timeout=30s >/dev/null

compat_scenario real-in-cluster-client
# In-cluster API access (ADR 0027): a static client-go
# program (testing/informer-go/incluster), loaded as a one-layer image,
# reaches the API server through the kubernetes Service over HTTPS with its
# ServiceAccount token and the CA from kube-root-ca.crt, lists and watches,
# holds a leader-election Lease, and gets 401 with a forged token and 403
# outside the Role bound to its ServiceAccount (ADR 0036).
gateway=$(sed -n 's/.*gateway and cluster DNS \([0-9.]*\),.*/\1/p' "$log")
expect "$(k get endpoints kubernetes -o jsonpath='{.subsets[0].addresses[0].ip}:{.subsets[0].ports[0].port}')" \
  "$gateway:6443" "the kubernetes Service's endpoints"
oci_layout "$work/incluster-oci" local.test/incluster:dev "$INCLUSTER"
tar -C "$work/incluster-oci" -c . | "$KUBEMU" image load --state-dir "$state" - >/dev/null ||
  fail "image load of the in-cluster client"
k create role incluster --verb=get,list,watch --resource=pods >/dev/null
k patch role incluster --type=json -p '[
  {"op": "add", "path": "/rules/-", "value": {"apiGroups": [""], "resources": ["configmaps"], "verbs": ["get", "list", "watch", "create"]}},
  {"op": "add", "path": "/rules/-", "value": {"apiGroups": ["coordination.k8s.io"], "resources": ["leases"], "verbs": ["get", "create", "update"]}}]' >/dev/null
k create rolebinding incluster --role=incluster --serviceaccount=default:default >/dev/null
k run incluster --image=local.test/incluster:dev --image-pull-policy=Never --restart=Never >/dev/null
finished() { [[ $(jp incluster '{.status.phase}') =~ ^(Succeeded|Failed)$ ]]; }
wait_for 120 "the in-cluster client to finish" finished
out=$(k logs incluster)
[ "$(jp incluster '{.status.phase}')" = Succeeded ] && grep -q '^incluster: ok$' <<<"$out" ||
  fail "in-cluster client: $out"
k delete pod incluster --wait=true --timeout=30s >/dev/null

compat_scenario real-killed-kubemu-sweep
# A kubemu and its zygotes killed with SIGKILL leave a running container,
# its pod dir, mounts and cgroup; the next kubemu in that state dir
# removes them, and leaves the running first kubemu's cgroup alone.
state3="$work/state3"
up3() {
  "$KUBEMU" up --executor real --state-dir "$state3" --port 0 --cluster killed \
    --pod-cidr 10.92.0.0/16 --service-cidr 10.93.0.0/16 --kubeconfig "$work/kubeconfig3" 2>"$1" &
}
up3 "$work/up3.log"
pid3=$!
for _ in $(seq 100); do grep -q serving "$work/up3.log" && break; sleep 0.1; done
grep -q serving "$work/up3.log" || { cat "$work/up3.log"; fail "the third kubemu did not start"; }
zpid3=$(zygote_of $pid3)
k3() { KUBECONFIG="$work/kubeconfig3" k "$@"; }
k3 run doomed --image=$IMAGE --restart=Never -- sleep 3600 >/dev/null
doomed_running() { [ "$(k3 get pod doomed -o jsonpath='{.status.phase}')" = Running ]; }
wait_for 60 "doomed Running" doomed_running
# Each cluster has a zygote of its own, spawned from the process's (ADR
# 0033), which would clean up after itself: kill them all at once.
kill -KILL $pid3 $zpid3 $(pgrep -x kubemu-zygote -P "$zpid3")
wait $pid3 2>/dev/null || true
cg3=/sys/fs/cgroup/kubemu-$pid3
ctr3=$(find "$cg3" -name cgroup.threads -exec cat {} + | head -n1)
[ -n "$ctr3" ] && kill -0 "$ctr3" || fail "no container left running in $cg3 after SIGKILL"
[ -n "$(ls "$state3/clusters/killed/pods")" ] || fail "no pod dir left after SIGKILL"
grep -q " $state3/" /proc/self/mountinfo || fail "no mount left under $state3 after SIGKILL"
up3 "$work/up4.log"
pid4=$!
for _ in $(seq 100); do grep -q serving "$work/up4.log" && break; sleep 0.1; done
grep -q serving "$work/up4.log" || { cat "$work/up4.log"; fail "kubemu did not start after a killed one"; }
grep -q "removed leftovers of killed kubemu processes: .*cgroup kubemu-$pid3" "$work/up4.log" ||
  { cat "$work/up4.log"; fail "startup did not report the killed kubemu's leftovers"; }
[ ! -d "$cg3" ] || fail "$cg3 left after the next start"
! kill -0 "$ctr3" 2>/dev/null || fail "container process $ctr3 still runs"
[ -z "$(ls "$state3/clusters/killed/pods")" ] || fail "pod dirs left after the next start"
! grep -q " $state3/clusters/killed/pods" /proc/self/mountinfo || fail "mounts left under $state3"
! ip -o link show | grep -q "kmu${pid3}[: uv@]" || fail "links kmu$pid3* left"
[ -z "$(ls /run/kubemu/netns | grep "^$pid3-")" ] || fail "network namespace of $pid3 left"
[ -d "/sys/fs/cgroup/kubemu-$pid" ] || fail "the sweep removed the running kubemu's cgroup"
k get pod echo >/dev/null || fail "the first kubemu stopped answering"
kill -INT $pid4; wait $pid4 || true
pid4=

compat_scenario real-pod-termination
# stubborn ignores SIGTERM: the delete ends with SIGKILL after the 3 s grace.
start=$(date +%s)
k delete pod web --wait=true --timeout=30s >/dev/null
took=$(($(date +%s) - start))
[ "$took" -ge 2 ] && [ "$took" -le 15 ] || fail "deleting web took ${took}s, want about the 3 s grace"

k delete pod --all --wait=true --timeout=30s >/dev/null
k delete pvc nonroot --wait=true --timeout=30s >/dev/null
# Sandboxes are removed in the background once their containers are reaped.
no_pod_dirs() { [ -z "$(ls "$state/clusters/real/pods")" ]; }
no_mounts() { ! grep -q " $state" /proc/self/mountinfo; }
wait_for 20 "pod directories removed ($(ls "$state/clusters/real/pods" | tr '\n' ' '))" no_pod_dirs
wait_for 20 "mounts under $state removed" no_mounts

kill -INT $pid
wait $pid || true
[ -z "$(ls -d /sys/fs/cgroup/kubemu-$pid 2>/dev/null)" ] || fail "cgroup kubemu-$pid left"
no_links() { ! ip -o link show | grep -q "kmu${pid}[: uv@]" && [ ! -e "$netns" ]; }
wait_for 10 "links kmu$pid* and $netns removed after shutdown" no_links
zygote_gone() { [ ! -d "/proc/$zpid" ]; }
wait_for 10 "the zygote to exit after shutdown" zygote_gone
echo "real pod check passed: run to completion, exit codes, logs, kubectl logs/exec/attach/port-forward, probes, emptyDir, ephemeral volumes, config env and volumes with updates, tokens, SIGKILL after grace, pod IPs, Service by DNS and cluster IP, NodePort, hostNetwork pods on the node IP, ingress by host, path and TLS, a Gateway with HTTPRoute filters next to it, image pull secrets, an in-cluster registry by clusterIP, image load from stdin, in-cluster client-go over the kubernetes Service, concurrent kubemus, a SIGKILLed kubemu swept, cleanup"
