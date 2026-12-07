// The example BDD suite (ADR 0035): Gherkin features in features/, run by
// godog against a running `kubemu up`, whose step definitions use only
// the kubemu and kubectl CLIs (helm for the chart) and the app's ingress.
//
// It runs when KUBEMU_SERVER_PORT is set, as scripts/bdd-check.sh does:
//
//	KUBEMU=kubemu            the kubemu binary
//	KUBEMU_SERVER_PORT=6443  kubemu up's --port
//	KUBEMU_CLUSTER=kubemu    kubemu up's --cluster
//	KUBECONFIG=...           that cluster's kubeconfig
//	KUBECTL, HELM            the binaries (default kubectl, helm)
//	BDD_JUNIT=junit.xml      where godog writes its JUnit
//
// Then `kubemu report --junit "$BDD_JUNIT"` adds each scenario's faults.
package bdd

import (
	"context"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"os/exec"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/cucumber/godog"

	"github.com/maikdotfi/kubemu/testing/bdd/kubemuhelper"
)

const greeting = `"greeting":"hello from postgres"`

func env(k, def string) string {
	if v := os.Getenv(k); v != "" {
		return v
	}
	return def
}

func TestFeatures(t *testing.T) {
	if os.Getenv("KUBEMU_SERVER_PORT") == "" {
		t.Skip("KUBEMU_SERVER_PORT is not set: run scripts/bdd-check.sh, which starts kubemu up")
	}
	s := godog.TestSuite{
		Name:                "kubemu-bdd",
		ScenarioInitializer: initScenario(t.TempDir()),
		Options: &godog.Options{
			Format: "pretty,junit:" + env("BDD_JUNIT", "junit.xml"),
			Paths:  []string{"features"},
			Strict: true,
		},
	}
	if s.Run() != 0 {
		t.Fatal("scenarios failed; `kubemu report --junit` shows the faults that hit each")
	}
}

// The chart and the control service are installed and saved once per
// process, whichever scenario comes first.
var (
	installOnce sync.Once
	installErr  error
	// Gateway API's bundle, downloaded once per process.
	bundleOnce sync.Once
	bundle     string
	bundleErr  error
)

// world is one scenario's state.
type world struct {
	k        *kubemuhelper.Kubemu
	name     string
	fork     *kubemuhelper.Cluster
	forks    []string
	schedule string
}

func initScenario(dir string) func(*godog.ScenarioContext) {
	return func(sc *godog.ScenarioContext) {
		w := &world{k: &kubemuhelper.Kubemu{
			Binary:     env("KUBEMU", "kubemu"),
			ServerPort: os.Getenv("KUBEMU_SERVER_PORT"),
			Dir:        dir,
		}}
		sc.Before(func(ctx context.Context, s *godog.Scenario) (context.Context, error) {
			w.name = kubemuhelper.ClusterName(s.Name)
			return ctx, nil
		})
		// Forks go down whatever happened; `kubemu report` keeps their data.
		sc.After(func(ctx context.Context, _ *godog.Scenario, _ error) (context.Context, error) {
			var errs []error
			for _, f := range w.forks {
				errs = append(errs, w.k.Down(f))
			}
			return ctx, errors.Join(errs...)
		})
		sc.Step(`^the reference app and the control service are installed in snapshot "([^"]*)"$`, w.installed)
		sc.Step(`^the scenario runs on a fork of snapshot "([^"]*)"$`, w.forked)
		sc.Step(`^the app serves the greeting$`, w.serves)
		sc.Step(`^the app eventually serves the greeting again$`, w.serves)
		sc.Step(`^the note "([^"]*)" is saved through the app$`, w.saveNote)
		sc.Step(`^the note "([^"]*)" is still there$`, w.noteThere)
		sc.Step(`^this fault schedule is applied:$`, w.apply)
		sc.Step(`^the app eventually fails while the control service keeps answering$`, w.failsWhileControlAnswers)
		sc.Step(`^a client that retries reads the greeting (\d+) times$`, w.retryingClient)
		sc.Step(`^the fault log shows "([^"]*)" at point "([^"]*)" for "([^"]*)"$`, w.logShows)
		sc.Step(`^the control service gets an autoscaler with (\d+) to (\d+) replicas$`, w.autoscale)
		sc.Step(`^the control service eventually runs (\d+) ready replicas$`, w.controlReady)
		sc.Step(`^the control service is scaled to (\d+) replicas$`, w.scaleControl)
		sc.Step(`^the control service still answers$`, w.controlAnswers)
		sc.Step(`^Gateway API's standard bundle is applied$`, w.gatewayAPI)
		sc.Step(`^a Gateway "([^"]*)" of class "([^"]*)" listens for HTTP$`, w.gateway)
		sc.Step(`^the chart is upgraded with "([^"]*)"$`, w.upgrade)
		sc.Step(`^the app serves the greeting through route "([^"]*)" of listener "([^"]*)"$`, w.servesThrough)
		sc.Step(`^replaying the fault log on a new fork of snapshot "([^"]*)" takes the same decisions and the app serves the greeting again$`, w.replay)
	}
}

