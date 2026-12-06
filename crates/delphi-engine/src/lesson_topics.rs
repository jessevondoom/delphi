//! Lessons looked up by topic (spec 106 §14.4, amendment 106-A1 J3).
//!
//! A lesson (a `### ` block of a role's `lessons.md`, `specs/004`) may carry a `- **Topics:** <word>, <word>` line after its `D:` line.
//! The compact pack leaves such a lesson out and ends its lessons block with one line naming each topic and how many lessons it has;
//! `query_memory` with the role, the `lessons` facet and a topic as the query returns that topic's lessons first and whole. The full
//! pack carries every lesson. Nothing here changes the file's format, caps or ratification: a topic lesson is a rule like any other
//! and counts toward the Rule of 25 and the 6 KB cap (`checks::cap_errors`).

/// Longest topic word.
pub const MAX_TOPIC: usize = 32;

/// The prefix of a lesson's topic line.
pub const TOPICS_LINE: &str = "- **Topics:**";

/// The prefix of a lesson's command line (spec 106 §15.2 item 2): `- **Commands:** git commit, gh pr create`, after its `Topics:` line.
pub const COMMANDS_LINE: &str = "- **Commands:**";

/// The command triggers of one lesson block, in the order written, without repeats; an entry that is not a valid trigger is left out
/// here ([`command_line_errors`] names it).
pub fn commands_of(block: &str) -> Vec<crate::skill_index::CommandTrigger> {
    let mut out: Vec<crate::skill_index::CommandTrigger> = Vec::new();
    for l in block.lines() {
        let Some(rest) = l.trim_start().strip_prefix(COMMANDS_LINE) else { continue };
        for e in rest.split(',') {
            if let Ok(c) = crate::skill_index::parse_command(e.trim(), false) {
                if !out.contains(&c) {
                    out.push(c);
                }
            }
        }
    }
    out
}

/// Every fault of the `Commands:` lines of a lessons file, named (spec 106 §15.2 item 2): the word rule and the program list of a
/// skill's trigger, and no section. Run with the Rule of 25 caps (`checks::cap_errors`), so `delphi check rules` and the lint refuse it.
pub fn command_line_errors(text: &str) -> Vec<String> {
    let mut errs = Vec::new();
    for l in text.lines() {
        let Some(rest) = l.trim_start().strip_prefix(COMMANDS_LINE) else { continue };
        let entries: Vec<&str> = rest.split(',').map(str::trim).collect();
        if entries.iter().all(|e| e.is_empty()) || entries.len() > crate::skill_index::MAX_COMMANDS {
            errs.push(format!("a lesson's Commands line lists 1 to {} commands", crate::skill_index::MAX_COMMANDS));
            continue;
        }
        for e in entries {
            if let Err(m) = crate::skill_index::parse_command(e, false) {
                errs.push(format!("lesson Commands: {m}"));
            }
        }
    }
    errs
}

