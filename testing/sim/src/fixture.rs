//! A fresh in-process cluster per test (issue #9): one seeded [`SimEnv`],
//! one [`Api`] with a single cluster, and `kubemu up`'s controllers and
//! scheduler in a [`Manager`]. Requests go through [`Api::handle`], the
//! request path the HTTP server wraps, and controllers run only when the
//! test steps them, so a test sees every intermediate state it asks for.
//! No sockets, threads or real clock: creating one costs well under a
//! millisecond of setup plus the bootstrap settle (testing/README.md).
//!
//! ```
//! use kubemu_sim::fixture::Cluster;
//! let mut c = Cluster::new(7);
//! let ns = c.get("/api/v1/namespaces/default");
//! assert_eq!(ns["status"]["phase"], "Active");
//! ```

use std::time::Duration;

use kubemu_api::{Api, HttpRequest};
use kubemu_controllers::{Manager, Round};
use kubemu_env_sim::SimEnv;
use serde_json::Value;

/// The cluster's name inside the fixture's [`Api`].
pub const CLUSTER: &str = "c";

#[derive(Debug)]
pub struct Cluster {
    pub sim: SimEnv,
    pub api: Api,
    pub m: Manager,
}

impl Cluster {
    /// A cluster on `SimEnv::new(seed)`, with its bootstrap objects
    /// (namespaces, the node, ServiceAccounts) already settled.
    pub fn new(seed: u64) -> Self {
        let sim = SimEnv::new(seed);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster(CLUSTER);
        let net = *api.network(CLUSTER).expect("cluster exists");
        let mut cs = kubemu_controllers::standard(&sim.env, CLUSTER, net, "/kubemu-sim/volumes/c");
        cs.push(Box::new(kubemu_scheduler::Scheduler::new(sim.env.clone())));
        let mut c = Self {
            sim,
            api,
            m: Manager::new(cs),
        };
        c.settle(&mut |_| {});
        c
    }

    /// One request through [`Api::handle`]: its status and JSON body
    /// (`Null` when the body is not JSON).
    pub fn req(&mut self, method: &str, path: &str, body: Option<&Value>) -> (u16, Value) {
        let mut r = HttpRequest::new(method, path);
        if let Some(b) = body {
            r = r.json(b);
        }
        let resp = self.api.handle(CLUSTER, &r).response();
        (resp.status, resp.value().unwrap_or(Value::Null))
    }

    pub fn get(&mut self, path: &str) -> Value {
        let (s, v) = self.req("GET", path, None);
        assert_eq!(s, 200, "GET {path}: {v}");
        v
    }

    pub fn items(&mut self, path: &str) -> Vec<Value> {
        self.get(path)["items"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    /// One round of every controller, without moving the clock.
    pub fn step(&mut self) -> Round {
        self.m.step(&mut self.api, CLUSTER)
    }

    /// One round of every controller, then `check`; when the round did
    /// nothing, the clock jumps to the next requeue. Whether anything is
    /// left to do: a requeue within 10 minutes (the kubelet always has
    /// one, to refresh projected tokens every ~48 min, ADR 0020).
    pub fn round(&mut self, check: &mut dyn FnMut(&mut Self)) -> bool {
        let r = self.step();
        check(self);
        if r.succeeded > 0 {
            return true;
        }
        let now = self.sim.env.clock.now().0;
        match r.next_wake.filter(|w| w.0 <= now + 600_000_000_000) {
            Some(w) => {
                self.sim
                    .clock
                    .advance(Duration::from_nanos(w.0.saturating_sub(now).max(1)));
                true
            }
            None => false,
        }
    }

    /// Rounds (each followed by `check`) until nothing is left to do.
    pub fn settle(&mut self, check: &mut dyn FnMut(&mut Self)) {
        for _ in 0..2000 {
            if !self.round(check) {
                return;
            }
        }
        panic!("controllers did not settle");
    }
}
