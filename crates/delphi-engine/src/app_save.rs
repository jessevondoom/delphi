//! Save to the knowledge base from the desktop app (`specs/138b` §2.2 P4b; row 52).
//!
//! `app.kb_save` (the `control` grant, no seat: a record of the operator's selection, as `delphi kb import` runs without a console) takes
//! one of two things, never both:
//!
//! - **A finished reply**, `{mission_id, task_id, content_blake3}`: bound by the daemon's hash of the reply as the app drew it (a changed
//!   one is refused), imported through `kb import`'s path with its role as author, its most-tainted level as `source_taint`, and
//!   `selected_by: app:<key name>` apart. A saved entry is readable by any key with `read` (`kb.search`, `kb.get`), and those reads do
//!   not skip private-scope entries for the app (build-time check B7: `kb_search` filters no label and `kb_get` reads as the operator),
//!   so a reply that quotes one of the mission's prompts (a run of [`QUOTE_RUN`] characters in common) is refused, not saved, as is a
//!   reply whose label is private or cannot be computed (the export's gate), and one that quotes more of a held source than may be kept.
//! - **A dropped file**, `{drop_path}`: the path is the bridge's, resolved from the opaque token the window was given for a native drop
//!   (`app/src-tauri/src/drop.rs`); the window never names it. Only a regular `.md` file the daemon's user owns, opened without following
//!   a link, with one name, under `kb import`'s size limit and in UTF-8, is read. It is stored as `kb import` stores any file
//!   (`external_untrusted`, not validated), attributed to [`DROPPED_AUTHOR`], whatever its text claims.
//!
//! Neither raises a trust, validation or taint level: every page `kb import` writes is `external_untrusted` and `validation: none`. The
//! record of the act (`app.request`) names the reply's task id, or that a file was dropped, never a path or any text.

use super::{err, EngineService};
use crate::export::{last_output, role_of, running_labels, taint_at};
use delphi_core::provenance::Tier;
use delphi_core::proto::code;
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// What a reply that quotes one of the mission's prompts is told (`specs/138b` §2.2 P4b item 1, B7).
pub const QUOTES_PROMPT: &str = "this reply quotes your prompts; save it at a terminal";
/// What a reply with private or unlabelled content is told: a saved entry can be read by any key with `read`.
pub const PRIVATE_REPLY: &str = "this reply carries private or unlabelled content, and a saved entry can be read by any key with `read`: save it at a terminal";
/// The author of a dropped file (`specs/138b` §2.1 item 7, AC-23).
pub const DROPPED_AUTHOR: &str = "a file dropped on the app";
/// The shortest run of characters a reply and a prompt share for the reply to count as quoting the prompt.
pub const QUOTE_RUN: usize = 40;
/// The longest path the daemon takes from the bridge.
const PATH_MAX: usize = 4096;

