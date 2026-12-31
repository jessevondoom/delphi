#!/bin/bash
# Make one release folder: the program and every file a person who uses Delphi needs, listed with their hashes in RELEASE.json.
#   scripts/pack.sh [--dirty] [--archive] [<out folder>]      default: target/pack/delphi-<version>-<build>
# With --archive, also writes delphi-<version>-<target>.tar.gz and updates LATEST.json beside the release folder.
# It refuses a tree with uncommitted changes unless told --dirty, and replaces a folder only when that folder is an intact release.
# It installs and publishes nothing. Its last step tries the packed program itself.
set -eu
say() { echo "pack: $*"; }
die() { echo "pack: $*" >&2; exit 1; }

dirty="" archive="" out=""
for a in "$@"; do
  case $a in
    --dirty) dirty=1 ;;
    --archive) archive=1 ;;
    -*) echo "usage: scripts/pack.sh [--dirty] [--archive] [<out folder>]" >&2; exit 2 ;;
    *) [ -z "$out" ] || die "name one out folder only"; out=$a ;;
  esac
done
case $out in "" | /*) ;; *) out=$PWD/$out ;; esac
out=${out%/}
t0=$(date +%s)
root=$(cd "$(dirname "$0")/.." && pwd -P)
cd "$root"
command -v cargo >/dev/null 2>&1 || PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
export PATH
command -v cargo >/dev/null 2>&1 || die "cargo not found, on PATH or in ~/.cargo/bin"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/delphi-next/Cargo.toml | head -1)
grep -Fqx "## $version" CHANGES.md || die "CHANGES.md has no part headed '## $version'"
build=$(git rev-parse --short=12 HEAD)
if [ -n "$(git status --porcelain)" ]; then
  [ -n "$dirty" ] || die "there are uncommitted changes. Commit them, or pass --dirty for a folder marked as such"
  build=$build-dirty
fi
[ -n "$out" ] || out=$root/target/pack/delphi-$version-$build
if [ -L "$out" ]; then die "$out is a link; name a real folder"; fi
if [ -e "$out" ] && [ ! -f "$out/RELEASE.json" ]; then die "$out exists and was not made by this script; name another folder"; fi

say "building the program, version $version, build $build (some minutes the first time)"
# The compiler writes source paths into a program. These replace the ones of this computer; the last match wins.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
sep=$(printf '\037')
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=home${sep}--remap-path-prefix=$cargo_home=cargo${sep}--remap-path-prefix=$root=delphi"
export CARGO_PROFILE_RELEASE_STRIP=symbols CARGO_INCREMENTAL=0
cargo build --release --locked --offline -q -p delphi-next --bin delphi --example release_folder
built=${CARGO_TARGET_DIR:-$root/target}/release
tool=$built/examples/release_folder
if [ -e "$out" ]; then "$tool" check "$out" >/dev/null || die "$out is not an intact release folder, so it was left alone; name another folder"; fi

say "copying the files"
mkdir -p "$(dirname "$out")"
stage=$(mktemp -d "$out.partial.XXXXXX")
try=$(mktemp -d)
trap 'rm -rf "$stage" "$try"' EXIT
chmod 755 "$stage"
cp "$built/delphi" "$stage/delphi"
# Only files git knows (with --dirty, new ones too). Left out: the plugins' READMEs, which are notes for people who work on Delphi, and
# plugins/ENTRY.txt, which the program already holds. Of charter/ only the text the roles carry.
git ls-files -z --cached --others --exclude-standard -- roles skills dashboard plugins charter/CHARTER.md charter/CHARTER-EXCERPT.md .claude-plugin/marketplace.json .github/plugin/marketplace.json CHANGES.md RELIED-ON.md |
  while IFS= read -r -d '' f; do
    case $f in plugins/*/README.md | plugins/ENTRY.txt) continue ;; esac
    [ -e "$f" ] || continue
    mkdir -p "$stage/$(dirname "$f")"
    cp -P "$f" "$stage/$f"
  done
# A host shows the version its plugin file names.
for f in plugins/claude-code/.claude-plugin/plugin.json plugins/copilot/.claude-plugin/plugin.json plugins/antigravity/plugin.json; do
  sed "s/^\( *\"version\": \)\"[^\"]*\"/\1\"$version\"/" "$f" > "$stage/$f"
  grep -q "\"version\": \"$version\"" "$stage/$f" || die "could not put the version into $f"
done

