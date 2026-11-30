use super::*;
use crate::{Manager, standard};
use kubemu_api::{Api, HttpRequest};
use kubemu_env_sim::SimEnv;
use std::sync::{Arc, Mutex};

#[derive(Debug, Default)]
struct Recorder(Arc<Mutex<Vec<Table>>>);
impl IngressDataplane for Recorder {
    fn apply(&mut self, table: &Table) {
        self.0.lock().unwrap().push(table.clone());
    }
}

fn send(api: &mut Api, method: &str, path: &str, body: Value) -> Value {
    let r = api.handle("c", &HttpRequest::new(method, path).json(&body));
    assert!(r.status() < 300, "{method} {path}: {}", r.status());
    r.response().value().unwrap()
}

fn get(api: &mut Api, path: &str) -> Value {
    let r = api.handle("c", &HttpRequest::new("GET", path));
    r.response().value().unwrap()
}

/// A class-less Ingress over a running pod is defaulted to the built-in
/// class, routed to the pod and given the listener's address; one of
/// another class is left alone; moving ours to that class clears the
/// status kubemu wrote, but never one another controller wrote.
#[test]
fn routes_owned_ingresses_and_stands_aside_for_others() {
    let sim = SimEnv::new(11);
    let env = sim.env.clone();
    let mut api = Api::new(env.clone());
    api.add_cluster("c");
    let net = kubemu_net::ClusterNetwork::default_for(0).unwrap();
    let tables = Arc::new(Mutex::new(Vec::new()));
    let mut ctrls = standard(&env, "c", net.pod_cidr, "/kubemu-test/volumes/c");
    ctrls.push(Box::new(IngressController::new(
        Box::new(Recorder(tables.clone())),
        "127.0.0.1",
    )));
    let mut m = Manager::new(ctrls);
    let ing_path = "/apis/networking.k8s.io/v1/namespaces/default/ingresses";
    send(
        &mut api,
        "POST",
        "/apis/networking.k8s.io/v1/ingressclasses",
        json!({"metadata": {"name": "nginx"}, "spec": {"controller": "k8s.io/ingress-nginx"}}),
    );
    send(
        &mut api,
        "POST",
        "/api/v1/namespaces/default/services",
        json!({
            "metadata": {"name": "web"},
            "spec": {"selector": {"app": "web"}, "ports": [{"name": "http", "port": 80, "targetPort": 8080}]},
        }),
    );
    send(
        &mut api,
        "POST",
        "/api/v1/namespaces/default/pods",
        json!({
            "metadata": {"name": "w", "labels": {"app": "web"}},
            "spec": {"nodeName": "c-node", "containers": [{"name": "c", "image": "x"}]},
        }),
    );
    let rule = |host: &str| {
        json!({"host": host, "http": {"paths": [{"path": "/", "pathType": "Prefix",
            "backend": {"service": {"name": "web", "port": {"name": "http"}}}}]}})
    };
    let ours = send(
        &mut api,
        "POST",
        ing_path,
        json!({"metadata": {"name": "ours"}, "spec": {"rules": [rule("a.example")]}}),
    );
    assert_eq!(ours["spec"]["ingressClassName"], "kubemu");
    let mut theirs = send(
        &mut api,
        "POST",
        ing_path,
        json!({"metadata": {"name": "theirs"},
               "spec": {"ingressClassName": "nginx", "rules": [rule("b.example")]}}),
    );
    // ingress-nginx's own status.
    theirs["status"] = json!({"loadBalancer": {"ingress": [{"hostname": "nginx.local"}]}});
    send(
        &mut api,
        "PUT",
        &format!("{ing_path}/theirs/status"),
        theirs,
    );
    let run = |m: &mut Manager, api: &mut Api| {
        for _ in 0..200 {
            m.step(api, "c");
            sim.clock.advance(std::time::Duration::from_millis(100));
        }
    };
    run(&mut m, &mut api);

    let last = tables.lock().unwrap().last().cloned().expect("a table");
    let b = last.route("a.example", "/x").expect("a route");
    let kubemu_ingress::Target::Service { service, endpoints } = &b.target else {
        panic!("{b:?}");
    };
    assert_eq!(service, "default/web:http");
    assert_eq!(endpoints.len(), 1);
    assert!(net.pod_cidr.contains(*endpoints[0].ip()));
    assert_eq!(endpoints[0].port(), 8080);
    assert!(
        last.route("b.example", "/").is_none(),
        "nginx's Ingress routed"
    );
    let status = |api: &mut Api, n: &str| get(api, &format!("{ing_path}/{n}"))["status"].clone();
    assert_eq!(
        status(&mut api, "ours"),
        json!({"loadBalancer": {"ingress": [{"ip": "127.0.0.1"}]}})
    );
    assert_eq!(
        status(&mut api, "theirs"),
        json!({"loadBalancer": {"ingress": [{"hostname": "nginx.local"}]}})
    );

    let mut moved = get(&mut api, &format!("{ing_path}/ours"));
    moved["spec"]["ingressClassName"] = json!("nginx");
    send(&mut api, "PUT", &format!("{ing_path}/ours"), moved);
    run(&mut m, &mut api);
    assert_eq!(status(&mut api, "ours"), json!({"loadBalancer": {}}));
    assert!(tables.lock().unwrap().last().unwrap().owned.is_empty());
    assert!(tables.lock().unwrap().len() < 30, "applied every round");
}
