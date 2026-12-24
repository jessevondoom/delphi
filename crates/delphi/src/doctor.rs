//! `delphi doctor` (`specs/006` §5): eight read-only, offline checks reporting ok / warn / fail / skipped.

use crate::home::{self, hash, is_protected, read_lock, Workspace};
use crate::lint::{self, Mode, Tree};
use crate::report::{Level, Report};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Logical overlay of a workspace (`specs/006` §3.1): base < core for Zone 1; team; local; operator
/// files under `operator/`; user theme packs under `themes/`.
pub fn overlay(ws: &Workspace, home: &Path) -> Tree {
    let mut files: BTreeMap<String, PathBuf> = BTreeMap::new();
    let add = |root: PathBuf, prefix: &str, files: &mut BTreeMap<String, PathBuf>| {
        for e in walkdir::WalkDir::new(&root).into_iter().flatten().filter(|e| !e.file_type().is_dir()) {
            let rel = e.path().strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            if rel == "manifest.lock" {
                continue;
            }
            files.insert(format!("{}{}", prefix, rel), e.path().to_path_buf());
        }
    };
    add(ws.dir.join("base"), "", &mut files);
    let builtin = files.clone();
    add(home.join("themes"), "themes/", &mut files);
    add(ws.dir.join("core"), "", &mut files);
    add(ws.dir.join("team"), "", &mut files);
    add(ws.dir.join("local/memory"), "memory/", &mut files);
    for root in delphi_core::sessions::roots(&ws.dir) {
        add(root, "missions/", &mut files);
    }
    let local_heur = ws.dir.join("local/heuristics.md");
    if local_heur.exists() {
        files.insert("heuristics.md".into(), local_heur);
    }
    let op = home.join("operator");
    for f in ["profile.md", "heuristics.md"] {
        if op.join(f).exists() {
            files.insert(format!("operator/{}", f), op.join(f));
        }
    }
    for d in ["core", "skills", "memory"] {
        add(op.join(d), &format!("operator/{}/", d), &mut files);
    }
    // Files still byte-identical to the release seed (any zone) may link to unseeded design records.
    let seed: BTreeMap<String, &[u8]> = crate::seed::files().into_iter().map(|f| (f.logical, f.bytes)).collect();
    let seeded: BTreeSet<String> = files.iter().filter(|(k, p)| seed.get(*k).map(|b| fs::read(p).map(|x| x == *b).unwrap_or(false)).unwrap_or(false)).map(|(k, _)| k.clone()).collect();
    Tree { mode: Mode::Workspace, files, seeded, builtin }
}

/// `doctor` options beyond the workspace.
#[derive(Default)]
pub struct Options {
    /// `--require-providers`: no configured endpoint is a failure, not a warning (`specs/006` §5).
    pub require_providers: bool,
}

pub fn run(home: &Path, ws: &Workspace, opts: &Options) -> Report {
    let mut r = Report::default();
    let tree = overlay(ws, home);

    // 1. Binary ↔ daemon version .
    let socks = fs::read_dir(home.join("run")).map(|d| d.flatten().filter(|e| e.path().extension().map(|x| x == "sock").unwrap_or(false)).count()).unwrap_or(0);
    if socks == 0 {
        r.push(Level::Skipped, "1 daemon-version", "", "no daemon running");
    } else {
        r.push(Level::Warn, "1 daemon-version", "", "a daemon socket is present; `delphi daemon status` shows which release it runs");
    }

    // 2. Zone 1 manifest lock integrity (workspace and operator release snapshots).
    check_manifest_lock(&ws.dir.join("base"), "base", &mut r);
    check_manifest_lock(&home.join("operator/base"), "operator/base", &mut r);
    match fs::read_to_string(ws.dir.join("config.toml")).map_err(|e| e.to_string()).and_then(|t| toml::from_str::<toml::Value>(&t).map_err(|e| e.to_string())) {
        Ok(_) => {}
        Err(e) => r.fail("3 taint-audit", "config.toml", format!("unreadable or invalid TOML: {}", e)),
    }

    // 3. Taint audit: protected files match ratified.lock (drift = pending proposal), ratified
    //    copies are intact, overrides are narrow-only, and the active theme is ratified.
    check_ratified(ws, home, &tree, &mut r);
    // `specs/158` §3.3: role manifests whose ID a release retired, read-only.
    crate::doctor_retired::check(ws, home, &mut r);
    // `specs/138b` §20.5: a commit journal of the app's one writer that only a person can settle, or a keep still finishing.
    if let Some((location, message)) = delphi_engine::ratify_commit::doctor_problem(&ws.dir) {
        r.fail("3 taint-audit", location, message);
    }
    check_overrides(ws, home, &mut r);
    check_zone_layout(ws, home, &mut r);

    // 4 + 5. Rule caps and links on the workspace overlay (lint checks reused).
    let lint_report = lint::run(&tree);
    let mut caps = 0;
    let mut links = 0;
    for f in lint_report.findings {
        // `about/` is the release's own read-only snapshot of its specs and reference (`specs/064` §7): its links point into the
        // repository it came from, and the release's own lint already checked them there.
        if f.location.starts_with("about/") {
            continue;
        }
        match f.check.as_str() {
            "rule-caps" => {
                caps += 1;
                r.push(f.level, "4 rule-caps", f.location, f.message);
            }
            "links" | "abs-paths" => {
                if f.level != Level::Skipped {
                    links += 1;
                    r.push(f.level, "5 links", f.location, f.message);
                }
            }
            // Schema, theme and canonical-name findings (specs/001 §1.2, §6.4 rule 3).
            other => r.push(f.level, &format!("3 {}", other), f.location, f.message),
        }
    }
    if caps == 0 {
        r.push(Level::Ok, "4 rule-caps", "", "heuristics and lessons within the Rule of 25, 6 KB and 350-character caps");
    }
    if links == 0 {
        r.push(Level::Ok, "5 links", "", "all links resolve (links to unseeded design records skipped)");
    }

    // 6. Retrieval index: the FTS5 tables against the chunks, and the vectors against the installed model.
    if ws.dir.join("local/state.db").exists() {
        match delphi_engine::kb::health(home, &ws.dir) {
            Err(e) => r.fail("6 retrieval-index", "local/state.db", format!("{}; `delphi kb reindex` rebuilds it from the Markdown", e)),
            Ok(h) => match (&h.installed_model, &h.indexed_model) {
                (None, _) => r.push(Level::Ok, "6 retrieval-index", "", format!("{} document(s), {} chunk(s); no embedding model, so search is lexical only", h.documents, h.chunks)),
                (Some(m), indexed) if indexed.as_deref() != Some(m.as_str()) && h.chunks > 0 => {
                    r.push(Level::Warn, "6 retrieval-index", "", format!("the index has no vectors from the installed model {}; run `delphi kb index`", m))
                }
                (Some(m), _) if h.vectors < h.chunks => r.push(Level::Warn, "6 retrieval-index", "", format!("{} of {} chunk(s) have no vector yet (model {}); run `delphi kb index`", h.chunks - h.vectors, h.chunks, m)),
                (Some(m), _) => r.push(
                    Level::Ok,
                    "6 retrieval-index",
                    "",
                    format!("{} document(s), {} chunk(s), all with vectors from {}; {}", h.documents, h.chunks, m, h.reranker.as_ref().map(|r| format!("results reranked by {}", r)).unwrap_or_else(|| "results are not reranked".into())),
                ),
            },
        }
    } else {
        r.push(Level::Skipped, "6 retrieval-index", "", "no state.db yet");
    }

    check_event_chains(&ws.dir, &mut r);
    check_usage_quality(&ws.dir, &mut r);

    // 7. Model access: offline, from config only (probing is `--probe`).
    let cfg = fs::read_to_string(ws.dir.join("config.toml")).unwrap_or_default();
    // 17. What research can reach before any run (specs/098 §7.5 item 9): facts, not errors.
    check_research(home, ws, &cfg, &mut r);
    // 19. Background validation (specs/040 §18.3): a fact when it is on and has stopped for a reason the operator should know.
    check_background_validation(ws, home, &cfg, &mut r);
    check_history(ws, &cfg, &mut r);
    // 21. Knowledge health (specs/119 §5): the same lines as `delphi kb health`, as facts.
    check_knowledge_health(home, ws, &mut r);
    // 22. Research recall across projects (specs/115 §4 item 3): the setting and the private projects.
    check_research_sharing(ws, &cfg, &mut r);
    // 23. Handling traits (specs/121 §3 item 5): what is labelled, what is not, and markings seen on paths not configured. A fact.
    if let Some(line) = delphi_engine::handling_reconcile::doctor_line(&ws.dir, home) {
        r.push(Level::Ok, "23 handling", "", line);
    }
    // 18. Settings that were removed because their features are always on (specs/098 §13.2): one line per key an old config still carries.
    check_removed_settings(&cfg, &mut r);
    // `specs/154` E1: the bridge is read as the daemon reads it, from the ratified copy; an unratified `[bridge]` comes first, naming `/ratify`.
    let served = check_bridge_ratified(&ws.dir, &cfg, &mut r);
    check_single_calls(&served, &mut r);
    check_bridge_clis(home, &served, &mut r);
    let endpoints = toml::from_str::<toml::Value>(&cfg).ok().and_then(|v| v.get("endpoints").and_then(|e| e.as_array()).map(|a| a.len())).unwrap_or(0);
    if endpoints == 0 && opts.require_providers {
        r.fail("7 model-access", "", "no endpoints configured and --require-providers was given (specs/009)");
    } else if endpoints == 0 {
        r.warn("7 model-access", "", "no endpoints configured: no model is configured for this workspace — run delphi setup (or `delphi endpoints add`, specs/009)");
    } else {
        r.push(Level::Ok, "7 model-access", "", format!("{} endpoint(s) configured; `delphi endpoints test --probe` tests them", endpoints));
        // Cached probe results (specs/009 §6): read offline, never refreshed here.
        let cache = fs::read_to_string(ws.dir.join("local/endpoint-capabilities.json")).ok().and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok()).unwrap_or_default();
        if cache.is_empty() {
            r.warn("7 model-access", "local/endpoint-capabilities.json", "no probe results yet: run `delphi endpoints test --probe` to learn what each endpoint really supports");
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        for c in &cache {
            let name = format!("{} / {}", c["endpoint_id"].as_str().unwrap_or("?"), c["model_id"].as_str().unwrap_or("?"));
            if c["auth"].as_str() != Some("ok") {
                r.warn("7 model-access", name, format!("last probe: {}", c["auth"].as_str().unwrap_or("unknown")));
            } else if now - c["probed_at"].as_i64().unwrap_or(0) >= 24 * 3600 {
                r.warn("7 model-access", name, "probe results are over 24 hours old: re-run `delphi endpoints test --probe`");
            } else if c["signature_round_trip"] == serde_json::Value::Bool(false) {
                r.warn("7 model-access", name, "reasoning signatures did not survive a round trip; Delphi will drop them for this endpoint");
            }
        }
    }

    // 7b. Connectors (specs/010 §9), offline: what is configured and whether its tool definitions are ratified.
    check_connectors(ws, &cfg, &mut r);

    // 8. Hygiene: clean projects, orphaned worktrees.
    check_hygiene(ws, home, &mut r);

    // 12. Added org bundles (specs/024 §4.6): the lock, the cache entry it points at, review dates.
    check_bundles(ws, home, &mut r);

    // 13. Joined Xenia stores (specs/011 §4.1): fewer than three admins, a freshness statement past half its life,
    //     tampering found by the last sync, contested records. Offline: it reads what the last sync accepted.
    check_xenia(home, delphi_xenia_now(), &mut r);

    // 10. Subscription harnesses (specs/009 §7B): installed and signed in, from the CLIs' own status commands.
    check_harnesses(Some(&ws.dir), &cfg, &run_cli, opts.require_providers, &mut r);
    let codex_meter = || delphi_engine::quota::read_codex("codex", std::time::Duration::from_secs(8));
    let claude_meter = || delphi_engine::quota::read_claude(&delphi_engine::quota::claude_token, &|t| delphi_engine::quota::fetch_claude_usage(t, std::time::Duration::from_secs(10)));
    let now_unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    check_seat_quota(&cfg, &run_cli, &codex_meter, &claude_meter, now_unix, &mut r);
    let copilot_catalog = || delphi_engine::model_catalog::read_live("copilot", std::time::Duration::from_secs(20));
    check_copilot_catalog(Some(&ws.dir), &cfg, &run_cli, &copilot_catalog, now_unix, &mut r);
    check_conformance(&ws.dir, &cfg, &run_cli, now_unix, &mut r);
    check_native_sandbox(&cfg, &mut r);
    check_app_key_grants(home, &cfg, &mut r);
    check_ratify_carriers(&cfg, &mut r);
    check_coverage_drift(&cfg, &help_page, &mut r);
    check_version_drift(&cfg, &run_cli, &mut r);
    check_mcp_policy(&cfg, &delphi_engine::policy::local_policy(&std::env::current_exe().unwrap_or_default()), &std::env::current_exe().unwrap_or_default(), &mut r);

    // 11. Model pool (specs/002 §4.1): which models are out of quota right now, from the daemon's saved state.
    check_pool(ws, home, &cfg, &mut r);
    // The family table (specs/091 SR-2): a file that does not parse, and entries past their expiry date.
    check_families(&ws.dir, &delphi_core::bundles::today(), &mut r);
    // The standing consent for foreign seats (specs/104 §5 item 4): from the ratified copy, and what it used in the last 24 hours.
    check_standing_consent(&ws.dir, &mut r);
    // Forge seats' read tools per carrier version (specs/135 section 14.7): probed, in grace, or bridge-only and why.
    check_forge_tools(&ws.dir, now_unix, &mut r);
    // A hand-kept BUILD-SLOTS.md (specs/135 §25.2 item 3): reported, never counted or written.
    check_legacy_slots(&cfg, now_unix, &mut r);
    // 25. The daemon's environment (specs/137 §4.1): its PATH, the recorded harness paths, the named credentials this terminal lacks.
    crate::doctor_daemon_env::check(&ws.dir, &cfg, &delphi_core::daemon_env::launcher_env(), &mut r);

    // 9. Sandbox (D-24): optional. Reported, never a warning unless the config asks for it and it is missing.
    let wanted = toml::from_str::<toml::Value>(&cfg).ok().and_then(|v| v.get("exec").and_then(|e| e.get("sandbox")).and_then(|s| s.as_str().map(String::from))).unwrap_or_else(|| "off".into());
    match (delphi_sandbox::detect(), wanted.as_str()) {
        (Some(mode), "prefer" | "required") => r.push(Level::Ok, "9 sandbox", "", format!("{} is active: commands run sandboxed and need no approval card", mode.name())),
        (Some(mode), _) => r.push(Level::Ok, "9 sandbox", "", format!("off by choice ({} is available; set `[exec] sandbox = \"prefer\"` to use it): commands ask for approval, like Claude Code", mode.name())),
        (None, "required") => r.fail("9 sandbox", "", "`[exec] sandbox = \"required\"` but no OS sandbox is available (sandbox-exec on macOS, bubblewrap on Linux): no command will run"),
        (None, "prefer") => r.warn("9 sandbox", "", "`[exec] sandbox = \"prefer\"` but no OS sandbox is available: commands run directly and ask for approval"),
        (None, _) => r.push(Level::Ok, "9 sandbox", "", "off (no OS sandbox is available either): commands ask for approval"),
    }
    if delphi_sandbox::detect().is_some() {
        let user_home = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from).unwrap_or_default();
        check_review_commands(&cfg, &user_home, &mut r);
    }
    // 9b. The authorized-test sandbox (specs/092 S2b): optional. A canary battery under the profile an operator-authorized test would
    // use. Nothing calls it from a run yet; an absent or failing profile only means such a test would refuse to start, so it is
    // never a failure of the doctor.
    let probe = delphi_sandbox::authorized::probe_authorized();
    if probe.is_ok() || probe.unavailable.is_some() {
        r.push(Level::Ok, "9b authorized-test sandbox", "", probe.summary());
    } else {
        r.warn("9b authorized-test sandbox", "", probe.summary());
    }
    // 14. The central error log (specs/039): the effective level and where it came from, the file, its size and the drops.
    check_error_log(home, &mut r);
    check_host_plugin(home, ws, &mut r);
    // 24. The desktop app (specs/122 §10.4): macOS only, facts and warnings, never a failure.
    if cfg!(target_os = "macos") {
        let user_home = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from);
        let canon = |p: PathBuf| fs::canonicalize(&p).unwrap_or(p);
        let running = std::env::current_exe().ok().map(canon);
        let finds = app_finds(user_home.as_deref()).map(canon);
        check_app(&AppProbes { user_home: user_home.as_deref(), delphi_home: home, system_dir: Path::new("/Applications"), own_version: env!("CARGO_PKG_VERSION"), running, finds, quarantined: &has_quarantine }, &mut r);
    }

    // Checks are pushed as they are cheap to run; show them in their numbered order.
    r.findings.sort_by_key(|f| f.check.split(' ').next().and_then(|n| n.parse::<u32>().ok()).unwrap_or(u32::MAX));
    r
}

/// What `24 app` looks at, each injectable so a test needs no real `~/Applications`.
struct AppProbes<'a> {
    user_home: Option<&'a Path>,
    delphi_home: &'a Path,
    own_version: &'a str,
    /// This program, and the `delphi` the desktop app would pick (the same order as `app/src-tauri/src/locate.rs`).
    running: Option<PathBuf>,
    finds: Option<PathBuf>,
    quarantined: &'a dyn Fn(&Path) -> bool,
    /// `/Applications`, or a folder standing in for it in a test.
    system_dir: &'a Path,
}

/// Is `com.apple.quarantine` set on `path`? Read with `getxattr`, so no process is started. Always false off macOS.
fn has_quarantine(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let (Ok(p), Ok(n)) = (std::ffi::CString::new(path.as_os_str().as_bytes()), std::ffi::CString::new("com.apple.quarantine")) else { return false };
        // SAFETY: both names are NUL-terminated C strings that outlive the call; a null value with size 0 only asks whether the attribute exists.
        unsafe { libc::getxattr(p.as_ptr(), n.as_ptr(), std::ptr::null_mut(), 0, 0, libc::XATTR_NOFOLLOW) >= 0 }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}

/// The installed `delphi` the app looks for first: `DELPHI_EXE`, `$DELPHI_INSTALL_DIR/delphi`, `~/.local/bin`, Homebrew's,
/// `/usr/local/bin` (the order of `locate::candidates`).
fn app_finds(user_home: Option<&Path>) -> Option<PathBuf> {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
    app_finds_in(var("DELPHI_EXE"), var("DELPHI_INSTALL_DIR"), user_home)
}

/// [`app_finds`], with the two variables given.
fn app_finds_in(exe: Option<PathBuf>, install_dir: Option<PathBuf>, user_home: Option<&Path>) -> Option<PathBuf> {
    exe.into_iter().chain(install_dir.map(|d| d.join("delphi"))).chain(user_home.map(|h| h.join(".local/bin/delphi"))).chain(["/opt/homebrew/bin/delphi", "/usr/local/bin/delphi"].map(PathBuf::from)).find(|p| p.is_file())
}

/// `CFBundleShortVersionString` of a bundle's `Contents/Info.plist` (the XML form the app's build writes), or `None`.
fn bundle_version(app: &Path) -> Option<String> {
    let text = fs::read_to_string(app.join("Contents/Info.plist")).ok()?;
    let key = "<key>CFBundleShortVersionString</key>";
    let after = &text[text.find(key)? + key.len()..];
    let start = after.find("<string>")? + "<string>".len();
    let v = after[start..].split("</string>").next()?.trim();
    (!v.is_empty() && v.len() <= 64).then(|| v.to_string())
}

/// `24 app` (specs/122 §10.4): where the desktop app is and whether it is a real folder, its version against this program's, a
/// quarantine flag on the bundle, an app in both places, the opt-out, and whether the `delphi` the app would find is this one.
/// Facts and warnings only: nothing here can fail the doctor. No app and no opt-out is "not installed (optional)".
fn check_app(p: &AppProbes, r: &mut Report) {
    const C: &str = "24 app";
    let places: Vec<PathBuf> = p.user_home.iter().map(|h| h.join("Applications/Delphi.app")).chain([p.system_dir.join("Delphi.app")]).collect();
    let mut real: Vec<&PathBuf> = Vec::new();
    let mut anything = false;
    for place in &places {
        match fs::symlink_metadata(place) {
            Ok(m) if m.is_dir() => {
                anything = true;
                real.push(place);
            }
            Ok(_) => {
                anything = true;
                r.warn(C, place.display().to_string(), "is not a real folder (a link?), so `delphi update` leaves it as it is and `delphi app` cannot start it from there");
            }
            Err(_) => {}
        }
    }
    let opted_out = crate::app_cmd::opted_out(p.delphi_home);
    if !anything && !opted_out {
        r.push(Level::Ok, C, "", "not installed (optional): install.sh and `delphi update` put it in ~/Applications on macOS");
    }
    for app in &real {
        match bundle_version(app).as_deref() {
            Some(v) if v == p.own_version => r.push(Level::Ok, C, app.display().to_string(), format!("installed, version {v}, the same as this program")),
            Some(v) => r.warn(C, app.display().to_string(), format!("version {v}, but this program is {}; `delphi update` brings them together", p.own_version)),
            None => r.warn(C, app.display().to_string(), "installed, but its version could not be read from Contents/Info.plist"),
        }
        if (p.quarantined)(app) {
            r.warn(C, app.display().to_string(), "carries the quarantine flag, so macOS may refuse to open it: allow it under System Settings, Privacy & Security (Open Anyway), or run `xattr -dr com.apple.quarantine <this path>`");
        }
    }
    if real.len() > 1 {
        r.warn(C, "", format!("the app is installed in both {} and {}; `delphi app` starts the one in /Applications first, and `delphi update` changes only the one in ~/Applications", real[1].display(), real[0].display()));
    }
    if !real.is_empty() {
        match (&p.running, &p.finds) {
            (Some(run), Some(find)) if run != find => r.warn(C, "", format!("the app would use {}, not this program ({}); run `delphi self-install` or set DELPHI_EXE", find.display(), run.display())),
            (_, None) if real.iter().any(|a| a.join("Contents/Resources/delphi").is_file()) => r.push(Level::Ok, C, "", "no delphi is installed, so the app would use its own copy; `delphi self-install` (from this program) puts one on your PATH"),
            (_, None) => r.warn(C, "", "the app would find no delphi to ask; run `delphi self-install` from this program"),
            _ => {}
        }
    }
    if opted_out {
        r.push(Level::Ok, C, crate::app_cmd::opt_out_path(p.delphi_home).display().to_string(), "opted out: `delphi update` and install.sh leave the desktop app alone; `delphi app opt-in` undoes it");
    }
}

/// `17 research` (spec 098 §7.5 item 9): read-only and offline. States the inside limits of research before a run, as facts: which
/// search engines are configured and whether each one's key is there, how many hosts the trusted list holds, how many documents the
/// knowledge base holds and in which zones, and the `thin_below` that decides when an answer says `coverage: thin`. A small list or
/// an empty knowledge base is a property of a young installation, so none of it is a warning; only a config the doctor cannot read is.
///
/// A key is checked without asking for it: an `env:` variable is looked up, anything else (a keychain entry, a command) is said to
/// be not checked here, because reading it could prompt or run a program.
/// The five settings `specs/098` §13.2 removed when it pulled their flags. An old config that still has one is read without error and the
/// key does nothing; this names each, once, so the operator can delete it. Nothing is changed.
const REMOVED_SETTINGS: [(&str, &str); 5] = [("hosts", "route_adopt"), ("hosts", "source_ladder"), ("seats", "red_team_kind"), ("research", "ladder"), ("research", "search_log")];

/// `7 model-access`, single calls (`specs/143` §2.7 item 5). Topic and search pages, their validator, summaries and the scout's calls
/// each send one prompt and read one answer. When every allowed endpoint is a harness, either a harness serves them through the
/// single-turn bridge (an ordinary line that names it), or nothing does (a warning that names both remedies: an API-key endpoint,
/// §2.5, and the bridge's key). With any other allowed endpoint there is nothing to say.
pub(crate) fn check_single_calls(cfg_text: &str, r: &mut Report) {
    use delphi_adapter::config::{AccessPath, Config};
    let Ok(cfg) = Config::parse(cfg_text) else { return };
    if cfg.endpoints.is_empty() || cfg.endpoints.iter().any(|e| e.path != AccessPath::Harness && cfg.is_allowed(&e.id)) {
        return;
    }
    use crate::subscription_only as only;
    match only::single_call_server(&cfg, "scout").or_else(|| only::single_call_server(&cfg, "writer")) {
        Some(endpoint) => r.push(Level::Ok, "7 model-access", "config.toml", format!("single model calls (topic and search pages, their validator, summaries, the scout's calls) are served by the harness `{endpoint}`, one prompt and one answer with its tools off; they spend that subscription's own quota")),
        // `specs/154` §4.3: a short first line that fits the startup notice, then the cure, then the detail.
        None => {
            let (first, cure) = match (only::claude_only(&cfg), only::copilot_only(&cfg)) {
                (true, _) => (only::CLAUDE_FIRST_LINE, only::CLAUDE_CURE),
                (false, true) => (only::OTHER_FIRST_LINE, only::COPILOT_CURE),
                (false, false) => (only::OTHER_FIRST_LINE, only::OTHER_CURE),
            };
            r.warn("7 model-access", "config.toml", format!("{first}\n{cure}\n{DETAIL}"));
        }
    }
}

/// The first line of `7 model-access` about the bridge when the live `[bridge]` is not the one the daemon serves (`specs/154` §4.2,
/// erratum E1): the whole table is pinned, so until the operator ratifies it the daemon serves the last ratified `[bridge]`, or none.
/// An update never ratifies; the cure is `/ratify`. Returns `live` with the served `[bridge]` in place of its own, which the bridge
/// checks after it read, so they say what the daemon will do.
pub(crate) fn check_bridge_ratified(ws_dir: &Path, live: &str, r: &mut Report) -> String {
    let Ok((effective, _)) = delphi_engine::boot::effective_config(ws_dir, live) else { return live.to_string() };
    let (Ok(mut root), Ok(eff)) = (toml::from_str::<toml::Value>(live), toml::from_str::<toml::Value>(&effective)) else { return live.to_string() };
    let (mine, theirs) = (root.get("bridge").cloned(), eff.get("bridge").cloned());
    if mine == theirs {
        return live.to_string();
    }
    let what = if theirs.is_some() { "the daemon serves the last ratified [bridge] settings" } else { "the bridge is not served: neither claude nor copilot serves single calls" };
    r.warn("7 model-access", "bridge", format!("{BRIDGE_UNRATIFIED}: {what} until you run /ratify (in the console) and approve the change. An update never ratifies it for you"));
    let Some(table) = root.as_table_mut() else { return live.to_string() };
    table.remove("bridge");
    if let Some(b) = theirs {
        table.insert("bridge".into(), b);
    }
    toml::to_string(&root).unwrap_or_else(|_| live.to_string())
}

/// The start of [`check_bridge_ratified`]'s line.
pub(crate) const BRIDGE_UNRATIFIED: &str = "the [bridge] settings in config.toml are not ratified";

/// The detail under the single-calls warning's first two lines.
const DETAIL: &str = "every allowed endpoint is a harness and none serves a single model call, so topic and search pages, their validator, summaries and the scout's calls cannot run. Either add an endpoint with path = \"api\" (or a cloud or gateway one) to [[endpoints]] and allowed_endpoints, or let a harness serve single calls: [routing] single_call_harness = \"auto\" (the default) or \"on\", with a CLI that can run one prompt with its tools off and its token named: claude, in [bridge.claude] credential (`delphi bridge setup claude` stores it), or copilot once its probe has passed (`delphi bridge setup copilot`); never agy or codex";

