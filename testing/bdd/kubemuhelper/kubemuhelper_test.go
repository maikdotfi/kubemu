package kubemuhelper

import "testing"

// The names `kubemu report` joins test cases by (crates/kubemu-cli/src/report.rs, slug).
func TestClusterName(t *testing.T) {
	for in, want := range map[string]string{
		"Database unavailable (issue #7)": "database-unavailable-issue-7",
		"  Flaky  ingress!":               "flaky-ingress",
		"Ünïcode name":                    "n-code-name",
	} {
		if got := ClusterName(in); got != want {
			t.Errorf("ClusterName(%q) = %q, want %q", in, got, want)
		}
	}
}
