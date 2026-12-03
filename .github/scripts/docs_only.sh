#!/usr/bin/env bash
# Decides whether a pull request changes only plain documentation, specs and their generated views, so that CI may take the
# fast path for it (spec 094 §14, widened by §20.3): no cargo test, no Clippy, no UI or sandbox suite, no macOS; the repo lint
# and the spec checks (spec_refs, compiled_specs) still run. It prints `fast=true` or `fast=false` and appends the same line to
# $GITHUB_OUTPUT when that is set.
#
# Fails closed: the answer is `true` only when the event is a pull request, the list of changed files could be read, it is
# not empty, every entry is an added or modified file (no rename, copy, deletion or type change), and every path is on the
# allow list below. Anything else, including an error, is `false`, and every job runs.
#
# The allow list:
#   README.md, CHANGELOG.md             the two root documents no build script or `include_str!` embeds
#   changelog.d/*.md                     release-note fragments
#   docs/**/*.md, except docs/reference/ guides and explanations (docs/reference/ is embedded by crates/delphi/build.rs
#                                        and generated from the program, so it is not on the list)
#   missions/**/*.md                     mission notes, plans, trackers and Council records (the lint reads them)
#   specs/**/*.md                        specs (§20.3): the lint and the spec checks read them; images under specs/assets/
#                                        are not on the list
#   compiled/**                          the generated spec views and their groups file, judged by `compiled_specs`
# Not on the list, on purpose: skills/, agents/, themes/, schemas/, memory/, context/ (embedded in the binary or read by its
# tests), GOVERNANCE.md, SPEC.md, REVIEW.md (embedded), AGENTS.md and CONTRIBUTING.md (read by tests), every other file that
# is not Markdown (llms.txt included), and everything under crates/, ui/, app/, dev/ and .github/.
#
# What the fast path gives up, accepted by the operator on 2026-12-03 (§20.1): a test other than the spec checks that reads a
# spec's text (for example `train_options`, which reads spec 125) is not run on the pull request; `main`'s CI after the merge
# runs it, and a failure there is fixed by a revert.
#
# Usage: docs_only.sh <event name> [<base> <head>]   (base and head default to HEAD^1 and HEAD: the pull request's test
# merge commit and its first parent, the base). `docs_only.sh --self-test` runs the cases of AC-24 and AC-33 in scratch
# repositories and exits non-zero on the first wrong answer.
set -uo pipefail

answer() {
  echo "fast=$1"
  echo "reason: $2"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then
    echo "fast=$1" >> "$GITHUB_OUTPUT"
  fi
  exit 0
}

