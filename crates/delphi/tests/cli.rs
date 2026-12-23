//! The plain command line: help and mistakes must be answered without side effects.

use std::process::{Command, Output, Stdio};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");

/// Run `delphi` against an empty home and return the output plus whether anything was written to the home.
fn run(args: &[&str]) -> (Output, bool) {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let out = Command::new(DELPHI)
        .args(args)
        .arg("--home")
        .arg(&home)
        .env_remove("DELPHI_WORKSPACE")
        .stdin(Stdio::null())
        .current_dir(t.path())
        .output()
        .unwrap();
    let touched = std::fs::read_dir(&home).unwrap().next().is_some();
    (out, touched)
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).to_string()
}

#[test]
fn help_is_stdout_exit_zero_and_touches_nothing() {
    for args in [&["--help"][..], &["-h"], &["help"]] {
        let (o, touched) = run(args);
        assert_eq!(o.status.code(), Some(0), "{:?}", args);
        assert!(text(&o.stdout).starts_with("usage:"), "{:?}", args);
        assert!(!touched, "{:?} wrote to the home", args);
    }
}

#[test]
fn every_command_answers_help_with_only_its_own_usage() {
    for cmd in ["update", "setup", "init", "doctor", "lint", "check", "decisions", "timers", "relay", "run", "chat", "models", "auth", "connectors", "needs", "kb", "daemon", "xenia", "endpoints", "status", "missions", "changelog", "tools", "skills", "hooks", "capabilities", "council"] {
        for flag in ["--help", "-h"] {
            let (o, touched) = run(&[cmd, flag]);
            assert_eq!(o.status.code(), Some(0), "{} {}", cmd, flag);
            let out = text(&o.stdout);
            let lines: Vec<&str> = out.lines().collect();
            assert_eq!(lines[0], "usage:", "{} {}: {}", cmd, flag, out);
            assert!(lines[1].starts_with(&format!("  delphi {}", cmd)), "{} {}: {}", cmd, flag, out);
            assert!(lines.iter().take_while(|l| !l.is_empty()).skip(1).all(|l| l.starts_with("  delphi ") || l.starts_with("    ")), "{} {}: option lines only before the sentence: {}", cmd, flag, out);
            assert!(lines.len() < 12, "{} {} printed more than its own page", cmd, flag);
            assert!(lines.iter().all(|l| l.chars().count() < 120), "{} {}: a line is too long:\n{}", cmd, flag, out);
            assert!(!touched, "{} {} wrote to the home", cmd, flag);
        }
    }
}

// specs/123 §7: `delphi council watch` reads; on a home with no workspace it says so and creates nothing.
#[test]
fn council_watch_without_a_workspace_creates_nothing() {
    for args in [&["council", "watch", "--once"][..], &["council", "watch", "t_0001", "--workspace", "w"], &["council"]] {
        let (o, touched) = run(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", text(&o.stderr));
        assert!(!touched, "{args:?} wrote to the home");
    }
}

#[test]
fn the_command_list_is_grouped_one_sentence_each_and_names_the_environment() {
    let (o, touched) = run(&["--help"]);
    let out = text(&o.stdout);
    assert!(!touched);
    for section in ["\nStart\n", "\nSet up\n", "\nWork\n", "\nInspect\n", "\nMaintain\n", "\nEnvironment\n"] {
        assert!(out.contains(section), "section {:?} in\n{}", section, out);
    }
    for cmd in ["chat", "run", "status", "missions", "doctor", "update"] {
        let line = out.lines().find(|l| l.starts_with(&format!("  delphi {} ", cmd))).unwrap_or_else(|| panic!("{} is listed:\n{}", cmd, out));
        assert!(line.len() > 26, "{} has a sentence: {}", cmd, line);
    }
    for var in ["DELPHI_HOME", "DELPHI_WORKSPACE", "DELPHI_UI", "DELPHI_THEME", "NO_COLOR", "DELPHI_REDUCE_MOTION", "DELPHI_NO_ONBOARD"] {
        assert!(out.contains(var), "{} is described", var);
    }
    assert!(out.lines().all(|l| l.chars().count() < 100), "no line wider than 100 columns:\n{}", out);
    assert!(!out.contains("self-update") && !out.contains("rollback]"), "retired commands are not listed");
}

/// A workspace in a scratch home, so `status` and `missions` have something to read.
fn workspace() -> (tempfile::TempDir, std::path::PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let proj = t.path().join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    Command::new("git").args(["init", "-q"]).current_dir(&proj).status().unwrap();
    let ok = Command::new(DELPHI).args(["init", "--non-interactive", "--workspace", "w", "--project"]).arg(&proj).arg("--home").arg(&home).stdin(Stdio::null()).output().unwrap();
    assert!(ok.status.success(), "{}", text(&ok.stderr));
    (t, home)
}

#[test]
fn status_is_a_few_lines_without_a_terminal_or_a_daemon() {
    let (_t, home) = workspace();
    let o = Command::new(DELPHI).args(["status", "--workspace", "w", "--home"]).arg(&home).stdin(Stdio::null()).output().unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    let labels: Vec<&str> = out.lines().filter_map(|l| l.split_whitespace().next()).collect();
    assert_eq!(labels, ["workspace", "daemon", "models", "health", "mission"], "{}", out);
    assert!(out.contains("not running"), "{}", out);
    assert!(out.contains("none configured: run `delphi setup`"), "a fresh workspace has no model: {}", out);
    assert!(out.contains("none yet"), "no mission before the first run: {}", out);
    // Reading the status started nothing.
    assert!(!home.join("run").read_dir().map(|mut d| d.any(|e| e.unwrap().path().extension().is_some_and(|x| x == "sock"))).unwrap_or(false), "no daemon was started");
}

#[test]
fn missions_lists_what_is_on_disk_newest_first() {
    let (_t, home) = workspace();
    let o = Command::new(DELPHI).args(["missions", "--workspace", "w", "--home"]).arg(&home).stdin(Stdio::null()).output().unwrap();
    assert_eq!(o.status.code(), Some(0));
    assert!(text(&o.stdout).contains("no missions yet"), "{}", text(&o.stdout));
    let ev = home.join("workspaces/w/local/missions/2026-10-25-session/events");
    std::fs::create_dir_all(&ev).unwrap();
    std::fs::write(ev.join("000001.jsonl"), "{}\n").unwrap();
    std::fs::create_dir_all(home.join("workspaces/w/local/missions/2026-10-20-session")).unwrap();
    let o = Command::new(DELPHI).args(["missions", "--workspace", "w", "--home"]).arg(&home).stdin(Stdio::null()).output().unwrap();
    let out = text(&o.stdout);
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0].contains("2026-10-25-session") && lines[0].ends_with("(latest)"), "{}", out);
    assert!(lines.iter().any(|l| l.contains("2026-10-20-session")), "{}", out);
    assert!(out.contains("delphi chat --mission <id>"), "{}", out);
}

