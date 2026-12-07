# 0037: NetworkPolicy: served and enforced, decided in the core per new connection, kind's model (nfqueue) in the shell

- Status: Accepted (signed off by the project owner, 2026-12-06)
- Date: 2026-12-06
- Amended: 2026-12-06 (signed off by the project owner): a pod's egress to the node is checked like egress to any other address, as kind's enforcer does; only connections the node opens are always allowed.
- Amended: 2026-12-07 (**Proposed, awaiting sign-off**): Service connections from pods are decided on their first packet, so a denied one times out at connect as on kind, instead of stalling after it (B1); a pod's connection to itself through a Service is decided like any other. Found by the E1 job: upstream's probes connect to Service ClusterIPs and count a completed handshake as connectivity, and expect a pod's own ingress policy to apply to its hairpin connection.

## Context

M5 (README §12) is T3. RBAC is done (ADR 0036); README §5 lists NetworkPolicy next. Today `networking.k8s.io/v1` `networkpolicies` is not served, so `helm install` of any chart that ships a NetworkPolicy (many Bitnami charts and operators do, often on by default) fails with "no matches for kind", and a suite cannot test that its policies let the app work or keep traffic out. Principle 1.6 asks for fidelity that is opt-out: a chart whose egress policy forgets DNS must fail on kubemu as on kind, not pass.

The reference point is kind. Since v0.24, kind enforces NetworkPolicy with kube-network-policies (`sigs.k8s.io/kube-network-policies`): nftables sends the first packet of each new connection of a pod that some policy selects to NFQUEUE, a userspace evaluator decides from pods, namespaces and policies, conntrack remembers the verdict, and established connections are not re-evaluated when policies change (its default, non-strict mode). The NetworkPolicy docs leave several points to the implementation; where they do, kubemu does what kind does.

Upstream semantics users observe (docs, v1.37):
- A pod is isolated for ingress (egress) when some policy selects it with `Ingress` (`Egress`) in `policyTypes` (defaulted: `Ingress` always, `Egress` when egress rules exist). An isolated pod allows only what the union of its policies' rules allows. A connection needs both the source's egress and the destination's ingress.
- Peers: `podSelector` (policy's namespace), `namespaceSelector`, both (pods in those namespaces), `ipBlock` with `except`. Ports: number, named port (resolved on the destination pod's containers), `endPort`, protocol TCP/UDP/SCTP.
- Traffic to and from the pod's node is always allowed. A pod cannot block itself.
- "A default deny-all egress policy also blocks DNS traffic", since cluster DNS runs in pods.
- Pods must be isolated from their first instant.
- What happens to existing connections when policies change is implementation-defined.

What exists in kubemu (ADR 0003, 0032, 0034):
- Each cluster has a netns with the bridge `kmu0` and the gateway address (the "node"). Pod veths attach to the bridge, so pod-to-pod traffic is bridged inside the cluster netns. Traffic leaving the cluster is routed out of the cluster netns through the uplink and masqueraded.
- Service traffic does not cross the kernel as pod-to-pod: the userspace proxy accepts the client's connection on `clusterIP:port` (source is the client pod's IP) and opens a new one to the backend from the cluster netns (source is the node). `proxy::plan` is core logic; the shell copies bytes.
- Cluster DNS answers on `gateway:53` from the cluster netns and sees each query's source. No DNS pod or `kube-dns` Service exists.
- The API server listens for pods on `gateway:6443`; the `kubernetes` Service's endpoint is that address.
- The built-in ingress, probes, webhook calls and port-forward connect to pods from the cluster netns, i.e. from the node.
- nftables messages are encoded by hand over netlink in `kubemu-env-real::netlink` (the egress masquerade).

Constraints: decisions in the synchronous core so DST and fuzzing cover them (ADR 0001); privileged code in `kubemu-env-real` and the shells; no `HashMap`; forks copy the store, so policies come along (ADR 0033).

## Options

**A. Where decisions are made**

