use serde_json::{Value, json};

use super::*;
use crate::{Route, Table};

fn meta(ns: &str, name: &str, created: &str) -> Value {
    json!({"namespace": ns, "name": name, "creationTimestamp": created})
}

fn class(name: &str, controller: &str) -> Value {
    json!({"metadata": {"name": name}, "spec": {"controllerName": controller}})
}

fn gateway(ns: &str, name: &str, class: &str, listeners: Value) -> Value {
    json!({"metadata": meta(ns, name, "2026-01-01T00:00:00Z"),
           "spec": {"gatewayClassName": class, "listeners": listeners}})
}

fn http(name: &str, hostname: Option<&str>) -> Value {
    let mut l = json!({"name": name, "port": 80, "protocol": "HTTP"});
    if let Some(h) = hostname {
        l["hostname"] = json!(h);
    }
    l
}

fn route(ns: &str, name: &str, created: &str, spec: Value) -> Value {
    json!({"metadata": meta(ns, name, created), "spec": spec})
}

fn backend(name: &str) -> Value {
    json!({"name": name, "port": 80})
}

fn svc(ns: &str, name: &str) -> Value {
    json!({"metadata": {"namespace": ns, "name": name},
           "spec": {"type": "ClusterIP", "ports": [{"port": 80, "protocol": "TCP"}]}})
}

fn secret(ns: &str, name: &str) -> Value {
    // "-----BEGIN X" in base64.
    let pem = "LS0tLS1CRUdJTiBY";
    json!({"metadata": {"namespace": ns, "name": name, "uid": "u", "resourceVersion": "1"},
           "data": {"tls.crt": pem, "tls.key": pem}})
}

struct World {
    classes: Vec<Value>,
    gateways: Vec<Value>,
    routes: Vec<Value>,
    services: Vec<Value>,
    secrets: Vec<Value>,
    grants: Vec<Value>,
    namespaces: Vec<Value>,
    ingresses: Vec<Value>,
}

impl World {
    fn new(gateways: Vec<Value>, routes: Vec<Value>) -> Self {
        World {
            classes: vec![
                class("kubemu", CONTROLLER),
                class("envoy", "gateway.envoyproxy.io/gatewayclass-controller"),
            ],
            gateways,
            routes,
            services: ["a", "b", "c"]
                .iter()
                .map(|n| svc("d", n))
                .chain([svc("other", "x")])
                .collect(),
            secrets: Vec::new(),
            grants: Vec::new(),
            namespaces: Vec::new(),
            ingresses: Vec::new(),
        }
    }

    fn objects(&self) -> Objects<'_> {
        Objects {
            gateway_classes: self.classes.iter().collect(),
            gateways: self.gateways.iter().collect(),
            http_routes: self.routes.iter().collect(),
            services: self.services.iter().collect(),
            secrets: self.secrets.iter().collect(),
            reference_grants: self.grants.iter().collect(),
            namespaces: self.namespaces.iter().collect(),
            ingresses: self.ingresses.iter().collect(),
            ..Objects::default()
        }
    }

    fn analyze(&self) -> Analysis {
        analyze(&self.objects(), Some("127.0.0.1"))
    }

    fn table(&self) -> Table {
        Table::build(&self.objects())
    }
}

fn get(path: &str) -> Request<'_> {
    Request {
        method: "GET",
        path,
        query: "",
        headers: &[],
    }
}

/// Where a plain request goes: `route/rule` or `ingress:<backend>`,
/// `404 <listener>` when HTTPRoutes serve the host but none matches.
fn to(t: &Table, host: &str, req: &Request<'_>) -> String {
    match t.resolve(false, host, req) {
        Some(Route::Gateway(r)) => r.route.clone(),
        Some(Route::GatewayNotFound { listener }) => format!("404 {listener}"),
        Some(Route::Ingress(b)) => format!("ingress:{}", b.ingress),
        None => "none".into(),
    }
}

fn parent<'a>(a: &'a Analysis, route: &str) -> &'a [Condition] {
    &a.http_routes[&("d".to_owned(), route.to_owned())][0].conditions
}

