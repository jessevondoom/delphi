//! One table over the whole command list (GOV-9): for each plain command and subcommand, one call with its exit code, its verdict word
//! and what its text holds, and the same under `--json`. A command or subcommand that is added without a row fails the first test: add
//! one line to ROWS. The list comes from the commands' own usage lines.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// (command, its arguments, exit code, verdict word, words its text or verdict holds, one key of its own under `--json`, or "" when it
/// gives none there). `{lib}`, `{work}` and `{t}` are the library, the
/// project's folder and the scratch folder around them. Rows run in this order, all in one world.
type Row = (&'static str, &'static [&'static str], i32, &'static str, &'static str, &'static str);
const ROWS: &[Row] = &[
    ("help", &["help"], 0, "ok", "Usage: delphi <command>", "commands"),
    ("setup", &["setup", "--check"], 1, "failed", "Delphi is not installed here", ""),
    ("update", &["update"], 2, "error", "there is nothing to update", ""),
    ("project start", &["project", "start"], 0, "ok", "project: work (work-", "id"),
    ("project index", &["project", "index"], 0, "ok", "state: current", "state"),
    ("status", &["status"], 0, "ok", "decisions: 0 for this project", "project"),
    ("role list", &["role", "list"], 0, "ok", "(orchestrator, via delphi)", "roles"),
    ("role show", &["role", "show", "scout"], 0, "ok", "# Delphi pack: scout", "text"),
    ("role", &["role", "scout"], 0, "ok", "# Delphi pack: scout", "pack"),
    ("settings show", &["settings", "show"], 0, "ok", "organisation: none is installed", "settings"),
    ("skill list", &["skill", "list"], 0, "ok", "fresh-read", "skills"),
    ("skill show", &["skill", "show", "fresh-read", "--section", "Steps"], 0, "ok", "## Steps", "text"),
    ("skill", &["skill", "fresh-read"], 0, "ok", "name: fresh-read", "text"),
    ("skill find", &["skill", "find", "check", "a", "plan"], 0, "ok", "read: delphi skill show fresh-read", "found"),
    ("skill table", &["skill", "table"], 0, "ok", "rows pass the table check", "rows"),
    ("skill effect", &["skill", "effect", "1"], 0, "noted", "none started", "dry_run"),
    ("capture", &["capture", "{t}/tide.md"], 0, "ok", "citable: yes", "id"),
    ("check", &["check", "{work}/page.md"], 1, "failed", "page.md:5: CHK-5 failed", "findings"),
    ("check sources", &["check", "sources", "{work}/page.md"], 0, "ok", "0 sources, nothing to note", "sources"),
    ("quote", &["quote", "{t}/tide.md", "sixty two minutes"], 2, "error", "https addresses only", "url"),
    ("check council", &["check", "council", "{work}"], 2, "error", "no brief.md", ""),
    ("check reply", &["check", "reply", "{work}/reply.md", "--of", "{work}/page.md"], 2, "error", "nothing was filed", ""),
    ("check change", &["check", "change"], 2, "error", "holds no spec/CORE.md", ""),
    ("lookup", &["lookup", "{work}/page.md"], 0, "ok", "no paper named by an id", "papers"),
    ("test", &["test"], 2, "error", "names no test command", ""),
    ("library search", &["library", "search", "harbour"], 0, "ok", "sources/tide-md-", "hits"),
    ("library relied-on", &["library", "relied-on"], 0, "ok", "4 relied on, 0 never opened", "entries"),
    ("library health", &["library", "health"], 0, "ok", "checked: 1 sources, 0 claims, 0 pages", "counts"),
    ("decision save", &["decision", "save", "we use metres"], 0, "ok", "Saved D-1 for this project", "id"),
    ("decision list", &["decision", "list"], 0, "ok", "\"we use metres\"", "project"),
    ("open add", &["open", "add", "count the boats"], 0, "ok", "Added O-2, owed to the operator", "id"),
    ("open state", &["open", "state", "O-1", "half of them"], 0, "ok", "stands: half of them", "stands"),
    ("open next", &["open", "next", "count the rest"], 0, "ok", "Next step O-3", "id"),
    ("open list", &["open", "list"], 0, "ok", "- O-3 (asked", "owed"),
    ("open answer", &["open", "answer", "O-1", "--hash", "none", "yes"], 2, "error", "nothing was filed", ""),
    ("open close", &["open", "close", "O-2", "--told", "nine boats"], 0, "ok", "told: nine boats", "told"),
    ("finding save", &["finding", "save", "--question", "How late is the tide?", "--conclusion", "Sixty two minutes.", "--status", "likely", "--evidence", "[source: page.md#L1]"], 0, "ok", "(likely, project work)", "path"),
    ("recall record", &["recall", "record", "--from", "{work}/reviews/r.md", "--cue", "Tide times keep their unit"], 0, "ok", "/lessons/", "path"),
    ("recall check", &["recall", "check"], 0, "ok", "still holds", "checked"),
    ("recall brief", &["recall", "brief", "--role", "builder", "--task-file", "{work}/task.md"], 0, "ok", "- origin agent; Tide times keep their unit", "lessons"),
    // Three: the finding's evidence is a document of the project, which is saved as a source (LIB-27), and that source is indexed.
    ("cache rebuild", &["cache", "rebuild"], 0, "ok", "files indexed: 3", "files"),
    ("library read", &["library", "read", "{work}/page.md"], 0, "ok", "part 1 of 1", "part"),
    ("library map", &["library", "map", "harbour"], 0, "ok", "sources hold these words", "sources"),
    ("library made", &["library", "made"], 0, "ok", "", "files"),
    ("import", &["import", "{t}/old", "--dry-run"], 0, "noted", "would write: ", "writes"),
    ("quota", &["quota"], 0, "noted", "0 host(s) read", "hosts"),
    ("ask", &["ask", "--family", "other", "{work}/page.md"], 2, "error", "no second model family is set up", ""),
    ("message sessions", &["message", "sessions"], 2, "error", "no session has registered", ""),
    ("message send", &["message", "send", "--to", "session:none", "--subject", "s", "--body-file", "{work}/task.md"], 2, "error", "no session has registered", ""),
    ("message reply", &["message", "reply", "none", "--subject", "s", "--body-file", "{work}/task.md"], 2, "error", "no session has registered", ""),
    ("message inbox", &["message", "inbox"], 2, "error", "no session has registered", ""),
    ("message wait", &["message", "wait", "--timeout", "1"], 2, "error", "no session has registered", ""),
    ("message show", &["message", "show"], 2, "error", "needs a terminal", ""),
    ("message tombstone", &["message", "tombstone", "--message", "none"], 2, "error", "needs a terminal", ""),
    ("message hook", &["message", "hook", "prompt", "--host", "claude-code"], 0, "ok", "the hook input could not be read", ""),
    ("bundle start", &["bundle", "start", "{t}/bundle", "--name", "Harbour"], 0, "ok", "ready to fill", "folder"),
    ("bundle take", &["bundle", "take", "{t}/bundle"], 0, "ok", "nothing was copied", ""),
    ("bundle make", &["bundle", "make", "{t}/bundle"], 1, "failed", "nothing was written", "problems"),
    ("bundle add", &["bundle", "add", "{t}/none.delphi"], 2, "error", "none.delphi", ""),
    ("bundle remove", &["bundle", "remove", "none"], 1, "failed", "nothing was removed", ""),
    ("bundle tool", &["bundle", "tool", "list"], 0, "ok", "No org-bundle tools", "tools"),
    ("package take", &["package", "take", "{t}/package"], 0, "ok", "nothing was copied", ""),
    ("package make", &["package", "make", "{t}/package"], 2, "error", "is not a folder made by", ""),
    ("share start", &["share", "start", "{t}/none"], 2, "error", "needs --name <team>", ""),
    ("share publish", &["share", "publish"], 2, "error", "no joined team", ""),
    ("share pull", &["share", "pull"], 2, "error", "first pull needs", ""),
    ("share verify", &["share", "verify"], 2, "error", "no joined team", ""),
    ("spec review", &["spec", "review", "--dashboard"], 0, "ok", "reviews/index.html", "dashboard"),
    ("spec compile", &["spec", "compile", "--release-dir", "{t}/release"], 0, "ok", "rules: 1", "rules"),
    ("spec show", &["spec", "show", "GOV-9"], 0, "ok", "**GOV-9 (", "text"),
    ("summary show", &["summary", "show"], 0, "ok", "status board for work-", "board"),
    ("summary headline", &["summary", "headline", "First headline"], 0, "ok", "headline updated: First headline", ""),
    ("summary slice", &["summary", "slice", "--wip", "--work", "One slice", "--size", "S", "--host", "local", "--status", "active"], 0, "ok", "updated slice `One slice`", ""),
    ("summary digest", &["summary", "digest", "Checked one item"], 0, "ok", "added normal digest entry", ""),
    ("summary checkpoint", &["summary", "checkpoint", "--headline", "Milestone"], 0, "ok", "checkpoint saved:", "id"),
    ("summary prune", &["summary", "prune"], 0, "ok", "pruned status board", ""),
    ("summary site-check", &["summary", "site-check", "--path", "{t}/no-site.html"], 2, "error", "no-site.html", ""),
    ("plan show", &["plan", "show"], 0, "ok", "slice(s),", "ready"),
    ("plan propose", &["plan", "propose", "--id", "s1", "--title", "First slice", "--size", "S"], 0, "ok", "proposed slice s1", "approval"),
    ("plan approve", &["plan", "approve", "--id", "s1", "--decision", "approved"], 0, "ok", "set s1 approval to approved", "approval"),
    ("plan status", &["plan", "status", "--id", "s1", "--state", "wip"], 0, "ok", "set s1 status to wip", "status"),
    ("overview", &["overview"], 0, "ok", "overview:", "page"),
    ("audit-report", &["audit-report"], 0, "ok", "Audit report", "fingerprint_sha256"),
    ("ext list", &["ext", "list"], 0, "ok", "pending, 0 vetted", "pending"),
    ("ext stage", &["ext", "stage", "--file", "{t}/no-pointers.json"], 2, "error", "no-pointers.json", ""),
    ("ext verify", &["ext", "verify"], 2, "error", "refuses unpinned local files", ""),
    ("handoff make", &["handoff", "make", "--demo", "{t}/no-demo", "--spec", "{t}/no-spec.md", "--review", "{t}/no-review.html", "--out", "{t}/handoff-out"], 2, "error", "no-demo", ""),
    ("lines", &["lines"], 0, "noted", "delphi-next", "crates"),
    ("mcp", &["mcp"], 2, "error", "a host starts this server", ""),
];

/// The rows above that hold a command to a refusal, or to a list of what could be taken, each with the test that covers its success.
/// "none" is said where there is none.
const SUCCESS_ELSEWHERE: &[(&str, &str)] = &[
    ("setup", "host_12_host_7_setup_shows_the_plan_and_acts_only_on_a_yes_then_installs_through_each_hosts_own_commands"),
    ("update", "host_19_an_update_shows_what_changes_asks_once_and_goes_back_and_forward"),
    ("check", "chk_18_three_lines_and_same_exit"),
    ("quote", "chk_14_chk_4_found_and_not_found_through_capture_and_quote_check"),
    ("check council", "chk_16_round_one_is_sealed_once_whole_and_a_later_change_is_found"),
    ("check reply", "chk_18_three_lines_and_same_exit"),
    ("check change", "chk_17_code_after_its_rule_passes_and_so_do_a_mark_and_a_merge_of_main"),
    ("test", "chk_19_pass_and_fail"),
    ("open answer", "rev_7_6_the_answer_entered_last_holds_and_a_close_names_the_one_acted_on"),
    ("ask", "read_1_read_2_read_3_read_5_read_6_read_8_read_10_each_fake_carrier_writes_findings_and_a_receipt"),
    ("message sessions", "none"),
    ("message send", "msg_2_two_sessions_in_one_plain_project_folder_exchange_a_message"),
    ("message reply", "none"),
    ("message inbox", "msg_2_two_sessions_in_one_plain_project_folder_exchange_a_message"),
    ("message wait", "msg_14_unread_mail_returns_at_once"),
    ("message show", "none"),
    ("message tombstone", "none"),
    ("message hook", "msg_2_two_sessions_in_one_plain_project_folder_exchange_a_message"),
    ("bundle take", "chk_23_what_is_looked_at_and_what_is_left_out"),
    ("bundle make", "arch_5_layer_5_share_6_a_made_file_is_added_elsewhere_and_its_page_is_found"),
    ("bundle add", "arch_5_layer_5_share_6_a_made_file_is_added_elsewhere_and_its_page_is_found"),
    ("bundle remove", "layer_9_remove_shows_what_goes_and_deletes_only_that"),
    ("package take", "chk_23_share_5_share_7_no_terminal_no_option_and_no_setting_gets_round_it"),
    ("package make", "share_13_two_files_come_from_the_same_findings_after_one_yes"),
    ("share start", "share_12_start_creates_first_snapshot_and_a_second_library_joins_pulls_and_verifies"),
    ("share publish", "share_5_share_7_publish_requires_a_terminal_preview_guards_then_signs_and_pushes"),
    ("share pull", "share_1_share_2_share_3_share_4_share_8_pull_pins_and_verifies_a_git_team_without_touching_personal_files"),
    ("share verify", "share_12_start_creates_first_snapshot_and_a_second_library_joins_pulls_and_verifies"),
    ("summary site-check", "none"),
    ("ext stage", "arch_10_ext_list_stage_and_verify_refuses_unpinned_local_file"),
    ("ext verify", "none"),
    ("handoff make", "arch_11_handoff_make_packages_with_manifest_and_refuses_symlink"),
    ("mcp", "host_2_host_6_the_mcp_server_lists_four_tools_and_calls_the_plain_commands"),
];

#[test]
fn gov_9_a_row_that_tests_only_a_refusal_names_the_test_of_its_success_or_says_there_is_none() {
    let tests: String = files(&["crates/delphi-next/tests", "crates/delphi-next/src"], &["rs"]).into_iter().map(|(_, text)| text).collect();
    for (name, _, code, ..) in ROWS.iter().filter(|r| r.2 != 0) {
        assert!(SUCCESS_ELSEWHERE.iter().any(|(n, _)| n == name), "`{name}` is held to exit {code} only: name the test of its success, or none");
    }
    for (name, test) in SUCCESS_ELSEWHERE {
        assert!(ROWS.iter().any(|r| r.0 == *name) && (*test == "none" || tests.contains(&format!("fn {test}()"))), "{name}: no test `{test}`");
    }
}

/// The commands and subcommands the usage lines name: `library search <words>` is `library search`, `message send|reply` is two.
fn named() -> BTreeSet<String> {
    let plain = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !w.starts_with('-');
    let mut all = BTreeSet::new();
    for c in delphi_next::cli::COMMANDS {
        // What stands in brackets are options, and may hold a bar of their own.
        let mut depth = 0;
        let bare: String = c.usage.chars().filter(|ch| {
            depth += i32::from("[(".contains(*ch));
            let out = depth == 0;
            depth -= i32::from("])".contains(*ch));
            out
        }).collect();
        for way in bare.split(" | ") {
            let mut words = way.split_whitespace();
            assert_eq!(words.next(), Some(c.name), "{}: every way in the usage line opens with the command's name: {way}", c.name);
            let subs: Vec<&str> = words.next().unwrap_or("").split('|').collect();
            if subs.iter().all(|s| plain(s)) {
                all.extend(subs.iter().map(|s| format!("{} {s}", c.name)));
            } else {
                all.insert(c.name.to_string());
            }
        }
    }
    all
}

#[test]
fn gov_9_every_command_and_subcommand_has_its_row() {
    let rows: BTreeSet<String> = ROWS.iter().map(|r| r.0.to_string()).collect();
    let named = named();
    assert!(named.contains("library search") && named.contains("message reply") && named.contains("check") && named.contains("mcp"), "{named:?}");
    let missing: Vec<_> = named.difference(&rows).collect();
    assert!(missing.is_empty(), "no row in ROWS for: {missing:?}");
    let gone: Vec<_> = rows.difference(&named).collect();
    assert!(gone.is_empty(), "a row for what no usage line names: {gone:?}");
}

struct World {
    t: tempfile::TempDir,
}

impl World {
    fn new() -> World {
        let w = World { t: tempfile::tempdir().unwrap() };
        let put = |rel: &str, text: &str| {
            let path = w.t.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        ["home", "library"].iter().for_each(|d| std::fs::create_dir_all(w.t.path().join(d)).unwrap());
        put("tide.md", "The harbour tide lags the open coast by sixty two minutes.\n\nThe wall was finished in 1911, after nine years of work by the town and its fishermen.\n\nBoats of more than twelve metres wait outside until the second bell has rung.\n\nThe lamp on the north pier is lit an hour before dusk and put out at dawn.\n");
        put("old/library/sources/bell/meta.json", "{\"title\":\"Bell\",\"address\":\"https://example.org/bell\",\"kind\":\"web\",\"capture_level\":\"full\"}");
        put("old/library/sources/bell/source.md", "The second bell rings at noon.\n");
        put("work/page.md", "---\ntitle: Tides\n---\n\nThe harbour wall was finished in 1911.\n");
        put("work/reply.md", "Nothing is wrong.\n");
        put("work/task.md", "Write the tide times.\n");
        put("work/reviews/r.md", "---\nkind: writing-review\n---\nThe times had no unit.\n");
        put("release/spec/CORE.md", "# Core\n\n**AAA-1 (v0) One rule.** Words. (not built)\n");
        let git = |args: &[&str]| assert!(Command::new("/usr/bin/git").args(["-c", "user.name=T", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"]).args(args).current_dir(w.t.path().join("work")).stdout(Stdio::null()).status().unwrap().success());
        git(&["init", "-q", "-b", "main"]);
        git(&["add", "-A"]);
        git(&["commit", "-qm", "start"]);
        w
    }
    /// (stdout, stderr, exit code), with no host on PATH, nothing on standard input and a home of its own.
    fn run(&self, args: &[&str], json: bool) -> (String, String, i32) {
        let at = |d: &str| self.t.path().join(d).to_string_lossy().into_owned();
        let args = args.iter().map(|a| a.replace("{lib}", &at("library")).replace("{work}", &at("work")).replace("{t}", &self.t.path().to_string_lossy()));
        let release: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", at("home"))
            .current_dir(at("work"))
            .arg("--release-dir")
            .arg(release)
            .args(args)
            .args(["--library", &at("library"), "--home", &at("home")])
            .args(json.then_some("--json"))
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
    }
}

/// The exit code a verdict word stands for.
fn fits(word: &str, code: i32) -> bool {
    matches!((word, code), ("ok" | "noted", 0) | ("failed", 1) | ("error", 2))
}

#[test]
fn gov_9_arch_5_each_command_gives_its_text_its_verdict_word_its_next_step_and_its_exit_code() {
    let mut wrong = Vec::new();
    let cache = || std::fs::metadata(root().join(".cache/spec-map.json")).and_then(|m| m.modified()).ok();
    let before = cache();
    for json in [false, true] {
        let w = World::new();
        for (name, args, code, word, holds, key) in ROWS {
            let (out, err, got) = w.run(args, json);
            let mut fault = |what: &str| wrong.push(format!("{name} (json: {json}): {what}; exit {got}\n--- out\n{out}\n--- err\n{err}\n"));
            if got != *code {
                fault(&format!("exit {code} expected"));
            }
            if !fits(word, *code) {
                fault("the row's word and code do not go together");
            }
            if json {
                match serde_json::from_str::<serde_json::Value>(&out) {
                    Ok(v) if v["verdict"] == *word && v["exit"] == *code && v["detail"].is_string() && v["next"].as_str().is_some_and(|n| !n.is_empty()) => {
                        let own = v.as_object().map_or(0, |o| o.len()) - 4;
                        let named = if key.is_empty() { own == 0 } else { !v[*key].is_null() };
                        if !named {
                            fault(&format!("the row names `{key}` as a key of its own"));
                        }
                    }
                    _ => fault(&format!("no object with verdict {word}, detail, next and exit")),
                }
                continue;
            }
            // The two last lines, on standard error where the text itself is to be passed on byte for byte.
            let end = if out.lines().any(|l| l.starts_with("verdict: ")) { &out } else { &err };
            let last: Vec<&str> = end.trim_end().lines().rev().take(2).collect();
            if last.len() < 2 || !last[1].starts_with(&format!("verdict: {word}: ")) || last[0].strip_prefix("next: ").is_none_or(str::is_empty) {
                fault(&format!("it does not end with `verdict: {word}:` and `next:`"));
            }
            if !format!("{out}{err}").contains(holds) {
                fault(&format!("it does not say `{holds}`"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} faults\n{}", wrong.len(), wrong.join("\n"));
    assert_eq!(cache(), before, "a row wrote into this checkout's `.cache`");
}

#[test]
fn gov_9_a_wrong_option_is_refused_with_exit_2_by_every_command() {
    let w = World::new();
    for c in delphi_next::cli::COMMANDS {
        let (out, _, code) = w.run(&[c.name, "--no-such-option"], false);
        assert!(code == 2 && out.contains("verdict: error: unknown option --no-such-option") && out.contains("next: "), "{}: {code} {out}", c.name);
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The files under these places of the release, with one of these endings.
fn files(places: &[&str], endings: &[&str]) -> Vec<(String, String)> {
    let mut all = Vec::new();
    for place in places {
        for e in walkdir::WalkDir::new(root().join(place)).sort_by_file_name().into_iter().flatten().filter(|e| e.file_type().is_file()) {
            if e.path().extension().and_then(|x| x.to_str()).is_some_and(|x| endings.contains(&x)) {
                all.push((e.path().strip_prefix(root()).unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).unwrap_or_default()));
            }
        }
    }
    all
}

/// Each key of the settings file, the rule that names it, and the words it names it with. A key another change adds needs a line here
/// and a rule that names it.
const SETTINGS: &[(&str, &str, &str)] = &[
    ("library", "ARCH-8", "the library path"),
    ("carriers", "ARCH-8", "the carriers"),
    ("review_brand", "REV-4", "`review_brand`"),
    ("theme", "ROLE-9", "`theme`"),
    ("author_family", "READ-1", "`author_family`"),
    ("projects", "SHARE-7", "`[projects.<name>]`"),
];
/// Read by the program and named by no approved rule: another folder with the release's files, for work on Delphi itself.
const UNNAMED: &[&str] = &["release-dir", "release_dir"];

#[test]
fn arch_8_the_settings_file_has_only_the_keys_the_rules_name() {
    // A function that takes the settings file's path and reads TOML from it, and the keys it asks for.
    let mut read = BTreeSet::new();
    let mut places = BTreeSet::new();
    let mut sources = files(&["crates/delphi-next/src", "crates/delphi-guard/src", "crates/delphi-layers/src"], &["rs"]);
    sources.extend(files(&["crates/delphi-core/src/share_check.rs"], &["rs"]));
    for (file, text) in &sources {
        let text = text.split("#[cfg(test)]").next().unwrap();
        for body in text.split("\nfn ").flat_map(|p| p.split("\npub fn ")).flat_map(|p| p.split("\npub(crate) fn ")) {
            let settings = ["config_path(", "p.config", "config: &Path", "fn settings"].iter().any(|w| body.contains(w)) || body.starts_with("settings(path") || body.starts_with("settings_with_env(path");
            if !settings || !body.contains("toml::Table") {
                continue;
            }
            places.insert(file.as_str());
            for opening in ["table.get(\"", "root.get(\"", "t.get(\"", "contains_key(\""] {
                read.extend(body.split(opening).skip(1).filter_map(|r| r.split('"').next()).map(String::from));
            }
        }
    }
    // The keys of one carrier's own table, beside which they stand in `ask`.
    for inner in ["family", "program", "model", "timeout_seconds", "token_ceiling", "effort", "effort_cap", "cache_read_limit"] {
        assert!(read.remove(inner), "`{inner}` of a carrier is no longer read");
    }
    assert_eq!(places.into_iter().collect::<Vec<_>>(), ["crates/delphi-core/src/share_check.rs", "crates/delphi-next/src/ask.rs", "crates/delphi-next/src/brand.rs", "crates/delphi-next/src/cli.rs", "crates/delphi-next/src/settings.rs", "crates/delphi-next/src/setup.rs"], "who reads the settings file");
    let known: BTreeSet<String> = SETTINGS.iter().map(|s| s.0).chain(UNNAMED.iter().copied()).map(String::from).collect();
    let strange: Vec<_> = read.difference(&known).collect();
    assert!(strange.is_empty() && read.contains("library") && read.contains("theme") && read.contains("projects"), "keys no rule names: {strange:?} of {read:?}");
    let spec = std::fs::read_to_string(root().join("spec/CORE.md")).unwrap();
    for (key, rule, words) in SETTINGS {
        assert!(spec.lines().any(|l| l.starts_with(&format!("**{rule} (")) && l.contains(words)), "{rule} does not name `{key}`");
    }
}

/// PURP-4: the phrases the rule names, looked for as they stand. Whether some other sentence says the same in other words is a reader's
/// judgement, and so is whether a claim has its entry in the register.
#[test]
fn purp_4_no_shipped_text_holds_a_phrase_the_rule_forbids() {
    let mut shipped = files(&["README.md", "CHANGES.md", "docs", "roles", "charter", "skills", "plugins", "dashboard", "crates/delphi-next/src", "crates/delphi-fetch/src", "crates/delphi-guard/src", "crates/delphi-layers/src"], &["md", "txt", "toml", "json", "py", "html", "rs"]);
    shipped.push(("the help".into(), delphi_next::cli::COMMANDS.iter().map(|c| format!("{} {}\n", c.usage, c.summary)).collect()));
    assert!(shipped.len() > 100);
    for (file, text) in shipped {
        let text = text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        for phrase in ["validated knowledge base", "improves accuracy", " compounds", "agent more capable", "agents more capable"] {
            assert!(!text.contains(phrase), "{file} says `{phrase}`");
        }
    }
}