allowed() {
  # In a `case` pattern `*` also matches `/`, so `docs/*.md` covers every depth; the excluded directories come first.
  case "$1" in
    docs/reference/*) return 1 ;;
    README.md | CHANGELOG.md) return 0 ;;
    changelog.d/*.md | docs/*.md | missions/*.md | specs/*.md | compiled/*) return 0 ;;
    *) return 1 ;;
  esac
}

decide() {
  local event="$1" base="$2" head="$3" changed n=0 status path rest
  [ "$event" = "pull_request" ] || answer false "not a pull request ($event): the full set runs"
  # A rename is refused below; a path git has to quote (unusual characters) starts with a double quote, which no allowed
  # pattern matches.
  if ! changed="$(git diff --name-status "$base" "$head")"; then
    answer false "could not list the changed files"
  fi
  [ -n "$changed" ] || answer false "no changed files listed"
  while IFS=$'\t' read -r status path rest; do
    n=$((n + 1))
    case "$status" in
      A | M) ;;
      *) answer false "$status $path${rest:+ -> $rest}: not an added or modified file" ;;
    esac
    allowed "$path" || answer false "$path is not on the fast-path allow list"
  done <<<"$changed"
  answer true "all $n changed files are documentation, specs or compiled views on the allow list"
}

self_test() {
  local dir fails=0
  dir="$(mktemp -d)" || exit 1
  # shellcheck disable=SC2064
  trap "rm -rf '$dir'" EXIT
  git -C "$dir" init -q -b main
  git -C "$dir" config user.email t@example.invalid
  git -C "$dir" config user.name t
  mkdir -p "$dir/docs/guides" "$dir/docs/reference" "$dir/specs/assets" "$dir/compiled/specs" "$dir/missions/m" "$dir/crates/x"
  for f in README.md AGENTS.md docs/guides/a.md docs/reference/cli.md specs/001-a.md compiled/specs/index.md missions/m/n.md crates/x/README.md; do
    echo base > "$dir/$f"
  done
  git -C "$dir" add -A && git -C "$dir" commit -q -m base
  local base
  base="$(git -C "$dir" rev-parse HEAD)"
  # expect <true|false> <event> <description> <shell steps run in the scratch repository>
  expect() {
    local want="$1" event="$2" what="$3" steps="$4" got
    git -C "$dir" reset -q --hard "$base"
    git -C "$dir" clean -qfd
    (cd "$dir" && eval "$steps") >/dev/null 2>&1
    git -C "$dir" add -A >/dev/null 2>&1
    git -C "$dir" commit -q -m case >/dev/null 2>&1
    got="$(cd "$dir" && GITHUB_OUTPUT= bash "$self" "$event" "$base" HEAD | sed -n 's/^fast=//p')"
    if [ "$got" = "$want" ]; then
      echo "ok   $want  $what"
    else
      echo "FAIL want $want, got '$got': $what"
      fails=$((fails + 1))
    fi
  }
  local pr=pull_request
  expect true $pr "a guide" 'echo x >> docs/guides/a.md'
  expect true $pr "a new nested guide and the readme" 'mkdir -p docs/x/y && echo x > docs/x/y/z.md && echo x >> README.md'
  expect true $pr "a mission note" 'echo x >> missions/m/n.md'
  expect true $pr "a new spec" 'echo x > specs/002-b.md'
  expect true $pr "a spec and its compiled views (JSON too)" 'echo x >> specs/001-a.md && echo x >> compiled/specs/index.md && echo {} > compiled/specs/001-a.json'
  expect false $pr "docs/reference/" 'echo x >> docs/reference/cli.md'
  expect false $pr "a spec image" 'echo x > specs/assets/a.png'
  expect false $pr "AGENTS.md" 'echo x >> AGENTS.md'
  expect false $pr "a spec with code" 'echo x >> specs/001-a.md && echo x > crates/x/lib.rs'
  expect false $pr "a README under crates/" 'echo x >> crates/x/README.md'
  expect false $pr "a deleted spec" 'git rm -q specs/001-a.md'
  expect false $pr "a renamed guide" 'git mv docs/guides/a.md docs/guides/b.md'
  expect false $pr "a non-Markdown file under docs/" 'echo x > docs/guides/a.txt'
  expect false $pr "a name ending .md.sh" 'echo x > docs/guides/a.md.sh'
  expect false $pr "an empty diff" 'git commit -q --allow-empty -m empty'
  expect false push "a push of a spec" 'echo x >> specs/001-a.md'
  local got
  got="$(cd "$dir" && GITHUB_OUTPUT= bash "$self" $pr 0000000000000000000000000000000000000000 HEAD 2>/dev/null | sed -n 's/^fast=//p')"
  if [ "$got" = false ]; then echo "ok   false  an unreadable base"; else echo "FAIL an unreadable base: '$got'"; fails=$((fails + 1)); fi
  [ "$fails" = 0 ] || { echo "$fails case(s) failed"; exit 1; }
  echo "all cases passed"
  exit 0
}

self="${BASH_SOURCE[0]}"
case "$self" in /*) ;; *) self="$PWD/$self" ;; esac
if [ "${1:-}" = "--self-test" ]; then
  self_test
fi
decide "${1:-}" "${2:-HEAD^1}" "${3:-HEAD}"
