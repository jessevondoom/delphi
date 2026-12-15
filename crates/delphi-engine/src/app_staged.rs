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

use super::app_ratify::{full_diff, is_red, refused, secret_key, same};
use super::{err, EngineService};
use crate::ratify::{self, Kind, Proposal, Scope};
use delphi_core::lock::hash;
use delphi_core::proto::{code, RpcError};
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use crate::engine::Engine;

/// The prefix of a staged change's id in the app.
pub const STAGED_PREFIX: &str = "sp-";

/// Charter-class files (§19.9 item 3): in Delphi's own repository their change is never ratified in place from the app (§19.9 item 7).
const CHARTER_CLASS: [&str; 7] = ["GOVERNANCE.md", "REVIEW.md", "SPEC.md", "heuristics.md", "context/heuristics.md", "context/team-heuristics.md", "op:heuristics.md"];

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
    /// The ratified copy no longer has its pin's hash: the diff would be against something nobody ratified.
    pub copy_drift: bool,
    /// The hash [`ratify::apply`] compares (the live text, or the pin of a deleted file).
    pub expected: String,
    pub content_blake3: String,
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

/// Is a line of the diff a `key = value` whose key names a secret (`api_key`, `token`, anything ending `_key` …)? Only changed lines count.
fn names_secret(diff: &str) -> bool {
    diff.lines()
        .filter_map(|l| l.strip_prefix("+ ").or_else(|| l.strip_prefix("- ")))
        .filter_map(|l| l.split_once('='))
        .any(|(k, _)| k.trim().trim_matches('"').rsplit('.').next().is_some_and(secret_key))
}

/// The paths `merge-gates.toml` lists, when the workspace sits in a repository holding one (Delphi's own, §19.9 item 7): the first
/// directory up from the workspace that holds the file. `None` elsewhere. A file that cannot be read as a list counts as listing
/// everything (fail closed).
fn core_repo_gates(ws: &Path) -> Option<Vec<String>> {
    let file = ws.ancestors().map(|d| d.join("merge-gates.toml")).find(|f| f.is_file())?;
    let parsed = std::fs::read_to_string(&file).ok().and_then(|t| toml::from_str::<toml::Value>(&t).ok());
    let paths = parsed.as_ref().and_then(|v| v.get("paths")).and_then(|p| p.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>());
    Some(paths.unwrap_or_else(|| vec!["**".into()]))
}

/// Is `target` held for a terminal in Delphi's own repository: a charter-class file, or a path its `merge-gates.toml` lists?
fn core_repo_held(ws: &Path, target: &str) -> bool {
    let Some(gates) = core_repo_gates(ws) else { return false };
    let bare = target.strip_prefix("op:").unwrap_or(target);
    CHARTER_CLASS.iter().any(|c| c.eq_ignore_ascii_case(target) || c.eq_ignore_ascii_case(bare)) || gates.iter().any(|g| super::app_ratify::glob(g, bare, '/'))
}

/// The diff after the daemon's redactor, and whether a line it adds or removes holds a secret (`app_ratify`'s rule: unchanged lines are
/// masked in what is shown but never make a change a secret one).
fn masked_diff(engine: &Engine, diff: &str) -> (String, bool) {
    let changed: String = diff.lines().filter(|l| l.starts_with("+ ") || l.starts_with("- ")).collect::<Vec<_>>().join("\n");
    (engine.secrets.redact(diff), engine.secrets.redact(&changed) != changed)
}

