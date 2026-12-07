//! Export and pin from the desktop app (`specs/138b` §2.2 P4a; rows 36, 51 pin).
//!
//! - **Export** (`app.export`, the `private` grant, no seat): the daemon builds the Markdown from its own log of every session of the
//!   mission ([`crate::export`]), each part through the label gate at the page-export sink. The app takes ids and fixed words only
//!   (`mission_id`, `scope`, `session`); the bridge writes the reply, unchanged, into the operator's Downloads folder.
//! - **Pin** (`app.notes_pin`, the `control` grant, no seat: a record of the operator's selection, as the console's `/pin` is): a
//!   finished reply by its task id, a knowledge-base document or a passage of it by its pointer, or text the operator typed. A reply or a
//!   document is bound by the daemon's hash of what the app drew (the reply as `observe.state` shows it, the document as `kb.get` served
//!   it); a changed one is refused. The entry is appended in the console's `/pin` format (P1's strict heading), its text inert (control
//!   characters out, a heading line escaped), with a line naming its author, its source's most-tainted level and `selected_by: app:<key
//!   name>`; the same provenance is written to the mission's log (`notes.pinned`), which `app.notes_get` reads, since the file itself
//!   can be written by more than the daemon. The notebook's front matter never claims more trust than its least trusted entry, and an
//!   entry the operator did not type never carries `author: operator`.

use super::{err, EngineService};
use crate::export::{inert_text, is_session_id, reply_taint, role_of, Scope};
use delphi_core::event::EventEnvelope;
use delphi_core::proto::code;
use delphi_core::provenance::Tier;
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

/// The longest text a pin of typed text takes, in characters.
pub const PIN_TEXT_MAX: usize = 4_000;
/// The longest pointer a pin takes.
pub const POINTER_MAX: usize = 512;
/// The most lines of a passage a pin quotes (the console's `QUOTE_LINES`); the pointer and the hash cover the rest.
pub const QUOTE_LINES: usize = 40;
/// The longest passage a pin names, in lines.
pub const PASSAGE_MAX_LINES: usize = 2_000;

/// One pin at a time: the notebook is read, extended and replaced whole, and its provenance written to the log, under this lock.
static PIN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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
            Some(("author", v)) if v.trim().trim_matches('"') == "operator" => "author: notebook".to_string(),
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
    match std::fs::symlink_metadata(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
        Ok(m) if !m.file_type().is_file() => Err("the notebook is not a plain file: not pinned".into()),
        Ok(m) if m.len() > 4 * 1024 * 1024 => Err("the notebook is over 4 MB: pin at a terminal, or start a new mission".into()),
        Ok(_) => std::fs::read_to_string(file).map(Some).map_err(|e| e.to_string()),
    }
}

/// The provenance `app.notes_pin` wrote to the log, by the entry's heading (`(at, attribution)`): its author, level, `selected_by` and
/// the hash of the entry's text, so an entry edited or forged in the file is not given another's provenance.
pub fn pin_records(events: &[EventEnvelope]) -> HashMap<(String, String), Value> {
    events.iter().filter(|e| e.kind == "notes.pinned").map(|e| ((e.payload["at"].as_str().unwrap_or("").to_string(), e.payload["attribution"].as_str().unwrap_or("").to_string()), e.payload.clone())).collect()
}

impl EngineService {
    /// `app.export {mission_id?, scope, session?}` (`specs/138b` §2.2 P4a item 1, AC-9; `private`, no seat): the daemon-built Markdown
    /// of one session (the latest, or `session`) or of every session of the mission, with what was left out. The app scope's alone.
    pub(super) async fn export_for_app(&self, p: Value) -> RpcOutcome {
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
        let built = tokio::task::spawn_blocking(move || {
            let mut labels: HashMap<String, crate::label::Label> = HashMap::new();
            let mut label_of = |role: &str| labels.entry(role.to_string()).or_insert_with(|| crate::label::given(&ws, &home, &mission, role)).clone();
            let quotes_ok = |text: &str| crate::held_text::check_files(&home, &[("part.md".to_string(), text.as_bytes().to_vec())]).is_ok();
            crate::export::build(&mission, &events, &scope, &mut label_of, &quotes_ok, &now)
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))?
        .map_err(|e| err(code::NOT_FOUND, e))?;
        let left: Vec<Value> = built.left_out.iter().map(|(r, n)| json!({"reason": r, "count": n})).collect();
        Ok(json!({"mission_id": m.id, "scope": which, "sessions": built.sessions, "markdown": built.markdown, "left_out": left}))
    }

