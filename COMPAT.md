# kubemu Kubernetes compatibility

kubemu emulates the Kubernetes API server, controllers, scheduler and kubelet in one binary. This document lists what of Kubernetes it serves today. kubemu tracks **Kubernetes v1.37.3**: its built-in resources, schemas, verbs and OpenAPI documents come from that version's upstream spec, vendored under `crates/kubemu-api-types/openapi` (ADR 0007, ADR 0012). Any difference from upstream behavior that this document or a [`known-gap` issue](https://github.com/maikdotfi/kubemu/issues?q=is%3Aissue+is%3Aopen+label%3Aknown-gap) does not list is a bug.

Status: ✅ Yes, 🚧 Partial (see the comment), ❌ No, or Not Needed (kubemu has no use for it by design).

## Table of contents

- [Overview](#overview)
- [Conformance and coverage](#conformance-and-coverage)
- [Resources](#resources)
  - [core (v1)](#core-v1)
  - [apps/v1, batch/v1, autoscaling](#appsv1-batchv1-autoscaling)
  - [Networking and discovery](#networking-and-discovery)
  - [Storage](#storage)
  - [Auth: authentication, authorization, RBAC, certificates](#auth-authentication-authorization-rbac-certificates)
  - [Extensions and admission](#extensions-and-admission)
  - [Coordination, policy, scheduling and the rest](#coordination-policy-scheduling-and-the-rest)
- [Subresources](#subresources)
- [API machinery](#api-machinery)
  - [Endpoints](#endpoints)
  - [Verbs and query parameters](#verbs-and-query-parameters)
  - [Media types](#media-types)
  - [Patch types](#patch-types)
  - [Field selectors](#field-selectors)
- [Authentication and authorization](#authentication-and-authorization)
- [Admission](#admission)
- [CustomResourceDefinitions](#customresourcedefinitions)
- [Pods and the kubelet](#pods-and-the-kubelet)
  - [Containers](#containers)
  - [Volumes](#volumes)
  - [Pod spec fields](#pod-spec-fields)
- [Scheduler](#scheduler)
- [Controllers](#controllers)
- [Services, DNS and the network](#services-dns-and-the-network)
- [Ingress and Gateway API](#ingress-and-gateway-api)

## Overview

* ✅ API machinery: discovery, OpenAPI, CRUD, list/watch, patches, server-side apply, garbage collection [[status](#api-machinery)]
* ✅ Core workloads: Pods, Deployments, StatefulSets, DaemonSets, Jobs, CronJobs [[status](#resources)]
* ✅ RBAC enforced on every request [[status](#authentication-and-authorization)]
* ✅ CRDs with structural schemas, CEL validation and defaulting [[status](#customresourcedefinitions)]
* 🚧 Admission: webhooks yes; ValidatingAdmissionPolicies stored, never enforced [[status](#admission)]
* 🚧 Networking: TCP Services, cluster DNS, Ingress, Gateway API HTTPRoutes, NetworkPolicy; no UDP [[status](#services-dns-and-the-network)]
* 🚧 Storage: directory-backed PersistentVolumes, no CSI or snapshots [[status](#storage)]
* ❌ One cluster per `kubemu up`; multi-cluster networking comes with M7
* ❌ One served version per built-in kind; no conversion between versions

## Conformance and coverage

Measured at `3aaf2e1` (2026-12-10). Conformance is tracked, not targeted (PLAN.md §10). CI runs every check below on each push to main except where noted; update these numbers in the commit that changes a skip list, a scenario or a corpus case.

| Upstream e2e v1.37.3 | Tests | Pass | Skipped | Why skipped | Run |
|---|---|---|---|---|---|
| `[sig-auth] [Conformance]` | 27 | 9 | 18 | `certificates.k8s.io` is not served (#36) | `mise run conformance-auth` |
| `[sig-network] Netpol` | 51 | 44 | 7 | UDP and SCTP Service ports are not proxied (#43) | `mise run conformance-netpol` |

Skip lists: [`testing/conformance`](testing/conformance/README.md). A run prints the suite's size (`Suite:`) and ginkgo's counts.

Scenarios ([`testing/compat/scenarios.json`](testing/compat/scenarios.json), `mise run compat`): 53 observable workflows, 52 supported or partial and 1 unsupported. CI passes all 46 it runs; the 5 trace-differential scenarios against kind run nightly in `kind-diff.yml`, and `helm-upgrade-continuity` runs on demand (`reference-continuity.yml`).

Corpus ([`testing/corpus`](testing/corpus/README.md)): all 7 cases install, pass their checks and uninstall cleanly in CI: the reference app, cert-manager, CloudNativePG, ingress-nginx, Traefik, Argo CD and Gateway API's standard bundle.

## Resources

Every served resource supports the verbs upstream's spec lists for it (`get`, `list`, `watch`, `create`, `update`, `patch`, `delete`, `deletecollection`, or `create` only for reviews). Each upstream group-version not listed in a table below is not served; requests to it get 404 and `kubectl` reports "no matches for kind".

### core (v1)

| Resource               | Status     | Comment |
|------------------------|------------|---------|
| Binding                | 🚧 Partial | Through `pods/binding` only, not `POST /bindings` |
| ComponentStatus        | ❌ No      | Deprecated upstream |
| ConfigMap              | ✅ Yes     | |
| Endpoints              | ✅ Yes     | Kept in sync with EndpointSlices by the endpoints controller |
| Event                  | ✅ Yes     | Recorded by the kubelet, scheduler, Deployment, ReplicaSet and Job controllers. No 1 h TTL |
| LimitRange             | ❌ No      | |
| Namespace              | ✅ Yes     | With termination and finalizers |
| Node                   | 🚧 Partial | Logical: one node, no node Leases, no `nodes/proxy` |
| PersistentVolume       | ✅ Yes     | See [Storage](#storage) |
| PersistentVolumeClaim  | ✅ Yes     | See [Storage](#storage) |
| Pod                    | ✅ Yes     | See [Pods and the kubelet](#pods-and-the-kubelet) |
| PodTemplate            | ❌ No      | |
| ReplicationController  | ❌ No      | Use Deployments or ReplicaSets |
| ResourceQuota          | ❌ No      | Requests and limits are not enforced |
| Secret                 | ✅ Yes     | |
| Service                | 🚧 Partial | TCP only; see [Services](#services-dns-and-the-network) |
| ServiceAccount         | ✅ Yes     | A `default` one per namespace; bound tokens through `serviceaccounts/token` |

### apps/v1, batch/v1, autoscaling

| Resource                          | Status     | Comment |
|-----------------------------------|------------|---------|
| apps/v1 ControllerRevision        | ✅ Yes     | |
| apps/v1 DaemonSet                 | ✅ Yes     | |
| apps/v1 Deployment                | ✅ Yes     | |
| apps/v1 ReplicaSet                | ✅ Yes     | |
| apps/v1 StatefulSet               | ✅ Yes     | |
| batch/v1 CronJob                  | 🚧 Partial | UTC only; a CronJob with any other `timeZone` is never scheduled |
| batch/v1 Job                      | 🚧 Partial | No `podFailurePolicy`, `successPolicy`, `backoffLimitPerIndex` or `managedBy` |
| autoscaling/v1 HorizontalPodAutoscaler | ❌ No | Charts that hard-code `autoscaling/v1` fail |
| autoscaling/v2 HorizontalPodAutoscaler | 🚧 Partial | Keeps targets within `minReplicas` and `maxReplicas`, as kind without metrics-server does. No metrics API, so load never scales anything; no `behavior` or stabilization (ADR 0039) |

### Networking and discovery

| Resource                                  | Status     | Comment |
|-------------------------------------------|------------|---------|
| discovery.k8s.io/v1 EndpointSlice         | ✅ Yes     | |
| networking.k8s.io/v1 Ingress              | 🚧 Partial | Served by the built-in ingress; see [Ingress](#ingress-and-gateway-api) |
| networking.k8s.io/v1 IngressClass         | ✅ Yes     | |
| networking.k8s.io/v1 IPAddress            | ❌ No      | |
| networking.k8s.io/v1 NetworkPolicy        | 🚧 Partial | Enforced on TCP connections pods open; IPv4 only (ADR 0037) |
| networking.k8s.io/v1 ServiceCIDR          | ❌ No      | CIDRs come from `kubemu up` flags |
| gateway.networking.k8s.io (CRDs)          | 🚧 Partial | Installed from upstream's CRDs; HTTP and HTTPS HTTPRoutes only (ADR 0040) |
| policy.networking.k8s.io AdminNetworkPolicy, BaselineAdminNetworkPolicy | ❌ No | |

### Storage

| Resource                                   | Status     | Comment |
|--------------------------------------------|------------|---------|
| storage.k8s.io/v1 StorageClass             | ✅ Yes     | A default class `standard` (`kubemu.dev/dir`, `Immediate`) |
| storage.k8s.io/v1 CSIDriver                | ❌ No      | |
| storage.k8s.io/v1 CSINode                  | ❌ No      | |
| storage.k8s.io/v1 CSIStorageCapacity       | ❌ No      | |
| storage.k8s.io/v1 VolumeAttachment         | ❌ No      | |
| storage.k8s.io/v1 VolumeAttributesClass    | ❌ No      | |
| snapshot.storage.k8s.io VolumeSnapshot     | ❌ No      | |
| storagemigration.k8s.io StorageVersionMigration | ❌ No | |

What claims and volumes do:

| Feature                        | Status     | Comment |
|--------------------------------|------------|---------|
| Dynamic provisioning           | ✅ Yes     | A directory per volume (ADR 0018) |
| Static PersistentVolumes       | ✅ Yes     | |
| Generic ephemeral volumes      | ✅ Yes     | The claim is owned by its pod |
| Volume expansion               | 🚧 Partial | A grown request resizes at once; `allowVolumeExpansion` is not checked, no `Resizing` conditions |
| `WaitForFirstConsumer`         | ❌ No      | Every claim binds at once |
| Access modes                   | 🚧 Partial | Metadata only; `ReadWriteOnce` and `ReadWriteOncePod` are not enforced |
| Capacity limits                | ❌ No      | Nothing limits a directory's size |
| Cloning and restore (`dataSource`, `dataSourceRef`) | ❌ No | The claim stays `Pending` with a `ProvisioningFailed` event |
| `Recycle` reclaim policy       | 🚧 Partial | Treated as `Retain` |
| `Retain` and `Delete` reclaim  | ✅ Yes     | |

### Auth: authentication, authorization, RBAC, certificates

| Resource                                              | Status     | Comment |
|-------------------------------------------------------|------------|---------|
| authentication.k8s.io/v1 SelfSubjectReview            | ✅ Yes     | |
| authentication.k8s.io/v1 TokenReview                  | ✅ Yes     | Checks ServiceAccount tokens for real |
| authorization.k8s.io/v1 LocalSubjectAccessReview      | ✅ Yes     | Answers the RBAC authorizer's decision |
| authorization.k8s.io/v1 SelfSubjectAccessReview       | ✅ Yes     | |
| authorization.k8s.io/v1 SelfSubjectRulesReview        | ✅ Yes     | |
| authorization.k8s.io/v1 SubjectAccessReview           | ✅ Yes     | |
| rbac.authorization.k8s.io/v1 ClusterRole              | ✅ Yes     | With aggregation; upstream's bootstrap roles exist |
| rbac.authorization.k8s.io/v1 ClusterRoleBinding       | ✅ Yes     | |
| rbac.authorization.k8s.io/v1 Role                     | ✅ Yes     | |
| rbac.authorization.k8s.io/v1 RoleBinding              | ✅ Yes     | |
| certificates.k8s.io CertificateSigningRequest         | ❌ No      | |
| certificates.k8s.io ClusterTrustBundle                | ❌ No      | |
| certificates.k8s.io PodCertificateRequest             | ❌ No      | |

### Extensions and admission

| Resource                                                        | Status     | Comment |
|-----------------------------------------------------------------|------------|---------|
| apiextensions.k8s.io/v1 CustomResourceDefinition                | ✅ Yes     | See [CRDs](#customresourcedefinitions) |
| apiregistration.k8s.io/v1 APIService                            | 🚧 Partial | Stored with an `Available` condition; requests are never proxied (ADR 0030) |
| admissionregistration.k8s.io/v1 MutatingWebhookConfiguration    | ✅ Yes     | See [Admission](#admission) |
| admissionregistration.k8s.io/v1 ValidatingWebhookConfiguration  | ✅ Yes     | |
| admissionregistration.k8s.io/v1 ValidatingAdmissionPolicy       | 🚧 Partial | Stored, never enforced; CEL not compiled on create |
| admissionregistration.k8s.io/v1 ValidatingAdmissionPolicyBinding | 🚧 Partial | Stored, never enforced |
| admissionregistration.k8s.io/v1 MutatingAdmissionPolicy         | ❌ No      | |
| admissionregistration.k8s.io/v1 MutatingAdmissionPolicyBinding  | ❌ No      | |

### Coordination, policy, scheduling and the rest

| Resource                                       | Status     | Comment |
|------------------------------------------------|------------|---------|
| coordination.k8s.io/v1 Lease                   | ✅ Yes     | |
| coordination.k8s.io LeaseCandidate             | ❌ No      | Alpha/beta upstream |
| policy/v1 PodDisruptionBudget                  | ✅ Yes     | The disruption controller records no events |
| events.k8s.io/v1 Event                         | ❌ No      | Use core/v1 Events |
| scheduling.k8s.io/v1 PriorityClass             | ❌ No      | |
| scheduling.k8s.io PodGroup, Workload           | ❌ No      | Alpha/beta upstream |
| node.k8s.io/v1 RuntimeClass                    | ❌ No      | |
| resource.k8s.io (dynamic resource allocation)  | ❌ No      | |
| flowcontrol.apiserver.k8s.io/v1 FlowSchema, PriorityLevelConfiguration | ❌ No | No API priority and fairness |
| internal.apiserver.k8s.io StorageVersion       | ❌ No      | |
| lifecycle.k8s.io Eviction, EvictionRequest     | ❌ No      | Alpha upstream; `pods/eviction` works |
| metrics.k8s.io                                 | ❌ No      | No metrics API |

## Subresources

| Subresource                         | Status     | Comment |
|-------------------------------------|------------|---------|
| `/status` (every kind that has one) | ✅ Yes     | |
| `/scale` on Deployment, ReplicaSet, StatefulSet | ✅ Yes | |
| `/scale` on custom resources        | ✅ Yes     | |
| `namespaces/finalize`               | ✅ Yes     | |
| `pods/attach`                       | 🚧 Partial | No TTY (`attach -t`) |
| `pods/binding`                      | ✅ Yes     | |
| `pods/ephemeralcontainers`          | ❌ No      | `kubectl debug` does not work |
| `pods/eviction`                     | ✅ Yes     | Honors PodDisruptionBudgets |
| `pods/exec`                         | 🚧 Partial | No TTY (`exec -t`) |
| `pods/log`                          | ✅ Yes     | `follow`, `previous`, `tailLines`, `sinceSeconds`, `sinceTime`, `timestamps`, `limitBytes` |
| `pods/portforward`                  | 🚧 Partial | SPDY only; no WebSocket v4 port-forward protocol |
| `pods/proxy`, `services/proxy`, `nodes/proxy` | ❌ No | |
| `pods/resize`                       | ❌ No      | No in-place resize |
| `serviceaccounts/token`             | ✅ Yes     | Bound tokens (TokenRequest) |
| `certificatesigningrequests/approval` | ❌ No    | |

## API machinery

### Endpoints

| Endpoint                                       | Status     | Comment |
|------------------------------------------------|------------|---------|
| `/api`, `/apis`, `/api/v1`, `/apis/<group>[/<version>]` | ✅ Yes | Legacy and aggregated (`apidiscovery.k8s.io/v2`) discovery |
| `/openapi/v2`                                  | ✅ Yes     | JSON and protobuf |
| `/openapi/v3`, `/openapi/v3/<group-version>`   | ✅ Yes     | Includes installed CRDs |
| `/version`                                     | ✅ Yes     | |
| `/healthz`, `/livez`, `/readyz`                | ✅ Yes     | |
| `/.well-known/openid-configuration`, `/openid/v1/jwks` | ✅ Yes | ServiceAccount issuer discovery |
| `/metrics`                                     | ❌ No      | |
| Legacy `/api/v1/watch/...` paths               | ✅ Yes     | |
| HTTPS and plain HTTP on one port               | ✅ Yes     | HTTPS from the cluster's own CA (ADR 0027) |
| HTTP/2                                         | ❌ No      | |

### Verbs and query parameters

| Feature                                   | Status     | Comment |
|-------------------------------------------|------------|---------|
| get, list, create, update, patch, delete, deletecollection | ✅ Yes | |
| watch                                     | ✅ Yes     | Bounded event log; an expired resourceVersion gets 410 Gone |
| `resourceVersion`, `resourceVersionMatch` | ✅ Yes     | `Exact` and `NotOlderThan` |
| `limit`, `continue` (pagination)          | ✅ Yes     | |
| `labelSelector`                           | ✅ Yes     | |
| `fieldSelector`                           | ✅ Yes     | See [Field selectors](#field-selectors) |
| `allowWatchBookmarks`                     | ✅ Yes     | |
| `sendInitialEvents` (watch-list)          | ✅ Yes     | |
| `timeoutSeconds`                          | ✅ Yes     | |
| `dryRun=All`                              | ✅ Yes     | |
| `fieldManager`, `force`                   | ✅ Yes     | |
| `fieldValidation` (`Ignore`, `Warn`, `Strict`) | ✅ Yes | |
| `propagationPolicy`, `orphanDependents`   | ✅ Yes     | Foreground, Background, Orphan |
| `gracePeriodSeconds`                      | ✅ Yes     | |
| Preconditions on delete                   | ✅ Yes     | |
| Server-side apply and managed fields      | ✅ Yes     | On every write (ADR 0025). YAML apply bodies parse as YAML 1.2 |
| Finalizers, ownerReferences, garbage collection | ✅ Yes | |
| `generateName`                            | ✅ Yes     | |
| Warning headers                           | ✅ Yes     | |
| Server-side Table output (`kubectl get`)  | ✅ Yes     | Ported from upstream's printers, `includeObject` too |
| PartialObjectMetadata, PartialObjectMetadataList | ✅ Yes | |
| Impersonation (`Impersonate-*` headers)   | ✅ Yes     | Including v1.37's constrained modes |
| Conversion between versions               | ❌ No      | One served version per built-in kind; CRD conversion is `None` only |
| API aggregation                           | ❌ No      | |
| API priority and fairness                 | ❌ No      | |

### Media types

| Media type                               | Request body | Response   | Comment |
|------------------------------------------|--------------|------------|---------|
| `application/json`                       | ✅ Yes       | ✅ Yes     | |
| `application/yaml`                       | ❌ No        | ❌ No      | 415 on create and update; server-side apply takes YAML as `application/apply-patch+yaml` |
| `application/vnd.kubernetes.protobuf`    | ✅ Yes       | ❌ No      | Built-in kinds only; not in `RawExtension` (ADR 0014) |
| `application/cbor`                       | ❌ No        | ❌ No      | 415 on requests, 406 on responses |

### Patch types

| Patch type                                | Status | Comment |
|-------------------------------------------|--------|---------|
| `application/json-patch+json`             | ✅ Yes | |
| `application/merge-patch+json`            | ✅ Yes | |
| `application/strategic-merge-patch+json`  | ✅ Yes | Built-in kinds; refused on custom resources, as upstream |
| `application/apply-patch+yaml`            | ✅ Yes | Server-side apply |
| `application/apply-patch+cbor`            | ❌ No  | 415 |

### Field selectors

Every resource supports `metadata.name` and `metadata.namespace`. The others:

| Resource  | Fields |
|-----------|--------|
| Pod       | `spec.nodeName`, `spec.restartPolicy`, `spec.schedulerName`, `spec.serviceAccountName`, `spec.hostNetwork`, `status.phase`, `status.podIP`, `status.podIPs`, `status.nominatedNodeName` |
| Event     | `involvedObject.kind`, `involvedObject.namespace`, `involvedObject.name`, `involvedObject.uid`, `involvedObject.apiVersion`, `involvedObject.resourceVersion`, `involvedObject.fieldPath`, `reason`, `reportingComponent`, `source`, `type` |
| Secret    | `type` |
| Namespace | `status.phase` |
| Node      | `spec.unschedulable` |

Upstream's field selectors on other kinds (such as ReplicaSet `status.replicas` and Job `status.successful`) and CRD `selectableFields` are ❌ No.

## Authentication and authorization

| Feature                                          | Status     | Comment |
|--------------------------------------------------|------------|---------|
| ServiceAccount bearer tokens                     | ✅ Yes     | 401 when forged, expired or unbound |
| In-cluster API access from pods                  | ✅ Yes     | Projected token, CA and namespace |
| Requests without credentials                     | 🚧 Partial | Treated as cluster-admin, as is the kubeconfig's token |
| Client certificates                              | ❌ No      | |
| OIDC, webhook token authentication               | ❌ No      | |
| RBAC authorizer                                  | ✅ Yes     | On every request, with upstream's escalation checks (ADR 0036). `kubemu up --authorization allow-all` turns it off |
| RBAC `create` check when update or apply creates | ❌ No      | |
| Node, webhook and ABAC authorizers               | ❌ No      | |
| Field and label selector authorization           | ❌ No      | |
| CEL `authorizer` library                         | 🚧 Partial | Bound, but allows everything |

## Admission

| Feature                                  | Status     | Comment |
|------------------------------------------|------------|---------|
| Validating admission webhooks            | ✅ Yes     | `AdmissionReview` v1 (ADR 0028) |
| Mutating admission webhooks              | ✅ Yes     | With reinvocation |
| `matchConditions`                        | 🚧 Partial | `authorizer` checks always allow |
| `matchPolicy: Equivalent`                | 🚧 Partial | Matches the request's own version only |
| Webhooks on CONNECT                      | 🚧 Partial | Warnings dropped; patches to options refused |
| Webhook service references               | ✅ Yes     | |
| Webhook URLs with host names             | ❌ No      | URLs must name an IP |
| Empty `caBundle`                         | ❌ No      | Fails verification (upstream: system roots) |
| `AdmissionReview` v1beta1                | ❌ No      | |
| ValidatingAdmissionPolicy enforcement    | ❌ No      | Stored only |
| MutatingAdmissionPolicy                  | ❌ No      | |
| Built-in validation                      | 🚧 Partial | Metadata of every kind, plus the common mistakes in pods, Services, workloads, Ingresses and storage. The rest is listed in `kubemu_validation::validation::UNPORTED` (ADR 0013) |
| Built-in defaulting                      | ✅ Yes     | |

## CustomResourceDefinitions

| Feature                                  | Status     | Comment |
|------------------------------------------|------------|---------|
| Structural schemas and pruning           | ✅ Yes     | ADR 0026 |
| OpenAPI validation                       | ✅ Yes     | |
| CEL validation rules (`x-kubernetes-validations`) | 🚧 Partial | Quantity, URL, format, regex, string and IP/CIDR libraries; `format: duration` and `date-time` strings are CEL durations and timestamps, but `format: byte` strings stay strings. Lists, sets and semver libraries are not bound: a CRD using them is refused |
| Defaulting                               | ✅ Yes     | |
| `status` and `scale` subresources        | ✅ Yes     | |
| `additionalPrinterColumns`               | ✅ Yes     | |
| Multiple versions                        | 🚧 Partial | Conversion `None` only |
| Conversion webhooks                      | ❌ No      | Refused at CRD admission |
| `selectableFields`                       | ❌ No      | |
| Server-side apply on custom resources    | ✅ Yes     | |
| Protobuf for custom resources            | Not Needed | As upstream |

## Pods and the kubelet

### Containers

| Feature                                  | Status     | Comment |
|------------------------------------------|------------|---------|
| Real containers from OCI images          | ✅ Yes     | `--executor real` (ADR 0017) |
| Simulated pods                           | ✅ Yes     | The default executor for tests (ADR 0001) |
| Init containers                          | ✅ Yes     | |
| Sidecar containers (`restartPolicy: Always` init containers) | ✅ Yes | |
| Liveness, readiness and startup probes   | 🚧 Partial | `exec`, `httpGet` (HTTP and HTTPS) and `tcpSocket`; gRPC probes fail as unsupported. No random start offset |
| `postStart` and `preStop` hooks          | ✅ Yes     | |
| Graceful termination                     | ✅ Yes     | |
| Restart policies and CrashLoopBackOff    | ✅ Yes     | |
| Image pulls                              | ✅ Yes     | Up to 3 layers at once, each extracted as it downloads; no pull progress. Pre-pull with `kubemu image pull` or `kubemu up --pull`. Registries at a pod or Service IP, such as an in-cluster `registry:2` Service's `clusterIP`, are reached as through kube-proxy; plain HTTP for loopback and `kubemu up --insecure-registry HOST[:PORT]\|CIDR` (ADR 0043) |
| Image pull secrets                       | 🚧 Partial | No wildcard or path-scoped keys, no credential provider plugins |
| Resource requests and limits             | ❌ No      | Not enforced; OOM kills are reported as `Error` |
| Ephemeral containers                     | ❌ No      | |
| In-place resize                          | ❌ No      | |
| TTY (`exec -t`, `attach -t`)             | ❌ No      | |
| Service environment variables            | 🚧 Partial | Only the `kubernetes` Service's |
| `fileKeyRef` env vars                    | ❌ No      | |

### Volumes

| Volume type                       | Status     | Comment |
|-----------------------------------|------------|---------|
| `emptyDir`                        | ✅ Yes     | |
| `hostPath`                        | ✅ Yes     | |
| `configMap`, `secret`             | ✅ Yes     | Updates reach files on the next kubelet round |
| `downwardAPI`                     | ✅ Yes     | |
| `projected`                       | 🚧 Partial | No `clusterTrustBundle` or `podCertificate` sources |
| `persistentVolumeClaim`           | ✅ Yes     | Directory-backed |
| `ephemeral`                       | ✅ Yes     | |
| `subPath`                         | ✅ Yes     | |
| `subPathExpr`                     | ❌ No      | `CreateContainerConfigError` |
| Everything else (`nfs`, `csi`, `image`, cloud volumes, ...) | ❌ No | `CreateContainerConfigError` |

### Pod spec fields

| Field                             | Status     | Comment |
|-----------------------------------|------------|---------|
| `hostNetwork`                     | 🚧 Partial | Joins the cluster's network namespace, the node's, not the host's (ADR 0042) |
| `hostPID`, `hostIPC`              | ❌ No      | Ignored |
| `hostPort`                        | ❌ No      | Not reachable from the host |
| `shareProcessNamespace`           | ❌ No      | `CreateContainerConfigError` with an Event (ADR 0041) |
| `capabilities`                    | ✅ Yes     | containerd's defaults; `drop: [ALL]` with `add` keeps the added ones |
| `seccompProfile: RuntimeDefault`  | 🚧 Partial | Not applied; containers run unconfined, with a `SeccompNotApplied` warning Event (ADR 0029) |
| `seccompProfile: Localhost`       | ❌ No      | `CreateContainerConfigError` |
| `dnsPolicy`, `dnsConfig`          | ✅ Yes     | |

## Scheduler

| Feature                           | Status     | Comment |
|-----------------------------------|------------|---------|
| `nodeSelector`                    | ✅ Yes     | |
| Required node affinity            | ✅ Yes     | |
| Taints and tolerations (`NoSchedule`) | ✅ Yes | |
| Waiting for unbound PVCs          | ✅ Yes     | |
| Preferred node affinity           | ❌ No      | |
| Pod affinity and anti-affinity    | ❌ No      | |
| Topology spread constraints       | ❌ No      | |
| Preemption and priority           | ❌ No      | |
| Capacity accounting               | ❌ No      | Requests are not counted |

## Controllers

| Controller                        | Status     | Comment |
|-----------------------------------|------------|---------|
| Deployment                        | ✅ Yes     | Rolling update and recreate |
| ReplicaSet                        | ✅ Yes     | |
| StatefulSet                       | ✅ Yes     | |
| DaemonSet                         | ✅ Yes     | |
| Job                               | 🚧 Partial | See [batch/v1](#appsv1-batchv1-autoscaling) |
| CronJob                           | 🚧 Partial | UTC only |
| TTL after finished (Jobs)         | ✅ Yes     | Foreground deletion, as upstream. Helm hook Jobs (`helm.sh/hook`) are deleted at least 1 s after they finish, whatever their TTL: Helm 4's hook wait misses a hook Job deleted right after it completes ([helm/helm#31786](https://github.com/helm/helm/issues/31786)), and kubemu deletes within microseconds; removed once Helm fixes it ([#65](https://github.com/maikdotfi/kubemu/issues/65)) |
| HorizontalPodAutoscaler           | 🚧 Partial | Bounds only, no metrics |
| Endpoints and EndpointSlice       | ✅ Yes     | |
| Garbage collector                 | ✅ Yes     | |
| Namespace lifecycle               | ✅ Yes     | |
| ServiceAccount (`default` per namespace) | ✅ Yes | |
| Root CA publisher (`kube-root-ca.crt`) | ✅ Yes | |
| ClusterRole aggregation           | ✅ Yes     | |
| Disruption (PodDisruptionBudget status) | ✅ Yes | No events |
| PersistentVolume binder and provisioner | ✅ Yes | |
| Node IPAM                         | ✅ Yes     | |
| APIService availability           | ✅ Yes     | |
| ReplicationController, ResourceQuota | ❌ No   | |
| Node lifecycle (taints on unready nodes) | ❌ No | |

## Services, DNS and the network

| Feature                           | Status     | Comment |
|-----------------------------------|------------|---------|
| ClusterIP                         | ✅ Yes     | Through a userspace proxy that faults can be injected into |
| NodePort                          | ✅ Yes     | |
| Headless                          | ✅ Yes     | |
| LoadBalancer                      | 🚧 Partial | Gets a node port, never an address |
| ExternalName                      | ✅ Yes     | DNS `CNAME` |
| TCP ports                         | ✅ Yes     | |
| UDP and SCTP ports                | ❌ No      | Not proxied |
| `sessionAffinity`                 | ❌ No      | |
| `externalTrafficPolicy`           | ❌ No      | |
| Cluster DNS `A` records for Services | ✅ Yes  | |
| StatefulSet pod records (`<host>.<svc>.<ns>.svc`) | ✅ Yes | |
| Upstream forwarding               | ✅ Yes     | |
| Pod `A`, `SRV` and `PTR` records  | ❌ No      | |
| DNS over TCP                      | ❌ No      | |
| NetworkPolicy ingress and egress rules | ✅ Yes | Upstream's NetworkPolicy e2e tests pass, minus a skip list |
| NetworkPolicy on UDP and SCTP     | ❌ No      | |
| IPv6 and dual stack               | ❌ No      | IPv4 only |
| Multiple clusters routing to each other | ❌ No | M7 |

## Ingress and Gateway API

| Feature                                   | Status     | Comment |
|-------------------------------------------|------------|---------|
| Host and path routing                     | ✅ Yes     | Built-in ingress (ADR 0022) |
| TLS from Secrets                          | ✅ Yes     | |
| Third-party ingress controllers           | ✅ Yes     | Run as workloads; the built-in one stands aside per IngressClass |
| HTTP/2 to clients                         | ❌ No      | |
| SSL redirect, TLS passthrough             | ❌ No      | |
| ingress-nginx annotations                 | ❌ No      | Rewrites, auth, limits |
| Gateway API HTTPRoute (HTTP and HTTPS listeners) | 🚧 Partial | All Gateways share the ingress port. `RegularExpression` path matches, `RequestMirror`, `CORS`, `ExtensionRef`, backendRef filters, timeouts, retries and session persistence are not served |
| GRPCRoute, TLSRoute, TCPRoute, UDPRoute, ListenerSet, BackendTLSPolicy | ❌ No | Listeners get `Accepted: False` (`UnsupportedProtocol`) |
| Gateway `spec.addresses`, `infrastructure` | ❌ No     | Ignored |