1. **One evaluator in the core (`kubemu-net::policy`), asked per new connection: by the Service proxy and DNS in userspace, and by an NFQUEUE reader in the shell for traffic that crosses the kernel.** The evaluator takes the cluster's pods, namespaces and NetworkPolicies (the snapshot the proxy and DNS already get, plus policies and namespaces) and a connection (source IP, destination IP, protocol, port) and returns allow or deny with the policy that decided. This is kube-network-policies' design, so kubemu matches kind's own enforcer, and there is one place that implements the semantics. The kernel rules only say which packets to ask about; they never encode a policy.
2. **Compile policies to nftables rules and sets in the core, apply them in the shell.** No userspace round trip per connection, but the semantics live in a compiler whose output only the kernel runs, outside DST and hard to fuzz against an oracle. Every pod, label or policy change rewrites rules, and named ports and `except` blocks make the compilation large.
3. **Rules inside each pod's netns.** A pod with `CAP_NET_ADMIN` can remove them, and changes must reach every pod.

**B. Service traffic through the userspace proxy**

1. **The proxy picks a backend as today (uniformly among ready endpoints, as kube-proxy), then asks the evaluator about client pod → backend pod:targetPort. Denied: the connection is held without data and closed after the proxy's connect timeout.** On kind, kube-proxy DNATs to a random backend and the policy then drops the SYN, so a client sees a timeout, and only for the denied backends (intermittent failures when some backends allow and some do not). kubemu already accepted the TCP handshake, so the closest it can do is a stall, as the existing `stall` fault. Egress is evaluated against the backend pod, as on kind (after DNAT).
2. **Pick only among allowed backends.** Friendlier, but hides a policy that allows some backends and not others, which fails intermittently on a real cluster.
3. **Not enforced on Services.** Most traffic goes through Services, so policies would mostly do nothing.

**C. DNS**

1. **The DNS server evaluates each query as egress from the querying pod to a virtual pod `kube-system/kube-dns` with labels `k8s-app: kube-dns` on UDP or TCP 53. Denied: no answer (the client times out, as on kind).** The docs' warning holds (default-deny egress breaks DNS), and the usual allow-DNS policies work (`namespaceSelector` on `kubernetes.io/metadata.name: kube-system`, with or without `podSelector` `k8s-app: kube-dns`; or `ports: 53` to any peer). An `ipBlock` that contains the gateway also allows it, since that is the address the pod sends to.
2. **Treat DNS as the node: always allowed.** Allowed by the docs' node rule, but a chart that forgets the DNS allowance passes on kubemu and fails everywhere else. This is the most common NetworkPolicy mistake.

**D. Default and kernel support**