    /// `app.notes_pin {mission_id?, from, content_blake3?}` (`specs/138b` §2.2 P4a item 2, AC-9, AC-23; `control`, no seat), for the key
    /// `by` (`app:<key name>`). `from` is `{task_id}` (a finished reply), `{pointer, range?}` (a document, or lines `[first, last]` of
    /// it) or `{text}` (typed); a reply or a document needs `content_blake3`, the daemon's hash of what the app drew.
    pub(super) async fn pin_for_app(&self, p: &Value, by: &str) -> Result<(Value, Value), (Value, delphi_core::proto::RpcError)> {
        let bad = |m: &str| (json!({}), err(code::INVALID_PARAMS, m));
        let Some(from) = p["from"].as_object() else { return Err(bad("`from` is one of {task_id}, {pointer, range?} or {text}")) };
        let hash = match &p["content_blake3"] {
            Value::Null => None,
            Value::String(h) if is_hash(h) => Some(h.clone()),
            _ => return Err(bad("`content_blake3` is the daemon's hash of what was drawn: 64 lower-case hex digits")),
        };
        let mut keys: Vec<&str> = from.keys().map(String::as_str).collect();
        keys.sort_unstable();
        let m = self.app_existing_mission(p).await.map_err(|e| (json!({}), e))?;
        let pinned = match keys.as_slice() {
            ["task_id"] => {
                let task = from["task_id"].as_str().filter(|t| is_task_id(t)).ok_or_else(|| bad("`task_id` is a task's id (`t_` and digits)"))?.to_string();
                let ids = json!({"from": "reply", "task_id": task});
                let h = hash.ok_or_else(|| (ids.clone(), err(code::INVALID_PARAMS, "a reply is pinned with `content_blake3`, the hash of the reply drawn")))?;
                let events = m.replay().map_err(|e| (ids.clone(), err(-32000, e.to_string())))?;
                let text = events.iter().rev().find(|e| e.kind == "task.output" && e.task_id.as_deref() == Some(task.as_str())).and_then(|e| e.payload["text"].as_str()).ok_or_else(|| (ids.clone(), err(code::NOT_FOUND, "that task has no finished reply")))?;
                let shown = crate::observe::shown_output(text);
                if blake3::hash(shown.as_bytes()).to_hex().as_str() != h {
                    return Err((ids, err(code::INVALID_PARAMS, "the reply is not the one drawn: open it again")));
                }
                let role = role_of(&events, &task).unwrap_or_else(|| "an agent".to_string());
                Pinned { attribution: format!("{role} (reply {task})"), author: role, taint: reply_taint(&events, &task), body: shown, ids }
            }
            ["pointer"] | ["pointer", "range"] => {
                let pointer = from["pointer"].as_str().filter(|s| is_pointer(s)).ok_or_else(|| bad("`pointer` is a knowledge-base path: no whitespace, control or bidirectional character, no `..`"))?.to_string();
                let range = match &from.get("range") {
                    None => None,
                    Some(Value::Array(a)) if a.len() == 2 => match (a[0].as_u64(), a[1].as_u64()) {
                        (Some(x), Some(y)) if x >= 1 && x <= y && y - x < PASSAGE_MAX_LINES as u64 => Some((x as usize, y as usize)),
                        _ => return Err(bad("`range` is [first, last], lines counted from 1, at most 2,000 of them")),
                    },
                    Some(_) => return Err(bad("`range` is [first, last], lines counted from 1, at most 2,000 of them")),
                };
                let ids = json!({"from": if range.is_some() { "passage" } else { "document" }, "pointer": pointer});
                let h = hash.ok_or_else(|| (ids.clone(), err(code::INVALID_PARAMS, "a document or a passage is pinned with `content_blake3`, the hash of what was drawn")))?;
                let (ws, home, target) = (self.engine.ws.dir.clone(), self.engine.ws.home.clone(), format!("/v1/doc?path={}", query_escape(&pointer)));
                let r = tokio::task::spawn_blocking(move || -> Result<crate::kbserve::Reply, crate::kb::KbError> {
                    let mut kb = crate::kb::Kb::open(&ws.join("local/state.db"))?;
                    kb.refresh(&ws, "")?;
                    Ok(crate::kbserve::Reader { kb: &kb, ws: &ws, operator: true, home: Some(home.as_path()), remote: false }.get(&target))
                })
                .await
                .map_err(|e| (ids.clone(), err(-32000, e.to_string())))?
                .map_err(|e| (ids.clone(), err(-32000, e.to_string())))?;
                if r.status != 200 {
                    return Err((ids, err(code::NOT_FOUND, "the knowledge base has no document at that pointer")));
                }
                let text = r.body["text"].as_str().unwrap_or("");
                let taint = tier_named(r.body["trust"].as_str().unwrap_or(""));
                let (said, body) = match range {
                    None => (r.body["blake3"].as_str().unwrap_or("").to_string(), format!("{pointer}\nblake3:{h}")),
                    Some((a, b)) => {
                        let lines: Vec<&str> = text.split('\n').collect();
                        if b > lines.len() {
                            return Err((ids, err(code::INVALID_PARAMS, "the document has fewer lines than that range")));
                        }
                        let passage = &lines[a - 1..b];
                        let quote: Vec<String> = passage.iter().take(QUOTE_LINES).map(|l| format!("> {l}")).collect();
                        let more = if passage.len() > QUOTE_LINES { format!("\n> … ({} more lines)", passage.len() - QUOTE_LINES) } else { String::new() };
                        (blake3::hash(passage.join("\n").as_bytes()).to_hex().to_string(), format!("{pointer}#L{a}-L{b}\nblake3:{h}\n\n{}{more}", quote.join("\n")))
                    }
                };
                if said != h {
                    return Err((ids, err(code::INVALID_PARAMS, "the document is not the one drawn: open it again")));
                }
                let at = range.map(|(a, b)| format!("#L{a}-L{b}")).unwrap_or_default();
                Pinned { attribution: format!("read {pointer}{at}"), author: format!("the document {pointer}"), taint, body, ids }
            }
            ["text"] => {
                let ids = json!({"from": "text"});
                let typed = from["text"].as_str().map(str::trim).filter(|t| !t.is_empty() && t.chars().count() <= PIN_TEXT_MAX).ok_or_else(|| (ids.clone(), err(code::INVALID_PARAMS, "`text` is what the operator typed: 1 to 4,000 characters")))?;
                if hash.is_some() {
                    return Err((ids, err(code::INVALID_PARAMS, "typed text is pinned without a hash")));
                }
                Pinned { attribution: "typed by the operator".into(), author: "the operator (typed)".into(), taint: Tier::L5, body: typed.to_string(), ids }
            }
            _ => return Err(bad("`from` is one of {task_id}, {pointer, range?} or {text}")),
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
        let entry = format!("\n## {at} · {attribution}\n\n{entry_text}\n");
        let (mission, taint, at2) = (m.id.clone(), pinned.taint, at.clone());
        let written = tokio::task::spawn_blocking(move || -> Result<(), String> {
            let existing = read_notebook(&file)?;
            replace(&file, &with_entry(existing.as_deref(), &mission, &at2, taint, &entry)).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| (pinned.ids.clone(), err(-32000, e.to_string())))?;
        written.map_err(|e| (pinned.ids.clone(), err(-32000, e)))?;
        let record = json!({"at": at, "attribution": attribution, "author": pinned.author, "taint": pinned.taint.name(), "tier": pinned.taint.as_str(),
                            "selected_by": selected, "entry_blake3": blake3::hash(entry_text.trim().as_bytes()).to_hex().to_string(), "ids": pinned.ids});
        m.append(EventEnvelope::new(&m.id, "notes.pinned", record)).await.map_err(|e| (pinned.ids.clone(), err(-32000, e.to_string())))?;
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
