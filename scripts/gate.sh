#!/bin/sh
# The gates of delphi (P6a). Run from the repository root. Exit 0 only when every gate passes.
# Each gate prints its own verdict line; this script prints which failed.
set -u
: "${CARGO_BUILD_JOBS:=3}" "${CARGO_INCREMENTAL:=0}" "${CARGO_PROFILE_DEV_DEBUG:=0}"
export CARGO_BUILD_JOBS CARGO_INCREMENTAL CARGO_PROFILE_DEV_DEBUG
# Tools start this without the login shell's PATH, where cargo is not found.
command -v cargo >/dev/null 2>&1 || PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
export PATH
command -v cargo >/dev/null 2>&1 || { echo "gate: cargo not found, on PATH or in ~/.cargo/bin"; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root" || exit 2
failed=""
run() { name=$1; shift; echo "== $name"; t0=$(date +%s); "$@" || failed="$failed $name"; echo "-- $name: $(($(date +%s) - t0)) s"; }
# The program finds its roles and skills from its own place, so a build folder in another tree would test that tree's files.
case "${CARGO_TARGET_DIR:-$root/target}" in "$root"/*) ;; *) echo "gate: CARGO_TARGET_DIR is outside this tree; unset it"; exit 2 ;; esac
# The crates written here, then the unit tests of delphi-xenia (the signing domains). Its attack, fuzz and conformance tests, and the
# crates copied whole, are not run here though the spec index counts their tests: run `cargo test -p <crate>` when you change one.
run tests cargo test -p delphi-next -p delphi-fetch -p delphi-guard -p delphi-layers --locked --offline -q
run signing-tests cargo test -p delphi-xenia --lib --locked --offline -q
run clippy cargo clippy -p delphi-next -p delphi-fetch -p delphi-guard -p delphi-layers -p delphi-xenia --all-targets --locked --offline -q -- -D warnings
bin="${CARGO_TARGET_DIR:-$root/target}/debug/delphi"
# GOV-8 is suspended by the operator (APPROVALS.md, 9b7bc24): the line count is reported, not enforced. Set GATE_LINE_CEILING to
# enforce one again.
if [ -n "${GATE_LINE_CEILING:-}" ]; then
  run lines "$bin" lines --release-dir "$root" --ceiling "$GATE_LINE_CEILING"
else
  echo "== lines (report only)"; "$bin" lines --release-dir "$root"
fi
run spec-tags "$bin" spec compile --release-dir "$root"
run change-check "$bin" check change --repo "$root"
run skill-table "$bin" skill table --release-dir "$root"
run workers env DELPHI_NEXT_BIN="$bin" python3 "$root/scripts/gen-claude-workers.py" --check
# The host's own check of our Antigravity files: it drops a worker or a hook it cannot read without a word. It reads the folder only:
# no model, no network, no settings (tried on agy 1.6.4 with both refused, `probes/antigravity/README.md`).
if command -v agy > /dev/null 2>&1; then
  run agy-plugin agy plugin validate "$root/plugins/antigravity" --strict
else
  echo "== agy-plugin: skipped, agy is not installed"
fi
run first-use "$root/tests/first_use.sh" "$bin"
run dashboard python3 "$root/tests/dashboard/test_cases.py"
run release-test "$root/scripts/release-test.sh"
run skill-tools python3 "$root/scripts/skill-tools/test_skill_tools.py"
# It says so and passes when there is no Chrome or Chromium.
run dashboard-browser python3 "$root/tests/dashboard/test_browser.py" "$bin"
if [ -n "$failed" ]; then echo "gate: failed:$failed"; exit 1; fi
echo "gate: ok"
