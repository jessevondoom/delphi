//! Contract tests for a command that takes a while (HOST-21), one that waits for text (HOST-22), and an import that is stopped (LIB-9).
//! Every host is a local fake. `DELPHI_NEXT_TEST_SECOND_MS` shortens every interval; only a debug build reads it.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::FromRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[path = "fixtures/ask/stand_in.rs"]
mod stand_in;

const USAGE: &str = "printf 'Gemini Models\\tWeekly Limit\\t40%%\\t\\n'";

fn bin(path: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
    c.env_clear().env("HOME", "/nonexistent-delphi-home").env("PATH", format!("{}:/usr/bin:/bin", path.display())).current_dir(path);
    c
}

fn fake(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// A pseudo-terminal: our end, and the end to give a command.
fn terminal() -> (File, File) {
    unsafe extern "C" {
        fn posix_openpt(flags: i32) -> i32;
        fn grantpt(fd: i32) -> i32;
        fn unlockpt(fd: i32) -> i32;
        fn ptsname(fd: i32) -> *const std::ffi::c_char;
    }
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap();
    // SAFETY: plain system calls; `ptsname`'s buffer is copied before another call can change it.
    let (ours, name) = unsafe {
        let fd = posix_openpt(2);
        assert!(fd >= 0 && grantpt(fd) == 0 && unlockpt(fd) == 0);
        (File::from_raw_fd(fd), std::ffi::CStr::from_ptr(ptsname(fd)).to_string_lossy().into_owned())
    };
    let theirs = File::options().read(true).write(true).open(name).unwrap();
    (ours, theirs)
}

/// Read our end until it has shown `want`.
fn shown_until(ours: &mut File, want: &str) -> String {
    let (mut all, mut buf) = (String::new(), [0u8; 4096]);
    while !all.contains(want) {
        match ours.read(&mut buf) {
            Ok(n) if n > 0 => all.push_str(&String::from_utf8_lossy(&buf[..n])),
            other => panic!("the terminal ended without {want:?}: {other:?}: {all}"),
        }
    }
    all
}

fn interrupt(child: &Child) {
    assert!(Command::new("kill").args(["-INT", &child.id().to_string()]).status().unwrap().success());
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn host_21_a_sleeping_host_is_named_within_a_second_and_stdout_is_unchanged() {
    let t = tempfile::tempdir().unwrap();
    let quota = |extra: &[&str]| {
        let mut c = bin(t.path());
        c.args(["quota", "--host", "agy"]).args(extra).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        c
    };
    fake(t.path(), "agy", USAGE);
    let begun = Instant::now();
    let fast = quota(&[]).output().unwrap();
    // A loaded machine can make it slow.
    assert!(fast.status.success() && (fast.stderr.is_empty() || begun.elapsed() > Duration::from_millis(900)), "a fast command says nothing: {}", text(&fast.stderr));

    fake(t.path(), "agy", &format!("sleep 2\n{USAGE}"));
    let begun = Instant::now();
    let mut child = quota(&[]).spawn().unwrap();
    let mut err = BufReader::new(child.stderr.take().unwrap());
    let mut first = String::new();
    err.read_line(&mut first).unwrap();
    assert!(begun.elapsed() < Duration::from_millis(1800), "{:?}", begun.elapsed());
    assert_eq!(first, "asking Antigravity for its usage (up to 10 s)...\n");
    let mut last = String::new();
    err.read_to_string(&mut last).unwrap();
    assert!(last.starts_with("done in ") && last.lines().count() == 1, "captured output gets two lines: {last}");
    let slow = child.wait_with_output().unwrap();
    assert_eq!((text(&slow.stdout), slow.status.code()), (text(&fast.stdout), fast.status.code()));

    fake(t.path(), "agy", &format!("sleep 0.3\n{USAGE}"));
    let json = quota(&["--json"]).env("DELPHI_NEXT_TEST_SECOND_MS", "10").output().unwrap();
    assert!(json.status.success() && json.stderr.is_empty(), "{}", text(&json.stderr));
}

#[test]
fn host_21_a_terminal_shows_progress_then_the_limit_and_what_to_run() {
    let t = tempfile::tempdir().unwrap();
    fake(t.path(), "agy", "sleep 20");
    let (mut ours, theirs) = terminal();
    let out = bin(t.path())
        .args(["quota", "--host", "agy"])
        .env("DELPHI_NEXT_TEST_SECOND_MS", "20")
        .env("DELPHI_NEXT_QUOTA_TIMEOUT_MS", "700")
        .stdin(Stdio::null())
        .stderr(theirs.try_clone().unwrap())
        .output()
        .unwrap();
    let shown = shown_until(&mut ours, "--host antigravity`.");
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!(lines[0], "asking Antigravity for its usage (up to 35 s)...", "{shown}");
    assert!(lines[1].starts_with("asking Antigravity for its usage: still running, 1") && lines[1].ends_with(" s of up to 35 s. Ctrl-C stops it"), "{shown}");
    assert!(shown.contains("gave up after 35 s: asking Antigravity for its usage. Nothing is lost. To ask only it again: `delphi quota --host antigravity`."), "{shown}");
    assert!(text(&out.stdout).contains("antigravity: unknown (agy usage timed out)"), "{}", text(&out.stdout));
}

fn ask_fixture(host: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let library = t.path().join("library");
    let program = fake(t.path(), "reader", host);
    std::fs::create_dir_all(t.path().join("home")).unwrap();
    let work = t.path().join("work.md");
    std::fs::write(&work, "Nothing is cited here.\n").unwrap();
    std::fs::write(
        t.path().join("home/config.toml"),
        format!("library = {library:?}\nauthor_family = \"author\"\n[carriers.claude]\nprogram = {program:?}\nfamily = \"other\"\nmodel = \"m\"\ntimeout_seconds = 30\ntoken_ceiling = 20000\n"),
    )
    .unwrap();
    (t, library, work)
}

#[test]
fn host_21_read_2_an_interrupted_ask_leaves_a_cancelled_receipt_no_scratch_and_no_program() {
    let (t, library, work) = ask_fixture("sleep 25 &\necho $! > \"$PIDFILE\"\nwait");
    let pidfile = t.path().join("pid");
    let child = bin(t.path())
        .args(["ask", "--family", "other", work.to_str().unwrap(), "--home", t.path().join("home").to_str().unwrap()])
        .env("PIDFILE", &pidfile)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let begun = Instant::now();
    while std::fs::read_to_string(&pidfile).unwrap_or_default().trim().is_empty() {
        assert!(begun.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
    }
    interrupt(&child);
    let begun = Instant::now();
    let out = child.wait_with_output().unwrap();
    assert!(begun.elapsed() < Duration::from_secs(3), "{:?}", begun.elapsed());
    assert_eq!(out.status.code(), Some(130));
    assert!(text(&out.stdout).contains("verdict: error: read ended `cancelled`"), "{}", text(&out.stdout));
    let err = text(&out.stderr);
    // A new program's first run can take macOS over a second, and then the line that names the wait comes first.
    let (last, before) = err.lines().collect::<Vec<_>>().split_last().map(|(l, b)| (l.to_string(), b.join("\n"))).unwrap();
    assert!(last.starts_with("stopped after ") && last.contains("counts as one of the two reads"), "{err}");
    assert!(before.lines().all(|l| l.starts_with("another model is reading")), "{err}");
    let hash = delphi_next::library::sha256_hex(&std::fs::read(&work).unwrap());
    let filed: Vec<PathBuf> = std::fs::read_dir(library.join("projects/unfiled/reads").join(hash)).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(filed.len(), 1, "{filed:?}");
    let receipt: serde_json::Value = serde_json::from_slice(&std::fs::read(&filed[0]).unwrap()).unwrap();
    assert_eq!(receipt["ended"], "cancelled");
    assert_eq!(std::fs::read_dir(library.join(".cache")).unwrap().count(), 0, "no scratch folder is left");
    let reader = std::fs::read_to_string(&pidfile).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert!(!Command::new("kill").args(["-0", reader.trim()]).stderr(Stdio::null()).status().unwrap().success(), "what the host started has ended too");
}

#[test]
fn host_21_hooks_and_the_mcp_server_say_nothing() {
    let (t, _, work) = ask_fixture("sleep 0.4\n. \"$(dirname \"$0\")/says\"");
    std::fs::write(t.path().join("says"), stand_in::prints(t.path(), "claude", Some("m"), "fine", None)).unwrap();
    let quiet = |args: &[&str], input: String| {
        let mut child = bin(t.path())
            .args(args)
            .env("DELPHI_NEXT_HOME", t.path().join("home"))
            .env("DELPHI_NEXT_TEST_SECOND_MS", "10")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        stdin.write_all(input.as_bytes()).unwrap();
        if args == ["mcp"] {
            let mut answer = String::new();
            BufReader::new(child.stdout.take().unwrap()).read_line(&mut answer).unwrap();
            assert!(answer.contains("one cross-family read completed"), "{answer}");
        }
        drop(stdin);
        text(&child.wait_with_output().unwrap().stderr)
    };
    let call = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "ask", "arguments": {"family": "other", "work": work}}});
    assert_eq!(quiet(&["mcp"], format!("{call}\n")), "");
    let event = serde_json::json!({"hook_event_name": "SessionStart", "cwd": t.path(), "session_id": "s"});
    let err = quiet(&["status", "--hook", "session-start", "--host", "claude-code"], event.to_string());
    assert!(err.lines().all(|l| l.starts_with("verdict: ") || l.starts_with("next: ")), "{err}");
}

