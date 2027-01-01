#!/bin/bash
# How work reaches local main (GOV-16): scripts/land.sh, run inside the branch's worktree. It leaves nothing to remember (GOV-11): a clean
# tree, the whole gate by its exit code (`check change` is one of its steps), one landing at a time, and a fast-forward only, to the commit
# the gate passed on. It never pushes, never stages and never edits a commit. It is an aid, not a guard.
set -u
die() { echo "land: $1"; echo "next: $2"; exit 1; }
cur_tree=$(CDPATH= cd "$(git rev-parse --show-toplevel)" && pwd -P) || exit 2
CDPATH= cd "$cur_tree" || exit 2
branch=$(git symbolic-ref --quiet --short HEAD) || die "no branch is checked out" "check out the work's branch"
[ "$branch" != main ] || die "this is main; work lands from its own branch" "commit on a branch in its own worktree"
common=$(CDPATH= cd "$(git rev-parse --git-common-dir)" && pwd -P)
main_tree=$(git worktree list --porcelain | awk '/^worktree /{w=substr($0,10)} /^branch refs\/heads\/main$/{print w}')
[ -n "$main_tree" ] || die "no worktree has main checked out" "check main out in one worktree"
main_tree_real=$(CDPATH= cd "$main_tree" && pwd -P) || die "cannot resolve main worktree $main_tree" "check main out in an existing worktree"
# Self-worktree guard: refuse if landing from the main checkout or if the branch is checked out in main's worktree.
[ "$cur_tree" != "$main_tree_real" ] || die "this is the main checkout; work lands from its own worktree" "switch to the branch's own worktree"
main_branch=$(git -C "$main_tree_real" symbolic-ref --quiet --short HEAD 2>/dev/null || true)
[ "$main_branch" != "$branch" ] || die "$branch is checked out in the main checkout" "check out main in $main_tree_real first"
session_wt_state() { # prints: unset | unresolved | same | other
  if [ -z "${DELPHI_SESSION_WORKTREE:-}" ]; then
    echo unset
    return 0
  fi
  if [ ! -d "$DELPHI_SESSION_WORKTREE" ]; then
    echo unresolved
    return 0
  fi
  session_top=$(git -C "$DELPHI_SESSION_WORKTREE" rev-parse --show-toplevel 2>/dev/null || true)
  if [ -z "$session_top" ] || [ ! -d "$session_top" ]; then
    echo unresolved
    return 0
  fi
  if [ "$session_top" -ef "$cur_tree" ]; then
    echo same
  else
    echo other
  fi
}
if [ "${LAND_REMOVE_WORKTREE:-0}" = 1 ] && [ "$(session_wt_state)" = same ]; then
  die "refusing to delete the caller's own session worktree ($cur_tree)" "land without removing this worktree"
