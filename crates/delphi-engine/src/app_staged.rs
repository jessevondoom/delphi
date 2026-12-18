//! Changes an agent staged for `/ratify`, answered from the desktop app (`specs/138b` §19.9 item 6, completing slice C3's
//! `app.pending_ratify` for them; GOVERNANCE §5.7).
//!
//! A *staged change* is a governed file (or `config.toml`'s ratified blocks) whose live bytes differ from its pin in `ratified.lock`
//! ([`crate::ratify::list`]): an agent, `delphi sync` or a raw edit wrote it, and it has no effect until the operator ratifies it.
//!
//! * **Read** (`app.pending_list`, `private`, C3 item 2): with no `project`, beside the held research, the list carries `staged`: each
//!   change by an id of its own (`sp-` and 24 hex digits, never a path), its kind, the governed target it changes (drawn inert), the
//!   **whole** diff from the ratified copy to the live text (masked by the daemon's redactor), whether it is **Red**
//!   ([`super::app_ratify::is_red`]), whether it holds a secret, and the daemon's hash of what is drawn. An approved spec's pin
//!   (`specs/`) is never listed: it follows the spec flow. The read writes nothing.
//! * **Ratify** (`app.pending_ratify {entry_id, content_blake3}`, `review`, §19.9 item 6): bound to the hash drawn. The id names one
//!   version of one change (it is made from the change's id and the hashes of both sides), so a change that moved after it was drawn has
//!   no id the app holds: refused `ratify_stale`. Then the console's own path, [`crate::ratify::apply`] (compare-and-swap on the live
//!   hash, under the scope's lock), and its record, `ratify.applied` with `by: app:<key name>`. Because GOVERNANCE §5.7 lets the app
//!   approve a staged change only for a key that **also** holds `ratify`, a key without it is refused (a narrowing of `review`, never a
//!   widening), as is a connection not on this machine (`delphi_core::server`, as for `app.ratify_*`). Refused besides: a secret
//!   (`ratify_secret`), a `specs/` pin (`ratify_refused`), a path through a symbolic link or in another case (`ratify_unsupported`), a
//!   ratified copy that no longer matches its pin, a charter-class or `merge-gates.toml`-listed file when the workspace sits in a
//!   repository holding `merge-gates.toml` (`ratify_core_repo`, §19.9 item 7: never in place; the branch path is slice R4's), and
//!   anything the operator's `deny` hooks refuse (E1 item 2).
//! * **Reject** (`app.pending_discard {entry_id}`, `review`): the console's [`crate::ratify::reject`], which puts the live file back as
//!   its pin says, recorded as `ratify.rejected` with the key. The id binds the version drawn. A config or spec change is put back at a
//!   terminal, as at the console.
//!
//! Held apart (§19.9 item 6, AC-28): `app.ratify_apply` takes only a preview's id (`rp_…`), and a preview over a staged change is refused
//! `ratify_pending`; `app.pending_ratify` takes only a held entry's (`he-…`) or a staged change's (`sp-…`) id, never a preview's.
//!
//! After the cross-family read of #1251 (t_0005, verdict *changes*): a value under a secret-named key is masked in the diff, unchanged
//! lines too; a change of line endings or of the final newline, which a line diff cannot show, is not ratified from the app; every path is
//! checked before it is read; the gate lists of every `merge-gates.toml` above the workspace count, and one that is not a list of strings
//! holds everything; the change is checked again under the scope's lock, right before `apply`/`reject`, against the version drawn (both
//! sides, the kind, the pin and its copy); reject refuses a ratified copy that no longer matches its pin; and reject is held to this machine
//! as ratify is.

use super::app_ratify::{full_diff, is_red, refused, secret_key, same};
use super::{err, EngineService};
use crate::engine::Engine;
use crate::ratify::{self, Kind, Proposal, Scope};
use delphi_core::lock::hash;
use delphi_core::proto::{code, RpcError};
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

/// The prefix of a staged change's id in the app.
pub const STAGED_PREFIX: &str = "sp-";

/// Charter-class files (§19.9 item 3): in Delphi's own repository their change is never ratified in place from the app (§19.9 item 7).
const CHARTER_CLASS: [&str; 7] = ["GOVERNANCE.md", "REVIEW.md", "SPEC.md", "heuristics.md", "context/heuristics.md", "context/team-heuristics.md", "op:heuristics.md"];

/// What a masked secret value is drawn as.
const SECRET_SHOWN: &str = "(a secret; its value is not shown)";

