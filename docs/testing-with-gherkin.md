# Test your chart or operator with Gherkin

This guide builds a small test suite for your own Helm chart. You describe behavior in plain-language Gherkin scenarios, run each scenario on its own copy of a cluster, break things with faults, and get a JUnit report that says which faults hit which scenario. The second half does the same for an operator, using cert-manager as the example.

It uses Go with [godog](https://github.com/cucumber/godog), Cucumber's Go runner, and kubemu's Go helper package. Any Gherkin runner works the same way, because the helper only calls the `kubemu` CLI. A Rust crate with the same calls lives in [`helpers/kubemu-helper`](../helpers/kubemu-helper).

You need Linux, root, `kubemu` ([Quickstart](quickstart.md) step 1), Go, `kubectl` and `helm` 4.

## How it fits together

1. `kubemu up` serves one cluster.
2. The first scenario installs your chart there and saves a **snapshot** named `base`.
3. Each scenario **forks** `base` into a cluster of its own, named after the scenario. The fork has the same objects and copy-on-write volumes. Its pods restart, as after a node reboot, and the helper waits until they are Ready again. That takes milliseconds for kubemu, plus however long your pods take to start.
4. A scenario may apply a **fault schedule** to its fork. The schedule gets its own seed (see [Fault schedules](faults.md)).
5. After each scenario the fork goes down. When the suite ends, `kubemu report` joins godog's JUnit with each fork's faults.

Installing once and forking per scenario keeps scenarios isolated: a scenario that kills a pod or corrupts data can't affect the next one.

## 1. Write the scenarios

Make a directory for the suite with your chart in it (here `./mychart`, made with `helm create mychart`), and write `features/site.feature`:

```gherkin
Feature: The site stays up
  Each scenario runs on its own fork of a cluster where the chart is
  already installed.

  Background:
    Given the chart is installed in snapshot "base"
    And the scenario runs on a fork of snapshot "base"

  Scenario: The home page is served
    Then the home page answers

  Scenario: A flaky ingress
    When this fault schedule is applied:
      """yaml
      apiVersion: kubemu.dev/v1alpha1
      kind: FaultSchedule
      seed: 1
      generators:
        - fault: connection-reset
          target: {host: site.test}
          probability: 0.3
      """
    Then a client that retries gets the home page 20 times
    And the fault log shows "connection-reset"

  Scenario: The web pod is killed
    When this fault schedule is applied:
      """yaml
      apiVersion: kubemu.dev/v1alpha1
      kind: FaultSchedule
      seed: 2
      scripted:
        - {at: 1s, fault: pod-kill, target: {namespace: default, labelSelector: "app.kubernetes.io/name=mychart"}}
      """
    Then the web pod eventually restarts
    And the home page answers
    And the fault log shows "pod-kill"
```

The fault schedule sits in the scenario as a doc string. Readers see exactly what breaks, and the step passes it to kubemu unchanged.

## 2. Write the steps

```sh
go mod init example.com/site
go get github.com/cucumber/godog@latest github.com/maikdotfi/kubemu/helpers/kubemuhelper@main
```

The helper has no version tags yet, so `@main` pins the current commit in your `go.sum`.

Save this as `site_test.go`. The comments mark the parts that matter for kubemu; the rest is plain godog.

```go
package site

import (
	"context"
	"fmt"
	"net/http"
	"os"
	"os/exec"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/cucumber/godog"
	"github.com/maikdotfi/kubemu/helpers/kubemuhelper"
)

func TestFeatures(t *testing.T) {
	suite := godog.TestSuite{
		ScenarioInitializer: steps(t.TempDir()),
		Options: &godog.Options{
			Format: "pretty,junit:junit.xml",
			Paths:  []string{"features"},
			Strict: true,
		},
	}
	if suite.Run() != 0 {
		t.Fatal("scenarios failed")
	}
}

// scenario is the state of one scenario.
type scenario struct {
	k    *kubemuhelper.Kubemu
	name string
	fork *kubemuhelper.Cluster
	// restarts is the web pod's restart count when the fork came up. A
	// fork restarts every pod, as after a node reboot, so it is not 0.
	restarts string
}

func steps(dir string) func(*godog.ScenarioContext) {
	return func(sc *godog.ScenarioContext) {
		s := &scenario{k: &kubemuhelper.Kubemu{
			Binary:     "kubemu",
			ServerPort: os.Getenv("KUBEMU_PORT"),
			Dir:        dir,
		}}
		sc.Before(func(ctx context.Context, sn *godog.Scenario) (context.Context, error) {
			// `kubemu report --junit` matches each test case to the cluster
			// named this way.
			s.name = kubemuhelper.ClusterName(sn.Name)
			return ctx, nil
		})
		sc.After(func(ctx context.Context, _ *godog.Scenario, _ error) (context.Context, error) {
			if s.fork == nil {
				return ctx, nil
			}
			return ctx, s.k.Down(s.fork.Name)
		})
		sc.Step(`^the chart is installed in snapshot "([^"]*)"$`, s.installed)
		sc.Step(`^the scenario runs on a fork of snapshot "([^"]*)"$`, s.forked)
		sc.Step(`^this fault schedule is applied:$`, s.applyFaults)
		sc.Step(`^the home page answers$`, s.homePageAnswers)
		sc.Step(`^a client that retries gets the home page (\d+) times$`, s.retryingClient)
		sc.Step(`^the web pod eventually restarts$`, s.podRestarts)
		sc.Step(`^the fault log shows "([^"]*)"$`, s.faultLogShows)
	}
}

