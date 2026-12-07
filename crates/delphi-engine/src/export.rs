//! The app's export of a session or a whole mission (`specs/138b` §2.2 P4a item 1, AC-9): built by the daemon from its own log, never
//! from the window. Every session of the mission is read from the log as it stands on disk (so sessions before a reconnect or a
//! restart are there), each part passes the label gate at the page-export sink (`specs/141` §2.4) one by one, and what is left out is
//! counted at the end by reason.
//!
//! What it reads: `session.started`, the operator's and a host's or a timer's `task.created` prompts (as the console's export does: not a
//! build's or a Council's), `task.output` replies, the roles of `dag.node.added` and the ceilings of `span.taint`. Nothing else: no
//! project-history record (`history.view`'s store), no key record, no notebook. Each part names its author and its trust level; the
//! document carries no front matter and no `author: operator`, since most of it the operator did not write.

use delphi_core::event::EventEnvelope;
use delphi_core::provenance::Tier;

use crate::egress;
use crate::label::{Kind, Label, Mark, Sink};

/// The largest export, in bytes of Markdown: past it the remaining parts are counted as left out.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;

/// What is exported: one session (by its id, or the latest when `None`), or every session of the mission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Session(Option<String>),
    Mission,
}

/// An export, built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    pub markdown: String,
    /// The sessions it covers.
    pub sessions: usize,
    /// How many parts were left out, by reason, in a fixed order.
    pub left_out: Vec<(&'static str, usize)>,
}

/// Why a part is left out (the reasons, in the order the document lists them).
pub const REASONS: [&str; 5] = [
    "private: its content is labelled private",
    "no label: its label could not be worked out",
    "labelled for confirmation (internal): export it at a terminal",
    "it quotes more of a held source than may leave",
    "past the export's size limit",
];

