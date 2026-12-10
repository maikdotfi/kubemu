# conformance

Upstream e2e conformance runs with a maintained skip list. The pass rate is tracked, not targeted. See PLAN.md §10. [`COMPAT.md`](../../COMPAT.md#conformance-and-coverage) has the current numbers; the tables below are dated milestones.

## [sig-auth] (M5's exit criterion, ADR 0036)

`mise run conformance-auth` (`scripts/conformance.sh auth`, CI's privileged job) runs the `[sig-auth] [Conformance]` tests of upstream `e2e.test` v1.37.3 against `kubemu up --executor real`. Every test not in [`sig-auth.skip`](sig-auth.skip) must pass; each skip names its issue.

| Date | Tests | Pass | Skipped | Why skipped |
|---|---|---|---|---|
| 2026-12-06 | 27 | 9 | 18 | `certificates.k8s.io` is not served: CSRs, PodCertificateRequests, ClusterTrustBundles and their projections (#36) |

Passing: ServiceAccounts (lifecycle, update, token mount and opt-out, projected tokens, TokenRequest with TokenReview, `kube-root-ca.crt`, OIDC issuer discovery) and SubjectReview.

## [sig-network] Netpol (M5's NetworkPolicy exit criterion, ADR 0037)

`mise run conformance-netpol` (`scripts/conformance.sh netpol`, CI's privileged job, about 10 minutes) runs the `[sig-network] Netpol` tests of upstream `e2e.test` v1.37.3 against `kubemu up --executor real`. Every test not in [`netpol.skip`](netpol.skip) must pass; each skip names its issue.

| Date | Tests | Pass | Skipped | Why skipped |
|---|---|---|---|---|
| 2026-12-07 | 51 | 44 | 7 | They need UDP or SCTP Service ports, which are not proxied, and every probe goes through a ClusterIP (#43) |

Passing needed ADR 0037's amendment of 2026-12-07: a pod's Service connection is decided on its SYN, so a denied one times out at connect (upstream's probe, `agnhost connect`, counts a handshake as connectivity), and a pod reaching itself through its Service follows its own policies.