// The chart is installed once, into the cluster `kubemu up` serves, and
// saved as a snapshot that every scenario forks.
var (
	installOnce sync.Once
	installErr  error
)

func (s *scenario) installed(snapshot string) error {
	installOnce.Do(func() {
		installErr = run("helm", "upgrade", "--install", "site", "./mychart", "--wait",
			"--set", "ingress.enabled=true",
			"--set", "ingress.hosts[0].host=site.test",
			"--set", "ingress.hosts[0].paths[0].path=/",
			"--set", "ingress.hosts[0].paths[0].pathType=Prefix")
		if installErr == nil {
			// A rerun against the same `kubemu up` replaces the snapshot.
			s.k.Run("snapshot", "delete", snapshot)
			installErr = s.k.Save(snapshot, "kubemu")
		}
	})
	return installErr
}

func (s *scenario) forked(snapshot string) error {
	fork, err := s.k.Fork(snapshot, s.name)
	if err != nil {
		return err
	}
	s.fork = fork
	s.restarts, err = s.restartCount()
	return err
}

func (s *scenario) applyFaults(schedule *godog.DocString) error {
	return s.k.ApplyFaults(s.fork.Name, schedule.Content)
}

func (s *scenario) homePageAnswers() error {
	return kubemuhelper.WaitFor(30*time.Second, time.Second, s.getHomePage)
}

func (s *scenario) retryingClient(times int) error {
	for i := 0; i < times; i++ {
		err := kubemuhelper.WaitFor(10*time.Second, 100*time.Millisecond, s.getHomePage)
		if err != nil {
			return fmt.Errorf("read %d: %w", i+1, err)
		}
	}
	return nil
}

func (s *scenario) podRestarts() error {
	return kubemuhelper.WaitFor(60*time.Second, time.Second, func() error {
		n, err := s.restartCount()
		if err != nil {
			return err
		}
		if n == s.restarts {
			return fmt.Errorf("restart count is still %s", n)
		}
		return nil
	})
}

func (s *scenario) restartCount() (string, error) {
	out, err := s.kubectl("get", "pods", "-l", "app.kubernetes.io/name=mychart",
		"-o", "jsonpath={.items[0].status.containerStatuses[0].restartCount}")
	return strings.TrimSpace(out), err
}

