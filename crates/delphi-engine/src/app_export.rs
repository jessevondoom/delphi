//! Export and pin from the desktop app (`specs/138b` §2.2 P4a; rows 36, 51 pin).
//!
//! - **Export** (`app.export`, the `private` grant, no seat): the daemon builds the Markdown from its own log of every session of the
//!   mission ([`crate::export`]), each part through the label gate at the page-export sink. The app takes ids and fixed words only
//!   (`mission_id`, `scope`, `session`); the bridge writes the reply, unchanged, into the operator's Downloads folder.
//! - **Pin** (`app.notes_pin`, the `control` grant, no seat: a record of the operator's selection, as the console's `/pin` is): a
//!   finished reply by its task id, or a knowledge-base document by its pointer (a passage and typed text wait for a form in the
//!   window). Each is bound by the daemon's hash of what the app drew (the reply as `observe.state` shows it, the document as `kb.get` served
//!   it); a changed one is refused. The entry is appended in the console's `/pin` format (P1's strict heading), its text inert (control
//!   characters out, a heading line escaped), with a line naming its author, its source's most-tainted level and `selected_by: app:<key
//!   name>`; the same provenance is written to the mission's log (`notes.pinned`), which `app.notes_get` reads, since the file itself
//!   can be written by more than the daemon. The notebook's front matter never claims more trust than its least trusted entry, and an
//!   entry the operator did not type never carries `author: operator`.
//! - **The learning signal** (`specs/146` §17.1 item 5, row 70): after a pin of a reply, or an export, has succeeded for a key whose
//!   record holds `control` (read again at the call; a `private`-only export records nothing), the daemon appends
//!   the console's `answer.accepted` event for the answer it was bound to (the pinned reply; the last reply the export kept), with the
//!   console's fields (`how`, `output_seq`, the task id), all derived from the log, never from the request. Once per (mission, answer):
//!   a pin and an export of one answer, a retry, or two calls at once append one in all. A failed append is written to the error log and
//!   the pin or export stands. It is a learning signal only: no taint, trust or ratified state changes.

use super::{err, EngineService};
use crate::export::{inert_text, is_session_id, last_output, role_of, running_labels, taint_at, Scope};
use delphi_core::event::EventEnvelope;
use delphi_core::proto::code;
use delphi_core::provenance::Tier;
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

/// What a pin of a document is told when it is not pinned, whatever the cause: no such document, a changed one, or one the key may not
/// read without `private`. One sentence, so a refusal says nothing of what the key cannot see.
pub const DOC_REFUSED: &str = "that document is not one this key can pin as it was drawn: open it again";
/// The longest pointer a pin takes.
pub const POINTER_MAX: usize = 512;

/// One pin at a time: the notebook is read, extended and replaced whole, and its provenance written to the log, under this lock.
static PIN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// One accept at a time, so the check that an answer is not yet accepted and the append are one step (`specs/146` §17.1 item 5).
static ACCEPT: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Workspaces whose next `answer.accepted` append fails, for the tests of a failed event write.
#[cfg(test)]
pub(crate) static FAIL_ACCEPT_IN: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Workspaces where a test runs a step inside the accept lock just before the `control` re-check: (workspace, step given the home).
#[cfg(test)]
pub(crate) static BEFORE_CONTROL_CHECK: std::sync::Mutex<Vec<(std::path::PathBuf, StepOnHome)>> = std::sync::Mutex::new(Vec::new());

/// A test's step, given the workspace's home.
#[cfg(test)]
pub(crate) type StepOnHome = fn(&std::path::Path);

/// The console's `answer.accepted` event (`answer.accept`, `/pin` and `/export`) for the reply `out`: `how` and `output_seq`, and the reply's
/// task id. Nothing else, so the learning stager reads it exactly as it reads the console's.
pub fn accepted_event(mission: &str, out: &EventEnvelope, how: &str) -> EventEnvelope {
    let mut ev = EventEnvelope::new(mission, "answer.accepted", json!({"how": how, "output_seq": out.seq}));
    ev.task_id = out.task_id.clone();
    ev
}

