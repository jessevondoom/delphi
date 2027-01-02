//! The command table (ARCH-5): every capability is a plain command that reads files, writes files and exits. Every command ends with a
//! `verdict: <word>: <detail>` line, the word one of `ok`, `noted`, `failed`, `error`, and a `next:` line naming the one command to run
//! next (C3); `--json` gives the same as one object (`verdict`, `detail`, `next`, `exit`).

use crate::library::{self, Library};
use crate::roles::{self, Release};
use crate::{answer, check, frontmatter};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{atomic::AtomicBool, Arc};

/// Global options and the command's own words.
#[derive(Debug, Clone, Default)]
pub struct Ctx {
    pub json: bool,
    pub help: bool,
    /// `setup --yes`, `setup --check`, `setup --undo`.
    pub yes: bool,
    pub check: bool,
    pub undo: bool,
    /// `update --back`.
    pub back: bool,
    /// `--version` in place of a command.
    pub version: bool,
    pub home: Option<PathBuf>,
    pub library: Option<PathBuf>,
    pub release: Option<PathBuf>,
    pub repo: Option<PathBuf>,
    /// `setup --origin <owner/repo>` (HOST-12, HOST-19).
    pub origin: Option<String>,
    pub project: Option<String>,
    /// Each `--project` as given: `import` takes several (LIB-9).
    pub projects: Vec<String>,
    pub section: Option<String>,
    /// `role <id> --added`: what the other levels add for the role, without its pack (LAYER-3).
    pub added: bool,
    /// `role show <id> --core`: the core pack alone, never a layer section. Worker files and the ROLE-3 drift check read this form.
    pub core: bool,
    pub answer: bool,
    /// `--hook <event>`: the command reads the host's hook input on stdin and answers in the host's form.
    pub hook: Option<String>,
    pub host: Option<String>,
    pub address: Option<String>,
    pub dry_run: bool,
    /// `skill effect <row> --run`: make the six paid host calls. Without it the command is a dry run.
    pub execute: bool,
    pub http_status: Option<u16>,
    pub stdin: String,
    /// `--for <task>`: what a `spec show` read is for (GOV-10); shown, never logged.
    pub for_task: Option<String>,
    pub ceiling: Option<usize>,
    pub probe: bool,
    pub at: Option<f64>,
    pub to: Option<String>,
    pub subject: Option<String>,
    pub body_file: Option<String>,
    pub since: Option<u64>,
    /// `message wait --timeout <seconds>` and `--interval <ms>` (MSG-14).
    pub timeout: Option<u64>,
    /// `--timeout` as it was typed: `test` counts in minutes (CHK-19).
    pub timeout_as_given: Option<String>,
    pub interval: Option<u64>,
    pub mark_read: bool,
    pub all: bool,
    pub message: Option<String>,
    pub session: Option<String>,
    pub from: Option<String>,
    /// Every `--from`, for the one command that takes several.
    pub from_all: Vec<String>,
    pub not_ours: bool,
    pub cue: Option<String>,
    pub role: Option<String>,
    pub task_file: Option<PathBuf>,
    pub paths: Vec<String>,
    pub rules: Vec<String>,
    pub family: Option<String>,
    /// `ask --final`: make the cross-family read a final check and file its answer as a reply (READ-1, READ-6).
    pub is_final: bool,
    pub name: Option<String>,
    pub separate: bool,
    pub minimal: bool,
    pub everywhere: bool,
    pub replaces: Option<String>,
    pub question: Option<String>,
    pub conclusion: Option<String>,
    pub status: Option<String>,
    pub evidence: Vec<String>,
    pub corroborates: Vec<String>,
    pub ruled_out: Vec<String>,
    pub title: Option<String>,
    pub also_called: Option<String>,
    pub decided: Option<String>,
    pub valid_until: Option<String>,
    /// `decision save --do`, and the options of `open` (LIB-23, LIB-24).
    pub parts: Vec<String>,
    pub standing: bool,
    pub waiting: bool,
    pub owed: bool,
    pub closed: bool,
    pub asked: Option<String>,
    pub told: Option<String>,
    pub proof: Vec<String>,
    pub gone: Vec<String>,
    pub stays: Vec<String>,
    pub finished: bool,
    /// `check --strict` (CHK-24).
    pub strict: bool,
    /// `check --draft <file> [--request <file>]` (ARCH-5).
    pub draft: Option<PathBuf>,
    pub request: Option<PathBuf>,
    /// `check change`: the local branch that stands for `main`.
    pub base: Option<String>,
    /// `check change --staged`: what git is about to commit (CHK-21).
    pub staged: bool,
    /// `check reply`: the work that was read, and the claims the reader was given.
    pub of: Option<PathBuf>,
    pub claims: Option<PathBuf>,
    /// `library read`: the word at the end of the part read last, the part to start at, or what changed since (LIB-25).
    pub next_word: Option<String>,
    pub part: Option<usize>,
    pub changed: bool,
    /// `library map`: what is cited and not read in full (LIB-26).
    pub unread: bool,
    /// `capture`: what the source goes back to, by the caller's word (CAP-12).
    pub original: Option<String>,
    /// `capture`: only a summary of the source is held, or its full text now is (CAP-1).
    pub summary_only: bool,
    pub full_text: bool,
    pub new: bool,
    pub as_id: Option<String>,
    /// `library relied-on`: the sites on offer, and the operator's answer on one (CHK-26).
    pub offered: bool,
    pub rely: Option<String>,
    pub refuse: Option<String>,
    pub organisation: Option<String>,
    pub fingerprint: Option<String>,
    /// The options of `spec review` (REV-1, REV-5, REV-6). `wait` is in minutes.
    pub notes: Option<String>,
    pub brand: Option<String>,
    pub out: Option<String>,
    /// `spec review`: the items as plain text, and no page.
    pub text: bool,
    /// `open add --ask`, `open answer --hash --pick` and `open close --given` (REV-7).
    pub ask: Option<String>,
    pub hash: Option<String>,
    pub pick: Option<usize>,
    pub given: Option<u64>,
    pub open: bool,
    pub dashboard: bool,
    pub answers: Option<String>,
    pub wait: Option<f64>,
    /// Set by the MCP server when the host gives a call up. Only `ask` runs long enough to look at it.
    pub stop: Arc<AtomicBool>,
    pub args: Vec<String>,
}

/// What a command produced.
#[derive(Debug, Clone, Default)]
pub struct Outcome {
    pub code: i32,
    pub text: String,
    pub verdict: String,
    pub next: String,
    pub data: Value,
    /// The fixed verdict word (C3) when it is not the one the exit code gives (`ok`, `failed`, `error`): `noted`.
    pub word: Option<&'static str>,
    /// The text is exact bytes (a pack, a skill): the verdict and next lines go to stderr so stdout stays those bytes (ROLE-2).
    pub exact: bool,
}

pub(crate) fn fail(code: i32, verdict: impl Into<String>, next: impl Into<String>) -> Outcome {
    Outcome { code, verdict: verdict.into(), next: next.into(), data: Value::Null, ..Default::default() }
}

pub struct Command {
    pub name: &'static str,
    pub usage: &'static str,
    pub summary: &'static str,
    pub run: fn(&Ctx) -> Outcome,
}

/// The command table.
pub const COMMANDS: &[Command] = &[
    Command {
        name: "setup",
        usage: "setup [--library <folder>] [--host <name>] [--origin <owner/repo>] [--yes] | setup --check | setup --undo [--yes]",
        summary: "install Delphi and add it to Claude Code, Copilot CLI and Antigravity; check that; or take it out again",
        run: crate::setup::command,
    },
    Command {
        name: "update",
        usage: "update [<folder>] [--repo <owner/repo>] [--yes] | update --back [--yes]",
        summary: "update to the latest release from GitHub (origin repo of this install, or --repo), or from an optional local release folder, or go back",
        run: crate::update::command,
    },
    Command { name: "role", usage: "role list | role show <id> [--core] | role <id> [--added] | role <bundle>:<specialist>", summary: "list the served roles, or print a role's pack with what your organisation, your team and you add to it", run: role },
    Command { name: "settings", usage: "settings show [<skill or role>]", summary: "what applies here: the project, its organisation, every setting, what other levels add, and what is not used and why", run: crate::settings::run },
    Command {
        name: "share",
        usage: "share start <folder> --name <team> [--project <name>] | share pull [--all | <git-repository> <team-id> (<roster-file> | --fingerprint <hex>)] | share publish [--all | --team <id>] [--remove <project>] [--project <name>] | share verify",
        summary: "start, join or update a signed team git repository, publish by hand, or verify it",
        run: crate::share::command,
    },
    Command {
        name: "bundle",
        usage: "bundle start <folder> --name \"<name>\" | bundle take <folder> [<id or path>...] | bundle make <folder> | bundle add <file|folder> [--all] | bundle remove <name> | bundle tool list|approve|run|revoke",
        summary: "put what an organisation knows and how it works into one file; install, update or remove such a file someone gave you; list, approve, run or revoke optional org-bundle tools",
        run: crate::bundle::command,
    },
    Command {
        name: "package",
        usage: "package take <folder> [<id or path>...] [--name \"<title>\"] | package make <folder>",
        summary: "put findings you choose into two files: a summary anyone can open, and one for another Delphi library (added there with `bundle add`)",
        run: crate::package::command,
    },
    Command {
        name: "skill",
        usage: "skill find [--role <role>] [--task-file <file>] [--path <path> ...] [<words>...] | skill list [--role <role>] | skill show <name> [--section <heading>] | skill <name> | skill table | skill effect <row> [--run]",
        summary: "find the skills that fit a task by plain word match, list or print them, check the trigger table, or plan/run a six-call effect pilot",
        run: skill,
    },
    Command { name: "check", usage: "check <page-or-file> [--answer | --finished] [--strict] [--repo <dir>] | check --draft <file> [--request <file>] | check council <folder> | check reply <reply> --of <file> [--claims <list>] | check sources <file> | check change [--base <branch> | --staged [--message <file>] | --hook]", summary: "the deterministic checks: citations, quotes, numbers, page rules, draft demands (no network; to check a file named `quote`, pass `./quote`)", run: check_cmd },
    Command {
        name: "lookup",
        usage: "lookup <file>",
        summary: "ask arXiv, PubMed and Crossref whether the papers a file names by id were corrected, withdrawn or replaced; it uses the network and sends ids only",
        run: crate::lookup::run,
    },
    Command {
        name: "quote",
        usage: "quote <url> \"<words>\"",
        summary: "capture a web address and check whether exact words occur in it; it uses the network",
        run: crate::check_quote::run,
    },
    Command { name: "test", usage: "test [--timeout <minutes>] [--repo <dir>]", summary: "run the one test command the project names in `spec/change.toml`, on the files as they stand", run: crate::run_tests::run },
    Command { name: "library", usage: "library search <words>... [--project <name>] | library read <source or file> [--next <word> | --part <n> | --changed] | library map <words, source or work> [--all] | library map --unread [--all] | library made [<path>... --as <research|planning|work-output> [--for \"<what>\"] [--from <pointer>]... | <path>... --not-ours] | library relied-on [--offered | --rely <site> (--as <own-documents|news|papers|first-look> | --for \"<words>\") | --refuse <site>] | library health [--project <name>]", summary: "plain text search over the library files, the whole text of a saved source or a document of the project in parts that record how far it was read, a map of what rests on which source, the list of files made with Delphi and what they rest on, the list of who you rely on and for what, or a code-only health report", run: library_cmd },
    Command { name: "project", usage: "project start [--name <name>] [--separate] [--organisation <bundle|none>] [--minimal] [--new | --as <id>] | project index", summary: "start a project in a folder, or join an existing one, and make its operator dashboard (unless --minimal); update its project file, or rewrite its index note", run: project_cmd },
    Command {
        name: "decision",
        usage: "decision save '<words>' [--everywhere] [--replaces <id>] [--decided <date>] [--standing | --do '<part>' ...] [--gone '<old words>'] [--also-called '<names>'] | decision list [<part>]",
        summary: "save the operator's exact decision words or list decisions in force and ruled-out findings",
        run: crate::decisions::run,
    },
    Command {
        name: "open",
        usage: "open add '<request>' [--waiting] [--asked <date>] [--from <pointer>] [--gone '<old words>'] | open add --ask <file> | open state <id> '<where it stands>' [--waiting | --owed] | open answer <id> --hash <as shown> [--pick <n>] ['<words>'] | open close <id> (--told '<result>' [--given <n>] [--proof '<pointer>' ...] | --standing) [--gone '<old words>'] [--stays '<path>[#L<line>]: <why>' ...] | open next '<step and why>' | open list [--closed]",
        summary: "the project's open list: what is owed to the operator, what waits on them, questions with their answers, the next step, and which decisions were acted on",
        run: crate::open::run,
    },
    Command {
        name: "finding",
        usage: "finding save --question <text> --conclusion <text> --status confirmed|likely|ruled_out|open --evidence <pointer> [--evidence <pointer> ...] [--corroborates <pointer> ...] [--ruled-out '<hypothesis>: <pointer>' ...] [--rule <id> ...] [--path <path> ...] [--title <text>] [--valid-until <date>] [--also-called '<names>'] [-]",
        summary: "save a checked finding to the current project's section without overwriting",
        run: crate::findings::run,
    },
    Command {
        name: "recall",
        usage: "recall record --from <pointer> --cue <line> [--path <path> ...] [--role <role>] [--everywhere] | recall check | recall brief --role <role> --task-file <file> [--path <path> ...]",
        summary: "record, check or deterministically select bounded local pointer lessons",
        run: crate::recall::run,
    },
    Command { name: "cache", usage: "cache rebuild", summary: "recreate the derived cache from the library files", run: cache_cmd },
    Command {
        name: "capture",
        usage: "capture <file> [--address <url>] [--http-status <n>] [--original <url>] [--summary-only | --full-text] | capture <url> [--original <url>] [--summary-only | --full-text]",
        summary: "capture a source's text under its hash and write its record: a page your host saved, first; `capture <url>` fetches it, as the fallback",
        run: capture_cmd,
    },
    Command { name: "import", usage: "import <old-delphi-dir> [--project <old name or id>=<project id or unfiled>] [--dry-run]", summary: "copy old memory notes, research records, findings, sources and pages into the file library once", run: import_cmd },
    Command {
        name: "status",
        usage: "status [--repo <dir>] | status --hook session-start|session-start-more --host <claude-code|copilot|antigravity>",
        summary: "where a folder stands, and the session-start hook",
        run: status_cmd,
    },
    Command {
        name: "summary",
        usage: "summary show | summary headline \"<text>\" [--from <id>] | summary slice (--wip|--planned) --work \"<name>\" [--size XS|S|M|L|XL --host <host> --status \"<update>\" | --remove] | summary digest \"<text>\" [--kind <kind>] [--major] | summary checkpoint --headline \"<text>\" --body-file <path|-> [--major] [--host <host>] | summary prune [--advance-epoch] | summary site-check [--path <docs/index.html>] [--write]",
        summary: "checkpoint summaries, live Status board (headline, WIP/planned tables, since-last-prompt digest), and site count drift check",
        run: crate::summary::command,
    },
    Command {
        name: "plan",
        usage: "plan show | plan propose --id <id> --title \"<t>\" [--size XS|S|M|L|XL] [--host <h>] [--depends a,b] [--verify \"<cmd>\"] | plan status --id <id> --state planned|wip|done|blocked [--note \"<n>\"] | plan approve --id <id> --decision approved|hold|pivot|pending [--note \"<n>\"]",
        summary: "ordered build plan slices (plan.toml) with operator approval gating, dependency tracking, and status.md sync",
        run: crate::build_plan::command,
    },
    Command {
        name: "overview",
        usage: "overview [--mark-seen] [--text]",
        summary: "library-root operator overview (<library>/index.html) and Python-free --text fallback across projects and joined teams",
        run: crate::overview::command,
    },
    Command {
        name: "audit-report",
        usage: "audit-report [--project <id>] [--out <path>] [--ares-receipt <path>]",
        summary: "opt-in deterministic Markdown and JSON summary of local compliance receipts with SHA-256 fingerprint",
        run: crate::audit_report::command,
    },
    Command {
        name: "ext",
        usage: "ext list [--project <id>] | ext stage --file <pointers.json> [--project <id>] | ext verify [--id <id>]",
        summary: "inspect and inertly stage git-pinned org-bundle extension pointers (zero auto-execution)",
        run: crate::ext::command,
    },
    Command {
        name: "handoff",
        usage: "handoff make --demo <path> --spec <file> --review <html-file> --out <dir> [--plan <toml>] [--audit-report <json>]",
        summary: "package demo, spec, spec-review HTML, and optional plan/audit report with a SHA-256 HANDOFF-MANIFEST.json",
        run: crate::handoff::command,
    },
    Command { name: "mcp", usage: "mcp", summary: "the stdio MCP server: check, capture, library_search, ask", run: mcp_cmd },
    Command { name: "quota", usage: "quota [--probe] [--host <name>] [--at <percent>]", summary: "read each host's own usage meter; Claude Code's needs one small model call, made only with --probe", run: quota_cmd },
    Command { name: "ask", usage: "ask --family <other> [--final] <work>", summary: "run one bounded cross-family read as a child job and file its findings and receipt; with --final, check its answer and file it as a reply", run: ask_cmd },
    Command { name: "message", usage: "message sessions|send|reply|inbox|wait|show|tombstone|hook [options]", summary: "project-local messages between the sessions open on one project", run: crate::messaging::run },
    Command { name: "spec", usage: "spec review <document> --notes <file> [--from <commit|file>] [--to <commit>] [--out <file>] [--brand <folder>] [--name <review>] [--open] | spec review <document> --notes <file> --text | spec review --dashboard [--open] | spec review --answers <file> | spec review --wait [<minutes>] | spec compile | spec show <rule-id|chapter> [--for <task>]", summary: "a web page on which a person reviews the changes to a document one by one, with the dashboard over all of them; and the rule index and spec map", run: spec_cmd },
    Command { name: "lines", usage: "lines [--ceiling <n>]", summary: "lines of Rust per crate, tests included; checked against a ceiling only when one is given (GOV-8 is suspended)", run: lines_cmd },
    Command { name: "help", usage: "help", summary: "this table", run: help },
];

