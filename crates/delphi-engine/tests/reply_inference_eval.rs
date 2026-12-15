//! Spike X4 of spec 138a (§13.3 item 2, OD-A2-1): a labelled eval of reply inference, run before slice D5.
//!
//! D5 routes an operator turn that names no role. Candidates are the authors of the last messages of the mission's chat (interactive
//! roles only; a role that changes things, `builder`, only when it wrote the message just before the turn). A short reply goes to the
//! latest candidate's author. A longer turn may go to the reranker (`embed.rs`'s `Reranker::score`), which picks the top author only
//! when its score leads the next author's by a margin; otherwise the orchestrator. D5 ships the reranker step only if it beats the
//! short-reply rule alone on labelled turns.
//!
//! This harness reads operator turns from mission event logs (`task.created`, the operator's own text) and the replies before them
//! (`task.output`), joins them to hand labels (`fixtures/reply_inference_labels.jsonl`, keyed by mission and task id, no prompt text),
//! and scores four strategies: always the orchestrator, the latest agent, the short-reply rule alone, and the rule plus the reranker.
//! A label names the role the operator meant (`intended`); the gold answer is that role when it is a candidate, else the
//! orchestrator (inference may choose nothing else, §13.6 item 1).
//!
//! The logs are the operator's own and are not committed. The measured run is `#[ignore]`d and needs them and the reranker package:
//!
//! ```sh
//! DELPHI_X4_HOMES=~/.delphi:~/.delphi-kv2 DELPHI_X4_RERANK=~/.delphi-kv2/models/rerank.dlphmdl \
//!   cargo test -p delphi-engine --test reply_inference_eval -- --ignored --nocapture
//! ```
//!
//! Everything else here (extraction, candidates, the rule, the margin) is checked on invented logs with a stub reranker.

use delphi_engine::embed::Reranker;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const ORCH: &str = "orchestrator";
/// Role ids a turn may be routed to. Anything else that "replied" in a log (`council`, `review`, `ask_family`) is not a role.
const ROLES: &[&str] = &[
    "orchestrator", "architect", "red-team", "strategist", "builder", "writer", "scout", "investigator", "advocate", "validator",
    "assistant", "administrator",
];
/// Roles that change things: a candidate only when it wrote the message immediately before the turn (§13.3 item 2).
const REACH_ROLES: &[&str] = &["builder"];
/// Openers that make a turn a reply whatever its length (§13.3 item 2: `yes`, `no`, `ok`, `go`, `do it`, `option`, a number, kin).
const REPLY_WORDS: &[&str] = &[
    "yes", "y", "yeah", "yep", "no", "n", "nope", "ok", "okay", "go", "option", "sure", "agreed", "approved", "proceed",
];
const REPLY_PHRASES: &[&str] = &["do it", "go with", "go ahead", "sounds good"];
/// The daemon's budget for the scoring call (§13.3 item 2).
const BUDGET: Duration = Duration::from_millis(300);
/// The turn and each candidate message are cut before scoring. The model reads at most 512 tokens of the *pair*, and its tokenizer
/// refuses a pair whose first part alone is too long ("Sequence to truncate too short", found by this harness on a long operator
/// turn), so both halves are cut: about four characters a token, so 1,000 characters each stays well under 512 tokens for the pair.
const CUT_CHARS: usize = 1000;

#[derive(Debug, Clone, PartialEq)]
struct Msg {
    /// `None` for the operator's own turn.
    author: Option<String>,
    text: String,
}

#[derive(Debug, Clone)]
struct Turn {
    mission: String,
    task: String,
    text: String,
    /// The mission's chat before this turn, oldest first.
    before: Vec<Msg>,
}

fn event_files(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            event_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "jsonl") && p.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "events") {
            out.push(p);
        }
    }
}

/// Every mission and session event log of every workspace of `home`.
fn logs_of_home(home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(ws) = std::fs::read_dir(home.join("workspaces")) else { return out };
    for w in ws.flatten() {
        for kind in ["missions", "sessions"] {
            event_files(&w.path().join("local").join(kind), &mut out);
        }
    }
    out.sort();
    out
}

