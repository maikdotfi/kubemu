//! The resources kubemu serves (PLAN.md §5). Read only by `build.rs`, which
//! joins this table with the vendored upstream spec (ADR 0012): verbs,
//! schemas and OpenAPI paths come from the spec, never from here. What is
//! here is what the spec does not say: which resources and subresources are
//! served, short names and categories (as a real 1.37 apiserver reports
//! them).
//!
//! To serve a group-version not yet vendored, add its v3 file to
//! `scripts/fetch-openapi.sh` first.

pub struct Served {
    pub group: &'static str,
    pub version: &'static str,
    pub kind: &'static str,
    pub plural: &'static str,
    pub short_names: &'static [&'static str],
    pub categories: &'static [&'static str],
    pub subresources: &'static [&'static str],
}

const fn core(
    kind: &'static str,
    plural: &'static str,
    short_names: &'static [&'static str],
    categories: &'static [&'static str],
    subresources: &'static [&'static str],
) -> Served {
    Served {
        group: "",
        version: "v1",
        kind,
        plural,
        short_names,
        categories,
        subresources,
    }
}

/// A `v1` kind of a named group without short names or categories.
const fn plain(
    group: &'static str,
    kind: &'static str,
    plural: &'static str,
    subresources: &'static [&'static str],
) -> Served {
    Served {
        group,
        version: "v1",
        kind,
        plural,
        short_names: &[],
        categories: &[],
        subresources,
    }
}

/// `apps/v1`; every kind but ControllerRevision is in category `all`.
const fn apps(
    kind: &'static str,
    plural: &'static str,
    short_names: &'static [&'static str],
    subresources: &'static [&'static str],
) -> Served {
    Served {
        group: "apps",
        version: "v1",
        kind,
        plural,
        short_names,
        categories: if subresources.is_empty() {
            &[]
        } else {
            &["all"]
        },
        subresources,
    }
}

/// `batch/v1`: in category `all`, with `/status`.
const fn batch(
    kind: &'static str,
    plural: &'static str,
    short_names: &'static [&'static str],
) -> Served {
    Served {
        group: "batch",
        version: "v1",
        kind,
        plural,
        short_names,
        categories: &["all"],
        subresources: &["status"],
    }
}

