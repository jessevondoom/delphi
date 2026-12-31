#!/bin/sh
# Install Delphi from GitHub Releases over plain HTTPS (HOST-12, HOST-20).
#   scripts/install.sh [--repo <owner/repo>] [-- <delphi setup args...>]
# Defaults to jessevondoom/delphi (or DELPHI_REPO). Uses curl (fallback: wget) and verifies SHA-256 against LATEST.json.
set -eu

say() { printf 'install: %s\n' "$*"; }
die() { printf 'install: %s\n' "$*" >&2; exit 1; }

repo="${DELPHI_REPO:-jessevondoom/delphi}"
while [ $# -gt 0 ]; do
  case "$1" in
    --repo)
      [ $# -ge 2 ] || die "--repo needs <owner/repo>"
      repo="$2"
      shift 2
      ;;
    --repo=*)
      repo="${1#--repo=}"
      shift
      ;;
    --)
      shift
      break
      ;;
    -h|--help)
      printf 'usage: scripts/install.sh [--repo <owner/repo>] [-- <delphi setup args...>]\n'
      exit 0
      ;;
    *)
      break
      ;;
  esac
done

# Normalize optional https://github.com/ prefix and validate <owner>/<repo>.
repo="${repo%/}"
repo="${repo#https://github.com/}"
repo="${repo%.git}"
case "$repo" in
  */*/*|""|/*|*/|-*|*[!A-Za-z0-9._/-]*|*..*|*/.) die "invalid repository: $repo (expected <owner>/<repo>)" ;;
  */*) ;;
  *) die "invalid repository: $repo (expected <owner>/<repo>)" ;;
esac

os=$(uname -s)
arch=$(uname -m)
case "$os:$arch" in
  Darwin:arm64|Darwin:aarch64) target=aarch64-apple-darwin ;;
  Darwin:x86_64) target=x86_64-apple-darwin ;;
  Linux:x86_64) target=x86_64-unknown-linux-gnu ;;
  Linux:aarch64|Linux:arm64) target=aarch64-unknown-linux-gnu ;;
  *) die "unsupported platform: $os/$arch" ;;
esac

fetch() { # <url> <out-file> [progress]
  want_bar="${3:-}"
  if command -v curl >/dev/null 2>&1; then
    if [ "$want_bar" = "progress" ] && [ -t 2 ] && [ -z "${NO_COLOR:-}" ]; then
      curl --fail --show-error --location --proto '=https' --tlsv1.2 --max-redirs 10 --progress-bar -o "$2" "$1"
    else
      curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 --max-redirs 10 -o "$2" "$1"
    fi
  elif command -v wget >/dev/null 2>&1; then
    wget -q --https-only --max-redirect=10 -O "$2" "$1"
  else
    die "need curl or wget to download over HTTPS"
  fi
}

sha256_file() { # <file>
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    die "need sha256sum or shasum to verify the download"
  fi
}

base="https://github.com/$repo/releases/latest/download"
stage=$(mktemp -d "${TMPDIR:-/tmp}/delphi-install.XXXXXX")
trap 'rm -rf "$stage"' EXIT

say "checking latest release from github.com/$repo for $target"
fetch "$base/LATEST.json" "$stage/LATEST.json"

command -v python3 >/dev/null 2>&1 || die "need python3 to read LATEST.json (install python3, or download the release tarball manually from github.com/$repo/releases)"
parsed=$(python3 - "$stage/LATEST.json" "$target" <<'PY'
import json, re, sys
data = json.load(open(sys.argv[1]))
target = sys.argv[2]
asset = data.get("assets", {}).get(target)
if not asset:
    sys.exit(f"no release archive for {target}")
version = data.get("version", "")
filename = asset.get("file", "")
digest = asset.get("sha256", "")
if not version or any(ord(c) < 32 or ord(c) == 127 for c in version):
    sys.exit(f"invalid version: {version!r}")
if not filename or filename in (".", "..") or filename.startswith("-") or "/" in filename or "\\" in filename or ".." in filename or any(ord(c) < 32 or ord(c) == 127 for c in filename):
    sys.exit(f"invalid archive filename: {filename!r}")
if not re.fullmatch(r"[0-9a-f]{64}", digest):
    sys.exit(f"invalid sha256: {digest!r}")
print(version)
print(filename)
print(digest)
PY
) || die "could not read LATEST.json"

version=$(printf '%s\n' "$parsed" | sed -n '1p')
file=$(printf '%s\n' "$parsed" | sed -n '2p')
expected=$(printf '%s\n' "$parsed" | sed -n '3p')

say "downloading $file ($version)"
fetch "$base/$file" "$stage/$file" progress
got=$(sha256_file "$stage/$file")
[ "$got" = "$expected" ] || die "checksum mismatch for $file (expected $expected, got $got)"

mkdir -p "$stage/unpacked"
tar -C "$stage/unpacked" -xzf "$stage/$file"
bin=$(find "$stage/unpacked" -maxdepth 2 -type f -name delphi | head -n 1)
[ -n "$bin" ] || die "archive did not contain the delphi program"
chmod 755 "$bin"

say "running setup with origin $repo"
if [ -t 0 ]; then
  "$bin" setup --origin "$repo" "$@"
elif [ -r /dev/tty ] && [ -w /dev/tty ]; then
  "$bin" setup --origin "$repo" "$@" </dev/tty
else
  "$bin" setup --origin "$repo" "$@"
  say "for interactive setup, download first: curl -fsSL https://raw.githubusercontent.com/$repo/main/scripts/install.sh -o install.sh && sh install.sh"
fi
