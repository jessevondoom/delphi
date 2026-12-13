#!/bin/sh
# Install Delphi: download the release binary for this machine, check it, put it on your PATH, offer to run setup.
#
#   gh release download --repo jessevondoom/delphi --pattern install.sh --output - | sh
#   (without gh, when GitHub holds the release's build record: curl -fsSL https://github.com/jessevondoom/delphi/releases/latest/download/install.sh | sh)
#
# Options (as arguments after `sh -s --`, or as environment variables):
#   --version vX.Y.Z   (DELPHI_VERSION)      install that release instead of the latest
#   --dir DIR          (DELPHI_INSTALL_DIR)  install into DIR (default: ~/.local/bin)
#   --no-setup                               do not offer to run `delphi setup` afterwards
#   --no-app           (DELPHI_NO_APP=1)     on macOS, do not install the desktop app in ~/Applications
#                                            (`delphi app opt-out` makes that last: the file <home>/app/opt-out, home being
#                                            $DELPHI_HOME or ~/.delphi, is looked for here and by `delphi update`)
# Maintainers / mirrors: DELPHI_API (releases API base) and DELPHI_DOWNLOAD (asset base URL) override the defaults.
# A fork: DELPHI_REPO=owner/repo installs that GitHub repository's releases instead (specs/074 section 11). The checksum and
# the build record are then that repository's, so you are trusting it and not the project.
#
# A private repository needs the `gh` CLI signed in (or GH_TOKEN set): it supplies the credentials for the lookup and the
# download. The token is never printed and never sent to a DELPHI_API / DELPHI_DOWNLOAD mirror.
#
# The download is checked against its published SHA-256, then against GitHub's build record for it: verified with gh
# when gh is signed in, or looked up without it. The program is not run until one of these passes. Otherwise the install
# stops; DELPHI_SKIP_ATTESTATION=1 accepts the checksum alone.
set -eu

PROJECT_REPO="jessevondoom/delphi"
REPO="${DELPHI_REPO:-$PROJECT_REPO}"
if [ "$REPO" != "$PROJECT_REPO" ]; then
  # owner/repo and nothing else: it is used in URLs and handed to gh.
  printf '%s' "$REPO" | grep -Eq '^[A-Za-z0-9_][A-Za-z0-9._-]{0,99}/[A-Za-z0-9_][A-Za-z0-9._-]{0,99}$' || { printf 'install.sh: DELPHI_REPO must be a GitHub owner/repo\n' >&2; exit 1; }
  printf 'install.sh: WARNING: installing from %s (DELPHI_REPO), not from %s. Its releases, checksums and attestations are that repository'"'"'s own\n' "$REPO" "$PROJECT_REPO" >&2
fi
API="${DELPHI_API:-https://api.github.com/repos/$REPO}"
DOWNLOAD="${DELPHI_DOWNLOAD:-https://github.com/$REPO/releases/download}"
# Every request is HTTPS-only. A mirror override must be HTTPS too (plain http only with DELPHI_INSECURE_TEST=1,
# for local testing), and says so loudly.
PROTO="=https"
if [ -n "${DELPHI_API:-}${DELPHI_DOWNLOAD:-}" ]; then
  printf 'install.sh: WARNING: using a custom release source (DELPHI_API / DELPHI_DOWNLOAD)\n' >&2
  case "$API$DOWNLOAD" in
    http://*|*http://*) [ "${DELPHI_INSECURE_TEST:-0}" = "1" ] || { printf 'install.sh: custom sources must be https\n' >&2; exit 1; }; PROTO="=http,https" ;;
  esac
fi
fetch() { curl -fsSL --proto "$PROTO" --tlsv1.2 "$@"; }
# GitHub credentials come from gh (which honours GH_TOKEN / GITHUB_TOKEN), and only for the project's own repository.
GH_OK=0
if command -v gh >/dev/null 2>&1 && { [ -n "${GH_TOKEN:-}${GITHUB_TOKEN:-}" ] || gh auth status >/dev/null 2>&1; }; then GH_OK=1; fi
USE_GH=$GH_OK
[ -z "${DELPHI_API:-}${DELPHI_DOWNLOAD:-}" ] || USE_GH=0   # a mirror is read as named, with no credentials
HINT='if the repository is private, run `gh auth login` (or set GH_TOKEN); in an organization with SAML single sign-on, authorize the token for it'

