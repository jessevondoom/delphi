//! Ratification in the app (`specs/138b` §19.9 and §19.10, amendment 138b-A8 with erratum E1 §19.16; GOVERNANCE §5.7 v0.10; slice R1).
//!
//! Two methods of the `ratify` grant, which only `delphi app grant <name> ratify` at a terminal gives:
//!
//! * `app.ratify_preview {kind, target, proposed}` computes the change and **writes nothing** (no file, no lock, no event, no `app.request`
//!   record: §19.9 item 1). It returns the full diff, the lines "What changes if you apply this", whether the change is **Red**
//!   ([`RED_TARGETS`]), a `preview_id`, and the daemon's hash ([`bind`]) over the home, the workspace, the method, the asking key, the kind,
//!   the target, the base, the post-state and the `preview_id`. A preview lives ten minutes in the engine's store, is used once, and only by
//!   the key that asked for it. A target reached through a symbolic link or named in another case than the disk or the lock has it, a
//!   setting that is a whole block or holds a table, and a change over an edit nobody ratified are refused.
//! * `app.ratify_apply {preview_id, hash}` takes the preview out of the store (a second apply finds none), checks the hash and the age,
//!   recomputes the base and refuses `ratify_stale` if anything moved (again under the scope's lock, just before the write), runs the operator's `deny` hooks (GOVERNANCE §5.11) and applies
//!   through the console's own engine path: the in-place edit of a pinned file (`ratify::edit_pinned_at`, the path `/retro` uses) or the
//!   config's ratified blocks (`ratify::apply`, `/ratify`), and records the console's `ratify.applied` with `by: app:<key name>`.
//!
//! Held back (§19.9 item 4): a value the daemon's redactor classes as a secret is masked and has no Apply; a `specs/` path is refused; pairing and
//! grants have no method here. Kinds served by R1: `setting` (a key of `config.toml`'s ratified blocks) and `file` (a governed file);
//! `rewind` is slice R3's, and the core-repository branch path (§19.9 item 7) is R4's.
//!
//! What this is (§19.10 item 2): for a process with the operator's reach the grant, the preview, the hash and the Red flag are
//! confirmations, not boundaries. The broker boundary is that no Delphi tool, bridge method or token reaches these methods.

use super::{err, EngineService};
use crate::ratify::{self, Scope};
use crate::ratify_commit;
use delphi_core::lock::{access_blocks, hash, ACCESS_KEYS, PINNED_KEYS};
use delphi_core::proto::{code, RpcError};
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};

/// How long a preview may be applied (§19.9 item 1: ten minutes).
pub const PREVIEW_SECS: i64 = 600;
/// At most this many previews wait at once; the oldest goes first.
const MAX_PREVIEWS: usize = 64;
/// The method the hash names: the act it permits.
const APPLY: &str = "app.ratify_apply";

/// **The Red class**, a closed list in code (§19.9 item 3 and E1 item 1). A `setting` target is a dotted key of `config.toml`; a `file`
/// target a governed file's logical path. `*` is one segment, `**` any number. Besides these, **any governed file or ratified setting the
/// list does not name is Red** ([`is_red`]); only an agent manifest whose frontmatter (its write scopes and tools) is unchanged, and a theme
/// manifest, preview as not Red.
pub const RED_TARGETS: &[(&str, &str)] = &[
    // Charter-class files.
    ("file", "GOVERNANCE.md"),
    ("file", "REVIEW.md"),
    ("file", "SPEC.md"),
    ("file", "heuristics.md"),
    ("file", "context/heuristics.md"),
    ("file", "context/team-heuristics.md"),
    ("file", "op:heuristics.md"),
    // Every file of a skill, its scripts included (E1 item 1), in either scope.
    ("file", "skills/**"),
    ("file", "op:skills/**"),
    // The daemon's environment and PATH.
    ("setting", "daemon"),
    ("setting", "daemon.**"),
    // `[harness.*]`: the command, its path, the environment it is given and the native sandbox.
    ("setting", "harness.*.command"),
    ("setting", "harness.*.path"),
    ("setting", "harness.*.env_allow"),
    ("setting", "harness.*.native_sandbox"),
    ("setting", "harness.*.sandbox"),
    ("setting", "harness.*.sandbox.**"),
    // Endpoints and any `base_url`.
    ("setting", "endpoints"),
    ("setting", "endpoints.**"),
    ("setting", "**.base_url"),
    // Hooks run commands on the operator's machine.
    ("setting", "hooks"),
    ("setting", "hooks.**"),
    // The relay: its allowlists and its step-up (E1 item 1).
    ("setting", "relay"),
    ("setting", "relay.**"),
    ("setting", "relay.step_up"),
    // `[seats]` caps and permissions.
    ("setting", "seats"),
    ("setting", "seats.**"),
    ("setting", "permissions"),
    ("setting", "permissions.**"),
    ("setting", "access"),
    ("setting", "access.**"),
];

/// Governed files that preview as not Red when nothing they hold widens reach: a theme manifest (display only, GOVERNANCE §5.8) and an
/// agent manifest whose frontmatter is unchanged.
const NOT_RED_FILES: [&str; 2] = ["themes/*/theme.md", "agents/*/agent.md"];

/// Does `pattern` match `target`, segment by segment (`sep` between segments; `*` one segment, `**` zero or more)? Case is ignored.
pub fn glob(pattern: &str, target: &str, sep: char) -> bool {
    fn go(p: &[&str], t: &[&str]) -> bool {
        match (p.first(), t.first()) {
            (None, None) => true,
            (Some(&"**"), _) => go(&p[1..], t) || (!t.is_empty() && go(p, &t[1..])),
            (Some(&"*"), Some(_)) => go(&p[1..], &t[1..]),
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b) && go(&p[1..], &t[1..]),
            _ => false,
        }
    }
    let (p, t): (Vec<&str>, Vec<&str>) = (pattern.split(sep).collect(), target.split(sep).collect());
    go(&p, &t)
}

fn listed(kind: &str, target: &str) -> bool {
    let sep = if kind == "setting" { '.' } else { '/' };
    RED_TARGETS.iter().any(|(k, p)| *k == kind && glob(p, target, sep))
}

/// Do two agent manifests grant the same thing: the same frontmatter, as the engine's own manifest reader parses it? Fails closed (`false`,
/// so Red): a byte-order mark, a carriage return, a frontmatter block the reader does not find or parse, a manifest it refuses, or a line in
/// the block that opens or closes a YAML document (`---` or `...` and whatever follows them), on either side.
fn same_manifest_frontmatter(old: &str, new: &str) -> bool {
    fn fm(text: &str) -> Option<serde_yaml::Value> {
        if text.starts_with('\u{feff}') || text.contains('\r') {
            return None;
        }
        let block = text.strip_prefix("---\n")?.split_once("\n---\n")?.0;
        if block.lines().any(|l| l.starts_with("---") || l.starts_with("...")) {
            return None;
        }
        crate::workspace::AgentManifest::parse(text).ok()?;
        crate::workspace::split_frontmatter(text).0
    }
    matches!((fm(old), fm(new)), (Some(a), Some(b)) if a == b)
}

/// Is a preview of `target` Red (§19.9 item 3, E1)? `old` and `new` are a file's text before and after.
pub fn is_red(kind: &str, target: &str, old: &str, new: &str) -> bool {
    if listed(kind, target) {
        return true;
    }
    match kind {
        // Every setting R1 previews is a key of the ratified blocks: governed configuration, Red unless the list says otherwise (it does not).
        "setting" => true,
        // The exceptions hold in the workspace scope only: an operator-scope theme or agent manifest is Red.
        "file" if target.starts_with("op:") => true,
        "file" => match NOT_RED_FILES.iter().find(|p| glob(p, target, '/')) {
            Some(p) if p.starts_with("agents/") => !same_manifest_frontmatter(old, new),
            Some(_) => false,
            None => true,
        },
        _ => true,
    }
}

/// The daemon's hash of a preview (§19.9 item 1): every field length-prefixed, so no two different previews hash alike. `by` is the app
/// key that asked for the preview: another key cannot apply it.
#[allow(clippy::too_many_arguments)]
pub fn bind(home: &str, workspace: &str, method: &str, by: &str, kind: &str, target: &str, base: &str, post: &str, preview_id: &str) -> String {
    let mut h = blake3::Hasher::new();
    for part in ["delphi.ratify.v2", home, workspace, method, by, kind, target, base, post, preview_id] {
        h.update(&(part.len() as u64).to_le_bytes());
        h.update(part.as_bytes());
    }
    h.finalize().to_hex().to_string()
}

/// A setting target: dotted keys of letters, digits, `_` and `-`, at most eight, inside `config.toml`'s ratified blocks.
fn setting_target(t: &str) -> Result<Vec<&str>, String> {
    let segs: Vec<&str> = t.split('.').collect();
    if t.len() > 128 || segs.len() > 8 || segs.iter().any(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')) {
        return Err("a setting is a dotted key of config.toml".into());
    }
    // A whole block (`relay`, `hooks` …) is never replaced by one value: a setting names a key inside it.
    if segs.len() == 1 && ACCESS_KEYS.contains(&segs[0]) {
        return Err(format!("ratify_unsupported: `{t}` is a whole block; name one key inside it"));
    }
    let pinned = (segs.len() >= 2 && ACCESS_KEYS.contains(&segs[0])) || (segs.len() == 2 && PINNED_KEYS.contains(&(segs[0], segs[1])));
    if !pinned {
        return Err(format!("ratify_unsupported: `{t}` is not in config.toml's ratified blocks; R1 previews only those"));
    }
    Ok(segs)
}

/// A file target: a relative logical path (`op:` for the operator scope), never `specs/`, and a file the scope pins.
fn file_target(t: &str) -> Result<(Scope, &str), String> {
    let (scope, logical) = match t.strip_prefix("op:") {
        Some(rest) => (Scope::Operator, rest),
        None => (Scope::Workspace, t),
    };
    let ok_seg = |s: &str| !s.is_empty() && s != "." && s != ".." && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if t.len() > 200 || !logical.split('/').all(ok_seg) {
        return Err("a file is a relative path of letters, digits, `.`, `_` and `-`".into());
    }
    if logical.to_ascii_lowercase().starts_with("specs/") {
        return Err("ratify_refused: specs/ files are not edited in the app; they follow the spec flow".into());
    }
    if !ratify::governed(scope, logical) {
        return Err(format!("ratify_unsupported: `{t}` is not a governed file this daemon pins"));
    }
    Ok((scope, logical))
}

/// One preview, as the daemon computed it, kept in the engine's store (`Engine::ratify_previews`) until it is applied or expires.
#[derive(Clone)]
pub(crate) struct Preview {
    id: String,
    /// The app key that asked for it: the only key that may apply it.
    by: String,
    kind: String,
    target: String,
    base: String,
    /// The hash of the live text the change starts from, checked again under the lock as it is applied.
    old: String,
    post: String,
    post_text: String,
    /// A setting's approved value, as the preview parsed it: the apply checks, under the writer locks, that `post_text` is the live text
    /// with exactly this one transition (red-team #1297 P0). Empty for a file.
    value: String,
    hash: String,
    issued: i64,
    secret: bool,
    /// The post-state `config.toml` does not load: shown, with no Apply.
    invalid: bool,
    red: bool,
}

pub(super) fn refused(word: &str, why: &str) -> RpcError {
    let mut e = err(code::FORBIDDEN, format!("{word}: {why}"));
    e.data = Some(json!({"reason": word}));
    e
}

/// A value's text after the daemon's redactor (its secret shapes and every credential it holds); `true` when it changed anything.
pub(super) fn masked(svc: &EngineService, text: &str) -> (String, bool) {
    let out = svc.engine.secrets.redact(text);
    let changed = out != text;
    (out, changed)
}

