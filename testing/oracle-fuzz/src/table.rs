//! The `table` op: server-side Table cells and column definitions for a
//! random object (or list) of a printed kind, kubemu's
//! `kubemu_api::table` against upstream's printers.

use kubemu_env::Clock;
use serde_json::{Map, Value, json};

use crate::{CaseResult, Gen, Oracle};

const KINDS: &[(&str, &str, &str)] = &[
    ("v1", "", "Pod"),
    ("v1", "", "Pod"),
    ("v1", "", "Pod"),
    ("v1", "", "ConfigMap"),
    ("v1", "", "Endpoints"),
    ("v1", "", "Event"),
    ("v1", "", "Namespace"),
    ("v1", "", "Node"),
    ("v1", "", "PersistentVolume"),
    ("v1", "", "PersistentVolumeClaim"),
    ("v1", "", "Secret"),
    ("v1", "", "Service"),
    ("v1", "", "ServiceAccount"),
    ("apps/v1", "apps", "ControllerRevision"),
    ("apps/v1", "apps", "DaemonSet"),
    ("apps/v1", "apps", "Deployment"),
    ("apps/v1", "apps", "ReplicaSet"),
    ("apps/v1", "apps", "StatefulSet"),
    ("autoscaling/v2", "autoscaling", "HorizontalPodAutoscaler"),
    ("autoscaling/v2", "autoscaling", "HorizontalPodAutoscaler"),
    ("batch/v1", "batch", "CronJob"),
    ("batch/v1", "batch", "Job"),
    ("discovery.k8s.io/v1", "discovery.k8s.io", "EndpointSlice"),
    ("networking.k8s.io/v1", "networking.k8s.io", "Ingress"),
    ("networking.k8s.io/v1", "networking.k8s.io", "IngressClass"),
    ("networking.k8s.io/v1", "networking.k8s.io", "NetworkPolicy"),
    ("storage.k8s.io/v1", "storage.k8s.io", "StorageClass"),
];

/// Seconds before now, spread over every `HumanDuration` branch, a few in
/// the future.
const AGES: &[i64] = &[
    0,
    1,
    59,
    119,
    120,
    125,
    599,
    3600 * 3 - 1,
    3600 * 3 + 60,
    3600 * 8,
    86_400 * 2 + 3600,
    86_400 * 9,
    86_400 * 800,
    86_400 * 3000,
    -1,
    -5,
];

struct G<'a> {
    g: &'a mut Gen,
    now: i64,
}