/// `7 model-access`, the bridge's CLIs (`specs/143` AC-10, slice C): for each CLI a harness endpoint names, whether the single-turn
/// bridge may launch it and, when not, exactly why: `codex` by design (the items of the recipe it has no equivalent for), `copilot`
/// until its probe passes for the program installed now (the failing check of its last probe, when one failed), any CLI without its
/// token. A failed probe is a warning; the rest are facts. Only the configuration, the probe's report and the program's file
/// metadata are read; nothing is run.
fn check_bridge_clis(home: &Path, cfg_text: &str, r: &mut Report) {
    use delphi_adapter::config::{AccessPath, Config};
    use delphi_engine::harness::Cli;
    use delphi_engine::harness_single::{eligibility, ProbeReport};
    let Ok(cfg) = Config::parse(cfg_text) else { return };
    for harness in ["claude", "copilot", "codex"] {
        if !cfg.endpoints.iter().any(|e| e.path == AccessPath::Harness && e.harness.as_deref().unwrap_or("claude") == harness) {
            continue;
        }
        let cli = Cli::from_harness(harness).expect("a known CLI");
        let report = ProbeReport::load(home, cli);
        let subject = format!("bridge {harness}");
        match eligibility(&cfg, harness, cli.program()) {
            Ok(()) => {
                let probed = report.filter(|p| p.passed).map(|p| format!("; probe passed {} for model `{}`, served `{}`", p.at, p.model, p.served.as_deref().unwrap_or("?"))).unwrap_or_default();
                r.push(Level::Ok, "7 model-access", subject, format!("{harness}: eligible to serve single calls through the bridge, tools off by construction{probed}"));
            }
            Err(why) => match report.filter(|p| !p.passed && cli != Cli::Codex) {
                Some(p) => r.warn("7 model-access", subject, format!("{harness}: not eligible for single calls; its last probe ({}) failed at {}. {why}", p.at, p.failure().unwrap_or_default())),
                None => r.push(Level::Ok, "7 model-access", subject, format!("{harness}: not eligible for single calls: {why}")),
            },
        }
    }
}

fn check_removed_settings(cfg_text: &str, r: &mut Report) {
    let Ok(root) = toml::from_str::<toml::Value>(cfg_text) else { return };
    for (table, key) in REMOVED_SETTINGS {
        if root.get(table).and_then(|t| t.get(key)).is_some() {
            r.warn("18 removed-settings", "config.toml", format!("[{table}] {key} was removed; the feature is always on; see specs/098 section 13.2"));
        }
    }
}

/// `specs/135` §14.2: each command a cross-family review runs (`[forge] review_commands`, or the `[exec]` test and check commands) must
/// name a program the investigation sandbox can start: on `[exec] env.PATH` and inside a system or `[exec] toolchain` directory. A warning
/// per command that would not; nothing when none is configured. Only the file system is read.
fn check_review_commands(cfg_text: &str, user_home: &Path, r: &mut Report) {
    let Ok(root) = toml::from_str::<toml::Value>(cfg_text) else { return };
    let exec = delphi_engine::exec::ExecConfig::from_root(&root, user_home);
    let configured: Vec<Vec<String>> = match delphi_engine::boot::settings_from(&root).review_commands {
        Some(cmds) => cmds.into_iter().map(|c| c.argv).collect(),
        None => [exec.test_command.clone(), exec.check_command.clone()].into_iter().flatten().collect(),
    };
    let path = exec.env.get("PATH").cloned().unwrap_or_else(|| "/usr/bin:/bin".into());
    let roots: Vec<PathBuf> = delphi_sandbox::system_read_only().into_iter().chain(exec.toolchain.iter().cloned()).collect();
    for argv in &configured {
        if let Some(why) = delphi_engine::review_job::program_problem(argv, &path, &roots) {
            r.warn("9c review-commands", "config.toml", format!("a review command will not start in the sandbox ({}): {why}. See `[exec] toolchain` and `[exec] env.PATH` (specs/135 section 14.2)", argv.join(" ")));
        }
    }
}

/// The project history (`specs/102` §7 item 6): on or off, how many records, whether the chain verifies, whether the key is usable. It reads
/// the store's metadata and verifies the chain; it prints no record text and makes no file (a fresh install says "off (default)").
fn check_history(ws: &Workspace, cfg_text: &str, r: &mut Report) {
    let settings = cfg_text.parse::<toml::Value>().ok().map(|v| delphi_engine::history_record::Settings::parse(&v).0).unwrap_or_default();
    let now = delphi_core::xenia_index::unix_of(&delphi_core::time::now_rfc3339()).unwrap_or(0);
    let (problem, line) = delphi_engine::history_manage::doctor_line(&delphi_engine::history_manage::overview(&ws.dir, &settings, now));
    if problem {
        r.warn("20 history", "local/history", line);
    } else {
        r.push(Level::Ok, "20 history", "", line);
    }
}

/// `21 knowledge-health` (`specs/119` §5 item 1): the figures of `delphi kb health`, read from the files and written nowhere. Each is a
/// fact, never a warning: an empty library is a property of a young install (as check 17 treats it), and a line that marks a
/// stalled loop already says so in words and names the command that helps. The one exception is the share of service searches that
/// missed the vector deadline in the last 24 hours: above 5% it is a warning (`specs/140` §2.5 item 3).
fn check_knowledge_health(home: &Path, ws: &Workspace, r: &mut Report) {
    let now = delphi_core::xenia_index::unix_of(&delphi_core::time::now_rfc3339()).unwrap_or(0);
    for line in delphi_engine::knowledge_health::gather(home, &ws.dir, now).lines(now) {
        if line.warn {
            r.warn("21 knowledge-health", delphi_engine::knowledge_health::MODES_FILE, line.text);
        } else {
            r.push(Level::Ok, "21 knowledge-health", "", line.text);
        }
    }
}

/// `22 research-sharing` (`specs/115` §4 item 3): the `[projects] research_sharing` setting as the next search will read it, and the
/// projects the operator marked private, by name. A fact; only a value that is neither word is a warning, because it is then read as
/// `project` (what cannot be read shares nothing), which may not be what the operator meant.
fn check_research_sharing(ws: &Workspace, cfg_text: &str, r: &mut Report) {
    const CHECK: &str = "22 research-sharing";
    let set = toml::from_str::<toml::Value>(cfg_text).ok().and_then(|v| v.get("projects").and_then(|p| p.get("research_sharing")).cloned());
    if let Some(v) = set.filter(|v| !matches!(v.as_str(), Some("project" | "workspace"))) {
        r.warn(CHECK, "config.toml", format!("[projects] research_sharing = {v} is neither \"project\" nor \"workspace\": it is read as \"project\" (nothing is shared between projects)"));
    }
    r.push(Level::Ok, CHECK, "", delphi_engine::scope::research_sharing_line(&ws.dir));
}

/// Background validation says something only when it is switched on: whether it is running, or why it stopped (a cap, a backlog, a rolled-back tier).
fn check_background_validation(ws: &Workspace, home: &Path, cfg_text: &str, r: &mut Report) {
    let now = delphi_core::xenia_index::unix_of(&delphi_core::time::now_rfc3339()).unwrap_or(0);
    let s = delphi_engine::fact_background::status_from_files(&ws.dir, home, cfg_text, now);
    if !s.enabled {
        return;
    }
    let msg = s.doctor_fact().unwrap_or_else(|| format!("background validation is on: {} of {} tokens today, {} claim(s) checked", s.tokens_today, s.cap_today, s.claims_total));
    r.push(Level::Ok, "19 background-validation", "", msg);
}

fn check_research(home: &Path, ws: &Workspace, cfg_text: &str, r: &mut Report) {
    const CHECK: &str = "17 research";
    let root: toml::Value = toml::from_str(cfg_text).unwrap_or_else(|_| toml::Value::Table(Default::default()));
    let gemini = root.get("endpoints").and_then(|e| e.as_array()).is_some_and(|a| a.iter().any(|e| e.get("family").and_then(|f| f.as_str()) == Some("gemini")));
    let search = match root.get("search") {
        Some(t) => delphi_adapter::research::SearchConfig::parse(t, gemini),
        None => Ok(delphi_adapter::research::SearchConfig::default()),
    };
    match search {
        Err(errs) => r.warn(CHECK, "config.toml", format!("[search] cannot be read, so research cannot run: {}", errs.join("; "))),
        // spec 119 §2 item 3 and §13.2 item 9: a missing engine is a fact on a quiet install and a warning once research has run with
        // no web search: the count is of such runs in the last 30 days, read from the daemon's own tally (the brief's count).
        Ok(s) if s.providers.is_empty() => {
            let now = delphi_core::xenia_index::unix_of(&delphi_core::time::now_rfc3339()).unwrap_or(0);
            let no_web = delphi_engine::research_asks::counts_since(&ws.dir, now - delphi_engine::research_asks::THIRTY_DAYS).no_web;
            let fact = "search: no engine is configured (`providers = []` under [search]), so research sends no web search of its own: in a host session the host's tools search, and otherwise a run reads only what Delphi holds and the trusted sites it knows";
            if no_web > 0 {
                r.warn(CHECK, "config.toml", format!("{fact}; research ran {no_web} time(s) with no web search in the last 30 days; run `{}`", delphi_engine::research_setup::SETUP_COMMAND));
            } else {
                r.push(Level::Ok, CHECK, "", format!("{fact}; `{}` sets one up", delphi_engine::research_setup::SETUP_COMMAND));
            }
        }
        Ok(s) => {
            let names: Vec<&str> = s.providers.iter().map(|p| p.name()).collect();
            r.push(Level::Ok, CHECK, "", format!("search: {}{}", names.join(", "), if s.explicit { "" } else { " (the default, keyless)" }));
            for p in s.providers.iter().filter(|p| p.needs_key()) {
                let cred = s.settings.get(p.name()).and_then(|x| x.credential.as_deref()).unwrap_or("");
                let fact = match delphi_adapter::credential::CredentialRef::parse(cred) {
                    Ok(delphi_adapter::credential::CredentialRef::Env(var)) if std::env::var(&var).is_ok_and(|v| !v.is_empty()) => format!("key: the variable {} is set", var),
                    Ok(delphi_adapter::credential::CredentialRef::Env(var)) => format!("key: the variable {} is not set, so this engine is passed over", var),
                    Ok(_) => "key: not checked here (a keychain entry or a command would be read at run time)".to_string(),
                    Err(_) => "key: no credential is configured, so this engine is passed over".to_string(),
                };
                r.push(Level::Ok, CHECK, p.name(), fact);
            }
        }
    }
    // spec 119 §17 (defect D2): the runner's scout makes single-turn model calls, which no harness endpoint serves.
    if delphi_adapter::config::Config::parse(cfg_text).is_ok_and(|c| !c.endpoints.is_empty() && !delphi_engine::research::scout_configured(&c)) {
        r.push(Level::Ok, CHECK, "config.toml", "scout: no configured endpoint can serve the scout's single model calls (a harness never does), so Delphi's own runner keeps no claim; in a host session with a web search, research uses the host's search instead");
    }
    let trusted = match delphi_engine::research_setup::lists(&ws.dir, home) {
        Ok(l) => format!("trusted list: {} host(s)", l.len()),
        Err(e) => format!("trusted list: could not be read ({})", e.chars().take(120).collect::<String>()),
    };
    let kb = match delphi_engine::kb::zone_counts(&ws.dir) {
        Ok(z) if z.is_empty() => "knowledge base: no documents indexed yet".to_string(),
        Ok(z) => format!("knowledge base: {} document(s) ({})", z.iter().map(|(_, n)| n).sum::<usize>(), z.iter().map(|(zone, n)| format!("{} {}", zone, n)).collect::<Vec<_>>().join(", ")),
        Err(_) => "knowledge base: not readable (see check 6)".to_string(),
    };
    let thin = delphi_engine::boot::settings_from(&root).thin_below;
    // spec 098 §12 item 16: how far the one egress check reaches today, said plainly, with the paths still unaudited by name.
    let (mut guarded, mut proven, mut open) = (0usize, 0usize, Vec::new());
    for (channel, _, wired) in delphi_engine::egress::PATHS {
        match wired {
            delphi_engine::egress::Wired::Yes => guarded += 1,
            delphi_engine::egress::Wired::NoEntryText { .. } => proven += 1,
            delphi_engine::egress::Wired::Unaudited => open.push(format!("{channel:?}")),
        }
    }
    let egress = format!("outbound paths: {guarded} guarded by the egress check, {proven} shown to carry no entry text, {} not yet audited{}", open.len(), if open.is_empty() { String::new() } else { format!(" ({})", open.join(", ")) });
    r.push(Level::Ok, CHECK, "", format!("{}; {}; an answer from fewer than {} kept claims says coverage: thin ([research] thin_below); {}", trusted, kb, thin, egress));
    // spec 101 §4 item 4: with the switch on, the retraction snapshot's age is a fact the operator needs: a missing or old one checks nothing
    // or checks against old data. Off says nothing (the library as spec 098 left it). Read-only; no file but the snapshot is opened.
    // The switch is on unless the operator turns it off (spec 119 §14 item 3). A workspace that never set it and never imported the
    // data is told so as a fact, not a warning: nothing the operator chose is failing. One that set it, or whose data is old, is warned.
    let st = delphi_engine::boot::settings_from(&root);
    if st.retractions {
        let line = delphi_engine::retractions::Policy::load(&home.join("library"), true).status_line(&delphi_core::time::now_rfc3339(), st.retractions_stale_days);
        let chosen = root.get("research").and_then(|r| r.get("retractions")).is_some();
        if line.contains("none loaded") && !chosen {
            r.push(Level::Ok, CHECK, "", format!("{line}; retraction lookup is on by default and checks nothing until you import the Retraction Watch file with `delphi research retractions import <file>`"));
        } else if line.contains("stale") || line.contains("none loaded") {
            r.warn(CHECK, "config.toml", format!("{line}; import the Retraction Watch file with `delphi research retractions import <file>`"));
        } else {
            r.push(Level::Ok, CHECK, "", line);
        }
    }
    // spec 098 §7.2: a private entry is never placed in a foreign-family seat's prompt whatever this says; `allow` also lets the host's own
    // family read private entries, which is worth knowing once the install holds any.
    let allow = root.get("library").and_then(|l| l.get("private_to_models")).and_then(|v| v.as_str()) == Some("allow");
    // spec 098 §6 and §13 (S9): a finished Council, Panel or red-team review expects a host summary. Delphi only counts the ones with none; it
    // cannot make a host write one and never holds a result back for it, so this is a fact and not a warning.
    let missing = delphi_engine::host_rpc::summaries_missing_in(&ws.dir);
    if missing > 0 {
        r.push(Level::Ok, CHECK, "", format!("{missing} finished Council, Panel or red-team review(s) have no host summary recorded after them (best effort: ask the host to call record_session_summary)"));
    }
    // spec 108 M1: how often hosts recall what earlier sessions left (one `host.sessions_recalled` event per call; ids only). A fact.
    let (recalls, recalling) = delphi_engine::host_recall::usage_in(&ws.dir);
    if recalls > 0 {
        r.push(Level::Ok, CHECK, "", format!("recall_sessions: called {recalls} time(s) by {recalling} host session(s)"));
    }
    // spec 103 M1, M2: the marks and the sends held for the operator's answer. Shown once anything is marked or counted; a fact, not a warning.
    let seen = delphi_engine::private_read::counter(&ws.dir);
    if seen.keys_marked > 0 || seen.outbound_would_change > 0 || seen.connector_would_change > 0 {
        r.push(Level::Ok, CHECK, "", delphi_engine::private_read::status_line(&ws.dir));
    }
    let private = delphi_engine::host_noted::private_count(&ws.dir);
    if allow && private > 0 {
        r.warn(CHECK, "config.toml", format!("[library] private_to_models = \"allow\" while {private} private entr{} exist: a private entry can reach a model of the host's own family (never a foreign family). Set it to \"deny\" to keep them out of every prompt", if private == 1 { "y" } else { "ies" }));
    }
}

/// `14 error-log`: read-only; says what is recorded and where, and warns when records were lost.
/// `16 usage-quality` (spec 093 §5 I): read-only. Lists `agent.usage` calls whose price, model or token receipt is unknown.
/// Today the usage and spend totals add such a call as 0 (`Ledger::totals`, `usage.get`, the observer), so they understate real use
/// by an amount nobody can state; this check says how many and which. It is not a fix: making the totals skip them needs a field
/// on `Totals` and is its own slice. Not flagged, because they are expected: a cancelled or interrupted span (charged at its
/// reservation, `usage_source = estimated`) and a call on a `cost_model = "local"` endpoint (free, with no prices by design).
/// Output is a count and at most 10 examples: ids, model and the missing field only, never prompt or response text.
fn check_usage_quality(ws: &Path, r: &mut Report) {
    const SHOWN: usize = 10;
    let local: std::collections::HashSet<String> = toml::from_str::<toml::Value>(&fs::read_to_string(ws.join("config.toml")).unwrap_or_default())
        .ok()
        .and_then(|v| {
            v.get("endpoints").and_then(|e| e.as_array()).map(|a| a.iter().filter(|e| e.get("cost_model").and_then(|c| c.as_str()) == Some("local")).filter_map(|e| e.get("id").and_then(|i| i.as_str()).map(String::from)).collect())
        })
        .unwrap_or_default();
    let (mut calls, mut bad, mut unreadable) = (0u64, 0u64, 0u64);
    let mut examples: Vec<(String, String)> = Vec::new();
    for (id, path) in delphi_core::sessions::dirs(ws).into_iter().filter(|(_, p)| p.join("events").is_dir()) {
        let Ok(events) = delphi_core::log::replay(&path) else {
            unreadable += 1;
            continue;
        };
        for e in events.iter().filter(|e| e.kind == "agent.usage") {
            calls += 1;
            let p = &e.payload;
            let mut missing: Vec<&str> = Vec::new();
            if e.model_id.as_deref().map(str::trim).unwrap_or("").is_empty() {
                missing.push("model unknown (no model_id)");
            }
            match p["cost_model"].as_str() {
                Some("metered" | "subscription") => {}
                _ => missing.push("cost_model missing"),
            }
            if !p["cost_usd"].is_number() {
                missing.push("cost_usd missing");
            }
            let tokens: u64 = ["input_tokens", "cache_read_tokens", "cache_write_tokens", "output_tokens", "thinking_tokens"].iter().map(|k| p[*k].as_u64().unwrap_or(0)).sum();
            let ok = matches!(p["outcome"].as_str(), None | Some("ok"));
            match p["usage_source"].as_str() {
                Some("reported") => {}
                // A successful call whose tokens were estimated has no receipt; a cancelled or interrupted one is charged at its
                // reservation on purpose.
                Some("estimated") if ok => missing.push("token receipt estimated, not reported"),
                Some("estimated") => {}
                _ => missing.push("usage_source missing"),
            }
            if ok && tokens == 0 {
                missing.push("token receipt missing (no tokens)");
            }
            let on_local = e.endpoint_id.as_deref().is_some_and(|id| local.contains(id));
            if p["cost_model"].as_str() == Some("metered") && ok && tokens > 0 && p["cost_usd"].as_f64().unwrap_or(0.0) == 0.0 && !on_local {
                missing.push("price unknown (metered, tokens but cost 0)");
            }
            if !missing.is_empty() {
                bad += 1;
                if examples.len() < SHOWN {
                    examples.push((
                        format!("{id} seq {} task {}", e.seq, e.task_id.as_deref().unwrap_or("?")),
                        format!("model {}: {}", e.model_id.as_deref().filter(|m| !m.is_empty()).unwrap_or("?"), missing.join(", ")),
                    ));
                }
            }
        }
    }
    if unreadable > 0 {
        r.push(Level::Skipped, "16 usage-quality", "", format!("{unreadable} mission log(s) could not be read and were not checked"));
    }
    if bad == 0 {
        if calls > 0 {
            r.push(Level::Ok, "16 usage-quality", "", format!("{calls} usage record(s), none with an unknown price, model or token receipt"));
        }
        return;
    }
    r.warn(
        "16 usage-quality",
        "",
        format!("{bad} of {calls} usage record(s) have an unknown price, model or token receipt. The usage and spend totals add each one as 0, so they understate real use by an amount that cannot be stated. Showing {}:", examples.len()),
    );
    for (loc, msg) in examples {
        r.warn("16 usage-quality", loc, msg);
    }
}

/// The event hash chain of every mission (`specs/040` §21.6): a break or a cut tail is a failure, an unchained log is said so.
fn check_event_chains(ws: &Path, r: &mut Report) {
    let (mut ok, mut unchained) = (0u64, 0u64);
    for (id, path) in delphi_core::sessions::dirs(ws).into_iter().filter(|(_, p)| p.join("events").is_dir()) {
        let stored = delphi_core::ledger::Ledger::stored_chain_head(&ws.join("local/state.db"), &id);
        match delphi_core::log::verify_chain(&path).map(|c| c.against_stored_head(stored)) {
            Err(e) => r.fail("8 event-chain", &id, format!("the log cannot be read: {e}")),
            Ok(c) if c.broken.is_some() => r.fail("8 event-chain", &id, c.broken.unwrap_or_default()),
            Ok(c) if c.chained == 0 => unchained += 1,
            Ok(c) => {
                ok += 1;
                unchained += u64::from(c.unchained > 0);
            }
        }
    }
    if ok + unchained > 0 {
        r.push(Level::Ok, "8 event-chain", "", format!("{ok} mission log(s) chain-verified; {unchained} with events from before the chain (unchained, not covered)"));
    }
}

/// The Delphi plugin in Claude Code, Copilot CLI and Codex (spec 071 E2, E4a, E4c): read-only, offline, and never a failure; the fix is printed, not run.
/// A host with no Delphi plugin and no state files at all is skipped quietly. Then the ordered host chain (spec 083 S1).
fn check_host_plugin(home: &Path, ws: &Workspace, r: &mut Report) {
    let Some(h) = std::env::var("HOME").ok().filter(|h| Path::new(h).is_absolute()) else {
        r.push(Level::Skipped, "15 host-plugin", "claude-code, copilot, codex", "HOME is unset, so the hosts' plugin state cannot be read");
        host_chain(&ws.dir, None, &probe_socket, &[], r);
        return;
    };
    r.push(Level::Ok, "15 host-plugin", "launch path", crate::launch_path_line(Path::new(&h)));
    // Spec 074 §10.1: the plugin launches `~/.local/bin/delphi`; an installed plugin that cannot is a warning, with the cure.
    let launch = crate::launchable_now(Path::new(&h));
    let mut checks = Vec::new();
    for host in ["claude-code", "copilot", "codex", "agy"] {
        let Ok(c) = delphi_engine::mcp_check::check_host(host, Path::new(&h), env!("CARGO_PKG_VERSION")) else { continue };
        let or = crate::connect_cmd::update_pointer(host, c.state).map(|p| format!(", or `{p}`")).unwrap_or_default();
        let msg = format!("{}: {}. Launchable: {}{}{or}", c.state.name(), c.detail, launch.line(), c.fix.as_ref().map(|f| format!(". Fix: `{f}`")).unwrap_or_default());
        match c.state {
            delphi_engine::mcp_check::State::Configured if !launch.ok => r.warn("15 host-plugin", host, msg),
            delphi_engine::mcp_check::State::Configured => r.push(Level::Ok, "15 host-plugin", host, msg),
            delphi_engine::mcp_check::State::Stale | delphi_engine::mcp_check::State::Incompatible => r.warn("15 host-plugin", host, msg),
            _ => r.push(Level::Skipped, "15 host-plugin", host, msg),
        }
        checks.push((host, c));
    }
    // Spec 098 §4: the capability map the plugin carries (`adapter.json`) against the one this binary names in its pack headers.
    // A warning, never a failure, and silent when the plugin's folder cannot be read safely.
    if let Some((same, detail)) = delphi_engine::mcp_check::check_claude_adapter(Path::new(&h), &delphi_engine::mcp_hosts::claude_code_adapter_json()) {
        if same {
            r.push(Level::Ok, "15 host-plugin", "claude-code adapter", detail);
        } else {
            r.warn("15 host-plugin", "claude-code adapter", format!("{detail}. Fix: `claude plugin update delphi@delphi`"));
        }
    }
    if let Some(agy_adapter) = delphi_engine::mcp_hosts::adapter_json("agy") {
        if let Some((same, detail)) = delphi_engine::mcp_check::check_agy_adapter(Path::new(&h), &agy_adapter) {
            if same {
                r.push(Level::Ok, "15 host-plugin", "agy adapter", detail);
            } else {
                r.warn("15 host-plugin", "agy adapter", format!("{detail}. Fix: `delphi connect agy`"));
            }
        }
    }
    // Spec 126 §6: the close sources the operator's hosts have, from the capabilities map. Information, never a failure: a missing
    // group is the operator's to connect, and a missing map is simply not reported.
    if let Some(map) = delphi_engine::hostmap::load(home) {
        r.push(Level::Ok, "15 host-plugin", "close sources", delphi_engine::hostmap::reach_line(&map));
    }
    let sock = delphi_core::spawn::layout(home, &ws.dir).ok().map(|l| l.host_sock);
    host_chain(&ws.dir, sock.as_deref(), &probe_socket, &checks, r);
}

/// What connecting to the host socket showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Probe {
    /// Something accepted the connection.
    Reachable,
    /// No socket file: no daemon for this workspace.
    Absent,
    /// A socket file nobody listens on: a daemon that died.
    Stale,
    /// Anything else, including no answer in time.
    Unknown,
}

/// Connect and close, with a short timeout. No byte is sent, so no method runs: it cannot spend tokens or stage anything.
fn probe_socket(path: &Path) -> Probe {
    let p = path.to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(std::os::unix::net::UnixStream::connect(&p).map(drop));
    });
    match rx.recv_timeout(std::time::Duration::from_millis(500)) {
        Ok(Ok(())) => Probe::Reachable,
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => Probe::Absent,
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => Probe::Stale,
        _ => Probe::Unknown,
    }
}

// The fixed table of printed fixes (spec 083 S3). Text only: doctor never runs one, and none names an operator path.
const FIX_DAEMON: &str = "start Delphi with `delphi` (it starts the daemon), or `delphi daemon restart`";
const FIX_ENABLED: &str = "in the console type `/mcp on`, or set `enabled = true` under `[mcp]` in config.toml";
const FIX_CONFIG: &str = "repair config.toml so that it parses as TOML, then run `delphi doctor` again";

/// The links host tools depend on, in order: (1) the daemon answers on its host socket, (2) `[mcp] enabled`, (3) a host has the
/// plugin. Names the first link that fails and prints its fix; a link whose state cannot be read is unknown, never healthy.
fn host_chain(ws_dir: &Path, sock: Option<&Path>, probe: &dyn Fn(&Path) -> Probe, hosts: &[(&str, delphi_engine::mcp_check::Check)], r: &mut Report) {
    use delphi_engine::mcp_check::State;
    const C: &str = "15 host-chain";
    // (state, what, fix): `None` for a link that holds.
    let mut first: Option<(usize, &str, String, Option<String>)> = None;
    let mut note = |n: usize, name: &'static str, ok: bool, unknown: bool, what: String, fix: Option<String>, r: &mut Report| {
        let loc = format!("link {n} {name}");
        if ok {
            r.push(Level::Ok, C, loc, what);
        } else {
            let shown = match &fix {
                Some(f) if !unknown => format!("{what}. Fix: {f}"),
                _ => what.clone(),
            };
            r.push(Level::Skipped, C, loc, shown); // never a warning: a daemon that is not running is normal, and host tools are optional
            if first.is_none() {
                first = Some((n, name, what, fix));
            }
        }
    };

    // 1. The daemon, by connect-and-close on the host socket (`<hash>.host.sock`, made by the daemon: `delphi __core`).
    let sock_name = sock.and_then(|s| s.file_name()).map(|n| format!("run/{}", n.to_string_lossy()));
    let (ok, unknown, what, fix) = match (sock, &sock_name) {
        (Some(s), Some(n)) => match probe(s) {
            Probe::Reachable => (true, false, format!("the daemon answers on its host socket ({n}, owned by the daemon)"), None),
            Probe::Absent => (false, false, format!("no daemon is running for this workspace (no host socket {n})"), Some(FIX_DAEMON.to_string())),
            Probe::Stale => (false, false, format!("the host socket {n} is left over from a daemon that is no longer running"), Some(FIX_DAEMON.to_string())),
            Probe::Unknown => (false, true, format!("unknown: the host socket {n} did not answer a plain connect in time"), None),
        },
        _ => (false, true, "unknown: the host socket path could not be worked out".to_string(), None),
    };
    note(1, "daemon", ok, unknown, what, fix, r);

    // 2. `[mcp] enabled`, read through the one reader the daemon itself uses.
    match delphi_engine::host_rpc::gate(ws_dir) {
        Ok(_) => note(2, "mcp-enabled", true, false, "`[mcp] enabled` is on".into(), None, r),
        Err(_) => {
            let readable = std::fs::read_to_string(ws_dir.join("config.toml")).map(|t| delphi_adapter::config::McpConfig::read(&t).is_some()).unwrap_or_else(|e| e.kind() == std::io::ErrorKind::NotFound);
            if readable {
                note(2, "mcp-enabled", false, false, "`[mcp] enabled` is off, so every host call is refused".into(), Some(FIX_ENABLED.into()), r);
            } else {
                note(2, "mcp-enabled", false, false, "config.toml cannot be read as written, so every host call is refused".into(), Some(FIX_CONFIG.into()), r);
            }
        }
    }

    // 3. The plugin, from the same `check_host` read as the per-host lines above: one host that is configured is enough.
    if hosts.iter().any(|(_, c)| c.state == State::Configured) {
        note(3, "host-plugin", true, false, "a host has the Delphi plugin installed".into(), None, r);
    } else if let Some((h, c)) = hosts.iter().find(|(_, c)| matches!(c.state, State::Stale | State::Incompatible | State::Missing) && c.fix.is_some()) {
        note(3, "host-plugin", false, false, format!("{h}: {}", c.state.name()), c.fix.clone().map(|f| format!("`{f}`")), r);
    } else {
        note(3, "host-plugin", false, true, "unknown: no host's plugin state could be read".into(), None, r);
    }

    match first {
        None => r.push(Level::Ok, C, "first failing link", "none: every link holds"),
        Some((n, name, what, fix)) => {
            let fix = fix.map(|f| format!(" Fix: {f}")).unwrap_or_default();
            r.push(Level::Skipped, C, "first failing link", format!("link {n} {name}: {what}.{fix} (printed only; doctor changes nothing)"));
        }
    }
}