fn is_operator_turn(p: &Value) -> bool {
    let s = |k: &str| p.get(k).and_then(Value::as_str);
    s("target") != Some("ask_family") && s("flow") != Some("council") && matches!(s("source"), None | Some("operator"))
}

/// Operator turns, each with the chat before it, from the given event logs. A mission seen in two files is joined; an event seen
/// twice (same mission, task, type and sequence) is kept once.
fn turns_from_logs(files: &[PathBuf]) -> Vec<Turn> {
    let mut by_mission: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut seen = HashSet::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(f) else { continue };
        for line in text.lines() {
            let Ok(e) = serde_json::from_str::<Value>(line) else { continue };
            let Some(m) = e.get("mission_id").and_then(Value::as_str) else { continue };
            let key = (m.to_string(), e["task_id"].to_string(), e["type"].to_string(), e["seq"].to_string());
            if seen.insert(key) {
                by_mission.entry(m.to_string()).or_default().push(e);
            }
        }
    }
    let mut turns = Vec::new();
    for (mission, mut events) in by_mission {
        events.sort_by(|a, b| {
            let k = |e: &Value| (e["timestamp"].as_str().unwrap_or("").to_string(), e["seq"].as_u64().unwrap_or(0));
            k(a).cmp(&k(b))
        });
        let mut target: HashMap<String, String> = HashMap::new();
        let mut chat: Vec<Msg> = Vec::new();
        for e in &events {
            let task = e["task_id"].as_str().unwrap_or("").to_string();
            let p = &e["payload"];
            match e["type"].as_str() {
                Some("task.created") => {
                    target.insert(task.clone(), p["target"].as_str().unwrap_or("").to_string());
                    if is_operator_turn(p) {
                        let text = p["prompt"].as_str().unwrap_or("").to_string();
                        turns.push(Turn { mission: mission.clone(), task, text: text.clone(), before: chat.clone() });
                        chat.push(Msg { author: None, text });
                    }
                }
                Some("task.output") => {
                    if let Some(text) = p["text"].as_str().filter(|t| !t.trim().is_empty()) {
                        chat.push(Msg { author: target.get(&task).cloned(), text: text.to_string() });
                    }
                }
                _ => {}
            }
        }
    }
    turns
}

/// The candidates of §13.3 item 2: replies among the last `window` chat messages whose author is a role, with a reach role kept only
/// when it wrote the immediately preceding message. Oldest first.
fn candidates(before: &[Msg], window: usize) -> Vec<(String, String)> {
    let start = before.len().saturating_sub(window);
    let last = before.len().checked_sub(1);
    before[start..]
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let a = m.author.as_deref()?;
            if !ROLES.contains(&a) {
                return None;
            }
            if REACH_ROLES.contains(&a) && Some(start + i) != last {
                return None;
            }
            Some((a.to_string(), m.text.clone()))
        })
        .collect()
}