/// Is a setting key one that holds a secret, whatever its value looks like (§19.9 item 4)? `api_key`, `token`, `secret`, `password`, and
/// any key ending in `_key`, `_token`, `_secret` or `_password`. The config schema marks no key as a secret, so the names decide.
pub(super) fn secret_key(seg: &str) -> bool {
    let s = seg.to_ascii_lowercase();
    ["api_key", "token", "secret", "password"].contains(&s.as_str()) || ["_key", "_token", "_secret", "_password"].iter().any(|e| s.ends_with(e))
}

/// The diff, masked, and whether a line it adds or removes holds a secret. Unchanged lines are masked in what is shown but never make a
/// change a secret one.
pub(super) fn masked_diff(svc: &EngineService, diff: &str) -> (String, bool) {
    let changed: Vec<&str> = diff.lines().filter(|l| l.starts_with("+ ") || l.starts_with("- ")).collect();
    let (_, secret) = masked(svc, &changed.join("\n"));
    (masked(svc, diff).0, secret)
}

/// The whole diff (§19.9 item 3: Red shows it unshortened): [`ratify::line_diff`], whose elisions are only unchanged lines, or, past its
/// size, every line removed and every line added.
pub(super) fn full_diff(old: &str, new: &str) -> String {
    if old.lines().count() > 3000 || new.lines().count() > 3000 {
        return old.lines().map(|l| format!("- {l}\n")).chain(new.lines().map(|l| format!("+ {l}\n"))).collect();
    }
    ratify::line_diff(old, new)
}

impl EngineService {
    fn home_ws(&self) -> (String, String) {
        (self.engine.ws.home.to_string_lossy().into_owned(), self.engine.ws.dir.to_string_lossy().into_owned())
    }

    /// `app.ratify_preview {kind, target, proposed}` (`ratify`): computes the change and writes nothing.
    pub(super) fn ratify_preview_for_app(&self, params: &Value, by: &str) -> (Value, RpcOutcome) {
        let bad = |m: &str| (json!({}), Err(err(code::INVALID_PARAMS, m)));
        let Some(obj) = params.as_object() else { return bad("the parameters are one object") };
        if obj.keys().any(|k| !["kind", "target", "proposed"].contains(&k.as_str())) || obj.values().any(|v| !v.is_string()) {
            return bad("`app.ratify_preview` takes `kind`, `target` and `proposed`, each a string, and nothing else");
        }
        let (kind, target, proposed) = (params["kind"].as_str().unwrap_or(""), params["target"].as_str().unwrap_or(""), params["proposed"].as_str().unwrap_or(""));
        let ids = json!({"kind": kind.chars().take(16).collect::<String>(), "target": target.chars().take(200).collect::<String>()});
        if proposed.len() > 1_000_000 {
            return (ids, Err(err(code::INVALID_PARAMS, "`proposed` is at most a megabyte")));
        }
        let out = match kind {
            "setting" => self.preview_setting(target, proposed, by),
            "file" => self.preview_file(target, proposed, by),
            "rewind" => Err(refused("ratify_unsupported", "a rewind preview is slice R3's; this daemon does not serve it yet")),
            _ => Err(err(code::INVALID_PARAMS, "`kind` is setting, file or rewind")),
        };
        (ids, out)
    }

    fn preview_setting(&self, target: &str, proposed: &str, by: &str) -> RpcOutcome {
        let segs = setting_target(target).map_err(|m| refused_or_invalid(&m))?;
        let value: toml_edit::Value = proposed.trim().parse().map_err(|_| err(code::INVALID_PARAMS, "`proposed` is one TOML value (a string in quotes, a number, true or false, or a list)"))?;
        if holds_table(&value) {
            return Err(refused("ratify_unsupported", "a setting is one plain value; a table, in a list or not, is edited at a terminal"));
        }
        let (home, ws) = (&self.engine.ws.home, &self.engine.ws.dir);
        // One read of config.toml (red-team #1297 P0): the pending check, the diff and the binding base all come from these bytes, so an
        // edit landing between two reads can be neither hidden in the diff nor blessed by the apply.
        let (base, live) = setting_base(home, ws).map_err(|m| refused_or_invalid(&m))?;
        #[cfg(test)]
        tests::after_preview_read(ws);
        // Another change to the ratified blocks waiting for /ratify would be blessed with this one: it is answered at a terminal first.
        pending_refusal(home, ws, live.as_deref()).map_err(|(w, m)| refused(w, &m))?;
        let old_text = live.unwrap_or_default();
        let (new_text, old_value) = set_value(&old_text, &segs, value).map_err(|m| refused("ratify_unsupported", m))?;
        let (old_shown, old_secret) = masked(self, old_value.as_deref().unwrap_or("(not set)"));
        let (new_shown, new_secret) = masked(self, proposed.trim());
        let (diff, diff_secret) = masked_diff(self, &full_diff(&access_blocks(&old_text), &access_blocks(&new_text)));
        // A key that holds a secret is one whatever its value looks like: masked, and no Apply.
        let named_secret = segs.iter().any(|s| secret_key(s));
        let (old_shown, new_shown) = if named_secret { ("(a secret)".to_string(), "(a secret)".to_string()) } else { (old_shown, new_shown) };
        let diff = if named_secret { format!("`{target}` (a secret; its value is not shown)\n") } else { diff };
        let secret = named_secret || old_secret || new_secret || diff_secret;
        let red = is_red("setting", target, &old_text, &new_text);
        let mut lines = vec![format!("`{target}` changes from {old_shown} to {new_shown}.")];
        // A configuration the daemon could not load is never written: shown, with no Apply.
        let invalid = delphi_adapter::config::Config::parse(&new_text).err();
        if let Some(problems) = &invalid {
            lines.push(format!("config.toml would not load with this change ({}); it cannot be applied.", masked(self, &problems.join("; ")).0.chars().take(300).collect::<String>()));
        }
        lines.push("config.toml is written, and its ratified blocks' copy and pin in ratified.lock advance with it; the daemon reloads its configuration.".into());
        self.store_preview(by, "setting", target, base, hash(old_text.as_bytes()), new_text, diff, lines, secret, invalid.is_some(), red, proposed.trim())
    }

    fn preview_file(&self, target: &str, proposed: &str, by: &str) -> RpcOutcome {
        let (scope, logical) = file_target(target).map_err(|m| refused_or_invalid(&m))?;
        let (home, ws) = (&self.engine.ws.home, &self.engine.ws.dir);
        let (base, old_text) = base_of(home, ws, "file", target).map_err(|m| refused_or_invalid(&m))?;
        // An edit nobody ratified would be blessed with this one: it is answered at a terminal first.
        match ratify::pending_edit(home, ws, scope, logical) {
            Ok(false) => {}
            Ok(true) => return Err(refused("ratify_pending", &format!("`{target}` has an edit waiting for /ratify; ratify or reject it at a terminal first"))),
            Err(e) => return Err(refused("ratify_pending", &e)),
        }
        let (diff, secret) = masked_diff(self, &full_diff(&old_text, proposed));
        let red = is_red("file", target, &old_text, proposed);
        let (added, removed) = diff.lines().fold((0, 0), |(a, r), l| (a + l.starts_with("+ ") as usize, r + l.starts_with("- ") as usize));
        let lines = vec![
            format!("{target}: {added} lines added, {removed} removed."),
            "The live file, its ratified copy and its pin in ratified.lock are written together; agents read the new text from their next task.".into(),
        ];
        self.store_preview(by, "file", target, base, hash(old_text.as_bytes()), proposed.to_string(), diff, lines, secret, false, red, "")
    }

    #[allow(clippy::too_many_arguments)]
    fn store_preview(&self, by: &str, kind: &str, target: &str, base: String, old: String, post_text: String, diff: String, mut lines: Vec<String>, secret: bool, invalid: bool, red: bool, value: &str) -> RpcOutcome {
        if red {
            lines.insert(0, "Widens what agents can reach.".into());
        }
        if secret {
            lines.push("A value here is a secret: it is shown masked and is set at a terminal, never through the app.".into());
        }
        let preview_id = format!("rp_{}", crate::bridge::random_hex(12).map_err(|_| err(-32000, "no randomness for a preview"))?);
        let post = hash(post_text.as_bytes());
        let (home, ws) = self.home_ws();
        let h = bind(&home, &ws, APPLY, by, kind, target, &base, &post, &preview_id);
        let now = (self.engine.clock_unix)();
        {
            let mut store = self.engine.ratify_previews.lock().unwrap();
            store.retain(|_, p| now - p.issued < PREVIEW_SECS);
            while store.len() >= MAX_PREVIEWS {
                let Some(oldest) = store.iter().min_by_key(|(_, p)| p.issued).map(|(k, _)| k.clone()) else { break };
                store.remove(&oldest);
            }
            store.insert(preview_id.clone(), Preview { id: preview_id.clone(), by: by.into(), kind: kind.into(), target: target.into(), base, old, post: post.clone(), post_text, value: value.into(), hash: h.clone(), issued: now, secret, invalid, red });
        }
        Ok(json!({"preview_id": preview_id, "hash": h, "kind": kind, "target": target, "red": red, "apply": !secret && !invalid, "diff": diff, "what_changes": lines, "expires_in": PREVIEW_SECS}))
    }

    /// `app.ratify_apply {preview_id, hash}` (`ratify`).
    pub(super) async fn ratify_apply_for_app(&self, params: &Value, by: &str, rid: &str) -> (Value, RpcOutcome) {
        let bad = |m: &str| (json!({}), Err(err(code::INVALID_PARAMS, m)));
        let Some(obj) = params.as_object() else { return bad("the parameters are one object") };
        if obj.keys().any(|k| k != "preview_id" && k != "hash") || obj.values().any(|v| !v.is_string()) {
            return bad("`app.ratify_apply` takes `preview_id` and `hash`, each a string, and nothing else");
        }
        let (id, given) = (params["preview_id"].as_str().unwrap_or(""), params["hash"].as_str().unwrap_or(""));
        if !(id.len() == 27 && id.starts_with("rp_") && id[3..].bytes().all(|b| b.is_ascii_hexdigit())) {
            return bad("`preview_id` is a preview's id");
        }
        // Used once (E1 item 2): taken out of the store before anything else is checked. Another key's preview is not this key's to use
        // up: it is left where it is, and this key is told there is none.
        let taken = {
            let mut store = self.engine.ratify_previews.lock().unwrap();
            match store.get(id) {
                Some(p) if same(&p.by, by) => store.remove(id),
                _ => None,
            }
        };
        let Some(p) = taken else {
            return (json!({"preview_id": id}), Err(refused("ratify_unknown", "no such preview, or it was used already; preview again")));
        };
        let ids = json!({"preview_id": id, "kind": p.kind, "target": p.target, "red": p.red});
        let out = self.ratify_apply_checked(&p, given, by, rid, &ids).await;
        (ids, out)
    }