impl G<'_> {
    fn chance(&mut self, n: u64, d: u64) -> bool {
        self.g.chance(n, d)
    }

    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        *self.g.pick(xs)
    }

    fn time(&mut self) -> Value {
        let age = self.pick(AGES);
        json!(kubemu_api::object::rfc3339((self.now - age) as u64))
    }

    /// A `MicroTime`, which Go parses only with six fraction digits. Whole
    /// seconds: Go's `now` is reported to the second.
    fn micro_time(&mut self) -> Value {
        let t = self.time();
        json!(t.as_str().unwrap_or_default().replace('Z', ".000000Z"))
    }

    /// Sets `key` to `v()` half the time.
    fn maybe(&mut self, m: &mut Map<String, Value>, key: &str, v: impl FnOnce(&mut Self) -> Value) {
        if self.chance(1, 2) {
            let v = v(self);
            m.insert(key.into(), v);
        }
    }

    fn int(&mut self) -> Value {
        json!(self.pick(&[0, 1, 2, 3, 5]))
    }

    fn labels(&mut self) -> Value {
        let mut m = Map::new();
        for _ in 0..self.g.below(3) {
            let k = self.pick(&[
                "app",
                "tier",
                "node-role.kubernetes.io/control-plane",
                "node-role.kubernetes.io/",
                "kubernetes.io/role",
                "bad key!",
            ]);
            let v = self.pick(&["web", "", "db", "worker"]);
            m.insert(k.into(), json!(v));
        }
        Value::Object(m)
    }

    /// A metric of an HPA and a status for it: the controller's empty one
    /// when metrics are missing, or a current value.
    fn hpa_metric(&mut self) -> (Value, Value) {
        let q = |g: &mut Self| json!(g.pick(&["500m", "1", "100Mi"]));
        let ty = self.pick(&[
            "Resource",
            "ContainerResource",
            "Pods",
            "Object",
            "External",
        ]);
        let avg = self.chance(1, 2);
        let (key, src, mut cur) = match ty {
            "Resource" | "ContainerResource" => {
                let key = if ty == "Resource" {
                    "resource"
                } else {
                    "containerResource"
                };
                let name = self.pick(&["cpu", "memory"]);
                let mut src = json!({"name": name});
                let mut cur = json!({"name": name});
                if ty == "ContainerResource" {
                    src["container"] = json!("app");
                    cur["container"] = json!("app");
                }
                if avg {
                    src["target"] = json!({"type": "AverageValue", "averageValue": q(self)});
                    cur["current"] = json!({"averageValue": q(self)});
                } else {
                    src["target"] = json!({"type": "Utilization"});
                    if self.chance(3, 4) {
                        src["target"]["averageUtilization"] = json!(self.pick(&[50, 80]));
                    }
                    cur["current"] = json!({"averageValue": q(self)});
                    if self.chance(3, 4) {
                        cur["current"]["averageUtilization"] = json!(self.pick(&[12, 95]));
                    }
                }
                (key, src, cur)
            }
            "Pods" => (
                "pods",
                json!({"metric": {"name": "rps"}, "target": {"type": "AverageValue", "averageValue": q(self)}}),
                json!({"metric": {"name": "rps"}, "current": {"averageValue": q(self)}}),
            ),
            _ => {
                let key = if ty == "Object" { "object" } else { "external" };
                let mut src = json!({"metric": {"name": "queue"}});
                let mut cur = src.clone();
                if avg {
                    src["target"] = json!({"type": "AverageValue", "averageValue": q(self)});
                    cur["current"] = json!({"averageValue": q(self)});
                } else {
                    src["target"] = json!({"type": "Value", "value": q(self)});
                    cur["current"] = json!({"value": q(self)});
                }
                if ty == "Object" {
                    let d = json!({"apiVersion": "v1", "kind": "Service", "name": "web"});
                    src["describedObject"] = d.clone();
                    cur["describedObject"] = d;
                }
                (key, src, cur)
            }
        };
        if self.chance(1, 6)
            && let Some(m) = cur["current"].as_object_mut()
        {
            m.clear();
        }
        let st = if self.chance(1, 3) {
            json!({"type": ""})
        } else {
            json!({"type": ty, key: cur.take()})
        };
        (json!({"type": ty, key: src}), st)
    }

    fn selector(&mut self) -> Value {
        if self.chance(1, 6) {
            return Value::Null;
        }
        let mut s = Map::new();
        self.maybe(&mut s, "matchLabels", G::labels);
        if self.chance(1, 2) {
            let n = self.g.below(3);
            let exprs: Vec<Value> = (0..n)
                .map(|_| {
                    let op = self.pick(&["In", "NotIn", "Exists", "DoesNotExist", "Bogus"]);
                    let nv = self.g.below(3);
                    let values: Vec<&str> =
                        (0..nv).map(|_| self.pick(&["b", "a", "c", "bad value!"])).collect();
                    json!({"key": self.pick(&["tier", "app", "zone"]), "operator": op, "values": values})
                })
                .collect();
            s.insert("matchExpressions".into(), json!(exprs));
        }
        Value::Object(s)
    }

    fn containers(&mut self) -> Value {
        let n = self.g.below(3);
        json!(
            (0..n)
                .map(|i| json!({"name": format!("c{i}"), "image": self.pick(&["nginx", "busybox:1.36", ""])}))
                .collect::<Vec<_>>()
        )
    }

    fn template(&mut self) -> Value {
        let mut spec = Map::new();
        spec.insert("containers".into(), self.containers());
        self.maybe(&mut spec, "nodeSelector", G::labels);
        json!({"spec": spec})
    }

    fn conditions(&mut self, types: &[&str]) -> Value {
        let n = self.g.below(4);
        json!(
            (0..n)
                .map(|_| {
                    let mut c = json!({"type": self.pick(types), "status": self.pick(&["True", "False", "Unknown"])});
                    if self.chance(1, 3) {
                        c["reason"] = json!(self.pick(&["SchedulingGated", "x"]));
                    }
                    c
                })
                .collect::<Vec<_>>()
        )
    }

    fn container_state(&mut self) -> Value {
        match self.g.below(4) {
            0 => {
                json!({"waiting": {"reason": self.pick(&["", "CrashLoopBackOff", "PodInitializing", "ContainerCreating"])}})
            }
            1 => json!({"running": {"startedAt": self.time()}}),
            2 => json!({"terminated": {
                "exitCode": self.pick(&[0, 0, 1, 137]),
                "signal": self.pick(&[0, 0, 9]),
                "reason": self.pick(&["", "Completed", "Error", "OOMKilled"]),
            }}),
            _ => json!({}),
        }
    }

    fn container_statuses(&mut self, names: &[&str]) -> Value {
        let n = self.g.below(names.len() as u64 + 2);
        json!(
            (0..n)
                .map(|_| {
                    let mut s = json!({
                        "name": self.pick(names),
                        "restartCount": self.pick(&[0, 0, 1, 7]),
                        "ready": self.chance(1, 2),
                        "state": self.container_state(),
                    });
                    if self.chance(1, 2) {
                        s["started"] = json!(self.chance(1, 2));
                    }
                    if self.chance(1, 3) {
                        let mut t = json!({"exitCode": 1});
                        if self.chance(3, 4) {
                            t["finishedAt"] = self.time();
                        }
                        s["lastState"] = json!({"terminated": t});
                    }
                    s
                })
                .collect::<Vec<_>>()
        )
    }

    fn pod(&mut self) -> (Map<String, Value>, Map<String, Value>) {
        let mut spec = Map::new();
        spec.insert("containers".into(), self.containers());
        let mut inits = Vec::new();
        for i in 0..self.g.below(3) {
            let mut c = json!({"name": format!("init{i}"), "image": "busybox"});
            if self.chance(1, 2) {
                c["restartPolicy"] = json!("Always");
            }
            inits.push(c);
        }
        spec.insert("initContainers".into(), json!(inits));
        self.maybe(&mut spec, "nodeName", |g| json!(g.pick(&["node-1", ""])));
        if self.chance(1, 4) {
            spec.insert(
                "readinessGates".into(),
                json!([{"conditionType": "example.com/gate"}, {"conditionType": "Ready"}]),
            );
        }
        let mut status = Map::new();
        self.maybe(&mut status, "phase", |g| {
            json!(g.pick(&["Running", "Pending", "Succeeded", "Failed", "Unknown"]))
        });
        self.maybe(&mut status, "reason", |g| {
            json!(g.pick(&["", "Evicted", "NodeLost"]))
        });
        status.insert(
            "conditions".into(),
            self.conditions(&["PodScheduled", "Initialized", "Ready", "example.com/gate"]),
        );
        status.insert(
            "initContainerStatuses".into(),
            self.container_statuses(&["init0", "init1", "other"]),
        );
        status.insert(
            "containerStatuses".into(),
            self.container_statuses(&["c0", "c1"]),
        );
        self.maybe(
            &mut status,
            "podIPs",
            |g| json!([{"ip": g.pick(&["10.64.0.5", "fd00::5"])}]),
        );
        self.maybe(&mut status, "nominatedNodeName", |_| json!("node-2"));
        (spec, status)
    }

    fn object(&mut self, kind: &str) -> Value {
        let mut o = Map::new();
        let mut meta = Map::new();
        meta.insert("name".into(), json!(self.pick(&["web", "db", "a"])));
        if self.chance(7, 8) {
            meta.insert("creationTimestamp".into(), self.time());
        }
        meta.insert("resourceVersion".into(), json!("7"));
        if self.chance(1, 6) {
            meta.insert("deletionTimestamp".into(), self.time());
        }
        if self.chance(1, 3) {
            let k = self.pick(&[
                "storageclass.kubernetes.io/is-default-class",
                "storageclass.beta.kubernetes.io/is-default-class",
                "ingressclass.kubernetes.io/is-default-class",
                "volume.beta.kubernetes.io/storage-class",
            ]);
            meta.insert(
                "annotations".into(),
                json!({k: self.pick(&["true", "false", "fast"])}),
            );
        }
        if self.chance(1, 2) {
            meta.insert("labels".into(), self.labels());
        }
        let mut spec = Map::new();
        let mut status = Map::new();
        match kind {
            "Pod" => (spec, status) = self.pod(),
            "ConfigMap" => {
                self.maybe(&mut o, "data", |_| json!({"a": "1", "b": "2"}));
                self.maybe(&mut o, "binaryData", |_| json!({"c": "AA=="}));
            }
            "Secret" => {
                self.maybe(&mut o, "type", |g| {
                    json!(g.pick(&["Opaque", "kubernetes.io/tls"]))
                });
                self.maybe(&mut o, "data", |_| json!({"a": "MQ==", "b": "Mg=="}));
                self.maybe(&mut o, "stringData", |_| json!({"b": "2", "c": "3"}));
            }
            "Endpoints" => {
                let n = self.g.below(3);
                let subsets: Vec<Value> = (0..n)
                    .map(|_| {
                        let na = self.g.below(4);
                        let addrs: Vec<Value> = (0..na)
                            .map(|i| json!({"ip": if i == 2 { "fd00::1".to_owned() } else { format!("10.0.0.{i}") }}))
                            .collect();
                        let np = self.g.below(3);
                        let ports: Vec<Value> =
                            (0..np).map(|i| json!({"port": 80 + i, "name": format!("p{i}")})).collect();
                        json!({"addresses": addrs, "ports": ports})
                    })
                    .collect();
                o.insert("subsets".into(), json!(subsets));
            }
            "Event" => {
                o.insert(
                    "involvedObject".into(),
                    json!({
                        "kind": self.pick(&["Pod", "ReplicaSet", ""]),
                        "name": self.pick(&["web", ""]),
                        "fieldPath": self.pick(&["", "spec.containers{c0}"]),
                    }),
                );
                o.insert("type".into(), json!(self.pick(&["Normal", "Warning"])));
                o.insert("reason".into(), json!("Pulled"));
                o.insert("message".into(), json!(self.pick(&["  done \n", "ok"])));
                self.maybe(&mut o, "firstTimestamp", G::time);
                self.maybe(&mut o, "lastTimestamp", G::time);
                self.maybe(&mut o, "eventTime", G::micro_time);
                self.maybe(&mut o, "count", G::int);
                if self.chance(1, 4) {
                    o.insert(
                        "series".into(),
                        json!({"count": 4, "lastObservedTime": self.micro_time()}),
                    );
                }
                self.maybe(&mut o, "source", |g| {
                    json!({"component": g.pick(&["kubelet", ""]), "host": g.pick(&["node-1", ""])})
                });
                self.maybe(&mut o, "reportingComponent", |_| json!("ctrl"));
                self.maybe(&mut o, "reportingInstance", |_| json!("inst"));
            }
            "Namespace" => {
                self.maybe(&mut status, "phase", |g| {
                    json!(g.pick(&["Active", "Terminating"]))
                });
            }
            "Node" => {
                status.insert(
                    "conditions".into(),
                    self.conditions(&["Ready", "MemoryPressure"]),
                );
                self.maybe(&mut spec, "unschedulable", |g| json!(g.chance(1, 2)));
                self.maybe(&mut status, "nodeInfo", |g| {
                    json!({
                        "kubeletVersion": "v1.37.3",
                        "osImage": g.pick(&["", "Debian"]),
                        "kernelVersion": g.pick(&["", "6.1"]),
                        "architecture": g.pick(&["", "amd64"]),
                        "containerRuntimeVersion": g.pick(&["", "kubemu://0"]),
                    })
                });
                self.maybe(&mut status, "addresses", |g| {
                    json!([{"type": g.pick(&["InternalIP", "Hostname"]), "address": "172.18.0.2"},
                           {"type": "ExternalIP", "address": "1.2.3.4"}])
                });
            }
            "PersistentVolume" | "PersistentVolumeClaim" => {
                let modes = |g: &mut Self| {
                    let n = g.g.below(4);
                    json!(
                        (0..n)
                            .map(|_| g.pick(&[
                                "ReadWriteOnce",
                                "ReadOnlyMany",
                                "ReadWriteMany",
                                "ReadWriteOncePod"
                            ]))
                            .collect::<Vec<_>>()
                    )
                };
                let qty =
                    |g: &mut Self| json!({"storage": g.pick(&["1Gi", "1024Mi", "500M", "1.5Gi"])});
                self.maybe(&mut spec, "accessModes", modes);
                self.maybe(&mut status, "accessModes", modes);
                self.maybe(&mut spec, "volumeMode", |g| {
                    json!(g.pick(&["Filesystem", "Block"]))
                });
                self.maybe(&mut spec, "volumeAttributesClassName", |_| json!("gold"));
                self.maybe(&mut spec, "storageClassName", |g| {
                    json!(g.pick(&["standard", ""]))
                });
                self.maybe(&mut status, "phase", |g| {
                    json!(g.pick(&["Bound", "Pending", "Available"]))
                });
                if kind == "PersistentVolume" {
                    self.maybe(&mut spec, "capacity", qty);
                    self.maybe(&mut spec, "persistentVolumeReclaimPolicy", |g| {
                        json!(g.pick(&["Delete", "Retain"]))
                    });
                    self.maybe(
                        &mut spec,
                        "claimRef",
                        |_| json!({"namespace": "default", "name": "data"}),
                    );
                    self.maybe(&mut status, "reason", |_| json!("Failed"));
                } else {
                    self.maybe(&mut status, "capacity", qty);
                    self.maybe(&mut spec, "volumeName", |g| json!(g.pick(&["pv-1", ""])));
                    spec.insert("resources".into(), json!({"requests": {"storage": "1Gi"}}));
                }
            }
            "Service" => {
                self.maybe(&mut spec, "type", |g| {
                    json!(g.pick(&[
                        "ClusterIP",
                        "NodePort",
                        "LoadBalancer",
                        "ExternalName",
                        "Bogus"
                    ]))
                });
                self.maybe(&mut spec, "clusterIPs", |g| {
                    json!([g.pick(&["10.128.0.1", "None"])])
                });
                self.maybe(&mut spec, "externalIPs", |_| json!(["1.2.3.4", "5.6.7.8"]));
                self.maybe(&mut spec, "externalName", |_| json!("db.example.com"));
                self.maybe(&mut spec, "selector", G::labels);
                self.maybe(&mut spec, "ports", |g| {
                    json!([{"port": 80, "protocol": "TCP", "nodePort": g.pick(&[0, 30080])}, {"port": 53, "protocol": "UDP"}])
                });
                self.maybe(&mut status, "loadBalancer", |g| {
                    json!({"ingress": [{"ip": g.pick(&["9.9.9.9", ""]), "hostname": "lb.example.com"}, {"ip": "1.1.1.1"}]})
                });
            }
            "ServiceAccount" => {}
            "ControllerRevision" => {
                o.insert("revision".into(), self.int());
                if self.chance(2, 3) {
                    meta.insert(
                        "ownerReferences".into(),
                        json!([{
                            "apiVersion": self.pick(&["apps/v1", "v1"]),
                            "kind": self.pick(&["StatefulSet", "DaemonSet"]),
                            "name": "web", "uid": "u",
                            "controller": self.chance(3, 4),
                        }]),
                    );
                }
            }
            "DaemonSet" | "Deployment" | "ReplicaSet" | "StatefulSet" => {
                spec.insert("template".into(), self.template());
                let sel = self.selector();
                if !sel.is_null() {
                    spec.insert("selector".into(), sel);
                }
                self.maybe(&mut spec, "replicas", G::int);
                for f in [
                    "replicas",
                    "readyReplicas",
                    "updatedReplicas",
                    "availableReplicas",
                    "desiredNumberScheduled",
                    "currentNumberScheduled",
                    "numberReady",
                    "updatedNumberScheduled",
                    "numberAvailable",
                ] {
                    self.maybe(&mut status, f, G::int);
                }
            }
            "Job" => {
                spec.insert("template".into(), self.template());
                let sel = self.selector();
                if !sel.is_null() {
                    spec.insert("selector".into(), sel);
                }
                self.maybe(&mut spec, "completions", G::int);
                self.maybe(&mut spec, "parallelism", G::int);
                self.maybe(&mut status, "succeeded", G::int);
                self.maybe(&mut status, "startTime", G::time);
                self.maybe(&mut status, "completionTime", G::time);
                status.insert(
                    "conditions".into(),
                    self.conditions(&[
                        "Complete",
                        "Failed",
                        "Suspended",
                        "FailureTarget",
                        "SuccessCriteriaMet",
                    ]),
                );
            }
            "CronJob" => {
                spec.insert("schedule".into(), json!("*/5 * * * *"));
                self.maybe(&mut spec, "timeZone", |_| json!("Etc/UTC"));
                self.maybe(&mut spec, "suspend", |g| json!(g.chance(1, 2)));
                let sel = self.selector();
                let mut job_spec = json!({"template": self.template()});
                if !sel.is_null() {
                    job_spec["selector"] = sel;
                }
                spec.insert("jobTemplate".into(), json!({"spec": job_spec}));
                self.maybe(
                    &mut status,
                    "active",
                    |_| json!([{"name": "j1"}, {"name": "j2"}]),
                );
                self.maybe(&mut status, "lastScheduleTime", G::time);
            }
            "EndpointSlice" => {
                o.insert(
                    "addressType".into(),
                    json!(self.pick(&["IPv4", "IPv6", "FQDN"])),
                );
                let np = self.g.below(5);
                let ports: Vec<Value> = (0..np)
                    .map(|i| match self.g.below(3) {
                        0 => json!({"port": 80 + i}),
                        1 => json!({"name": format!("p{i}")}),
                        _ => json!({}),
                    })
                    .collect();
                o.insert("ports".into(), json!(ports));
                let ne = self.g.below(4);
                let eps: Vec<Value> = (0..ne)
                    .map(|i| json!({"addresses": (0..1 + i).map(|j| format!("10.0.{i}.{j}")).collect::<Vec<_>>()}))
                    .collect();
                o.insert("endpoints".into(), json!(eps));
            }
            "Ingress" => {
                self.maybe(&mut spec, "ingressClassName", |_| json!("kubemu"));
                let n = self.g.below(6);
                let rules: Vec<Value> = (0..n)
                    .map(|i| {
                        if self.chance(1, 4) {
                            json!({})
                        } else {
                            json!({"host": format!("h{i}.example.com")})
                        }
                    })
                    .collect();
                spec.insert("rules".into(), json!(rules));
                self.maybe(&mut spec, "tls", |_| json!([{"hosts": ["h0.example.com"]}]));
                self.maybe(&mut status, "loadBalancer", |g| {
                    json!({"ingress": [{"ip": g.pick(&["127.0.0.1", ""]), "hostname": "localhost"}]})
                });
            }
            "IngressClass" => {
                spec.insert("controller".into(), json!("kubemu.dev/ingress"));
                self.maybe(&mut spec, "parameters", |g| {
                    let mut p = json!({"kind": "Params", "name": "p"});
                    if g.chance(1, 2) {
                        p["apiGroup"] = json!("example.com");
                    }
                    p
                });
            }
            "NetworkPolicy" => {
                let sel = self.selector();
                if !sel.is_null() {
                    spec.insert("podSelector".into(), sel);
                }
            }
            "HorizontalPodAutoscaler" => {
                spec.insert(
                    "scaleTargetRef".into(),
                    json!({"apiVersion": "apps/v1", "kind": "Deployment", "name": "web"}),
                );
                spec.insert("maxReplicas".into(), self.int());
                self.maybe(&mut spec, "minReplicas", G::int);
                self.maybe(&mut status, "currentReplicas", G::int);
                let n = self.g.below(4);
                let mut metrics = Vec::new();
                let mut current = Vec::new();
                for _ in 0..n {
                    let (m, st) = self.hpa_metric();
                    metrics.push(m);
                    current.push(st);
                }
                if n > 0 || self.chance(1, 2) {
                    spec.insert("metrics".into(), json!(metrics));
                }
                if self.chance(2, 3) {
                    let k = self.g.below(n + 1) as usize;
                    status.insert("currentMetrics".into(), json!(current[..k]));
                }
            }
            "StorageClass" => {
                o.insert("provisioner".into(), json!("kubemu.dev/hostpath"));
                self.maybe(&mut o, "reclaimPolicy", |_| json!("Retain"));
                self.maybe(&mut o, "volumeBindingMode", |_| {
                    json!("WaitForFirstConsumer")
                });
                self.maybe(&mut o, "allowVolumeExpansion", |g| json!(g.chance(1, 2)));
            }
            _ => unreachable!("{kind}"),
        }
        o.insert("metadata".into(), Value::Object(meta));
        if !spec.is_empty() {
            o.insert("spec".into(), Value::Object(spec));
        }
        if !status.is_empty() {
            o.insert("status".into(), Value::Object(status));
        }
        Value::Object(o)
    }
}

