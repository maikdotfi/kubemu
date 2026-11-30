#!/usr/bin/env bash
# DST sweep of seeds START..START+COUNT with the determinism check, split
# into one shard per core (seeds are independent; issue #19). Extra
# arguments go to every kubemu-sim, such as --steps.
#   scripts/dst-sweep.sh START COUNT [kubemu-sim args...]
set -euo pipefail
cd "$(dirname "$0")/.."

start=$1 count=$2
shift 2
cargo build -q --release -p kubemu-sim
jobs=$(nproc)
pids=()
for ((i = 0; i < jobs; i++)); do
  s=$((start + count * i / jobs))
  e=$((start + count * (i + 1) / jobs))
  ((e > s)) || continue
  "${CARGO_TARGET_DIR:-target}/release/kubemu-sim" --start "$s" --seeds "$((e - s))" --check-determinism "$@" &
  pids+=($!)
done
fail=0
for p in "${pids[@]}"; do
  wait "$p" || fail=1
done
exit "$fail"