fn reason(cs: &[Condition], ty: &str) -> (bool, &'static str) {
    let c = cs
        .iter()
        .find(|c| c.type_ == ty)
        .unwrap_or_else(|| panic!("no {ty} in {cs:?}"));
    (c.status, c.reason)
}

#[test]
fn match_precedence_exact_then_longer_prefix_then_method_headers_query_then_age() {
    let g = gateway("d", "gw", "kubemu", json!([http("web", None)]));
    let rules = |ms: Value| json!({"parentRefs": [{"name": "gw"}], "rules": [{"matches": ms, "backendRefs": [backend("a")]}]});
    let w = World::new(
        vec![g],
        vec![
            // Newest first, so age is not what orders them.
            route(
                "d",
                "prefix-a",
                "2026-01-09T00:00:00Z",
                rules(json!([{"path": {"type": "PathPrefix", "value": "/a"}}])),
            ),
            route(
                "d",
                "prefix-ab",
                "2026-01-08T00:00:00Z",
                rules(json!([{"path": {"type": "PathPrefix", "value": "/a/b/"}}])),
            ),
            route(
                "d",
                "exact",
                "2026-01-07T00:00:00Z",
                rules(json!([{"path": {"type": "Exact", "value": "/a"}}])),
            ),
            route(
                "d",
                "method",
                "2026-01-06T00:00:00Z",
                rules(json!([{"path": {"value": "/a"}, "method": "POST"}])),
            ),
            route(
                "d",
                "header",
                "2026-01-05T00:00:00Z",
                rules(
                    json!([{"path": {"value": "/a"}, "headers": [{"name": "X-Env", "value": "canary"}]}]),
                ),
            ),
            route(
                "d",
                "query",
                "2026-01-04T00:00:00Z",
                rules(
                    json!([{"path": {"value": "/a"}, "queryParams": [{"name": "v", "value": "2"}]}]),
                ),
            ),
            // Same match as prefix-a, but older: wins the tie.
            route(
                "d",
                "prefix-a-old",
                "2026-01-03T00:00:00Z",
                rules(json!([{"path": {"type": "PathPrefix", "value": "/a"}}])),
            ),
        ],
    );
    let t = w.table();
    let r = |method, path, query, headers: &[(&str, &str)]| {
        to(
            &t,
            "any.host",
            &Request {
                method,
                path,
                query,
                headers,
            },
        )
    };
    assert_eq!(r("GET", "/a", "", &[]), "d/exact/0");
    assert_eq!(r("GET", "/a/b/c", "", &[]), "d/prefix-ab/0");
    assert_eq!(r("GET", "/a/x", "", &[]), "d/prefix-a-old/0");
    // Whole path elements only.
    assert_eq!(r("GET", "/ab", "", &[]), "404 d/gw/web");
    assert_eq!(r("POST", "/a/x", "", &[("x-env", "canary")]), "d/method/0");
    // Header names fold case; values do not.
    assert_eq!(
        r("GET", "/a/x", "v=2", &[("x-env", "canary")]),
        "d/header/0"
    );
    assert_eq!(r("GET", "/a/x", "v=2", &[("X-ENV", "Canary")]), "d/query/0");
    assert_eq!(r("GET", "/a/x", "w=1&v=2", &[]), "d/query/0");
    assert_eq!(r("GET", "/a/x", "v=20", &[]), "d/prefix-a-old/0");
}