func (s *scenario) faultLogShows(fault string) error {
	faults, _, err := s.k.Faults(s.fork.Name)
	if err != nil {
		return err
	}
	for _, f := range faults {
		if strings.HasPrefix(f.Fault, fault) {
			return nil
		}
	}
	return fmt.Errorf("no %q among %d faults", fault, len(faults))
}

// getHomePage asks the fork's ingress for site.test, on a new connection
// each time, so that each request gets its own fault decision.
func (s *scenario) getHomePage() error {
	req, err := http.NewRequest("GET", "http://"+s.fork.Ingress+"/", nil)
	if err != nil {
		return err
	}
	req.Host = "site.test"
	client := &http.Client{Timeout: 5 * time.Second, Transport: &http.Transport{DisableKeepAlives: true}}
	resp, err := client.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("home page: %s", resp.Status)
	}
	return nil
}

// kubectl runs against the scenario's fork.
func (s *scenario) kubectl(args ...string) (string, error) {
	cmd := exec.Command("kubectl", append([]string{"--kubeconfig", s.fork.Kubeconfig}, args...)...)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return "", fmt.Errorf("kubectl %s: %v: %s", strings.Join(args, " "), err, out)
	}
	return string(out), nil
}

func run(name string, args ...string) error {
	out, err := exec.Command(name, args...).CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s %s: %v: %s", name, strings.Join(args, " "), err, out)
	}
	return nil
}
```

Things to get right in your own steps:

- **Talk to the fork, not the base cluster.** Pass `fork.Kubeconfig` to kubectl, and send HTTP to `fork.Ingress`, the fork's own ingress address. Set the `Host` header to the Ingress host your chart uses.
- **Open a new connection per request** (`DisableKeepAlives`) when you test connection faults. kubemu decides per connection, so a reused connection meets the fault only once.
- **Wait for outcomes; don't count them.** Your app's timing changes between runs, so assert what holds under any timing: "eventually serves again", "a client that retries succeeds".
- **Read restart counts relative to the fork's start.** A fork restarts every pod, so the count is already 1 when the scenario begins.

## 3. Run it

Start a cluster in one terminal. `--ingress-port` turns on the ingress, and forks get ingress ports of their own:

```sh
sudo kubemu up --ingress-port 8080 --kubeconfig /tmp/kubemu.kubeconfig
```

In another terminal, run the suite, then build the report:

```sh
export KUBECONFIG=/tmp/kubemu.kubeconfig KUBEMU_PORT=6443
go test -v .
kubemu report --junit junit.xml --json report.json --junit-out report.xml
```

On a 2-vCPU machine with the images already pulled, the suite takes 15 s: 1.4 s and 2 s for the first two scenarios, and 12 s for the pod kill, most of it the pod restarting. The report prints a summary, with failures first:

```text
passed   The home page is served: cluster the-home-page-is-served (fork of base), no schedule, 0 faults, 0 warnings
passed   A flaky ingress: cluster a-flaky-ingress (fork of base), schedule seed 1 hash 4ffe13e0f0c9, 13 faults, 0 warnings
           ingress site.test connection-reset x13
passed   The web pod is killed: cluster the-web-pod-is-killed (fork of base), schedule seed 2 hash d66015b107f0, 1 faults, 1 warnings
           pod default/site-mychart-6f4985dd9d-s68dt pod-kill x1
