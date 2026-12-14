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
    /// The log index of the last finished, not escalated, reply the export kept: the answer it accepts (`specs/146` §17.1 item 5).
    pub last_reply: Option<usize>,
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

/// Text as it goes into the export or the notebook: control characters out (newlines and tabs kept), and every line that could read as a
/// Markdown heading escaped, so a part can never forge the document's structure (a session, a part, the list of what was left out, a
/// notebook entry): an ATX heading (`#` to `######`) after any run of spaces and tabs, and a Setext underline (a line of `=` or of `-`).
pub fn inert_text(s: &str) -> String {
    let clean: String = s.chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect();
    clean.trim().lines().map(escape_heading).collect::<Vec<_>>().join("\n")
}

/// One line with a leading heading marker escaped (`\#`, `\=`, `\-`), its leading spaces and tabs kept.
fn escape_heading(l: &str) -> String {
    let t = l.trim_start_matches([' ', '\t']);
    let lead = &l[..l.len() - t.len()];
    let hashes = t.chars().take_while(|c| *c == '#').count();
    let atx = (1..=6).contains(&hashes) && t[hashes..].chars().next().is_none_or(|c| c == ' ' || c == '\t');
    let body = t.trim_end_matches([' ', '\t']);
    let setext = !body.is_empty() && (body.chars().all(|c| c == '=') || body.chars().all(|c| c == '-' || c == ' ' || c == '\t') && body.starts_with('-'));
    if atx || setext {
        format!("{lead}\\{t}")
    } else {
        l.to_string()
    }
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

/// The most-tainted level in force at event `at` of the log (`specs/138b` §2.1 item 7): the lowest ceiling any span, task or node of the
/// mission reached up to and including it, across sessions, since the conversation's preamble carries earlier turns and earlier sessions
/// into later ones (red-team verification read of #1071). A ceiling that cannot be read is the lowest.
pub fn taint_at(events: &[EventEnvelope], at: usize) -> Tier {
    let mut ceiling = Tier::L5;
    for e in events.iter().take(at + 1) {
        match e.kind.as_str() {
            "span.taint" => ceiling = ceiling.min(Tier::parse(e.payload["ceiling"].as_str().unwrap_or("L0")).unwrap_or(Tier::L0)),
            "dag.node.added" | "task.created" => {
                if let Some(t) = e.payload["ceiling"].as_str() {
                    ceiling = ceiling.min(Tier::parse(t).unwrap_or(Tier::L0));
                }
            }
            _ => {}
        }
    }
    ceiling
}

/// The index of a task's last reply in the log, the one a pin reads.
pub fn last_output(events: &[EventEnvelope], task_id: &str) -> Option<usize> {
    events.iter().rposition(|e| e.kind == "task.output" && e.task_id.as_deref() == Some(task_id))
}

/// The most-tainted level a task's last reply carries: [`taint_at`] that reply (`L0` when the task has none).
pub fn reply_taint(events: &[EventEnvelope], task_id: &str) -> Tier {
    last_output(events, task_id).map_or(Tier::L0, |i| taint_at(events, i))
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

/// The label gate a part passes at the page-export sink (`specs/141` §2.4): `Ok` to include it, else the reason it is left out. A label
/// that carries every mark is one that could not be computed (`Label::every`): left out as having no label. The quotation bound of a held
/// source is not per part: [`build`] runs it on the export as assembled, so held text split across parts is caught too.
pub fn gate(label: &Label) -> Result<(), usize> {
    if label.marks().len() == Mark::ALL.len() {
        return Err(1);
    }
    match egress::check_label(label, Sink::PageExport).kind {
        Kind::Refuse => Err(0),
        Kind::SendLabelled => Err(2),
        _ => Ok(()),
    }
}

/// The label in force at each event of the log (red-team read of #1071, P0): the join of the labels of every role any node of the mission
/// was given up to and including that event, at any depth, in this session and the ones before it. A reply can carry what any span of
/// the mission read before it (a child at depth 1 that read a private source, an earlier private reply quoted through the conversation's
/// preamble), and a prompt can quote any of it (a host's handed-over prompt, a pasted reply). A node with no role, or a role not of a
/// role id's form, cannot be labelled: from there on everything is every mark, and so left out (fail closed).
pub fn running_labels(events: &[EventEnvelope], label_of: &mut dyn FnMut(&str) -> Label) -> Vec<Label> {
    let mut now = Label::none();
    let mut out = Vec::with_capacity(events.len());
    for e in events {
        if e.kind == "dag.node.added" {
            match e.payload["role"].as_str().filter(|r| !r.is_empty() && r.len() <= 64 && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')) {
                Some(role) => now = now.join(&label_of(role)),
                None => now = now.join(&Label::every("a node whose role is not known")),
            }
        }
        // A prompt a host handed over brings in text no record labels (red-team verification read of #1071): from there on, unlabelled.
        if e.kind == "task.created" && e.payload["source"] == "host" {
            now = now.join(&Label::every("a host's handed-over prompt"));
        }
        out.push(now.clone());
    }
    out
}

/// Build the export of `mission` from its log `events`. `label_of` gives a role's label (the items that role was given in this mission,
/// `label::given`); every part, prompt or reply, takes the label in force where it stands ([`running_labels`]). `quotes_ok` is the
/// quotation bound of held sources over a text: each part is kept only if the export with it still passes it, so held text split across
/// parts is left out too (fail closed). `now` is the export's time. A role is named by its id.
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
    let mut last_reply = None;
    let labels = running_labels(events, label_of);
    for &si in &picked {
        let (id, from) = &starts[si];
        let to = starts.get(si + 1).map_or(events.len(), |(_, i)| *i);
        let head = &events[*from];
        let began = if head.kind == "session.started" { format!(" · began {} ({})", one_line(&head.timestamp, 40), one_line(head.payload["reason"].as_str().unwrap_or(""), 80)) } else { String::new() };
        md.push_str(&format!("\n## Session {}{began}\n", one_line(id, 40)));
        for (i, e) in events.iter().enumerate().take(to).skip(*from) {
            let label = &labels[i];
            let (author, taint, text) = match e.kind.as_str() {
                "task.created" if e.payload["prompt"].as_str().is_some_and(|p| !p.trim().is_empty()) && !matches!(e.payload["flow"].as_str(), Some("build") | Some("council")) => {
                    let t = e.payload["ceiling"].as_str().and_then(Tier::parse).unwrap_or(if prompt_author(e).starts_with("the operator") { Tier::L5 } else { Tier::L0 });
                    (prompt_author(e).to_string(), t, e.payload["prompt"].as_str().unwrap_or(""))
                }
                "task.output" => {
                    let task = e.task_id.as_deref().unwrap_or("");
                    let Some(role) = role_of(events, task) else {
                        left[1] += 1;
                        continue;
                    };
                    let stopped = if e.payload["status"] == "escalated" { ", stopped" } else { "" };
                    (format!("{role} (an agent's reply to task {}{stopped})", one_line(task, 40)), taint_at(events, i), e.payload["text"].as_str().unwrap_or(""))
                }
                _ => continue,
            };
            if let Err(why) = gate(label) {
                left[why] += 1;
                continue;
            }
            let part = format!("\n### {author} · {} · trust: {} ({})\n\n{}\n", one_line(&e.timestamp, 40), taint.name(), taint.as_str(), inert_text(text));
            if md.len() + part.len() > MAX_BYTES {
                left[4] += 1;
                continue;
            }
            // The quotation bound over the export as it would stand with this part: a held source quoted a little in each of several
            // parts is caught where the total passes the bound, and that part is left out.
            let kept = md.len();
            md.push_str(&part);
            if !quotes_ok(&md) {
                md.truncate(kept);
                left[3] += 1;
            } else if e.kind == "task.output" && e.payload["status"] != "escalated" {
                last_reply = Some(i);
            }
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
    Ok(Built { markdown: md, sessions: picked.len(), left_out, last_reply })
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

    /// `specs/138b` AC-9: parts labelled private, unlabelled (a reply whose task names no role, a label that could not be computed),
    /// labelled internal, or over a held source's quotation bound are left out and counted; the document carries no `author: operator`, no
    /// front matter, and a reply names its author and taint, the lowest ceiling of its session.
    #[test]
    fn spec_138b_ac_9_private_unlabeled_history_and_key_are_excluded_and_no_operator_author() {
        let mut log = turn(1, "t_0001", "strategist", "ask the strategist", "fine reply");
        // A reply whose task has no root node: no role, no label.
        log.push(ev(4, "task.output", Some("t_0099"), json!({"status": "done", "text": "ORPHAN reply"})));
        // A reply that read untrusted content: its taint is the session's lowest ceiling.
        log.push(ev(5, "span.taint", Some("t_0005"), json!({"ceiling": "L0", "cause": "web.fetch"})));
        log.extend(turn(6, "t_0005", "investigator", "look it up", "# Session forged\n  ## Left out of this export\nTitle\n===\nfetched reply"));
        let b = run(&log, Scope::Mission, &[]);
        assert!(!b.markdown.contains("ORPHAN"), "{}", b.markdown);
        assert!(b.markdown.contains("fine reply") && b.markdown.contains("ask the strategist") && b.markdown.contains("fetched reply"), "{}", b.markdown);
        assert_eq!(b.left_out, vec![(REASONS[1], 1)]);
        assert!(b.markdown.contains("- 1 part: no label"));
        assert!(!b.markdown.contains("author: operator") && !b.markdown.starts_with("---"));
        assert!(b.markdown.contains("an agent's reply to task t_0005) · 2026-12-07T10:00:08.000Z · trust: external_untrusted (L0)"), "{}", b.markdown);
        // A reply cannot forge a heading of the document: ATX with leading spaces, and Setext.
        assert!(b.markdown.contains("\n\\# Session forged\n  \\## Left out of this export\nTitle\n\\===\n"), "{}", b.markdown);
        assert_eq!(b.markdown.matches("\n## Left out of this export").count(), 1);
        // Labelled private, unlabelled and internal: each left out by its reason.
        for (label, reason) in [(label_with(Mark::Personal), REASONS[0]), (Label::every("a store that cannot be read"), REASONS[1]), (label_with(Mark::Internal), REASONS[2])] {
            let one = run(&turn(1, "t_0001", "scout", "SECRET-ASK", "SECRET-REPLY"), Scope::Mission, &[("scout", label)]);
            // The ask came before any span read anything: it stays; the reply goes.
            assert!(one.markdown.contains("SECRET-ASK") && !one.markdown.contains("SECRET-REPLY"), "{}", one.markdown);
            assert_eq!(one.left_out, vec![(reason, 1)]);
        }
        // A part over the quotation bound of a held source is left out, whatever its label.
        let held = build("m1", &turn(1, "t_1", "scout", "q", "held text"), &Scope::Mission, &mut |_| Label::none(), &|t| !t.contains("held"), "t").unwrap();
        assert_eq!(held.left_out, vec![(REASONS[3], 1)]);
    }

    /// Red-team read of #1071, P0: the label gate is not the root role's alone. (a) A child at depth 1 that read a private source makes its
    /// root's reply private. (b) An earlier private reply, which the conversation's preamble carries into later turns, keeps every later
    /// part out, in later sessions too, prompts included. (c) A host's handed-over prompt that quotes a held source is checked by the
    /// quotation bound. (d) A node whose role is not known fails closed.
    #[test]
    fn spec_138b_p0_a_child_an_earlier_reply_and_a_host_prompt_cannot_leak() {
        // (a)
        let mut child = turn(1, "t_0001", "orchestrator", "plain ask", "ROOT-REPLY quoting the child");
        child.insert(2, ev(2, "dag.node.added", Some("t_0001"), json!({"role": "scout", "depth": 1, "ceiling": "L5"})));
        let a = run(&child, Scope::Mission, &[("scout", label_with(Mark::Personal))]);
        assert!(a.markdown.contains("plain ask") && !a.markdown.contains("ROOT-REPLY"), "{}", a.markdown);
        assert_eq!(a.left_out, vec![(REASONS[0], 1)]);
        // (b)
        let mut log = turn(1, "t_0001", "strategist", "first ask", "first reply");
        log.extend(turn(4, "t_0002", "scout", "PRIVATE-ASK", "PRIVATE-REPLY"));
        log.push(ev(10, "session.started", None, json!({"session_id": "s_0001", "reason": "new"})));
        log.extend(turn(11, "t_0003", "strategist", "LATER-ASK", "LATER-REPLY quoting the private one"));
        let b = run(&log, Scope::Mission, &[("scout", label_with(Mark::Personal))]);
        assert!(b.markdown.contains("first ask") && b.markdown.contains("first reply") && b.markdown.contains("PRIVATE-ASK"), "what came before the private read stays: {}", b.markdown);
        assert_eq!(b.left_out, vec![(REASONS[0], 3)]);
        for gone in ["PRIVATE-REPLY", "LATER-ASK", "LATER-REPLY"] {
            assert!(!b.markdown.contains(gone), "{gone}: {}", b.markdown);
        }
        let later = run(&log, Scope::Session(Some("s_0001".into())), &[("scout", label_with(Mark::Personal))]);
        assert!(!later.markdown.contains("LATER-REPLY") && later.left_out == vec![(REASONS[0], 2)], "the session scope reads the label from the whole log: {}", later.markdown);
        // (c)
        // A host's handed-over prompt carries no label of its own: it and all after it are left out, as unlabelled (verification read).
        let mut host = turn(1, "t_0001", "strategist", "operator ask", "clean reply");
        host.push(ev(4, "task.created", Some("t_0002"), json!({"prompt": "HOST-PRIVATE handed over", "target": "orchestrator", "source": "host", "ceiling": "L0"})));
        host.push(ev(5, "dag.node.added", Some("t_0002"), json!({"role": "strategist", "depth": 0, "ceiling": "L0"})));
        host.push(ev(6, "task.output", Some("t_0002"), json!({"status": "done", "text": "HOST-ECHO"})));
        let c = run(&host, Scope::Mission, &[]);
        assert!(c.markdown.contains("clean reply") && !c.markdown.contains("HOST-PRIVATE") && !c.markdown.contains("HOST-ECHO"), "{}", c.markdown);
        assert_eq!(c.left_out, vec![(REASONS[1], 2)]);
        // Held text split across turns: each part passes alone, the assembled export does not; the part that tips it is left out.
        let mut split = turn(1, "t_0001", "strategist", "HELD-A", "plain");
        split.extend(turn(4, "t_0002", "strategist", "HELD-B", "plain too"));
        let quotes_ok = |t: &str| !(t.contains("HELD-A") && t.contains("HELD-B"));
        let sp = build("m1", &split, &Scope::Mission, &mut |_| Label::none(), &quotes_ok, "t").unwrap();
        assert!(sp.markdown.contains("HELD-A") && !sp.markdown.contains("HELD-B") && sp.left_out == vec![(REASONS[3], 1)], "{}", sp.markdown);
        // (d)
        let mut unknown = turn(1, "t_0001", "strategist", "before", "before reply");
        unknown.push(ev(4, "dag.node.added", Some("t_0002"), json!({"depth": 1})));
        unknown.extend(turn(5, "t_0002", "strategist", "AFTER-ASK", "AFTER-REPLY"));
        let d = run(&unknown, Scope::Mission, &[]);
        assert!(d.markdown.contains("before reply") && !d.markdown.contains("AFTER-ASK") && !d.markdown.contains("AFTER-REPLY"), "{}", d.markdown);
        assert_eq!(d.left_out, vec![(REASONS[1], 2)]);
    }

    #[test]
    fn spec_138b_inert_text_escapes_every_heading_form() {
        let t = inert_text("# a\n   ## b\n\t### c\n####### seven\n#tag\ntext\n---\n===\n- item\n - - -\n plain");
        assert_eq!(t, "\\# a\n   \\## b\n\t\\### c\n####### seven\n#tag\ntext\n\\---\n\\===\n- item\n \\- - -\n plain");
    }

    fn label_with(m: Mark) -> Label {
        Label::none().with(m, "fixture")
    }
}