pub const OPTIONS: &str = "global options: --help  --version  --json  --home <dir> (or DELPHI_NEXT_HOME)  --library <dir>  --release-dir <dir>";

fn help(ctx: &Ctx) -> Outcome {
    if let Some(name) = ctx.args.first() {
        return command_help(name, &ctx.args[1..]);
    }
    let mut text = String::from("Usage: delphi <command> [options]\n\ndelphi: plain commands over files; no daemon\n\n");
    for c in COMMANDS {
        text.push_str(&format!("  {:<70} {}\n", c.usage, c.summary));
    }
    text.push('\n');
    text.push_str(OPTIONS);
    text.push('\n');
    let data = json!({"commands": COMMANDS.iter().map(|c| json!({"name": c.name, "usage": c.usage, "summary": c.summary})).collect::<Vec<_>>()});
    Outcome { code: 0, text, verdict: format!("{} commands", COMMANDS.len()), next: "run `delphi <command>`".into(), data, word: None, exact: false }
}

fn moved_quote() -> Outcome {
    fail(
        2,
        "`check quote` is now `quote` (to check a file named `quote`, pass `./quote`)",
        "run `delphi quote <url> \"<words>\"`",
    )
}

/// One typing slip apart: a letter too many, too few, another one, or two neighbours swapped.
fn one_slip(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (short, long) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    let at = short.iter().zip(long.iter()).take_while(|(x, y)| x == y).count();
    match long.len() - short.len() {
        0 if at == long.len() => true,
        0 => short[at + 1..] == long[at + 1..] || (at + 1 < long.len() && short[at] == long[at + 1] && short[at + 1] == long[at] && short[at + 2..] == long[at + 2..]),
        1 => short[at..] == long[at + 1..],
        _ => false,
    }
}

/// It names the commands one slip away and points to their help, never to the command itself: some change things.
fn unknown_command(name: &str) -> Outcome {
    let typed = name.to_lowercase();
    let near: Vec<&str> = COMMANDS.iter().map(|c| c.name).filter(|c| typed.chars().count() > 2 && one_slip(&typed, c)).collect();
    let shown = crate::status::cut(&crate::status::clean(name), 60);
    let asked = near.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(" or ");
    match near.as_slice() {
        [] => fail(2, format!("unknown command `{shown}`"), "run `delphi help`"),
        [one] => fail(2, format!("unknown command `{shown}`; did you mean `{one}`?"), format!("run `delphi help {one}`")),
        _ => fail(2, format!("unknown command `{shown}`; did you mean {asked}?"), "run `delphi help`"),
    }
}

fn command_help(name: &str, args: &[String]) -> Outcome {
    let Some(command) = COMMANDS.iter().find(|c| c.name == name) else {
        return unknown_command(name);
    };
    let sub = args.first().map(String::as_str);
    if (name, sub) == ("check", Some("quote")) {
        return moved_quote();
    }
    let usage = match (name, sub) {
        ("check", Some("council")) => "check council <folder>",
        ("check", Some("change")) => "check change [--base <branch>] [--repo <dir>] | check change --staged [--message <file>] [--repo <dir>] | check change --hook",
        ("check", Some("sources")) => "check sources <file>",
        ("check", Some("reply")) => "check reply <reply> --of <file> [--claims <list>]",
        ("message", Some("sessions")) => "message sessions [--repo <dir>]",
        ("message", Some("send")) => "message send --to session:<id> --subject <text> --body-file <path|-> [--repo <dir>]",
        ("message", Some("reply")) => "message reply <message-id> --subject <text> --body-file <path|-> [--repo <dir>]",
        ("message", Some("inbox")) => "message inbox [--since <sequence>] [--mark-read] [--repo <dir>]",
        ("message", Some("wait")) => "message wait [--timeout <seconds>] [--interval <ms>] [--since <sequence>] [--repo <dir>]",
        ("message", Some("show")) => "message show [--project <dir>]",
        ("message", Some("tombstone")) => "message tombstone (--message <id> | --session <id>) [--repo <dir>]",
        ("message", Some("hook")) => "message hook session-start|prompt|messages|session-end|inbox-guard --host <claude-code|copilot|antigravity>",
        ("library", Some("health")) => "library health [--project <name>]",
        ("library", Some("map")) => "library map <words, source or work> [--all] | library map --unread [--all]",
        ("library", Some("read")) => "library read <source or file> [--next <word> | --part <n> | --changed]",
        ("library", Some("relied-on")) => "library relied-on [--offered | --rely <site> (--as <own-documents|news|papers|first-look> | --for \"<words>\") | --refuse <site>]",
        ("library", Some("made")) => "library made [<path>... --as <research|planning|work-output> [--for \"<what>\"] [--from <pointer>]... | <path>... --not-ours]",
        ("library", Some("search")) => "library search <words>... [--project <name>]",
        ("project", Some("start")) => "project start [--name <name>] [--separate] [--organisation <bundle|none>] [--minimal] [--new | --as <id>]",
        ("project", Some("index")) => "project index [--repo <dir>]",
        ("decision", Some("save")) => "decision save '<words>' [--everywhere] [--replaces <id>] [--decided <date>] [--standing | --do '<part>' ...] [--gone '<old words>'] [--also-called '<names>']",
        ("decision", Some("list")) => "decision list [<part>]",
        ("open", Some("add")) => "open add '<request>' [--waiting] [--asked <date>] [--from <pointer>] [--gone '<old words>'] | open add --ask <file>",
        ("open", Some("answer")) => "open answer <id> --hash <as shown> [--pick <n>] ['<words>']",
        ("open", Some("state")) => "open state <id> '<where it stands>' [--waiting | --owed]",
        ("open", Some("close")) => "open close <id> (--told '<result>' [--given <n>] [--proof '<pointer>' ...] | --standing) [--gone '<old words>'] [--stays '<path>[#L<line>]: <why>' ...]",
        ("open", Some("next")) => "open next '<step and why>'",
        ("open", Some("list")) => "open list [--closed]",
        ("bundle", Some("start")) => "bundle start <folder> --name \"<name>\"",
        ("bundle", Some("take")) => "bundle take <folder> [<id or path>...]",
        ("bundle", Some("make")) => "bundle make <folder>",
        ("bundle", Some("add")) => "bundle add <file|folder|https-url> [--all]",
        ("bundle", Some("remove")) => "bundle remove <name>",
        ("bundle", Some("tool")) => "bundle tool list | bundle tool approve <bundle>:<name> | bundle tool run <bundle>:<name> [--timeout <minutes>] [-- <args>...] | bundle tool revoke <bundle>:<name>",
        ("package", Some("take")) => "package take <folder> [<id or path>...] [--name \"<title>\"]",
        ("package", Some("make")) => "package make <folder>",
        ("spec", Some("review")) => "spec review <document> --notes <file> [--from <commit|file>] [--to <commit>] [--out <file>] [--brand <folder>] [--name <review>] [--open] | spec review <document> --notes <file> --text | spec review --dashboard [--open] | spec review --answers <file> | spec review --wait [<minutes>]",
        ("spec", Some("compile")) => "spec compile",
        ("spec", Some("show")) => "spec show <rule-id|chapter> [--for <task>]",
        ("finding", Some("save")) => "finding save --question <text> --conclusion <text> --status confirmed|likely|ruled_out|open --evidence <pointer> [--evidence <pointer> ...] [--corroborates <pointer> ...] [--ruled-out '<hypothesis>: <pointer>' ...] [--rule <id> ...] [--path <path> ...] [--title <text>] [--valid-until <date>] [--also-called '<names>'] [-]",
        _ => command.usage,
    };
    let command_options = match name {
        "finding" => "command options: --question <text>  --conclusion <text>  --status confirmed|likely|ruled_out|open  --evidence <pointer> (what the finding would fall without)  --corroborates <pointer> (what only backs it up)  --ruled-out '<hypothesis>: <pointer>' (one for each thing it rules out, with the evidence against it)  --rule <id> and --path <path> (each rule and project path it concerns, so that recall finds it by them)  --title <text>  --valid-until <YYYY-MM-DD> (the last day it holds: only for what stops being true by itself, such as a price or a deadline, and only a day the source or the operator gave)  --also-called '<names>' (other words people use for it, so a later search finds it)  --repo <dir>  --library <dir> (pass `-` to read the body from standard input)",
        "capture" => "command options: --address <url>  --http-status <n>  --original <url> (what this source goes back to, by your word)  --summary-only (only an abstract or summary could be read; the mark stays)  --full-text (takes that mark off)  --hook <event>  --host <host>  --library <dir>",
        "quota" => "command options: --host <name> reads that host only  --probe also makes the small model call that reads Claude Code  --at <percent> requires --host",
        "message" => {
            "subcommands:\n  message sessions [--repo <dir>]\n  message send --to session:<id> --subject <text> --body-file <path|-> [--repo <dir>]\n  message reply <message-id> --subject <text> --body-file <path|-> [--repo <dir>]\n  message inbox [--since <sequence>] [--mark-read] [--repo <dir>]\n  message wait [--timeout <seconds>] [--interval <ms>] [--since <sequence>] [--repo <dir>]\n  message show [--project <dir>]\n  message tombstone (--message <id> | --session <id>) [--repo <dir>]\n  message hook session-start|prompt|messages|session-end|inbox-guard --host <claude-code|copilot|antigravity>\n\ncommand options: --to <target>  --subject <text>  --body-file <path|->  --since <n>  --timeout <seconds>  --interval <ms>  --mark-read  --message <id>  --session <id>  --host <host>  --repo <dir>  --project <dir>"
        }
        "setup" => "command options: --library <folder> for a new library, else ~/Delphi  --host claude-code|copilot|antigravity for that one only  --origin <owner/repo> records the GitHub repo that future `delphi update` checks  --yes goes ahead without asking  --check  --show prints the resolved routing plan (read-only)  --undo keeps the library and settings",
        "update" => "command options: with no <folder>, fetches the latest release over plain HTTPS from the recorded origin repo (default jessevondoom/delphi)  --repo <owner/repo> overrides the GitHub repo for this run and saves it on success  <folder> uses a local release folder offline  --yes goes ahead without asking  --back returns to the version before; run again, it goes forward",
        "role" => "command options: --core (the pack alone)  --added (only what other levels add for the role)  --library <dir>  --release-dir <dir>",
        "skill" => "command options: --role <role>  --task-file <file>  --path <path>  --section <heading>  --hook <event>  --host <host>  --run  --release-dir <dir>",
        "check" => "command options: --answer  --draft <file> checks a draft against skill `demands:` entries (ARCH-5)  --request <file> adds request words for --draft matching  --strict adds notes for whoever validates the work  --finished looks for Delphi's own ids and phrases left in work for others  --of <file> the work a reply is about  --claims <list> the numbered claims its reader was given  --base <branch> stands for main in `check change`  --staged looks at what git is about to commit  --message <file> the commit's message, for --staged  --hook prints the git hook that runs it  --repo <dir>  --library <dir>  (to check a file or folder named `quote`, pass `./quote`; to check a quote on a web address, run `delphi quote <url> \"<words>\"`)",
        "quote" => "command options: --repo <dir>  --library <dir>",
        "test" => "command options: --timeout <minutes>, 30 unless given  --repo <dir>",
        "lookup" => "command options: --repo <dir>  --library <dir>",
        "library" => "command options: --project <name>  --next <word> (the word at the end of the part you read last)  --part <n> starts at that part  --changed shows what changed since the source was read  --unread lists what is cited and not read in full  --all prints whole lists  --offered shows sites you cite often and may want on the list  --rely <site>, --refuse <site> write the operator's answer on one  --library <dir>",
        "project" => "`project start` also makes the operator dashboard of a project it starts or joins and prints its path (unless `--minimal` is passed); without Python it says so, and the project starts all the same.  command options: --name <name>  --separate  --organisation <bundle|none> says which installed organisation bundle this project is for  --minimal (write only `.delphi-project` with `index_note = false`, no `DELPHI-INDEX.md` and no `reviews/` dashboard at start)  --new  --as <id>  --repo <dir>  --library <dir>",
        "decision" => "command options: --everywhere  --replaces <id>  --decided <YYYY-MM-DD> (the day it was decided, when that was not today)  --do '<part>' (one for each thing it asks for)  --standing (it asks for nothing to be made)  --gone '<old words>' (a name or wording that has to go)  --also-called '<names>' (other words people use for it, so a later search finds it)  --repo <dir>  --library <dir> (pass `-` to read words from standard input)",
        "open" => "command options: --waiting (on the operator)  --owed (to the operator)  --asked <YYYY-MM-DD> (the day it was asked, when that was not today)  --from <pointer> (a decision's id, or where it comes from)  --ask <file> (questions with their answers, a JSON list; `delphi skill show operator-dashboard` shows its form)  --hash <as shown> (from `open list`: the question as it stands)  --pick <n> (the answer the operator chose; their words, when there are some, are the answer)  --told '<result>' (what the operator was told)  --given <n> (for a question: the number after `given` in `open list` of the answer you acted on)  --proof '<pointer>' (for an entry from a decision: a file with its lines, a commit, a finding, a receipt, a later decision, or 'no trace: <what a person can look at>')  --standing (a way of working or a limit)  --gone '<old words>' (they must stand nowhere before it closes)  --stays '<path>[#L<line>]: <why>' (one place where they rightly stay)  --closed  --repo <dir>  --library <dir> (pass `-` to read the text from standard input)",
        "spec" => "command options of `spec review`: --notes <file> (JSON: what each change means, with optional `choice` text or `choices` questions; `delphi skill show operator-dashboard` shows its form)  --from <commit|file> (the old text; without it the whole document counts as new)  --to <commit> (the new text, when not the one on disk)  --name <review> (else the document's name and its branch)  --open (open the page in the browser)  --dashboard (make the operator dashboard alone)  --answers <file> (file answers the operator pasted, as pasted)  --wait [<minutes>] (wait for Submit on this computer, 60 minutes unless given)  --repo <dir>  --library <dir>",
        "import" => "command options: --project <old name or id>=<project id or unfiled> puts an old project's records into one that exists here (can be given more than once; a dry run shows the old names)  --dry-run  --library <dir>",
        "ask" => "command options: --family <other>  --final (list cited claims, ask for a final check, and file the answer as a reply)  --repo <dir>  --library <dir>  --home <dir>",
        _ => "command options: see the usage line above",
    };
    let text = format!("Usage: delphi {usage}\n\n{}\n\n{command_options}\n{OPTIONS}\n", command.summary);
    Outcome { code: 0, text, verdict: format!("help for `{name}`"), next: format!("run `delphi {usage}`"), data: json!({"command": name, "usage": usage, "summary": command.summary}), word: None, exact: false }
}

