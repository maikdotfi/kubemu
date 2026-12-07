use super::*;
use crate::{Manager, standard};
use kubemu_api::Api;
use kubemu_env_sim::SimEnv;

fn send(api: &mut Api, method: &str, path: &str, body: Value) -> Value {
    let r = api.handle("c", &HttpRequest::new(method, path).json(&body));
    assert!(
        r.status() < 300,
        "{method} {path}: {} {:?}",
        r.status(),
        r.response().value()
    );
    r.response().value().unwrap_or_default()
}

fn get(api: &mut Api, path: &str) -> Option<Value> {
    let r = api.handle("c", &HttpRequest::new("GET", path)).response();
    (r.status == 200).then(|| r.value().unwrap())
}

const CRDS: &str = "/apis/apiextensions.k8s.io/v1/customresourcedefinitions";

/// Gateway API's CRDs as the bundle names them, without their schemas.
fn install_crds(api: &mut Api) {
    for (kind, plural, scope) in [
        ("GatewayClass", "gatewayclasses", "Cluster"),
        ("Gateway", "gateways", "Namespaced"),
        ("HTTPRoute", "httproutes", "Namespaced"),
        ("ReferenceGrant", "referencegrants", "Namespaced"),
    ] {
        let crd = json!({"metadata": {"name": format!("{plural}.{GROUP}"),
                "annotations": {BUNDLE_VERSION: "v1.7.0"}},
            "spec": {"group": GROUP, "names": {"kind": kind, "plural": plural}, "scope": scope,
                "versions": [{"name": "v1", "served": true, "storage": true, "subresources": {"status": {}},
                    "schema": {"openAPIV3Schema": {"type": "object", "x-kubernetes-preserve-unknown-fields": true}}}]}});
        send(api, "POST", CRDS, crd);
    }
}

fn condition<'a>(conds: &'a Value, ty: &str) -> (&'a str, &'a str) {
    let c = conds
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["type"] == ty)
        .unwrap_or_else(|| panic!("no {ty} in {conds}"));
    (
        c["status"].as_str().unwrap_or(""),
        c["reason"].as_str().unwrap_or(""),
    )
}

fn setup() -> (Api, Manager) {
    let sim = SimEnv::new(7);
    let env = sim.env.clone();
    let mut api = Api::new(env.clone());
    api.add_cluster("c");
    let net = kubemu_net::ClusterNetwork::default();
    let mut ctrls = standard(&env, "c", net, "/kubemu-test/volumes/c");
    ctrls.push(Box::new(GatewayController::new(env, Some("127.0.0.1"))));
    (api, Manager::new(ctrls))
}

const CLASS_PATH: &str = "/apis/gateway.networking.k8s.io/v1/gatewayclasses/kubemu";

/// The class appears once the CRDs are installed, is not recreated after
/// the user deletes it, and is again after the CRDs are reinstalled.
#[test]
fn creates_the_class_once_per_crd_install() {
    let (mut api, mut m) = setup();
    m.settle(&mut api, "c", 20);
    assert!(get(&mut api, CLASS_PATH).is_none(), "no CRDs, no class");
    install_crds(&mut api);
    m.settle(&mut api, "c", 20);
    let class = get(&mut api, CLASS_PATH).expect("class created");
    assert_eq!(class["spec"]["controllerName"], CONTROLLER);
    assert_eq!(
        condition(&class["status"]["conditions"], "Accepted"),
        ("True", "Accepted")
    );
    assert_eq!(
        condition(&class["status"]["conditions"], "SupportedVersion"),
        ("True", "SupportedVersion")
    );
    send(&mut api, "DELETE", CLASS_PATH, json!({}));
    m.settle(&mut api, "c", 20);
    assert!(
        get(&mut api, CLASS_PATH).is_none(),
        "a deleted class stays deleted"
    );
    for plural in [
        "gatewayclasses",
        "gateways",
        "httproutes",
        "referencegrants",
    ] {
        send(
            &mut api,
            "DELETE",
            &format!("{CRDS}/{plural}.{GROUP}"),
            json!({}),
        );
    }
    m.settle(&mut api, "c", 50);
    install_crds(&mut api);
    m.settle(&mut api, "c", 20);
    assert!(
        get(&mut api, CLASS_PATH).is_some(),
        "reinstalled CRDs, class again"
    );
}