/// One Table case: cells, row conditions and column definitions.
pub fn table_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let now = (kubemu_env_real::RealClock::default().wall().0 / 1_000_000_000) as i64;
    let (api_version, group, kind) = *g.pick(KINDS);
    let mut gg = G { g: &mut g, now };
    let list = gg.chance(1, 2);
    let n = if list { gg.g.below(4) } else { 1 };
    let items: Vec<Value> = (0..n)
        .map(|_| {
            let mut o = gg.object(kind);
            o["apiVersion"] = json!(api_version);
            o["kind"] = json!(kind);
            o
        })
        .collect();
    let theirs = match oracle.call(
        "table",
        json!({"apiVersion": api_version, "kind": kind, "items": items, "list": list}),
    )? {
        Ok(v) => v,
        Err(e) => {
            return Ok(Err(format!(
                "table {kind}: oracle error {e}\n  items: {}",
                json!(items)
            )));
        }
    };
    let go_now = theirs["now"].as_i64().unwrap_or_default();
    let table = &theirs["table"];
    let refs: Vec<&Value> = items.iter().collect();
    let ours_rows =
        kubemu_api::table::rows(group, kind, &refs, list, i128::from(go_now) * 1_000_000_000);
    let theirs_rows: Vec<Value> = table["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let mut r = r.clone();
            if let Some(m) = r.as_object_mut() {
                m.remove("object");
            }
            r
        })
        .collect();
    let ours_cols = kubemu_api::table::columns(group, kind);
    if ours_cols != Some(&table["columnDefinitions"]) {
        return Ok(Err(format!(
            "table {kind}: column definitions differ; run `mise run tablecolumns`"
        )));
    }
    Ok(
        if crate::same_json(&json!(ours_rows), &json!(theirs_rows)) {
            Ok(true)
        } else {
            Err(format!(
                "table {kind} mismatch (list={list}, now={go_now})\n  items:  {}\n  kubemu: {}\n  oracle: {}",
                json!(items),
                json!(ours_rows),
                json!(theirs_rows)
            ))
        },
    )
}