func run(name string, args ...string) error {
	out, err := exec.Command(name, args...).CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s %s: %v: %s", name, strings.Join(args, " "), err, out)
	}
	return nil
}

func (w *world) installed(snapshot string) error {
	installOnce.Do(func() {
		kubectl, helm := env("KUBECTL", "kubectl"), env("HELM", "helm")
		steps := [][]string{
			{helm, "install", "ref", "../corpus/reference-app", "--set", "postgres.password=bdd-" + fmt.Sprint(time.Now().UnixNano())},
			{kubectl, "apply", "-f", "testdata/control.yaml"},
			{kubectl, "rollout", "status", "statefulset/ref-db", "--timeout=300s"},
			{kubectl, "rollout", "status", "deployment/ref-app", "--timeout=300s"},
			{kubectl, "rollout", "status", "deployment/control", "--timeout=300s"},
		}
		for _, s := range steps {
			if installErr = run(s[0], s[1:]...); installErr != nil {
				return
			}
		}
		installErr = w.k.Save(snapshot, env("KUBEMU_CLUSTER", "kubemu"))
	})
	return installErr
}

func (w *world) forked(snapshot string) error {
	c, err := w.k.Fork(snapshot, w.name)
	if err != nil {
		return err
	}
	w.forks = append(w.forks, c.Name)
	if c.Ingress == "" {
		return fmt.Errorf("fork %s serves no ingress", c.Name)
	}
	w.fork = c
	return nil
}

// get asks the fork's ingress for `path` on `host`, one connection per
// request so that each meets its own fault decision.
func get(c *kubemuhelper.Cluster, host, path string) (int, string, error) {
	return do(c, "GET", host, path, "")
}

func do(c *kubemuhelper.Cluster, method, host, path, body string) (int, string, error) {
	status, _, b, err := doHeaders(c, method, host, path, body)
	return status, b, err
}

// doHeaders is do with the response's headers.
func doHeaders(c *kubemuhelper.Cluster, method, host, path, body string) (int, http.Header, string, error) {
	req, err := http.NewRequest(method, "http://"+c.Ingress+path, strings.NewReader(body))
	if err != nil {
		return 0, nil, "", err
	}
	req.Host = host
	if body != "" {
		req.Header.Set("Content-Type", "application/json")
	}
	client := &http.Client{
		Timeout:   10 * time.Second,
		Transport: &http.Transport{DisableKeepAlives: true},
	}
	resp, err := client.Do(req)
	if err != nil {
		return 0, nil, "", err
	}
	defer resp.Body.Close()
	b, err := io.ReadAll(resp.Body)
	return resp.StatusCode, resp.Header, string(b), err
}

// greets is nil when the app answers /info with the database's greeting.
func greets(c *kubemuhelper.Cluster) error {
	status, body, err := get(c, "app.test", "/info")
	if err != nil {
		return err
	}
	if status != 200 || !strings.Contains(body, greeting) {
		return fmt.Errorf("GET /info: %d %s", status, body)
	}
	return nil
}

func (w *world) serves() error {
	return kubemuhelper.WaitFor(3*time.Minute, 250*time.Millisecond, func() error { return greets(w.fork) })
}

func (w *world) saveNote(note string) error {
	body := fmt.Sprintf(`{"text":%q}`, note)
	return kubemuhelper.WaitFor(30*time.Second, 250*time.Millisecond, func() error {
		status, resp, err := do(w.fork, "POST", "app.test", "/greetings", body)
		if err != nil {
			return err
		}
		if status != 201 {
			return fmt.Errorf("POST /greetings: %d %s", status, resp)
		}
		return nil
	})
}

func (w *world) noteThere(note string) error {
	path := "/greetings?text=eq." + url.QueryEscape(note)
	return kubemuhelper.WaitFor(30*time.Second, 250*time.Millisecond, func() error {
		status, body, err := get(w.fork, "app.test", path)
		if err != nil {
			return err
		}
		if status != 200 || !strings.Contains(body, fmt.Sprintf("%q", note)) {
			return fmt.Errorf("GET %s: %d %s", path, status, body)
		}
		return nil
	})
}

