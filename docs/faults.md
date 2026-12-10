# Fault schedules

A fault schedule tells kubemu which things to break in one cluster: connections through the ingress and Services, DNS answers, API requests, watches, and pods. Apply one to a running cluster, run your test, then read back what fired.

```sh
kubemu faults apply -f schedule.yaml --cluster my-fork
kubemu faults log --cluster my-fork      # what fired, in order
kubemu faults get --cluster my-fork      # the schedule and how many decisions it took
kubemu faults clear --cluster my-fork
```

Each cluster has at most one schedule. Applying a schedule replaces the old one and restarts its counters and time windows. A fork starts with its snapshot's schedule. Add `--server-port` when `kubemu up` doesn't listen on 6443.

## A schedule

```yaml
apiVersion: kubemu.dev/v1alpha1
kind: FaultSchedule
seed: 42
generators:            # faults that may fire on each matching request
  - fault: connection-reset
    target: {service: default/db, port: 5432}
    probability: 0.05
    afterBytes: [0, 4096]
    window: {after: 10s, for: 60s}
  - fault: api-error
    target: {verbs: [update, patch], resources: [leases], userAgent: "cnpg*"}
    status: 409
    probability: 0.1
  - fault: dns
    target: {name: "*.default.svc.cluster.local"}
    answer: servfail
    probability: 0.2
scripted:              # faults at a set time
  - {at: 30s, fault: pod-kill, target: {namespace: default, labelSelector: "app=postgres"}}
  - {at: 45s, fault: node-pause, for: 5s}
```

Every generator takes:

- `fault`: one of the faults below.
- `target`: which requests it applies to. Names and hosts are globs: `*` matches any run of characters.
- `probability`: from 0 to 1, default 1.
- `window`: optional. `after` delays the start, and `for` limits how long it lasts, both counted from when the schedule was applied.

Durations are written `250ms`, `10s`, `1.5s`, `2m` or `1h`. A plain number means seconds. A range such as `delay: [50ms, 300ms]` draws a value in that range for each fault; a single value is used as is.

kubemu rejects a schedule that has an unknown field, an unknown fault, or a target that doesn't fit its fault, and the error names the bad field.

## Connections: the ingress and Services

| `fault` | What the client sees | Options |
|---|---|---|
| `refuse` | The connection is refused | |
| `connection-reset` | The connection is reset partway through | `afterBytes`: bytes passed before the reset, default 0; `direction`: `any` (default), `request` or `response` |
| `latency` | The connection works, but late | `delay`, required |
| `stall` | The connection opens, then nothing more arrives | |

The target names one of the following:

- An ingress host: `target: {host: app.test}`. This covers requests through kubemu's built-in ingress and Gateway listeners.
- A Service: `target: {service: default/db, port: 5432}`. The name is `namespace/name`, and leaving out `port` matches every port. This covers connections that pods make to the Service's cluster IP or DNS name.

**Pod-to-pod traffic isn't faulted.** That covers headless Services, StatefulSet pod DNS names, and pod IPs. To break a database behind a headless Service, kill its pod instead.

## DNS

```yaml
- fault: dns
  target: {name: "db.default.svc.cluster.local"}
  answer: servfail          # servfail, nxdomain, none (no reply) or delay
  delay: [100ms, 1s]        # required for answer: delay
```

`name` is a glob over the queried name, without the trailing dot. Leaving it out matches every name. The fault covers queries to the cluster's DNS server from pods.

## The API server

These faults hit requests that your operator, controller or test client sends to the cluster.

| `fault` | What the client sees | Options |
|---|---|---|
| `api-error` | An error status | `status`: 409, 429, 500 or 503, required; `retryAfter`: seconds, default 1 for 429 |
| `api-timeout` | The request hangs, then fails | `delay`: default 60s |
| `watch-drop` | The watch stream ends, and the client resumes it | |
| `watch-gone` | 410 Gone, and the client lists again | |
| `watch-delay` | Watch events arrive late | `delay`, required |

The target matches requests by these fields. Each is one value or a list, and every field you give must match:

```yaml
target:
  verbs: [create, update, patch]       # not for watch faults
  resources: [certificates, "*/status"] # plural, or plural/subresource; globs
  namespaces: [default]
  names: ["web-*"]                      # object names; not for watch faults
  userAgent: "cert-manager*"           # a glob over the User-Agent header
```

The user agent is how you aim at one client. Controllers built with client-go send their binary name and version, for example `cert-manager-certificates-readiness/v1.19.1 (linux/amd64) ...`. A target with no fields matches every request, including your own kubectl calls.

## Pods and the node

Pod and node faults are scripted: each one fires once, at the time given by `at`.

| `fault` | What happens | Options |
|---|---|---|
| `pod-kill` | Every container of the matching pods gets SIGKILL, and the kubelet restarts them according to their restart policy | |
| `pod-pause` | The matching pods are frozen | `for`, required |
| `node-kill` | Every pod of the cluster is killed at once, then starts again as after a reboot | |
| `node-pause` | The whole cluster's pods are frozen | `for`, required |

Pod faults need at least one of `namespace`, `name` or `labelSelector`:

```yaml
scripted:
  - {at: 1s, fault: pod-kill, target: {namespace: default, name: db-0}}
  - {at: 5s, fault: pod-pause, for: 3s, target: {labelSelector: "app=web"}}
```

Each pod fault also adds a `FaultInjected` warning Event to the pod.

## The fault log

`kubemu faults log` prints one line per fault: the time since the schedule was applied, the injection point (`ingress`, `connection` for Services, `dns`, `api`, `watch`, `pod` or `node`), the target, `n`, and the fault. `n` is how many decisions kubemu had already made for that point and target. Add `--json` to get the same lines as JSON, as stored in `<state-dir>/clusters/<cluster>/faults.jsonl`.

## What a seed reproduces

Each decision depends only on the seed, the injection point, the target and `n`. So the 3rd connection to `default/db:5432` gets the same answer in every run, even when the app made more DNS queries or API calls this time. One extra request to one target shifts only that target's later decisions.

Your app's own timing is **not** reproduced. Real processes run on the real clock, so a run may make a different number of requests and therefore meet a different number of faults. Write assertions that hold however the requests interleave, such as "the app eventually serves again" or "a client that retries succeeds 20 times", rather than "exactly 3 requests fail".

Two commands check reproducibility:

```sh
# Compare two runs' logs: the same point, target and n must get the same fault.
kubemu faults diff run1.jsonl run2.jsonl

# Apply the schedule to a fresh fork, run the workload again, and report the
# first decision that differs from the log.
kubemu replay --schedule schedule.yaml --log run1.jsonl --cluster fresh-fork
```

## In a test report

`kubemu report --junit junit.xml` matches each test case to the cluster named after it and adds that cluster's schedule seed, the faults that fired, and kubemu's warnings to the report. [Testing with Gherkin](testing-with-gherkin.md) shows the whole loop.