VERSION="${DELPHI_VERSION:-}"
DIR="${DELPHI_INSTALL_DIR:-$HOME/.local/bin}"
SETUP=1
APP=1
[ "${DELPHI_NO_APP:-0}" != "1" ] || APP=0

say() { printf '%s\n' "$*"; }
die() { printf 'install.sh: %s\n' "$*" >&2; exit 1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --version) [ $# -ge 2 ] || die "--version needs a value"; VERSION="$2"; shift 2 ;;
    --dir) [ $# -ge 2 ] || die "--dir needs a value"; DIR="$2"; shift 2 ;;
    --no-setup) SETUP=0; shift ;;
    --no-app) APP=0; shift ;;
    -h|--help) sed -n "2,23p" "$0" 2>/dev/null || true; exit 0 ;;
    *) die "unknown option: $1" ;;
  esac
done

command -v curl >/dev/null 2>&1 || die "curl is required"
command -v tar >/dev/null 2>&1 || die "tar is required"

os="$(uname -s)"; arch="$(uname -m)"
case "$os/$arch" in
  Darwin/arm64) target="aarch64-apple-darwin" ;;
  Darwin/x86_64) target="x86_64-apple-darwin" ;;
  Linux/x86_64) target="x86_64-unknown-linux-gnu" ;;
  Linux/aarch64|Linux/arm64) target="aarch64-unknown-linux-gnu" ;;
  *) die "no build for $os/$arch (macOS and Linux on x86_64 or arm64 are supported)" ;;
esac

if [ -z "$VERSION" ]; then
  say "Finding the latest release..."
  if [ "$USE_GH" -eq 1 ]; then
    VERSION="$(gh api "repos/$REPO/releases/latest" --jq .tag_name 2>/dev/null || true)"
  else
    VERSION="$(fetch "$API/releases/latest" 2>/dev/null | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1 || true)"
  fi
  [ -n "$VERSION" ] || die "could not find the latest release (is anything published yet? $HINT)"
fi
case "$VERSION" in *[!A-Za-z0-9.+-]*) die "DELPHI_VERSION has characters a version cannot have" ;; esac
case "$VERSION" in v*) ;; *) VERSION="v$VERSION" ;; esac
printf '%s' "$VERSION" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9.]+)?$' || die "odd version string: $VERSION (expected vMAJOR.MINOR.PATCH)"

name="delphi-$VERSION-$target.tar.gz"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM

say "Downloading $name ..."
if [ "$USE_GH" -eq 1 ]; then
  gh release download "$VERSION" --repo "$REPO" --pattern "$name" --dir "$tmp" >/dev/null 2>&1 || die "download failed: $name ($HINT)"
  [ -f "$tmp/$name.sha256" ] || gh release download "$VERSION" --repo "$REPO" --pattern "$name.sha256" --dir "$tmp" >/dev/null 2>&1 || die "the checksum file is missing; refusing to install without it"
else
  fetch -o "$tmp/$name" "$DOWNLOAD/$VERSION/$name" || die "download failed: $DOWNLOAD/$VERSION/$name ($HINT)"
  fetch -o "$tmp/$name.sha256" "$DOWNLOAD/$VERSION/$name.sha256" || die "the checksum file is missing; refusing to install without it"
fi

want="$(cut -d' ' -f1 "$tmp/$name.sha256" | tr 'A-F' 'a-f')"
if command -v sha256sum >/dev/null 2>&1; then got="$(sha256sum "$tmp/$name" | cut -d' ' -f1)"
elif command -v shasum >/dev/null 2>&1; then got="$(shasum -a 256 "$tmp/$name" | cut -d' ' -f1)"
else die "need sha256sum or shasum to verify the download"; fi
[ "${#want}" -eq 64 ] && [ "$want" = "$got" ] || die "checksum mismatch (wanted $want, got $got); nothing was installed"
say "Checksum OK."