    async fn ratify_apply_checked(&self, p: &Preview, given: &str, by: &str, rid: &str, ids: &Value) -> RpcOutcome {
        if (self.engine.clock_unix)() - p.issued >= PREVIEW_SECS {
            return Err(refused("ratify_expired", "the preview is more than ten minutes old; preview again"));
        }
        let (home, ws) = self.home_ws();
        let now_hash = bind(&home, &ws, APPLY, by, &p.kind, &p.target, &p.base, &p.post, &p.id);
        if !(same(given, &p.hash) && same(given, &now_hash)) {
            return Err(refused("ratify_hash", "the hash is not the one this daemon gave for this preview"));
        }
        if p.secret {
            return Err(refused("ratify_secret", "a secret is set at a terminal, never through the app"));
        }
        if p.invalid {
            return Err(refused("ratify_invalid", "config.toml would not load with this change"));
        }
        let (base, _) = base_of(&self.engine.ws.home, &self.engine.ws.dir, &p.kind, &p.target).map_err(|m| refused_or_invalid(&m))?;
        if base != p.base {
            return Err(refused("ratify_stale", "the file, config.toml or ratified.lock changed since the preview; preview again"));
        }
        let m = self.mission_at(None, None).await?;
        // The operator's deny hooks run before an app ratification as before an approval (E1 item 2, GOVERNANCE §5.11): they can only refuse.
        let who = crate::engine::Asker { m: &m, task_id: "app-ratify", span_id: "", role: "operator" };
        let summary = format!("ratify {} {}", p.kind, p.target);
        if let Some((hook, why)) = self.engine.hook_denial(&who, "ratify", &p.target, &summary, if p.red { "red" } else { "amber" }, &json!({"kind": p.kind, "target": p.target, "red": p.red, "by": by})).await.map_err(|e| err(-32000, e.to_string()))? {
            return Err(refused("ratify_denied", &format!("the deny hook `{hook}` refused it: {}", why.chars().take(200).collect::<String>())));
        }
        let (h, w) = (self.engine.ws.home.clone(), self.engine.ws.dir.clone());
        let (kind, target, text, old, base, value) = (p.kind.clone(), p.target.clone(), p.post_text.clone(), p.old.clone(), p.base.clone(), p.value.clone());
        let mut commit = self.engine.ratify_commit();
        commit.engine = Some(self.engine.clone());
        // The record an indeterminate apply leaves `running`, bound to its journal before the journal is published (#1298 round 4 item 1).
        let key = by.strip_prefix("app:").unwrap_or(by);
        commit.bind = Some(ratify_commit::BindTo { request: rid.to_string(), mission: m.id.clone(), record: json!({"name": key, "request": rid, "method": APPLY, "ids": ids, "state": "running"}) });
        commit.close = Some((m.clone(), tokio::runtime::Handle::current()));
        let (applied, reloaded, closed) = tokio::task::spawn_blocking(move || {
            let r = apply_change(&h, &w, &kind, &target, &base, &old, &text, &value, &commit);
            (r, commit.reloaded.into_inner().unwrap(), commit.closed.into_inner())
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))?;
        let (rid, pin) = match applied {
            Ok(x) => x,
            // §20.5: not a refusal. The daemon settles it and emits `ratify.resolved` once it has, naming the journal the reply names
            // (§20.17.4 item 2): a random id, no value of the change.
            Err(ratify::RatifyError::Unsupported(m)) if m.starts_with(INDETERMINATE) => {
                let journal_id = m[INDETERMINATE.len()..].strip_prefix(':').and_then(|r| r.split(':').next()).unwrap_or_default().to_string();
                return Ok(json!({"indeterminate": true, "reply": INDETERMINATE, "keys": [p.target], "journal_id": journal_id, "red": p.red, "message": format!("the change to {} may or may not be in effect; Delphi is settling it", p.target)}));
            }
            Err(ratify::RatifyError::Stale { .. }) => return Err(refused("ratify_stale", "the file, config.toml or ratified.lock changed as it was applied; nothing was written")),
            Err(ratify::RatifyError::Unsupported(m)) if m.starts_with("ratify_") => return Err(refused_or_invalid(&m)),
            Err(e) => return Err(err(code::INVALID_PARAMS, e.to_string())),
        };
        // The change is committed from here: a failure to record it or to reload is told as a warning on an applied change, never as a
        // refusal the app would offer to retry.
        let mut warnings = Vec::new();
        if let Err(e) = self.ratify_recorded(&m, &rid, &pin, by).await {
            warnings.push(format!("applied, but recording it failed: {}", e.message.chars().take(200).collect::<String>()));
        }
        match reloaded {
            Some(Ok(r)) => self.set_notices(r.notices.into_iter().chain(r.restart).collect()),
            Some(Err(e)) => warnings.push(format!("applied, but the daemon could not reload its configuration: {}", e.chars().take(200).collect::<String>())),
            None => {}
        }
        Ok(json!({"applied": rid, "blake3": pin, "red": p.red, "warnings": warnings, "closed": closed}))
    }
}

/// The base a preview binds (§19.9 item 1): the scope's `ratified.lock` and the live bytes the change starts from. Computed at the preview,
/// at the apply, and again under the scope's lock just before the write. A target whose path runs through a symbolic link, or whose name
/// differs only in case from one on disk or in the lock, is refused here ([`ratify::path_safe`]).
fn base_of(home: &std::path::Path, ws: &std::path::Path, kind: &str, target: &str) -> Result<(String, String), String> {
    if kind == "setting" {
        return setting_base(home, ws).map(|(b, live)| (b, live.unwrap_or_default()));
    }
    let (scope, logical) = file_target(target)?;
    ratify::path_safe(home, ws, scope, logical).map_err(|m| format!("ratify_unsupported: {m}"))?;
    let served = ratify::served_path(home, ws, scope, logical).unwrap_or_else(|| ratify::edit_path(home, ws, scope, logical));
    let live = std::fs::read_to_string(served).unwrap_or_default();
    Ok((base_hash(home, ws, scope, &live), live))
}

fn base_hash(home: &std::path::Path, ws: &std::path::Path, scope: Scope, live: &str) -> String {
    let mut h = blake3::Hasher::new();
    let lock = ratify::lock_bytes(home, ws, scope);
    h.update(&(lock.len() as u64).to_le_bytes());
    h.update(&lock);
    h.update(live.as_bytes());
    h.finalize().to_hex().to_string()
}

/// A setting's base and the `config.toml` text it was computed from, from one read (red-team #1297 P0): the preview's pending check, its
/// diff and its binding, and the apply's checks under the writer locks, each use the one text this returns. `None`: there is no
/// `config.toml` (its base hashes as the empty text, as before).
fn setting_base(home: &std::path::Path, ws: &std::path::Path) -> Result<(String, Option<String>), String> {
    let cfg = ws.join("config.toml");
    if std::fs::symlink_metadata(&cfg).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("ratify_unsupported: config.toml is a symbolic link; edit it at a terminal".into());
    }
    let live = std::fs::read_to_string(cfg).ok();
    Ok((base_hash(home, ws, Scope::Workspace, live.as_deref().unwrap_or("")), live))
}

/// Refused (`ratify_pending`) while another change to the ratified blocks of `live` waits for /ratify, or the ratified copy no longer
/// agrees with its pin: an app apply would bless it with its own. Run at the preview and again under the writer locks.
fn pending_refusal(home: &std::path::Path, ws: &std::path::Path, live: Option<&str>) -> Result<(), (&'static str, String)> {
    match ratify::config_state(home, ws, live) {
        Ok(c) if c.pending.is_none() => Ok(()),
        Ok(c) => Err(("ratify_pending", format!("{}; ratify or reject it at a terminal first", c.pending.unwrap_or("")))),
        Err(e) => Err(("ratify_pending", e)),
    }
}

/// `old_text` with the key at `segs` set to `value` (its parents made implicit tables when absent), and the key's old value as written.
fn set_value(old_text: &str, segs: &[&str], value: toml_edit::Value) -> Result<(String, Option<String>), &'static str> {
    let mut doc: toml_edit::DocumentMut = old_text.parse().map_err(|_| "config.toml cannot be read as TOML")?;
    let mut table = doc.as_table_mut();
    for s in &segs[..segs.len() - 1] {
        if !table.contains_key(s) {
            let mut t = toml_edit::Table::new();
            t.set_implicit(true);
            table.insert(s, toml_edit::Item::Table(t));
        }
        table = match table.get_mut(s).and_then(|i| i.as_table_mut()) {
            Some(t) => t,
            None => return Err("the key passes through a value or a list of tables; edit it at a terminal"),
        };
    }
    let last = segs[segs.len() - 1];
    let old_value = table.get(last).map(|i| i.to_string().trim().to_string());
    table.insert(last, toml_edit::Item::Value(value));
    Ok((doc.to_string(), old_value))
}

/// Does a TOML value hold an inline table, at any depth (in a list too)? A setting is one plain value: a table would replace a block's keys.
fn holds_table(v: &toml_edit::Value) -> bool {
    match v {
        toml_edit::Value::InlineTable(_) => true,
        toml_edit::Value::Array(a) => a.iter().any(holds_table),
        _ => false,
    }
}

/// Equal, compared in time that depends only on the length.
pub(super) fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn refused_or_invalid(m: &str) -> RpcError {
    match m.split_once(": ") {
        Some((word, why)) if word.starts_with("ratify_") => refused(word, why),
        _ => err(code::INVALID_PARAMS, m.to_string()),
    }
}

/// Apply a checked preview, all or nothing. A pinned file goes through the console's path, [`ratify::edit_pinned_at`] (the live file, its
/// ratified copy and its pin under the scope's lock, refused when the live file holds an edit nobody ratified). A setting goes through the
/// one writer (`specs/138b` §20.5): the registry locks, then the workspace scope's lock (all three within `wait`), the fence checked again
/// under them, then one read of `config.toml` from which the base, the pending check and the approved transition are all verified
/// (red-team #1297 P0), then `config.toml`, its ratified copy and `ratified.lock` committed under a durable journal
/// ([`ratify_commit::commit`]). `value` is a setting's approved value: `text` must be that read's text with this one key set to it.
/// Returns the proposal's id, as `ratify.applied` names it, and the new pin.
#[allow(clippy::too_many_arguments)]
fn apply_change(home: &std::path::Path, ws: &std::path::Path, kind: &str, target: &str, base: &str, old: &str, text: &str, value: &str, commit: &Commit) -> Result<(String, String), ratify::RatifyError> {
    use ratify::RatifyError::{Stale, Unsupported};
    if kind == "setting" {
        let segs = setting_target(target).map_err(Unsupported)?;
        let approved = || value.trim().parse::<toml_edit::Value>().map_err(|_| Unsupported("ratify_unsupported: the approved value is not one TOML value".into()));
        approved()?;
        return ratify_commit::with_writer_locks_within(home, ws, commit.wait, || {
            if let Some(why) = ratify_commit::busy(ws, &commit.settle) {
                return Err(Unsupported(format!("ratify_busy: {why}")));
            }
            // One read: everything checked below and everything written is computed from these bytes.
            let (now, live) = setting_base(home, ws).map_err(Unsupported)?;
            if now != base {
                return Err(Stale { reviewed: base.to_string(), now });
            }
            pending_refusal(home, ws, live.as_deref()).map_err(|(w, m)| Unsupported(format!("{w}: {m}")))?;
            let live = live.unwrap_or_default();
            if hash(live.as_bytes()) != old {
                return Err(Stale { reviewed: old.to_string(), now: hash(live.as_bytes()) });
            }
            let (expected, _) = set_value(&live, &segs, approved()?).map_err(|m| Unsupported(format!("ratify_unsupported: {m}")))?;
            if expected != text {
                return Err(Unsupported("ratify_stale: what would be written is not the approved change to the live config.toml; nothing was written".into()));
            }
            let out = commit_setting(home, ws, target, text, commit);
            // Applied or refused, the reply tells the outcome: its request closed now, under the same locks, after its final receipt
            // and before its binding (§20.17.4 item 1). A refusal is closed by the request's `refused` record instead.
            if out.is_ok() {
                close_now(ws, commit);
            }
            let out = out?;
            // The reload after the commit, under the same locks (§20.17.5 item 2, red-team #1297 round 3 P1-B): no other commit can come
            // between, and it loads only from a committed snapshot.
            #[cfg(test)]
            tests::after_apply_commit(ws);
            if let Some(engine) = &commit.engine {
                *commit.reloaded.lock().unwrap() = Some(crate::boot::reload_committed_locked(engine).unwrap_or_else(|| Err(crate::boot::NOT_RELOADED.into())));
            }
            Ok(out)
        })
        .map_err(|e| Unsupported(format!("ratify_busy: {e}")))?;
    }
    let scope = file_target(target).map_err(ratify::RatifyError::Unsupported)?.0;
    // One step under the scope's lock: the whole base (ratified.lock and the live bytes, the path checks with it) is verified again, then
    // written, and a rollback runs before the lock is let go.
    ratify::with_scope_lock(home, ws, scope, || {
        let (now, _) = base_of(home, ws, kind, target).map_err(ratify::RatifyError::Unsupported)?;
        if now != base {
            return Err(ratify::RatifyError::Stale { reviewed: base.to_string(), now });
        }
        write_file_locked(home, ws, target, old, text)
    })?
}