pub(crate) fn release(ctx: &Ctx) -> Result<Release, String> {
    if let Some(dir) = &ctx.release {
        return Ok(Release::new(dir.clone()));
    }
    if let Some(path) = config_path(ctx).filter(|p| p.exists()) {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        let table: toml::Table = text.parse().map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        if let Some(dir) = table.get("release-dir").or_else(|| table.get("release_dir")).and_then(|v| v.as_str()) {
            let dir = PathBuf::from(dir);
            let dir = if dir.is_relative() { path.parent().map(|p| p.join(&dir)).unwrap_or(dir) } else { dir };
            return Ok(Release::new(dir));
        }
    }
    roles::default_dir().map(Release::new)
}

/// The display names under the theme the settings file chooses (ROLE-9).
pub(crate) fn names(ctx: &Ctx) -> crate::names::Names {
    let theme = config_path(ctx).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| t.parse::<toml::Table>().ok()).and_then(|t| t.get("theme")?.as_str().map(str::to_string));
    crate::names::Names::new(theme.as_deref())
}

fn role(ctx: &Ctx) -> Outcome {
    let r = match release(ctx) {
        Ok(r) => r,
        Err(e) => return fail(2, e, "pass --release-dir <dir>"),
    };
    let (sub, id) = match ctx.args.first().map(String::as_str) {
        None | Some("list") => ("list", None),
        Some("show") => ("show", ctx.args.get(1).cloned()),
        Some(other) => ("show", Some(other.to_string())),
    };
    let names = names(ctx);
    let levels = || levels_at(ctx, &r, &ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from(".")));
    let stack = || levels().map(|x| x.2);
    if sub == "list" {
        let roles = match r.roles() {
            Ok(roles) => roles,
            Err(e) => return fail(2, e, "pass --release-dir <dir>"),
        };
        let mut text: String = roles.iter().map(|(id, t)| format!("{:<14} {}\n{:<14} {}\n", id, t, "", names.display(id).unwrap_or_default())).collect();
        let l = stack().map(|s| delphi_layers::load(&s)).unwrap_or_default();
        let specialists: Vec<&delphi_layers::Item> = l.items.iter().filter(|i| i.kind == delphi_layers::Kind::Agent && l.reaches(i)).collect();
        if !specialists.is_empty() {
            text.push_str("\nSpecialists from your organisation's bundle, not checked here:\n");
            for i in &specialists {
                let (front, _) = crate::frontmatter::split(&i.text);
                text.push_str(&format!("{} (works as {}): {}\n", i.name, i.host_role.as_deref().unwrap_or("?"), crate::markers::short(&crate::status::clean(front.text("description").unwrap_or("")))));
            }
        }
        let data = json!({"specialists": specialists.iter().map(|i| &i.name).collect::<Vec<_>>(), "roles": roles.iter().map(|(id, t)| json!({"id": id, "role": t, "display": names.display(id)})).collect::<Vec<_>>()});
        return Outcome { code: 0, text, verdict: format!("{} roles served", roles.len()), next: "run `delphi role show <id>` to print a pack".into(), data, word: None, exact: false };
    }
    let Some(id) = id else {
        return fail(2, "no role named", "run `delphi role list`");
    };
    if id.contains(':') {
        let printed = stack().and_then(|s| delphi_layers::specialist(&id, &s)).and_then(|i| {
            let role = i.host_role.clone().ok_or("it names no role to work as")?;
            Ok((format!("{}{}", delphi_layers::agent_pack(&i, &r.pack(&role)?), names.section(&role)), role))
        });
        return match printed {
            Ok((text, role)) => Outcome { code: 0, data: json!({"specialist": id, "role": role, "text": text}), text, verdict: format!("specialist `{id}` printed: the role `{role}` and its own text"), next: "adopt it as advice; it grants no permission".into(), word: None, exact: true },
            Err(e) => fail(2, e, "run `delphi settings show` to see what applies here"),
        };
    }
    let id = names.role(&id).unwrap_or(id);
    match r.pack(&id) {
        Ok(pack) => {
            // LAYER-3: the core pack's bytes first, unchanged; layer sections after them, outside its hash. With no library, core alone.
            if ctx.core && ctx.added {
                return fail(2, "--core prints the pack alone and --added what is added to it: pass one", format!("run `delphi role {id}` for both"));
            }
            let (mut p, loaded) = match levels() {
                Err(e) if ctx.added && e != NO_LIBRARY => return fail(2, e, "pass `--library <dir>`"),
                s if !ctx.core => with_levels(ctx, &r, &id, &pack, s),
                _ => (delphi_layers::ResolvedPack { core: pack.clone(), ..Default::default() }, None),
            };
            if !ctx.core {
                p.instead = loaded.as_ref().and_then(|l| crate::triggers::instead_for(&r, &id, l));
            }
            let layers = p.sections.len() + p.skills.len() + p.agents.len() + usize::from(p.instead.is_some());
            let not_used: Vec<Value> = p.missing.iter().map(|(name, why)| json!({"name": name, "reason": why})).collect();
            if ctx.added {
                let text = p.added();
                let verdict = match (layers, not_used.len()) {
                    (0, 0) => format!("nothing is added for `{id}` here"),
                    (_, 0) => format!("what is added for `{id}`, without its pack"),
                    _ => format!("not all that is meant for `{id}` is used; the line \"Not used\" says what and why"),
                };
                return Outcome { data: json!({"role": id, "added": text, "not_used": not_used}), text, verdict, next: "put it into the prompt of a worker that does not get it by itself".into(), word: (layers == 0 || !not_used.is_empty()).then_some("noted"), exact: true, ..Default::default() };
            }
            let mut text = p.render();
            if !ctx.core {
                text.push_str(&names.section(&id));
            }
            Outcome {
                code: 0,
                data: json!({"role": id, "display": names.display(&id), "pack": pack, "text": text, "layer_sections": layers, "not_used": not_used}),
                text,
                verdict: format!("pack of `{}` printed, {} parts added", id, layers),
                next: "adopt the pack in the host session".into(),
                word: None,
                exact: true,
            }
        }
        Err(e) => fail(2, e, "run `delphi role list`"),
    }
}

/// The pack with what the levels add, and the loaded levels when they were read. Where they cannot be read it says so; where no library
/// was ever set up there is nothing to say.
fn with_levels(ctx: &Ctx, r: &Release, role: &str, pack: &str, levels: Result<Levels, String>) -> (delphi_layers::ResolvedPack, Option<delphi_layers::Loaded>) {
    let missing = match levels {
        Ok((lib, place, stack)) => {
            let l = delphi_layers::load(&stack);
            let mut p = delphi_layers::resolve_loaded(role, pack, &l);
            p.missing.extend(library_gone(ctx, &lib));
            let organisation = crate::organisation::applying(&lib.root, Some(r.dir.clone()), &place);
            p.missing.extend(organisation.missing(role, &l, &p.missing));
            p.missing.extend(crate::triggers::refused_for(r, role, &l, &p.missing));
            return (p, Some(l));
        }
        Err(e) if e == NO_LIBRARY => Vec::new(),
        Err(e) => vec![("anything the organisation, the team or the operator adds".into(), e)],
    };
    (delphi_layers::ResolvedPack { role: role.into(), core: pack.into(), missing, ..Default::default() }, None)
}

/// The library the settings name, when no folder is there: a drive that is not connected, or a folder that was moved. An empty one would
/// look the same (LAYER-3).
pub(crate) fn library_gone(ctx: &Ctx, lib: &Library) -> Option<(String, String)> {
    let mut named = false;
    if ctx.library.is_none() {
        if let Some(path) = config_path(ctx).filter(|p| p.exists()) {
            if let Some(v) = std::fs::read_to_string(&path).ok().and_then(|t| t.parse::<toml::Table>().ok()).and_then(|mut t| t.remove("library")) {
                if !v.is_str() {
                    return Some((path.display().to_string(), format!("cannot read {}: `library` must be text", path.display())));
                }
                named = true;
            }
        }
    }
    (!lib.root.exists() && (ctx.library.is_some() || named)).then(|| ("the library".into(), format!("it is set to {} and no folder is there, so nothing of the organisation, the team or the operator is used", lib.root.display())))
}

type Levels = (Library, crate::project::Place, delphi_layers::Stack);

/// The library, the project and the levels of `folder`, for whatever reads them (LAYER-10, LAYER-13).
pub(crate) fn levels_at(ctx: &Ctx, r: &Release, folder: &Path) -> Result<Levels, String> {
    let (lib, place) = library_and_place(ctx, folder)?;
    let stack = delphi_layers::Stack::new(lib.root.clone(), Some(r.dir.clone())).for_project(crate::organisation::choice(&place));
    Ok((lib, place, stack))
}

fn skill(ctx: &Ctx) -> Outcome {
    // A worker is told when the settings file cannot be read: the release beside the program is enough for that.
    let found = release(ctx).or_else(|e| if ctx.hook.as_deref() == Some("subagent-start") { roles::default_dir().map(Release::new) } else { Err(e) });
    let r = match found {
        Ok(r) => r,
        Err(e) => return fail(2, e, "pass --release-dir <dir>"),
    };
    if let Some(event) = &ctx.hook {
        return skill_hook(ctx, &r, event);
    }
    if ctx.args.first().map(String::as_str) == Some("table") {
        return skill_table(&r);
    }
    if ctx.args.first().map(String::as_str) == Some("effect") {
        return skill_effect(ctx, &r);
    }
    if ctx.args.first().map(String::as_str) == Some("find") {
        return crate::skill_find::run(ctx, &r);
    }
    let (sub, name) = match ctx.args.first().map(String::as_str) {
        None | Some("list") => ("list", None),
        Some("show") => ("show", ctx.args.get(1).cloned()),
        Some(other) => ("show", Some(other.to_string())),
    };
    if sub == "list" {
        return crate::skill_find::list(ctx, &r);
    }
    let Some(name) = name else {
        return fail(2, "no skill named", "run `delphi skill list`");
    };
    if let Some(bare) = name.strip_prefix("core:") {
        // Core's shipped version alone, even where another level replaced it (LAYER-4, SKILL-10).
        return match r.skill(bare, ctx.section.as_deref()) {
            Ok(text) => Outcome { code: 0, data: json!({"skill": name, "section": ctx.section, "text": text}), text, verdict: format!("skill `{}` printed", name), next: "it is advice and grants no permission".into(), word: None, exact: true },
            Err(e) => fail(2, e, "run `delphi skill list`"),
        };
    }
    if name.contains(':') {
        // One level's version by its full name, whether or not it holds (LAYER-4, SKILL-11).
        let lib = match library(ctx) {
            Ok(l) => l,
            Err(e) => return fail(2, e, "pass `--library <dir>`"),
        };
        let part = |body: &str| ctx.section.as_deref().map_or_else(|| Ok(body.to_string()), |h| roles::skill_section(&name, body, h));
        return match delphi_layers::resolve_skill_part(&name, &delphi_layers::Stack::new(lib.root.clone(), Some(r.dir.clone())), part) {
            Ok(text) => Outcome { code: 0, data: json!({"skill": name, "section": ctx.section, "text": text}), text, verdict: format!("skill `{}` printed", name), next: "it is advice and grants no permission".into(), word: None, exact: true },
            Err(e) => fail(2, e, "run `delphi settings show`"),
        };
    }
    // Bare skill name: the file that holds here (LAYER-15), falling back to the shipped one. A bundle or team that is set aside adds no
    // skill; the one line says so where the skill is read, not in its text.
    let here = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (loaded, mut aside_lines) = match levels_at(ctx, &r, &here) {
        Ok((lib, place, stack)) => {
            let l = delphi_layers::load(&stack);
            let mut lines = Vec::new();
            if let Some((_, why)) = library_gone(ctx, &lib) {
                lines.push(format!("added skills, because {}", crate::status::clean(&why)));
            }
            if let Some((path, why)) = place.broken() {
                let orgs: Vec<&str> = l.pins.organisations().filter(|p| !l.pins.is_off(&p.name)).map(|p| p.name.as_str()).collect();
                if !orgs.is_empty() {
                    lines.push(format!("the skills of {}, because the project's file {} cannot be read ({})", orgs.join(", "), path.display(), crate::status::clean(why)));
                }
            }
            for r in l.refused.iter().filter(|r| r.layer.is_none()) {
                lines.push(format!("added skills, because {}", crate::status::clean(&r.reason)));
            }
            lines.extend(crate::skill_find::set_aside_in(&l));
            (Some(l), lines)
        }
        Err(e) if e == NO_LIBRARY => (None, Vec::new()),
        Err(e) => (None, vec![format!("added skills, because {}", crate::status::clean(&e))]),
    };
    let aside: String = aside_lines.drain(..).map(|l| format!("; not looked in: {l}")).collect();
    let refused_note: String = loaded
        .as_ref()
        .map(|l| {
            l.refused_nearer_skill(&name)
                .into_iter()
                .map(|r| format!("; nearer version `{}` was refused: {}", crate::status::clean(&r.name), crate::status::clean(&r.reason)))
                .collect()
        })
        .unwrap_or_default();
    let word = (!aside.is_empty() || !refused_note.is_empty()).then_some("noted");
    if let Some(l) = &loaded {
        if let Some(i) = l.holding(&name) {
            let part = |body: &str| ctx.section.as_deref().map_or_else(|| Ok(body.to_string()), |h| roles::skill_section(&i.name, body, h));
            let body = match delphi_layers::skill_text(i, l, part) {
                Ok(t) => t,
                Err(e) => return fail(2, format!("{e}{aside}{refused_note}"), "run `delphi skill list`"),
            };
            let mut replaces = l.replaced(i);
            if r.skill(&name, None).is_ok() {
                replaces.push(format!("core:{name}"));
            }
            let first = if replaces.is_empty() {
                format!("Skill `{name}`, from {} (full name `{}`).\n", i.whose(), i.name)
            } else {
                format!("Skill `{name}`, from {} (full name `{}`), replacing {}.\n", i.whose(), i.name, replaces.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", "))
            };
            let text = format!("{first}{body}");
            return Outcome {
                code: 0,
                data: json!({"skill": name, "full_name": i.name, "layer": i.layer.as_str(), "replaces": replaces, "section": ctx.section, "text": text}),
                text,
                verdict: format!("skill `{}` printed{aside}{refused_note}", i.name),
                next: "it is advice and grants no permission".into(),
                word,
                exact: true,
            };
        }
    }
    match r.skill(&name, ctx.section.as_deref()) {
        Ok(text) => Outcome { code: 0, data: json!({"skill": name, "section": ctx.section, "text": text}), text, verdict: format!("skill `{}` printed{aside}{refused_note}", name), next: "it is advice and grants no permission".into(), word, exact: true },
        Err(e) => fail(2, format!("{e}{aside}{refused_note}"), "run `delphi skill list`"),
    }
}

