//! Reply inference for the app's turns (`specs/138a` §13.3 item 2, slice D5; OD-A2-1 as answered on 2026-12-14).
//!
//! A turn with no explicit `target` and no mention goes to the author of the latest candidate message when it is a **short reply**, and
//! to the orchestrator otherwise. There is no model step: spike X4 (`missions/2026-12-03-app-control-plane-138a/x4-reply-inference-eval.md`)
//! found no gain for the reranker over the rule alone, so by §13.3 item 2 and OD-A2-3 D5 is the rule alone. A "lead below the margin"
//! is therefore every turn that is not short: with no scorer there is no lead, and such a turn goes to the orchestrator.
//!
//! - **The chat** is the current session of the mission's log ([`chat`]): each operator turn (a `task.created` the operator sent, not a
//!   build, a Council or `ask_family`) and each reply (`task.output` with text), oldest first. Replies carry their task's role; no text
//!   is kept, since the rule reads only who spoke.
//! - **Candidates** ([`candidates`]) are the authors among the last [`WINDOW`] messages (the operator's own turns count towards it) that
//!   are interactive and not quarantined at the moment of the submit; a role that changes things ([`REACH_ROLES`]) only when it wrote the
//!   message immediately before the turn.
//! - **Short** ([`is_short`]): at most [`SHORT_WORDS`] words, or opening with a reply word, a reply phrase or a number (X4's definition).
//!
//! Its only output is a choice among the candidates, or none (the caller's orchestrator). It never changes text, grants, taint or tier
//! (§13.3 item 2, §13.6 item 1). The caller runs it outside the per-mission lock, within [`BUDGET`]; a timeout is none.

use delphi_core::event::EventEnvelope;
use std::time::Duration;

/// How many of the latest chat messages are read for candidates (OD-A2-1).
pub const WINDOW: usize = 8;
/// A turn of at most this many words is a short reply (OD-A2-1).
pub const SHORT_WORDS: usize = 5;
/// The time inference may take, reading the log included; past it the turn goes to the orchestrator (§13.3 item 2).
pub const BUDGET: Duration = Duration::from_millis(300);
/// Roles that change things: a candidate only when it wrote the message immediately before the turn (§13.3 item 2, OD-A2-2).
pub const REACH_ROLES: &[&str] = &["builder"];
/// Openers that make a turn a reply whatever its length (§13.3 item 2; the list X4 measured).
pub const REPLY_WORDS: &[&str] = &["yes", "y", "yeah", "yep", "no", "n", "nope", "ok", "okay", "go", "option", "sure", "agreed", "approved", "proceed"];
/// Reply phrases, matched at the start of the turn.
pub const REPLY_PHRASES: &[&str] = &["do it", "go with", "go ahead", "sounds good"];

/// One message of the mission's chat: `None` for the operator's own turn, else the role of the task that replied.
pub type Author = Option<String>;

/// Is this `task.created` a turn the operator typed? (X4's reading: not `ask_family`, not a Council, not from a host, a handoff or a
/// timer; and, as the session's conversation does, not a build.)
fn operator_turn(e: &EventEnvelope) -> bool {
    let p = &e.payload;
    let s = |k: &str| p.get(k).and_then(|v| v.as_str());
    s("prompt").is_some_and(|t| !t.trim().is_empty())
        && s("target") != Some("ask_family")
        && !matches!(s("flow"), Some("council") | Some("build"))
        && matches!(s("source"), None | Some("operator"))
}

/// The chat of a stretch of a mission's log (the caller passes the current session), oldest first: who spoke, never what was said.
pub fn chat(events: &[EventEnvelope]) -> Vec<Author> {
    let mut role_of: std::collections::HashMap<String, String> = Default::default();
    let mut out = Vec::new();
    for e in events {
        let task = e.task_id.clone().unwrap_or_default();
        match e.kind.as_str() {
            "task.created" => {
                if let Some(t) = e.payload["target"].as_str() {
                    role_of.insert(task.clone(), t.to_string());
                }
                if operator_turn(e) {
                    out.push(None);
                }
            }
            "task.output" if e.payload["text"].as_str().is_some_and(|t| !t.trim().is_empty()) => {
                if let Some(r) = role_of.get(&task) {
                    out.push(Some(r.clone()));
                }
            }
            _ => {}
        }
    }
    out
}

/// The candidate authors among the last `window` messages, oldest first, each kept only when `eligible` (interactive and not quarantined
/// now); a reach role only when it wrote the last message.
pub fn candidates(chat: &[Author], window: usize, eligible: &[String]) -> Vec<String> {
    let start = chat.len().saturating_sub(window);
    let last = chat.len().checked_sub(1);
    chat[start..]
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let a = a.as_deref()?;
            if !eligible.iter().any(|r| r == a) {
                return None;
            }
            if REACH_ROLES.contains(&a) && Some(start + i) != last {
                return None;
            }
            Some(a.to_string())
        })
        .collect()
}

