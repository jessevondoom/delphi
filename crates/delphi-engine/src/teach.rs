//! A lesson the operator types, accepted on creation (`specs/137` §5.2 trim 1; `specs/129` §5.1 item 4).
//!
//! `/teach <role> <text>` at the console (the console-scope method `learn.teach`) and `delphi learn teach <role> "<text>"` at a
//! terminal store the typed bytes as the lesson, with no model in between, and accept it at once: `user_ratified`, origin
//! `operator-terminal`, workspace scope, no typed `yes`. Stored as typed means: the text must already be the lesson grammar
//! (`T: … D: …`), and text the redactor would change is refused rather than masked. Every other check of an accept runs (the
//! per-lesson cap, the no-relaxation test, the near-duplicate test, the Rule of 25). Anything that is not the operator's own typing
//! (a host's `propose_note`, an agent's note) still makes a card that waits for an accept; no host method reaches this code.

use crate::customize::{self, Lesson, Provenance};
use delphi_core::event::EventEnvelope;
use delphi_core::log::{EventLog, LogError, LogOptions};
use std::path::{Path, PathBuf};

/// The event a teach writes to the lessons log.
pub const TAUGHT: &str = "learn.taught";
/// The event an unteach writes to the lessons log (`specs/129` §8 item 3).
pub const UNLEARNED: &str = "learn.unlearned";

/// Where the lessons log of `scope` lives: beside the lessons it describes.
pub fn ledger_dir(home: &Path, ws_dir: &Path, scope: &str) -> PathBuf {
    if scope == "operator" {
        home.join("operator/lessons-log")
    } else {
        ws_dir.join("local/lessons-log")
    }
}

/// Open the lessons log for writing. Only a teach or an unteach writes it, so a lock held means another is running: wait a moment.
pub fn open_ledger(dir: &Path) -> Result<EventLog, String> {
    for _ in 0..100 {
        match EventLog::open(dir, LogOptions::default()) {
            Err(LogError::Locked(_)) => std::thread::sleep(std::time::Duration::from_millis(20)),
            Ok(log) => return Ok(log),
            Err(e) => return Err(format!("could not open the lessons log ({}): {}; nothing was written", dir.display(), e)),
        }
    }
    Err(format!("the lessons log ({}) is held by another teach or unteach; try again; nothing was written", dir.display()))
}

/// What a typed teach wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct Taught {
    pub role: String,
    pub id: String,
    pub file: String,
    pub text: String,
}

/// The typed text as the lesson it will be stored as, or why it cannot be stored exactly as typed. Writes nothing.
pub fn typed_lesson(typed: &str) -> Result<Lesson, String> {
    let lesson = customize::parse_lesson(typed)?;
    if customize::redacted(&lesson) != lesson {
        return Err("the text holds something shaped like a secret; a typed lesson is stored as typed, so take it out; nothing was written".into());
    }
    Ok(lesson)
}

/// Store `typed` as a workspace lesson of `role`, accepted on creation. `channel` (`console` or `terminal`) is recorded with it.
pub fn teach_typed(home: &Path, ws_dir: &Path, role: &str, typed: &str, channel: &str) -> Result<Taught, String> {
    customize::check_role(home, ws_dir, role)?;
    let lesson = typed_lesson(typed)?;
    let mut log = open_ledger(&ledger_dir(home, ws_dir, "workspace"))?;
    let prov = Provenance { ratified_from: format!("teach/{}", log.next_seq()), original_tier: "L5".into(), tool: "operator".into(), date: delphi_core::bundles::today(), origin: customize::ORIGIN_TERMINAL.into() };
    let kept = customize::apply_lesson(home, ws_dir, "workspace", role, &lesson, &prov)?;
    let payload = serde_json::json!({
        "role": role, "scope": "workspace", "rule": kept.id, "file": kept.file, "pin": kept.pin, "text": lesson.text(), "typed": typed,
        "goal": lesson.goal.as_deref().unwrap_or(customize::GOAL_NONE), "origin": prov.origin, "date": prov.date, "channel": channel, "accepted_on_creation": true,
    });
    log.append(EventEnvelope::new("lessons", TAUGHT, payload)).map_err(|e| format!("{} was written as {} but the lessons log could not record it: {}", kept.file, kept.id, e))?;
    Ok(Taught { role: role.into(), id: kept.id, file: kept.file, text: lesson.text() })
}

/// What an unteach took out (`specs/129` §8 item 3): the lesson as it stood, its file and new pin, and its scope.
#[derive(Debug, Clone, PartialEq)]
pub struct Unlearned {
    pub removed: customize::Removed,
    pub scope: &'static str,
}