# The checksum only proves the download is intact: it comes from the same place as the file. The real check is GitHub's
# build record for this file, made by this repository's release workflow. With gh signed in, gh verifies the record's
# signature; a record that does not verify stops the install, and DELPHI_SKIP_ATTESTATION=1 cannot get past it. Without
# gh, the record is looked up on api.github.com itself (never a mirror) and its statement is read: it must name this exact
# file, this repository's release workflow and this release's tag. That is a lookup, not a signature check. The program is
# not run, not even for --version, until CHECK is attested, recorded or skipped; every refusal comes before unpacking.
CHECK=none
WHY=""
refuse() {
  case "$1" in
    no-record) r="GitHub has no build record for this file, so this release cannot be checked"; c="Install a release that has one (the latest usually does), or, for a private copy of Delphi whose plan cannot make build records, use the option below." ;;
    unreadable) r="GitHub's answer could not be read on this machine"; c="Install gh and run gh auth login, then run this again." ;;
    rate-limit) r="GitHub allows 60 lookups an hour from one address without signing in, and that limit was reached"; c="Wait an hour, or install gh and run gh auth login, then run this again." ;;
    *) r="GitHub could not be asked"; c="Check the connection and run this again, or install gh and run gh auth login." ;;
  esac
  die "Who built this download cannot be checked: $r. $c Or run it again with DELPHI_SKIP_ATTESTATION=1 to install on the checksum alone. Nothing was installed."
}
# A small JSON reader (no jq): one `path<TAB>type:value` line per value, array indices in the path, a key that is not plain
# letters, digits, `_`, `$` or `-` written as ["key"] so it cannot pose as nesting. Malformed input prints nothing and fails.
JSONFLAT='
BEGIN { for (i = 1; i < 32; i++) ctrl = ctrl sprintf("%c", i) }
{ doc = doc $0 "\n" }
function out(p, v) { buf = buf p "\t" v "\n" }
function ws(   c) { while (pos <= n) { c = substr(doc, pos, 1); if (c == " " || c == "\t" || c == "\n" || c == "\r") pos++; else break } }
function str(   s, c, e, h) {
  s = ""; pos++
  while (pos <= n) {
    c = substr(doc, pos, 1)
    if (c == "\"") { pos++; return s }
    if (c == "\\") {
      e = substr(doc, pos + 1, 1)
      if (e == "/") { s = s "/"; pos += 2 }
      else if (e == "\"" || e == "\\" || e == "b" || e == "f" || e == "n" || e == "r" || e == "t") { s = s "\\" e; pos += 2 }
      else if (e == "u") { h = substr(doc, pos + 2, 4); if (h !~ /^[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]$/) { bad = 1; return "" } s = s "\\u" h; pos += 6 }
      else { bad = 1; return "" }
    } else if (index(ctrl, c)) { bad = 1; return "" }
    else { s = s c; pos++ }
  }
  bad = 1; return ""
}
function key(k) { if (k ~ /^[A-Za-z0-9_$-]+$/) return "." k; return "[\"" k "\"]" }
function value(p, d,   c, k, i) {
  if (bad) return
  if (d > 64) { bad = 1; return }
  ws(); c = substr(doc, pos, 1)
  if (c == "{") {
    out(p, "o:"); pos++; ws()
    if (substr(doc, pos, 1) == "}") { pos++; return }
    while (!bad) {
      ws(); if (substr(doc, pos, 1) != "\"") { bad = 1; return }
      k = str(); if (bad) return
      ws(); if (substr(doc, pos, 1) != ":") { bad = 1; return }
      pos++; value(p key(k), d + 1); if (bad) return
      ws(); c = substr(doc, pos, 1)
      if (c == ",") pos++; else if (c == "}") { pos++; return } else { bad = 1; return }
    }
  } else if (c == "[") {
    out(p, "a:"); pos++; ws()
    if (substr(doc, pos, 1) == "]") { pos++; return }
    for (i = 0; !bad; i++) {
      value(p "[" i "]", d + 1); if (bad) return
      ws(); c = substr(doc, pos, 1)
      if (c == ",") pos++; else if (c == "]") { pos++; return } else { bad = 1; return }
    }
  } else if (c == "\"") { k = str(); if (!bad) out(p, "s:" k) }
  else if (substr(doc, pos, 4) == "true") { pos += 4; out(p, "b:true") }
  else if (substr(doc, pos, 5) == "false") { pos += 5; out(p, "b:false") }
  else if (substr(doc, pos, 4) == "null") { pos += 4; out(p, "z:null") }
  else if (match(substr(doc, pos, 64), /^-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?/)) { out(p, "n:" substr(doc, pos, RLENGTH)); pos += RLENGTH }
  else bad = 1
}
END { n = length(doc); pos = 1; bad = 0; value("", 0); ws(); if (bad || pos <= n) exit 1; printf "%s", buf }
'
# The one value at an exact path of a flattened file; fails when the path is absent or appears more than once.
TAB="$(printf '\t')"
one() { awk -F "$TAB" -v p="$2" '$1 == p { n++; v = $2 } END { if (n != 1) exit 1; print v }' "$1"; }
# Read one record: found, mismatch, absent (another file's record) or unreadable.
record() {
  i="$1"; o="$tmp/outer.tsv"; st="$tmp/statement.json"; sf="$tmp/statement.tsv"
  pt="$(one "$o" ".attestations[$i].bundle.dsseEnvelope.payloadType")" || { echo unreadable; return; }
  pl="$(one "$o" ".attestations[$i].bundle.dsseEnvelope.payload")" || { echo unreadable; return; }
  [ "$pt" = "s:application/vnd.in-toto+json" ] || { echo unreadable; return; }
  case "$pl" in s:*[!A-Za-z0-9+/=]*|s:) echo unreadable; return ;; s:*) ;; *) echo unreadable; return ;; esac
  printf '%s' "${pl#s:}" | base64 "$B64" > "$st" 2>/dev/null || { echo unreadable; return; }
  awk "$JSONFLAT" "$st" > "$sf" 2>/dev/null || { echo unreadable; return; }
  [ "$(one "$sf" ".predicateType")" = "s:https://slsa.dev/provenance/v1" ] || { echo unreadable; return; }
  [ "$(one "$sf" ".subject")" = "a:" ] || { echo unreadable; return; }
  awk -F "$TAB" -v d="s:$got" '$1 ~ /^\.subject\[[0-9]+\]\.digest\.sha256$/ { n[$1]++; if ($2 == d) hit[$1] = 1 } END { r = 1; for (k in hit) { if (n[k] != 1) exit 2; r = 0 } exit r }' "$sf" && hit=0 || hit=$?
  [ "$hit" -ne 2 ] || { echo unreadable; return; }
  [ "$hit" -eq 0 ] || { echo absent; return; }
  w=".predicate.buildDefinition.externalParameters.workflow"
  wp="$(one "$sf" "$w.path")" && wr="$(one "$sf" "$w.repository")" && wf="$(one "$sf" "$w.ref")" || { echo unreadable; return; }
  case "$wp" in s:*) ;; *) echo unreadable; return ;; esac
  case "$wr" in s:*) ;; *) echo unreadable; return ;; esac
  case "$wf" in s:*) ;; *) echo unreadable; return ;; esac
  wr="$(printf '%s' "$wr" | tr 'A-Z' 'a-z')"
  if [ "$wp" = "s:.github/workflows/release.yml" ] && [ "$wr" = "s:https://github.com/$(printf '%s' "$REPO" | tr 'A-Z' 'a-z')" ] && [ "$wf" = "s:refs/tags/$VERSION" ]; then
    echo found
  else
    echo mismatch
  fi
}
# The lookup without gh: always api.github.com, HTTPS only, no credentials (-q: no ~/.curlrc), the HTTP status kept.
lookup() {
  code="$(curl -q -sS --proto '=https' --tlsv1.2 -H 'Accept: application/vnd.github+json' -o "$tmp/record.json" -w '%{http_code}' \
    "https://api.github.com/repos/$REPO/attestations/sha256:$got" 2>/dev/null)" || code=000
  case "$code" in
    200) ;;
    404) echo absent; return ;;
    403|429) if grep -qi 'rate limit' "$tmp/record.json" 2>/dev/null; then echo rate-limit; else echo unavailable; fi; return ;;
    *) echo unavailable; return ;;
  esac
  command -v awk >/dev/null 2>&1 || { echo unreadable; return; }
  B64=""
  for f in -d -D; do
    if [ "$(printf 'YQ==' | base64 "$f" 2>/dev/null)" = a ]; then B64="$f"; break; fi
  done
  [ -n "$B64" ] || { echo unreadable; return; }
  awk "$JSONFLAT" "$tmp/record.json" > "$tmp/outer.tsv" 2>/dev/null || { echo unreadable; return; }
  [ "$(one "$tmp/outer.tsv" ".attestations")" = "a:" ] || { echo unreadable; return; }
  best=absent
  for i in $(awk -F "$TAB" '$1 ~ /^\.attestations\[[0-9]+\]$/ { sub(/^\.attestations\[/, "", $1); sub(/\]$/, "", $1); print $1 }' "$tmp/outer.tsv"); do
    case "$(record "$i")" in
      found) echo found; return ;;
      mismatch) best=mismatch ;;
      unreadable) [ "$best" = mismatch ] || best=unreadable ;;
    esac
  done
  echo "$best"
}
if [ "${DELPHI_INSECURE_TEST:-0}" = "1" ]; then
  say "WARNING: DELPHI_INSECURE_TEST=1, so the attestation is not checked."; CHECK=skipped
