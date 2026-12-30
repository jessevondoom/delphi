//! After a push, and after the root session sent a worker (SKILL-3, SKILL-4): the first push of software in a session, and the first
//! start of a worker a row names, serve one section; everything else is silent. The release's table has no such row until its effect is
//! measured (SKILL-6), so these tests bring their own table.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ROW: &str = r#"
[[row]]
role = "orchestrator"
when = "pushed"
skill = "fresh-read"
section = "After a push"
effect = "case=c; without=0/3; with=3/3; model=m; date=d; run=r"
"#;
const VERDICT: &str = r#"
[[row]]
role = "orchestrator"
when = "verdict:check failed"
skill = "fresh-read"
section = "Code"
effect = "case=c; without=0/3; with=3/3; model=m; date=d; run=r"
"#;

fn copy(from: &Path, to: &Path) {
    for e in walkdir::WalkDir::new(from).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let at = to.join(e.path().strip_prefix(from).unwrap());
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::copy(e.path(), at).unwrap();
    }
}

struct Desk {
    t: tempfile::TempDir,
}

impl Desk {
    /// A repository whose `main` stands on its remote, with nothing pushed in the last ten minutes.
    fn new() -> Desk {
        let d = Desk { t: tempfile::tempdir().unwrap() };
        d.table(ROW);
        std::fs::create_dir_all(d.at("work")).unwrap();
        std::fs::create_dir_all(d.at("library")).unwrap();
        d.git(&["init", "-q", "--bare", "-b", "main", "../remote.git"]);
        d.git(&["init", "-q", "-b", "main"]);
        d.git(&["remote", "add", "origin", "../remote.git"]);
        d.commit("src/a.rs", "fn a() {}\n");
        d.git(&["push", "-q", "-u", "origin", "main"]);
        d.forget();
        d
    }
    fn at(&self, name: &str) -> PathBuf {
        self.t.path().join(name)
    }
    fn table(&self, rows: &str) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        ["roles", "skills", "charter"].iter().for_each(|d| copy(&root.join(d), &self.at("release").join(d)));
        std::fs::write(self.at("release/skills/TRIGGERS.toml"), rows).unwrap();
    }
    fn try_git(&self, args: &[&str]) -> bool {
        let git = ["-c", "user.name=T", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"];
        Command::new("git").args(git).args(args).current_dir(self.at("work")).stderr(Stdio::null()).stdout(Stdio::null()).status().unwrap().success()
    }
    fn git(&self, args: &[&str]) {
        assert!(self.try_git(args), "{args:?}");
    }
    fn commit(&self, file: &str, text: &str) {
        let path = self.at("work").join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", "work"]);
    }
    /// As if every push so far were long ago.
    fn forget(&self) {
        let _ = std::fs::remove_dir_all(self.at("work/.git/logs/refs/remotes"));
        std::fs::create_dir_all(self.at("work/.git/logs/refs/remotes/origin")).unwrap();
    }
    fn hook_with(&self, command: &str, cwd: &Path, more: serde_json::Value) -> String {
        let mut input = serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "one", "cwd": cwd, "tool_name": "Bash", "tool_input": {"command": command}, "tool_response": {"stdout": ""}});
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.after_tool("claude-code", &input)
    }
    fn after_tool(&self, host: &str, input: &serde_json::Value) -> String {
        use std::io::Write;
        let mut child = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .env("HOME", self.at("home"))
            .env_remove("DELPHI_NEXT_HOME")
            .env_remove("DELPHI_READER")
            .args(["skill", "--hook", "post-tool", "--host", host])
            .args(["--release-dir".as_ref(), self.at("release").as_os_str(), "--library".as_ref(), self.at("library").as_os_str()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
        let o = child.wait_with_output().unwrap();
        assert_eq!(o.status.code(), Some(0), "the hook never fails: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    }
    fn hook(&self, command: &str) -> String {
        self.hook_with(command, &self.at("work"), serde_json::json!({}))
    }
    fn session(&self, id: &str) -> serde_json::Value {
        serde_json::json!({ "session_id": id })
    }
}

fn served(out: &str) -> bool {
    assert!(out.is_empty() || out.contains("section `After a push`"), "{out}");
    !out.is_empty()
}

#[test]
fn skill_4_pushed_once_a_session() {
    let d = Desk::new();
    d.commit("src/a.rs", "fn b() {}\n");
    d.git(&["push", "-q"]);
    let out = d.hook("git push");
    assert!(served(&out) && out.contains("delphi test"), "{out}");
    assert_eq!(std::fs::read_dir(d.at("library/.local/pushes")).unwrap().count(), 1);
    d.commit("src/a.rs", "fn c() {}\n");
    d.git(&["push", "-q"]);
    assert!(!served(&d.hook("git push")));
    assert!(served(&d.hook_with("git push", &d.at("work"), d.session("two"))), "another session has its own");
}

#[test]
fn skill_4_pushed_documents_only() {
    let d = Desk::new();
    d.commit("spec/change.toml", "documents = [\"art/\"]\n");
    d.git(&["push", "-q"]);
    d.forget();
    d.commit("README.md", "words\n");
    d.commit("art/logo.src", "drawing\n");
    d.commit("plan.pdf", "%PDF\n");
    d.git(&["push", "-q"]);
    assert!(!served(&d.hook("git push")));
    d.commit("src/a.rs", "fn b() {}\n");
    d.git(&["push", "-q"]);
    assert!(served(&d.hook("git push")), "the documents left the message free");
}

#[test]
fn skill_4_pushed_failed_empty_and_quoted() {
    let d = Desk::new();
    d.commit("src/a.rs", "fn b() {}\n");
    assert!(!d.try_git(&["push", "-q", "../nowhere.git"]));
    assert!(!served(&d.hook("git push ../nowhere.git")), "a push that failed");
    d.git(&["push", "-q"]);
    for words in ["echo \"git push\"", "git commit -m 'git push'", "git status"] {
        assert!(!served(&d.hook(words)), "{words}");
    }
    d.forget();
    d.git(&["push", "-q"]);
    assert!(!served(&d.hook("git push")), "nothing new");
}

#[test]
fn skill_4_pushed_new_default_and_other_folder() {
    let d = Desk::new();
    // A new branch carries what it holds since it left the default branch: here words only, then software.
    d.git(&["checkout", "-qb", "words"]);
    d.commit("notes.md", "words\n");
    d.git(&["push", "-q", "-u", "origin", "words"]);
    assert!(!served(&d.hook("git push -u origin words")));
    d.git(&["checkout", "-qb", "code"]);
    d.commit("src/b.rs", "fn b() {}\n");
    d.git(&["push", "-q", "-u", "origin", "code"]);
    assert!(served(&d.hook("git push -u origin code")));
    d.forget();
    // Straight to the default branch, seen from another folder.
    d.git(&["checkout", "-q", "main"]);
    d.commit("src/c.rs", "fn c() {}\n");
    d.git(&["push", "-q"]);
    let work = d.at("work").display().to_string();
    let elsewhere = d.t.path();
    assert!(!served(&d.hook_with("git push", elsewhere, d.session("a"))), "no repository there");
    assert!(served(&d.hook_with(&format!("cd {work} && git push"), elsewhere, d.session("b"))));
    assert!(served(&d.hook_with("git -C work push", elsewhere, d.session("c"))));
    // The first push of a whole repository: the default branch is itself new there.
    d.git(&["init", "-q", "--bare", "-b", "main", "../second.git"]);
    d.git(&["remote", "add", "second", "../second.git"]);
    d.forget();
    d.git(&["push", "-q", "second", "main"]);
    assert!(served(&d.hook_with("git push second main", &d.at("work"), d.session("d"))));
}

#[test]
fn skill_4_pushed_worker_is_silent() {
    let d = Desk::new();
    d.commit("src/a.rs", "fn b() {}\n");
    d.git(&["push", "-q"]);
    for kind in ["delphi:builder", "general-purpose"] {
        assert!(!served(&d.hook_with("git push", &d.at("work"), serde_json::json!({"agent_id": "w1", "agent_type": kind}))), "{kind}");
    }
    assert!(served(&d.hook("git push")));
}

#[test]
fn skill_4_pushed_unsure_is_silent() {
    let d = Desk::new();
    d.commit("src/a.rs", "fn b() {}\n");
    d.git(&["push", "-q"]);
    assert!(!served(&d.hook_with("git push", &d.at("work"), serde_json::json!({"session_id": null}))), "no session id");
    // A file where the folder of notes should be.
    std::fs::create_dir_all(d.at("library/.local")).unwrap();
    std::fs::write(d.at("library/.local/pushes"), "").unwrap();
    assert!(!served(&d.hook("git push")), "it cannot be noted");
    std::fs::remove_file(d.at("library/.local/pushes")).unwrap();
    std::fs::rename(d.at("work/.git/logs"), d.at("logs")).unwrap();
    assert!(!served(&d.hook("git push")), "git kept no record");
    std::fs::rename(d.at("logs"), d.at("work/.git/logs")).unwrap();
    assert!(served(&d.hook("git push")), "none of these used the message up");
}

#[test]
fn skill_3_pushed_first_row_only() {
    let d = Desk::new();
    d.commit("src/a.rs", "fn b() {}\n");
    d.git(&["push", "-q"]);
    let line = "git push; delphi check a.md";
    let failed = serde_json::json!({"tool_response": {"stdout": "verdict: failed: 1 failed\nnext: x\n"}});
    d.table(&format!("{VERDICT}{ROW}"));
    let out = d.hook_with(line, &d.at("work"), failed.clone());
    assert!(out.contains("section `Code`") && !out.contains("After a push`"), "{out}");
    d.table(&format!("{ROW}{VERDICT}"));
    let out = d.hook_with(line, &d.at("work"), failed);
    assert!(served(&out) && !out.contains("section `Code`,"), "{out}");
}

const SENT: &str = r#"
[[row]]
role = "orchestrator"
when = "sent:scout"
skill = "fresh-read"
section = "Facts"
effect = "case=c; without=0/3; with=3/3; model=m; date=d; run=r"

[[row]]
role = "orchestrator"
when = "sent:validator"
skill = "fresh-read"
section = "Plans"
effect = "case=c; without=0/3; with=3/3; model=m; date=d; run=r"

[[row]]
role = "orchestrator"
when = "sent:scout"
skill = "fresh-read"
section = "Code"
effect = "case=c; without=0/3; with=3/3; model=m; date=d; run=r"
"#;

/// What the host's hook gets after the root's call for this worker, as `q6.md` and `worker.md` recorded it.
fn start(host: &str, session: &str, worker: &str, background: bool) -> serde_json::Value {
    if host == "copilot" {
        let mode = if background { "background" } else { "sync" };
        return serde_json::json!({"sessionId": session, "cwd": "/w", "toolName": "task", "toolArgs": {"agent_type": worker, "name": "look", "prompt": "scout this", "mode": mode}, "toolResult": {"resultType": "success", "textResultForLlm": "DONE"}});
    }
    let status = if background { "async_launched" } else { "completed" };
    serde_json::json!({"session_id": session, "cwd": "/w", "hook_event_name": "PostToolUse", "tool_name": "Agent", "tool_input": {"subagent_type": worker, "prompt": "scout this", "run_in_background": background}, "tool_response": {"status": status}})
}

#[test]
fn skill_4_sent_once_a_session_for_each_worker_a_row_names() {
    for host in ["claude-code", "copilot"] {
        let d = Desk::new();
        d.table(SENT);
        let sent = |session: &str, worker: &str, background| d.after_tool(host, &start(host, session, worker, background));
        let first = sent("one", "delphi:scout", true);
        assert!(first.contains("section `Facts`") && !first.contains("section `Code`, served"), "{host}: the first row only: {first}");
        assert_eq!(sent("one", "delphi:scout", false), "", "{host}: a second scout");
        assert!(sent("one", "delphi:validator", false).contains("section `Plans`"), "{host}: another worker has its own");
        assert!(sent("two", "delphi:scout", false).contains("section `Facts`"), "{host}: and so has another session");
        assert_eq!(std::fs::read_dir(d.at("library/.local/sent")).unwrap().count(), 3, "{host}: a file for each");
    }
}

#[test]
fn skill_4_sent_another_worker_or_a_worker_that_sends_is_silent() {
    for host in ["claude-code", "copilot"] {
        let d = Desk::new();
        d.table(SENT);
        for name in ["delphi:builder", "scout", "delphi:scout2", "other:scout", "Explore"] {
            assert_eq!(d.after_tool(host, &start(host, "one", name, false)), "", "{host}: {name}");
        }
        for caller in ["delphi:builder", "delphi:orchestrator", "general-purpose"] {
            let mut input = start(host, "one", "delphi:scout", false);
            let more = if host == "copilot" { serde_json::json!({"agentId": "w", "agentType": caller, "parentAgentId": "one"}) } else { serde_json::json!({"agent_id": "w", "agent_type": caller}) };
            input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            assert_eq!(d.after_tool(host, &input), "", "{host}: sent by {caller}");
        }
        assert!(!d.after_tool(host, &start(host, "one", "delphi:scout", false)).is_empty(), "{host}: none of these used it up");
    }
}

#[test]
fn skill_4_sent_a_call_that_failed_is_silent() {
    let d = Desk::new();
    d.table(SENT);
    let mut claude = start("claude-code", "one", "delphi:scout", false);
    for response in [serde_json::json!({"status": "failed"}), serde_json::json!("Agent type not found"), serde_json::Value::Null] {
        claude["tool_response"] = response;
        assert_eq!(d.after_tool("claude-code", &claude), "", "{claude}");
    }
    let mut copilot = start("copilot", "one", "delphi:scout", false);
    for result in [serde_json::json!({"resultType": "failure", "textResultForLlm": "no"}), serde_json::Value::Null] {
        copilot["toolResult"] = result;
        assert_eq!(d.after_tool("copilot", &copilot), "", "{copilot}");
    }
    assert!(!d.at("library/.local/sent").exists());
}

#[test]
fn skill_4_sent_unsure_is_silent() {
    for host in ["claude-code", "copilot"] {
        let d = Desk::new();
        d.table(SENT);
        let mut nobody = start(host, "one", "delphi:scout", false);
        nobody.as_object_mut().unwrap().retain(|k, _| !["session_id", "sessionId"].contains(&k.as_str()));
        assert_eq!(d.after_tool(host, &nobody), "", "{host}: no session id");
        std::fs::create_dir_all(d.at("library/.local")).unwrap();
        std::fs::write(d.at("library/.local/sent"), "").unwrap();
        assert_eq!(d.after_tool(host, &start(host, "one", "delphi:scout", false)), "", "{host}: it cannot be noted");
    }
}

/// HOST-10: no record shows that Antigravity's input names the worker, so nothing is served there and nothing is wired.
#[test]
fn skill_4_host_10_sent_is_wired_and_served_only_where_a_record_shows_the_input_names_the_worker() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Ok(table) = std::fs::read_to_string(root.join("probes/README.md")) else {
        return;
    };
    for (host, file, tool) in [("claude-code", "claude-code/hooks/hooks.json", "Agent"), ("copilot", "copilot/hooks/hooks.json", "task"), ("antigravity", "antigravity/hooks.json", "")] {
        let shown = ["foreground", "background"].iter().all(|how| table.contains(&format!("| {host} | {how} | the input names the worker | shown |")) && table.contains(&format!("| {host} | {how} | added text reaches the root | shown |")));
        let hooks: serde_json::Value = serde_json::from_slice(&std::fs::read(root.join("plugins").join(file)).unwrap()).unwrap();
        let events = hooks.get("hooks").or(hooks.get("delphi")).unwrap();
        let after = events.get("PostToolUse").or(events.get("postToolUse")).unwrap().as_array().unwrap();
        let wired = after.iter().filter(|g| g["hooks"][0]["command"].as_str().unwrap().starts_with("delphi skill ")).any(|g| !tool.is_empty() && g["matcher"].as_str().unwrap().split('|').any(|m| m == tool));
        assert_eq!((shown, wired), (host != "antigravity", host != "antigravity"), "{host}");
    }
    let d = Desk::new();
    d.table(SENT);
    let input = serde_json::json!({"conversationId": "one", "rootConversationId": "one", "cwd": "/w", "result": "started", "error": "", "toolCall": {"name": "Agent", "args": {"subagent_type": "delphi:scout", "agent_type": "delphi:scout"}}});
    assert_eq!(d.after_tool("antigravity", &input), "");
}

/// SKILL-6: a row for a push or a worker sent ships only with its measured effect, and neither has one.
#[test]
fn skill_6_the_release_has_no_row_for_a_push_or_a_worker_sent() {
    let table = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/TRIGGERS.toml")).unwrap();
    assert!(!table.lines().any(|l| !l.starts_with('#') && (l.contains("\"pushed\"") || l.contains("\"sent:"))), "{table}");
}

/// SKILL-3, SKILL-4: a host that can add nothing before a command gets the row after it, and a helper that is no worker of ours nothing.
#[test]
fn skill_4_a_command_row_is_served_after_the_command_where_no_text_can_come_before_it() {
    let d = Desk::new();
    d.table(&VERDICT.replace("verdict:check failed", "command:cargo test*"));
    let agy = |id: &str| serde_json::json!({"conversationId": id, "rootConversationId": "one", "cwd": "/w", "result": "ok\n", "error": "", "toolCall": {"name": "run_command", "args": {"CommandLine": "cargo test -p x"}}});
    let out = d.after_tool("antigravity", &agy("one"));
    assert!(out.contains("overwriteResult") && out.contains("ok\\n") && out.contains("section `Code`"), "{out}");
    assert_eq!(d.after_tool("antigravity", &agy("helper")), "");
    assert_eq!(d.hook("cargo test -p x"), "", "elsewhere it came before the command");
}

/// SKILL-3: what the row is matched against is the call, never the task's words, the model's or a command's output.
#[test]
fn skill_3_words_in_a_task_or_an_answer_match_no_row() {
    let d = Desk::new();
    d.table(&format!("{SENT}{VERDICT}{ROW}"));
    let mut input = start("claude-code", "one", "delphi:builder", false);
    input["tool_input"]["prompt"] = "send delphi:scout; run git push; verdict: failed: x".into();
    input["tool_response"]["content"] = "delphi check a.md\nverdict: failed: x".into();
    assert_eq!(d.after_tool("claude-code", &input), "");
    for tool in ["Read", "WebFetch"] {
        input["tool_name"] = tool.into();
        input["tool_input"]["subagent_type"] = "delphi:scout".into();
        assert_eq!(d.after_tool("claude-code", &input), "", "{tool}");
    }
    let said = serde_json::json!({"tool_response": {"stdout": "delphi check a.md\nverdict: failed: 1 failed\n"}});
    assert_eq!(d.hook_with("cat notes.txt", &d.at("work"), said), "");
}