/// Take `role`'s lesson `id` out and record `learn.unlearned` in its scope's lessons log, with its id, the date, its goal, its words and
/// `channel` (`terminal`, or `app:<key name>` for the app's `app.lesson_unteach`, `specs/138b` §2.3 C2). The log is opened first; if it then
/// cannot record the removal, the error carries `again` (the command that restores the lesson), so nothing is lost. `delphi learn unteach`
/// and the app both come here: one path.
pub fn unteach(home: &Path, ws_dir: &Path, role: &str, id: &str, channel: &str, again: &dyn Fn(&customize::LessonEntry, &str) -> String) -> Result<Unlearned, String> {
    customize::check_role(home, ws_dir, role)?;
    let shown: String = id.chars().filter(|c| !c.is_control()).take(32).collect();
    // Found first, so a lesson that is not there opens no log.
    if !customize::lessons(home, ws_dir, role).iter().any(|e| e.id == id) {
        return Err(format!("{} has no lesson `{}` (see `delphi learn lessons {}`); nothing was written", role, shown, role));
    }
    let scope = customize::lesson_scope(home, ws_dir, role, id).ok_or_else(|| format!("{} has no lesson `{}`; nothing was written", role, shown))?;
    let mut log = open_ledger(&ledger_dir(home, ws_dir, scope))?;
    let r = customize::remove_lesson(home, ws_dir, role, id)?;
    let l = &r.entry.lesson;
    let payload = serde_json::json!({
        "role": role, "scope": scope, "rule": id, "file": r.file, "pin": r.pin, "date": delphi_core::bundles::today(),
        "goal": l.goal.as_deref().unwrap_or(customize::GOAL_NONE), "text": l.text(), "origin": r.entry.origin, "ratified_from": r.entry.ratified_from, "channel": channel,
    });
    log.append(EventEnvelope::new("lessons", UNLEARNED, payload)).map_err(|e| format!("{} {} was removed from {} but the lessons log could not record it ({}); to restore it: {}", role, id, r.file, e, again(&r.entry, scope)))?;
    Ok(Unlearned { removed: r, scope })
}

/// The lessons log's record of one lesson (`specs/138b` §2.3 C2 item 1, "with their history"): each teach and unteach of `id` in `scope`'s
/// log, oldest first, as its event, date and channel. Never the typed bytes.
pub fn history(home: &Path, ws_dir: &Path, scope: &str, id: &str) -> Vec<serde_json::Value> {
    let events = delphi_core::log::replay(&ledger_dir(home, ws_dir, scope)).unwrap_or_default();
    events
        .iter()
        .filter(|e| (e.kind == TAUGHT || e.kind == UNLEARNED) && e.payload["rule"].as_str() == Some(id))
        .map(|e| serde_json::json!({"event": if e.kind == TAUGHT { "taught" } else { "unlearned" }, "date": e.payload["date"], "channel": e.payload["channel"]}))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use delphi_core::log::replay;

    fn ws() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let w = crate::workspace::make_test_workspace(d.path());
        (d, w.home, w.dir)
    }

    #[test]
    fn spec_137_ac_19_a_typed_lesson_is_stored_as_typed_and_accepted_at_once_in_workspace_scope() {
        let (_d, home, dir) = ws();
        let typed = "T: a migration touches `users` D: run the backfill dry first G: we lost a column once";
        let t = teach_typed(&home, &dir, "builder", typed, "console").unwrap();
        assert_eq!(t.text, typed, "stored with exactly the typed bytes");
        let e = customize::lessons(&home, &dir, "builder").into_iter().find(|e| e.id == t.id).expect("the role carries it now");
        assert_eq!((e.scope.as_str(), e.lesson.text(), e.origin.as_deref()), ("workspace", typed.to_string(), Some(customize::ORIGIN_TERMINAL)));
        assert!(t.file.starts_with("local/"), "workspace scope: {}", t.file);
        let ev = replay(&ledger_dir(&home, &dir, "workspace")).unwrap();
        let last = ev.iter().rev().find(|e| e.kind == TAUGHT).unwrap();
        assert_eq!((last.payload["typed"].as_str(), last.payload["accepted_on_creation"].as_bool(), last.payload["channel"].as_str()), (Some(typed), Some(true), Some("console")));
    }

    #[test]
    fn spec_137_ac_19_text_that_is_not_a_lesson_or_holds_a_secret_shape_is_refused_and_nothing_is_written() {
        let (_d, home, dir) = ws();
        assert!(teach_typed(&home, &dir, "builder", "remember to run the backfill dry first", "terminal").is_err(), "free text is not a lesson");
        let secret = "T: deploying D: my key is sk-ant-FAKEFAKEFAKEFAKEFAKEFAKE0000 ok";
        let e = teach_typed(&home, &dir, "builder", secret, "terminal").unwrap_err();
        assert!(e.contains("secret") && e.contains("nothing was written"), "{e}");
        assert!(teach_typed(&home, &dir, "no-such-role", "T: x happens D: do y", "terminal").is_err());
        assert!(customize::lessons(&home, &dir, "builder").is_empty());
        assert!(replay(&ledger_dir(&home, &dir, "workspace")).unwrap_or_default().is_empty());
    }
}