func (w *world) apply(doc *godog.DocString) error {
	w.schedule = doc.Content
	return w.k.ApplyFaults(w.fork.Name, doc.Content)
}

// The app fails at least once (a reset, a timeout or a 5xx) within a
// minute, and every request to the control service in that time, and for
// two seconds after the first failure, succeeds.
func (w *world) failsWhileControlAnswers() error {
	deadline := time.Now().Add(time.Minute)
	var failedAt time.Time
	var controlErrs []string
	probes := 0
	for time.Now().Before(deadline) {
		if failedAt.IsZero() && greets(w.fork) != nil {
			failedAt = time.Now()
		}
		status, body, err := get(w.fork, "control.test", "/")
		probes++
		if err != nil || status != 200 || !strings.Contains(body, "control ok") {
			controlErrs = append(controlErrs, fmt.Sprintf("%d %q %v", status, body, err))
		}
		if !failedAt.IsZero() && time.Since(failedAt) > 2*time.Second {
			break
		}
		time.Sleep(200 * time.Millisecond)
	}
	if failedAt.IsZero() {
		return errors.New("the app never failed while the schedule ran")
	}
	if len(controlErrs) > 0 {
		return fmt.Errorf("the control service failed %d of %d requests: %s", len(controlErrs), probes, strings.Join(controlErrs, "; "))
	}
	return nil
}

func (w *world) retryingClient(n int) error {
	for i := 0; i < n; i++ {
		err := kubemuhelper.WaitFor(30*time.Second, 100*time.Millisecond, func() error { return greets(w.fork) })
		if err != nil {
			return fmt.Errorf("read %d: %w", i+1, err)
		}
	}
	return nil
}

func (w *world) logShows(fault, point, target string) error {
	fs, _, err := w.k.Faults(w.fork.Name)
	if err != nil {
		return err
	}
	for _, f := range fs {
		if f.Point == point && f.Target == target && (f.Fault == fault || strings.HasPrefix(f.Fault, fault+" ")) {
			return nil
		}
	}
	return fmt.Errorf("no %s fault at point %s for %s among %d fired", fault, point, target, len(fs))
}

// Replays this fork's fault log against a new fork of the same snapshot:
// `kubemu replay` compares every decision it takes with the log's, and
// the new fork's log must hold every logged decision.
func (w *world) replay(snapshot string) error {
	logged, raw, err := w.k.Faults(w.fork.Name)
	if err != nil {
		return err
	}
	if len(logged) == 0 {
		return errors.New("no fault fired to replay")
	}
	c, err := w.k.Fork(snapshot, w.name+"-replay")
	if err != nil {
		return err
	}
	w.forks = append(w.forks, c.Name)
	if err := kubemuhelper.WaitFor(3*time.Minute, 250*time.Millisecond, func() error { return greets(c) }); err != nil {
		return err
	}
	var last uint64
	for _, f := range logged {
		last = max(last, f.OffsetMs)
	}
	wait := time.Duration(last)*time.Millisecond + 10*time.Second
	if err := w.k.Replay(c.Name, w.schedule, raw, wait); err != nil {
		return err
	}
	again, _, err := w.k.Faults(c.Name)
	if err != nil {
		return err
	}
	key := func(f kubemuhelper.Fault) string {
		return fmt.Sprintf("%s %s #%d %s", f.Point, f.Target, f.N, f.Fault)
	}
	taken := map[string]bool{}
	for _, f := range again {
		taken[key(f)] = true
	}
	for _, f := range logged {
		if !taken[key(f)] {
			return fmt.Errorf("the replay did not take %s", key(f))
		}
	}
	return kubemuhelper.WaitFor(3*time.Minute, 250*time.Millisecond, func() error { return greets(c) })
}

// kubectl against this scenario's fork.
func (w *world) kubectl(args ...string) (string, error) {
	args = append([]string{"--kubeconfig", w.fork.Kubeconfig}, args...)
	out, err := exec.Command(env("KUBECTL", "kubectl"), args...).CombinedOutput()
	if err != nil {
		return "", fmt.Errorf("kubectl %s: %v: %s", strings.Join(args, " "), err, out)
	}
	return string(out), nil
}

