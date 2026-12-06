// Command incluster is the in-cluster API access check (ADR 0027): run
// in a pod by scripts/real-pod-check.sh, it uses client-go's in-cluster
// config (KUBERNETES_SERVICE_HOST/PORT, the projected token and
// kube-root-ca.crt) to reach the API server through the `kubernetes`
// Service over HTTPS, lists and watches pods and ConfigMaps with informers,
// holds a leader-election Lease through a few renewals, and checks that a
// forged token is refused with 401, and a request outside its Role with
// 403. It prints "incluster: ok" and exits 0,
// or exits 1 naming what failed.
package main

import (
	"context"
	"fmt"
	"os"
	"time"

	coordinationv1 "k8s.io/api/coordination/v1"
	corev1 "k8s.io/api/core/v1"
	apierrors "k8s.io/apimachinery/pkg/api/errors"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/client-go/informers"
	"k8s.io/client-go/kubernetes"
	"k8s.io/client-go/rest"
	"k8s.io/client-go/tools/cache"
	"k8s.io/client-go/tools/leaderelection"
	"k8s.io/client-go/tools/leaderelection/resourcelock"
)

func fail(format string, args ...any) {
	fmt.Fprintf(os.Stderr, "incluster: FAIL: "+format+"\n", args...)
	os.Exit(1)
}

func main() {
	cfg, err := rest.InClusterConfig()
	if err != nil {
		fail("in-cluster config: %v", err)
	}
	fmt.Printf("incluster: API server %s\n", cfg.Host)
	cs, err := kubernetes.NewForConfig(cfg)
	if err != nil {
		fail("client: %v", err)
	}
	ns, err := os.ReadFile("/var/run/secrets/kubernetes.io/serviceaccount/namespace")
	if err != nil {
		fail("namespace file: %v", err)
	}
	namespace := string(ns)
	me, _ := os.Hostname()
	ctx, cancel := context.WithTimeout(context.Background(), 90*time.Second)
	defer cancel()

	// Informers list, then watch.
	factory := informers.NewSharedInformerFactoryWithOptions(cs, 0, informers.WithNamespace(namespace))
	pods := factory.Core().V1().Pods().Informer()
	cms := factory.Core().V1().ConfigMaps().Informer()
	seen := make(chan struct{})
	name := "incluster-" + me
	if _, err := cms.AddEventHandler(cache.ResourceEventHandlerFuncs{AddFunc: func(obj any) {
		if cm, ok := obj.(*corev1.ConfigMap); ok && cm.Name == name {
			close(seen)
		}
	}}); err != nil {
		fail("event handler: %v", err)
	}
	factory.Start(ctx.Done())
	if !cache.WaitForCacheSync(ctx.Done(), pods.HasSynced, cms.HasSynced) {
		fail("informers did not sync")
	}
	if _, ok, _ := pods.GetStore().GetByKey(namespace + "/" + me); !ok {
		fail("the pod informer does not list this pod %s/%s", namespace, me)
	}
	fmt.Printf("incluster: listed %d pods\n", len(pods.GetStore().List()))
	cm := &corev1.ConfigMap{ObjectMeta: metav1.ObjectMeta{Name: name}, Data: map[string]string{"from": me}}
	if _, err := cs.CoreV1().ConfigMaps(namespace).Create(ctx, cm, metav1.CreateOptions{}); err != nil {
		fail("create configmap: %v", err)
	}
	select {
	case <-seen:
		fmt.Println("incluster: the watch delivered the new ConfigMap")
	case <-ctx.Done():
		fail("the watch did not deliver the new ConfigMap")
	}

	// Leader election: hold the Lease through a few renewals, then release it.
	lock := &resourcelock.LeaseLock{
		LeaseMeta:  metav1.ObjectMeta{Name: "incluster", Namespace: namespace},
		Client:     cs.CoordinationV1(),
		LockConfig: resourcelock.ResourceLockConfig{Identity: me},
	}
	var renewals []metav1.MicroTime
	led := false
	lctx, stop := context.WithCancel(ctx)
	leaderelection.RunOrDie(lctx, leaderelection.LeaderElectionConfig{
		Lock:            lock,
		LeaseDuration:   6 * time.Second,
		RenewDeadline:   4 * time.Second,
		RetryPeriod:     1 * time.Second,
		ReleaseOnCancel: true,
		Callbacks: leaderelection.LeaderCallbacks{
			OnStartedLeading: func(c context.Context) {
				led = true
				for i := 0; i < 4; i++ {
					select {
					case <-c.Done():
						return
					case <-time.After(1500 * time.Millisecond):
					}
					l, err := cs.CoordinationV1().Leases(namespace).Get(c, "incluster", metav1.GetOptions{})
					if err != nil {
						fail("get lease: %v", err)
					}
					if l.Spec.HolderIdentity == nil || *l.Spec.HolderIdentity != me {
						fail("lease held by %v while leading", l.Spec.HolderIdentity)
					}
					renewals = append(renewals, *l.Spec.RenewTime)
				}
				stop()
			},
			OnStoppedLeading: func() {},
		},
	})
	if !led {
		fail("never became leader")
	}
	if !renewals[len(renewals)-1].After(renewals[0].Time) {
		fail("the lease was not renewed while held: %v", renewals)
	}
	var released *coordinationv1.Lease
	if released, err = cs.CoordinationV1().Leases(namespace).Get(ctx, "incluster", metav1.GetOptions{}); err != nil {
		fail("get released lease: %v", err)
	}
	if h := released.Spec.HolderIdentity; h != nil && *h != "" {
		fail("lease still held by %q after release", *h)
	}
	fmt.Printf("incluster: held the lease through %d renewals and released it\n", len(renewals))

	// A forged token is refused.
	forged := rest.CopyConfig(cfg)
	forged.BearerTokenFile = ""
	forged.BearerToken = cfg.BearerToken + "x"
	if forged.BearerToken == "x" {
		tok, err := os.ReadFile(cfg.BearerTokenFile)
		if err != nil {
			fail("token file: %v", err)
		}
		forged.BearerToken = string(tok) + "x"
	}
	fc, err := kubernetes.NewForConfig(forged)
	if err != nil {
		fail("forged client: %v", err)
	}
	_, err = fc.CoreV1().Pods(namespace).List(ctx, metav1.ListOptions{})
	if !apierrors.IsUnauthorized(err) {
		fail("a forged token got %v, want 401 Unauthorized", err)
	}
	fmt.Println("incluster: a forged token got 401")

	// RBAC is enforced (ADR 0036): Secrets are outside the Role the check
	// binds to this ServiceAccount.
	_, err = cs.CoreV1().Secrets(namespace).List(ctx, metav1.ListOptions{})
	if !apierrors.IsForbidden(err) {
		fail("listing secrets got %v, want 403 Forbidden", err)
	}
	fmt.Println("incluster: listing secrets got 403")
	fmt.Println("incluster: ok")
}