elif [ "$GH_OK" -eq 1 ]; then
  # Three outcomes told apart by gh's exit status, its output and its error text: records, no record, could not ask.
  n="$(gh api "repos/$REPO/attestations/sha256:$got" --jq '.attestations | length' 2>"$tmp/gh.err")" && rc=0 || rc=$?
  if [ "$rc" -eq 0 ] && [ "$n" -gt 0 ] 2>/dev/null; then
    gh attestation verify "$tmp/$name" --repo "$REPO" --signer-workflow "$REPO/.github/workflows/release.yml" >/dev/null 2>&1 \
      || die "the build-provenance attestation did not verify; this download was not built by the release workflow. Nothing was installed."
    say "Attestation OK (built by the release workflow)."; CHECK=attested
  elif [ "$rc" -eq 0 ] && [ "$n" = 0 ]; then WHY=no-record
  elif grep -q 'HTTP 404' "$tmp/gh.err" 2>/dev/null; then WHY=no-record
  else WHY=unavailable
  fi
  if [ "$CHECK" = none ]; then
    if [ "${DELPHI_SKIP_ATTESTATION:-0}" = "1" ]; then
      say "WARNING: DELPHI_SKIP_ATTESTATION=1, so only the checksum was verified. It cannot tell you who built this file."; CHECK=skipped
    else
      refuse "$WHY"
    fi
  fi
