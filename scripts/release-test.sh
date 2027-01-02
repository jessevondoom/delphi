#!/bin/bash
# Unit tests for scripts/release.sh W-10 receipt validation and --verify-published (no network, no tag creation).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd -P)
rel="$root/scripts/release.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Build a minimal throwaway git repo on branch main so --dry-run works on any branch/worktree.
repo="$tmp/repo"
mkdir -p "$repo/crates/delphi-next"
printf '[package]\nname = "delphi-next"\nversion = "0.1.0"\n' > "$repo/crates/delphi-next/Cargo.toml"
printf '# Changes\n\n## 0.1.0\n\n- Initial.\n' > "$repo/CHANGES.md"
git -C "$repo" init -q -b main
git -C "$repo" -c user.name=t -c user.email=t@example.org -c commit.gpgsign=false add -A
git -C "$repo" -c user.name=t -c user.email=t@example.org -c commit.gpgsign=false commit -q -m "init"

head_full=$(git -C "$repo" rev-parse HEAD)
head_short=$(printf '%s' "$head_full" | cut -c1-7)
bad_sha="0000000"
pass=0
fail=0

run_dry() {
  f="$tmp/r.txt"
  printf '%s\n' "$1" > "$f"
  (cd "$repo" && "$rel" --dry-run --ares-receipt "$f" 2>&1) || true
}

expect_dry_ok() {
  name=$1
  out=$(run_dry "$2")
  if printf '%s' "$out" | grep -q "Ares gate satisfied by review receipt"; then
    pass=$((pass + 1))
  else
    echo "FAIL (expected accept): $name" >&2
    printf '%s\n' "$out" >&2
    fail=$((fail + 1))
  fi
}

expect_dry_reject() {
  name=$1
  out=$(run_dry "$2")
  if printf '%s' "$out" | grep -q "Ares gate NOT satisfied"; then
    pass=$((pass + 1))
  else
    echo "FAIL (expected reject): $name" >&2
    printf '%s\n' "$out" >&2
    fail=$((fail + 1))
  fi
}

expect_dry_ok "valid ready with short sha" "Ares review of $head_short
verdict: ready $head_short"
expect_dry_ok "valid pass with full sha" "red-team review for $head_short
verdict: pass $head_full"
expect_dry_ok "valid ok uppercase" "ARES review of $head_short
Verdict: OK $head_short"

expect_dry_reject "missing sha on verdict line" "red-team review for $head_short
verdict: pass"
expect_dry_reject "bulleted blocked verdict alongside ready" "Ares review of $head_short
- verdict: blocked
verdict: ready $head_short"
expect_dry_reject "underscore-prefixed blocked verdict alongside ready" "Ares review of $head_short
ares_verdict: blocked
verdict: ready $head_short"
expect_dry_reject "star-prefixed blocked verdict alongside ready" "Ares review of $head_short
foo*verdict: blocked
verdict: ready $head_short"
expect_dry_reject "strikethrough blocked verdict alongside ready" "Ares review of $head_short
~~verdict~~: blocked
verdict: ready $head_short"
expect_dry_reject "bold verdict label blocked alongside ready" "Ares review of $head_short
**Verdict**: blocked
verdict: ready $head_short"
expect_dry_reject "bold verdict key blocked with space" "Ares review of $head_short
- **verdict** : blocked
verdict: ready $head_short"
expect_dry_reject "bold blocked verdict alongside ready" "Ares review of $head_short
**Verdict: blocked**
verdict: ready $head_short"
expect_dry_reject "ready-with-adjustments" "Ares review of $head_short
verdict: ready-with-adjustments"
expect_dry_reject "pass-pending-fixes" "Ares review of $head_short
verdict: pass-pending-fixes"
expect_dry_reject "unfilled template" "Ares review of $head_short
verdict: ready | ready-with-adjustments | blocked"
expect_dry_reject "blocked" "Ares review of $head_short
verdict: blocked"
expect_dry_reject "duplicate verdict lines" "Ares review of $head_short
verdict: ready $head_short
verdict: ready-with-adjustments"
expect_dry_reject "mismatched sha on verdict line" "Ares review mentioning $head_short
verdict: ready $bad_sha"
expect_dry_reject "missing ares marker" "Review of $head_short
verdict: ready $head_short"
expect_dry_reject "missing verdict line" "Ares review of $head_short looks good"

# Stub gh test for --verify-published without --repo (catches bash 3.2 set -u empty-array bug).
git -C "$repo" -c user.name=t -c user.email=t@example.org -c commit.gpgsign=false tag -a v0.1.0 "$head_full" -m "v0.1.0"
stub_bin="$tmp/stub-bin"
mkdir -p "$stub_bin"
cat > "$stub_bin/gh" <<'SH'
#!/bin/sh
cmd="${1:-} ${2:-}"
case "$cmd" in
  "release view")
    printf '%s\n' '{"tagName":"v0.1.0","name":"delphi 0.1.0","isDraft":false,"isPrerelease":false,"assets":[{"name":"LATEST.json","digest":"sha256:aaa"},{"name":"delphi-0.1.0-aarch64-apple-darwin.tar.gz","digest":"sha256:bbb"}]}'
    ;;
  "release download")
    dir=""
    while [ "$#" -gt 0 ]; do
      if [ "$1" = "--dir" ]; then shift; dir="$1"; fi
      shift
    done
    printf '{"version":"0.1.0","build":"%s","assets":{"aarch64-apple-darwin":{"file":"delphi-0.1.0-aarch64-apple-darwin.tar.gz","sha256":"bbb"}}}\n' "$STUB_BUILD" > "$dir/LATEST.json"
    ;;
  *)
    exit 1
    ;;
esac
SH
chmod +x "$stub_bin/gh"

vp_ok=$(cd "$repo" && PATH="$stub_bin:$PATH" STUB_BUILD="${head_full:0:12}" "$rel" --verify-published v0.1.0 2>&1) && vp_code=0 || vp_code=$?
if [ "$vp_code" -eq 0 ] && printf '%s' "$vp_ok" | grep -q "release: ok: v0.1.0"; then
  pass=$((pass + 1))
else
  echo "FAIL (expected verify-published ok without --repo): code=$vp_code" >&2
  printf '%s\n' "$vp_ok" >&2
  fail=$((fail + 1))
fi

vp_bad=$(cd "$repo" && PATH="$stub_bin:$PATH" STUB_BUILD="${head_short}deadb" "$rel" --verify-published v0.1.0 2>&1) && vp_bcode=0 || vp_bcode=$?
if [ "$vp_bcode" -ne 0 ] && printf '%s' "$vp_bad" | grep -q "does not match tag"; then
  pass=$((pass + 1))
else
  echo "FAIL (expected verify-published reject mismatched 12-char build): code=$vp_bcode" >&2
  printf '%s\n' "$vp_bad" >&2
  fail=$((fail + 1))
fi

if [ "$fail" -ne 0 ]; then
  echo "release-test: failed ($pass passed, $fail failed)" >&2
  exit 1
fi
echo "release-test: ok ($pass passed)"
