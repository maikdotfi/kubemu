# cel-core 0.5.1

Source: ponix-dev/cel-core, commit `77277ec6a336646d946ee549a5012116378b82e4`, crates.io package `cel-core` 0.5.1. The upstream MIT and Apache licenses accompany this copy.

ADR 0026 covers the local changes. Evaluation accepts an observer shared by child activations and polls for exhaustion during comprehensions. List values can carry collection operations supplied by the schema bindings. Presence tests propagate receiver errors, and all/exists evaluate the accumulator first, matching the cel-go macro expansion. The CRD oracle exercises these behaviors against the pinned apiextensions-apiserver. The checker resolves a declared dotted variable (`authorizer.requestResource`) even when its leftmost identifier is a root-scope variable, as cel-go does; only comprehension and bind variables shadow it.
