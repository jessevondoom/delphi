//! `delphi route`: which canonical role or bundle agent the router would offer for a task, where it runs, what the task looks
//! like it wants and whether the ranking is sure enough to adopt it (`specs/098` §8), and the measures of `specs/041` §9. A dry
//! run: no model is called, no mission or workspace is created, nothing is dispatched and no daemon is started.

use delphi_engine::agent_registry::{self as ar, Labeled, Query};
use delphi_engine::route_any as ra;
use delphi_engine::workspace::WorkspacePaths;
use serde_json::Value;

const VALUE_FLAGS: [&str; 8] = ["--workspace", "--home", "--domain", "--role", "--limit", "--eval", "--adopt-eval", "--threshold"];

/// The task in the arguments: every word that is neither a flag nor a flag's value. `main` has already taken the command word
/// out, so nothing is skipped (`specs/041` §13 item 1: skipping the first word dropped a task's first word and, after `--home`, read the
/// home's path as the task).
fn task_of(args: &[String]) -> String {
    let mut task = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if VALUE_FLAGS.contains(&a.as_str()) {
            it.next();
        } else if !a.starts_with("--") {
            task.push(a.clone());
        }
    }
    task.join(" ")
}

pub fn run(args: &[String], home: &std::path::Path, ws_dir: &std::path::Path) -> i32 {
    if args.first().is_some_and(|a| a == "examples") {
        let ctx = crate::messages_cmd::Ctx::here();
        let mut stdin = std::io::stdin().lock();
        let mut stdout = std::io::stdout();
        let local_model = || delphi_engine::embed::open_default(Some(home)).ok().flatten();
        let (code, out, err) = examples(&args[1..], ctx.seat, ctx.terminal, &mut stdin, &mut stdout, home, ws_dir, &local_model);
        print!("{out}");
        eprint!("{err}");
        return code;
    }
    let flag = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let task = task_of(args);
    if args.iter().any(|a| a == "--corrections") {
        return corrections(ws_dir, args.iter().any(|a| a == "--json"));
    }
    let ws = WorkspacePaths { home: home.to_path_buf(), dir: ws_dir.to_path_buf() };
    let reg = ar::registry(&ws);
    // The vector part's deadline counts opening the model (`specs/041` §4.2).
    let start = std::time::Instant::now();
    let emb = match delphi_engine::embed::open_default(Some(home)) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("delphi route: the embedding model is not used: {}", e);
            None
        }
    };
    let json = args.iter().any(|a| a == "--json");
    let packs = delphi_engine::mcp_packs::Packs::new(WorkspacePaths { home: home.to_path_buf(), dir: ws_dir.to_path_buf() });
    let roles = match ra::role_rows(&packs) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("delphi route: the canonical roles are not readable ({e}); only bundle agents are ranked");
            Vec::new()
        }
    };
    let settings = std::fs::read_to_string(ws_dir.join("config.toml")).map(|t| ra::settings_in(&t)).unwrap_or_default();
    let threshold = match flag("--threshold").map(|t| t.parse::<f32>()) {
        None => settings.adopt_threshold,
        Some(Ok(t)) if (0.0..=1.0).contains(&t) => t,
        _ => {
            eprintln!("delphi route: --threshold is a number from 0 to 1");
            return 2;
        }
    };
    if let Some(path) = flag("--eval") {
        return eval(&reg, &path, emb.as_ref(), json);
    }
    if let Some(path) = flag("--adopt-eval") {
        return adopt_eval(&reg, &roles, &path, threshold, emb.as_ref(), json);
    }
    if task.trim().is_empty() {
        eprintln!("delphi route: give the task in words, for example: delphi route \"who can review our pricing strategy?\"");
        return 2;
    }
    let limit = match flag("--limit").map(|l| l.parse::<usize>()) {
        None => 3,
        Some(Ok(n)) if (1..=5).contains(&n) => n,
        _ => {
            eprintln!("delphi route: --limit is 1 to 5");
            return 2;
        }
    };
    let domain = flag("--domain");
    let role = flag("--role");
    let q = Query { text: &task, domain: domain.as_deref(), role: role.as_deref(), limit };
    // `specs/041` §14 item 4: the operator's examples lift the ranking only with `[routing] examples = true`; their text is never printed here.
    let examples = if settings.examples {
        match delphi_engine::route_examples::load(ws_dir) {
            Ok(e) => Some(e),
            Err(e) => {
                eprintln!("delphi route: the examples are not used: {e}");
                None
            }
        }
    } else {
        None
    };
    let mut found = ra::route_from(&reg.entries, &roles, &q, threshold, emb.as_ref(), examples.as_ref(), start);
    // Erratum 041-A1-E1: the example part is shown only at the operator's own terminal, never inside an agent seat or through a
    // bridge (the seat markers cover both); no output here carries an example's text, id or count.
    let show_example = !crate::messages_cmd::Ctx::here().seat;
    ra::name_roles(&mut found, &roles, &ra::named_in(&task, &roles, Some(&packs.theme_resolver())), &task, role.as_deref());
    let cards = cards_of(&found, &roles, &reg, home, ws_dir);
    if json {
        let mut out = ra::to_json(&found, &settings, reg.entries.len());
        let parts: Vec<Value> = found
            .candidates
            .iter()
            .map(|c| {
                let mut v = serde_json::json!({"target": c.target, "lexical": c.lexical, "vector": c.vector, "penalty": c.penalty, "card": cards.get(&c.target).map(|k| k.to_json())});
                if show_example {
                    v["example"] = serde_json::json!(c.example);
                }
                v
            })
            .collect();
        out["ranking_parts"] = Value::Array(parts);
        println!("{out}");
        return 0;
    }
    println!("{} canonical roles and {} bundle agents in the registry; the vector part is {}.", roles.len(), reg.entries.len(), if emb.is_some() { "on (confidence blends it in; the default threshold was set on words alone)" } else { "off (no embedding model)" });
    println!(
        "role cards for the orchestrator are {} ([routing] cards); example scoring is {} ([routing] examples).",
        if settings.cards { "on" } else { "off" },
        match (&examples, show_example) {
            (Some(_), true) => "on",
            (Some(_), false) => "on (its part is not shown inside an agent seat)",
            (None, _) => "off",
        }
    );
    println!("adopt threshold {:.2} (recommended); the task looks like: {}", threshold, found.trigger);
    if found.status == "no_specialist" {
        println!("no specialist: nothing scores {:.2} or more.", ar::TAU);
        match &found.fallback {
            Some(r) => println!("fallback: dispatch the canonical role `{}`.", r),
            None => println!("fallback: dispatch the canonical role that fits."),
        }
        return 0;
    }
    for (i, c) in found.candidates.iter().enumerate() {
        println!(
            "{}. {}  (runs as {}, {}; locus {})  confidence {:.2}{}  [score {:.2}; lexical {:.2}, vector {}{}, penalty {:.2}]",
            i + 1,
            c.target,
            c.role,
            c.domain,
            c.locus,
            c.confidence,
            if c.named { " adopt (named)" } else if c.adopt { " adopt" } else { "" },
            c.score,
            c.lexical,
            c.vector.map_or("-".into(), |v| format!("{:.2}", v)),
            if show_example { format!(", example {}", c.example.map_or("-".into(), |v| format!("{:.2}", v))) } else { String::new() },
            c.penalty
        );
        println!("   {}", c.summary.chars().take(200).collect::<String>());
        if let Some(card) = cards.get(&c.target) {
            println!("   card: {}", card_line(card));
        }
    }
    0
}

