#!/bin/bash
# Prepare a local release (GOV-21): verifies a clean commit on the release branch,
# checks version files and changelog heading against a configured scheme (semver, calver, or custom),
# pins HEAD across gate and pack, verifies archive SHA-256 against the manifest,
# creates a local annotated tag, and prints (never runs) publish commands.
#
#   scripts/release.sh [--dry-run | --plan] [--config <file>] [--skip-gate] [--no-tag]
#                      (--ares-receipt <path> | --waive-ares "<reason>")
#
# A release needs a fresh-read Ares review (W-10), shown by one of:
#   --ares-receipt <path>    review receipt file (or ARES_RECEIPT=<path>) that names Ares or
#                            red-team and the short HEAD SHA (first 7 characters);
#                            keep it outside the tree or ignored, as the tree must be clean
#   --waive-ares "<reason>"  explicit operator waiver; the reason must be non-empty and
#                            must not start with '-'
# A valid receipt wins over a waiver. With neither, exit 2 (--dry-run only reports it).
#
# With no config file (default: spec/release.toml), built-in Delphi defaults apply.
set -eu

die() { echo "release: $1" >&2; [ -n "${2:-}" ] && echo "next: $2" >&2; exit 1; }
say() { echo "release: $*"; }

dry_run=0
skip_gate=0
no_tag=0
config=""
ares_receipt=${ARES_RECEIPT:-}
waive_reason=""

# Ares gate failures exit 2.
ares_fail() {
  echo "release: $1" >&2
  echo 'next: pass --ares-receipt <path> (or set ARES_RECEIPT) with an Ares fresh-read receipt naming Ares or red-team and the short HEAD SHA, or, on the operator'\''s word only, --waive-ares "<reason>"' >&2
  exit 2
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --dry-run|--plan) dry_run=1 ;;
    --skip-gate) skip_gate=1 ;;
    --no-tag) no_tag=1 ;;
    --config)
      shift
      [ "$#" -gt 0 ] || die "--config requires a path" "pass --config spec/release.toml"
      config="$1"
      ;;
    --ares-receipt)
      shift
      [ "$#" -gt 0 ] && [ -n "$1" ] || ares_fail "--ares-receipt requires a path"
      ares_receipt="$1"
      ;;
    --waive-ares)
      shift
      [ "$#" -gt 0 ] || ares_fail "--waive-ares requires a reason"
      case "$1" in
        -*) ares_fail "--waive-ares requires a reason, not an option: $1" ;;
      esac
      waive_reason=$(printf '%s' "$1" | tr '[:space:]' ' ')
      case "$waive_reason" in
        *[![:space:]]*) ;;
        *) ares_fail "--waive-ares requires a non-empty reason" ;;
      esac
      ;;
    --help|-h)
      sed -n '2,/^set -eu/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) die "unknown option: $1" "run scripts/release.sh --help" ;;
  esac
  shift
done

# Ares fresh-read gate (W-10). Checked before the cd below, so a relative path means the caller's folder.
ares_status=""
head_short=$(git rev-parse HEAD 2>/dev/null | cut -c1-7)
receipt_valid() {
  [ -n "$head_short" ] && [ -f "$ares_receipt" ] && [ -s "$ares_receipt" ] &&
    grep -qiwE 'ares|red[ _-]?team' "$ares_receipt" &&
    grep -qiF "$head_short" "$ares_receipt"
}
if [ -n "$ares_receipt" ] && receipt_valid; then
  ares_status="Ares gate satisfied by review receipt: $ares_receipt"
elif [ -n "$waive_reason" ]; then
  ares_status="Ares gate satisfied by operator waiver: $waive_reason"
elif [ "$dry_run" -eq 0 ]; then
  [ -z "$ares_receipt" ] || ares_fail "Ares receipt is missing, empty, lacks an Ares/red-team marker or does not name HEAD ${head_short:-unknown}: $ares_receipt"
  ares_fail "no Ares fresh-read review receipt or waiver"
fi

root=$(CDPATH= cd "$(git rev-parse --show-toplevel)" && pwd -P) || exit 2
CDPATH= cd "$root" || exit 2
common=$(CDPATH= cd "$(git rev-parse --git-common-dir)" && pwd -P) || exit 2

if [ -z "$config" ]; then
  if [ -f "$root/spec/release.toml" ]; then
    config="$root/spec/release.toml"
  fi
fi

