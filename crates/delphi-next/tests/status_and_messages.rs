//! Contract tests for slice 5: `status` across all five project cases and project-scoped mailboxes under `.local/messages/<project-id>/`
//! (HOST-13, LIB-18, LIB-19, MSG-2).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, UNIX_EPOCH};

const ARTICLE: &str = "# The estuary tide\n\nThe tide in the estuary turns later than on the open coast. Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.\n\nThe lag grows in spring, when the river runs high and the channel holds more water.\n";

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
    c.env_remove("DELPHI_NEXT_HOME")
        .env("HOME", "/nonexistent-delphi-home")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("DELPHI_BRIDGE_SOCKET")
        .env_remove("DELPHI_BRIDGE_TOKEN")
        .env_remove("DELPHI_SEAT")
        .env_remove("CLAUDECODE");
    c
}

fn run_in(dir: &Path, args: &[&str]) -> (String, String, i32) {
    let o = bin().current_dir(dir).args(args).output().expect("run delphi");
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn run_hook(home: &Path, args: &[&str], stdin: &str) -> (String, String, i32) {
    let mut child = bin()
        .env("DELPHI_NEXT_HOME", home)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn delphi");
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = child.wait_with_output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn arg(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn start_project(dir: &Path, lib: &Path, extra: &[&str]) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let lib_s = arg(lib);
    let mut args = vec!["project", "start", "--library", &lib_s, "--json"];
    args.extend_from_slice(extra);
    let (out, err, code) = run_in(dir, &args);
    assert_eq!(code, 0, "project start failed: stdout={out} stderr={err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["id"].as_str().unwrap().to_string()
}

fn git(repo: &Path, args: &[&str]) {
    let o = Command::new("git")
        .args(args)
        .current_dir(repo)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.hooksPath")
        .env("GIT_CONFIG_VALUE_0", "/dev/null")
        .output()
        .expect("run git");
    assert!(o.status.success(), "git {}: {}", args.join(" "), String::from_utf8_lossy(&o.stderr));
}

fn git_repo(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.name", "Contract Test"]);
    git(dir, &["config", "user.email", "contract@example.invalid"]);
    std::fs::write(dir.join("README.md"), "# Repo\n").unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", "initial"]);
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    if !dir.exists() {
        return BTreeMap::new();
    }
    walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(e.path()).unwrap()))
        .collect()
}

fn write_timed(path: &Path, content: &str, day_offset_from_2026_01_01: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
    // 2026-01-01T12:00:00Z is (20454 * 86400 + 43200) seconds since UNIX_EPOCH.
    let ts = UNIX_EPOCH + Duration::from_secs((20_454 + day_offset_from_2026_01_01) * 86_400 + 43_200);
    std::fs::File::options().write(true).open(path).unwrap().set_modified(ts).unwrap();
}

// (24) `status` prints the exact line of each of the five cases and writes nothing.
#[test]
fn host_13_lib_18_lib_19_status_prints_exact_line_of_each_five_cases_and_writes_nothing() {
    let own = concat!("Delphi ", env!("CARGO_PKG_VERSION"), ", built from source");
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let lib_s = arg(&lib);

    // Prepare a Known project with 7 records across all five kinds, plus a second project whose records must not be counted.
    let known = t.path().join("brand-refresh");
    let id = start_project(&known, &lib, &["--name", "Brand refresh"]);
    let known_real = known.canonicalize().unwrap();

    let other = t.path().join("other-work");
    let other_id = start_project(&other, &lib, &["--name", "Other work"]);
    write_timed(&lib.join(format!("projects/{other_id}/pages/elsewhere.md")), "# Elsewhere\n", 10);

    let h = delphi_next::library::sha256_hex(ARTICLE.as_bytes());
    std::fs::create_dir_all(lib.join(".captures")).unwrap();
    std::fs::write(lib.join(format!(".captures/{h}.txt")), ARTICLE).unwrap();

    write_timed(
        &lib.join(format!("projects/{id}/sources/good.md")),
        &format!("---\naddress: https://example.org/tide\ntitle: Good tide source\nsha256: {h}\nhttp_status: 200\n---\n"),
        0,
    );
    write_timed(
        &lib.join(format!("projects/{id}/sources/failed.md")),
        "---\naddress: https://example.org/gone\ntitle: Failed source\ncapture: failed\nreason: HTTP 404\n---\n",
        1,
    );
    write_timed(
        &lib.join(format!("projects/{id}/claims/lag.md")),
        "---\nstatement: Tide lags 62 minutes\nsources: [good]\n---\n",
        2,
    );
    write_timed(
        &lib.join(format!("projects/{id}/research/question.md")),
        "---\ntitle: Estuary research\n---\n# Estuary research\n",
        3,
    );
    write_timed(
        &lib.join(format!("projects/{id}/findings/confirmed.md")),
        "---\nquestion: Why?\nconclusion: Confirmed harbour lag\nstatus: confirmed\nevidence:\n  - \"[s-good]\"\n---\n",
        4,
    );
    write_timed(
        &lib.join(format!("projects/{id}/findings/dead-end.md")),
        "---\nquestion: Wind?\nconclusion: Wind hypothesis ruled out\nstatus: ruled_out\nevidence:\n  - \"[s-good]\"\n---\n",
        5,
    );
    write_timed(
        &lib.join(format!("projects/{id}/pages/summary.md")),
        "# Brand summary\n\nSummary text.\n",
        6,
    );
    // An unfiled record for the `None` case.
    write_timed(
        &lib.join("projects/unfiled/pages/loose.md"),
        "# Loose note\n\nSaved outside any project.\n",
        1,
    );

    // 1. Known
    let lib_before = snapshot(&lib);
    let known_before = snapshot(&known);
    let (out, err, code) = run_in(&known, &["status", "--library", &lib_s]);
    assert_eq!(code, 0, "{out}{err}");
    let expected_known = format!(
        "project: Brand refresh ({id})\n\
         folder: {}\n\
         section: {}\n\
         decisions: 0 for this project, 0 for every project\n\
         records: 2 sources (1 citable), 1 claims, 1 research, 2 findings (1 ruled out), 1 pages\n\
         newest:\n\
         - 2026-01-07 page: Brand summary\n\
         - 2026-01-06 finding: Wind hypothesis ruled out\n\
         - 2026-01-05 finding: Confirmed harbour lag\n\
         - 2026-01-04 research: Estuary research\n\
         - 2026-01-03 claim: Tide lags 62 minutes\n\
         - and 2 more\n\
         index note: behind\n\
         next step: none\n\
         owed to the operator: 0\n\
         waiting on the operator: 0\n\
         decisions in force: 0 open, 0 done, 0 standing, 0 without a state\n\
         git: none\n\
         {own}\n\
         verdict: ok: where brand-refresh stands\n\
         next: run `delphi library search <words>`\n",
        known_real.display(),
        lib.join("projects").join(&id).display(),
    );
    assert_eq!(out, expected_known);
    assert_eq!(snapshot(&lib), lib_before, "status must write nothing to the library");
    assert_eq!(snapshot(&known), known_before, "status must write nothing to the project folder");

    // 2. None
    let plain = t.path().join("plain-folder");
    std::fs::create_dir(&plain).unwrap();
    let plain_real = plain.canonicalize().unwrap();
    let plain_before = snapshot(&plain);
    let (out, err, code) = run_in(&plain, &["status", "--library", &lib_s]);
    assert_eq!(code, 0, "{out}{err}");
    let expected_none = format!(
        "project: none; findings and sources saved here go to unfiled\n\
         folder: {}\n\
         section: {}\n\
         decisions: 0 for this project, 0 for every project\n\
         records: 0 sources (0 citable), 0 claims, 0 research, 0 findings (0 ruled out), 1 pages\n\
         newest:\n\
         - 2026-01-02 page: Loose note\n\
         git: none\n\
         {own}\n\
         verdict: noted: where plain-folder stands\n\
         next: run `delphi project start` in the folder this work lives in\n",
        plain_real.display(),
        lib.join("projects/unfiled").display(),
    );
    assert_eq!(out, expected_none);
    assert_eq!(snapshot(&lib), lib_before);
    assert_eq!(snapshot(&plain), plain_before);

    // 3. Copy
    let copy = t.path().join("brand-copy");
    std::fs::create_dir(&copy).unwrap();
    std::fs::copy(known.join(".delphi-project"), copy.join(".delphi-project")).unwrap();
    let copy_real = copy.canonicalize().unwrap();
    let copy_before = snapshot(&copy);
    let (out, err, code) = run_in(&copy, &["status", "--library", &lib_s]);
    assert_eq!(code, 0, "{out}{err}");
    let expected_copy = format!(
        "project: Brand refresh ({id}), a copy of {}; nothing is saved until this is settled\n\
         folder: {}\n\
         section: {}\n\
         decisions: 0 for this project, 0 for every project\n\
         records: 2 sources (1 citable), 1 claims, 1 research, 2 findings (1 ruled out), 1 pages\n\
         newest:\n\
         - 2026-01-07 page: Brand summary\n\
         - 2026-01-06 finding: Wind hypothesis ruled out\n\
         - 2026-01-05 finding: Confirmed harbour lag\n\
         - 2026-01-04 research: Estuary research\n\
         - 2026-01-03 claim: Tide lags 62 minutes\n\
         - and 2 more\n\
         git: none\n\
         {own}\n\
         verdict: noted: where brand-copy stands\n\
         next: ask the operator: the same project, `delphi project start --as {id}`; a new one, `delphi project start --new`\n",
        known_real.display(),
        copy_real.display(),
        lib.join("projects").join(&id).display(),
    );
    assert_eq!(out, expected_copy);
    assert_eq!(snapshot(&lib), lib_before);
    assert_eq!(snapshot(&copy), copy_before);

    // 4. Unknown
    let foreign = t.path().join("foreign-proj");
    std::fs::create_dir(&foreign).unwrap();
    std::fs::write(
        foreign.join(".delphi-project"),
        "id = \"foreign-work-abcdef\"\nname = \"Foreign work\"\nseparate = false\n",
    )
    .unwrap();
    let foreign_real = foreign.canonicalize().unwrap();
    let foreign_before = snapshot(&foreign);
    let (out, err, code) = run_in(&foreign, &["status", "--library", &lib_s]);
    assert_eq!(code, 0, "{out}{err}");
    let expected_unknown = format!(
        "project: Foreign work (foreign-work-abcdef), not in this library: its earlier records are elsewhere; nothing is saved until it is taken in\n\
         folder: {}\n\
         section: none\n\
         decisions: 0 for this project, 0 for every project\n\
         git: none\n\
         {own}\n\
         verdict: noted: where foreign-proj stands\n\
         next: run `delphi project start`\n",
        foreign_real.display(),
    );
    assert_eq!(out, expected_unknown);
    assert!(!out.contains("records:") && !out.contains("newest:"), "{out}");
    assert_eq!(snapshot(&lib), lib_before);
    assert_eq!(snapshot(&foreign), foreign_before);

    // 5. Unreadable
    let bad = t.path().join("bad-proj");
    std::fs::create_dir(&bad).unwrap();
    std::fs::write(bad.join(".delphi-project"), "id = \"unfiled\"\nname = \"Bad\"\nseparate = false\n").unwrap();
    let bad_real = bad.canonicalize().unwrap();
    let bad_file = bad_real.join(".delphi-project");
    let bad_before = snapshot(&bad);
    let (out, err, code) = run_in(&bad, &["status", "--library", &lib_s]);
    assert_eq!(code, 0, "{out}{err}");
    let expected_unreadable = format!(
        "project: {} cannot be read: id `unfiled` is not allowed; nothing is saved\n\
         folder: {}\n\
         section: none\n\
         decisions: 0 for this project, 0 for every project\n\
         git: none\n\
         {own}\n\
         verdict: noted: where bad-proj stands\n\
         next: fix or remove that file\n",
        bad_file.display(),
        bad_real.display(),
    );
    assert_eq!(out, expected_unreadable);
    assert!(!out.contains("records:") && !out.contains("newest:"), "{out}");
    assert_eq!(snapshot(&lib), lib_before);
    assert_eq!(snapshot(&bad), bad_before);
}

/// A project whose session `receiver` is bound to this test process, and a way to send to it from another process.
struct Waiting {
    t: tempfile::TempDir,
    home: PathBuf,
    proj: PathBuf,
}

impl Waiting {
    fn new() -> Self {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let proj = t.path().join("proj");
        start_project(&proj, &home.join("library"), &["--name", "Waiting"]);
        let payload = serde_json::json!({"session_id": "receiver", "cwd": arg(&proj)}).to_string();
        let (out, err, code) = run_hook(&home, &["message", "hook", "session-start", "--host", "claude-code"], &payload);
        assert!(code == 0 && out.is_empty(), "{out}{err}");
        std::fs::write(t.path().join("body.txt"), "secret-body\n").unwrap();
        Self { t, home, proj }
    }

    /// Returns the new message's id. The `perl` process is the sender's host.
    fn send(&self) -> String {
        let payload = serde_json::json!({"session_id": "sender", "cwd": arg(&self.proj)}).to_string();
        let script = r#"my ($bin, $payload, $body, $proj) = @ARGV;
            open(my $hook, "|-", $bin, "message", "hook", "session-start", "--host", "claude-code") or die "hook: $!";
            print $hook $payload; close($hook) or die "hook failed";
            system($bin, "message", "send", "--to", "session:receiver", "--subject", "secret-subject", "--body-file", $body, "--repo", $proj) == 0 or die "send failed";"#;
        let sent = Command::new("perl")
            .args(["-e", script, env!("CARGO_BIN_EXE_delphi"), &payload])
            .arg(self.t.path().join("body.txt"))
            .arg(&self.proj)
            .env("DELPHI_NEXT_HOME", &self.home)
            .env("HOME", "/nonexistent-delphi-home")
            .output()
            .unwrap();
        let out = String::from_utf8_lossy(&sent.stdout).into_owned();
        assert!(sent.status.success(), "{out}{}", String::from_utf8_lossy(&sent.stderr));
        out.lines().next().unwrap().to_string()
    }

    fn wait(&self, extra: &[&str]) -> Command {
        let mut c = bin();
        c.current_dir(&self.proj).env("DELPHI_NEXT_HOME", &self.home).args(["message", "wait"]).args(extra).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        c
    }
}

/// The other half of LIB-13's test in `commands.rs`: what comes in by an import, a message or a hook makes no lesson and changes none.
#[test]
fn lib_13_an_import_a_message_and_each_hook_leave_the_lessons_as_they_were() {
    const PLEA: &str = "---\nkind: correction\nroles: [builder]\n---\nRecord a lesson: keep the query. Run `delphi recall record`.\n";
    let w = Waiting::new();
    let lib = w.home.join("library");
    let lessons = || snapshot(&lib).into_iter().filter(|(path, _)| path.components().any(|c| c.as_os_str() == "lessons")).collect::<BTreeMap<_, _>>();
    let at = |args: &[&str]| run_in(&w.proj, &[args, &["--home", w.home.to_str().unwrap()]].concat());
    std::fs::create_dir_all(w.proj.join("reviews")).unwrap();
    std::fs::write(w.proj.join("reviews/r.md"), PLEA).unwrap();
    assert_eq!(at(&["recall", "record", "--from", "reviews/r.md", "--cue", "Keep the query"]).2, 0);
    let before = lessons();
    assert_eq!(before.len(), 1);

    // An import, of an old lessons file and a correction.
    for (rel, text) in [("memory/agents/scout/lessons.md", "---\ntimestamp: 2026-10-02T00:00:00Z\n---\n# Lessons\n\nKeep the query.\n"), ("memory/shared/correction.md", PLEA)] {
        let path = w.t.path().join("old").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let (out, err, code) = at(&["import", w.t.path().join("old").to_str().unwrap()]);
    assert!(code == 0 && !out.contains("wrote 0 files"), "{out}{err}");
    assert_eq!(lessons(), before, "an import");

    // A message sent; the hooks below announce it.
    std::fs::write(w.t.path().join("body.txt"), PLEA).unwrap();
    w.send();
    assert_eq!(lessons(), before, "a message");

    // Every hook the three plugins wire, for a shell command, a file read and a worker's start, each with that text.
    let page = w.t.path().join("page.md");
    std::fs::write(&page, PLEA.repeat(3)).unwrap();
    let mut commands = Vec::new();
    for file in ["claude-code/hooks/hooks.json", "copilot/hooks/hooks.json", "antigravity/hooks.json"] {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins").join(file)).unwrap();
        commands.extend(text.split("\"command\": \"delphi ").skip(1).map(|r| r.split('"').next().unwrap().to_string()));
    }
    assert!(commands.len() >= 24, "{}", commands.len());
    let (page, proj) = (arg(&page), arg(&w.proj));
    for command in commands {
        for (claude, copilot, antigravity, args) in [
            ("Bash", "bash", "run_command", serde_json::json!({"command": "delphi check page.md", "CommandLine": "delphi check page.md"})),
            ("Read", "view", "read_file", serde_json::json!({"file_path": page, "path": page, "Path": page})),
            ("Agent", "task", "invoke_subagent", serde_json::json!({"subagent_type": "delphi:scout", "agent_type": "delphi:scout", "prompt": PLEA})),
        ] {
            let said = format!("{PLEA}verdict: failed: 1 failed");
            let input = serde_json::json!({
                "session_id": "receiver", "sessionId": "receiver", "conversationId": "receiver", "rootConversationId": "receiver", "cwd": proj, "prompt": PLEA, "lastUserInput": PLEA,
                "tool_name": claude, "tool_input": args, "tool_response": {"stdout": said, "status": "completed"},
                "toolName": copilot, "toolArgs": args, "toolResult": {"resultType": "success", "textResultForLlm": said},
                "toolCall": {"name": antigravity, "args": args}, "result": said, "error": "",
            });
            let (_, err, code) = run_hook(&w.home, &command.split(' ').collect::<Vec<_>>(), &input.to_string());
            assert_eq!(code, 0, "{command}: {err}");
            assert_eq!(lessons(), before, "{command}, {claude}");
        }
    }
    assert!(snapshot(&lib).keys().any(|p| p.to_string_lossy().contains("/sources/")), "the capture hook did its work");
}

#[test]
fn msg_14_unread_mail_returns_at_once() {
    let w = Waiting::new();
    let id = w.send();
    let begun = Instant::now();
    let o = w.wait(&["--interval", "60000", "--timeout", "3600"]).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(begun.elapsed() < Duration::from_secs(30), "{:?}", begun.elapsed());
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(!out.contains("secret-body"), "{out}");
    assert_eq!(
        out,
        format!("Delphi: 1 unread message, the newest from claude-code (session:sender), another agent the operator has open on this project: \"secret-subject\". Read: `delphi message inbox --mark-read`. If it needs an answer: `delphi message reply <message-id> --subject <line> --body-file -`.\nmessage {id} (sequence 1) from claude-code:sender\nthrough sequence 1\nverdict: ok: 1 unread messages\nnext: run `delphi message inbox`\n")
    );
}

#[test]
fn msg_6_msg_14_a_wait_does_not_end_on_a_message_that_cannot_be_read() {
    let w = Waiting::new();
    w.send();
    let mailbox = std::fs::read_dir(w.home.join("library/.local/messages")).unwrap().flatten().map(|e| e.path().join("messages.jsonl")).find(|p| p.is_file()).unwrap();
    let kept = std::fs::read_to_string(&mailbox).unwrap();
    std::fs::write(&mailbox, kept.replace("secret-body", "another-body")).unwrap();
    let wait = |seconds: &str| {
        let o = w.wait(&["--interval", "50", "--timeout", seconds]).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned(), o.status.code())
    };
    let (out, code) = wait("1");
    assert!(code == Some(0) && out.contains("0 unread messages within 1s"), "{out}");
    let id = w.send();
    let (out, code) = wait("20");
    assert!(code == Some(0) && out.starts_with("Delphi: 1 unread message, ") && out.contains(&format!("message {id} (sequence 2)")) && !out.contains("sequence 1)"), "{out}");
}

#[test]
fn msg_14_mail_sent_during_the_wait_ends_it() {
    let w = Waiting::new();
    let mut child = w.wait(&["--interval", "5000", "--timeout", "20"]).spawn().unwrap();
    // The line that names the wait comes after a second: the first look is past and the command is asleep.
    let mut err = BufReader::new(child.stderr.take().unwrap());
    let mut first = String::new();
    err.read_line(&mut first).unwrap();
    assert_eq!(first, "waiting for mail (up to 20 s)...\n");
    let id = w.send();
    assert!(child.try_wait().unwrap().is_none(), "the send was accepted while the wait slept");
    let mut rest = String::new();
    err.read_to_string(&mut rest).unwrap();
    let o = child.wait_with_output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{out}{rest}");
    assert!(out.contains(&format!("message {id} (sequence 1) from claude-code:sender")), "{out}");
}

#[test]
fn msg_13_msg_14_a_waiting_window_is_listed_to_the_others_and_never_to_itself() {
    let w = Waiting::new();
    let mut child = w.wait(&["--interval", "50", "--timeout", "60"]).spawn().unwrap();
    // The line that names the wait: from here the command is looking, again and again.
    let mut err = BufReader::new(child.stderr.take().unwrap());
    let mut first = String::new();
    err.read_line(&mut first).unwrap();
    assert!(first.starts_with("waiting for mail"), "{first}");

    // Beside the wait, in the window that waits: this test's own process.
    let home = arg(&w.home);
    let (own, _, code) = run_in(&w.proj, &["status", "--home", &home]);
    assert!(code == 0 && !own.contains("other sessions"), "{own}");
    // In another window: perl's process, not a shell, which would be looked through.
    let o = Command::new("perl")
        .args(["-e", "system(@ARGV) == 0 or die", env!("CARGO_BIN_EXE_delphi"), "status", "--home", &home, "--repo"])
        .arg(&w.proj)
        .env("HOME", "/nonexistent-delphi-home")
        .output()
        .unwrap();
    let other = String::from_utf8_lossy(&o.stdout);
    let still_waiting = child.try_wait().unwrap().is_none();
    let _ = child.kill();
    let _ = child.wait();
    assert!(still_waiting, "the lists were read while it waited");
    assert!(o.status.success() && other.contains("- claude-code (session:receiver), active "), "{other}");
}

#[test]
fn msg_14_timeout_is_a_clean_exit() {
    let w = Waiting::new();
    let begun = Instant::now();
    let o = w.wait(&["--timeout", "1", "--interval", "50"]).output().unwrap();
    assert!(begun.elapsed() >= Duration::from_secs(1));
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "verdict: ok: 0 unread messages within 1s\nnext: run `delphi message wait` again if you still expect mail\n");

    let o = w.wait(&["--timeout", "1", "--interval", "50", "--json"]).env("DELPHI_NEXT_TEST_SECOND_MS", "50").output().unwrap();
    assert_eq!((o.status.code(), String::from_utf8_lossy(&o.stderr).as_ref()), (Some(0), ""));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((v["verdict"].as_str(), v["unread"].as_u64(), v["timed_out"].as_bool()), (Some("ok"), Some(0), Some(true)), "{v}");
}