#[test]
fn help_for_a_command_works_before_or_after_flags() {
    let (o, touched) = run(&["--workspace", "w", "init", "--help"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(text(&o.stdout).contains("delphi init"));
    assert!(!touched);
    let (o, _) = run(&["help", "doctor"]);
    assert!(text(&o.stdout).contains("delphi doctor"));
}

#[test]
fn an_unknown_command_is_named_and_exits_two() {
    for bad in ["stat", "bogus"] {
        let (o, touched) = run(&[bad]);
        assert_eq!(o.status.code(), Some(2));
        let err = text(&o.stderr);
        assert!(err.lines().next().unwrap().contains(&format!("`{}`", bad)), "{}", err);
        assert!(!err.contains("usage:"), "full usage dumped: {}", err);
        assert!(!touched);
    }
}

#[test]
fn flags_before_the_command_do_not_swallow_it() {
    // `--home X doctor` runs doctor, not the console; with no workspace it says so rather than creating one.
    let (o, touched) = run(&["doctor"]);
    let (o2, touched2) = {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        std::fs::create_dir(&home).unwrap();
        let o = Command::new(DELPHI).arg("--home").arg(&home).arg("doctor").stdin(Stdio::null()).current_dir(t.path()).output().unwrap();
        (o, std::fs::read_dir(&home).unwrap().next().is_some())
    };
    assert_eq!(o.status.code(), o2.status.code());
    assert_eq!(touched, touched2);
    assert!(!text(&o2.stdout).contains("created the workspace"));
}

#[test]
fn lint_outside_a_repository_is_an_error() {
    let t = tempfile::tempdir().unwrap();
    let o = Command::new(DELPHI).arg("lint").current_dir(t.path()).stdin(Stdio::null()).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("not in a git repository"));
}

#[test]
fn the_terminal_narrator_is_retired_and_says_where_to_look() {
    // `specs/111` §10: `delphi observe` and its alias answer with the reason and the app's guide, and touch nothing.
    for args in [&["observe"][..], &["narrator"], &["observe", "council", "--once"], &["observe", "--help"]] {
        let (o, touched) = run(args);
        assert_eq!(o.status.code(), Some(2), "{:?}", args);
        let err = text(&o.stderr);
        assert!(err.contains("retired") && err.contains("desktop app") && err.contains("docs/guides/desktop-app.md"), "{}", err);
        assert!(!touched);
    }
    let (o, _) = run(&["--help"]);
    assert!(!text(&o.stdout).contains("delphi observe"), "the help no longer lists it");
}

#[test]
fn xenia_help_and_explain_are_offline_fixed_text_that_touch_nothing_and_honour_json() {
    let (o, touched) = run(&["xenia", "help"]);
    assert_eq!(o.status.code(), Some(0));
    let t = text(&o.stdout);
    assert!(t.contains("member") && t.contains("steward") && t.contains("admin") && t.contains("delphi xenia status") && t.contains("troubleshooting"), "{t}");
    assert!(!touched, "help wrote to the home");

    let (o, touched) = run(&["xenia", "help", "recovery"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(text(&o.stdout).contains("MAJORITY of the epoch's admins"));
    assert!(!touched);

    let (o, _) = run(&["xenia", "help", "recovery", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["topic"], "recovery");

    let (o, _) = run(&["xenia", "help", "nope-not-a-topic"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("Topics:"));

    let (o, touched) = run(&["xenia", "explain", "expired"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(text(&o.stdout).contains("What to do:") && text(&o.stdout).contains("admin refresh"), "{}", text(&o.stdout));
    assert!(!touched);

    let (o, _) = run(&["xenia", "explain", "--json", "refused: the approval is not for the bytes held"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["slug"], "approval-mismatch");

    // Unknown text is not echoed, and the way on is named.
    let (o, _) = run(&["xenia", "explain", "CANARY-secret-https://user:pw@evil.example/x"]);
    assert_eq!(o.status.code(), Some(1));
    let both = format!("{}{}", text(&o.stdout), text(&o.stderr));
    assert!(both.contains("help troubleshooting") && !both.contains("CANARY") && !both.contains("evil"), "{both}");
    let (o, _) = run(&["xenia", "explain", "--json", "CANARY-secret"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o.stdout).contains("\"found\": false") && !text(&o.stdout).contains("CANARY"));
}

// specs/119 §2 items 1, 2 and 6: `delphi init` ends with the line that names the command, and `delphi research setup` without a
// terminal refuses unless its answers are flags, never ratifies, and is refused inside an agent seat.
#[test]
fn research_setup_needs_a_terminal_or_flags_writes_the_search_table_and_init_points_at_it() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let delphi = |args: &[&str], seat: bool| {
        let mut c = Command::new(DELPHI);
        c.args(args).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_BRIDGE_SOCKET").env_remove("DELPHI_BRIDGE_TOKEN").stdin(Stdio::null()).current_dir(t.path());
        if seat {
            c.env("DELPHI_BRIDGE_SOCKET", "/tmp/none.sock");
        }
        c.output().unwrap()
    };
    let o = delphi(&["init", "--non-interactive", "--workspace", "w"], false);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    // specs/119 §13.3 item 11: init writes the table with Parallel's keyless engine, so a fresh workspace always has a working search
    // table and there is no missing engine for init's last line to point at.
    assert!(!out.contains("research:"), "init has an engine to name, so it says nothing about research: {out}");
    let cfg = home.join("workspaces/w/config.toml");
    let before = std::fs::read_to_string(&cfg).unwrap();
    assert!(before.contains("[search]\nproviders = [\"parallel\"]"), "{before}");

    // No terminal and no flags: refused, and nothing is written.
    let o = delphi(&["research", "setup", "--workspace", "w"], false);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("needs a terminal") && text(&o.stderr).contains("--engine"), "{}", text(&o.stderr));
    // An engine with a key and no reference to one: refused. A key on the command line is not a reference.
    for extra in [&[][..], &["--credential", "BSA-a-pasted-key"]] {
        let mut args = vec!["research", "setup", "--workspace", "w", "--engine", "brave", "--no-test"];
        args.extend_from_slice(extra);
        let o = delphi(&args, false);
        assert_eq!(o.status.code(), Some(2), "{:?}: {}", extra, text(&o.stderr));
        assert!(text(&o.stderr).contains("--credential"), "{}", text(&o.stderr));
    }
    // Inside an agent seat: refused whatever the flags.
    let o = delphi(&["research", "setup", "--workspace", "w", "--engine", "parallel", "--no-test"], true);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("refused inside an agent seat"), "{}", text(&o.stderr));
    assert_eq!(std::fs::read_to_string(&cfg).unwrap(), before, "no refusal wrote anything");

    // With its answers as flags: the notice, the table, and no ratification.
    let o = delphi(&["research", "setup", "--workspace", "w", "--engine", "brave", "--credential", "env:BRAVE_API_KEY", "--no-test"], false);
    assert_eq!(o.status.code(), Some(0), "{}{}", text(&o.stdout), text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.contains("Queries leave this machine for the engine chosen (brave). Check its terms and your employer's rules first."), "{out}");
    assert!(out.contains("Not ratified: that is yours to do") && out.contains("Test query: not run"), "{out}");
    let after = std::fs::read_to_string(&cfg).unwrap();
    assert!(out.contains("Parallel stays the engine asked first") && out.contains("Parallel does not publish how long it keeps queries"), "{out}");
    assert!(after.contains("[search]") && after.contains("providers = [\"parallel\", \"brave\"]") && after.contains("credential = \"env:BRAVE_API_KEY\""), "{after}");
}

// specs/119 §5 and AC-7: `delphi kb health` on a workspace with sources and no claims prints the stalled-loop line, the doctor
// carries the same lines, one line a day goes to `local/health.jsonl`, and a home that does not exist is never created.
// specs/143 §2.9 and AC-21: `delphi bridge setup claude` needs a terminal or a reference; a token on the command line is not a
// reference; inside an agent seat it is refused whatever the flags; no refusal writes anything. With a reference and --no-test it
// writes only the reference.
#[test]
fn bridge_setup_needs_a_terminal_or_a_reference_and_is_refused_in_a_seat() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let delphi = |args: &[&str], seat: bool| {
        let mut c = Command::new(DELPHI);
        c.args(args).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_BRIDGE_SOCKET").env_remove("DELPHI_BRIDGE_TOKEN").stdin(Stdio::null()).current_dir(t.path());
        if seat {
            c.env("DELPHI_BRIDGE_SOCKET", "/tmp/none.sock");
        }
        c.output().unwrap()
    };
    let o = delphi(&["init", "--non-interactive", "--workspace", "w"], false);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let cfg = home.join("workspaces/w/config.toml");
    let before = std::fs::read_to_string(&cfg).unwrap();
    let token = "sk-ant-oat01-pasted-on-the-command-line";
    for (args, seat, says) in [
        (vec!["bridge", "setup", "claude", "--workspace", "w"], false, "needs a terminal"),
        (vec!["bridge", "setup", "claude", "--workspace", "w", "--credential", token, "--no-test"], false, "never the token itself"),
        (vec!["bridge", "setup", "claude", "--workspace", "w", "--credential", "env:BRIDGE_TOKEN", "--no-test"], true, "refused inside an agent seat"),
        (vec!["bridge", "setup", "agy", "--workspace", "w"], false, "`setup claude`, `setup copilot` and `setup codex` exist"),
        (vec!["bridge", "setup", "copilot", "--workspace", "w", "--credential", "keychain:bridge-copilot"], false, "the probe needs a model"),
    ] {
        let o = delphi(&args, seat);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", text(&o.stderr));
        assert!(text(&o.stderr).contains(says), "{args:?}: {}", text(&o.stderr));
        assert!(!text(&o.stderr).contains(token) && !text(&o.stdout).contains(token), "the token is never repeated");
    }
    // `codex` is not eligible by design: nothing is asked, stored or written; the items that fail are named, and exit 1.
    let o = delphi(&["bridge", "setup", "codex", "--workspace", "w"], false);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains("not eligible") && text(&o.stdout).contains("tools off") && text(&o.stdout).contains("login by a token"), "{}", text(&o.stdout));
    assert!(home.join("bridge/probe-codex.json").exists(), "the report is kept for the doctor");
    assert_eq!(std::fs::read_to_string(&cfg).unwrap(), before, "no refusal wrote anything");
    let o = delphi(&["bridge", "setup", "claude", "--workspace", "w", "--credential", "keychain:bridge-claude", "--no-test"], false);
    assert_eq!(o.status.code(), Some(0), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(text(&o.stdout).contains("subscription quota") && text(&o.stdout).contains("API-key endpoint"), "{}", text(&o.stdout));
    let after = std::fs::read_to_string(&cfg).unwrap();
    let block = "[bridge.claude]\ncredential = \"keychain:bridge-claude\"\n\n";
    assert!(after.contains(block), "{after}");
    assert_eq!(after.replacen(block, "", 1), before, "only the reference is added; every other line is kept");
}

// specs/143 §2.8 item 1: `delphi memory consolidate` and `delphi kb validate --pending` exist; anything else is a usage error that
// starts no daemon and writes nothing.
#[test]
fn memory_consolidate_and_kb_validate_answer_usage_without_a_daemon() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let delphi = |args: &[&str]| Command::new(DELPHI).args(args).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").stdin(Stdio::null()).current_dir(t.path()).output().unwrap();
    assert!(delphi(&["init", "--non-interactive", "--workspace", "w"]).status.success());
    for (args, says) in [(vec!["memory", "--workspace", "w"], "delphi memory consolidate"), (vec!["kb", "validate", "--workspace", "w"], "delphi kb validate --pending"), (vec!["kb", "validate", "--pending", "--limit", "0", "--workspace", "w"], "--limit")] {
        let o = delphi(&args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", text(&o.stderr));
        assert!(text(&o.stderr).contains(says), "{args:?}: {}", text(&o.stderr));
    }
    assert!(!home.join("workspaces/w/local/daemon.sock").exists() && !home.join("run").join("w.sock").exists(), "no daemon was started");
}

#[test]
fn kb_health_prints_the_stalled_loop_lines_writes_one_line_a_day_and_never_creates_a_home() {
    let (t, home) = workspace();
    let delphi = |args: &[&str], home: &std::path::Path| Command::new(DELPHI).args(args).arg("--home").arg(home).env_remove("DELPHI_WORKSPACE").stdin(Stdio::null()).current_dir(t.path()).output().unwrap();
    let source = home.join("library/sources/s-0123456789ab");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("meta.json"), r#"{"capture_level": "pointer", "licence": "unknown"}"#).unwrap();

    let o = delphi(&["kb", "health", "--workspace", "w"], &home);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.starts_with("knowledge health, 20"), "{out}");
    assert!(out.contains("0 claims: research has kept no claim. See delphi research setup."), "{out}");
    assert!(out.contains("1 sources (pointer 1, excerpts 0, full 0, private 0): none has text kept"), "{out}");
    for needle in ["pages", "imported summaries", "staged notes waiting", "lessons", "research requests in 30 days", "searches of the knowledge base found nothing in 30 days"] {
        assert!(out.contains(needle), "{needle}: {out}");
    }
    assert!(!out.contains("topics") && !out.contains("provisional"), "stores that are not there are left out: {out}");

    // One line a day, however often it is asked.
    let series = home.join("workspaces/w/local/health.jsonl");
    assert_eq!(std::fs::read_to_string(&series).unwrap().lines().count(), 1);
    let o = delphi(&["kb", "health", "--json", "--workspace", "w"], &home);
    assert_eq!(o.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((v["sources"]["total"].as_u64(), v["claims"]["total"].as_u64(), v["sources"]["kept"]["pointer"].as_u64()), (Some(1), Some(0), Some(1)), "{v}");
    let line: serde_json::Value = serde_json::from_str(std::fs::read_to_string(&series).unwrap().lines().next().unwrap()).unwrap();
    assert_eq!(std::fs::read_to_string(&series).unwrap().lines().count(), 1, "today's line is written once");
    assert_eq!(line, v, "the daily line holds the same figures");

    // The doctor has the same lines as a section, as facts.
    let o = delphi(&["doctor", "--workspace", "w"], &home);
    let out = text(&o.stdout);
    assert!(out.contains("[ok] 21 knowledge-health: 0 claims: research has kept no claim. See delphi research setup."), "{out}");
    assert_eq!(std::fs::read_to_string(&series).unwrap().lines().count(), 1, "the doctor reads; it writes no line");

    // A home that does not exist: an error, and nothing is created.
    let nowhere = t.path().join("nowhere");
    let o = delphi(&["kb", "health", "--workspace", "w"], &nowhere);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stdout));
    assert!(!nowhere.exists(), "the home was not created");
    let o = delphi(&["kb", "health", "--nonsense", "--workspace", "w"], &home);
    assert_eq!(o.status.code(), Some(2));
}

// specs/115 §4 item 2: `delphi kb search --project <name>` returns that project's research and names it; `--all-projects` adds every
// project's research to the ordinary results; without either, as before, no project row. A name the workspace does not list, and both
// flags at once, are refused; inside an agent seat both flags are refused, since the projects' research is the operator's view.
#[test]
fn kb_search_names_the_project_of_its_research_results_and_the_project_flags_are_the_operators() {
    let (t, home) = workspace();
    let proj = t.path().join("proj");
    std::fs::create_dir_all(proj.join("research")).unwrap();
    std::fs::write(proj.join("research/tides.md"), "# Tides\n\nThe wallabytide spring range is four metres.\n").unwrap();
    std::fs::write(proj.join("NOTES.md"), "# Notes\n\nwallabytide notes outside research.\n").unwrap();
    let run = |args: &[&str], seat: bool| {
        let mut c = Command::new(DELPHI);
        c.args(args).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_BRIDGE_SOCKET").env_remove("DELPHI_BRIDGE_TOKEN").stdin(Stdio::null()).current_dir(t.path());
        if seat {
            c.env("DELPHI_BRIDGE_SOCKET", "/tmp/none.sock");
        }
        c.output().unwrap()
    };
    let o = run(&["project", "register", proj.to_str().unwrap(), "--workspace", "w"], false);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let registry: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(home.join("workspaces/w/local/projects.json")).unwrap()).unwrap();
    let name = registry["projects"].as_object().unwrap().values().next().unwrap()["display_name"].as_str().unwrap().to_string();
    let o = run(&["kb", "index", "--workspace", "w"], false);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let o = run(&["kb", "search", "wallabytide", "--project", &name, "--lexical", "--workspace", "w"], false);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.contains("research/tides.md") && out.contains(&format!("project: {name}")) && !out.contains("NOTES.md"), "{out}");
    let o = run(&["kb", "search", "wallabytide", "--all-projects", "--lexical", "--workspace", "w"], false);
    assert!(text(&o.stdout).contains(&format!("project: {name}")), "{}", text(&o.stdout));
    let o = run(&["kb", "search", "wallabytide", "--lexical", "--untrusted", "--workspace", "w"], false);
    assert!(!text(&o.stdout).contains("project: ") && !text(&o.stdout).contains("tides.md"), "{}", text(&o.stdout));
    let o = run(&["kb", "search", "wallabytide", "--project", "nobody", "--workspace", "w"], false);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    let o = run(&["kb", "search", "wallabytide", "--project", &name, "--all-projects", "--workspace", "w"], false);
    assert_eq!(o.status.code(), Some(2));
    for flag in [vec!["--project", name.as_str()], vec!["--all-projects"]] {
        let mut args = vec!["kb", "search", "wallabytide", "--workspace", "w"];
        args.extend(flag.iter().copied());
        let o = run(&args, true);
        assert_eq!(o.status.code(), Some(2), "{flag:?}");
        assert!(text(&o.stderr).contains("are the operator's") && !text(&o.stdout).contains("wallabytide"), "{}", text(&o.stderr));
    }
}