# Resolve and validate config + preflight metadata via Python (stdlib tomllib on 3.11+, zero extra deps).
plan_json=$(python3 - "$root" "$config" <<'PY'
import json, pathlib, re, sys

root = pathlib.Path(sys.argv[1])
cfg_path = sys.argv[2]

cfg = {
    "project": {"name": "delphi", "branch": "main"},
    "version": {
        "scheme": "semver",
        "allow_prerelease": True,
        "allow_build": False,
        "tag_template": "v{version}",
        "files": [{"path": "crates/delphi-next/Cargo.toml", "regex": r'^version = "([^"]+)"'}],
    },
    "changelog": {"path": "CHANGES.md", "heading_template": "## {version}"},
    "steps": {"gate": ["scripts/gate.sh"], "pack": ["scripts/pack.sh", "--archive"]},
    "artifacts": {"manifest": "target/pack/LATEST.json", "verify_manifest_sha256": True},
}

def deep_merge(dst, src):
    for k, v in src.items():
        if isinstance(v, dict) and isinstance(dst.get(k), dict):
            deep_merge(dst[k], v)
        else:
            dst[k] = v

if cfg_path:
    p = pathlib.Path(cfg_path)
    if not p.is_file():
        print(f"config file not found: {p}", file=sys.stderr)
        sys.exit(1)
    try:
        import tomllib
        parsed_cfg = tomllib.loads(p.read_text(encoding="utf-8"))
    except ModuleNotFoundError:
        import ast
        def parse_simple_toml(text):
            root_d = {}
            cur = root_d
            for raw in text.splitlines():
                line = raw.strip()
                if not line or line.startswith("#"):
                    continue
                if line.startswith("[[") and line.endswith("]]"):
                    parts = line[2:-2].strip().split(".")
                    d = root_d
                    for k in parts[:-1]:
                        d = d.setdefault(k, {})
                    lst = d.setdefault(parts[-1], [])
                    item = {}
                    lst.append(item)
                    cur = item
                    continue
                if line.startswith("[") and line.endswith("]"):
                    parts = line[1:-1].strip().split(".")
                    d = root_d
                    for k in parts:
                        d = d.setdefault(k, {})
                    cur = d
                    continue
                if "=" in line:
                    k, v = line.split("=", 1)
                    k, v = k.strip(), v.strip()
                    if v in ("true", "false"):
                        val = (v == "true")
                    elif v.startswith("[") and v.endswith("]"):
                        val = ast.literal_eval(v)
                    elif (v.startswith('"') and v.endswith('"')) or (v.startswith("'") and v.endswith("'")):
                        val = ast.literal_eval(v)
                    else:
                        val = v
                    cur[k] = val
            return root_d
        parsed_cfg = parse_simple_toml(p.read_text(encoding="utf-8"))
    deep_merge(cfg, parsed_cfg)

project = cfg["project"]["name"]
branch = cfg["project"]["branch"]
vcfg = cfg["version"]
scheme = vcfg.get("scheme", "semver")
vfiles = vcfg.get("files", [])
if not vfiles:
    print("version.files must list at least one file", file=sys.stderr)
    sys.exit(1)

found_versions = []
for entry in vfiles:
    fpath = root / entry["path"]
    if not fpath.is_file():
        print(f"version file not found: {entry['path']}", file=sys.stderr)
        sys.exit(1)
    pat = re.compile(entry["regex"], re.MULTILINE)
    m = pat.search(fpath.read_text(encoding="utf-8"))
    if not m or m.lastindex is None:
        print(f"could not extract version from {entry['path']} using {entry['regex']}", file=sys.stderr)
        sys.exit(1)
    found_versions.append((entry["path"], m.group(1)))

version = found_versions[0][1]
for path_label, v in found_versions[1:]:
    if v != version:
        print(f"version mismatch: {found_versions[0][0]} has {version}, {path_label} has {v}", file=sys.stderr)
        sys.exit(1)

def validate_version(ver):
    if scheme == "semver":
        pre = r"(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?" if vcfg.get("allow_prerelease", True) else ""
        bld = r"(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?" if vcfg.get("allow_build", False) else ""
        rx = rf"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*){pre}{bld}$"
        return bool(re.match(rx, ver))
    if scheme == "calver":
        pat = vcfg.get("pattern", "")
        if not pat:
            print("version.pattern is required for scheme = 'calver'", file=sys.stderr)
            sys.exit(1)
        esc = re.escape(pat)
        tokens = {
            "YYYY": r"[0-9]{4}",
            "YY": r"[0-9]{2}",
            "MM": r"(?:0[1-9]|1[0-2])",
            "DD": r"(?:0[1-9]|[12][0-9]|3[01])",
            "MICRO": r"(?:0|[1-9][0-9]*)",
            "PRERELEASE": r"(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?",
        }
        rx = esc
        for tok, rep in tokens.items():
            rx = rx.replace(re.escape(tok), rep)
        return bool(re.match(rf"^{rx}$", ver))
    if scheme == "custom":
        rx = vcfg.get("regex", "")
        if not rx:
            print("version.regex is required for scheme = 'custom'", file=sys.stderr)
            sys.exit(1)
        try:
            compiled = re.compile(rf"^(?:{rx})$")
        except re.error as exc:
            print(f"invalid version.regex: {exc}", file=sys.stderr)
            sys.exit(1)
        return bool(compiled.match(ver))
    print(f"unsupported version.scheme: {scheme} (use semver, calver or custom)", file=sys.stderr)
    sys.exit(1)

if not validate_version(version):
    print(f"version '{version}' does not match scheme '{scheme}'", file=sys.stderr)
    sys.exit(1)

tag = vcfg.get("tag_template", "v{version}").format(version=version, project=project)

cl = cfg.get("changelog", {})
cl_path = cl.get("path", "")
if cl_path:
    heading = cl.get("heading_template", "## {version}").format(version=version, project=project)
    cl_file = root / cl_path
    if not cl_file.is_file():
        print(f"changelog file not found: {cl_path}", file=sys.stderr)
        sys.exit(1)
    if heading not in cl_file.read_text(encoding="utf-8").splitlines():
        print(f"{cl_path} has no line matching '{heading}'", file=sys.stderr)
        sys.exit(1)

out = {
    "project": project,
    "branch": branch,
    "scheme": scheme,
    "version": version,
    "tag": tag,
    "gate": cfg.get("steps", {}).get("gate", []),
    "pack": cfg.get("steps", {}).get("pack", []),
    "manifest": cfg.get("artifacts", {}).get("manifest", ""),
    "verify_manifest_sha256": bool(cfg.get("artifacts", {}).get("verify_manifest_sha256", True)),
}
print(json.dumps(out))
PY
) || die "preflight config/version validation failed" "fix the error above and run scripts/release.sh again"