1. **Enforced by default; `kubemu up --network-policy off` (and `networkPolicy: off` in `kubemu.yaml`) turns it off with a WARNING, listed in reports.** If the kernel lacks what the shell needs (nfnetlink_queue, `nft_queue`, conntrack for the bridge path; WSL2's kernel lacks `CONFIG_NFT_QUEUE`), `kubemu up` fails at cluster start naming the missing piece and `--network-policy off`, rather than running unenforced silently. The proxy and DNS checks need no kernel support, but enforcing only part of the traffic would be a silent partial gap, so `off` turns all of it off.
2. **Opt-in.** Against principle 1.6, as for RBAC.

**E. Checks for M5**

1. **Upstream's NetworkPolicy e2e tests** (`[sig-network] Netpol` and `[sig-network] NetworkPolicy` with `[Feature:NetworkPolicy]`, `e2e.test` v1.37.3) in a new privileged CI job (`mise run conformance-netpol`), every test passing except a skip list with an issue per skip, the pass count recorded in `testing/conformance`. They are not conformance tests upstream (NetworkPolicy is not in conformance), but they are what network plugins run to claim support, and they build reachability matrices over TCP, UDP and SCTP with agnhost pods.
2. **Only kubemu's own tests.**

## Decision

**A1, B1, C1, D1, E1.**

### API (core)
- Serve `networking.k8s.io/v1` `networkpolicies` (namespaced, short name `netpol`; vendored per ADR 0012; no status in v1.37). Port the scheme defaulter (`policyTypes`, `protocol: TCP`) and validation (selectors, CIDRs, `except` inside `cidr`, ports and `endPort`, named ports), fuzzed against `k8s.io/kubernetes` with the existing `default` and `validate` ops.

### Evaluator (`kubemu-net::policy`, core)
- `decide(view, conn) -> Verdict { allowed, by }`, where `conn` is source and destination IPv4, protocol and destination port, and `view` holds pods (by IP, from live pods' `podIPs`), namespaces' labels, and policies, built from store objects in `BTreeMap`s.
- Rules as upstream: isolation per direction, union of rules, both sides needed; peers as above; named ports resolved on the destination pod's container ports for the connection's protocol; `endPort` inclusive.
- Endpoints that are not pods: the gateway is the node. Connections the node opens to pods are always allowed (probes, webhook calls, the ingress, the proxy's backend side), as kind accepts what root on the node opens. A pod's connections to the node (the API server on `gateway:6443`, the `kubernetes` Service's endpoint) are egress like any other: an egress policy must allow the gateway by `ipBlock`, as on kind, where default-deny egress also cuts pods off the API server. Any other address is matched by `ipBlock` only. A pod talking to its own IP is always allowed.
  - *Amended (proposed):* the evaluator has no rule for a pod to itself. A pod reaching its own IP goes over its loopback and never reaches the evaluator, so it stays allowed; a pod reaching itself through a Service (hairpin) is decided like any other connection, its own egress and ingress rules applying, as on kind, where upstream's e2e expects it denied when the pod's ingress policy does not allow it.
  - *Amended:* this read "always allowed both ways" until a reading of kube-network-policies (v1.1.3, `pkg/dataplane`) showed it queues a pod's traffic to the host through its INPUT chain and bypasses only root-owned node sockets.
- `by` names the deciding policy or the reason (`not isolated`, `node`, `no rule allows`), for logs and the report.

### Proxy and DNS (core decides, shell acts)
- The Service proxy and NodePort listeners do B1: pick, then decide client → backend. A connection whose source is not a pod (NodePort from the host, the ingress) is from outside the cluster for the backend's ingress rules: matched by `ipBlock` on the source address the proxy sees.
  - *Amended (proposed):* for connections from pods, the pick and the decision happen on the connection's first packet (its SYN), not after the proxy accepts it. The `kubemu-netpol` input chain queues every new connection from the bridge to a local address (the node and the Service IPs), not only to the node. For a Service IP and port, the NFQUEUE reader picks the backend from the route the proxy serves and decides client → backend: denied, the SYN is dropped (the client retransmits, each retransmission picked and decided again, as when kind drops a SYN that kube-proxy DNATed); allowed, it is accepted and the pick is kept under the client's address and port, and the proxy connects to that backend when it accepts the connection. A retransmitted SYN of a connection already allowed keeps its pick. Connections that reach the proxy without a queued pick (from the node, NodePorts from the host, the ingress, `--network-policy off`) are picked and decided at accept as before, the denied ones held and closed. Upstream's e2e probes (`agnhost connect` to the ClusterIP) count a completed handshake as connectivity, so a stall after connect passes for allowed.
- DNS does C1 per query.
- Decisions and their `by` go to the cluster's log, as fault decisions do (ADR 0034).

### Kernel path (shell, `kubemu-env-real` and `kubemu-runtime`)
- In each cluster netns, a table `kubemu-netpol` sends the first packet of each new connection (conntrack state `new`) to NFQUEUE in two places: bridged pod-to-pod traffic on `kmu0`, and routed traffic from a pod out of the cluster netns (egress to `ipBlock`s). Accept and drop verdicts come from the evaluator; conntrack keeps the connection's verdict, so replies and later packets do not go to userspace.
- Only connections where a side is isolated need the queue, but the shell queues all new pod connections and the core answers quickly when neither side is isolated; a set of isolated pod IPs, as kube-network-policies uses, can come later if a bench asks for it.
- Packets entering the bridge from a pod's veth are evaluated with their source as a pod even if it claims the gateway's address, so a pod with `CAP_NET_RAW` cannot pass as the node.
- Which netfilter hook carries bridged traffic is the first spike: the `bridge` family with conntrack (kernel 5.3+) and `queue`, or `br_netfilter` per netns with the `ip` family's forward hook. The ADR fixes the behaviour, not the hook.
- Established connections are not re-evaluated when policies, pods or labels change, as kind's default. Proxied connections likewise.
- Pods are isolated from their first instant: the kubelet records the pod IP before containers start, and the evaluator reads pods from the store at decision time.

### Checks
- **Differential fuzz:** a `netpol` op in `oracle-go` runs kube-network-policies' `PolicyEngine` with its standard NetworkPolicy evaluator and informer pod lookup (v1.1.3, a test-only dependency) over random pods, namespaces, policies and connections; kubemu's `decide` must agree. kubemu's own rules (connections the node opens, a pod to itself, DNS) are not upstream's and have unit tests instead.
- **DST:** simulated clients connect through the proxy and query DNS under random policies; the invariant is that a connection is served exactly when the evaluator over the store at that moment allows it.
  - *Implemented* (`testing/sim`): once the proxy's controller has run, the plan and the verdicts over the objects it handed the dataplane equal those over the store, for a random pod or the node connecting to a random Service backend and querying DNS, under random policies and namespace labels; and verdicts the stored policies make plain (the node, a pod to itself, no isolation, isolation without rules) hold. The shell carrying a verdict out (holding, dropping) is outside DST.
- **Corpus:** cert-manager, CloudNativePG and the reference app pass with their charts' NetworkPolicies enabled where the charts offer them; a default-deny-egress case shows DNS failing until a DNS allowance is added.
- **E1** as above, in CI.
  - *Amended (proposed):* run by `scripts/conformance.sh netpol` (`mise run conformance-netpol`), beside `[sig-auth]`'s run. The UDP and SCTP tests are skipped (#43: UDP and SCTP Service ports are not proxied, and every upstream probe goes through a Service's ClusterIP).

## Consequences

- Charts with NetworkPolicies install, and suites can test them: a policy that blocks the app, or a missing DNS allowance, fails on kubemu as on kind.
- Traffic from the node is always allowed (traffic to it is not), so kubemu's built-in ingress reaches pods whatever their ingress policies say. On kind with ingress-nginx in its own namespace, a policy must allow that namespace. This is the docs' node rule applied to an ingress that runs on the node, as with a `hostNetwork` controller; users who deploy their own ingress controller as pods get it enforced.
- ~~A denied Service connection is a stall after a successful connect, not a connect timeout.~~ *Amended (proposed):* a denied Service connection from a pod times out at connect, as on kind. Connections from outside the cluster through NodePorts are still decided after the connect and stall.
- One more kernel requirement (NFQUEUE) for `--executor real`; hosts without it need `--network-policy off`, said at startup. The evaluator, proxy and DNS decisions run under DST and fuzzing; the kernel path runs in privileged CI and in the project's orbs (`scripts/netpol-check.sh` with `sudo`, ADR 0004), on the bridge family's forward hook with bridge conntrack (the spike's answer; no `br_netfilter`).
- Per new connection, a userspace round trip in the cluster's process. Fine at test scale; the isolated-pods set is the first optimisation if benches show a cost.
- Not in scope: AdminNetworkPolicy and BaselineAdminNetworkPolicy, ICMP and other protocols (undefined upstream; kubemu lets them through), IPv6 (kubemu is IPv4-only), UDP Service ports through the proxy (not proxied yet, #43). Re-evaluating established connections (kube-network-policies' strict mode) can come later.
- Follow-ups: dynamic provisioning gaps, HPA and Gateway API get their own ADRs.