#[test]
fn host_21_a_wait_for_another_session_is_named_and_can_be_stopped() {
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(t.path().join("library/.local")).unwrap();
    let lock = File::create(t.path().join("library/.local/decisions.lock")).unwrap();
    assert!(delphi_next::wait::lock(&lock, "", Duration::ZERO));
    let mut child = bin(t.path())
        .args(["decision", "save", "use the blue one", "--everywhere", "--library", "library"])
        .env("DELPHI_NEXT_TEST_SECOND_MS", "50")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut err = BufReader::new(child.stderr.take().unwrap());
    let mut line = String::new();
    err.read_line(&mut line).unwrap();
    assert!(line.starts_with("waiting for another session to finish saving a decision (up to "), "{line}");
    interrupt(&child);
    line.clear();
    err.read_line(&mut line).unwrap();
    assert!(line.starts_with("stopped after ") && line.ends_with("Nothing was changed; run the same command again.\n"), "{line}");
    assert_eq!(child.wait().unwrap().code(), Some(130));
}

#[test]
fn host_22_typed_text_is_asked_for_and_a_silent_pipe_is_given_up() {
    let t = tempfile::tempdir().unwrap();
    let save = || {
        let mut c = bin(t.path());
        c.args(["decision", "save", "-", "--everywhere", "--library", "library"]).stdout(Stdio::piped());
        c
    };
    let (mut ours, theirs) = terminal();
    let child = save().stdin(theirs.try_clone().unwrap()).stderr(theirs.try_clone().unwrap()).spawn().unwrap();
    shown_until(&mut ours, "Waiting for your text. Type it, then press Ctrl-D.");
    ours.write_all(b"use the green one\n\x04").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success() && text(&out.stdout).contains("use the green one"), "{}", text(&out.stdout));

    let mut child = save().env("DELPHI_NEXT_TEST_SECOND_MS", "10").stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let held = child.stdin.take();
    let begun = Instant::now();
    let out = child.wait_with_output().unwrap();
    assert!(begun.elapsed() < Duration::from_secs(5));
    drop(held);
    let err = text(&out.stderr);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(err, "waiting for text on standard input (up to 1 min)...\ngave up after 1 min: waiting for text on standard input. Nothing was saved. Send the text through the pipe, or give it as an argument.\n");
    assert!(text(&out.stdout).contains("nothing arrived for 60 s"), "{}", text(&out.stdout));
}

