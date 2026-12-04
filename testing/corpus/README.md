# corpus

Golden installs (kubectl examples, Helm charts, operators). Each case: install, wait for Ready, assert, uninstall cleanly. See README §10.

| Case | What | Checked by |
|---|---|---|
| [`reference-app`](reference-app) | M2's reference app (README §4.4): PostgREST over a Postgres StatefulSet with a PVC, credentials from a Secret, a Service each, an Ingress | `scripts/reference-app-check.sh` (`mise run reference-app`, root) and `kubemu-bench --reference` (`mise run bench-reference`), both in CI's `reference-app` job; continuity across `helm upgrade` of `app.motd`, timed on kubemu and kind, by `scripts/reference-continuity.sh` (`.github/workflows/reference-continuity.yml`) |
| [`cert-manager`](cert-manager) | cert-manager's published chart at `VERSION` (M3, README §12.2 step 4): install with Helm 4's defaults (webhooks, cainjector, startupapicheck), self-signed and CA issuers whose certificates verify, a webhook refusal, uninstall | `scripts/cert-manager-check.sh` (`mise run cert-manager`, root), in CI's `cert-manager` job |
| [`cloudnative-pg`](cloudnative-pg) | CloudNativePG's release manifest at `VERSION` (sha256-pinned; M3, README §12.2 step 5, ADR 0031): the operator with its webhooks and HTTPS probes, a three-instance `Cluster` (Postgres pinned by digest in `cluster.yaml`), a write through `-rw` read on a replica through `-ro`, a switchover, a deleted primary pod, deletion leaving nothing, no operator restarts | `scripts/cloudnative-pg-check.sh` (`mise run cloudnative-pg`, root), in CI's `cloudnative-pg` job |
