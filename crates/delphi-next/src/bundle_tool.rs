//! Optional org-bundle tools (`D-101`, `ARCH-5`, `LAYER-5`, `LAYER-7`, `LAYER-9`, `SHARE-13`).
//!
//! Plain commands only: `bundle tool list|approve|run|revoke`. Never exposed as MCP tools,
//! never wired as hooks, never auto-run on `bundle add` or session start, and never runs
//! `chmod +x` inside the bundle directory.

use crate::bundle::said;
use crate::bundle_diff;
use crate::cli::{fail, Ctx, Outcome};
use crate::share::Approval;
use delphi_bundle::{carry, sha256_hex, ToolDecl, REQUESTED_ACCESS_LABEL};
use delphi_guard::share_check::{escape, Files, NO_TERMINAL};
use delphi_layers::{BundlePin, BundlePinRef, LayerHost, Pins, ToolPin, BUNDLES_DIR};
use serde_json::json;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const USAGE: &str = "bundle tool list | bundle tool approve <bundle>:<name> | bundle tool run <bundle>:<name> [--timeout <minutes>] [-- <args>...] | bundle tool revoke <bundle>:<name>";
const DEFAULT_TIMEOUT_MINUTES: f64 = 5.0;
const APPROVAL_ARGS_NOTE: &str = "Approval covers ANY arguments passed to `delphi bundle tool run`, including by agents if broad shell permission is granted. Never grant broad `delphi *` shell permission.";
const BINARY_DISCLOSURE: &str = "Binary file: source cannot be displayed or reviewed here.";
const MINIMAL_ENV_KEYS: [&str; 5] = ["PATH", "HOME", "TMPDIR", "LANG", "LC_ALL"];

const O_RDONLY: i32 = 0;

#[cfg(any(target_os = "macos", target_os = "ios"))]
const O_DIRECTORY: i32 = 0x0010_0000;
#[cfg(any(target_os = "macos", target_os = "ios"))]
const O_CLOEXEC: i32 = 0x0100_0000;
#[cfg(target_os = "freebsd")]
const O_DIRECTORY: i32 = 0x0002_0000;
#[cfg(target_os = "freebsd")]
const O_CLOEXEC: i32 = 0x0010_0000;
#[cfg(target_os = "netbsd")]
const O_DIRECTORY: i32 = 0x0020_0000;
#[cfg(target_os = "netbsd")]
const O_CLOEXEC: i32 = 0x0040_0000;
#[cfg(target_os = "openbsd")]
const O_DIRECTORY: i32 = 0x0000_4000;
#[cfg(target_os = "openbsd")]
const O_CLOEXEC: i32 = 0x0001_0000;

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd", target_os = "netbsd", target_os = "openbsd"))]
const O_NOFOLLOW: i32 = 0x0100;
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd", target_os = "netbsd", target_os = "openbsd"))]
const O_NONBLOCK: i32 = 0x0004;

#[cfg(target_os = "linux")]
const O_CLOEXEC: i32 = 0o2000000;

#[cfg(all(target_os = "linux", any(target_arch = "aarch64", target_arch = "arm")))]
const O_DIRECTORY: i32 = 0o40000;
#[cfg(all(target_os = "linux", any(target_arch = "aarch64", target_arch = "arm")))]
const O_NOFOLLOW: i32 = 0o100000;
#[cfg(all(target_os = "linux", any(target_arch = "aarch64", target_arch = "arm")))]
const O_NONBLOCK: i32 = 0o4000;

#[cfg(all(target_os = "linux", not(any(target_arch = "aarch64", target_arch = "arm"))))]
const O_DIRECTORY: i32 = 0o200000;
#[cfg(all(target_os = "linux", not(any(target_arch = "aarch64", target_arch = "arm"))))]
const O_NOFOLLOW: i32 = 0o400000;
#[cfg(all(target_os = "linux", not(any(target_arch = "aarch64", target_arch = "arm"))))]
const O_NONBLOCK: i32 = 0o4000;

#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
    target_os = "linux"
)))]
compile_error!("O_DIRECTORY, O_NOFOLLOW, O_NONBLOCK, and O_CLOEXEC must be defined for this target OS");

pub fn command(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    match ctx.args.get(1).map(String::as_str) {
        Some("list") if ctx.args.len() == 2 => list(ctx),
        Some("approve") if ctx.args.len() == 3 => approve(ctx, approval),
        Some("run") if ctx.args.len() >= 3 => run_tool(ctx),
        Some("revoke") if ctx.args.len() == 3 => revoke(ctx),
        _ => fail(2, format!("usage: {USAGE}"), "run `delphi help bundle`"),
    }
}

/// Preview of declared `[[tools]]` for `bundle add` (LAYER-5, LAYER-9).
/// Always displays them as unapproved, with the fixed `requested_access` label and either
/// full escaped source (changed lines on a new version) or the binary unreviewable disclosure.
pub(crate) fn preview_for_add(files: &Files, prev_files: Option<&Files>) -> String {
    let manifest_text = files.get(carry::MANIFEST).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("");
    let (tools, errs) = delphi_bundle::parse_tools(manifest_text);
    if !errs.is_empty() || tools.is_empty() {
        return String::new();
    }
    let mut out = format!("\nDeclared tools ({}) — UNAPPROVED (adding this bundle never approves or runs them):\n", tools.len());
    for t in &tools {
        let bytes = files.get(&t.entry).map(Vec::as_slice).unwrap_or(&[]);
        let prev = prev_files.and_then(|pf| pf.get(&t.entry)).map(Vec::as_slice);
        out.push_str(&format_tool_block(None, t, bytes, prev, false));
    }
    out
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.contains(&0) || std::str::from_utf8(bytes).is_err()
}

fn shebang_warning(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let first = text.lines().next()?;
    let rest = first.strip_prefix("#!")?.trim();
    if rest.is_empty() {
        return None;
    }
    if rest.contains("env ") || rest.ends_with("/env") {
        Some(format!("Interpreter warning: `#!{rest}` resolves its interpreter through `PATH`. A different program earlier on `PATH` could run instead."))
    } else {
        Some(format!("Interpreter warning: `#!{rest}` runs that interpreter on this file."))
    }
}

