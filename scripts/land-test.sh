#!/bin/bash
# Tests scripts/land.sh in throwaway repositories; no real branch is touched. The tests of delphi-next run it (`tests/change.rs`); by hand
# it takes the program of this tree. In each repository a small gate of its own stands where the real one does.
set -u
here=$(cd "$(dirname "$0")" && pwd); t=$(cd "$(mktemp -d)" && pwd -P); trap 'rm -rf "$t"' EXIT; bad=0
delphi=${DELPHI_BIN:-$here/../target/debug/delphi}; [ -x "$delphi" ] || { echo "land-test: no program at $delphi"; exit 2; }
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.org GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.org
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE DELPHI_SESSION_WORKTREE LAND_REMOVE_WORKTREE
fresh() { # what the gate does
  rm -rf "$t/r" "$t/w"; git init -q -b main "$t/r"; cd "$t/r" || exit 2; mkdir spec scripts
  printf '**ARCH-1 (v0)** one\n\nIts second paragraph. (not built)\n' > spec/CORE.md
  echo 'checks = ["scripts/gate.sh"]' > spec/change.toml
  printf '#!/bin/bash\n%s\n' "${1:-exit 0}" > scripts/gate.sh; chmod +x scripts/gate.sh
  git add .; git commit -qm one; git worktree add -q -b build/x "$t/w"; cd "$t/w" || exit 2
}
save() { git add -A; git commit -qm "$1"; }
work() { echo "$1" > a.txt; save "work

Rule: ARCH-1"; }
at() { git -C "$t/r" rev-parse main; }
no() { echo "land-test: $1: exit $code: $out"; bad=1; }
want() { # name, exit code, words in the output; main moves to the branch when it lands, and stays when it does not
  m=$(at); h=$(git rev-parse HEAD); out=$("$here/land.sh" 2>&1); code=$?
  [ $code = "$2" ] && printf '%s' "$out" | grep -qF -- "$3" || no "$1"
  if [ "$2" = 0 ]; then [ "$(at)" = "$h" ] || no "$1: main did not move"
  else [ "$(at)" = "$m" ] || [ -n "${moved:-}" ] || no "$1: main moved"; fi
}
check="'$delphi' check change --repo ."
fails='echo "gate: failed: tests first-use"; exit 1'

fresh; work 1; want lands 0 "land: ok"
fresh; echo x > a.txt; save "work, a workaround that nobody logged

Rule: ARCH-1"; want no-log-line-needed 0 "land: ok"

# GOV-16: what stops a landing.
fresh "$fails"; work 1; want gate-fails 1 "the gate failed"
fresh; work 1; echo x > stray.txt; want stray-file 1 "uncommitted files"
fresh 'echo y > late.txt; git add late.txt; git commit -qm late'; work 1; want commit-during-the-gate 1 "the branch changed while the gate ran"
fresh; work 1; (cd "$t/r" && echo z > z.txt && save z); want main-moved 1 "main has moved on"
fresh "cd '$t/r' && echo z > z.txt && git add z.txt && git commit -qm z"; work 1; moved=1 want race 1 "main moved while"
fresh "git -C '$t/r' switch -qc other"; work 1; want main-folder-on-another-branch 1 "no longer has main checked out"
[ "$(git rev-parse other)" = "$(at)" ] || no "another branch was moved"
fresh; work 1; printf '#!/bin/sh\ngit update-ref refs/heads/main main~1\n' > "$t/r/.git/hooks/post-merge"; chmod +x "$t/r/.git/hooks/post-merge"
want main-is-not-the-commit 1 "main is not at the commit the gate passed on"
fresh; work 1; mkdir "$t/r/.git/land.lock"; want locked 1 "another landing holds"; [ -d "$t/r/.git/land.lock" ] || no "took another's lock away"
cd "$t/r" && want on-main 1 "this is main"
fresh "$check"; printf '#!/bin/bash\n# changed\n%s\n' "$check" > scripts/gate.sh; save "gate

Rule: ARCH-1"; want gate-changed 0 "scripts/gate.sh:2: CHK-17 noted: "

# GOV-6: an edit in the second paragraph of a rule asks for its kind too.
fresh "$check"; sed 's/second/other/' spec/CORE.md > c && mv c spec/CORE.md; save "rule"; want no-spec-line 1 "failed: no-kind: "
git commit -q --amend -m "rule" -m "Spec-Change: erratum"; want spec-line 0 "land: ok"

# GOV-17 and GOV-18: the last line of a failed landing, and what the log says of the step before it.
last() { printf '%s\n' "$out" | tail -1; }
fresh "$fails"; work 1; want last-line 1 "the gate failed"; plain=$(last)
case $plain in "next: give the output, $t/r/.git/land-gate-build-x.log, and the rules this change names (ARCH-1) to a new worker in the builder's role"*) ;; *) no "the last line";; esac
case $out in *"has failed before"*) no "a step with no line in the log";; esac
log() { mkdir -p plan; printf '%b' "$1" > plan/FAILURES.md; save "log"; want "$2" 1 "the gate failed"; [ "$(last)" = "$plain" ] || no "$2: another last line"; }
head='# Failures\n\n| Date | Branch | What | Cause | Done | Word |\n| :-- | :-- | :-- | :-- | :-- | :-- |\n'
old='| 2026-01-02 | `b`, `2` | lint, tests: a thing | place: the folder | moved | fix |\n'
log "$head$old| 2026-01-01 | \`a\`, \`1\` | tests: b thing | test: old data | mended | fix |\n| 2026-01-03 | \`c\`, \`3\` | tests-of-c: no | code: no | no | fix |\n" logged
printf '%s\n' "$out" | tail -3 | head -1 | grep -qF 'land: tests has failed before, 2 in the log: test 1, place 1; the newest: | 2026-01-02 |' || no "the count by cause and the newest line"
[ "$(printf '%s\n' "$out" | grep -c 'has failed before')" = 1 ] || no "a line for a step that was never logged"
for text in '' 'not a table | at all\n||||\n| tests | tests: x | tests: | y |\n\0\377\n'; do
  log "$text" "a log with nothing to read"
  case $out in *"has failed before"* | *awk*) no "a garbled log";; esac