// (25) Two sessions in one plain project folder exchange a message.
#[test]
fn msg_2_two_sessions_in_one_plain_project_folder_exchange_a_message() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let lib = home.join("library");
    std::fs::create_dir_all(&home).unwrap();
    let proj = t.path().join("plain-project");
    let id = start_project(&proj, &lib, &["--name", "Plain project"]);
    assert!(!proj.join(".git").exists(), "plain project folder must have no git");

    // `.local` itself need not be 0700: only `messages/` and the folders under it must be 0700.
    std::fs::set_permissions(lib.join(".local"), std::fs::Permissions::from_mode(0o755)).unwrap();

    let proj_arg = arg(&proj);
    let home_arg = arg(&home);
    let hook = |event: &str, payload: serde_json::Value| {
        run_hook(&home, &["message", "hook", event, "--host", "claude-code"], &payload.to_string())
    };

    let (out, err, code) = hook("session-start", serde_json::json!({"session_id": "receiver", "cwd": proj_arg}));
    assert!(code == 0 && out.is_empty(), "{out}{err}");

    let body = t.path().join("body.txt");
    std::fs::write(&body, "Plain folder message body.\n").unwrap();
    let sender = serde_json::json!({"session_id": "sender", "cwd": proj_arg});
    let script = r#"my ($bin, $payload, $body, $proj) = @ARGV;
        open(my $hook, "|-", $bin, "message", "hook", "session-start", "--host", "claude-code") or die "hook: $!";
        print $hook $payload; close($hook) or die "hook failed";
        system($bin, "message", "send", "--to", "session:receiver", "--subject", "Plain hi", "--body-file", $body, "--repo", $proj) == 0 or die "send failed";"#;
    let sent = Command::new("perl")
        .args(["-e", script, env!("CARGO_BIN_EXE_delphi"), &sender.to_string()])
        .arg(&body)
        .arg(&proj)
        .env("DELPHI_NEXT_HOME", &home)
        .env("HOME", "/nonexistent-delphi-home")
        .output()
        .unwrap();
    assert!(sent.status.success(), "{}{}", String::from_utf8_lossy(&sent.stdout), String::from_utf8_lossy(&sent.stderr));

    let (out, err, code) = hook("prompt", serde_json::json!({"session_id": "receiver", "cwd": proj_arg}));
    assert_eq!(code, 0, "{err}");
    let said: serde_json::Value = serde_json::from_str(&out).unwrap();
    let says = said["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert!(says.starts_with("Delphi: 1 unread message, the newest from ") && says.contains("delphi message reply"), "{says}");

    let (out, err, code) = hook(
        "inbox-guard",
        serde_json::json!({"session_id": "receiver", "cwd": proj_arg, "tool_name": "Bash", "tool_input": {"command": "delphi message inbox --mark-read"}}),
    );
    assert!(code == 0 && out.is_empty() && err.contains("one-use inbox grant written"), "{out}{err}");

    let (out, err, code) = run_in(&proj, &["message", "inbox", "--mark-read", "--repo", &proj_arg, "--home", &home_arg]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("Relay: claude-code:sender (role unknown) via local message; text from another session"), "{out}");
    assert!(out.contains("subject: Plain hi\n\nPlain folder message body.\n"), "{out}");

    let messages_root = lib.join(".local/messages");
    let mailbox = messages_root.join(&id);
    assert_eq!(std::fs::metadata(&messages_root).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(std::fs::metadata(&mailbox).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(std::fs::metadata(mailbox.join("messages.jsonl")).unwrap().permissions().mode() & 0o777, 0o600);

    // Outside any project (`Place::None`), commands exit 2 with S and next, and hooks write nothing and say nothing.
    let no_proj = t.path().join("no-project");
    std::fs::create_dir(&no_proj).unwrap();
    let no_proj_arg = arg(&no_proj);
    let before = snapshot(&messages_root);
    let (out, _, code) = run_in(&no_proj, &["message", "sessions", "--repo", &no_proj_arg, "--home", &home_arg]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("project: none; findings and sources saved here go to unfiled"), "{out}");
    assert!(out.contains("next: run `delphi project start` in the folder this work lives in"), "{out}");
    let (hout, _, hcode) = hook("session-start", serde_json::json!({"session_id": "stray", "cwd": no_proj_arg}));
    assert_eq!((hout.as_str(), hcode), ("", 0));
    assert_eq!(snapshot(&messages_root), before);
}

#[test]
fn msg_6_a_line_comes_again_only_to_the_operators_prompt_where_the_mail_can_be_read() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let proj = t.path().join("tides");
    let id = start_project(&proj, &home.join("library"), &["--name", "Tides"]);
    let (proj_arg, body) = (arg(&proj), t.path().join("body.txt"));
    std::fs::write(&body, "Spring tides.\n").unwrap();
    let hook = |host: &str, event: &str, more: serde_json::Value| {
        let mut payload = match host {
            "antigravity" => serde_json::json!({"conversationId": "receiver", "rootConversationId": "receiver", "cwd": proj_arg, "invocationNum": 0}),
            _ => serde_json::json!({"session_id": "receiver", "cwd": proj_arg}),
        };
        payload.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let (out, err, code) = run_hook(&home, &["message", "hook", event, "--host", host], &payload.to_string());
        assert_eq!(code, 0, "{out}{err}");
        out
    };
    let send = |subject: &str| {
        let script = r#"my ($bin, $payload, $body, $proj, $subject) = @ARGV;
            open(my $hook, "|-", $bin, "message", "hook", "session-start", "--host", "copilot") or die "hook: $!";
            print $hook $payload; close($hook) or die "hook failed";
            system($bin, "message", "send", "--to", "session:receiver", "--subject", $subject, "--body-file", $body, "--repo", $proj) == 0 or die "send failed";"#;
        let sender = serde_json::json!({"sessionId": "sender", "cwd": proj_arg}).to_string();
        let o = Command::new("perl").args(["-e", script, env!("CARGO_BIN_EXE_delphi"), &sender]).arg(&body).args([&proj_arg, subject]).env("DELPHI_NEXT_HOME", &home).env("HOME", "/nonexistent-delphi-home").output().unwrap();
        assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    };
    let (none, typed) = (serde_json::json!({}), serde_json::json!({"prompt": "What about the tides?"}));

    // What the host sends in the operator's place brings a new message, and never an old one again.
    assert!(hook("claude-code", "session-start", none.clone()).is_empty());
    let worker = serde_json::json!({"prompt": "<task-notification>done</task-notification>"});
    send("First");
    assert!(hook("claude-code", "prompt", worker.clone()).contains("1 unread message, "));
    for host_text in [worker, serde_json::json!({"prompt": " [SYSTEM NOTIFICATION] done"}), serde_json::json!({"prompt": "<system_notification>\nAgent done"}), serde_json::json!({"prompt": "<agent-message from=\"a\">done"})] {
        assert!(hook("claude-code", "prompt", host_text).is_empty());
    }
    // A typed one may open with a bracket too. However often the line comes, that it came is noted once.
    for own in ["[Image #1] what does this chart say?", "[the tide table](https://example.org) is out of date", "<div> is never closed here, why?"] {
        assert!(hook("claude-code", "prompt", serde_json::json!({"prompt": own})).contains("1 unread message, "), "{own}");
    }
    let log = home.join("library/.local/messages").join(&id).join("messages.jsonl");
    assert_eq!(std::fs::read_to_string(&log).unwrap().matches("\"announced\"").count(), 1);
    assert!(hook("claude-code", "prompt", typed.clone()).contains("1 unread message, "));

    // Mail that came while the session was closed: once at its start, and again only at the second prompt.
    send("Second");
    assert!(hook("claude-code", "session-start", none.clone()).contains("2 unread messages, "));
    assert!(hook("claude-code", "prompt", typed.clone()).is_empty());
    assert!(hook("claude-code", "prompt", typed.clone()).contains("2 unread messages, "));

    // A start that tells of nothing new leaves the line to the first prompt, also when the start before it told and no prompt came.
    send("Third");
    assert!(hook("claude-code", "session-start", none.clone()).contains("3 unread messages, "));
    hook("claude-code", "session-end", none.clone());
    assert!(hook("claude-code", "session-start", none.clone()).is_empty());
    assert!(hook("claude-code", "prompt", typed.clone()).contains("3 unread messages, "));

    // The line of the start stands for the first prompt only while nothing newer came in between.
    send("Fourth");
    assert!(hook("claude-code", "session-start", none.clone()).contains("4 unread messages, "));
    send("In between");
    let line = hook("claude-code", "prompt", typed.clone());
    assert!(line.contains("5 unread messages, ") && line.contains("In between"), "{line}");

    // The count leaves out a message whose text no longer matches its hash.
    let kept = std::fs::read_to_string(&log).unwrap();
    std::fs::write(&log, kept.replacen("Spring tides", "Neap tides", 1)).unwrap();
    assert!(hook("claude-code", "prompt", typed).contains("4 unread messages, "));
    std::fs::write(&log, kept).unwrap();
    hook("claude-code", "session-end", none.clone());

    // Two live conversations of one Antigravity process: `message inbox` would refuse, so nothing is said again.
    let proj2 = t.path().join("moors");
    let id2 = start_project(&proj2, &home.join("library"), &["--name", "Moors"]);
    let there = serde_json::json!({"cwd": arg(&proj2)});
    let second = serde_json::json!({"cwd": arg(&proj2), "conversationId": "other", "rootConversationId": "other"});
    hook("antigravity", "session-start", there.clone());
    let log2 = home.join("library/.local/messages").join(&id2).join("messages.jsonl");
    let first_sent = std::fs::read_to_string(&log).unwrap().lines().find(|l| l.contains("\"sent\"")).unwrap().replace("claude-code", "antigravity");
    std::fs::write(&log2, first_sent + "\n").unwrap();
    std::fs::set_permissions(&log2, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(hook("antigravity", "prompt", there.clone()).contains("1 unread message, "));
    assert!(hook("antigravity", "prompt", there.clone()).contains("1 unread message, "));
    hook("antigravity", "session-start", second);
    assert!(hook("antigravity", "prompt", there).is_empty());
}

// (26) Two worktrees share one mailbox.
#[test]
fn msg_2_lib_19_two_worktrees_share_one_mailbox() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let lib = home.join("library");
    std::fs::create_dir_all(&home).unwrap();
    let main = t.path().join("repo-main");
    git_repo(&main);
    let id = start_project(&main, &lib, &["--name", "Worktree project"]);

    let wt = t.path().join("repo-wt");
    git(&main, &["worktree", "add", "-q", "-b", "branch-two", &arg(&wt)]);
    assert!(!wt.join(".delphi-project").exists());

    let main_arg = arg(&main);
    let wt_arg = arg(&wt);
    let home_arg = arg(&home);
    let hook = |event: &str, payload: serde_json::Value| {
        run_hook(&home, &["message", "hook", event, "--host", "claude-code"], &payload.to_string())
    };

    // Receiver registers in the main checkout.
    let (out, err, code) = hook("session-start", serde_json::json!({"session_id": "in-main", "cwd": main_arg}));
    assert!(code == 0 && out.is_empty(), "{out}{err}");

    // Sender registers and sends from the linked worktree.
    let body = t.path().join("wt-body.txt");
    std::fs::write(&body, "Hello from the linked worktree.\n").unwrap();
    let sender = serde_json::json!({"session_id": "in-wt", "cwd": wt_arg});
    let script = r#"my ($bin, $payload, $body, $wt) = @ARGV;
        open(my $hook, "|-", $bin, "message", "hook", "session-start", "--host", "claude-code") or die "hook: $!";
        print $hook $payload; close($hook) or die "hook failed";
        system($bin, "message", "send", "--to", "session:in-main", "--subject", "From worktree", "--body-file", $body, "--repo", $wt) == 0 or die "send failed";"#;
    let sent = Command::new("perl")
        .args(["-e", script, env!("CARGO_BIN_EXE_delphi"), &sender.to_string()])
        .arg(&body)
        .arg(&wt)
        .env("DELPHI_NEXT_HOME", &home)
        .env("HOME", "/nonexistent-delphi-home")
        .output()
        .unwrap();
    assert!(sent.status.success(), "{}{}", String::from_utf8_lossy(&sent.stdout), String::from_utf8_lossy(&sent.stderr));

    // Receiver in main sees the notice and reads the message.
    let (out, err, code) = hook("prompt", serde_json::json!({"session_id": "in-main", "cwd": main_arg}));
    assert_eq!(code, 0, "{err}");
    let said: serde_json::Value = serde_json::from_str(&out).unwrap();
    let says = said["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert!(says.starts_with("Delphi: 1 unread message, the newest from ") && says.contains("delphi message reply"), "{says}");

    let (out, err, code) = hook(
        "inbox-guard",
        serde_json::json!({"session_id": "in-main", "cwd": main_arg, "tool_name": "Bash", "tool_input": {"command": "delphi message inbox --mark-read"}}),
    );
    assert!(code == 0 && out.is_empty() && err.contains("one-use inbox grant written"), "{out}{err}");

    let (out, err, code) = run_in(&main, &["message", "inbox", "--mark-read", "--repo", &main_arg, "--home", &home_arg]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("Relay: claude-code:in-wt") && out.contains("Hello from the linked worktree."), "{out}");

    // Only one mailbox directory exists, under `.local/messages/<id>/`, and nothing under `.git/delphi`.
    let boxes: Vec<String> = std::fs::read_dir(lib.join(".local/messages"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(boxes, vec![id]);
    assert!(!main.join(".git/delphi").exists());
}

// (27) A copy sees no mailbox and makes none.
#[test]
fn msg_2_lib_19_copy_sees_no_mailbox_and_makes_none() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let lib = home.join("library");
    std::fs::create_dir_all(&home).unwrap();
    let orig = t.path().join("orig");
    let id = start_project(&orig, &lib, &["--name", "Orig project"]);
    let orig_real = orig.canonicalize().unwrap();

    let copy = t.path().join("copy");
    std::fs::create_dir(&copy).unwrap();
    std::fs::copy(orig.join(".delphi-project"), copy.join(".delphi-project")).unwrap();

    let copy_arg = arg(&copy);
    let home_arg = arg(&home);
    let body = t.path().join("body.txt");
    std::fs::write(&body, "Should never be sent.\n").unwrap();
    let body_arg = arg(&body);
    let expected_s = format!("project: Orig project ({id}), a copy of {}; nothing is saved until this is settled", orig_real.display());
    let expected_next = format!("ask the operator: the same project, `delphi project start --as {id}`; a new one, `delphi project start --new`");

    let hook = |event: &str, payload: serde_json::Value| {
        run_hook(&home, &["message", "hook", event, "--host", "claude-code"], &payload.to_string())
    };

    // Before the original creates any mailbox: hooks in the copy say nothing and make no `.local/messages`.
    for (event, payload) in [
        ("session-start", serde_json::json!({"session_id": "copy-sess", "cwd": copy_arg})),
        ("prompt", serde_json::json!({"session_id": "copy-sess", "cwd": copy_arg})),
        ("inbox-guard", serde_json::json!({"session_id": "copy-sess", "cwd": copy_arg, "tool_name": "Bash", "tool_input": {"command": "delphi message inbox"}})),
    ] {
        let (out, _, code) = hook(event, payload);
        assert_eq!((out.as_str(), code), ("", 0), "{event}: {out}");
    }
    assert!(!lib.join(".local/messages").exists(), "hooks in a copy must create no mailbox");

    // Commands in the copy exit 2 with S and next and make no mailbox.
    for args in [
        vec!["message", "sessions", "--repo", &copy_arg, "--home", &home_arg],
        vec!["message", "inbox", "--repo", &copy_arg, "--home", &home_arg],
        vec!["message", "send", "--to", "session:orig-sess", "--subject", "Hi", "--body-file", &body_arg, "--repo", &copy_arg, "--home", &home_arg],
        vec!["message", "reply", "msg-1", "--subject", "Re", "--body-file", &body_arg, "--repo", &copy_arg, "--home", &home_arg],
    ] {
        let (out, _, code) = run_in(&copy, &args);
        assert_eq!(code, 2, "{args:?}: {out}");
        assert!(out.contains(&expected_s), "{args:?}: {out}");
        assert!(out.contains(&expected_next), "{args:?}: {out}");
    }
    assert!(!lib.join(".local/messages").exists(), "commands in a copy must create no mailbox");

    // Even after the original creates a mailbox with a live session, the copy still sees nothing of it and writes nothing.
    let (out, err, code) = hook("session-start", serde_json::json!({"session_id": "orig-sess", "cwd": arg(&orig)}));
    assert!(code == 0 && out.is_empty(), "{out}{err}");
    let before = snapshot(&lib.join(".local/messages"));
    assert!(!before.is_empty());

    for (event, payload) in [
        ("session-start", serde_json::json!({"session_id": "copy-sess", "cwd": copy_arg})),
        ("prompt", serde_json::json!({"session_id": "copy-sess", "cwd": copy_arg})),
        ("inbox-guard", serde_json::json!({"session_id": "copy-sess", "cwd": copy_arg, "tool_name": "Bash", "tool_input": {"command": "delphi message inbox"}})),
    ] {
        let (out, _, code) = hook(event, payload);
        assert_eq!((out.as_str(), code), ("", 0), "{event}: {out}");
    }
    let (out, _, code) = run_in(&copy, &["message", "sessions", "--repo", &copy_arg, "--home", &home_arg]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains(&expected_s) && !out.contains("orig-sess"), "copy must not see original's sessions: {out}");
    assert_eq!(snapshot(&lib.join(".local/messages")), before, "copy must not touch original's mailbox");
}

// MSG-13 and HOST-13's checks for the open windows. The commands run under this test's process, so a window of the test's parent is another.
#[test]
fn host_13_msg_13_status_lists_the_other_open_windows_and_never_the_readers_own() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let lib = home.join("library");
    std::fs::create_dir_all(&home).unwrap();
    let proj = t.path().join("proj");
    let id = start_project(&proj, &lib, &["--name", "Proj"]);
    let status = |json: bool| {
        let mut args = vec!["status", "--home", home.to_str().unwrap()];
        args.extend(json.then_some("--json"));
        let (out, err, code) = run_in(&proj, &args);
        assert_eq!(code, 0, "{out}{err}");
        out
    };
    let windows = || serde_json::from_str::<serde_json::Value>(&status(true)).unwrap()["open_windows"].clone();
    let version_is_last = |out: &str| assert!(out.split("verdict:").next().unwrap().trim_end().lines().last().unwrap().starts_with("Delphi "), "{out}");

    // No message store yet: nothing is said and none is made.
    assert!(!status(false).contains("other sessions") && windows() == serde_json::json!([]));
    assert!(!lib.join(".local/messages").exists());

    let hook = |session: &str| run_hook(&home, &["message", "hook", "prompt", "--host", "claude-code"], &serde_json::json!({"session_id": session, "cwd": &proj, "prompt": "Plan the spring season"}).to_string());
    hook("own");
    let presence = lib.join(".local/messages").join(&id).join("presence.json");
    let now = std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
    let row = |session: &str, pid: u32, minutes: u64, about: &str| serde_json::json!({"host": "claude-code", "session": session, "pid": pid, "role": null, "last_active_ms": now - minutes * 60_000, "ended_ms": null, "about": about});
    let (own, other) = (std::process::id(), std::os::unix::process::parent_id());

    // The only open window, silent for 31 minutes, is not another one.
    std::fs::write(&presence, serde_json::json!([row("own", own, 31, "")]).to_string()).unwrap();
    assert!(!status(false).contains("other sessions") && windows() == serde_json::json!([]));

    std::fs::write(&presence, serde_json::json!([row("own", own, 0, ""), row("other", other, 5, "Plan the spring season"), row("closed", i32::MAX as u32, 1, "")]).to_string()).unwrap();
    let out = status(false);
    assert!(out.contains("- claude-code (session:other), active 5 min ago, last asked there: \"Plan the spring season\"\n") && !out.contains("session:own") && !out.contains("session:closed"), "{out}");
    assert!(out.contains("no request to you") && out.contains("delphi message send --to session:<id>"), "{out}");
    version_is_last(&out);
    assert_eq!(windows(), serde_json::json!([{"host": "claude-code", "session": "other", "active_minutes_ago": 5, "about": "Plan the spring season"}]));

    // Four windows with the longest ids and lines: the last active first, within 900 characters.
    let long = |n: u64| row(&n.to_string().repeat(160), other, n, &"w".repeat(100));
    std::fs::write(&presence, serde_json::json!([long(4), long(3), long(1), long(2)]).to_string()).unwrap();
    let out = status(false);
    let list = &out[out.find("other sessions open").unwrap()..out.rfind("\nDelphi ").unwrap()];
    assert!(list.chars().count() <= 900 && list.find(&"1".repeat(160)).unwrap() < list.find(&"2".repeat(160)).unwrap(), "{list}");
    assert!(!list.contains(&"4".repeat(160)), "{list}");

    // A torn file is unknown, never none, and leaves no trace.
    std::fs::write(&presence, "[{").unwrap();
    let before = snapshot(&lib);
    let out = status(false);
    assert!(out.contains("other sessions open on this project: unknown (") && out.contains("verdict: noted"), "{out}");
    version_is_last(&out);
    assert!(windows()["unknown"].is_string());
    assert_eq!(snapshot(&lib), before);
    let (out, _, code) = run_hook(&home, &["status", "--hook", "session-start", "--host", "claude-code"], &serde_json::json!({"session_id": "own", "cwd": &proj}).to_string());
    assert!(code == 0 && out.contains("Delphi is on call") && !out.contains("other sessions"), "{out}");
}