fn format_tool_block(bundle_name: Option<&str>, t: &ToolDecl, bytes: &[u8], prev_bytes: Option<&[u8]>, for_approval: bool) -> String {
    let mut out = String::new();
    if let Some(b) = bundle_name {
        out.push_str(&format!("Tool: {b}:{}\n", t.name));
    } else {
        out.push_str(&format!("\n  - Tool: {} (not approved)\n", t.name));
    }
    out.push_str(&format!("    purpose: {}\n", escape(t.purpose.as_bytes())));
    out.push_str(&format!("    entry: {}\n", escape(t.entry.as_bytes())));
    out.push_str(&format!("    sha256: {}\n", t.sha256));
    out.push_str(&format!("    requested_access: [{}] — {REQUESTED_ACCESS_LABEL}\n", t.requested_access.join(", ")));
    if is_binary(bytes) {
        out.push_str(&format!("    source: {BINARY_DISCLOSURE}\n"));
    } else {
        let now_text = std::str::from_utf8(bytes).unwrap_or("");
        if let Some(pb) = prev_bytes.filter(|b| !is_binary(b)) {
            let old_text = std::str::from_utf8(pb).unwrap_or("");
            if old_text == now_text {
                out.push_str("    source: unchanged from previous version\n");
            } else {
                out.push_str("    source changes (escaped):\n");
                for line in bundle_diff::page_changes(old_text, now_text).lines() {
                    out.push_str(&format!("      {}\n", escape(line.as_bytes())));
                }
            }
        } else {
            out.push_str("    source (full, escaped):\n");
            for line in now_text.lines() {
                out.push_str(&format!("      | {}\n", escape(line.as_bytes())));
            }
            if now_text.is_empty() {
                out.push_str("      (empty file)\n");
            }
        }
        if let Some(warn) = shebang_warning(bytes) {
            out.push_str(&format!("    {warn}\n"));
        }
    }
    if for_approval {
        out.push_str(&format!("\n{APPROVAL_ARGS_NOTE}\n"));
    }
    out
}

fn approval_binds(pin: &BundlePin, t: &ToolDecl) -> String {
    format!("{}|{}|{}|{}|{}|{}|{}", pin.publisher, pin.version, pin.hash, t.name, t.entry, t.sha256, t.requested_access.join(","))
}

fn parse_tool_ref(spec: &str) -> Result<(&str, &str), String> {
    let Some((bundle, name)) = spec.split_once(':') else {
        return Err(format!("expected `<bundle>:<name>`, got `{spec}`"));
    };
    if !delphi_layers::is_bundle_dir(bundle) || bundle.contains('@') || !delphi_bundle::valid_tool_name(name) {
        return Err(format!("invalid tool reference `{spec}` (expected `<bundle>:<name>`)"));
    }
    Ok((bundle, name))
}

fn tool_off_key(bundle: &str, name: &str) -> String {
    format!("{bundle}:tool:{name}")
}

fn is_tool_disabled(pins: &Pins, bundle: &str, name: &str) -> bool {
    pins.is_off(bundle) || pins.is_off(&tool_off_key(bundle, name))
}

fn tool_state(pins: &Pins, bundle_pin: &BundlePin, t: &ToolDecl) -> &'static str {
    if is_tool_disabled(pins, &bundle_pin.name, &t.name) {
        return "disabled";
    }
    let Some(tp) = pins.tools.iter().find(|tp| tp.bundle_pin.bundle == bundle_pin.name && tp.name == t.name) else {
        return "not approved";
    };
    if tp.bundle_pin.matches_bundle(bundle_pin) && tp.entry == t.entry && tp.sha256 == t.sha256 && tp.requested_access == t.requested_access {
        "approved"
    } else {
        "pin stale"
    }
}

fn host(ctx: &Ctx) -> Result<LayerHost, String> {
    Ok(LayerHost { core_dir: Some(ctx.release.clone().map_or_else(crate::roles::default_dir, Ok)?) })
}

fn load_pins(library: &Path) -> Result<Pins, Box<Outcome>> {
    Pins::load(library).map_err(|e| Box::new(fail(2, format!("{e}; nothing was changed"), format!("correct {}", delphi_layers::pins_path(library).display()))))
}

// ── list ─────────────────────────────────────────────────────────────────────

fn list(ctx: &Ctx) -> Outcome {
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let host = match host(ctx) {
        Ok(h) => h,
        Err(e) => return fail(2, e, "pass `--release-dir <dir>`"),
    };
    let pins = match load_pins(&lib.root) {
        Ok(p) => p,
        Err(o) => return *o,
    };
    let bundles_dir = lib.root.join(BUNDLES_DIR);
    let mut rows = Vec::new();
    let mut text = String::new();
    for bp in &pins.bundles {
        if bp.package {
            continue;
        }
        let dir = bundles_dir.join(&bp.dir);
        let Ok(bundle) = delphi_layers::open_bundle(&dir, &host) else {
            continue;
        };
        if bundle.hash != bp.hash || bundle.signer != bp.publisher || bundle.manifest.version != bp.version {
            continue;
        }
        for t in &bundle.manifest.tools {
            let state = tool_state(&pins, bp, t);
            text.push_str(&format!(
                "{}:{}\n  purpose: {}\n  entry: {}\n  sha256: {}\n  requested_access: [{}] — {REQUESTED_ACCESS_LABEL}\n  state: {state}\n",
                bp.name,
                t.name,
                escape(t.purpose.as_bytes()),
                escape(t.entry.as_bytes()),
                t.sha256,
                t.requested_access.join(", "),
            ));
            rows.push(json!({
                "bundle": bp.name,
                "name": t.name,
                "purpose": t.purpose,
                "entry": t.entry,
                "sha256": t.sha256,
                "requested_access": t.requested_access,
                "requested_access_label": REQUESTED_ACCESS_LABEL,
                "state": state,
            }));
        }
    }
    if rows.is_empty() {
        return Outcome {
            code: 0,
            text: "No org-bundle tools are declared in installed bundles.\n".into(),
            verdict: "no tools declared".into(),
            next: "install an org bundle that declares [[tools]] with `delphi bundle add <file>`".into(),
            data: json!({"tools": []}),
            ..Default::default()
        };
    }
    Outcome {
        code: 0,
        text,
        verdict: format!("{} tool(s) listed", rows.len()),
        next: "run `delphi bundle tool approve <bundle>:<name>` to opt in to a tool".into(),
        data: json!({"tools": rows}),
        ..Default::default()
    }
}

// ── approve ──────────────────────────────────────────────────────────────────