done

# Slice 1: GOV-20 stop, self-worktree guard, live lock wait, and new-tests-on-base skip.
fresh "$check"; printf '# Bug reads\n\n| Day | Commit | Reader | Other family | Serious open | Summary |\n| :-- | :-- | :-- | :-- | :-- | :-- |\n' > plan_tmp && mkdir -p plan && mv plan_tmp plan/BUG-READS.md && git add plan/BUG-READS.md && git commit -qm "add bug reads" && git -C "$t/r" merge -q --ff-only build/x
work 1; want gov20-stops 1 "GOV-20 bug read check noted an issue"
printf '%s' "$out" | grep -qF "GOV-20 noted: unread-commit:" || no "gov20-stops missing unread-commit"
# Passing landing must also print added plan/BUG-READS.md lines.
b=$(git rev-parse HEAD)
printf '| 2026-12-28 | %s | worker | no | 0 | clean read |\n' "$b" >> plan/BUG-READS.md
save "record bug read"
want gov20-prints-on-pass 0 "plan/BUG-READS.md lines added on this branch"
printf '%s' "$out" | grep -qF "| 2026-12-28 | $b | worker | no | 0 | clean read |" || no "gov20-prints-on-pass missing row"
# Invalid LAND_LOCK_WAIT rejected.
fresh; work 1; LAND_LOCK_WAIT=abc want bad-lock-wait 1 "LAND_LOCK_WAIT must be a non-negative integer"
# S2: regular file at land.lock fails promptly instead of spinning forever.
fresh; work 1; echo x > "$t/r/.git/land.lock"; want lock-is-file 1 "cannot create lock"
fresh; work 1; DELPHI_SESSION_WORKTREE="$t/w" LAND_REMOVE_WORKTREE=1 want self-wt-guard 1 "refusing to delete the caller's own session worktree"
# Live holder that exits cleanly is waited on and acquired (Artemis LAND 5).
fresh; work 1; mkdir "$t/r/.git/land.lock"
sh -c 'echo "other, process $$" > "$1/who"; sleep 1; rm -f "$1/who"; rmdir "$1" 2>/dev/null' _ "$t/r/.git/land.lock" &
lp=$!; for _ in 1 2 3 4 5 6 7 8 9 10; do [ -s "$t/r/.git/land.lock/who" ] && break; sleep 0.05; done
LAND_LOCK_WAIT=5 want lock-waits-cleanly 0 "waiting for active landing"; wait "$lp" 2>/dev/null || true
# doc_comment_test with blank/comment lines after #[test] is detected; #[cfg(test)] is ignored.
fresh; mkdir -p crates/demo/tests
printf '#[cfg(test)]\nmod m {}\n#[test]\n/// doc comment\n\nfn doc_comment_test() {}\n' > crates/demo/tests/d.rs
save "add doc comment test