/// Has the answer (the reply of `task` at log sequence `seq`) already been accepted in this log, by the app or by the console?
pub fn already_accepted(events: &[EventEnvelope], task: &str, seq: u64) -> bool {
    events.iter().any(|e| e.kind == "answer.accepted" && e.task_id.as_deref() == Some(task) && e.payload["output_seq"].as_u64() == Some(seq))
}

fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A task id as the daemon makes them (`t_` and digits).
pub fn is_task_id(s: &str) -> bool {
    s.len() <= 24 && s.strip_prefix("t_").is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

/// A knowledge-base pointer the app may name (`specs/138b` §2.2 P4b item 4's form): a relative path of printable characters with no
/// whitespace, control or bidirectional character, no `..` segment, not starting with `/` or `-`.
pub fn is_pointer(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= POINTER_MAX
        && !s.starts_with('/')
        && !s.starts_with('-')
        && !s.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}' | '\\'))
        && !s.split('/').any(|seg| seg == ".." || seg == "." || seg.is_empty())
}

/// A level from a document's `source_type` name; anything not one of the six is the lowest.
fn tier_named(name: &str) -> Tier {
    [Tier::L0, Tier::L1, Tier::L2, Tier::L3, Tier::L4, Tier::L5].into_iter().find(|t| t.name() == name || t.as_str() == name).unwrap_or(Tier::L0)
}

fn query_escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// What a pin writes: the heading's attribution, the entry's author, its level, its text, and the ids for the record.
struct Pinned {
    attribution: String,
    author: String,
    taint: Tier,
    body: String,
    ids: Value,
    /// For a reply: its task id and the log sequence of the reply that was bound, the answer the pin accepts.
    reply: Option<(String, u64)>,
}

/// The notebook's front matter when the app makes it: no `author: operator`, and the level of its least trusted entry.
fn front_matter(mission: &str, now: &str, tier: Tier) -> String {
    format!("---\nid: notes-{mission}\ntitle: \"Mission notebook\"\nauthor: notebook\ntimestamp: {now}\nsource_type: {}\nconfidence: medium\nstatus: active\nsource_mission: {mission}\ntags: [notes]\n---\n\n# Notebook\n\nPinned by the operator. Each entry says where it came from, who wrote it and how far it is trusted.\n", tier.name())
}

/// The notebook with `entry` appended: its front matter's `source_type` lowered to `tier` when that is lower, and an `author: operator`
/// line replaced, since the notebook now holds text the operator did not type.
pub fn with_entry(existing: Option<&str>, mission: &str, now: &str, tier: Tier, entry: &str) -> String {
    let Some(text) = existing else { return format!("{}{entry}", front_matter(mission, now, tier)) };
    let Some((front, rest)) = text.strip_prefix("---\n").and_then(|r| r.split_once("\n---\n")) else {
        // No front matter: one is put first, so a reader of the file sees the level.
        return format!("{}{text}{entry}", front_matter(mission, now, tier));
    };
    let front: Vec<String> = front
        .lines()
        .map(|l| match l.split_once(':') {
            Some(("source_type", v)) => format!("source_type: {}", tier_named(v.trim()).min(tier).name()),
            Some(("author", v)) if v.trim().trim_matches(|c| c == '"' || c == '\'').trim().eq_ignore_ascii_case("operator") => "author: notebook".to_string(),
            _ => l.to_string(),
        })
        .collect();
    let front = if front.iter().any(|l| l.starts_with("source_type:")) { front } else { [front, vec![format!("source_type: {}", tier.name())]].concat() };
    format!("---\n{}\n---\n{rest}{entry}", front.join("\n"))
}