/// The card of every candidate (`specs/041` §14 item 5): a canonical role's from its manifest, a bundle agent's from its verified
/// front matter.
fn cards_of(found: &ra::Routed, roles: &[ra::RoleRow], reg: &ar::Registry, home: &std::path::Path, ws_dir: &std::path::Path) -> std::collections::BTreeMap<String, delphi_engine::role_cards::Card> {
    use delphi_engine::role_cards as rc;
    let mut out = std::collections::BTreeMap::new();
    let bundle: Vec<&ar::RegEntry> = reg.entries.iter().filter(|e| found.candidates.iter().any(|c| c.target == e.target)).collect();
    out.extend(rc::bundle_cards(&WorkspacePaths { home: home.to_path_buf(), dir: ws_dir.to_path_buf() }, &bundle));
    for c in found.candidates.iter().filter(|c| c.kind == "role") {
        if let Some(r) = roles.iter().find(|r| r.id == c.role) {
            out.insert(c.target.clone(), rc::of_role(r));
        }
    }
    out
}

/// One card on one line, as the orchestrator would get it (cut to its byte cap).
fn card_line(card: &delphi_engine::role_cards::Card) -> String {
    let v = card.to_json();
    let list = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let mut s = format!("{} | when: {} | not for: {} | skills: {}", v["purpose"].as_str().unwrap_or(""), v["dispatch_when"].as_str().unwrap_or(""), list("not_for"), list("skills"));
    if let Some(b) = v["bundle"].as_str() {
        s.push_str(&format!(" | bundle {b}"));
    }
    if v["cut"] == true {
        s.push_str(" (cut)");
    }
    s
}