/// Every staged change the app may be shown, each with its whole diff and hashes: [`ratify::list`] less the specs, which follow the spec
/// flow (§19.9 item 4). Blocking: call it from `spawn_blocking` or a test.
pub(crate) fn staged_changes(engine: &Engine) -> Vec<Staged> {
    let (home, ws) = (&engine.ws.home, &engine.ws.dir);
    ratify::list(home, ws)
        .into_iter()
        .filter(|p| p.kind != Kind::SpecApproval && !p.logical.to_ascii_lowercase().starts_with("specs/"))
        .map(|p| {
            let (old, new) = ratify::proposal_texts(home, ws, &p);
            let target = target_of(&p);
            let whole = full_diff(&old, &new);
            let (diff, masked_secret) = masked_diff(engine, &whole);
            let secret = masked_secret || names_secret(&whole);
            let red = p.kind == Kind::ConfigAccess || is_red("file", &target, &old, &new);
            let (h_old, h_new) = (hash(old.as_bytes()), hash(new.as_bytes()));
            let copy_drift = matches!(p.kind, Kind::Changed | Kind::ConfigAccess | Kind::Deleted) && p.ratified_blake3.as_deref() != Some(h_old.as_str());
            let expected = if p.kind == Kind::Deleted { p.ratified_blake3.clone().unwrap_or_default() } else { h_new.clone() };
            let version = bound("delphi.staged.id.v1", &[&p.id, p.kind.as_str(), &h_old, &h_new]);
            let content_blake3 = bound("delphi.staged.v1", &[&p.id, p.kind.as_str(), &h_old, &h_new, &diff, if red { "red" } else { "" }]);
            Staged { entry_id: format!("{STAGED_PREFIX}{}", &version[..24]), target, diff, red, secret, copy_drift, expected, content_blake3, p }
        })
        .collect()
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
                    json!({"entry_id": s.entry_id, "kind": s.p.kind.as_str(), "proposal": s.p.id, "target": s.target, "summary": summary, "diff": s.diff, "red": s.red, "secret": s.secret, "apply": !s.secret && !s.copy_drift, "content_blake3": s.content_blake3})
                })
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))?;
        Ok(rows)
    }

    /// The staged change an id names now; `ratify_stale` when none has it (it moved, or was answered, since it was drawn).
    async fn staged_by_id(&self, id: &str) -> Result<Staged, RpcError> {
        let engine = Arc::clone(&self.engine);
        let id = id.to_string();
        tokio::task::spawn_blocking(move || staged_changes(&engine).into_iter().find(|s| s.entry_id == id))
            .await
            .map_err(|e| err(-32000, e.to_string()))?
            .ok_or_else(|| refused("ratify_stale", "that staged change moved or was answered since it was drawn; open the list again"))
    }

    /// `app.pending_ratify {entry_id: "sp-…", content_blake3}` (§19.9 item 6): ratify one staged change as drawn.
    pub(super) async fn staged_ratify_for_app(&self, id: &str, given: &str, by: &str) -> RpcOutcome {
        // GOVERNANCE §5.7: the app approves a staged change only for a key that holds `ratify`, read again now.
        let key = by.strip_prefix("app:").unwrap_or(by);
        self.app_holds(key, "ratify").map_err(|why| err(code::FORBIDDEN, format!("{why}; a staged change is ratified in the app only by a key that also holds `ratify` (GOVERNANCE §5.7)")))?;
        let s = self.staged_by_id(id).await?;
        if !(given.len() == 64 && same(given, &s.content_blake3)) {
            return Err(refused("ratify_stale", "the hash is not the one this daemon gave for that change as drawn; open the list again"));
        }
        let (home, ws) = (self.engine.ws.home.clone(), self.engine.ws.dir.clone());
        if s.p.kind == Kind::SpecApproval || s.target.to_ascii_lowercase().starts_with("specs/") {
            return Err(refused("ratify_refused", "specs/ files are not ratified in the app; they follow the spec flow"));
        }
        if s.secret {
            return Err(refused("ratify_secret", "a secret is ratified at a terminal, never through the app"));
        }
        if s.copy_drift {
            return Err(refused("ratify_unsupported", "the ratified copy no longer matches its pin; answer this change at a terminal"));
        }
        if s.p.kind != Kind::ConfigAccess {
            ratify::path_safe(&home, &ws, s.p.scope, &s.p.logical).map_err(|m| refused("ratify_unsupported", &m))?;
        }
        if core_repo_held(&ws, &s.target) {
            return Err(refused("ratify_core_repo", "in Delphi's own repository a charter-class or gate-listed change is never ratified in place; answer it at a terminal (the branch path is slice R4's)"));
        }
        let m = self.mission_at(None, None).await?;
        let who = crate::engine::Asker { m: &m, task_id: "app-ratify", span_id: "", role: "operator" };
        let summary = format!("ratify staged {}", s.target);
        if let Some((hook, why)) = self.engine.hook_denial(&who, "ratify", &s.target, &summary, if s.red { "red" } else { "amber" }, &json!({"kind": "staged", "target": s.target, "red": s.red, "by": by})).await.map_err(|e| err(-32000, e.to_string()))? {
            return Err(refused("ratify_denied", &format!("the deny hook `{hook}` refused it: {}", why.chars().take(200).collect::<String>())));
        }
        let (pid, expected) = (s.p.id.clone(), s.expected.clone());
        let applied = tokio::task::spawn_blocking(move || ratify::apply(&home, &ws, &pid, &expected)).await.map_err(|e| err(-32000, e.to_string()))?;
        let pin = match applied {
            Ok(pin) => pin,
            Err(ratify::RatifyError::Stale { .. }) | Err(ratify::RatifyError::NoSuchProposal(_)) => return Err(refused("ratify_stale", "the change moved as it was ratified; nothing was ratified")),
            Err(e) => return Err(err(code::INVALID_PARAMS, e.to_string())),
        };
        // Committed from here: a failure to record or reload is a warning on a ratified change, never a refusal to retry.
        let mut warnings = Vec::new();
        if let Err(e) = self.ratify_recorded(&m, &s.p.id, &pin, by).await {
            warnings.push(format!("ratified, but recording it failed: {}", e.message.chars().take(200).collect::<String>()));
        }
        if s.p.kind == Kind::ConfigAccess {
            match crate::boot::reload(&self.engine) {
                Ok(r) => self.set_notices(r.notices.into_iter().chain(r.restart).collect()),
                Err(e) => warnings.push(format!("ratified, but the daemon could not reload its configuration: {}", e.chars().take(200).collect::<String>())),
            }
        }
        Ok(json!({"ratified": s.entry_id, "target": s.target, "blake3": pin, "red": s.red, "warnings": warnings}))
    }

    /// `app.pending_discard {entry_id: "sp-…"}`: reject one staged change as drawn, the console's `ratify.reject`.
    pub(super) async fn staged_discard_for_app(&self, id: &str, by: &str) -> RpcOutcome {
        let s = self.staged_by_id(id).await?;
        if matches!(s.p.kind, Kind::ConfigAccess | Kind::SpecApproval) {
            return Err(refused("ratify_unsupported", "a config or spec change is put back at a terminal, as at the console"));
        }
        let (home, ws) = (self.engine.ws.home.clone(), self.engine.ws.dir.clone());
        ratify::path_safe(&home, &ws, s.p.scope, &s.p.logical).map_err(|m| refused("ratify_unsupported", &m))?;
        let m = self.mission_at(None, None).await?;
        let (pid, expected) = (s.p.id.clone(), s.expected.clone());
        match tokio::task::spawn_blocking(move || ratify::reject(&home, &ws, &pid, &expected)).await.map_err(|e| err(-32000, e.to_string()))? {
            Ok(()) => {}
            Err(ratify::RatifyError::Stale { .. }) | Err(ratify::RatifyError::NoSuchProposal(_)) => return Err(refused("ratify_stale", "the change moved as it was rejected; nothing was put back")),
            Err(e) => return Err(err(code::INVALID_PARAMS, e.to_string())),
        }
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
}