/// A short reply: at most [`SHORT_WORDS`] words, or opening with a reply word, a reply phrase or a number.
pub fn is_short(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    if words.len() <= SHORT_WORDS {
        return true;
    }
    let first = words[0].trim_matches(|c: char| !c.is_alphanumeric());
    REPLY_WORDS.contains(&first) || first.chars().next().is_some_and(|c| c.is_ascii_digit()) || REPLY_PHRASES.iter().any(|p| lower.starts_with(p))
}

/// Who the turn `text` answers, given the chat before it: the latest candidate's author when the turn is short; otherwise, or with no
/// candidate, none (the orchestrator).
pub fn infer(text: &str, chat: &[Author], eligible: &[String]) -> Option<String> {
    if !is_short(text) {
        return None;
    }
    candidates(chat, WINDOW, eligible).pop()
}

/// The budget for the mission in `dir`: [`BUDGET`], or a test's own.
pub(crate) fn budget_for(dir: &std::path::Path) -> Duration {
    #[cfg(test)]
    if let Some(h) = hook::get(dir) {
        return h.budget;
    }
    let _ = dir;
    BUDGET
}

/// Called where inference starts reading the log; a test may stall it there.
pub(crate) fn before_reading(dir: &std::path::Path) {
    #[cfg(test)]
    if let Some(h) = hook::get(dir) {
        h.stall();
    }
    let _ = dir;
}

/// Tests only: stall the inference of one mission (by its folder) and give it another budget.
#[cfg(test)]
pub(crate) mod hook {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    pub(crate) struct Hook {
        pub budget: Duration,
        pub entered: AtomicBool,
        open: Mutex<bool>,
        cv: Condvar,
    }

    impl Hook {
        pub(super) fn stall(&self) {
            self.entered.store(true, Ordering::SeqCst);
            let mut open = self.open.lock().unwrap();
            while !*open {
                open = self.cv.wait(open).unwrap();
            }
        }

        pub(crate) fn release(&self) {
            *self.open.lock().unwrap() = true;
            self.cv.notify_all();
        }
    }

    static HOOKS: Mutex<Vec<(PathBuf, Arc<Hook>)>> = Mutex::new(Vec::new());

    /// Stall inference for the mission in `dir` until released, with `budget` in place of the daemon's.
    pub(crate) fn stall(dir: &Path, budget: Duration) -> Arc<Hook> {
        let h = Arc::new(Hook { budget, entered: AtomicBool::new(false), open: Mutex::new(false), cv: Condvar::new() });
        HOOKS.lock().unwrap().push((dir.to_path_buf(), h.clone()));
        h
    }

    pub(super) fn get(dir: &Path) -> Option<Arc<Hook>> {
        HOOKS.lock().unwrap().iter().rev().find(|(d, _)| d == dir).map(|(_, h)| h.clone())
    }

