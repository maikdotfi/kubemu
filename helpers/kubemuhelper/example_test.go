package kubemuhelper_test

import (
	"fmt"
	"log"
	"os"

	"github.com/maikdotfi/kubemu/helpers/kubemuhelper"
)

// A test case on its own fork of snapshot "base", with a FaultSchedule
// that fails its ConfigMap lists. Start `kubemu up --cluster base` first;
// `kubemu report --junit` then joins the test case with the fork's faults.
func Example() {
	dir, _ := os.MkdirTemp("", "kubemu")
	k := &kubemuhelper.Kubemu{Binary: "kubemu", ServerPort: "6443", Dir: dir}
	if err := k.Save("base", "base"); err != nil {
		log.Fatal(err)
	}

	name := kubemuhelper.ClusterName("Lists fail while the API answers 503")
	fork, err := k.Fork("base", name)
	if err != nil {
		log.Fatal(err)
	}
	defer k.Down(name)
	err = k.ApplyFaults(name, `
apiVersion: kubemu.dev/v1alpha1
kind: FaultSchedule
seed: 7
generators:
  - {fault: api-error, status: 503, target: {verbs: [list], resources: [configmaps]}}
`)
	if err != nil {
		log.Fatal(err)
	}

	// ... run the test with KUBECONFIG=fork.Kubeconfig ...
	_ = fork.Kubeconfig

	faults, _, err := k.Faults(name)
	if err != nil {
		log.Fatal(err)
	}
	for _, f := range faults {
		fmt.Println(f.Point, f.Target, f.Fault)
	}
}
