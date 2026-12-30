//! Contract tests for the open list and for whether a decision was acted on (LIB-23, LIB-24), with their places in `status` (HOST-13)
//! and at session start (HOST-15). A number after a rule's id is that rule's check.

use delphi_next::status::format_date;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

struct World {
    _t: tempfile::TempDir,
    home: PathBuf,
    lib: PathBuf,
    proj: PathBuf,
    id: String,
}

impl World {
    fn new() -> World {
        let t = tempfile::tempdir().unwrap();
        let base = t.path().canonicalize().unwrap();
        let (home, proj) = (base.join("home"), base.join("harbour"));
        let lib = home.join("library");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&proj).unwrap();
        let mut w = World { _t: t, home, lib, proj, id: String::new() };
        w.id = w.json(&["project", "start", "--name", "Harbour"])["id"].as_str().unwrap().into();
        w
    }

    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
        c.current_dir(dir).env("HOME", "/nonexistent-delphi-home").env("DELPHI_NEXT_HOME", &self.home).env_remove("XDG_CONFIG_HOME").args(args);
        c
    }

    fn at(&self, dir: &Path, args: &[&str]) -> (String, i32) {
        let o = self.command(dir, args).stdin(Stdio::null()).output().unwrap();
        (String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap(), o.status.code().unwrap())
    }

    /// The command's text; it must succeed.
    fn ok(&self, args: &[&str]) -> String {
        let (out, code) = self.at(&self.proj, args);
        assert_eq!(code, 0, "{args:?}: {out}");
        assert!(out.contains("verdict: ") && out.contains("\nnext: "), "{args:?}: {out}");
        out
    }

    /// What it says when it is refused; nothing of the list or the decisions may have changed.
    fn refused(&self, args: &[&str]) -> String {
        let before = (self.open(), self.decisions());
        let (out, code) = self.at(&self.proj, args);
        assert!(code == 1 || code == 2, "{args:?}: {code} {out}");
        assert!(out.contains("verdict: ") && out.contains("\nnext: "), "{args:?}: {out}");
        assert_eq!((self.open(), self.decisions()), before, "{args:?}: {out}");
        out
    }

    fn json(&self, args: &[&str]) -> Value {
        let (out, code) = self.at(&self.proj, &[args, &["--json"]].concat());
        assert_eq!(code, 0, "{args:?}: {out}");
        serde_json::from_str(&out).unwrap()
    }

    fn hook(&self, args: &[&str], payload: &Value) -> (String, String, i32) {
        let mut child = self.command(&self.proj, args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
        let o = child.wait_with_output().unwrap();
        (String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap(), o.status.code().unwrap())
    }

    fn start(&self) -> String {
        let (out, err, code) = self.hook(&["status", "--hook", "session-start", "--host", "claude-code"], &json!({"session_id": "root-1", "cwd": self.proj}));
        assert_eq!(code, 0, "{out}{err}");
        serde_json::from_str::<Value>(&out).unwrap()["hookSpecificOutput"]["additionalContext"].as_str().unwrap().into()
    }

    fn section(&self) -> PathBuf {
        self.lib.join("projects").join(&self.id)
    }

    fn open_path(&self) -> PathBuf {
        self.section().join("open.md")
    }

    fn open(&self) -> String {
        std::fs::read_to_string(self.open_path()).unwrap_or_default()
    }

    fn decisions(&self) -> String {
        std::fs::read_to_string(self.section().join("decisions.md")).unwrap_or_default()
    }

    /// The entry with this id, and the part it is in.
    fn entry(&self, id: &str) -> Value {
        let (open, closed) = (self.json(&["open", "list"]), self.json(&["open", "list", "--closed"]));
        let found: Vec<Value> = ["next_steps", "owed", "waiting"].iter().map(|p| &open[*p]).chain([&closed["closed"]]).flat_map(|l| l.as_array().unwrap()).filter(|e| e["id"] == id).cloned().collect();
        assert_eq!(found.len(), 1, "{id}: {open} {closed}");
        found[0].clone()
    }

    /// The states of the decisions in force, as `status` counts them.
    fn states(&self) -> Value {
        self.json(&["status"])["open"]["decision_states"].clone()
    }

    fn file(&self, rel: &str, text: &str) {
        let path = self.proj.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        let o = Command::new("git").current_dir(&self.proj).args(["-c", "user.name=t", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main", "-c", "core.hooksPath=/dev/null"]).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap().trim().into()
    }
}

fn day(ago: u64) -> String {
    format_date(SystemTime::now() - Duration::from_secs(ago * 86_400))
}

fn states(open: u64, done: u64, standing: u64, none: u64) -> Value {
    json!({"open": open, "done": done, "standing": standing, "none": none})
}

// ---- LIB-23 ----

#[test]
fn lib_23_1_an_entry_stands_in_the_right_part_each_time_with_its_id_and_first_day() {
    let w = World::new();
    let asked = day(9);
    let out = w.ok(&["open", "add", "Which quay do we survey first?", "--waiting", "--asked", &asked, "--from", "notes/quay.md#L4"]);
    assert!(out.starts_with("Added O-1, waiting on the operator: "), "{out}");
    let e = w.entry("O-1");
    assert_eq!((&e["part"], &e["day"], &e["request"], &e["from"], &e["age_days"]), (&json!("waiting"), &json!(asked), &json!("Which quay do we survey first?"), &json!("notes/quay.md#L4"), &json!(9)));

    w.ok(&["open", "state", "O-1", "they chose the north quay", "--owed"]);
    let e = w.entry("O-1");
    assert_eq!((&e["part"], &e["day"], &e["stands"], &e["since"]), (&json!("owed"), &json!(asked), &json!("they chose the north quay"), &json!(day(0))));

    // Without a flag it stays where it is.
    w.ok(&["open", "state", "O-1", "half done"]);
    assert_eq!((&w.entry("O-1")["part"], &w.entry("O-1")["stands"]), (&json!("owed"), &json!("half done")));

    w.ok(&["open", "close", "O-1", "--told", "The north quay is surveyed | see the map"]);
    let e = w.entry("O-1");
    assert_eq!((&e["part"], &e["day"], &e["closed"], &e["told"]), (&json!("closed"), &json!(asked), &json!(day(0)), &json!("The north quay is surveyed | see the map")));

    // One plain list a person can read: four parts in this order, one line an entry.
    let text = w.open();
    let at = |h: &str| text.find(h).unwrap_or_else(|| panic!("{h}: {text}"));
    assert!(at("## Next step") < at("## Owed to the operator") && at("## Owed to the operator") < at("## Waiting on the operator") && at("## Waiting on the operator") < at("## Closed"), "{text}");
    assert!(text.contains(&format!("\n- O-1 ({asked}): Which quay do we survey first? | from: notes/quay.md#L4 | closed: {} | told: ", day(0))), "{text}");

    // A closed entry is not changed, and an unknown one is named.
    assert!(w.refused(&["open", "state", "O-1", "again"]).contains("O-1 is closed"));
    assert!(w.refused(&["open", "close", "O-1", "--told", "x"]).contains("O-1 is closed"));
    assert!(w.refused(&["open", "state", "O-7", "x"]).contains("O-7"));
}

#[test]
fn lib_23_the_next_step_closes_the_one_before() {
    let w = World::new();
    w.ok(&["open", "next", "Measure the slipway, since the rest waits for it"]);
    let out = w.ok(&["open", "next", "Order the pilings"]);
    assert!(out.contains("O-2") && out.contains("O-1"), "{out}");
    let list = w.json(&["open", "list"]);
    assert!(list["next"].as_str().is_some_and(|n| n.contains("delphi open close")), "the fixed line, as in every command: {list}");
    assert_eq!(list["next_steps"].as_array().unwrap().iter().map(|e| &e["request"]).collect::<Vec<_>>(), [&json!("Order the pilings")]);
    assert_eq!(w.entry("O-1")["part"], "closed");
}

#[test]
fn lib_23_the_list_is_oldest_first_with_ages_and_the_days_are_real() {
    let w = World::new();
    w.ok(&["open", "add", "The newer one"]);
    w.ok(&["open", "add", "The older one", "--asked", &day(12)]);
    let out = w.ok(&["open", "list"]);
    assert!(out.find("The older one").unwrap() < out.find("The newer one").unwrap(), "{out}");
    assert!(out.contains("12 days") && out.contains("today"), "{out}");
    let tomorrow = format_date(SystemTime::now() + Duration::from_secs(86_400));
    for bad in ["2023-02-29", "10 Nov", "", &tomorrow] {
        assert!(w.refused(&["open", "add", "x", "--asked", bad]).contains("--asked"), "{bad}");
    }
    assert!(w.refused(&["open", "state", "O-1", "x", "--waiting", "--owed"]).contains("--owed"));
    for bad in [vec!["open", "add"], vec!["open", "add", "  "], vec!["open", "state", "O-1"], vec!["open", "next"], vec!["open", "close"], vec!["open"], vec!["open", "add", "two", "words"]] {
        w.refused(&bad);
    }
}

#[test]
fn lib_23_2_closing_without_a_result_is_refused_and_changes_nothing() {
    let w = World::new();
    w.ok(&["open", "add", "Send the tide table"]);
    for args in [vec!["open", "close", "O-1"], vec!["open", "close", "O-1", "--told", " "], vec!["open", "close", "O-1", "--standing"]] {
        let out = w.refused(&args);
        assert!(out.contains("--told"), "{out}");
    }
    assert_eq!(w.entry("O-1")["part"], "owed");
}

#[test]
fn lib_23_3_a_line_written_by_hand_is_listed_and_kept() {
    let w = World::new();
    w.ok(&["open", "add", "First"]);
    let by_hand = w.open().replace(
        "## Waiting on the operator\n",
        "- Call the pilot | she likes mornings\n  and bring the \"old\" chart\n\n    ask: which berth?\n\nA note of mine.\n\n## Waiting on the operator\n",
    ) + "\n## Ideas\n\nA lighthouse?\n";
    std::fs::write(w.open_path(), &by_hand).unwrap();
    let out = w.ok(&["open", "list"]);
    assert!(out.contains("Call the pilot | she likes mornings") && out.contains("and bring the \"old\" chart") && out.contains("ask: which berth?"), "{out}");
    assert_eq!(w.open(), by_hand, "a list writes nothing");

    // The next save keeps every line; the entry gets the id it needs to be changed or closed.
    w.ok(&["open", "add", "Second"]);
    let text = w.open();
    for line in by_hand.lines().filter(|l| !l.starts_with("- Call")) {
        assert!(text.lines().any(|l| l == line), "{line:?} is gone: {text}");
    }
    assert!(text.contains(&format!("- O-2 ({}): Call the pilot | she likes mornings\n  and bring the \"old\" chart\n\n    ask: which berth?\n", day(0))), "{text}");

    // Its further lines go with it, and unknown parts of a line stay.
    let known = text.replace("First |", "First | colour: red |");
    assert_ne!(known, text);
    std::fs::write(w.open_path(), known).unwrap();
    w.ok(&["open", "state", "O-2", "asked her", "--waiting"]);
    w.ok(&["open", "state", "O-1", "begun"]);
    let text = w.open();
    let waiting = &text[text.find("## Waiting").unwrap()..text.find("## Closed").unwrap()];
    assert!(waiting.contains("  and bring the \"old\" chart\n\n    ask: which berth?\n"), "{text}");
    assert!(text.contains("| colour: red |") && text.contains("A note of mine.") && text.contains("A lighthouse?"), "{text}");
    w.ok(&["open", "close", "O-2", "--told", "She comes on Monday"]);
    assert!(w.open()[w.open().find("## Closed").unwrap()..].contains("    ask: which berth?\n"), "{}", w.open());

    // A list with its headings missing, or with Windows line ends, is still one list.
    std::fs::write(w.open_path(), "- Paint the hull\r\n- Scrape it\r\n").unwrap();
    w.ok(&["open", "add", "Third"]);
    assert_eq!(w.json(&["open", "list"])["owed"].as_array().unwrap().len(), 3, "{}", w.open());
}

#[test]
fn lib_23_4_two_windows_that_add_at_the_same_moment_both_keep_their_entry() {
    let w = World::new();
    let children: Vec<_> = (0..8).map(|n| w.command(&w.proj, &["open", "add", &format!("Request {n}")]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()).collect();
    for mut c in children {
        assert!(c.wait().unwrap().success());
    }
    let list = w.json(&["open", "list"]);
    let owed = list["owed"].as_array().unwrap();
    let set = |key: &str| owed.iter().map(|e| e[key].as_str().unwrap().to_string()).collect::<std::collections::BTreeSet<_>>();
    assert_eq!((owed.len(), set("id").len(), set("request").len()), (8, 8, 8), "{list}");
}

#[test]
fn lib_23_5_share_7_a_word_that_stands_only_in_this_file_leaves_by_no_way() {
    let w = World::new();
    w.ok(&["open", "add", "Buy a zanzibarite anchor"]);
    // On a disk that ignores capitals the operator's own spelling of the name is the same file.
    for name in ["open.md", "Open.md"] {
        let tmp = w.section().join("tmp.md");
        std::fs::rename(w.open_path(), &tmp).unwrap();
        std::fs::rename(&tmp, w.section().join(name)).unwrap();
        w.ok(&["cache", "rebuild"]);
        for args in [vec!["library", "search", "zanzibarite"], vec!["library", "search", "zanzibarite", "--project", &w.id]] {
            let out = w.ok(&args);
            assert!(out.contains("0 files match") && !out.contains("open.md") && !out.contains("anchor"), "{out}");
        }
        assert!(!std::fs::read_to_string(w.lib.join(".cache/index.json")).unwrap_or_default().to_lowercase().contains("open.md"));
        std::fs::rename(w.section().join(name), &tmp).unwrap();
        std::fs::rename(&tmp, w.open_path()).unwrap();
    }
    w.ok(&["project", "index"]);
    assert!(!std::fs::read_to_string(w.proj.join("DELPHI-INDEX.md")).unwrap().contains("zanzibarite"));

    // Neither a bundle nor a package offers it or takes it by name; `share` sends only such a folder.
    let bundle = w.home.join("bundle");
    w.ok(&["bundle", "start", bundle.to_str().unwrap(), "--name", "Port"]);
    let path = format!("projects/{}/open.md", w.id);
    for command in ["bundle", "package"] {
        let folder = w.home.join(command);
        let (listed, _) = w.at(&w.proj, &[command, "take", folder.to_str().unwrap()]);
        assert!(!listed.contains("zanzibarite") && !listed.contains("open.md"), "{listed}");
        for name in ["open.md", "open", &path, "O-1"] {
            let (out, code) = w.at(&w.proj, &[command, "take", folder.to_str().unwrap(), name]);
            assert!(code != 0 && !out.contains("zanzibarite"), "{command} {name}: {out}");
        }
    }

    // Nor does another project see it.
    let other = w.home.join("other");
    std::fs::create_dir_all(&other).unwrap();
    assert_eq!(w.at(&other, &["project", "start", "--name", "Other"]).1, 0);
    for args in [vec!["open", "list"], vec!["status"], vec!["library", "search", "zanzibarite"]] {
        let (out, code) = w.at(&other, &args);
        assert!(code == 0 && !out.contains("anchor"), "{out}");
    }
}

#[test]
fn lib_23_6_chk_26_11_a_workers_call_is_refused_where_the_host_shows_that_it_is_one() {
    let w = World::new();
    let guard = |host: &str, command: &str, worker: bool| {
        let payload = match host {
            "claude-code" => json!({"session_id": "s1", "cwd": w.proj, "tool_name": "Bash", "tool_input": {"command": command}, "agent_id": if worker { json!("a1") } else { Value::Null }}),
            "copilot" => json!({"sessionId": "s1", "cwd": w.proj, "toolName": "bash", "toolArgs": {"command": command}, "parentAgentId": if worker { json!("p1") } else { Value::Null }}),
            _ => json!({"conversationId": if worker { "c2" } else { "c1" }, "rootConversationId": "c1", "cwd": w.proj, "toolCall": {"name": "run_command", "args": {"CommandLine": command}}}),
        };
        let (out, err, code) = w.hook(&["message", "hook", "inbox-guard", "--host", host], &payload);
        match host {
            "claude-code" => code == 2 && err.contains("root session"),
            _ => out.contains("deny") && out.contains("root session"),
        }
    };
    for host in ["claude-code", "copilot", "antigravity"] {
        for command in ["delphi open add 'x'", "cd /tmp && /usr/local/bin/delphi open close O-1 --told y", "delphi --json open next z", "delphi open state O-1 y", "delphi decision save 'x'", "delphi library relied-on --rely a.example --as news", "delphi library relied-on --refuse a.example"] {
            assert!(guard(host, command, true), "{host}: a worker's `{command}` was let through");
            assert!(!guard(host, command, false), "{host}: the root session's `{command}` was refused");
        }
        for command in ["delphi open list", "delphi decision list", "delphi decision save --help", "delphi open add --help", "delphi help open", "git commit -m 'delphi open add is built'", "delphi library search 'open add'", "delphi library relied-on --offered"] {
            assert!(!guard(host, command, true), "{host}: a worker's `{command}` was refused");
        }
    }
}

#[test]
fn lib_23_lib_19_without_a_settled_project_the_commands_say_so_and_write_nothing() {
    let w = World::new();
    w.ok(&["open", "add", "Mine"]);
    let bare = w.home.join("bare");
    let copy = w.home.join("copy");
    for dir in [&bare, &copy] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::copy(w.proj.join(".delphi-project"), copy.join(".delphi-project")).unwrap();
    let before = w.open();
    for (dir, says) in [(&bare, "project: none"), (&copy, "a copy of")] {
        for args in [vec!["open", "add", "x"], vec!["open", "state", "O-1", "x"], vec!["open", "close", "O-1", "--told", "x"], vec!["open", "next", "x"], vec!["open", "list"], vec!["open", "list", "--closed"]] {
            let (out, code) = w.at(dir, &args);
            assert!(code == 2 && out.contains(says) && out.contains("next: ") && !out.contains("Mine"), "{args:?}: {out}");
        }
    }
    assert_eq!(w.open(), before);
    assert!(!w.lib.join("projects/unfiled/open.md").exists());
}

// ---- LIB-24 ----

#[test]
fn lib_24_1_the_old_words_must_be_gone_before_the_entry_closes() {
    let w = World::new();
    w.git(&["init", "-q"]);
    w.file(".gitignore", "ignored.md\n.delphi-project\n");
    w.file("ignored.md", "review page\n");
    w.file("rules.md", "one\nThe review page opens.\nThe Review-page closes.\nA review\n  page over two lines.\n");
    w.file("notes/titles.md", "# Review page\nreview_page\nA preview page is another thing.\n");
    w.file("src/lib.rs", "/// Writes the review\n/// page.\n");
    w.file("history.md", "In May it was called review page.\n");
    std::fs::write(w.proj.join("picture.bin"), b"review page\0\x01").unwrap();
    w.git(&["add", "-A"]);
    w.git(&["commit", "-qm", "start"]);

    // These words hold the old name too, and Delphi writes them into its own index note.
    w.ok(&["decision", "save", "Rename review page to spec review", "--everywhere"]);
    let words = "call it \"spec review\" though please";
    let out = w.ok(&["decision", "save", words, "--gone", "review page"]);
    assert!(out.lines().next().unwrap().ends_with("State: open."), "{out}");
    let e = w.entry("O-1");
    assert_eq!((&e["request"], &e["from"], &e["gone"], &e["part"]), (&json!(words), &json!("D-1"), &json!(["review page"]), &json!("owed")));
    assert_eq!(w.states(), states(1, 0, 1, 0));
    w.ok(&["decision", "save", "Never say review page again", "--standing"]);
    assert!(std::fs::read_to_string(w.proj.join("DELPHI-INDEX.md")).unwrap().contains("review page"));

    let close = ["open", "close", "O-1", "--told", "It is called spec review now", "--proof", "rules.md#L2"];
    let out = w.refused(&close);
    for place in ["rules.md:2", "rules.md:3", "rules.md:4", "notes/titles.md:1", "notes/titles.md:2", "src/lib.rs:1", "history.md:1"] {
        assert!(out.contains(place), "{place}: {out}");
    }
    assert!(out.contains("7 places") && !out.contains("ignored.md") && !out.contains("titles.md:3") && !out.contains("picture.bin"), "{out}");

    w.file("rules.md", "one\nThe spec review opens.\n");
    w.file("notes/titles.md", "# Spec review\nA preview page is another thing.\n");
    w.file("src/lib.rs", "/// Writes the spec review.\n");
    assert!(w.refused(&close).contains("history.md:1"));
    assert!(w.refused(&[&close[..], &["--stays", "history.md"]].concat()).contains("--stays"), "a place that stays needs a reason");
    let out = w.ok(&[&close[..], &["--stays", "history.md#L1: it tells what the name was"]].concat());
    assert!(out.contains("not yet committed"), "{out}");
    let e = w.entry("O-1");
    let head = w.git(&["rev-parse", "HEAD"]);
    assert_eq!((&e["part"], &e["proof"], &e["gone"], &e["stays"]), (&json!("closed"), &json!(["rules.md#L2"]), &json!(["review page"]), &json!(["history.md#L1: it tells what the name was"])));
    assert!(e["commit"].as_str().unwrap().starts_with(&head) && e["commit"].as_str().unwrap().contains("not yet committed"), "{e}");
    assert_eq!(w.states(), states(0, 1, 2, 0));
    // A file of that name that Delphi did not write is searched like any other.
    w.ok(&["open", "add", "Again", "--from", "D-1", "--gone", "review page"]);
    w.file("DELPHI-INDEX.md", "# Mine\nreview page\n");
    let again = w.refused(&["open", "close", "O-3", "--told", "x", "--proof", "rules.md#L2", "--stays", "history.md: history"]);
    assert!(again.contains("DELPHI-INDEX.md:2") && again.contains("1 place"), "{again}");
}

#[test]
fn lib_24_old_words_are_searched_without_git_and_when_given_at_the_close() {
    let w = World::new();
    w.file("a.md", "The QUAY wall\n");
    w.ok(&["open", "add", "Rename the wall"]);
    let close = ["open", "close", "O-1", "--told", "Renamed", "--gone", "quay  wall"];
    assert!(w.refused(&close).contains("a.md:1"));
    assert!(w.refused(&["open", "close", "O-1", "--told", "Renamed", "--stays", "a.md: why"]).contains("--gone"));
    assert!(w.refused(&["open", "close", "O-1", "--told", "x", "--gone", " - "]).contains("--gone"));
    w.file("a.md", "The sea wall\n");
    w.ok(&close);
    assert_eq!(w.entry("O-1")["gone"], json!(["quay  wall"]));
    // Given when it is added, whoever closes it cannot forget them.
    w.ok(&["open", "add", "Rename the sea wall", "--gone", "sea wall"]);
    assert!(w.refused(&["open", "close", "O-2", "--told", "Renamed"]).contains("a.md:1"));
}

#[test]
fn lib_24_2_a_decision_in_three_parts_is_open_until_the_third_is_closed_and_again_when_one_is_added() {
    let w = World::new();
    w.ok(&["decision", "save", "Dredge, light and buoy the channel", "--do", "Dredge it", "--do", "Light it", "--do", "Buoy it", "--decided", &day(3)]);
    let list = w.json(&["open", "list"]);
    assert_eq!(list["owed"].as_array().unwrap().iter().map(|e| (e["request"].as_str().unwrap(), e["from"].as_str().unwrap(), e["day"].as_str().unwrap().to_string())).collect::<Vec<_>>(), [("Dredge it", "D-1", day(3)), ("Light it", "D-1", day(3)), ("Buoy it", "D-1", day(3))]);
    for id in ["O-1", "O-2", "O-3"] {
        assert_eq!(w.states(), states(1, 0, 0, 0), "before {id}");
        w.ok(&["open", "close", id, "--told", "Done", "--proof", "no trace: look at the channel"]);
    }
    assert_eq!(w.states(), states(0, 1, 0, 0));
    w.ok(&["open", "add", "Light the other side too", "--from", "D-1"]);
    assert_eq!(w.states(), states(1, 0, 0, 0));
}

#[test]
fn lib_24_3_a_close_needs_standing_or_a_proof_that_code_finds() {
    let w = World::new();
    w.git(&["init", "-q"]);
    w.file("map.md", "one\ntwo\n");
    w.git(&["add", "map.md"]);
    w.git(&["commit", "-qm", "map"]);
    let head = w.git(&["rev-parse", "HEAD"]);
    w.ok(&["decision", "save", "Draw the map"]);
    w.ok(&["finding", "save", "--question", "Is it drawn?", "--conclusion", "The map is drawn", "--status", "likely", "--evidence", "map.md#L1"]);
    let finding = std::fs::read_dir(w.section().join("findings")).unwrap().flatten().next().unwrap().file_name().into_string().unwrap();
    let reads = w.section().join("reads/abc");
    std::fs::create_dir_all(&reads).unwrap();
    std::fs::write(reads.join("r1-receipt.json"), "{}").unwrap();

    let close = |proof: &str| w.at(&w.proj, &["open", "close", "O-1", "--told", "Drawn", "--proof", proof]);
    assert!(w.refused(&["open", "close", "O-1", "--told", "Drawn"]).contains("--proof"));
    assert!(w.refused(&["open", "close", "O-1", "--proof", "map.md#L1"]).contains("--told"));
    let long = format!("map.md#L1-L{}", 40);
    for nothing in ["map.md", &long, "gone.md#L1", "0123456789abcdef", "no trace:", "no trace: ", "D-1", "D-9", "findings/none.md", "it is done", "../../etc/hosts#L1", "reads/abc/r2-receipt.json", ""] {
        let before = w.open();
        let (out, code) = close(nothing);
        assert!(code != 0 && out.contains("nothing was closed"), "{nothing}: {out}");
        assert_eq!(w.open(), before, "{nothing}");
    }
    // One good proof does not carry a bad one.
    w.refused(&["open", "close", "O-1", "--told", "Drawn", "--proof", "map.md#L1", "--proof", "gone.md#L1"]);

    w.ok(&["decision", "save", "Print the map too", "--standing"]);
    for (n, proof) in ["map.md#L1-L2", &head[..10], &format!("findings/{finding}"), "reads/abc/r1-receipt.json", "D-2", "no trace: the map hangs in the hall"].iter().enumerate() {
        let id = if n == 0 { "O-1".to_string() } else { w.json(&["open", "add", "Again", "--from", "D-1"])["id"].as_str().unwrap().to_string() };
        w.ok(&["open", "close", &id, "--told", "Drawn", "--proof", proof]);
        assert_eq!(w.entry(&id)["part"], "closed", "{proof}");
    }
    let id = w.json(&["open", "add", "A limit", "--from", "D-1"])["id"].as_str().unwrap().to_string();
    w.ok(&["open", "close", &id, "--standing"]);
    assert_eq!(w.states(), states(0, 0, 2, 0));
    assert!(w.ok(&["open", "list", "--closed"]).contains("the map hangs in the hall"));
}

#[test]
fn lib_24_4_lib_21_a_replaced_decision_leaves_nothing_open_and_is_in_no_count() {
    let w = World::new();
    w.ok(&["decision", "save", "Paint and tar the hull", "--do", "Paint it", "--do", "Tar it"]);
    w.ok(&["open", "close", "O-1", "--told", "Painted", "--proof", "no trace: look at it"]);
    w.ok(&["open", "add", "Buy a brush"]);
    let out = w.ok(&["decision", "save", "Tar the hull only", "--replaces", "D-1"]);
    let first = out.lines().next().unwrap();
    assert!(first.starts_with("Saved D-2 for this project (Harbour): \"Tar the hull only\" Replaces D-1.") && first.ends_with("State: open."), "{out}");
    assert!(out.contains("Tar it") && !out.contains("Paint it") && !out.contains("Buy a brush"), "only what was open is printed: {out}");
    let e = w.entry("O-2");
    assert!(e["part"] == "closed" && e["closed"].as_str().unwrap().contains("replaced by D-2"), "{e}");
    assert_eq!(w.entry("O-3")["part"], "owed");
    assert_eq!(w.states(), states(1, 0, 0, 0));
    assert!(w.refused(&["open", "add", "Tar it", "--from", "D-1"]).contains("D-1"));
    assert!(w.refused(&["open", "add", "Tar it", "--from", "D-8"]).contains("D-8"));
}

#[test]
fn lib_24_5_a_save_writes_both_files_or_neither() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::new();
    w.ok(&["decision", "save", "Moor at the east wall"]);
    let mode = |m: u32| std::fs::set_permissions(w.open_path(), std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o444);
    let save = ["decision", "save", "Moor at the \"west\" wall", "--replaces", "D-1", "--do", "Move the boat", "--do", "Tell the pilot"];
    let out = w.refused(&save);
    assert!(out.contains("nothing was saved") && out.contains("Moor at the \"west\" wall"), "{out}");
    w.refused(&["open", "add", "x"]);
    mode(0o644);
    w.ok(&save);
    assert_eq!(w.decisions().matches("Moor at the \"west\" wall").count(), 1);
    assert!(w.decisions().contains("- D-2 (") && w.decisions().contains("replaced by D-2"), "{}", w.decisions());
    let owed = w.json(&["open", "list"])["owed"].clone();
    assert_eq!(owed.as_array().unwrap().iter().map(|e| (&e["request"], &e["from"])).collect::<Vec<_>>(), [(&json!("Move the boat"), &json!("D-2")), (&json!("Tell the pilot"), &json!("D-2"))]);
    assert_eq!(w.entry("O-1")["part"], "closed");

    // The same when something else stands in the list's place.
    let kept = w.open();
    std::fs::remove_file(w.open_path()).unwrap();
    std::fs::create_dir(w.open_path()).unwrap();
    let before = w.decisions();
    let (out, code) = w.at(&w.proj, &["decision", "save", "Sell the boat"]);
    assert!(code != 0 && out.contains("nothing was saved") && out.contains("Sell the boat"), "{out}");
    assert_eq!(w.decisions(), before);
    std::fs::remove_dir(w.open_path()).unwrap();
    std::fs::write(w.open_path(), kept).unwrap();
}

#[test]
fn lib_24_6_a_decision_for_every_project_is_standing_and_has_no_entry() {
    let w = World::new();
    let everywhere = w.lib.join("decisions.md");
    for extra in [vec!["--do", "Write it down"], vec!["--gone", "memo"]] {
        let out = w.refused(&[&["decision", "save", "Always sign the log", "--everywhere"], &extra[..]].concat());
        assert!(out.contains(extra[0]) && !everywhere.exists() && !w.open_path().exists(), "{out}");
    }
    let out = w.ok(&["decision", "save", "Always sign the log", "--everywhere"]);
    assert!(out.lines().next().unwrap().ends_with("State: standing.") && !w.open_path().exists(), "{out}");
    assert_eq!(w.states(), states(0, 0, 1, 0));

    // In a project: `--standing` is closed at once, and the flags that contradict each other are refused.
    let out = w.ok(&["decision", "save", "No lamps after ten", "--standing"]);
    assert!(out.lines().next().unwrap().ends_with("State: standing."), "{out}");
    assert_eq!(w.entry("O-1")["part"], "closed");
    assert_eq!(w.states(), states(0, 0, 2, 0));
    for extra in [vec!["--standing", "--do", "x"], vec!["--standing", "--gone", "x"], vec!["--do", "x", "--do", "y", "--gone", "z"], vec!["--do", " "], vec!["--gone", "-"]] {
        w.refused(&[&["decision", "save", "Something"], &extra[..]].concat());
    }
}

#[test]
fn lib_24_7_no_open_command_changes_a_byte_of_the_decisions() {
    let w = World::new();
    w.ok(&["decision", "save", "Dredge it"]);
    let by_hand = w.decisions().replace("## In force\n", "## In force\n- An old one, typed by hand   \n- D-7: Another\r\n");
    std::fs::write(w.section().join("decisions.md"), &by_hand).unwrap();
    // Decisions without an entry have no state, and the list names them.
    let out = w.ok(&["open", "list"]);
    assert!(out.contains("An old one, typed by hand") && out.contains("D-7"), "{out}");
    assert_eq!(w.states(), states(1, 0, 0, 2));
    w.ok(&["open", "add", "Do the other", "--from", "D-7"]);
    w.ok(&["open", "next", "Begin"]);
    w.ok(&["open", "state", "O-1", "begun", "--waiting"]);
    w.ok(&["open", "close", "O-1", "--told", "Dredged", "--proof", "D-7"]);
    w.ok(&["open", "close", "O-2", "--standing"]);
    w.ok(&["open", "list", "--closed"]);
    w.refused(&["open", "add", "x", "--from", "D-99"]);
    assert_eq!(w.decisions(), by_hand);
    assert_eq!(w.states(), states(0, 1, 1, 1));
}

#[test]
fn lib_24_delphis_own_notes_do_not_hold_up_a_rename() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let mut w = World { _t: t, home: base.join("work/home"), lib: base.join("work/home/library"), proj: base.join("work"), id: String::new() };
    std::fs::create_dir_all(&w.home).unwrap();
    w.id = w.json(&["project", "start", "--name", "Inside"])["id"].as_str().unwrap().into();
    w.ok(&["decision", "save", "Not quay wall but sea wall", "--gone", "quay wall"]);
    w.ok(&["decision", "save", "Never a quay wall", "--everywhere"]);
    let close = ["open", "close", "O-1", "--told", "Renamed", "--proof", "no trace: look at the sign"];
    // Its other records are searched as any file is.
    let page = w.section().join("pages/wall.md");
    std::fs::create_dir_all(page.parent().unwrap()).unwrap();
    std::fs::write(&page, "The quay wall\n").unwrap();
    let out = w.refused(&close);
    assert!(out.contains("pages/wall.md:1") && out.contains("1 place"), "{out}");
    std::fs::write(&page, "The sea wall\n").unwrap();
    w.ok(&close);
    // An index note Delphi did not write is still searched.
    w.ok(&["open", "add", "Again", "--from", "D-1", "--gone", "quay wall"]);
    w.file("DELPHI-INDEX.md", "# Mine\nquay wall\n");
    let out = w.refused(&["open", "close", "O-2", "--told", "x", "--proof", "no trace: look at the sign"]);
    assert!(out.contains("DELPHI-INDEX.md:2") && out.contains("1 place"), "{out}");
}

#[test]
fn lib_23_lib_24_words_that_open_with_one_of_the_lists_own_keys_are_the_request() {
    let w = World::new();
    let words = "from: now on we print on both sides";
    w.ok(&["decision", "save", words]);
    let e = w.entry("O-1");
    assert_eq!((&e["request"], &e["from"]), (&json!(words), &json!("D-1")));
    assert_eq!(w.states(), states(1, 0, 0, 0));
    assert!(w.refused(&["open", "close", "O-1", "--told", "Done"]).contains("--proof"));
    w.ok(&["open", "state", "O-1", "begun"]);
    assert_eq!(w.entry("O-1")["request"], words);
    w.ok(&["decision", "save", "One side", "--replaces", "D-1", "--do", "commit: one change per commit"]);
    assert_eq!((&w.entry("O-1")["part"], &w.entry("O-2")["request"]), (&json!("closed"), &json!("commit: one change per commit")));
    for key in ["stands", "from", "gone", "closed", "told", "proof", "stays", "commit"] {
        let id = w.json(&["open", "add", &format!("{key}: x | {key}: y")])["id"].as_str().unwrap().to_string();
        assert_eq!(w.entry(&id)["request"], format!("{key}: x | {key}: y"));
        // Typed by hand too.
        std::fs::write(w.open_path(), w.open().replace("## Waiting", &format!("- {key}: by hand\n\n## Waiting"))).unwrap();
        assert!(w.ok(&["open", "list"]).contains(&format!("{key}: by hand")));
    }
}

#[test]
fn lib_23_a_long_list_says_first_how_much_there_is_and_last_what_it_left_out() {
    let w = World::new();
    let long = "a long request ".repeat(14);
    let lines = |part: &str, n: usize| (1..=n).map(|i| format!("- O-{i} (2026-01-02): {part} {i} {long}\n")).collect::<String>();
    std::fs::create_dir_all(w.section()).unwrap();
    std::fs::write(w.open_path(), format!("## Owed\n{}", lines("owed", 60))).unwrap();
    std::fs::write(w.section().join("decisions.md"), format!("## In force\n{}", lines("decision", 150).replace("O-", "D-"))).unwrap();
    let check = |args: &[&str], of: usize, first: &str| {
        let out = w.ok(args);
        assert!(out.chars().count() < 30_000, "{}", out.chars().count());
        assert!(out.lines().next().unwrap().starts_with(first), "{out}");
        let shown = out.lines().filter(|l| l.starts_with("- ")).count();
        assert!(shown > 60 && shown < of, "{shown}");
        assert!(out.contains(&format!("\n{} more, not shown: ", of - shown)), "{out}");
        assert!(out.lines().filter(|l| l.starts_with("- ")).all(|l| l.ends_with("a long request")), "an entry was cut: {out}");
    };
    check(&["open", "list"], 210, "0 next steps, 60 owed, 0 waiting, 150 decisions with no state");
    std::fs::write(w.open_path(), format!("## Closed\n{}", lines("closed", 200))).unwrap();
    check(&["open", "list", "--closed"], 200, "200 closed");
}

#[test]
fn lib_23_lib_24_an_error_leaves_nothing_written_so_the_same_command_can_be_run_again() {
    let w = World::new();
    let lock = std::fs::File::create(w.lib.join(".local/projects.lock")).unwrap();
    assert!(delphi_next::wait::lock(&lock, "", Duration::ZERO));
    std::thread::scope(|s| {
        s.spawn(|| {
            let (out, code) = w.at(&w.proj, &["open", "add", "Once"]);
            assert!(code != 0 || w.open().contains("Once"), "{out}");
            assert!(code == 0 || !w.open().contains("Once"), "it failed and still wrote: {out}");
        });
        s.spawn(|| {
            let (out, code) = w.at(&w.proj, &["decision", "save", "Dredge once"]);
            assert!(code == 0 || !w.decisions().contains("Dredge once") && out.contains("nothing was saved") && out.contains("Dredge once"), "it failed and still wrote: {out}");
        });
    });
}

#[test]
fn lib_24_a_decision_closes_with_a_proof_where_git_is_missing() {
    let w = World::new();
    w.file("map.md", "one\nold name\n");
    let bin = w.home.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let without_git = |args: &[&str]| {
        let o = w.command(&w.proj, args).env("PATH", &bin).stdin(Stdio::null()).output().unwrap();
        (String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap(), o.status.code().unwrap())
    };
    let ok = |args: &[&str]| { let (out, code) = without_git(args); assert_eq!(code, 0, "{args:?}: {out}") };
    ok(&["decision", "save", "Draw the map", "--do", "one", "--do", "two", "--do", "three", "--do", "four"]);
    ok(&["open", "close", "O-1", "--told", "x", "--proof", "no trace: look"]);
    ok(&["open", "close", "O-2", "--told", "x", "--proof", "map.md#L1"]);
    // The folder is searched as one without git is.
    let gone = ["open", "close", "O-3", "--told", "x", "--proof", "map.md#L1", "--gone", "old name"];
    assert!(without_git(&gone).0.contains("map.md:2"));
    // As on a Mac without the developer tools: a program that only says so.
    std::fs::write(bin.join("git"), "#!/bin/sh\necho 'xcrun: error: invalid active developer path' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(bin.join("git"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    w.file("map.md", "one\nnew name\n");
    ok(&gone);
    // In a checkout git cannot read, the proof still counts and the commit is unknown; which files are ignored cannot be told.
    std::fs::create_dir(w.proj.join(".git")).unwrap();
    let (out, code) = without_git(&["open", "close", "O-4", "--told", "x", "--proof", "map.md#L1", "--gone", "old name"]);
    assert!(code != 0 && out.contains("git could not be read") && out.contains("nothing was closed"), "{out}");
    ok(&["open", "close", "O-4", "--told", "x", "--proof", "map.md#L1"]);
    std::fs::remove_dir(w.proj.join(".git")).unwrap();
    assert!(w.entry("O-4")["commit"].as_str().unwrap().contains("unknown"));
}

// ---- status and session start ----

#[test]
fn host_13_lib_23_lib_24_status_says_what_is_open_with_ages_and_the_states() {
    let w = World::new();
    let out = w.ok(&["status"]);
    assert!(out.contains("next step: none\n") && out.contains("owed to the operator: 0\n") && out.contains("waiting on the operator: 0\n"), "{out}");
    w.ok(&["open", "next", "Order the pilings"]);
    w.ok(&["open", "add", "Which colour?", "--waiting", "--asked", &day(4)]);
    for n in 0..22 {
        w.ok(&["open", "add", &format!("Request {n}"), "--asked", &day(30 - n)]);
    }
    w.ok(&["decision", "save", "Dredge it"]);
    w.ok(&["decision", "save", "No lamps", "--standing"]);
    let out = w.ok(&["status"]);
    assert!(out.contains("next step (today): Order the pilings\n"), "{out}");
    assert!(out.contains("owed to the operator: 23\n  - O-3 (30 days): Request 0\n") && out.contains("  (3 more left out)\n"), "{out}");
    assert!(out.contains("waiting on the operator: 1\n  - O-2 (4 days): Which colour?\n"), "{out}");
    assert!(out.contains("decisions in force: 1 open, 0 done, 1 standing, 0 without a state\n"), "{out}");
    let v = w.json(&["status"])["open"].clone();
    assert_eq!((&v["owed"]["count"], &v["owed"]["left_out"], &v["waiting"]["count"]), (&json!(23), &json!(3), &json!(1)), "{v}");

    // A list that cannot be read is unknown, never empty.
    std::fs::write(w.open_path(), b"\xff\xfe").unwrap();
    let out = w.ok(&["status"]);
    assert!(out.contains("open list: unknown (") && out.contains("verdict: noted"), "{out}");
    assert!(w.json(&["status"])["open"]["unknown"].is_string());
}

#[test]
fn host_15_an_open_list_that_cannot_be_read_is_said() {
    let w = World::new();
    w.ok(&["decision", "save", "Dredge it"]);
    w.ok(&["decision", "save", "Metric units", "--everywhere"]);
    w.ok(&["open", "next", "Order the pilings"]);
    let said = |start: &str| start.lines().filter(|l| l.contains("could not be read") && l.contains("tell the operator")).count();
    let whole = w.start();
    assert!(said(&whole) == 0 && whole.contains("Order the pilings"), "{whole}");
    let (open, project, everywhere) = (w.open_path(), w.section().join("decisions.md"), w.lib.join("decisions.md"));
    for (path, lost, kept) in [
        (&open, "Order the pilings", ["Dredge it", "Metric units"]),
        (&project, "D-1 (", ["Order the pilings", "Metric units"]),
        (&everywhere, "Metric units", ["Order the pilings", "D-1 ("]),
    ] {
        let was = std::fs::read(path).unwrap();
        std::fs::write(path, b"\xff\xfe").unwrap();
        let start = w.start();
        assert!(start.contains("Delphi is on call") && said(&start) == 1, "{start}");
        assert!(!start.contains(lost) && kept.iter().all(|k| start.contains(k)), "{}: {start}", path.display());
        std::fs::write(path, was).unwrap();
    }
}

#[test]
fn host_15_lib_23_lib_24_the_start_text_holds_the_open_list_in_three_lines() {
    let w = World::new();
    assert!(!w.start().contains("Owed to the operator"), "nothing is open: nothing is said");
    // An old decision alone brings the line that says it has no state.
    std::fs::create_dir_all(w.section()).unwrap();
    std::fs::write(w.section().join("decisions.md"), "# Decisions\n\n## In force\n- D-1 (2026-01-02): \"Old\"\n").unwrap();
    assert!(w.start().contains("1 decision has no state") && w.start().contains("`delphi open list`"), "{}", w.start());

    let long = "A very long request ".repeat(60);
    w.ok(&["open", "next", &long]);
    w.ok(&["open", "add", &format!("OLDEST {long}"), "--asked", &day(40)]);
    w.ok(&["open", "add", "between", "--asked", &day(20)]);
    w.ok(&["decision", "save", &format!("NEWEST {long}")]);
    w.ok(&["open", "add", &format!("QUESTION {long}"), "--waiting", "--asked", &day(6)]);
    w.ok(&["open", "add", &format!("LATER {long}"), "--waiting", "--asked", &day(5)]);
    let text = w.start();
    let block: Vec<&str> = text.lines().skip_while(|l| !l.starts_with("Next step")).take_while(|l| !l.is_empty() && !l.starts_with("other sessions")).collect();
    let whole = block.join("\n");
    assert!(block.len() == 3 && whole.chars().count() <= 700, "{} {whole}", whole.chars().count());
    assert!(block[0].starts_with("Next step (today): A very long"), "{whole}");
    for part in ["Owed to the operator: 3, 1 of them from decisions; 1 decision has no state", "(40 days): OLDEST", "(today): NEWEST"] {
        assert!(block[1].contains(part), "{part}: {whole}");
    }
    for part in ["Waiting on the operator: 2", "(6 days): QUESTION", "(5 days): LATER", "`delphi open list`"] {
        assert!(block[2].contains(part), "{part}: {whole}");
    }
    assert!(text.find("project: Harbour").unwrap() < text.find("Next step").unwrap() && text.find("Next step").unwrap() < text.find(delphi_next::decisions::BLOCK_HEADER).unwrap());
    assert!(!whole.contains("between"));

    // A worker gets none of it.
    let (out, _, _) = w.hook(&["status", "--hook", "session-start", "--host", "claude-code"], &json!({"session_id": "s", "agent_id": "a", "cwd": w.proj}));
    assert_eq!(out, "");
}

#[test]
fn host_15_the_fixed_text_has_at_most_five_lines_and_says_when_to_add() {
    let entry = delphi_next::status::ENTRY.trim_end();
    assert!(entry.lines().count() <= 5);
    for words in ["--decided", "fresh-read", "delphi open add"] {
        assert!(entry.contains(words), "{words}");
    }
}

/// A worker never gets the start text, so the roles that write in a project say it themselves.
#[test]
fn lib_29_host_15_whoever_hands_over_a_document_is_told_to_list_it() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let command = "`delphi library made <path> --as <research|planning|work-output>`";
    assert!(delphi_next::status::ENTRY.contains(command));
    for role in ["builder", "investigator", "orchestrator", "writer"] {
        for file in [format!("roles/{role}/AGENT.md"), format!("plugins/claude-code/agents/{role}.md")] {
            assert!(std::fs::read_to_string(root.join(&file)).unwrap().contains(command), "{file}");
        }
    }
}