/// A short reply: at most `max_words` words, or opening with a reply word, a reply phrase or a number.
fn is_short(text: &str, max_words: usize) -> bool {
    let lower = text.trim().to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    if words.len() <= max_words {
        return true;
    }
    let first = words[0].trim_matches(|c: char| !c.is_alphanumeric());
    REPLY_WORDS.contains(&first)
        || first.chars().next().is_some_and(|c| c.is_ascii_digit())
        || REPLY_PHRASES.iter().any(|p| lower.starts_with(p))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Strategy {
    AlwaysOrchestrator,
    LatestAgent,
    Rule,
    /// The rule, then the reranker with this margin. `single` says what one candidate author gets: chosen (`true`) or the
    /// orchestrator (`false`), since with one author there is no runner-up to lead.
    RuleAndReranker { margin: f32, single: bool },
}

#[derive(Debug, Default, Clone)]
struct Scored {
    /// Per author, the best score of its candidate messages, highest first.
    by_author: Vec<(String, f32)>,
    elapsed: Duration,
}

fn score(rr: &dyn Reranker, text: &str, cands: &[(String, String)]) -> Result<Scored, String> {
    if cands.is_empty() {
        return Ok(Scored::default());
    }
    let docs: Vec<String> = cands.iter().map(|(_, t)| t.chars().take(CUT_CHARS).collect()).collect();
    let query: String = text.chars().take(CUT_CHARS).collect();
    let t0 = Instant::now();
    let s = rr.score(&query, &docs)?;
    let elapsed = t0.elapsed();
    let mut best: HashMap<&str, f32> = HashMap::new();
    for ((a, _), v) in cands.iter().zip(s) {
        let e = best.entry(a.as_str()).or_insert(f32::NEG_INFINITY);
        *e = e.max(v);
    }
    let mut by_author: Vec<(String, f32)> = best.into_iter().map(|(a, v)| (a.to_string(), v)).collect();
    by_author.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(Scored { by_author, elapsed })
}

/// Where a turn goes. `scored` is the reranker's answer for this turn (needed only by `RuleAndReranker` on a long turn); `budget`
/// sends a slower call to the orchestrator.
fn route(s: Strategy, text: &str, cands: &[(String, String)], max_words: usize, scored: Option<&Scored>, budget: Duration) -> String {
    let latest = cands.last().map(|(a, _)| a.clone());
    match s {
        Strategy::AlwaysOrchestrator => ORCH.into(),
        Strategy::LatestAgent => latest.unwrap_or_else(|| ORCH.into()),
        Strategy::Rule => match latest {
            Some(a) if is_short(text, max_words) => a,
            _ => ORCH.into(),
        },
        Strategy::RuleAndReranker { margin, single } => {
            let Some(latest) = latest else { return ORCH.into() };
            if is_short(text, max_words) {
                return latest;
            }
            let Some(sc) = scored else { return ORCH.into() };
            if sc.elapsed > budget {
                return ORCH.into();
            }
            match sc.by_author.as_slice() {
                [] => ORCH.into(),
                [(a, _)] => {
                    if single {
                        a.clone()
                    } else {
                        ORCH.into()
                    }
                }
                [(a, s1), (_, s2), ..] => {
                    if s1 - s2 >= margin {
                        a.clone()
                    } else {
                        ORCH.into()
                    }
                }
            }
        }
    }
}

#[derive(Debug, serde::Deserialize)]
struct Label {
    mission: String,
    task: String,
    #[serde(default)]
    intended: Option<String>,
    #[serde(default)]
    exclude: Option<String>,
}

fn labels() -> Vec<Label> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reply_inference_labels.jsonl");
    std::fs::read_to_string(&p)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{l}: {e}")))
        .collect()
}

