# 0025: Server-side apply: a port of structured-merge-diff in a new core crate, schemas through a lookup, managed fields in the write path

- Status: Accepted (signed off by the project owner, 2026-12-03)
- Date: 2026-12-03

## Context

PLAN.md §12.3, step 1, and M3's exit criteria (§12). Today kubemu writes no `managedFields` and answers `application/apply-patch+yaml` with 415 (§12.1), so Helm 4, which applies server-side by default, needs `--server-side=false`, and `kubectl apply --server-side` fails. cert-manager's chart and controllers, and CloudNativePG's operator, apply server-side too (steps 4 and 5).

Upstream's behaviour lives in two places, both pinned by ADR 0007:

- **`sigs.k8s.io/structured-merge-diff/v6` (v6.4.2, as the oracle's `go.mod` resolves it).** Typed values over a schema (`schema.Schema`: maps with fields and `elementRelationship` `atomic`/`separable`/`associative`, lists with `associative` keys or `atomic`, scalars, `untyped` for `x-kubernetes-preserve-unknown-fields`); `fieldpath` (path elements: field, key, value, index; sets and their `fieldsV1` JSON encoding, whose order clients see); `merge.Updater` (`Apply` with conflicts and `force`, `Update` taking ownership of what changed, removal of fields a manager stopped applying, `ConflictError`'s messages).
- **`k8s.io/apimachinery/pkg/util/managedfields` and `apiserver`'s handlers.** The field manager stack wrapped around every write: `managedFieldsUpdater`, `stripMeta`, `buildManagerInfo` (manager from `fieldManager`, else the user agent's prefix before `/`), `capManagers` (at most 10 `Update` entries, the oldest merged into `ancient-changes`), `skipNonApplied`, `lastAppliedManager` and `lastAppliedUpdater` (kubectl's client-side to server-side migration through `last-applied-configuration`), `versionCheck`; per-strategy reset fields (`status` reset by the main resource and everything else by `/status`); the `/scale` subresource's `ReplicasPathMappings`; and the PATCH handler's apply path (required `fieldManager`, `force` only for apply, apply creating a missing object, YAML bodies).

Constraints:

1. **Determinism (ADR 0001).** The port is core code: no `HashMap` where order leaks (fieldsV1 encoding is ordered), times from `Env`'s wall clock (`managedFields[].time`, RFC 3339 seconds as upstream).
2. **Schemas from one source (ADR 0012).** `kubemu-api-types` already carries list types, map keys, map types and `x-kubernetes-preserve-unknown-fields` in its static arena. Step 2 (CRDs, ADR 0026, in progress in parallel) adds schemas at runtime, and owns them. So SSA must read schemas through a lookup, never the static arena directly.
3. **The write path (ADR 0011)** is synchronous: `create_value` and `update_value` in `kubemu-api/src/write.rs` are the shared tails of create, update, patch, `/status` and `/scale`. `HttpRequest` has no user agent today.
4. **Clients.** kubectl and Helm 4 send apply bodies as JSON under `application/apply-patch+yaml`; only hand-written requests send real YAML. Neither sends `application/apply-patch+cbor` (CBOR clients are alpha and off). There is no YAML crate in the workspace.
5. **Cost.** Managed fields are written on every create, update and patch, including every controller and kubelet status write, so they cost CPU and store memory against the §4.4 budgets.

## Options

Where the merge logic lives:

- a. **A new core crate `kubemu-ssa`, a line-by-line port of structured-merge-diff v6** (typed values, `fieldpath`, `merge.Updater`, conflicts), with the `managedfields` stack and the apply handler in `kubemu-api`, which owns the write path. Mirrors upstream's split, so the oracle can test each half, and the crate has no dependency on the API server. Recommended.
- b. **Everything inside `kubemu-api`.** Fewer crates, but the merge code is the hardest part to fuzz in isolation, and step 2's CRD schemas would reach it through the API server's internals.
- c. **Extend `kubemu-patch`'s strategic merge patch** to track ownership. SMP and SSA disagree on list and map semantics (SMP's `patchMergeKey` vs SSA's `listMapKeys`, `$retainKeys`, directives), so this ends up being a second merge engine in a crate built for the first.

How the port reads schemas:

- i. **A lookup function, with `kubemu-ssa` owning its schema model.** `kubemu-ssa` defines upstream's model (`TypeRef` to a named `Atom`: `Map`, `List`, `Scalar`, `Untyped`) behind a trait, `Schemas`, that resolves a type name to an atom. `kubemu-api` passes a lookup `(group, version, kind) -> Option<TypeRef>` per request; its built-in implementation adapts the `kubemu-api-types` arena lazily (each arena node is a type name, so nothing is converted up front), and step 2 adds CRD structural schemas behind the same lookup without touching `kubemu-ssa`. Recommended.
- ii. **Convert every schema to upstream's model at startup**, as upstream does (`managedfields.NewTypeConverter`). Simpler code in the port, but it costs startup time and memory for ~600 definitions per process, and CRDs would need a mutable converter shared across requests.
- iii. **Navigate `kubemu_api_types::Schema` directly.** Least code now, but ties the port to the static arena, which is exactly what step 2 must avoid.

YAML bodies:

- A. **JSON first, then a pure-Rust YAML parser** (`saphyr`, maintained, no `unsafe-libyaml`) converted to `serde_json::Value` with `sigs.k8s.io/yaml`'s rules (YAML 1.1 booleans such as `yes`, integers kept as integers), for requests that aren't JSON. One new dependency, used only by the apply handler. Recommended.
- B. **JSON only**, 415 for real YAML. No new dependency, and enough for kubectl and Helm, but a `curl --data-binary @x.yaml` apply, which upstream accepts, fails.

## Decision

**Options a, i and A.**

- **`kubemu-ssa` (core crate).** A port of structured-merge-diff v6.4.2: `value` (views over `serde_json::Value`, upstream's comparison and ordering), `fieldpath` (`PathElement`, `Set`, `ManagedFields`, `fieldsV1` encode and decode with upstream's byte order), `typed` (validation against the schema with upstream's error messages, `ToFieldSet`, `Compare`, `Merge`, `RemoveItems`, `ExtractItems`), `merge` (`Updater::apply` and `Updater::update` with conflicts and `force`), and `schema` (the model and the `Schemas` trait). It depends on `serde_json` only. Deduced types (`untyped`) cover `x-kubernetes-preserve-unknown-fields` and `Any` nodes.
- **`kubemu-api`'s field manager.** A `managed` module ports the `managedfields` stack in upstream's order, and the write path runs it in `create_value` and `update_value`, after admission and before validation, as upstream's handlers do. Manager names: `fieldManager` (validated as upstream: at most 128 characters, printable), else the prefix of the `User-Agent` before `/`; `HttpRequest` gains `user_agent`, which the shell fills from the header. Built-in controllers send upstream's user agents (`kube-controller-manager`, `kube-scheduler`, `kubelet`), so their entries carry the managers a real cluster shows. Reset fields per kind (for the main resource and `/status`) are ported for the served kinds; `/scale` maps `spec.replicas` ownership both ways.
- **Apply.** PATCH with `application/apply-patch+yaml`: `fieldManager` required, `force` only for apply (upstream's 422s), body decoded through `decode_object` (so `fieldValidation`, defaulting and Secret `stringData` behave as for other writes), `apiVersion` and `kind` required in the body, apply to a missing object goes through `create_value` (with `generateName` refused as upstream), conflicts are 409 with `FieldManagerConflict` causes and upstream's message. `application/apply-patch+cbor` stays 415. The 415 for YAML is removed.
- **Schema lookup.** `Api` holds a schema lookup used by apply and by the field manager on every write, implemented for built-ins over the arena. Step 2 registers CRD schemas behind it; whichever of steps 1 and 2 lands second wires custom resources through it (as agreed in the M3 plan).
- **`dryRun=All` on every write.** Already honoured by create, update, patch, delete and `pods/binding`; audited and completed for the remaining writes (apply, apply-create, `/scale`, `serviceaccounts/token`, deletecollection, create-on-update) with tests, so nothing is stored, allocated or emitted, and the response matches what a real write would return (`managedFields` included).
- **Testing.** An `ssa` op in `oracle-go` runs a sequence of `apply` and `update` operations (managers, subresource, `force`) through `managedfields.NewDefaultFieldManager` with a type converter built from the served OpenAPI v3 documents, and the fuzzer diffs the object, its `managedFields` (times zeroed) and conflicts against kubemu's, over generated objects of several kinds (Deployment, Service, ConfigMap, Pod, StatefulSet) and random manager sequences; it runs in `mise run fuzz` and so in CI. DST gains an apply client that applies overlapping configurations to shared objects as several managers (with and without `force`) alongside the existing update clients, with invariants: re-applying the same configuration is a no-op (no new resourceVersion), each `fieldsV1` decodes and names only fields the object has, `force` leaves its manager owning every field it applied, and a conflict names a field another manager owns with a different value. The smoke test covers `kubectl apply --server-side` (conflict, `--force-conflicts`), `kubectl diff` and client-side to server-side migration; `kind-diff.sh` gains an apply sequence; `reference-app-check.sh` and the quickstart drop `--server-side=false`.

## Consequences

- Helm 4 with its defaults, `kubectl apply --server-side`, `kubectl diff`, `apply --dry-run=server` and controller-runtime's `Apply` work, and every object shows upstream-shaped `managedFields`. Step 2 adds CRD schemas behind the lookup, without changes to `kubemu-ssa`.
- Every write now runs a typed comparison and stores `managedFields`: more CPU per write and more memory per object. The per-merge benchmarks measure it; if budgets break, the first lever is caching the typed conversion of the old object per resourceVersion, not skipping managed fields.
- One new dependency (`saphyr`) in a core crate, used only for non-JSON apply bodies. YAML edge cases that differ between `saphyr` and Go's `yaml.v2` (anchors with merge keys, unusual scalars) are possible; the `ssa` op covers JSON bodies only.
- Not in scope, listed in PLAN.md §12.1 when step 1 lands: CBOR apply bodies; managed fields' version conversion across API versions (every served kind has one version, so `versionCheck` only refuses mismatches); apply for custom resources until both steps 1 and 2 have landed.