    /// Remove the stall of `dir` (it is released first).
    pub(crate) fn clear(dir: &Path) {
        let mut hooks = HOOKS.lock().unwrap();
        for (_, h) in hooks.iter().filter(|(d, _)| d == dir) {
            h.release();
        }
        hooks.retain(|(d, _)| d != dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn eligible() -> Vec<String> {
        ["orchestrator", "architect", "strategist", "builder", "writer"].iter().map(|s| s.to_string()).collect()
    }

    fn op() -> Author {
        None
    }

    fn by(r: &str) -> Author {
        Some(r.to_string())
    }

    fn ev(task: &str, kind: &str, payload: serde_json::Value) -> EventEnvelope {
        let mut e = EventEnvelope::new("m1", kind, payload);
        e.task_id = Some(task.to_string());
        e
    }

    /// `specs/138a AC-19`: the chat is who spoke, from the log: the operator's own turns, and replies under their task's role; a build,
    /// a Council, `ask_family`, a host's or a timer's task is not the operator's turn, and an empty reply is no message.
    #[test]
    fn spec_138a_ac_19_the_chat_is_who_spoke() {
        let log = [
            ev("t_0001", "task.created", json!({"prompt": "Draft it", "target": "architect", "source": "operator"})),
            ev("t_0001", "task.output", json!({"text": "Drafted."})),
            ev("t_0002", "task.created", json!({"prompt": "ask", "target": "ask_family", "source": "operator"})),
            ev("t_0002", "task.output", json!({"text": "family says"})),
            ev("t_0003", "task.created", json!({"prompt": "wake", "target": "strategist", "source": "timer"})),
            ev("t_0003", "task.output", json!({"text": "  "})),
            ev("t_0004", "task.created", json!({"prompt": "build", "target": "builder", "flow": "build"})),
            ev("t_0005", "task.created", json!({"prompt": "Next?", "target": "orchestrator"})),
            ev("t_0005", "task.output", json!({"text": "Here."})),
            ev("t_0009", "task.output", json!({"text": "a task this log never created"})),
        ];
        assert_eq!(chat(&log), vec![op(), by("architect"), by("ask_family"), op(), by("orchestrator")]);
    }

    /// `specs/138a AC-19`: the target is always a candidate or none (the orchestrator); a quarantined or non-interactive author is never
    /// chosen; `builder` only when it wrote the immediately preceding message; the window is the last eight messages, the operator's
    /// own included.
    #[test]
    fn spec_138a_ac_19_candidates_and_the_builder_rule() {
        let el = eligible();
        // `scout` is not interactive here, and `ask_family` is not a role: neither is ever a candidate.
        let c = [op(), by("scout"), by("ask_family"), op(), by("architect"), op()];
        assert_eq!(candidates(&c, WINDOW, &el), ["architect"]);
        assert_eq!(infer("yes", &c, &el).as_deref(), Some("architect"));
        assert_eq!(infer("yes", &[op(), by("scout")], &el), None, "a non-interactive latest author is passed over, and there is no other");
        // The builder, not last: passed over; last: chosen.
        let c = [op(), by("strategist"), op(), by("builder"), op(), by("writer")];
        assert_eq!(candidates(&c, WINDOW, &el), ["strategist", "writer"]);
        let c = [op(), by("strategist"), op(), by("builder")];
        assert_eq!(infer("go", &c, &el).as_deref(), Some("builder"));
        let c = [op(), by("strategist"), op(), by("builder"), op()];
        assert_eq!(infer("go", &c, &el).as_deref(), Some("strategist"), "the builder did not write the message just before the turn");
        // Quarantined now (dropped from the eligible list by the caller): never chosen.
        let quarantined: Vec<String> = el.iter().filter(|r| *r != "architect").cloned().collect();
        assert_eq!(infer("yes", &[op(), by("architect")], &quarantined), None);
        // The window: an author nine messages back is out of reach.
        let mut c = vec![by("architect")];
        c.extend(std::iter::repeat_n(op(), 8));
        assert_eq!(infer("ok", &c, &el), None);
        c.remove(1);
        assert_eq!(infer("ok", &c, &el).as_deref(), Some("architect"), "eight back is in");
        // Whatever the chat, the answer is one of the candidates or none.
        let c = [by("writer"), op(), by("builder"), by("architect"), op(), by("scout"), op()];
        for t in ["yes", "ok do it", "what now?", "please write the whole plan out again from the top"] {
            let got = infer(t, &c, &el);
            assert!(got.is_none() || candidates(&c, WINDOW, &el).contains(got.as_ref().unwrap()), "{t}: {got:?}");
        }
    }

    /// `specs/138a AC-19`: a short reply goes to the latest candidate's author; a long turn, or a mission with no reply, gives none (the
    /// orchestrator). With no scorer (X4: no gain for the reranker), every turn that is not short is "below the margin".
    #[test]
    fn spec_138a_ac_19_short_replies_and_the_default() {
        let el = eligible();
        let c = [op(), by("architect"), op(), by("strategist")];
        for t in ["n", "yes", "go with 2", "is that right?", "merge the second one", "Option 2, but keep the old name for later", "2 but keep the old name for now please", "Do it, and tell the strategist when it is done", "sounds good, ship it after the tests pass"] {
            assert!(is_short(t), "{t}");
            assert_eq!(infer(t, &c, &el).as_deref(), Some("strategist"), "{t}");
        }
        for t in ["what are the most useful dashboards or metrics to see", "please read the three drafts and attack them for gaming", "Write a new spec for the parser, then ask the architect"] {
            assert!(!is_short(t), "{t}");
            assert_eq!(infer(t, &c, &el), None, "{t}: a long turn goes to the orchestrator");
        }
        assert_eq!(infer("yes", &[], &el), None, "an empty mission");
        assert_eq!(infer("yes", &[op(), op()], &el), None, "a mission with no reply");
    }

    /// `specs/138a AC-19`, OD-A2-1: the short turns that are not replies, which X4 found the rule gets wrong. Under the decided rule
    /// (five words or fewer goes to the latest agent) they go to the latest candidate, not the orchestrator: pinned here so a change to
    /// the rule is a deliberate one (the re-measure on real app turns of OD-A2-1 decides it).
    #[test]
    fn spec_138a_ac_19_short_turns_that_are_not_replies() {
        let el = eligible();
        let c = [op(), by("architect")];
        assert_eq!(infer("what about the cache?", &c, &el).as_deref(), Some("architect"), "a new four-word question");
        assert_eq!(infer("ratify lesson L-12", &c, &el).as_deref(), Some("architect"), "a three-word ratify command");
        assert_eq!(infer("what about the cache?", &[op()], &el), None, "with no reply before it, the orchestrator");
    }

    #[test]
    fn the_decided_values() {
        assert_eq!((WINDOW, SHORT_WORDS, BUDGET, REACH_ROLES), (8, 5, Duration::from_millis(300), &["builder"][..]));
    }
}