3 test cases (0 failing), 4 clusters, 14 faults, 4 warnings; kubemu up seed 9019892983616894040, RSS 115 MiB (peak 115 MiB)
```

`report.xml` is your JUnit with each test case's seed, schedule and fault log added, ready for any CI test-results view. When a scenario fails, its entry shows which faults hit it. Add `--reset` on long runs to forget clusters that are already down.

## Testing an operator

An operator suite works the same way: install the operator once, snapshot it, fork per scenario. What changes is what you break and what you check. You usually apply the operator's custom resources and wait for their status, and you aim API faults at the operator by its user agent.

This scenario checks that cert-manager still issues a certificate while the API server fails half of its writes:

```gherkin
Feature: cert-manager issues certificates

  Background:
    Given cert-manager is installed in snapshot "operator"
    And the scenario runs on a fork of snapshot "operator"

  Scenario: A certificate is issued while half of cert-manager's writes fail
    Given this fault schedule is applied:
      """yaml
      apiVersion: kubemu.dev/v1alpha1
      kind: FaultSchedule
      seed: 3
      generators:
        - fault: api-error
          target: {verbs: [create, update, patch], userAgent: "cert-manager*"}
          status: 500
          probability: 0.5
      """
    When these objects are applied:
      """yaml
      apiVersion: cert-manager.io/v1
      kind: Issuer
      metadata: {name: selfsigned}
      spec: {selfSigned: {}}
      ---
      apiVersion: cert-manager.io/v1
      kind: Certificate
      metadata: {name: web}
      spec:
        secretName: web-tls
        dnsNames: [web.test]
        issuerRef: {name: selfsigned}
      """
    Then certificate "web" becomes Ready
    And secret "web-tls" exists
    And the fault log shows "api-error"
```

The steps differ from the chart suite in three places:

```go
func (s *scenario) installed(snapshot string) error {
	installOnce.Do(func() {
		_, installErr = run("", "helm", "upgrade", "--install", "cert-manager", "cert-manager",
			"--repo", "https://charts.jetstack.io", "--version", "v1.19.1",
			"--namespace", "cert-manager", "--create-namespace",
			"--set", "crds.enabled=true", "--wait")
		if installErr == nil {
			s.k.Run("snapshot", "delete", snapshot)
			installErr = s.k.Save(snapshot, "kubemu")
		}
	})
	return installErr
}

// The doc string goes to kubectl on stdin.
func (s *scenario) applyObjects(manifest *godog.DocString) error {
	_, err := s.kubectl(manifest.Content, "apply", "-f", "-")
	return err
}

// kubectl wait reads the custom resource's Ready condition.
func (s *scenario) certificateReady(name string) error {
	_, err := s.kubectl("", "wait", "--for=condition=Ready", "certificate/"+name, "--timeout=120s")
	return err
}
```

Here `run` and `kubectl` take a stdin string as their first argument. On a 2-vCPU machine with the images already pulled, the run takes about a minute, including the cert-manager install. In two runs with the same seed, it took the same 25 faults. The report shows exactly which of the operator's controllers took which error:

```text
passed   A certificate is issued while half of cert-manager's writes fail: cluster a-certificate-is-issued-while-half-of-cert-manager-s-writes-fail (fork of operator), schedule seed 3 hash 4246bc0af116, 25 faults, 5 warnings
           api update issuers/status default/selfsigned (cert-manager-issuers/v1.19.1 ...) api-error x1
           api update certificates/status default/web (cert-manager-certificates-readiness/v1.19.1 ...) api-error x3
           api update leases kube-system/cert-manager-controller (cert-manager-leader-election/v1.19.1 ...) api-error x4
           api patch secrets default/web-tls (cert-manager-certificates-issuing/v1.19.1 ...) api-error x3
           ...
```

Other faults worth trying on an operator:

- `watch-gone` or `watch-drop` on its resources, to check that it recovers from relists.
- `api-error` with `status: 409` on its status updates, to check its conflict handling.
- `api-timeout`, to check that it doesn't hang.
- `pod-kill` on the operator's own pod in the middle of a reconcile.
- A `connection-reset` or `dns` fault on the Services the operator talks to.

Every field is in [Fault schedules](faults.md).

## In CI

The suite needs root for real containers. On GitHub Actions, the [kubemu action](github-action.md) starts `kubemu up`, and its stop action joins your JUnit with each scenario's fork (`junit: junit.xml`), uploads the report and caches the images between runs. Elsewhere, start `kubemu up` with `sudo` in the background, wait for the line `kubemu: cluster "kubemu" ready`, run the suite, then run `kubemu report --junit`. kubemu's own BDD suite does this in [`scripts/bdd-check.sh`](../scripts/bdd-check.sh); its scenarios are in [`testing/bdd`](../testing/bdd).