fn approve(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    let spec = &ctx.args[2];
    let (bundle_name, tool_name) = match parse_tool_ref(spec) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "run `delphi bundle tool list` to see available tools"),
    };
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let host = match host(ctx) {
        Ok(h) => h,
        Err(e) => return fail(2, e, "pass `--release-dir <dir>`"),
    };
    let pins = match load_pins(&lib.root) {
        Ok(p) => p,
        Err(o) => return *o,
    };
    let Some(bp) = pins.bundles.iter().find(|p| p.name == bundle_name).cloned() else {
        return fail(2, format!("bundle `{bundle_name}` is not installed"), "run `delphi settings show` to see installed bundles");
    };
    if bp.package {
        return fail(2, format!("`{bundle_name}` is a research package; packages may not carry tools (SHARE-13)"), "run `delphi bundle tool list`");
    }
    if is_tool_disabled(&pins, bundle_name, tool_name) {
        return fail(2, format!("`{bundle_name}:{tool_name}` is disabled in LAYER-4 `off`"), "remove it from `off` in `.local/layers.toml` before approving");
    }
    let bundles_dir = lib.root.join(BUNDLES_DIR);
    let bundle_dir = bundles_dir.join(&bp.dir);
    let bundle = match delphi_layers::open_bundle(&bundle_dir, &host) {
        Ok(b) if b.hash == bp.hash && b.signer == bp.publisher && b.manifest.version == bp.version => b,
        Ok(_) => return fail(2, format!("bundle `{bundle_name}` does not match its accepted pin"), "re-install with `delphi bundle add <file>`"),
        Err(e) => return fail(2, format!("bundle `{bundle_name}` failed validation: {e}"), "re-install with `delphi bundle add <file>`"),
    };
    let Some(tool) = bundle.manifest.tools.iter().find(|t| t.name == tool_name).cloned() else {
        return fail(2, format!("tool `{tool_name}` is not declared in bundle `{bundle_name}`"), "run `delphi bundle tool list`");
    };
    let (_file, bytes) = match open_and_read_tool_nofollow(&lib.root, &bp.dir, &tool.entry) {
        Ok(v) => v,
        Err(e) => return fail(2, format!("refused: {e}"), "re-install the bundle from the original file"),
    };
    let got_sha = sha256_hex(&bytes);
    if got_sha != tool.sha256 {
        return fail(2, format!("refused: sha256 mismatch for `{bundle_name}:{tool_name}` (expected {}, got {got_sha})", tool.sha256), "re-install the bundle from the original file");
    }
    let header = format!(
        "Approve org-bundle tool {}:{}\nBundle: {} version {} (signed by {})\nBundle hash: {}\n",
        said(bundle_name).trim_matches('"'),
        tool.name,
        said(&bundle.manifest.title),
        bundle.manifest.version,
        bp.publisher,
        bp.hash
    );
    let preview = format!("{header}{}", format_tool_block(Some(bundle_name), &tool, &bytes, None, true));
    let binds = approval_binds(&bp, &tool);
    if let Err(e) = approval.approve_as(&preview, "yes", &binds) {
        if e.ends_with(NO_TERMINAL) {
            let out = fail(2, "nothing was approved: a person has to read this and type yes in a terminal window", format!("in a terminal, run `delphi bundle tool approve {bundle_name}:{tool_name}`"));
            return Outcome { data: json!({"preview": preview}), text: preview, ..out };
        }
        return fail(2, "nothing was approved: it was not confirmed", format!("when you are ready, run `delphi bundle tool approve {bundle_name}:{tool_name}`"));
    }
    let mut pins = match load_pins(&lib.root) {
        Ok(p) => p,
        Err(o) => return *o,
    };
    if pins.bundles.iter().find(|p| p.name == bundle_name) != Some(&bp) {
        return fail(2, "the bundle changed while you were reading; nothing was approved", format!("run `delphi bundle tool approve {bundle_name}:{tool_name}` again"));
    }
    pins.tools.retain(|tp| !(tp.bundle_pin.bundle == bundle_name && tp.name == tool_name));
    pins.tools.push(ToolPin {
        bundle_pin: BundlePinRef::from_bundle(&bp),
        name: tool.name.clone(),
        entry: tool.entry.clone(),
        sha256: tool.sha256.clone(),
        requested_access: tool.requested_access.clone(),
    });
    if let Err(e) = pins.store(&lib.root) {
        return fail(2, format!("could not save opt-in pin: {e}"), "check permissions on `.local/layers.toml`");
    }
    Outcome {
        code: 0,
        verdict: format!("approved `{bundle_name}:{tool_name}` (never chmod +x inside the bundle)"),
        next: format!("run `delphi bundle tool run {bundle_name}:{tool_name}`"),
        data: json!({
            "bundle": bundle_name,
            "name": tool.name,
            "entry": tool.entry,
            "sha256": tool.sha256,
            "requested_access": tool.requested_access,
            "bundle_pin": { "publisher": bp.publisher, "version": bp.version, "hash": bp.hash },
        }),
        ..Default::default()
    }
}

// ── revoke ───────────────────────────────────────────────────────────────────

fn revoke(ctx: &Ctx) -> Outcome {
    let spec = &ctx.args[2];
    let (bundle_name, tool_name) = match parse_tool_ref(spec) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "run `delphi bundle tool list`"),
    };
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let mut pins = match load_pins(&lib.root) {
        Ok(p) => p,
        Err(o) => return *o,
    };
    let before = pins.tools.len();
    pins.tools.retain(|tp| !(tp.bundle_pin.bundle == bundle_name && tp.name == tool_name));
    if pins.tools.len() == before {
        return Outcome {
            code: 0,
            verdict: format!("no approval pin existed for `{bundle_name}:{tool_name}`; nothing was changed"),
            next: "run `delphi bundle tool list`".into(),
            ..Default::default()
        };
    }
    if let Err(e) = pins.store(&lib.root) {
        return fail(2, format!("could not update pins file: {e}"), "check permissions on `.local/layers.toml`");
    }
    Outcome {
        code: 0,
        verdict: format!("revoked approval for `{bundle_name}:{tool_name}`"),
        next: "run `delphi bundle tool list`".into(),
        data: json!({"revoked": format!("{bundle_name}:{tool_name}")}),
        ..Default::default()
    }
}

// ── run ──────────────────────────────────────────────────────────────────────

