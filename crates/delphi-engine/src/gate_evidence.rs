//! What a harness run's gate allowed, and whether the evidence that every executed call passed the gate is complete
//! (`specs/089` §20, amendment 089-A1).
//!
//! The checkout guard (`harness_run`) reads this when a registered project changed during a run: a seat that could not write keeps
//! its answer, a seat whose gate allowed a command keeps it flagged, and a known write outside the seat's worktree, a tool on no
//! list, or incomplete evidence keep the discard of §18 rule 3. Nothing here asks the operator or blocks a call.

use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The carriers' read lists (`specs/089` §20 rule 2): Claude's (and Copilot's permission requests, which arrive under Claude's names),
/// agy's, and Copilot's own stream names (`crate::harness::COPILOT_READ_TOOLS`).
const CLAUDE_READ: [&str; 5] = ["Read", "Grep", "Glob", "LS", "NotebookRead"];
const AGY_READ: [&str; 5] = ["view_file", "read_file", "list_dir", "find_by_name", "grep_search"];

/// Shell or exec calls: Claude's `Bash` (Copilot's shell arrives as `Bash`), agy's `run_command`, Delphi's `shell` and `run_command`.
const COMMANDS: [&str; 4] = ["Bash", "run_command", "shell", "bash"];

/// Native calls that write a destination they name: Claude's, agy's and Copilot's file tools.
const NATIVE_WRITES: [&str; 10] = ["Write", "Edit", "MultiEdit", "NotebookEdit", "write_file", "edit_file", "write_to_file", "replace_file_content", "create", "edit"];

/// What one counted call is (`specs/089` §20 rule 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Command,
    /// A write; `exempt` only when the gate resolved every destination it names into the seat's own worktree, outside every
    /// registered checkout.
    Write { exempt: bool },
    /// A tool name on no list.
    Unknown,
}

/// A native call the gate allowed: `None` for a tool on a carrier's read list, else what it counts as. A write is not exempt here; the
/// caller decides that from the destinations ([`exempt_write`]).
pub fn native_kind(tool: &str) -> Option<Kind> {
    if CLAUDE_READ.contains(&tool) || AGY_READ.contains(&tool) || crate::harness::COPILOT_READ_TOOLS.contains(&tool) {
        None
    } else if COMMANDS.contains(&tool) {
        Some(Kind::Command)
    } else if NATIVE_WRITES.contains(&tool) {
        Some(Kind::Write { exempt: false })
    } else {
        Some(Kind::Unknown)
    }
}

/// A Delphi bridge call that ran: `None` for a tool in the seat reading set, a command for `shell` and `run_command`, else a write
/// whose destinations Delphi's gate did not report here, so it is never exempt.
pub fn bridge_kind(tool: &str, read_only: &[&str]) -> Option<Kind> {
    if read_only.contains(&tool) {
        None
    } else if tool == "shell" || tool == "run_command" {
        Some(Kind::Command)
    } else {
        Some(Kind::Write { exempt: false })
    }
}

/// Is a write exempt: every destination it names resolves (through symlinks, as `harness_run::inside`) inside `worktree`, and none
/// lies in a registered checkout (GOVERNANCE §5.1)? No destination, no worktree, or one destination that does not resolve: not exempt.
pub fn exempt_write(worktree: Option<&Path>, projects: &[PathBuf], destinations: &[&str]) -> bool {
    let Some(w) = worktree else { return false };
    if destinations.is_empty() {
        return false;
    }
    let roots: Vec<PathBuf> = projects.iter().filter_map(|p| std::fs::canonicalize(p).ok()).collect();
    destinations.iter().all(|d| !d.is_empty() && crate::harness_run::inside(w, d).is_some_and(|real| !roots.iter().any(|r| real.starts_with(r))))
}

/// The destinations a native write call names, by the argument keys the carriers use.
pub fn destinations(input: &Value) -> Vec<&str> {
    ["file_path", "path", "Path", "notebook_path", "TargetFile", "AbsolutePath"].iter().filter_map(|k| input[*k].as_str()).collect()
}

/// The counts of one run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Every call Delphi allowed outside the read set.
    pub allowed_mutations: u32,
    pub commands: u32,
    /// Writes not exempt and tools on no list: a known write outside the seat's worktree.
    pub known_writes: u32,
    pub worktree_writes: u32,
}