/// `delphi route examples` (`specs/041` §14 item 4): the operator's examples. Only at the operator's terminal and never inside an
/// agent seat, for list as well as add and remove; the text of `add` is read at a prompt, never from an argument. Returns the
/// exit code, what to print and what to print as errors. No example text reaches an error or a log. `local_model` opens the local
/// embedder (the only one an example is ever given to); a test passes one that opens none, as the process caches the model.
/// What to print as an error when a change is in place but the folder could not be synced after it.
fn durability_note(durable: &Result<(), String>) -> String {
    match durable {
        Ok(()) => String::new(),
        Err(e) => format!("delphi route examples: {e}\n"),
    }
}

/// Printed by `delphi route examples add` before it reads the text, word for word (draft erratum 041-A1-E1).
pub(crate) const EXAMPLES_WARNING: &str = "Examples guide agents' routing. Agents can see their effect on rankings and scores, and could confirm a guess about what you wrote. Don't put secrets in an example.";

#[allow(clippy::too_many_arguments)]
pub(crate) fn examples(
    args: &[String],
    seat: bool,
    terminal: bool,
    input: &mut dyn std::io::BufRead,
    prompt: &mut dyn std::io::Write,
    home: &std::path::Path,
    ws_dir: &std::path::Path,
    local_model: &dyn Fn() -> Option<std::sync::Arc<dyn delphi_engine::embed::Embedder>>,
) -> (i32, String, String) {
    use delphi_engine::route_examples as rx;
    let refuse = |m: &str| (2, String::new(), format!("delphi route examples: {m}\n"));
    if seat {
        return refuse("refused; the examples are the operator's, and this process runs inside an agent seat");
    }
    if !terminal {
        return refuse("refused; the examples are the operator's, at a terminal (stdin and stdout must be a terminal)");
    }
    // The forms, parsed before the file is opened: nothing else is accepted, and a refusal never quotes what was typed.
    let mut words: Vec<&str> = Vec::new();
    let mut remove_id: Option<String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--workspace" | "--home" => {
                it.next();
            }
            "--remove" => match it.next() {
                Some(id) if remove_id.is_none() => remove_id = Some(id.clone()),
                _ => return refuse("--remove takes one example id (`delphi route examples` lists them)"),
            },
            w if w.starts_with('-') => return refuse("refused; an option this command does not take was given. Use add <target>, --remove <id>, or nothing to list"),
            w => words.push(w),
        }
    }
    if let Some(id) = remove_id {
        if !words.is_empty() {
            return refuse("refused; --remove takes nothing else");
        }
        // Checked before the file is opened, and never quoted back: a mistyped id could be example text.
        if !rx::is_id(&id) && !rx::is_selector(&id) {
            return refuse("--remove takes an example id (ex_ and ten hex digits) or a row selector `@<position>:<row hash>:<file hash>` (`delphi route examples` lists them)");
        }
        // On the raw file, so a file past its read limits can still be trimmed; every other entry is kept as it was.
        return match rx::operator_remove(ws_dir, &id) {
            Ok(c) => (0, format!("removed {id}; its text and vector are gone from the examples file.\n"), durability_note(&c.durable)),
            Err(e) => refuse(&e),
        };
    }
    let packs = delphi_engine::mcp_packs::Packs::new(WorkspacePaths { home: home.to_path_buf(), dir: ws_dir.to_path_buf() });
    let roles = ra::role_rows(&packs).unwrap_or_default();
    match words.as_slice() {
        [] => {}
        ["add"] => return refuse("add takes a target: `role:<id>`, a role id, or `bundle:<bundle>/<agent>`"),
        ["add", raw] => {
            let reg = ar::registry(&WorkspacePaths { home: home.to_path_buf(), dir: ws_dir.to_path_buf() });
            let target = if raw.contains(':') { raw.to_string() } else { format!("role:{raw}") };
            let known = target.strip_prefix("role:").is_some_and(|r| roles.iter().any(|x| x.id == r)) || reg.entries.iter().any(|e| e.target == target);
            if !known {
                return refuse("the target is neither a canonical role nor an agent of an active bundle");
            }
            if let Err(e) = rx::load(ws_dir) {
                return refuse(&e);
            }
            // The warning and the prompt go to the terminal before the read (erratum 041-A1-E1).
            // If the warning cannot be shown, nothing is read and nothing is saved (red-team read t_0215).
            if write!(prompt, "{EXAMPLES_WARNING}\nType a task the ranking should send to {target}, then Enter (one line; it stays in this workspace and never leaves the machine):\n> ").and_then(|_| prompt.flush()).is_err() {
                return refuse("the warning could not be shown, so no example was read; nothing was added");
            }
            let mut line = String::new();
            if input.read_line(&mut line).is_err() {
                return refuse("could not read the example; nothing was added");
            }
            let text = match rx::clean(&line) {
                Ok(t) => t,
                Err(e) => return refuse(&e),
            };
            // Embedded before the lock is taken. A panic inside the model is caught; its message, which could hold the text, is not printed.
            let emb = local_model();
            // `embed` catches a panic in the model under a silent hook and drops its payload unread.
            let vector = rx::embed(&text, emb.as_deref());
            let embedded = vector.is_some();
            return match rx::update(ws_dir, |set| rx::add_embedded(set, &target, &text, vector)) {
                Ok(rx::Committed { value: (id, dropped), durable }) => (
                    0,
                    format!(
                        "added {id} for {target}{}{}.\n",
                        if embedded {
                            ", embedded by the local model"
                        } else if emb.is_some() {
                            ", ranked by its words (the local model gave no usable vector)"
                        } else {
                            ", ranked by its words (no local embedding model)"
                        },
                        if dropped > 0 { format!("; the oldest {dropped} of its examples were dropped (at most {} per target)", rx::PER_TARGET) } else { String::new() }
                    ),
                    durability_note(&durable),
                ),
                Err(e) => refuse(&e),
            };
        }
        ["add", ..] => return refuse("refused; type the example at the prompt, not as an argument (the shell would record it). Nothing was added"),
        _ => return refuse("unknown subcommand; use add <target>, --remove <id>, or nothing to list"),
    }
    let set = match rx::operator_view(ws_dir) {
        Ok(rx::OperatorView::Full(set)) => set,
        // Past the read limits: listed by id and target only, none dropped, so the operator can remove some. Ranking ignores it.
        Ok(rx::OperatorView::Recovery { rows, reason }) => {
            let mut out = format!("{reason}\nRanking does not use the examples until the file is back within its limits. Its {} entries, by row selector, id and target only; remove one with `delphi route examples --remove <id>` or, for a repeated, unreadable or missing id, `--remove @<position>:<row hash>:<file hash>`:\n", rows.len());
            for row in rows {
                let show = |x: Option<String>| x.map(|v| v.chars().filter(|c| !c.is_control()).take(300).collect::<String>()).unwrap_or_else(|| "(none)".into());
                out.push_str(&format!("  {}  {}  {}\n", row.selector(), show(row.id.clone()), show(row.target.clone())));
            }
            return (0, out, String::new());
        }
        Err(e) => return refuse(&e),
    };
    // List: each example with its target and that target's correction count (§13 item 2), then targets corrected with no example.
    let mut events = Vec::new();
    for base in [ws_dir.join("missions"), ws_dir.join("local/missions")] {
        let Ok(rd) = std::fs::read_dir(&base) else { continue };
        for e in rd.flatten() {
            if let Ok(evs) = delphi_core::log::replay(&e.path()) {
                events.extend(evs.into_iter().filter(|x| x.kind == delphi_engine::host_rpc::ROUTE_EVENT));
            }
        }
    }
    let c = ra::corrections(&events);
    let corrected = |t: &str| c.pairs.iter().filter(|(_, n, _)| n == t).map(|(_, _, k)| *k).sum::<usize>();
    let mut out = String::new();
    if set.examples.is_empty() {
        out.push_str("no examples yet; add one with `delphi route examples add <target>`.\n");
    }
    let mut targets: Vec<&str> = set.examples.iter().map(|e| e.target.as_str()).collect();
    targets.sort();
    targets.dedup();
    for t in &targets {
        out.push_str(&format!("{t}  (corrected to it {} times)\n", corrected(t)));
        for e in set.examples.iter().filter(|e| e.target == *t) {
            out.push_str(&format!("  {}  {}\n", e.id, e.text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>()));
        }
    }
    let mut hint: Vec<(&String, usize)> = Vec::new();
    for (_, n, _) in &c.pairs {
        if !targets.contains(&n.as_str()) && !hint.iter().any(|(t, _)| *t == n) {
            hint.push((n, corrected(n)));
        }
    }
    for (t, k) in hint {
        out.push_str(&format!("{t}  (corrected to it {k} times; no example)\n"));
    }
    (0, out, String::new())
}

