#!/bin/sh
# First use on a scratch home (P6b; review comment 18): set up, capture, write a page, check it, search, adopt a role, read a skill,
# rebuild the cache. Everything runs under a fresh temporary home: no real configuration is read or written.
# Usage: tests/first_use.sh [path/to/delphi]   Exit 0 when every step gives the expected verdict.
set -u
root=$(cd "$(dirname "$0")/.." && pwd)
bin=${1:-"${CARGO_TARGET_DIR:-$root/target}/debug/delphi"}
[ -x "$bin" ] || { echo "first use: no binary at $bin; build it with cargo build -p delphi-next"; exit 2; }
home=$(mktemp -d "${TMPDIR:-/tmp}/delphi-first-use.XXXXXX")
export DELPHI_NEXT_HOME="$home" HOME="$home/user" XDG_CONFIG_HOME=""
mkdir -p "$HOME"
trap 'rm -rf "$home"' EXIT
# Not in the source folder: it may itself be a project on this computer.
case "$bin" in /*) ;; *) bin="$PWD/$bin" ;; esac
cd "$home" || exit 2
fails=0
step() {
  # step <name> <expected exit> <expected verdict word> <command...>
  name=$1; want_code=$2; want_word=$3; shift 3
  out=$("$@" 2>&1); code=$?
  word=$(printf '%s\n' "$out" | sed -n 's/^verdict: \([a-z]*\):.*/\1/p' | tail -1)
  if [ "$code" = "$want_code" ] && [ "$word" = "$want_word" ]; then
    echo "ok    $name (exit $code, $word)"
  else
    echo "FAIL  $name: exit $code (wanted $want_code), verdict '$word' (wanted '$want_word')"; printf '%s\n' "$out" | sed 's/^/      /'
    fails=$((fails + 1))
  fi
}
lib="$home/library"

# 1. The user saved a page their host fetched, and hands it over with its address.
cat > "$home/estuary.html" <<'HTML'
<html><head><title>Estuary tides</title></head><body>
<p>The tide in the estuary turns later than on the open coast. Engineers who measured it at the harbour wall in 2004 found a lag of about 62 minutes.</p>
<p>The lag grows in spring, when the river runs high and the channel holds more water than in the dry months of late summer.</p>
</body></html>
HTML
step "capture a handed-over page" 0 ok "$bin" capture "$home/estuary.html" --address https://example.org/estuary
id=$("$bin" capture "$home/estuary.html" --address https://example.org/estuary --json | sed -n 's/.*"id": "\(.*\)".*/\1/p' | head -1)
mkdir -p "$lib/projects/unfiled/pages"

# 2. Write a page that cites it, with a quote and a number from the source.
cat > "$lib/projects/unfiled/pages/estuary.md" <<MD
# Estuary tides

Engineers "found a lag of about 62 minutes" at the harbour wall [s-$id].
MD
step "check the page: checked" 0 ok "$bin" check "$lib/projects/unfiled/pages/estuary.md"

# 3. A wrong number is caught.
cat > "$lib/projects/unfiled/pages/wrong.md" <<MD
# Wrong

The lag was 90 minutes [s-$id].
MD
step "check a wrong number: failed" 1 failed "$bin" check "$lib/projects/unfiled/pages/wrong.md"
rm "$lib/projects/unfiled/pages/wrong.md"

# 4. Search, the cache, a role and a skill.
step "library search" 0 ok "$bin" library search harbour lag
step "cache rebuild" 0 ok "$bin" cache rebuild
step "adopt a role" 0 ok "$bin" role show strategist
step "read a skill section" 0 ok "$bin" skill show divergent-options --section "Output format"
step "the messenger is not a role" 2 error "$bin" role show messenger

# 5. Nothing was written outside the scratch home.
if [ -e "$HOME/.config/delphi" ]; then echo "FAIL  a settings folder appeared under the scratch user's home"; fails=$((fails + 1)); else echo "ok    nothing written outside the scratch home's library"; fi

if [ "$fails" -gt 0 ]; then echo "first use: $fails steps failed"; exit 1; fi
echo "first use: every step passed"