/// Whether `w` is a topic word: lower-case ASCII letters, digits and hyphens, at most [`MAX_TOPIC`] characters.
pub fn is_topic(w: &str) -> bool {
    !w.is_empty() && w.len() <= MAX_TOPIC && w.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The topics of one lesson block, in the order written, without repeats. A word that is not a topic word is ignored.
pub fn topics_of(block: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in block.lines() {
        let Some(rest) = l.trim_start().strip_prefix(TOPICS_LINE) else { continue };
        for w in rest.split(',') {
            let w = w.trim().to_lowercase();
            if is_topic(&w) && !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}

/// A piece of a lessons text: a line outside any rule, or a whole rule (its `### ` heading and every line up to the next heading),
/// cut the way `checks::cap_errors` counts rules.
enum Part {
    Line(String),
    Rule(String),
}

fn parts(text: &str) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        if line.starts_with("### ") {
            out.push(Part::Rule(format!("{line}\n")));
            open = true;
        } else if line.starts_with('#') {
            open = false;
            out.push(Part::Line(line.to_string()));
        } else if open {
            if let Some(Part::Rule(r)) = out.last_mut() {
                r.push_str(line);
                r.push('\n');
            }
        } else {
            out.push(Part::Line(line.to_string()));
        }
    }
    out
}

/// Every whole rule of a lessons text (its `### ` heading and the lines up to the next heading), in order.
pub fn rules(text: &str) -> Vec<String> {
    parts(text).into_iter().filter_map(|p| if let Part::Rule(r) = p { Some(r) } else { None }).collect()
}

/// The lessons block of a compact pack: `lessons` without the lessons that carry topics, ending with one line that names each topic
/// (in the order first met) with its count and says how to fetch them. Unchanged when no lesson carries a topic.
pub fn compact(lessons: &str, role: &str) -> String {
    let mut kept = String::new();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for p in parts(lessons) {
        match p {
            Part::Line(l) => {
                kept.push_str(&l);
                kept.push('\n');
            }
            Part::Rule(r) => {
                let topics = topics_of(&r);
                if topics.is_empty() {
                    kept.push_str(&r);
                }
                for t in topics {
                    match counts.iter_mut().find(|(n, _)| *n == t) {
                        Some((_, c)) => *c += 1,
                        None => counts.push((t, 1)),
                    }
                }
            }
        }
    }
    if counts.is_empty() {
        return lessons.to_string();
    }
    while kept.contains("\n\n\n") {
        kept = kept.replace("\n\n\n", "\n\n");
    }
    let named = counts.iter().map(|(t, n)| format!("{t} ({n})")).collect::<Vec<_>>().join(", ");
    let line = format!("More lessons by topic: {named}: query_memory with role {role}, facet lessons and the topic as the query.");
    let kept = kept.trim();
    if kept.is_empty() {
        line
    } else {
        format!("{kept}\n\n{line}")
    }
}

/// Every lesson of `lessons` (a snapshot's lessons text, scopes under `## <scope> lessons` headings) whose topics include `topic`,
/// whole, grouped by the scope heading it sits under, in the order met. The heading is `""` for a lesson under none.
pub fn lookup(lessons: &str, topic: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut scope = String::new();
    for p in parts(lessons) {
        match p {
            Part::Line(l) => {
                if let Some(h) = l.strip_prefix("## ") {
                    scope = h.trim().to_string();
                }
            }
            Part::Rule(r) if topics_of(&r).iter().any(|t| t == topic) => match out.last_mut() {
                Some((s, text)) if *s == scope => {
                    text.push('\n');
                    text.push_str(r.trim_end());
                    text.push('\n');
                }
                _ => out.push((scope.clone(), format!("{}\n", r.trim_end()))),
            },
            Part::Rule(_) => {}
        }
    }
    out
}

/// A `query_memory` answer (`out`, its JSON) with `topical` (the role's lessons of the queried topic) put before its results, whole
/// and never cut by `limit`; the ranked results fill what `limit` leaves. Unchanged when `topical` is empty.
pub fn with_topic_lessons(out: String, topical: Vec<serde_json::Value>, limit: usize) -> String {
    if topical.is_empty() {
        return out;
    }
    let Ok(serde_json::Value::Object(mut o)) = serde_json::from_str::<serde_json::Value>(&out) else { return out };
    let topic = topical[0]["topic"].clone();
    let ranked = o.get("results").and_then(|r| r.as_array()).cloned().unwrap_or_default();
    let keep = limit.saturating_sub(topical.len());
    let mut results = topical;
    results.extend(ranked.into_iter().take(keep));
    o.insert("topic".into(), topic);
    o.insert("results".into(), serde_json::Value::Array(results));
    serde_json::Value::Object(o).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topic_lessons_come_first_and_are_never_cut_by_the_limit() {
        let out = serde_json::json!({"facet": "lessons", "results": [{"path": "a"}, {"path": "b"}, {"path": "c"}]}).to_string();
        assert_eq!(with_topic_lessons(out.clone(), vec![], 2), out, "no topic lessons: unchanged");
        let t = vec![serde_json::json!({"topic": "merge", "path": "memory/agents/builder/lessons.md", "text": "### x\n"})];
        let v: serde_json::Value = serde_json::from_str(&with_topic_lessons(out.clone(), t.clone(), 2)).unwrap();
        let paths: Vec<&str> = v["results"].as_array().unwrap().iter().map(|r| r["path"].as_str().unwrap()).collect();
        assert_eq!(paths, ["memory/agents/builder/lessons.md", "a"]);
        assert_eq!(v["topic"], "merge");
        let v: serde_json::Value = serde_json::from_str(&with_topic_lessons(out, t, 1)).unwrap();
        assert_eq!(v["results"].as_array().unwrap().len(), 1);
    }

    const LESSONS: &str = "## operator lessons\n### [L-1] Plain\n- **T:** t1\n- **D:** d1\n\n### [L-2] Merge one\n- **T:** t2\n- **D:** d2\n- **Topics:** merge, ci\n- **F:** f2\n\n## workspace lessons\n# Builder lessons\n> scope\n\n### [L-3] Merge two\n- **T:** t3\n- **D:** d3\n- **Topics:** Merge\n- **F:** f3\n### [L-4] Tracker\n- **T:** t4\n- **D:** d4\n- **Topics:** tracker, not a word, merge\n";

    #[test]
    fn topics_are_lower_case_words_in_order_without_repeats() {
        assert_eq!(topics_of("- **D:** d\n- **Topics:** Merge, ci, merge, two words, ,x_y, pr-flow\n"), ["merge", "ci", "pr-flow"]);
        assert!(topics_of("- **D:** d\n- **F:** f\n").is_empty());
        assert!(is_topic("merge") && is_topic("ci-cd") && !is_topic("") && !is_topic("a b") && !is_topic("Merge") && !is_topic(&"x".repeat(MAX_TOPIC + 1)));
    }

    #[test]
    fn the_compact_block_drops_topic_lessons_and_counts_each_topic() {
        let c = compact(LESSONS, "builder");
        assert!(c.contains("### [L-1] Plain\n- **T:** t1\n- **D:** d1"), "{c}");
        for gone in ["[L-2]", "[L-3]", "[L-4]", "**Topics:**", "d2", "d3", "d4"] {
            assert!(!c.contains(gone), "{gone} in {c}");
        }
        assert!(c.ends_with("\n\nMore lessons by topic: merge (3), ci (1), tracker (1): query_memory with role builder, facet lessons and the topic as the query."), "{c}");
        assert!(!c.contains("\n\n\n"), "{c}");
        assert_eq!(compact("### [L-1] a\n- **T:** t\n- **D:** d\n", "builder"), "### [L-1] a\n- **T:** t\n- **D:** d\n", "no topic lesson: unchanged");
        assert_eq!(compact("### [L-2] a\n- **D:** d\n- **Topics:** ci\n", "architect"), "More lessons by topic: ci (1): query_memory with role architect, facet lessons and the topic as the query.");
    }

    #[test]
    fn a_lookup_returns_a_topics_lessons_whole_by_scope() {
        let hits = lookup(LESSONS, "merge");
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert_eq!(hits[0].0, "operator lessons");
        assert_eq!(hits[0].1, "### [L-2] Merge one\n- **T:** t2\n- **D:** d2\n- **Topics:** merge, ci\n- **F:** f2\n", "whole, falsification line included");
        assert_eq!(hits[1].0, "workspace lessons");
        assert!(hits[1].1.starts_with("### [L-3] Merge two\n") && hits[1].1.contains("\n### [L-4] Tracker\n") && hits[1].1.contains("- **F:** f3"), "{:?}", hits[1]);
        assert_eq!(lookup(LESSONS, "tracker").len(), 1);
        assert!(lookup(LESSONS, "deploy").is_empty() && lookup(LESSONS, "plain").is_empty());
    }
}