/// Spec 121 §3 items 3, 5 and 7: `handling status` and the first `reconcile` change nothing; `--apply` labels an imported email and
/// a later run changes nothing; `set` and `clear` are refused inside an agent seat and without a terminal.
#[test]
fn handling_status_and_reconcile_count_and_set_and_clear_are_the_operators() {
    let (t, home) = workspace();
    let page = t.path().join("mail.md");
    std::fs::write(&page, "# Mail digest\n\nThe launch moves to May. Source: https://mail.example.com/thread/1\n").unwrap();
    let run = |args: &[&str], seat: bool| {
        let mut c = Command::new(DELPHI);
        c.args(args).args(["--workspace", "w"]).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_BRIDGE_SOCKET").env_remove("DELPHI_BRIDGE_TOKEN").stdin(Stdio::null()).current_dir(t.path());
        if seat {
            c.env("DELPHI_BRIDGE_SOCKET", "/tmp/none.sock");
        }
        c.output().unwrap()
    };
    let o = run(&["kb", "import", page.to_str().unwrap()], false);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let records = home.join("workspaces/w/local/handling/records.json");
    let before = std::fs::read_to_string(&records).unwrap();
    assert!(before.contains("\"personal\""), "the import assigned by path: {before}");
    std::fs::remove_file(&records).unwrap();
    let o = run(&["handling", "status", "--json"], false);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|_| panic!("{}", text(&o.stderr)));
    assert_eq!(v["labelled_by_path"]["email"], 1);
    let o = run(&["handling", "reconcile"], false);
    assert!(o.status.success() && text(&o.stdout).contains("first reconciliation is a dry run") && !records.exists(), "{}", text(&o.stdout));
    let o = run(&["handling", "reconcile", "--apply", "--json"], false);
    assert!(o.status.success() && records.exists(), "{}", text(&o.stderr));
    let o = run(&["handling", "reconcile", "--json"], false);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((v["dry_run"].as_bool(), v["changed"].as_u64()), (Some(false), Some(0)), "after --apply a plain run applies, and changes nothing");
    let after = std::fs::read_to_string(&records).unwrap();
    for (cmd, seat, why) in [("clear", true, "agent seat"), ("clear", false, "at a terminal"), ("set", true, "agent seat"), ("set", false, "at a terminal")] {
        let o = run(&["handling", cmd, "local/summaries/x.md", "private"], seat);
        assert_eq!(o.status.code(), Some(2), "{cmd} {seat}");
        assert!(text(&o.stderr).contains(why), "{}", text(&o.stderr));
    }
    assert_eq!(std::fs::read_to_string(&records).unwrap(), after, "a refused set or clear changes nothing");
}

