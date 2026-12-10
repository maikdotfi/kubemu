# kubemuhelper

Go helpers for tests against kubemu. They drive a running `kubemu up` through the `kubemu` binary: save a snapshot, fork it per test, apply a FaultSchedule, read the faults that fired, and take the fork down (ADR 0033, 0034, 0035). The package depends only on the standard library and never reads kubemu's state directory.

```sh
go get github.com/maikdotfi/kubemu/helpers/kubemuhelper@v0.1.0
```

```go
k := &kubemuhelper.Kubemu{Binary: "kubemu", ServerPort: "6443", Dir: t.TempDir()}
name := kubemuhelper.ClusterName(t.Name()) // the name `kubemu report --junit` joins on
fork, err := k.Fork("base", name)          // waits until the snapshot's Ready pods are Ready again
defer k.Down(name)
err = k.ApplyFaults(name, schedule)        // YAML or JSON FaultSchedule
// ... test against fork.Kubeconfig and fork.Ingress ...
faults, jsonl, err := k.Faults(name)       // jsonl feeds Replay and `kubemu faults diff`
```

The runnable example is in [`example_test.go`](example_test.go). [`testing/bdd`](../../testing/bdd) uses the package for its godog suite.

Versions are tagged `helpers/kubemuhelper/vX.Y.Z`. The Rust crate with the same calls is [`helpers/kubemu-helper`](../kubemu-helper).