say "looking for anything private"
private=""
look() { # <what it is> <text> [grep options]
  what=$1 text=$2; shift 2
  [ -n "$text" ] || return 0
  hits=$(cd "$stage" && LC_ALL=C grep -rlaF "$@" -e "$text" .) || [ $? -eq 1 ] || die "the search for $what failed"
  # Allow the public GitHub repository slug (e.g., jessevondoom/delphi) in the compiled binary only,
  # while still failing on any other occurrence of the account or git user name.
  if [ "$hits" = "./delphi" ] && [ "$what" = "the account name" -o "$what" = "the person's name (git)" ]; then
    extra=$(python3 - "$stage/delphi" "$text" <<'PY'
import pathlib, re, sys
data = pathlib.Path(sys.argv[1]).read_bytes()
needle = re.escape(sys.argv[2].encode("utf-8"))
hits = [m.group(0) for m in re.finditer(rb"(?i)\b" + needle + rb"(?:/delphi)?", data)]
bad = [h for h in hits if not h.lower().endswith(b"/delphi")]
print(len(bad))
PY
)
    [ "$extra" = "0" ] && hits=""
  fi
  [ -z "$hits" ] || { private=1; echo "pack: $what is in:" >&2; echo "$hits" | sed 's/^/  /' >&2; }
}
look "the home folder's path" "$HOME"
look "the path of this source tree" "$root"
look "the account name" "$(id -un)" -iw
look "the person's name (git)" "$(git config user.name || true)" -iw
look "the person's name (account)" "$(id -F 2>/dev/null || true)" -iw
look "the person's email" "$(git config user.email || true)" -i
[ -z "$private" ] || die "stopped: nothing was made"

"$tool" write "$stage" "$version" "$build" "$(date -u +%Y-%m-%d)"

say "trying the packed program through two links"
"$tool" check "$stage" | sed 's/^/pack: /'
mkdir "$try/bin" "$try/home"
ln -s "$stage" "$try/current"
ln -s ../current/delphi "$try/bin/delphi"
packed() { (cd "$try" && env -i HOME="$try/home" PATH=/usr/bin:/bin ./bin/delphi --home "$try/home" --library "$try/home/library" "$@"); }
says=$(packed --version)
case $says in *"$version, build $build, "*) say "$says" ;; *) die "--version says: $says" ;; esac
packed role list | grep -q '^verdict: ok: 12 roles served' || die "the packed program does not list twelve roles"
packed role show builder >/dev/null 2>&1 || die "the packed program does not print a role"
packed skill table >/dev/null || die "the packed program's skill table does not hold"
# Its operator dashboard: a page of a small document, made and listed.
printf '# One\n\nWords.\n' > "$try/doc.md"
printf '{"read_by": "nobody", "items": {"One": {"name": "One", "plain": "It is new."}}}' > "$try/notes.json"
packed spec review doc.md --notes notes.json >/dev/null && [ -f "$try/home/library/projects/unfiled/reviews/index.html" ] || die "the packed program does not make a spec review"
"$tool" check "$stage" >/dev/null || die "running the program changed its folder"

if [ -e "$out" ]; then rm -rf "$out"; fi
mv "$stage" "$out"
if [ -n "$archive" ]; then
  os=$(uname -s) arch=$(uname -m)
  case "$os:$arch" in
    Darwin:arm64|Darwin:aarch64) target=aarch64-apple-darwin ;;
    Darwin:x86_64) target=x86_64-apple-darwin ;;
    Linux:x86_64) target=x86_64-unknown-linux-gnu ;;
    Linux:aarch64|Linux:arm64) target=aarch64-unknown-linux-gnu ;;
    *) die "unsupported platform for --archive: $os/$arch" ;;
  esac
  parent=$(dirname "$out")
  name=$(basename "$out")
  tarball="$parent/delphi-$version-$target.tar.gz"
  COPYFILE_DISABLE=1 tar -C "$parent" -czf "$tarball" "$name"
  if command -v sha256sum >/dev/null 2>&1; then
    digest=$(sha256sum "$tarball" | awk '{print $1}')
  else
    digest=$(shasum -a 256 "$tarball" | awk '{print $1}')
  fi
  date_utc=$(date -u +%Y-%m-%d)
  python3 - "$parent/LATEST.json" "$version" "$build" "$date_utc" "$target" "$(basename "$tarball")" "$digest" <<'PY'
import json, os, pathlib, sys
path = pathlib.Path(sys.argv[1])
version, build, date_utc, target, filename, digest = sys.argv[2:]
data = json.loads(path.read_text()) if path.exists() else {}
assets = data.get("assets", {}) if data.get("version") == version and data.get("build") == build else {}
assets[target] = {"file": filename, "sha256": digest}
out = {"version": version, "build": build, "date": date_utc, "assets": dict(sorted(assets.items()))}
tmp = path.with_suffix(".json.tmp")
tmp.write_text(json.dumps(out, indent=2) + "\n")
os.replace(tmp, path)
PY
  say "archive: $tarball (sha256: $digest)"
  say "manifest: $parent/LATEST.json"
fi
say "done in $(($(date +%s) - t0)) s: $out ($(du -sh "$out" | cut -f1 | tr -d ' '), $(find "$out" -type f | wc -l | tr -d ' ') files)"