/// One save at a time: an import reads the index and writes the page and its bibliography.
static SAVE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The characters of `s` with each run of whitespace as one space and the ends trimmed: a prompt quoted across a line break still counts.
fn squeezed(s: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        if c.is_whitespace() {
            if out.last().is_some_and(|l| *l != ' ') {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    while out.last() == Some(&' ') {
        out.pop();
    }
    out
}

/// Does `reply` share a run of [`QUOTE_RUN`] or more characters with any of `prompts` (whitespace runs counted as one space)?
pub fn quotes_a_prompt(reply: &str, prompts: &[&str]) -> bool {
    let r = squeezed(reply);
    if r.len() < QUOTE_RUN {
        return false;
    }
    let runs: HashSet<&[char]> = r.windows(QUOTE_RUN).collect();
    prompts.iter().any(|p| squeezed(p).windows(QUOTE_RUN).any(|w| runs.contains(w)))
}

/// Why a dropped file is not read, in the window's words; never the path.
#[derive(Debug, PartialEq, Eq)]
pub enum NotRead {
    NotMarkdown,
    NotPlain,
    NotYours,
    TooLarge,
    NotText,
    Gone,
}

impl NotRead {
    pub fn words(&self) -> &'static str {
        match self {
            NotRead::NotMarkdown => "only a Markdown file (`.md`) is saved from a drop",
            NotRead::NotPlain => "that is a link, a folder or a special file, not one plain file: it is not read",
            NotRead::NotYours => "that file is not owned by you: it is not read",
            NotRead::TooLarge => "that file is over the 2 MB limit for one page: import it at a terminal with `delphi kb import`",
            NotRead::NotText => "that file is not UTF-8 text: it is not read",
            NotRead::Gone => "that file is no longer where it was dropped, or changed while it was read: drop it again",
        }
    }
}

/// Read a dropped file for a save: its name and its text. Only an absolute path to a regular `.md` file the daemon's user owns, opened
/// without following a link (`O_NOFOLLOW`, and `O_NONBLOCK` so a pipe swapped in cannot hold the open), with one name, under
/// [`crate::kb_import::MAX_BYTES`] and in UTF-8. What was opened must be the file at that name (same device and inode).
pub fn read_dropped(path: &Path) -> Result<(String, String), NotRead> {
    use std::io::Read;
    if !path.is_absolute() || path.as_os_str().len() > PATH_MAX {
        return Err(NotRead::Gone);
    }
    let name = path.file_name().and_then(|n| n.to_str()).ok_or(NotRead::NotMarkdown)?.to_string();
    if name.starts_with('.') || !name.to_ascii_lowercase().ends_with(".md") || name.len() <= 3 {
        return Err(NotRead::NotMarkdown);
    }
    let named = std::fs::symlink_metadata(path).map_err(|_| NotRead::Gone)?;
    if !named.file_type().is_file() {
        return Err(NotRead::NotPlain);
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let f = opts.open(path).map_err(|_| NotRead::NotPlain)?;
    let opened = f.metadata().map_err(|_| NotRead::Gone)?;
    if !opened.is_file() {
        return Err(NotRead::NotPlain);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened.dev() != named.dev() || opened.ino() != named.ino() {
            return Err(NotRead::Gone);
        }
        if opened.nlink() != 1 {
            return Err(NotRead::NotPlain);
        }
        // SAFETY: `geteuid` has no preconditions and cannot fail.
        if opened.uid() != unsafe { libc::geteuid() } {
            return Err(NotRead::NotYours);
        }
    }
    if opened.len() > crate::kb_import::MAX_BYTES as u64 {
        return Err(NotRead::TooLarge);
    }
    let mut bytes = Vec::new();
    f.take(crate::kb_import::MAX_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(|_| NotRead::Gone)?;
    if bytes.len() > crate::kb_import::MAX_BYTES {
        return Err(NotRead::TooLarge);
    }
    let text = String::from_utf8(bytes).map_err(|_| NotRead::NotText)?;
    Ok((name, text))
}

/// What the app is told of a page saved: where it is, whether it was new, and how it is labelled. No title: it is the source's text.
fn saved(r: &crate::kb_import::Imported) -> Value {
    let outcome = match r.outcome {
        crate::kb_import::Outcome::New => "new",
        crate::kb_import::Outcome::NewVersion => "new version",
        crate::kb_import::Outcome::Unchanged | crate::kb_import::Outcome::Renewed => "unchanged",
    };
    json!({"saved": true, "pointer": format!("summaries/{}.md", r.id), "outcome": outcome, "label": crate::kb::SUMMARY_LABEL, "taint": Tier::L0.name(), "validation": "not validated"})
}

impl EngineService {
    /// `app.kb_save {mission_id, task_id, content_blake3}` or `app.kb_save {drop_path}` (`specs/138b` §2.2 P4b, AC-9, AC-23; `control`,
    /// no seat), for the key `by` (`app:<key name>`). Returns the ids for the record and the outcome.
    pub(super) async fn kb_save_for_app(&self, p: &Value, by: &str) -> (Value, RpcOutcome) {
        let bad = |ids: Value, m: &str| (ids, Err(err(code::INVALID_PARAMS, m)));
        let Some(obj) = p.as_object() else { return bad(json!({}), "the parameters are one object") };
        let selected: String = by.chars().filter(|c| !c.is_control()).take(80).collect();
        match (obj.get("drop_path"), obj.get("task_id")) {
            (Some(path), None) => {
                let ids = json!({"from": "drop"});
                if obj.len() != 1 {
                    return bad(ids, "a dropped file is saved by its drop alone");
                }
                let Some(path) = path.as_str().map(std::path::PathBuf::from) else { return bad(ids, "`drop_path` is the bridge's path of a dropped file") };
                let ws = self.engine.ws.dir.clone();
                let _one = SAVE.lock().await;
                let done = tokio::task::spawn_blocking(move || -> Result<Value, (i64, String)> {
                    let (name, text) = read_dropped(&path).map_err(|w| (code::INVALID_PARAMS, w.words().to_string()))?;
                    let sel = crate::kb_import::Selected { author: DROPPED_AUTHOR, source_taint: Tier::L0, selected_by: &selected };
                    crate::kb::import_text_with(&ws, &name, &text, Some(&sel)).map(|r| saved(&r)).map_err(|e| (code::INVALID_PARAMS, e))
                })
                .await;
                (ids, flatten(done))
            }
            (None, Some(task)) => {
                let Some(task) = task.as_str().filter(|t| super::app_export::is_task_id(t)).map(str::to_string) else { return bad(json!({"from": "reply"}), "`task_id` is a task's id (`t_` and digits)") };
                let ids = json!({"from": "reply", "task_id": task});
                if let Some(k) = obj.keys().find(|k| !["mission_id", "task_id", "content_blake3"].contains(&k.as_str())) {
                    let shown: String = k.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(24).collect();
                    return bad(ids, &format!("a reply is saved by `mission_id`, `task_id` and `content_blake3`; `{shown}` is not one of them"));
                }
                let Some(h) = obj.get("content_blake3").and_then(Value::as_str).filter(|h| is_hash(h)).map(str::to_string) else {
                    return bad(ids, "`content_blake3` is the daemon's hash of the reply drawn: 64 lower-case hex digits");
                };
                if !p["mission_id"].is_string() {
                    return bad(ids, "`mission_id` names the mission the reply was drawn in");
                }
                let out = self.save_reply(p, &task, &h, &selected).await;
                (ids, out)
            }
            _ => bad(json!({}), "`app.kb_save` takes a reply (`mission_id`, `task_id`, `content_blake3`) or a dropped file, not both"),
        }
    }

    async fn save_reply(&self, p: &Value, task: &str, h: &str, selected: &str) -> RpcOutcome {
        let m = self.app_existing_mission(p).await?;
        let events = m.replay().map_err(|e| err(-32000, e.to_string()))?;
        let at = last_output(&events, task).ok_or_else(|| err(code::NOT_FOUND, "that task has no finished reply"))?;
        let shown = crate::observe::shown_output(events[at].payload["text"].as_str().unwrap_or(""));
        if blake3::hash(shown.as_bytes()).to_hex().as_str() != h {
            return Err(err(code::INVALID_PARAMS, "the reply is not the one drawn: open it again"));
        }
        let author = role_of(&events, task).unwrap_or_else(|| "an agent".to_string());
        let taint = taint_at(&events, at);
        let (ws, home, mission, selected, name) = (self.engine.ws.dir.clone(), self.engine.ws.home.clone(), m.id.clone(), selected.to_string(), format!("reply-{task}.md"));
        let _one = SAVE.lock().await;
        let done = tokio::task::spawn_blocking(move || -> Result<Value, (i64, String)> {
            // The export's label gate, as a pin of a reply runs it: private or unlabelled content is refused whatever the key holds, since
            // the saved entry is read under `read`.
            let mut labels: HashMap<String, crate::label::Label> = HashMap::new();
            let mut label_of = |role: &str| labels.entry(role.to_string()).or_insert_with(|| crate::label::given(&ws, &home, &mission, role)).clone();
            let label = running_labels(&events, &mut label_of).swap_remove(at);
            if matches!(crate::export::gate(&label), Err(0 | 1)) {
                return Err((code::FORBIDDEN, PRIVATE_REPLY.to_string()));
            }
            // B7: a reply that quotes one of the mission's prompts would put the operator's words under `read`.
            let prompts: Vec<&str> = events.iter().filter(|e| e.kind == "task.created").filter_map(|e| e.payload["prompt"].as_str()).collect();
            if quotes_a_prompt(&shown, &prompts) {
                return Err((code::FORBIDDEN, QUOTES_PROMPT.to_string()));
            }
            if crate::held_text::check_files(&home, &[("reply.md".to_string(), shown.clone().into_bytes())]).is_err() {
                return Err((code::INVALID_PARAMS, "this reply quotes more of a held source than may be kept: it is not saved".to_string()));
            }
            let sel = crate::kb_import::Selected { author: &author, source_taint: taint, selected_by: &selected };
            crate::kb::import_text_with(&ws, &name, &shown, Some(&sel)).map(|r| saved(&r)).map_err(|e| (code::INVALID_PARAMS, e))
        })
        .await;
        flatten(done)
    }
}

fn flatten(done: Result<Result<Value, (i64, String)>, tokio::task::JoinError>) -> RpcOutcome {
    match done {
        Ok(Ok(v)) => Ok(v),
        Ok(Err((c, m))) => Err(err(c, m)),
        Err(e) => Err(err(-32000, e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_138b_b7_a_reply_quoting_a_prompt_is_found_across_line_breaks() {
        let prompt = "please summarise the harbour master's private notes on the spring tides of 1923";
        assert!(quotes_a_prompt("Here: please summarise the harbour master's\nprivate notes on the spring tides, done.", &[prompt]));
        assert!(!quotes_a_prompt("The spring tides of 1923 were high.", &[prompt]), "a short run in common is not a quote");
        assert!(!quotes_a_prompt("", &[prompt]) && !quotes_a_prompt(prompt, &[]));
        assert!(quotes_a_prompt(prompt, &["x", prompt]));
    }

    #[cfg(unix)]
    #[test]
    fn spec_138b_ac_9_only_a_plain_own_md_file_under_the_limit_is_read() {
        let t = tempfile::tempdir().unwrap();
        let ok = t.path().join("notes.md");
        std::fs::write(&ok, "# Notes\n\nbody\n").unwrap();
        assert_eq!(read_dropped(&ok).unwrap(), ("notes.md".to_string(), "# Notes\n\nbody\n".to_string()));
        let txt = t.path().join("notes.txt");
        std::fs::write(&txt, "x").unwrap();
        assert_eq!(read_dropped(&txt), Err(NotRead::NotMarkdown));
        assert_eq!(read_dropped(Path::new("notes.md")), Err(NotRead::Gone), "a relative path is never read");
        let link = t.path().join("link.md");
        std::os::unix::fs::symlink(&ok, &link).unwrap();
        assert_eq!(read_dropped(&link), Err(NotRead::NotPlain), "a link is not followed");
        let dir = t.path().join("folder.md");
        std::fs::create_dir(&dir).unwrap();
        assert_eq!(read_dropped(&dir), Err(NotRead::NotPlain));
        let hard = t.path().join("hard.md");
        std::fs::hard_link(&ok, &hard).unwrap();
        assert_eq!(read_dropped(&hard), Err(NotRead::NotPlain), "a file with a second name is not read");
        std::fs::remove_file(&hard).unwrap();
        let big = t.path().join("big.md");
        std::fs::write(&big, vec![b'a'; crate::kb_import::MAX_BYTES + 1]).unwrap();
        assert_eq!(read_dropped(&big), Err(NotRead::TooLarge));
        let bin = t.path().join("bin.md");
        std::fs::write(&bin, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(read_dropped(&bin), Err(NotRead::NotText));
        assert_eq!(read_dropped(&t.path().join("gone.md")), Err(NotRead::Gone));
        assert_eq!(read_dropped(&t.path().join(".hidden.md")), Err(NotRead::NotMarkdown));
        for w in [NotRead::NotMarkdown, NotRead::NotPlain, NotRead::NotYours, NotRead::TooLarge, NotRead::NotText, NotRead::Gone] {
            assert!(!w.words().contains('/'), "the words never name a path");
        }
    }
}