/// Measure how `adopt = true` does on a labeled set of `{"task", "expect"}` (`expect` is a canonical role id, or `none` for a task
/// that should adopt nothing) at `threshold`: the way to replace the provisional default with one set on your own tasks.
fn adopt_eval(reg: &ar::Registry, roles: &[ra::RoleRow], path: &str, threshold: f32, emb: Option<&ar::Model>, json: bool) -> i32 {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("delphi route: cannot read {}: {}", path, e);
            return 2;
        }
    };
    let labeled = match ra::parse_labeled(&text) {
        Ok(l) if !l.is_empty() => l,
        Ok(_) => {
            eprintln!("delphi route: {} has no labeled tasks", path);
            return 2;
        }
        Err(e) => {
            eprintln!("delphi route: {} is not a JSON list of {{\"task\", \"expect\"}}: {}", path, e);
            return 2;
        }
    };
    let e = ra::evaluate_adopt(&reg.entries, roles, &labeled, threshold, emb);
    if json {
        println!("{}", serde_json::json!({"n": e.n, "threshold": threshold, "adopted": e.adopted, "correct": e.correct, "precision": e.precision, "recall": e.recall, "wrong": e.wrong.iter().map(|(t, w, g)| serde_json::json!({"task": t, "expect": w, "got": g})).collect::<Vec<_>>()}));
        return 0;
    }
    println!("{} labeled tasks at threshold {:.2}: adopted {}, right {}; precision {:.3}, recall {:.3}", e.n, threshold, e.adopted, e.correct, e.precision, e.recall);
    for (task, want, got) in &e.wrong {
        println!("wrong: \"{}\" wanted {} got {}", task, want, got);
    }
    0
}