#[test]
fn host_22_a_hook_or_the_server_typed_by_hand_says_a_host_starts_it() {
    let t = tempfile::tempdir().unwrap();
    for args in [&["mcp"][..], &["status", "--hook", "session-start", "--host", "claude-code"], &["message", "hook", "prompt", "--host", "claude-code"]] {
        let (_ours, theirs) = terminal();
        let out = bin(t.path()).args(args).stdin(theirs).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(text(&out.stdout).contains("a host starts this"), "{args:?}: {}", text(&out.stdout));
    }
}

fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_dir() {
                dirs.push(e.path());
            } else {
                out.insert(e.path().strip_prefix(root).unwrap().to_path_buf(), std::fs::read(e.path()).unwrap());
            }
        }
    }
    out
}

#[test]
fn lib_9_a_killed_import_run_again_equals_a_clean_one() {
    let t = tempfile::tempdir().unwrap();
    let memory = t.path().join("old/memory");
    std::fs::create_dir_all(&memory).unwrap();
    let body = "A line of an old note that is long enough to be cut in two.\n".repeat(400);
    for n in 0..1500 {
        std::fs::write(memory.join(format!("note-{n}.md")), format!("# Note {n}\n\n{body}")).unwrap();
    }
    let import = |lib: &str| {
        let mut c = bin(t.path());
        c.args(["import", "old", "--library"]).arg(t.path().join(lib)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        c
    };
    assert!(import("clean").status().unwrap().success());
    let clean = tree(&t.path().join("clean"));

    let written = t.path().join("killed/projects/unfiled/research");
    let mut child = import("killed").spawn().unwrap();
    let begun = Instant::now();
    while std::fs::read_dir(&written).map_or(0, |d| d.count()) < 20 {
        assert!(begun.elapsed() < Duration::from_secs(20) && child.try_wait().unwrap().is_none());
    }
    child.kill().unwrap();
    child.wait().unwrap();
    let cut = tree(&t.path().join("killed"));
    assert!(cut.len() < clean.len(), "it was killed part way");
    for (path, bytes) in cut.iter().filter(|(p, _)| p.starts_with("projects")) {
        assert_eq!(Some(bytes), clean.get(path), "{} is whole", path.display());
    }
    // What a kill in the middle of a write leaves.
    std::fs::write(t.path().join("killed/.local/.import-1.tmp"), "half").unwrap();
    assert!(import("killed").status().unwrap().success());
    assert_eq!(tree(&t.path().join("killed")).into_keys().collect::<Vec<_>>(), clean.keys().cloned().collect::<Vec<_>>());
    assert!(tree(&t.path().join("killed")) == clean);
}

#[test]
fn host_21_a_stopped_question_to_a_host_does_not_claim_to_have_finished() {
    let t = tempfile::tempdir().unwrap();
    fake(t.path(), "agy", "exec sleep 20");
    let mut child = bin(t.path()).args(["quota", "--host", "agy", "--home"]).arg(t.path().join("home")).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut first = [0u8; 1];
    child.stderr.as_mut().unwrap().read_exact(&mut first).unwrap();
    interrupt(&child);
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(130));
    assert!(text(&out.stderr).contains("stopped after") && !text(&out.stderr).contains("had finished"), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("stopped before it answered"), "{}", text(&out.stdout));
}

