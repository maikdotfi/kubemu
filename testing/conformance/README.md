# conformance

Upstream e2e conformance runs with a maintained skip list. The pass rate is tracked, not targeted. See README §10.

## [sig-auth] (M5's exit criterion, ADR 0036)

`mise run conformance-auth` (`scripts/conformance.sh auth`, CI's privileged job) runs the `[sig-auth] [Conformance]` tests of upstream `e2e.test` v1.37.3 against `kubemu up --executor real`. Every test not in [`sig-auth.skip`](sig-auth.skip) must pass; each skip names its issue.

| Date | Tests | Pass | Skipped | Why skipped |
|---|---|---|---|---|
| 2026-12-06 | 27 | 9 | 18 | `certificates.k8s.io` is not served: CSRs, PodCertificateRequests, ClusterTrustBundles and their projections (#36) |

Passing: ServiceAccounts (lifecycle, update, token mount and opt-out, projected tokens, TokenRequest with TokenReview, `kube-root-ca.crt`, OIDC issuer discovery) and SubjectReview.

## [sig-network] Netpol (M5's NetworkPolicy exit criterion, ADR 0037)

`mise run conformance-netpol` (`scripts/conformance.sh netpol`) runs the `[sig-network] Netpol` tests of upstream `e2e.test` v1.37.3 against `kubemu up --executor real`. Every test not in [`netpol.skip`](netpol.skip) must pass; each skip names its issue. Not in CI yet: it does not pass (below).

51 tests at v1.37.3; 6 are skipped because UDP and SCTP Service ports are not proxied and every probe goes through a ClusterIP (#43).

Failing as of 2026-12-07: every test that expects a Service connection denied. kubemu accepts the connection and stalls it (ADR 0037 B1), and upstream's probe (`agnhost connect`) counts the handshake as connectivity; also a pod's connection to its own Service is always allowed in kubemu, denied by its ingress policy upstream. ADR 0037's proposed amendment of 2026-12-07 fixes both.