#[test]
fn hostnames_intersect_and_the_picked_group_does_not_fall_back() {
    let g = gateway(
        "d",
        "gw",
        "kubemu",
        json!([http("wild", Some("*.example.com")), {"name": "any", "port": 8080, "protocol": "HTTP"}]),
    );
    let w = World::new(
        vec![g],
        vec![
            route(
                "d",
                "named",
                "2026-01-02T00:00:00Z",
                json!({
                "parentRefs": [{"name": "gw", "sectionName": "wild"}],
                "hostnames": ["foo.example.com", "other.test"],
                "rules": [{"matches": [{"path": {"type": "Exact", "value": "/x"}}], "backendRefs": [backend("a")]}]}),
            ),
            route(
                "d",
                "wild",
                "2026-01-03T00:00:00Z",
                json!({
                "parentRefs": [{"name": "gw", "sectionName": "wild"}],
                "rules": [{"backendRefs": [backend("b")]}]}),
            ),
            route(
                "d",
                "catchall",
                "2026-01-04T00:00:00Z",
                json!({
                "parentRefs": [{"name": "gw", "sectionName": "any"}],
                "rules": [{"backendRefs": [backend("c")]}]}),
            ),
            route(
                "d",
                "elsewhere",
                "2026-01-05T00:00:00Z",
                json!({
                "parentRefs": [{"name": "gw", "sectionName": "wild"}],
                "hostnames": ["other.test"],
                "rules": [{"backendRefs": [backend("c")]}]}),
            ),
        ],
    );
    let t = w.table();
    let a = w.analyze();
    assert_eq!(to(&t, "foo.example.com", &get("/x")), "d/named/0");
    // foo.example.com's group has only /x: no fall back to *.example.com.
    assert_eq!(to(&t, "foo.example.com", &get("/y")), "404 d/gw/wild");
    // A Gateway wildcard covers any number of labels.
    assert_eq!(to(&t, "a.b.example.com", &get("/y")), "d/wild/0");
    assert_eq!(to(&t, "example.com", &get("/y")), "d/catchall/0");
    // other.test is outside *.example.com, so `named` serves only foo.
    assert_eq!(to(&t, "other.test", &get("/x")), "d/catchall/0");
    assert_eq!(
        reason(parent(&a, "elsewhere"), "Accepted"),
        (false, "NoMatchingListenerHostname")
    );
    assert_eq!(reason(parent(&a, "named"), "Accepted"), (true, "Accepted"));
    let gs = &a.gateways[&("d".to_owned(), "gw".to_owned())];
    let attached: Vec<u32> = gs.listeners.iter().map(|l| l.attached_routes).collect();
    assert_eq!(attached, [2, 1]);
}

#[test]
fn a_catch_all_listener_does_not_hide_ingress_hosts_but_a_named_one_wins() {
    let g = gateway(
        "d",
        "gw",
        "kubemu",
        json!([http("any", None), {"name": "shop", "port": 81, "protocol": "HTTP", "hostname": "shop.test"}]),
    );
    let mut w = World::new(
        vec![g],
        vec![
            route(
                "d",
                "all",
                "2026-01-02T00:00:00Z",
                json!({"parentRefs": [{"name": "gw", "sectionName": "any"}], "rules": [{"backendRefs": [backend("a")]}]}),
            ),
            route(
                "d",
                "shop",
                "2026-01-02T00:00:00Z",
                json!({"parentRefs": [{"name": "gw", "sectionName": "shop"}], "rules": [{"backendRefs": [backend("a")]}]}),
            ),
        ],
    );
    w.classes.push(json!({"metadata": {"name": "kubemu-ing", "annotations": {crate::DEFAULT_CLASS_ANNOTATION: "true"}}, "spec": {"controller": crate::CONTROLLER}}));
    let ing = |name: &str, host: &str| {
        json!({"metadata": meta("d", name, "2026-01-01T00:00:00Z"),
        "spec": {"rules": [{"host": host, "http": {"paths": [{"path": "/", "pathType": "Prefix", "backend": {"service": {"name": "b", "port": {"number": 80}}}}]}}]}})
    };
    w.ingresses = vec![ing("blog", "blog.test"), ing("shop-ing", "shop.test")];
    let objs = w.objects();
    let mut o = objs.clone();
    let cls: Vec<Value> = w.classes.clone();
    o.classes = cls.iter().collect();
    let t = Table::build(&o);
    assert_eq!(to(&t, "blog.test", &get("/")), "ingress:d/blog");
    assert_eq!(to(&t, "shop.test", &get("/")), "d/shop/0");
    assert_eq!(to(&t, "else.test", &get("/")), "d/all/0");
    // TLS connections only see HTTPS listeners.
    assert_eq!(t.resolve(true, "else.test", &get("/")), None);
}