func (w *world) autoscale(min, max int) error {
	_, err := w.kubectl("autoscale", "deployment/control", fmt.Sprintf("--min=%d", min), fmt.Sprintf("--max=%d", max))
	return err
}

func (w *world) scaleControl(n int) error {
	_, err := w.kubectl("scale", "deployment/control", fmt.Sprintf("--replicas=%d", n))
	return err
}

// The Deployment asks for exactly n replicas and n are ready.
func (w *world) controlReady(n int) error {
	want := fmt.Sprintf("%d/%d", n, n)
	return kubemuhelper.WaitFor(2*time.Minute, 500*time.Millisecond, func() error {
		out, err := w.kubectl("get", "deployment/control", "-o", "jsonpath={.spec.replicas}/{.status.readyReplicas}")
		if err != nil {
			return err
		}
		if out != want {
			return fmt.Errorf("control: replicas/ready %s, want %s", out, want)
		}
		return nil
	})
}

func (w *world) controlAnswers() error {
	return kubemuhelper.WaitFor(30*time.Second, 250*time.Millisecond, func() error {
		status, body, err := get(w.fork, "control.test", "/")
		if err != nil || status != 200 || !strings.Contains(body, "control ok") {
			return fmt.Errorf("control.test: %d %q %v", status, body, err)
		}
		return nil
	})
}

// Applies Gateway API's sha256-pinned standard bundle to the fork, as a
// suite does on kind; kubemu then creates GatewayClass kubemu.
func (w *world) gatewayAPI() error {
	bundleOnce.Do(func() {
		dir, err := os.MkdirTemp("", "gateway-api")
		if err != nil {
			bundleErr = err
			return
		}
		bundle = dir + "/standard-install.yaml"
		bundleErr = run("../../scripts/gateway-api-bundle.sh", bundle)
	})
	if bundleErr != nil {
		return bundleErr
	}
	_, err := w.kubectl("apply", "--server-side", "-f", bundle)
	return err
}

func (w *world) gateway(name, class string) error {
	err := kubemuhelper.WaitFor(30*time.Second, 250*time.Millisecond, func() error {
		out, err := w.kubectl("get", "gatewayclass", class, "-o", `jsonpath={.status.conditions[?(@.type=="Accepted")].status}`)
		if err == nil && out != "True" {
			err = fmt.Errorf("GatewayClass %s: Accepted %q", class, out)
		}
		return err
	})
	if err != nil {
		return err
	}
	manifest := fmt.Sprintf(`apiVersion: gateway.networking.k8s.io/v1
kind: Gateway
metadata: {name: %s, namespace: default}
spec:
  gatewayClassName: %s
  listeners: [{name: http, port: 80, protocol: HTTP}]
`, name, class)
	f := w.k.Dir + "/" + w.name + "-gateway.yaml"
	if err := os.WriteFile(f, []byte(manifest), 0o644); err != nil {
		return err
	}
	if _, err := w.kubectl("apply", "-f", f); err != nil {
		return err
	}
	return kubemuhelper.WaitFor(30*time.Second, 250*time.Millisecond, func() error {
		out, err := w.kubectl("get", "gateway", name, "-o", `jsonpath={.status.conditions[?(@.type=="Programmed")].status}`)
		if err == nil && out != "True" {
			err = fmt.Errorf("Gateway %s: Programmed %q", name, out)
		}
		return err
	})
}

// helm upgrade of the fork's release, keeping its values (the password).
func (w *world) upgrade(set string) error {
	return run(env("HELM", "helm"), "--kubeconfig", w.fork.Kubeconfig, "upgrade", "ref", "../corpus/reference-app",
		"--reuse-values", "--set", set, "--wait", "--timeout", "120s")
}

// The greeting comes through the HTTPRoute rule, not the Ingress.
func (w *world) servesThrough(route, listener string) error {
	return kubemuhelper.WaitFor(time.Minute, 250*time.Millisecond, func() error {
		status, h, body, err := doHeaders(w.fork, "GET", "app.test", "/info", "")
		if err != nil {
			return err
		}
		if status != 200 || !strings.Contains(body, greeting) {
			return fmt.Errorf("GET /info: %d %s", status, body)
		}
		if h.Get("X-Kubemu-Route") != route || h.Get("X-Kubemu-Gateway") != listener || h.Get("X-Kubemu-Ingress") != "" {
			return fmt.Errorf("GET /info: route %q, listener %q, ingress %q", h.Get("X-Kubemu-Route"), h.Get("X-Kubemu-Gateway"), h.Get("X-Kubemu-Ingress"))
		}
		return nil
	})
}