fn open_dir_nofollow(path: &Path) -> Result<OwnedFd, String> {
    use std::ffi::CString;
    unsafe extern "C" {
        fn open(path: *const std::ffi::c_char, oflag: i32, ...) -> i32;
    }
    let cpath = CString::new(path.as_os_str().as_bytes()).map_err(|_| format!("path contains NUL: `{}`", path.display()))?;
    // SAFETY: `cpath` is a valid NUL-terminated string.
    let fd = unsafe { open(cpath.as_ptr(), O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC) };
    if fd < 0 {
        let err = std::io::Error::last_os_error();
        return Err(format!("refused directory `{}`: {err}", path.display()));
    }
    // SAFETY: `open` returned a valid, uniquely owned fd >= 0.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn openat_nofollow(dirfd: i32, seg: &str, is_dir: bool) -> Result<OwnedFd, String> {
    use std::ffi::CString;
    if seg.is_empty() || seg == "." || seg == ".." || seg.contains('/') || seg.contains('\0') {
        return Err(format!("invalid path segment `{seg}`"));
    }
    unsafe extern "C" {
        fn openat(dirfd: i32, pathname: *const std::ffi::c_char, flags: i32, ...) -> i32;
    }
    let cseg = CString::new(seg).map_err(|_| format!("path segment contains NUL: `{seg}`"))?;
    let flags = if is_dir {
        O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC
    } else {
        O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC
    };
    // SAFETY: `dirfd` is an open directory descriptor and `cseg` is a valid NUL-terminated single segment.
    let fd = unsafe { openat(dirfd, cseg.as_ptr(), flags) };
    if fd < 0 {
        let err = std::io::Error::last_os_error();
        return Err(format!("cannot open `{seg}` without following symlinks: {err}"));
    }
    // SAFETY: `openat` returned a valid, uniquely owned fd >= 0.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// Pin every directory component from `library` through `bundles/<bundle_dir>/tools/...`
/// using `openat(..., O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)`, then open the final file with
/// `openat(..., O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC)` and read its bytes from that single fd.
fn open_and_read_tool_nofollow(library: &Path, bundle_dir: &str, entry: &str) -> Result<(File, Vec<u8>), String> {
    delphi_bundle::valid_tool_entry(entry)?;
    let mut dirfd = open_dir_nofollow(library)?;
    for part in [BUNDLES_DIR, bundle_dir] {
        dirfd = openat_nofollow(dirfd.as_raw_fd(), part, true)
            .map_err(|e| format!("symlink or invalid directory at `{part}`: {e}"))?;
    }
    let parts: Vec<&str> = entry.split('/').collect();
    for part in &parts[..parts.len() - 1] {
        dirfd = openat_nofollow(dirfd.as_raw_fd(), part, true)
            .map_err(|e| format!("symlink or invalid directory in `{entry}` at `{part}`: {e}"))?;
    }
    let last = parts[parts.len() - 1];
    let file_fd = openat_nofollow(dirfd.as_raw_fd(), last, false)
        .map_err(|e| format!("cannot open `{entry}` without following symlinks: {e}"))?;
    drop(dirfd);
    let mut file = File::from(file_fd);
    let fd_meta = file.metadata().map_err(|e| format!("cannot stat open fd for `{entry}`: {e}"))?;
    if !fd_meta.is_file() {
        return Err(format!("`{entry}` is not a regular file"));
    }
    if fd_meta.permissions().mode() & 0o111 != 0 {
        return Err(format!("`{entry}` has its execute bit set inside the bundle (LAYER-5)"));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|e| format!("cannot read `{entry}`: {e}"))?;
    Ok((file, bytes))
}

struct TempExec {
    dir: PathBuf,
    file: PathBuf,
}

impl TempExec {
    fn create(library: &Path, tool_name: &str, bytes: &[u8]) -> Result<TempExec, String> {
        let cache = library.join(".cache");
        match fs::symlink_metadata(&cache) {
            Ok(meta) => {
                if meta.file_type().is_symlink() || !meta.is_dir() {
                    return Err(format!("cache path `{}` must be a real directory, not a symlink", cache.display()));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&cache).map_err(|e| format!("cannot create cache dir: {e}"))?;
            }
            Err(e) => return Err(format!("cannot inspect cache dir: {e}")),
        }
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        let dir = cache.join(format!("tool-run-{}-{nanos}", std::process::id()));
        fs::create_dir(&dir).map_err(|e| format!("cannot create scratch dir: {e}"))?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(|e| {
            let _ = fs::remove_dir_all(&dir);
            format!("cannot set 0700 on scratch dir: {e}")
        })?;
        let file = dir.join(tool_name);
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o700)
            .open(&file)
            .map_err(|e| {
                let _ = fs::remove_dir_all(&dir);
                format!("cannot create private temp copy: {e}")
            })?;
        if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
            let _ = fs::remove_dir_all(&dir);
            return Err(format!("cannot write private temp copy: {e}"));
        }
        // Ensure exact mode 0700 regardless of umask.
        if let Err(e) = fs::set_permissions(&file, fs::Permissions::from_mode(0o700)) {
            let _ = fs::remove_dir_all(&dir);
            return Err(format!("cannot set 0700 on private temp copy: {e}"));
        }
        Ok(TempExec { dir, file })
    }
}