#[test]
fn cross_namespace_references_need_a_matching_reference_grant() {
    let g = gateway("d", "gw", "kubemu", json!([http("web", None)]));
    let r = route(
        "d",
        "r",
        "2026-01-02T00:00:00Z",
        json!({"parentRefs": [{"name": "gw"}],
        "rules": [{"backendRefs": [{"name": "x", "namespace": "other", "port": 80}]}]}),
    );
    let mut w = World::new(vec![g], vec![r]);
    let grant = |to_name: Option<&str>, from_ns: &str| {
        let mut to = json!({"group": "", "kind": "Service"});
        if let Some(n) = to_name {
            to["name"] = json!(n);
        }
        json!({"metadata": {"namespace": "other", "name": "g"},
               "spec": {"from": [{"group": GROUP, "kind": "HTTPRoute", "namespace": from_ns}], "to": [to]}})
    };
    let target = |w: &World| {
        let t = w.table();
        match t.resolve(false, "h", &get("/")) {
            Some(Route::Gateway(r)) => r.backends[0].target.clone().map(|t| format!("{t:?}")),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(
        reason(parent(&w.analyze(), "r"), "ResolvedRefs"),
        (false, "RefNotPermitted")
    );
    assert!(target(&w).is_err());
    for (bad, why) in [
        (grant(Some("y"), "d"), "other name"),
        (grant(None, "e"), "other namespace"),
    ] {
        w.grants = vec![bad];
        assert_eq!(
            reason(parent(&w.analyze(), "r"), "ResolvedRefs"),
            (false, "RefNotPermitted"),
            "{why}"
        );
    }
    w.grants = vec![grant(Some("x"), "d")];
    assert_eq!(
        reason(parent(&w.analyze(), "r"), "ResolvedRefs"),
        (true, "ResolvedRefs")
    );
    assert!(target(&w).is_ok_and(|t| t.contains("other/x:80")));
}

#[test]
fn other_controllers_gateways_get_no_status_or_routes() {
    let mine = gateway(
        "d",
        "mine",
        "kubemu",
        json!([http("web", Some("mine.test"))]),
    );
    let theirs = gateway(
        "d",
        "theirs",
        "envoy",
        json!([http("web", Some("theirs.test"))]),
    );
    let r = route(
        "d",
        "both",
        "2026-01-02T00:00:00Z",
        json!({
        "parentRefs": [{"name": "theirs"}, {"name": "mine"}],
        "rules": [{"backendRefs": [backend("a")]}]}),
    );
    let only = route(
        "d",
        "only-theirs",
        "2026-01-02T00:00:00Z",
        json!({
        "parentRefs": [{"name": "theirs"}], "rules": [{"backendRefs": [backend("a")]}]}),
    );
    let w = World::new(vec![mine, theirs], vec![r, only]);
    let a = w.analyze();
    assert_eq!(a.classes.keys().collect::<Vec<_>>(), ["kubemu"]);
    assert_eq!(
        a.gateways.keys().map(|k| k.1.as_str()).collect::<Vec<_>>(),
        ["mine"]
    );
    let parents = &a.http_routes[&("d".to_owned(), "both".to_owned())];
    assert_eq!(parents.len(), 1);
    assert_eq!(parents[0].parent_ref["name"], "mine");
    assert!(
        !a.http_routes
            .contains_key(&("d".to_owned(), "only-theirs".to_owned()))
    );
    let t = w.table();
    assert_eq!(to(&t, "theirs.test", &get("/")), "none");
    assert_eq!(to(&t, "mine.test", &get("/")), "d/both/0");
}

#[test]
fn route_status_reasons() {
    let g = gateway("d", "gw", "kubemu", json!([http("web", None)]));
    let ok = json!([{"backendRefs": [backend("a")]}]);
    let regex = json!({"matches": [{"path": {"type": "RegularExpression", "value": "/.*"}}], "backendRefs": [backend("a")]});
    let mirror = json!({"filters": [{"type": "RequestMirror", "requestMirror": {"backendRef": backend("b")}}], "backendRefs": [backend("a")]});
    let w = World::new(
        vec![g],
        vec![
            route(
                "e",
                "foreign",
                "2026-01-02T00:00:00Z",
                json!({"parentRefs": [{"name": "gw", "namespace": "d"}], "rules": ok}),
            ),
            route(
                "d",
                "section",
                "2026-01-02T00:00:00Z",
                json!({"parentRefs": [{"name": "gw", "sectionName": "nope"}], "rules": ok}),
            ),
            route(
                "d",
                "all-bad",
                "2026-01-02T00:00:00Z",
                json!({"parentRefs": [{"name": "gw"}], "rules": [regex]}),
            ),
            route(
                "d",
                "some-bad",
                "2026-01-02T00:00:00Z",
                json!({"parentRefs": [{"name": "gw"}], "rules": [mirror, {"backendRefs": [backend("a")]}]}),
            ),
            route(
                "d",
                "missing",
                "2026-01-02T00:00:00Z",
                json!({"parentRefs": [{"name": "gw"}], "rules": [{"backendRefs": [backend("nope")]}]}),
            ),
            route(
                "d",
                "kind",
                "2026-01-02T00:00:00Z",
                json!({"parentRefs": [{"name": "gw"}], "rules": [{"backendRefs": [{"group": "example.com", "kind": "Bucket", "name": "a"}]}]}),
            ),
        ],
    );
    let a = w.analyze();
    let foreign = &a.http_routes[&("e".to_owned(), "foreign".to_owned())][0].conditions;
    assert_eq!(
        reason(foreign, "Accepted"),
        (false, "NotAllowedByListeners")
    );
    assert_eq!(
        reason(parent(&a, "section"), "Accepted"),
        (false, "NoMatchingParent")
    );
    assert_eq!(
        reason(parent(&a, "all-bad"), "Accepted"),
        (false, "UnsupportedValue")
    );
    assert_eq!(
        reason(parent(&a, "some-bad"), "Accepted"),
        (true, "Accepted")
    );
    assert_eq!(
        reason(parent(&a, "some-bad"), "PartiallyInvalid"),
        (true, "UnsupportedValue")
    );
    assert_eq!(
        reason(parent(&a, "missing"), "ResolvedRefs"),
        (false, "BackendNotFound")
    );
    assert_eq!(
        reason(parent(&a, "kind"), "ResolvedRefs"),
        (false, "InvalidKind")
    );
    // Attached: the routes the listener allows, whatever their rules.
    let gs = &a.gateways[&("d".to_owned(), "gw".to_owned())];
    assert_eq!(gs.listeners[0].attached_routes, 4);
    // some-bad serves its second rule only.
    let t = w.table();
    let rules: Vec<&str> = t.gateway.http[""]
        .iter()
        .map(|r| r.route.as_str())
        .collect();
    assert!(
        rules.contains(&"d/some-bad/1") && !rules.contains(&"d/some-bad/0"),
        "{rules:?}"
    );
}

#[test]
fn listener_and_gateway_conditions() {
    let g = gateway(
        "d",
        "gw",
        "kubemu",
        json!([
            http("a", Some("x.test")),
            {"name": "dup", "port": 80, "protocol": "HTTP", "hostname": "x.test"},
            {"name": "tcp", "port": 9000, "protocol": "TCP"},
            {"name": "mixed", "port": 443, "protocol": "HTTPS", "tls": {"certificateRefs": [{"name": "cert"}]}},
            {"name": "mixed-http", "port": 443, "protocol": "HTTP", "hostname": "y.test"},
            {"name": "tls", "port": 8443, "protocol": "HTTPS", "hostname": "s.test", "tls": {"certificateRefs": [{"name": "cert"}]}},
            {"name": "far", "port": 8444, "protocol": "HTTPS", "tls": {"certificateRefs": [{"name": "cert", "namespace": "other"}]}},
            {"name": "kinds", "port": 8080, "protocol": "HTTP", "allowedRoutes": {"kinds": [{"kind": "GRPCRoute"}]}},
        ]),
    );
    let mut w = World::new(vec![g], Vec::new());
    w.secrets = vec![secret("d", "cert"), secret("other", "cert")];
    let a = w.analyze();
    let gs = &a.gateways[&("d".to_owned(), "gw".to_owned())];
    let l = |n: &str| {
        &gs.listeners
            .iter()
            .find(|l| l.name == n)
            .expect("listener")
            .conditions
    };
    assert_eq!(reason(l("a"), "Conflicted"), (true, "HostnameConflict"));
    assert_eq!(reason(l("dup"), "Conflicted"), (true, "HostnameConflict"));
    assert_eq!(reason(l("tcp"), "Accepted"), (false, "UnsupportedProtocol"));
    assert_eq!(reason(l("mixed"), "Conflicted"), (true, "ProtocolConflict"));
    assert_eq!(reason(l("tls"), "Programmed"), (true, "Programmed"));
    assert_eq!(reason(l("far"), "ResolvedRefs"), (false, "RefNotPermitted"));
    assert_eq!(
        reason(l("kinds"), "ResolvedRefs"),
        (false, "InvalidRouteKinds")
    );
    assert_eq!(
        reason(&gs.conditions, "Accepted"),
        (true, "ListenersNotValid")
    );
    assert_eq!(reason(&gs.conditions, "Programmed"), (true, "Programmed"));
    let t = w.table();
    assert_eq!(
        t.gateway.certificates.keys().collect::<Vec<_>>(),
        ["s.test"]
    );
    assert_eq!(
        t.certificate(Some("s.test")).map(|c| c.secret.as_str()),
        Some("d/cert")
    );

    let none = analyze(&w.objects(), None);
    let gs = &none.gateways[&("d".to_owned(), "gw".to_owned())];
    assert_eq!(
        reason(&gs.conditions, "Programmed"),
        (false, "AddressNotAssigned")
    );
}

#[test]
fn listeners_select_route_namespaces() {
    let g = gateway(
        "d",
        "gw",
        "kubemu",
        json!([{"name": "web", "port": 80, "protocol": "HTTP",
        "allowedRoutes": {"namespaces": {"from": "Selector", "selector": {"matchLabels": {"team": "a"}}}}}]),
    );
    let r = |ns: &str| {
        route(
            ns,
            "r",
            "2026-01-02T00:00:00Z",
            json!({"parentRefs": [{"name": "gw", "namespace": "d"}], "rules": [{"backendRefs": [backend("a")]}]}),
        )
    };
    let mut w = World::new(vec![g], vec![r("in"), r("out"), r("d")]);
    w.namespaces = vec![
        json!({"metadata": {"name": "in", "labels": {"team": "a"}}}),
        json!({"metadata": {"name": "out", "labels": {"team": "b"}}}),
        json!({"metadata": {"name": "d"}}),
    ];
    let a = w.analyze();
    let acc = |ns: &str| {
        reason(
            &a.http_routes[&(ns.to_owned(), "r".to_owned())][0].conditions,
            "Accepted",
        )
    };
    assert_eq!(acc("in"), (true, "Accepted"));
    assert_eq!(acc("out"), (false, "NotAllowedByListeners"));
    // Selector replaces Same: the Gateway's own namespace needs the label too.
    assert_eq!(acc("d"), (false, "NotAllowedByListeners"));
}

#[derive(Debug)]
struct Counter(std::sync::atomic::AtomicU64);

impl Rng for Counter {
    fn next_u64(&self) -> u64 {
        // Spreads evenly over `below`'s range.
        self.0
            .fetch_add(u64::MAX / 100 + 1, std::sync::atomic::Ordering::Relaxed)
    }
}

#[test]
fn weights_split_requests_and_zero_weights_get_none() {
    let b = |w| WeightedBackend {
        weight: w,
        target: Err(String::new()),
    };
    let rule = |ws: &[u32]| Rule {
        listener: String::new(),
        listener_port: 80,
        route: String::new(),
        matches: Match {
            path: PathMatch::Prefix("/".into()),
            method: None,
            headers: Vec::new(),
            query: Vec::new(),
        },
        filters: Vec::new(),
        backends: ws.iter().map(|&w| b(w)).collect(),
    };
    let rng = Counter(0.into());
    let r = rule(&[0, 1, 3]);
    let mut n = [0; 3];
    for _ in 0..100 {
        let p = r.pick(&rng).expect("weights");
        n[r.backends
            .iter()
            .position(|x| std::ptr::eq(x, p))
            .expect("one of them")] += 1;
    }
    assert_eq!(n[0], 0);
    assert!(
        (20..=30).contains(&n[1]) && (70..=80).contains(&n[2]),
        "{n:?}"
    );
    assert!(rule(&[0, 0]).pick(&rng).is_none());
    assert!(rule(&[]).pick(&rng).is_none());
}

#[test]
fn redirects_derive_scheme_host_and_port_as_upstream_specifies() {
    let listener = json!([{"name": "web", "port": 8080, "protocol": "HTTP"}]);
    let redirect = |path: &str, r: Value| {
        json!({"matches": [{"path": {"type": "PathPrefix", "value": path}}],
               "filters": [{"type": "RequestRedirect", "requestRedirect": r}]})
    };
    let w = World::new(
        vec![gateway("d", "gw", "kubemu", listener)],
        vec![route(
            "d",
            "r",
            "2026-01-01T00:00:00Z",
            json!({"parentRefs": [{"name": "gw"}], "rules": [
                redirect("/same", json!({})),
                redirect("/https", json!({"scheme": "https", "statusCode": 301})),
                redirect("/http", json!({"scheme": "http", "hostname": "b.test"})),
                redirect("/port", json!({"port": 9443, "scheme": "https"})),
                redirect("/old", json!({"path": {"type": "ReplacePrefixMatch", "replacePrefixMatch": "/new"}})),
                redirect("/full", json!({"path": {"type": "ReplaceFullPath", "replaceFullPath": "/x"}})),
            ]}),
        )],
    );
    let t = w.table();
    let location = |path: &str, query: &str| {
        let req = Request { query, ..get(path) };
        match t.resolve(false, "a.test", &req) {
            Some(Route::Gateway(r)) => r.redirect(false, "a.test", path, query),
            other => panic!("{path}: {other:?}"),
        }
    };
    // No scheme: the listener's port, even though it is not bound.
    assert_eq!(
        location("/same/p", "q=1"),
        Some((302, "http://a.test:8080/same/p?q=1".into()))
    );
    // A scheme alone: its well-known port, left out.
    assert_eq!(
        location("/https", ""),
        Some((301, "https://a.test/https".into()))
    );
    assert_eq!(
        location("/http/x", ""),
        Some((302, "http://b.test/http/x".into()))
    );
    assert_eq!(
        location("/port", ""),
        Some((302, "https://a.test:9443/port".into()))
    );
    assert_eq!(
        location("/old/a/b", ""),
        Some((302, "http://a.test:8080/new/a/b".into()))
    );
    assert_eq!(
        location("/full/a", ""),
        Some((302, "http://a.test:8080/x".into()))
    );
}

#[test]
fn replace_prefix_match_follows_upstreams_table() {
    let rule = |prefix: &str, with: &str| Rule {
        listener: String::new(),
        listener_port: 80,
        route: String::new(),
        matches: Match {
            path: PathMatch::Prefix(prefix.into()),
            method: None,
            headers: Vec::new(),
            query: Vec::new(),
        },
        filters: vec![Filter::Rewrite {
            hostname: Some("h".into()),
            path: Some(PathRewrite::Prefix(with.into())),
        }],
        backends: Vec::new(),
    };
    // HTTPPathModifier's table (prefixes are stored without a trailing
    // slash, as compile_match leaves them).
    for (path, prefix, with, want) in [
        ("/foo/bar", "/foo", "/xyz", "/xyz/bar"),
        ("/foo/bar", "/foo", "/xyz/", "/xyz/bar"),
        ("/foo", "/foo", "/xyz", "/xyz"),
        ("/foo/", "/foo", "/xyz", "/xyz/"),
        ("/foo/bar", "/foo", "", "/bar"),
        ("/foo/", "/foo", "", "/"),
        ("/foo", "/foo", "", "/"),
        ("/foo/", "/foo", "/", "/"),
        ("/foo", "/foo", "/", "/"),
        ("/a/b", "/", "/x", "/x/a/b"),
    ] {
        assert_eq!(
            rule(prefix, with).rewrite(path),
            (Some("h"), Some(want.to_owned())),
            "{path} {prefix} {with}"
        );
    }
}
