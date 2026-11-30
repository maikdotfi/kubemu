#!/usr/bin/env bash
# Files failures from a nightly job's log as GitHub issues (README §11):
#   scripts/nightly-file-issues.sh dst|fuzz|informer|kind-diff LOG
# One issue per failing seed, titled by kind, op and seed, with the replay
# command. A seed that already has an issue gets a comment instead (and is
# reopened if closed). A failure without a seed gets one issue per kind.
# Needs `gh` with GH_TOKEN and GITHUB_REPOSITORY; INFORMER_DURATION sets the
# informer replay's -duration.
set -euo pipefail

kind=$1
log=$2
max_issues=5 # per run and kind, so a systematic bug does not file thousands
label=nightly
run_url="${GITHUB_SERVER_URL:-https://github.com}/${GITHUB_REPOSITORY}/actions/runs/${GITHUB_RUN_ID:-unknown}"

# The log with each failure's indented detail lines (the fuzzer's object, old,
# kubemu and oracle lines) joined onto it with \x1f; replay lines dropped.
joined() {
  awk '/^  replay: / { next } /^  / && n { printf "\x1f%s", $0; next } { if (n) print ""; printf "%s", $0; n = 1 } END { if (n) print "" }' "$log"
}

# Each failure is "title<TAB>replay<TAB>detail".
failures() {
  local j
  j=$(mktemp)
  joined >"$j"
  case $kind in
    dst)
      sed -nE 's/^FAIL seed=([0-9]+): (.*)$/Nightly DST: seed \1 fails\tmise run sim -- --seed \1\t\2/p' "$j"
      sed -nE 's/^NONDETERMINISM seed=([0-9]+): (.*)$/Nightly DST: seed \1 is nondeterministic\tmise run sim -- --seed \1 --check-determinism\t\2/p' "$j"
      ;;
    fuzz)
      sed -nE 's/^FAIL ([a-z0-9]+) seed=([0-9]+): (.*)$/Nightly fuzz: \1 seed \2 differs from the Go oracle\tmise run fuzz -- --op \1 --seed \2 --cases 1\t\3/p' "$j"
      ;;
    informer)
      sed -nE "s/^INFORMER HARNESS FAIL \\(seed ([0-9]+)\\): (.*)\$/Nightly informer: seed \\1 fails\tmise run informer -- -seed \\1 -duration ${INFORMER_DURATION:-20s}\t\\2/p" "$j"
      ;;
    kind-diff)
      sed -nE 's/^MISMATCH scenario=([^ ]+) step=([^\x1f]*).*$/Nightly kind diff: \1 differs at "\2"\tscripts\/kind-diff.sh\t&/p' "$j"
      ;;
    *)
      echo "unknown kind $kind" >&2
      exit 2
      ;;
  esac
}

gh label create "$label" --color B60205 --description "Failure found by the nightly workflow" >/dev/null 2>&1 || true
existing=$(gh issue list --label "$label" --state all --limit 1000 --json number,state,title)

file() {
  local title=$1 body=$2 found number state
  found=$(jq -r --arg t "$title" 'map(select(.title == $t)) | first | if . then "\(.number) \(.state)" else "" end' <<<"$existing")
  if [[ -z $found ]]; then
    gh issue create --label "$label" --title "$title" --body "$body"
    return
  fi
  read -r number state <<<"$found"
  if [[ $state == CLOSED ]]; then
    gh issue reopen "$number"
  fi
  gh issue comment "$number" --body "Failed again: $run_url"
}

mapfile -t found < <(failures | sort -u -t $'\t' -k1,1)
if ((${#found[@]} == 0)); then
  file "Nightly $kind: failed without a seed" "The nightly $kind job failed, but no failing seed was found in its log: $run_url

Last lines:
\`\`\`
$(tail -n 40 "$log" | cut -c1-500)
\`\`\`"
  exit 0
fi

echo "${#found[@]} failing seeds; filing up to $max_issues"
for line in "${found[@]:0:max_issues}"; do
  IFS=$'\t' read -r title replay detail <<<"$line"
  detail=$(tr '\037' '\n' <<<"$detail")
  note=""
  if [[ $kind == informer ]]; then
    note="
Faults are seeded, but their interleaving with the real server is not (README §12.2), so the replay may pass."
  fi
  file "$title" "Found by the nightly workflow: $run_url (${#found[@]} failing seeds in that run).

Replay:
\`\`\`sh
$replay
\`\`\`
$note
Failure:
\`\`\`
$(cut -c1-3000 <<<"$detail")
\`\`\`

Once fixed, add the seed as a regression test (AGENTS.md; a DST seed is a line in testing/sim/regressions.txt, a fuzz seed one in testing/oracle-fuzz/regressions.txt)."
done