fn skill_effect(ctx: &Ctx, r: &Release) -> Outcome {
    let Some(row) = ctx.args.get(1) else {
        return fail(2, "no trigger row named", "run `delphi skill effect <row>`");
    };
    let Ok(row) = row.parse::<usize>() else {
        return fail(2, format!("trigger row `{}` is not a number", row), "run `delphi skill table`");
    };
    let plan = match crate::effect::plan(r, row) {
        Ok(plan) => plan,
        Err(e) => {
            return fail(2, e, "run `delphi skill table` and check the effect case");
        }
    };
    let host = Path::new("claude");
    if !ctx.execute {
        let text = crate::effect::preview(&plan, host);
        return Outcome {
            code: 0,
            text,
            verdict: format!("dry run for row {}: six host calls shown, none started (SKILL-13)", row),
            next: format!("the operator may run `delphi skill effect {} --run` to start the paid pilot", row),
            data: json!({"row": row, "case": plan.case.id, "model": plan.effect.model, "dry_run": true, "calls": 6}),
            word: Some("noted"),
            exact: false,
        };
    }
    let lib = match library(ctx) {
        Ok(lib) => lib,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    match crate::effect::execute(&plan, host, &lib.root) {
        Ok(result) => Outcome {
            code: 0,
            text: format!("{}\nrecord: {}\n", result.effect_line, result.path.display()),
            verdict: format!("row {} ran three times without and three with; the effect line was written", row),
            next: format!("review {}", result.path.display()),
            data: json!({"row": row, "effect": result.effect_line, "record": result.path, "calls": result.runs.len()}),
            word: None,
            exact: false,
        },
        Err(e) => fail(2, e, format!("fix the host or case, then rerun `delphi skill effect {} --run`", row)),
    }
}

/// The hook output form: stdout is exactly what the host reads; the verdict lines go to stderr.
fn hook_outcome(code: i32, stdout: String, verdict: String) -> Outcome {
    Outcome { code, text: stdout, verdict, next: "nothing: the host continues".into(), data: Value::Null, word: None, exact: true }
}

const NO_RESULT: &str = "the host sent no tool result to add to; nothing said";

fn hook_host(ctx: &Ctx) -> Result<crate::host::Host, Box<Outcome>> {
    crate::host::Host::parse(ctx.host.as_deref()).map_err(|e| Box::new(fail(2, e, "pass --host claude-code, copilot or antigravity")))
}

/// SKILL-4: the skill hook serves the first matching row of the trigger table. At subagent start (`subagent-start`) the exact worker
/// name `delphi:<role>` (or `delphi:<role>` after the rename) of a served role matches that role's `any` row; any other subagent
/// gets nothing at any point. Before a command (`pre-tool`) a `Bash` command matches a `command:` row; after it (`post-tool`) the verdict word of a
/// `delphi` command matches a `verdict:` row, and a push of software a `pushed` row; after the call that started a worker, a `sent:` row. The role is the worker's, or the orchestrator's in the host session (ROLE-6).
fn skill_hook(ctx: &Ctx, r: &Release, event: &str) -> Outcome {
    let host = match hook_host(ctx) {
        Ok(h) => h,
        Err(o) => return *o,
    };
    let (host_event, needs_role) = match event {
        "subagent-start" => ("SubagentStart", true),
        "pre-tool" => ("PreToolUse", false),
        "post-tool" => ("PostToolUse", false),
        other => {
            return fail(2, format!("no skill hook `{}`", other), "use --hook subagent-start, pre-tool or post-tool");
        }
    };
    let input = crate::host::input(host, &ctx.stdin).unwrap_or(Value::Null);
    let name = input["agent_type"].as_str().or(input["subagent_type"].as_str()).unwrap_or("");
    let worker = name.strip_prefix("delphi:").or_else(|| name.strip_prefix("delphi:")).filter(|r| roles::SERVED_ROLES.contains(r));
    let role = match (worker, needs_role) {
        (Some(w), _) => w,
        (None, true) => {
            return hook_outcome(0, String::new(), "not a delphi worker; nothing served".into());
        }
        (None, false) if input["is_subagent"] == true => return hook_outcome(0, String::new(), "not a delphi worker; nothing served".into()),
        (None, false) => "orchestrator",
    };
    let rows = crate::triggers::load(r).map_err(|errors| format!("the trigger table is refused, nothing served: {}", errors.join(" | ")));
    if event == "subagent-start" {
        return worker_start(ctx, r, host, role, &input, rows);
    }
    let rows = match rows {
        Ok(rows) => rows,
        Err(e) => return hook_outcome(0, String::new(), e),
    };
    let command = input["tool_input"]["command"].as_str().unwrap_or("");
    // Where a session's one message after a push, or after it sent a worker, is noted: with no library or no session id there is none.
    let told = library(ctx).ok().map(|l| l.root).filter(|root| root.is_dir()).zip(input["session_id"].as_str().filter(|s| !s.is_empty()).map(String::from));
    let row = match event {
        "pre-tool" if input["tool_name"] == "Bash" && host.speaks_before_a_command() => crate::triggers::before_command(&rows, role, command),
        "post-tool" if input["tool_name"] == "Bash" => {
            let out = input["tool_response"]["stdout"].as_str().or(input["tool_response"].as_str()).unwrap_or("");
            let err = input["tool_response"]["stderr"].as_str().unwrap_or("");
            let pushed = || {
                let cwd = input["cwd"].as_str().map(Path::new);
                crate::host::is_root(host, &input)
                    && told.as_ref().is_some_and(|(library, session)| crate::pushed::is_first(library, session, None))
                    && cwd.is_some_and(|cwd| crate::pushed::software(command, cwd))
            };
            crate::triggers::after_command(&rows, role, (!host.speaks_before_a_command()).then_some(command), crate::triggers::verdict_of(command, out, err).as_ref(), pushed)
        }
        "post-tool" if crate::host::is_root(host, &input) => host.started(&input).and_then(|worker| crate::triggers::after_start(&rows, worker)),
        _ => None,
    };
    match row {
        Some(row) => {
            use crate::triggers::When;
            let here = input["cwd"].as_str().filter(|s| !s.is_empty()).map(PathBuf::from).or_else(|| ctx.repo.clone()).or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
            let loaded = levels_at(ctx, r, &here).map(|(_, _, stack)| delphi_layers::load(&stack)).unwrap_or_default();
            let Some(text) = crate::triggers::serve_row(row, &loaded, crate::triggers::SERVED_CHARS) else {
                return hook_outcome(0, String::new(), format!("row {} names `{}` / `{}`, which the holding skill does not have; nothing served", row.n, row.skill, row.section));
            };
            let v = if event == "post-tool" { host.after_tool(&input, &text) } else { Some(host.context(host_event, &text)) };
            let Some(v) = v else {
                return hook_outcome(0, String::new(), NO_RESULT.into());
            };
            let sent = if let When::Sent(worker) = &row.when { Some(worker.as_str()) } else { None };
            if (sent.is_some() || row.when == When::Pushed) && !told.is_some_and(|(library, session)| crate::pushed::tell_once(&library, &session, sent)) {
                return hook_outcome(0, String::new(), "told once in this session, or it cannot be noted; nothing served".into());
            }
            hook_outcome(0, v.to_string() + "\n", format!("row {} served `{}` to `{}`", row.n, row.skill, role))
        }
        None => hook_outcome(0, String::new(), format!("no row matches for `{}`; nothing served", role)),
    }
}

/// What a worker of `role` gets at its start: the role's `any` row (as the skill holds here, LAYER-15), then what the other levels add for
/// it in the folder it works in (SKILL-4, LAYER-3). Past the host's limit one line with the command stands in place of what is added, and
/// no part of its text.
fn worker_start(ctx: &Ctx, r: &Release, host: crate::host::Host, role: &str, input: &Value, rows: Result<Vec<crate::triggers::Row>, String>) -> Outcome {
    let (rows, refused) = rows.map_or_else(|e| (Vec::new(), e), |rows| (rows, String::new()));
    let row = crate::triggers::at_start(&rows, role);
    let here = input["cwd"].as_str().filter(|s| !s.is_empty()).map(PathBuf::from).or_else(|| ctx.repo.clone()).or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (p, loaded) = with_levels(ctx, r, role, "", levels_at(ctx, r, &here));
    let loaded = loaded.unwrap_or_default();
    let served = row.and_then(|x| crate::triggers::serve_row(x, &loaded, crate::triggers::SERVED_CHARS - crate::triggers::START_ROOM));
    let added = p.added();
    let whole = |added: &str| [served.as_deref().unwrap_or(""), added].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
    let mut text = whole(&added);
    if text.chars().count() > crate::triggers::SERVED_CHARS {
        let command = format!("The operator's organisation, team or own files add guidance for the role `{role}`, too long to give here. Before anything else run `delphi role {role} --added --repo {}` and work by what it prints. If you have no shell, ask the session that started you for its output.", crate::bundle::quoted(&here));
        text = whole(&[p.not_used(), command].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"));
    }
    let mut said: Vec<String> = match (row, &served) {
        (Some(x), Some(_)) => vec![format!("row {} served `{}` to `{role}`", x.n, x.skill)],
        (Some(x), None) => vec![format!("row {} names `{}` / `{}`, which the holding skill does not have", x.n, x.skill, x.section)],
        (None, _) => Vec::new(),
    };
    said.extend((!refused.is_empty()).then_some(refused));
    if !added.is_empty() {
        said.push(format!("what other levels add for `{role}` was given"));
    }
    if text.is_empty() {
        said.push(format!("nothing to give `{role}`"));
        return hook_outcome(0, String::new(), said.join("; "));
    }
    hook_outcome(0, host.context("SubagentStart", &text).to_string() + "\n", said.join("; "))
}

fn skill_table(r: &Release) -> Outcome {
    match crate::triggers::load(r) {
        Ok(rows) => {
            let text: String = rows.iter().map(|x| format!("{}  {:<14} {:<28} {} / {}  [{}]\n", x.n, x.role, format!("{:?}", x.when), x.skill, x.section, x.effect)).collect();
            let data = json!({"rows": rows.iter().map(|x| json!({"n": x.n, "role": x.role, "when": format!("{:?}", x.when), "skill": x.skill, "section": x.section, "effect": x.effect})).collect::<Vec<_>>()});
            Outcome { code: 0, text, verdict: format!("{} rows pass the table check (SKILL-8)", rows.len()), next: "run `delphi skill show <name> --section <heading>` to read a served section".into(), data, word: None, exact: false }
        }
        Err(errors) => {
            let text: String = errors.iter().map(|e| format!("{}: {}\n", crate::triggers::TABLE, e)).collect();
            Outcome {
                code: 1,
                text,
                verdict: format!("the trigger table is refused: {} rows fail (SKILL-8)", errors.len()),
                next: format!("fix {} and run `delphi skill table`", crate::triggers::TABLE),
                data: json!({"errors": errors}),
                word: None,
                exact: false,
            }
        }
    }
}

fn capture_cmd(ctx: &Ctx) -> Outcome {
    if let Some(event) = &ctx.hook {
        let host = match hook_host(ctx) {
            Ok(h) => h,
            Err(o) => return *o,
        };
        if event != "post-tool" {
            return fail(2, format!("no capture hook `{}`", event), "use --hook post-tool");
        }
        let input = crate::host::input(host, &ctx.stdin).unwrap_or(Value::Null);
        let lib_place = input["cwd"]
            .as_str()
            .and_then(|cwd| library_and_place(ctx, Path::new(cwd)).ok());
        return match crate::capture::hook(
            &input,
            lib_place.as_ref().map(|(l, _)| l),
            lib_place.as_ref().map(|(_, p)| p),
        )
        .map(|text| host.after_tool(&input, &text))
        {
            Some(Some(v)) => hook_outcome(0, v.to_string() + "\n", "context added".into()),
            Some(None) => hook_outcome(0, String::new(), NO_RESULT.into()),
            None => hook_outcome(0, String::new(), "nothing captured".into()),
        };
    }
    let Some(file) = ctx.args.first() else {
        return fail(2, "no file or address given", "run `delphi capture <file> --address <url>`");
    };
    let url = crate::capture::is_web_address(file).then_some(file.as_str());
    if url.is_none() && file.contains("://") {
        return fail(2, "capture fetches https addresses only", "give a file, or an https address");
    }
    if url.is_some() && (ctx.address.is_some() || ctx.http_status.is_some()) {
        return fail(2, "--address and --http-status describe a handed-over file; a fetched page has its own", "run `delphi capture <url>`, or give the saved file");
    }
    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (lib, place) = match library_and_place(ctx, &folder) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "configure the library, then run capture again"),
    };
    if place.is_unsettled() {
        return fail(2, place.status_line(), place.next());
    }
    if let Err(e) = crate::project::settle(&lib.root, &place) {
        return fail(2, e, "fix or restore `.local/projects.toml` in the library");
    }
    if let Err(e) = crate::library_ignore::ensure(&lib.root) {
        return fail(2, format!("cannot prepare the library {}: {}", lib.root.display(), e), "pass --library <dir>");
    }
    let original = ctx.original.as_deref().map(str::trim);
    if original.is_some_and(|o| !crate::capture::is_web_address(o) || o.chars().any(|c| c.is_control() || c.is_whitespace())) {
        return fail(2, "--original takes a web address", "give the address of what this source goes back to, such as https://doi.org/<doi>");
    }
    if ctx.summary_only && ctx.full_text {
        return fail(2, "--summary-only and --full-text say the opposite", "give one of them");
    }
    let captured = match url {
        // Always the default policy: no option, setting or variable admits another address.
        Some(url) => crate::capture::capture_url(&lib, url, delphi_fetch::fact_fetch::FetchPolicy::default()),
        None => {
            let project = place.folder().map(Path::to_path_buf).or_else(|| crate::project::git_root(&folder));
            crate::capture::capture_file_of(&lib, Path::new(file), ctx.address.as_deref(), ctx.http_status, project.as_deref())
        }
    };
    match captured {
        Err(e) => fail(2, e, "give a readable file, or an https address"),
        Ok(mut c) => {
            if let Some(address) = original {
                let address = crate::capture::recorded_address(address);
                if let Err(e) = crate::page_facts::note_original(&lib, &c.record, &address) {
                    return fail(2, format!("the source was saved, but not what it goes back to: {e}"), "run the same command again");
                }
                c.stated.push(format!("original: {address} ({})", crate::page_facts::ORIGINAL_FROM));
            }
            let marked = || lib.read(&c.record).is_some_and(|r| r.front.text("summary_only") == Some("yes"));
            let before = marked();
            // An attempt that saved no text says nothing about the one that is held, and one that cannot be cited is no full text.
            if c.sha256.is_some() && (ctx.summary_only || ctx.full_text && c.citable.is_ok()) {
                if let Err(e) = crate::page_facts::note_summary(&lib, &c.record, ctx.summary_only) {
                    return fail(2, format!("the source was saved, but not how much of it is held: {e}"), "run the same command again");
                }
            }
            let summary_only = marked();
            if summary_only {
                c.stated.push("only a summary of it is held, by the word of whoever saved it; that stays until a capture with `--full-text` saves a text that can be cited".into());
            } else if before {
                c.stated.push("no longer marked as only a summary".into());
            }
            if ctx.full_text && lib.read(&c.record).is_some_and(|r| crate::reading::is_summary(&r.front)) && !summary_only {
                c.stated.push("its address is that of a summary page, so it still counts as only a summary".into());
            }
            let mut text = format!("{}\nsource: s-{}\n", c.record, c.id);
            if let Some(path) = &c.text_path {
                text.push_str(&format!("text: {}\n", path));
            }
            text.push_str(&match &c.citable {
                Ok(()) => "citable: yes\n".to_string(),
                Err(w) => format!("citable: no ({})\n", w),
            });
            if let Some(note) = &c.version_note {
                text.push_str(&format!("note: {}\n", note));
            }
            c.stated.iter().for_each(|l| text.push_str(&format!("{l}\n")));
            if let Some(note) = crate::index_note::refresh_note(&lib, &place) {
                text.push_str(&note);
                text.push('\n');
            }
            let data = json!({
                "id": c.id,
                "record": c.record,
                "sha256": c.sha256,
                "text_path": c.text_path,
                "citable": c.citable.is_ok(),
                "reason": c.citable.as_ref().err(),
                "version_note": c.version_note,
                "stated": c.stated,
                "summary_only": summary_only,
            });
            match c.citable {
                Ok(()) => Outcome { code: 0, text, verdict: format!("captured as s-{}", c.id), next: format!("cite it as [s-{}], then run `delphi check <page>`", c.id), data, word: None, exact: false },
                Err(_) if c.sha256.is_none() => Outcome {
                    code: 1,
                    text,
                    verdict: format!("capture failed; the record s-{} says why", c.id),
                    next: match url {
                        Some(u) => format!("use a guarded raw-fetch tool to save the page, then run `delphi capture <file> --address {}`", crate::capture::shell_quote(u)),
                        _ => "hand over a text or HTML file: `delphi capture <file> --address <url>`".into(),
                    },
                    data,
                    word: None,
                    exact: false,
                },
                Err(_) => Outcome { code: 0, text, verdict: format!("captured as s-{}, not citable", c.id), next: "find a copy of the page with its text and capture that".into(), data, word: Some("noted"), exact: false },
            }
        }
    }
}