impl Counts {
    pub fn add(&mut self, kind: Kind) {
        self.allowed_mutations += 1;
        match kind {
            Kind::Command => self.commands += 1,
            Kind::Write { exempt: true } => self.worktree_writes += 1,
            Kind::Write { exempt: false } | Kind::Unknown => self.known_writes += 1,
        }
    }
}

#[derive(Debug, Clone)]
struct Allow {
    id: Option<String>,
    tool: String,
    args: Value,
    used: bool,
}

/// One run's gate evidence: each allow and deny decision, each call the stream reported, and the first gap found.
#[derive(Debug, Default)]
pub struct Evidence {
    allows: Vec<Allow>,
    denies: Vec<(Option<String>, String, Value)>,
    pending: HashMap<String, (String, Value)>,
    problem: Option<String>,
    pub counts: Counts,
}

fn some_id(id: Option<&str>) -> Option<String> {
    id.filter(|i| !i.is_empty()).map(String::from)
}

impl Evidence {
    /// The gate allowed a call (with the carrier's call id when it gives one).
    pub fn allowed(&mut self, id: Option<&str>, tool: &str, args: &Value) {
        self.allows.push(Allow { id: some_id(id), tool: tool.to_string(), args: args.clone(), used: false });
    }

    /// The gate refused a call. It counts nothing.
    pub fn denied(&mut self, id: Option<&str>, tool: &str, args: &Value) {
        self.denies.push((some_id(id), tool.to_string(), args.clone()));
    }

    fn gap(&mut self, why: String) {
        self.problem.get_or_insert(why);
    }

    /// A call the stream reports, before it runs.
    pub fn saw_use(&mut self, id: &str, tool: &str, args: &Value) {
        if self.pending.insert(id.to_string(), (tool.to_string(), args.clone())).is_some() {
            self.gap(format!("the stream reported two calls with the id `{}`", id.chars().take(40).collect::<String>()));
        }
    }

    /// A call's result arrived. A failed result is not an executed call; an executed one must match an allow decision for that same
    /// call: by call id where the decision has one, else by tool name and exact arguments, each decision matching at most once.
    pub fn result(&mut self, id: &str, is_error: bool) {
        let Some((tool, args)) = self.pending.remove(id) else {
            if !is_error {
                self.gap("a result arrived for a call the stream never reported".into());
            }
            return;
        };
        if is_error {
            return;
        }
        let by_id = self.allows.iter().position(|a| !a.used && a.id.as_deref() == Some(id) && !id.is_empty());
        let by_args = || self.allows.iter().position(|a| !a.used && a.id.is_none() && a.tool == tool && a.args == args);
        match by_id.or_else(by_args) {
            Some(i) => self.allows[i].used = true,
            None => {
                let denied = self.denies.iter().any(|(did, dt, da)| (did.is_some() && did.as_deref() == Some(id)) || (did.is_none() && *dt == tool && *da == args));
                let name: String = tool.chars().take(80).collect();
                self.gap(if denied { format!("`{name}` was reported executed after the gate denied it") } else { format!("an executed `{name}` call matches no allow decision") });
            }
        }
    }

    /// The run ended: a call the stream reported with no result is a report that ended before its calls were matched.
    pub fn finish(&mut self) {
        if let Some((tool, _)) = self.pending.values().next().cloned() {
            self.gap(format!("the stream ended before the result of `{}` was reported", tool.chars().take(80).collect::<String>()));
        }
    }

    /// The first gap in the evidence, if any.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }
}

/// What the checkout guard does with a run's answer when a registered checkout changed during it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Kept, with the advisory's `seat` value: `toolless`, `no_writes` or `allowed_commands`.
    Keep(&'static str),
    /// Discarded (§18 rule 3), with why the exemption did not hold.
    Discard(String),
}

/// The facts the verdict reads.
#[derive(Debug, Clone)]
pub struct Facts<'a> {
    /// §18 rule 2: a toolless seat that called no Delphi tool and whose gate allowed nothing.
    pub toolless_clean: bool,
    /// A gate was in force for every tool the carrier could run.
    pub gated: bool,
    /// The `specs/135` §14.7 rule 4 watchdog ran for this run (it stops the run itself when it sees an ungated call).
    pub watchdog_ran: bool,
    pub problem: Option<&'a str>,
    pub counts: Counts,
}