// specs/129 AC-2 and §9 item 1: `delphi teach` and `delphi learn unteach` with stdin that is not a terminal refuse and write nothing,
// even when what stdin holds is `yes`; `delphi learn lessons` only reads.
#[test]
fn teach_and_unteach_refuse_stdin_that_is_not_a_terminal_and_write_nothing() {
    use std::io::Write;
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let delphi = |args: &[&str]| {
        let mut c = Command::new(DELPHI).args(args).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).current_dir(t.path()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(b"yes\n").unwrap();
        c.wait_with_output().unwrap()
    };
    let o = Command::new(DELPHI).args(["init", "--non-interactive", "--workspace", "w"]).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").stdin(Stdio::null()).current_dir(t.path()).output().unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    let ws = home.join("workspaces/w");
    let files = ["local/memory/agents/builder/lessons.md", "local/ratified/memory/agents/builder/lessons.md", "local/ratified.lock"];
    let before: Vec<Option<Vec<u8>>> = files.iter().map(|p| std::fs::read(ws.join(p)).ok()).collect();
    // `--help` answers without touching the workspace.
    let o = delphi(&["teach", "--help"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(text(&o.stdout).starts_with("usage:\n  delphi teach <role>"), "{}", text(&o.stdout));
    let o = delphi(&["teach", "builder", "T: before a release D: regenerate the docs", "--goal", "the docs test fails", "--workspace", "w"]);
    assert_eq!(o.status.code(), Some(1), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(text(&o.stderr).contains("needs a terminal") && text(&o.stderr).contains("nothing was written"), "{}", text(&o.stderr));
    // `delphi init` seeds the builder's lessons, so there is one to try to unteach.
    let o = delphi(&["learn", "lessons", "builder", "--workspace", "w"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let listed = text(&o.stdout);
    assert!(listed.starts_with("builder: ") && listed.contains("served: not counted yet"), "{listed}");
    let id = listed.lines().nth(1).and_then(|l| l.split_whitespace().next()).unwrap().to_string();
    let o = delphi(&["learn", "unteach", "builder", &id, "--workspace", "w"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("needs a terminal"), "{}", text(&o.stderr));
    assert_eq!(files.iter().map(|p| std::fs::read(ws.join(p)).ok()).collect::<Vec<_>>(), before, "nothing was written");
    assert!(!ws.join("local/lessons-log").exists() && !home.join("operator/lessons-log").exists(), "not even the lessons log");
}

/// A home with nothing in it, and `delphi` run against it from outside any agent seat.
fn library_home() -> (tempfile::TempDir, std::path::PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    std::fs::create_dir(&home).unwrap();
    (t, home)
}

fn delphi_at(home: &std::path::Path, args: &[&str]) -> Output {
    Command::new(DELPHI).args(args).arg("--home").arg(home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_BRIDGE_SOCKET").env_remove("DELPHI_BRIDGE_TOKEN").stdin(Stdio::null()).current_dir(home.parent().unwrap()).output().unwrap()
}

fn tree(dir: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        if e.path().is_dir() {
            out.extend(tree(&e.path()));
        } else {
            out.push((e.path(), std::fs::read(e.path()).unwrap()));
        }
    }
    out.sort();
    out
}

// specs/142 AC-3: `delphi sources verify` passes a capture as it was stored, reports a version whose `source.md` was edited by hand
// with exit 1, and changes nothing.
#[test]
fn sources_verify_reports_a_capture_edited_by_hand_and_changes_nothing() {
    let (t, home) = library_home();
    let page = t.path().join("tides.md");
    std::fs::write(&page, "# Tides\n\nThe tide turns twice a day.\n").unwrap();
    let o = delphi_at(&home, &["sources", "add", page.to_str().unwrap(), "--licence", "CC0-1.0"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let id = std::fs::read_dir(home.join("library/sources")).unwrap().flatten().next().unwrap().file_name().to_string_lossy().to_string();
    let dir = home.join("library/sources").join(&id);
    assert!(dir.join("raw").is_file() && dir.join("capture.json").is_file() && dir.join("source.md").is_file());

    let o = delphi_at(&home, &["sources", "verify"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains("1 capture(s) checked, 0 differ"), "{}", text(&o.stdout));

    std::fs::write(dir.join("source.md"), "# Tides\n\nThe tide never turns.\n").unwrap();
    let before = tree(&home);
    let o = delphi_at(&home, &["sources", "verify", &id]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.contains(&format!("{id} version 1: source.md is not what was captured")) && out.contains("1 capture(s) checked, 1 differ") && out.contains("Nothing was changed."), "{out}");
    let o = delphi_at(&home, &["sources", "verify", "--json"]);
    assert_eq!(o.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((v["checked"].as_u64(), v["differ"][0]["id"].as_str(), v["differ"][0]["file"].as_str(), v["differ"][0]["version"].as_str()), (Some(1), Some(id.as_str()), Some("source.md"), Some("1")), "{v}");
    assert_eq!(tree(&home), before, "verify changes nothing");

    let o = delphi_at(&home, &["sources", "verify", "no-such-source"]);
    assert_eq!(o.status.code(), Some(1));
}

// specs/142 AC-30 (slice D2): `sources cache list` shows size, last use and whether `raw` is held; `pin` keeps a source from
// `cache purge`; `purge` removes the text and leaves the record; `sources private list|purge` still work.
#[test]
fn sources_cache_list_pin_and_purge_and_the_old_spelling_still_works() {
    let (t, home) = library_home();
    let words: String = (0..400).map(|i| format!("tide{i} ")).collect();
    let call = serde_json::json!({"sources": [
        {"locator": "https://example.org/tides", "text": format!("The tide turns twice a day. {words}"), "title": "Tides"},
        {"locator": "https://example.org/harbour", "text": format!("The harbour opens at dawn. {words}"), "title": "Harbour"}
    ]});
    std::fs::write(t.path().join("call.json"), serde_json::to_vec(&call).unwrap()).unwrap();
    let o = delphi_at(&home, &["sources", "capture", t.path().join("call.json").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}{}", text(&o.stdout), text(&o.stderr));
    let o = delphi_at(&home, &["sources", "cache", "list", "--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let rows = v["sources"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{v}");
    assert!(rows.iter().all(|r| r["bytes"].as_u64() > Some(0) && r["raw_held"].is_boolean() && r["last_use"].is_null() && r["pinned"] == false), "{v}");
    let ids: Vec<String> = rows.iter().map(|r| r["id"].as_str().unwrap().to_string()).collect();
    let o = delphi_at(&home, &["sources", "cache", "list"]);
    assert!(text(&o.stdout).contains("never used") && text(&o.stdout).contains("2 source(s)"), "{}", text(&o.stdout));

    let o = delphi_at(&home, &["sources", "pin", &ids[0]]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains("pinned"), "{}", text(&o.stdout));
    let o = delphi_at(&home, &["sources", "cache", "purge", &ids[0], &ids[1]]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.contains(&format!("{}: kept (pinned", ids[0])) && out.contains(&format!("{}: text and raw removed", ids[1])) && out.contains("1 source(s)"), "{out}");
    let dir = home.join("library/sources").join(&ids[1]);
    assert!(!dir.join("source.md").exists() && !dir.join("raw").exists() && dir.join("meta.json").is_file() && dir.join("capture.json").is_file(), "the record stays");
    assert!(home.join("library/sources").join(&ids[0]).join("source.md").is_file(), "the pinned source keeps its text");
    let o = delphi_at(&home, &["sources", "cache", "unpin", &ids[0]]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let o = delphi_at(&home, &["sources", "cache", "list", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["sources"].as_array().map(Vec::len), Some(1), "{v}");
    assert_eq!(v["sources"][0]["pinned"], false, "{v}");

    // the old spelling
    let o = delphi_at(&home, &["sources", "private", "list"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let o = delphi_at(&home, &["sources", "private", "purge"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains("0 source(s)"), "{}", text(&o.stdout));
}

// specs/142 AC-15 (slice F), the command: `sources reextract` names one source or --all; a file kept as it is has no extractor to run
// again and is skipped with why (exit 1 for one named source); --all reads every source and writes nothing without --apply.
#[test]
fn sources_reextract_skips_text_it_did_not_make_and_writes_nothing_without_apply() {
    let (t, home) = library_home();
    let page = t.path().join("tides.md");
    std::fs::write(&page, "# Tides\n\nThe tide turns twice a day.\n").unwrap();
    let o = delphi_at(&home, &["sources", "add", page.to_str().unwrap(), "--licence", "CC0-1.0"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let id = std::fs::read_dir(home.join("library/sources")).unwrap().flatten().next().unwrap().file_name().to_string_lossy().to_string();
    let before = tree(&home);
    let o = delphi_at(&home, &["sources", "reextract", &id]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains("skipped: its text was made by `plain-text`"), "{}", text(&o.stdout));
    let o = delphi_at(&home, &["sources", "reextract", "--all", "--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((v["applied"].as_bool(), v["sources"][0]["outcome"].as_str()), (Some(false), Some("skipped")), "{v}");
    assert_eq!(tree(&home), before, "nothing was written");
    let o = delphi_at(&home, &["sources", "reextract"]);
    assert_eq!(o.status.code(), Some(2));
}

// specs/142 AC-14: `delphi sources show` lists a source's orphans below its record, each with its own quote, the version and date it
// last resolved in, and why; `kb health` counts them.
#[test]
fn sources_show_lists_the_orphans_with_their_quote_version_date_and_reason() {
    let (t, home) = library_home();
    let page = t.path().join("tides.md");
    std::fs::write(&page, "# Tides\n\nThe tide turns twice a day in this bay.\n").unwrap();
    let o = delphi_at(&home, &["sources", "add", page.to_str().unwrap(), "--licence", "CC0-1.0"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let id = std::fs::read_dir(home.join("library/sources")).unwrap().flatten().next().unwrap().file_name().to_string_lossy().to_string();
    let o = delphi_at(&home, &["claims", "add", "The tide turns twice a day", "--source", &id, "--locator", "p1", "--quote", "turns twice a day in this bay"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let o = delphi_at(&home, &["sources", "show", &id, "--offline"]);
    assert!(!text(&o.stdout).contains("orphans"), "{}", text(&o.stdout));

    // the page changes and the quote is gone: version 2, and the anchor is an orphan
    std::fs::write(&page, "# Tides\n\nThe harbour opens at dawn.\n").unwrap();
    let o = delphi_at(&home, &["sources", "add", page.to_str().unwrap(), "--licence", "CC0-1.0"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let o = delphi_at(&home, &["sources", "show", &id, "--offline"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    let today = &out.lines().find(|l| l.trim_start().starts_with("retrieved")).unwrap().split_whitespace().nth(1).unwrap()[..10];
    assert!(out.contains("  orphans        1 anchor(s) that no longer resolve"), "{out}");
    let line = out.lines().find(|l| l.contains("last found in version")).unwrap();
    assert!(line.starts_with(&format!("    \"turns twice a day in this bay\"  last found in version 1 of {today}: not in the newer text  (")), "{line}");
    assert!(out.find("  text ").unwrap() < out.find("  orphans").unwrap(), "below the text: {out}");
    assert!(out.contains("  capture        by operator, text by plain-text, 0 revisit(s)"), "{out}");
    let o = delphi_at(&home, &["sources", "show", &id, "--offline", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((v["orphans"][0]["quote"].as_str(), v["orphans"][0]["version"].as_str(), v["orphans"][0]["why"].as_str()), (Some("turns twice a day in this bay"), Some("1"), Some("not in the newer text")), "{v}");
    // `show` is an open: the use is in the ledger
    let ledger: serde_json::Value = serde_json::from_slice(&std::fs::read(home.join("library/cache-use.json")).unwrap()).unwrap();
    assert!(ledger["uses"][&id].is_i64(), "{ledger}");
}

/// `specs/139` §11 item 3: an agent reads the disputes queue, and never answers it: inside an agent seat `resolve` is refused before
/// anything is opened or written, whatever the answer.
#[test]
fn an_agent_seat_reads_the_disputes_queue_and_cannot_resolve() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let seat = |args: &[&str]| Command::new(DELPHI).args(args).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_BRIDGE_TOKEN").env("DELPHI_BRIDGE_SOCKET", "/tmp/none.sock").stdin(Stdio::null()).current_dir(t.path()).output().unwrap();
    let o = seat(&["pages", "disputes", "--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout).trim(), "[]");
    for answer in [&["--keep"][..], &["--drop"], &["--note", "the gauge was moved"]] {
        let mut args = vec!["pages", "disputes", "resolve", "harbour-tide", "1", "--workspace", "w"];
        args.extend_from_slice(answer);
        let o = seat(&args);
        assert_eq!(o.status.code(), Some(2), "{answer:?}: {}", text(&o.stderr));
        assert!(text(&o.stderr).contains("agent seat"), "{}", text(&o.stderr));
    }
    assert!(!home.join("library").exists() && !home.join("workspaces").exists(), "a refusal writes nothing");
}

/// `specs/144` A2: `pages replay-failed` resolves its workspace the way `pages rebuild` does. It used to skip the
/// resolution and exit 4 with nothing printed. Without a workspace it now gives the same answer as `rebuild`: a refusal
/// that names the workspace, never a silent exit.
#[test]
fn pages_replay_failed_resolves_its_workspace_like_rebuild_and_is_never_silent() {
    let (rebuild, _) = run(&["pages", "rebuild", "some-slug", "--workspace", "missing"]);
    let (replay, _) = run(&["pages", "replay-failed", "--workspace", "missing"]);
    assert_eq!(replay.status.code(), rebuild.status.code(), "replay: {}", text(&replay.stderr));
    assert!(!text(&replay.stderr).trim().is_empty(), "replay-failed said nothing");
}

/// `specs/136` §3.4 item 3, AC-7: `delphi workspaces` reads the home without changing it. An empty home says so; a workspace folder
/// is listed as not running with the command that opens it; `--json` is the same list; an unknown option is refused.
#[test]
fn specs_136_ac_7_delphi_workspaces_lists_the_home_and_writes_nothing() {
    let (o, touched) = run(&["workspaces"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(text(&o.stdout).starts_with("No workspace in "), "{}", text(&o.stdout));
    assert!(!touched, "an empty home stays empty");

    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    std::fs::create_dir_all(home.join("workspaces/notes")).unwrap();
    std::fs::write(home.join("workspaces/notes/config.toml"), "").unwrap();
    std::fs::create_dir_all(home.join("workspaces/no config")).unwrap();
    let run_in = |args: &[&str]| Command::new(DELPHI).args(args).arg("--home").arg(&home).env("HOME", t.path()).env_remove("DELPHI_HOME").stdin(Stdio::null()).current_dir(t.path()).output().unwrap();
    let o = run_in(&["workspaces"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.starts_with("NAME") && out.contains("notes") && out.contains("not running") && !out.contains("no config"), "{out}");
    let o = run_in(&["workspaces", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let w = &v["workspaces"][0];
    assert_eq!((w["name"].as_str(), w["state"].as_str(), v["not_shown"].as_u64()), (Some("notes"), Some("not running"), Some(0)));
    assert_eq!(w["command"].as_str().unwrap(), format!("delphi --workspace notes --home {}", home.display()));
    assert_eq!(v["workspaces"].as_array().unwrap().len(), 1);
    let mut names: Vec<String> = std::fs::read_dir(&home).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["workspaces"], "nothing was written to the home");
    let o = run_in(&["workspaces", "--all"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("unknown option `--all`"), "{}", text(&o.stderr));
}

/// specs/135 AC-A9-21 (the seat part): `forge finish --gates --no-slot` inside a Delphi seat exits 2, runs no gate, and writes
/// nothing: no register in the machine directory, no file in the checkout.
#[test]
fn no_slot_refused_in_a_seat() {
    let t = tempfile::tempdir().unwrap();
    let (home, machine, repo) = (t.path().join("home"), t.path().join("machine"), t.path().join("repo"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&repo).unwrap();
    let o = Command::new(DELPHI)
        .args(["forge", "finish", "--gates", "--no-slot", "--repo"])
        .arg(&repo)
        .arg("--home")
        .arg(&home)
        .env("DELPHI_SEAT", "1")
        .env("DELPHI_MACHINE_DIR", &machine)
        .env_remove("DELPHI_WORKSPACE")
        .stdin(Stdio::null())
        .current_dir(t.path())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("--no-slot is refused inside a Delphi seat") && text(&o.stdout).is_empty(), "{}", text(&o.stderr));
    assert!(!machine.exists(), "no register was touched");
    assert!(std::fs::read_dir(&repo).unwrap().next().is_none(), "nothing was written in the checkout");
    // `--slot-wait <dur>` takes a value (it is not read as a subcommand): the same refusal, and a bad value is a usage error.
    let finish = |extra: &[&str]| {
        Command::new(DELPHI)
            .args(["forge", "finish", "--gates"])
            .args(extra)
            .arg("--repo")
            .arg(&repo)
            .arg("--home")
            .arg(&home)
            .env("DELPHI_SEAT", "1")
            .env("DELPHI_MACHINE_DIR", &machine)
            .env_remove("DELPHI_WORKSPACE")
            .stdin(Stdio::null())
            .current_dir(t.path())
            .output()
            .unwrap()
    };
    let o = finish(&["--slot-wait", "5m", "--no-slot"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("--no-slot is refused inside a Delphi seat") && !text(&o.stderr).contains("subcommand"), "{}", text(&o.stderr));
    let o = finish(&["--slot-wait", "soon", "--no-slot"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(!text(&o.stderr).contains("subcommand") && !text(&o.stderr).contains("--no-slot is refused"), "a bad duration is its own usage error: {}", text(&o.stderr));
    assert!(!machine.exists());
}

/// specs/135 AC-A5-6 and AC-A5-7: the skill's three-line pattern (§19.4 item 2), run in a shell against a short process, leaves
/// no heavy entry behind on success or on failure and keeps the heavy process's exit code; the register is in
/// `$DELPHI_MACHINE_DIR`, never in `--home` or `$HOME`.
#[test]
fn specs_135_ac_a5_6_the_skills_heavy_pattern_leaves_no_entry_behind() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let machine = t.path().join("machine");
    std::fs::create_dir_all(home.join("workspaces/default")).unwrap();
    // The thresholds are the workspace's: set high so the machine's real load and builds never refuse the test (from spec 135
    // §23.2.1, A9-L1, `heavy start` runs the slot admission: the band and the capacity).
    std::fs::write(home.join("workspaces/default/config.toml"), "[forge]\nbuild_load = 1000\nhost_only_load = 1024\nbuild_slots = 1024\n").unwrap();
    let script = r#"
sh -c 'sleep 1; exit "$0"' "$CODE" & pid=$!
"$DELPHI" forge heavy start "cargo test --workspace" --pid "$pid" --expect 1m --by heavy-test --home "$H" || { kill "$pid"; exit 1; }
wait "$pid"; code=$?; "$DELPHI" forge heavy done --by heavy-test; exit "$code"
"#;
    // The pattern runs detached (re-parented to PID 1), so its `delphi` resolves no session root and records §19.4's anchor
    // entry, as on CI. Run under a host session, the entry would be owned by the session root, and `heavy done` would rightly
    // wait for that session's build processes, the `cargo test` running this test among them (spec 135 §23.2.3 item 8).
    let detached = r#"( sleep 1; /bin/sh -c "$SCRIPT" > "$OUT/out" 2> "$OUT/err"; echo $? > "$OUT/code.tmp"; mv "$OUT/code.tmp" "$OUT/code" ) & exit 0"#;
    for code in [0, 3] {
        let outd = tempfile::tempdir().unwrap();
        let o = Command::new("/bin/sh")
            .arg("-c")
            .arg(detached)
            .env("SCRIPT", script)
            .env("OUT", outd.path())
            .env("DELPHI", DELPHI)
            .env("H", &home)
            .env("CODE", code.to_string())
            .env("HOME", t.path())
            .env("DELPHI_MACHINE_DIR", &machine)
            .env_remove("DELPHI_HOME")
            .env_remove("DELPHI_WORKSPACE")
            .stdin(Stdio::null())
            .current_dir(t.path())
            .output()
            .unwrap();
        assert!(o.status.success());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !outd.path().join("code").exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let got = std::fs::read_to_string(outd.path().join("code")).unwrap_or_default();
        let (out, err) = (std::fs::read_to_string(outd.path().join("out")).unwrap_or_default(), std::fs::read_to_string(outd.path().join("err")).unwrap_or_default());
        assert_eq!(got.trim(), code.to_string(), "{out}{err}");
        assert!(out.contains("starting heavy: cargo test --workspace, ~1 min (pid ") && out.contains("done heavy: cargo test --workspace ("), "{out}{err}");
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(machine.join("heavy.json")).unwrap()).unwrap();
        assert_eq!(v["entries"].as_array().map(Vec::len), Some(0), "no entry is left behind: {v}");
    }
    assert!(!t.path().join(".delphi").exists(), "$HOME/.delphi is not used when DELPHI_MACHINE_DIR is set");
    assert!(!home.join("forge").exists() && !home.join("machine").exists(), "--home does not move the register");
}

/// Spec 062 §3.3.1 (A2), Rule 1 sources 3 and 4: `delphi mcp --cwd <registered project>` finds its workspace from that folder even when
/// launched from an unregistered checkout, and a startup refusal prints no folder path (R8).
#[test]
fn mcp_cwd_flag_picks_the_workspace_before_the_launch_folder_and_startup_refusals_print_no_path() {
    let (t, home) = workspace();
    let proj = t.path().join("proj");
    let elsewhere = t.path().join("elsewhere-checkout");
    std::fs::create_dir_all(&elsewhere).unwrap();
    Command::new("git").args(["init", "-q"]).current_dir(&elsewhere).status().unwrap();
    let serve = |extra: &[&str], env: Option<&str>| {
        let mut c = Command::new(DELPHI);
        c.arg("mcp").args(extra).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_PROJECT_DIR").stdin(Stdio::null()).current_dir(&elsewhere);
        if let Some(e) = env {
            c.env("DELPHI_PROJECT_DIR", e);
        }
        c.output().unwrap()
    };
    // Honoured first: from the unregistered checkout, the flag (or the variable) finds the workspace, so the server is not the defaults-only one.
    for o in [serve(&["--cwd", proj.to_str().unwrap()], None), serve(&[], Some(proj.to_str().unwrap()))] {
        let err = text(&o.stderr);
        assert!(!err.contains("serving with the defaults"), "{err}");
        assert!(err.contains("writes only through the daemon"), "{err}");
    }
    // A launch from an unregistered checkout with no named source: the refusal names no path.
    let err = text(&serve(&[], None).stderr);
    assert!(err.contains("serving with the defaults"), "{err}");
    assert!(!err.contains(t.path().to_str().unwrap()) && !err.contains("elsewhere-checkout"), "R8: {err}");
    // A supplied empty `--cwd` is invalid: from inside the registered project it still gives the home layer and a note naming the flag,
    // with no fall-through to the launch folder.
    let o = Command::new(DELPHI).args(["mcp", "--cwd", "", "--home"]).arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_PROJECT_DIR").stdin(Stdio::null()).current_dir(&proj).output().unwrap();
    let err = text(&o.stderr);
    assert!(err.contains("--cwd was not used (not_admitted)"), "{err}");
}

/// Spec 062 §3.3.1 (A2): an existing but unregistered `--cwd`, launched from a registered project with no `default` workspace, keeps the
/// launch workspace for the home layer (it is not the defaults-only server) and says why; a non-UTF-8 `DELPHI_PROJECT_DIR` is refused
/// the same way, and neither prints a path.
#[test]
fn mcp_an_unregistered_or_undecodable_named_source_keeps_the_launch_workspace_for_the_home_layer() {
    use std::os::unix::ffi::OsStrExt;
    let (t, home) = workspace();
    let proj = t.path().join("proj");
    let unregistered = t.path().join("unregistered-dir");
    std::fs::create_dir_all(&unregistered).unwrap();
    let base = |c: &mut Command| {
        c.arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_PROJECT_DIR").stdin(Stdio::null()).current_dir(&proj);
    };
    let mut c = Command::new(DELPHI);
    c.arg("mcp").args(["--cwd", unregistered.to_str().unwrap()]);
    base(&mut c);
    let err = text(&c.output().unwrap().stderr);
    assert!(!err.contains("serving with the defaults"), "{err}");
    assert!(err.contains("--cwd was not used (unregistered)"), "{err}");
    assert!(!err.contains("unregistered-dir") && !err.contains(t.path().to_str().unwrap()), "R8: {err}");
    let mut bad = t.path().as_os_str().as_bytes().to_vec();
    bad.extend_from_slice(b"/p\xFF");
    let mut c = Command::new(DELPHI);
    c.arg("mcp");
    base(&mut c);
    c.env("DELPHI_PROJECT_DIR", std::ffi::OsStr::from_bytes(&bad));
    let err = text(&c.output().unwrap().stderr);
    assert!(!err.contains("serving with the defaults"), "{err}");
    assert!(err.contains("DELPHI_PROJECT_DIR was not used (not_admitted)"), "{err}");
    assert!(!err.contains(t.path().to_str().unwrap()), "R8: {err}");
}

/// spec 041 AC-A1-6 (`route_shows_cards`): the dry run prints each candidate's card and the lexical, vector and example parts of its
/// score, calls no model and creates nothing.
#[test]
fn route_shows_cards_and_the_three_score_parts_and_creates_nothing() {
    let (_t, home) = workspace();
    let before = tree(&home);
    const SEAT_MARKERS: [&str; 9] = ["DELPHI_BRIDGE_SOCKET", "DELPHI_BRIDGE_TOKEN", "DELPHI_SEAT", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "COPILOT_CLI", "COPILOT_HOOK_DIR", "COPILOT_AGENT_SESSION_ID", "ANTIGRAVITY_CONVERSATION_ID"];
    let route = |seat: Option<(&str, &str)>, json: bool| {
        let mut c = Command::new(DELPHI);
        c.args(["route", "what pricing strategy should we use for the team plan", "--workspace", "w", "--home"]).arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_EMBED_MODEL").stdin(Stdio::null());
        if json {
            c.arg("--json");
        }
        // The test itself may run inside a host's seat: clear every marker, then set one where the case asks for it.
        for k in SEAT_MARKERS {
            c.env_remove(k);
        }
        if let Some((k, v)) = seat {
            c.env(k, v);
        }
        let o = c.output().unwrap();
        assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
        text(&o.stdout)
    };
    let out = route(None, false);
    assert!(out.contains("   card: "), "{out}");
    assert!(out.contains("lexical ") && out.contains("vector ") && out.contains(", example "), "{out}");
    assert!(out.contains("role cards for the orchestrator are off"), "{out}");
    assert!(route(None, true).contains("\"example\""));
    // Erratum 041-A1-E1: inside an agent seat or through a bridge, the example part is left out of the text and the JSON.
    // Every marker Delphi knows, set or set but empty.
    for k in SEAT_MARKERS {
        for v in ["x", ""] {
            let out = route(Some((k, v)), false);
            assert!(out.contains("lexical ") && !out.contains(", example "), "{k}={v:?}: {out}");
            assert!(!route(Some((k, v)), true).contains("\"example\""), "{k}={v:?}");
        }
    }
    assert_eq!(tree(&home), before, "the dry run wrote nothing");
    // `route examples` is the operator's: refused without a terminal, and inside an agent seat.
    for (seat, want) in [(false, "terminal"), (true, "agent seat")] {
        let mut c = Command::new(DELPHI);
        c.args(["route", "examples", "--workspace", "w", "--home"]).arg(&home).env_remove("DELPHI_WORKSPACE").stdin(Stdio::null());
        for k in SEAT_MARKERS {
            c.env_remove(k);
        }
        if seat {
            c.env("DELPHI_BRIDGE_TOKEN", "x");
        }
        let o = c.output().unwrap();
        assert_eq!(o.status.code(), Some(2));
        assert!(text(&o.stderr).contains(want), "{}", text(&o.stderr));
    }
    assert_eq!(tree(&home).into_iter().filter(|(p, _)| p.to_string_lossy().contains("route-examples")).count(), 0);
}

/// Run `cmd` with stdout on a pseudo-terminal, and stdin on it too when `tty_stdin`, else on an empty pipe. Returns what the
/// terminal showed, stderr and the exit code.
fn with_pty(mut cmd: Command, tty_stdin: bool) -> (String, String, Option<i32>) {
    use std::io::Read;
    use std::os::unix::io::FromRawFd;
    let (mut master, mut slave) = (0, 0);
    // SAFETY: openpty writes two descriptors this function then owns.
    assert_eq!(unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) }, 0, "openpty");
    let (mut master, slave) = unsafe { (std::fs::File::from_raw_fd(master), std::fs::File::from_raw_fd(slave)) };
    let out = slave.try_clone().unwrap();
    if tty_stdin {
        cmd.stdin(Stdio::from(slave));
    } else {
        drop(slave);
        cmd.stdin(Stdio::piped());
    }
    cmd.stdout(Stdio::from(out)).stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    drop(cmd);
    drop(child.stdin.take());
    let reader = std::thread::spawn(move || {
        let (mut all, mut buf) = (Vec::new(), [0u8; 4096]);
        while let Ok(n) = master.read(&mut buf) {
            if n == 0 {
                break;
            }
            all.extend_from_slice(&buf[..n]);
        }
        all
    });
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if start.elapsed() > std::time::Duration::from_secs(30) {
            let _ = child.kill();
            panic!("the command did not finish");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let mut err = String::new();
    child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
    let shown = reader.join().unwrap();
    (text(&shown), err, status.code())
}

/// Red-team read t_0215: `route examples` decided by the real `Ctx::here()` of the process. At a terminal with no seat marker,
/// the list works. Every seat marker Delphi knows (its own and the bridge's; Claude Code's, Copilot's and Antigravity's;
/// Delphi knows no Codex seat variable) refuses list, add and remove, also when it is set but empty. Piped stdin with terminal
/// stdout is not a terminal, and refuses too. Nothing is written by any refusal.
#[test]
fn route_examples_follows_the_real_seat_markers_and_terminal() {
    let (_t, home) = workspace();
    const MARKERS: [&str; 9] = ["DELPHI_BRIDGE_SOCKET", "DELPHI_BRIDGE_TOKEN", "DELPHI_SEAT", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "COPILOT_CLI", "COPILOT_HOOK_DIR", "COPILOT_AGENT_SESSION_ID", "ANTIGRAVITY_CONVERSATION_ID"];
    let cmd = |args: &[&str], marker: Option<(&str, &str)>| {
        let mut c = Command::new(DELPHI);
        c.args(["route", "examples"]).args(args).args(["--workspace", "w", "--home"]).arg(&home).env_remove("DELPHI_WORKSPACE");
        for k in MARKERS {
            c.env_remove(k);
        }
        if let Some((k, v)) = marker {
            c.env(k, v);
        }
        c
    };
    let forms: [&[&str]; 3] = [&[], &["add", "strategist"], &["--remove", "ex_0000000000"]];
    // Absent markers, at a terminal: the list works.
    let (shown, err, code) = with_pty(cmd(&[], None), true);
    assert_eq!(code, Some(0), "{shown}{err}");
    assert!(shown.contains("no examples yet"), "{shown}");
    for k in MARKERS {
        for v in ["1", ""] {
            for f in forms {
                let (shown, err, code) = with_pty(cmd(f, Some((k, v))), true);
                assert_eq!(code, Some(2), "{k}={v:?} {f:?}: {shown}{err}");
                assert!(err.contains("agent seat"), "{k}={v:?} {f:?}: {err}");
                assert!(!shown.contains("Examples guide"), "no prompt inside a seat: {shown}");
            }
        }
    }
    // Piped stdin, terminal stdout, no marker: not a terminal.
    for f in forms {
        let (shown, err, code) = with_pty(cmd(f, None), false);
        assert_eq!(code, Some(2), "{f:?}: {shown}{err}");
        assert!(err.contains("terminal"), "{f:?}: {err}");
    }
    assert_eq!(tree(&home).into_iter().filter(|(p, _)| p.to_string_lossy().contains("route-examples")).count(), 0, "no refusal wrote anything");
}