fn eval(reg: &ar::Registry, path: &str, emb: Option<&ar::Model>, json: bool) -> i32 {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("delphi route: cannot read {}: {}", path, e);
            return 2;
        }
    };
    let rows: Vec<Value> = match serde_json::from_str(&text) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("delphi route: {} is not a JSON list of {{\"task\", \"target\"}}: {}", path, e);
            return 2;
        }
    };
    let labeled: Vec<Labeled> = rows.iter().filter_map(|r| Some(Labeled { task: r["task"].as_str()?.to_string(), target: r["target"].as_str()?.to_string() })).collect();
    if labeled.len() != rows.len() {
        eprintln!("delphi route: every entry needs a string `task` and `target`");
        return 2;
    }
    let started = std::time::Instant::now();
    let e = ar::eval(reg, &labeled, emb);
    let per = started.elapsed().as_secs_f64() * 1000.0 / labeled.len().max(1) as f64;
    if json {
        println!("{}", serde_json::json!({"n": e.n, "recall_at_1": e.recall1, "recall_at_3": e.recall3, "recall_at_5": e.recall5, "no_specialist": e.no_specialist, "unknown_targets": e.unknown_targets, "ms_per_query": per, "tokens_domain_index": e.tokens_domain_index, "tokens_flat_list": e.tokens_flat_list, "misses": e.misses.iter().map(|(t, w, g)| serde_json::json!({"task": t, "labeled": w, "got": g})).collect::<Vec<_>>()}));
        return 0;
    }
    println!("{} labeled tasks over {} agents (vector part {})", e.n, reg.entries.len(), if emb.is_some() { "on" } else { "off" });
    println!("recall@1 {:.3}   recall@3 {:.3}   recall@5 {:.3}", e.recall1, e.recall3, e.recall5);
    println!("no_specialist {}   latency {:.2} ms/query", e.no_specialist, per);
    println!("orchestrator tokens: domain index ~{}, flat list uncapped ~{}", e.tokens_domain_index, e.tokens_flat_list);
    for t in &e.unknown_targets {
        println!("label names an agent no active bundle has: {}", t);
    }
    for (task, want, got) in &e.misses {
        println!("miss: \"{}\" wanted {} got [{}]", task, want, got.join(", "));
    }
    0
}