#[test]
fn lib_9_import_makes_a_new_library_named_from_the_current_folder() {
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(t.path().join("old/knowledge")).unwrap();
    let out = bin(t.path()).current_dir(t.path()).args(["import", "old", "--library", "new", "--home", "home"]).output().unwrap();
    assert!(!text(&out.stdout).contains("cannot resolve") && !text(&out.stderr).contains("cannot resolve"), "{}{}", text(&out.stdout), text(&out.stderr));
}

#[test]
fn host_21_a_program_that_never_reads_its_input_ends_at_its_limit_and_one_that_does_gets_it_whole() {
    use delphi_next::wait::{run, Bounds, End};
    // More than a pipe holds: a write that waits for the reader would never come back.
    let big = vec![b'x'; 1 << 20];
    let begun = Instant::now();
    let ran = run(Command::new("/bin/sleep").arg("30"), &Bounds { input: &big, limit: Duration::from_secs(2), max_bytes: 1 << 20, stop: None, into: None }).unwrap();
    assert_eq!(ran.end, End::Limit);
    assert!(begun.elapsed() < Duration::from_secs(10), "{:?}", begun.elapsed());
    // One that reads it gets every byte, and its end comes with its answer.
    let ran = run(Command::new("/usr/bin/wc").arg("-c"), &Bounds { input: &big, limit: Duration::from_secs(20), max_bytes: 1 << 20, stop: None, into: None }).unwrap();
    assert!(matches!(ran.end, End::Exited(s) if s.success()) && String::from_utf8_lossy(&ran.stdout).trim() == "1048576", "{ran:?}");
}