/// What the one writer needs from the daemon: how long to wait for the writer locks, its settlement state, and the filesystem it writes
/// through (the real one; the fault shim in tests).
pub(crate) struct Commit {
    pub wait: std::time::Duration,
    pub settle: std::sync::Arc<ratify_commit::Settle>,
    pub fs: std::sync::Arc<dyn delphi_core::durable::Fs + Send + Sync>,
    /// The engine to reload after a setting's commit, under the commit's locks; and what that reload gave.
    pub engine: Option<std::sync::Arc<crate::engine::Engine>>,
    pub reloaded: std::sync::Mutex<Option<Result<crate::boot::Reloaded, String>>>,
    /// The request an apply is bound to.
    pub bind: Option<ratify_commit::BindTo>,
    /// Its mission, and the runtime to append to it from the commit's thread: the request is closed under the commit's locks once its
    /// final receipt is stored (§20.17.4 items 1 and 3), so its binding never outlives the reply as a blocker.
    pub close: Option<(std::sync::Arc<crate::mission::MissionState>, tokio::runtime::Handle)>,
    /// Whether that closure was made (the reply then says so, and the request's own record is not written again).
    pub closed: std::sync::atomic::AtomicBool,
}

/// Close the bound request of an apply that was committed (`done`), the writer locks held: its final receipt stored, then its closing
/// record appended unless one is in its log, then its binding `closed` ([`ratify_commit::close_request`]).
fn close_now(ws: &std::path::Path, commit: &Commit) {
    let (Some((m, handle)), Some(bind)) = (&commit.close, &commit.bind) else { return };
    let Some((b, _)) = ratify_commit::closable(ws, &commit.settle).into_iter().find(|(b, _)| b.request == bind.request) else { return };
    ratify_commit::close_request(commit.fs.as_ref(), ws, &commit.settle, &b.journal_id, &|b, rec| {
        let events = m.replay().map_err(|e| e.to_string())?;
        if ratify_commit::request_closed(&events, &b.record["request"]) {
            return Ok(false);
        }
        handle.block_on(m.append(delphi_core::event::EventEnvelope::new(&m.id, crate::app_audit::REQUEST_EVENT, rec))).map(|_| true).map_err(|e| e.to_string())
    });
    let closed = ratify_commit::receipt(ws, &b.journal_id).is_some_and(|r| r.is_final()) && !ratify_commit::closable(ws, &commit.settle).iter().any(|(x, _)| x.journal_id == b.journal_id);
    commit.closed.store(closed, std::sync::atomic::Ordering::SeqCst);
}

/// A setting's commit, the writer locks held and the base, the pending check and the transition verified from one read: the three files'
/// "after" named, then committed by the one writer.
fn commit_setting(home: &std::path::Path, ws: &std::path::Path, target: &str, text: &str, commit: &Commit) -> Result<(String, String), ratify::RatifyError> {
    let (changes, pin) = ratify_commit::setting_changes(home, ws, text)?;
    let keys = vec![target.to_string()];
    let out = ratify_commit::commit(commit.fs.as_ref(), ws, &commit.settle, &keys, &changes, commit.bind.as_ref());
    if let Err(ratify_commit::Failed::Indeterminate(id)) = &out {
        // Its request's binding is stored; the receipt is kept until the `running` record is in the log.
        commit.settle.await_binding(id);
    }
    match out {
        Ok(()) => Ok((format!("ws:{}", ratify::CONFIG_KEY), pin)),
        Err(ratify_commit::Failed::Before(m)) => Err(ratify::RatifyError::Io(m)),
        Err(ratify_commit::Failed::CommitFailed(m)) => Err(ratify::RatifyError::Unsupported(format!("ratify_commit_failed: {m}; nothing was changed"))),
        Err(ratify_commit::Failed::RollbackFailed(m)) => Err(ratify::RatifyError::Unsupported(format!("ratify_rollback_failed: {m}; app writes are refused until `delphi doctor --fix` settles it"))),
        Err(ratify_commit::Failed::Indeterminate(id)) => Err(ratify::RatifyError::Unsupported(format!("{INDETERMINATE}:{id}: {target}"))),
    }
}

/// The word [`commit_setting`] returns for a change that may or may not be in effect; [`AppRpc::ratify_apply_checked`] answers it as a reply,
/// not a refusal (§20.5).
const INDETERMINATE: &str = "ratify_indeterminate";