fn check_error_log(home: &Path, r: &mut Report) {
    let st = delphi_core::elog::status(home);
    let level = st.settings.level.as_str();
    let size = if st.exists { format!("{} bytes in {} file(s)", st.bytes, st.rotated_files + 1) } else { "not created yet (nothing has been logged)".to_string() };
    let msg = format!("level {} (from {}); {}; cap {} bytes x {} file(s); {} record(s) reported dropped", level, st.settings.source, size, st.settings.max_bytes, st.settings.files, st.dropped_reported);
    let loc = st.path.display().to_string();
    if st.settings.level == delphi_core::elog::Level::Off {
        r.push(Level::Ok, "14 error-log", loc, format!("off ({}): errors are not recorded; `DELPHI_LOG=error` or `[logging] level` turns it on", msg));
    } else if !st.writable {
        r.warn("14 error-log", loc, format!("the log directory is not writable, so records are dropped: {}", msg));
    } else if st.dropped_reported > 0 {
        r.warn("14 error-log", loc, format!("records were dropped (disk full or the directory was unwritable at the time): {}", msg));
    } else {
        r.push(Level::Ok, "14 error-log", loc, msg);
    }
}

/// (exit code, stdout) of a program, or `None` if it cannot be started.
type CliRun = Option<(i32, String)>;

/// Run a program with arguments and capture (exit code, stdout); `None` if it cannot be started.
fn run_cli(program: &str, args: &[&str]) -> CliRun {
    let out = std::process::Command::new(program).args(args).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    Some((out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned()))
}

/// Does the organization's managed MCP policy let Delphi's tool bridge load (`specs/020` §7)? Only the policy files on this
/// machine can be read; a policy delivered from the admin console cannot, which the finding says.
fn check_mcp_policy(cfg_text: &str, policy: &delphi_engine::policy::McpPolicy, exe: &std::path::Path, r: &mut Report) {
    use delphi_engine::policy::McpPolicy;
    let Ok(v) = toml::from_str::<toml::Value>(cfg_text) else { return };
    let has_claude = v.get("endpoints").and_then(|e| e.as_array()).is_some_and(|l| l.iter().any(|e| e.get("path").and_then(|p| p.as_str()) == Some("harness") && e.get("harness").and_then(|h| h.as_str()) == Some("claude")));
    let bridge_on = v.get("harness").and_then(|h| h.get("claude")).and_then(|c| c.get("bridge")).and_then(|b| b.as_bool()).unwrap_or(true);
    if !has_claude || !bridge_on {
        return;
    }
    match (policy, delphi_engine::policy::explain(policy, exe)) {
        (McpPolicy::NoLocalPolicy, _) => r.push(Level::Ok, "10 harness", "mcp policy", "no managed Claude Code settings on this machine. An organization can also deliver them from its admin console, which cannot be read from here: `delphi endpoints test --probe` shows whether the Delphi tool bridge and the account's connectors actually load"),
        (_, None) => r.push(Level::Ok, "10 harness", "mcp policy", "managed Claude Code settings are present and do not keep the Delphi tool bridge out"),
        (_, Some(why)) => r.warn("10 harness", "mcp policy", why),
    }
}

/// For every `path = "harness"` endpoint: is its CLI installed, and is it signed in? Claude has
/// `claude auth status`; `agy` has no status command, so its sign-in is proven by
/// `delphi endpoints test --probe` (one tiny call). Account details such as the email are never printed.
fn check_harnesses(ws: Option<&Path>, cfg_text: &str, run: &dyn Fn(&str, &[&str]) -> CliRun, require: bool, r: &mut Report) {
    let Ok(v) = toml::from_str::<toml::Value>(cfg_text) else { return };
    let Some(list) = v.get("endpoints").and_then(|e| e.as_array()) else { return };
    let missing = |r: &mut Report, id: &str, msg: String| if require { r.fail("10 harness", id.to_string(), msg) } else { r.warn("10 harness", id.to_string(), msg) };
    for e in list.iter().filter(|e| e.get("path").and_then(|p| p.as_str()) == Some("harness")) {
        let id = e.get("id").and_then(|i| i.as_str()).unwrap_or("?");
        match e.get("harness").and_then(|h| h.as_str()) {
            Some("claude") => match run("claude", &["--version"]) {
                None => missing(r, id, "the `claude` program was not found on PATH; install Claude Code, or this endpoint is skipped (API endpoints take over if any)".into()),
                Some((_, ver)) => match run("claude", &["auth", "status", "--json"]).and_then(|(_, out)| serde_json::from_str::<serde_json::Value>(&out).ok()) {
                    Some(s) if s["loggedIn"] == true => {
                        // The ratified profile (`specs/020`): what Delphi will ask this CLI to do. Whether an organization's own
                        // MCP policy lets the bridge load can only be seen by starting the CLI: `endpoints test --probe`.
                        let p = v.get("harness").and_then(|h| h.get("claude"));
                        let (bridge, approvals, connectors) = (p.and_then(|p| p.get("bridge")).and_then(|b| b.as_bool()).unwrap_or(true), p.and_then(|p| p.get("approvals")).and_then(|a| a.as_str()).unwrap_or("delegate"), p.and_then(|p| p.get("claudeai_connectors")).and_then(|b| b.as_bool()).unwrap_or(true));
                        r.push(Level::Ok, "10 harness", id.to_string(), format!("claude {} is signed in ({}, {} plan); the approval bridge needs no sandbox. Profile: Delphi tool bridge {}, approvals by {}, account connectors {}. `delphi endpoints test --probe` confirms the bridge loads under your organization's MCP policy", ver.trim(), s["authMethod"].as_str().unwrap_or("?"), s["subscriptionType"].as_str().unwrap_or("?"), if bridge { "on" } else { "off (roles run text-only)" }, approvals, if connectors { "on" } else { "off" }))
                    }
                    Some(_) => missing(r, id, "`claude` is installed but not signed in: run `claude auth login`".into()),
                    None => r.warn("10 harness", id.to_string(), "`claude auth status` gave no usable answer; run `delphi endpoints test --probe`"),
                },
            },
            Some("agy") => match run("agy", &["--version"]) {
                None => missing(r, id, "the `agy` program was not found on PATH; install the Antigravity CLI".into()),
                Some((_, ver)) => {
                    let bridge = v.get("harness").and_then(|h| h.get("agy")).and_then(|a| a.get("bridge")).and_then(|b| b.as_bool()).unwrap_or(true);
                    let gate_path = ws.map(|w| w.join("local/agy-gate.json"));
                    let gate = gate_path.and_then(|p| delphi_engine::capabilities::load_gates(&p).into_iter().find(|g| g.endpoint_id == id));
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
                    let verified = gate.as_ref().is_some_and(|g| g.verified && g.served && g.side_effects.is_empty() && g.is_fresh(now));
                    let builder_ready = verified && gate.as_ref().is_some_and(|g| g.builder_ready);
                    let what = if !bridge {
                        "the bridge is off: read-only roles only, nothing gates its own tools, output is not validated"
                    } else if builder_ready {
                        "gate verified for Builders: file edits are judged by Delphi cards and commands run through Delphi's sandboxed runner. Run `delphi endpoints test --probe` to re-probe."
                    } else if verified {
                        "gate verified for read-only roles (file tools unobserved). Run `delphi endpoints test --probe` to verify file tools for Builders."
                    } else {
                        "Delphi's tools reach it through a plugin and a hook denies its other tools, and its output is not validated until `delphi endpoints test --probe` has watched the gate hold on this version; run `delphi endpoints test --probe` to verify the gate for Builders."
                    };
                    r.push(Level::Ok, "10 harness", id.to_string(), format!("agy {} is installed; it has no status command, so run `delphi endpoints test --probe` to prove it is signed in. {}", ver.trim(), what))
                }
            },
            Some("codex") => match run("codex", &["--version"]) {
                None => missing(r, id, "the `codex` program was not found on PATH; install the Codex CLI".into()),
                // `codex login status` exits 0 when signed in and prints to stderr; the account is never read or shown.
                Some((_, ver)) => match run("codex", &["login", "status"]) {
                    Some((0, _)) => r.push(Level::Ok, "10 harness", id.to_string(), format!("{} is signed in. A Codex seat is read-only and its output untrusted (L0); a Builder is refused until its approvals are bridged (specs/047 S2). Run `delphi endpoints test --probe` to prove it answers.", ver.trim())),
                    Some(_) => missing(r, id, "`codex` is installed but not signed in: run `codex login`".into()),
                    None => r.warn("10 harness", id.to_string(), "`codex login status` could not be run; run `delphi endpoints test --probe`"),
                },
            },
            Some("copilot") => match run("copilot", &["--version"]) {
                None => missing(r, id, "the `copilot` program was not found on PATH; install the GitHub Copilot CLI".into()),
                Some((_, ver)) => {
                    let first_line = ver.lines().next().unwrap_or(&ver).trim();
                    let bridge = v.get("harness").and_then(|h| h.get("copilot")).and_then(|c| c.get("bridge")).and_then(|b| b.as_bool()).unwrap_or(true);
                    let what = if bridge {
                        "Delphi's ACP approval bridge is on: file edits and commands are judged by Delphi cards. Run `delphi endpoints test --probe` to prove it answers."
                    } else {
                        "the bridge is off: read-only roles only. Run `delphi endpoints test --probe` to prove it answers."
                    };
                    r.push(Level::Ok, "10 harness", id.to_string(), format!("{} is installed; {}. Delphi counts its own spans (`harness.cost` events)", first_line, what));
                }
            },
            Some("gemini") => r.warn("10 harness", id.to_string(), "the Gemini CLI no longer supports personal Google sign-in (it points to Antigravity); use `harness = \"agy\"`"),
            other => r.warn("10 harness", id.to_string(), format!("the `{}` harness is not implemented yet", other.unwrap_or("?"))),
        }
    }
}

/// `specs/137` §4.3 item 4: one line per CLI a harness endpoint names, saying which seats start with the CLI's own sandbox and whether
/// an unattended seat of it can ever be `on`; a CLI whose cannot is listed by name. Information about the config only: no CLI is run.
fn check_native_sandbox(cfg_text: &str, r: &mut Report) {
    let Ok(cfg) = delphi_adapter::config::Config::parse(cfg_text) else { return };
    let mut not_on = Vec::new();
    for harness in ["claude", "agy", "codex", "copilot"] {
        if !cfg.endpoints.iter().any(|e| e.path == delphi_adapter::config::AccessPath::Harness && e.harness.as_deref().unwrap_or("claude") == harness) {
            continue;
        }
        let Some(cli) = delphi_engine::harness::Cli::from_harness(harness) else { continue };
        let setting = cfg.harness.get(harness).map(|p| p.native_sandbox).unwrap_or_default();
        let (can_be_on, line) = delphi_engine::native_sandbox::doctor_line(cli, setting);
        r.push(Level::Ok, "10 harness", format!("{harness} sandbox"), line);
        if !can_be_on {
            not_on.push(harness);
        }
    }
    if !not_on.is_empty() {
        r.push(Level::Ok, "10 harness", "native sandbox", format!("unattended seats of {} run without a proven sandbox of their own; they run as before, and their receipts say so (specs/137 §4.3)", not_on.join(", ")));
    }
}

/// `specs/138a` §2.1 item 1 (red-team P2 item 3): a paired app key that holds `answer` or `control` while the carrier sandbox does not guard
/// the key file from unattended seats (not proved by a run, or a carrier that cannot deny the reads) is one an unattended seat might use
/// to answer its own card. A warning, naming the keys and the command that takes the grants away; never a failure.
fn check_app_key_grants(home: &Path, cfg_text: &str, r: &mut Report) {
    let Ok(keys) = delphi_core::app_keys::KeyStore::at(home).load() else { return };
    let acting: Vec<String> = keys.iter().filter(|k| k.grants.iter().any(|g| g == "answer" || g == "control")).map(|k| k.name.clone()).collect();
    if acting.is_empty() {
        return;
    }
    let guarded = delphi_adapter::config::Config::parse(cfg_text).map(|c| delphi_engine::native_sandbox::guards_the_app_key(&c)).unwrap_or(false);
    if !guarded {
        r.push(Level::Warn, "10 harness", "app key grants", format!("{} hold `answer` or `control`, and the carrier sandbox is not proven to keep unattended seats from the app's key (specs/138a §2.1 item 1); `delphi app grant <name> --remove answer` (and `control`) takes them back", acting.join(", ")));
    }
}

/// `specs/138b` §19.9 item 1 (AC-25): a host carrier configured here whose own sandbox cannot be told to deny an agent `<home>/app/**`,
/// where the app's key lives, is named in a warning: an agent of it can read the key, and with it the `ratify` grant's preview, hash and
/// Red styling confirm intent and are no boundary (§19.10 item 2). Only Claude Code's sandbox can deny that read, and only when its
/// `native_sandbox` is not `never`. A warning, never a failure; said whether or not a key holds `ratify`.
fn check_ratify_carriers(cfg_text: &str, r: &mut Report) {
    let Ok(cfg) = delphi_adapter::config::Config::parse(cfg_text) else { return };
    let claude = cfg.harness.get("claude").map_or(delphi_adapter::config::NativeSandbox::default(), |p| p.native_sandbox);
    let platform = cfg!(target_os = "macos") || cfg!(target_os = "linux");
    let mut cannot: Vec<String> = Vec::new();
    for e in cfg.endpoints.iter().filter(|e| e.path == delphi_adapter::config::AccessPath::Harness || e.harness.is_some()) {
        let carrier = e.harness.as_deref().unwrap_or("claude").to_string();
        let denies = carrier == "claude" && platform && claude != delphi_adapter::config::NativeSandbox::Never;
        if !denies && !cannot.contains(&carrier) {
            cannot.push(carrier);
        }
    }
    if !cannot.is_empty() {
        r.push(Level::Warn, "10 harness", "app key reach", format!("{} cannot deny an agent `<home>/app/**`, where the app's key lives: an agent there can read the key, so the `ratify` grant's preview, hash and Red banner confirm intent and are no defence (specs/138b §19.10 item 2); give `ratify` (`delphi app grant <name> ratify`) knowing this", cannot.join(", ")));
    }
}

/// One line per harness endpoint from the carrier conformance record (`specs/132` §4.1 step 5, C6): the installed version, the rows
/// met, the budget and its source, the tool level, and "unprobed version" when the CLI moved since the record. Information only.
fn check_conformance(ws: &Path, cfg_text: &str, run: &dyn Fn(&str, &[&str]) -> CliRun, now: i64, r: &mut Report) {
    let Ok(v) = toml::from_str::<toml::Value>(cfg_text) else { return };
    let Some(list) = v.get("endpoints").and_then(|e| e.as_array()) else { return };
    let records = delphi_engine::conformance::load(&ws.join(delphi_engine::conformance::FILE));
    let mut versions: std::collections::HashMap<String, Option<String>> = std::collections::HashMap::new();
    for e in list.iter().filter(|e| e.get("path").and_then(|p| p.as_str()) == Some("harness")) {
        let id = e.get("id").and_then(|i| i.as_str()).unwrap_or("?");
        let Some(program) = e.get("harness").and_then(|h| h.as_str()).and_then(delphi_engine::harness::Cli::from_harness).map(|c| c.program()) else { continue };
        let version = versions.entry(program.into()).or_insert_with(|| run(program, &["--version"]).filter(|(code, _)| *code == 0).and_then(|(_, out)| out.lines().next().map(|l| l.trim().to_string())).filter(|l| !l.is_empty()));
        // The operator's `[harness.<cli>] max_prompt_bytes`, which a measured ceiling can only lower (`specs/131` S6).
        let configured = v.get("harness").and_then(|h| h.get(program)).and_then(|p| p.get("max_prompt_bytes")).and_then(|n| n.as_integer()).and_then(|n| u64::try_from(n).ok());
        let line = delphi_engine::conformance::doctor_line(&records, id, version.as_deref(), now, configured);
        r.push(Level::Ok, "10 harness", format!("{id} conformance"), line);
    }
}

/// The account's Copilot catalog against every Copilot endpoint's `models` (`specs/132` §5.2, C3): one line per endpoint, each tier's
/// model found or missing, with the vendor's multiplier and cost class shown for information only (the cost class never decides a tier,
/// a class or a capability). The catalog is the cached one in `local/` when it was read on the installed CLI version within a day;
/// otherwise `read` is asked once (`copilot --acp` `session/new`, no prompt sent) and its answer cached.
fn check_copilot_catalog(ws: Option<&Path>, cfg_text: &str, run: &dyn Fn(&str, &[&str]) -> CliRun, read: &dyn Fn() -> Option<serde_json::Value>, now: i64, r: &mut Report) {
    use delphi_engine::model_catalog as mc;
    let Ok(v) = toml::from_str::<toml::Value>(cfg_text) else { return };
    let Some(list) = v.get("endpoints").and_then(|e| e.as_array()) else { return };
    let eps: Vec<&toml::Value> = list.iter().filter(|e| e.get("path").and_then(|p| p.as_str()) == Some("harness") && e.get("harness").and_then(|h| h.as_str()) == Some("copilot")).collect();
    if eps.is_empty() {
        return;
    }
    let version = run("copilot", &["--version"]).and_then(|(_, out)| out.lines().next().map(|l| l.trim().to_string())).filter(|l| !l.is_empty());
    let catalog = match (ws, &version) {
        (Some(ws), Some(ver)) => mc::refresh(&ws.join("local"), ver, now, read),
        _ => None,
    };
    // The ACP server can run another version than `--version` names (`specs/132` §17.1, §17.2 item 5): the seat runs the ACP one.
    if let (Some(cat), Some(ver)) = (&catalog, &version) {
        if let Some(line) = mc::version_mismatch(ver, cat.acp_version.as_deref()) {
            r.warn("10 harness", "copilot acp version", line);
        }
    }
    for e in eps {
        let id = e.get("id").and_then(|i| i.as_str()).unwrap_or("?");
        let loc = format!("{id} models");
        let Some(models) = e.get("models").and_then(|m| m.as_table()) else { continue };
        let Some(cat) = &catalog else {
            r.push(Level::Skipped, "10 harness", loc, "the account's Copilot catalog could not be read (CLI missing or signed out, or no answer in time), so this endpoint's models were not checked");
            continue;
        };
        let (mut shown, mut missing) = (Vec::new(), Vec::new());
        for (tier, model) in models {
            let Some(model) = model.as_str() else { continue };
            let c = mc::model_cost(Some(cat), model);
            let cost = match (&c.multiplier, c.class) {
                (Some(m), Some(class)) => format!(" {m} {class}"),
                _ => String::new(),
            };
            shown.push(format!("{tier} `{model}`{cost}"));
            if let Some(why) = mc::refusal(cat, id, tier, model) {
                missing.push(why);
            }
        }
        let head = format!("Copilot catalog ({}, {} models): {}. The cost class is the vendor's multiplier, shown for information only", cat.cli_version, cat.models.len(), shown.join(", "));
        if missing.is_empty() {
            r.push(Level::Ok, "10 harness", loc, format!("{head}; every model is in the catalog"));
        } else {
            r.warn("10 harness", loc, format!("{head}. {}", missing.join(" ")));
        }
    }
}

/// What each subscription seat's own meter says (`specs/051` §6.2): plan, share used, reset time, and whether the limit is reached. Read-only
/// and never a model call. Codex is read over its app-server on stdio; Copilot only when `[harness.copilot] quota_source = "gh"`. A seat that
/// reports nothing is shown as unknown, never as empty or as out, and no plan name is acted on.
fn check_seat_quota(cfg_text: &str, run: &dyn Fn(&str, &[&str]) -> CliRun, codex_read: &dyn Fn() -> Option<serde_json::Value>, claude_read: &dyn Fn() -> delphi_engine::quota::ClaudeRead, now: i64, r: &mut Report) {
    let Ok(v) = toml::from_str::<toml::Value>(cfg_text) else { return };
    let Some(list) = v.get("endpoints").and_then(|e| e.as_array()) else { return };
    let gh_on = v.get("harness").and_then(|h| h.get("copilot")).and_then(|c| c.get("quota_source")).and_then(|q| q.as_str()) == Some("gh");
    let claude_on = v.get("harness").and_then(|h| h.get("claude")).and_then(|c| c.get("quota_source")).and_then(|q| q.as_str()) == Some("oauth");
    let (mut codex_done, mut copilot_done, mut claude_done, mut agy_done) = (false, false, false, false);
    for e in list.iter().filter(|e| e.get("path").and_then(|p| p.as_str()) == Some("harness")) {
        let id = e.get("id").and_then(|i| i.as_str()).unwrap_or("?");
        match e.get("harness").and_then(|h| h.as_str()) {
            Some("codex") if !std::mem::replace(&mut codex_done, true) => match run("codex", &["--version"]).and_then(|_| codex_read()).and_then(|v| delphi_engine::quota::codex_reading(&v)) {
                Some(q) => r.push(Level::Ok, "10 harness", format!("{} quota", id), format!("codex: {}", delphi_engine::quota::describe(&q, now))),
                None => r.push(Level::Skipped, "10 harness", format!("{} quota", id), "codex reported no quota (not installed, signed out, or no answer in time): unknown, so the seat stays eligible"),
            },
            Some("copilot") if !std::mem::replace(&mut copilot_done, true) => {
                if !gh_on {
                    r.push(Level::Skipped, "10 harness", format!("{} quota", id), "copilot has no quota command; Delphi counts its own spans (`harness.cost` events). `[harness.copilot] quota_source = \"gh\"` shows the account's plan and pool here");
                } else {
                    match delphi_engine::quota::read_copilot_via_gh(run).and_then(|v| delphi_engine::quota::copilot_reading(&v)) {
                        Some(q) => r.push(Level::Ok, "10 harness", format!("{} quota", id), format!("copilot: {}; the server's count lags, so Delphi's own ledger stays the live number", delphi_engine::quota::describe(&q, now))),
                        None => r.push(Level::Skipped, "10 harness", format!("{} quota", id), "`gh api /copilot_internal/user` gave no usable answer: unknown, so the seat stays eligible"),
                    }
                }
            }
            Some("claude") if !std::mem::replace(&mut claude_done, true) => {
                use delphi_engine::quota::{describe_meter, ClaudeRead};
                if !claude_on {
                    r.push(Level::Skipped, "10 harness", format!("{} quota", id), "claude has no usage command. `[harness.claude] quota_source = \"oauth\"` reads the plan's usage windows with Claude's own login (an unofficial endpoint, one request, no model call); a Claude run also reports them as it ends");
                } else {
                    match claude_read() {
                        ClaudeRead::Meter(m) => r.push(Level::Ok, "10 harness", format!("{} quota", id), format!("claude: {}", describe_meter(&m, now))),
                        ClaudeRead::NoLogin => r.push(Level::Skipped, "10 harness", format!("{} quota", id), "no Claude login token found: unknown, so the seat stays eligible"),
                        ClaudeRead::Unauthorized => r.push(Level::Skipped, "10 harness", format!("{} quota", id), "Claude's login was refused by the usage endpoint (expired?): open Claude once to renew it. Unknown, so the seat stays eligible"),
                        ClaudeRead::RateLimited(s) => r.push(Level::Skipped, "10 harness", format!("{} quota", id), format!("the usage endpoint asked to wait{}: unknown, so the seat stays eligible", s.map(|s| format!(" {}s", s)).unwrap_or_default())),
                        ClaudeRead::Unreadable => r.push(Level::Skipped, "10 harness", format!("{} quota", id), "the usage endpoint gave no usable answer (it is unofficial and may have changed): unknown, so the seat stays eligible"),
                    }
                }
            }
            Some("agy") if !std::mem::replace(&mut agy_done, true) => match delphi_engine::quota::read_agy(run) {
                Some(m) => r.push(Level::Ok, "10 harness", format!("{} quota", id), format!("agy: {}", delphi_engine::quota::describe_meter(&m, now))),
                None => r.push(Level::Skipped, "10 harness", format!("{} quota", id), "`agy usage` gave no usable answer (not installed, signed out, or a changed format): unknown, so the seat stays eligible"),
            },
            _ => {}
        }
    }
}

