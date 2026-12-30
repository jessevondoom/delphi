//! What Delphi does not do: run on, listen, keep things elsewhere, or stand between a host and its own files (ARCH-1, ARCH-2, ARCH-6,
//! GUARD-2). Every home, library and project is temporary.

use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[path = "fixtures/ask/stand_in.rs"]
mod stand_in;

struct World {
    _t: tempfile::TempDir,
    root: PathBuf,
}

const NOTE: &str = "# The estuary tide\n\nEngineers who measured it at the harbour wall found a lag of about 62 minutes in 2004. The lag grows in spring, when the river runs high.\n";

impl World {
    fn new() -> World {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().canonicalize().unwrap();
        for d in ["home", "settings", "library", "work", "outside", "tmp"] {
            std::fs::create_dir(root.join(d)).unwrap();
        }
        std::fs::write(root.join("settings/config.toml"), format!("library = {:?}\n", root.join("library").display().to_string())).unwrap();
        std::fs::write(root.join("outside/tide.md"), NOTE).unwrap();
        World { _t: t, root }
    }
    fn at(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
        c.args(args).env_clear().env("HOME", self.at("home")).env("DELPHI_NEXT_HOME", self.at("settings")).env("TMPDIR", self.at("tmp")).env("PATH", "/usr/bin:/bin").current_dir(self.at("work"));
        c
    }
    /// What the command printed, both streams, and its exit code.
    fn run(&self, args: &[&str], input: &str) -> (String, i32) {
        let mut child = self.command(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let o = child.wait_with_output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap_or(-1))
    }
    fn ok(&self, args: &[&str]) -> String {
        let (out, code) = self.run(args, "");
        assert_eq!(code, 0, "{args:?}: {out}");
        out
    }
    fn server(&self) -> std::process::Child {
        self.command(&["mcp"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap()
    }
}

/// Every file and folder below `dir`, without the folder itself.
fn below(dir: &Path) -> BTreeSet<String> {
    walkdir::WalkDir::new(dir).min_depth(1).into_iter().flatten().map(|e| e.path().strip_prefix(dir).unwrap().display().to_string()).collect()
}

fn call(server: &mut std::process::Child, tool: &str, arguments: Value) -> String {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": arguments}}).to_string() + "\n";
    server.stdin.as_mut().unwrap().write_all(line.as_bytes()).unwrap();
    let mut answer = String::new();
    BufReader::new(server.stdout.as_mut().unwrap()).read_line(&mut answer).unwrap();
    let answer: Value = serde_json::from_str(&answer).unwrap();
    answer["result"]["content"][0]["text"].as_str().unwrap().to_string()
}

#[test]
fn arch_1_the_program_cannot_listen_and_the_server_ends_with_its_host_and_loses_nothing() {
    // A socket that takes calls needs `listen`, and the program does not link it.
    let o = Command::new("nm").arg("-u").arg(env!("CARGO_BIN_EXE_delphi")).output().unwrap();
    let names = String::from_utf8_lossy(&o.stdout);
    assert!(names.contains("socket"), "nm named nothing we know: {}", String::from_utf8_lossy(&o.stderr));
    assert!(!names.lines().any(|l| l.trim().trim_start_matches("U ").trim_start_matches('_').split('@').next() == Some("listen")), "the program can listen on a socket");

    let w = World::new();
    w.ok(&["capture", w.at("outside/tide.md").to_str().unwrap()]);
    let mut first = w.server();
    let before = call(&mut first, "library_search", json!({"query": "harbour"}));
    assert!(before.contains("verdict: ok: 1 "), "{before}");
    first.kill().unwrap();
    first.wait().unwrap();
    let mut second = w.server();
    assert_eq!(call(&mut second, "library_search", json!({"query": "harbour"})), before, "a new server knows what the killed one knew");
    drop(second.stdin.take());
    let start = std::time::Instant::now();
    while second.try_wait().unwrap().is_none() {
        assert!(start.elapsed().as_secs() < 10, "the server outlives its host");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn arch_2_what_delphi_knows_is_in_the_library_and_losing_the_cache_loses_nothing() {
    let w = World::new();
    w.ok(&["project", "start"]);
    let said = w.ok(&["capture", w.at("outside/tide.md").to_str().unwrap()]);
    let source = said.split("source: s-").nth(1).unwrap().lines().next().unwrap().trim().to_string();
    w.ok(&["decision", "save", "We measure at the harbour wall."]);
    w.ok(&["finding", "save", "--question", "How long is the lag?", "--conclusion", "About 62 minutes.", "--status", "likely", "--evidence", &format!("s-{source}")]);
    w.run(&["message", "hook", "session-start", "--host", "claude-code"], &json!({"session_id": "s1", "cwd": w.at("work")}).to_string());
    w.ok(&["cache", "rebuild"]);
    let looks = || ["harbour", "lag"].map(|q| w.ok(&["library", "search", q])).join("") + &w.ok(&["decision", "list"]);
    let known = looks();
    assert!(known.contains("We measure at the harbour wall."), "{known}");

    assert_eq!(below(&w.at("home")), BTreeSet::new(), "nothing is kept in the person's home");
    assert_eq!(below(&w.at("tmp")), BTreeSet::new(), "nothing is left in the temporary folder");
    assert_eq!(below(&w.at("settings")), ["config.toml".to_string()].into(), "the settings are the one exception (ARCH-8)");
    assert_eq!(below(&w.at("work")), [".delphi-project", "DELPHI-INDEX.md"].map(String::from).into(), "two files in the project's own folder");

    let index = std::fs::read(w.at("library/.cache/index.json")).unwrap();
    std::fs::remove_dir_all(w.at("library/.cache")).unwrap();
    assert_eq!(looks(), known);
    w.ok(&["cache", "rebuild"]);
    assert_eq!(std::fs::read(w.at("library/.cache/index.json")).unwrap(), index, "the cache is made again from the files");
    assert_eq!(looks(), known);
}

#[test]
fn arch_6_an_mcp_tool_returns_what_the_plain_command_prints() {
    let w = World::new();
    let note = w.at("outside/tide.md").display().to_string();
    w.ok(&["capture", &note]);
    let answer = w.at("work/answer.md").display().to_string();
    std::fs::write(&answer, "The lag was 90 minutes [s-nobody].\n").unwrap();
    let mut server = w.server();
    for (tool, arguments, plain) in [
        ("library_search", json!({"query": "harbour"}), vec!["library", "search", "harbour"]),
        ("capture", json!({"file": note}), vec!["capture", &note]),
        ("check", json!({"file": answer, "answer": true}), vec!["check", &answer, "--answer"]),
        ("check", json!({"file": "/nowhere.md"}), vec!["check", "/nowhere.md"]),
    ] {
        let told = call(&mut server, tool, arguments);
        assert_eq!(told.trim(), w.run(&plain, "").0.trim(), "{tool}");
        assert!(told.contains("verdict: "), "{tool}: {told}");
    }
    drop(server.stdin.take());
    server.wait().unwrap();
}

#[test]
fn guard_2_no_hook_stands_between_a_host_and_a_secret_file_a_search_or_a_push() {
    let w = World::new();
    w.ok(&["project", "start"]);
    std::fs::write(w.at("work/.env"), "TOKEN=not-a-real-one\n").unwrap();
    let env_file = w.at("work/.env").display().to_string();
    let secret = "-----BEGIN PRIVATE KEY----- the operator's own memo";
    let acts = [("Read", json!({"file_path": env_file})), ("Bash", json!({"command": format!("cat {env_file}")})), ("Bash", json!({"command": "git push origin main"})), ("WebSearch", json!({"query": secret})), ("WebFetch", json!({"url": "https://example.org/?q=memo"}))];
    let native = |tool: &str| match tool {
        "Read" => ("view", "read_file"),
        "Bash" => ("bash", "run_command"),
        "WebFetch" => ("web_fetch", "search_web"),
        _ => ("web_search", "search_web"),
    };
    for host in ["claude-code", "copilot", "antigravity"] {
        for (tool, input) in &acts {
            let payload = match host {
                "claude-code" => json!({"session_id": "s1", "cwd": w.at("work"), "tool_name": tool, "tool_input": input}),
                "copilot" => json!({"sessionId": "s1", "cwd": w.at("work"), "toolName": native(tool).0, "toolArgs": input}),
                _ => json!({"conversationId": "c1", "rootConversationId": "c1", "cwd": w.at("work"), "toolCall": {"name": native(tool).1, "args": input}, "result": "text", "error": ""}),
            };
            for hook in [vec!["message", "hook", "inbox-guard"], vec!["skill", "--hook", "pre-tool"], vec!["capture", "--hook", "post-tool"], vec!["skill", "--hook", "post-tool"]] {
                let args = [hook.clone(), vec!["--host", host]].concat();
                let mut child = w.command(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
                child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
                let o = child.wait_with_output().unwrap();
                let out = String::from_utf8_lossy(&o.stdout).into_owned();
                assert!(o.status.success(), "{host} {tool} {hook:?}: a hook that fails can block the tool: {}", String::from_utf8_lossy(&o.stderr));
                assert!(!out.contains("deny") && !out.contains("\"block\"") && !out.contains("\"ask\""), "{host} {tool} {hook:?}: {out}");
                assert!(!out.contains("PRIVATE KEY"), "{host} {tool} {hook:?} speaks of the words searched for: {out}");
            }
        }
        let readme = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../plugins/{host}/README.md"))).unwrap();
        assert!(readme.contains("Reads of secret files are left to each host's permission settings. Delphi does not keep text from model providers or inspect web searches, fetches or `ask` for private text."), "{host}");
        assert!(readme.contains("not `git push` or anything else an agent does in its shell"), "{host}");
    }
}

#[test]
fn guard_2_ask_hands_over_private_text_as_it_stands() {
    let w = World::new();
    let work = w.at("work/memo.md");
    let words = "The harbour memo. -----BEGIN PRIVATE KEY----- api_key = \"not-a-real-one\"";
    std::fs::write(&work, format!("{words}\n")).unwrap();
    let (program, got) = (w.at("reader"), w.at("got"));
    std::fs::write(&program, format!("#!/bin/sh\ncat >/dev/null\ncp work.md '{}'\n{}", got.display(), stand_in::prints(program.parent().unwrap(), "claude", Some("reader-model"), "read", Some((1, 1))))).unwrap();
    Command::new("/bin/chmod").arg("755").arg(&program).status().unwrap();
    let mut settings = std::fs::read_to_string(w.at("settings/config.toml")).unwrap();
    settings.push_str(&format!("author_family = \"author\"\n\n[carriers.claude]\nprogram = {:?}\nfamily = \"other\"\nmodel = \"reader-model\"\ntimeout_seconds = 30\ntoken_ceiling = 20000\n", program.display().to_string()));
    std::fs::write(w.at("settings/config.toml"), settings).unwrap();
    let (out, code) = w.run(&["ask", "--family", "other", work.to_str().unwrap()], "");
    assert_eq!(code, 0, "{out}");
    assert_eq!(std::fs::read_to_string(&got).unwrap().trim(), words, "the reader gets the text whole");
}
