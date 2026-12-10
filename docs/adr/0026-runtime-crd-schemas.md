# 0026: Runtime schemas and CEL for custom resources

- Status: Accepted (signed off by the project owner, 2026-12-03)
- Date: 2026-12-03

## Context

M3 step 2 adds resources whose names, versions, structural schemas and validation rules come from CRDs installed in a particular cluster. Today kubemu-api-types looks up built-ins in generated static tables. The concurrent server-side apply work needs to traverse both kinds of schema, including the list keys that determine field ownership.

## Options

1. Keep generated tables for built-ins and compile CRDs into a cluster-owned registry. Give callers a borrowed schema view over either backing store.
2. Copy built-ins into an owned arena per cluster. This simplifies the representation but adds allocations at startup and expands the migration for existing callers.
3. Give custom resources a separate schema API. This leaves the current interface intact but requires two traversal implementations in structured merge and risks different interpretations of list and map semantics.

Both candidate CEL crates have Rust evaluators and extension APIs. The case for cel-core is its typed environment and explicit split between checking a rule, constructing a program and evaluating it against an activation. The cel crate is also viable. Choosing it would require validating its schema type declarations and cost accounting against the same oracle. [cel-core](https://github.com/ponix-dev/cel-core), [cel](https://github.com/cel-rust/cel-rust)

## Decision

Choose option 1 and cel-core. The stored CRD is authoritative. Compile each served version's schema and rules before publishing the registry entry. Resolve by group/version and kind or plural. Within a request, a borrowed node exposes field, item and map-value traversal plus list type, list keys, map type, preserve-unknown-fields, int-or-string and embedded-resource semantics. Keep arena indices private to their backing schema. Discovery, OpenAPI and Table generation use the same served version metadata. Publish replacements together, rebuild on restore and remove entries when CRD cleanup completes. Use ordered iteration for observable output.

Compile rules at CRD admission using types derived from their schema locations. Bind self and, when upstream correlates the old value, oldSelf. Implement Kubernetes library overloads, diagnostics, schema-based static cost estimates and deterministic runtime charging. Surface unsupported rules explicitly. Engine support for interrupting evaluation at the exact Kubernetes cost boundary remains to be verified. Exercise this first with nested comprehensions, a size-dependent library call and aggregate exhaustion across rules. If the engine requires changes beyond a metering hook, return for a revised decision before proceeding.

## Consequences

The registry and compiled rules occupy memory per installed CRD version. A generation swap must keep in-flight schema references valid. Registry updates and snapshot restore need tests for stale routes, discovery documents and compiled programs.

Differential tests against the pinned apiextensions-apiserver cover admission, transition rules, error details and cost boundaries. The end-to-end acceptance check installs cert-manager and CloudNativePG CRDs and compares documented valid and invalid objects against kind. Integrate custom-resource SSA if step 1 has landed by completion and record its actual status in PLAN.md §12.3.

## Amendment — evaluator compatibility (accepted by the project owner, 2026-12-03)

A paired probe ran cel-core 0.5.1 and the pinned apiextensions-apiserver v0.37.3 validator. With an integer set-list containing [1, 2], the oracle accepted the nested comprehension `self.all(x,self.all(y,x+y>0))` at budget 40 and rejected it at 39. Adding a second rule, `'abcdef'.matches('a.*f')`, moved that boundary to 41. The Rust engine evaluated both rules, but its program API has no budget argument or reported cost.

Two discrepancies require work beyond charging. For the set-list above, upstream accepts both `self == [2,1]` and `(self + [2,3]) == [1,2,3]`. cel-core returns false for each. Its built-in equality and addition dispatch directly on concrete values. Also, upstream rejects `!has({'a':{'c':1}}.b.c)` with a missing-key evaluation error, whereas cel-core returns true. The latter difference reproduces with literal data alone and is independent of the schema bindings.

Permit a pinned, locally patched cel-core with narrowly scoped changes to expose a budget hook, support schema-aware collection operations, and propagate receiver errors in presence tests. Keep Kubernetes policy and library code in kubemu. Exercise each evaluator change against the pinned Go oracle and track the patch when upgrading cel-core. An alternative is to wait for equivalent upstream releases. Rewriting validation expressions introduces another translation layer that must preserve nested equality, source diagnostics and cost.
