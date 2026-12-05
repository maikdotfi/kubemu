// Package kubemuhelper drives a running `kubemu up` through its CLI, as a
// test suite does: fork a snapshot per scenario, apply a FaultSchedule,
// read the faults that fired, take the fork down (ADR 0033, 0034, 0035).
// It calls only the kubemu binary, never its crates or its state
// directory, so what works here works from any language.
package kubemuhelper

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"
	"time"
)

// Kubemu is a running `kubemu up`, reached through the kubemu binary.
type Kubemu struct {
	// Binary is the kubemu executable.
	Binary string
	// Host and ServerPort are `kubemu up`'s --host and --port (defaults
	// 127.0.0.1 and 6443).
	Host       string
	ServerPort string
	// Dir holds the kubeconfigs and schedules the helper writes.
	Dir string
}

// Cluster is a fork: its name, kubeconfig and ingress address.
type Cluster struct {
	Name       string
	Kubeconfig string
	// Ingress is host:port of its built-in ingress, "" without one.
	Ingress string
}

// Fault is one line of a cluster's fault log (`faults.jsonl`).
type Fault struct {
	Point    string `json:"point"`
	Target   string `json:"target"`
	N        uint64 `json:"n"`
	Fault    string `json:"fault"`
	Source   string `json:"source"`
	OffsetMs uint64 `json:"offsetMs"`
}

// ClusterName is the cluster a test case's name joins in `kubemu report`:
// lowercased, every run of characters other than a-z and 0-9 one "-".
func ClusterName(testCase string) string {
	var b strings.Builder
	dash := false
	for _, r := range strings.ToLower(testCase) {
		if r < 128 && (r >= 'a' && r <= 'z' || r >= '0' && r <= '9') {
			if dash && b.Len() > 0 {
				b.WriteByte('-')
			}
			dash = false
			b.WriteRune(r)
		} else {
			dash = true
		}
	}
	return b.String()
}

func (k *Kubemu) control() []string {
	var a []string
	if k.Host != "" {
		a = append(a, "--host", k.Host)
	}
	if k.ServerPort != "" {
		a = append(a, "--server-port", k.ServerPort)
	}
	return a
}

// Run runs `kubemu args...` against the server; its stdout, or an error
// with its stderr.
func (k *Kubemu) Run(args ...string) (stdout, stderr string, err error) {
	cmd := exec.Command(k.Binary, append(args, k.control()...)...)
	var o, e bytes.Buffer
	cmd.Stdout, cmd.Stderr = &o, &e
	if err := cmd.Run(); err != nil {
		return o.String(), e.String(), fmt.Errorf("kubemu %s: %v: %s", strings.Join(args, " "), err, strings.TrimSpace(e.String()))
	}
	return o.String(), e.String(), nil
}

// Save saves cluster `cluster` as snapshot `name`.
func (k *Kubemu) Save(name, cluster string) error {
	_, _, err := k.Run("snapshot", "save", name, "--cluster", cluster)
	return err
}

var ingressRe = regexp.MustCompile(`ingress on ([0-9.]+:[0-9]+)`)

// Fork starts cluster `to` from snapshot `snapshot` and waits until the
// pods Ready in the snapshot are Ready again.
func (k *Kubemu) Fork(snapshot, to string) (*Cluster, error) {
	kc := filepath.Join(k.Dir, to+".kubeconfig")
	_, stderr, err := k.Run("snapshot", "fork", snapshot, "--to", to, "--wait", "--kubeconfig", kc)
	if err != nil {
		return nil, err
	}
	c := &Cluster{Name: to, Kubeconfig: kc}
	if m := ingressRe.FindStringSubmatch(stderr); m != nil {
		c.Ingress = m[1]
	}
	return c, nil
}

// Down stops a fork; its faults stay in `kubemu report`.
func (k *Kubemu) Down(cluster string) error {
	_, _, err := k.Run("down", "--cluster", cluster)
	return err
}

// ApplyFaults replaces the cluster's FaultSchedule with `schedule`
// (YAML or JSON), restarting its windows.
func (k *Kubemu) ApplyFaults(cluster, schedule string) error {
	path, err := k.WriteSchedule(cluster, schedule)
	if err != nil {
		return err
	}
	_, _, err = k.Run("faults", "apply", "-f", path, "--cluster", cluster)
	return err
}

// WriteSchedule saves a schedule for the cluster in Dir, for `kubemu
// faults apply` and `kubemu replay`.
func (k *Kubemu) WriteSchedule(cluster, schedule string) (string, error) {
	path := filepath.Join(k.Dir, cluster+".schedule.yaml")
	return path, os.WriteFile(path, []byte(schedule), 0o644)
}

// ClearFaults removes the cluster's FaultSchedule.
func (k *Kubemu) ClearFaults(cluster string) error {
	_, _, err := k.Run("faults", "clear", "--cluster", cluster)
	return err
}

// Faults is every fault fired in the cluster, in order, and the raw
// `faults.jsonl` text for `kubemu replay`.
func (k *Kubemu) Faults(cluster string) ([]Fault, string, error) {
	out, _, err := k.Run("faults", "log", "--json", "--cluster", cluster)
	if err != nil {
		return nil, "", err
	}
	var fs []Fault
	sc := bufio.NewScanner(strings.NewReader(out))
	for sc.Scan() {
		if strings.TrimSpace(sc.Text()) == "" {
			continue
		}
		var f Fault
		if err := json.Unmarshal(sc.Bytes(), &f); err != nil {
			return nil, "", fmt.Errorf("fault log line %q: %v", sc.Text(), err)
		}
		fs = append(fs, f)
	}
	return fs, out, nil
}

// Replay applies `schedule` to the cluster and compares each decision
// with `log` (an earlier run's faults.jsonl); an error names the first
// divergence. It returns once every logged fault was taken again, or
// after `wait` when that is not zero. Run the workload meanwhile.
func (k *Kubemu) Replay(cluster, schedule, log string, wait time.Duration) error {
	sp, err := k.WriteSchedule(cluster, schedule)
	if err != nil {
		return err
	}
	lp := filepath.Join(k.Dir, cluster+".replayed.jsonl")
	if err := os.WriteFile(lp, []byte(log), 0o644); err != nil {
		return err
	}
	args := []string{"replay", "--schedule", sp, "--log", lp, "--cluster", cluster}
	if wait > 0 {
		args = append(args, "--for", fmt.Sprint(int(wait.Seconds())))
	}
	_, _, err = k.Run(args...)
	return err
}

// WaitFor calls `cond` every `every` until it returns nil or `timeout`
// passes; the error is the last one `cond` returned.
func WaitFor(timeout, every time.Duration, cond func() error) error {
	deadline := time.Now().Add(timeout)
	for {
		err := cond()
		if err == nil {
			return nil
		}
		if time.Now().After(deadline) {
			return fmt.Errorf("after %s: %w", timeout, err)
		}
		time.Sleep(every)
	}
}