fi
dirty() { git -C "$1" status --porcelain | grep -v '^?? \.tmp' | head -5; }
[ -z "$(dirty .)" ] || { dirty .; die "uncommitted files" "commit your own files by name, or remove them"; }
[ -z "$(git -C "$main_tree_real" status --porcelain --untracked-files=no | head -1)" ] || die "main has uncommitted changes" "commit or undo them first"
# Portable mkdir lock (flock-free for macOS). If another live landing process holds the lock, wait cleanly up to LAND_LOCK_WAIT seconds.
lock="$common/land.lock"
lock_wait="${LAND_LOCK_WAIT:-60}"
case "$lock_wait" in ''|*[!0-9]*) die "LAND_LOCK_WAIT must be a non-negative integer" "set LAND_LOCK_WAIT to digits only";; esac
waited=0
empty_grace=0
race_retries=0
acquire_lock() {
  while ! mkdir_err=$(mkdir "$lock" 2>&1); do
    if [ ! -d "$lock" ]; then
      if [ "$race_retries" -lt 5 ]; then
        race_retries=$((race_retries + 1))
        sleep 0.1
        continue
      fi
      die "cannot create lock $lock: $mkdir_err" "fix the error above and run scripts/land.sh again"
    fi
    race_retries=0
    holder=$(cat "$lock/who" 2>/dev/null || true)
    if [ -z "$holder" ]; then
      if [ "$lock_wait" -gt 0 ] && [ "$empty_grace" -lt 3 ]; then
        empty_grace=$((empty_grace + 1))
        sleep 0.1
        continue
      fi
      if [ ! -d "$lock" ]; then
        continue
      fi
      die "another landing holds $lock ()" "wait for it; if that process is gone, remove the folder"
    fi
    empty_grace=0
    holder_pid=$(printf '%s\n' "$holder" | sed -n 's/.*process \([0-9][0-9]*\).*/\1/p')
    if [ -n "$holder_pid" ] && kill -0 "$holder_pid" 2>/dev/null && [ "$waited" -lt "$lock_wait" ]; then
      [ "$waited" -eq 0 ] && echo "land: waiting for active landing ($holder)"
      sleep 1
      waited=$((waited + 1))
      continue
    fi
    if [ ! -d "$lock" ]; then
      continue
    fi
    die "another landing holds $lock ($holder)" "wait for it; if that process is gone, remove the folder"
  done
}
acquire_lock
lock_held=1
tmp_wt=""
echo "$branch, process $$" > "$lock/who"
release_lock() {
  if [ "$lock_held" = 1 ]; then
    lock_held=0
    rm -f "$lock/who"
    rmdir "$lock" 2>/dev/null || true
  fi
}
cleanup() {
  if [ -n "$tmp_wt" ] && [ -e "$tmp_wt" ]; then
    git worktree remove --force "$tmp_wt" >/dev/null 2>&1 || rm -rf "$tmp_wt"
  fi
  release_lock
}
trap cleanup EXIT
trap 'exit 130' INT TERM
base=$(git rev-parse main)
git merge-base --is-ancestor "$base" HEAD || die "main has moved on" "merge main into $branch, then run this again"
[ "$base" != "$(git rev-parse HEAD)" ] || die "nothing to land" "commit the work first"
# What plan/FAILURES.md says of a step of the gate that failed again (GOV-18): how often, by cause, and the newest line. A missing or
# garbled file says nothing.
logged() {
  awk -v step="$1" '
    BEGIN { n = split("code test check rule place unknown", causes, " ") }
    /^\| / { row = $0; sub(/^\| /, "", row); sub(/ *\| *$/, "", row)
      if (split(row, cell, / \| /) != 6) next
      cause = cell[4]; sub(/:.*/, "", cause); known = 0
      for (i = 1; i <= n; i++) if (causes[i] == cause) known = 1
      steps = cell[3]; if (!known || !sub(/:.*/, "", steps)) next
      if (index(", " steps ", ", ", " step ", ") == 0) next
      total++; count[cause]++; if (cell[1] >= day) { day = cell[1]; newest = $0 } }
    END { if (!total) exit
      for (i = 1; i <= n; i++) if (count[causes[i]]) by = by (by ? ", " : "") causes[i] " " count[causes[i]]
      printf "land: %s has failed before, %d in the log: %s; the newest: %s\n", step, total, by, newest }' plan/FAILURES.md 2>/dev/null
}
# Report newly added Rust test functions in base..head and, when LAND_CHECK_NEW_TESTS=1, check integration test files on base in a temp worktree.
check_new_tests_on_base() {
  new_tests=$(git -c core.quotePath=false diff -U1 "$base..$head" -- 'crates/*/tests/*.rs' 'crates/*/src/*.rs' 'crates/*/src/**/*.rs' 2>/dev/null \
    | awk '
      /^\+\+\+ b\//{ f=substr($0,7); prev="" }
      /^\+[[:space:]]*#\[cfg\(test\)\]/{ next }
      /^\+[[:space:]]*#\[([A-Za-z0-9_]+::)*test([^A-Za-z0-9_]|$)/{ prev="test"; next }
      /^\+[[:space:]]*(pub[[:space:]]+)?(async[[:space:]]+)?fn [A-Za-z0-9_]+\(/ && prev=="test" {
        line=$0; sub(/^\+.*fn /, "", line); sub(/\(.*/, "", line);
        if (f ~ /\/tests\/[^\/]+\.rs$/) print f "\t" line; else print f "\t" line " (src)";
        prev=""; next
      }
      /^\+/{
        if ($0 ~ /^\+[[:space:]]*$/ || $0 ~ /^\+[[:space:]]*\/\// || $0 ~ /^\+[[:space:]]*#\[/) next
        prev=""
      }')
  if [ -z "$new_tests" ]; then
    echo "land: new-tests-on-base: skipped (no new Rust tests)"
    return 0
  fi
  count=$(printf '%s\n' "$new_tests" | wc -l | tr -d ' ')
  echo "land: new-tests-on-base: $count new Rust test(s) added"
  printf '%s\n' "$new_tests" | sed 's/^/  /'
  if [ "${LAND_CHECK_NEW_TESTS:-0}" = 1 ] && [ -f Cargo.toml ]; then
    tmp_wt=$(mktemp -d "${TMPDIR:-/tmp}/delphi-base-tests.XXXXXX") || return 0
    if git worktree add -q --detach "$tmp_wt" "$base" 2>/dev/null; then
      printf '%s\n' "$new_tests" | grep -v ' (src)$' | cut -f1 | sort -u | while IFS= read -r tf; do
        [ -n "$tf" ] || continue
        mkdir -p "$tmp_wt/$(dirname "$tf")"
        cp "$tf" "$tmp_wt/$tf"
        crate=$(printf '%s\n' "$tf" | cut -d/ -f2)
        tname=$(basename "$tf" .rs)
        if CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}" cargo test --manifest-path "$tmp_wt/Cargo.toml" -p "$crate" --test "$tname" --locked --offline -q >/dev/null 2>&1; then
          echo "land: new-tests-on-base: warning: $tf passed against base $base"
        else
          echo "land: new-tests-on-base: ok: $tf failed or did not compile against base"
        fi
      done
      git worktree remove --force "$tmp_wt" >/dev/null 2>&1 || rm -rf "$tmp_wt"
      tmp_wt=""
    else
      rmdir "$tmp_wt" 2>/dev/null || true
      tmp_wt=""
    fi
  fi
}
head=$(git rev-parse HEAD); log="$common/land-gate-$(printf %s "$branch" | tr / -).log"
echo "gate: running (output in $log)"
scripts/gate.sh > "$log" 2>&1; code=$?
grep ' CHK-17 noted: ' "$log"
awk '/^plan\/BUG-READS\.md lines added on this branch$/{p=1; print; next} p && /^    /{print; next} p{exit}' "$log"
if [ $code != 0 ]; then
  grep -E '^error|^gate|FAILED|panicked| CHK-17 failed: ' "$log" | head -20
  for step in $(sed -n 's/^gate: failed: *//p' "$log" | tail -1); do logged "$step"; done
  rules=$(git log --format=%B "$base..$head" | sed -n 's/^Rule: *//p' | grep -v '^none' | tr -d ' ' | tr ',' '\n' | sort -u | paste -sd ' ' -)
  die "the gate failed (exit $code)" "give the output, $log, and the rules this change names (${rules:-none}) to a new worker in the builder's role (GOV-17); on a host without workers do its work here"
fi
# GOV-16 / GOV-20: stop on any GOV-20 note.
if grep -qE '^plan/BUG-READS\.md:[0-9]+: GOV-20 noted: ' "$log"; then
  grep -E '^plan/BUG-READS\.md:[0-9]+: GOV-20 noted: ' "$log"
  die "GOV-20 bug read check noted an issue" "complete the next step on each GOV-20 noted line above, then run scripts/land.sh again"
fi
check_new_tests_on_base
[ "$(git rev-parse HEAD)" = "$head" ] && [ -z "$(dirty .)" ] || die "the branch changed while the gate ran" "run this again"
[ "$(git rev-parse main)" = "$base" ] || die "main moved while the gate ran" "merge main into $branch, then run this again"
[ "$(git -C "$main_tree_real" symbolic-ref -q HEAD)" = refs/heads/main ] || die "$main_tree_real no longer has main checked out" "check main out there, then run this again"
git -C "$main_tree_real" merge -q --ff-only "$head" || die "main did not fast-forward" "look at the message above"
[ "$(git rev-parse main)" = "$head" ] || die "main is not at the commit the gate passed on" "look at what else moved main or changed the branch in $main_tree_real"
echo "land: ok: main is now $(git log -1 --format='%h %s' main)"
release_lock
post_landing_cleanup() {
  if [ "${LAND_REMOVE_WORKTREE:-}" = 0 ]; then
    echo "land: cleanup: skipped (LAND_REMOVE_WORKTREE=0)"
    return 0
  fi
  if [ "$cur_tree" = "$main_tree_real" ]; then
    echo "land: cleanup: skipped (main checkout: $cur_tree)"
    return 0
  fi
  swt_state=$(session_wt_state)
  case "$swt_state" in
    unset)
      # Default to safe post-landing cleanup; pass LAND_REMOVE_WORKTREE=0 to opt out.
      ;;
    unresolved)
      echo "land: cleanup: skipped (cannot resolve DELPHI_SESSION_WORKTREE: ${DELPHI_SESSION_WORKTREE:-})"
      return 0
      ;;
    same)
      echo "land: cleanup: skipped (session worktree: $cur_tree)"
      return 0
      ;;
  esac
  wt_dirty=$(git -C "$cur_tree" status --porcelain --untracked-files=all | head -5)
  if [ -n "$wt_dirty" ]; then
    echo "land: cleanup: skipped (worktree has uncommitted or untracked files)"
    return 0
  fi
  if ! git -C "$main_tree_real" merge-base --is-ancestor "refs/heads/$branch" main 2>/dev/null; then
    echo "land: cleanup: skipped ($branch is not an ancestor of main)"
    return 0
  fi
  if ! (CDPATH= cd "$main_tree_real" && git worktree remove "$cur_tree"); then
    echo "land: cleanup: warning: failed to remove worktree $cur_tree (main is already at $head)"
    return 0
  fi
  if ! git -C "$main_tree_real" branch -d "$branch"; then
    echo "land: cleanup: warning: removed worktree $cur_tree but failed to delete branch $branch (main is already at $head)"
    return 0
  fi
  echo "land: cleanup: ok: removed worktree $cur_tree and branch $branch"
  if [ "$swt_state" = unset ]; then
    echo "land: cleanup: warning: DELPHI_SESSION_WORKTREE unset; run 'cd $main_tree_real' in your shell"
  fi
}
post_landing_cleanup
git -C "$main_tree_real" worktree prune 2>/dev/null || true
exit 0