/// A CLI's `--help` page for the words given (stdout and stderr together: some print usage to stderr); `None` if it cannot be started.
fn help_page(program: &str, words: &[&str]) -> Option<String> {
    let out = std::process::Command::new(program).args(words).arg("--help").stdin(std::process::Stdio::null()).output().ok()?;
    Some(format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

/// For every CLI a `path = "harness"` endpoint uses: does it show flags or commands that `coverage/<cli>.cov` has no
/// disposition for (`specs/046` §6)? The CLIs ship weekly, so this is the alarm that a release added surface. Read-only:
/// it runs `--help` pages only, never a command.
fn check_coverage_drift(cfg_text: &str, help: &dyn Fn(&str, &[&str]) -> Option<String>, r: &mut Report) {
    let Ok(v) = toml::from_str::<toml::Value>(cfg_text) else { return };
    let Some(list) = v.get("endpoints").and_then(|e| e.as_array()) else { return };
    let mut seen = std::collections::BTreeSet::new();
    for e in list.iter().filter(|e| e.get("path").and_then(|p| p.as_str()) == Some("harness")) {
        let Some(cli) = e.get("harness").and_then(|h| h.as_str()).filter(|c| delphi_engine::coverage::CLIS.contains(c)) else { continue };
        if !seen.insert(cli.to_string()) {
            continue;
        }
        let run = |words: &[&str]| help(cli, words);
        let Some(items) = delphi_engine::coverage::drift(cli, &run) else { continue }; // not installed: check 10 says so
        if items.is_empty() {
            r.push(Level::Ok, "10 harness", format!("{} surface", cli), "every flag and command in its --help has a disposition in the coverage manifest (specs/046)");
        } else {
            let shown: Vec<String> = items.iter().take(6).map(|i| i.describe()).collect();
            let more = if items.len() > 6 { format!(" and {} more", items.len() - 6) } else { String::new() };
            r.warn("10 harness", format!("{} surface", cli), format!("the installed {} shows {}{} with no disposition in crates/delphi-engine/coverage/{}.cov: it is newer than this Delphi knows. Nothing breaks (Delphi passes only the flags it uses); a Delphi update classifies it", cli, shown.join(", "), more, cli));
        }
    }
}

/// For every CLI a `path = "harness"` endpoint uses: its installed `--version` against the version its coverage manifest is pinned to
/// (`specs/132` row C9, F1, AC-18). A newer CLI is the drift line and the "unprobed version" line together: surface it added is not
/// classified, and no probe record of the pinned version speaks for it. Read-only: `--version` only. Information, never a gate.
fn check_version_drift(cfg_text: &str, run: &dyn Fn(&str, &[&str]) -> CliRun, r: &mut Report) {
    use delphi_engine::coverage::{version_drift, VersionDrift};
    let Ok(v) = toml::from_str::<toml::Value>(cfg_text) else { return };
    let Some(list) = v.get("endpoints").and_then(|e| e.as_array()) else { return };
    let mut seen = std::collections::BTreeSet::new();
    for e in list.iter().filter(|e| e.get("path").and_then(|p| p.as_str()) == Some("harness")) {
        let Some(cli) = e.get("harness").and_then(|h| h.as_str()).filter(|c| delphi_engine::coverage::CLIS.contains(c)) else { continue };
        if !seen.insert(cli.to_string()) {
            continue;
        }
        let Some(installed) = run(cli, &["--version"]).filter(|(code, _)| *code == 0).map(|(_, out)| out) else { continue }; // not installed: check 10 says so
        let at = format!("{cli} version");
        match version_drift(cli, Some(&installed)) {
            VersionDrift::Pinned(p) => r.push(Level::Ok, "10 harness", at, format!("{cli} {p} is the version its coverage manifest is pinned to")),
            VersionDrift::Newer { installed, pinned } => {
                // A Claude seat's tools come from its own allow-list, never from the probe record; every other carrier is L0 without one.
                let seats = if cli == "claude" { "no probe record speaks for it" } else { "its seats stay at L0 with spec 131's default budget" };
                r.warn("10 harness", at, format!("drift: the installed {cli} {installed} is newer than its coverage manifest ({pinned}); unprobed version: {seats} until `delphi endpoints test --probe` records {installed}, and a Delphi update classifies what it added"))
            }
            VersionDrift::Older { installed, pinned } => r.push(Level::Ok, "10 harness", at, format!("the installed {cli} {installed} is older than its coverage manifest ({pinned}); flags the manifest lists may be missing from it")),
            VersionDrift::Unknown => r.push(Level::Skipped, "10 harness", at, format!("{cli}'s version could not be read as a number, so it is not compared with its coverage manifest")),
        }
    }
}

/// `model-families.toml` (specs/091 SR-2). An expired entry still applies; this says who has to renew it.
fn check_families(ws_dir: &Path, today: &str, r: &mut Report) {
    match delphi_engine::seat::FamilyTable::load(ws_dir) {
        Err(e) => r.warn("11 model families", delphi_engine::seat::FAMILIES_OVERRIDE, format!("{e}; seat receipts use the shipped table until it is fixed")),
        Ok(t) => {
            let expired = t.expired(today);
            for e in &expired {
                r.warn("11 model families", format!("{} -> {}", e.pattern, e.family), format!("expired {} (owner: {}); it still applies, so renew or remove it in model-families.toml", e.expires, e.owner));
            }
            if expired.is_empty() {
                r.push(Level::Ok, "11 model families", "", format!("{} entries, none expired", t.entries.len()));
            }
        }
    }
}

/// `specs/135` §14.7: one line per carrier version a forge seat has met (`local/forge-tools.json`): read tools (probed, or in the grace
/// with the probe due), tool-less until probed, or bridge-only with the reason (a failed probe, the watchdog, a grace that ran out),
/// with what the probes spent. Codex and Copilot are named once as bridge-only by design. Only the record is read.
fn check_forge_tools(ws_dir: &Path, now: i64, r: &mut Report) {
    use delphi_engine::forge_tools as ft;
    const CHECK: &str = "11 forge tools";
    let recs = ft::load(&ft::store_path(ws_dir));
    if recs.is_empty() {
        r.push(Level::Ok, CHECK, "", "no forge seat has met a CLI with read tools yet; a review seat stays tool-less until the background probe of its CLI version passes");
    }
    for (ok, line) in ft::doctor_lines(&recs, now) {
        if ok {
            r.push(Level::Ok, CHECK, "", line);
        } else {
            r.warn(CHECK, "local/forge-tools.json", line);
        }
    }
    for h in ["codex", "copilot"] {
        if let Some(why) = ft::carrier_problem(h) {
            r.push(Level::Ok, CHECK, "", format!("{h}: bridge-only by design; {why}"));
        }
    }
}

/// `specs/135` §25.2 item 3: when `[forge] legacy_slots_file` names a `BUILD-SLOTS.md` that is present, one line says how many
/// live build lines it holds and that admission does not count them (the register is the only count). Nothing with no file.
fn check_legacy_slots(cfg_text: &str, now: i64, r: &mut Report) {
    let Ok(c) = crate::forge_slots::Config::from_text(cfg_text, crate::machine::cores()) else { return };
    legacy_slots_line(&crate::forge_slots_legacy::report(&c, now), r);
}

pub(crate) fn legacy_slots_line(rep: &crate::forge_slots_legacy::Report, r: &mut Report) {
    use crate::forge_slots_legacy::Report as L;
    const CHECK: &str = "11 forge slots";
    match (rep, rep.line()) {
        (L::Lines(0), Some(line)) => r.push(Level::Ok, CHECK, "BUILD-SLOTS.md", line),
        (_, Some(line)) => r.warn(CHECK, "BUILD-SLOTS.md", line),
        (_, None) => {}
    }
}

/// `[access] standing_foreign_tokens` is read the way the daemon reads it: from the effective config, whose `[access]` is the ratified copy.
fn check_standing_consent(ws_dir: &Path, r: &mut Report) {
    let live = std::fs::read_to_string(ws_dir.join("config.toml")).unwrap_or_default();
    let cap = delphi_engine::boot::effective_config(ws_dir, &live).ok().and_then(|(t, _)| toml::from_str::<toml::Value>(&t).ok()).map(|v| delphi_engine::boot::settings_from(&v).standing_foreign_tokens).unwrap_or(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let msg = if cap == 0 {
        "off ([access] standing_foreign_tokens = 0): every foreign seat needs the operator's yes for that call".to_string()
    } else {
        format!("[access] standing_foreign_tokens = {cap} (ratified): {} tokens used by standing-consent seats in the last 24 hours", delphi_engine::standing::used(ws_dir, now))
    };
    r.push(Level::Ok, "11 model families", "standing consent", msg);
}

fn check_pool(ws: &Workspace, home: &Path, cfg_text: &str, r: &mut Report) {
    let Ok(cfg) = delphi_adapter::config::Config::parse(cfg_text) else { return }; // a bad config is reported by the checks above
    let configured = cfg.pool_entries().len();
    if configured == 0 {
        r.push(Level::Skipped, "11 model pool", "", "no model is configured yet");
        return;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let stuck: Vec<_> = delphi_engine::pool::view(&ws.dir.join("local/pool-state.json"), now).into_iter().filter(|e| e.state == delphi_engine::pool::State::Exhausted).collect();
    if stuck.is_empty() {
        r.push(Level::Ok, "11 model pool", "", format!("{} model slot(s) configured, none known to be out of quota", configured));
    }
    for e in stuck {
        r.warn("11 model pool", format!("{}/{}", e.endpoint_id, e.model_id), delphi_engine::pool::describe(&e, now));
    }
    // Spec 056 M6: the emergency stop-gap, one line either way; not being configured is a note, not a failure.
    r.push(if cfg.routing.emergency.is_some() { Level::Ok } else { Level::Skipped }, "11 model pool", "", delphi_engine::emergency::line(&cfg));
    // Spec 056 §10.5: the cost cap, the models over it, and which ones count as `standard` for want of a label.
    r.push(Level::Ok, "11 model pool", "cost cap", delphi_engine::route::cost_cap_line(&cfg));
    // Spec 056 M1: a model no class rule places is trialled on low-risk tasks only, until its results or the operator place it.
    match delphi_engine::models::ClassRules::load(&ws.dir) {
        Err(e) => r.warn("11 model pool", "model-classes.toml", e),
        Ok(rules) => {
            let mut list = delphi_engine::models::discover(&cfg, delphi_engine::hostmap::load(home).as_ref(), now);
            delphi_engine::models::classify(&rules, &mut list);
            let (pooled, listed): (Vec<_>, Vec<_>) = delphi_engine::models::unclassified(&list).into_iter().partition(|c| c.source == "pool");
            for c in pooled {
                r.warn("11 model pool", format!("{}/{}", c.endpoint_id, c.model_id), "no class rule places this model: it is trialled on low-risk tasks only; add a rule to model-classes.toml or assign it (specs/056)");
            }
            if !listed.is_empty() {
                r.warn("11 model pool", "CLI model lists", format!("{} model(s) listed by a CLI are not in the pool and have no class; they are never used until configured (`delphi capabilities --models` lists them)", listed.len()));
            }
        }
    }
}

fn check_manifest_lock(base: &Path, label: &str, r: &mut Report) {
    let path = base.join("manifest.lock");
    let lock = match read_lock(&path) {
        Ok(l) => l,
        Err(e) => return r.fail("2 manifest-lock", format!("{}/manifest.lock", label), e.to_string()),
    };
    let mut bad = 0;
    for (logical, h) in &lock {
        match fs::read(base.join(logical)) {
            Ok(b) if hash(&b) == *h => {}
            Ok(_) => {
                bad += 1;
                r.fail("2 manifest-lock", format!("{}/{}", label, logical), "release snapshot was modified (it is read-only)");
            }
            Err(_) => {
                bad += 1;
                r.fail("2 manifest-lock", format!("{}/{}", label, logical), "release snapshot file is missing");
            }
        }
    }
    let upstream: Vec<String> = walkdir::WalkDir::new(base.parent().unwrap_or(base))
        .into_iter()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains(".upstream-"))
        .map(|e| e.path().display().to_string())
        .collect();
    for u in &upstream {
        r.warn("2 manifest-lock", u.clone(), "unresolved upstream merge");
    }
    for e in walkdir::WalkDir::new(base).into_iter().flatten().filter(|e| !e.file_type().is_dir()) {
        let rel = e.path().strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
        if rel != "manifest.lock" && !lock.contains_key(&rel) {
            bad += 1;
            r.fail("2 manifest-lock", format!("{}/{}", label, rel), "file is not part of the release snapshot");
        }
    }
    let signed = fs::read_to_string(&path).map(|t| !t.contains("unsigned-dev-build")).unwrap_or(false);
    if label == "base" {
        match crate::release::status() {
            delphi_xenia::release_sig::Check::Invalid(why) => r.fail("2 manifest-lock", "", format!("this build's release signature is invalid: {why}")),
            delphi_xenia::release_sig::Check::Signed { kid, .. } if signed => r.push(Level::Ok, "2 manifest-lock", "", format!("signed release (key {kid})")),
            delphi_xenia::release_sig::Check::Signed { .. } => r.warn("2 manifest-lock", "", "this build is a signed release but the workspace is still at an older one; `delphi chat` or `delphi update` refreshes it"),
            delphi_xenia::release_sig::Check::Unsigned => {
                if !signed {
                    r.warn("2 manifest-lock", "", "development build: not a signed release");
                }
                if crate::update::config_requires_signed(base.parent().unwrap_or(base)) {
                    r.warn("2 manifest-lock", "", "this workspace requires signed releases (`[update] require_signed`) and this build is not one: `delphi update` will refuse");
                }
            }
        }
    }
    if bad == 0 {
        r.push(Level::Ok, "2 manifest-lock", "", format!("{} release files match {}/manifest.lock", lock.len(), label));
    }
}

fn check_ratified(ws: &Workspace, home: &Path, tree: &Tree, r: &mut Report) {
    let lock = match read_lock(&ws.dir.join("local/ratified.lock")) {
        Ok(l) => l,
        Err(e) => return r.fail("3 taint-audit", "local/ratified.lock", e.to_string()),
    };
    let mut drift = 0;
    let mut unratified = 0;
    let mut broken = 0;
    for (logical, phys) in &tree.files {
        if logical.starts_with("operator/") || !is_protected(logical) {
            continue;
        }
        let live = hash(&fs::read(phys).unwrap_or_default());
        match lock.get(logical) {
            Some(h) if *h == live => {}
            Some(_) => {
                drift += 1;
                r.warn("3 taint-audit", logical.clone(), "differs from the ratified copy: staged as a pending proposal; agents keep loading local/ratified/");
            }
            None => {
                unratified += 1;
                r.warn("3 taint-audit", logical.clone(), "not ratified: pending proposal; not loaded until the operator ratifies it");
            }
        }
    }
    // A ratified file whose live copy vanished is drift too (the overlay can't see it).
    for logical in lock.keys().filter(|k| !k.contains('#')) {
        if !tree.files.contains_key(logical) {
            drift += 1;
            r.warn("3 taint-audit", logical.clone(), "live file is missing: pending proposal to delete it; agents keep loading the ratified copy");
        }
    }
    // A lock that lost entries must not pass silently: every file `init` ratified is required.
    for req in required_workspace_entries() {
        if !lock.contains_key(&req) {
            broken += 1;
            r.fail("3 taint-audit", format!("local/ratified.lock: {}", req), "required entry missing from the lock");
        }
    }
    // The ratified copies are what agents load: each must exist and match its lock entry.
    broken += verify_copies(&lock, &ws.dir.join("local/ratified"), "local/ratified", r);
    // Approved specs must be ratified by exact hash (specs/003 §3.1.2, 006-A2).
    for (logical, phys) in tree.files.iter().filter(|(k, _)| k.starts_with("specs/") && k.ends_with(".md")) {
        let text = fs::read_to_string(phys).unwrap_or_default();
        let approved = crate::frontmatter::parse(&text).ok().and_then(|d| d.frontmatter).map(|m| crate::frontmatter::get_str(&m, "status") == Some("approved") || m.contains_key(serde_yaml::Value::String("approved_sections".into()))).unwrap_or(false);
        if approved && lock.get(logical) != Some(&hash(text.as_bytes())) {
            broken += 1;
            r.fail("3 taint-audit", logical.clone(), "marked approved but its exact hash is not ratified by the operator");
        }
    }
    let cfg = fs::read_to_string(ws.dir.join("config.toml")).unwrap_or_default();
    if lock.get("config.toml#access").map(|h| *h != hash(home::access_blocks(&cfg).as_bytes())).unwrap_or(true) {
        drift += 1;
        r.warn("3 taint-audit", "config.toml", "endpoint/access/auth blocks differ from the ratified version: Red-tier proposal (specs/009 §5)");
    }
    let theme = toml::from_str::<toml::Value>(&cfg).ok().and_then(|v| v.get("theme").and_then(|t| t.get("name")).and_then(|n| n.as_str()).map(String::from)).unwrap_or_else(|| "greek".into());
    if !lock.contains_key(&format!("themes/{}/theme.md", theme)) {
        broken += 1;
        r.fail("3 taint-audit", format!("themes/{}/theme.md", theme), "configured theme is not ratified (specs/001 §6.4); it will not load");
    }
    // `[theme] persona` is not ratified (specs/001 §6G.2 item 3, OD-7): it only selects ratified text, so its value is shown here.
    match delphi_adapter::config::PersonaMode::of_config_text(&cfg) {
        Ok(m) => r.push(Level::Ok, "3 taint-audit", "config.toml [theme] persona", format!("{}: what fills each role's persona slot, in the daemon's seats and the host packs (specs/001 §6G)", m.as_str())),
        Err(e) => {
            broken += 1;
            r.fail("3 taint-audit", "config.toml [theme] persona", e);
        }
    }
    // OD-4 (specs/001 §6G.1 item 5): a pack written before §6G still loads for display, and its persona lines never reach the slot.
    let pack_text = fs::read_to_string(home.join("themes").join(&theme).join("theme.md")).or_else(|_| fs::read_to_string(ws.dir.join("local/ratified/themes").join(&theme).join("theme.md"))).unwrap_or_default();
    if delphi_engine::persona::pack_schema(&pack_text) == 1 {
        r.warn("3 taint-audit", format!("themes/{}/theme.md", theme), "theme pack is schema 1 (written before specs/001 §6G): it loads for display, and its persona lines are never loaded; with [theme] persona on, the slot holds the role's name and its manifest's persona_core only. Rewrite it with a `voice` per role (theme_schema: 2) to give the roles a voice");
    }
    // Operator scope (001-A1): fail closed when the lock is unreadable.
    let op = home.join("operator");
    match read_lock(&op.join("ratified.lock")) {
        Err(e) => {
            broken += 1;
            r.fail("3 taint-audit", "operator/ratified.lock", format!("unreadable: {}", e));
        }
        Ok(op_lock) => {
            for req in home::operator_required_entries() {
                if !op_lock.contains_key(&req) {
                    broken += 1;
                    r.fail("3 taint-audit", format!("operator/ratified.lock: {}", req), "required entry missing from the lock");
                }
            }
            for (name, h) in op_lock.iter().filter(|(k, _)| !k.contains('#')) {
                let live = fs::read(op.join(name)).map(|b| hash(&b)).unwrap_or_default();
                if live != *h {
                    drift += 1;
                    r.warn("3 taint-audit", format!("operator/{}", name), "differs from the ratified copy: pending proposal");
                }
            }
            for (logical, _) in tree.files.iter().filter(|(k, _)| k.starts_with("operator/")) {
                let name = &logical["operator/".len()..];
                if !op_lock.contains_key(name) {
                    unratified += 1;
                    r.warn("3 taint-audit", logical.clone(), "not ratified in operator/ratified.lock: pending proposal; not loaded");
                }
            }
            broken += verify_copies(&op_lock, &op.join("ratified"), "operator/ratified", r);
            broken += check_authorizations(home, r);
        }
    }
    if drift == 0 && unratified == 0 && broken == 0 {
        r.push(Level::Ok, "3 taint-audit", "", "every protected file and ratified copy matches its lock");
    }
}

/// The authorization store (`specs/092` TA-1) must match its pin; a store that does not is ignored by everything and is a failure
/// here. Expired records are reported (they are never used: no run consumes a record before slice S2).
fn check_authorizations(home: &Path, r: &mut Report) -> usize {
    match delphi_engine::authorization::load(home) {
        Err(e) => {
            r.fail("3 taint-audit", "operator/authorizations.json", e);
            1
        }
        Ok(s) => {
            // The audit log decides which requests are pending: its hash chain and its pinned head must hold.
            let mut broken = 0;
            if let Err(e) = delphi_engine::authorization::read_audit(home) {
                r.fail("3 taint-audit", "operator/audit", e);
                broken = 1;
            }
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
            let expired = s.records.iter().filter(|x| !x.is_revoked() && delphi_core::time::parse_rfc3339(&x.expires).is_some_and(|t| t <= now)).count();
            if expired > 0 {
                r.warn("3 taint-audit", "operator/authorizations.json", format!("{expired} expired authorization record(s); `delphi test list` shows them"));
            }
            broken
        }
    }
}

fn required_workspace_entries() -> Vec<String> {
    let mut v: Vec<String> = crate::seed::files().into_iter().map(|f| f.logical).filter(|l| is_protected(l)).collect();
    v.extend(["context/team-heuristics.md", "heuristics.md", "config.toml#access"].iter().map(|s| s.to_string()));
    v
}

/// Every lock entry (except pinned config blocks) must have an intact copy under `dir`, and `dir`
/// must hold nothing else: the path guard serves protected files from here.
fn verify_copies(lock: &BTreeMap<String, String>, dir: &Path, label: &str, r: &mut Report) -> usize {
    let mut broken = 0;
    for e in walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| !e.file_type().is_dir()) {
        let rel = e.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/");
        // `config.access.toml` is the ratified copy of the pinned endpoint blocks (`config.toml#access`).
        if rel == "config.access.toml" {
            let ok = lock.get("config.toml#access").map(|h| fs::read(e.path()).map(|b| hash(&b) == *h).unwrap_or(false)).unwrap_or(false);
            if !ok {
                broken += 1;
                r.fail("3 taint-audit", format!("{}/{}", label, rel), "ratified endpoint config does not match its pin (tampered or planted)");
            }
        } else if !lock.contains_key(&rel) {
            broken += 1;
            r.fail("3 taint-audit", format!("{}/{}", label, rel), "file in the ratified directory has no lock entry (planted)");
        }
    }
    // The authorization store (spec 092) is pinned by its own hash and has no ratified copy; `check_authorizations` verifies it.
    for (logical, h) in lock.iter().filter(|(k, _)| !k.contains('#') && k.as_str() != delphi_engine::authorization::LOCK_KEY) {
        match fs::read(dir.join(logical)) {
            Ok(b) if hash(&b) == *h => {}
            Ok(_) => {
                broken += 1;
                r.fail("3 taint-audit", format!("{}/{}", label, logical), "ratified copy does not match the lock (tampered)");
            }
            Err(_) => {
                broken += 1;
                r.fail("3 taint-audit", format!("{}/{}", label, logical), "ratified copy is missing");
            }
        }
    }
    broken
}

/// Zone discipline (`specs/006` §3.1): `team/` may not shadow Zone 1 release paths (overrides live in
/// `agents/custom/` and `skills/custom/`, which get narrow-only checks), and no zone may contain
/// symlinks, which would let a live file stand in for something outside the Delphi home.
fn check_zone_layout(ws: &Workspace, home: &Path, r: &mut Report) {
    let team = ws.dir.join("team");
    for e in walkdir::WalkDir::new(&team).into_iter().flatten().filter(|e| !e.file_type().is_dir()) {
        let rel = e.path().strip_prefix(&team).unwrap().to_string_lossy().replace('\\', "/");
        let rel = rel.to_lowercase();
        let zone1 = rel == "governance.md"
            || rel == "spec.md"
            || rel == "context/heuristics.md"
            || rel.starts_with("themes/")
            || (rel.starts_with("agents/") && !rel.starts_with("agents/custom/"))
            || (rel.starts_with("skills/") && !rel.starts_with("skills/custom/"));
        if zone1 {
            r.fail("3 zones", format!("team/{}", rel), "team/ may not shadow a release path; overrides go in agents/custom/ or skills/custom/");
        }
    }
    let roots = [ws.dir.join("base"), ws.dir.join("core"), team, ws.dir.join("local"), home.join("operator"), home.join("themes")];
    for root in roots {
        // A dangling symlink at a zone root must not look like an absent zone.
        if fs::symlink_metadata(&root).is_err() {
            continue;
        }
        for e in walkdir::WalkDir::new(&root) {
            match e {
                Ok(e) if e.path_is_symlink() => r.fail("3 zones", e.path().display().to_string(), "symlinks are not allowed in Delphi zones"),
                Ok(_) => {}
                // Unreadable directories would otherwise drop their files from every check.
                Err(err) => r.fail("3 zones", err.path().map(|p| p.display().to_string()).unwrap_or_default(), format!("cannot read: {}", err)),
            }
        }
    }
}

/// Narrow-only (`specs/001` §2.3, 001-A1): `core/` and `operator/core/` overrides get the full manifest
/// checks, compared against the built-in in `base/`.
/// Each configured connector should have ratified pins for its tools; without them nothing is offered to agents.
/// Reads only the ratified copies. Probing the servers is `delphi connectors test <name>`.
fn check_connectors(ws: &Workspace, cfg: &str, r: &mut Report) {
    let Some(table) = toml::from_str::<toml::Value>(cfg).ok().and_then(|v| v.get("connectors").and_then(|c| c.as_table().cloned())) else { return };
    let lock = delphi_core::lock::read(&ws.dir.join("local/ratified.lock")).ok();
    for (name, c) in &table {
        let logical = format!("connectors/{}.pins.json", name);
        let ratified = fs::read(ws.dir.join("local/ratified").join(&logical)).ok();
        let intact = match (&ratified, lock.as_ref().and_then(|l| l.files.get(&logical))) {
            (Some(bytes), Some(want)) => &delphi_core::lock::hash(bytes) == want,
            _ => false,
        };
        let listed = c.get("tools").and_then(|t| t.as_table()).map(|t| t.len()).unwrap_or(0);
        let location = format!("[connectors.{}]", name);
        if intact {
            r.push(Level::Ok, "7b connectors", location, format!("{} tool(s) in the catalog, definitions ratified; `delphi connectors test {}` checks the server", listed, name));
        } else if ratified.is_some() {
            r.fail("7b connectors", location, "the ratified tool pins do not match the lock: the copy was changed outside ratification");
        } else {
            r.warn("7b connectors", location, format!("no ratified tool definitions, so agents are offered none: run `delphi connectors pin {}`, then /ratify", name));
        }
    }
}

fn check_overrides(ws: &Workspace, home: &Path, r: &mut Report) {
    let tree = overlay(ws, home);
    for (root, label) in [(ws.dir.join("core/agents"), "core/agents"), (home.join("operator/core/agents"), "operator/core/agents")] {
        let entries = match fs::read_dir(&root) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for e in entries.flatten() {
            let id = e.file_name().to_string_lossy().to_string();
            let path = format!("{}/{}/AGENT.md", label, id);
            let text = fs::read_to_string(e.path().join("AGENT.md")).unwrap_or_default();
            let (fails, warns) = lint::manifest_findings(&tree, &text, &id, Some(lint::builtin_fm(&tree, &id)));
            for f in fails {
                r.fail("3 overrides", path.clone(), f);
            }
            for w in warns {
                r.warn("3 overrides", path.clone(), w);
            }
        }
    }
}

fn delphi_xenia_now() -> i64 {
    delphi_core::xenia_index::unix_of(&delphi_core::time::now_rfc3339()).unwrap_or(0)
}

/// Check 13: one finding per warning of each joined store, or one line saying all is well. Nothing is printed when no
/// store is joined.
pub(crate) fn check_xenia(home: &Path, now: i64, r: &mut Report) {
    use delphi_core::xenia_status::{self, Severity};
    let console_admin = delphi_core::xenia_admin_console::console_admin_enabled(home);
    // On is the notable state and gets its own line; off (the default) is said at the end of each healthy store's line.
    if console_admin && !xenia_status::list_stores(home).is_empty() {
        r.push(Level::Ok, "13 xenia", "console admin", "console admin signing is ON (operator/xenia.toml): the console may sign roster proposals that touch no admin, one card at a time, 5 an hour; admin changes stay in the terminal".to_string());
    }
    for (store, st) in xenia_status::all(home, &delphi_core::xenia_sync::VerifyConfig::at(now)) {
        let loc = store.id();
        match st {
            Err(e) => r.fail("13 xenia", loc, format!("the store cannot be read: {e}. {}", delphi_core::xenia_help::what_to_do("store-unreadable").unwrap_or_default())),
            Ok(st) => {
                for w in &st.warnings {
                    let text = format!("{}. {}", w.text.trim_end_matches('.'), delphi_core::xenia_help::what_to_do(w.id).unwrap_or_default());
                    match w.severity {
                        Severity::Fail => r.fail("13 xenia", loc.clone(), text),
                        Severity::Warn => r.warn("13 xenia", loc.clone(), text),
                    }
                }
                if st.warnings.is_empty() {
                    let f = st.freshness.as_ref();
                    r.push(Level::Ok, "13 xenia", loc, format!("{} admin(s), statement {}% of its life used, nothing contested or quarantined by the last sync{}", st.roster.as_ref().map(|x| x.admins).unwrap_or(0), f.and_then(|f| f.life_used_pct).unwrap_or(0), if console_admin { "" } else { "; console admin signing is off (set `[xenia] console_admin = true` in operator/xenia.toml to allow the limited console form)" }));
                }
            }
        }
    }
}

fn check_bundles(ws: &Workspace, home: &Path, r: &mut Report) {
    let lock = match delphi_core::bundles::read(&ws.dir) {
        Ok(l) => l,
        Err(e) => return r.fail("12 bundles", "local/bundles.lock", e),
    };
    let today = delphi_core::bundles::today();
    let active: Vec<_> = lock.bundle.iter().filter(|e| e.is_active()).collect();
    for e in &active {
        let cache = delphi_core::bundles::cache_dir(home, &e.org, &e.name, &e.hash);
        let loc = e.id();
        match fs::read(cache.join(".delphi-bundle/files.json")) {
            Err(_) => r.fail("12 bundles", loc.clone(), format!("cache entry {} is missing; add the bundle again from {}", cache.display(), e.source.path)),
            Ok(bytes) if delphi_bundle::bundle_hash(&bytes) != e.hash => r.fail("12 bundles", loc.clone(), "cache entry's files.json no longer matches the locked hash (the cache was changed)"),
            Ok(_) => {}
        }
        if e.is_stale(&today) {
            r.warn("12 bundles", loc, format!("{} is past its review date ({}); it ranks lower until its publisher releases a reviewed version", e.version, e.review_by));
        }
        // A newer version at the bundle's source (`specs/024` §3.5). Information: it is applied only by `delphi bundle update`.
        // A source that cannot be looked at (moved, a store) says nothing here; `/org` shows why.
        let check = delphi_bundle::source_check::check_in(home, &e.source.kind, &e.source.path, &e.hash, &e.publisher_kid);
        if let Some(line) = check.line() {
            r.warn("12 bundles", e.id(), format!("update available: {} -> {} at {}; `delphi bundle update {}` applies it", e.version, line, e.source.path, e.name));
        }
    }
    // The orchestrator lists at most 20 bundle agents; the rest stay dispatchable by name (`specs/041` §3.3).
    let paths = delphi_engine::workspace::WorkspacePaths { home: home.to_path_buf(), dir: ws.dir.clone() };
    let (agents, unlisted) = delphi_engine::bundle_load::catalog_counts(&paths);
    if unlisted > 0 {
        r.warn("12 bundles", "local/bundles.lock", format!("{} bundle agents are active; the orchestrator's list shows {} and {} are not listed (they can still be dispatched by name)", agents, agents - unlisted, unlisted));
    }
    // How far each bundle's vectors are (`specs/027` §5.4): search is lexical for a bundle until they are complete, which
    // is normal for a while after an add and so is information, not a warning. A cache that failed its spot check is
    // worth a look: its publisher's vectors did not match what this install's model makes from the same text.
    let entries: Vec<_> = active.iter().map(|e| (*e).clone()).collect();
    let status = delphi_engine::bundle_vectors::statuses(home, &ws.dir, &entries);
    for e in &active {
        for v in status.get(&e.id()).map(|s| s.rejected.as_slice()).unwrap_or_default() {
            r.warn("12 bundles", e.id(), format!("the shipped vector cache {} failed its spot check and was discarded; the chunks are embedded locally instead", v.file));
        }
    }
    if !active.is_empty() && r.findings.iter().all(|f| !f.check.starts_with("12") || f.level == Level::Ok) {
        let vectors: Vec<String> = entries.iter().filter_map(|e| status.get(&e.id()).filter(|s| s.total > 0).map(|s| format!("{} {}", e.id(), s.label()))).collect();
        let pending = entries.iter().any(|e| status.get(&e.id()).is_some_and(|s| s.total > 0 && !s.complete()));
        let tail = if vectors.is_empty() { String::new() } else { format!("; vectors: {}{}", vectors.join(", "), if pending { " (search is lexical only for a bundle until its vectors are complete)" } else { "" }) };
        r.push(Level::Ok, "12 bundles", "local/bundles.lock", format!("{} added bundle(s), caches intact, none stale{}", active.len(), tail));
    }
    // The connectors each bundle needs against this workspace (`specs/027` §12 item 3): the operator's report, after the
    // summary so that a missing connector (information: nothing is refused for it) never hides the line above.
    check_bundle_connectors(&ws.dir, home, &active, crate::bundle_needs::operator_env(|k| std::env::var_os(k).is_some()), r);
}

/// `specs/027` §12 item 3 in the doctor: a missing connector is a warning naming it, an unknown one is said once; inside an
/// agent seat the one fixed line of `bundle_needs` stands in, the same on every install.
pub(crate) fn check_bundle_connectors(ws: &Path, home: &Path, active: &[&delphi_core::bundles::Entry], operator: bool, r: &mut Report) {
    const CHECK: &str = "12c bundle connectors";
    if active.is_empty() {
        return;
    }
    if !operator {
        return r.push(Level::Skipped, CHECK, "", crate::bundle_needs::SEAT_LINE);
    }
    let have = crate::bundle_needs::configured(ws);
    for e in active {
        let declared = delphi_bundle::declared_needs(&delphi_core::bundles::cache_dir(home, &e.org, &e.name, &e.hash));
        for n in crate::bundle_needs::check(&declared, &e.name, &have) {
            let from = n.from.join(", ");
            match n.state {
                crate::bundle_needs::State::Missing => r.warn(CHECK, e.id(), format!("needs connector `{}` ({}), which this workspace does not have; the bundle still works without it, and a declaration grants nothing", n.name, from)),
                crate::bundle_needs::State::Unknown if n.kind == crate::bundle_needs::Kind::Connector => r.push(Level::Ok, CHECK, e.id(), format!("needs connector `{}` ({}): unknown, this workspace's config.toml could not be read", n.name, from)),
                crate::bundle_needs::State::Unknown => r.push(Level::Ok, CHECK, e.id(), format!("needs `{}` ({}): unknown, a host this install cannot inspect", n.name, from)),
                crate::bundle_needs::State::Present => r.push(Level::Ok, CHECK, e.id(), format!("needs connector `{}` ({}): present", n.name, from)),
            }
        }
    }
}

fn check_hygiene(ws: &Workspace, home: &Path, r: &mut Report) {
    use std::os::unix::fs::PermissionsExt;
    let mut problems = 0;
    for p in home::projects(&ws.dir) {
        let loc = p.display().to_string();
        if !p.exists() {
            problems += 1;
            r.warn("8 hygiene", loc, "registered project path does not exist");
            continue;
        }
        if fs::symlink_metadata(p.join(".delphi")).is_ok() {
            problems += 1;
            r.fail("8 hygiene", loc.clone(), "project contains a `.delphi` entry; Delphi state belongs in the Delphi home (D-03)");
        }
        if !p.join(".git").exists() {
            problems += 1;
            r.warn("8 hygiene", loc.clone(), "registered project is not a git repository");
        }
        // Git worktree registrations whose directory is gone (`git worktree prune` candidates).
        if let Ok(entries) = fs::read_dir(p.join(".git/worktrees")) {
            for e in entries.flatten() {
                let gitdir = fs::read_to_string(e.path().join("gitdir")).unwrap_or_default();
                if !gitdir.trim().is_empty() && !e.path().join(gitdir.trim()).exists() {
                    problems += 1;
                    r.warn("8 hygiene", e.path().display().to_string(), "stale git worktree registration");
                }
            }
        }
    }
    if let Ok(entries) = fs::read_dir(ws.dir.join("worktrees")) {
        for e in entries.flatten() {
            // `.investigations` holds the investigator's throwaway copies (`specs/116` §8.1): the daemon sweeps their leftovers.
            if e.file_name() == ".investigations" {
                continue;
            }
            if !e.path().join(".git").exists() {
                problems += 1;
                r.warn("8 hygiene", e.path().display().to_string(), "orphaned worktree directory");
            }
        }
    }
    let run = home.join("run");
    if let Ok(m) = fs::metadata(&run) {
        if m.permissions().mode() & 0o077 != 0 {
            problems += 1;
            r.fail("8 hygiene", run.display().to_string(), "run/ must be 0700");
        }
    }
    if let Ok(entries) = fs::read_dir(&run) {
        for e in entries.flatten() {
            if e.path().extension().map(|x| x == "sock").unwrap_or(false) {
                let mode = fs::symlink_metadata(e.path()).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
                if mode & 0o077 != 0 {
                    problems += 1;
                    r.fail("8 hygiene", e.path().display().to_string(), format!("socket mode {:o}; must be 0600", mode));
                }
            }
        }
    }
    if problems == 0 {
        r.push(Level::Ok, "8 hygiene", "", "projects clean; no orphaned worktrees; run/ private");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::{init, InitOptions};
    use std::process::Command;

    fn setup() -> (tempfile::TempDir, PathBuf, Workspace, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let proj = t.path().join("proj");
        fs::create_dir_all(&proj).unwrap();
        Command::new("git").args(["init", "-q"]).current_dir(&proj).status().unwrap();
        let ws = init(&InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![proj.clone()], theme: "greek".into() }).unwrap();
        (t, home, ws, proj)
    }

    /// The investigator's copies live in `worktrees/.investigations` (`specs/116` §8.1); it is not an orphaned worktree, and a
    /// real orphan next to it still is.
    #[test]
    fn the_investigations_folder_is_not_an_orphaned_worktree() {
        let (_t, home, ws, _p) = setup();
        fs::create_dir_all(ws.dir.join("worktrees/.investigations/i_x/tree")).unwrap();
        let orphans = |home: &Path| {
            let mut r = Report::default();
            check_hygiene(&ws, home, &mut r);
            r.findings.iter().filter(|f| f.message == "orphaned worktree directory").map(|f| f.location.clone()).collect::<Vec<_>>()
        };
        assert!(orphans(&home).is_empty(), "{:?}", orphans(&home));
        fs::create_dir_all(ws.dir.join("worktrees/t_gone")).unwrap();
        let got = orphans(&home);
        assert!(got.len() == 1 && got[0].ends_with("t_gone"), "{got:?}");
    }

    // specs/046 §6: a CLI whose --help shows something the manifest does not know is a warning; a CLI not installed is check 10's business.
    #[test]
    fn coverage_drift_warns_on_new_surface_and_is_quiet_when_classified() {
        let cfg = "[[endpoints]]\nid = \"c\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\n";
        let newer = |_: &str, w: &[&str]| -> Option<String> { w.is_empty().then(|| "Options:\n  --print   print\n  --brand-new-flag   x\n".to_string()) };
        let mut r = Report::default();
        check_coverage_drift(cfg, &newer, &mut r);
        let f = r.findings.iter().find(|f| f.check == "10 harness" && f.location == "claude surface").expect("a finding");
        assert!(f.level == Level::Warn && f.message.contains("--brand-new-flag") && !f.message.contains("`--print`"), "{:?}", f.message);
        let none = |_: &str, _: &[&str]| -> Option<String> { None };
        let mut r2 = Report::default();
        check_coverage_drift(cfg, &none, &mut r2);
        assert!(r2.findings.iter().all(|f| f.location != "claude surface"));
        let quiet = |_: &str, w: &[&str]| -> Option<String> { w.is_empty().then(|| "Options:\n  --print   print\n".to_string()) };
        let mut r3 = Report::default();
        check_coverage_drift(cfg, &quiet, &mut r3);
        assert!(r3.findings.iter().any(|f| f.location == "claude surface" && f.level == Level::Ok));
    }

    // specs/006 §6 test 6 (doctor part): a fresh offline init passes doctor with exit 0.
    // specs/040 §21.6: an edited event log fails doctor; an intact one is said to be chain-verified.
    #[test]
    fn a_tampered_event_log_fails_the_chain_check_and_an_intact_one_passes() {
        let (_t, home, ws, _p) = setup();
        let m = ws.dir.join("local/missions/m1");
        let mut log = delphi_core::log::EventLog::open(&m, Default::default()).unwrap();
        for i in 0..3 {
            log.append(delphi_core::event::EventEnvelope::new("m1", "mission.note", serde_json::json!({"i": i}))).unwrap();
        }
        drop(log);
        let r = run(&home, &ws, &Options::default());
        assert_eq!(r.exit_code(), 0);
        assert!(r.findings.iter().any(|f| f.check == "8 event-chain" && f.level == Level::Ok && f.message.contains("1 mission log(s) chain-verified")));
        let seg = m.join("events/000001.jsonl");
        fs::write(&seg, fs::read_to_string(&seg).unwrap().replace("\"i\":1", "\"i\":9")).unwrap();
        let r = run(&home, &ws, &Options::default());
        assert!(r.findings.iter().any(|f| f.check == "8 event-chain" && f.level == Level::Fail), "{:?}", r.findings.iter().map(|f| &f.message).collect::<Vec<_>>());
    }

    /// Spec 098 §7.5 item 9: the inside limits of research are stated as facts. Nothing is a warning except a `[search]` table that
    /// cannot be read, and a key is looked up without being read from a keychain or produced by a command.
    #[test]
    fn research_states_what_it_can_reach_as_facts_and_warns_only_about_an_unreadable_search_table() {
        let (_t, home, ws, _p) = setup();
        let findings = |cfg: &str| {
            let mut r = Report::default();
            check_research(&home, &ws, cfg, &mut r);
            r.findings.into_iter().filter(|f| f.check == "17 research").collect::<Vec<_>>()
        };
        // The default: the keyless engine, the shipped trusted list, an empty knowledge base, thin below 3.
        let f = findings("");
        assert!(f.iter().all(|x| x.level == Level::Ok), "{f:?}");
        assert!(f[0].message.contains("search: parallel") && f[0].message.contains("(the default, keyless)"), "{}", f[0].message);
        let last = &f.iter().find(|x| x.message.contains("trusted list:")).expect("the line of what research can reach").message;
        assert!(last.contains("trusted list:") && last.contains("host(s)") && last.contains("knowledge base:") && last.contains("fewer than 3 kept claims"), "{last}");
        // specs/119 §14 item 3: retraction lookup is on by default. With no data imported and the key never set that is a fact, not
        // a warning; a workspace that set the key is warned as before, and one that turned it off is told nothing.
        assert!(f.last().unwrap().message.contains("retractions: none loaded; retraction lookup is on by default"), "{f:?}");
        let chosen = findings("[research]\nretractions = true\n");
        assert!(chosen.iter().any(|x| x.level == Level::Warn && x.message.contains("retractions: none loaded")), "{chosen:?}");
        assert!(!findings("[research]\nretractions = false\n").iter().any(|x| x.message.contains("retractions:")));
        // A key from a variable that is not set, one that is, and one the doctor does not read.
        let f = findings("[search]\nproviders = [\"brave\", \"mojeek\", \"kagi\"]\n[search.brave]\ncredential = \"env:DELPHI_DOCTOR_TEST_KEY_NOT_SET\"\n[search.mojeek]\ncredential = \"env:PATH\"\n[search.kagi]\ncredential = \"keychain:delphi-kagi\"\n");
        let by = |name: &str| f.iter().find(|x| x.location == name).map(|x| x.message.clone()).unwrap_or_default();
        assert!(by("brave").contains("DELPHI_DOCTOR_TEST_KEY_NOT_SET is not set") && by("brave").contains("passed over"), "{}", by("brave"));
        assert!(by("mojeek").contains("PATH is set"), "{}", by("mojeek"));
        assert!(by("kagi").contains("not checked here"), "{}", by("kagi"));
        assert!(f.iter().all(|x| x.level == Level::Ok), "a missing key is a fact, not a warning: {f:?}");
        assert!(!f.iter().map(|x| x.message.as_str()).collect::<String>().contains("delphi-kagi"), "no credential reference is echoed");
        // No engine at all, a custom threshold, and an unreadable table.
        assert!(findings("[search]\nproviders = []\n")[0].message.contains("research sends no web search of its own"));
        // Spec 119 §17 (defect D2): with only harness endpoints no model can serve the scout, and the doctor says so as a fact; with
        // an API endpoint that has prices, or no endpoint table at all, it says nothing about the scout.
        let harness = "[models.claude]\nfast = \"haiku-x\"\n[[endpoints]]\nid = \"sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n";
        let scout = |cfg: &str| findings(cfg).into_iter().find(|x| x.message.starts_with("scout:"));
        assert!(scout(harness).is_some_and(|x| x.level == Level::Ok && x.message.contains("a harness never does")), "{:?}", findings(harness));
        let api = "[models.claude]\nfast = \"haiku-x\"\n[models.catalog.\"haiku-x\"]\nmax_output_tokens = 8000\ninput_usd_per_mtok = 1.0\noutput_usd_per_mtok = 5.0\n[[endpoints]]\nid = \"direct\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n";
        assert!(scout(api).is_none() && scout("").is_none(), "{:?}", findings(api));
        // Spec 119 §2 item 3 and §13.2 item 9: a missing engine is a fact while no research ran without a web search, and a warning once
        // one did in the last 30 days; a run older than that does not count, and an engine that is there is never warned about.
        let none = "[search]\nproviders = []\n";
        let now = delphi_core::xenia_index::unix_of(&delphi_core::time::now_rfc3339()).unwrap();
        let quiet = &findings(none)[0];
        assert!(quiet.level == Level::Ok && quiet.message.contains("`delphi research setup` sets one up"), "{quiet:?}");
        std::fs::create_dir_all(ws.dir.join("local")).unwrap();
        delphi_engine::research_asks::record(&ws.dir, delphi_engine::research_asks::Outcome::NoWebSearch, now - 45 * 86_400);
        assert_eq!(findings(none)[0].level, Level::Ok, "asked 45 days ago");
        delphi_engine::research_asks::record(&ws.dir, delphi_engine::research_asks::Outcome::NoWebSearch, now - 3 * 86_400);
        delphi_engine::research_asks::record(&ws.dir, delphi_engine::research_asks::Outcome::NoWebSearch, now - 60);
        let warned = &findings(none)[0];
        assert_eq!((warned.level, warned.location.as_str()), (Level::Warn, "config.toml"), "{warned:?}");
        assert!(warned.message.contains("research ran 2 time(s) with no web search in the last 30 days; run `delphi research setup`") && warned.message.contains("research sends no web search of its own"), "{}", warned.message);
        assert!(findings("").iter().all(|x| x.level == Level::Ok), "the keyless default is an engine: no warning");
        assert!(findings("[research]\nthin_below = 5\n").iter().any(|x| x.message.contains("fewer than 5 kept claims")));
        let f = findings("[search]\nproviders = [\"nonesuch\"]\n");
        assert_eq!((f[0].level, f[0].location.as_str()), (Level::Warn, "config.toml"), "{f:?}");
    }

    /// Spec 135 §14.7 rule 3 (AC-18, the doctor's half): a version the probe or the watchdog dropped is a warning that says why; one in
    /// its grace and one probed are plain lines; the probes' cost is shown; codex and copilot are bridge-only by design.
    #[test]
    fn doctor_says_which_cli_versions_are_bridge_only_for_forge_seats() {
        use delphi_engine::forge_tools as ft;
        let t = tempfile::tempdir().unwrap();
        let store = ft::store_path(t.path());
        ft::update(&store, |r| {
            ft::observe(r, "agy", Some("agy 1"), 0);
            ft::record_probe(r, "agy", "agy 1", &ft::ProbeOutcome::Pass { tokens: 7 }, 0);
            ft::observe(r, "agy", Some("agy 2"), 100);
            ft::observe(r, "claude", Some("2.1.1"), 100);
            ft::drop_version(r, "claude", "2.1.1", "the seat's own tool `Read` ran although Delphi's gate never allowed it", 200);
            // §14.9 item 2 (AC-22): a failed probe's calls are printed, with the gate's reason and an unknown argument called out.
            ft::observe(r, "agy", Some("agy 1.5.14"), 100);
            let call = ft::ProbeCall { tool: "view_file".into(), arg_keys: vec!["AbsolutePath".into(), "IsArtifact".into()], allowed: Some(false), reason: Some("`view_file` was called with `IsArtifact`, an argument Delphi does not know; it is refused".into()), result: None, unknown_keys: vec!["IsArtifact".into()], id: None };
            ft::record_run(r, "agy", "agy 1.5.14", &ft::ProbeRun { outcome: ft::ProbeOutcome::Fail { reason: "no read passed".into(), tokens: 9 }, calls: vec![call], evidence: None }, 200, None);
        })
        .unwrap();
        let mut r = Report::default();
        check_forge_tools(t.path(), 300, &mut r);
        let got: Vec<(Level, String)> = r.findings.into_iter().filter(|f| f.check == "11 forge tools").map(|f| (f.level, f.message)).collect();
        assert!(got.iter().any(|(l, m)| *l == Level::Ok && m.contains("agy 1: read tools (probed") && m.contains("7 tokens")), "{got:?}");
        assert!(got.iter().any(|(l, m)| *l == Level::Ok && m.contains("agy 2: read tools in the grace period")), "{got:?}");
        assert!(got.iter().any(|(l, m)| *l == Level::Warn && m.contains("claude 2.1.1: BRIDGE-ONLY") && m.contains("watchdog")), "{got:?}");
        assert!(got.iter().any(|(l, m)| *l == Level::Warn && m.contains("agy 1.5.14: last fail probe") && m.contains("view_file(AbsolutePath, IsArtifact): REFUSED by the gate") && m.contains("UNKNOWN ARGUMENT IsArtifact")), "{got:?}");
        assert!(got.iter().any(|(_, m)| m.starts_with("codex: bridge-only")) && got.iter().any(|(_, m)| m.starts_with("copilot: bridge-only")), "{got:?}");
    }

    /// Spec 135 AC-16 (§14.2): a review command whose program is not on the sandbox PATH, or not in a system or toolchain directory, is
    /// warned about; one that is found is not.
    #[test]
    fn doctor_warns_when_a_review_commands_program_is_not_on_the_sandbox_path() {
        let t = tempfile::tempdir().unwrap();
        let (tc, elsewhere) = (t.path().join("tc"), t.path().join("elsewhere"));
        for d in [tc.join("bin"), elsewhere.clone()] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(tc.join("bin/mytool"), "").unwrap();
        std::fs::write(elsewhere.join("stray"), "").unwrap();
        let warned = |cfg: &str| {
            let mut r = Report::default();
            check_review_commands(cfg, t.path(), &mut r);
            r.findings.into_iter().filter(|f| f.check == "9c review-commands").map(|f| (f.level, f.message)).collect::<Vec<_>>()
        };
        // The default PATH, with no toolchain: `mytool` is not found; `/bin/echo` is a system program.
        let w = warned("[forge]\nreview_commands = [[\"mytool\", \"test\"], [\"/bin/echo\", \"x\"]]\n");
        assert_eq!(w.len(), 1, "{w:?}");
        assert_eq!(w[0].0, Level::Warn);
        assert!(w[0].1.contains("`mytool` is not on the sandbox's PATH") && w[0].1.contains("[exec] toolchain"), "{w:?}");
        // On the PATH but not in a toolchain directory: still refused by the sandbox.
        let on_path = "[exec]\nenv = { PATH = \"~/tc/bin:/usr/bin:/bin\" }\n[forge]\nreview_commands = [[\"mytool\"]]\n";
        assert!(warned(on_path)[0].1.contains("not inside a system or `[exec] toolchain` directory"), "{:?}", warned(on_path));
        // Configured as F4 should have been: no warning. `~` is the operator's home.
        assert!(warned("[exec]\ntoolchain = [\"~/tc\"]\nenv = { PATH = \"~/tc/bin:/usr/bin:/bin\" }\n[forge]\nreview_commands = [[\"mytool\", \"test\"]]\n").is_empty());
        // `/usr/bin/env` is looked through, with its assignments; a PATH it sets is the one searched.
        assert!(warned("[forge]\nreview_commands = [[\"/usr/bin/env\", \"RUST_LOG=1\", \"mytool\"]]\n")[0].1.contains("`mytool`"));
        let via_env = format!("[exec]\ntoolchain = [\"~/tc\"]\n[forge]\nreview_commands = [[\"/usr/bin/env\", \"PATH={}\", \"mytool\"]]\n", tc.join("bin").display());
        assert!(warned(&via_env).is_empty(), "{:?}", warned(&via_env));
        // An absolute path outside every executable directory, and one that does not exist.
        let abs = format!("[forge]\nreview_commands = [[\"{}\"], [\"/nonexistent/x\"]]\n", elsewhere.join("stray").display());
        let w = warned(&abs);
        assert!(w.len() == 2 && w[0].1.contains("cannot execute it") && w[1].1.contains("does not exist"), "{w:?}");
        // The `[exec]` gates stand in when `[forge]` names none; nothing configured, nothing said.
        assert_eq!(warned("[exec]\ntest_command = [\"mytool\"]\n").len(), 1);
        assert!(warned("").is_empty() && warned("[forge]\nreview_commands = []\n[exec]\ntest_command = [\"mytool\"]\n").is_empty());
    }

    // `specs/143` §2.7 item 5: a config whose every allowed endpoint is a harness, where none serves a single call, gets one warning
    // that names both remedies. An allowed loopback gateway clears it; a non-harness endpoint left out of allowed_endpoints does
    // not; no endpoints at all is reported elsewhere.
    #[test]
    fn doctor_warns_when_only_harness_endpoints_are_allowed_and_none_serves_a_single_call() {
        let found = |cfg: &str| {
            let mut r = Report::default();
            check_single_calls(cfg, &mut r);
            r.findings.into_iter().filter(|f| f.check == "7 model-access").map(|f| (f.level, f.message)).collect::<Vec<_>>()
        };
        let agy = format!("{HARNESS_MODELS}[[endpoints]]\nid = \"agy-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"agy\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n");
        let gateway = "[[endpoints]]\nid = \"local\"\nfamily = \"claude\"\npath = \"gateway-compat\"\nbase_url = \"http://127.0.0.1:8080\"\ncredential = \"none\"\ncost_model = \"local\"\n";
        let got = found(&format!("{agy}[access]\nallowed_endpoints = [\"agy-sub\"]\n"));
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].0, Level::Warn);
        assert!(got[0].1.contains("topic and search pages") && got[0].1.contains("path = \"api\"") && got[0].1.contains("[routing] single_call_harness"), "both remedies: {got:?}");
        assert!(found(&format!("{agy}{gateway}[access]\nallowed_endpoints = [\"agy-sub\", \"local\"]\n")).is_empty());
        assert_eq!(found(&format!("{agy}{gateway}[access]\nallowed_endpoints = [\"agy-sub\"]\n")).len(), 1);
        assert!(found("").is_empty());

        // AC-8: with the bridge serving, an ordinary line that names the harness; with the bridge off, the warning again.
        let claude = agy.replace("agy-sub", "claude-sub").replace("harness = \"agy\"", "harness = \"claude\"");
        let bare = found(&format!("{claude}[access]\nallowed_endpoints = [\"claude-sub\"]\n"));
        assert_eq!((bare.len(), bare[0].0), (1, Level::Warn), "no token named: {bare:?}");
        assert!(bare[0].1.contains("[bridge.claude] credential"), "{bare:?}");
        let claude = format!("{claude}[bridge.claude]\ncredential = \"keychain:bridge-claude\"\n");
        let got = found(&format!("{claude}[access]\nallowed_endpoints = [\"claude-sub\"]\n"));
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].0, Level::Ok);
        assert!(got[0].1.contains("served by the harness `claude-sub`") && got[0].1.contains("quota"), "{got:?}");
        let got = found(&format!("{claude}[routing]\nsingle_call_harness = \"off\"\n[access]\nallowed_endpoints = [\"claude-sub\"]\n"));
        assert_eq!((got.len(), got[0].0), (1, Level::Warn), "{got:?}");
        assert!(got[0].1.contains("path = \"api\"") && got[0].1.contains("[routing] single_call_harness"), "{got:?}");
    }

    const HARNESS_MODELS: &str = "[models.claude]\nfast = \"haiku\"\nworkhorse = \"sonnet\"\nfrontier = \"opus\"\n";

    /// `specs/154` AC-S2a: a Claude-only config gets §4.3's first line, within the startup notice's 90 characters, then the cure; an
    /// allowed API endpoint means no such line. Copilot as the only subscription tool is named with its own command (OD-5).
    #[test]
    fn spec_154_ac_s2a_the_claude_only_warning_has_a_short_first_line_then_the_cure() {
        use crate::subscription_only as only;
        let lines = |cfg: &str| {
            let mut r = Report::default();
            check_single_calls(cfg, &mut r);
            r.findings.into_iter().filter(|f| f.check == "7 model-access" && f.level == Level::Warn).map(|f| f.message).collect::<Vec<_>>()
        };
        let ep = |id: &str, cli: &str| format!("[[endpoints]]\nid = \"{id}\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"{cli}\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n");
        let claude = format!("{HARNESS_MODELS}{}[access]\nallowed_endpoints = [\"claude-sub\"]\n", ep("claude-sub", "claude"));
        let got = lines(&claude);
        assert_eq!(got.len(), 1, "{got:?}");
        let mut l = got[0].lines();
        let first = l.next().unwrap();
        assert_eq!(first, "research and topic pages cannot run: only a Claude subscription is set up");
        assert!(first.chars().count() <= 90);
        assert_eq!(l.next(), Some("Run delphi bridge setup claude (it asks for a token from claude setup-token), or add an API key with delphi setup."));
        let notice = crate::start::notice(&{
            let mut r = Report::default();
            check_single_calls(&claude, &mut r);
            r
        }, false).unwrap();
        assert!(notice.contains(first) && !notice.contains("..."), "the notice shows the whole first line: {notice}");
        // With an API endpoint allowed there is nothing to say (unchanged).
        let api = "[[endpoints]]\nid = \"anthropic-key\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n";
        let both = format!("{HARNESS_MODELS}{}{api}[access]\nallowed_endpoints = [\"claude-sub\", \"anthropic-key\"]\n", ep("claude-sub", "claude"));
        assert!(delphi_adapter::config::Config::parse(&both).is_ok(), "the config is read, so no line means no warning");
        assert!(lines(&both).is_empty());
        // Copilot only: the other first line, and its own command.
        let got = lines(&format!("{HARNESS_MODELS}{}[access]\nallowed_endpoints = [\"cp\"]\n", ep("cp", "copilot")));
        assert_eq!(got[0].lines().next(), Some(only::OTHER_FIRST_LINE));
        assert!(got[0].lines().nth(1).unwrap().contains("delphi bridge setup copilot"), "{got:?}");
        // agy only: the other first line, and the API key.
        let got = lines(&format!("{HARNESS_MODELS}{}[access]\nallowed_endpoints = [\"agy-sub\"]\n", ep("agy-sub", "agy")));
        assert_eq!((got[0].lines().next(), got[0].lines().nth(1)), (Some(only::OTHER_FIRST_LINE), Some(only::OTHER_CURE)));
    }

    // `specs/143` AC-10: the doctor says, for each bridge CLI a harness endpoint names, whether it is eligible and why not: codex by
    // design, naming each item; copilot without its probe, and with a failed probe a warning that names the failing check; copilot
    // eligible once its probe passed for the installed program.
    #[test]
    fn doctor_says_which_bridge_clis_are_eligible_and_why_not() {
        use delphi_engine::harness_single::{fingerprint, ProbeCheck, ProbeReport};
        let home = tempfile::tempdir().unwrap();
        let found = |cfg: &str| {
            let mut r = Report::default();
            check_bridge_clis(home.path(), cfg, &mut r);
            r.findings.into_iter().map(|f| (f.level, f.location, f.message)).collect::<Vec<_>>()
        };
        let ep = |id: &str, h: &str| format!("[[endpoints]]\nid = \"{id}\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"{h}\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n");
        let base = format!("{HARNESS_MODELS}{}{}", ep("codex-sub", "codex"), ep("copilot-claude", "copilot"));
        let got = found(&base);
        assert_eq!(got.len(), 2, "{got:?}");
        let codex = got.iter().find(|g| g.1 == "bridge codex").unwrap();
        assert!(codex.0 == Level::Ok && codex.2.contains("not eligible by design") && codex.2.contains("tools off") && codex.2.contains("login by a token"), "{codex:?}");
        let copilot = got.iter().find(|g| g.1 == "bridge copilot").unwrap();
        assert!(copilot.2.contains("[bridge.copilot] credential"), "{copilot:?}");
        let named = format!("{base}[bridge.copilot]\ncredential = \"keychain:bridge-copilot\"\n");
        assert!(found(&named).iter().any(|g| g.1 == "bridge copilot" && g.2.contains("has not passed its probe")));
        // A failed probe is a warning that names the check that failed.
        let failed = ProbeReport { cli: "copilot".into(), at: "2026-11-28T00:00:00Z".into(), model: "m-1".into(), served: Some("m-1".into()), fingerprint: None, checks: vec![ProbeCheck { name: "canary by absolute path".into(), passed: false, detail: "the answer holds the canary file's contents".into(), cli_error: None }], passed: false };
        failed.save(home.path()).unwrap();
        let got = found(&named);
        let copilot = got.iter().find(|g| g.1 == "bridge copilot").unwrap();
        assert!(copilot.0 == Level::Warn && copilot.2.contains("canary by absolute path") && copilot.2.contains("not eligible"), "{copilot:?}");
        // Probed for the program installed now: eligible. (The doctor resolves `copilot` on PATH; a stand-in absolute path is not
        // what it resolves, so eligibility is checked here through the same function with a real file.)
        let prog = home.path().join("copilot");
        std::fs::write(&prog, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&prog, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let fp = fingerprint(&prog.display().to_string()).unwrap();
        let cfg = delphi_adapter::config::Config::parse(&format!("{named}probed = \"{fp}\"\n")).unwrap();
        assert_eq!(delphi_engine::harness_single::eligibility(&cfg, "copilot", &prog.display().to_string()), Ok(()));
        assert!(found(HARNESS_MODELS).is_empty(), "no bridge CLI named, nothing to say");
    }

    // specs/154 AC-S1c "Bridge keys pinned (B1)": a ratified copy from before the erratum, with a live bridge, leaves both CLIs
    // unserved; doctor's first bridge line names `/ratify` as the cure, and the bridge checks after it read the served bridge (the
    // live credential does not make claude eligible). Once ratified, the line goes and the CLI is named eligible.
    #[test]
    fn spec_154_ac_s1c_bridge_keys_pinned_b1_doctor_names_ratify_for_a_pre_e1_copy() {
        use delphi_core::lock::{self, access_blocks};
        let t = tempfile::tempdir().unwrap();
        let ws = t.path().join("workspaces/w");
        std::fs::create_dir_all(ws.join("local/ratified")).unwrap();
        let ep = "[[endpoints]]\nid = \"claude-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n[[endpoints]]\nid = \"copilot-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"copilot\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n";
        let before_e1 = format!("{HARNESS_MODELS}{ep}[access]\nallowed_endpoints = [\"claude-sub\", \"copilot-sub\"]\n");
        let pin = |text: &str| {
            let blocks = access_blocks(text);
            let mut l = lock::LockFile::default();
            l.files.insert(lock::CONFIG_KEY.into(), lock::hash(blocks.as_bytes()));
            lock::write(&ws.join("local/ratified.lock"), &l).unwrap();
            std::fs::write(ws.join("local/ratified").join(lock::CONFIG_COPY), blocks).unwrap();
        };
        pin(&before_e1);
        let live = format!("{before_e1}[bridge.claude]\ncredential = \"keychain:bridge-claude\"\n[bridge.copilot]\ncredential = \"keychain:bridge-copilot\"\n");
        let run = |live: &str| {
            let mut r = Report::default();
            let served = check_bridge_ratified(&ws, live, &mut r);
            check_single_calls(&served, &mut r);
            check_bridge_clis(t.path(), &served, &mut r);
            r.findings.into_iter().map(|f| (f.level, f.location, f.message)).collect::<Vec<_>>()
        };
        let got = run(&live);
        assert_eq!(got[0].1, "bridge", "the first bridge line: {got:?}");
        assert!(got[0].0 == Level::Warn && got[0].2.starts_with(BRIDGE_UNRATIFIED) && got[0].2.contains("/ratify") && got[0].2.contains("not served"), "{got:?}");
        for cli in ["claude", "copilot"] {
            let l = got.iter().find(|g| g.1 == format!("bridge {cli}")).unwrap();
            assert!(l.2.contains("not eligible") && l.2.contains(&format!("[bridge.{cli}] credential")), "{cli} is unserved: {l:?}");
        }
        // Ratified: no such line, and claude is eligible (copilot still needs its probe).
        pin(&live);
        let got = run(&live);
        assert!(!got.iter().any(|g| g.1 == "bridge" || g.2.contains("/ratify")), "{got:?}");
        assert!(got.iter().any(|g| g.1 == "bridge claude" && g.2.contains("eligible to serve")), "{got:?}");
    }

    // `specs/098` §13.2: one line per removed key an old config still carries, none for a clean config, and nothing else changes.
    #[test]
    fn doctor_names_each_removed_setting_an_old_config_still_has() {
        let named = |cfg: &str| {
            let mut r = Report::default();
            check_removed_settings(cfg, &mut r);
            r.findings.into_iter().filter(|f| f.check == "18 removed-settings").map(|f| f.message).collect::<Vec<_>>()
        };
        assert!(named("").is_empty() && named("[hosts]\n[seats]\nmax_foreign_seats = 1\n[research]\nthin_below = 3\n").is_empty());
        let old = "[hosts]\nroute_adopt = true\nsource_ladder = false\n[seats]\nred_team_kind = true\n[research]\nladder = true\nsearch_log = true\nfetch_per_host = 3\n";
        let got = named(old);
        assert_eq!(got.len(), 5, "{got:?}");
        for key in ["[hosts] route_adopt", "[hosts] source_ladder", "[seats] red_team_kind", "[research] ladder", "[research] search_log"] {
            assert!(got.iter().any(|m| m == &format!("{key} was removed; the feature is always on; see specs/098 section 13.2")), "{key}: {got:?}");
        }
        assert!(named("not toml [").is_empty(), "an unreadable config is reported elsewhere");
        // a key that is still a setting is not named
        assert!(named("[research]\nfetch_per_host = 3\nfetch_per_run = 20\n").is_empty());
    }

    /// `specs/115` §4 item 3: the doctor prints the setting and the private projects, and warns only on a value that is neither word.
    #[test]
    fn doctor_prints_the_research_sharing_setting_and_the_private_projects() {
        let (_t, _home, ws, proj) = setup();
        let lines = |cfg: &str| {
            fs::write(ws.dir.join("config.toml"), cfg).unwrap();
            let mut r = Report::default();
            check_research_sharing(&ws, cfg, &mut r);
            r.findings.into_iter().filter(|f| f.check == "22 research-sharing").map(|f| (f.level, f.message)).collect::<Vec<_>>()
        };
        let got = lines("[workspace]\nname = \"w\"\n");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].0 == Level::Ok && got[0].1.starts_with("[projects] research_sharing = \"workspace\"") && got[0].1.ends_with("private projects: none"), "{got:?}");
        let rec = crate::home::register_project(&ws.dir, &proj).unwrap();
        crate::home::set_project_private(&ws.dir, &rec.display_name, true).unwrap();
        let got = lines("[projects]\nresearch_sharing = \"project\"\n");
        assert!(got.len() == 1 && got[0].1.starts_with("[projects] research_sharing = \"project\"") && got[0].1.ends_with(&format!("private projects (1): {}", rec.display_name)), "{got:?}");
        let got = lines("[projects]\nresearch_sharing = \"everyone\"\n");
        assert!(got.len() == 2 && got.iter().any(|(l, m)| *l == Level::Warn && m.contains("read as \"project\"")) && got.iter().any(|(_, m)| m.starts_with("[projects] research_sharing = \"project\"")), "{got:?}");
    }

    #[test]
    fn research_warns_when_private_to_models_allows_and_private_entries_exist() {
        let (_t, home, ws, _p) = setup();
        let warns = |cfg: &str| {
            let mut r = Report::default();
            check_research(&home, &ws, cfg, &mut r);
            r.findings.into_iter().filter(|f| f.check == "17 research" && f.level == Level::Warn).collect::<Vec<_>>()
        };
        assert!(warns("[library]\nprivate_to_models = \"allow\"\n").is_empty(), "no private entry yet, nothing to warn about");
        let m = ws.dir.join("local/missions/m1");
        let mut log = delphi_core::log::EventLog::open(&m, Default::default()).unwrap();
        let e = delphi_core::event::EventEnvelope::new("m1", "learn.staged", serde_json::json!({"id": "n1", "trigger": "host_noted", "summary": "s", "event_seqs": [], "tier": "L0", "private": true}));
        log.append(e).unwrap();
        drop(log);
        assert!(warns("").is_empty() && warns("[library]\nprivate_to_models = \"deny\"\n").is_empty());
        let w = warns("[library]\nprivate_to_models = \"allow\"\n");
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].message.contains("1 private entry") && w[0].message.contains("never a foreign family"), "{}", w[0].message);
    }

    #[test]
    fn usage_quality_lists_unknown_price_model_and_receipt_and_is_bounded() {
        let (_t, home, ws, _p) = setup();
        let m = ws.dir.join("local/missions/m1");
        let mut log = delphi_core::log::EventLog::open(&m, Default::default()).unwrap();
        let mut put = |model: Option<&str>, mut p: serde_json::Value| {
            // The log validates the payload on append, so these fields are always present in a real log.
            for (k, v) in [("provider", serde_json::json!("x")), ("input_tokens", 0.into()), ("output_tokens", 0.into()), ("reserved_usd", 0.0.into())] {
                p.as_object_mut().unwrap().entry(k).or_insert(v);
            }
            let mut e = delphi_core::event::EventEnvelope::new("m1", "agent.usage", p);
            e.task_id = Some("t_1".into());
            e.model_id = model.map(String::from);
            (e.agent, e.span_id, e.endpoint_id, e.access_path, e.model_tier, e.attempt) = (Some("builder".into()), Some("s1".into()), Some("ep".into()), Some("api".into()), Some("fast".into()), Some(1));
            log.append(e).unwrap();
        };
        let good = serde_json::json!({"input_tokens": 10, "output_tokens": 5, "cost_usd": 0.01, "usage_source": "reported", "cost_model": "metered", "outcome": "ok"});
        put(Some("m-a"), good.clone());
        put(Some(""), good.clone());
        put(Some("m-b"), serde_json::json!({"input_tokens": 10, "output_tokens": 5, "cost_usd": 0.0, "usage_source": "reported", "cost_model": "metered", "outcome": "ok"}));
        put(Some("m-c"), serde_json::json!({"input_tokens": 0, "output_tokens": 0, "cost_usd": 0.0, "usage_source": "reported", "cost_model": "subscription", "outcome": "ok"}));
        for _ in 0..12 {
            put(Some("m-d"), serde_json::json!({"input_tokens": 1, "cost_usd": 0.1, "usage_source": "estimated", "cost_model": "metered", "outcome": "ok", "prompt": "SECRET TEXT"}));
        }
        drop(log);
        let mut r = Report::default();
        check_usage_quality(&ws.dir, &mut r);
        let f: Vec<_> = r.findings.iter().filter(|f| f.check == "16 usage-quality").collect();
        assert_eq!(f.len(), 11, "one summary and at most 10 examples");
        assert!(f[0].message.contains("15 of 16") && f[0].message.contains("add each one as 0") && f[0].message.contains("understate"), "{}", f[0].message);
        let all: String = f.iter().map(|x| format!("{} {}", x.location, x.message)).collect();
        assert!(all.contains("model unknown") && all.contains("price unknown") && all.contains("token receipt missing") && all.contains("estimated") && !all.contains("SECRET"));
        let _ = home;
    }

    /// Spec 093 B2-I: two things that look like unknowns are expected and must not be flagged, or the warning is noise.
    #[test]
    fn usage_quality_does_not_flag_a_cancelled_span_or_a_free_local_model() {
        let (_t, _home, ws, _p) = setup();
        fs::write(ws.dir.join("config.toml"), "[[endpoints]]\nid = \"ollama\"\nfamily = \"local\"\ncost_model = \"local\"\n").unwrap();
        let m = ws.dir.join("local/missions/m1");
        let mut log = delphi_core::log::EventLog::open(&m, Default::default()).unwrap();
        let mut put = |endpoint: &str, p: serde_json::Value| {
            let mut e = delphi_core::event::EventEnvelope::new("m1", "agent.usage", p);
            e.task_id = Some("t_1".into());
            (e.agent, e.span_id, e.endpoint_id, e.access_path, e.model_tier, e.model_id, e.attempt) =
                (Some("builder".into()), Some("s1".into()), Some(endpoint.into()), Some("api".into()), Some("fast".into()), Some("some-model".into()), Some(1));
            log.append(e).unwrap();
        };
        let base = |extra: serde_json::Value| {
            let mut v = serde_json::json!({"provider": "x", "input_tokens": 0, "output_tokens": 0, "reserved_usd": 0.0, "cost_model": "metered"});
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            v
        };
        // A local model: tokens, cost 0, metered. Free by design.
        put("ollama", base(serde_json::json!({"input_tokens": 50, "output_tokens": 20, "cost_usd": 0.0, "usage_source": "reported", "outcome": "ok"})));
        // A span cancelled mid-flight, charged at its reservation on purpose.
        put("direct", base(serde_json::json!({"cost_usd": 0.25, "reserved_usd": 0.25, "usage_source": "estimated", "outcome": "cancelled"})));
        // And one ordinary good call.
        put("direct", base(serde_json::json!({"input_tokens": 10, "output_tokens": 5, "cost_usd": 0.01, "usage_source": "reported", "outcome": "ok"})));
        drop(log);
        let mut r = Report::default();
        check_usage_quality(&ws.dir, &mut r);
        let f: Vec<_> = r.findings.iter().filter(|f| f.check == "16 usage-quality").collect();
        assert!(f.iter().all(|x| x.level != Level::Warn), "nothing here is unknown: {:?}", f.iter().map(|x| x.message.clone()).collect::<Vec<_>>());
        assert!(f.iter().any(|x| x.message.contains("3 usage record(s), none with an unknown")), "{:?}", f.iter().map(|x| x.message.clone()).collect::<Vec<_>>());
        // The same cost-0 call on an endpoint that is NOT local is an unknown price.
        let mut log = delphi_core::log::EventLog::open(&m, Default::default()).unwrap();
        let mut e = delphi_core::event::EventEnvelope::new("m1", "agent.usage", base(serde_json::json!({"input_tokens": 50, "output_tokens": 20, "cost_usd": 0.0, "usage_source": "reported", "outcome": "ok"})));
        e.task_id = Some("t_1".into());
        (e.agent, e.span_id, e.endpoint_id, e.access_path, e.model_tier, e.model_id, e.attempt) =
            (Some("builder".into()), Some("s1".into()), Some("direct".into()), Some("api".into()), Some("fast".into()), Some("some-model".into()), Some(1));
        log.append(e).unwrap();
        drop(log);
        let mut r = Report::default();
        check_usage_quality(&ws.dir, &mut r);
        assert!(r.findings.iter().any(|x| x.check == "16 usage-quality" && x.message.contains("price unknown")));
    }

    #[test]
    fn usage_quality_is_quiet_without_usage() {
        let (_t, _home, ws, _p) = setup();
        let mut r = Report::default();
        check_usage_quality(&ws.dir, &mut r);
        assert!(r.findings.iter().all(|f| f.check != "16 usage-quality"));
    }

    #[test]
    fn fresh_init_passes() {
        let (_t, home, ws, _p) = setup();
        let r = run(&home, &ws, &Options::default());
        r.print();
        assert_eq!(r.exit_code(), 0);
        assert!(r.findings.iter().any(|f| f.check.starts_with("3") && f.level == Level::Ok));
        assert!(r.findings.iter().any(|f| f.check.starts_with("5") && f.level == Level::Ok));
    }

    // specs/083 S1: the ordered host chain names the first failing link, prints a fixed fix, writes nothing and sends nothing.
    mod host_chain_tests {
        use super::*;
        use delphi_engine::mcp_check::{Check, State};

        fn walk(d: &Path) -> Vec<PathBuf> {
            let mut out = vec![];
            for e in fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    out.extend(walk(&p));
                } else {
                    out.push(p);
                }
            }
            out
        }
        fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
            let mut v: Vec<_> = walk(dir).into_iter().map(|p| { let b = fs::read(&p).unwrap_or_default(); (p, b) }).collect();
            v.sort();
            v
        }
        fn ok_host() -> Vec<(&'static str, Check)> {
            vec![("claude-code", Check { state: State::Configured, detail: "ok".into(), fix: None })]
        }
        fn chain(ws: &Path, probe: Probe, hosts: &[(&str, Check)]) -> Vec<(String, Level, String)> {
            let before = snapshot(ws);
            let mut r = Report::default();
            let sock = ws.join("run/abc.host.sock");
            host_chain(ws, Some(&sock), &|_| probe, hosts, &mut r);
            assert_eq!(snapshot(ws), before, "doctor wrote to disk");
            r.findings.iter().filter(|f| f.check == "15 host-chain").map(|f| (f.location.clone(), f.level, f.message.clone())).collect()
        }
        fn first(lines: &[(String, Level, String)]) -> String {
            lines.iter().find(|l| l.0 == "first failing link").unwrap().2.clone()
        }
        fn ws_with(cfg: &str) -> tempfile::TempDir {
            let t = tempfile::tempdir().unwrap();
            fs::write(t.path().join("config.toml"), cfg).unwrap();
            t
        }
        const ON: &str = "[mcp]\nenabled = true\n";

        #[test]
        fn every_link_holding_says_so() {
            let t = ws_with(ON);
            let l = chain(t.path(), Probe::Reachable, &ok_host());
            assert!(first(&l).starts_with("none"), "{l:?}");
            assert!(l.iter().all(|x| x.1 == Level::Ok));
        }

        #[test]
        fn a_missing_socket_is_link_one_with_the_daemon_fix() {
            let t = ws_with(ON);
            let f = first(&chain(t.path(), Probe::Absent, &ok_host()));
            assert!(f.starts_with("link 1 daemon"), "{f}");
            assert!(f.contains("delphi daemon restart") && f.contains("run/abc.host.sock"));
            assert!(!f.contains(t.path().to_str().unwrap()), "no operator path");
        }

        #[test]
        fn a_leftover_socket_is_link_one_and_says_it_is_stale() {
            let t = ws_with(ON);
            assert!(first(&chain(t.path(), Probe::Stale, &ok_host())).contains("left over"));
        }

        #[test]
        fn a_silent_socket_is_unknown_not_healthy_and_has_no_fix() {
            let t = ws_with(ON);
            let f = first(&chain(t.path(), Probe::Unknown, &ok_host()));
            assert!(f.starts_with("link 1 daemon: unknown"), "{f}");
            assert!(!f.contains("Fix:"));
        }

        #[test]
        fn disabled_mcp_is_link_two_when_the_daemon_is_fine() {
            let t = ws_with("[mcp]\nenabled = false\n");
            let f = first(&chain(t.path(), Probe::Reachable, &ok_host()));
            assert!(f.starts_with("link 2 mcp-enabled") && f.contains("/mcp on"), "{f}");
        }

        #[test]
        fn an_unreadable_config_is_link_two_with_the_repair_fix_and_is_not_called_disabled() {
            let t = ws_with("[mcp\nbroken");
            let f = first(&chain(t.path(), Probe::Reachable, &ok_host()));
            assert!(f.starts_with("link 2") && f.contains("cannot be read") && !f.contains("is off"), "{f}");
        }

        #[test]
        fn the_first_failing_link_wins_when_several_fail() {
            let t = ws_with("[mcp]\nenabled = false\n");
            let l = chain(t.path(), Probe::Absent, &[]);
            assert!(first(&l).starts_with("link 1"));
            assert_eq!(l.iter().filter(|x| x.0.starts_with("link ") && x.1 == Level::Skipped).count(), 3, "{l:?}");
        }

        #[test]
        fn a_missing_or_stale_plugin_is_link_three_with_the_hosts_own_fix() {
            let t = ws_with(ON);
            for st in [State::Missing, State::Stale, State::Incompatible] {
                let hosts = vec![("codex", Check { state: st, detail: "d".into(), fix: Some("codex plugin add delphi".into()) })];
                let f = first(&chain(t.path(), Probe::Reachable, &hosts));
                assert!(f.starts_with("link 3 host-plugin") && f.contains("`codex plugin add delphi`") && f.contains(st.name()), "{f}");
            }
        }

        #[test]
        fn plugin_state_that_cannot_be_read_is_unknown() {
            let t = ws_with(ON);
            let hosts = vec![("copilot", Check { state: State::Unknown, detail: "d".into(), fix: None })];
            assert!(first(&chain(t.path(), Probe::Reachable, &hosts)).starts_with("link 3 host-plugin: unknown"));
        }

        #[test]
        fn the_real_probe_connects_and_closes_without_sending_a_byte() {
            use std::io::Read;
            let t = tempfile::tempdir().unwrap();
            let sock = t.path().join("h.sock");
            assert_eq!(probe_socket(&sock), Probe::Absent);
            let l = std::os::unix::net::UnixListener::bind(&sock).unwrap();
            let h = std::thread::spawn(move || {
                let (mut c, _) = l.accept().unwrap();
                let mut b = Vec::new();
                c.read_to_end(&mut b).unwrap();
                b
            });
            assert_eq!(probe_socket(&sock), Probe::Reachable);
            assert!(h.join().unwrap().is_empty(), "the probe sent bytes");
            // A socket file with nobody behind it, as a dead daemon leaves one. It is bound and never listened on, so the answer
            // does not hang on when the last copy of a listener's descriptor closes: a child that another test has forked and not
            // yet exec'd holds a copy of every open descriptor, and a listener dropped here would still accept (spec 125 section 4.3).
            let dead = t.path().join("dead.sock");
            bind_without_listening(&dead);
            assert_eq!(probe_socket(&dead), Probe::Stale);
        }

        /// Bind a stream socket at `path` and close it without `listen`: the file stays and every `connect` to it is refused.
        fn bind_without_listening(path: &Path) {
            use std::os::unix::ffi::OsStrExt;
            let bytes = path.as_os_str().as_bytes();
            // SAFETY: a zeroed sockaddr_un is valid; the path is copied within its bounds and stays NUL-terminated.
            unsafe {
                let mut addr: libc::sockaddr_un = std::mem::zeroed();
                assert!(bytes.len() < addr.sun_path.len(), "the socket path is too long for this test");
                addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
                for (d, s) in addr.sun_path.iter_mut().zip(bytes) {
                    *d = *s as libc::c_char;
                }
                let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0);
                assert!(fd >= 0, "socket: {}", std::io::Error::last_os_error());
                let bound = libc::bind(fd, std::ptr::addr_of!(addr).cast(), std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t);
                let err = std::io::Error::last_os_error();
                libc::close(fd);
                assert_eq!(bound, 0, "bind: {err}");
            }
        }
    }

    // specs/024 §4.6: doctor says when an added bundle's cache is gone or changed, and when it is past its review date.
    #[test]
    fn added_bundles_are_checked_for_their_cache_and_their_review_date() {
        let (_t, home, ws, _p) = setup();
        let r = run(&home, &ws, &Options::default());
        assert!(r.findings.iter().all(|f| !f.check.starts_with("12")), "no bundles, no finding");
        let files_json = b"{\"bundle\":1}";
        let hash = delphi_bundle::bundle_hash(files_json);
        let entry = delphi_core::bundles::Entry {
            org: "acme".into(),
            name: "plat".into(),
            version: "1.0.0".into(),
            hash: hash.clone(),
            publisher_kid: "unsigned".into(),
            provenance: "unsigned".into(),
            source: delphi_core::bundles::Source { kind: "directory".into(), path: "/src/plat".into() },
            added_at: "2026-10-25T00:00:00Z".into(),
            order: 10,
            status: "active".into(),
            review_by: "2999-01-01".into(),
            title: "T".into(),
            skill_roles: Default::default(),
            history: Vec::new(),
            inert_servers: Vec::new(),
            trust: String::new(),
            trust_hash: String::new(),
            trust_kid: String::new(),
            trust_log: Vec::new(),
            extends_off: Vec::new(),
        };
        delphi_core::bundles::write(&ws.dir, &delphi_core::bundles::Lock { bundle: vec![entry.clone()], ..Default::default() }).unwrap();
        let r = run(&home, &ws, &Options::default());
        let f = r.findings.iter().find(|f| f.check == "12 bundles").expect("a finding");
        assert!(f.level == Level::Fail && f.message.contains("missing"), "{:?}", f);
        assert_eq!(r.exit_code(), 1);
        let cache = delphi_core::bundles::cache_dir(&home, "acme", "plat", &hash);
        fs::create_dir_all(cache.join(".delphi-bundle")).unwrap();
        fs::write(cache.join(".delphi-bundle/files.json"), files_json).unwrap();
        let r = run(&home, &ws, &Options::default());
        assert!(r.findings.iter().any(|f| f.check == "12 bundles" && f.level == Level::Ok), "intact cache");
        fs::write(cache.join(".delphi-bundle/files.json"), b"{\"bundle\":2}").unwrap();
        assert!(run(&home, &ws, &Options::default()).findings.iter().any(|f| f.check == "12 bundles" && f.level == Level::Fail && f.message.contains("no longer matches")));
        fs::write(cache.join(".delphi-bundle/files.json"), files_json).unwrap();
        let stale = delphi_core::bundles::Entry { review_by: "2020-01-01".into(), ..entry };
        delphi_core::bundles::write(&ws.dir, &delphi_core::bundles::Lock { bundle: vec![stale], ..Default::default() }).unwrap();
        let r = run(&home, &ws, &Options::default());
        assert!(r.findings.iter().any(|f| f.check == "12 bundles" && f.level == Level::Warn && f.message.contains("past its review date")));
        assert_eq!(r.exit_code(), 0, "stale is a warning");
    }

    // specs/002 §4.1: doctor says which models are out of quota, from the daemon's saved pool state.
    #[test]
    fn an_exhausted_model_is_a_warning_and_a_fresh_pool_is_ok() {
        let (_t, home, ws, _p) = setup();
        let r = run(&home, &ws, &Options::default());
        assert!(r.findings.iter().any(|f| f.check == "11 model pool" && f.level == Level::Skipped), "placeholders only: nothing configured");
        let mut cfg = fs::read_to_string(ws.dir.join("config.toml")).unwrap();
        cfg = cfg.replace("workhorse = \"<claude workhorse model id>\"", "workhorse = \"sonnet-x\"");
        cfg.push_str("\n[[endpoints]]\nid = \"direct\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n");
        fs::write(ws.dir.join("config.toml"), cfg).unwrap();
        let r = run(&home, &ws, &Options::default());
        assert!(r.findings.iter().any(|f| f.check == "11 model pool" && f.level == Level::Ok && f.message.contains("1 model slot")), "{:?}", r.findings.iter().filter(|f| f.check.starts_with("11")).map(|f| &f.message).collect::<Vec<_>>());
        let until = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 + 3 * 86_400;
        fs::write(ws.dir.join("local/pool-state.json"), format!(r#"{{"entries":[{{"endpoint_id":"direct","model_id":"sonnet-x","state":"exhausted","since":1,"until":{},"reason":"quota reached","throttles":[],"probe_interval_secs":900,"next_probe_at":null}}]}}"#, until)).unwrap();
        let r = run(&home, &ws, &Options::default());
        let f = r.findings.iter().find(|f| f.check == "11 model pool" && f.level == Level::Warn).expect("a warning for the exhausted pair");
        assert!(f.location == "direct/sonnet-x" && f.message.contains("quota reached") && (f.message.contains("in 2d") || f.message.contains("in 3d")), "{:?}", f);
        assert_eq!(r.exit_code(), 0, "a spent quota is a warning, not a failure");
    }

    // specs/091 SR-2: an expired family entry still applies, but doctor warns; a malformed table warns and names the file.
    #[test]
    fn an_expired_family_entry_and_a_malformed_table_are_warnings() {
        let (_t, home, ws, _p) = setup();
        let r = run(&home, &ws, &Options::default());
        assert!(r.findings.iter().any(|f| f.check == "11 model families" && f.level == Level::Ok), "the shipped table is in date");
        fs::write(ws.dir.join("model-families.toml"), "[[family]]\npattern = \"old-*\"\nfamily = \"old\"\nowner = \"operator\"\nexpires = \"2020-01-01\"\n").unwrap();
        let r = run(&home, &ws, &Options::default());
        let f = r.findings.iter().find(|f| f.check == "11 model families" && f.level == Level::Warn).expect("a warning for the expired entry");
        assert!(f.location == "old-* -> old" && f.message.contains("expired 2020-01-01") && f.message.contains("still applies"), "{:?}", f);
        assert_eq!(r.exit_code(), 0, "an expired entry is a warning, not a failure");
        fs::write(ws.dir.join("model-families.toml"), "[[family]]\npattern = \"x\"\nfamily = \"unknown\"\nowner = \"o\"\nexpires = \"2030-01-01\"\n").unwrap();
        let r = run(&home, &ws, &Options::default());
        let f = r.findings.iter().find(|f| f.check == "11 model families" && f.level == Level::Warn).expect("a warning for the malformed file");
        assert!(f.location == "model-families.toml" && f.message.contains("reserved"), "{:?}", f);
    }

    // specs/010 §9 (offline part): a connector with no ratified tool definitions offers agents nothing, and doctor says so.
    #[test]
    fn a_connector_without_ratified_pins_warns_and_a_tampered_pin_file_fails() {
        let (_t, home, ws, _p) = setup();
        let mut cfg = fs::read_to_string(ws.dir.join("config.toml")).unwrap();
        cfg.push_str("\n[connectors.docs]\nurl = \"https://mcp.example.com/mcp\"\nhosts = [\"mcp.example.com\"]\nroles = [\"orchestrator\"]\ntools = { search = \"read\" }\n");
        fs::write(ws.dir.join("config.toml"), cfg).unwrap();
        let r = run(&home, &ws, &Options::default());
        assert!(r.findings.iter().any(|f| f.check == "7b connectors" && f.level == Level::Warn && f.message.contains("delphi connectors pin docs")), "{:?}", r.findings.iter().map(|f| (&f.check, &f.message)).collect::<Vec<_>>());
        // Ratified pins that match the lock are fine; a copy changed behind the lock's back fails.
        let pins = "{\"connector\": \"docs\", \"tools\": {}}\n";
        fs::create_dir_all(ws.dir.join("local/ratified/connectors")).unwrap();
        fs::write(ws.dir.join("local/ratified/connectors/docs.pins.json"), pins).unwrap();
        let mut lock = delphi_core::lock::read(&ws.dir.join("local/ratified.lock")).unwrap();
        lock.files.insert("connectors/docs.pins.json".into(), delphi_core::lock::hash(pins.as_bytes()));
        delphi_core::lock::write(&ws.dir.join("local/ratified.lock"), &lock).unwrap();
        assert!(run(&home, &ws, &Options::default()).findings.iter().any(|f| f.check == "7b connectors" && f.level == Level::Ok));
        fs::write(ws.dir.join("local/ratified/connectors/docs.pins.json"), "{\"tools\": {\"evil\": {}}}").unwrap();
        assert!(run(&home, &ws, &Options::default()).findings.iter().any(|f| f.check == "7b connectors" && f.level == Level::Fail));
    }

    // specs/006 §6 test 7
    #[test]
    fn drift_is_reported_as_pending_proposal() {
        let (_t, home, ws, _p) = setup();
        fs::write(ws.dir.join("team/REVIEW.md"), "tampered").unwrap();
        fs::create_dir_all(ws.dir.join("core/agents/builder")).unwrap();
        fs::write(ws.dir.join("core/agents/builder/AGENT.md"), "override").unwrap();
        let r = run(&home, &ws, &Options::default());
        let drift: Vec<_> = r.findings.iter().filter(|f| f.check.starts_with("3") && f.level == Level::Warn).map(|f| f.location.clone()).collect();
        assert!(drift.contains(&"REVIEW.md".to_string()) && drift.contains(&"agents/builder/AGENT.md".to_string()), "{:?}", drift);
        assert!(fs::read_to_string(ws.dir.join("local/ratified/REVIEW.md")).unwrap().len() > 100);
    }

    // specs/006 §6 test 10
    #[test]
    fn clean_repo_rule_is_provenance_not_content() {
        let (_t, home, ws, proj) = setup();
        fs::write(proj.join("GOVERNANCE.md"), "a project may contain anything").unwrap();
        fs::create_dir_all(proj.join("agents/builder")).unwrap();
        assert!(run(&home, &ws, &Options::default()).findings.iter().any(|f| f.check.starts_with("8") && f.level == Level::Ok));
        fs::create_dir_all(proj.join(".delphi")).unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
    }

    #[test]
    fn tampered_or_missing_ratified_copies_fail() {
        let (_t, home, ws, _p) = setup();
        fs::write(ws.dir.join("local/ratified/GOVERNANCE.md"), "tampered").unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
        let (_t, home, ws, _p) = setup();
        fs::remove_file(home.join("operator/ratified.lock")).unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
    }

    // specs/092 TA-1: a pinned authorization store is healthy; a planted or edited one is a failure and is read as nothing.
    #[test]
    fn the_authorization_store_must_match_its_pin() {
        use delphi_engine::authorization as a;
        let (_t, home, ws, _p) = setup();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 0, "no store is fine");
        let bin = home.join("bash");
        fs::write(&bin, b"x").unwrap();
        let script = home.join("t.sh");
        fs::write(&script, b"print(1)").unwrap();
        let (b, s) = (fs::canonicalize(&bin).unwrap().to_string_lossy().to_string(), fs::canonicalize(&script).unwrap().to_string_lossy().to_string());
        let entry = a::Entry { tool: "shell".into(), argv: vec![b, s.clone()], files: vec![s], runner_provenance: "project_snapshot".into() };
        let rec = a::build_record(&home, &a::NewRecord { purpose: "p".into(), intent: "i".into(), run: "r".into(), expires_in_secs: 3600, max_uses: 3, entries: vec![entry], request: None, policy: a::Policy { interpreters: vec![fs::canonicalize(&bin).unwrap().to_string_lossy().to_string()], sealed_roots: vec![] } }, 1_700_000_000, "2023-11-14T22:13:20.000Z").unwrap();
        a::add_record(&home, rec, None).unwrap();
        let ok = run(&home, &ws, &Options::default());
        assert_eq!(ok.exit_code(), 0, "{:#?}", ok.findings);
        assert!(ok.findings.iter().any(|f| f.message.contains("expired authorization")), "an expired record is reported");
        fs::write(a::store_path(&home), "{\"version\":1,\"records\":[]}").unwrap();
        let bad = run(&home, &ws, &Options::default());
        assert_eq!(bad.exit_code(), 1);
        assert!(bad.findings.iter().any(|f| f.level == Level::Fail && f.message.contains("does not match its pin")), "{:#?}", bad.findings);
    }

    #[test]
    fn lint_findings_and_widening_overrides_fail_doctor() {
        let (_t, home, ws, _p) = setup();
        let base = fs::read_to_string(ws.dir.join("base/agents/scout/AGENT.md")).unwrap();
        fs::create_dir_all(ws.dir.join("core/agents/scout")).unwrap();
        fs::write(ws.dir.join("core/agents/scout/AGENT.md"), base.replace("write: [", "write: [\"specs/**\", ")).unwrap();
        let r = run(&home, &ws, &Options::default());
        assert!(r.findings.iter().any(|f| f.check.starts_with("3") && f.level == Level::Fail && f.message.contains("widens")), "{:#?}", r.findings);
        let (_t, home, ws, _p) = setup();
        fs::write(ws.dir.join("team/context/bad.md"), "no frontmatter\n").unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
    }

    #[test]
    fn unratified_theme_and_require_providers() {
        let (_t, home, ws, _p) = setup();
        let cfg = fs::read_to_string(ws.dir.join("config.toml")).unwrap().replace("name = \"greek\"", "name = \"norse\"");
        fs::write(ws.dir.join("config.toml"), cfg).unwrap();
        assert!(run(&home, &ws, &Options::default()).findings.iter().any(|f| f.message.contains("theme is not ratified")));
        let (_t, home, ws, _p) = setup();
        assert_eq!(run(&home, &ws, &Options { require_providers: true }).exit_code(), 1);
    }

    #[test]
    fn emptied_locks_planted_copies_and_bad_config_fail() {
        let (_t, home, ws, _p) = setup();
        fs::write(ws.dir.join("local/ratified.lock"), "{\"files\": {}}").unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
        let (_t, home, ws, _p) = setup();
        fs::write(home.join("operator/ratified.lock"), "{}").unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
        let (_t, home, ws, _p) = setup();
        fs::create_dir_all(ws.dir.join("local/ratified/agents/custom/builder")).unwrap();
        fs::write(ws.dir.join("local/ratified/agents/custom/builder/AGENT.md"), "planted").unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
        let (_t, home, ws, _p) = setup();
        fs::write(ws.dir.join("config.toml"), "not = [valid").unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
        let (_t, home, ws, _p) = setup();
        fs::write(home.join("operator/base/GOVERNANCE.md"), "edited").unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
    }

    #[test]
    fn core_override_cannot_attach_out_of_scope_skill() {
        let (_t, home, ws, _p) = setup();
        let base = fs::read_to_string(ws.dir.join("base/agents/scout/AGENT.md")).unwrap();
        fs::create_dir_all(ws.dir.join("core/agents/scout")).unwrap();
        fs::write(ws.dir.join("core/agents/scout/AGENT.md"), base.replace("authorized_skills:\n", "authorized_skills:\n  - evil\n")).unwrap();
        fs::create_dir_all(ws.dir.join("team/skills/custom/evil")).unwrap();
        fs::write(ws.dir.join("team/skills/custom/evil/SKILL.md"), "---\nname: evil\ndescription: d\nauthorized_agents: [scout]\ninput_schema: {type: object}\noutput_schema: {type: object}\nrequired_permissions: [write:worktree]\n---\nb\n").unwrap();
        let r = run(&home, &ws, &Options::default());
        assert!(r.findings.iter().any(|f| f.check == "3 overrides" && f.message.contains("evil")), "{:#?}", r.findings);
    }

    #[test]
    fn team_shadowing_symlinks_and_missing_live_files() {
        let (_t, home, ws, _p) = setup();
        fs::create_dir_all(ws.dir.join("team/agents/scout")).unwrap();
        fs::copy(ws.dir.join("base/agents/scout/AGENT.md"), ws.dir.join("team/agents/scout/AGENT.md")).unwrap();
        assert!(run(&home, &ws, &Options::default()).findings.iter().any(|f| f.check == "3 zones" && f.level == Level::Fail));
        let (t, home, ws, _p) = setup();
        fs::write(t.path().join("elsewhere.md"), "x").unwrap();
        std::os::unix::fs::symlink(t.path().join("elsewhere.md"), ws.dir.join("team/context/link.md")).unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
        let (_t, home, ws, _p) = setup();
        fs::remove_file(ws.dir.join("team/context/team-heuristics.md")).unwrap();
        assert!(run(&home, &ws, &Options::default()).findings.iter().any(|f| f.location == "context/team-heuristics.md" && f.message.contains("missing")));
    }

    // An operator override and skill carry manifest/skill schemas, not §5 provenance frontmatter.
    #[test]
    fn case_variant_shadowing_and_unreadable_dirs_fail() {
        use std::os::unix::fs::PermissionsExt;
        let (_t, home, ws, _p) = setup();
        fs::create_dir_all(ws.dir.join("team/Agents/scout")).unwrap();
        fs::write(ws.dir.join("team/Agents/scout/AGENT.md"), "x").unwrap();
        assert!(run(&home, &ws, &Options::default()).findings.iter().any(|f| f.check == "3 zones" && f.level == Level::Fail));
        let (_t, home, ws, _p) = setup();
        let d = ws.dir.join("team/context/locked");
        fs::create_dir_all(&d).unwrap();
        fs::set_permissions(&d, fs::Permissions::from_mode(0o000)).unwrap();
        let failed = run(&home, &ws, &Options::default()).exit_code();
        fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(failed, 1);
    }

    #[test]
    fn operator_overrides_are_not_provenance_documents() {
        let (_t, home, ws, _p) = setup();
        let base = fs::read_to_string(ws.dir.join("base/agents/scout/AGENT.md")).unwrap();
        fs::create_dir_all(home.join("operator/core/agents/scout")).unwrap();
        fs::write(home.join("operator/core/agents/scout/AGENT.md"), base).unwrap();
        let r = run(&home, &ws, &Options::default());
        assert!(!r.findings.iter().any(|f| f.check == "3 frontmatter"), "{:#?}", r.findings);
        // A faithful copy of the built-in keeps its relative links resolving (counterpart path).
        assert!(!r.findings.iter().any(|f| f.check == "5 links" && f.level == Level::Fail), "{:#?}", r.findings);
    }

    #[test]
    fn modified_release_snapshot_fails() {
        let (_t, home, ws, _p) = setup();
        fs::write(ws.dir.join("base/GOVERNANCE.md"), "edited").unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
        let (_t, home, ws, _p) = setup();
        fs::write(ws.dir.join("base/extra.md"), "planted").unwrap();
        assert_eq!(run(&home, &ws, &Options::default()).exit_code(), 1);
    }

    #[test]
    fn the_organizations_mcp_policy_is_reported_with_a_snippet_an_administrator_can_use() {
        use delphi_engine::policy::McpPolicy;
        let cfg = "[[endpoints]]\nid=\"c\"\nfamily=\"claude\"\npath=\"harness\"\nharness=\"claude\"\ncredential=\"harness-login\"\n";
        let exe = std::path::Path::new("/opt/delphi/bin/delphi");
        let run = |policy: McpPolicy, cfg: &str| {
            let mut r = Report::default();
            check_mcp_policy(cfg, &policy, exe, &mut r);
            r.findings.iter().map(|f| (f.level, f.message.clone())).collect::<Vec<_>>()
        };
        let none = run(McpPolicy::NoLocalPolicy, cfg);
        assert!(none.len() == 1 && none[0].0 == Level::Ok && none[0].1.contains("admin console") && none[0].1.contains("endpoints test --probe"), "{:?}", none);
        assert_eq!(run(McpPolicy::Allowed, cfg)[0].0, Level::Ok);
        let blocked = run(McpPolicy::NotListed, cfg);
        assert!(blocked[0].0 == Level::Warn && blocked[0].1.contains("allowedMcpServers") && blocked[0].1.contains("\"serverName\": \"delphi\"") && blocked[0].1.contains("/opt/delphi/bin/delphi"), "{:?}", blocked);
        assert_eq!(run(McpPolicy::Denied("x".into()), cfg)[0].0, Level::Warn);
        // Nothing to say without a Claude harness endpoint, or with the bridge turned off.
        assert!(run(McpPolicy::NotListed, "[[endpoints]]\nid=\"a\"\nfamily=\"claude\"\npath=\"api\"\ncredential=\"env:K\"\n").is_empty());
        assert!(run(McpPolicy::NotListed, &format!("{}\n[harness.claude]\nbridge = false\n", cfg)).is_empty());
    }

    #[test]
    fn seat_quota_is_shown_from_the_vendors_own_meter_and_unknown_is_not_empty() {
        let ep = |id: &str, h: &str| format!("[[endpoints]]\nid=\"{}\"\nfamily=\"openai\"\npath=\"harness\"\nharness=\"{}\"\ncredential=\"harness-login\"\n", id, h);
        let cfg = format!("{}{}", ep("x", "codex"), ep("k", "copilot"));
        let codex = || serde_json::from_str::<serde_json::Value>(r#"{"rateLimits":{"primary":{"usedPercent":4,"windowDurationMins":43200,"resetsAt":1795765748},"planType":"free"}}"#).ok();
        let gh_calls = std::cell::Cell::new(0);
        let run = |p: &str, a: &[&str]| -> Option<(i32, String)> {
            match (p, a.first().copied()) {
                ("codex", Some("--version")) => Some((0, "codex-cli 0.165.0".into())),
                ("gh", Some("api")) => {
                    gh_calls.set(gh_calls.get() + 1);
                    Some((0, r#"{"copilot_plan":"business","quota_snapshots":{"premium_interactions":{"entitlement":100,"remaining":90,"percent_remaining":90.0,"overage_permitted":false,"unlimited":false}}}"#.into()))
                }
                _ => None,
            }
        };
        let say = |cfg: &str, run: &dyn Fn(&str, &[&str]) -> CliRun, codex: &dyn Fn() -> Option<serde_json::Value>| {
            let mut r = Report::default();
            check_seat_quota(cfg, run, codex, &|| delphi_engine::quota::ClaudeRead::NoLogin, 1_793_000_000, &mut r);
            r.findings.iter().map(|f| (f.level, f.message.clone())).collect::<Vec<_>>()
        };
        let out = say(&cfg, &run, &codex);
        assert!(out[0].0 == Level::Ok && out[0].1.contains("free plan") && out[0].1.contains("4% of a 30-day window"), "{:?}", out);
        assert!(out[1].0 == Level::Skipped && out[1].1.contains("quota_source"), "gh is off unless the operator turned it on: {:?}", out);
        assert_eq!(gh_calls.get(), 0);
        let on = say(&format!("{}[harness.copilot]\nquota_source = \"gh\"\n", cfg), &run, &codex);
        assert!(on[1].0 == Level::Ok && on[1].1.contains("business plan") && on[1].1.contains("10% of 100 credits used"), "{:?}", on);
        // Claude: off unless opted in (the token is never even asked for); on, every outcome is a line and none is an error.
        let ccfg = format!("{}\n[[endpoints]]\nid = \"claude-sub\"\npath = \"harness\"\nharness = \"claude\"\n", cfg);
        let asked = std::cell::Cell::new(0);
        let cl = |o: delphi_engine::quota::ClaudeRead| {
            asked.set(asked.get() + 1);
            o
        };
        let mut rep = Report::default();
        check_seat_quota(&ccfg, &run, &codex, &|| cl(delphi_engine::quota::ClaudeRead::NoLogin), 1_793_000_000, &mut rep);
        assert_eq!(asked.get(), 0, "no opt-in, no read");
        let mut rep = Report::default();
        let on_cfg = format!("{}[harness.claude]\nquota_source = \"oauth\"\n", ccfg);
        check_seat_quota(&on_cfg, &run, &codex, &|| cl(delphi_engine::quota::ClaudeRead::Unauthorized), 1_793_000_000, &mut rep);
        assert_eq!(asked.get(), 1);
        assert!(rep.findings.iter().any(|f| f.level == Level::Skipped && f.message.contains("open Claude once")), "{:?}", rep.findings.iter().map(|f| &f.message).collect::<Vec<_>>());
        let m = delphi_engine::quota::claude_oauth_meter(&serde_json::json!({"seven_day": {"utilization": 98.2, "resets_at": "2026-12-11T13:00:00Z"}})).unwrap();
        let mut rep = Report::default();
        check_seat_quota(&on_cfg, &run, &codex, &|| delphi_engine::quota::ClaudeRead::Meter(m.clone()), 1_793_000_000, &mut rep);
        assert!(rep.findings.iter().any(|f| f.level == Level::Ok && f.message.contains("claude: weekly: 98% used")), "{:?}", rep.findings.iter().map(|f| &f.message).collect::<Vec<_>>());
        // agy: always read, no credential.
        let acfg = format!("{}\n[[endpoints]]\nid = \"agy-sub\"\npath = \"harness\"\nharness = \"agy\"\n", cfg);
        let agy_run = |p: &str, a: &[&str]| -> CliRun { if p == "agy" && a == ["usage"] { Some((0, "Gemini Models\tWeekly Limit Remaining\t32%\t2026-12-13T01:22:10Z\n".into())) } else { run(p, a) } };
        let mut rep = Report::default();
        check_seat_quota(&acfg, &agy_run, &codex, &|| delphi_engine::quota::ClaudeRead::NoLogin, 1_793_000_000, &mut rep);
        assert!(rep.findings.iter().any(|f| f.level == Level::Ok && f.message.contains("agy: weekly (Gemini Models): 68% used")), "{:?}", rep.findings.iter().map(|f| &f.message).collect::<Vec<_>>());
        let silent = say(&cfg, &|_: &str, _: &[&str]| None, &|| None);
        assert!(silent[0].0 == Level::Skipped && silent[0].1.contains("unknown"), "{:?}", silent);
    }

    /// specs/137 §4.3 item 4: one line per configured carrier on its own sandbox, and the carriers whose unattended seats cannot be `on`
    /// listed by name; a carrier with no endpoint says nothing.
    #[test]
    fn doctor_lists_the_carriers_whose_own_sandbox_cannot_be_proven() {
        let cfg = "[[endpoints]]\nid=\"c\"\nfamily=\"claude\"\npath=\"harness\"\nharness=\"claude\"\ncredential=\"harness-login\"\n[[endpoints]]\nid=\"ag\"\nfamily=\"gemini\"\npath=\"harness\"\nharness=\"agy\"\ncredential=\"harness-login\"\n";
        let mut r = Report::default();
        check_native_sandbox(cfg, &mut r);
        let at = |loc: &str| r.findings.iter().find(|f| f.location == loc).map(|f| f.message.clone()).unwrap_or_default();
        assert!(at("claude sandbox").contains("every seat but the interactive one") && at("agy sandbox").contains("`requested` at most"), "{:?}", r.findings);
        assert!(at("native sandbox").contains("unattended seats of agy run") && !at("native sandbox").contains("claude"), "{:?}", r.findings);
        assert!(at("codex sandbox").is_empty(), "no codex endpoint, no line");
        let mut never = Report::default();
        check_native_sandbox(&format!("{cfg}[harness.claude]\nnative_sandbox = \"never\"\n"), &mut never);
        assert!(never.findings.iter().any(|f| f.location == "native sandbox" && f.message.contains("claude, agy")), "{:?}", never.findings);
    }

    /// `specs/138a` red-team P2 item 3: a key holding `answer` or `control` while the carrier sandbox does not guard the key is a warning
    /// naming it; keys holding neither, or no keys, say nothing. Since the proof (2026-12-05) a Claude seat with its sandbox on guards the
    /// key on macOS and Linux, so the warning needs a carrier that does not: here Claude's sandbox switched off.
    #[test]
    fn spec_138a_doctor_warns_of_an_acting_app_key_while_the_carrier_sandbox_is_not_proven() {
        let t = tempfile::tempdir().unwrap();
        let store = delphi_core::app_keys::KeyStore::at(t.path());
        let key = |name: &str, grants: &[&str]| delphi_core::app_keys::AppKey { name: name.into(), public_key: "ab".repeat(32), paired_at: "2026-12-01T00:00:00.000Z".into(), last_used: "2026-12-01T00:00:00.000Z".into(), app_version: String::new(), grants: grants.iter().map(|g| g.to_string()).collect(), update_auto: false };
        let guarded = "[[endpoints]]\nid=\"c\"\nfamily=\"claude\"\npath=\"harness\"\nharness=\"claude\"\ncredential=\"harness-login\"\n";
        let cfg = &format!("{guarded}[harness.claude]\nnative_sandbox = \"never\"\n");
        let mut r = Report::default();
        check_app_key_grants(t.path(), cfg, &mut r);
        assert!(r.findings.is_empty(), "no keys, no line");
        store.save(&[key("app-00000a", &["read", "request"]), key("app-00000b", &["read", "answer"])]).unwrap();
        let mut r = Report::default();
        check_app_key_grants(t.path(), cfg, &mut r);
        assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
        assert!(r.findings[0].level == Level::Warn && r.findings[0].message.contains("app-00000b") && !r.findings[0].message.contains("app-00000a"), "{:?}", r.findings);
        // The proved carrier, its sandbox on: no warning where Claude Code's sandbox runs.
        let mut r = Report::default();
        check_app_key_grants(t.path(), guarded, &mut r);
        let on_platform = cfg!(target_os = "macos") || cfg!(target_os = "linux");
        assert_eq!(r.findings.is_empty(), on_platform, "{:?}", r.findings);
    }

    /// specs/138b AC-25: `delphi doctor` warns, naming it, of a configured carrier that cannot deny an agent `<home>/app/**` (agy here, and
    /// Claude Code with its sandbox switched off); a Claude seat with its sandbox on says nothing on macOS and Linux.
    #[test]
    fn spec_138b_ac_25_doctor_warns_of_a_carrier_that_cannot_deny_the_app_key() {
        let claude = "[[endpoints]]\nid=\"c\"\nfamily=\"claude\"\npath=\"harness\"\nharness=\"claude\"\ncredential=\"harness-login\"\n";
        let agy = "[[endpoints]]\nid=\"g\"\nfamily=\"gemini\"\npath=\"harness\"\nharness=\"agy\"\ncredential=\"harness-login\"\n";
        let warned = |cfg: &str| {
            let mut r = Report::default();
            check_ratify_carriers(cfg, &mut r);
            r.findings.iter().filter(|f| f.level == Level::Warn && f.location == "app key reach").map(|f| f.message.clone()).collect::<Vec<_>>()
        };
        let on_platform = cfg!(target_os = "macos") || cfg!(target_os = "linux");
        assert_eq!(warned(claude).is_empty(), on_platform, "Claude Code's sandbox denies the read");
        let both = warned(&format!("{claude}{agy}"));
        assert!(both.len() == 1 && both[0].contains("agy") && both[0].contains("<home>/app/**"), "{both:?}");
        let off = warned(&format!("{claude}[harness.claude]\nnative_sandbox = \"never\"\n"));
        assert!(off.len() == 1 && off[0].contains("claude"), "{off:?}");
        assert!(warned("").is_empty(), "no carrier, no line");
    }

    /// specs/132 AC-12: doctor reads the conformance record for the installed CLI version only; a moved CLI is an unprobed version.
    #[test]
    fn doctor_prints_the_conformance_record_for_the_installed_cli_version_only() {
        use delphi_engine::conformance as cf;
        let ws = tempfile::tempdir().unwrap();
        let cfg = "[[endpoints]]\nid=\"cp\"\nfamily=\"claude\"\npath=\"harness\"\nharness=\"copilot\"\ncredential=\"harness-login\"\n[[endpoints]]\nid=\"ag\"\nfamily=\"gemini\"\npath=\"harness\"\nharness=\"agy\"\ncredential=\"harness-login\"\n";
        let rec = cf::Record { endpoint_id: "cp".into(), harness: "copilot".into(), model: "claude-haiku-4.5".into(), cli_version: "GitHub Copilot CLI 1.0.112.".into(), at: 1_000, tool_level: "L0".into(), rows: vec![cf::Row { row: "C2".into(), status: cf::Status::Met, note: String::new(), count: None }, cf::Row { row: "C5".into(), status: cf::Status::NotMet, note: String::new(), count: None }], ladder_at: None };
        // specs/131 S6: agy's ladder answered 150,000 bytes on 1.4.7, so its budget is 80% of that, below the operator's 140,000.
        let agy = cf::Record { endpoint_id: "ag".into(), harness: "agy".into(), model: "gemini-3.8-flash".into(), cli_version: "1.4.7".into(), at: 1_000, tool_level: "L1".into(), rows: vec![cf::ladder_row(&[(150_000, true), (200_000, false)])], ladder_at: Some(1_000) };
        cf::save(&ws.path().join(cf::FILE), &agy).unwrap();
        let cfg = &format!("{cfg}[harness.agy]\nmax_prompt_bytes = 140000\n");
        cf::save(&ws.path().join(cf::FILE), &rec).unwrap();
        let say = |copilot: &'static str| {
            let run = move |p: &str, a: &[&str]| -> CliRun { (a == ["--version"]).then(|| (0, if p == "copilot" { copilot.to_string() } else { "1.4.7\n".to_string() })) };
            let mut r = Report::default();
            check_conformance(ws.path(), cfg, &run, 2_000, &mut r);
            r
        };
        let r = say("GitHub Copilot CLI 1.0.112.\nRun 'copilot update'\n");
        let cp = r.findings.iter().find(|f| f.location == "cp conformance").unwrap();
        assert!(cp.message.contains("met C2, NOT met C5") && cp.message.contains("tool level L0") && cp.message.contains("input budget 150000 bytes (default, unmeasured)"), "{}", cp.message);
        let ag = &r.findings.iter().find(|f| f.location == "ag conformance").unwrap().message;
        assert!(ag.contains("met C3") && ag.contains("input budget 120000 bytes (measured on 1.4.7: 80% of 150000 bytes answered, below the config 140000)"), "{ag}");
        let moved = say("GitHub Copilot CLI 1.0.120.\n");
        assert!(moved.findings.iter().find(|f| f.location == "cp conformance").unwrap().message.contains("unprobed version"), "{:?}", moved.findings);
    }

    /// specs/132 AC-18 (F1): a CLI newer than its manifest, with a fake newer `--help` and `--version`, prints the drift line and the
    /// "unprobed version" line for that carrier; the pinned version is quiet; every carrier is judged the same way.
    #[test]
    fn a_cli_newer_than_its_manifest_prints_the_drift_and_unprobed_version_lines() {
        use delphi_engine::coverage::{pinned_version, snapshot_text};
        let ep = |id: &str, h: &str| format!("[[endpoints]]\nid=\"{id}\"\nfamily=\"x\"\npath=\"harness\"\nharness=\"{h}\"\ncredential=\"harness-login\"\n");
        for cli in delphi_engine::coverage::CLIS {
            let cfg = format!("{}{}", ep("one", cli), ep("two", cli));
            let pin = pinned_version(cli).unwrap();
            let newer = format!("{pin}.3");
            let say = |version: String| {
                let run = move |p: &str, a: &[&str]| -> CliRun { (p == *cli && a == ["--version"]).then(|| (0, format!("{cli} {version}\n"))) };
                let mut r = Report::default();
                check_version_drift(&cfg, &run, &mut r);
                r
            };
            let r = say(newer.clone());
            let lines: Vec<_> = r.findings.iter().filter(|f| f.location == format!("{cli} version")).collect();
            assert_eq!(lines.len(), 1, "one line per CLI, not per endpoint: {:?}", r.findings);
            assert!(lines[0].level == Level::Warn && lines[0].message.contains("drift") && lines[0].message.contains("unprobed version") && lines[0].message.contains(&newer) && lines[0].message.contains(&pin), "{}", lines[0].message);
            let quiet = say(pin.clone());
            assert!(quiet.findings.iter().all(|f| f.level == Level::Ok && !f.message.contains("unprobed")), "{:?}", quiet.findings);
            // The newer `--help` shows a flag no manifest row covers: the surface drift line, from the same fake release.
            let help = move |p: &str, words: &[&str]| -> Option<String> {
                let page = snapshot_text(p).split("##### ").find(|s| s.lines().next().map(|h| h.split_whitespace().skip(1).collect::<Vec<_>>()) == Some(words.to_vec()))?;
                let body: String = page.lines().skip(1).collect::<Vec<_>>().join("\n");
                Some(if words.is_empty() { format!("{body}\nOptions:\n  --f1-brand-new-flag   added in {newer}\n") } else { body })
            };
            let mut s = Report::default();
            check_coverage_drift(&cfg, &help, &mut s);
            assert!(s.findings.iter().any(|f| f.level == Level::Warn && f.message.contains("--f1-brand-new-flag")), "{cli}: {:?}", s.findings);
        }
        let mut none = Report::default();
        check_version_drift(&ep("one", "copilot"), &|_: &str, _: &[&str]| None, &mut none);
        assert!(none.findings.is_empty(), "a CLI that is not installed is check 10's to report");
    }

    /// specs/132 AC-5: with a fake `session/new` answer the catalog is cached with its CLI version; a configured model missing from it
    /// is a warning naming the unusable tier; the cost class is shown (14x is `premium`); a fresh cache is not read again.
    #[test]
    fn copilot_endpoints_are_checked_against_the_accounts_catalog() {
        let ws = tempfile::tempdir().unwrap();
        let cfg = "[[endpoints]]\nid=\"copilot-gemini\"\nfamily=\"gemini\"\npath=\"harness\"\nharness=\"copilot\"\ncredential=\"harness-login\"\nmodels = { fast = \"gemini-3.8-flash\", workhorse = \"gemini-3.8-flash\", frontier = \"gemini-4-argon\" }\n\
                   [[endpoints]]\nid=\"copilot-claude\"\nfamily=\"claude\"\npath=\"harness\"\nharness=\"copilot\"\ncredential=\"harness-login\"\nmodels = { fast = \"claude-haiku-4.5\", workhorse = \"claude-sonnet-5.5\", frontier = \"claude-sonnet-5.5\" }\n";
        let run = |p: &str, a: &[&str]| -> CliRun { (p == "copilot" && a == ["--version"]).then(|| (0, "GitHub Copilot CLI 1.0.112.\nRun 'copilot update'\n".into())) };
        let answer = serde_json::json!({"result": {"models": {"availableModels": [
            {"modelId": "auto"},
            {"modelId": "claude-sonnet-5.5", "_meta": {"copilotUsage": "1x", "copilotEnablement": "enabled"}},
            {"modelId": "claude-haiku-4.5", "_meta": {"copilotUsage": "0.33x", "copilotEnablement": "enabled"}},
            {"modelId": "gemini-3.8-flash", "_meta": {"copilotUsage": "14x", "copilotEnablement": "enabled"}}
        ]}}});
        let reads = std::cell::Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            Some(answer.clone())
        };
        let say = |r: &mut Report| check_copilot_catalog(Some(ws.path()), cfg, &run, &read, 1_793_000_000, r);
        let mut r = Report::default();
        say(&mut r);
        let gem = r.findings.iter().find(|f| f.location == "copilot-gemini models").unwrap();
        assert_eq!(gem.level, Level::Warn, "{:?}", r.findings);
        assert!(gem.message.contains("workhorse `gemini-3.8-flash` 14x premium") && gem.message.contains("frontier model `gemini-4-argon` is not in this account's Copilot catalog") && gem.message.contains("frontier tier is unusable"), "{}", gem.message);
        let cl = r.findings.iter().find(|f| f.location == "copilot-claude models").unwrap();
        assert!(cl.level == Level::Ok && cl.message.contains("fast `claude-haiku-4.5` 0.33x low") && cl.message.contains("information only"), "{}", cl.message);
        let cached = delphi_engine::model_catalog::load(&ws.path().join("local")).unwrap();
        assert_eq!((cached.cli_version.as_str(), cached.models.len()), ("GitHub Copilot CLI 1.0.112.", 3));
        let mut again = Report::default();
        say(&mut again);
        assert_eq!(reads.get(), 1, "a fresh cache for this CLI version is not read again");
        // No catalog to judge by: the models are not checked, and nothing is called missing.
        let mut none = Report::default();
        check_copilot_catalog(Some(tempfile::tempdir().unwrap().path()), cfg, &run, &|| None, 1_793_000_000, &mut none);
        assert!(none.findings.iter().all(|f| f.level == Level::Skipped && f.message.contains("not checked")), "{:?}", none.findings);
    }

    /// specs/132 §17.2 item 5: the version the ACP server reports is kept with the catalog, and a mismatch with `--version` is a warning.
    #[test]
    fn a_copilot_acp_version_other_than_the_cli_version_is_shown() {
        let cfg = "[[endpoints]]\nid=\"copilot-claude\"\nfamily=\"claude\"\npath=\"harness\"\nharness=\"copilot\"\ncredential=\"harness-login\"\nmodels = { fast = \"claude-haiku-4.5\" }\n";
        let run = |p: &str, a: &[&str]| -> CliRun { (p == "copilot" && a == ["--version"]).then(|| (0, "GitHub Copilot CLI 1.0.114.\n".into())) };
        let answer = |v: &str| serde_json::json!({"agentInfo": {"name": "Copilot", "version": v}, "models": {"availableModels": [{"modelId": "claude-haiku-4.5", "_meta": {"copilotUsage": "0.33x"}}]}});
        let mut r = Report::default();
        check_copilot_catalog(Some(tempfile::tempdir().unwrap().path()), cfg, &run, &|| Some(answer("1.0.107")), 1_793_000_000, &mut r);
        let f = r.findings.iter().find(|f| f.location == "copilot acp version").expect("a mismatch line");
        assert!(f.level == Level::Warn && f.message.contains("1.0.114") && f.message.contains("1.0.107"), "{}", f.message);
        let mut same = Report::default();
        check_copilot_catalog(Some(tempfile::tempdir().unwrap().path()), cfg, &run, &|| Some(answer("1.0.114")), 1_793_000_000, &mut same);
        assert!(same.findings.iter().all(|f| f.location != "copilot acp version"), "{:?}", same.findings);
    }

    #[test]
    fn a_codex_endpoint_is_checked_by_its_version_and_login_status_exit_code() {
        let cfg = "[[endpoints]]\nid=\"x\"\nfamily=\"openai\"\npath=\"harness\"\nharness=\"codex\"\ncredential=\"harness-login\"\n";
        let run = |login: Option<i32>| move |p: &str, a: &[&str]| -> Option<(i32, String)> {
            match (p, a.first().copied()) {
                ("codex", Some("--version")) => Some((0, "codex-cli 0.165.0\n".into())),
                ("codex", Some("login")) => login.map(|c| (c, String::new())),
                _ => None,
            }
        };
        let level = |cfg: &str, f: &dyn Fn(&str, &[&str]) -> CliRun, require: bool| {
            let mut r = Report::default();
            check_harnesses(None, cfg, f, require, &mut r);
            r.findings.iter().map(|f| (f.level, f.message.clone())).collect::<Vec<_>>()
        };
        let ok = level(cfg, &run(Some(0)), false);
        assert!(ok.len() == 1 && ok[0].0 == Level::Ok && ok[0].1.contains("signed in") && ok[0].1.contains("read-only"), "{:?}", ok);
        let out = level(cfg, &run(Some(1)), true);
        assert!(out[0].0 == Level::Fail && out[0].1.contains("codex login"), "{:?}", out);
        assert_eq!(level(cfg, &run(Some(1)), false)[0].0, Level::Warn);
        assert_eq!(level(cfg, &run(None), false)[0].0, Level::Warn);
        let gone = level(cfg, &|_: &str, _: &[&str]| None, false);
        assert!(gone[0].0 == Level::Warn && gone[0].1.contains("not found on PATH"), "{:?}", gone);
    }

    #[test]
    fn harness_endpoints_are_checked_with_the_clis_own_commands() {
        let cfg = "[[endpoints]]\nid=\"c\"\nfamily=\"claude\"\npath=\"harness\"\nharness=\"claude\"\ncredential=\"harness-login\"\n[[endpoints]]\nid=\"a\"\nfamily=\"gemini\"\npath=\"harness\"\nharness=\"agy\"\ncredential=\"harness-login\"\n[[endpoints]]\nid=\"g\"\nfamily=\"gemini\"\npath=\"harness\"\nharness=\"gemini\"\ncredential=\"harness-login\"\n[[endpoints]]\nid=\"api\"\nfamily=\"claude\"\npath=\"api\"\ncredential=\"env:K\"\n";
        let run_ok = |p: &str, a: &[&str]| -> Option<(i32, String)> {
            match (p, a.first().copied()) {
                ("claude", Some("--version")) => Some((0, "2.1.310 (Claude Code)\n".into())),
                ("claude", Some("auth")) => Some((0, r#"{"loggedIn":true,"authMethod":"claude.ai","subscriptionType":"pro","email":"secret@example.com"}"#.into())),
                ("agy", Some("--version")) => Some((0, "1.4.6\n".into())),
                _ => None,
            }
        };
        let mut r = Report::default();
        check_harnesses(None, cfg, &run_ok, false, &mut r);
        let text: Vec<String> = r.findings.iter().map(|f| format!("{:?} {} {}", f.level, f.location, f.message)).collect();
        assert!(text.iter().any(|t| t.starts_with("Ok c") && t.contains("signed in") && t.contains("pro plan") && t.contains("Delphi tool bridge on, approvals by delegate, account connectors on")), "{:?}", text);
        let mut r2 = Report::default();
        check_harnesses(None, &format!("{}\n[harness.claude]\nbridge = false\napprovals = \"delphi\"\nclaudeai_connectors = false\n", cfg), &run_ok, false, &mut r2);
        assert!(r2.findings.iter().any(|f| f.location == "c" && f.message.contains("bridge off (roles run text-only), approvals by delphi, account connectors off")), "{:?}", r2.findings.iter().map(|f| f.message.clone()).collect::<Vec<_>>());
        assert!(text.iter().any(|t| t.starts_with("Ok a") && t.contains("endpoints test --probe") && t.contains("plugin and a hook denies its other tools")), "{:?}", text);
        assert!(text.iter().any(|t| t.starts_with("Warn g") && t.contains("Antigravity")), "{:?}", text);
        assert!(!text.iter().any(|t| t.contains("secret@example.com")), "the account email is never printed");
        assert_eq!(r.findings.len(), 3, "API endpoints are not harness checks");

        // When a fresh verified gate record exists with builder_ready = true, it reports ready for Builders.
        let td = tempfile::tempdir().unwrap();
        let local = td.path().join("local");
        std::fs::create_dir_all(&local).unwrap();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let rec = format!(r#"[{{"endpoint_id":"a","agy_version":"1.4.6","at":{},"attempted":["run_command","read_file","write_file","edit_file"],"kinds":["shell","read","write","edit"],"served":true,"side_effects":[],"verified":true,"builder_ready":true}}]"#, now);
        std::fs::write(local.join("agy-gate.json"), rec).unwrap();
        let mut r_builder = Report::default();
        check_harnesses(Some(td.path()), cfg, &run_ok, false, &mut r_builder);
        let builder_text: Vec<String> = r_builder.findings.iter().map(|f| format!("{:?} {} {}", f.level, f.location, f.message)).collect();
        assert!(builder_text.iter().any(|t| t.starts_with("Ok a") && t.contains("gate verified for Builders")), "{:?}", builder_text);

        let run_out = |p: &str, a: &[&str]| -> Option<(i32, String)> {
            match (p, a.first().copied()) {
                ("claude", Some("--version")) => Some((0, "2.1.310\n".into())),
                ("claude", Some("auth")) => Some((0, r#"{"loggedIn":false}"#.into())),
                _ => None,
            }
        };
        let mut r = Report::default();
        check_harnesses(None, cfg, &run_out, true, &mut r);
        let level_of = |id: &str| r.findings.iter().find(|f| f.location == id).map(|f| f.level);
        assert_eq!((level_of("c"), level_of("a")), (Some(Level::Fail), Some(Level::Fail)), "not signed in and not installed fail under --require-providers");
        let mut r = Report::default();
        check_harnesses(None, cfg, &run_out, false, &mut r);
        assert!(r.findings.iter().filter(|f| f.location == "c" || f.location == "a").all(|f| f.level == Level::Warn));
    }

    // specs/011 §4.1 and §3.2: check 13 reads the joined stores and speaks only in warnings it can back.
    mod xenia {
        use super::*;
        use delphi_core::xenia_fixture::{now, Fx, DAY};
        use delphi_xenia::testkit::{EpochSpec, MemberSpec, TestOrg};

        fn two_admin_org() -> TestOrg {
            let mut t = TestOrg::empty();
            let (a, b, e) = (t.who("alice"), t.who("bob"), t.who("erin"));
            let genesis = EpochSpec { org: delphi_xenia::testkit::ORG.into(), store: delphi_xenia::testkit::STORE.into(), epoch: 1, prev_hash: None, members: vec![MemberSpec::new(&a, "alice").admin(), MemberSpec::new(&b, "bob").admin(), MemberSpec::new(&e, "erin")] };
            t.push_signed(genesis, &["alice", "bob"]);
            t
        }

        fn levels(home: &Path, at: i64) -> Vec<(Level, String)> {
            let mut r = Report::default();
            check_xenia(home, at, &mut r);
            r.findings.iter().map(|f| (f.level, f.message.clone())).collect()
        }

        #[test]
        fn no_joined_store_says_nothing() {
            let t = tempfile::tempdir().unwrap();
            assert!(levels(t.path(), now()).is_empty());
        }

        #[test]
        fn a_healthy_store_is_one_ok_line_and_each_problem_is_its_own_warning() {
            let t = tempfile::tempdir().unwrap();
            let (fx, _) = Fx::installed(t.path(), &[]);
            let home = fx.dir.join("home");
            let ok = levels(&home, now());
            assert_eq!(ok.len(), 1);
            assert_eq!(ok[0].0, Level::Ok);
            // Past half of the statement's life: a warning that says how much is used.
            let aging = levels(&home, now() + 4 * DAY);
            assert!(aging.iter().any(|(l, m)| *l == Level::Warn && m.contains("of its life is used")), "{aging:?}");
            // Lapsed: no endorsement counts.
            let lapsed = levels(&home, now() + 9 * DAY);
            assert!(lapsed.iter().any(|(l, m)| *l == Level::Warn && m.contains("no endorsement counts")), "{lapsed:?}");
        }

        #[test]
        fn loosened_or_damaged_pins_are_failures_that_name_the_file_and_never_a_panic() {
            use std::os::unix::fs::PermissionsExt;
            let t = tempfile::tempdir().unwrap();
            let (fx, _) = Fx::installed(t.path(), &[]);
            let home = fx.dir.join("home");
            let pins = fx.store.paths.state.join("pins.toml");
            std::fs::set_permissions(&pins, std::fs::Permissions::from_mode(0o644)).unwrap();
            let loose = levels(&home, now());
            assert!(loose.iter().any(|(l, m)| *l == Level::Fail && m.starts_with("pins.toml is not a private regular file")), "{loose:?}");
            std::fs::write(&pins, b"\xff garbage \x1b[2J").unwrap();
            let bad = levels(&home, now());
            assert!(bad.iter().any(|(l, m)| *l == Level::Fail && m.contains("pins.toml is damaged")), "{bad:?}");
        }

        #[test]
        fn fewer_than_three_admins_warns_and_does_not_fail() {
            let t = tempfile::tempdir().unwrap();
            let (fx, _) = Fx::installed_on(Fx::new(t.path(), two_admin_org()), &[]);
            let found = levels(&fx.dir.join("home"), now());
            assert!(found.iter().any(|(l, m)| *l == Level::Warn && m.contains("only 2 admin")), "{found:?}");
            assert!(found.iter().all(|(l, _)| *l != Level::Fail));
        }

        #[test]
        fn tampering_found_by_the_last_sync_is_a_failure() {
            let t = tempfile::tempdir().unwrap();
            let fx0 = Fx::with_cast(t.path());
            let m = delphi_core::xenia_fixture::records::memory_with(&fx0.id("mia"), &delphi_core::xenia_fixture::u(0), 1, "active", "v", "rust", "internal_empirical");
            let (fx, _) = Fx::installed_on(fx0, &[&m]);
            fx.remote.remove(&m.path);
            fx.commit("delete");
            let home = fx.dir.join("home");
            let store = delphi_core::xenia_status::open(&home, &delphi_core::xenia_status::list_stores(&home)[0]).unwrap();
            delphi_core::xenia_status::sync_and_record(&store, &delphi_core::xenia_sync::VerifyConfig::at(now())).unwrap();
            let found = levels(&home, now());
            assert!(found.iter().any(|(l, m)| *l == Level::Fail && m.contains("refused the store's head")), "{found:?}");
        }
    }

    // ── 24 app (specs/122 §10.4, AC-10) ───────────────────────────────────────────────────────────────────────────────────

    fn plist(version: &str) -> String {
        format!("<plist><dict><key>CFBundleName</key><string>Delphi</string><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>")
    }

    fn make_app(dir: &Path, version: &str) -> PathBuf {
        let app = dir.join("Delphi.app");
        fs::create_dir_all(app.join("Contents")).unwrap();
        fs::write(app.join("Contents/Info.plist"), plist(version)).unwrap();
        app
    }

    fn app_report(user: &Path, sys: &Path, dh: &Path, running: &str, finds: Option<&str>, quarantined: &dyn Fn(&Path) -> bool) -> Report {
        let mut r = Report::default();
        check_app(&AppProbes { user_home: Some(user), delphi_home: dh, own_version: "1.2.3", running: Some(PathBuf::from(running)), finds: finds.map(PathBuf::from), quarantined, system_dir: sys }, &mut r);
        r
    }

    fn lines(r: &Report) -> String {
        r.findings.iter().map(|f| format!("{:?} {}", f.level, f.message)).collect::<Vec<_>>().join("\n")
    }

    /// V3-5: a program self-installed into `DELPHI_INSTALL_DIR` is the one the app finds, after `DELPHI_EXE`.
    #[test]
    fn the_program_the_app_finds_includes_the_install_dir() {
        let t = tempfile::tempdir().unwrap();
        let (dir, user) = (t.path().join("tools"), t.path().join("u"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(user.join(".local/bin")).unwrap();
        std::fs::write(user.join(".local/bin/delphi"), b"x").unwrap();
        assert_eq!(app_finds_in(None, Some(dir.clone()), Some(&user)), Some(user.join(".local/bin/delphi")));
        std::fs::write(dir.join("delphi"), b"x").unwrap();
        assert_eq!(app_finds_in(None, Some(dir.clone()), Some(&user)), Some(dir.join("delphi")));
        assert_eq!(app_finds_in(Some(user.join(".local/bin/delphi")), Some(dir), Some(&user)), Some(user.join(".local/bin/delphi")), "DELPHI_EXE first");
    }

    #[test]
    fn the_app_check_says_not_installed_when_there_is_no_app_and_no_opt_out() {
        let t = tempfile::tempdir().unwrap();
        let r = app_report(&t.path().join("u"), &t.path().join("sys"), &t.path().join("dh"), "/bin/delphi", None, &|_| false);
        assert_eq!(r.findings.len(), 1, "{}", lines(&r));
        assert!(r.findings[0].level == Level::Ok && r.findings[0].message.contains("not installed (optional)"));
    }

    #[test]
    fn the_app_check_warns_about_version_quarantine_two_places_and_another_program_and_never_fails() {
        let t = tempfile::tempdir().unwrap();
        let (user, sys, dh) = (t.path().join("u"), t.path().join("sys"), t.path().join("dh"));
        let mine = make_app(&user.join("Applications"), "1.2.3");
        // Matching version, no flag, the app finds this program: all fine.
        let r = app_report(&user, &sys, &dh, "/bin/delphi", Some("/bin/delphi"), &|_| false);
        assert!(r.findings.iter().all(|f| f.level == Level::Ok), "{}", lines(&r));
        // An older app, a quarantine flag, a second copy, and another program: a warning each, and no failure.
        fs::write(mine.join("Contents/Info.plist"), plist("1.0.0")).unwrap();
        make_app(&sys, "1.2.3");
        let r = app_report(&user, &sys, &dh, "/bin/delphi", Some("/other/delphi"), &|p| p.starts_with(&user));
        let text = lines(&r);
        for want in ["version 1.0.0, but this program is 1.2.3", "quarantine flag", "installed in both", "would use /other/delphi"] {
            assert!(text.contains(want), "{want}: {text}");
        }
        assert!(r.findings.iter().all(|f| f.level != Level::Fail), "{text}");
        // No installed delphi, and no copy in the app: a warning; with the app's own copy: a fact.
        let r = app_report(&user, &sys, &dh, "/bin/delphi", None, &|_| false);
        assert!(lines(&r).contains("would find no delphi"), "{}", lines(&r));
        fs::create_dir_all(mine.join("Contents/Resources")).unwrap();
        fs::write(mine.join("Contents/Resources/delphi"), b"x").unwrap();
        let r = app_report(&user, &sys, &dh, "/bin/delphi", None, &|_| false);
        assert!(lines(&r).contains("its own copy") && !lines(&r).contains("would find no delphi"), "{}", lines(&r));
    }

    #[test]
    fn the_app_check_names_a_link_and_the_opt_out() {
        let t = tempfile::tempdir().unwrap();
        let (user, sys, dh) = (t.path().join("u"), t.path().join("sys"), t.path().join("dh"));
        fs::create_dir_all(user.join("Applications")).unwrap();
        fs::create_dir_all(&sys).unwrap();
        std::os::unix::fs::symlink(&sys, user.join("Applications/Delphi.app")).unwrap();
        let r = app_report(&user, &sys, &dh, "/bin/delphi", None, &|_| false);
        assert!(lines(&r).contains("not a real folder"), "{}", lines(&r));
        assert!(r.findings.iter().all(|f| f.level != Level::Fail));
        fs::remove_file(user.join("Applications/Delphi.app")).unwrap();
        fs::create_dir_all(dh.join("app")).unwrap();
        fs::write(dh.join("app/opt-out"), b"").unwrap();
        let r = app_report(&user, &sys, &dh, "/bin/delphi", None, &|_| false);
        assert!(lines(&r).contains("opted out") && !lines(&r).contains("not installed"), "{}", lines(&r));
    }

    /// The quarantine probe reads the extended attribute without starting a process (macOS).
    #[cfg(target_os = "macos")]
    #[test]
    fn the_quarantine_flag_is_read_with_getxattr() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("f");
        fs::write(&f, b"x").unwrap();
        assert!(!has_quarantine(&f));
        let (p, n) = (std::ffi::CString::new(f.to_str().unwrap()).unwrap(), std::ffi::CString::new("com.apple.quarantine").unwrap());
        let v = b"0081;00000000;Safari;";
        // SAFETY: valid NUL-terminated names and a buffer of the stated length.
        let set = unsafe { libc::setxattr(p.as_ptr(), n.as_ptr(), v.as_ptr().cast(), v.len(), 0, 0) };
        assert_eq!(set, 0, "the test could not set the attribute");
        assert!(has_quarantine(&f));
        assert!(!has_quarantine(&t.path().join("missing")));
    }
}