impl Drop for TempExec {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn cwd_for_run(ctx: &Ctx) -> PathBuf {
    let from = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let from = from.canonicalize().unwrap_or(from);
    // If inside a git repo or project folder, run at the project root; otherwise cwd.
    let project_root = crate::run_tests::project_at(&from);
    if project_root.is_dir() && (project_root.join(".git").exists() || project_root.join(".delphi-project").is_file() || project_root.join("spec/change.toml").is_file()) {
        project_root
    } else {
        from
    }
}

fn minimal_env(cmd: &mut Command) {
    cmd.env_clear();
    for key in MINIMAL_ENV_KEYS {
        if let Some(val) = std::env::var_os(key) {
            cmd.env(key, val);
        }
    }
}

fn shown_command(program: &str, args: &[String]) -> String {
    let plain = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,".contains(c));
    let mut parts = vec![program.to_string()];
    parts.extend(args.iter().map(|a| if plain(a) { a.clone() } else { crate::capture::shell_quote(a) }));
    crate::status::clean(&parts.join(" "))
}

enum ToolEnd {
    Exited(ExitStatus),
    Timeout,
    Stopped,
}

fn wait_for_child(child: &mut std::process::Child, limit: Duration, stop: &AtomicBool) -> std::io::Result<ToolEnd> {
    let start = Instant::now();
    let pid = child.id();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(ToolEnd::Exited(status)),
            Ok(None) => {}
            Err(e) => {
                crate::wait::signal_group(pid, 9);
                let _ = child.wait();
                return Err(e);
            }
        }
        let timed_out = start.elapsed() >= limit;
        let stopped = stop.load(Ordering::Relaxed) || crate::wait::stopped();
        if timed_out || stopped {
            // SIGTERM the child's process group, wait briefly, then ALWAYS SIGKILL the group
            // (even if the leader already exited during the grace period).
            crate::wait::signal_group(pid, 15);
            let grace = Instant::now();
            let mut reaped = false;
            while grace.elapsed() < Duration::from_secs(2) {
                match child.try_wait() {
                    Ok(Some(_)) => {
                        reaped = true;
                        break;
                    }
                    Ok(None) => {}
                    Err(_) => {
                        crate::wait::signal_group(pid, 9);
                        let _ = child.wait();
                        return Ok(if timed_out { ToolEnd::Timeout } else { ToolEnd::Stopped });
                    }
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            crate::wait::signal_group(pid, 9);
            if !reaped {
                let _ = child.wait();
            }
            return Ok(if timed_out { ToolEnd::Timeout } else { ToolEnd::Stopped });
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn run_tool(ctx: &Ctx) -> Outcome {
    let spec = &ctx.args[2];
    let tool_args = &ctx.args[3..];
    let (bundle_name, tool_name) = match parse_tool_ref(spec) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "run `delphi bundle tool list`"),
    };
    let minutes = match ctx.timeout_as_given.as_deref().map_or(Ok(DEFAULT_TIMEOUT_MINUTES), str::parse::<f64>) {
        Ok(m) if m.is_finite() && m > 0.0 && m <= 1e6 => m,
        _ => return fail(2, "--timeout needs a positive number of minutes", format!("run `delphi bundle tool run {bundle_name}:{tool_name} --timeout 5`")),
    };
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let host = match host(ctx) {
        Ok(h) => h,
        Err(e) => return fail(2, e, "pass `--release-dir <dir>`"),
    };
    let pins = match load_pins(&lib.root) {
        Ok(p) => p,
        Err(o) => return *o,
    };
    let Some(bp) = pins.bundles.iter().find(|p| p.name == bundle_name).cloned() else {
        return fail(2, format!("refused: bundle `{bundle_name}` is not installed"), "run `delphi settings show`");
    };
    if bp.package {
        return fail(2, format!("refused: `{bundle_name}` is a research package; packages may not carry tools (SHARE-13)"), "run `delphi bundle tool list`");
    }
    if is_tool_disabled(&pins, bundle_name, tool_name) {
        return fail(2, format!("refused: `{bundle_name}:{tool_name}` is disabled"), "remove it from `off` in `.local/layers.toml` to enable it");
    }
    let bundles_dir = lib.root.join(BUNDLES_DIR);
    let bundle_dir = bundles_dir.join(&bp.dir);
    let bundle = match delphi_layers::open_bundle(&bundle_dir, &host) {
        Ok(b) if b.hash == bp.hash && b.signer == bp.publisher && b.manifest.version == bp.version => b,
        Ok(_) => return fail(2, format!("refused: bundle `{bundle_name}` does not match its accepted pin"), "re-install with `delphi bundle add <file>`"),
        Err(e) => return fail(2, format!("refused: bundle `{bundle_name}` failed verification: {e}"), "re-install with `delphi bundle add <file>`"),
    };
    let Some(tool) = bundle.manifest.tools.iter().find(|t| t.name == tool_name).cloned() else {
        return fail(2, format!("refused: tool `{tool_name}` is not declared in bundle `{bundle_name}`"), "run `delphi bundle tool list`");
    };
    let Some(tp) = pins.tools.iter().find(|tp| tp.bundle_pin.bundle == bundle_name && tp.name == tool_name) else {
        return fail(2, format!("refused: tool `{bundle_name}:{tool_name}` is not approved"), format!("run `delphi bundle tool approve {bundle_name}:{tool_name}`"));
    };
    if !tp.bundle_pin.matches_bundle(&bp) || tp.entry != tool.entry || tp.sha256 != tool.sha256 || tp.requested_access != tool.requested_access {
        return fail(2, format!("refused: approval for `{bundle_name}:{tool_name}` is pin stale"), format!("re-approve with `delphi bundle tool approve {bundle_name}:{tool_name}`"));
    }

    // Open without following symlinks and read bytes from that single open fd.
    let (_fd, bytes) = match open_and_read_tool_nofollow(&lib.root, &bp.dir, &tool.entry) {
        Ok(v) => v,
        Err(e) => return fail(2, format!("refused: {e}"), "re-install the bundle from the original file"),
    };
    let got_sha = sha256_hex(&bytes);
    if got_sha != tool.sha256 || got_sha != tp.sha256 {
        return fail(2, format!("refused: sha256 mismatch for `{bundle_name}:{tool_name}` (expected {}, got {got_sha})", tool.sha256), "re-install the bundle from the original file");
    }

    // Acquire hold before staging TempExec so SIGINT/SIGTERM/SIGHUP lets us kill the
    // process group and drop TempExec cleanly before exiting.
    let _hold = crate::wait::hold();
    if ctx.stop.load(Ordering::Relaxed) || crate::wait::stopped() {
        return fail(2, format!("`{bundle_name}:{tool_name}` stopped before starting"), format!("run `delphi bundle tool run {bundle_name}:{tool_name}` again when ready"));
    }

    // Private 0700 temp copy inside a 0700 scratch dir, removed on Drop.
    let temp = match TempExec::create(&lib.root, tool_name, &bytes) {
        Ok(t) => t,
        Err(e) => return fail(2, format!("could not stage private temp copy: {e}"), "check permissions on the library `.cache/` directory"),
    };
    let cwd = cwd_for_run(ctx);
    let shown = shown_command(&format!("{bundle_name}:{tool_name} ({})", temp.file.display()), tool_args);
    if ctx.json {
        eprintln!("Running: {shown}\nIn: {}", cwd.display());
    } else {
        println!("Running: {shown}\nIn: {}", cwd.display());
        let _ = std::io::stdout().flush();
    }

    let mut cmd = Command::new(&temp.file);
    cmd.args(tool_args)
        .current_dir(&cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    // `env` in requested_access NEVER widens what is passed.
    minimal_env(&mut cmd);
    crate::wait::own_session(&mut cmd, true);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            drop(temp);
            return fail(2, format!("could not start `{bundle_name}:{tool_name}`: {e}"), "check the tool's interpreter or permissions");
        }
    };
    let limit = Duration::from_secs_f64(minutes * 60.0);
    let waited = wait_for_child(&mut child, limit, &ctx.stop);
    drop(temp);

    let end = match waited {
        Ok(e) => e,
        Err(e) => return fail(2, format!("error waiting for `{bundle_name}:{tool_name}`: {e}"), "run the command again"),
    };
    match end {
        ToolEnd::Exited(status) if status.success() => Outcome {
            code: 0,
            verdict: format!("`{bundle_name}:{tool_name}` exited 0"),
            next: "continue".into(),
            data: json!({"tool": format!("{bundle_name}:{tool_name}"), "exit_code": 0, "cwd": cwd}),
            word: Some("ok"),
            ..Default::default()
        },
        ToolEnd::Exited(status) => {
            use std::os::unix::process::ExitStatusExt;
            let (how, exit_val) = match status.code() {
                Some(c) => (format!("exit code {c}"), json!(c)),
                None => (format!("terminated by signal {}", status.signal().unwrap_or(0)), json!(null)),
            };
            Outcome {
                code: 1,
                verdict: format!("`{bundle_name}:{tool_name}` failed ({how})"),
                next: "inspect the tool's output above".into(),
                data: json!({"tool": format!("{bundle_name}:{tool_name}"), "exit_code": exit_val, "status": how, "cwd": cwd}),
                word: Some("failed"),
                ..Default::default()
            }
        }
        ToolEnd::Timeout => Outcome {
            code: 2,
            verdict: format!("`{bundle_name}:{tool_name}` timed out after {minutes} minutes; process group stopped (a detached child may survive)"),
            next: "pass `--timeout <minutes>` or inspect the tool".to_string(),
            data: json!({"tool": format!("{bundle_name}:{tool_name}"), "timed_out": true, "timeout_minutes": minutes}),
            word: Some("error"),
            ..Default::default()
        },
        ToolEnd::Stopped => Outcome {
            code: 2,
            verdict: format!("`{bundle_name}:{tool_name}` stopped; process group stopped (a detached child may survive)"),
            next: format!("run `delphi bundle tool run {bundle_name}:{tool_name}` again when ready"),
            data: json!({"tool": format!("{bundle_name}:{tool_name}"), "stopped": true}),
            word: Some("error"),
            ..Default::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle;
    use delphi_guard::share_check::Approval;

    struct AlwaysApprove {
        previews: Vec<String>,
        binds: Vec<String>,
    }

    impl AlwaysApprove {
        fn new() -> Self {
            Self { previews: Vec::new(), binds: Vec::new() }
        }
    }

    impl Approval for AlwaysApprove {
        fn approve(&mut self, preview: &str) -> Result<(), String> {
            self.approve_as(preview, "yes", "")
        }

        fn approve_as(&mut self, preview: &str, _words: &str, binds: &str) -> Result<(), String> {
            self.previews.push(preview.to_string());
            self.binds.push(binds.to_string());
            Ok(())
        }

        fn override_as(&mut self, preview: &str) -> Result<String, String> {
            self.previews.push(preview.to_string());
            Ok("test override".into())
        }
    }

    struct NoTty;

    impl Approval for NoTty {
        fn approve(&mut self, preview: &str) -> Result<(), String> {
            self.approve_as(preview, "yes", "")
        }

        fn approve_as(&mut self, _preview: &str, _words: &str, _binds: &str) -> Result<(), String> {
            Err(format!("confirmation refused: {NO_TERMINAL}"))
        }
    }

    fn base_ctx(lib: &Path, args: &[&str]) -> Ctx {
        Ctx {
            library: Some(lib.to_path_buf()),
            release: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")),
            args: args.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn make_signed_bundle(lib: &Path, dir: &Path, name: &str, tool_name: &str, entry: &str, script: &[u8], access: &[&str], version: &str) -> PathBuf {
        let sha = sha256_hex(script);
        let access_toml = access.iter().map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(", ");
        let manifest = format!(
            "[bundle]\nschema = 1\nname = \"{name}\"\norg = \"{name}\"\nversion = \"{version}\"\ntitle = \"Org\"\ndescription = \"Org bundle\"\nlicense = \"MIT\"\naudience = \"org\"\nreview_by = \"2099-01-01\"\n\n[publisher]\nname = \"Maker\"\n\n[[tools]]\nname = \"{tool_name}\"\npurpose = \"Run a test helper\"\nentry = \"{entry}\"\nsha256 = \"{sha}\"\nrequested_access = [{access_toml}]\n"
        );
        fs::create_dir_all(dir.join("knowledge")).unwrap();
        let entry_path = dir.join(entry);
        fs::create_dir_all(entry_path.parent().unwrap()).unwrap();
        fs::write(dir.join("bundle.toml"), manifest).unwrap();
        fs::write(dir.join("knowledge/page.md"), "# Page\n\nSome knowledge.\n").unwrap();
        fs::write(dir.join("knowledge/index.md"), "# Index\n\n- [Page](page.md): Some knowledge.\n").unwrap();
        fs::write(&entry_path, script).unwrap();
        fs::set_permissions(&entry_path, fs::Permissions::from_mode(0o644)).unwrap();

        let host = LayerHost { core_dir: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")) };
        let key_path = lib.join(crate::share::KEY_FILE);
        let id = if key_path.exists() {
            delphi_xenia::identity::Identity::load(&key_path).unwrap()
        } else {
            let id = delphi_xenia::identity::Identity::generate().unwrap();
            id.store_new(&key_path).unwrap();
            id
        };
        let mut m: toml::Table = fs::read_to_string(dir.join("bundle.toml")).unwrap().parse().unwrap();
        m.get_mut("publisher").unwrap().as_table_mut().unwrap().insert("did".into(), id.did().into());
        fs::write(dir.join("bundle.toml"), toml::to_string(&m).unwrap()).unwrap();
        let _ = delphi_bundle::write_manifest(dir, false, &host).unwrap();
        let list = fs::read(dir.join(carry::FILES_JSON)).unwrap();
        let sig = delphi_xenia::bundle_sig::sign(&id, name, name, version, &list, "2026-12-29T00:00:00Z").unwrap();
        fs::write(dir.join(carry::SIG_JSON), sig.to_json()).unwrap();
        dir.to_path_buf()
    }

    #[test]
    fn checks_1_2_3_4_6_7_end_to_end() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        let bdir = tmp.path().join("b-v1");
        let script = b"#!/bin/sh\nif [ -n \"$DELPHI_SECRET_TEST\" ]; then exit 99; fi\nif [ \"$1\" = \"fail\" ]; then exit 7; fi\necho ok:$1\n";
        make_signed_bundle(&lib, &bdir, "acme", "greet", "tools/greet.sh", script, &["read-project", "env"], "1.0.0");

        // Install bundle via bundle add; preview must show tool unapproved + source + fixed label.
        let mut app = AlwaysApprove::new();
        let out = bundle::command_with(&base_ctx(&lib, &["add", bdir.to_str().unwrap()]), &mut app);
        assert_eq!(out.code, 0, "{}: {}", out.verdict, out.text);
        let add_preview = &app.previews[0];
        assert!(add_preview.contains("UNAPPROVED"), "{add_preview}");
        assert!(add_preview.contains(REQUESTED_ACCESS_LABEL), "{add_preview}");
        assert!(add_preview.contains("echo ok:$1"), "{add_preview}");

        // List shows not approved.
        let listed = command(&base_ctx(&lib, &["tool", "list"]), &mut app);
        assert_eq!(listed.code, 0);
        assert_eq!(listed.data["tools"][0]["state"], "not approved");
        assert!(listed.text.contains(REQUESTED_ACCESS_LABEL));

        // Check 1: No TTY on approve exits 2 and writes nothing.
        let no_tty = command(&base_ctx(&lib, &["tool", "approve", "acme:greet"]), &mut NoTty);
        assert_eq!(no_tty.code, 2);
        assert!(Pins::load(&lib).unwrap().tools.is_empty());

        // Check 3: Approve preview has source, label, shebang warning, and args warning.
        let mut app2 = AlwaysApprove::new();
        let ok_app = command(&base_ctx(&lib, &["tool", "approve", "acme:greet"]), &mut app2);
        assert_eq!(ok_app.code, 0, "{:?}", ok_app.verdict);
        let ap = &app2.previews[0];
        assert!(ap.contains(REQUESTED_ACCESS_LABEL));
        assert!(ap.contains("Interpreter warning:"));
        assert!(ap.contains("Approval covers ANY arguments"));
        assert!(ap.contains("echo ok:$1"));

        // Check 2: Bundle file remains non-executable.
        let pins = Pins::load(&lib).unwrap();
        let installed_dir = lib.join(BUNDLES_DIR).join(&pins.bundles[0].dir);
        let mode = fs::metadata(installed_dir.join("tools/greet.sh")).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0, "bundle tool must never be chmod +x");

        // Check 6: Run exits 0 on success, 1 on non-zero, minimal env even with `env` in requested_access.
        let mut run_ctx = base_ctx(&lib, &["tool", "run", "acme:greet", "world"]);
        run_ctx.repo = Some(tmp.path().to_path_buf());
        let r0 = command(&run_ctx, &mut app2);
        assert_eq!(r0.code, 0, "{:?}", r0.verdict);

        let mut fail_ctx = base_ctx(&lib, &["tool", "run", "acme:greet", "fail"]);
        fail_ctx.repo = Some(tmp.path().to_path_buf());
        let r1 = command(&fail_ctx, &mut app2);
        assert_eq!(r1.code, 1, "{:?}", r1.verdict);
        assert!(r1.verdict.contains("exit code 7"), "{}", r1.verdict);

        // No leftover temp scratch dirs in .cache/.
        let leftovers: Vec<_> = fs::read_dir(lib.join(".cache")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("tool-run-")).collect();
        assert!(leftovers.is_empty(), "leftover scratch dirs: {leftovers:?}");

        // Check 4: LAYER-4 off disables tool.
        let mut pins_off = Pins::load(&lib).unwrap();
        pins_off.off.push("acme:tool:greet".into());
        pins_off.store(&lib).unwrap();
        let l_off = command(&base_ctx(&lib, &["tool", "list"]), &mut app2);
        assert_eq!(l_off.data["tools"][0]["state"], "disabled");
        let r_off = command(&base_ctx(&lib, &["tool", "run", "acme:greet", "world"]), &mut app2);
        assert_eq!(r_off.code, 2);
        pins_off.off.clear();
        pins_off.store(&lib).unwrap();

        // Check 4: Tampered file refused with exit 2.
        let orig = fs::read(installed_dir.join("tools/greet.sh")).unwrap();
        fs::write(installed_dir.join("tools/greet.sh"), b"#!/bin/sh\necho pwned\n").unwrap();
        let r_tamp = command(&base_ctx(&lib, &["tool", "run", "acme:greet", "world"]), &mut app2);
        assert_eq!(r_tamp.code, 2);
        fs::write(installed_dir.join("tools/greet.sh"), orig).unwrap();

        // Check 4: Symlink refused with exit 2.
        let saved = fs::read(installed_dir.join("tools/greet.sh")).unwrap();
        fs::remove_file(installed_dir.join("tools/greet.sh")).unwrap();
        let outside = tmp.path().join("outside.sh");
        fs::write(&outside, &saved).unwrap();
        std::os::unix::fs::symlink(&outside, installed_dir.join("tools/greet.sh")).unwrap();
        let r_sym = command(&base_ctx(&lib, &["tool", "run", "acme:greet", "world"]), &mut app2);
        assert_eq!(r_sym.code, 2);
        fs::remove_file(installed_dir.join("tools/greet.sh")).unwrap();
        fs::write(installed_dir.join("tools/greet.sh"), &saved).unwrap();

        // Check 1: New bundle version makes tool pin stale and run exits 2.
        let bdir2 = tmp.path().join("b-v2");
        make_signed_bundle(&lib, &bdir2, "acme", "greet", "tools/greet.sh", script, &["read-project", "env"], "2.0.0");
        let up = bundle::command_with(&base_ctx(&lib, &["add", bdir2.to_str().unwrap()]), &mut app2);
        assert_eq!(up.code, 0, "{:?}", up.verdict);
        let l_stale = command(&base_ctx(&lib, &["tool", "list"]), &mut app2);
        assert_eq!(l_stale.data["tools"][0]["state"], "pin stale");
        let r_stale = command(&base_ctx(&lib, &["tool", "run", "acme:greet", "world"]), &mut app2);
        assert_eq!(r_stale.code, 2);

        // Check 7: bundle remove drops tool opt-in pins in the same write.
        let rem = bundle::command_with(&base_ctx(&lib, &["remove", "acme"]), &mut app2);
        assert_eq!(rem.code, 0, "{:?}", rem.verdict);
        let after = Pins::load(&lib).unwrap();
        assert!(after.bundles.is_empty());
        assert!(after.tools.is_empty());
    }

    #[test]
    fn check_3_binary_disclosure_and_check_6_timeout() {
        let bin = b"\x00\x01\x02binary";
        let decl = ToolDecl { name: "bin".into(), purpose: "Binary".into(), entry: "tools/bin".into(), sha256: sha256_hex(bin), requested_access: vec!["none".into()] };
        let preview = format_tool_block(Some("acme"), &decl, bin, None, true);
        assert!(preview.contains(BINARY_DISCLOSURE));
        assert!(preview.contains(REQUESTED_ACCESS_LABEL));
        assert!(preview.contains("Approval covers ANY arguments"));

        // Timeout test: kill sleeping tool after 0.005 min (300ms).
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        let bdir = tmp.path().join("b-slow");
        let slow = b"#!/bin/sh\nsleep 30\n";
        make_signed_bundle(&lib, &bdir, "sloworg", "nap", "tools/nap.sh", slow, &["none"], "1.0.0");
        let mut app = AlwaysApprove::new();
        let added = bundle::command_with(&base_ctx(&lib, &["add", bdir.to_str().unwrap()]), &mut app);
        assert_eq!(added.code, 0, "{}: {}", added.verdict, added.text);
        assert_eq!(command(&base_ctx(&lib, &["tool", "approve", "sloworg:nap"]), &mut app).code, 0);
        let mut run_ctx = base_ctx(&lib, &["tool", "run", "sloworg:nap"]);
        run_ctx.timeout_as_given = Some("0.005".into());
        run_ctx.repo = Some(tmp.path().to_path_buf());
        let r = command(&run_ctx, &mut app);
        assert_eq!(r.code, 2, "{:?}", r.verdict);
        assert!(r.verdict.contains("timed out"), "{}", r.verdict);
        let leftovers: Vec<_> = fs::read_dir(lib.join(".cache")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("tool-run-")).collect();
        assert!(leftovers.is_empty(), "leftover scratch dirs after timeout: {leftovers:?}");
    }

    #[test]
    fn bundle_make_preserves_exact_tool_bytes_and_lists_tool_in_preview() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("lib");
        let home = tmp.path().join("home");
        fs::create_dir_all(&lib).unwrap();
        fs::create_dir_all(&home).unwrap();
        let src = tmp.path().join("org-src");
        let mut app = AlwaysApprove::new();

        let mut start_ctx = base_ctx(&lib, &["start", src.to_str().unwrap()]);
        start_ctx.home = Some(home.clone());
        start_ctx.name = Some("Acme Tools".into());
        let started = bundle::command_with(&start_ctx, &mut app);
        assert_eq!(started.code, 0, "{}: {}", started.verdict, started.text);

        // Intentionally use UTF-8 BOM + CRLF + non-NFC bytes so carry::normal() would alter sha256 if not exempt.
        let raw_tool = b"\xef\xbb\xbf#!/bin/sh\r\n# caf\x65\xcc\x81\r\necho exact\r\n";
        let sha = sha256_hex(raw_tool);
        fs::create_dir_all(src.join("tools")).unwrap();
        fs::write(src.join("knowledge/page.md"), "# Page\n\nSome knowledge.\n").unwrap();
        fs::write(src.join("tools/exact.sh"), raw_tool).unwrap();
        fs::set_permissions(src.join("tools/exact.sh"), fs::Permissions::from_mode(0o644)).unwrap();
        let mut manifest = fs::read_to_string(src.join("bundle.toml")).unwrap();
        manifest.push_str(&format!(
            "\n[[tools]]\nname = \"exact\"\npurpose = \"Check raw byte preservation\"\nentry = \"tools/exact.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"
        ));
        fs::write(src.join("bundle.toml"), manifest).unwrap();

        let mut make_app = AlwaysApprove::new();
        let mut make_ctx = base_ctx(&lib, &["make", src.to_str().unwrap()]);
        make_ctx.home = Some(home.clone());
        let made = bundle::command_with(&make_ctx, &mut make_app);
        assert_eq!(made.code, 0, "{}: {}", made.verdict, made.text);
        let make_preview = &make_app.previews[0];
        assert!(make_preview.contains("Declared tools (1)"), "{make_preview}");
        assert!(make_preview.contains("exact"), "{make_preview}");
        assert!(make_preview.contains(REQUESTED_ACCESS_LABEL), "{make_preview}");

        // Verify the emitted bundle file installs and preserves the exact raw bytes & sha256.
        let xbundle = PathBuf::from(made.data["file"].as_str().unwrap());
        let mut add_app = AlwaysApprove::new();
        let mut add_ctx = base_ctx(&lib, &["add", xbundle.to_str().unwrap()]);
        add_ctx.home = Some(home);
        let added = bundle::command_with(&add_ctx, &mut add_app);
        assert_eq!(added.code, 0, "{}: {}", added.verdict, added.text);
        let pins = Pins::load(&lib).unwrap();
        let installed_tool = lib.join(BUNDLES_DIR).join(&pins.bundles[0].dir).join("tools/exact.sh");
        let installed_bytes = fs::read(&installed_tool).unwrap();
        assert_eq!(installed_bytes, raw_tool, "tool bytes were altered during bundle make/add");
        assert_eq!(sha256_hex(&installed_bytes), sha);
    }

    #[test]
    fn timeout_kills_child_ignoring_sigterm() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        let bdir = tmp.path().join("b-stubborn");
        let stubborn = b"#!/bin/sh\ntrap '' TERM\nsleep 30\n";
        make_signed_bundle(&lib, &bdir, "stubborn", "hang", "tools/hang.sh", stubborn, &["none"], "1.0.0");
        let mut app = AlwaysApprove::new();
        let added = bundle::command_with(&base_ctx(&lib, &["add", bdir.to_str().unwrap()]), &mut app);
        assert_eq!(added.code, 0, "{}: {}", added.verdict, added.text);
        assert_eq!(command(&base_ctx(&lib, &["tool", "approve", "stubborn:hang"]), &mut app).code, 0);

        let mut run_ctx = base_ctx(&lib, &["tool", "run", "stubborn:hang"]);
        run_ctx.timeout_as_given = Some("0.005".into());
        run_ctx.repo = Some(tmp.path().to_path_buf());
        let start = Instant::now();
        let r = command(&run_ctx, &mut app);
        let elapsed = start.elapsed();
        assert_eq!(r.code, 2, "{:?}", r.verdict);
        assert!(r.verdict.contains("timed out"), "{}", r.verdict);
        assert!(elapsed < Duration::from_secs(10), "SIGKILL did not terminate stubborn child promptly: {elapsed:?}");
        let leftovers: Vec<_> = fs::read_dir(lib.join(".cache")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("tool-run-")).collect();
        assert!(leftovers.is_empty(), "leftover scratch dirs after SIGKILL timeout: {leftovers:?}");
    }

    #[test]
    fn symlinked_cache_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("lib");
        let outside = tmp.path().join("outside-cache");
        fs::create_dir_all(&lib).unwrap();
        fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, lib.join(".cache")).unwrap();
        let err = TempExec::create(&lib, "tool", b"#!/bin/sh\necho hi\n").err().unwrap();
        assert!(err.contains("symlink") || err.contains("real directory"), "unexpected error: {err}");
        assert!(fs::read_dir(&outside).unwrap().next().is_none(), "must not write into symlinked .cache");
    }
}