fn status_cmd(ctx: &Ctx) -> Outcome {
    use crate::status;
    if let Some(event) = &ctx.hook {
        let host = match hook_host(ctx) {
            Ok(host) => host,
            Err(_) => {
                return hook_outcome(1, String::new(), "no such status hook: use --hook session-start, with --host claude-code, copilot or antigravity (HOST-1)".into());
            }
        };
        let speak = match event.as_str() {
            "session-start" => status::start,
            "session-start-more" => status::start_more,
            _ => return hook_outcome(1, String::new(), "no such status hook: use --hook session-start or session-start-more (HOST-1)".into()),
        };
        let Ok(mut input) = crate::host::input(host, &ctx.stdin) else {
            return hook_outcome(0, String::new(), "the hook input is not JSON; nothing said".into());
        };
        if input["cwd"].as_str().is_none_or(str::is_empty) {
            if let Some(dir) = &ctx.repo {
                input["cwd"] = json!(dir);
            }
        }
        let lib_place = if crate::host::is_root(host, &input) {
            input["cwd"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .and_then(|dir| library_and_place(ctx, &dir).ok())
        } else {
            None
        };
        let out = speak(host, &input, &names(ctx).team(), lib_place.as_ref().map(|(l, p)| (l, p)), release(ctx).ok().map(|r| r.dir));
        let verdict = if out.is_empty() { String::new() } else { format!("the {event} hook spoke") };
        return hook_outcome(0, out, verdict);
    }
    if !ctx.args.is_empty() {
        return fail(2, "status takes no words", "run `delphi status [--repo <dir>]`");
    }
    let dir = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    if !dir.is_dir() {
        return fail(2, format!("no directory at {}", dir.display()), "pass an existing folder with --repo <dir>");
    }
    let (lib, place) = match library_and_place(ctx, &dir) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "configure the library or fix `.local/projects.toml`"),
    };
    let organisation = crate::organisation::applying(&lib.root, release(ctx).ok().map(|r| r.dir), &place);
    match status::collect(&dir, &lib, place).map(|r| r.with_organisation(&organisation)) {
        Ok(r) => Outcome { code: 0, text: format!("{}{}\n", r.text(status::TEXT), crate::update::status_line(ctx)), verdict: r.line(), next: r.next(), data: r.json(), word: r.noted().then_some("noted"), exact: false },
        Err(e) => fail(2, e, "pass an existing folder with --repo <dir>"),
    }
}

fn mcp_cmd(_: &Ctx) -> Outcome {
    // `main` serves before the table is consulted; reaching here means it was typed at a terminal, or asked for in-process.
    fail(2, "a host starts this server and talks to it; typed by hand it does nothing", "open a session in a host that has the plugin")
}

fn quota_cmd(ctx: &Ctx) -> Outcome {
    crate::quota::run_command(ctx.host.as_deref(), ctx.probe, ctx.at, &ctx.args)
}

/// Whose spec is read, and the line that says so: the folder `--release-dir` names, else the project this runs in, else the release.
fn spec_root(ctx: &Ctx) -> Result<(PathBuf, String), String> {
    let here = ctx.repo.clone().map_or_else(std::env::current_dir, Ok).and_then(|d| d.canonicalize()).map_err(|e| format!("cannot read this folder: {e}"))?;
    // Not past the project's edge: the folder with its project file, or the top of its repository.
    let edge = |d: &Path| d.join(crate::project::FILE).exists() || d.join(".git").exists();
    let top = here.ancestors().find(|d| d.join(crate::spec::SOURCE).is_file() || edge(d));
    let project = top.filter(|d| d.join(crate::spec::SOURCE).is_file());
    let (root, note) = match (&ctx.release, project) {
        (Some(dir), _) => (dir.clone(), ""),
        (None, Some(dir)) => (dir.to_path_buf(), ""),
        _ => (release(ctx)?.dir, " (the release's: this project has no spec of its own)"),
    };
    let from = format!("source: {}{note}\n", crate::status::clean(&root.join(crate::spec::SOURCE).to_string_lossy()));
    Ok((root, from))
}

fn spec_cmd(ctx: &Ctx) -> Outcome {
    use crate::spec;
    if ctx.args.first().map(String::as_str) == Some("review") {
        return crate::review::run(ctx);
    }
    let (root, from) = match spec_root(ctx) {
        Ok(found) => found,
        Err(e) => return fail(2, e, "run it in a project that has spec/CORE.md, or pass --release-dir <dir>"),
    };
    match ctx.args.first().map(String::as_str) {
        Some("compile") => {
            let source = match std::fs::read_to_string(root.join(spec::SOURCE)) {
                Ok(t) => t,
                Err(e) => {
                    return fail(2, format!("cannot read {}: {}", spec::SOURCE, e), "pass --release-dir <repository root>");
                }
            };
            let dirs = spec::test_dirs(&root);
            let ix = spec::compile(&source, &dirs);
            let map = spec::map_json(&ix);
            let path = root.join(spec::MAP);
            if std::fs::create_dir_all(path.parent().unwrap_or(&root)).and_then(|_| std::fs::write(&path, serde_json::to_vec_pretty(&map).unwrap_or_default())).is_err() {
                return fail(2, format!("cannot write {}", path.display()), "check the folder's permissions");
            }
            let built = ix.rules.iter().filter(|r| ix.tests.contains_key(&r.id)).count();
            let line_of = |id: &str| ix.rules.iter().find(|r| r.id == id).map_or(0, |r| r.line);
            let marked = |m: &str| ix.rules.iter().filter(|r| r.is(m)).count();
            let not_built: Vec<&str> = ix.rules.iter().filter(|r| !ix.tests.contains_key(&r.id) && !r.is(spec::GUIDANCE)).map(|r| r.id.as_str()).collect();
            let mut text = from + &format!("rules: {}\nbuilt (a test names them): {}\nnot built: {}\n", ix.rules.len(), built, not_built.len());
            for (n, what) in [(marked(spec::IN_BUILD), "in build, counted above too"), (marked(spec::GUIDANCE), "guidance, which no test can show")] {
                text.push_str(&if n > 0 { format!("{what}: {n}\n") } else { String::new() });
            }
            if !not_built.is_empty() {
                text.push_str(&format!("no test names: {}\n", not_built.join(", ")));
            }
            for (id, around) in &ix.hosts {
                let words: Vec<String> = around.iter().map(|w| format!("\"{w}\"")).collect();
                text.push_str(&format!("{}:{}: GOV-19 noted: {id} holds the name of a host: {}. Fine only if this rule is about that host alone.\n", spec::SOURCE, line_of(id), words.join(", ")));
            }
            let mut faults: Vec<String> = ix.twice.iter().map(|id| format!("{}:{}: GOV-5 failed: {id} has more than one mark: keep one, at the end of its first paragraph or of the whole rule", spec::SOURCE, line_of(id))).collect();
            faults.extend(ix.gone.iter().map(|(id, names)| format!("{}:{}: GOV-5 failed: {id} names {names}, which the spec does not hold", spec::SOURCE, line_of(id))));
            faults.extend(ix.guided.iter().map(|(test, id)| format!("{}:{}: GOV-5 failed: the test `{test}` names {id}, which is marked (guidance): no test names such a rule", spec::SOURCE, line_of(id))));
            text.extend(faults.iter().map(|f| format!("{f}\n")));
            for (id, tagged, _) in &ix.mismatched {
                text.push_str(&format!(
                    "{}:{}: GOV-5 failed: {} is {} but its tag says {}\n",
                    spec::SOURCE,
                    line_of(id),
                    id,
                    if *tagged { "named by a test" } else { "named by no test" },
                    if *tagged { "(not built): remove the tag" } else { "built: add (not built)" }
                ));
            }
            for (test, id) in &ix.unknown {
                text.push_str(&format!("GOV-5 failed: the test `{}` names {}, which the spec does not hold\n", test, id));
            }
            let data = json!({"rules": ix.rules.len(), "built": built, "not_built": not_built, "mismatched": ix.mismatched.iter().map(|(id, tagged, built)| json!({"id": id, "tagged": tagged, "built": built})).collect::<Vec<_>>(), "unknown": ix.unknown.iter().map(|(t, id)| json!({"test": t, "id": id})).collect::<Vec<_>>(), "faults": faults, "hosts": ix.hosts.iter().map(|(id, around)| json!({"id": id, "around": around})).collect::<Vec<_>>(), "map": spec::MAP});
            let bad = ix.mismatched.len() + ix.unknown.len() + faults.len();
            Outcome {
                code: if bad > 0 { 1 } else { 0 },
                text,
                verdict: if bad > 0 {
                    format!("the spec is refused: {} tags differ from the tests, {} tests name unknown ids, {} other faults; map written", ix.mismatched.len(), ix.unknown.len(), faults.len())
                } else {
                    format!("{} rules, {} built; map written", ix.rules.len(), built)
                },
                next: if bad > 0 { "the architect mends spec/CORE.md where a line above says so, then run `delphi spec compile`".into() } else { "run `delphi spec show <rule-id> --for <task>`".into() },
                data,
                word: None,
                exact: false,
            }
        }
        Some("show") => {
            let Some(want) = ctx.args.get(1) else {
                return fail(2, "no rule or chapter named", "run `delphi spec show <rule-id|chapter>`");
            };
            let map = match spec::load_or_compile_map(&root) {
                Ok(m) => m,
                Err(e) => return fail(2, e, "pass --release-dir <repository root>"),
            };
            let missing = |what: String| fail(2, format!("no {what} in {}", crate::status::clean(&root.join(spec::SOURCE).to_string_lossy())), "run `delphi spec show <chapter>` to list a chapter's rules, or name another spec with `--release-dir <folder>`: the folder of Delphi's release for Delphi's own rules");
            let for_note = ctx.for_task.as_ref().map_or(String::new(), |t| format!(" for \"{}\"", t));
            let upper = want.to_uppercase();
            if upper.contains('-') {
                let source = std::fs::read_to_string(root.join(spec::SOURCE)).unwrap_or_default();
                let (_, rules) = spec::parse(&source);
                return match rules.iter().find(|r| r.id == upper) {
                    Some(r) => Outcome {
                        code: 0,
                        text: format!("{from}{}\n", r.text),
                        verdict: format!("{} printed from the source{}", r.id, for_note),
                        next: "the source decides; the map approves nothing".into(),
                        data: json!({"id": r.id, "text": r.text, "source": root.join(spec::SOURCE)}),
                        word: None,
                        exact: true,
                    },
                    None => missing(format!("rule {upper}")),
                };
            }
            // By its number, or every rule of one prefix under the chapters that hold them: a chapter may hold several and a prefix be in two.
            let prefix = format!("{upper}-");
            let mut chapters = Vec::new();
            for c in map["chapters"].as_array().into_iter().flatten() {
                let numbered = c["n"].as_u64().is_some_and(|n| n.to_string() == *want);
                let rules: Vec<&Value> = c["rules"].as_array().into_iter().flatten().filter(|r| numbered || r["id"].as_str().is_some_and(|id| id.starts_with(&prefix))).collect();
                if numbered || !rules.is_empty() {
                    chapters.push(json!({"n": c["n"], "title": c["title"], "rules": rules}));
                }
            }
            if chapters.is_empty() {
                return missing(format!("chapter or prefix {}", crate::status::clean(want)));
            }
            let mut text = from.clone();
            for c in &chapters {
                text.push_str(&format!("{}\n", c["title"].as_str().unwrap_or("")));
                for r in c["rules"].as_array().into_iter().flatten() {
                    text.push_str(&format!("  {} ({}) {} [{}]\n", r["id"].as_str().unwrap_or(""), r["version"].as_str().unwrap_or(""), r["summary"].as_str().unwrap_or(""), r["mark"].as_str().or(r["state"].as_str()).unwrap_or("")));
                }
            }
            Outcome { code: 0, text, verdict: format!("chapter map printed{}", for_note), next: "run `delphi spec show <rule-id>` for one rule's source text".into(), data: json!({"chapters": chapters}), word: None, exact: false }
        }
        _ => fail(2, "unknown spec command", "run `delphi help spec`"),
    }
}

/// GOV-8's working ceiling, kept for reference. The operator suspended the caps (APPROVALS.md, 9b7bc24), so `lines` enforces a
/// ceiling only when `--ceiling` is given.
pub const LINE_CEILING: usize = 60_000;

/// Lines of Rust per crate under `<root>/crates`, tests included, `target/` left out.
pub fn count_lines(root: &Path) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(root.join("crates")) else {
        return out;
    };
    let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.join("Cargo.toml").is_file()).collect();
    dirs.sort();
    for d in dirs {
        let mut n = 0usize;
        for e in walkdir::WalkDir::new(&d).into_iter().filter_entry(|e| e.file_name() != "target").flatten() {
            if e.file_type().is_file() && e.path().extension().is_some_and(|x| x == "rs") {
                crate::wait::file_read();
                n += std::fs::read(e.path()).map(|b| b.iter().filter(|c| **c == b'\n').count()).unwrap_or(0);
            }
        }
        out.push((d.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(), n));
    }
    out
}