/// kubemu's Gateway and its parent entry get status; another
/// implementation's Gateway, class and parent entry are left as they are;
/// once settled nothing is rewritten.
#[test]
fn writes_status_of_its_own_objects_only() {
    let (mut api, mut m) = setup();
    install_crds(&mut api);
    let gw = "/apis/gateway.networking.k8s.io/v1/namespaces/default/gateways";
    let routes = "/apis/gateway.networking.k8s.io/v1/namespaces/default/httproutes";
    send(
        &mut api,
        "POST",
        "/apis/gateway.networking.k8s.io/v1/gatewayclasses",
        json!({"metadata": {"name": "envoy"}, "spec": {"controllerName": "gateway.envoyproxy.io/gatewayclass-controller"}}),
    );
    m.settle(&mut api, "c", 20);
    for (name, class) in [("mine", "kubemu"), ("theirs", "envoy")] {
        send(
            &mut api,
            "POST",
            gw,
            json!({"metadata": {"name": name}, "spec": {"gatewayClassName": class,
                "listeners": [{"name": "web", "port": 80, "protocol": "HTTP"}]}}),
        );
    }
    send(
        &mut api,
        "POST",
        "/api/v1/namespaces/default/services",
        json!({"metadata": {"name": "web"}, "spec": {"ports": [{"port": 80}]}}),
    );
    let route = send(
        &mut api,
        "POST",
        routes,
        json!({"metadata": {"name": "r"}, "spec": {"parentRefs": [{"name": "theirs"}, {"name": "mine"}],
            "rules": [{"backendRefs": [{"name": "web", "port": 80}]}]}}),
    );
    // Envoy Gateway's entry, as it would write it.
    let theirs = json!({"parentRef": {"name": "theirs"}, "controllerName": "gateway.envoyproxy.io/gatewayclass-controller",
        "conditions": [{"type": "Accepted", "status": "True", "reason": "Accepted", "message": "",
            "lastTransitionTime": "2026-01-01T00:00:00Z", "observedGeneration": 1}]});
    let mut r = route.clone();
    r["status"] = json!({"parents": [theirs]});
    send(&mut api, "PUT", &format!("{routes}/r/status"), r);
    m.settle(&mut api, "c", 20);

    let mine = get(&mut api, &format!("{gw}/mine")).expect("gateway");
    assert_eq!(
        mine["status"]["addresses"],
        json!([{"type": "IPAddress", "value": "127.0.0.1"}])
    );
    assert_eq!(
        condition(&mine["status"]["conditions"], "Programmed"),
        ("True", "Programmed")
    );
    assert_eq!(mine["status"]["listeners"][0]["attachedRoutes"], 1);
    let other = get(&mut api, &format!("{gw}/theirs")).expect("gateway");
    assert!(other["status"].is_null(), "{}", other["status"]);
    let envoy = get(
        &mut api,
        "/apis/gateway.networking.k8s.io/v1/gatewayclasses/envoy",
    )
    .expect("class");
    assert!(envoy["status"].is_null(), "{}", envoy["status"]);
    let r = get(&mut api, &format!("{routes}/r")).expect("route");
    let parents = r["status"]["parents"].as_array().expect("parents");
    assert_eq!(parents.len(), 2, "{parents:?}");
    assert_eq!(parents[0], theirs);
    assert_eq!(parents[1]["controllerName"], CONTROLLER);
    assert_eq!(parents[1]["parentRef"], json!({"name": "mine"}));
    assert_eq!(
        condition(&parents[1]["conditions"], "ResolvedRefs"),
        ("True", "ResolvedRefs")
    );
    assert_eq!(
        m.settle(&mut api, "c", 5),
        0,
        "settled status is not rewritten"
    );

    // Moving the route off kubemu's Gateway removes kubemu's entry only.
    let mut r = r.clone();
    r["spec"]["parentRefs"] = json!([{"name": "theirs"}]);
    send(&mut api, "PUT", &format!("{routes}/r"), r);
    m.settle(&mut api, "c", 20);
    let r = get(&mut api, &format!("{routes}/r")).expect("route");
    assert_eq!(r["status"]["parents"], json!([theirs]));
}