eval_field() {
  python3 -c 'import json, sys; d=json.loads(sys.argv[1]); v=d[sys.argv[2]]; print(v if isinstance(v, str) else "")' "$plan_json" "$1"
}
project=$(eval_field project)
expected_branch=$(eval_field branch)
scheme=$(eval_field scheme)
version=$(eval_field version)
tag=$(eval_field tag)
manifest=$(eval_field manifest)

# Validate tag name with git.
git check-ref-format "refs/tags/$tag" >/dev/null 2>&1 || die "invalid git tag name: $tag" "fix version.tag_template"

# Preflight git state.
cur_branch=$(git symbolic-ref --quiet --short HEAD 2>/dev/null || true)
[ "$cur_branch" = "$expected_branch" ] || die "branch is '${cur_branch:-detached}', expected '$expected_branch'" "switch to $expected_branch before releasing"
dirty=$(git status --porcelain | head -5)
[ -z "$dirty" ] || { printf '%s\n' "$dirty" >&2; die "working tree has uncommitted changes" "commit or remove them before releasing"; }
if git rev-parse --verify --quiet "refs/tags/$tag" >/dev/null; then
  die "tag '$tag' already exists locally" "bump the version or choose another tag; never overwrite a release tag"
fi

head_sha=$(git rev-parse HEAD)

if [ "$dry_run" -eq 1 ]; then
  say "dry-run plan (nothing written, no tag created):"
  say "${ares_status:-Ares gate NOT satisfied: a real release would exit 2}"
  python3 - "$plan_json" "$head_sha" "$skip_gate" "$no_tag" <<'PY'
import json, sys
d = json.loads(sys.argv[1])
head, skip_gate, no_tag = sys.argv[2], sys.argv[3] == "1", sys.argv[4] == "1"
print(f"  project:  {d['project']}")
print(f"  branch:   {d['branch']} (HEAD {head[:12]})")
print(f"  version:  {d['version']} (scheme: {d['scheme']})")
print(f"  tag:      {d['tag']} ({'skipped (--no-tag)' if no_tag else 'local annotated tag'})")
print(f"  gate:     {'skipped (--skip-gate)' if skip_gate else ' '.join(d['gate']) or 'none'}")
print(f"  pack:     {' '.join(d['pack']) or 'none'}")
print(f"  manifest: {d['manifest'] or 'none'} (verify sha256: {d['verify_manifest_sha256']})")
print("  publish:  never executed automatically")
PY
  exit 0
