//! A help task's reading budget and span cap (`specs/062` §6.5 items 3, 4 and 6, amendment 062-A1 H2).
//!
//! A host's `request_help` runs as a help task (§6.1). Every result of a reading tool returned to any of its spans counts toward one
//! budget, in tokens estimated from the result's size; at 80 percent the result carries a fixed line, and from 100 percent `exec_tool`
//! refuses every reading tool for the rest of the task. Each span of the task is also capped at the smaller of the span cap and
//! [`HELP_SPAN_CAP`]. The numbers are constants (Q-8); a request may choose its budget within [`BUDGET_MIN`] and [`BUDGET_MAX`]. This
//! only takes reading away: no span gains a tool, and §9 still holds (it bounds one request's size, never how often a host asks).

use serde_json::{json, Value};

/// A help task's reading budget when the request names pointers, and when it names none (Q-6, Q-10).
pub const BUDGET: u64 = 60_000;
pub const BUDGET_NO_POINTERS: u64 = 30_000;
/// The range a request's `reading_budget` may choose from.
pub const BUDGET_MIN: u64 = 10_000;
pub const BUDGET_MAX: u64 = 200_000;
/// The cap of one span of a help task, when the configured span cap is larger.
pub const HELP_SPAN_CAP: u64 = 200_000;
/// The share of the budget at which a reading result carries [`NEARLY_SPENT`].
const WARN_PERCENT: u64 = 80;
/// How many reads a result lists by name.
const MAX_LISTED: usize = 20;

/// The line a reading result carries once 80 percent of the budget is spent.
pub const NEARLY_SPENT: &str = "reading budget nearly spent: answer from what you have";
/// The refusal of every reading tool once the budget is spent (the sentence 041 §5.6 uses for a third request).
pub const SPENT: &str = "answer with what you have; say what you could not read";
/// The `next` of a result whose budget was hit or that went unanswered (§6.5 item 6).
pub const NEXT: &str = "ask again with narrower context_pointers (line ranges) on what was not answered";
/// What a result with no pointers says (Q-10).
pub const NO_POINTERS_NOTE: &str = "no context_pointers were given, so the helper read at half the budget: pointers with line ranges would have helped";

/// The reading budget of a request: its `reading_budget`, or the default for whether it names pointers. A value outside the range,
/// or not a whole number, is refused with a fixed sentence that does not repeat it.
pub fn budget_of(p: &Value, pointers: usize) -> Result<u64, String> {
    match p.get("reading_budget").filter(|v| !v.is_null()) {
        None => Ok(if pointers == 0 { BUDGET_NO_POINTERS } else { BUDGET }),
        Some(v) => v.as_u64().filter(|n| (BUDGET_MIN..=BUDGET_MAX).contains(n)).ok_or_else(|| format!("`reading_budget` is a whole number of tokens from {BUDGET_MIN} to {BUDGET_MAX}")),
    }
}

/// The token cap of one span of a help task.
pub fn span_cap(configured: u64) -> u64 {
    configured.min(HELP_SPAN_CAP)
}

/// Whether a tool's result counts as reading. Every tool a read-only span keeps reads, except handing the question on: a dispatched
/// role's own reads count in its own span, and its answer is not a read.
pub fn counts(tool: &str) -> bool {
    tool != "dispatch_agent" && tool != crate::agent_registry::TOOL
}

/// Tokens as the daemon estimates prompt size (`prompt_budget.rs` counts bytes): four bytes to a token, rounded up.
pub fn est_tokens(text: &str) -> u64 {
    (text.len() as u64).div_ceil(4)
}

/// What one help task has read so far.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    pub budget: u64,
    /// Estimated tokens of every counted result.
    pub tokens: u64,
    /// Counted results returned.
    pub reads: u64,
    /// Reading calls refused because the budget was spent.
    pub refused: u64,
    warned: bool,
    /// A span of the task was stopped at its token cap.
    pub capped: bool,
    /// The first reads, by tool and the path or query asked for.
    pub listed: Vec<String>,
}

impl Reading {
    pub fn new(budget: u64) -> Reading {
        Reading { budget, ..Default::default() }
    }

    /// The budget is spent, or a reading call was refused for it.
    pub fn hit(&self) -> bool {
        self.tokens >= self.budget || self.refused > 0
    }

    /// Before a reading call: the refusal, once the budget is spent.
    pub fn refuse(&mut self) -> Option<&'static str> {
        (self.tokens >= self.budget).then(|| {
            self.refused += 1;
            SPENT
        })
    }

    /// After a reading call: count its result, and give the line to add to it the first time the total reaches 80 percent.
    pub fn charge(&mut self, tool: &str, args: &Value, content: &str) -> Option<&'static str> {
        self.tokens += est_tokens(content);
        self.reads += 1;
        if self.listed.len() < MAX_LISTED {
            let what = ["path", "uri", "query", "q", "spec", "id"].iter().find_map(|k| args[*k].as_str()).unwrap_or("");
            let what: String = what.chars().filter(|c| !c.is_control()).take(120).collect();
            self.listed.push(if what.is_empty() { tool.to_string() } else { format!("{tool} {what}") });
        }
        (!self.warned && self.tokens * 100 >= self.budget * WARN_PERCENT).then(|| {
            self.warned = true;
            NEARLY_SPENT
        })
    }

    /// The tool part of a result's `read` block; the excerpt counts are the brief's.
    pub fn json(&self) -> Value {
        json!({"tool_reads": self.reads, "tokens_read": self.tokens, "budget": self.budget, "budget_hit": self.hit()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_budget_defaults_by_pointers_and_a_chosen_one_must_be_in_range() {
        assert_eq!(budget_of(&json!({}), 2), Ok(BUDGET));
        assert_eq!(budget_of(&json!({"reading_budget": null}), 0), Ok(BUDGET_NO_POINTERS));
        assert_eq!(budget_of(&json!({"reading_budget": 10_000}), 0), Ok(10_000));
        assert_eq!(budget_of(&json!({"reading_budget": 200_000}), 1), Ok(200_000));
        for bad in [json!(9_999), json!(200_001), json!(-5), json!(5e4), json!("60000"), json!(0)] {
            let e = budget_of(&json!({"reading_budget": bad}), 1).unwrap_err();
            assert_eq!(e, "`reading_budget` is a whole number of tokens from 10000 to 200000", "{bad}");
        }
        assert_eq!((span_cap(500_000), span_cap(150_000)), (200_000, 150_000));
    }

    #[test]
    fn reading_warns_once_at_eighty_percent_and_refuses_from_a_hundred() {
        let mut r = Reading::new(1_000);
        let page = "x".repeat(1_600); // 400 tokens
        assert_eq!((r.refuse(), r.charge("read_file", &json!({"path": "a.rs"}), &page)), (None, None));
        assert_eq!(r.charge("search_project", &json!({"query": "retry"}), &page), Some(NEARLY_SPENT), "800 of 1000");
        assert!(!r.hit());
        assert_eq!(r.charge("read_file", &json!({"path": "b.rs"}), &page), None, "said once");
        assert!(r.hit() && r.tokens == 1_200 && r.reads == 3);
        assert_eq!((r.refuse(), r.refuse()), (Some(SPENT), Some(SPENT)));
        assert_eq!(r.refused, 2);
        assert_eq!(r.listed, ["read_file a.rs", "search_project retry", "read_file b.rs"]);
        assert_eq!(r.json(), json!({"tool_reads": 3, "tokens_read": 1200, "budget": 1000, "budget_hit": true}));
        assert!(counts("read_file") && counts("kb_retrieve") && !counts("dispatch_agent"));
    }
}
