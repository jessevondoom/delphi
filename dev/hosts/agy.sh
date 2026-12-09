#!/usr/bin/env bash
set -euo pipefail

# Spec 147 §2.6 / AC-14: strict offline validation of ecosystem/agy/delphi and optional scratch-project live check.
repo_root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repo_root"

out="$(agy plugin validate ecosystem/agy/delphi --strict --json)"
echo "$out"
echo "$out" | grep -q '"findings": \[\]' || echo "$out" | grep -q '"findings":\[\]'

echo "dev/hosts/agy.sh: ecosystem/agy/delphi passed strict validation."
