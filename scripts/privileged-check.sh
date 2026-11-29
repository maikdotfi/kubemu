#!/usr/bin/env bash
# Privileged check (ADR 0004): run as root, in CI as `sudo -E scripts/privileged-check.sh`.
# Creates a network namespace and a veth pair across it, pings both ways,
# deletes them and checks nothing is left. M2 steps 5-6 (real executor, pod
# networking) build on this job.
set -euo pipefail

if [[ $(id -u) != 0 ]]; then
  echo "needs root: sudo -E $0" >&2
  exit 1
fi

# Unique per process; interface names stay within 15 characters.
ns=kmuci$$
host=kmuci$$h
peer=kmuci$$p

cleanup() {
  ip netns del "$ns" 2>/dev/null || true
  ip link del "$host" 2>/dev/null || true
}
trap cleanup EXIT

ip netns add "$ns"
ip link add "$host" type veth peer name "$peer"
ip link set "$peer" netns "$ns"
ip addr add 10.255.0.1/30 dev "$host"
ip link set "$host" up
ip -n "$ns" link set lo up
ip -n "$ns" addr add 10.255.0.2/30 dev "$peer"
ip -n "$ns" link set "$peer" up

ping -c 1 -W 2 10.255.0.2
ip netns exec "$ns" ping -c 1 -W 2 10.255.0.1

trap - EXIT
ip link del "$host" # deletes the peer in the netns too
ip netns del "$ns"

if ip netns list | grep -qw "$ns"; then
  echo "netns $ns left behind" >&2
  exit 1
fi
if ip link show "$host" >/dev/null 2>&1; then
  echo "veth $host left behind" >&2
  exit 1
fi
echo "privileged check passed: netns $ns and veth $host/$peer created, connected and cleaned up"