/// The gold answer: the intended role when inference may choose it, else the orchestrator.
fn gold(intended: &str, cands: &[(String, String)]) -> String {
    if intended == ORCH || cands.iter().any(|(a, _)| a == intended) {
        intended.to_string()
    } else {
        ORCH.into()
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Checks on invented logs (always run).

/// A stub that scores a passage by the words it shares with the query.
struct Overlap(Duration);
impl Reranker for Overlap {
    fn model_id(&self) -> &str {
        "overlap"
    }
    fn score(&self, q: &str, docs: &[String]) -> Result<Vec<f32>, String> {
        std::thread::sleep(self.0);
        let qw: HashSet<String> = q.to_lowercase().split_whitespace().map(String::from).collect();
        Ok(docs.iter().map(|d| d.to_lowercase().split_whitespace().filter(|w| qw.contains(*w)).count() as f32).collect())
    }
}

fn ev(mission: &str, seq: u64, task: &str, ty: &str, payload: Value) -> String {
    serde_json::json!({"v":1,"seq":seq,"timestamp":format!("2026-12-14T00:00:{seq:02}Z"),"mission_id":mission,"task_id":task,"type":ty,"payload":payload}).to_string()
}

fn write_home(dir: &Path, lines: &[String]) {
    let d = dir.join("workspaces/w/local/missions/m1/events");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("000001.jsonl"), lines.join("\n")).unwrap();
}

#[test]
fn spec_138a_x4_turns_are_the_operators_own_with_the_chat_before_them() {
    let dir = tempfile::tempdir().unwrap();
    let m = "m1";
    write_home(
        dir.path(),
        &[
            ev(m, 1, "t_0001", "task.created", serde_json::json!({"prompt":"draft the queue spec","target":"architect","source":"operator"})),
            ev(m, 2, "t_0001", "task.output", serde_json::json!({"status":"done","text":"Drafted it."})),
            ev(m, 3, "t_0002", "task.created", serde_json::json!({"prompt":"a family question","target":"ask_family"})),
            ev(m, 4, "t_0003", "task.created", serde_json::json!({"prompt":"council","target":"council","flow":"council"})),
            ev(m, 5, "t_0003", "task.output", serde_json::json!({"status":"done","text":"Verdict."})),
            ev(m, 6, "t_0004", "task.created", serde_json::json!({"prompt":"from a host","target":"architect","source":"host"})),
            ev(m, 7, "t_0005", "task.created", serde_json::json!({"prompt":"ok","target":"orchestrator"})),
            // A duplicate of an event already read is kept once.
            ev(m, 7, "t_0005", "task.created", serde_json::json!({"prompt":"ok","target":"orchestrator"})),
        ],
    );
    let turns = turns_from_logs(&logs_of_home(dir.path()));
    let ids: Vec<&str> = turns.iter().map(|t| t.task.as_str()).collect();
    assert_eq!(ids, ["t_0001", "t_0005"], "ask_family, Council and host turns are not the operator's");
    let last = &turns[1];
    assert_eq!(
        last.before,
        vec![
            Msg { author: None, text: "draft the queue spec".into() },
            Msg { author: Some("architect".into()), text: "Drafted it.".into() },
            Msg { author: Some("council".into()), text: "Verdict.".into() },
        ]
    );
    // `council` is not a role, so the only candidate is the architect.
    assert_eq!(candidates(&last.before, 8), vec![("architect".to_string(), "Drafted it.".to_string())]);
}

#[test]
fn spec_138a_x4_candidates_window_roles_and_the_builder_rule() {
    let r = |a: &str, t: &str| Msg { author: Some(a.into()), text: t.into() };
    let op = |t: &str| Msg { author: None, text: t.into() };
    let chat = vec![r("strategist", "s"), op("q"), r("builder", "b1"), op("q"), r("architect", "a"), r("review", "x")];
    let c: Vec<String> = candidates(&chat, 8).into_iter().map(|(a, _)| a).collect();
    assert_eq!(c, ["strategist", "architect"], "a builder that did not write the last message is not a candidate; `review` is not a role");
    let mut chat2 = chat.clone();
    chat2.push(r("builder", "b2"));
    let c: Vec<String> = candidates(&chat2, 8).into_iter().map(|(a, _)| a).collect();
    assert_eq!(c, ["strategist", "architect", "builder"]);
    let c: Vec<String> = candidates(&chat2, 3).into_iter().map(|(a, _)| a).collect();
    assert_eq!(c, ["architect", "builder"], "the window counts the operator's messages too");
    assert!(candidates(&[op("hello")], 8).is_empty());
}

#[test]
fn spec_138a_x4_short_replies() {
    for t in ["n", "go with 2", "is that right?", "merge the second one", "yes, and then also write the tests for the parser please", "2 but keep the old name for now please", "Do it, and tell the strategist when it is done"] {
        assert!(is_short(t, 5), "{t}");
    }
    for t in ["what are the most useful dashboards or metrics to see", "please read the three drafts and attack them for gaming"] {
        assert!(!is_short(t, 5), "{t}");
    }
    assert!(is_short("go with 2 and write the notes after", 3), "an opener counts whatever the length");
}

#[test]
fn spec_138a_x4_strategies_and_the_margin() {
    let cands = vec![
        ("architect".to_string(), "the queue spec draft with retries".to_string()),
        ("strategist".to_string(), "wave one is the ledger".to_string()),
    ];
    let long = "revise the queue spec draft so retries back off";
    let rr = Overlap(Duration::ZERO);
    let sc = score(&rr, long, &cands).unwrap();
    assert_eq!(sc.by_author[0].0, "architect");
    let at = |m: f32, single: bool| route(Strategy::RuleAndReranker { margin: m, single }, long, &cands, 5, Some(&sc), BUDGET);
    assert_eq!(at(1.0, true), "architect");
    assert_eq!(at(100.0, true), ORCH, "a lead below the margin gives the orchestrator");
    assert_eq!(route(Strategy::Rule, long, &cands, 5, None, BUDGET), ORCH);
    assert_eq!(route(Strategy::Rule, "yes", &cands, 5, None, BUDGET), "strategist", "a short reply goes to the latest candidate");
    assert_eq!(route(Strategy::LatestAgent, long, &cands, 5, None, BUDGET), "strategist");
    assert_eq!(route(Strategy::AlwaysOrchestrator, "yes", &cands, 5, None, BUDGET), ORCH);
    // No candidate, or a call over budget: the orchestrator.
    assert_eq!(route(Strategy::RuleAndReranker { margin: 0.0, single: true }, "yes", &[], 5, None, BUDGET), ORCH);
    let slow = score(&Overlap(Duration::from_millis(5)), long, &cands).unwrap();
    assert_eq!(route(Strategy::RuleAndReranker { margin: 0.0, single: true }, long, &cands, 5, Some(&slow), Duration::from_millis(1)), ORCH);
    // One candidate author: no runner-up to lead.
    let one = vec![cands[0].clone()];
    let sc1 = score(&rr, long, &one).unwrap();
    assert_eq!(route(Strategy::RuleAndReranker { margin: 9.0, single: true }, long, &one, 5, Some(&sc1), BUDGET), "architect");
    assert_eq!(route(Strategy::RuleAndReranker { margin: 0.0, single: false }, long, &one, 5, Some(&sc1), BUDGET), ORCH);
}

#[test]
fn spec_138a_x4_labels_are_well_formed() {
    let ls = labels();
    assert!(!ls.is_empty());
    let mut keys = HashSet::new();
    for l in &ls {
        assert!(keys.insert((l.mission.clone(), l.task.clone())), "duplicate label {}/{}", l.mission, l.task);
        match (&l.intended, &l.exclude) {
            (Some(r), None) => assert!(ROLES.contains(&r.as_str()), "{}/{}: {r} is not a role id", l.mission, l.task),
            (None, Some(_)) => {}
            _ => panic!("{}/{}: exactly one of intended and exclude", l.mission, l.task),
        }
    }
    let gold_of = |i: &str| gold(i, &[("architect".to_string(), String::new())]);
    assert_eq!(gold_of("architect"), "architect");
    assert_eq!(gold_of("red-team"), ORCH, "a role that is not a candidate cannot be inferred");
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The measured run (needs the operator's logs and the reranker package).

#[test]
#[ignore = "reads the operator's event logs and the reranker package; see the module doc"]
fn spec_138a_x4_measure() {
    let homes: Vec<PathBuf> = std::env::var("DELPHI_X4_HOMES").expect("DELPHI_X4_HOMES").split(':').map(PathBuf::from).collect();
    let rr = delphi_engine::embed::local::open_reranker(Path::new(&std::env::var("DELPHI_X4_RERANK").expect("DELPHI_X4_RERANK"))).unwrap();
    let files: Vec<PathBuf> = homes.iter().flat_map(|h| logs_of_home(h)).collect();
    let turns = turns_from_logs(&files);
    let by_key: HashMap<(String, String), &Turn> = turns.iter().map(|t| ((t.mission.clone(), t.task.clone()), t)).collect();
    let ls = labels();
    let labelled: HashSet<(String, String)> = ls.iter().map(|l| (l.mission.clone(), l.task.clone())).collect();
    let with_reply: Vec<&Turn> = turns.iter().filter(|t| t.before.iter().any(|m| m.author.is_some())).collect();
    let unlabelled: Vec<String> =
        with_reply.iter().filter(|t| !labelled.contains(&(t.mission.clone(), t.task.clone()))).map(|t| format!("{}/{}", t.mission, t.task)).collect();
    println!("event files: {}; operator turns: {}; with a previous reply: {}; labels: {}", files.len(), turns.len(), with_reply.len(), ls.len());
    println!("operator turns with a previous reply and no label: {unlabelled:?}");
    let mut rows: Vec<(&Label, &Turn)> = Vec::new();
    for l in &ls {
        let t = by_key.get(&(l.mission.clone(), l.task.clone())).unwrap_or_else(|| panic!("label {}/{} matches no turn", l.mission, l.task));
        if l.exclude.is_none() {
            rows.push((l, t));
        }
    }
    let margins = [0.0f32, 0.5, 1.0, 2.0, 3.0, 5.0];
    for window in [8usize, 16] {
        for max_words in [5usize, 3] {
            // Score once per turn (scores do not depend on the strategy).
            let mut prepared = Vec::new();
            let mut latencies = Vec::new();
            for (l, t) in &rows {
                let cands = candidates(&t.before, window);
                let sc = if !cands.is_empty() && !is_short(&t.text, max_words) {
                    let s = score(rr.as_ref(), &t.text, &cands).unwrap();
                    latencies.push(s.elapsed);
                    Some(s)
                } else {
                    None
                };
                let g = gold(l.intended.as_deref().unwrap(), &cands);
                prepared.push((*l, *t, cands, sc, g));
            }
            let mut strategies = vec![("always orchestrator".to_string(), Strategy::AlwaysOrchestrator), ("latest agent".into(), Strategy::LatestAgent), ("short-reply rule".into(), Strategy::Rule)];
            for single in [true, false] {
                for m in margins {
                    strategies.push((format!("rule + reranker, margin {m}, single author {}", if single { "chosen" } else { "orchestrator" }), Strategy::RuleAndReranker { margin: m, single }));
                }
            }
            let n_short = prepared.iter().filter(|p| is_short(&p.1.text, max_words)).count();
            let reachable = prepared.iter().filter(|p| p.4 == p.0.intended.as_deref().unwrap()).count();
            let multi = prepared.iter().filter(|p| p.2.iter().map(|(a, _)| a).collect::<HashSet<_>>().len() > 1).count();
            latencies.sort();
            println!(
                "\n### window {window}, short = at most {max_words} words or a reply opener\n\nturns: {} ({n_short} short, {} long); gold reachable as intended: {reachable}; turns with two or more candidate authors: {multi}; reranker calls: {}, median {:?}, max {:?}, over {BUDGET:?}: {}\n",
                prepared.len(),
                prepared.len() - n_short,
                latencies.len(),
                latencies.get(latencies.len() / 2).copied().unwrap_or_default(),
                latencies.last().copied().unwrap_or_default(),
                latencies.iter().filter(|d| **d > BUDGET).count()
            );
            println!("| strategy | all | short | long | long, budget ignored |\n| :-- | --: | --: | --: | --: |");
            for (name, s) in &strategies {
                let (mut all, mut short, mut long, mut long_nb) = (0, 0, 0, 0);
                for (_, t, cands, sc, g) in &prepared {
                    let hit = route(*s, &t.text, cands, max_words, sc.as_ref(), BUDGET) == *g;
                    let hit_nb = route(*s, &t.text, cands, max_words, sc.as_ref(), Duration::MAX) == *g;
                    all += hit as usize;
                    if is_short(&t.text, max_words) {
                        short += hit as usize;
                    } else {
                        long += hit as usize;
                        long_nb += hit_nb as usize;
                    }
                }
                let n_long = prepared.len() - n_short;
                println!("| {name} | {all}/{} | {short}/{n_short} | {long}/{n_long} | {long_nb}/{n_long} |", prepared.len());
            }
            if window == 8 && max_words == 5 {
                println!("\nper turn (window 8, five words): mission/task, short, gold, latest, rule, reranker authors and scores");
                for (l, t, cands, sc, g) in &prepared {
                    let scores = sc.as_ref().map(|s| s.by_author.iter().map(|(a, v)| format!("{a} {v:.2}")).collect::<Vec<_>>().join(", ")).unwrap_or_default();
                    println!(
                        "- {}/{} short={} gold={} latest={} rule={} [{}]",
                        l.mission,
                        l.task,
                        is_short(&t.text, max_words),
                        g,
                        route(Strategy::LatestAgent, &t.text, cands, max_words, None, BUDGET),
                        route(Strategy::Rule, &t.text, cands, max_words, None, BUDGET),
                        scores
                    );
                }
            }
        }
    }
}