/// `specs/089` §20 rules 1-3.
pub fn verdict(f: &Facts) -> Verdict {
    if let Some(p) = f.problem {
        return Verdict::Discard(format!("the gate evidence is incomplete: {p}"));
    }
    if !f.gated {
        return Verdict::Discard("no gate was in force for the carrier's tools".into());
    }
    if f.toolless_clean && f.counts.allowed_mutations == 0 {
        return Verdict::Keep("toolless");
    }
    if !f.watchdog_ran {
        return Verdict::Discard("the watchdog (specs/135 §14.7 rule 4) did not run for this seat".into());
    }
    if f.counts.known_writes > 0 {
        return Verdict::Discard(format!("the gate allowed {} write(s) outside the seat's worktree or tool(s) on no list", f.counts.known_writes));
    }
    if f.counts.commands > 0 {
        Verdict::Keep("allowed_commands")
    } else {
        Verdict::Keep("no_writes")
    }
}

/// The advisory line a kept answer carries (the Panel record and the `ask_family` answer), for the paths note given.
pub fn advisory(seat: &str, paths: &str) -> String {
    if seat == "allowed_commands" {
        format!("the gate allowed commands during this seat's run and the checkout changed: {paths}; Delphi cannot tell whether those commands made these changes, so this answer may describe a tree the seat changed")
    } else {
        format!("the checkout changed during this seat's run: {paths}; the seat's gate allowed no write outside its own worktree")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn facts(counts: Counts) -> Facts<'static> {
        Facts { toolless_clean: false, gated: true, watchdog_ran: true, problem: None, counts }
    }

    /// AC 089-A1-7 (the counting rule every carrier's path calls): a read on any carrier's list counts nothing, a command and a write
    /// count, and a tool name on no list counts as a mutation.
    #[test]
    fn allowed_mutations_counts_the_same_on_each_carrier() {
        for read in ["Read", "Grep", "Glob", "LS", "NotebookRead", "view_file", "read_file", "list_dir", "find_by_name", "grep_search", "view", "grep", "glob"] {
            assert_eq!(native_kind(read), None, "{read}");
        }
        for cmd in ["Bash", "run_command"] {
            assert_eq!(native_kind(cmd), Some(Kind::Command), "{cmd}");
        }
        for w in ["Write", "Edit", "write_file", "edit_file", "write_to_file", "create", "edit"] {
            assert_eq!(native_kind(w), Some(Kind::Write { exempt: false }), "{w}");
        }
        for unknown in ["search_web", "read_url_content", "brand_new_tool", "mcp__claude_ai_x__y", "StructuredOutput", "apply_patch"] {
            assert_eq!(native_kind(unknown), Some(Kind::Unknown), "{unknown}");
        }
        let reads = crate::tools::SEAT_READING_TOOLS;
        assert_eq!(bridge_kind("kb_search", &reads), None);
        assert_eq!(bridge_kind("run_command", &reads), Some(Kind::Command));
        assert_eq!(bridge_kind("set_timer", &reads), Some(Kind::Write { exempt: false }));
        let mut c = Counts::default();
        for k in [Kind::Command, Kind::Write { exempt: true }, Kind::Write { exempt: false }, Kind::Unknown] {
            c.add(k);
        }
        assert_eq!(c, Counts { allowed_mutations: 4, commands: 1, known_writes: 2, worktree_writes: 1 });
    }

    #[test]
    fn a_mixed_or_unresolved_write_is_not_exempt() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        let (wt, proj) = (root.join("wt"), root.join("proj"));
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::create_dir_all(&proj).unwrap();
        std::os::unix::fs::symlink(&proj, wt.join("out")).unwrap();
        let projects = vec![proj.clone()];
        let inside = wt.join("a.txt").display().to_string();
        assert!(exempt_write(Some(&wt), &projects, &[&inside]));
        assert!(exempt_write(Some(&wt), &projects, &["b.txt"]));
        assert!(!exempt_write(Some(&wt), &projects, &[&inside, &proj.join("x").display().to_string()]), "one destination outside");
        assert!(!exempt_write(Some(&wt), &projects, &["out/x.txt"]), "a symlink out of the worktree into the checkout");
        assert!(!exempt_write(Some(&wt), &projects, &[]), "no destination");
        assert!(!exempt_write(None, &projects, &["b.txt"]), "no worktree");
        // A worktree inside a registered checkout: its writes are in the checkout.
        assert!(!exempt_write(Some(&proj), &projects, &["c.txt"]));
    }

    #[test]
    fn an_executed_call_matches_one_allow_by_id_or_by_name_and_exact_arguments() {
        let mut e = Evidence::default();
        e.allowed(Some("tu1"), "Read", &json!({"file_path": "/a"}));
        e.saw_use("tu1", "Read", &json!({"file_path": "/a"}));
        e.result("tu1", false);
        e.allowed(None, "view_file", &json!({"AbsolutePath": "/b"}));
        e.saw_use("2", "view_file", &json!({"AbsolutePath": "/b"}));
        e.result("2", false);
        e.finish();
        assert_eq!(e.problem(), None);
        // The same decision cannot match a second executed call.
        e.saw_use("3", "view_file", &json!({"AbsolutePath": "/b"}));
        e.result("3", false);
        assert!(e.problem().unwrap().contains("matches no allow decision"), "{:?}", e.problem());
    }

    /// AC 089-A1-5 (the evidence part): equal totals are not a match, a call executed after its denial and a stream that ended before
    /// its report are gaps, and a failed result is not an executed call.
    #[test]
    fn gaps_in_the_evidence_are_found() {
        let mut equal = Evidence::default();
        equal.allowed(None, "view_file", &json!({"AbsolutePath": "/a"}));
        equal.saw_use("1", "view_file", &json!({"AbsolutePath": "/other"}));
        equal.result("1", false);
        assert!(equal.problem().unwrap().contains("matches no allow decision"));
        let mut after_deny = Evidence::default();
        after_deny.denied(None, "write_to_file", &json!({"TargetFile": "/x"}));
        after_deny.saw_use("1", "write_to_file", &json!({"TargetFile": "/x"}));
        after_deny.result("1", false);
        assert!(after_deny.problem().unwrap().contains("after the gate denied it"));
        let mut cut = Evidence::default();
        cut.allowed(None, "view_file", &json!({}));
        cut.saw_use("1", "view_file", &json!({}));
        cut.finish();
        assert!(cut.problem().unwrap().contains("ended before"));
        let mut refused = Evidence::default();
        refused.denied(None, "run_command", &json!({"CommandLine": "ls"}));
        refused.saw_use("1", "run_command", &json!({"CommandLine": "ls"}));
        refused.result("1", true);
        refused.finish();
        assert_eq!(refused.problem(), None, "a refused call that did not run is no gap");
    }

    #[test]
    fn the_verdict_follows_rules_one_to_three() {
        let none = Counts::default();
        assert_eq!(verdict(&Facts { toolless_clean: true, watchdog_ran: false, ..facts(none) }), Verdict::Keep("toolless"));
        assert_eq!(verdict(&facts(none)), Verdict::Keep("no_writes"));
        let mut wt = Counts::default();
        wt.add(Kind::Write { exempt: true });
        assert_eq!(verdict(&facts(wt)), Verdict::Keep("no_writes"), "writes in its own worktree alone");
        let mut cmd = wt;
        cmd.add(Kind::Command);
        assert_eq!(verdict(&facts(cmd)), Verdict::Keep("allowed_commands"));
        let mut out = cmd;
        out.add(Kind::Write { exempt: false });
        assert!(matches!(verdict(&facts(out)), Verdict::Discard(_)), "a known write outside the worktree keeps the discard");
        let mut unknown = Counts::default();
        unknown.add(Kind::Unknown);
        assert!(matches!(verdict(&facts(unknown)), Verdict::Discard(_)));
        assert!(matches!(verdict(&Facts { watchdog_ran: false, ..facts(none) }), Verdict::Discard(w) if w.contains("watchdog")));
        assert!(matches!(verdict(&Facts { gated: false, ..facts(none) }), Verdict::Discard(_)));
        assert!(matches!(verdict(&Facts { problem: Some("x"), toolless_clean: true, ..facts(none) }), Verdict::Discard(w) if w.contains("incomplete")));
        assert!(advisory("allowed_commands", "a.txt").contains("gate allowed commands") && advisory("no_writes", "a.txt").contains("allowed no write outside its own worktree"));
    }
}