fn lines_cmd(ctx: &Ctx) -> Outcome {
    let root = match release(ctx) {
        Ok(r) => r.dir,
        Err(e) => return fail(2, e, "pass --release-dir <dir>"),
    };
    let counts = count_lines(&root);
    if counts.is_empty() {
        return fail(2, format!("no crates under {}", root.join("crates").display()), "pass --release-dir <repository root>");
    }
    let total: usize = counts.iter().map(|(_, n)| n).sum();
    let mut text: String = counts.iter().map(|(c, n)| format!("{:<18} {:>8}\n", c, n)).collect();
    text.push_str(&format!("{:<18} {:>8}\n", "total", total));
    let crates: Vec<Value> = counts.iter().map(|(c, n)| json!({"crate": c, "lines": n})).collect();
    let Some(ceiling) = ctx.ceiling else {
        return Outcome {
            code: 0,
            text,
            verdict: format!("{} lines; no ceiling enforced (GOV-8 suspended by the operator; {} was the working figure)", total, LINE_CEILING),
            next: "pass --ceiling <n> to check against a figure".into(),
            data: json!({"crates": crates, "total": total, "ceiling": null}),
            word: Some("noted"),
            exact: false,
        };
    };
    text.push_str(&format!("ceiling            {:>8}\n", ceiling));
    let over = total > ceiling;
    Outcome {
        code: if over { 1 } else { 0 },
        text,
        verdict: if over { format!("{} lines, {} over the ceiling of {} (GOV-8)", total, total - ceiling, ceiling) } else { format!("{} lines, within the ceiling of {}", total, ceiling) },
        next: if over { "going over takes the operator's words".into() } else { "nothing".into() },
        data: json!({"crates": crates, "total": total, "ceiling": ceiling}),
        word: None,
        exact: false,
    }
}

/// The settings file (ARCH-8): `<home>/config.toml` under an override, else the user's configuration directory.
pub fn config_path(ctx: &Ctx) -> Option<PathBuf> {
    delphi_guard::share_check::config_path(ctx.home.as_deref())
}

/// What is said when no library is set up at all, unlike one that cannot be read.
pub(crate) const NO_LIBRARY: &str = "no configuration directory is available; pass --home <dir> or --library <dir>";

/// The library root (LIB-3) and its project classification at `folder`.
pub(crate) fn library_and_place(ctx: &Ctx, folder: &Path) -> Result<(Library, crate::project::Place), String> {
    let mut lib = library_root(ctx)?;
    if lib.root.exists() && !lib.root.is_dir() {
        return Err(format!("library path {} is not a directory", lib.root.display()));
    }
    if let Err(e) = std::fs::read_dir(&lib.root).map(|_| ()).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }) {
        return Err(format!("cannot read library {}: {e}", lib.root.display()));
    }
    lib.refuse_flat_records()?;
    let place = crate::project::find(&lib.root, folder)?;
    lib.fill_from_place(&place)?;
    Ok((lib, place))
}

/// The library root (LIB-3), resolved for `folder`.
pub fn library_at(ctx: &Ctx, folder: &Path) -> Result<Library, String> {
    library_and_place(ctx, folder).map(|(lib, _)| lib)
}

/// The library root (LIB-3): `--library`, else `library` in the settings file, else `<home>/library` under a home override.
pub fn library(ctx: &Ctx) -> Result<Library, String> {
    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    library_at(ctx, &folder)
}

pub(crate) fn library_root(ctx: &Ctx) -> Result<Library, String> {
    if let Some(l) = &ctx.library {
        return Ok(Library::new(l.clone()));
    }
    let cfg = config_path(ctx);
    if let Some(path) = &cfg {
        if path.exists() {
            let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
            let table: toml::Table = text.parse().map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
            if let Some(v) = table.get("library") {
                let l = v.as_str().ok_or_else(|| format!("cannot read {}: `library` must be text", path.display()))?;
                let p = PathBuf::from(l);
                let p = if p.is_relative() { path.parent().map(|d| d.join(&p)).unwrap_or(p) } else { p };
                return Ok(Library::new(p));
            }
        }
    }
    if let Some(h) = &ctx.home {
        return Ok(Library::new(h.join("library")));
    }
    if let Some(path) = cfg {
        if let Some(home) = path.parent() {
            return Ok(Library::new(home.join("library")));
        }
    }
    Err(NO_LIBRARY.into())
}

fn findings_outcome(findings: Vec<check::Finding>, next: String) -> Outcome {
    let (verdict, word, code) = check::verdict(&findings);
    let text: String = findings.iter().map(|f| f.line_text() + "\n").collect();
    let data = json!({"findings": findings.iter().map(check::Finding::to_json).collect::<Vec<_>>()});
    let next = if word == "ok" { "citations, quotes and numbers are all this looks at; a reader who did not write it judges whether the sources support it".to_string() } else { next };
    Outcome { code, text, verdict, next, data, word: Some(word), exact: false }
}

/// Whether a text is checked as an answer: when asked to, or when it has no frontmatter and points at files or has a claims list (CHK-13).
pub(crate) fn is_answer(ctx: &Ctx, text: &str) -> bool {
    ctx.answer || (frontmatter::split(text).0.fields.is_empty() && (answer::looks_like_answer(text) || text.to_lowercase().contains("[source:")))
}

/// Where `check` looks for what the file at `path` names.
pub(crate) fn with_known<T>(ctx: &Ctx, lib: Option<&Library>, path: &Path, f: impl FnOnce(&answer::Known) -> T) -> T {
    let lib = lib.filter(|l| l.root.exists());
    let rel = lib.and_then(|l| library::path_in(&l.root, path));
    let folder = match (lib, &rel) {
        (Some(l), Some(rel)) => crate::findings::folder_of(ctx, l, rel),
        _ => ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from(".")),
    };
    let roots = std::iter::once(folder.as_path()).chain(lib.map(|l| l.root.as_path())).collect();
    f(&answer::Known { roots, library: lib, section: rel.as_deref().and_then(library::section_of) })
}

/// CHK-18: where nothing failed, whether a reader's reply is on file. CHK-20: what there is to note about the sources. Both leave the
/// verdict and the exit code as they are.
fn about_work(ctx: &Ctx, path: &Path, text: &str, findings: Vec<check::Finding>, next: String) -> Outcome {
    // A text that only cites nothing can go out once a reader says so (CHK-23), and the reader needs its fingerprint.
    let whole = !findings.iter().any(check::Finding::wrong);
    let mut out = findings_outcome(findings, next);
    if let Some(line) = crate::sources::line(&crate::sources::of_file(ctx, path, text), &path.display().to_string()) {
        out.text.push_str(&line);
        out.data["sources"] = json!(line.trim_end());
    }
    // LIB-27: a finding that stands as confirmed is not changed; what it lacks by now is said.
    if let Some(note) = library(ctx).ok().and_then(|lib| {
        let rel = library::path_in(&lib.root, path).filter(|r| library::kind_of(r) == Some("findings") && lib.allows(r))?;
        let rec = lib.read(&rel)?;
        let ground = crate::ground::Ground::of_record(&lib, &rec);
        let words = crate::ground::about_words(&ground.of(&rec));
        Some(crate::ground::note_on(&lib, &rec, false).into_iter().chain(ground.lines_of_earlier_texts(&rec)).chain(words).collect::<Vec<_>>()).filter(|n| !n.is_empty())
    }) {
        out.text.extend(note.iter().map(|n| format!("note: {n}\n")));
        out.data["ground"] = json!(note.join("\n"));
    }
    if whole {
        let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
        let held = library_and_place(ctx, &folder).ok();
        let (line, data) = crate::reply::line(held.as_ref().map(|(lib, place)| (lib, place)), path, text.as_bytes(), &with_known(ctx, held.as_ref().map(|(lib, _)| lib), path, |known| check::unread(known, text, is_answer(ctx, text))));
        out.text.push_str(&line);
        out.data["reply"] = data;
    }
    out
}

/// What `check <file>` finds in a text: as an answer, else by the library folder it is in, else as a page. Every note of the strict look
/// is among it.
pub(crate) fn check_text(ctx: &Ctx, lib: Result<&Library, &str>, file: &str, text: &str) -> Result<Vec<check::Finding>, Box<Outcome>> {
    let refuse = |why: String, next: &str| Err(Box::new(fail(2, why, next)));
    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    if is_answer(ctx, text) {
        if !folder.is_dir() {
            return refuse(format!("no repository at {}", folder.display()), "pass --repo <dir>");
        }
        let mut found = answer::check(&folder, lib, file, text);
        for (line, badge) in crate::names::invalid_badges(text) {
            found.push(check::Finding {
                path: file.into(),
                line,
                rule: "ROLE-9",
                level: check::Level::Failed,
                reason: crate::names::invalid_badge_message(&badge),
            });
        }
        return Ok(found);
    }
    let (path, lib) = match lib {
        Ok(l) => (Path::new(file), l),
        Err(e) => return refuse(e.into(), "configure the library, then run check again"),
    };
    let Some(rel) = library::path_in(&lib.root, path) else {
        let (front, body) = frontmatter::split(text);
        let rec = library::Record { rel: file.into(), front, body: body.to_string() };
        let base = path.parent().map(|p| if p.as_os_str().is_empty() { PathBuf::from(".") } else { p.to_path_buf() }).unwrap_or_else(|| PathBuf::from("."));
        return Ok(check::check_page(lib, &folder, None, file, &base, &rec));
    };
    if let Some(sec) = library::section_of(&rel).filter(|sec| !lib.order.iter().any(|s| s == sec)) {
        return refuse(format!("project \"{}\" is separate", lib.project_name(sec)), "run check from its folder");
    }
    check::check_library_file(lib, &crate::findings::folder_of(ctx, lib, &rel), &rel).or_else(|e| refuse(e, "give a readable file"))
}

fn check_cmd(ctx: &Ctx) -> Outcome {
    if ctx.request.is_some() && ctx.draft.is_none() {
        return fail(2, "--request requires --draft <file>", "run `delphi check --draft <file> --request <file>`");
    }
    if ctx.draft.is_some() {
        if !ctx.args.is_empty() {
            return fail(2, "--draft cannot be combined with a subcommand or extra file argument", "run `delphi check --draft <file> [--request <file>]`");
        }
        return crate::draft_check::run(ctx);
    }
    if ctx.args.first().map(String::as_str) == Some("change") {
        return crate::change::run(ctx);
    }
    if ctx.args.first().map(String::as_str) == Some("quote") {
        return moved_quote();
    }
    if ctx.args.first().map(String::as_str) == Some("council") {
        let Some(folder) = ctx.args.get(1) else {
            return fail(2, "no folder given", "run `delphi check council <folder>`");
        };
        return match crate::council::check(Path::new(folder), &library(ctx)) {
            Ok(found) => findings_outcome(found, format!("hand each failed paper back to its seat, then run `delphi check council {folder}`")),
            Err(e) => fail(2, e, "read `delphi skill show council` for the folder's shape"),
        };
    }
    if ctx.args.first().map(String::as_str) == Some("reply") {
        return crate::reply::run(ctx);
    }
    if ctx.args.first().map(String::as_str) == Some("sources") {
        return crate::sources::run(ctx);
    }
    let Some(file) = ctx.args.first() else {
        return fail(2, "no file given", "run `delphi check <page-or-file>`");
    };
    let path = Path::new(file);
    let text = match std::fs::read_to_string(path) {
        // A byte-order mark is no part of the text: with it the first heading would read as a statement.
        Ok(t) => t.trim_start_matches('\u{feff}').to_string(),
        Err(e) => {
            return fail(2, format!("cannot read {}: {}", file, e), "give a readable file");
        }
    };
    if ctx.finished {
        let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
        let (lib, place) = match library_and_place(ctx, &folder) {
            Ok(pair) => pair,
            Err(e) => return fail(2, e, "configure the library or fix `.local/projects.toml`"),
        };
        return match crate::finished::check(&lib, &place, file, &text) {
            Ok(found) => findings_outcome(found, format!("take each one out, keeping what it says, then run `delphi check {file} --finished`")),
            Err(e) => fail(2, e, "fix or restore `decisions.md`"),
        };
    }
    let lib = library(ctx);
    let findings = match check_text(ctx, lib.as_ref().map_err(String::as_str), file, &text) {
        Ok(found) => crate::numbers::shown(found, ctx.strict),
        Err(out) => return *out,
    };
    if is_answer(ctx, &text) {
        let next = format!("{} then run `delphi check {} --answer`", answer::REVISE, file);
        return about_work(ctx, path, &text, findings, next);
    }
    let has_missing_capture = findings.iter().any(|finding| finding.level == check::Level::Noted && finding.reason.contains("no captured text"));
    let has_missing_quote = findings.iter().any(|finding| finding.level == check::Level::Noted && finding.reason.contains("carries no quote"));
    let action = match (has_missing_capture, has_missing_quote) {
        (true, true) => "capture each uncaptured source and add a quote for each captured source",
        (true, false) => "capture each noted source (`delphi capture <file> --address <url>`)",
        (false, true) => "add a quote from the already captured source to each noted line",
        (false, false) => "fix each failed or noted line",
    };
    // Nobody is to make up a source for a statement that needs none.
    let only_uncited = findings.iter().any(|f| f.level == check::Level::Failed) && !findings.iter().any(check::Finding::wrong);
    let next = if only_uncited { "cite what rests on a source, and leave the rest as it is: a reader who did not write it judges whether it needs one (`delphi skill show fresh-read`)".into() } else { format!("{action}, then run `delphi check {}`", file) };
    let mut out = about_work(ctx, path, &text, findings, next);
    if let Some(n) = lib.ok().map(|l| l.left_out).filter(|n| *n > 0) {
        out.text.push_str(&format!("left out: {n} separate\n"));
        out.data["left_out"] = json!(n);
    }
    out
}

/// The strict look (CHK-24) at the pages of `folder` that are about to leave it. A file that cannot be checked has none.
pub(crate) fn strict_look<'a>(ctx: &Ctx, folder: &Path, files: impl Iterator<Item = &'a String>) -> String {
    let lib = library(ctx);
    let looked: Vec<crate::numbers::Looked> = files
        .filter(|f| crate::final_check::is_markdown(f))
        .filter_map(|f| {
            let file = folder.join(f).display().to_string();
            let text = std::fs::read_to_string(&file).ok()?;
            let findings = check_text(ctx, lib.as_ref().map_err(String::as_str), &file, &text).ok()?;
            Some(crate::numbers::Looked { file, answer: is_answer(ctx, &text), findings })
        })
        .collect();
    crate::numbers::look(&looked)
}

const MAX_NAMED_ELSEWHERE: usize = 4;