/// Replace `file` with `text`: written to a new file beside it (created, never opened through a link) and renamed over it, so a link
/// planted at the notebook's name is replaced, never followed.
fn replace(file: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let dir = file.parent().ok_or_else(|| std::io::Error::other("no folder"))?;
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".notes.md.{}.{}", std::process::id(), delphi_core::server::random_token().map(|t| t[..12].to_string()).unwrap_or_default()));
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let done = f.write_all(text.as_bytes()).and_then(|_| f.sync_all()).and_then(|_| std::fs::rename(&tmp, file));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// The notebook as it is, for a pin: `None` when there is none. A link at its name, or anything that is not a file, is refused.
fn read_notebook(file: &Path) -> Result<Option<String>, String> {
    use std::io::Read;
    let Some(f) = open_plain(file)? else { return Ok(None) };
    if f.metadata().map_err(|e| e.to_string())?.len() > 4 * 1024 * 1024 {
        return Err("the notebook is over 4 MB: pin at a terminal, or start a new mission".into());
    }
    let mut text = String::new();
    f.take(4 * 1024 * 1024).read_to_string(&mut text).map_err(|e| e.to_string())?;
    Ok(Some(text))
}

/// What a notebook read says when a link, or anything but one plain file, is at the notebook's name.
pub const NOT_PLAIN: &str = "the notebook is not a plain file: it is not read or pinned";

/// Open the notebook for reading without following a link (`O_NOFOLLOW`), then check that what was opened is the regular file at that
/// name now (same device and inode, one link), so a link swapped in between is caught (red-team verification read of #1071). `None`
/// when there is no notebook.
pub fn open_plain(file: &Path) -> Result<Option<std::fs::File>, String> {
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW);
    }
    let f = match opts.open(file) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(NOT_PLAIN.into()),
    };
    let opened = f.metadata().map_err(|e| e.to_string())?;
    let named = std::fs::symlink_metadata(file).map_err(|_| NOT_PLAIN.to_string())?;
    if !opened.is_file() || !named.file_type().is_file() {
        return Err(NOT_PLAIN.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened.dev() != named.dev() || opened.ino() != named.ino() || opened.nlink() != 1 {
            return Err(NOT_PLAIN.into());
        }
    }
    Ok(Some(f))
}

/// The provenance `app.notes_pin` wrote to the log, by the entry's heading (`(at, attribution)`): its author, level, `selected_by` and
/// the hash of the entry's text, so an entry edited or forged in the file is not given another's provenance.
pub fn pin_records(events: &[EventEnvelope]) -> HashMap<(String, String), Value> {
    events.iter().filter(|e| e.kind == "notes.pinned").map(|e| ((e.payload["at"].as_str().unwrap_or("").to_string(), e.payload["attribution"].as_str().unwrap_or("").to_string()), e.payload.clone())).collect()
}

impl EngineService {
    /// Append `answer.accepted` for the reply of `task` at log sequence `seq`, once per (mission, answer) (`specs/146` §17.1 item 5): the
    /// check that no event names the answer and the append are one step under [`ACCEPT`], for the app's pin and export and the console's
    /// `answer.accept` alike. `Ok(true)` when it was appended now, `Ok(false)` when there was nothing to append (already accepted, no such
    /// reply, or an escalation), `Err` when the append failed.
    ///
    /// `control_of` names the app key an app pin or export acts for (`None` for the console): its record is read again inside the lock,
    /// immediately before the append, and anything but a record that holds `control` (a revoked grant, a key gone, a record that cannot be
    /// read) appends nothing (review t_0009 and t_0010, P0). Dispatch-time authority is the rule for every app method; this narrows the
    /// window to the append and does not serialize against a revocation.
    pub(super) async fn accept_answer(&self, m: &std::sync::Arc<crate::mission::MissionState>, task: &str, seq: u64, how: &str, control_of: Option<&str>) -> Result<bool, String> {
        let _one = ACCEPT.lock().await;
        let events = m.replay().map_err(|e| e.to_string())?;
        let Some(out) = events.iter().find(|e| e.seq == seq && e.kind == "task.output" && e.task_id.as_deref() == Some(task)) else { return Ok(false) };
        if out.payload["status"] == "escalated" || already_accepted(&events, task, seq) {
            return Ok(false);
        }
        if let Some(key) = control_of {
            #[cfg(test)]
            for (_, step) in BEFORE_CONTROL_CHECK.lock().unwrap().iter().filter(|(w, _)| w == &self.engine.ws.dir) {
                step(&self.engine.ws.home);
            }
            if self.app_holds(key, "control").is_err() {
                return Ok(false);
            }
        }
        #[cfg(test)]
        if FAIL_ACCEPT_IN.lock().unwrap().contains(&self.engine.ws.dir) {
            return Err("the event could not be written (a test's failure)".into());
        }
        m.append(accepted_event(&m.id, out, how)).await.map(|_| true).map_err(|e| e.to_string())
    }