/// An id of a staged change's form: `sp-` and 24 lowercase hex digits; nothing a path could be made of.
pub fn staged_id_ok(id: &str) -> bool {
    id.len() == STAGED_PREFIX.len() + 24 && id.starts_with(STAGED_PREFIX) && id[STAGED_PREFIX.len()..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// One staged change as the app is shown it, with what the acts need.
pub(crate) struct Staged {
    pub p: Proposal,
    pub entry_id: String,
    pub target: String,
    pub diff: String,
    pub red: bool,
    pub secret: bool,
    /// Why the daemon will not ratify it from the app, whatever is sent: the refusal's word and why. A secret is told apart (`secret`).
    pub blocked: Option<(&'static str, String)>,
    /// The ratified copy no longer has its pin's hash: the diff would be against something nobody ratified, and a reject would write it.
    pub copy_drift: bool,
    /// The hash [`ratify::apply`] compares (the live text, or the pin of a deleted file).
    pub expected: String,
    pub content_blake3: String,
}

impl Staged {
    /// Would the daemon ratify it from the app (the list's `apply`)?
    fn ratifiable(&self) -> bool {
        !self.secret && !self.copy_drift && self.blocked.is_none()
    }
}

/// The target a change names, as `app.ratify_preview` would: a workspace file by its logical path, an operator one with `op:`, the config
/// as `config.toml#access`.
fn target_of(p: &Proposal) -> String {
    match (p.kind, p.scope) {
        (Kind::ConfigAccess, _) => ratify::CONFIG_KEY.to_string(),
        (_, Scope::Operator) => format!("op:{}", p.logical),
        (_, Scope::Workspace) => p.logical.clone(),
    }
}

/// Length-prefixed blake3 of the parts, under a tag: no two different inputs hash alike.
fn bound(tag: &str, parts: &[&str]) -> String {
    let mut h = blake3::Hasher::new();
    for part in std::iter::once(tag).chain(parts.iter().copied()) {
        h.update(&(part.len() as u64).to_le_bytes());
        h.update(part.as_bytes());
    }
    h.finalize().to_hex().to_string()
}

/// The key of a `key = value` line of a diff (its sign and indentation taken off), when it names a secret (`api_key`, `token`, anything
/// ending `_key` …), by its last dotted part.
fn secret_named(line: &str) -> bool {
    let body = line.get(2..).unwrap_or("");
    body.split_once('=').is_some_and(|(k, _)| k.trim().trim_matches('"').rsplit('.').next().is_some_and(secret_key))
}

/// Is a changed line of the diff a `key = value` whose key names a secret? Only added and removed lines make a change a secret one.
fn names_secret(diff: &str) -> bool {
    diff.lines().filter(|l| l.starts_with("+ ") || l.starts_with("- ")).any(secret_named)
}

/// The diff with the value of every secret-named key masked, on every line (unchanged ones too): the redactor knows only the shapes and
/// the credentials it holds, and a plain value under `token =` is still a secret (§19.9 item 4, E2 item 18).
fn mask_named(diff: &str) -> String {
    diff.lines()
        .map(|l| match l.split_once('=') {
            Some((k, _)) if secret_named(l) => format!("{k}= {SECRET_SHOWN}\n"),
            _ => format!("{l}\n"),
        })
        .collect()
}

/// Can a line diff show every byte that differs? Not when the line endings or the final newline differ, or a line holds a carriage
/// return: `str::lines` takes them off, so two texts could be drawn alike and hash apart. Then the app is shown the diff it can draw and
/// told it is not ratified here.
fn drawn_faithfully(old: &str, new: &str, diff: &str) -> bool {
    let changed = diff.lines().any(|l| l.starts_with("+ ") || l.starts_with("- "));
    !old.contains('\r') && !new.contains('\r') && (old.is_empty() || new.is_empty() || old.ends_with('\n') == new.ends_with('\n')) && (old == new || changed)
}

/// The paths `merge-gates.toml` lists, when the workspace sits in a repository holding one (Delphi's own, §19.9 item 7): the lists of
/// every such file from the workspace up, together. `None` when there is none. A file that cannot be read as a list of strings holds
/// everything (fail closed).
fn core_repo_gates(ws: &Path) -> Option<Vec<String>> {
    let files: Vec<_> = ws.ancestors().map(|d| d.join("merge-gates.toml")).filter(|f| f.is_file()).collect();
    if files.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for f in files {
        let parsed = std::fs::read_to_string(&f).ok().and_then(|t| toml::from_str::<toml::Value>(&t).ok());
        let list = parsed.as_ref().and_then(|v| v.get("paths")).and_then(|p| p.as_array());
        match list.map(|a| a.iter().map(|x| x.as_str().map(String::from)).collect::<Option<Vec<_>>>()) {
            Some(Some(paths)) => out.extend(paths),
            _ => return Some(vec!["**".into()]),
        }
    }
    Some(out)
}

/// Is `target` held for a terminal in Delphi's own repository: a charter-class file, or a path a `merge-gates.toml` lists?
fn core_repo_held(ws: &Path, target: &str) -> bool {
    let Some(gates) = core_repo_gates(ws) else { return false };
    let bare = target.strip_prefix("op:").unwrap_or(target);
    CHARTER_CLASS.iter().any(|c| c.eq_ignore_ascii_case(target) || c.eq_ignore_ascii_case(bare)) || gates.iter().any(|g| super::app_ratify::glob(g, bare, '/'))
}

/// Every path a change's texts are read from is plain: no symbolic link below the workspace or the home, no name in another case
/// ([`ratify::path_safe`]; for the config, `config.toml` itself and its ratified copy).
fn paths_safe(home: &Path, ws: &Path, p: &Proposal) -> Result<(), String> {
    if p.kind == Kind::ConfigAccess {
        if std::fs::symlink_metadata(ws.join("config.toml")).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err("config.toml is a symbolic link".into());
        }
        return ratify::path_safe(home, ws, Scope::Workspace, ratify::CONFIG_COPY);
    }
    ratify::path_safe(home, ws, p.scope, &p.logical)
}

/// The diff after the daemon's redactor and the names of secrets, and whether a line it adds or removes holds a secret (`app_ratify`'s
/// rule: unchanged lines are masked in what is shown but never make a change a secret one).
fn masked_diff(engine: &Engine, diff: &str) -> (String, bool) {
    let changed: String = diff.lines().filter(|l| l.starts_with("+ ") || l.starts_with("- ")).collect::<Vec<_>>().join("\n");
    let secret = engine.secrets.redact(&changed) != changed || names_secret(diff);
    (mask_named(&engine.secrets.redact(diff)), secret)
}

/// One change as the app is shown it. Blocking.
fn staged_of(engine: &Engine, p: Proposal) -> Staged {
    let (home, ws) = (&engine.ws.home, &engine.ws.dir);
    let target = target_of(&p);
    let mut blocked = None;
    let (old, new, diff, secret) = match paths_safe(home, ws, &p) {
        Err(why) => {
            blocked = Some(("ratify_unsupported", why.clone()));
            (String::new(), String::new(), format!("  (not shown: {why})\n"), false)
        }
        Ok(()) => {
            let (old, new) = ratify::proposal_texts(home, ws, &p);
            let whole = full_diff(&old, &new);
            if !drawn_faithfully(&old, &new, &whole) {
                blocked = Some(("ratify_unsupported", "the line endings or the final newline change, which a line diff cannot show; answer it at a terminal".to_string()));
            }
            let (diff, secret) = masked_diff(engine, &whole);
            (old, new, diff, secret)
        }
    };
    if blocked.is_none() && core_repo_held(ws, &target) {
        blocked = Some(("ratify_core_repo", "in Delphi's own repository a charter-class or gate-listed change is never ratified in place; answer it at a terminal (the branch path is slice R4's)".to_string()));
    }
    let red = p.kind == Kind::ConfigAccess || is_red("file", &target, &old, &new);
    // The sides are named by the hashes the console's list computed where a path was refused, and by the texts read otherwise.
    let (h_old, h_new) = if blocked.as_ref().is_some_and(|(w, _)| *w == "ratify_unsupported") && old.is_empty() && new.is_empty() {
        (p.ratified_blake3.clone().unwrap_or_default(), p.live_blake3.clone().unwrap_or_default())
    } else {
        (hash(old.as_bytes()), hash(new.as_bytes()))
    };
    let copy_drift = matches!(p.kind, Kind::Changed | Kind::ConfigAccess | Kind::Deleted) && p.ratified_blake3.as_deref() != Some(h_old.as_str());
    let expected = if p.kind == Kind::Deleted { p.ratified_blake3.clone().unwrap_or_default() } else { h_new.clone() };
    let pin = p.ratified_blake3.clone().unwrap_or_default();
    let version = bound("delphi.staged.id.v2", &[&p.id, p.kind.as_str(), &pin, &h_old, &h_new]);
    let content_blake3 = bound("delphi.staged.v2", &[&p.id, p.kind.as_str(), &pin, &h_old, &h_new, &diff, if red { "red" } else { "" }]);
    Staged { entry_id: format!("{STAGED_PREFIX}{}", &version[..24]), target, diff, red, secret, blocked, copy_drift, expected, content_blake3, p }
}

/// Every staged change the app may be shown, each with its whole diff and hashes: [`ratify::list`] less the specs, which follow the spec
/// flow (§19.9 item 4). Blocking: call it from `spawn_blocking` or a test.
pub(crate) fn staged_changes(engine: &Engine) -> Vec<Staged> {
    ratify::list(&engine.ws.home, &engine.ws.dir).into_iter().filter(|p| p.kind != Kind::SpecApproval && !p.logical.to_ascii_lowercase().starts_with("specs/")).map(|p| staged_of(engine, p)).collect()
}

/// The change `id` names now, or `ratify_stale`. Called again under the scope's lock, right before the write: the id binds the version
/// drawn (the kind, the pin, both sides), so what is applied or rejected is what the app showed.
fn staged_now(engine: &Engine, id: &str) -> Result<Staged, RpcError> {
    staged_changes(engine).into_iter().find(|s| s.entry_id == id).ok_or_else(|| refused("ratify_stale", "that staged change moved or was answered since it was drawn; open the list again"))
}

/// Why `s` is not ratified from the app, as the refusal the app is sent; `None` when it may be.
fn ratify_refusal(s: &Staged) -> Option<RpcError> {
    if s.p.kind == Kind::SpecApproval || s.target.to_ascii_lowercase().starts_with("specs/") {
        return Some(refused("ratify_refused", "specs/ files are not ratified in the app; they follow the spec flow"));
    }
    if s.secret {
        return Some(refused("ratify_secret", "a secret is ratified at a terminal, never through the app"));
    }
    if s.copy_drift {
        return Some(refused("ratify_unsupported", "the ratified copy no longer matches its pin; answer this change at a terminal"));
    }
    s.blocked.as_ref().map(|(word, why)| refused(word, why))
}

fn ratify_err(e: ratify::RatifyError, what: &str) -> RpcError {
    match e {
        ratify::RatifyError::Stale { .. } | ratify::RatifyError::NoSuchProposal(_) => refused("ratify_stale", &format!("the change moved as it was {what}; nothing was written")),
        e => err(code::INVALID_PARAMS, e.to_string()),
    }
}

impl EngineService {
    /// The `staged` rows of `app.pending_list` (`private`).
    pub(super) async fn staged_for_app(&self) -> Result<Vec<Value>, RpcError> {
        let engine = Arc::clone(&self.engine);
        let rows = tokio::task::spawn_blocking(move || {
            staged_changes(&engine)
                .into_iter()
                .map(|s| {
                    let summary = match s.p.kind {
                        Kind::New => format!("new file {}", s.target),
                        Kind::Changed => format!("changed {}", s.target),
                        Kind::Deleted => format!("deleted {}", s.target),
                        _ => "endpoint, access policy or credential settings changed".to_string(),
                    };
                    let mut row = json!({"entry_id": s.entry_id, "kind": s.p.kind.as_str(), "proposal": s.p.id, "target": s.target, "summary": summary, "diff": s.diff, "red": s.red, "secret": s.secret, "apply": s.ratifiable(), "content_blake3": s.content_blake3});
                    if let Some((word, _)) = &s.blocked {
                        row["held_back"] = json!(word);
                    }
                    row
                })
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))?;
        Ok(rows)
    }

    /// `app.pending_ratify {entry_id: "sp-…", content_blake3}` (§19.9 item 6): ratify one staged change as drawn.
    pub(super) async fn staged_ratify_for_app(&self, id: &str, given: &str, by: &str) -> RpcOutcome {
        // GOVERNANCE §5.7: the app approves a staged change only for a key that holds `ratify`, read again now.
        let key = by.strip_prefix("app:").unwrap_or(by);
        self.app_holds(key, "ratify").map_err(|why| err(code::FORBIDDEN, format!("{why}; a staged change is ratified in the app only by a key that also holds `ratify` (GOVERNANCE §5.7)")))?;
        let engine = Arc::clone(&self.engine);
        let id_c = id.to_string();
        let s = tokio::task::spawn_blocking(move || staged_now(&engine, &id_c)).await.map_err(|e| err(-32000, e.to_string()))??;
        if !(given.len() == 64 && same(given, &s.content_blake3)) {
            return Err(refused("ratify_stale", "the hash is not the one this daemon gave for that change as drawn; open the list again"));
        }
        if let Some(e) = ratify_refusal(&s) {
            return Err(e);
        }
        let m = self.mission_at(None, None).await?;
        let who = crate::engine::Asker { m: &m, task_id: "app-ratify", span_id: "", role: "operator" };
        let summary = format!("ratify staged {}", s.target);
        if let Some((hook, why)) = self.engine.hook_denial(&who, "ratify", &s.target, &summary, if s.red { "red" } else { "amber" }, &json!({"kind": "staged", "target": s.target, "red": s.red, "by": by})).await.map_err(|e| err(-32000, e.to_string()))? {
            return Err(refused("ratify_denied", &format!("the deny hook `{hook}` refused it: {}", why.chars().take(200).collect::<String>())));
        }
        // Under the scope's lock: the change is found again by its id (the same version, pin and both sides), checked again, and applied.
        let engine = Arc::clone(&self.engine);
        let (id_c, scope) = (id.to_string(), s.p.scope);
        let pin = tokio::task::spawn_blocking(move || -> Result<String, RpcError> {
            let (home, ws) = (engine.ws.home.clone(), engine.ws.dir.clone());
            ratify::with_scope_lock(&home, &ws, scope, || {
                let now = staged_now(&engine, &id_c)?;
                if let Some(e) = ratify_refusal(&now) {
                    return Err(e);
                }
                ratify::apply_locked(&home, &ws, &now.p.id, &now.expected).map_err(|e| ratify_err(e, "ratified"))
            })
            .map_err(|e| err(-32000, e.to_string()))?
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))??;
        // Committed from here: a failure to record or reload is a warning on a ratified change, never a refusal to retry.
        let mut warnings = Vec::new();
        if let Err(e) = self.ratify_recorded(&m, &s.p.id, &pin, by).await {
            warnings.push(format!("ratified, but recording it failed: {}", e.message.chars().take(200).collect::<String>()));
        }
        if s.p.kind == Kind::ConfigAccess {
            // From a committed snapshot only (§20.17.5 item 2): while an app change is settling, the config follower loads it later.
            let engine = Arc::clone(&self.engine);
            match tokio::task::spawn_blocking(move || crate::boot::reload_committed(&engine, delphi_core::registry_lock::LOCK_WAIT)).await.map_err(|e| err(-32000, e.to_string()))? {
                Some(Ok(r)) => self.set_notices(r.notices.into_iter().chain(r.restart).collect()),
                Some(Err(e)) => warnings.push(format!("ratified, but the daemon could not reload its configuration: {}", e.chars().take(200).collect::<String>())),
                None => warnings.push(format!("ratified, but {}", crate::boot::NOT_RELOADED)),
            }
        }
        Ok(json!({"ratified": s.entry_id, "target": s.target, "blake3": pin, "red": s.red, "warnings": warnings}))
    }

    /// `app.pending_discard {entry_id: "sp-…"}`: reject one staged change as drawn, the console's `ratify.reject`.
    pub(super) async fn staged_discard_for_app(&self, id: &str, by: &str) -> RpcOutcome {
        let engine = Arc::clone(&self.engine);
        let id_c = id.to_string();
        let s = tokio::task::spawn_blocking(move || staged_now(&engine, &id_c)).await.map_err(|e| err(-32000, e.to_string()))??;
        let reject_refusal = |s: &Staged| -> Option<RpcError> {
            if matches!(s.p.kind, Kind::ConfigAccess | Kind::SpecApproval) {
                return Some(refused("ratify_unsupported", "a config or spec change is put back at a terminal, as at the console"));
            }
            if s.copy_drift {
                return Some(refused("ratify_unsupported", "the ratified copy no longer matches its pin, so putting it back would write something nobody ratified; answer it at a terminal"));
            }
            match &s.blocked {
                Some(("ratify_unsupported", why)) => Some(refused("ratify_unsupported", why)),
                _ => None,
            }
        };
        if let Some(e) = reject_refusal(&s) {
            return Err(e);
        }
        let m = self.mission_at(None, None).await?;
        let engine = Arc::clone(&self.engine);
        let (id_c, scope) = (id.to_string(), s.p.scope);
        tokio::task::spawn_blocking(move || -> Result<(), RpcError> {
            let (home, ws) = (engine.ws.home.clone(), engine.ws.dir.clone());
            ratify::with_scope_lock(&home, &ws, scope, || {
                let now = staged_now(&engine, &id_c)?;
                if let Some(e) = reject_refusal(&now) {
                    return Err(e);
                }
                ratify::reject_locked(&home, &ws, &now.p.id, &now.expected).map_err(|e| ratify_err(e, "rejected"))
            })
            .map_err(|e| err(-32000, e.to_string()))?
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))??;
        let mut out = json!({"discarded": s.entry_id, "target": s.target});
        if let Err(e) = m.append(delphi_core::event::EventEnvelope::new(&m.id, "ratify.rejected", json!({"id": s.p.id, "blake3": "", "by": by}))).await {
            out["warnings"] = json!([format!("rejected, but recording it failed: {}", e.to_string().chars().take(200).collect::<String>())]);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{events_of, setup, Fx};
    use delphi_core::lock::access_blocks;
    use delphi_core::server::CallContext;
    use delphi_core::proto::Scope as RpcScope;

    const KEY: &str = "app-5a5a5a";
    const GOV: &str = "# Charter\n\nRule one.\n";
    const CFG: &str = "[update]\nrequire_signed = false\n";
    const AGENT: &str = "---\nid: x\nwrite: [docs]\n---\n# X\n";

    fn key_holds(f: &Fx, grants: &[&str]) {
        let k = delphi_core::app_keys::AppKey { name: KEY.into(), public_key: "cd".repeat(32), paired_at: "2026-12-15T00:00:00.000Z".into(), last_used: "2026-12-15T00:00:00.000Z".into(), app_version: "0.7.3".into(), grants: grants.iter().map(|g| g.to_string()).collect(), update_auto: false };
        delphi_core::app_keys::KeyStore::at(&f.engine.ws.home).save(&[k]).unwrap();
    }

    /// `text` at `team/<logical>` with its ratified copy and pin: a governed file with nothing staged.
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

    fn config(f: &Fx, text: &str) {
        let ws = &f.engine.ws.dir;
        std::fs::write(ws.join("config.toml"), text).unwrap();
        std::fs::create_dir_all(ws.join("local/ratified")).unwrap();
        std::fs::write(ws.join("local/ratified").join(ratify::CONFIG_COPY), access_blocks(text)).unwrap();
        let mut l = delphi_core::lock::read(&ws.join("local/ratified.lock")).unwrap();
        l.files.insert(ratify::CONFIG_KEY.into(), hash(access_blocks(text).as_bytes()));
        delphi_core::lock::write(&ws.join("local/ratified.lock"), &l).unwrap();
    }

    /// What an agent does: writes a governed file in place, leaving it staged for `/ratify`.
    fn stage(f: &Fx, logical: &str, text: &str) {
        std::fs::write(f.engine.ws.dir.join("team").join(logical), text).unwrap();
    }

    fn fixture(grants: &[&str], tweak: impl FnOnce(&mut crate::engine::Settings)) -> (Fx, Arc<EngineService>) {
        let f = setup(vec![], 5.0, tweak);
        key_holds(&f, grants);
        pin(&f, "GOVERNANCE.md", GOV);
        pin(&f, "agents/x/AGENT.md", AGENT);
        config(&f, CFG);
        let svc = EngineService::new(f.engine.clone(), "m1");
        svc.adopt(f.m.clone());
        (f, svc)
    }

    async fn act(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
        svc.app_act(KEY, method, p).await.expect("a review method")
    }

    async fn staged(svc: &Arc<EngineService>) -> Vec<Value> {
        let v = svc.extension().call("app.pending_list", json!({}), CallContext { scope: RpcScope::App, client_id: 7 }).await.expect("handled").unwrap();
        v["staged"].as_array().cloned().unwrap_or_default()
    }

    fn row<'a>(rows: &'a [Value], target: &str) -> &'a Value {
        rows.iter().find(|r| r["target"] == target).unwrap_or_else(|| panic!("{target} in {rows:?}"))
    }

    fn reason(r: &RpcOutcome) -> String {
        r.as_ref().err().and_then(|e| e.data.as_ref()).and_then(|d| d["reason"].as_str()).unwrap_or("").to_string()
    }

    fn live(f: &Fx, logical: &str) -> String {
        std::fs::read_to_string(f.engine.ws.dir.join("team").join(logical)).unwrap()
    }

    fn pinned(f: &Fx, logical: &str) -> Option<String> {
        delphi_core::lock::read(&f.engine.ws.dir.join("local/ratified.lock")).unwrap().files.get(logical).cloned()
    }

    /// specs/138b §19.9 item 6 with AC-26 and AC-27: the app reads a staged change by an id of its own (never its path) with the whole diff,
    /// Red where the list says, and the daemon's hash; the read writes nothing; a held research read with a project carries none.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_a_staged_change_is_read_whole_by_id_and_writes_nothing() {
        let (f, svc) = fixture(&["private", "review"], |_| {});
        assert!(staged(&svc).await.is_empty(), "nothing staged yet");
        // A long change: the console's diff elides and cuts; the app's shows every changed line.
        let long: String = (0..120).map(|i| format!("Rule {i}.\n")).collect();
        stage(&f, "GOVERNANCE.md", &format!("# Charter\n\n{long}"));
        stage(&f, "agents/x/AGENT.md", &format!("{AGENT}More body.\n"));
        let before = f.m.replay().unwrap().len();
        let rows = staged(&svc).await;
        assert_eq!(f.m.replay().unwrap().len(), before, "the read writes nothing");
        assert_eq!(rows.len(), 2, "{rows:?}");
        let gov = row(&rows, "GOVERNANCE.md");
        let id = gov["entry_id"].as_str().unwrap();
        assert!(staged_id_ok(id) && !id.contains('/') && gov["content_blake3"].as_str().unwrap().len() == 64, "{gov}");
        assert_eq!((gov["red"].as_bool(), gov["apply"].as_bool(), gov["kind"].as_str(), gov["proposal"].as_str()), (Some(true), Some(true), Some("changed"), Some("ws:GOVERNANCE.md")));
        let diff = gov["diff"].as_str().unwrap();
        assert!((0..120).all(|i| diff.contains(&format!("+ Rule {i}.\n"))) && diff.contains("- Rule one."), "the whole diff: {diff}");
        assert_eq!(row(&rows, "agents/x/AGENT.md")["red"], false, "a manifest body change, frontmatter unchanged, is not Red");
        // A project's held research carries no staged changes: they are the workspace's.
        let p = svc.extension().call("app.pending_list", json!({"project": "nope"}), CallContext { scope: RpcScope::App, client_id: 7 }).await.expect("handled");
        assert!(p.map_or(true, |v| v.get("staged").is_none()));
    }

    /// specs/138b §19.9 item 6 (GOVERNANCE §5.7) with AC-26: ratifying a staged change needs `review` and `ratify`, is bound to the hash
    /// drawn, goes through `/ratify`'s path and records `ratify.applied` by the key; once only; a change that moved is `ratify_stale`.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_a_staged_change_is_ratified_by_its_hash_with_review_and_ratify() {
        let (f, svc) = fixture(&["private", "review"], |_| {});
        let new = "# Charter\n\nRule one.\nRule two.\n";
        stage(&f, "GOVERNANCE.md", new);
        let g = row(&staged(&svc).await, "GOVERNANCE.md").clone();
        let (id, h) = (g["entry_id"].as_str().unwrap().to_string(), g["content_blake3"].as_str().unwrap().to_string());
        let r = act(&svc, "app.pending_ratify", json!({"entry_id": id, "content_blake3": h})).await;
        assert!(r.as_ref().is_err_and(|e| e.code == code::FORBIDDEN && e.message.contains("`ratify`")), "review alone: {r:?}");
        key_holds(&f, &["ratify"]);
        assert_eq!(act(&svc, "app.pending_ratify", json!({"entry_id": id, "content_blake3": h})).await.unwrap_err().code, code::FORBIDDEN, "ratify alone lacks `review`");
        key_holds(&f, &["private", "review", "ratify"]);
        let r = act(&svc, "app.pending_ratify", json!({"entry_id": id, "content_blake3": "0".repeat(64)})).await;
        assert_eq!(reason(&r), "ratify_stale", "another hash: {r:?}");
        assert_ne!(pinned(&f, "GOVERNANCE.md"), Some(hash(new.as_bytes())), "nothing ratified");
        // Moved after it was drawn: the id no longer names it.
        stage(&f, "GOVERNANCE.md", "# Charter\n\nSomething else.\n");
        assert_eq!(reason(&act(&svc, "app.pending_ratify", json!({"entry_id": id, "content_blake3": h})).await), "ratify_stale");
        stage(&f, "GOVERNANCE.md", new);
        let ok = act(&svc, "app.pending_ratify", json!({"entry_id": id, "content_blake3": h})).await.unwrap();
        assert_eq!((ok["red"].as_bool(), ok["target"].as_str()), (Some(true), Some("GOVERNANCE.md")), "{ok}");
        assert_eq!(pinned(&f, "GOVERNANCE.md"), Some(hash(new.as_bytes())));
        assert_eq!(std::fs::read_to_string(f.engine.ws.dir.join("local/ratified/GOVERNANCE.md")).unwrap(), new);
        let applied = events_of(&f, "ratify.applied");
        assert_eq!((applied.last().unwrap().payload["id"].as_str(), applied.last().unwrap().payload["by"].as_str()), (Some("ws:GOVERNANCE.md"), Some(&*format!("app:{KEY}"))));
        assert_eq!(reason(&act(&svc, "app.pending_ratify", json!({"entry_id": id, "content_blake3": h})).await), "ratify_stale", "once");
        assert!(staged(&svc).await.is_empty());
        // Every act is in the audit log, by method and outcome, never the text.
        let reqs: Vec<Value> = events_of(&f, "app.request").into_iter().map(|e| e.payload).filter(|p| p["method"] == "app.pending_ratify").collect();
        assert!(reqs.iter().any(|p| p["state"] == "done") && reqs.iter().filter(|p| p["state"] == "refused").count() >= 4, "{reqs:?}");
        assert!(!reqs.iter().any(|p| p.to_string().contains("Rule two")), "no text in the record");
    }

    /// specs/138b §19.9 item 6: rejecting a staged change from the app puts the live file back as its pin says (the console's
    /// `ratify.reject`), recorded by the key; the id binds the version drawn; a config change is put back at a terminal.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_a_staged_change_is_rejected_as_drawn() {
        let (f, svc) = fixture(&["private", "review"], |_| {});
        stage(&f, "agents/x/AGENT.md", &format!("{AGENT}Agent's edit.\n"));
        let a = row(&staged(&svc).await, "agents/x/AGENT.md").clone();
        stage(&f, "agents/x/AGENT.md", &format!("{AGENT}A later edit.\n"));
        assert_eq!(reason(&act(&svc, "app.pending_discard", json!({"entry_id": a["entry_id"]})).await), "ratify_stale", "it moved after it was drawn");
        assert!(live(&f, "agents/x/AGENT.md").contains("A later edit."), "nothing put back");
        let a = row(&staged(&svc).await, "agents/x/AGENT.md").clone();
        let ok = act(&svc, "app.pending_discard", json!({"entry_id": a["entry_id"]})).await.unwrap();
        assert_eq!(ok["discarded"], a["entry_id"]);
        assert_eq!(live(&f, "agents/x/AGENT.md"), AGENT, "back to what was ratified");
        assert_eq!(events_of(&f, "ratify.rejected").last().unwrap().payload["by"], format!("app:{KEY}"));
        std::fs::write(f.engine.ws.dir.join("config.toml"), format!("{CFG}\n[relay]\nallow = [\"x\"]\n")).unwrap();
        let c = row(&staged(&svc).await, ratify::CONFIG_KEY).clone();
        assert_eq!(reason(&act(&svc, "app.pending_discard", json!({"entry_id": c["entry_id"]})).await), "ratify_unsupported");
        assert_eq!(act(&svc, "app.pending_discard", json!({"entry_id": c["entry_id"], "project": "p"})).await.unwrap_err().code, code::INVALID_PARAMS, "never with a project");
    }

    /// specs/138b AC-28 (§19.17 item 15): `app.pending_ratify` and `app.ratify_apply` refuse each other's targets. A preview's id is no
    /// staged change's; a staged change's id is no preview's; a preview over a staged change is `ratify_pending`; and an agent's edit staged
    /// between a preview and its apply makes the apply `ratify_stale`, writing nothing.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_28_pending_ratify_and_ratify_apply_refuse_each_others_targets() {
        let (f, svc) = fixture(&["private", "review", "ratify"], |_| {});
        let v = act(&svc, "app.ratify_preview", json!({"kind": "file", "target": "GOVERNANCE.md", "proposed": "# Charter\n\nIn place.\n"})).await.unwrap();
        let (pid, ph) = (v["preview_id"].as_str().unwrap().to_string(), v["hash"].as_str().unwrap().to_string());
        assert!(act(&svc, "app.pending_ratify", json!({"entry_id": pid, "content_blake3": ph})).await.is_err(), "a preview's id is not a staged change's");
        assert!(act(&svc, "app.pending_discard", json!({"entry_id": pid})).await.is_err());
        // An agent stages an edit of the same file before the apply.
        let agent = "# Charter\n\nAn agent's edit.\n";
        stage(&f, "GOVERNANCE.md", agent);
        assert_eq!(reason(&act(&svc, "app.ratify_apply", json!({"preview_id": pid, "hash": ph})).await), "ratify_stale");
        assert_eq!(live(&f, "GOVERNANCE.md"), agent, "the apply wrote nothing");
        assert_eq!(pinned(&f, "GOVERNANCE.md"), Some(hash(GOV.as_bytes())), "and moved no pin");
        let r = act(&svc, "app.ratify_preview", json!({"kind": "file", "target": "GOVERNANCE.md", "proposed": "x"})).await;
        assert_eq!(reason(&r), "ratify_pending", "no in-place edit over a staged change");
        let s = row(&staged(&svc).await, "GOVERNANCE.md").clone();
        let r = act(&svc, "app.ratify_apply", json!({"preview_id": s["entry_id"], "hash": s["content_blake3"]})).await;
        assert_eq!(r.unwrap_err().code, code::INVALID_PARAMS, "a staged change's id is not a preview's");
        for bad in ["ws:GOVERNANCE.md", "GOVERNANCE.md", "sp-../../x", "sp-0123456789abcdef0123456", "SP-0123456789ABCDEF01234567"] {
            assert!(act(&svc, "app.pending_ratify", json!({"entry_id": bad, "content_blake3": s["content_blake3"]})).await.is_err(), "{bad}");
        }
        assert_eq!(pinned(&f, "GOVERNANCE.md"), Some(hash(GOV.as_bytes())));
    }

    /// specs/138b AC-28 (§19.9 item 4): a staged change holding a secret is masked, has no Apply and is refused; an approved spec's pin is
    /// never listed (it follows the spec flow); `config.toml`'s ratified blocks preview Red.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_28_staged_secrets_and_specs_are_held_back() {
        let (f, svc) = fixture(&["private", "review", "ratify"], |_| {});
        let secret = "sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnop0123456789";
        std::fs::write(f.engine.ws.dir.join("config.toml"), format!("{CFG}\n[search]\napi_key = \"{secret}\"\n")).unwrap();
        let spec = f.engine.ws.dir.join("team/specs/001-x.md");
        std::fs::create_dir_all(spec.parent().unwrap()).unwrap();
        std::fs::write(&spec, "---\nstatus: approved\n---\n# A spec\n").unwrap();
        let rows = staged(&svc).await;
        assert!(!serde_json::to_string(&rows).unwrap().contains(secret), "the secret never reaches the app: {rows:?}");
        assert!(rows.iter().all(|r| !r["target"].as_str().unwrap().contains("specs/")), "no spec: {rows:?}");
        let c = row(&rows, ratify::CONFIG_KEY);
        assert_eq!((c["secret"].as_bool(), c["apply"].as_bool(), c["red"].as_bool()), (Some(true), Some(false), Some(true)));
        let r = act(&svc, "app.pending_ratify", json!({"entry_id": c["entry_id"], "content_blake3": c["content_blake3"]})).await;
        assert_eq!(reason(&r), "ratify_secret", "{r:?}");
        assert!(!std::fs::read_to_string(f.engine.ws.dir.join("local/ratified").join(ratify::CONFIG_COPY)).unwrap().contains(secret));
        // A secret by its key's name alone, whatever the value looks like.
        assert!(names_secret("+ token = \"plain\"\n") && names_secret("- relay.auth_token = 1\n") && !names_secret("  token = \"x\"\n+ other = 1\n"));
    }

    /// specs/138b §19.9 item 7 (GOVERNANCE §5.7): in a repository holding `merge-gates.toml`, a staged charter-class or gate-listed file is
    /// never ratified in place from the app; another governed file is.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_29_in_delphis_own_repository_a_charter_change_stays_at_a_terminal() {
        let (f, svc) = fixture(&["private", "review", "ratify"], |_| {});
        std::fs::write(f.engine.ws.dir.join("merge-gates.toml"), "paths = [\"agents/gated/**\"]\n").unwrap();
        pin(&f, "agents/gated/AGENT.md", AGENT);
        stage(&f, "GOVERNANCE.md", "# Charter\n\nChanged.\n");
        stage(&f, "agents/gated/AGENT.md", &format!("{AGENT}Body.\n"));
        stage(&f, "agents/x/AGENT.md", &format!("{AGENT}Body.\n"));
        let rows = staged(&svc).await;
        for t in ["GOVERNANCE.md", "agents/gated/AGENT.md"] {
            let s = row(&rows, t);
            let r = act(&svc, "app.pending_ratify", json!({"entry_id": s["entry_id"], "content_blake3": s["content_blake3"]})).await;
            assert_eq!(reason(&r), "ratify_core_repo", "{t}: {r:?}");
        }
        assert_eq!(pinned(&f, "GOVERNANCE.md"), Some(hash(GOV.as_bytes())));
        let x = row(&rows, "agents/x/AGENT.md");
        let ok = act(&svc, "app.pending_ratify", json!({"entry_id": x["entry_id"], "content_blake3": x["content_blake3"]})).await;
        assert!(ok.is_ok(), "{ok:?}");
        assert!(!core_repo_held(Path::new("/nonexistent/ws"), "GOVERNANCE.md"), "no merge-gates.toml up the tree");
        // A merge-gates.toml that cannot be read as a list holds everything (fail closed).
        std::fs::write(f.engine.ws.dir.join("merge-gates.toml"), "paths = not toml").unwrap();
        assert!(core_repo_held(&f.engine.ws.dir, "agents/x/AGENT.md"));
    }

    /// specs/138b AC-R1-E1 (§19.16 item 2): the operator's `deny` hooks run before an app ratification of a staged change and can refuse it.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_r1_e1_a_deny_hook_refuses_a_staged_ratification() {
        let deny = crate::hooks::DenyHook { name: "no-ratify".into(), tools: vec!["ratify".into()], command: vec!["/bin/sh".into(), "-c".into(), "echo not today; exit 1".into()], timeout: std::time::Duration::from_secs(10) };
        let (f, svc) = fixture(&["private", "review", "ratify"], |s| s.hooks = crate::hooks::Hooks { observe: vec![], deny: vec![deny] });
        stage(&f, "agents/x/AGENT.md", &format!("{AGENT}Body.\n"));
        let x = row(&staged(&svc).await, "agents/x/AGENT.md").clone();
        let r = act(&svc, "app.pending_ratify", json!({"entry_id": x["entry_id"], "content_blake3": x["content_blake3"]})).await;
        assert_eq!(reason(&r), "ratify_denied", "{r:?}");
        assert_eq!(pinned(&f, "agents/x/AGENT.md"), Some(hash(AGENT.as_bytes())));
        assert_eq!(events_of(&f, "hook.denied").len(), 1);
    }

    /// Red-team read of #1251 (t_0005, P1): a value under a secret-named key is masked on every line, never sent, even when the redactor does
    /// not know its shape; such a change has no Ratify.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_28_a_secret_by_its_name_alone_never_reaches_the_app() {
        let (f, svc) = fixture(&["private", "review", "ratify"], |_| {});
        let plain = "hunter2-plain-value";
        config(&f, &format!("{CFG}\n[relay]\ntoken = \"{plain}\"\n"));
        std::fs::write(f.engine.ws.dir.join("config.toml"), format!("{CFG}\n[relay]\ntoken = \"{plain}-2\"\n")).unwrap();
        let rows = staged(&svc).await;
        let text = serde_json::to_string(&rows).unwrap();
        assert!(!text.contains(plain), "no value under a secret name, changed or not: {text}");
        let c = row(&rows, ratify::CONFIG_KEY);
        assert_eq!((c["secret"].as_bool(), c["apply"].as_bool()), (Some(true), Some(false)));
        assert!(c["diff"].as_str().unwrap().contains(SECRET_SHOWN));
        assert_eq!(mask_named("  token = \"a\"\n+ x = 1\n"), format!("  token = {SECRET_SHOWN}\n+ x = 1\n"));
    }

    /// Red-team read of #1251 (t_0005, P1): a change of line endings or of the final newline, which the line diff cannot show, is listed
    /// with no Ratify and refused; the bytes the hash binds are never ratified unseen.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_27_a_change_the_diff_cannot_show_is_not_ratified_from_the_app() {
        let (f, svc) = fixture(&["private", "review", "ratify"], |_| {});
        for (logical, text) in [("GOVERNANCE.md", GOV.replace('\n', "\r\n")), ("agents/x/AGENT.md", AGENT.trim_end().to_string())] {
            stage(&f, logical, &text);
        }
        let rows = staged(&svc).await;
        for t in ["GOVERNANCE.md", "agents/x/AGENT.md"] {
            let s = row(&rows, t);
            assert_eq!((s["apply"].as_bool(), s["held_back"].as_str()), (Some(false), Some("ratify_unsupported")), "{t}: {s}");
            let r = act(&svc, "app.pending_ratify", json!({"entry_id": s["entry_id"], "content_blake3": s["content_blake3"]})).await;
            assert_eq!(reason(&r), "ratify_unsupported", "{t}: {r:?}");
        }
        assert_eq!(pinned(&f, "GOVERNANCE.md"), Some(hash(GOV.as_bytes())));
        assert!(drawn_faithfully("a\n", "a\nb\n", "  a\n+ b\n") && !drawn_faithfully("a\n", "a", "  a\n") && !drawn_faithfully("a\n", "a\r\n", "  a\n"));
    }

    /// Red-team read of #1251 (t_0005, P1): every `merge-gates.toml` above the workspace counts, and one whose `paths` is not a list of
    /// strings holds everything.
    #[test]
    fn spec_138b_ac_29_every_gate_list_above_the_workspace_counts_and_a_bad_one_holds_everything() {
        let root = tempfile::tempdir().unwrap();
        let ws = root.path().join("repo/ws");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(root.path().join("repo/merge-gates.toml"), "paths = [\"agents/gated/**\"]\n").unwrap();
        std::fs::write(ws.join("merge-gates.toml"), "paths = []\n").unwrap();
        assert!(core_repo_held(&ws, "agents/gated/AGENT.md"), "a nearer empty list does not hide an outer one");
        assert!(!core_repo_held(&ws, "agents/x/AGENT.md"));
        std::fs::write(ws.join("merge-gates.toml"), "paths = [\"a\", 3]\n").unwrap();
        assert!(core_repo_held(&ws, "agents/x/AGENT.md"), "a list with a non-string holds everything");
        std::fs::write(ws.join("merge-gates.toml"), "other = 1\n").unwrap();
        assert!(core_repo_held(&ws, "agents/x/AGENT.md"), "no `paths` holds everything");
    }

    /// Red-team read of #1251 (t_0005, P1): reject refuses a ratified copy that no longer matches its pin (it would write what nobody
    /// ratified), and a ratified copy reached through a symbolic link is never read into the diff.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_26_reject_refuses_a_drifted_copy_and_a_linked_copy_is_not_read() {
        let (f, svc) = fixture(&["private", "review", "ratify"], |_| {});
        let ws = f.engine.ws.dir.clone();
        stage(&f, "agents/x/AGENT.md", &format!("{AGENT}Body.\n"));
        std::fs::write(ws.join("local/ratified/agents/x/AGENT.md"), "---\nid: x\nwrite: [\"**\"]\n---\n").unwrap();
        let a = row(&staged(&svc).await, "agents/x/AGENT.md").clone();
        assert_eq!(a["apply"], false);
        assert_eq!(reason(&act(&svc, "app.pending_discard", json!({"entry_id": a["entry_id"]})).await), "ratify_unsupported");
        assert!(live(&f, "agents/x/AGENT.md").contains("Body."), "nothing written back");
        #[cfg(unix)]
        {
            let secret = f.root.join("outside.txt");
            std::fs::write(&secret, "MARK-outside-file\n").unwrap();
            std::fs::remove_file(ws.join("local/ratified/GOVERNANCE.md")).unwrap();
            std::os::unix::fs::symlink(&secret, ws.join("local/ratified/GOVERNANCE.md")).unwrap();
            stage(&f, "GOVERNANCE.md", "# Charter\n\nChanged.\n");
            let rows = staged(&svc).await;
            assert!(!serde_json::to_string(&rows).unwrap().contains("MARK-outside-file"), "a linked copy is never read");
            let g = row(&rows, "GOVERNANCE.md");
            assert_eq!((g["apply"].as_bool(), g["held_back"].as_str()), (Some(false), Some("ratify_unsupported")));
        }
    }

}