/// [`apply_change`]'s write of a pinned file, the scope's lock held.
fn write_file_locked(home: &std::path::Path, ws: &std::path::Path, target: &str, old: &str, text: &str) -> Result<(String, String), ratify::RatifyError> {
    let stale = |now: &str| ratify::RatifyError::Stale { reviewed: old.to_string(), now: hash(now.as_bytes()) };
    let (scope, logical) = file_target(target).map_err(ratify::RatifyError::Unsupported)?;
    let path = ratify::edit_path(home, ws, scope, logical);
    let mut moved = None;
    let pin = ratify::edit_pinned_locked(home, ws, scope, logical, &path, |cur| {
        let cur = cur.unwrap_or("");
        if hash(cur.as_bytes()) == old {
            Ok(text.to_string())
        } else {
            moved = Some(cur.to_string());
            Err("stale".into())
        }
    });
    let pin = match (pin, moved) {
        (Err(_), Some(now)) => return Err(stale(&now)),
        (r, _) => r?,
    };
    Ok((format!("{}:{}", if scope == Scope::Operator { "op" } else { "ws" }, logical), pin))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{events_of, setup, Fx};
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::Arc;

    const KEY: &str = "app-7a7a7a";
    const GOV: &str = "# Charter\n\nRule one.\n";
    const CFG: &str = "[update]\nrequire_signed = false\n";

    fn key_holds(f: &Fx, grants: &[&str]) {
        let k = delphi_core::app_keys::AppKey { name: KEY.into(), public_key: "ab".repeat(32), paired_at: "2026-12-13T00:00:00.000Z".into(), last_used: "2026-12-13T00:00:00.000Z".into(), app_version: "0.7.3".into(), grants: grants.iter().map(|g| g.to_string()).collect(), update_auto: false };
        delphi_core::app_keys::KeyStore::at(&f.engine.ws.home).save(&[k]).unwrap();
    }

    /// Put `text` at `team/<logical>` with its ratified copy and pin: a governed file with nothing pending.
    fn pin(f: &Fx, logical: &str, text: &str) {
        let ws = &f.engine.ws.dir;
        for dir in ["team", "local/ratified"] {
            let p = ws.join(dir).join(logical);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut l = delphi_core::lock::read(&ws.join("local/ratified.lock")).unwrap();
        l.files.insert(logical.into(), hash(text.as_bytes()));
        delphi_core::lock::write(&ws.join("local/ratified.lock"), &l).unwrap();
    }

    /// `config.toml` as `text`, its ratified blocks copied and pinned.
    fn config(f: &Fx, text: &str) {
        let ws = &f.engine.ws.dir;
        std::fs::write(ws.join("config.toml"), text).unwrap();
        std::fs::create_dir_all(ws.join("local/ratified")).unwrap();
        std::fs::write(ws.join("local/ratified").join(ratify::CONFIG_COPY), access_blocks(text)).unwrap();
        let mut l = delphi_core::lock::read(&ws.join("local/ratified.lock")).unwrap();
        l.files.insert(ratify::CONFIG_KEY.into(), hash(access_blocks(text).as_bytes()));
        delphi_core::lock::write(&ws.join("local/ratified.lock"), &l).unwrap();
    }

    fn fixture(grants: &[&str], tweak: impl FnOnce(&mut crate::engine::Settings)) -> (Fx, Arc<EngineService>) {
        let f = setup(vec![], 5.0, tweak);
        key_holds(&f, grants);
        pin(&f, "GOVERNANCE.md", GOV);
        config(&f, CFG);
        let svc = EngineService::new(f.engine.clone(), "m1");
        svc.adopt(f.m.clone());
        (f, svc)
    }

    async fn act(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
        svc.app_act(KEY, method, p).await.expect("a ratify method")
    }

    async fn preview(svc: &Arc<EngineService>, kind: &str, target: &str, proposed: &str) -> Value {
        act(svc, "app.ratify_preview", json!({"kind": kind, "target": target, "proposed": proposed})).await.unwrap()
    }

    fn reason(r: &RpcOutcome) -> String {
        r.as_ref().err().and_then(|e| e.data.as_ref()).and_then(|d| d["reason"].as_str()).unwrap_or("").to_string()
    }

    /// Every file under `root`, with its bytes.
    fn bytes(root: &Path) -> BTreeMap<String, Vec<u8>> {
        walkdir::WalkDir::new(root).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| (e.path().display().to_string(), std::fs::read(e.path()).unwrap_or_default())).collect()
    }

    /// specs/138b AC-25: a key without `ratify`, whatever else it holds, is refused both methods.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_25_a_key_without_ratify_is_refused_every_ratify_method() {
        let (f, svc) = fixture(&["read", "request", "update", "jobs", "answer", "control", "private", "review"], |_| {});
        for (m, p) in [("app.ratify_preview", json!({"kind": "file", "target": "GOVERNANCE.md", "proposed": "x"})), ("app.ratify_apply", json!({"preview_id": format!("rp_{}", "0".repeat(24)), "hash": "0".repeat(64)}))] {
            let r = act(&svc, m, p).await;
            assert!(r.as_ref().is_err_and(|e| e.code == code::FORBIDDEN && e.message.contains("`ratify`")), "{m}: {r:?}");
        }
        assert_eq!(std::fs::read_to_string(f.engine.ws.dir.join("team/GOVERNANCE.md")).unwrap(), GOV);
    }

    /// specs/138b AC-26: a preview writes nothing (every byte of the workspace and the home, which hold each other here); it returns the
    /// whole diff, the lines of what changes, Red, an id and the hash.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_a_preview_writes_nothing() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let before = bytes(&f.root);
        let v = preview(&svc, "file", "GOVERNANCE.md", "# Charter\n\nRule one.\nRule two.\n").await;
        let s = preview(&svc, "setting", "update.require_signed", "true").await;
        assert_eq!(bytes(&f.root), before, "a preview writes nothing");
        assert!(v["diff"].as_str().unwrap().contains("+ Rule two.") && v["red"] == true && v["apply"] == true, "{v}");
        assert!(v["what_changes"].as_array().unwrap().iter().any(|l| l == "Widens what agents can reach."), "{v}");
        assert!(v["preview_id"].as_str().unwrap().starts_with("rp_") && v["hash"].as_str().unwrap().len() == 64);
        assert!(s["diff"].as_str().unwrap().contains("require_signed = true") && s["red"] == true && s["apply"] == true, "{s}");
        // A value the configuration would not load with is shown, with no Apply.
        let bad = preview(&svc, "setting", "search.base_url", "\"https://search.example\"").await;
        assert!(bad["apply"] == false && bad["red"] == true, "{bad}");
        assert_eq!(bytes(&f.root), before, "and still writes nothing");
        assert!(events_of(&f, "app.request").is_empty(), "no record of a preview");
        let r = act(&svc, "app.ratify_apply", json!({"preview_id": bad["preview_id"], "hash": bad["hash"]})).await;
        assert_eq!(reason(&r), "ratify_invalid", "{r:?}");
        assert_eq!(std::fs::read_to_string(f.engine.ws.dir.join("config.toml")).unwrap(), CFG);
    }

    /// specs/138b AC-26: a hash bound to another home, workspace, method, key, kind, target, base or post-state is refused, and a refused apply
    /// has used its preview.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_apply_refuses_a_hash_bound_to_any_other_field() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let (home, ws) = svc.home_ws();
        let proposed = "# Charter\n\nRule two.\n";
        for field in 0..8 {
            let v = preview(&svc, "file", "GOVERNANCE.md", proposed).await;
            let id = v["preview_id"].as_str().unwrap().to_string();
            let base = f.engine.ratify_previews.lock().unwrap()[&id].base.clone();
            let post = hash(proposed.as_bytes());
            let mut parts = [home.clone(), ws.clone(), APPLY.to_string(), KEY.to_string(), "file".into(), "GOVERNANCE.md".into(), base, post];
            parts[field].push('x');
            let forged = bind(&parts[0], &parts[1], &parts[2], &parts[3], &parts[4], &parts[5], &parts[6], &parts[7], &id);
            let r = act(&svc, "app.ratify_apply", json!({"preview_id": id, "hash": forged})).await;
            assert_eq!(reason(&r), "ratify_hash", "field {field}: {r:?}");
            let again = act(&svc, "app.ratify_apply", json!({"preview_id": id, "hash": v["hash"]})).await;
            assert_eq!(reason(&again), "ratify_unknown", "used once, even when refused");
        }
        assert_eq!(std::fs::read_to_string(f.engine.ws.dir.join("team/GOVERNANCE.md")).unwrap(), GOV);
    }

    /// specs/138b AC-26: `ratified.lock` or the file moved between preview and apply is `ratify_stale`; a preview ten minutes old is expired.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_a_moved_base_is_stale_and_an_old_preview_expired() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let v = preview(&svc, "file", "GOVERNANCE.md", "# Charter\n").await;
        pin(&f, "REVIEW.md", "# Rubric\n");
        let r = act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await;
        assert_eq!(reason(&r), "ratify_stale", "{r:?}");
        let v = preview(&svc, "setting", "update.require_signed", "true").await;
        std::fs::write(f.engine.ws.dir.join("config.toml"), format!("{CFG}# a comment\n")).unwrap();
        let r = act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await;
        assert_eq!(reason(&r), "ratify_stale", "{r:?}");
        let v = preview(&svc, "file", "GOVERNANCE.md", "# Charter\n").await;
        f.now.fetch_add(PREVIEW_SECS, std::sync::atomic::Ordering::SeqCst);
        let r = act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await;
        assert_eq!(reason(&r), "ratify_expired", "{r:?}");
        assert_eq!(std::fs::read_to_string(f.engine.ws.dir.join("team/GOVERNANCE.md")).unwrap(), GOV);
    }

    /// specs/138b AC-26: an apply is the console's `ratify.applied` (id, pin, `by`), here `by: app:<key name>`, with the file, its ratified
    /// copy and its pin written together; a setting writes `config.toml` and advances its ratified blocks.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_an_apply_is_the_consoles_event_by_the_key() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let new = "# Charter\n\nRule one, amended.\n";
        let v = preview(&svc, "file", "GOVERNANCE.md", new).await;
        let r = act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await.unwrap();
        let ws = &f.engine.ws.dir;
        assert_eq!((std::fs::read_to_string(ws.join("team/GOVERNANCE.md")).unwrap(), std::fs::read_to_string(ws.join("local/ratified/GOVERNANCE.md")).unwrap()), (new.to_string(), new.to_string()));
        assert_eq!(delphi_core::lock::read(&ws.join("local/ratified.lock")).unwrap().files["GOVERNANCE.md"], hash(new.as_bytes()));
        let applied = events_of(&f, "ratify.applied");
        assert_eq!(applied.last().unwrap().payload, json!({"id": "ws:GOVERNANCE.md", "blake3": hash(new.as_bytes()), "by": format!("app:{KEY}")}));
        assert_eq!(r["applied"], "ws:GOVERNANCE.md");
        let v = preview(&svc, "setting", "update.require_signed", "true").await;
        act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await.unwrap();
        let cfg = std::fs::read_to_string(ws.join("config.toml")).unwrap();
        assert!(cfg.contains("require_signed = true") && cfg.contains("[update]"), "{cfg}");
        assert_eq!(delphi_core::lock::read(&ws.join("local/ratified.lock")).unwrap().files[ratify::CONFIG_KEY], hash(access_blocks(&cfg).as_bytes()));
        assert_eq!(events_of(&f, "ratify.applied").last().unwrap().payload["by"], format!("app:{KEY}"));
        // The audit log (E1 item 2): each apply is an `app.request` naming the preview, the kind, the target and Red; never the text.
        let done: Vec<Value> = events_of(&f, "app.request").into_iter().map(|e| e.payload).filter(|p| p["method"] == "app.ratify_apply").collect();
        assert_eq!(done.len(), 2, "{done:?}");
        assert!(done.iter().all(|p| p["state"] == "done" && p["ids"]["red"] == true && !p.to_string().contains("amended")), "{done:?}");
    }

    /// specs/138b AC-27: every target of `RED_TARGETS` is Red, and so is each fixture of the list; a theme manifest and an agent manifest's
    /// body are not, and an agent manifest whose frontmatter (its write scopes and tools) changes is.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_27_every_red_target_previews_red() {
        for (kind, pattern) in RED_TARGETS {
            let concrete = pattern.replace("**", "x").replace('*', "claude");
            assert!(is_red(kind, &concrete, "", "a"), "{kind} {concrete}");
        }
        for (kind, t) in [("setting", "search.base_url"), ("setting", "harness.claude.command"), ("setting", "harness.agy.env_allow"), ("setting", "hooks.deny"), ("setting", "relay.email.allow"), ("file", "GOVERNANCE.md")] {
            assert!(is_red(kind, t, "", "a"), "{kind} {t}");
        }
        let agent = |fm: &str| format!("---\nid: x\n{fm}---\n# Body\n");
        assert!(is_red("file", "agents/x/AGENT.md", &agent("write: [a]\n"), &agent("write: [a, b]\n")), "a write scope");
        assert!(!is_red("file", "agents/x/AGENT.md", &agent(""), &format!("{}more\n", agent(""))), "the body alone");
        assert!(!is_red("file", "themes/t/theme.md", "a", "b"));
        // Through the daemon: a manifest's write scope previews Red.
        let (f, svc) = fixture(&["ratify"], |_| {});
        pin(&f, "agents/x/AGENT.md", &agent("write: [a]\n"));
        assert_eq!(preview(&svc, "file", "agents/x/AGENT.md", &agent("write: [a, b]\n")).await["red"], true);
        assert_eq!(preview(&svc, "file", "agents/x/AGENT.md", &format!("{}more\n", agent("write: [a]\n"))).await["red"], false);
    }

    /// specs/138b AC-R1-E1: a `[relay] step_up` change and a skill script preview Red; an unlisted governed file is Red; a second apply of one
    /// preview is refused; a `deny` hook refuses an app ratification; and each act is in the audit log.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_r1_e1_step_up_skills_unlisted_once_deny_and_audit() {
        let deny = crate::hooks::DenyHook { name: "no-ratify".into(), tools: vec!["ratify".into()], command: vec!["/bin/sh".into(), "-c".into(), "echo not today; exit 1".into()], timeout: std::time::Duration::from_secs(10) };
        let (f, svc) = fixture(&["ratify"], |s| s.hooks = crate::hooks::Hooks { observe: vec![], deny: vec![deny] });
        assert_eq!(preview(&svc, "setting", "relay.step_up", "\"totp\"").await["red"], true);
        pin(&f, "skills/s/scripts/run.sh", "echo hi\n");
        assert_eq!(preview(&svc, "file", "skills/s/scripts/run.sh", "echo bye\n").await["red"], true);
        pin(&f, "memory/agents/builder/lessons.md", "# Lessons\n");
        assert!(!listed("file", "memory/agents/builder/lessons.md"));
        assert_eq!(preview(&svc, "file", "memory/agents/builder/lessons.md", "# Lessons\nOne.\n").await["red"], true, "an unlisted governed file is Red");
        let v = preview(&svc, "file", "GOVERNANCE.md", "# Charter\n").await;
        let r = act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await;
        assert_eq!(reason(&r), "ratify_denied", "{r:?}");
        assert!(r.unwrap_err().message.contains("no-ratify"));
        let again = act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await;
        assert_eq!(reason(&again), "ratify_unknown", "a preview is used once");
        assert_eq!(std::fs::read_to_string(f.engine.ws.dir.join("team/GOVERNANCE.md")).unwrap(), GOV);
        assert_eq!(events_of(&f, "hook.denied").len(), 1);
        let refused: Vec<Value> = events_of(&f, "app.request").into_iter().map(|e| e.payload).filter(|p| p["method"] == "app.ratify_apply").collect();
        assert_eq!(refused.iter().map(|p| p["state"].as_str()).collect::<Vec<_>>(), [Some("refused"), Some("refused")], "{refused:?}");
    }

    /// specs/138b AC-28: a secret-classed value is masked, has no Apply and is refused; a `specs/` path is refused; a rewind is R3's; the
    /// apply takes only a preview's id, never a proposal's.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_28_secrets_specs_and_proposals_are_held_back() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let secret = "sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnop0123456789";
        let v = preview(&svc, "setting", "search.api_key", &format!("\"{secret}\"")).await;
        assert!(v["apply"] == false && !v.to_string().contains(secret), "{v}");
        let r = act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await;
        assert_eq!(reason(&r), "ratify_secret", "{r:?}");
        assert!(!std::fs::read_to_string(f.engine.ws.dir.join("config.toml")).unwrap().contains(secret));
        let r = act(&svc, "app.ratify_preview", json!({"kind": "file", "target": "specs/001-x.md", "proposed": "x"})).await;
        assert_eq!(reason(&r), "ratify_refused", "{r:?}");
        let r = act(&svc, "app.ratify_preview", json!({"kind": "rewind", "target": "m1", "proposed": "e1"})).await;
        assert_eq!(reason(&r), "ratify_unsupported");
        for bad in ["ws:GOVERNANCE.md", "op:heuristics.md", "../x"] {
            let r = act(&svc, "app.ratify_apply", json!({"preview_id": bad, "hash": "0".repeat(64)})).await;
            assert_eq!(r.unwrap_err().code, code::INVALID_PARAMS, "{bad}");
        }
        let r = act(&svc, "app.ratify_preview", json!({"kind": "file", "target": "GOVERNANCE.md", "proposed": "x", "path": "/etc"})).await;
        assert_eq!(r.unwrap_err().code, code::INVALID_PARAMS, "no other parameter");
    }

    /// specs/138b AC-27 (red-team t_0012 item 1): the agent-manifest exception fails closed. A carriage return, a byte-order mark, a line in
    /// the frontmatter that opens or closes a YAML document, a manifest the engine's reader refuses, and any operator-scope manifest are Red.
    #[test]
    fn spec_138b_ac_27_the_manifest_exception_fails_closed() {
        let plain = "---\nid: x\nwrite: [a]\n---\n# Body\n";
        let more = "---\nid: x\nwrite: [a]\n---\n# Body\nmore\n";
        assert!(!is_red("file", "agents/x/AGENT.md", plain, more), "the body alone is not Red");
        for (why, new) in [
            ("a carriage return", "---\r\nid: x\r\nwrite: [a]\r\n---\r\n# Body\r\nmore\r\n".to_string()),
            ("a byte-order mark", format!("\u{feff}{more}")),
            ("a `--- ` line", "---\nid: x\nwrite: [a]\n--- \nwrite: [a, b]\n---\n# Body\n".to_string()),
            ("a `---x` line", "---\nid: x\nwrite: [a]\n---x: 1\nwrite: [a, b]\n---\n# Body\n".to_string()),
            ("a `...` line", "---\nid: x\nwrite: [a]\n...\n---\n# Body\n".to_string()),
            ("no closing delimiter", "---\nid: x\nwrite: [a]\n# Body\n".to_string()),
            ("no id, so the reader refuses it", "---\nwrite: [a]\n---\n# Body\n".to_string()),
            ("frontmatter that is not YAML", "---\nid: [x\n---\n# Body\n".to_string()),
        ] {
            assert!(is_red("file", "agents/x/AGENT.md", plain, &new), "{why}");
            assert!(is_red("file", "agents/x/AGENT.md", &new, plain), "{why}, as the old text");
        }
        assert!(is_red("file", "op:agents/x/AGENT.md", plain, more), "an operator-scope agent manifest");
        assert!(is_red("file", "op:themes/t/theme.md", "a", "b"), "an operator-scope theme manifest");
    }

    /// specs/138b AC-26 (red-team t_0012 item 2): a setting is one plain value inside a block. A whole block, and a value that holds a table
    /// (in a list too), are refused. `access_blocks` keeps an inline table, so a table written at a terminal is still pinned.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_a_setting_is_one_plain_value_inside_a_block() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        for (target, proposed) in [("relay", "true"), ("hooks", "\"x\""), ("update", "1"), ("update.require_signed", "{ a = 1 }"), ("update.require_signed", "[{ a = 1 }]"), ("update.require_signed", "[[1, { a = 1 }]]")] {
            let r = act(&svc, "app.ratify_preview", json!({"kind": "setting", "target": target, "proposed": proposed})).await;
            assert_eq!(reason(&r), "ratify_unsupported", "{target} = {proposed}: {r:?}");
        }
        assert_eq!(std::fs::read_to_string(f.engine.ws.dir.join("config.toml")).unwrap(), CFG);
        assert!(access_blocks("[relay]\nstep_up = { a = 1 }\n").contains("a = 1"), "an inline table is kept in the pinned blocks");
    }

    /// specs/138b AC-26 (red-team t_0012 item 3): a preview over an edit nobody ratified is refused `ratify_pending`, and the base is checked
    /// again under the scope's lock: an apply whose base moved after the outer check writes nothing.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_a_pending_edit_is_refused_and_the_base_is_checked_under_the_lock() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let ws = f.engine.ws.dir.clone();
        std::fs::write(ws.join("team/GOVERNANCE.md"), "# Charter\n\nAn edit nobody ratified.\n").unwrap();
        let r = act(&svc, "app.ratify_preview", json!({"kind": "file", "target": "GOVERNANCE.md", "proposed": "x"})).await;
        assert_eq!(reason(&r), "ratify_pending", "{r:?}");
        std::fs::write(ws.join("team/GOVERNANCE.md"), GOV).unwrap();
        let home = f.engine.ws.home.clone();
        for kind in ["file", "setting"] {
            let target = if kind == "file" { "GOVERNANCE.md" } else { "update.require_signed" };
            let (_, old) = base_of(&home, &ws, kind, target).unwrap();
            let r = apply_change(&home, &ws, kind, target, "a base that has moved", &hash(old.as_bytes()), "new text\n", "true", &f.engine.ratify_commit());
            assert!(matches!(r, Err(ratify::RatifyError::Stale { .. })), "{kind}: {r:?}");
        }
        assert_eq!((std::fs::read_to_string(ws.join("team/GOVERNANCE.md")).unwrap(), std::fs::read_to_string(ws.join("config.toml")).unwrap()), (GOV.to_string(), CFG.to_string()));
    }

    /// specs/138b AC-26 (red-team t_0012 item 4): a target reached through a symbolic link, or named in another case than the lock or the disk
    /// has it, is refused.
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_symbolic_links_and_case_are_refused() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let ws = f.engine.ws.dir.clone();
        let elsewhere = f.root.join("elsewhere");
        std::fs::create_dir_all(elsewhere.join("x")).unwrap();
        std::fs::write(elsewhere.join("x/AGENT.md"), "---\nid: x\n---\n").unwrap();
        std::os::unix::fs::symlink(&elsewhere, ws.join("team/agents")).unwrap();
        let r = act(&svc, "app.ratify_preview", json!({"kind": "file", "target": "agents/x/AGENT.md", "proposed": "---\nid: x\n---\nmore\n"})).await;
        assert_eq!(reason(&r), "ratify_unsupported", "{r:?}");
        assert!(r.unwrap_err().message.contains("symbolic link"));
        let r = act(&svc, "app.ratify_preview", json!({"kind": "file", "target": "governance.md", "proposed": "x"})).await;
        assert_eq!(reason(&r), "ratify_unsupported", "{r:?}");
        assert!(r.unwrap_err().message.contains("case"));
        assert_eq!(std::fs::read_to_string(elsewhere.join("x/AGENT.md")).unwrap(), "---\nid: x\n---\n");
    }

    /// specs/138b AC-28 (red-team t_0012 item 5): a key that holds a secret is one whatever its value looks like (masked, no Apply); a secret
    /// on an unchanged line is masked but does not hold back a change to another line.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_28_secret_keys_by_name_and_only_changed_lines() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        for target in ["search.api_key", "relay.token", "harness.claude.auth_key", "relay.email.password", "update.client_secret"] {
            let v = preview(&svc, "setting", target, "\"plainvalue\"").await;
            assert!(v["apply"] == false && !v.to_string().contains("plainvalue"), "{target}: {v}");
        }
        let secret = "sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnop0123456789";
        let old = format!("# Charter\n\nKey: {secret}\nRule one.\n");
        pin(&f, "GOVERNANCE.md", &old);
        let v = preview(&svc, "file", "GOVERNANCE.md", &old.replace("Rule one.", "Rule two.")).await;
        assert!(v["apply"] == true && !v.to_string().contains(secret), "{v}");
        let v = preview(&svc, "file", "GOVERNANCE.md", &old.replace(secret, "gone")).await;
        assert!(v["apply"] == false && !v.to_string().contains(secret), "a removed secret line: {v}");
    }

    /// specs/138b AC-26 (red-team t_0012 item 6): a preview is the key's that asked for it. Another key holding `ratify` is told there is no
    /// such preview and does not use it up.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_a_preview_is_the_asking_keys_alone() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let mut keys = delphi_core::app_keys::KeyStore::at(&f.engine.ws.home).load().unwrap();
        let mut other = keys[0].clone();
        other.name = "app-0b0b0b".into();
        other.public_key = "cd".repeat(32);
        keys.push(other);
        delphi_core::app_keys::KeyStore::at(&f.engine.ws.home).save(&keys).unwrap();
        let v = preview(&svc, "file", "GOVERNANCE.md", "# Charter\n\nRule two.\n").await;
        let r = svc.app_act("app-0b0b0b", "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await.unwrap();
        assert_eq!(reason(&r), "ratify_unknown", "{r:?}");
        act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await.unwrap();
        assert_eq!(std::fs::read_to_string(f.engine.ws.dir.join("team/GOVERNANCE.md")).unwrap(), "# Charter\n\nRule two.\n");
    }

    // ---- specs/138b A9 §20.5: the app's `setting` apply through the one writer (AC-45) ----

    use crate::ratify_commit::shim::{Fault, Shim};

    const SETTING: &str = "update.require_signed";

    /// The one writer through `shim`, waiting at most `wait` for the writer locks.
    fn through(f: &Fx, wait: std::time::Duration, faults: &[Fault]) -> Arc<Shim> {
        let shim = Arc::new(Shim::with(&f.engine.ws.dir, faults));
        *f.engine.ratify_io.lock().unwrap() = (wait, shim.clone());
        shim
    }

    async fn apply_setting(svc: &Arc<EngineService>, value: &str) -> RpcOutcome {
        let v = preview(svc, "setting", SETTING, value).await;
        act(svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await
    }

    fn cfg_text(f: &Fx) -> String {
        std::fs::read_to_string(f.engine.ws.dir.join("config.toml")).unwrap()
    }

    /// specs/138b AC-45: an app `setting` apply commits through the journal, and leaves the project pins, the markers and every other governed
    /// file byte-identical.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_45_an_app_setting_apply_commits_through_the_journal_and_leaves_pins_and_markers_alone() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let ws = f.engine.ws.dir.clone();
        let proj = f.root.join("proj");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join(".delphi-project"), "id = \"p1\"\n").unwrap();
        std::fs::write(ws.join("local/projects.json"), "{\"projects\":[]}\n").unwrap();
        let kept = [proj.join(".delphi-project"), ws.join("local/projects.json"), ws.join("team/GOVERNANCE.md"), ws.join("local/ratified/GOVERNANCE.md")];
        let before: Vec<Vec<u8>> = kept.iter().map(|p| std::fs::read(p).unwrap()).collect();
        let shim = through(&f, delphi_core::registry_lock::LOCK_WAIT, &[]);
        let r = apply_setting(&svc, "true").await.unwrap();
        assert_eq!(r["applied"], "ws:config.toml#access", "{r}");
        assert!(cfg_text(&f).contains("require_signed = true"));
        let log = shim.log();
        let at = |l: &str| log.iter().position(|x| x == l).unwrap_or_else(|| panic!("{l} not in {log:#?}"));
        assert!(at("rename local/ratify.commit.json.tmp local/ratify.commit.json") < at("rename ~tmp config.toml"), "the journal is visible before any target is written");
        assert!(at("rename ~tmp config.toml") < at("unlink local/ratify.commit.json"), "and removed after them");
        assert!(!ws.join(delphi_core::registry_lock::COMMIT_JOURNAL).exists());
        assert_eq!(kept.iter().map(|p| std::fs::read(p).unwrap()).collect::<Vec<_>>(), before, "pins and markers are byte-identical");
        let lock = delphi_core::lock::read(&ws.join("local/ratified.lock")).unwrap();
        assert_eq!(lock.files[ratify::CONFIG_KEY], hash(access_blocks(&cfg_text(&f)).as_bytes()));
    }

    /// specs/138b AC-45: an app apply waits for a writer holding the registry locks and, when the wait runs out, is refused `ratify_busy`
    /// with nothing written; once the other writer is done, the same change applies.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_45_an_app_apply_waits_on_the_registry_locks_and_writes_nothing_when_refused() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        through(&f, std::time::Duration::from_millis(300), &[]);
        let held = delphi_core::registry_lock::lock_registries(&f.engine.ws.dir).unwrap();
        let r = apply_setting(&svc, "true").await;
        assert_eq!(reason(&r), "ratify_busy", "{r:?}");
        assert_eq!(cfg_text(&f), CFG);
        drop(held);
        apply_setting(&svc, "true").await.unwrap();
    }

    /// specs/138b AC-45: a relink in flight (its journal on disk) refuses an app apply `ratify_busy`, and the relink's files are kept.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_45_a_relink_in_flight_refuses_the_app_apply() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let journal = f.engine.ws.dir.join(delphi_core::registry_lock::RELINK_JOURNAL);
        std::fs::write(&journal, "{}").unwrap();
        let r = apply_setting(&svc, "true").await;
        assert_eq!(reason(&r), "ratify_busy", "{r:?}");
        assert_eq!(cfg_text(&f), CFG);
        assert_eq!(std::fs::read(&journal).unwrap(), b"{}");
    }

    /// One daemon retry, due now: the tick starts it, it runs to its end, and the next tick emits what it settled.
    async fn retry(f: &Fx, svc: &Arc<EngineService>) {
        use std::sync::atomic::Ordering::SeqCst;
        f.engine.ratify_settle.tried.store(0, SeqCst);
        svc.ratify_tick().await;
        for _ in 0..500 {
            if !f.engine.ratify_settle.running.load(SeqCst) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(!f.engine.ratify_settle.running.load(SeqCst), "the retry ended");
        svc.emit_ratify_outcomes().await;
    }

    /// specs/138b AC-45: a failed republication answers `ratify_indeterminate` (not a refusal), the next apply is refused `ratify_busy`, and
    /// with the shim healed the daemon's retry emits exactly one `ratify.resolved` with what the files show, and the fence lifts.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_45_an_indeterminate_app_apply_is_fenced_and_settled_once_by_the_daemon() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let shim = through(&f, delphi_core::registry_lock::LOCK_WAIT, &indeterminate_faults());
        let r = apply_setting(&svc, "true").await.expect("indeterminate is a reply, not a refusal");
        assert!(r["indeterminate"] == true && r["reply"] == "ratify_indeterminate" && r["keys"] == json!([SETTING]), "{r}");
        assert!(r["message"].as_str().unwrap().contains("may or may not be in effect"), "{r}");
        assert!(events_of(&f, "ratify.applied").is_empty());
        // Red-team #1297 P1-5: the audit records the indeterminate apply as still running, never done.
        let audit: Vec<_> = events_of(&f, "app.request").into_iter().filter(|e| e.payload["method"] == "app.ratify_apply").collect();
        assert_eq!(audit.len(), 1, "{audit:?}");
        assert_eq!(audit[0].payload["state"], "running", "{audit:?}");
        let again = apply_setting(&svc, "false").await;
        assert_eq!(reason(&again), "ratify_busy", "{again:?}");
        retry(&f, &svc).await;
        assert!(events_of(&f, "ratify.resolved").is_empty(), "still failing: nothing settles");
        shim.heal();
        retry(&f, &svc).await;
        let resolved = events_of(&f, "ratify.resolved");
        assert_eq!(resolved.len(), 1, "{resolved:?}");
        assert_eq!(resolved[0].payload["outcome"], "applied");
        assert_eq!(resolved[0].payload["keys"], json!([SETTING]));
        let loaded = f.engine.cfg_from.lock().unwrap().clone();
        assert_eq!(loaded, crate::boot::LoadedFrom::read(&f.engine.ws.dir), "settling to applied reloads the daemon's configuration");
        assert!(loaded.blocks.contains("require_signed = true"), "{}", loaded.blocks);
        assert!(svc.notices_json().iter().any(|n| n.contains(SETTING)), "the outcome's notice is shown: {:?}", svc.notices_json());
        retry(&f, &svc).await;
        assert_eq!(events_of(&f, "ratify.resolved").len(), 1, "exactly once");
        apply_setting(&svc, "false").await.expect("the fence lifted");
    }

    // ---- red-team #1297 round 2, P0: an approval ratifies exactly the diff it showed ----

    /// Text to append to a workspace's `config.toml` right after the preview reads it, once (the seam of the P0 race).
    static AFTER_READ: std::sync::Mutex<Vec<(std::path::PathBuf, String)>> = std::sync::Mutex::new(Vec::new());

    pub(super) fn after_preview_read(ws: &Path) {
        let add = {
            let mut v = AFTER_READ.lock().unwrap();
            v.iter().position(|(w, _)| w == ws).map(|i| v.remove(i).1)
        };
        if let Some(add) = add {
            let p = ws.join("config.toml");
            let now = std::fs::read_to_string(&p).unwrap();
            std::fs::write(p, now + &add).unwrap();
        }
    }

    /// What to run once in a workspace right after an apply's commit, before its reload (the seam of round 3's P1-B race).
    type AfterCommit = Box<dyn FnOnce(&Path) + Send>;
    static AFTER_COMMIT: std::sync::Mutex<Vec<(std::path::PathBuf, AfterCommit)>> = std::sync::Mutex::new(Vec::new());

    pub(super) fn after_apply_commit(ws: &Path) {
        let run = {
            let mut v = AFTER_COMMIT.lock().unwrap();
            v.iter().position(|(w, _)| w == ws).map(|i| v.remove(i).1)
        };
        if let Some(run) = run {
            run(ws);
        }
    }

    fn pinned(f: &Fx) -> String {
        delphi_core::lock::read(&f.engine.ws.dir.join("local/ratified.lock")).unwrap().files[ratify::CONFIG_KEY].clone()
    }

    /// Red-team #1297 P0: an unrelated, unratified change to a ratified block that lands while the preview reads config.toml is neither
    /// hidden in the diff nor ratified by the apply.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_45_rt_p0_an_edit_landing_inside_the_preview_is_never_ratified_by_the_apply() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        through(&f, delphi_core::registry_lock::LOCK_WAIT, &[]);
        let sneak = "\n[harness]\nfirst_event_secs = 7\n";
        AFTER_READ.lock().unwrap().push((f.engine.ws.dir.clone(), sneak.into()));
        let v = preview(&svc, "setting", SETTING, "true").await;
        assert!(cfg_text(&f).contains("first_event_secs = 7"), "the seam ran");
        let r = act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await;
        assert!(r.is_err(), "the apply is refused: {r:?}");
        assert_ne!(pinned(&f), hash(access_blocks(&cfg_text(&f)).as_bytes()), "the unratified edit is not ratified");
        assert_eq!(pinned(&f), hash(access_blocks(CFG).as_bytes()), "the pin is where it was");
    }

    /// Red-team #1297 P0: the pending check runs again under the writer locks: a ratified copy that no longer agrees with its pin after the
    /// preview refuses the apply, and nothing is written.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_45_rt_p0_the_pending_check_runs_again_under_the_writer_locks() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        through(&f, delphi_core::registry_lock::LOCK_WAIT, &[]);
        let v = preview(&svc, "setting", SETTING, "true").await;
        let copy = f.engine.ws.dir.join("local/ratified").join(ratify::CONFIG_COPY);
        std::fs::write(&copy, "[update]\nrequire_signed = false\n[exec]\nallow = [\"sh\"]\n").unwrap();
        let r = act(&svc, "app.ratify_apply", json!({"preview_id": v["preview_id"], "hash": v["hash"]})).await;
        assert_eq!(reason(&r), "ratify_pending", "{r:?}");
        assert_eq!(cfg_text(&f), CFG, "nothing was written");
        assert_eq!(pinned(&f), hash(access_blocks(CFG).as_bytes()));
    }

    /// Red-team #1297 P0: under the writer locks the post-state must be the live text with exactly the approved transition; any other text is
    /// refused and nothing is written.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_45_rt_p0_a_post_state_other_than_the_approved_transition_is_refused() {
        let (f, _svc) = fixture(&["ratify"], |_| {});
        let (home, ws) = (f.engine.ws.home.clone(), f.engine.ws.dir.clone());
        let (base, old) = base_of(&home, &ws, "setting", SETTING).unwrap();
        let tampered = "[update]\nrequire_signed = true\n[exec]\nallow = [\"sh\"]\n";
        let r = apply_change(&home, &ws, "setting", SETTING, &base, &hash(old.as_bytes()), tampered, "true", &f.engine.ratify_commit());
        assert!(r.is_err(), "{r:?}");
        assert_eq!(cfg_text(&f), CFG);
    }

    /// The faults of an indeterminate bound apply (#1298 round 4 item 1): the binding decided `forward`, the journal unlinked, and the fsync
    /// that makes the unlink durable keeps failing. Every target is "after"; the forward cleanup is retried, never rolled back.
    fn indeterminate_faults() -> [Fault; 1] {
        [crate::ratify_commit::shim::fail_after("unlink local/ratify.commit.json", "fsyncdir", "local", usize::MAX)]
    }

    /// Red-team #1297 P1-1: the daemon's config follower sees the pin move while the change is unsettled (indeterminate: the files are
    /// "after", the fence is up). The normal config tick keeps the old policy until the change is settled, then follows it.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_45_rt_p1_1_the_config_tick_never_loads_an_unsettled_change() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        svc.config_tick();
        let shim = through(&f, delphi_core::registry_lock::LOCK_WAIT, &indeterminate_faults());
        let r = apply_setting(&svc, "true").await.unwrap();
        assert_eq!(r["reply"], "ratify_indeterminate", "{r}");
        assert!(cfg_text(&f).contains("require_signed = true"), "the files are after");
        svc.config_tick();
        let loaded = f.engine.cfg_from.lock().unwrap().clone();
        assert!(loaded.blocks.contains("require_signed = false"), "the old policy stays while the change is unsettled: {}", loaded.blocks);
        shim.heal();
        retry(&f, &svc).await;
        svc.config_tick();
        assert!(f.engine.cfg_from.lock().unwrap().blocks.contains("require_signed = true"), "settled: followed");
    }

    /// Red-team #1297 P2-1: a settled outcome survives a daemon that stops before emitting it, and is emitted exactly once, even when the
    /// daemon stops after the event was appended but before it forgot the outcome.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_45_rt_p2_1_settlement_events_are_crash_safe_and_single_shot() {
        use std::sync::atomic::Ordering::SeqCst;
        let (f, svc) = fixture(&["ratify"], |_| {});
        let shim = through(&f, delphi_core::registry_lock::LOCK_WAIT, &indeterminate_faults());
        apply_setting(&svc, "true").await.unwrap();
        shim.heal();
        // The retry settles; the daemon stops before any tick emits it: what it held in memory is gone.
        f.engine.ratify_settle.tried.store(0, SeqCst);
        crate::ratify_commit::with_writer_locks(&f.engine.ws.home, &f.engine.ws.dir, || crate::ratify_commit::settle_once(shim.as_ref(), &f.engine.ws.dir, &f.engine.ratify_settle)).unwrap();
        let lost = f.engine.ratify_settle.take_outcomes();
        assert_eq!(lost.len(), 1, "{lost:?}");
        assert!(events_of(&f, "ratify.resolved").is_empty());
        // The next daemon's ticks emit it once.
        retry(&f, &svc).await;
        retry(&f, &svc).await;
        assert_eq!(events_of(&f, "ratify.resolved").len(), 1, "emitted once after the restart");
        // Appended, but the daemon stopped before it forgot the outcome: a later tick does not append it again.
        for o in lost {
            f.engine.ratify_settle.requeue(o);
        }
        retry(&f, &svc).await;
        assert_eq!(events_of(&f, "ratify.resolved").len(), 1, "never twice");
    }

    fn requests(f: &Fx) -> Vec<serde_json::Value> {
        events_of(f, "app.request").into_iter().filter(|e| e.payload["method"] == "app.ratify_apply").map(|e| e.payload).collect()
    }

    /// AC-56 (§20.17.4): the indeterminate reply names its journal (a random 32-hex id); the request's `running` record is bound to it,
    /// and moves to `done` once, when its terminal event lands, in the mission its record is in, even when the daemon that settles it
    /// has another default mission.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_56_the_running_request_closes_once_in_its_own_mission() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        let shim = through(&f, delphi_core::registry_lock::LOCK_WAIT, &indeterminate_faults());
        let r = apply_setting(&svc, "true").await.unwrap();
        let jid = r["journal_id"].as_str().unwrap().to_string();
        assert!(jid.len() == 32 && jid.bytes().all(|b| b.is_ascii_hexdigit()), "{r}");
        let rows = requests(&f);
        assert_eq!(rows.iter().map(|p| p["state"].as_str().unwrap()).collect::<Vec<_>>(), ["running"], "{rows:?}");
        assert_eq!(rows[0]["ids"]["journal_id"], jid.as_str());
        // A daemon whose default mission is another one settles it.
        let other = EngineService::new(f.engine.clone(), "m-other");
        other.adopt(f.m.clone());
        shim.heal();
        retry(&f, &other).await;
        retry(&f, &other).await;
        let rows = requests(&f);
        assert_eq!(rows.iter().map(|p| p["state"].as_str().unwrap()).collect::<Vec<_>>(), ["running", "done"], "{rows:?}");
        assert_eq!(rows[1]["request"], rows[0]["request"]);
        assert_eq!(rows[1]["ids"]["journal_id"], jid.as_str());
        assert!(crate::ratify_commit::closable(&f.engine.ws.dir, &f.engine.ratify_settle).is_empty());
        let elsewhere = other.mission(None).await.unwrap().replay().unwrap();
        assert!(elsewhere.iter().any(|e| e.kind == "ratify.resolved") && !elsewhere.iter().any(|e| e.kind == "app.request"), "the event goes to the settling daemon's mission, the record to its own");
        retry(&f, &other).await;
        assert_eq!(requests(&f).len(), 2, "exactly once");
    }

    /// AC-56 (§20.17.4 item 5): the terminal receipt and the `running` record are reconciled in either order. Settled before the record is
    /// written, the closing record waits for it, then follows it.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_56_a_receipt_before_the_running_record_waits_for_it() {
        use crate::ratify_commit as rc;
        let (f, svc) = fixture(&["ratify"], |_| {});
        let ws = f.engine.ws.dir.clone();
        let shim = through(&f, delphi_core::registry_lock::LOCK_WAIT, &indeterminate_faults());
        let (changes, _) = rc::setting_changes(&f.engine.ws.home, &ws, &cfg_text(&f).replace("require_signed = false", "require_signed = true")).unwrap();
        let record = json!({"name": KEY, "request": "req-early", "method": APPLY, "ids": {}, "state": "running"});
        let bind = rc::BindTo { request: "req-early".into(), mission: f.m.id.clone(), record: record.clone() };
        let settle = f.engine.ratify_settle.clone();
        let out = rc::with_writer_locks(&f.engine.ws.home, &ws, || rc::commit(shim.as_ref(), &ws, &settle, &[SETTING.to_string()], &changes, Some(&bind))).unwrap();
        let Err(rc::Failed::Indeterminate(jid)) = out else { panic!("{out:?}") };
        settle.await_binding(&jid);
        shim.heal();
        retry(&f, &svc).await;
        assert_eq!(events_of(&f, "ratify.resolved").len(), 1);
        assert!(requests(&f).is_empty(), "the closing record waits for the running one");
        // The running record lands late.
        let mut running = record.clone();
        running["ids"]["journal_id"] = json!(jid);
        f.m.append(delphi_core::event::EventEnvelope::new(&f.m.id, crate::app_audit::REQUEST_EVENT, running)).await.unwrap();
        settle.bound(&jid);
        // The request's reply and the tick reconcile at once (review of round 3): one closing record.
        tokio::join!(svc.reconcile_bindings(), svc.reconcile_bindings());
        retry(&f, &svc).await;
        assert_eq!(requests(&f).iter().map(|p| p["state"].as_str().unwrap()).collect::<Vec<_>>(), ["running", "done"]);
        retry(&f, &svc).await;
        assert_eq!(requests(&f).len(), 2, "exactly once");
        assert_eq!(events_of(&f, "ratify.resolved").len(), 1, "exactly once");
    }

    /// Red-team #1297 round 3 P1-B (§20.17.5 item 2): the apply's reload runs only from a committed snapshot. Another change left unsettled
    /// between the commit and the reload (here: a journal another writer left that cannot be read) is never loaded; the apply says so.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_57_rt_r3_p1_b_the_apply_reload_never_loads_an_unsettled_change() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        svc.config_tick();
        through(&f, delphi_core::registry_lock::LOCK_WAIT, &[]);
        let ws = f.engine.ws.dir.clone();
        AFTER_COMMIT.lock().unwrap().push((
            ws.clone(),
            Box::new(|ws: &Path| {
                std::fs::write(ws.join(delphi_core::registry_lock::COMMIT_JOURNAL), "not a journal").unwrap();
            }),
        ));
        let before = f.engine.cfg_from.lock().unwrap().clone();
        let r = apply_setting(&svc, "true").await.unwrap();
        assert!(r["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("not reloaded")), "{r}");
        assert_eq!(*f.engine.cfg_from.lock().unwrap(), before, "nothing loaded while another change is unsettled");
        svc.config_tick();
        assert_eq!(*f.engine.cfg_from.lock().unwrap(), before, "nor by the config tick");
        std::fs::remove_file(ws.join(delphi_core::registry_lock::COMMIT_JOURNAL)).unwrap();
        svc.config_tick();
        assert!(f.engine.cfg_from.lock().unwrap().blocks.contains("require_signed = true"), "followed once settled");
    }

    /// Red-team #1297 P2-2: the wait for the writer locks bounds all three acquisitions. With both registry locks free and the ratify scope
    /// lock held by another writer, the apply is refused `ratify_busy` within the wait and writes nothing.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_45_rt_p2_2_the_lock_wait_bounds_the_scope_lock_too() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        through(&f, std::time::Duration::from_millis(300), &[]);
        let p = f.engine.ws.dir.join("locks/ratify.lock");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let held = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&p).unwrap();
        use std::os::fd::AsRawFd;
        assert_eq!(unsafe { libc::flock(held.as_raw_fd(), libc::LOCK_EX) }, 0);
        let r = tokio::time::timeout(std::time::Duration::from_secs(10), apply_setting(&svc, "true")).await;
        let r = r.expect("the apply gave up within the wait");
        assert_eq!(reason(&r), "ratify_busy", "{r:?}");
        assert_eq!(cfg_text(&f), CFG);
        drop(held);
    }

    // ---- round 4 (§20.17, final E4): service-level reconciliation, the sync apply's closure, workspace-wide deduplication ----

    /// A binding's state, by journal id.
    fn binding_state(f: &Fx, jid: &str) -> Option<String> {
        crate::ratify_commit::Bound::records(&f.engine.ws.dir).into_iter().find(|b| b.journal_id == jid).map(|b| b.state)
    }

    /// Round 4 (the reconcile serialization, §20.17.4 item 3): two reconciliations that overlap, the first paused after it read the log
    /// and before it appends, close the request once: the second waits for the writer locks, then finds the binding closed.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_56_r4_overlapping_reconciliations_close_the_request_once() {
        use crate::ratify_commit as rc;
        let (f, svc) = fixture(&["ratify"], |_| {});
        let ws = f.engine.ws.dir.clone();
        let shim = through(&f, delphi_core::registry_lock::LOCK_WAIT, &indeterminate_faults());
        let (changes, _) = rc::setting_changes(&f.engine.ws.home, &ws, &cfg_text(&f).replace("require_signed = false", "require_signed = true")).unwrap();
        let record = json!({"name": KEY, "request": "req-overlap", "method": APPLY, "ids": {}, "state": "running"});
        let bind = rc::BindTo { request: "req-overlap".into(), mission: f.m.id.clone(), record: record.clone() };
        let settle = f.engine.ratify_settle.clone();
        let out = rc::with_writer_locks(&f.engine.ws.home, &ws, || rc::commit(shim.as_ref(), &ws, &settle, &[SETTING.to_string()], &changes, Some(&bind))).unwrap();
        let Err(rc::Failed::Indeterminate(jid)) = out else { panic!("{out:?}") };
        settle.await_binding(&jid);
        shim.heal();
        retry(&f, &svc).await;
        assert!(requests(&f).is_empty(), "no running record yet: nothing closes");
        let mut running = record.clone();
        running["ids"]["journal_id"] = json!(jid);
        f.m.append(delphi_core::event::EventEnvelope::new(&f.m.id, crate::app_audit::REQUEST_EVENT, running)).await.unwrap();
        settle.bound(&jid);
        assert_eq!(rc::closable(&ws, &settle).len(), 1, "one closable binding");
        *svc.reconcile_pause.lock().unwrap() = Some(std::time::Duration::from_millis(300));
        let (a, b) = tokio::join!(svc.reconcile_bindings(), svc.reconcile_bindings());
        *svc.reconcile_pause.lock().unwrap() = None;
        assert_eq!(a + b, 1, "one closing record between the two");
        assert_eq!(requests(&f).iter().map(|p| p["state"].as_str().unwrap()).collect::<Vec<_>>(), ["running", "done"]);
        assert_eq!(binding_state(&f, &jid).as_deref(), Some("closed"));
    }

    /// Round 4 item 1 (§20.17.4 items 1 and 3): a synchronous apply closes its request under its commit's locks: the reply says so, the
    /// request has one `done` record, the binding is `closed` before the reply, the terminal event is quiet, and the next apply is admitted.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_55_r4_a_sync_apply_closes_its_request_under_its_commit() {
        let (f, svc) = fixture(&["ratify"], |_| {});
        through(&f, delphi_core::registry_lock::LOCK_WAIT, &[]);
        let r = apply_setting(&svc, "true").await.unwrap();
        assert_eq!(r["closed"], true, "{r}");
        let rows = requests(&f);
        assert_eq!(rows.iter().map(|p| p["state"].as_str().unwrap()).collect::<Vec<_>>(), ["done"], "{rows:?}");
        let all = crate::ratify_commit::Bound::records(&f.engine.ws.dir);
        assert_eq!(all.len(), 1, "{all:?}");
        assert_eq!(all[0].state, "closed", "{all:?}");
        let jid = all[0].journal_id.clone();
        svc.emit_ratify_outcomes().await;
        let terminal: Vec<_> = f.m.replay().unwrap().into_iter().filter(|e| e.kind.starts_with("ratify.") && e.payload["journal_id"] == jid.as_str()).collect();
        assert_eq!(terminal.len(), 1, "{terminal:?}");
        assert!(!svc.notices_json().iter().any(|n| n.contains(SETTING)), "quiet: the reply told it: {:?}", svc.notices_json());
        assert_eq!(requests(&f).len(), 1, "not recorded again");
        apply_setting(&svc, "false").await.expect("the next writer is admitted");
    }

    /// Round 4 item 4 (§20.17.3 item 4): a terminal event is deduplicated by `journal_id` across every mission in the workspace. Logged in
    /// another mission, an outcome whose delivery is not yet accounted for is not appended again in this one.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_55_r4_terminal_events_are_deduplicated_across_the_workspace() {
        use std::sync::atomic::Ordering::SeqCst;
        let (f, svc) = fixture(&["ratify"], |_| {});
        let ws = f.engine.ws.dir.clone();
        let shim = through(&f, delphi_core::registry_lock::LOCK_WAIT, &indeterminate_faults());
        let r = apply_setting(&svc, "true").await.unwrap();
        let jid = r["journal_id"].as_str().unwrap().to_string();
        shim.heal();
        f.engine.ratify_settle.tried.store(0, SeqCst);
        crate::ratify_commit::with_writer_locks(&f.engine.ws.home, &ws, || crate::ratify_commit::settle_once(shim.as_ref(), &ws, &f.engine.ratify_settle)).unwrap();
        let lost = f.engine.ratify_settle.take_outcomes();
        assert_eq!(lost.len(), 1, "{lost:?}");
        // Another daemon, with another default mission, delivers it from the store.
        let other = EngineService::new(f.engine.clone(), "m-other");
        other.adopt(f.m.clone());
        other.emit_ratify_outcomes().await;
        let m_other = other.mission(None).await.unwrap();
        let elsewhere = || m_other.replay().unwrap().into_iter().filter(|e| e.kind == "ratify.resolved" && e.payload["journal_id"] == jid.as_str()).count();
        assert_eq!(elsewhere(), 1, "delivered in the other mission");
        assert!(events_of(&f, "ratify.resolved").is_empty());
        // Its delivery record lost (as if the forget never ran), and this daemon still holds the outcome it did not emit.
        let rp = ws.join("local/ratify.receipts.json");
        let mut receipts: Value = serde_json::from_str(&std::fs::read_to_string(&rp).unwrap()).unwrap();
        let mut reset = 0;
        fn walk(v: &mut Value, jid: &str, n: &mut usize) {
            match v {
                Value::Object(o) if o.get("journal_id").and_then(Value::as_str) == Some(jid) && o.contains_key("delivery") => {
                    o.insert("delivery".into(), json!("pending"));
                    *n += 1;
                }
                Value::Object(o) => o.values_mut().for_each(|x| walk(x, jid, n)),
                Value::Array(a) => a.iter_mut().for_each(|x| walk(x, jid, n)),
                _ => {}
            }
        }
        walk(&mut receipts, &jid, &mut reset);
        assert_eq!(reset, 1, "the receipt is held: {receipts}");
        std::fs::write(&rp, receipts.to_string()).unwrap();
        assert!(!crate::ratify_commit::delivered(&ws, &jid));
        for o in lost {
            f.engine.ratify_settle.requeue(o);
        }
        svc.emit_ratify_outcomes().await;
        assert!(events_of(&f, "ratify.resolved").is_empty(), "not appended again in this mission");
        assert_eq!(elsewhere(), 1, "one terminal event in the workspace");
    }
}