/// Is `id` a session id (`s_` and digits)?
pub fn is_session_id(id: &str) -> bool {
    id.len() <= 16 && id.strip_prefix("s_").is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

/// Text as it goes into the export: control characters out (newlines and tabs kept), and a line that would read as a Markdown heading
/// escaped, so a part can never forge the document's structure (a session, a part, the list of what was left out).
pub fn inert_text(s: &str) -> String {
    let clean: String = s.chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect();
    clean
        .trim()
        .lines()
        .map(|l| {
            let hashes = l.chars().take_while(|c| *c == '#').count();
            if (1..=6).contains(&hashes) && l[hashes..].chars().next().is_none_or(|c| c == ' ') {
                format!("\\{l}")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// One line of fixed or checked words: control characters and line breaks out, at most `max` characters.
fn one_line(s: &str, max: usize) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(max).collect::<String>().trim().to_string()
}

/// Who wrote a prompt, from its `task.created` record's `source` (an older record has none: the operator's, as the console reads it).
fn prompt_author(e: &EventEnvelope) -> &'static str {
    match e.payload["source"].as_str() {
        Some("host") => "a host (handed over)",
        Some("timer") => "a timer",
        _ => "the operator (typed)",
    }
}

/// The most-tainted level a reply carries (`specs/138b` §2.1 item 7): the lowest ceiling reached in its session up to the reply, as the
/// conversation's preamble counts it (`session::preamble`), and the task's own starting ceiling.
pub fn reply_taint(events: &[EventEnvelope], task_id: &str) -> Tier {
    let mut ceiling = Tier::L5;
    for e in events {
        match e.kind.as_str() {
            "session.started" => ceiling = Tier::L5,
            "span.taint" => ceiling = ceiling.min(Tier::parse(e.payload["ceiling"].as_str().unwrap_or("L0")).unwrap_or(Tier::L0)),
            "dag.node.added" | "task.created" if e.task_id.as_deref() == Some(task_id) => {
                if let Some(t) = e.payload["ceiling"].as_str() {
                    ceiling = ceiling.min(Tier::parse(t).unwrap_or(Tier::L0));
                }
            }
            "task.output" if e.task_id.as_deref() == Some(task_id) => return ceiling,
            _ => {}
        }
    }
    ceiling
}

/// The role a task was given (its root node's), when the log names one.
pub fn role_of(events: &[EventEnvelope], task_id: &str) -> Option<String> {
    events
        .iter()
        .find(|e| e.kind == "dag.node.added" && e.task_id.as_deref() == Some(task_id) && !(e.payload["depth"].as_u64().unwrap_or(0) > 0))
        .and_then(|e| e.payload["role"].as_str())
        .filter(|r| !r.is_empty() && r.len() <= 64 && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        .map(str::to_string)
}

/// The gate a part passes at the page-export sink (`specs/141` §2.4): `Ok` to include it, else the reason it is left out. A label that
/// carries every mark is one that could not be computed (`Label::every`): left out as having no label.
fn gate(label: &Label, text: &str, quotes_ok: &dyn Fn(&str) -> bool) -> Result<(), usize> {
    if label.marks().len() == Mark::ALL.len() {
        return Err(1);
    }
    let d = egress::check_label(label, Sink::PageExport);
    match d.kind {
        Kind::Refuse => Err(0),
        Kind::SendLabelled => Err(2),
        Kind::Quotations | Kind::Send if d.quotations && !quotes_ok(text) => Err(3),
        _ => Ok(()),
    }
}

/// Build the export of `mission` from its log `events`. `label_of` gives a reply's label from its role (the items that role was given in
/// this mission, `label::given`); a prompt carries no label of its own. `quotes_ok` is the quotation bound of a held source over a part's
/// text. `now` is the export's time. A role is named by its id.
pub fn build(mission: &str, events: &[EventEnvelope], scope: &Scope, label_of: &mut dyn FnMut(&str) -> Label, quotes_ok: &dyn Fn(&str) -> bool, now: &str) -> Result<Built, String> {
    // The sessions, in the log's order: (id, its first event's index). Events before the first `session.started` are one session of their own.
    let mut starts: Vec<(String, usize)> = Vec::new();
    for (i, e) in events.iter().enumerate() {
        if e.kind == "session.started" {
            starts.push((e.payload["session_id"].as_str().filter(|s| is_session_id(s)).unwrap_or("s_0000").to_string(), i));
        }
    }
    if starts.first().is_none_or(|(_, i)| *i > 0) {
        starts.insert(0, ("before sessions were recorded".to_string(), 0));
    }
    let picked: Vec<usize> = match scope {
        Scope::Mission => (0..starts.len()).collect(),
        Scope::Session(None) => vec![starts.len() - 1],
        Scope::Session(Some(id)) => match starts.iter().position(|(s, _)| s == id) {
            Some(i) => vec![i],
            None => return Err("no session of this mission has that id".into()),
        },
    };
    let what = match scope {
        Scope::Mission => "every session".to_string(),
        Scope::Session(_) => format!("session {}", starts[picked[0]].0),
    };
    let mut md = format!(
        "# Export of mission {mission} ({what})\n\nExported from the Delphi app at {now}. Each part says who wrote it and how far it is trusted. Nothing here was written by the operator unless a part says so; selecting it for export is not authorship.\n"
    );
    let mut left = [0usize; 5];
    for &si in &picked {
        let (id, from) = &starts[si];
        let to = starts.get(si + 1).map_or(events.len(), |(_, i)| *i);
        let head = &events[*from];
        let began = if head.kind == "session.started" { format!(" · began {} ({})", one_line(&head.timestamp, 40), one_line(head.payload["reason"].as_str().unwrap_or(""), 80)) } else { String::new() };
        md.push_str(&format!("\n## Session {}{began}\n", one_line(id, 40)));
        for e in &events[*from..to] {
            let (author, taint, label, text) = match e.kind.as_str() {
                "task.created" if e.payload["prompt"].as_str().is_some_and(|p| !p.trim().is_empty()) && !matches!(e.payload["flow"].as_str(), Some("build") | Some("council")) => {
                    let t = e.payload["ceiling"].as_str().and_then(Tier::parse).unwrap_or(if prompt_author(e).starts_with("the operator") { Tier::L5 } else { Tier::L0 });
                    (prompt_author(e).to_string(), t, Label::none(), e.payload["prompt"].as_str().unwrap_or(""))
                }
                "task.output" => {
                    let task = e.task_id.as_deref().unwrap_or("");
                    let Some(role) = role_of(events, task) else {
                        left[1] += 1;
                        continue;
                    };
                    let stopped = if e.payload["status"] == "escalated" { ", stopped" } else { "" };
                    (format!("{role} (an agent's reply to task {}{stopped})", one_line(task, 40)), reply_taint(events, task), label_of(&role), e.payload["text"].as_str().unwrap_or(""))
                }
                _ => continue,
            };
            if let Err(why) = gate(&label, text, quotes_ok) {
                left[why] += 1;
                continue;
            }
            let part = format!("\n### {author} · {} · trust: {} ({})\n\n{}\n", one_line(&e.timestamp, 40), taint.name(), taint.as_str(), inert_text(text));
            if md.len() + part.len() > MAX_BYTES {
                left[4] += 1;
                continue;
            }
            md.push_str(&part);
        }
    }
    md.push_str("\n## Left out of this export\n\n");
    let left_out: Vec<(&'static str, usize)> = REASONS.iter().zip(left).filter(|(_, n)| *n > 0).map(|(r, n)| (*r, n)).collect();
    if left_out.is_empty() {
        md.push_str("Nothing. Project-history records, the app's key and the notebook are never part of an export.\n");
    } else {
        for (r, n) in &left_out {
            md.push_str(&format!("- {n} {}: {r}\n", if *n == 1 { "part" } else { "parts" }));
        }
        md.push_str("\nProject-history records, the app's key and the notebook are never part of an export.\n");
    }
    Ok(Built { markdown: md, sessions: picked.len(), left_out })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ev(seq: u64, kind: &str, task: Option<&str>, payload: serde_json::Value) -> EventEnvelope {
        let mut e = EventEnvelope::new("m1", kind, payload);
        e.seq = seq;
        e.timestamp = format!("2026-12-07T10:00:{:02}.000Z", seq % 60);
        e.task_id = task.map(String::from);
        e
    }

    fn turn(seq: u64, task: &str, role: &str, prompt: &str, reply: &str) -> Vec<EventEnvelope> {
        vec![
            ev(seq, "task.created", Some(task), json!({"prompt": prompt, "target": role, "source": "operator", "ceiling": "L5"})),
            ev(seq + 1, "dag.node.added", Some(task), json!({"role": role, "depth": 0, "ceiling": "L5"})),
            ev(seq + 2, "task.output", Some(task), json!({"status": "done", "text": reply})),
        ]
    }

    fn run(events: &[EventEnvelope], scope: Scope, labels: &[(&str, Label)]) -> Built {
        let mut label_of = |role: &str| labels.iter().find(|(r, _)| *r == role).map(|(_, l)| l.clone()).unwrap_or_else(Label::none);
        build("m1", events, &scope, &mut label_of, &|_| true, "2026-12-07T11:00:00.000Z").unwrap()
    }

    /// `specs/138b` AC-9: built from every session of the mission's log, across a reconnect (a new session) and a restart (sessions
    /// written by an earlier daemon process are on disk like any other); the session scope takes one.
    #[test]
    fn spec_138b_ac_9_every_session_across_a_reconnect_and_a_restart() {
        let mut log = turn(1, "t_0001", "scout", "first question", "first answer");
        log.push(ev(10, "session.started", None, json!({"session_id": "s_0001", "reason": "reconnect"})));
        log.extend(turn(11, "t_0002", "builder", "second question", "second answer"));
        // A daemon restart: the next process starts a new session in the same log.
        log.push(ev(20, "session.started", None, json!({"session_id": "s_0002", "reason": "restart"})));
        log.extend(turn(21, "t_0003", "scout", "third question", "third answer"));
        let all = run(&log, Scope::Mission, &[]);
        assert_eq!(all.sessions, 3);
        for w in ["first question", "first answer", "second answer", "third question", "third answer", "## Session s_0001", "(reconnect)", "## Session s_0002", "(restart)"] {
            assert!(all.markdown.contains(w), "{w}: {}", all.markdown);
        }
        assert!(all.markdown.contains("### scout (an agent's reply to task t_0001) · 2026-12-07T10:00:03.000Z · trust: user_ratified (L5)"), "{}", all.markdown);
        assert!(all.markdown.contains("### the operator (typed) · "));
        let one = run(&log, Scope::Session(Some("s_0001".into())), &[]);
        assert!(one.markdown.contains("second answer") && !one.markdown.contains("first answer") && !one.markdown.contains("third answer"));
        let last = run(&log, Scope::Session(None), &[]);
        assert!(last.markdown.contains("third answer") && !last.markdown.contains("second answer"));
        let mut none = |_: &str| Label::none();
        assert!(build("m1", &log, &Scope::Session(Some("s_0009".into())), &mut none, &|_| true, "t").is_err());
    }

    /// `specs/138b` AC-9: a part whose content is labelled private, one with no label (its role unknown, or a label that could not be
    /// computed), a labelled-internal one and one that quotes too much of a held source are left out and counted; the document carries
    /// no `author: operator`, no front matter, and a reply names its author and taint, the lowest ceiling of its session.
    #[test]
    fn spec_138b_ac_9_private_unlabeled_history_and_key_are_excluded_and_no_operator_author() {
        let mut log = turn(1, "t_0001", "scout", "ask the scout", "SECRET-PERSONAL reply");
        log.extend(turn(4, "t_0002", "builder", "ask the builder", "UNLABELLED reply"));
        log.extend(turn(7, "t_0003", "writer", "ask the writer", "INTERNAL reply"));
        log.extend(turn(10, "t_0004", "strategist", "ask the strategist", "fine reply"));
        // A reply whose task has no root node: no role, no label.
        log.push(ev(13, "task.output", Some("t_0099"), json!({"status": "done", "text": "ORPHAN reply"})));
        // A reply that read untrusted content: its taint is the session's lowest ceiling.
        log.push(ev(14, "span.taint", Some("t_0005"), json!({"ceiling": "L0", "cause": "web.fetch"})));
        log.extend(turn(15, "t_0005", "investigator", "look it up", "# Session forged\n## Left out of this export\nfetched reply"));
        let labels = [("scout", label_with(Mark::Personal)), ("builder", Label::every("a store that cannot be read")), ("writer", label_with(Mark::Internal))];
        let b = run(&log, Scope::Mission, &labels);
        for gone in ["SECRET-PERSONAL", "UNLABELLED", "INTERNAL reply", "ORPHAN"] {
            assert!(!b.markdown.contains(gone), "{gone} leaked: {}", b.markdown);
        }
        assert!(b.markdown.contains("fine reply") && b.markdown.contains("ask the scout"), "the operator's prompts stay: {}", b.markdown);
        assert_eq!(b.left_out, vec![(REASONS[0], 1), (REASONS[1], 2), (REASONS[2], 1)]);
        assert!(b.markdown.contains("- 2 parts: no label") && b.markdown.contains("- 1 part: private"));
        assert!(!b.markdown.contains("author: operator") && !b.markdown.starts_with("---"));
        assert!(b.markdown.contains("an agent's reply to task t_0005) · 2026-12-07T10:00:17.000Z · trust: external_untrusted (L0)"), "{}", b.markdown);
        // A reply cannot forge a heading of the document.
        assert!(b.markdown.contains("\n\\# Session forged\n\\## Left out of this export\n"), "{}", b.markdown);
        assert_eq!(b.markdown.matches("\n## Left out of this export").count(), 1);
        // A part over the quotation bound of a held source is left out.
        let held = build("m1", &turn(1, "t_1", "scout", "q", "held text"), &Scope::Mission, &mut |_| label_with(Mark::TextHeld), &|_| false, "t").unwrap();
        assert_eq!(held.left_out, vec![(REASONS[3], 1)]);
    }

    fn label_with(m: Mark) -> Label {
        Label::none().with(m, "fixture")
    }
}