/// T0 (M1), then T1 (M2).
pub const SERVED: &[Served] = &[
    core("ConfigMap", "configmaps", &["cm"], &[], &[]),
    core("Endpoints", "endpoints", &["ep"], &[], &[]),
    core("Event", "events", &["ev"], &[], &[]),
    core(
        "Namespace",
        "namespaces",
        &["ns"],
        &[],
        &["finalize", "status"],
    ),
    core("Node", "nodes", &["no"], &[], &["status"]),
    core(
        "PersistentVolumeClaim",
        "persistentvolumeclaims",
        &["pvc"],
        &[],
        &["status"],
    ),
    core(
        "PersistentVolume",
        "persistentvolumes",
        &["pv"],
        &[],
        &["status"],
    ),
    core(
        "Pod",
        "pods",
        &["po"],
        &["all"],
        &[
            "attach",
            "binding",
            "eviction",
            "exec",
            "log",
            "portforward",
            "status",
        ],
    ),
    core("Secret", "secrets", &[], &[], &[]),
    core(
        "ServiceAccount",
        "serviceaccounts",
        &["sa"],
        &[],
        &["token"],
    ),
    core("Service", "services", &["svc"], &["all"], &["status"]),
    // Virtual: answered, never stored. Access reviews answer the
    // authorizer's decision (ADR 0036); token reviews check the token
    // (ADR 0027).
    plain(
        "authentication.k8s.io",
        "SelfSubjectReview",
        "selfsubjectreviews",
        &[],
    ),
    plain("authentication.k8s.io", "TokenReview", "tokenreviews", &[]),
    plain(
        "authorization.k8s.io",
        "LocalSubjectAccessReview",
        "localsubjectaccessreviews",
        &[],
    ),
    Served {
        group: "authorization.k8s.io",
        version: "v1",
        kind: "SelfSubjectAccessReview",
        plural: "selfsubjectaccessreviews",
        short_names: &[],
        categories: &[],
        subresources: &[],
    },
    Served {
        group: "authorization.k8s.io",
        version: "v1",
        kind: "SelfSubjectRulesReview",
        plural: "selfsubjectrulesreviews",
        short_names: &[],
        categories: &[],
        subresources: &[],
    },
    plain(
        "authorization.k8s.io",
        "SubjectAccessReview",
        "subjectaccessreviews",
        &[],
    ),
    // M3 step 3 (ADR 0027): stored and served for real; RBAC is enforced
    // since ADR 0036.
    plain("coordination.k8s.io", "Lease", "leases", &[]),
    Served {
        group: "policy",
        version: "v1",
        kind: "PodDisruptionBudget",
        plural: "poddisruptionbudgets",
        short_names: &["pdb"],
        categories: &[],
        subresources: &["status"],
    },
    plain(
        "rbac.authorization.k8s.io",
        "ClusterRole",
        "clusterroles",
        &[],
    ),
    plain(
        "rbac.authorization.k8s.io",
        "ClusterRoleBinding",
        "clusterrolebindings",
        &[],
    ),
    plain("rbac.authorization.k8s.io", "Role", "roles", &[]),
    plain(
        "rbac.authorization.k8s.io",
        "RoleBinding",
        "rolebindings",
        &[],
    ),
    // M3 step 4 (ADR 0028): admission webhooks. ADR 0040: validating
    // admission policies are stored, never enforced; mutating ones are not
    // served.
    Served {
        group: "admissionregistration.k8s.io",
        version: "v1",
        kind: "MutatingWebhookConfiguration",
        plural: "mutatingwebhookconfigurations",
        short_names: &[],
        categories: &["api-extensions"],
        subresources: &[],
    },
    Served {
        group: "admissionregistration.k8s.io",
        version: "v1",
        kind: "ValidatingWebhookConfiguration",
        plural: "validatingwebhookconfigurations",
        short_names: &[],
        categories: &["api-extensions"],
        subresources: &[],
    },
    Served {
        group: "admissionregistration.k8s.io",
        version: "v1",
        kind: "ValidatingAdmissionPolicy",
        plural: "validatingadmissionpolicies",
        short_names: &[],
        categories: &["api-extensions"],
        subresources: &["status"],
    },
    Served {
        group: "admissionregistration.k8s.io",
        version: "v1",
        kind: "ValidatingAdmissionPolicyBinding",
        plural: "validatingadmissionpolicybindings",
        short_names: &[],
        categories: &["api-extensions"],
        subresources: &[],
    },
    // ADR 0030: stored, never aggregated; an availability controller
    // sets the condition.
    Served {
        group: "apiregistration.k8s.io",
        version: "v1",
        kind: "APIService",
        plural: "apiservices",
        short_names: &[],
        categories: &["api-extensions"],
        subresources: &["status"],
    },
    Served {
        group: "apiextensions.k8s.io",
        version: "v1",
        kind: "CustomResourceDefinition",
        plural: "customresourcedefinitions",
        short_names: &["crd", "crds"],
        categories: &["api-extensions"],
        subresources: &["status"],
    },
    // T1 (M2).
    apps("ControllerRevision", "controllerrevisions", &[], &[]),
    apps("DaemonSet", "daemonsets", &["ds"], &["status"]),
    apps(
        "Deployment",
        "deployments",
        &["deploy"],
        &["scale", "status"],
    ),
    apps("ReplicaSet", "replicasets", &["rs"], &["scale", "status"]),
    apps(
        "StatefulSet",
        "statefulsets",
        &["sts"],
        &["scale", "status"],
    ),
    // ADR 0039: v2 only; the controller keeps targets within their bounds.
    Served {
        group: "autoscaling",
        version: "v2",
        kind: "HorizontalPodAutoscaler",
        plural: "horizontalpodautoscalers",
        short_names: &["hpa"],
        categories: &["all"],
        subresources: &["status"],
    },
    batch("CronJob", "cronjobs", &["cj"]),
    batch("Job", "jobs", &[]),
    Served {
        group: "discovery.k8s.io",
        version: "v1",
        kind: "EndpointSlice",
        plural: "endpointslices",
        short_names: &[],
        categories: &[],
        subresources: &[],
    },
    Served {
        group: "networking.k8s.io",
        version: "v1",
        kind: "Ingress",
        plural: "ingresses",
        short_names: &["ing"],
        categories: &[],
        subresources: &["status"],
    },
    Served {
        group: "networking.k8s.io",
        version: "v1",
        kind: "IngressClass",
        plural: "ingressclasses",
        short_names: &[],
        categories: &[],
        subresources: &[],
    },
    Served {
        group: "networking.k8s.io",
        version: "v1",
        kind: "NetworkPolicy",
        plural: "networkpolicies",
        short_names: &["netpol"],
        categories: &[],
        subresources: &[],
    },
    Served {
        group: "storage.k8s.io",
        version: "v1",
        kind: "StorageClass",
        plural: "storageclasses",
        short_names: &["sc"],
        categories: &[],
        subresources: &[],
    },
];