elif [ "${DELPHI_SKIP_ATTESTATION:-0}" = "1" ]; then
  say "WARNING: DELPHI_SKIP_ATTESTATION=1, so only the checksum was verified. It cannot tell you who built this file."; CHECK=skipped
else
  case "$(lookup)" in
    found) say "Build record found: GitHub holds a record that this repository's release workflow built this exact file for $VERSION. (Looked up without the gh CLI: the record's own signature was not checked on this machine.)"; CHECK=recorded ;;
    mismatch) die "GitHub holds a build record for this file, but it does not say this repository's release workflow built it for $VERSION. Nothing was installed." ;;
    absent) refuse no-record ;;
    unreadable) refuse unreadable ;;
    rate-limit) refuse rate-limit ;;
    *) refuse unavailable ;;
  esac
fi
case "$CHECK" in attested|recorded|skipped) ;; *) die "who built this download was not checked; nothing was installed" ;; esac

# Extract exactly two paths (the program and its full-screen console), and only if they are regular files. Only now is the
# program run, for the first time.
tar -xzf "$tmp/$name" -C "$tmp" "delphi-$VERSION-$target/delphi" || die "the archive has no delphi executable"
bin="$tmp/delphi-$VERSION-$target/delphi"
[ -f "$bin" ] && [ ! -L "$bin" ] || die "the archive's delphi is not a regular file"
"$bin" --version >/dev/null 2>&1 || die "the downloaded binary does not run on this machine"
# Older releases have no console; the program then falls back to its inline one.
ui=""
if tar -xzf "$tmp/$name" -C "$tmp" "delphi-$VERSION-$target/delphi-ui" 2>/dev/null; then
  ui="$tmp/delphi-$VERSION-$target/delphi-ui"
  [ -f "$ui" ] && [ ! -L "$ui" ] || die "the archive's delphi-ui is not a regular file"
fi

mkdir -p "$DIR"
[ ! -L "$DIR/delphi" ] || die "$DIR/delphi is a symlink; remove it first"
stage="$(mktemp "$DIR/.delphi.XXXXXX")"
trap 'rm -rf "$tmp"; rm -f "$stage"' EXIT INT TERM
cp "$bin" "$stage" || die "could not copy the binary into $DIR"
chmod 755 "$stage" || die "could not make the binary executable"
mv -f "$stage" "$DIR/delphi" || die "could not move the binary into place"
if [ -n "$ui" ]; then
  [ ! -L "$DIR/delphi-ui" ] || die "$DIR/delphi-ui is a symlink; remove it first"
  stage_ui="$(mktemp "$DIR/.delphi-ui.XXXXXX")"
  trap 'rm -rf "$tmp"; rm -f "$stage" "$stage_ui"' EXIT INT TERM
  cp "$ui" "$stage_ui" && chmod 755 "$stage_ui" && mv -f "$stage_ui" "$DIR/delphi-ui" || die "could not install delphi-ui into $DIR"
