package main

// netpol: NetworkPolicy decisions (ADR 0037) from kind's enforcer,
// sigs.k8s.io/kube-network-policies: its PolicyEngine with the standard
// NetworkPolicy evaluator, pods found by IP through its informer provider
// and resolver, over informers filled with the given objects (built once,
// never started). Answers {"allowed": bool} for one packet, the first of a new
// connection.

import (
	"context"
	"encoding/json"
	"fmt"
	"net"
	"sync"

	v1 "k8s.io/api/core/v1"
	networkingv1 "k8s.io/api/networking/v1"
	"k8s.io/client-go/informers"
	"k8s.io/client-go/kubernetes/fake"
	"k8s.io/client-go/tools/cache"
	"sigs.k8s.io/kube-network-policies/pkg/api"
	"sigs.k8s.io/kube-network-policies/pkg/network"
	"sigs.k8s.io/kube-network-policies/pkg/networkpolicy"
	"sigs.k8s.io/kube-network-policies/pkg/podinfo"
)

type netpolPayload struct {
	Pods       []*v1.Pod                     `json:"pods"`
	Namespaces []*v1.Namespace               `json:"namespaces"`
	Policies   []*networkingv1.NetworkPolicy `json:"policies"`
	Src        string                        `json:"src"`
	Dst        string                        `json:"dst"`
	Protocol   v1.Protocol                   `json:"protocol"`
	Port       int                           `json:"port"`
}

// netpolState is built once: informers and the engine are slow to make.
// Each call replaces the informers' contents.
type netpolState struct {
	pods, nss, nps cache.Indexer
	engine         *networkpolicy.PolicyEngine
}

var netpolOnce = sync.OnceValues(func() (*netpolState, error) {
	f := informers.NewSharedInformerFactory(fake.NewClientset(), 0)
	pods, nss, nps := f.Core().V1().Pods(), f.Core().V1().Namespaces(), f.Networking().V1().NetworkPolicies()
	resolver, err := podinfo.NewInformerResolver(pods.Informer())
	if err != nil {
		return nil, err
	}
	provider, err := podinfo.NewInformerProvider(pods, nss, nil, nil, []podinfo.IPResolver{resolver})
	if err != nil {
		return nil, err
	}
	evaluator := networkpolicy.NewStandardNetworkPolicy("kubemu", nss, pods, nps)
	return &netpolState{
		pods:   pods.Informer().GetIndexer(),
		nss:    nss.Informer().GetIndexer(),
		nps:    nps.Informer().GetIndexer(),
		engine: networkpolicy.NewPolicyEngine(provider, []api.PolicyEvaluator{evaluator}),
	}, nil
})

func netpolOp(raw json.RawMessage) ([]byte, error) {
	var p netpolPayload
	if err := json.Unmarshal(raw, &p); err != nil {
		return nil, err
	}
	st, err := netpolOnce()
	if err != nil {
		return nil, err
	}
	fill := func(ix cache.Indexer, n int, at func(int) any) error {
		objs := make([]any, n)
		for i := range objs {
			objs[i] = at(i)
		}
		return ix.Replace(objs, "")
	}
	if err := fill(st.pods, len(p.Pods), func(i int) any { return p.Pods[i] }); err != nil {
		return nil, err
	}
	if err := fill(st.nss, len(p.Namespaces), func(i int) any { return p.Namespaces[i] }); err != nil {
		return nil, err
	}
	if err := fill(st.nps, len(p.Policies), func(i int) any { return p.Policies[i] }); err != nil {
		return nil, err
	}
	src, dst := net.ParseIP(p.Src).To4(), net.ParseIP(p.Dst).To4()
	if src == nil || dst == nil {
		return nil, fmt.Errorf("bad addresses %q %q", p.Src, p.Dst)
	}
	allowed, err := st.engine.EvaluatePacket(context.Background(), &network.Packet{
		Family:  v1.IPv4Protocol,
		SrcIP:   src,
		DstIP:   dst,
		Proto:   p.Protocol,
		SrcPort: 40000,
		DstPort: p.Port,
	})
	if err != nil {
		return nil, err
	}
	return json.Marshal(map[string]bool{"allowed": allowed})
}
