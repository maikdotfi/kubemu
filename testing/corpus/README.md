# corpus

Golden installs (kubectl examples, Helm charts, operators). Each case: install, wait for Ready, assert, uninstall cleanly. See README §10.

| Case | What | Checked by |
|---|---|---|
| [`reference-app`](reference-app) | M2's reference app (README §4.4): PostgREST over a Postgres StatefulSet with a PVC, credentials from a Secret, a Service each, an Ingress | `scripts/reference-app-check.sh` (`mise run reference-app`, root) and `kubemu-bench --reference` (`mise run bench-reference`), both in CI's `reference-app` job; continuity across `helm upgrade` of `app.motd`, timed on kubemu and kind, by `scripts/reference-continuity.sh` (`.github/workflows/reference-continuity.yml`) |
