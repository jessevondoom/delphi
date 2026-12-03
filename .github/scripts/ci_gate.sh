#!/usr/bin/env bash
# The judgement of `ci-gate`, the one check the ruleset on main requires (spec 094 §12.2.1, §14.2.4, §20.3). It reads the
# results of every job `ci-gate` needs and passes only when each one succeeded, or was skipped in one of these cases:
#
#   macOS (`build-macos`, `clippy-macos`, `test-macos`)  on a pull request that is a draft, that is not a rollup (its branch
#                                                       does not start with `delphi-rollup/`), or that takes the fast path
#   `test-linux-lib`, `ui`, `linux-sandbox`              on a pull request that takes the fast path (`changes` said fast=true)
#   `commits`                                            on anything that is not a pull request (a push to main)
#
# `changes` must succeed, always: when it could not answer, every job ran and the run is judged on nothing guessed. A failed
# or cancelled job fails the gate; so does a skip outside the table. A push to main allows no macOS skip at all, and neither
# does a rollup pull request that is not on the fast path.
#
# Usage: NEEDS='<toJSON(needs)>' EVENT=<event> DRAFT=<true|false> ROLLUP=<true|false> FAST=<true|false> ci_gate.sh
#        ci_gate.sh --self-test   (the three cases of §20.3 and their failures, on sample results; needs jq)
set -uo pipefail

judge() {
  echo "$NEEDS" | jq -r 'to_entries[] | "\(.key): \(.value.result)"' || { echo "could not read the job results"; return 1; }
  local failed
  failed="$(echo "$NEEDS" | jq -r --arg event "$EVENT" --arg draft "$DRAFT" --arg rollup "$ROLLUP" --arg fast "$FAST" '
    ($event == "pull_request") as $pr
    | to_entries[]
    | select(.value.result != "success")
    | select((.value.result == "skipped"
              and (((.key == "build-macos" or .key == "clippy-macos" or .key == "test-macos")
                     and $pr and ($draft == "true" or $rollup != "true" or $fast == "true"))
                   or ((.key == "test-linux-lib" or .key == "ui" or .key == "linux-sandbox") and $pr and $fast == "true")
                   or (.key == "commits" and ($pr | not))
                   )
             ) | not)
    | "\(.key) (\(.value.result))"')" || { echo "could not read the job results"; return 1; }
  if [ -n "$failed" ]; then
    echo "not every job passed:"
    echo "$failed"
    return 1
  fi
  echo "every job passed"
}

self_test() {
  local fails=0
  # case <want pass|fail> <description> <event> <draft> <rollup> <fast> <skipped jobs, space-separated> [<failed job>]
  case_() {
    local want="$1" what="$2" event="$3" draft="$4" rollup="$5" fast="$6" skipped="$7" failed="${8:-}" json="{" sep="" job result got
    for job in changes test-linux-lib test-linux-integration build-macos clippy-macos test-macos lint deny ui linux-sandbox commits; do
      result=success
      case " $skipped " in *" $job "*) result=skipped ;; esac
      [ "$job" = "$failed" ] && result=failure
      json="$json$sep\"$job\":{\"result\":\"$result\",\"outputs\":{}}"
      sep=","
    done
    json="$json}"
    if NEEDS="$json" EVENT="$event" DRAFT="$draft" ROLLUP="$rollup" FAST="$fast" judge >/dev/null; then got=pass; else got=fail; fi
    if [ "$got" = "$want" ]; then echo "ok   $want  $what"; else echo "FAIL want $want, got $got: $what"; fails=$((fails + 1)); fi
  }
  local mac="build-macos clippy-macos test-macos" fastjobs="test-linux-lib ui linux-sandbox"
  # 1. An ordinary pull request: Linux only.
  case_ pass "ordinary PR, macOS skipped" pull_request false false false "$mac"
  case_ pass "ordinary PR, macOS ran anyway" pull_request false false false ""
  case_ fail "ordinary PR, a Linux job skipped" pull_request false false false "$mac test-linux-lib"
  case_ fail "ordinary PR, a Linux job failed" pull_request false false false "$mac" lint
  case_ fail "ordinary PR, changes failed" pull_request false false false "$mac" changes
  case_ pass "ordinary spec PR on the fast path" pull_request false false true "$mac $fastjobs"
  case_ fail "fast path, the integration job (spec checks) skipped" pull_request false false true "$mac $fastjobs test-linux-integration"
  case_ fail "fast path, lint skipped" pull_request false false true "$mac $fastjobs lint"
  case_ pass "draft PR, macOS skipped" pull_request true false false "$mac"
  # 2. A rollup pull request: macOS required.
  case_ pass "rollup PR, every job ran" pull_request false true false ""
  case_ fail "rollup PR, macOS skipped" pull_request false true false "$mac"
  case_ fail "rollup PR, macOS tests skipped" pull_request false true false "test-macos"
  case_ fail "rollup PR, a macOS job failed" pull_request false true false "" test-macos
  case_ pass "rollup PR of specs only, on the fast path" pull_request false true true "$mac $fastjobs"
  # 3. A push to main: everything but `commits`.
  case_ pass "push to main, commits skipped" push false false false "commits"
  case_ fail "push to main, macOS skipped" push false false false "commits $mac"
  case_ fail "push to main, ui skipped (fast is never true on a push)" push false false true "commits ui"
  case_ fail "push to main, a job failed" push false false false "commits" build-macos
  case_ fail "pull request, commits skipped" pull_request false false false "$mac commits"
  [ "$fails" = 0 ] || { echo "$fails case(s) failed"; exit 1; }
  echo "all cases passed"
  exit 0
}

if [ "${1:-}" = "--self-test" ]; then
  self_test
fi
judge