fn library_cmd(ctx: &Ctx) -> Outcome {
    if ctx.args.first().map(String::as_str) == Some("health") {
        return crate::library_health::run(ctx);
    }
    if ctx.args.first().map(String::as_str) == Some("read") {
        return crate::reading::run(ctx);
    }
    if ctx.args.first().map(String::as_str) == Some("map") {
        return crate::map::run(ctx);
    }
    if ctx.args.first().map(String::as_str) == Some("made") {
        return crate::made::run(ctx);
    }
    if ctx.args.first().map(String::as_str) == Some("relied-on") {
        return crate::relied_on::run(ctx);
    }
    if ctx.args.first().map(String::as_str) != Some("search") {
        return fail(2, "unknown library command", "run `delphi library search <words>`, `delphi library read <source or file>`, `delphi library map <words or source>`, `delphi library made`, `delphi library relied-on` or `delphi library health`");
    }
    let query = ctx.args[1..].join(" ");
    if query.trim().is_empty() {
        return fail(2, "no words given", "run `delphi library search <words>`");
    }
    let lib = match library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "configure the library"),
    };
    if !lib.root.exists() {
        return Outcome {
            code: 0,
            text: String::new(),
            verdict: "0 files match; the library is empty".into(),
            next: format!("run `mkdir -p {}`", crate::capture::shell_quote(&lib.root.to_string_lossy())),
            data: json!({"query": query, "key": crate::search_marks::KEY_LINE, "hits": []}),
            word: None,
            exact: false,
        };
    }
    let release = match release(ctx) {
        Ok(r) => r,
        Err(e) => return fail(2, e, "pass --release-dir <dir>"),
    };
    let filter = match ctx.project.as_deref() {
        Some(want) => match lib.resolve_project_filter(want) {
            Ok(f) => Some(f),
            Err(e) => return fail(2, e, "pass `--project <id>` with one of the listed ids"),
        },
        None => None,
    };
    let project = match &filter {
        Some(library::ProjectFilter::Visible(id)) => Some(id.as_str()),
        _ => None,
    };
    let core = Some(release.dir.clone());
    let core_dir = core.clone();
    let found = if filter == Some(library::ProjectFilter::Separate) {
        Ok((Vec::new(), Vec::new()))
    } else {
        library::search_with_core(&lib, &query, project, Some(release.dir.clone())).and_then(|mut hits| {
            let near = library::nearest(&lib, &query, project, Some(release.dir), Some(project.unwrap_or(&lib.current)), &mut hits)?;
            Ok((hits, near))
        })
    };
    let (hits, near) = match found {
        Ok(f) => f,
        Err(e) => return fail(2, format!("search could not run: {}", e), "run `delphi cache rebuild`"),
    };
    let total = hits.len();
    let (hits, left_here, left_elsewhere) = library::shortlist(hits, Some(project.unwrap_or(&lib.current)));
    let mut rendered = crate::search_marks::render(&lib, &hits, &query, search_excerpt);
    let mut verdict = format!("{total} files match");
    if left_here + left_elsewhere > 0 {
        rendered.text.push_str(&format!(
            "not shown: {left_here} more in this project, {left_elsewhere} elsewhere. Add a word to narrow it\n"
        ));
        rendered.data["not_shown"] = json!({"here": left_here, "elsewhere": left_elsewhere});
        verdict.push_str(&format!(", {} shown", hits.len()));
    }
    // Kept to one project, a search still says which others hold the words: the fact that changes the answer is often there.
    if let Some(kept) = project {
        let elsewhere = match library::elsewhere(&lib, &query, kept, core) {
            Ok(e) => e,
            Err(e) => return fail(2, format!("search could not run: {}", e), "run `delphi cache rebuild`"),
        };
        if !elsewhere.is_empty() {
            let named: Vec<String> = elsewhere.iter().take(MAX_NAMED_ELSEWHERE).map(|(name, best, n)| format!("{name} ({n}; first: {best})")).collect();
            let more = elsewhere.len().saturating_sub(MAX_NAMED_ELSEWHERE);
            let more = if more > 0 { format!("; and {more} more") } else { String::new() };
            rendered.text.push_str(&format!("also in other projects: {}{more}. Search again without `--project` to see them\n", named.join("; ")));
            rendered.data["elsewhere"] = json!(elsewhere.iter().map(|(name, best, n)| json!({"project": name, "files": n, "first": best})).collect::<Vec<_>>());
        }
    }
    if !near.is_empty() {
        let some = crate::search_marks::render(&lib, &near, &query, search_excerpt);
        let listed = some.text.strip_prefix(crate::search_marks::KEY_LINE).unwrap_or(&some.text).trim_start_matches('\n');
        if hits.is_empty() {
            rendered.text.push_str(&format!("{}\n", crate::search_marks::KEY_LINE));
        }
        rendered.text.push_str(&format!("\nThese hold only some of the words, nearest first:\n{listed}"));
        rendered.data["nearest"] = some.data["hits"].clone();
        verdict.push_str(&format!("; {} hold some of the words", near.len()));
    }
    if lib.left_out > 0 {
        rendered.text.push_str(&format!("left out: {} separate\n", lib.left_out));
        rendered.data["left_out"] = json!(lib.left_out);
    }
    // An empty answer must not pass for "we know nothing": the pages may be in a bundle that is not used now.
    let aside = delphi_layers::installed(&delphi_layers::Stack::new(&lib.root, core_dir)).map(|i| i.aside).unwrap_or_default();
    for (name, why) in &aside {
        rendered.text.push_str(&format!("not searched: the bundle `{name}`: {why}\n"));
    }
    if !aside.is_empty() {
        rendered.data["not_searched"] = json!(aside.iter().map(|(name, why)| json!({"bundle": name, "reason": why})).collect::<Vec<_>>());
        verdict.push_str(&format!("; {} not searched, named above", if aside.len() == 1 { "a bundle".to_string() } else { format!("{} bundles", aside.len()) }));
    }
    let next = if hits.is_empty() && !aside.is_empty() { "do what the \"not searched\" line says, then search again".to_string() } else if hits.is_empty() && near.is_empty() { "try fewer or other words".to_string() } else { "open a path, or run `delphi check <path>`".to_string() };
    Outcome { code: 0, text: rendered.text, verdict, next, data: rendered.data, word: None, exact: false }
}

fn search_excerpt(line: &str, query: &str) -> String {
    let short = crate::markers::short(line);
    let short_lower = short.to_lowercase();
    let missing = query.split_whitespace().map(str::to_lowercase).find(|word| !short_lower.contains(word));
    let Some(word) = missing else { return short };
    let lower = line.to_lowercase();
    let Some(at) = lower.find(&word) else {
        return short;
    };
    let chars: Vec<char> = line.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    // A small letter may be longer or shorter than its capital.
    let mut passed = 0;
    let match_char = line.chars().take_while(|c| { passed += c.to_lowercase().map(char::len_utf8).sum::<usize>(); passed <= at }).count();
    let start = match_char.saturating_sub(20);
    let end = (start + 79).min(chars.len());
    let mut excerpt: String = chars[start..end].iter().collect();
    if start > 0 {
        excerpt.insert(0, '…');
    }
    if end < chars.len() {
        excerpt.push('…');
    }
    excerpt
}

fn project_cmd(ctx: &Ctx) -> Outcome {
    match ctx.args.first().map(String::as_str) {
        Some("start") => project_start(ctx),
        Some("index") => project_index(ctx),
        _ => fail(2, "unknown project command", "run `delphi project start` or `delphi project index`"),
    }
}

fn organisation_line(ctx: &Ctx, lib: &Library, place: &crate::project::Place) -> Option<String> {
    crate::organisation::applying(&lib.root, release(ctx).ok().map(|r| r.dir), place).status_line()
}

fn project_start(ctx: &Ctx) -> Outcome {
    if ctx.args.len() > 1 {
        return fail(2, "project start takes no positional arguments", "run `delphi project start [--name <name>] [--separate]`");
    }
    let mut lib = match library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "configure the library"),
    };
    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let opts = crate::project::StartOptions {
        name: ctx.name.clone(),
        separate: ctx.separate,
        new: ctx.new,
        as_id: ctx.as_id.clone(),
        organisation: ctx.organisation.clone(),
        minimal: ctx.minimal,
    };
    if let Some(name) = opts.organisation.as_deref().filter(|n| *n != crate::project::NO_ORGANISATION) {
        let pins = match delphi_layers::Pins::load(&lib.root) {
            Ok(p) => p,
            Err(e) => return fail(2, format!("{e}; nothing was changed"), format!("correct {}", delphi_layers::pins_path(&lib.root).display())),
        };
        let known = || pins.bundles.iter().filter(|p| !p.package);
        if !known().any(|p| p.name == name) {
            let names: Vec<&str> = known().map(|p| p.name.as_str()).collect();
            let next = if names.is_empty() { "install its file first: `delphi bundle add <file>`".into() } else { format!("give one of these names: {}, none", names.join(", ")) };
            return fail(1, format!("no organisation bundle called `{}` is installed; nothing was changed", crate::status::clean(name)), next);
        }
    }
    match crate::project::start(&lib.root, &folder, &opts) {
        Ok(s) => {
            let mut notes = s.notes;
            let place = crate::project::Place::Known {
                id: s.id.clone(),
                name: s.name.clone(),
                folder: s.folder.clone(),
                separate: s.separate,
            };
            if ctx.minimal {
                if s.folder.join(crate::index_note::FILE).symlink_metadata().is_ok() {
                    notes.push(format!("note: existing {} left unchanged (index_note = false)", crate::index_note::FILE));
                }
            } else if let Err(e) = lib.fill_from_place(&place) {
                notes.push(format!("note: index note could not be updated: {e}"));
            } else if let Some(note) = crate::index_note::refresh_note(&lib, &place) {
                notes.push(note);
            }
            let mut text = format!("project: {} ({})\nfolder: {}\nsection: {}\n", s.name, s.id, s.folder.display(), s.section.display());
            let organisation = organisation_line(ctx, &lib, &place);
            text.extend(organisation.iter().map(|l| format!("{l}\n")));
            for note in &notes {
                text.push_str(note);
                text.push('\n');
            }
            // REV-5: a project that was started or joined gets its dashboard unless `--minimal`; starting again or updating the file makes none.
            let made = (!ctx.minimal && matches!(s.verdict, "project started" | "project joined")).then(|| crate::review::made_by_start(ctx, &lib, &place));
            match &made {
                Some(Ok(path)) => text.push_str(&format!("dashboard: {}\n", path.display())),
                Some(Err(n)) => {
                    let later = "run `delphi spec review --dashboard` once that is settled";
                    match &n.older {
                        Some(path) => text.push_str(&format!("the dashboard was not made again: {}; the one made earlier is {}; {later}\n", n.why, path.display())),
                        None => text.push_str(&format!("no dashboard yet: {}; {later}\n", n.why)),
                    }
                }
                None => {}
            }
            Outcome {
                code: 0,
                text,
                verdict: s.verdict.into(),
                next: "run `delphi library search <words>`".into(),
                data: json!({
                    "id": s.id,
                    "name": s.name,
                    "separate": s.separate,
                    "organisation": organisation,
                    "folder": s.folder,
                    "section": s.section,
                    "file": s.folder.join(crate::project::FILE),
                    "notes": notes,
                    "dashboard": made.as_ref().and_then(|m| match m { Ok(path) => Some(path), Err(n) => n.older.as_ref() }),
                    "dashboard_why": made.as_ref().and_then(|m| m.as_ref().err().map(|n| &n.why)),
                }),
                word: None,
                exact: false,
            }
        }
        Err(r) => fail(2, r.detail, r.next),
    }
}

fn project_index(ctx: &Ctx) -> Outcome {
    if ctx.args.len() > 1 {
        return fail(2, "project index takes no positional arguments", "run `delphi project index`");
    }
    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (lib, place) = match library_and_place(ctx, &folder) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "configure the library"),
    };
    let crate::project::Place::Known { ref id, ref name, folder: ref proj_dir, .. } = place else {
        return fail(2, place.status_line(), place.next());
    };
    if let Err(e) = crate::project::settle(&lib.root, &place) {
        return fail(2, e, "fix or restore `.local/projects.toml` in the library");
    }
    let path = proj_dir.join(crate::index_note::FILE);
    match crate::index_note::refresh(&lib, &place, true) {
        Ok(state @ (crate::index_note::State::Current | crate::index_note::State::Rewritten)) => {
            let mut text = format!("project: {name} ({id})\nindex note: {}\nstate: {}\n", path.display(), state.as_str());
            let disabled = crate::project::index_note_disabled(proj_dir);
            if disabled {
                text.push_str("note: index_note = false remains set; set `index_note = true` or remove the key in .delphi-project to re-enable auto-rewrite\n");
            }
            text.extend(organisation_line(ctx, &lib, &place).map(|l| format!("{l}\n")));
            let verdict = match state {
                crate::index_note::State::Current => format!("index note is current for {name} ({id})"),
                crate::index_note::State::Rewritten => format!("index note rewritten for {name} ({id})"),
                _ => unreachable!(),
            };
            let mut data = json!({"id": id, "name": name, "path": path, "state": state.as_str()});
            if disabled {
                data["index_note"] = json!(false);
            }
            Outcome {
                code: 0,
                text,
                verdict,
                next: "nothing".into(),
                data,
                word: None,
                exact: false,
            }
        }
        Ok(state @ crate::index_note::State::NotDelphis) => Outcome {
            code: 2,
            text: format!("project: {name} ({id})\nindex note: {}\nstate: {}\n", path.display(), state.as_str()),
            verdict: format!("{} was not written by Delphi; left unchanged", path.display()),
            next: format!("move or remove {}, then run `delphi project index`", path.display()),
            data: json!({"id": id, "name": name, "path": path, "state": state.as_str()}),
            word: None,
            exact: false,
        },
        Ok(state @ crate::index_note::State::AnotherLibrary) => Outcome {
            code: 2,
            text: format!("project: {name} ({id})\nindex note: {}\nstate: {}\n", path.display(), state.as_str()),
            verdict: format!("{} belongs to another library; left unchanged", path.display()),
            next: "run `delphi project index`".into(),
            data: json!({"id": id, "name": name, "path": path, "state": state.as_str()}),
            word: None,
            exact: false,
        },
        Ok(crate::index_note::State::Disabled) => unreachable!("forced refresh always runs when index_note = false"),
        Err(e) => fail(2, format!("cannot update index note: {e}"), "check the folder's permissions"),
    }
}

fn cache_cmd(ctx: &Ctx) -> Outcome {
    if ctx.args.first().map(String::as_str) != Some("rebuild") {
        return fail(2, "unknown cache command", "run `delphi cache rebuild`");
    }
    let lib = match library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "configure the library"),
    };
    match lib.rebuild() {
        Ok(index) => {
            let files = index["files"].as_array().map_or(0, |a| a.len());
            let (s, c) = (index["sources"].as_u64().unwrap_or(0), index["citable_sources"].as_u64().unwrap_or(0));
            let text = format!("sources: {}\nsources with citable captured text: {}\nfiles indexed: {}\n", s, c, files);
            Outcome {
                code: 0,
                text,
                verdict: format!("cache rebuilt from {} files", files),
                next: "run `delphi library search <words>`".into(),
                data: json!({"sources": s, "citable_sources": c, "files": files}),
                word: None,
                exact: false,
            }
        }
        Err(e) => fail(2, format!("cache rebuild failed: {}", e), "check the library folder's permissions"),
    }
}

fn ask_cmd(ctx: &Ctx) -> Outcome {
    if ctx.claims.is_some() {
        return fail(2, "ask does not take --claims: with --final, code lists the claims itself", "run `delphi ask --family <other> --final <work>`, or `delphi check reply <reply> --of <file> --claims <list>` for a reply made outside Delphi");
    }
    let Some(family) = &ctx.family else {
        return fail(2, "ask needs --family <other>", "run `delphi ask --family <other> [--final] <work>`");
    };
    let Some(work) = ctx.args.first() else {
        return fail(2, "ask needs a work file", "run `delphi ask --family <other> [--final] <work>`");
    };
    let config = match config_path(ctx) {
        Some(path) => path,
        None => {
            return fail(2, "no configuration directory is available", "pass --home <dir>");
        }
    };
    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (library, place) = match library_and_place(ctx, &folder) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "configure the library"),
    };
    if place.is_unsettled() {
        return fail(2, place.status_line(), place.next());
    }
    if let Err(e) = crate::project::settle(&library.root, &place) {
        return fail(2, e, "fix or restore `.local/projects.toml` in the library");
    }
    if let Err(e) = crate::library_ignore::ensure(&library.root) {
        return fail(2, format!("cannot prepare the library {}: {}", library.root.display(), e), format!("run `mkdir -p {}`", crate::capture::shell_quote(&library.root.to_string_lossy())));
    }
    let mut result = crate::ask::run(crate::ask::Request {
        config,
        library: library.clone(),
        family: family.clone(),
        work: PathBuf::from(work),
        is_final: ctx.is_final,
        place: place.clone(),
        folder,
        stop: ctx.stop.clone(),
    });
    if result.code == 0 || result.data.get("receipt").is_some() {
        if let Some(note) = crate::index_note::refresh_note(&library, &place) {
            result.text.push_str(&note);
            result.text.push('\n');
        }
    }
    Outcome { code: result.code, text: result.text, verdict: result.detail, next: result.next, data: result.data, word: Some(result.word), exact: false }
}