    /// [`EngineService::accept_answer`] after an app pin or export: a failure is written to the error log with the answer's id and
    /// nothing else happens, so the pin or export stands.
    async fn accept_answer_logged(&self, m: &std::sync::Arc<crate::mission::MissionState>, task: &str, seq: u64, how: &str, key: &str) {
        if let Err(e) = self.accept_answer(m, task, seq, how, Some(key)).await {
            delphi_core::elog::error("daemon", "answer_accept_failed", &format!("answer.accepted for reply {task} (output {seq}) after an app {how} was not written: {e}"), json!({"mission": m.id, "task": task, "kind": how, "reason": e}));
        }
    }

    /// `app.export {mission_id?, scope, session?}` (`specs/138b` §2.2 P4a item 1, AC-9; `private`, no seat): the daemon-built Markdown
    /// of one session (the latest, or `session`) or of every session of the mission, with what was left out. The app scope's alone.
    pub(super) async fn export_for_app(&self, p: Value, accept_for: Option<&str>) -> RpcOutcome {
        let Some(obj) = p.as_object() else { return Err(err(code::INVALID_PARAMS, "the parameters are one object")) };
        if let Some(k) = obj.keys().find(|k| !["mission_id", "scope", "session"].contains(&k.as_str())) {
            let shown: String = k.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(24).collect();
            return Err(err(code::INVALID_PARAMS, format!("`app.export` takes mission_id, scope and session and nothing else; `{shown}` is not one of them")));
        }
        let scope = match (p["scope"].as_str(), &p["session"]) {
            (Some("mission"), Value::Null) => Scope::Mission,
            (Some("session"), Value::Null) => Scope::Session(None),
            (Some("session"), Value::String(s)) if is_session_id(s) => Scope::Session(Some(s.clone())),
            _ => return Err(err(code::INVALID_PARAMS, "`scope` is `session` (with an optional `session` id, `s_` and digits) or `mission`")),
        };
        let m = self.app_existing_mission(&p).await?;
        let events = m.replay().map_err(|e| err(-32000, e.to_string()))?;
        let (ws, home, mission) = (self.engine.ws.dir.clone(), self.engine.ws.home.clone(), m.id.clone());
        let now = delphi_core::time::now_rfc3339();
        let which = if scope == Scope::Mission { "mission" } else { "session" };
        let (built, reply) = tokio::task::spawn_blocking(move || {
            let mut labels: HashMap<String, crate::label::Label> = HashMap::new();
            let mut label_of = |role: &str| labels.entry(role.to_string()).or_insert_with(|| crate::label::given(&ws, &home, &mission, role)).clone();
            let quotes_ok = |text: &str| crate::held_text::check_files(&home, &[("part.md".to_string(), text.as_bytes().to_vec())]).is_ok();
            crate::export::build(&mission, &events, &scope, &mut label_of, &quotes_ok, &now).map(|b| {
                let reply = b.last_reply.and_then(|i| Some((events[i].task_id.clone()?, events[i].seq)));
                (b, reply)
            })
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))?
        .map_err(|e| err(code::NOT_FOUND, e))?;
        // `specs/146` §17.1 item 5: the export succeeded, so the last reply it kept is an answer the operator kept; recorded only for a
        // key that holds `control`.
        if let (Some((task, seq)), Some(key)) = (reply, accept_for) {
            self.accept_answer_logged(&m, &task, seq, "export", key).await;
        }
        let left: Vec<Value> = built.left_out.iter().map(|(r, n)| json!({"reason": r, "count": n})).collect();
        Ok(json!({"mission_id": m.id, "scope": which, "sessions": built.sessions, "markdown": built.markdown, "left_out": left}))
    }