Rule: ARCH-1"
want doc-comment-test-detected 0 "doc_comment_test"
printf '%s' "$out" | grep -qF "1 new Rust test(s) added" || no "doc-comment-test-detected wrong count"
fresh; work 1; want new-tests-skipped 0 "new-tests-on-base: skipped (no new Rust tests)"

# GOV-16: safe default post-landing cleanup.
# 1. Clean merged branch + non-session worktree removed.
fresh; work 1; h=$(git rev-parse HEAD)
out=$(DELPHI_SESSION_WORKTREE="$t/r" "$here/land.sh" 2>&1); code=$?
[ "$code" = 0 ] && printf '%s' "$out" | grep -qF "land: cleanup: ok: removed worktree" || no "cleanup-removes-merged"
[ "$(at)" = "$h" ] || no "cleanup-removes-merged: main did not move"
[ ! -e "$t/w" ] || no "cleanup-removes-merged: worktree still exists"
! git -C "$t/r" show-ref --verify --quiet refs/heads/build/x || no "cleanup-removes-merged: branch still exists"
[ ! -d "$t/r/.git/land.lock" ] || no "cleanup-removes-merged: lock still held"
# 2. DELPHI_SESSION_WORKTREE unset -> removes clean merged worktree & branch by default (opt out with LAND_REMOVE_WORKTREE=0).
fresh; work 1; h=$(git rev-parse HEAD)
out=$("$here/land.sh" 2>&1); code=$?
[ "$code" = 0 ] && printf '%s' "$out" | grep -qF "land: cleanup: ok: removed worktree" || no "cleanup-removes-unset-session"
printf '%s' "$out" | grep -qF "land: cleanup: warning: DELPHI_SESSION_WORKTREE unset; run 'cd $t/r' in your shell" || no "cleanup-removes-unset-session-cd-warning"
[ "$(at)" = "$h" ] || no "cleanup-removes-unset-session: main did not move"
[ ! -e "$t/w" ] || no "cleanup-removes-unset-session: worktree still exists"
! git -C "$t/r" show-ref --verify --quiet refs/heads/build/x || no "cleanup-removes-unset-session: branch still exists"
# 3. DELPHI_SESSION_WORKTREE matching worktree (default, LAND_REMOVE_WORKTREE unset) -> skipped, exit 0.
fresh; work 1; DELPHI_SESSION_WORKTREE="$t/w" want cleanup-skip-matching-session 0 "land: cleanup: skipped (session worktree:"
[ -d "$t/w" ] || no "cleanup-skip-matching-session: worktree removed"
git -C "$t/r" show-ref --verify --quiet refs/heads/build/x || no "cleanup-skip-matching-session: branch deleted"
# 4. LAND_REMOVE_WORKTREE=0 -> skipped with 1-line reason, exit 0.
fresh; work 1; DELPHI_SESSION_WORKTREE="$t/r" LAND_REMOVE_WORKTREE=0 want cleanup-skip-opt-out 0 "land: cleanup: skipped (LAND_REMOVE_WORKTREE=0)"
[ -d "$t/w" ] || no "cleanup-skip-opt-out: worktree removed"
git -C "$t/r" show-ref --verify --quiet refs/heads/build/x || no "cleanup-skip-opt-out: branch deleted"
# 5. Dirty/untracked worktree (non-gitignored .tmp) -> skipped with 1-line reason, exit 0.
fresh; work 1; echo keep > .tmp; DELPHI_SESSION_WORKTREE="$t/r" want cleanup-skip-dirty-untracked 0 "land: cleanup: skipped (worktree has uncommitted or untracked files)"
[ -d "$t/w" ] && [ -f "$t/w/.tmp" ] || no "cleanup-skip-dirty-untracked: worktree or .tmp removed"
git -C "$t/r" show-ref --verify --quiet refs/heads/build/x || no "cleanup-skip-dirty-untracked: branch deleted"
# 6. Subfolder DELPHI_SESSION_WORKTREE ($t/w/sub) -> skipped, exit 0.
fresh; mkdir -p sub; echo s > sub/f.txt; save "add sub