fi

# Portable mkdir lock (macOS-safe, matching scripts/land.sh).
lock="$common/release.lock"
mkdir "$lock" 2>/dev/null || die "another release holds $lock" "wait for it; if that process is gone, remove the folder"
echo "$tag, process $$" > "$lock/who"
cleanup() {
  rm -f "$lock/who"
  rmdir "$lock" 2>/dev/null || true
}
trap cleanup EXIT
trap 'exit 130' INT TERM

say "$ares_status"

run_argv_step() {
  label=$1
  log_file=${2:-}
  python3 - "$plan_json" "$label" "$log_file" <<'PY'
import json, subprocess, sys
d = json.loads(sys.argv[1])
argv = d.get(sys.argv[2], [])
log_file = sys.argv[3]
if not argv:
    sys.exit(0)
if log_file:
    with open(log_file, "w", encoding="utf-8") as fh:
        res = subprocess.run(argv, stdout=fh, stderr=subprocess.STDOUT)
else:
    res = subprocess.run(argv)
sys.exit(res.returncode)
PY
}

if [ "$skip_gate" -eq 0 ]; then
  gate_log="$common/release-gate-$version.log"
  say "running gate (log: $gate_log)"
  run_argv_step gate "$gate_log" || die "gate failed (see $gate_log)" "fix the failure, commit, and run scripts/release.sh again"
fi

# Re-verify HEAD pin and clean tree before packing.
[ "$(git rev-parse HEAD)" = "$head_sha" ] || die "HEAD moved while gate ran" "re-run scripts/release.sh on the new commit"
[ -z "$(git status --porcelain | head -1)" ] || die "working tree became dirty during gate" "clean up or commit before releasing"

say "running pack"
run_argv_step pack "" || die "pack failed" "fix the failure above and run scripts/release.sh again"

# Verify manifest and SHA-256 of listed assets.
receipt_json=$(python3 - "$root" "$plan_json" "$head_sha" <<'PY'
import hashlib, json, pathlib, sys
root = pathlib.Path(sys.argv[1])
d = json.loads(sys.argv[2])
head = sys.argv[3]
manifest_rel = d.get("manifest", "")
verify = d.get("verify_manifest_sha256", True)
assets_out = {}
if manifest_rel:
    mpath = root / manifest_rel
    if not mpath.is_file():
        print(f"manifest not found: {manifest_rel}", file=sys.stderr)
        sys.exit(1)
    m = json.loads(mpath.read_text(encoding="utf-8"))
    if m.get("version") != d["version"]:
        print(f"manifest version '{m.get('version')}' != expected '{d['version']}'", file=sys.stderr)
        sys.exit(1)
    parent = mpath.parent
    for target, info in (m.get("assets") or {}).items():
        fname = info.get("file", "")
        expected_sha = (info.get("sha256") or "").lower()
        apath = parent / fname
        if not apath.is_file():
            print(f"artifact missing for {target}: {apath}", file=sys.stderr)
            sys.exit(1)
        if verify:
            h = hashlib.sha256()
            with apath.open("rb") as fh:
                for chunk in iter(lambda: fh.read(1 << 20), b""):
                    h.update(chunk)
            actual = h.hexdigest().lower()
            if expected_sha and actual != expected_sha:
                print(f"sha256 mismatch for {fname}: expected {expected_sha}, got {actual}", file=sys.stderr)
                sys.exit(1)
        assets_out[target] = {"file": str(apath), "sha256": expected_sha}
receipt = {
    "project": d["project"],
    "version": d["version"],
    "scheme": d["scheme"],
    "tag": d["tag"],
    "commit": head,
    "unsigned": True,
    "assets": assets_out,
}
print(json.dumps(receipt, indent=2))
PY
) || die "artifact verification failed" "inspect the manifest and packed archive"

if [ "$no_tag" -eq 0 ]; then
  git tag -a "$tag" "$head_sha" -m "$project $version" || die "could not create tag $tag" "check git tag state"
  say "created local annotated tag $tag at ${head_sha:0:12}"
else
  say "skipped local tag (--no-tag)"
fi

say "release receipt:"
printf '%s\n' "$receipt_json"
echo
say "next (NOT executed — run yourself when ready to publish):"
echo "  git push origin $expected_branch $tag"
echo "  # then upload the archive(s) and LATEST.json to the GitHub Release for $tag"