    /// `app.notes_pin {mission_id, from, content_blake3}` (`specs/138b` §2.2 P4a item 2, AC-9, AC-23; `control`, no seat), for the key
    /// `by` (`app:<key name>`). `from` is `{task_id}` (a finished reply) or `{pointer}` (a knowledge-base document), each bound by
    /// `content_blake3`, the daemon's hash of what the app drew. A passage (`range`) and typed text (`text`) are not taken until the window
    /// has a form for them (red-team read of #1071, P1 item 3). `may_read_private`: the key holds `private`; without it a document the
    /// index labels private (or cannot label) is refused, with the same words as a document that does not exist or changed, so a pin
    /// cannot tell a key what it may not read (P1 item 1).
    pub(super) async fn pin_for_app(&self, p: &Value, by: &str, may_read_private: bool, accept_for: Option<&str>) -> Result<(Value, Value), (Value, delphi_core::proto::RpcError)> {
        let bad = |m: &str| (json!({}), err(code::INVALID_PARAMS, m));
        let Some(from) = p["from"].as_object() else { return Err(bad("`from` is {task_id} or {pointer}")) };
        let Some(h) = p["content_blake3"].as_str().filter(|h| is_hash(h)).map(str::to_string) else {
            return Err(bad("`content_blake3` is the daemon's hash of what was drawn: 64 lower-case hex digits"));
        };
        if !p["mission_id"].is_string() {
            return Err(bad("`mission_id` names the mission the item was drawn in"));
        }
        let keys: Vec<&str> = from.keys().map(String::as_str).collect();
        let m = self.app_existing_mission(p).await.map_err(|e| (json!({}), e))?;
        let pinned = match keys.as_slice() {
            ["task_id"] => {
                let task = from["task_id"].as_str().filter(|t| is_task_id(t)).ok_or_else(|| bad("`task_id` is a task's id (`t_` and digits)"))?.to_string();
                let ids = json!({"from": "reply", "task_id": task});
                let events = m.replay().map_err(|e| (ids.clone(), err(-32000, e.to_string())))?;
                let at = last_output(&events, &task).ok_or_else(|| (ids.clone(), err(code::NOT_FOUND, "that task has no finished reply")))?;
                let shown = crate::observe::shown_output(events[at].payload["text"].as_str().unwrap_or(""));
                if blake3::hash(shown.as_bytes()).to_hex().as_str() != h {
                    return Err((ids, err(code::INVALID_PARAMS, "the reply is not the one drawn: open it again")));
                }
                // The export's gates (red-team verification read of #1071, P1 item 3): the label in force at the reply, as the export
                // computes it, needs `private` when it is private or cannot be computed; and the held-source quotation bound, always.
                let (ws, home, mission, text, evs) = (self.engine.ws.dir.clone(), self.engine.ws.home.clone(), m.id.clone(), shown.clone(), events.clone());
                let (label_ok, quotes_ok) = tokio::task::spawn_blocking(move || {
                    let mut labels: HashMap<String, crate::label::Label> = HashMap::new();
                    let mut label_of = |role: &str| labels.entry(role.to_string()).or_insert_with(|| crate::label::given(&ws, &home, &mission, role)).clone();
                    let label = running_labels(&evs, &mut label_of).swap_remove(at);
                    (!matches!(crate::export::gate(&label), Err(0 | 1)), crate::held_text::check_files(&home, &[("reply.md".to_string(), text.into_bytes())]).is_ok())
                })
                .await
                .map_err(|e| (ids.clone(), err(-32000, e.to_string())))?;
                if !label_ok && !may_read_private {
                    return Err((ids, err(code::FORBIDDEN, "this reply carries private or unlabelled content: pinning it needs the `private` grant")));
                }
                if !quotes_ok {
                    return Err((ids, err(code::INVALID_PARAMS, "this reply quotes more of a held source than may be kept: it is not pinned")));
                }
                let role = role_of(&events, &task).unwrap_or_else(|| "an agent".to_string());
                let reply = (events[at].payload["status"] != "escalated").then(|| (task.clone(), events[at].seq));
                Pinned { attribution: format!("{role} (reply {task})"), author: role, taint: taint_at(&events, at), body: shown, ids, reply }
            }
            ["pointer"] => {
                let pointer = from["pointer"].as_str().filter(|s| is_pointer(s)).ok_or_else(|| bad("`pointer` is a knowledge-base path: no whitespace, control or bidirectional character, no `..`"))?.to_string();
                let ids = json!({"from": "document", "pointer": pointer});
                let (ws, home, target, path) = (self.engine.ws.dir.clone(), self.engine.ws.home.clone(), format!("/v1/doc?path={}", query_escape(&pointer)), pointer.clone());
                // One refusal for every way a document is not pinned: absent, changed, or not this key's to read.
                let refused = || (json!({"from": "document"}), err(code::INVALID_PARAMS, DOC_REFUSED));
                let served = tokio::task::spawn_blocking(move || -> Result<Option<Value>, crate::kb::KbError> {
                    let mut kb = crate::kb::Kb::open(&ws.join("local/state.db"))?;
                    kb.refresh(&ws, "")?;
                    if !may_read_private {
                        let lib = crate::library::Library::in_home(&home).with_workspace(&ws);
                        let label = crate::egress::index_label(&crate::label::Labeller::new(Some(&lib), Some(&ws)), &kb, &path);
                        if label.has(crate::label::Mark::Personal) || label.has(crate::label::Mark::LibraryPrivate) {
                            return Ok(None);
                        }
                    }
                    let r = crate::kbserve::Reader { kb: &kb, ws: &ws, operator: may_read_private, home: Some(home.as_path()), remote: false }.get(&target);
                    Ok((r.status == 200).then_some(r.body))
                })
                .await
                .map_err(|e| (ids.clone(), err(-32000, e.to_string())))?
                .map_err(|e| (ids.clone(), err(-32000, e.to_string())))?;
                let body = served.ok_or_else(refused)?;
                if body["blake3"].as_str() != Some(h.as_str()) {
                    return Err(refused());
                }
                let taint = tier_named(body["trust"].as_str().unwrap_or(""));
                Pinned { attribution: format!("read {pointer}"), author: format!("the document {pointer}"), taint, body: format!("{pointer}\nblake3:{h}"), ids, reply: None }
            }
            _ => return Err(bad("`from` is {task_id} or {pointer}")),
        };
        let body = inert_text(&pinned.body);
        if body.is_empty() {
            return Err((pinned.ids, err(code::INVALID_PARAMS, "there is nothing to pin")));
        }
        let attribution: String = pinned.attribution.chars().map(|c| if c.is_control() { ' ' } else { c }).take(200).collect::<String>().trim().to_string();
        let selected: String = by.chars().filter(|c| !c.is_control()).take(80).collect();
        let entry_text = format!("> pinned from the app · author: {} · trust: {} ({}) · selected by {selected}\n\n{body}", pinned.author, pinned.taint.name(), pinned.taint.as_str());
        let file = delphi_core::sessions::dir(&self.engine.ws.dir, &m.id).join("notes.md");
        let _one = PIN.lock().await;
        let at = delphi_core::time::now_rfc3339();
        // The log's record first (red-team read of #1071, P2): an entry in the file is only ever trusted with a record already in the log,
        // and a record whose entry never reached the file vouches for nothing.
        let record = json!({"at": at, "attribution": attribution, "author": pinned.author, "taint": pinned.taint.name(), "tier": pinned.taint.as_str(),
                            "selected_by": selected, "entry_blake3": blake3::hash(entry_text.trim().as_bytes()).to_hex().to_string(), "ids": pinned.ids});
        m.append(EventEnvelope::new(&m.id, "notes.pinned", record)).await.map_err(|e| (pinned.ids.clone(), err(-32000, e.to_string())))?;
        let entry = format!("\n## {at} · {attribution}\n\n{entry_text}\n");
        let (mission, taint, at2) = (m.id.clone(), pinned.taint, at.clone());
        let written = tokio::task::spawn_blocking(move || -> Result<(), String> {
            let existing = read_notebook(&file)?;
            replace(&file, &with_entry(existing.as_deref(), &mission, &at2, taint, &entry)).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| (pinned.ids.clone(), err(-32000, e.to_string())))?;
        written.map_err(|e| (pinned.ids.clone(), err(-32000, e)))?;
        // `specs/146` §17.1 item 5: the pin succeeded, so the reply it was bound to is an answer the operator kept. A document is not.
        if let (Some((task, seq)), Some(key)) = (pinned.reply, accept_for) {
            self.accept_answer_logged(&m, &task, seq, "pin", key).await;
        }
        Ok((pinned.ids, json!({"mission_id": m.id, "pinned": true, "at": at, "taint": pinned.taint.name()})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_138b_ac_23_the_notebooks_front_matter_never_claims_more_than_its_least_trusted_entry() {
        let made = with_entry(None, "m1", "2026-12-07T10:00:00.000Z", Tier::L0, "\n## e\n");
        assert!(made.contains("source_type: external_untrusted") && made.contains("author: notebook") && !made.contains("author: operator"), "{made}");
        // A console-made notebook: `author: operator`, `internal_generated`.
        let console = "---\nid: notes-m1\ntitle: \"Mission notebook\"\nauthor: operator\ntimestamp: t\nsource_type: internal_generated\n---\n\n# Notebook\n";
        for quoted in ["author: 'operator'", "author: \"operator\"", "author:  Operator "] {
            let made = with_entry(Some(&console.replace("author: operator", quoted)), "m1", "t", Tier::L5, "\n## e\n");
            assert!(made.contains("author: notebook") && !made.to_lowercase().contains("author: 'operator'") && !made.contains("\"operator\""), "{made}");
        }
        let lowered = with_entry(Some(console), "m1", "t", Tier::L0, "\n## e\n");
        assert!(lowered.contains("source_type: external_untrusted") && !lowered.contains("author: operator") && lowered.ends_with("# Notebook\n\n## e\n"), "{lowered}");
        // A more trusted entry never raises it.
        let kept = with_entry(Some(&lowered), "m1", "t", Tier::L5, "\n## f\n");
        assert!(kept.contains("source_type: external_untrusted"), "{kept}");
    }

    #[test]
    fn spec_138b_ac_9_ids_are_checked_for_their_form() {
        for ok in ["kb/notes/a.md", "context/lessons/x-y_z.md", "missions/m1/research/notes.md"] {
            assert!(is_pointer(ok), "{ok}");
        }
        for bad in ["", "/etc/passwd", "../x", "kb/../x", "kb//x", "-rf", "kb/a b.md", "kb/a\u{202e}.md", "kb\\a", "kb/./a"] {
            assert!(!is_pointer(bad), "{bad:?}");
        }
        assert!(is_task_id("t_0001") && !is_task_id("t_") && !is_task_id("t_1;rm") && !is_task_id("x_1"));
        assert_eq!(query_escape("kb/a b&c.md"), "kb/a%20b%26c.md");
    }
}