fn import_cmd(ctx: &Ctx) -> Outcome {
    let Some(source) = ctx.args.first() else {
        return fail(2, "no old Delphi directory given", "run `delphi import <old-delphi-dir> --dry-run`");
    };
    if ctx.args.len() != 1 {
        return fail(2, "import takes one old Delphi directory", "run `delphi import <old-delphi-dir> --dry-run`");
    }
    let lib = match library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    match crate::import::import_into(Path::new(source), &lib, ctx.dry_run, &ctx.projects) {
        Ok(report) => {
            let action = if report.dry_run { "would write" } else { "wrote" };
            let mut text: String = report.writes.iter().map(|p| format!("{action}: {p}\n")).collect();
            text.extend(report.projects.iter().map(|p| format!("{}: {} records\n", p.name, p.records)));
            text.extend(report.already.iter().map(|p| format!("already here: {p}\n")));
            text.extend(report.skipped.iter().map(|p| format!("skipped: {p}\n")));
            text.extend(report.notes.iter().map(|n| format!("note: {n}\n")));
            Outcome {
                code: 0,
                text,
                verdict: format!("{} {} files; {} already identical; {} skipped", action, report.writes.len(), report.unchanged, report.skipped.len()),
                next: if report.dry_run { format!("run `delphi import {source}{}` to write them", ctx.projects.iter().map(|p| format!(" --project {}", crate::capture::shell_quote(p))).collect::<String>()) } else { "run `delphi cache rebuild`".into() },
                data: crate::import::report_json(&report),
                word: if report.dry_run { Some("noted") } else { None },
                exact: false,
            }
        }
        Err(e) => fail(2, format!("import failed: {e}"), "fix the named path, project or collision, then run the dry run again"),
    }
}

/// Parse the words after the program name.
pub fn parse_args(argv: &[String]) -> Result<(String, Ctx), String> {
    let mut ctx = Ctx { home: std::env::var_os("DELPHI_NEXT_HOME").filter(|v| !v.is_empty()).map(PathBuf::from), ..Default::default() };
    let mut command: Option<String> = None;
    let mut i = 0;
    while i < argv.len() {
        let a = argv[i].as_str();
        let mut value = |name: &str| -> Result<String, String> {
            i += 1;
            argv.get(i).cloned().ok_or_else(|| format!("{} needs a value", name))
        };
        match a {
            "--json" => ctx.json = true,
            "--given" => ctx.given = Some(value(a)?.parse().map_err(|_| "--given needs the number of an answer".to_string())?),
            "--answer" => ctx.answer = true,
            "--ask" => ctx.ask = Some(value(a)?),
            "--hash" => ctx.hash = Some(value(a)?),
            "--pick" => ctx.pick = Some(value(a)?.parse().map_err(|_| "--pick needs the number of an answer".to_string())?),
            "--staged" => ctx.staged = true,
            "--base" => ctx.base = Some(value(a)?),
            "--home" => ctx.home = Some(PathBuf::from(value(a)?)),
            "--library" => ctx.library = Some(PathBuf::from(value(a)?)),
            "--release-dir" => ctx.release = Some(PathBuf::from(value(a)?)),
            "--origin" => ctx.origin = Some(value(a)?),
            "--repo" => ctx.repo = Some(PathBuf::from(value(a)?)),
            "--project" => {
                ctx.projects.push(value(a)?);
                ctx.project = ctx.projects.last().cloned();
            }
            "--section" => ctx.section = Some(value(a)?),
            "--added" => ctx.added = true,
            "--core" => ctx.core = true,
            // `check change --hook` prints a git hook; elsewhere a host names the event.
            "--hook" if command.as_deref() == Some("check") => ctx.args.push(a.to_string()),
            "--hook" => ctx.hook = Some(value(a)?),
            "--for" => ctx.for_task = Some(value(a)?),
            "--ceiling" => ctx.ceiling = Some(value(a)?.parse().map_err(|_| "--ceiling needs a number".to_string())?),
            "--host" => ctx.host = Some(value(a)?),
            "--security-shaped" => return Err("--security-shaped was removed: every piece of work gets at most two reads (READ-7, GOV-7); run ask without it".into()),
            "--probe" => ctx.probe = true,
            "--at" => {
                let raw = value(a)?;
                let v: f64 = raw.trim_end_matches('%').parse().map_err(|_| "--at needs a percent between 0 and 100".to_string())?;
                if !v.is_finite() || !(0.0..=100.0).contains(&v) {
                    return Err("--at needs a percent between 0 and 100".to_string());
                }
                ctx.at = Some(v);
            }
            "--to" => ctx.to = Some(value(a)?),
            "--subject" => ctx.subject = Some(value(a)?),
            "--body-file" => ctx.body_file = Some(value(a)?),
            "--since" => ctx.since = Some(value(a)?.parse().map_err(|_| "--since needs a sequence number".to_string())?),
            "--timeout" => {
                let given = value(a)?;
                ctx.timeout = match given.parse() {
                    Ok(seconds) => Some(seconds),
                    Err(_) if matches!(command.as_deref(), Some("test") | Some("bundle")) => None,
                    Err(_) => return Err("--timeout needs a number of seconds".into()),
                };
                ctx.timeout_as_given = Some(given);
            }
            "--interval" => ctx.interval = Some(value(a)?.parse().map_err(|_| "--interval needs a number of milliseconds".to_string())?),
            "--mark-read" => ctx.mark_read = true,
            "--all" => ctx.all = true,
            "--message" => ctx.message = Some(value(a)?),
            "--session" => ctx.session = Some(value(a)?),
            "--from" => {
                let given = value(a)?;
                ctx.from = Some(given.clone());
                ctx.from_all.push(given);
            }
            "--not-ours" => ctx.not_ours = true,
            "--cue" => ctx.cue = Some(value(a)?),
            "--role" => ctx.role = Some(value(a)?),
            "--task-file" => ctx.task_file = Some(PathBuf::from(value(a)?)),
            "--path" => ctx.paths.push(value(a)?),
            "--rule" => ctx.rules.push(value(a)?),
            "--family" => ctx.family = Some(value(a)?),
            "--final" => ctx.is_final = true,
            "--name" => ctx.name = Some(value(a)?),
            "--separate" => ctx.separate = true,
            "--minimal" => ctx.minimal = true,
            "--everywhere" => ctx.everywhere = true,
            "--replaces" => ctx.replaces = Some(value(a)?),
            "--question" => ctx.question = Some(value(a)?),
            "--conclusion" => ctx.conclusion = Some(value(a)?),
            "--status" => ctx.status = Some(value(a)?),
            "--evidence" => ctx.evidence.push(value(a)?),
            "--corroborates" => ctx.corroborates.push(value(a)?),
            "--ruled-out" => ctx.ruled_out.push(value(a)?),
            "--title" => ctx.title = Some(value(a)?),
            "--decided" => ctx.decided = Some(value(a)?),
            "--valid-until" => ctx.valid_until = Some(value(a)?),
            "--do" => ctx.parts.push(value(a)?),
            "--standing" => ctx.standing = true,
            "--waiting" => ctx.waiting = true,
            "--owed" => ctx.owed = true,
            "--closed" => ctx.closed = true,
            "--asked" => ctx.asked = Some(value(a)?),
            "--told" => ctx.told = Some(value(a)?),
            "--proof" => ctx.proof.push(value(a)?),
            "--gone" => ctx.gone.push(value(a)?),
            "--stays" => ctx.stays.push(value(a)?),
            "--also-called" => ctx.also_called = Some(value(a)?),
            "--finished" => ctx.finished = true,
            "--strict" => ctx.strict = true,
            "--draft" => ctx.draft = Some(PathBuf::from(value(a)?)),
            "--request" => ctx.request = Some(PathBuf::from(value(a)?)),
            "--of" => ctx.of = Some(PathBuf::from(value(a)?)),
            "--claims" => ctx.claims = Some(PathBuf::from(value(a)?)),
            "--next" => ctx.next_word = Some(value(a)?),
            "--part" => ctx.part = Some(value(a)?.parse().map_err(|_| "--part needs a number".to_string())?),
            "--changed" => ctx.changed = true,
            "--unread" => ctx.unread = true,
            "--original" => ctx.original = Some(value(a)?),
            "--summary-only" => ctx.summary_only = true,
            "--full-text" => ctx.full_text = true,
            "--new" => ctx.new = true,
            "--as" => ctx.as_id = Some(value(a)?),
            "--offered" => ctx.offered = true,
            "--rely" => ctx.rely = Some(value(a)?),
            "--refuse" => ctx.refuse = Some(value(a)?),
            "--organisation" => ctx.organisation = Some(value(a)?),
            "--fingerprint" => ctx.fingerprint = Some(value(a)?),
            "--notes" => ctx.notes = Some(value(a)?),
            "--out" => ctx.out = Some(value(a)?),
            "--text" => ctx.text = true,
            "--mark-seen" if command.as_deref() == Some("overview") => ctx.args.push("--mark-seen".into()),
            "--settings" | "--show" if command.as_deref() == Some("setup") => ctx.args.push(a.to_string()),
            "--team" | "--remove" if command.as_deref() == Some("share") => {
                ctx.args.push(a.to_string());
                ctx.args.push(value(a)?);
            }
            "--brand" => ctx.brand = Some(value(a)?),
            "--open" => ctx.open = true,
            "--dashboard" => ctx.dashboard = true,
            "--answers" => ctx.answers = Some(value(a)?),
            // The minutes can be left out: the next word is taken only when it is a number.
            "--wait" => {
                let given = argv.get(i + 1).and_then(|w| w.parse().ok());
                i += usize::from(given.is_some());
                ctx.wait = Some(given.unwrap_or(60.0));
            }
            "--address" => ctx.address = Some(value(a)?),
            "--dry-run" => ctx.dry_run = true,
            "--run" => ctx.execute = true,
            "--http-status" => ctx.http_status = Some(value(a)?.parse().map_err(|_| "--http-status needs a number".to_string())?),
            "-h" | "--help" => ctx.help = true,
            "--yes" => ctx.yes = true,
            "--check" => ctx.check = true,
            "--undo" => ctx.undo = true,
            "--back" => ctx.back = true,
            "--version" if command.is_none() => ctx.version = true,
            "--" => {
                ctx.args.extend(argv[i + 1..].iter().cloned());
                break;
            }
            "--work" | "--size" | "--kind" | "--headline" if command.as_deref() == Some("summary") => {
                ctx.args.push(a.to_string());
                ctx.args.push(value(a)?);
            }
            "--wip" | "--planned" | "--remove" | "--major" | "--write" | "--advance-epoch" if command.as_deref() == Some("summary") => {
                ctx.args.push(a.to_string());
            }
            "--id" | "--size" | "--depends" | "--verify" | "--state" | "--note" | "--decision" if command.as_deref() == Some("plan") => {
                ctx.args.push(a.to_string());
                ctx.args.push(value(a)?);
            }
            "--reopen-trigger" | "--falsification-gate" if command.as_deref() == Some("decision") => {
                ctx.args.push(a.to_string());
                ctx.args.push(value(a)?);
            }
            "--ares-receipt" if command.as_deref() == Some("audit-report") => {
                ctx.args.push(a.to_string());
                ctx.args.push(value(a)?);
            }
            "--file" | "--id" if command.as_deref() == Some("ext") => {
                ctx.args.push(a.to_string());
                ctx.args.push(value(a)?);
            }
            "--demo" | "--spec" | "--review" | "--plan" | "--audit-report" if command.as_deref() == Some("handoff") => {
                ctx.args.push(a.to_string());
                ctx.args.push(value(a)?);
            }
            _ if a.starts_with("--") => return Err(format!("unknown option {}", a)),
            _ if command.is_none() => command = Some(a.to_string()),
            _ => ctx.args.push(a.to_string()),
        }
        i += 1;
    }
    Ok((command.unwrap_or_else(|| "help".into()), ctx))
}

/// Run a command line. Returns (stdout, stderr, exit code).
pub fn run(argv: &[String]) -> (String, String, i32) {
    run_until(argv, &Arc::default())
}

/// `run`, for a caller that may give the command up by setting `stop`.
pub fn run_until(argv: &[String], stop: &Arc<AtomicBool>) -> (String, String, i32) {
    let wants_json = argv.iter().any(|a| a == "--json");
    let (name, mut ctx) = match parse_args(argv) {
        Ok(x) => x,
        Err(e) => return render(&fail(2, e, "run `delphi help`"), wants_json),
    };
    ctx.stop = stop.clone();
    if ctx.help {
        let out = if name == "help" { help(&ctx) } else { command_help(&name, &ctx.args) };
        return render(&out, ctx.json);
    }
    if ctx.version {
        let (text, data) = crate::release::version();
        // One line and nothing after it, as people and scripts expect of `--version`.
        return if ctx.json { render(&Outcome { verdict: text.trim_end().into(), next: "nothing".into(), data, ..Default::default() }, true) } else { (text, String::new(), 0) };
    }
    let sub = ctx.args.first().map(String::as_str);
    let hook = ctx.hook.is_some() || (name == "message" && sub == Some("hook"));
    // A reader that `ask` started gets nothing from Delphi, and none of its work is kept (READ-4).
    if hook && std::env::var_os(crate::ask::READER_MARK).is_some_and(|v| !v.is_empty()) {
        return (String::new(), String::new(), 0);
    }
    if hook {
        if std::io::IsTerminal::is_terminal(&std::io::stdin()) {
            return render(&fail(2, "a host starts this hook and gives it its input; typed by hand it does nothing", "run `delphi help`"), ctx.json);
        }
        ctx.stdin = crate::wait::input(4 << 20).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    }
    let running = crate::wait::begin(&name, sub, hook, ctx.json);
    let mut out = match COMMANDS.iter().find(|c| c.name == name) {
        Some(c) => (c.run)(&ctx),
        None => unknown_command(&name),
    };
    out.word = Some(word(&out));
    out.code = running.end(out.code);
    render(&out, ctx.json)
}

pub fn word(out: &Outcome) -> &'static str {
    out.word.unwrap_or(match out.code {
        0 => "ok",
        1 => "failed",
        _ => "error",
    })
}

pub fn render(out: &Outcome, json: bool) -> (String, String, i32) {
    for key in ["verdict", "detail", "next", "exit"] {
        debug_assert!(out.data.get(key).is_none(), "`{key}` in a command's data is one of the fixed fields");
    }
    if json {
        // A command may give another `next` for `--json` in `json_next`, where a word to be met only at the end of a text would stand before it.
        let next = out.data.get("json_next").and_then(Value::as_str).unwrap_or(&out.next);
        let mut obj = json!({"verdict": word(out), "detail": out.verdict, "next": next, "exit": out.code});
        if let (Some(o), Value::Object(d)) = (obj.as_object_mut(), &out.data) {
            for (k, v) in d.iter().filter(|(k, _)| *k != "json_next") {
                o.insert(k.clone(), v.clone());
            }
        }
        return (serde_json::to_string_pretty(&obj).unwrap_or_default() + "\n", String::new(), out.code);
    }
    let tail = format!("verdict: {}: {}\nnext: {}\n", word(out), out.verdict, out.next);
    if out.exact && out.verdict.is_empty() {
        // A resume hook in a project that has not opted in: no output at all (HOST-15).
        (out.text.clone(), String::new(), out.code)
    } else if out.exact {
        (out.text.clone(), tail, out.code)
    } else {
        (format!("{}{}", out.text, tail), String::new(), out.code)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[should_panic(expected = "is one of the fixed fields")]
    fn gov_9_a_commands_own_data_never_takes_the_place_of_a_fixed_field() {
        super::render(&super::Outcome { data: serde_json::json!({"next": []}), ..Default::default() }, true);
    }

    #[test]
    fn lib_5_an_excerpt_shows_the_word_after_letters_that_change_length() {
        for odd in ["\u{130}", "\u{212a}"] {
            let line = format!("{} the readers agreed {}", odd.repeat(100), "x".repeat(100));
            assert!(super::search_excerpt(&line, "readers").contains("the readers agreed"), "{odd}");
        }
    }
}