Rule: ARCH-1"
DELPHI_SESSION_WORKTREE="$t/w/sub" want cleanup-skip-subfolder-session 0 "land: cleanup: skipped (session worktree:"
[ -d "$t/w" ] || no "cleanup-skip-subfolder-session: worktree removed"
git -C "$t/r" show-ref --verify --quiet refs/heads/build/x || no "cleanup-skip-subfolder-session: branch deleted"
# 7. Symlinked DELPHI_SESSION_WORKTREE -> skipped, exit 0.
fresh; work 1; rm -f "$t/w-link"; ln -s "$t/w" "$t/w-link"
DELPHI_SESSION_WORKTREE="$t/w-link" want cleanup-skip-symlink-session 0 "land: cleanup: skipped (session worktree:"
[ -d "$t/w" ] || no "cleanup-skip-symlink-session: worktree removed"
git -C "$t/r" show-ref --verify --quiet refs/heads/build/x || no "cleanup-skip-symlink-session: branch deleted"
# 8. Non-existent DELPHI_SESSION_WORKTREE -> skipped, exit 0.
fresh; work 1; DELPHI_SESSION_WORKTREE="$t/does-not-exist" want cleanup-skip-unresolved-session 0 "land: cleanup: skipped (cannot resolve DELPHI_SESSION_WORKTREE:"
[ -d "$t/w" ] || no "cleanup-skip-unresolved-session: worktree removed"
git -C "$t/r" show-ref --verify --quiet refs/heads/build/x || no "cleanup-skip-unresolved-session: branch deleted"
# 9. LAND_REMOVE_WORKTREE=1 with unset DELPHI_SESSION_WORKTREE -> removes worktree & branch, exit 0.
fresh; work 1; h=$(git rev-parse HEAD)
out=$(LAND_REMOVE_WORKTREE=1 "$here/land.sh" 2>&1); code=$?
[ "$code" = 0 ] && printf '%s' "$out" | grep -qF "land: cleanup: ok: removed worktree" || no "cleanup-removes-with-explicit-flag"
[ "$(at)" = "$h" ] || no "cleanup-removes-with-explicit-flag: main did not move"
[ ! -e "$t/w" ] || no "cleanup-removes-with-explicit-flag: worktree still exists"
! git -C "$t/r" show-ref --verify --quiet refs/heads/build/x || no "cleanup-removes-with-explicit-flag: branch still exists"

[ $bad = 0 ] && echo "land-test: ok"; exit $bad