/// `delphi route --corrections` (`specs/041` §13 item 2): how often the operator named a role other than the one the ranking chose, read
/// from the `route.decided` records of every mission. Read-only; it prints counts and role names, never a task, and proposes
/// nothing on its own: the operator decides what, if anything, to change.
fn corrections(ws_dir: &std::path::Path, json: bool) -> i32 {
    let mut events = Vec::new();
    for base in [ws_dir.join("missions"), ws_dir.join("local/missions")] {
        let Ok(rd) = std::fs::read_dir(&base) else { continue };
        for e in rd.flatten() {
            if let Ok(evs) = delphi_core::log::replay(&e.path()) {
                events.extend(evs.into_iter().filter(|x| x.kind == delphi_engine::host_rpc::ROUTE_EVENT));
            }
        }
    }
    let c = delphi_engine::route_any::corrections(&events);
    if json {
        let pairs: Vec<Value> = c.pairs.iter().map(|(r, n, k)| serde_json::json!({"ranked": r, "named": n, "count": k})).collect();
        println!("{}", serde_json::json!({"decided": c.decided, "named": c.named, "research_default": c.research, "corrections": pairs}));
        return 0;
    }
    println!("{} routing decisions logged; the operator named a role in {}; research went to the scout by default in {}.", c.decided, c.named, c.research);
    if c.pairs.is_empty() {
        println!("no named role differed from the ranking's choice.");
    }
    for (ranked, named, k) in &c.pairs {
        println!("{k:>4}  the ranking chose {ranked}, the operator named {named}");
    }
    if !c.pairs.is_empty() {
        println!("A pair that recurs suggests the named role's skills do not describe tasks like these. Any change is yours to make (a skill description, a bundle agent's tags, [routing] adopt_threshold); nothing here changes routing.");
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|x| x.to_string()).collect()
    }

    /// `specs/041` §13 item 1: no word of the task is lost and no flag's value becomes one.
    #[test]
    fn the_task_is_every_word_that_is_not_a_flag_or_its_value() {
        assert_eq!(task_of(&v(&["summarize", "this", "file"])), "summarize this file");
        assert_eq!(task_of(&v(&["--home", "/tmp/jobs/x", "--json", "zzqx"])), "zzqx");
        assert_eq!(task_of(&v(&["review", "the", "plan", "--limit", "3", "--workspace", "w"])), "review the plan");
        assert_eq!(task_of(&v(&["--corrections"])), "");
    }

    fn ws() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let ws = crate::home::init(&crate::home::InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![], theme: "greek".into() }).unwrap();
        (t, home, ws.dir)
    }

    fn run_examples(a: &[&str], seat: bool, terminal: bool, typed: &str, home: &std::path::Path, dir: &std::path::Path) -> (i32, String, String) {
        let mut input = std::io::Cursor::new(typed.as_bytes().to_vec());
        let mut prompt = Vec::new();
        let (code, out, err) = examples(&v(a), seat, terminal, &mut input, &mut prompt, home, dir, &|| None);
        // What the terminal shows, in order: the prompt (written before the read), then the result.
        (code, format!("{}{out}", String::from_utf8(prompt).unwrap()), err)
    }

    /// AC-A1-4 (`only_operator_written_examples`), the command half: inside an agent seat or without a terminal every form refuses
    /// before the file is read; a text given as an argument is refused; a text typed at the prompt is added, listed and removed.
    #[test]
    fn ac_a1_4_only_the_operator_at_a_terminal_writes_examples_and_only_at_the_prompt() {
        let (_t, home, dir) = ws();
        let file = delphi_engine::route_examples::path(&dir);
        for a in [&[][..], &["add", "strategist"], &["--remove", "ex_0000000000"]] {
            let (code, _, err) = run_examples(a, true, true, "price the team plan\n", &home, &dir);
            assert_eq!(code, 2, "{a:?}");
            assert!(err.contains("agent seat"), "{err}");
            let (code, _, err) = run_examples(a, false, false, "price the team plan\n", &home, &dir);
            assert_eq!(code, 2, "{a:?}");
            assert!(err.contains("terminal"), "{err}");
        }
        assert!(!file.exists(), "nothing was written by a refused command");
        let (code, _, err) = run_examples(&["add", "strategist", "price", "the", "team", "plan"], false, true, "", &home, &dir);
        assert_eq!(code, 2);
        assert!(err.contains("not as an argument") && !err.contains("team plan"), "{err}");
        assert!(!file.exists());
        for a in [&["add", "strategist", "--text", "the team plan"][..], &["add", "strategist", "--yes"], &["list", "the team plan"]] {
            let (code, _, err) = run_examples(a, false, true, "", &home, &dir);
            assert_eq!(code, 2, "{a:?}");
            assert!(!err.contains("team plan"), "a refusal never quotes what was typed: {err}");
        }
        assert!(!file.exists());
        let (code, _, err) = run_examples(&["add", "bundle:nobody/x"], false, true, "x y\n", &home, &dir);
        assert_eq!(code, 2, "{err}");
        // Typed at the prompt: added, embedded or lexical, kept with operator-only permissions.
        let (code, out, err) = run_examples(&["add", "strategist"], false, true, "what should the team plan cost\n", &home, &dir);
        assert_eq!(code, 0, "{err}");
        // Draft erratum 041-A1-E1: the warning, word for word, before the text is taken.
        assert!(out.starts_with(&format!("{EXAMPLES_WARNING}\n")), "{out}");
        assert_eq!(EXAMPLES_WARNING, "Examples guide agents' routing. Agents can see their effect on rankings and scores, and could confirm a guess about what you wrote. Don't put secrets in an example.");
        assert!(out.contains("added ex_") && out.contains("role:strategist"), "{out}");
        assert!(!out.contains("team plan cost") && err.is_empty(), "the text is not echoed back in the confirmation");
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        let (code, out, _) = run_examples(&[], false, true, "", &home, &dir);
        assert_eq!(code, 0);
        assert!(out.contains("role:strategist  (corrected to it 0 times)") && out.contains("what should the team plan cost"), "{out}");
        let id = out.split_whitespace().find(|w| w.starts_with("ex_")).unwrap().to_string();
        let (code, out, _) = run_examples(&["--remove", &id], false, true, "", &home, &dir);
        assert_eq!(code, 0, "{out}");
        assert!(!std::fs::read_to_string(&file).unwrap().contains("team plan cost"));
        let (code, _, err) = run_examples(&["--remove", &id], false, true, "", &home, &dir);
        assert_eq!(code, 2, "{err}");
        let (code, _, err) = run_examples(&["--remove", "what should the team plan cost"], false, true, "", &home, &dir);
        assert_eq!(code, 2);
        assert!(!err.contains("team plan"), "{err}");
    }

    /// A writer that fails every write or every flush.
    struct Broken(bool);

    impl std::io::Write for Broken {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            if self.0 {
                Err(std::io::Error::other("closed"))
            } else {
                Ok(b.len())
            }
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::Error::other("closed"))
        }
    }

    /// Red-team read t_0215: when the warning cannot be written or flushed, `add` returns a fixed error before it reads stdin,
    /// and saves nothing.
    #[test]
    fn a_warning_that_cannot_be_shown_reads_nothing_and_saves_nothing() {
        let (_t, home, dir) = ws();
        for fails_write in [true, false] {
            let mut input = std::io::Cursor::new(b"what should the team plan cost\n".to_vec());
            let (code, out, err) = examples(&v(&["add", "strategist"]), false, true, &mut input, &mut Broken(fails_write), &home, &dir, &|| None);
            assert_eq!(code, 2, "{out}{err}");
            assert_eq!(err, "delphi route examples: the warning could not be shown, so no example was read; nothing was added\n");
            assert_eq!(input.position(), 0, "stdin was not read");
            assert!(!delphi_engine::route_examples::path(&dir).exists(), "nothing was saved");
        }
    }

    #[test]
    fn corrections_count_a_named_role_that_differs_from_the_ranking_and_print_no_task() {
        let ev = |facts: serde_json::Value| delphi_core::event::EventEnvelope::new("m", delphi_engine::host_rpc::ROUTE_EVENT, facts);
        let events = vec![
            ev(serde_json::json!({"task_chars": 9, "target": "role:strategist", "named": true, "ranked": "role:advocate", "adopt": true, "threshold": 0.55})),
            ev(serde_json::json!({"task_chars": 9, "target": "role:strategist", "named": true, "ranked": "role:advocate", "adopt": true, "threshold": 0.55})),
            ev(serde_json::json!({"task_chars": 9, "target": "role:architect", "named": true, "ranked": "role:architect", "adopt": true, "threshold": 0.55})),
            ev(serde_json::json!({"task_chars": 9, "target": "role:builder", "adopt": true, "threshold": 0.55})),
            ev(serde_json::json!({"task_chars": 9, "target": "role:scout", "research_default": true, "ranked": "role:writer", "adopt": true, "threshold": 0.55})),
        ];
        let c = delphi_engine::route_any::corrections(&events);
        assert_eq!((c.decided, c.named, c.research), (5, 3, 1));
        assert_eq!(c.pairs, vec![("role:advocate".to_string(), "role:strategist".to_string(), 2)]);
    }
}
