# Per-scenario results for the compatibility report (issue #8,
# testing/compat). Source it, call `compat_scenario ID` as each scenario
# in testing/compat/scenarios.json starts, and `compat_finish $?` first in
# the EXIT trap. With COMPAT_RESULTS=FILE set, each scenario's verdict is
# appended to FILE as `ID VERDICT`: passed once the next one starts or the
# script exits 0, diverged if the script fails during it. Scenarios after
# a failure are not written, so the report shows them as untested.
compat_current=""
compat_record() {
  if [[ -n ${COMPAT_RESULTS:-} && -n $compat_current ]]; then
    printf '%s %s\n' "$compat_current" "$1" >>"$COMPAT_RESULTS"
  fi
  compat_current=""
}
compat_scenario() {
  compat_record passed
  compat_current=$1
}
compat_finish() {
  if [[ $1 == 0 ]]; then compat_record passed; else compat_record diverged; fi
}