fi
say "Installed $("$DIR/delphi" --version) to $DIR/delphi"

# The desktop app (specs/122 section 3), on macOS only: from the same archive, so it passed the same checks. A release from
# before it has none. It goes to ~/Applications, where `delphi app` and `delphi update` look; nothing here starts it.
OPT_OUT="${DELPHI_HOME:-$HOME/.delphi}/app/opt-out"
if [ "$os" = Darwin ] && [ "$APP" -eq 1 ] && { [ -e "$OPT_OUT" ] || [ -L "$OPT_OUT" ]; }; then
  say "Leaving the desktop app alone: $OPT_OUT exists (\`delphi app opt-in\` removes it)."
  APP=0
fi
if [ "$os" = Darwin ] && [ "$APP" -eq 1 ]; then
  top="delphi-$VERSION-$target"
  if tar -tzf "$tmp/$name" "$top/Delphi.app/Contents/MacOS/delphi-app" >/dev/null 2>&1; then
    tar -xzf "$tmp/$name" -C "$tmp" "$top/Delphi.app" || die "could not unpack the desktop app (the program is installed)"
    src="$tmp/$top/Delphi.app"
    [ -d "$src" ] && [ ! -L "$src" ] || die "the archive's Delphi.app is not a folder; the app was not installed (the program is)"
    [ -z "$(find "$src" ! -type f ! -type d)" ] || die "the archive's Delphi.app holds something that is neither a file nor a folder; the app was not installed (the program is)"
    exe="$src/Contents/MacOS/delphi-app"
    [ -f "$exe" ] && [ ! -L "$exe" ] && [ -x "$exe" ] || die "the archive's Delphi.app has no runnable delphi-app; the app was not installed (the program is)"
    apps="$HOME/Applications"
    if [ -L "$apps/Delphi.app" ] || { [ -e "$apps/Delphi.app" ] && [ ! -d "$apps/Delphi.app" ]; }; then
      say "$apps/Delphi.app is not a folder (a link?), so the desktop app there was left as it is."
    else
      mkdir -p "$apps" || die "could not make $apps for the desktop app (the program is installed)"
      stage_app="$apps/.delphi-app-new.$$"; old_app="$apps/.delphi-app-old.$$"
      trap 'rm -rf "$tmp" "$stage_app"; rm -f "$stage" "${stage_ui:-}"' EXIT INT TERM
      rm -rf "$stage_app" "$old_app"
      cp -R "$src" "$stage_app" && chmod -R go-w "$stage_app" || die "could not copy the desktop app into $apps (the program is installed)"
      if [ -d "$apps/Delphi.app" ]; then mv "$apps/Delphi.app" "$old_app" || die "could not move the installed desktop app aside"; fi
      mv "$stage_app" "$apps/Delphi.app" || { [ ! -d "$old_app" ] || mv "$old_app" "$apps/Delphi.app"; die "could not move the desktop app into place; the installed one was left"; }
      rm -rf "$old_app"
      say "Installed the desktop app to $apps/Delphi.app (\`delphi app\`, in a terminal, starts it)."
      [ ! -e /Applications/Delphi.app ] || say "Note: /Applications/Delphi.app is also installed and \`delphi app\` starts it first; remove it, or set DELPHI_APP=$apps/Delphi.app/Contents/MacOS/delphi-app"
    fi
  fi
fi

case ":$PATH:" in
  *":$DIR:"*) ;;
  *) say ""; say "$DIR is not on your PATH. Add this line to your shell profile (~/.zshrc or ~/.bashrc):"; printf '  export PATH="%s:$PATH"\n' "$DIR" ;;
esac

say ""; say "To use Delphi from another coding tool: delphi connect claude-code (or copilot, codex, agy, gemini)."

if [ "$SETUP" -eq 1 ] && ( : < /dev/tty ) 2>/dev/null; then
  printf '\nRun `delphi` now to finish setting up? [Y/n] ' > /dev/tty
  read -r answer < /dev/tty || answer=""
  case "$answer" in n|N|no|No) say "Run \`delphi\` in any directory whenever you are ready." ;; *) "$DIR/delphi" < /dev/tty || say "Setup did not finish; run \`delphi\` again when you are ready." ;; esac
else
  say ""; say "Next: run \`delphi\` in any directory."
fi
