#!/usr/bin/env bash
# DST sweep of seeds START..START+COUNT with the determinism check, split
# into one shard per core (seeds are independent; issue #19). Extra
# arguments go to every kubemu-sim, such as --steps. Built with the `dst`
# profile: optimised, with debug assertions and overflow checks.
#   scripts/dst-sweep.sh START COUNT [kubemu-sim args...]
set -euo pipefail
cd "$(dirname "$0")/.."

start=$1 count=$2
shift 2
cargo build -q --profile dst -p kubemu-sim
jobs=$(nproc)
pids=()
for ((i = 0; i < jobs; i++)); do
  s=$((start + count * i / jobs))
  e=$((start + count * (i + 1) / jobs))
  ((e > s)) || continue
  "${CARGO_TARGET_DIR:-target}/dst/kubemu-sim" --start "$s" --seeds "$((e - s))" --check-determinism "$@" &
  pids+=($!)
done
fail=0
for p in "${pids[@]}"; do
  wait "$p" || fail=1
done
exit "$fail"
