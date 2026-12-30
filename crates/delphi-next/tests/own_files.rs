//! Contract tests for what `confirmed` needs (LIB-27) and for the files made with Delphi (LIB-29), through the command and the hooks'
//! real inputs. Every library and every project is temporary.

use delphi_next::library::sha256_hex;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const OWN_NOTES: &str = "rests only on our own notes";
const LINES_SHOW: &str = "They show what the code does or the rule says, not that a remark in them about the world is right.";
const NOT_KNOWN: &str = "Not known to be made with Delphi; if a session wrote it, run `library made`.";
const WORDS_SHOW: &str = "They show what was decided or answered, not that it is right.";
const NO_SOURCE: &str = "This file names no source, so nothing can rest on it alone. Name what it rests on with `--from`.";

struct World {
    _temp: tempfile::TempDir,
    root: PathBuf,
    id: String,
    /// Whether the command finds a `git` to run.
    git: bool,
}

fn text_of(name: &str) -> String {
    format!("In the estuary the {name} turned later than on the open coast, as the engineers at the harbour wall wrote down each week.\n\nThe {name} was read twice a day, by two people who did not speak to each other about it.\n")
}

/// Every file under `dir` with its bytes.
fn all_in(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all: Vec<_> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| (e.path().to_path_buf(), std::fs::read(e.path()).unwrap())).collect();
    all.sort();
    all
}

impl World {
    fn new() -> World {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        for dir in ["library", "project", "outside"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let mut w = World { root, _temp: temp, id: String::new(), git: true };
        let out = w.ok(&["project", "start", "--name", "Harbour", "--json"]);
        w.id = serde_json::from_str::<Value>(&out).unwrap()["id"].as_str().unwrap().into();
        w
    }

    /// The same, in a git repository with one commit.
    fn in_git() -> World {
        let w = World::new();
        w.git(&["init", "-q"]);
        w.put("src/tide.rs", "const LAG: u32 = 62;\n// The coast is flat.\n");
        w.git(&["add", "-A"]);
        w.git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "The lag is 62"]);
        w
    }

    fn git(&self, args: &[&str]) -> String {
        let o = Command::new("git").args(args).current_dir(self.root.join("project")).env("HOME", &self.root).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).trim().into()
    }

    fn run_with(&self, args: &[&str], input: &str) -> (String, i32) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
        for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "COPILOT_CLI", "COPILOT_AGENT_SESSION_ID", "ANTIGRAVITY_CONVERSATION_ID", "DELPHI_NEXT_HOME", "XDG_CONFIG_HOME"] {
            c.env_remove(k);
        }
        if !self.git {
            c.env("PATH", self.root.join("outside"));
        }
        let mut child = c.args(args).arg("--library").arg(self.root.join("library")).current_dir(self.root.join("project")).env("HOME", "/nonexistent-delphi-home").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr), out.status.code().unwrap_or(-1))
    }

    /// The same from a folder below the project's.
    fn ok_in(&self, sub: &str, args: &[&str]) -> String {
        let dir = self.root.join("project").join(sub);
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
        for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "COPILOT_CLI", "COPILOT_AGENT_SESSION_ID", "ANTIGRAVITY_CONVERSATION_ID", "DELPHI_NEXT_HOME", "XDG_CONFIG_HOME"] {
            c.env_remove(k);
        }
        let o = c.args(args).arg("--library").arg(self.root.join("library")).current_dir(dir).env("HOME", "/nonexistent-delphi-home").output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "{args:?}: {out}");
        out
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        self.run_with(args, "")
    }

    fn ok(&self, args: &[&str]) -> String {
        let (out, code) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {out}");
        out
    }

    /// A file of the project.
    fn put(&self, rel: &str, text: impl AsRef<[u8]>) -> PathBuf {
        let path = self.root.join("project").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    /// A record in the project's section, as a session wrote it by hand.
    fn record(&self, rel: &str, text: &str) -> String {
        let rel = format!("projects/{}/{rel}", self.id);
        let path = self.root.join("library").join(&rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        rel
    }

    fn finding(&self, name: &str, status: &str, evidence: &[&str]) -> String {
        let evidence: String = evidence.iter().map(|e| format!("  - \"{e}\"\n")).collect();
        self.record(&format!("findings/{name}.md"), &format!("---\ntitle: \"{name}\"\nproject: \"{}\"\nstatus: {status}\ndate: 2026-12-01\nquestion: \"What does {name} say?\"\nconclusion: \"The {name} turns later\"\nevidence:\n{evidence}---\n# {name}\n", self.id))
    }

    /// Save a text as the page at `address`; its id with `s-`.
    fn capture(&self, address: &str, text: &str) -> String {
        let file = self.root.join("outside/page.txt");
        std::fs::write(&file, text).unwrap();
        self.ok(&["capture", file.to_str().unwrap(), "--address", address]).split_once("source: ").unwrap().1.lines().next().unwrap().to_string()
    }

    fn source(&self, name: &str) -> String {
        self.capture(&format!("https://harbour.example/{name}"), &text_of(name))
    }

    /// Read a source or a file to its last word.
    fn read(&self, what: &str) -> String {
        let mut out = self.ok(&["library", "read", what]);
        while let Some((_, word)) = out.split_once("Its word: ") {
            let word = word.lines().next().unwrap().to_string();
            out = self.ok(&["library", "read", what, "--next", &word]);
        }
        assert!(out.contains("how far read: in full"), "{out}");
        out
    }

    fn read_source(&self, name: &str) -> String {
        let id = self.source(name);
        self.read(&id);
        id
    }

    /// Save a finding that is to be confirmed: the output, and the path of its file.
    fn save(&self, evidence: &[&str]) -> (String, PathBuf) {
        let mut args = vec!["finding", "save", "--question", "When does it turn?", "--conclusion", "It turns later in the estuary", "--status", "confirmed"];
        evidence.iter().for_each(|e| args.extend(["--evidence", e]));
        let out = self.ok(&args);
        let path = out.lines().find(|l| l.ends_with(".md") && l.starts_with('/')).unwrap_or_else(|| panic!("{out}")).into();
        (out, path)
    }

    fn likely(&self, evidence: &[&str]) -> String {
        let (out, path) = self.save(evidence);
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains("\nstatus: likely\n") && out.contains("(likely, project Harbour)") && out.contains("Saved as likely, not as confirmed"), "{evidence:?}: {out}\n{text}");
        out
    }

    fn confirmed(&self, evidence: &[&str]) -> String {
        let (out, path) = self.save(evidence);
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains("\nstatus: confirmed\n") && !out.contains("Saved as likely"), "{evidence:?}: {out}\n{text}");
        out
    }

    /// Save a finding to be confirmed on a foundation that is read in full and on `corroborates` besides: the output and its record.
    fn backed(&self, corroborates: &str) -> (String, String) {
        let tide = self.read_source("tide");
        self.saved(&["--evidence", &tide, "--corroborates", corroborates])
    }

    fn saved(&self, options: &[&str]) -> (String, String) {
        let out = self.ok(&[&["finding", "save", "--question", "When does it turn?", "--conclusion", "It turns later in the estuary", "--status", "confirmed"], options].concat());
        let record = std::fs::read_to_string(self.saved_at(&out)).unwrap();
        (out, record)
    }

    /// Read only the first part of a text of more than one; how many lines that had.
    fn read_first(&self, what: &str) -> usize {
        let out = self.ok(&["library", "read", what]);
        let word = out.split_once("Its word: ").unwrap().1.lines().next().unwrap().to_string();
        self.ok(&["library", "read", what, "--next", &word]);
        out.split_once("lines 1-").unwrap().1.split_once(' ').unwrap().0.parse().unwrap()
    }

    fn library(&self, rel: &str) -> PathBuf {
        self.root.join("library").join(rel)
    }

    fn hook(&self, host: &str, input: &Value) {
        let (out, code) = self.run_with(&["capture", "--hook", "post-tool", "--host", host], &input.to_string());
        assert!(code == 0 && !out.contains("additionalContext"), "it says nothing: {out}");
    }

    /// Claude Code's input after `Read` (`probes/claude-code/records/q7.md`).
    fn saw_read(&self, session: &str, file: &Path, back: &str) {
        self.hook("claude-code", &json!({"session_id": session, "cwd": self.root.join("project"), "model": "claude-x", "hook_event_name": "PostToolUse", "tool_name": "Read", "tool_input": {"file_path": file}, "tool_response": {"type": "text", "file": {"filePath": file, "content": back, "numLines": 3, "startLine": 1, "totalLines": 3}}}));
    }

    /// The file is written, and then Claude Code's hook runs after `Write` (the same record).
    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let new = !self.root.join("project").join(rel).exists();
        let file = self.put(rel, text);
        self.hook("claude-code", &json!({"session_id": "w", "cwd": self.root.join("project"), "hook_event_name": "PostToolUse", "tool_name": "Write", "tool_input": {"file_path": file, "content": text}, "tool_response": {"type": if new { "create" } else { "update" }, "filePath": file, "content": text, "originalFile": null}}));
        file
    }

    fn list(&self) -> String {
        std::fs::read_to_string(self.library(&format!("projects/{}/made.md", self.id))).unwrap_or_default()
    }
}

// ---- LIB-27 ----

#[test]
fn lib_27_1_2_one_unread_source_makes_it_likely_and_both_read_confirm_it() {
    let w = World::new();
    let (tide, gauge) = (w.read_source("tide"), w.source("gauge"));
    // A reader's answer on file is shown all the same (CHK-23).
    let page = w.record("pages/quay.md", "# Quay\n\nIt turns later in the estuary.\n");
    let page = w.library(&page);
    let seen = w.run(&["check", page.to_str().unwrap()]).0;
    let print = seen.split_once("Fingerprint: ").unwrap().1[..16].to_string();
    w.put("reply.txt", format!("Read: {print}\n1. holds\nReady to send: yes\n"));
    w.put("claims.txt", "1. It turns later in the estuary\n");
    let filed = w.run(&["check", "reply", "reply.txt", "--of", page.to_str().unwrap(), "--claims", "claims.txt"]).0;
    assert!(filed.contains("Filed: "), "{filed}");

    let out = w.likely(&[&tide, &gauge]);
    assert!(out.contains(&format!("- {gauge} was not read far enough: unread; read it with `delphi library read {gauge}`\n")) && !out.contains(&format!("- {tide}")), "{out}");
    assert!(out.contains("A reader answered this conclusion on "), "{out}");
    w.read(&gauge);
    let before = all_in(&w.library(&format!("projects/{}/findings", w.id)));
    let out = w.confirmed(&[&tide, &gauge]);
    assert!(out.contains("A reader answered this conclusion on "), "{out}");
    // A new finding, and the earlier one stays as it was.
    let after = all_in(&w.library(&format!("projects/{}/findings", w.id)));
    assert!(before.len() == 1 && after.len() == 2 && after.contains(&before[0]));
}

#[test]
fn lib_27_3_a_source_read_in_part_or_not_known_gives_likely() {
    let w = World::new();
    let long: String = (1..=480).map(|i| format!("In week {i} the tide in the estuary turned {} minutes later than on the open coast, as the engineers recorded.\n", 50 + i)).collect();
    let part = w.capture("https://harbour.example/long", &long);
    let word = w.ok(&["library", "read", &part]).split_once("Its word: ").unwrap().1.lines().next().unwrap().to_string();
    w.ok(&["library", "read", &part, "--next", &word]);
    assert!(w.likely(&[&part]).contains(&format!("{part} was not read far enough: in part, lines 1-")));
    // A record from before what was read was kept.
    let old = w.source("gauge");
    let record = w.library(&format!("projects/{}/sources/{}.md", w.id, &old[2..]));
    std::fs::write(&record, std::fs::read_to_string(&record).unwrap().replace("read: none\n", "")).unwrap();
    assert!(w.likely(&[&old]).contains(&format!("{old} was not read far enough: not known; read it")));
    // No text of it is here.
    let gone = w.source("wall");
    std::fs::remove_file(w.library(&format!(".captures/{}.txt", sha256_hex(text_of("wall").as_bytes())))).unwrap();
    assert!(w.likely(&[&gone]).contains("no text is held here; save it with `delphi capture <file> --address 'https://harbour.example/wall'`"));
}

#[test]
fn lib_27_4_code_a_rule_a_test_run_and_a_commit_need_no_reading() {
    let w = World::in_git();
    let core = w.put("spec/CORE.md", "# Spec\n\nWords before.\n\n**TIDE-1 (v0) The lag.** It is 62 minutes.\n\n- also in spring\n\n## After\n\nWords after.\n");
    let commit = w.git(&["rev-parse", "HEAD"]);
    w.put("spec/change.toml", "test = [\"echo\", \"all is well\"]\n");
    let tested = w.ok(&["test"]);
    let output = tested.lines().find_map(|l| l.strip_prefix("Output: ")).unwrap().to_string();
    let short = format!("commit {}", &commit[..10]);
    for (evidence, lines) in [("src/tide.rs#L1", true), ("spec/CORE.md#L5-L7", true), (output.as_str(), false), (short.as_str(), false)] {
        let out = w.confirmed(&[evidence]);
        assert_eq!(out.matches(LINES_SHOW).count(), usize::from(lines), "{evidence}: {out}");
        assert!(!out.contains(NOT_KNOWN), "{evidence}: {out}");
    }
    let out = w.confirmed(&["src/tide.rs#L1", "spec/CORE.md#L5", &format!("{output}#L1")]);
    assert!(!out.contains(LINES_SHOW), "not on lines alone: {out}");
    assert!(!w.library(&format!("projects/{}/sources", w.id)).exists() && !w.library(".local/reading").exists(), "nothing captured, nothing read");
    // Words of that file outside a rule are a document like any other, and so is a rule kept elsewhere.
    assert!(w.likely(&["spec/CORE.md#L3"]).contains("spec/CORE.md was not read far enough: unread"));
    std::fs::copy(core, w.root.join("project/rules.md")).unwrap();
    assert!(w.likely(&["rules.md#L5"]).contains("was not read far enough"));
    // Code named whole, and a commit that is not there, are refused.
    for (evidence, why) in [("src/tide.rs", "is code: name the lines"), ("commit 0123456789", "does not resolve")] {
        let (out, code) = w.run(&["finding", "save", "--question", "q", "--conclusion", "c is so", "--status", "confirmed", "--evidence", evidence]);
        assert!(code != 0 && out.contains(why), "{evidence}: {out}");
    }
}

#[test]
fn lib_27_5_a_claim_counts_through_the_source_behind_it() {
    let w = World::new();
    let gauge = w.source("gauge");
    let claim = w.record("claims/lag.md", &format!("---\nstatement: \"The gauge turned later.\"\nsources: [{}]\n---\n", &gauge[2..]));
    let finding = w.finding("gauge", "likely", &[&format!("[{gauge}]")]);
    for own in [&claim, &finding] {
        assert!(w.likely(&[&format!("{own}#L1-L3")]).contains(&format!("{gauge} was not read far enough: unread")), "{own}");
    }
    w.read(&gauge);
    for own in [&claim, &finding] {
        w.confirmed(&[&format!("{own}#L1-L3")]);
    }
}

#[test]
fn lib_27_6_7_an_older_finding_stays_as_it_is_and_is_noted_when_a_source_lacks_a_read_or_changed() {
    let w = World::new();
    let gauge = w.source("gauge");
    let old = w.finding("gauge", "confirmed", &[&format!("[{gauge}]")]);
    let path = w.library(&old);
    let bytes = std::fs::read(&path).unwrap();
    let note = format!("saved as confirmed; a lead now: {gauge}: unread");
    let look = || (w.run(&["check", path.to_str().unwrap()]), w.ok(&["library", "search", "gauge turns later"]));
    let ((unread, code), found) = look();
    assert!(unread.contains(&format!("note: {note}\n")) && found.contains(&format!("saved as confirmed; a lead now: its source was not read far enough: {gauge}\n")), "{unread}\n{found}");
    w.read(&gauge);
    let ((read, same), found) = look();
    assert!(!read.contains("a lead") && !found.contains("a lead") && code == same, "{read}\n{found}");
    // (7) The page is saved again with other words.
    w.capture("https://harbour.example/gauge", &(text_of("gauge") + "One more line about the gauge at the harbour wall.\n"));
    let ((changed, after), found) = look();
    assert!(changed.contains("a lead now") && changed.contains("the text has changed since it was read in full on ") && after == code && found.contains("saved as confirmed; a lead now"), "{changed}\n{found}");
    // The same for a file of the project.
    let file = w.put("notes.md", text_of("notes"));
    w.read("notes.md");
    let (_, saved) = w.save(&["notes.md"]);
    let look = || w.run(&["check", saved.to_str().unwrap()]);
    let (fine, code) = look();
    assert!(!fine.contains("a lead"), "{fine}");
    std::fs::write(file, text_of("notes") + "A line more.\n").unwrap();
    let (changed, after) = look();
    assert!(changed.contains("notes.md: its text has changed since it was read in full on ") && after == code, "{changed}");
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn lib_27_8_our_own_notes_and_circles_of_them_are_no_ground() {
    let w = World::in_git();
    let (a, b) = (format!("projects/{}/findings/a.md", w.id), format!("projects/{}/findings/b.md", w.id));
    w.finding("a", "confirmed", &[&format!("[source: {b}#L1-L5]")]);
    w.finding("b", "confirmed", &[&format!("[source: {a}#L1-L5]")]);
    for one in [&a, &b] {
        let (out, _) = w.run(&["check", w.library(one).to_str().unwrap()]);
        assert!(out.contains("saved as confirmed; a lead now") && out.contains(OWN_NOTES), "{out}");
    }
    let tide = w.read_source("tide");
    let out = w.likely(&[&tide, &format!("{a}#L1-L5")]);
    assert!(out.contains(&format!("- [source: {a}#L1-L5] {OWN_NOTES}\n")) && !out.contains(&format!("- {tide}")), "a single one is enough: {out}");
    // A claim that cites a test's output, and also a finding that cites the claim.
    w.put("spec/change.toml", "test = [\"echo\", \"all is well\"]\n");
    let output = w.ok(&["test"]).lines().find_map(|l| l.strip_prefix("Output: ")).unwrap().to_string();
    let c = format!("projects/{}/findings/c.md", w.id);
    let claim = w.record("claims/runs.md", &format!("---\nstatement: \"The tests ran.\"\n---\nThey passed [source: {output}#L1].\nIt was found too [source: {c}#L1-L5].\n"));
    w.finding("c", "likely", &[&format!("[source: {claim}#L1-L3]")]);
    assert!(w.likely(&[&format!("{claim}#L1-L3")]).contains(OWN_NOTES));
    w.record("claims/runs.md", &format!("---\nstatement: \"The tests ran.\"\n---\nThey passed [source: {output}#L1].\n"));
    w.confirmed(&[&format!("{claim}#L1-L3")]);
    // A list of decisions says what was decided, and is no ground of a fact.
    w.ok(&["decision", "save", "The tide turns at noon"]);
    assert!(w.likely(&[&format!("projects/{}/decisions.md#L1", w.id)]).contains(OWN_NOTES));
}

#[test]
fn lib_27_9_a_summary_page_counts_with_the_full_text_of_the_same_paper() {
    let paper = |address: &str, extra: &str, read: bool| {
        let (address, extra) = (address.to_string(), extra.to_string());
        move |w: &World, name: &str| {
            let text = text_of(name);
            let sha = sha256_hex(text.as_bytes());
            std::fs::create_dir_all(w.library(".captures")).unwrap();
            std::fs::write(w.library(&format!(".captures/{sha}.txt")), &text).unwrap();
            let read = if read { format!("read_full: \"2026-12-02T10:00:00Z; text {}\"", &sha[..16]) } else { "read: none".into() };
            w.record(&format!("sources/{name}.md"), &format!("---\ntitle: \"{name}\"\naddress: \"{address}\"\ncaptured: 2026-12-01T10:00:00Z\nsha256: {sha}\nreader: text\nciteable: yes\n{extra}{read}\n---\n"));
        }
    };
    for (page, full, counts, says) in [
        (paper("https://arxiv.org/abs/3101.00007v2", "paper: arXiv:3101.00007v2\n", false), paper("https://arxiv.org/pdf/3101.00007v2", "paper: arXiv:3101.00007v2\n", true), true, "s-full, saved 2026-12-01"),
        (paper("https://arxiv.org/abs/3101.00007v1", "paper: arXiv:3101.00007v1\n", false), paper("https://arxiv.org/pdf/3101.00007v2", "paper: arXiv:3101.00007v2\n", true), false, "version 2, and this page is about version 1"),
        (paper("https://arxiv.org/abs/3101.00007", "paper: arXiv:3101.00007\n", false), paper("https://arxiv.org/pdf/3101.00007v2", "paper: arXiv:3101.00007v2\n", true), false, "is not known"),
        (paper("https://arxiv.org/abs/3101.00007", "paper: arXiv:3101.00007\n", false), paper("https://arxiv.org/pdf/3101.00007", "paper: arXiv:3101.00007\n", true), false, "that text can be cited itself"),
        (paper("https://harbour.example/tide.7", "paper: doi:10.1000/tide.7\nsummary_only: yes\n", false), paper("https://harbour.example/tide.7.pdf", "paper: doi:10.1000/tide.7\n", true), true, "the full text of the same paper counts for it: s-full, saved 2026-12-01"),
        (paper("https://harbour.example/tide.7", "paper: doi:10.1000/tide.7\nsummary_only: yes\n", false), paper("https://harbour.example/tide.7.pdf", "paper: doi:10.1000/tide.7\n", false), false, "it is only a summary page"),
        (paper("https://harbour.example/tide.7", "paper: doi:10.1000/tide.7\nsummary_only: yes\n", true), paper("https://harbour.example/gauge.pdf", "paper: doi:10.1000/gauge.1\n", true), false, "it is only a summary page"),
    ] {
        let w = World::new();
        page(&w, "page");
        full(&w, "full");
        let out = if counts { w.confirmed(&["s-page"]) } else { w.likely(&["s-page"]) };
        assert!(out.contains(says), "{says}: {out}");
        w.run(&["check", "x"]);
    }
}

/// A deck of one slide.
fn deck(lag: &str) -> Vec<u8> {
    let mut z = delphi_docs::ZipWriter::new();
    z.add("ppt/presentation.xml", b"<p:presentation><p:sldIdLst><p:sldId id=\"256\" r:id=\"rId1\"/></p:sldIdLst></p:presentation>").unwrap();
    z.add("ppt/_rels/presentation.xml.rels", b"<Relationships><Relationship Id=\"rId1\" Target=\"slides/slide1.xml\"/></Relationships>").unwrap();
    z.add("ppt/slides/slide1.xml", format!("<p:sld><a:p><a:r><a:t>The tide turns {lag} minutes later in the estuary</a:t></a:r></a:p></p:sld>").as_bytes()).unwrap();
    z.finish()
}

/// A one-page PDF with `lines` set in Helvetica.
fn pdf(lines: &[&str]) -> Vec<u8> {
    let content: String = std::iter::once("BT /F1 12 Tf 72 700 Td".to_string()).chain(lines.iter().map(|l| format!("({l}) Tj 0 -14 Td"))).chain(["ET".to_string()]).collect::<Vec<_>>().join(" ");
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
    ];
    let (mut out, mut at) = (b"%PDF-1.7\n".to_vec(), Vec::new());
    for (i, body) in objs.iter().enumerate() {
        at.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    at.iter().for_each(|o| out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes()));
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

#[test]
fn lib_27_10_a_document_of_the_project_is_cited_by_its_path_and_counts_once_read() {
    let w = World::new();
    w.put("report.pdf", pdf(&["The tide in the estuary turns later than on the open coast.", "Engineers at the harbour wall found a lag of about 62 minutes."]));
    w.put("two words.txt", text_of("gauge"));
    w.put("page.html", format!("<html><head><title>Wall</title></head><body><p>{}</p></body></html>", text_of("wall")));
    for file in ["report.pdf", "two words.txt", "page.html"] {
        let out = w.likely(&[file]);
        assert!(out.contains(&format!("- {file} was not read far enough: unread; read it with `delphi library read '{file}'`\n")), "{out}");
        assert!(out.contains(&format!("{file}: {NOT_KNOWN}\n")), "{out}");
        w.read(file);
        w.confirmed(&[file]);
        w.confirmed(&[&format!("[source: {file}]")]);
    }
    // Its words are held to its text, whatever its bytes are.
    let (out, code) = w.run(&["finding", "save", "--question", "q", "--conclusion", "The lag is 97 minutes", "--status", "confirmed", "--evidence", "report.pdf"]);
    assert!(code != 0 && out.contains("97"), "{out}");
    w.ok(&["finding", "save", "--question", "q", "--conclusion", "The lag is about 62 minutes", "--status", "confirmed", "--evidence", "report.pdf"]);
    // A finding that is refused leaves no source behind, and a file on the secret list never becomes one by itself (SHARE-7).
    let sources = |w: &World| all_in(&w.library(&format!("projects/{}/sources", w.id))).len();
    let before = sources(&w);
    w.put("wrong.md", text_of("wrong"));
    let (_, code) = w.run(&["finding", "save", "--question", "q", "--conclusion", "The lag is 97 minutes", "--status", "confirmed", "--evidence", "wrong.md"]);
    assert!(code != 0 && sources(&w) == before);
    w.put("id_rsa.md", text_of("key"));
    assert!(w.likely(&["id_rsa.md"]).contains("it is not saved here") && sources(&w) == before);
    // Code needs no full read, and says so.
    w.put("src/tide.rs", "const LAG: u32 = 62;\n");
    let (out, code) = w.run(&["library", "read", "src/tide.rs"]);
    assert!(code == 2 && out.contains("needs no full read"), "{out}");
}

#[test]
fn lib_27_11_what_the_hosts_hook_saw_read_counts_for_the_text_it_was() {
    for host in ["claude-code", "copilot"] {
        let w = World::new();
        let see = |session: &str, file: &Path, back: &str| match host {
            "copilot" => w.hook("copilot", &json!({"sessionId": session, "cwd": w.root.join("project"), "toolName": "view", "toolArgs": {"path": file}, "toolResult": {"resultType": "success", "textResultForLlm": back}})),
            _ => w.saw_read(session, file, back),
        };
        let text = text_of("tide");
        let file = w.put("tide.txt", &text);
        see("s", &file, &text);
        assert!(!w.library(&format!("projects/{}/sources", w.id)).exists(), "a read alone makes no source");
        let out = w.confirmed(&["tide.txt#L1"]);
        assert!(out.contains(NOT_KNOWN), "{out}");
        // One word changed since.
        std::fs::write(&file, text.replace("two people", "ten people")).unwrap();
        assert!(w.likely(&["tide.txt#L1"]).contains("tide.txt was not read far enough"));
        // The change came after the host's read and before its hook ran.
        let gauge = w.put("gauge.txt", text_of("gauge").replace("two people", "ten people"));
        see("s", &gauge, &text_of("gauge"));
        assert!(w.likely(&["gauge.txt#L1"]).contains("gauge.txt was not read far enough: in part, lines 1-2 of 3"));
        // Two sessions with a half each are not one that had the whole.
        let wall = w.put("wall.txt", text_of("wall"));
        see("a", &wall, text_of("wall").lines().next().unwrap());
        see("b", &wall, text_of("wall").lines().last().unwrap());
        w.likely(&["wall.txt#L1"]);
        see("a", &wall, text_of("wall").lines().last().unwrap());
        w.confirmed(&["wall.txt#L1"]);
        // A file with the text of a saved source is that source.
        let id = w.read_source("coast");
        w.put("coast.txt", text_of("coast"));
        let out = w.confirmed(&["coast.txt#L1"]);
        assert!(!out.contains(NOT_KNOWN) && w.library(&format!("projects/{}/sources/{}.md", w.id, &id[2..])).exists(), "{out}");
    }
}

#[test]
fn lib_27_12_a_memo_made_with_delphi_counts_through_its_markers() {
    let w = World::new();
    let (tide, gauge, wall) = (w.read_source("tide"), w.source("gauge"), w.source("wall"));
    w.put("memo.md", format!("# Memo\n\nThe tide turned later [{tide}].\n\nSo did the gauge [{gauge}].\n\nAn example is `[s-nothing]`, see https://harbour.example/x.\n"));
    w.ok(&["library", "made", "memo.md", "--as", "research"]);
    assert!(w.likely(&["memo.md#L3"]).contains(&format!("{gauge} was not read far enough: unread")));
    w.read(&gauge);
    let out = w.confirmed(&["memo.md#L3"]);
    assert!(!out.contains(NOT_KNOWN), "{out}");
    w.ok(&["library", "made", "memo.md", "--as", "research", "--from", &wall]);
    assert!(w.likely(&["memo.md#L3"]).contains(&format!("{wall} was not read far enough: unread")));
    // One that names nothing, also after it was read in full.
    w.put("bare.md", "# Bare\n\nThe tide turned later, says https://harbour.example/tide and the harbour master.\n");
    w.ok(&["library", "made", "bare.md", "--as", "planning"]);
    for _ in 0..2 {
        let out = w.likely(&["bare.md#L3"]);
        assert!(out.contains(&format!("[source: bare.md#L3] {OWN_NOTES}")), "{out}");
        w.read("bare.md");
    }
}

// ---- LIB-29 ----

#[test]
fn lib_29_1_a_file_with_each_tag_is_in_the_list_the_index_note_and_the_search() {
    let w = World::new();
    for (file, tag, what) in [("lag.md", "research", "why the zostera lags"), ("next.md", "planning", "what the ruppia needs"), ("deck.pptx", "work-output", "slides on the fucus")] {
        w.put(file, text_of("tide"));
        let out = w.ok(&["library", "made", file, "--as", tag, "--for", what]);
        assert!(out.contains(&format!("Listed as {tag}: {file}: {what}\n")), "{out}");
        assert!(w.list().lines().any(|l| l.starts_with(&format!("- {file} | {tag} | {what} | "))), "{}", w.list());
        assert!(w.ok(&["library", "made"]).contains(&format!("{tag}\n- {file}: {what} (")));
        let index = std::fs::read_to_string(w.root.join("project/DELPHI-INDEX.md")).unwrap();
        assert!(index.contains("## Files made with Delphi\n") && index.contains(&format!("- {tag}: {file}: {what}\n")), "{index}");
        for word in [what.split(' ').next_back().unwrap(), file.split('.').next().unwrap()] {
            assert!(w.ok(&["library", "search", word]).contains(&format!("- {file} | {tag}")), "{word}");
        }
    }
    let (out, code) = w.run(&["library", "made", "lag.md", "--as", "poetry"]);
    assert!(code == 2 && out.contains("research, planning or work-output"), "{out}");
    for (args, why) in [(vec!["library", "made", "none.md", "--as", "research"], "is no file of this project"), (vec!["library", "made", "lag.md", "--as", "research", "--from", "s-nowhere"], "names no source"), (vec!["library", "made", "lag.md", "--as", "research", "--from", "the harbour master"], "points at nothing")] {
        let before = w.list();
        let (out, code) = w.run(&args);
        assert!(code == 2 && out.contains(why) && w.list() == before, "{out}");
    }
}

#[test]
fn lib_29_2_3_a_new_document_the_host_wrote_is_noted_and_nothing_else_is() {
    let w = World::in_git();
    let before = w.put("before.md", text_of("tide"));
    for file in ["memo.md", "src/new.rs", "node_modules/a.md", "web/__pycache__/a.md", "tmp/b.md", ".notes/c.md", "id_rsa.md"] {
        w.write(file, &text_of("gauge"));
    }
    w.write("before.md", &text_of("wall"));
    let out = w.ok(&["library", "made"]);
    assert!(out.contains("written by a session and in no list yet: memo.md\n") && out.contains("0 files made with Delphi, 1 with no tag"), "{out}");
    assert!(!w.library(&format!("projects/{}/made.md", w.id)).exists());
    // It counts as made with Delphi without a tag, and its copy does too; the one that was there before does not.
    std::fs::copy(w.root.join("project/memo.md"), w.root.join("project/copy.md")).unwrap();
    for file in ["memo.md#L1", "copy.md#L1"] {
        assert!(w.likely(&[file]).contains(OWN_NOTES), "{file}");
    }
    let out = w.likely(&["before.md#L1"]);
    assert!(out.contains("before.md was not read far enough: unread") && out.contains(&format!("before.md: {NOT_KNOWN}")) && before.is_file(), "{out}");
    // Written again, its new text is known too, wherever it goes.
    w.write("memo.md", &text_of("coast"));
    std::fs::rename(w.root.join("project/memo.md"), w.root.join("project/moved.md")).unwrap();
    assert!(w.likely(&["moved.md#L1"]).contains(OWN_NOTES));
    let out = w.ok(&["library", "made"]);
    assert!(out.contains("in no list yet: ") && out.contains("moved.md"), "{out}");
    // A tag takes it from there, with the host that wrote it.
    w.ok(&["library", "made", "moved.md", "--as", "research"]);
    assert!(w.list().contains(" | claude-code | "), "{}", w.list());
}

#[test]
fn lib_29_2_a_memo_is_noted_whether_git_ignores_it_or_is_not_there() {
    let repository = World::in_git();
    repository.put(".gitignore", "research/\n");
    let mut plain = World::new();
    plain.git = false;
    for w in [repository, plain] {
        w.put("rust/Cargo.toml", "[package]\n");
        for file in ["research/memo.md", "target/goals.md", "rust/target/log.md"] {
            w.write(file, &text_of(file));
        }
        assert!(w.likely(&["research/memo.md"]).contains(OWN_NOTES));
        assert!(w.likely(&["target/goals.md"]).contains(OWN_NOTES), "a folder of that name with no Cargo.toml beside it is anyone's");
        assert!(w.likely(&["rust/target/log.md"]).contains(NOT_KNOWN));
    }
}

#[test]
fn lib_29_2_copilots_create_is_a_new_file() {
    let w = World::new();
    let file = w.put("memo.md", text_of("tide"));
    w.hook("copilot", &json!({"sessionId": "s", "cwd": w.root.join("project"), "toolName": "create", "toolArgs": {"path": file, "file_text": text_of("tide")}, "toolResult": {"resultType": "success", "textResultForLlm": "Created file"}}));
    let other = w.put("other.md", text_of("gauge"));
    w.hook("copilot", &json!({"sessionId": "s", "cwd": w.root.join("project"), "toolName": "edit", "toolArgs": {"path": other}, "toolResult": {"resultType": "success", "textResultForLlm": "Edited"}}));
    let out = w.ok(&["library", "made"]);
    assert!(out.contains("in no list yet: memo.md\n"), "{out}");
}

#[test]
fn lib_29_4_a_document_written_through_a_shell_is_not_known() {
    let w = World::new();
    w.put("memo.md", text_of("tide"));
    let out = w.ok(&["library", "made"]);
    assert!(out.contains("0 files made with Delphi, 0 with no tag"), "{out}");
    let out = w.likely(&["memo.md#L1"]);
    assert_eq!(out.matches(&format!("memo.md: {NOT_KNOWN}\n")).count(), 1, "{out}");
}

#[test]
fn lib_29_5_a_moved_file_is_found_and_never_chosen_among_copies() {
    let w = World::new();
    for name in ["kept", "changed", "twice"] {
        w.put(&format!("{name}.md"), text_of(name));
        w.ok(&["library", "made", &format!("{name}.md"), "--as", "planning"]);
    }
    let at = |rel: &str| w.root.join("project").join(rel);
    std::fs::create_dir(at("old")).unwrap();
    std::fs::rename(at("kept.md"), at("old/kept.md")).unwrap();
    std::fs::rename(at("changed.md"), at("old/changed.md")).unwrap();
    std::fs::write(at("old/changed.md"), "other words\n").unwrap();
    std::fs::copy(at("twice.md"), at("old/a.md")).unwrap();
    std::fs::rename(at("twice.md"), at("old/b.md")).unwrap();
    let out = w.ok(&["library", "made"]);
    assert!(out.contains("moved: kept.md is now old/kept.md\n") && out.contains("gone: changed.md\n") && out.contains("moved: twice.md stands at 2 places and none is chosen: old/a.md, old/b.md\n"), "{out}");
    // Listed anew where it is now, it has one line.
    w.ok(&["library", "made", "old/kept.md", "--as", "planning"]);
    assert!(w.list().contains("- old/kept.md |") && !w.list().contains("- kept.md |"), "{}", w.list());
}

#[test]
fn lib_29_6_what_a_line_names_holds_for_the_file_it_was_written_for() {
    let w = World::new();
    let tide = w.read_source("tide");
    let put_deck = |lag: &str| w.put("deck.pptx", deck(lag));
    let tag = |from: &[&str]| {
        let mut args = vec!["library", "made", "deck.pptx", "--as", "work-output", "--for", "the talk"];
        from.iter().for_each(|f| args.extend(["--from", f]));
        w.ok(&args)
    };
    put_deck("62");
    tag(&[&tide]);
    w.confirmed(&["deck.pptx"]);
    put_deck("63");
    let out = w.likely(&["deck.pptx"]);
    let renew = format!("delphi library made 'deck.pptx' --as work-output --for 'the talk' --from '[{tide}]'");
    assert!(out.contains("deck.pptx was changed since its line") && out.contains(&renew) && out.contains("if someone else wrote it, run `delphi library made 'deck.pptx' --not-ours`"), "{out}");
    assert!(w.ok(&["library", "made"]).contains(&renew));
    tag(&[&tide]);
    w.confirmed(&["deck.pptx"]);
    // A renewed line holds what it is given then, and says what went.
    let gauge = w.read_source("gauge");
    let out = tag(&[&gauge]);
    assert!(out.contains(&format!("No longer named as what it rests on: [{tide}]\n")) && !w.list().contains(&tide) && w.list().contains(&gauge), "{out}");
    // A line that names nothing needs no renewing: the markers are read from the file as it stands.
    w.put("memo.md", format!("The tide turned later [{tide}].\n"));
    w.ok(&["library", "made", "memo.md", "--as", "research"]);
    w.put("memo.md", format!("The tide turned much later [{tide}].\n"));
    w.confirmed(&["memo.md"]);
}

#[test]
fn lib_29_7_a_copy_of_our_memo_is_no_outside_source() {
    let w = World::new();
    let memo = w.put("memo.md", text_of("tide"));
    w.ok(&["library", "made", "memo.md", "--as", "research"]);
    std::fs::copy(memo, w.root.join("project/copy.md")).unwrap();
    let out = w.likely(&["copy.md"]);
    assert!(out.contains(&format!("[source: copy.md] {OWN_NOTES}")) && !out.contains(NOT_KNOWN), "{out}");
    // Also when a source with the same text was read.
    w.read_source("tide");
    assert!(w.likely(&["copy.md"]).contains(OWN_NOTES));
}

#[test]
fn lib_29_8_a_file_taken_out_is_like_any_other() {
    let w = World::new();
    for tagged in [false, true] {
        let name = if tagged { "tagged.md" } else { "noted.md" };
        w.write(name, &text_of(name));
        if tagged {
            w.ok(&["library", "made", name, "--as", "research"]);
        }
        assert!(w.likely(&[name]).contains(OWN_NOTES));
        w.ok(&["library", "made", name, "--not-ours"]);
        assert!(!w.ok(&["library", "made"]).contains(name) && !w.list().contains(name));
        let out = w.likely(&[name]);
        assert!(!out.contains(OWN_NOTES) && out.contains(NOT_KNOWN), "{out}");
        w.read(name);
        w.confirmed(&[name]);
    }
    let out = w.ok(&["library", "made", "noted.md", "--not-ours"]);
    assert!(out.contains("noted.md was not known as made with Delphi"), "{out}");
}

#[test]
fn lib_29_9_no_file_is_written_into() {
    let w = World::new();
    let tide = w.read_source("tide");
    w.write("memo.md", &format!("The tide [{tide}].\n"));
    w.put("notes.txt", text_of("gauge"));
    let files = || all_in(&w.root.join("project")).into_iter().filter(|(p, _)| !p.ends_with("DELPHI-INDEX.md")).collect::<Vec<_>>();
    let before = files();
    w.ok(&["library", "made", "memo.md", "notes.txt", "--as", "research", "--from", &tide]);
    w.ok(&["library", "made"]);
    w.confirmed(&["memo.md"]);
    w.read("notes.txt");
    w.ok(&["library", "made", "notes.txt", "--not-ours"]);
    assert_eq!(files(), before);
}

#[test]
fn lib_29_10_for_each_host_it_is_recorded_whether_the_hook_sees_a_new_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("probes/README.md")).ok();
    for (host, wired) in [("claude-code", "WebFetch|Read|Write|Edit"), ("copilot", "view|web_fetch|create|edit"), ("antigravity", "")] {
        if let Some(ref text) = text {
            for question in ["write | a new file is seen", "write | a change to a file is seen", "read | the text it returned arrives"] {
                let row = text.lines().find(|l| l.starts_with(&format!("| {host} | {question} | "))).unwrap_or_else(|| panic!("{host}: {question}"));
                let cells: Vec<&str> = row.trim_matches('|').split(" | ").map(str::trim).collect();
                // Only what is shown is wired.
                assert_eq!(cells[3] == "shown", !wired.is_empty(), "{row}");
                if cells[3] == "shown" {
                    let record = std::fs::read_to_string(root.join("probes").join(host).join("records").join(cells[4].trim_matches('`'))).unwrap();
                    assert!(record.lines().any(|l| l.starts_with("| shown | ") && l.contains(cells[5])), "{row}: the record does not say so");
                }
            }
        }
        let hooks = std::fs::read_dir(root.join("plugins").join(host)).unwrap().flatten().map(|e| e.path()).chain([root.join("plugins").join(host).join("hooks/hooks.json")]).filter(|p| p.ends_with("hooks.json") && p.is_file()).map(|p| std::fs::read_to_string(p).unwrap()).collect::<String>();
        assert!(hooks.contains("delphi capture --hook post-tool") && (wired.is_empty() || hooks.contains(&format!("\"matcher\": \"{wired}\""))), "{host}");
    }
}

#[test]
fn lib_29_11_a_file_that_names_no_source_says_so_at_once() {
    let w = World::new();
    let tide = w.source("tide");
    w.put("bare.md", "The tide turned later, see https://harbour.example/tide. An example: `[s-nothing]`.\n");
    w.put("cites.md", format!("The tide turned later [{tide}].\n"));
    for (file, tag, from, says) in [("bare.md", "research", None, true), ("bare.md", "work-output", None, true), ("bare.md", "planning", None, false), ("bare.md", "research", Some(tide.as_str()), false), ("cites.md", "research", None, false)] {
        let mut args = vec!["library", "made", file, "--as", tag];
        args.extend(from.iter().flat_map(|f| ["--from", f]));
        let out = w.ok(&args);
        assert_eq!(out.matches(&format!("{NO_SOURCE}\n")).count(), usize::from(says), "{file} {tag} {from:?}: {out}");
        assert!(w.list().contains(&format!("- {file} | {tag} | ")), "{}", w.list());
    }
}

#[test]
fn lib_29_the_list_can_be_edited_by_hand_and_stays_here() {
    let w = World::new();
    w.put("a.md", text_of("tide"));
    w.ok(&["library", "made", "a.md", "--as", "research", "--for", "one"]);
    let path = w.library(&format!("projects/{}/made.md", w.id));
    std::fs::write(&path, w.list().replace("| one |", "| another thing |") + "\nA line of mine.\n- and one that is no entry\n").unwrap();
    let out = w.ok(&["library", "made"]);
    assert!(out.contains("- a.md: another thing (") && !out.contains("cannot be read"), "{out}");
    // What was typed stays, also the reason, when the line is renewed.
    w.ok(&["library", "made", "a.md", "--as", "planning"]);
    assert!(w.list().contains("| planning | another thing |") && w.list().contains("\nA line of mine.\n- and one that is no entry\n"), "{}", w.list());
    // LIB-29: no bundle takes it.
    let bundle = w.root.join("bundle");
    w.ok(&["bundle", "start", bundle.to_str().unwrap(), "--name", "The Quay"]);
    let (out, code) = w.run(&["bundle", "take", bundle.to_str().unwrap(), &format!("projects/{}/made.md", w.id)]);
    assert!(code != 0 && !walkdir::WalkDir::new(&bundle).into_iter().flatten().any(|e| e.file_name() == "made.md"), "{out}");
}

// ---- what Ares found at the edges ----

/// The id of the source that a file of the project became, with `s-`.
fn id_in(out: &str) -> String {
    out.split_once("verdict: ok: ").and_then(|(_, l)| l.split(':').next()).filter(|id| id.starts_with("s-")).unwrap_or_else(|| panic!("{out}")).to_string()
}

#[test]
fn lib_29_a_file_of_ours_is_known_by_its_path_its_id_and_its_text() {
    let w = World::new();
    let tide = w.read_source("tide");
    // The evidence of a finding is no path under `.captures/`, and a claim may name one.
    let ways = |w: &World, file: &str| {
        let id = id_in(&w.read(file));
        let record = std::fs::read_to_string(w.library(&format!("projects/{}/sources/{}.md", w.id, &id[2..]))).unwrap();
        let sha = record.lines().find_map(|l| l.strip_prefix("sha256: ")).unwrap().to_string();
        let claim = w.record("claims/kept.md", &format!("---\nstatement: \"It turned later.\"\n---\nIt did [source: .captures/{sha}.txt#L1].\n"));
        [file.to_string(), format!("[{id}]"), format!("[source: {claim}#L1-L4]"), format!("[source: projects/{}/sources/{}.md#L1-L2]", w.id, &id[2..])]
    };
    // Noted by the hook, and one whose text is not its bytes, listed by hand.
    w.write("memo.md", &text_of("memo"));
    w.put("deck.pptx", deck("62"));
    w.ok(&["library", "made", "deck.pptx", "--as", "work-output"]);
    for file in ["memo.md", "deck.pptx"] {
        for cited in ways(&w, file) {
            assert!(w.likely(&[&cited]).contains(OWN_NOTES), "{cited}");
        }
    }
    // A copy saved from outside the project is the same memo, and so is one whose file is gone.
    std::fs::copy(w.root.join("project/memo.md"), w.root.join("outside/kept.md")).unwrap();
    let copy = w.ok(&["capture", w.root.join("outside/kept.md").to_str().unwrap()]).split_once("source: ").unwrap().1.lines().next().unwrap().to_string();
    w.read(&copy);
    assert!(w.likely(&[&copy]).contains(OWN_NOTES));
    let all = ways(&w, "memo.md");
    std::fs::remove_file(w.root.join("project/memo.md")).unwrap();
    assert!(w.likely(&[&all[1]]).contains(OWN_NOTES));
    // One that names what it rests on counts through that, in each way, and what someone else wrote counts once it was taken out.
    w.write("cites.md", &format!("The tide turned later [{tide}].\n"));
    for cited in ways(&w, "cites.md") {
        w.confirmed(&[&cited]);
    }
    w.ok(&["library", "made", "deck.pptx", "--not-ours"]);
    for cited in ways(&w, "deck.pptx") {
        w.confirmed(&[&cited]);
    }
}

#[test]
fn lib_29_a_line_edited_by_hand_still_says_that_the_file_is_ours() {
    let w = World::new();
    let tide = w.read_source("tide");
    w.put("memo.md", text_of("memo"));
    w.read("memo.md");
    w.ok(&["library", "made", "memo.md", "--as", "research", "--from", &tide]);
    let (list, path) = (w.list(), w.library(&format!("projects/{}/made.md", w.id)));
    let line = list.lines().last().unwrap().to_string();
    let digits = line.split(" | ").nth(5).unwrap().to_string();
    w.confirmed(&["memo.md"]);
    // Read as it was meant.
    for (from, to) in [("| research |", "| Research |"), ("| research |", "| RESEARCH |"), ("- memo.md", "* memo.md"), ("- memo.md", "+ memo.md")] {
        std::fs::write(&path, list.replace(from, to)).unwrap();
        w.confirmed(&["memo.md"]);
        assert!(!w.ok(&["library", "made"]).contains("cannot be read"), "{to}");
    }
    // Damaged: ours all the same, and nothing is known of what it rests on.
    for (from, to) in [("| research |", "| reserch |"), (digits.as_str(), &digits[1..]), ("- memo.md", "memo.md"), ("- memo.md", "\u{2022} memo.md"), (&format!("[{tide}]"), &format!("[{tide}")), ("| research |", "|")] {
        assert!(list.contains(from), "{from}");
        std::fs::write(&path, list.replace(from, to)).unwrap();
        let out = w.likely(&["memo.md"]);
        assert!(out.contains("memo.md") && out.contains("line 5 of the list of files made with Delphi cannot be read") && !out.contains(NOT_KNOWN), "{to}: {out}");
        assert!(w.ok(&["library", "made"]).contains("cannot be read as an entry: line 5"), "{to}");
    }
    // Until it is mended, no other document that is not known to be ours counts as an outside source either.
    w.put("other.md", text_of("other"));
    w.read("other.md");
    let out = w.likely(&["other.md"]);
    assert!(out.contains("line 5 of the list of files made with Delphi cannot be read") && !out.contains(NOT_KNOWN), "{out}");
    w.confirmed(&[&tide]);
    // The command that is named mends it, and leaves one line.
    w.ok(&["library", "made", "memo.md", "--as", "research", "--from", &tide]);
    assert_eq!(w.list().matches("memo.md").count(), 1, "{}", w.list());
    // Lines of the operator's own change nothing: one without a bar, and a table.
    std::fs::write(&path, w.list() + "\n- ask Maya about other.md\nother.md is hers.\n\nName | Day\n").unwrap();
    w.confirmed(&["memo.md"]);
    w.confirmed(&["other.md"]);
}

#[test]
fn lib_29_a_list_that_cannot_be_read_makes_nothing_an_outside_source() {
    let w = World::new();
    let tide = w.read_source("tide");
    w.put("listed.md", text_of("listed"));
    w.ok(&["library", "made", "listed.md", "--as", "research"]);
    w.write("noted.md", &text_of("noted"));
    w.read("listed.md");
    let path = w.library(&format!("projects/{}/made.md", w.id));
    let bytes = [std::fs::read(&path).unwrap(), b"- caf\xe9.md | research\n".to_vec()].concat();
    std::fs::write(&path, &bytes).unwrap();
    let out = w.likely(&["listed.md"]);
    assert!(out.contains("the list of files made with Delphi cannot be read") && out.contains("made.md") && !out.contains(NOT_KNOWN), "{out}");
    assert!(w.likely(&["noted.md"]).contains(OWN_NOTES), "the hook's notes hold");
    w.confirmed(&[&tide]);
    // No command writes over it, and the index note says it too.
    for args in [vec!["library", "made"], vec!["library", "made", "listed.md", "--as", "research"], vec!["library", "made", "listed.md", "--not-ours"]] {
        assert_eq!(w.run(&args).1, 2, "{args:?}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert!(std::fs::read_to_string(w.root.join("project/DELPHI-INDEX.md")).unwrap().contains("cannot be read"));
}

#[test]
fn chk_20_chk_23_a_project_document_that_was_not_read_or_was_changed_is_named_and_counted() {
    let w = World::in_git();
    w.put("report.pdf", pdf(&["The tide in the estuary turns later than on the open coast.", "Engineers at the harbour wall found a lag of about 62 minutes."]));
    w.put("notes.md", text_of("notes"));
    w.put("memo.md", text_of("memo"));
    w.ok(&["library", "made", "memo.md", "--as", "planning"]);
    let rel = w.record("pages/one.md", "# One\n\nThe lag is about 62 minutes [source: report.pdf].\n\nIt was read twice a day [source: notes.md#L3].\n\nThe code says 62 [source: src/tide.rs#L1].\n\nWe planned it [source: memo.md#L1].\n");
    let page = w.library(&rel);
    let page = page.to_str().unwrap();
    let look = || (w.ok(&["check", "sources", page]), w.run(&["check", page]).0);
    let (out, check) = look();
    for file in ["report.pdf", "notes.md"] {
        assert!(out.contains(&format!("note: {file} was not read far enough: it is not saved here; read it with `delphi library read '{file}'`\n")), "{out}");
    }
    assert!(!out.contains("src/tide.rs was not") && !out.contains("memo.md was not"), "{out}");
    assert!(out.contains("2 sources were not read far enough") && check.contains("2 sources were not read far enough"), "{out}\n{check}");
    // A read the hook saw counts, with no record of it.
    w.saw_read("s", &w.root.join("project/notes.md"), &text_of("notes"));
    let out = look().0;
    assert!(!out.contains("notes.md was not") && out.contains("report.pdf was not"), "{out}");
    w.read("notes.md");
    w.read("report.pdf");
    let (out, check) = look();
    assert!(!out.contains("not read far enough") && !check.contains("not read far enough"), "{out}\n{check}");
    // Changed after it was read.
    w.put("notes.md", text_of("notes") + "A line more.\n");
    let (out, check) = look();
    assert!(out.contains("notes.md was not read far enough: its text has changed since it was read in full on ") && check.contains("1 source was not read far enough"), "{out}\n{check}");
    w.saw_read("s", &w.root.join("project/notes.md"), &(text_of("notes") + "A line more.\n"));
    assert!(!look().0.contains("not read far enough"));
}

#[test]
fn lib_27_a_commit_a_memo_names_must_be_there() {
    let w = World::in_git();
    let commit = w.git(&["rev-parse", "HEAD"]);
    for (id, there) in [(&commit[..10], true), ("deadbeefde", false)] {
        w.put("memo.md", format!("The lag was set to 62 [source: commit {id}].\n"));
        w.ok(&["library", "made", "memo.md", "--as", "research"]);
        if there { w.confirmed(&["memo.md"]) } else { w.likely(&["memo.md"]) };
    }
    assert!(w.likely(&["memo.md"]).contains("commit deadbeefde is not held here"));
}

#[test]
fn lib_27_our_own_note_that_someone_else_wrote_has_a_way_out() {
    let w = World::new();
    w.write("interview.md", &text_of("interview"));
    let way = "interview.md is noted as made with Delphi; if someone else wrote it, run `delphi library made 'interview.md' --not-ours`";
    assert!(w.likely(&["interview.md"]).contains(&format!("{OWN_NOTES}: {way}")));
    // Not on what is no file.
    let bare = w.record("claims/bare.md", "---\nstatement: \"The tide turned later.\"\n---\n");
    assert!(!w.likely(&[&format!("{bare}#L1-L3")]).contains("--not-ours"));
    w.ok(&["library", "made", "interview.md", "--not-ours"]);
    w.read("interview.md");
    w.confirmed(&["interview.md"]);
}

#[test]
fn lib_27_a_text_cut_at_capture_is_not_sent_to_be_read_again() {
    let w = World::new();
    let rows: String = (1..=60).map(|r| format!("<row r=\"{r}\"><c r=\"A{r}\" t=\"str\"><v>In week {r} the tide in the estuary turned later than on the open coast</v></c></row>")).collect();
    let mut z = delphi_docs::ZipWriter::new();
    z.add("xl/workbook.xml", b"<workbook><sheets><sheet name=\"Tides\" r:id=\"rId1\"/></sheets></workbook>").unwrap();
    z.add("xl/_rels/workbook.xml.rels", b"<Relationships><Relationship Id=\"rId1\" Target=\"worksheets/s.xml\"/></Relationships>").unwrap();
    z.add("xl/worksheets/s.xml", format!("<worksheet><sheetData>{rows}</sheetData></worksheet>").as_bytes()).unwrap();
    let file = w.put("long.xlsx", z.finish());
    let id = w.ok(&["capture", file.to_str().unwrap(), "--address", "https://harbour.example/long.xlsx"]).split_once("source: ").unwrap().1.lines().next().unwrap().to_string();
    for cited in ["long.xlsx", id.as_str()] {
        let out = w.likely(&[cited]);
        assert!(out.contains("a full read of it is not possible") && out.contains("cite a whole export of it") && !out.contains("read it with"), "{cited}: {out}");
    }
    let page = w.library(&w.record("pages/one.md", &format!("# One\n\nIt turned later [{id}].\n\nAnd again [source: long.xlsx].\n")));
    let out = w.ok(&["check", "sources", page.to_str().unwrap()]);
    assert!(out.contains("a full read of it is not possible") && !out.contains("read it with"), "{out}");
}

#[test]
fn lib_27_a_finding_rests_on_the_sources_its_text_names_and_not_on_the_findings() {
    let w = World::new();
    let (tide, gauge) = (w.read_source("tide"), w.source("gauge"));
    let bare = w.finding("bare", "likely", &["the harbour master"]);
    w.record("claims/bare.md", "---\nstatement: \"The tide turned later.\"\n---\n");
    w.write("memo.md", &text_of("memo"));
    let save = |body: &str| {
        let (out, code) = w.run_with(&["finding", "save", "--question", "When does it turn?", "--conclusion", "It turns later in the estuary", "--status", "confirmed", "--evidence", &tide, "-"], body);
        assert_eq!(code, 0, "{out}");
        out
    };
    let out = save(&format!("# It turns later\n\nSee also [c-bare], [source: {bare}#L1-L5] and [source: memo.md#L1].\n"));
    assert!(out.contains("(confirmed, project Harbour)"), "{out}");
    let out = save(&format!("# It turns later\n\nThe gauge says so too [{gauge}].\n"));
    assert!(out.contains("(likely, project Harbour)") && out.contains(&format!("{gauge} was not read far enough")), "{out}");
    // As evidence they are followed as before.
    assert!(w.likely(&[&tide, &format!("{bare}#L1-L5")]).contains(OWN_NOTES));
}

#[test]
fn lib_17_search_says_in_one_short_line_that_a_finding_is_a_lead_now() {
    let w = World::new();
    let ids: Vec<String> = ["tide", "gauge", "wall", "coast", "weir"].iter().map(|n| if *n == "tide" { w.read_source(n) } else { w.source(n) }).collect();
    let marks: Vec<String> = ids.iter().map(|i| format!("[{i}]")).collect();
    let rel = w.finding("lag", "confirmed", &marks.iter().map(String::as_str).collect::<Vec<_>>());
    let found = w.ok(&["library", "search", "lag turns later"]);
    let lines: Vec<&str> = found.lines().filter(|l| l.contains("a lead now")).collect();
    assert_eq!(lines, [format!("  saved as confirmed; a lead now: 4 of 5 sources not read far enough, the first is {}", ids[1])], "{found}");
    let whole = w.run(&["check", w.library(&rel).to_str().unwrap()]).0;
    assert!(ids[1..].iter().all(|i| whole.contains(&format!("{i}: unread"))), "{whole}");
}

/// What a session gets from the commands, with everything taken out that differs between two folders or two moments.
fn a_session(mut w: World, git: bool) -> String {
    w.git = git;
    w.put("report.md", text_of("report"));
    w.put("unread.md", text_of("unread"));
    w.put("src/tide.rs", "const LAG: u32 = 62;\n// The coast is flat.\n");
    w.write("memo.md", "The tide turned later [source: report.md#L1].\n");
    let page = w.record("pages/one.md", "# One\n\nIt turned later [source: report.md#L1].\n\nSo it did [source: unread.md#L1].\n");
    let page = w.library(&page);
    let mut out = w.read("report.md");
    for args in [
        vec!["library", "made"],
        vec!["library", "made", "memo.md", "--as", "research", "--for", "the lag"],
        vec!["library", "made"],
        vec!["finding", "save", "--question", "When?", "--conclusion", "It turns later in the estuary", "--status", "confirmed", "--evidence", "report.md", "--evidence", "memo.md", "--evidence", "src/tide.rs#L1"],
        vec!["finding", "save", "--question", "When?", "--conclusion", "It turned late there", "--status", "confirmed", "--evidence", "unread.md"],
        vec!["check", "sources", page.to_str().unwrap()],
        vec!["library", "made", "memo.md", "--not-ours"],
    ] {
        out += &format!("$ {}\n{}\n", args[..2].join(" "), w.ok(&args));
    }
    let out = out.replace(w.root.to_str().unwrap(), "<root>").replace(&w.id, "<id>");
    // Ids, hashes and times: a long word with a digit in it.
    let word = |c: char| c.is_ascii_alphanumeric() || c == '-';
    out.split_inclusive(|c| !word(c)).map(|w| {
        let bare = w.trim_end_matches(|c| !word(c));
        if bare.len() > 7 && bare.contains(|c: char| c.is_ascii_digit()) { w.replace(bare, "<x>") } else { w.to_string() }
    }).collect()
}

#[test]
fn lib_25_lib_27_lib_29_a_plain_folder_without_git_is_served_like_a_repository() {
    let plain = a_session(World::new(), false);
    assert!(plain.contains("(confirmed, project Harbour)") && plain.contains("(likely, project Harbour)"), "{plain}");
    assert_eq!(plain, a_session(World::new(), true));
    assert_eq!(plain, a_session(World::in_git(), true));
    // The one thing git is asked for is a commit, and where it cannot be asked that is said.
    for (mut w, git) in [(World::new(), true), (World::in_git(), false)] {
        w.git = git;
        let (out, code) = w.run(&["finding", "save", "--question", "When?", "--conclusion", "It was set to 62", "--status", "confirmed", "--evidence", "commit deadbeefde"]);
        assert!(code != 0 && out.contains("commit deadbeefde: it cannot be looked up, since "), "{out}");
        w.put("memo.md", "The lag was set to 62 [source: commit deadbeefde].\n");
        w.ok(&["library", "made", "memo.md", "--as", "research"]);
        assert!(w.likely(&["memo.md"]).contains("commit deadbeefde: it cannot be looked up, since "));
    }
}

#[test]
fn lib_27_14_the_operators_own_words_are_enough_and_every_other_line_is_our_note() {
    const SHOW: &str = "They show what was decided or answered, not that it is right.";
    let w = World::new();
    w.record("decisions.md", "# Decisions\n\nOurs: ask twice.\n\n## In force\n\n- D-2 (2026-12-20): Boats land at the north quay.\n\n## Replaced\n\n- D-1 (2026-12-01): Boats land at the south quay. Replaced by D-2.\n");
    w.put("ask.json", json!([{"title": "The fee", "question": "Which fee?", "why": "The quay asks one.", "answers": [{"say": "Two crowns", "means": "Each boat pays two."}, {"say": "None", "means": "Nobody pays."}]}]).to_string());
    w.ok(&["open", "add", "--ask", "ask.json"]);
    let hash = w.ok(&["open", "list"]).split_once("hash: ").unwrap().1[..10].to_string();
    w.ok(&["open", "answer", "O-1", "--hash", &hash, "--pick", "1", "And no more."]);
    w.ok(&["open", "add", "Ask the harbour master"]);
    let list = std::fs::read_to_string(w.library(&format!("projects/{}/open.md", w.id))).unwrap();
    let line = |words: &str| 1 + list.lines().position(|l| l.contains(words)).unwrap_or_else(|| panic!("{words}: {list}"));
    let (given, last) = (line("given 1"), line("> And no more."));
    assert_eq!(last, given + 1, "{list}");
    let at = |file: &str, lines: &str| format!("[source: projects/{}/{file}#{lines}]", w.id);
    for (file, lines) in [("decisions.md", "L7"), ("decisions.md", "L11"), ("open.md", &format!("L{given}")), ("open.md", &format!("L{given}-L{last}"))] {
        let out = w.confirmed(&[&at(file, lines)]);
        assert!(out.contains(SHOW) && !out.contains(LINES_SHOW), "{file} {lines}: {out}");
    }
    for (file, lines) in [("decisions.md", "L3"), ("decisions.md", "L3-L7"), ("open.md", &format!("L{}", line("The fee"))), ("open.md", &format!("L{}", line("Which fee?"))), ("open.md", &format!("L{}", line("Two crowns"))), ("open.md", &format!("L{}-L{given}", given - 1)), ("open.md", &format!("L{}", line("Ask the harbour master")))] {
        let out = w.likely(&[&at(file, lines)]);
        assert!(out.contains(OWN_NOTES) && !out.contains(SHOW), "{file} {lines}: {out}");
    }
    // Beside a source, and through a file of ours; a list of the same name in the project is no such list.
    let tide = w.read_source("tide");
    assert!(w.confirmed(&[&tide, &at("decisions.md", "L7")]).contains(SHOW));
    w.put("memo.md", format!("Boats land there {}.\n", at("decisions.md", "L7")));
    w.ok(&["library", "made", "memo.md", "--as", "planning"]);
    assert!(w.confirmed(&["memo.md"]).contains(SHOW));
    w.put("decisions.md", "- D-9 (2026-12-20): Boats land anywhere.\n");
    assert!(!w.likely(&["decisions.md#L1"]).contains(SHOW));
}

/// Save the operator's decisions, one after the other.
fn decide(w: &World, words: &[&str]) {
    words.iter().for_each(|d| drop(w.ok(&["decision", "save", d])));
}

impl World {
    /// The pointer to the line of the project's list, or of the one for every project, that holds `words`.
    fn line_of(&self, file: &str, words: &str) -> String {
        let text = std::fs::read_to_string(self.library(file)).unwrap();
        format!("[source: {file}#L{}]", 1 + text.lines().position(|l| l.contains(words)).unwrap_or_else(|| panic!("{words}: {text}")))
    }

    fn record_of(&self, id: &str) -> String {
        std::fs::read_to_string(self.library(&format!("projects/{}/sources/{}.md", self.id, &id[2..]))).unwrap()
    }

    fn decisions(&self) -> String {
        format!("projects/{}/decisions.md", self.id)
    }

    /// The file of the finding this output says was saved.
    fn saved_at(&self, out: &str) -> PathBuf {
        out.lines().find(|l| l.contains("/findings/") && l.ends_with(".md")).unwrap_or_else(|| panic!("{out}")).into()
    }
}

#[test]
fn lib_27_14_a_decision_is_cited_by_its_id_and_a_line_becomes_one() {
    let w = World::new();
    decide(&w, &["Boats land at the south quay", "Boats land at the north quay"]);
    w.ok(&["decision", "save", "Ask twice before a boat leaves", "--everywhere"]);
    let (first, second) = (w.line_of(&w.decisions(), "south"), w.line_of(&w.decisions(), "north"));
    let everywhere = w.line_of("decisions.md", "Ask twice");
    for (cited, kept) in [(second.as_str(), "[source: D-2]"), ("D-2", "[source: D-2]"), ("[source: D-2]", "[source: D-2]"), (first.as_str(), "[source: D-1]"), (everywhere.as_str(), "[source: W-1]"), ("W-1", "[source: W-1]")] {
        let out = w.confirmed(&[cited]);
        let record = std::fs::read_to_string(w.saved_at(&out)).unwrap();
        assert!(record.contains(&format!("evidence:\n  - \"{kept}\"\n")) && out.contains(WORDS_SHOW), "{cited}: {out}\n{record}");
    }
    // Its words are held to the decision, and after the next one it still leads there.
    let save = |conclusion: &str| w.run(&["finding", "save", "--question", "Where?", "--conclusion", conclusion, "--status", "confirmed", "--evidence", &second]);
    let (out, code) = save("The list says \"Boats land at the north quay\"");
    assert_eq!(code, 0, "{out}");
    let finding = w.saved_at(&out);
    assert!(save("The list says \"Boats land at the west quay\"").1 != 0);
    decide(&w, &["Boats land by day"]);
    let checked = |file: &Path| w.run(&["check", file.to_str().unwrap()]);
    let (out, code) = checked(&finding);
    assert!(code == 0 && !out.contains("quotation") && !out.contains("a lead now") && !out.contains("replaced") && out.contains(&format!("note: {WORDS_SHOW}\n")), "{out}");
    let before = std::fs::read(&finding).unwrap();
    w.ok(&["decision", "save", "Boats land at the east quay", "--replaces", "D-2"]);
    let says = "D-2 was replaced by D-4: it shows what was decided then.";
    let (out, code) = checked(&finding);
    assert!(code == 0 && out.contains(&format!("note: {says}\n")) && !out.contains("a lead now") && before == std::fs::read(&finding).unwrap(), "{out}");
    assert!(w.confirmed(&["D-2"]).contains(says) && !w.confirmed(&["D-4"]).contains("replaced"));
    // Through a file of ours, and as what such a file rests on.
    w.put("memo.md", "Boats land there [source: D-2].\n");
    w.ok(&["library", "made", "memo.md", "--as", "research"]);
    let out = w.confirmed(&["memo.md"]);
    assert!(out.contains(says) && out.contains(WORDS_SHOW), "{out}");
    assert!(!w.run(&["check", "memo.md"]).0.contains("CHK-3"), "{}", w.run(&["check", "memo.md"]).0);
    w.put("deck.pptx", deck("62"));
    w.ok(&["library", "made", "deck.pptx", "--as", "work-output", "--from", &w.line_of(&w.decisions(), "north")]);
    assert!(w.list().contains("[source: D-2]"), "{}", w.list());
    // An id that is not there, here or in the list of another kind.
    for id in ["D-9", "W-2", "O-1", "O-1 given 1"] {
        let (out, code) = w.run(&["finding", "save", "--question", "q", "--conclusion", "c is so", "--status", "confirmed", "--evidence", id]);
        assert!(code != 0 && out.contains(&format!("`{id}`")), "{id}: {out}");
    }
}

#[test]
fn lib_27_14_an_answer_is_cited_by_its_question_and_its_number() {
    let w = World::new();
    w.put("ask.json", json!([{"title": "The fee", "question": "Which fee?", "why": "The quay asks one.", "answers": [{"say": "Two crowns", "means": "Each boat pays two."}, {"say": "None", "means": "Nobody pays."}]}]).to_string());
    w.ok(&["open", "add", "--ask", "ask.json"]);
    let hash = w.ok(&["open", "list"]).split_once("hash: ").unwrap().1[..10].to_string();
    let open = format!("projects/{}/open.md", w.id);
    w.ok(&["open", "answer", "O-1", "--hash", &hash, "--pick", "1", "And no more."]);
    let out = w.confirmed(&[&w.line_of(&open, "> And no more.")]);
    let finding = w.saved_at(&out);
    assert!(std::fs::read_to_string(&finding).unwrap().contains("  - \"[source: O-1 given 1]\"\n") && !out.contains("then."), "{out}");
    w.ok(&["open", "answer", "O-1", "--hash", &hash, "--pick", "2"]);
    let check = || w.run(&["check", finding.to_str().unwrap()]).0;
    assert!(check().contains("note: O-1 given 1 was followed by O-1 given 2: it shows what was answered then.\n"), "{}", check());
    assert!(!w.confirmed(&["O-1 given 2"]).contains("answered then"));
    // The question says something else now.
    let list = w.library(&open);
    std::fs::write(&list, std::fs::read_to_string(&list).unwrap().replace("Which fee?", "Which fee in winter?")).unwrap();
    assert!(w.confirmed(&["O-1 given 2"]).contains("The question of O-1 has changed since given 2: it shows what was answered then."));
    let (out, code) = w.run(&["finding", "save", "--question", "q", "--conclusion", "c is so", "--status", "confirmed", "--evidence", "O-1"]);
    assert!(code != 0 && out.contains("O-1 given 1"), "{out}");
}

#[test]
fn lib_27_14_a_line_in_an_old_record_may_have_moved() {
    let w = World::new();
    decide(&w, &["Boats land at the south quay", "Boats land at the north quay"]);
    let line = w.line_of(&w.decisions(), "north");
    let old = |name: &str, conclusion: &str| {
        let rel = w.finding(name, "confirmed", &[&line]);
        let file = w.library(&rel);
        std::fs::write(&file, std::fs::read_to_string(&file).unwrap().replace(&format!("The {name} turns later"), conclusion)).unwrap();
        file
    };
    let (held, bare) = (old("held", "The operator said: boats land at the north quay"), old("bare", "It is settled"));
    let check = |file: &Path| {
        let before = std::fs::read(file).unwrap();
        let out = w.run(&["check", file.to_str().unwrap()]).0;
        assert_eq!(before, std::fs::read(file).unwrap());
        out
    };
    const MOVED: &str = "that line may have moved";
    assert!(!check(&held).contains(MOVED) && check(&bare).contains(MOVED), "{}", check(&bare));
    decide(&w, &["Boats land by day"]);
    assert!(check(&held).contains(MOVED) && check(&held).contains("D-3"), "{}", check(&held));
}

#[test]
fn lib_27_only_the_projects_own_lists_hold_the_operators_words() {
    let w = World::new();
    decide(&w, &["Boats land at the south quay"]);
    let list = w.library(&w.decisions());
    let text = std::fs::read_to_string(&list).unwrap();
    // An indented line under a decision was typed by whoever had the file open.
    std::fs::write(&list, text.replace("south quay\"\n", "south quay\"\n  - checked: the lag is 62 minutes\n")).unwrap();
    assert!(w.likely(&[&w.line_of(&w.decisions(), "checked")]).contains(OWN_NOTES));
    let at: usize = w.line_of(&w.decisions(), "south").rsplit_once("#L").unwrap().1.trim_end_matches(']').parse().unwrap();
    assert!(w.likely(&[&format!("[source: {}#L{at}-L{}]", w.decisions(), at + 1)]).contains(OWN_NOTES));
    // A file of that name anywhere else.
    for rel in ["runs/x/decisions.md", "runs/decisions.md", "runs/x/open.md", &format!("projects/{}/research/decisions.md", w.id)] {
        let file = w.library(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "- D-1 (2026-12-20): The tide turns at noon\n").unwrap();
        let out = w.likely(&[&format!("[source: {rel}#L1]")]);
        assert!(out.contains(OWN_NOTES) && !out.contains(WORDS_SHOW), "{rel}: {out}");
    }
}

#[test]
fn lib_29_14_a_note_stays_while_the_memo_is_away() {
    // Renamed in a folder git ignores, before anybody asked for the list.
    let w = World::in_git();
    w.put(".gitignore", "research/\n");
    w.write("research/memo.md", &text_of("memo"));
    w.write("research/listed.md", &text_of("listed"));
    w.ok(&["library", "made", "research/listed.md", "--as", "planning"]);
    let at = |rel: &str| w.root.join("project").join(rel);
    std::fs::rename(at("research/memo.md"), at("research/final.md")).unwrap();
    std::fs::rename(at("research/listed.md"), at("research/plan.md")).unwrap();
    let out = w.ok(&["library", "made"]);
    assert!(out.contains("in no list yet: research/final.md\n") && out.contains("moved: research/listed.md is now research/plan.md\n"), "{out}");
    assert!(w.likely(&["research/final.md"]).contains(OWN_NOTES));
    // On another branch, where it is not.
    w.git(&["checkout", "-qb", "side"]);
    w.write("kept.md", &text_of("kept"));
    w.git(&["add", "kept.md"]);
    w.git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "kept"]);
    w.git(&["checkout", "-q", "-"]);
    w.ok(&["library", "made"]);
    w.git(&["checkout", "-q", "side"]);
    assert!(w.likely(&["kept.md"]).contains(OWN_NOTES));
    // A repository, and no git to run.
    let mut w = World::in_git();
    w.write("memo.md", &text_of("memo"));
    std::fs::rename(w.root.join("project/memo.md"), w.root.join("project/final.md")).unwrap();
    w.git = false;
    let out = w.ok(&["library", "made"]);
    assert!(out.contains("in no list yet: final.md\n"), "{out}");
    assert!(w.likely(&["final.md"]).contains(OWN_NOTES));
}

#[test]
fn lib_29_14_taking_a_file_out_names_each_one_and_leaves_the_others() {
    let w = World::new();
    let tide = w.read_source("tide");
    // Two begun from one template, of which one has become our memo.
    w.write("a.md", &text_of("template"));
    w.write("b.md", &text_of("template"));
    w.write("b.md", &text_of("memo"));
    let hint = w.likely(&["a.md"]);
    assert!(hint.contains("run `delphi library made 'a.md' --not-ours`, only on the operator's word: ask first"), "{hint}");
    let out = w.ok(&["library", "made", "a.md", "--not-ours"]);
    assert!(out.contains("Taken out: a.md\n") && !out.contains("b.md") && out.contains("1 file taken out"), "{out}");
    assert!(out.contains("From now on this counts as written by someone else, and a finding can rest on it alone.") && out.contains("only on the operator's word") && out.contains("--as "), "{out}");
    w.read("a.md");
    w.confirmed(&["a.md"]);
    assert!(w.likely(&["b.md"]).contains(OWN_NOTES));
    // A copy that has the same text now goes with it, and is named; so is what the line rested on.
    w.put("deck.pptx", deck("62"));
    w.ok(&["library", "made", "deck.pptx", "--as", "work-output", "--for", "the talk", "--from", &tide]);
    std::fs::copy(w.root.join("project/deck.pptx"), w.root.join("project/copy.pptx")).unwrap();
    let out = w.ok(&["library", "made", "copy.pptx", "--not-ours"]);
    assert!(out.contains("Taken out: deck.pptx") && out.contains(&format!("No longer named as what it rests on: [{tide}]")) && out.contains(&format!("delphi library made 'deck.pptx' --as work-output --for 'the talk' --from '[{tide}]'")), "{out}");
}

#[test]
fn lib_29_a_memo_edited_in_another_folder_of_the_project_is_known_by_its_id() {
    let w = World::new();
    let memo = w.put("memo.md", text_of("memo"));
    w.ok(&["library", "made", "memo.md", "--as", "research"]);
    std::fs::write(&memo, text_of("edited")).unwrap();
    let id = id_in(&w.read("memo.md"));
    // The same project in a second folder.
    let other = w.root.join("outside/second");
    std::fs::create_dir_all(&other).unwrap();
    for e in walkdir::WalkDir::new(w.root.join("project")).into_iter().flatten().filter(|e| e.file_type().is_file() && e.file_name() != "memo.md") {
        let to = other.join(e.path().strip_prefix(w.root.join("project")).unwrap());
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(e.path(), to).unwrap();
    }
    let run = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_delphi")).args(args).arg("--library").arg(w.root.join("library")).current_dir(&other).env("HOME", "/nonexistent-delphi-home").output().unwrap();
        String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)
    };
    run(&["project", "start", "--as", &w.id]);
    let out = run(&["finding", "save", "--question", "q", "--conclusion", "It turns later", "--status", "confirmed", "--evidence", &id]);
    assert!(out.contains(OWN_NOTES), "{out}");
}

#[test]
fn chk_20_what_our_own_files_lack_is_said_of_the_work_that_cites_them() {
    let w = World::new();
    let (tide, gauge) = (w.read_source("tide"), w.source("gauge"));
    w.put("memo.md", format!("The gauge turned later [{gauge}].\n"));
    w.ok(&["library", "made", "memo.md", "--as", "research"]);
    let finding = w.finding("gauge", "likely", &[&format!("[{gauge}]")]);
    for (n, own) in ["memo.md#L1".to_string(), format!("{finding}#L1-L3")].iter().enumerate() {
        let page = w.library(&w.record(&format!("pages/p{n}.md"), &format!("# One\n\nThe tide turned later [{tide}].\n\nAnd it stands here [source: {own}].\n")));
        let out = w.ok(&["check", "sources", page.to_str().unwrap()]);
        assert!(out.contains(&format!("{gauge} was not read far enough: unread")) && out.contains(&format!("read it with `delphi library read {gauge}`")), "{own}: {out}");
        assert!(w.run(&["check", page.to_str().unwrap()]).0.contains("Sources: "));
    }
    w.read(&gauge);
    let page = w.library(&format!("projects/{}/pages/p0.md", w.id));
    let out = w.ok(&["check", "sources", page.to_str().unwrap()]);
    assert!(!out.contains("read in full"), "{out}");
    // One of ours that was changed after its line was written.
    w.put("deck.pptx", deck("62"));
    w.ok(&["library", "made", "deck.pptx", "--as", "work-output", "--from", &tide]);
    w.put("deck.pptx", deck("63"));
    let page = w.library(&w.record("pages/two.md", "# Two\n\nIt stands here [source: deck.pptx#L1].\n"));
    let out = w.ok(&["check", "sources", page.to_str().unwrap()]);
    assert!(out.contains("deck.pptx was changed since its line"), "{out}");
}

// ---- how much of a source is read (LIB-27) ----

const SAW: &str = "Code saw these lines read. Whether they hold all that this finding needs is your word.";

/// A text of `n` lines that all differ.
fn weeks(n: usize) -> String {
    (1..=n).map(|i| format!("In week {i} the tide in the estuary turned {} minutes later than on the open coast, as the engineers recorded.\n", 50 + i)).collect()
}

fn quote(i: usize) -> String {
    format!("\"In week {i} the tide in the estuary turned {} minutes later\"", 50 + i)
}

#[test]
fn lib_27_2_a_corroborating_source_needs_the_passage_and_a_foundation_all_of_it() {
    let w = World::new();
    let part = w.capture("https://harbour.example/long", &weeks(480));
    let last = w.read_first(&part);
    for named in [format!("{part}#L3-L5"), format!("[{part}#L3]"), format!("{} [{part}]", quote(7))] {
        let (out, record) = w.backed(&named);
        assert!(record.contains("\nstatus: confirmed\n") && record.contains("\ncorroborates:\n") && !record.contains("read_in_part"), "{named}: {out}\n{record}");
        assert!(out.contains(&format!("{part} was read in part: lines 1-{last} of 480. {SAW} ")), "{out}");
        let (out, record) = w.saved(&["--evidence", &named]);
        assert!(record.contains("\nstatus: likely\n") && out.contains(&format!("{part} was not read far enough: in part, lines 1-{last} of 480")) && !out.contains(SAW), "{named}: {out}");
    }
    // Outside what was read, and no passage at all.
    for (named, why) in [(format!("{part}#L{}-L{}", last - 1, last + 1), "--part 2`"), (format!("{} [{part}]", quote(479)), "--part 3`"), (part.clone(), "name the passage"), (format!("\"no such words stand there\" [{part}]"), "name the passage")] {
        let (out, record) = w.backed(&named);
        assert!(record.contains("\nstatus: likely\n") && out.contains(why), "{named}: {out}");
    }
    // Lines the text does not have name nothing, and neither does what is no line.
    for (lines, why) in [("#L479-L481", "has 480 lines"), ("#L5-L3", "names no lines"), ("#week", "names no lines")] {
        let (out, code) = w.run(&["finding", "save", "--question", "q", "--conclusion", "c is so", "--status", "likely", "--evidence", &format!("{part}{lines}")]);
        assert!(code != 0 && out.contains(why), "{lines}: {out}");
    }
}

#[test]
fn lib_27_the_part_a_source_has_holds_behind_our_own_records() {
    let w = World::new();
    let part = w.capture("https://harbour.example/long", &weeks(480));
    w.read_first(&part);
    let claim = w.record("claims/lag.md", &format!("---\nstatement: \"It turned later.\"\nsources: [{}]\nquote: {}\n---\n", &part[2..], quote(7)));
    let claim = format!("[source: {claim}#L1-L5]");
    assert!(w.backed(&claim).1.contains("\nstatus: confirmed\n"));
    assert!(w.saved(&["--evidence", &claim]).1.contains("\nstatus: likely\n"));
    // A finding that says the source only backs it up, and a memo that rests on that.
    let (out, _) = w.backed(&format!("{part}#L3"));
    let rel = format!("[source: {}#L1-L5]", w.saved_at(&out).to_str().unwrap().split_once("/library/").unwrap().1);
    assert!(w.saved(&["--evidence", &rel]).1.contains("\nstatus: confirmed\n"));
    w.put("memo.md", format!("It turned later {rel}.\n"));
    w.ok(&["library", "made", "memo.md", "--as", "research"]);
    w.confirmed(&["memo.md"]);
    // One named as both is a foundation, and so is one that the text alone names.
    let tide = w.read_source("tide");
    assert!(w.saved(&["--evidence", &tide, "--evidence", &format!("{part}#L4"), "--corroborates", &format!("{part}#L3")]).1.contains("\nstatus: likely\n"));
    let text = |options: &[&str]| w.run_with(&[&["finding", "save", "--question", "q", "--conclusion", "It turns later there", "--status", "confirmed", "--evidence", &tide], options, &["-"]].concat(), &format!("# It turns later\n\nIt did so in one week: {} [{part}].\n", quote(9))).0;
    assert!(text(&[]).contains("(likely, "));
    assert!(text(&["--corroborates", &part]).contains("(confirmed, "));
}

#[test]
fn lib_27_3_a_very_long_foundation_counts_on_its_passage_and_the_finding_says_read_in_part() {
    let w = World::new();
    let long = w.capture("https://harbour.example/book", &weeks(4_000));
    let last = w.read_first(&long);
    let (out, record) = w.saved(&["--evidence", &format!("{long}#L3-L9")]);
    assert!(record.contains("\nstatus: confirmed\n") && record.contains(&format!("\nread_in_part:\n  - \"[{long}] lines 1-{last} of 4000\"\n")), "{out}\n{record}");
    assert!(out.contains(&format!("{long} was read in part: lines 1-{last} of 4000. {SAW}\n")), "{out}");
    let path = w.saved_at(&out);
    let found = w.ok(&["library", "search", "turns later in the estuary"]);
    assert!(found.contains("  read in part\n") && !found.contains("a lead"), "{found}");
    let json = w.ok(&["library", "search", "turns later in the estuary", "--json"]);
    assert!(json.contains("\"read_in_part\": true"), "{json}");
    assert!(std::fs::read_to_string(w.root.join("project/DELPHI-INDEX.md")).unwrap().contains("(confirmed, read in part, "));
    let checked = w.run(&["check", path.to_str().unwrap()]).0;
    assert!(!checked.contains("a lead now") && !checked.contains("read far enough"), "{checked}");
    for (named, why) in [(format!("{long}#L3999"), "--part "), (long.clone(), "name the passage")] {
        let (out, record) = w.saved(&["--evidence", &named]);
        assert!(record.contains("\nstatus: likely\n") && !record.contains("read_in_part") && out.contains(why), "{out}");
    }
    // CHK-20 and LIB-28 hold it to the same.
    let page = |said: &str| w.library(&w.record("pages/one.md", &format!("# One\n\nIt turned later: {said} [{long}].\n")));
    assert!(!w.ok(&["check", "sources", page(&quote(5)).to_str().unwrap()]).contains("far enough"));
    assert!(w.ok(&["check", "sources", page("so it is").to_str().unwrap()]).contains(&format!("note: {long} was not read far enough: in part")));
    let map = |said: &str| {
        page(said);
        w.ok(&["library", "map", &format!("projects/{}/pages/one.md", w.id)])
    };
    assert!(!map(&quote(5)).contains("a read of the passage it quotes") && map(&quote(3_999)).contains("a read of the passage it quotes"), "{}", map(&quote(3_999)));
}

#[test]
fn lib_27_4_data_needs_the_rows_and_a_summary_is_never_enough() {
    let w = World::new();
    let rows: String = std::iter::once("week,lag\n".to_string()).chain((1..=4_000).map(|i| format!("{i},{}\n", 50 + i))).collect();
    w.put("lags.csv", &rows);
    assert!(w.likely(&["lags.csv#L3"]).contains("lags.csv was not read far enough: unread"));
    let last = w.read_first("lags.csv");
    let out = w.confirmed(&["lags.csv#L1-L3"]);
    assert!(out.contains(&format!("lags.csv was read in part: lines 1-{last} of 4001. {SAW}")), "{out}");
    assert!(w.likely(&[&format!("lags.csv#L{}", last + 5)]).contains("`delphi library read 'lags.csv' --part 2`"));
    let out = w.likely(&["lags.csv"]);
    assert!(out.contains("name the passage") && out.contains("`lags.csv#L10-L20`"), "{out}");
    // By what a host's hook saw, without a word, and by the source's id.
    let log = w.put("log.json", "{\n  \"lag\": 62,\n  \"wall\": 9\n}\n");
    w.saw_read("s", &log, "  \"lag\": 62,");
    w.confirmed(&["log.json#L2"]);
    w.likely(&["log.json#L3"]);
    let page = |rel: &str, text: &str| w.library(&w.record(rel, &format!("# One\n\n{text}\n")));
    let sources = |file: &Path| w.ok(&["check", "sources", file.to_str().unwrap()]);
    assert!(!sources(&page("pages/a.md", "It was so [source: log.json#L2].")).contains("far enough"));
    let out = sources(&page("pages/b.md", "It was so [source: log.json#L2].\n\nAnd so [source: log.json#L3]."));
    assert!(out.contains("note: log.json was not read far enough"), "{out}");
    let id = w.capture("https://harbour.example/lags.csv", &rows);
    w.read_first(&id);
    w.confirmed(&[&format!("{id}#L2")]);
    assert!(w.record_of(&id).contains("\ncitable: yes\n"));
    // Held only as a summary.
    let id = w.capture("https://arxiv.org/abs/2401.00001", &text_of("abstract"));
    w.ok(&["library", "read", &id]);
    let (out, record) = w.backed(&format!("{id}#L1"));
    assert!(record.contains("\nstatus: likely\n") && out.contains("only a summary"), "{out}");
}

#[test]
fn lib_27_lines_of_a_workbook_or_a_pdf_are_those_of_its_kept_text() {
    let w = World::new();
    let rows: String = (1..=60).map(|r| format!("<row r=\"{r}\"><c r=\"A{r}\" t=\"str\"><v>In week {r} the tide turned later</v></c></row>")).collect();
    let mut z = delphi_docs::ZipWriter::new();
    z.add("xl/workbook.xml", b"<workbook><sheets><sheet name=\"Tides\" r:id=\"rId1\"/></sheets></workbook>").unwrap();
    z.add("xl/_rels/workbook.xml.rels", b"<Relationships><Relationship Id=\"rId1\" Target=\"worksheets/s.xml\"/></Relationships>").unwrap();
    z.add("xl/worksheets/s.xml", format!("<worksheet><sheetData>{rows}</sheetData></worksheet>").as_bytes()).unwrap();
    w.put("weeks.xlsx", z.finish());
    w.put("report.pdf", pdf(&["The tide in the estuary turns later than on the open coast.", "Engineers at the harbour wall found a lag of about 62 minutes."]));
    assert!(w.likely(&["weeks.xlsx#L4"]).contains("weeks.xlsx was not read far enough"));
    let shown = w.ok(&["library", "read", "weeks.xlsx"]);
    let word = shown.split_once("Its word: ").unwrap().1.lines().next().unwrap().to_string();
    w.ok(&["library", "read", "weeks.xlsx", "--next", &word]);
    // Rows were left out, so nobody can read all of it; the rows that are there count.
    let text = shown.split_once("----\n").unwrap().1;
    let at = 1 + text.lines().position(|l| l.contains("In week 7 ")).unwrap();
    let quoted = |at: usize| w.run(&["finding", "save", "--question", "q", "--conclusion", "The log says \"In week 7 the tide turned later\"", "--status", "confirmed", "--evidence", &format!("weeks.xlsx#L{at}")]).0;
    let out = quoted(at);
    assert!(out.contains("(confirmed, ") && !out.contains("not in the lines"), "{out}");
    assert!(quoted(at + 20).contains("not in the lines the evidence names"));
    let at = |n: usize| w.run(&["finding", "save", "--question", "q", "--conclusion", "The lag is about 62 minutes", "--status", "likely", "--evidence", &format!("report.pdf#L{n}")]);
    assert!(at(2).1 == 0 && at(400).1 != 0, "{}", at(400).0);
    // A page of the web loses its own lines in the reading: they name no passage of the text that was read.
    let html: String = (1..=480).map(|i| format!("<p>{}</p>\n<!-- {i} -->\n", weeks(i).lines().last().unwrap())).collect();
    w.put("page.html", format!("<html><head><title>Wall</title></head><body>\n{html}</body></html>\n"));
    w.read_first("page.html");
    let (out, record) = w.backed("page.html#L4");
    assert!(record.contains("\nstatus: likely\n") && out.contains("line 4 cannot be found again"), "{out}");
    assert!(w.backed(&format!("{} [source: page.html]", quote(2))).1.contains("\nstatus: confirmed\n"));
}

#[test]
fn lib_27_lib_25_3_two_sessions_with_half_a_file_each_have_not_read_it_in_full() {
    let w = World::new();
    let text = weeks(60);
    let file = w.put("notes.md", &text);
    let half = text.len() / 2;
    let cut = half + text[half..].find('\n').unwrap() + 1;
    w.saw_read("a", &file, &text[..cut]);
    w.saw_read("b", &file, &text[cut..]);
    let out = w.likely(&["notes.md"]);
    assert!(out.contains("by more than one reader"), "{out}");
    w.saw_read("b", &file, &text[..cut]);
    w.confirmed(&["notes.md"]);
}

#[test]
fn lib_27_lines_of_a_source_record_are_not_lines_of_its_text() {
    let w = World::new();
    let id = w.capture("https://harbour.example/long", &weeks(480));
    w.read_first(&id);
    assert!(w.backed(&format!("{id}#L3")).1.contains("\nstatus: confirmed\n"));
    let (out, saved) = w.backed(&format!("projects/{}/sources/{}.md#L3", w.id, &id[2..]));
    assert!(saved.contains("\nstatus: likely\n") && out.contains("name the passage"), "{out}");
}

#[test]
fn lib_27_5_the_third_finding_on_a_source_read_in_part_asks_for_a_full_read() {
    let w = World::new();
    let part = w.capture("https://harbour.example/long", &weeks(480));
    w.read_first(&part);
    let first = w.backed(&format!("{part}#L3")).0;
    let claim = w.record("claims/lag.md", &format!("---\nstatement: \"It turned later.\"\nsources: [{}]\nquote: {}\n---\n", &part[2..], quote(7)));
    let second = w.backed(&format!("[source: {claim}#L1-L5]")).0;
    assert!(!first.contains("finding here that rests on") && !second.contains("finding here that rests on"), "{first}\n{second}");
    let (third, record) = w.backed(&format!("{part}#L5"));
    assert!(third.contains(&format!("This is the 3rd finding here that rests on {part}, which was not read in full: read all of it, `delphi library read {part}`\n")) && record.contains("\nstatus: confirmed\n"), "{third}");
    assert!(w.backed(&format!("{part}#L6")).0.contains("This is the 4th finding here"));
    // It stands in the way of nothing, and is silent once the source was read.
    w.read(&part);
    assert!(!w.backed(&format!("{part}#L6")).0.contains("finding here that rests on"));
}

#[test]
fn lib_27_6_a_finding_needs_a_foundation_and_its_other_pointers_are_checked_too() {
    let w = World::new();
    let tide = w.read_source("tide");
    let save = |options: &[&str]| w.run(&[&["finding", "save", "--question", "q", "--conclusion", "It is so", "--status", "confirmed"], options].concat());
    for options in [vec!["--corroborates", tide.as_str()], vec!["--evidence", &tide, "--corroborates", "s-nowhere"], vec!["--evidence", &tide, "--corroborates", "the harbour master"]] {
        let (out, code) = save(&options);
        assert!(code != 0 && !w.library(&format!("projects/{}/findings", w.id)).exists(), "{out}");
    }
    // Its words may stand in either, and in no other.
    let wall = w.capture("https://harbour.example/wall", "The wall was raised by 97 centimetres in the spring, and the engineers wrote that down for the harbour master and for the town.\n");
    w.read(&wall);
    let says = |options: &[&str]| w.run(&[&["finding", "save", "--question", "q", "--conclusion", "The wall was raised by 97 centimetres", "--status", "confirmed", "--evidence", &tide], options].concat()).1;
    assert!(says(&[]) != 0 && says(&["--corroborates", &wall]) == 0);
}

#[test]
fn lib_27_12_every_file_that_is_not_code_is_a_document() {
    let w = World::new();
    w.put("tide.eml", format!("From: a@harbour.example\r\nTo: b@harbour.example\r\nSubject: Tide\r\nContent-Type: text/plain\r\n\r\n{}", text_of("tide")));
    w.put("paper.tex", format!("\\section{{Tide}}\n{}", text_of("paper")));
    w.put("notes.harbour", text_of("notes"));
    w.put("MINUTES", text_of("minutes"));
    for file in ["tide.eml", "paper.tex", "notes.harbour", "MINUTES"] {
        let out = w.likely(&[file]);
        assert!(out.contains(&format!("{file} was not read far enough: unread; read it with `delphi library read '{file}'`")), "{out}");
        w.read(file);
        w.confirmed(&[file]);
        let text = std::fs::read_to_string(w.root.join("project").join(file)).unwrap();
        w.put(file, text.replace("two people", "ten people"));
        assert!(w.likely(&[file]).contains("the text has changed since it was read in full"), "{}", w.likely(&[file]));
    }
    // Code stays code, save where it is tagged as our research.
    for file in ["Makefile", "package.json", "tide.rs", "wall.toml", "run.sh", "look.css"] {
        w.put(file, "lag: 62\n");
        assert!(w.confirmed(&[&format!("{file}#L1")]).contains(LINES_SHOW), "{file}");
    }
    w.put("lag.py", "# The lag is 62.\n");
    w.confirmed(&["lag.py#L1"]);
    w.ok(&["library", "made", "lag.py", "--as", "work-output"]);
    w.confirmed(&["lag.py#L1"]);
    w.ok(&["library", "made", "lag.py", "--as", "research"]);
    for named in ["lag.py", "lag.py#L1"] {
        assert!(w.likely(&[named]).contains(OWN_NOTES), "{named}");
    }
}

// ---- what other rules say of it ----

#[test]
fn chk_20_7_a_statement_on_our_own_notes_alone_is_named() {
    let w = World::new();
    let tide = w.read_source("tide");
    w.record("claims/lag.md", &format!("---\nstatement: \"The tide turned later.\"\nsources: [{}]\n---\n", &tide[2..]));
    w.record("claims/bare.md", "---\nstatement: \"The tide turned later.\"\n---\n");
    w.put("memo.md", "The tide turned later.\n");
    w.ok(&["library", "made", "memo.md", "--as", "planning"]);
    let page = w.record("pages/one.md", &format!("# One\n\nThe tide turned later [{tide}].\n\nIt did so twice [c-lag].\n\nIt did so again [c-bare].\n\nAnd it stands here [source: memo.md#L1].\n\nBoth say so [c-bare] [{tide}].\n"));
    let page = w.library(&page);
    let out = w.ok(&["check", "sources", page.to_str().unwrap()]);
    assert!(out.contains("note: only our own notes: lines 7, 9.") && out.contains("2 statements rest only on our own notes"), "{out}");
}

#[test]
fn lib_17_lib_27_search_calls_a_claim_on_an_unread_source_a_lead() {
    let w = World::new();
    let gauge = w.source("gauge");
    w.record("claims/lag.md", &format!("---\nstatement: \"The gauge turned later.\"\nsources: [{}]\n---\n", &gauge[2..]));
    let out = w.ok(&["library", "search", "gauge turned later"]);
    assert!(out.contains(&format!("  a lead: its source was not read far enough: {gauge}\n")), "{out}");
    w.read(&gauge);
    assert!(!w.ok(&["library", "search", "gauge turned later"]).contains("a lead"));
}

#[test]
fn lib_26_lib_27_a_saved_document_of_the_project_is_on_the_map() {
    let w = World::new();
    w.put("notes.md", text_of("notes"));
    w.read("notes.md");
    let (_, finding) = w.save(&["notes.md#L1"]);
    let out = w.ok(&["library", "map", finding.to_str().unwrap()]);
    assert!(out.contains("1 file, 0 not read in full") || out.contains("and 1 file;"), "{out}");
    assert!(!out.contains("not held here: 1"), "{out}");
}

// ---- a second reading of how much is read ----

/// `n` weeks as JSON, a row on each line from the second, in which the fortieth row is the same as the fifth.
fn rows_of_json(n: usize) -> String {
    let rows: Vec<String> = (1..=n).map(|i| format!("  {}", 10_000 + if i == 40 { 5 } else { i })).collect();
    format!("[
{}
]
", rows.join(",
"))
}

#[test]
fn lib_27_a_named_line_that_cannot_be_found_again_is_not_forgotten() {
    let w = World::new();
    // A JSON file has one line before its first in the text that is kept: its lines are found by that, the same row twice or not.
    let text = rows_of_json(60);
    let log = w.put("log.json", &text);
    w.saw_read("s", &log, &text.lines().take(20).collect::<Vec<_>>().join("\n"));
    w.confirmed(&["log.json#L6-L7"]);
    w.confirmed(&["log.json#L6"]);
    let out = w.likely(&["log.json#L6-L7", "log.json#L41"]);
    assert!(out.contains("log.json was not read far enough") && out.contains("read the passage"), "{out}");
    // A row past the end of the text, beside one that was read.
    let id = w.capture("https://harbour.example/lags.csv", &std::iter::once("week,lag\n".to_string()).chain((1..=4_000).map(|i| format!("{i},{}\n", 50 + i))).collect::<String>());
    w.read_first(&id);
    let known = |p: &str| w.run(&["finding", "save", "--question", "q", "--conclusion", "It turns later", "--status", "confirmed", "--evidence", &format!("{id}#L2"), "--evidence", p]);
    assert!(known(&format!("{id}#L3")).0.contains("(confirmed, "));
    let (out, _) = known(&format!("{id}#L9000"));
    assert!(!out.contains("(confirmed, "), "{out}");
    // A work may name such a row too.
    let page = |rel: &str, row: usize| w.library(&w.record(rel, &format!("# One\n\nIt was so [{id}#L3] [{id}#L{row}].\n")));
    let sources = |file: &Path| w.ok(&["check", "sources", file.to_str().unwrap()]);
    assert!(!sources(&page("pages/a.md", 4)).contains("far enough"));
    let out = sources(&page("pages/b.md", 9_000));
    assert!(out.contains("line 9000 cannot be found again in its captured text"), "{out}");
    // A page of the web: the line is gone in the reading, and a quote that was read does not make up for it.
    let html: String = (1..=480).map(|i| format!("<p>{}</p>\n", weeks(i).lines().last().unwrap())).collect();
    w.put("page.html", format!("<html><head><title>Wall</title></head><body>\n{html}</body></html>\n"));
    w.read_first("page.html");
    for named in ["page.html#L4".to_string(), format!("{} [source: page.html#L4]", quote(2))] {
        let (out, record) = w.backed(&named);
        assert!(record.contains("\nstatus: likely\n") && out.contains("line 4 cannot be found again in its captured text: name a longer run of lines, or quote the words beside it and name no line"), "{out}");
    }
    assert!(w.backed(&format!("{} [source: page.html]", quote(2))).1.contains("\nstatus: confirmed\n"));
}

#[test]
fn lib_27_4_a_summary_is_never_enough_by_its_path_either() {
    let w = World::new();
    let text = text_of("abstract");
    let file = w.put("abstract.txt", &text);
    let out = w.ok(&["capture", "abstract.txt", "--summary-only"]);
    let id = out.lines().find_map(|l| l.strip_prefix("source: ")).unwrap().to_string();
    w.saw_read("s", &file, &text);
    for named in ["abstract.txt", "abstract.txt#L1", &id] {
        assert!(w.likely(&[named]).contains("only a summary"), "{named}");
        let (out, record) = w.backed(named);
        assert!(record.contains("\nstatus: likely\n") && out.contains("only a summary"), "{named}: {out}");
    }
    // A file with the text of a saved summary page.
    let text = text_of("page of a paper");
    w.capture("https://arxiv.org/abs/2401.00001", &text);
    let copy = w.put("copy.txt", &text);
    w.saw_read("s", &copy, &text);
    assert!(w.likely(&["copy.txt"]).contains("only a summary"));
    // It was a source by itself, read in full, before anyone saved that page.
    let text = text_of("page of another paper");
    let copy = w.put("second.txt", &text);
    w.saw_read("s", &copy, &text);
    w.confirmed(&["second.txt"]);
    w.capture("https://arxiv.org/abs/2401.00002", &text);
    assert!(w.likely(&["second.txt"]).contains("only a summary"));
}

#[test]
fn lib_27_cap_6_what_is_data_is_kept_in_the_record() {
    let w = World::new();
    let rows: String = std::iter::once("week,lag\n".to_string()).chain((1..=4_000).map(|i| format!("{i},{}\n", 50 + i))).collect();
    w.put("lags.csv", &rows);
    let taken = |file: &str, address: &str| w.ok(&["capture", file, "--address", address]).lines().find_map(|l| l.strip_prefix("source: ")).unwrap().to_string();
    // The address says nothing of what it is.
    let id = taken("lags.csv", "https://data.example/export?id=7");
    assert!(w.record_of(&id).contains("\ndata: yes\n") && w.record_of(&id).contains("\ncitable: yes\n"));
    w.read_first(&id);
    w.confirmed(&[&format!("{id}#L2")]);
    // Rows with one long description among them.
    w.put("told.csv", format!("The lag of the harbour tide behind the open coast in minutes for each week of the year\n{rows}"));
    let id = taken("told.csv", "https://data.example/export?id=8");
    assert!(w.record_of(&id).contains("\ncitable: yes\n"), "{}", w.record_of(&id));
    // The same rows under a page's name are no data, and an article in XML is read like any other text.
    w.put("lags.txt", &rows);
    let id = taken("lags.txt", "https://data.example/export?id=9");
    assert!(!w.record_of(&id).contains("\ndata: yes\n") && w.record_of(&id).contains("\ncitable: no\n"));
    w.put("act.xml", weeks(480));
    w.read_first("act.xml");
    w.likely(&["act.xml#L2"]);
}

#[test]
fn lib_27_a_finding_that_rests_on_no_outside_source_says_so() {
    let w = World::new();
    decide(&w, &["Boats land at the south quay"]);
    let id = w.capture("https://harbour.example/long", &weeks(480));
    w.read_first(&id);
    let marked = "Marked as only backing this up. If the finding would fall without it, name it with `--evidence`.";
    let outside = "Nothing this finding rests on is an outside source";
    let (out, record) = w.saved(&["--evidence", "D-1", "--corroborates", &format!("{id}#L3")]);
    assert!(record.contains("\nstatus: confirmed\n") && out.contains(marked) && out.contains(outside), "{out}");
    let (out, _) = w.backed(&format!("{id}#L3"));
    assert!(out.contains(marked) && !out.contains(outside), "{out}");
    let out = w.confirmed(&["D-1"]);
    assert!(!out.contains(marked) && !out.contains(outside), "{out}");
}

#[test]
fn lib_27_a_title_is_no_passage_and_the_words_taken_for_one_are_named() {
    let w = World::new();
    let text = format!("# Tidal lag in twelve estuaries\n\n{}", weeks(480));
    let id = w.capture("https://harbour.example/long", &text);
    w.read_first(&id);
    let (out, record) = w.backed(&format!("\"Tidal lag in twelve estuaries\" [{id}]"));
    assert!(record.contains("\nstatus: likely\n") && out.contains("the words quoted stand in its title"), "{out}");
    let (out, _) = w.backed(&format!("{} [{id}]", quote(2)));
    assert!(out.contains(&format!("Taken as its passage: {}.", quote(2))), "{out}");
    // The conclusion's words count for a source with none of its own beside it, and for no other.
    let tide = w.read_source("tide");
    let said = |corroborates: &str| w.run(&["finding", "save", "--question", "q", "--conclusion", &format!("The log says {}", quote(2)), "--status", "confirmed", "--evidence", &tide, "--corroborates", corroborates]).0;
    let out = said(&id);
    assert!(out.contains("(confirmed, ") && out.contains("Taken as its passage: "), "{out}");
    let out = said(&format!("{id}#L5"));
    assert!(out.contains("(confirmed, ") && !out.contains("Taken as its passage: "), "{out}");
}

#[test]
fn chk_20_lib_27_check_sources_sees_a_finding_as_the_save_did() {
    let w = World::new();
    let (part, other) = (w.capture("https://harbour.example/long", &weeks(480)), w.capture("https://harbour.example/other", &format!("Another log.\n{}", weeks(480))));
    w.read_first(&part);
    let sources = |out: &str| w.ok(&["check", "sources", w.saved_at(out).to_str().unwrap()]);
    let (out, _) = w.backed(&format!("{part}#L3"));
    let seen = sources(&out);
    assert!(seen.contains(&part) && !seen.contains("far enough"), "{seen}");
    let (out, _) = w.backed(&format!("{other}#L3"));
    let seen = sources(&out);
    assert!(seen.contains(&format!("note: {other} was not read far enough")), "{seen}");
    // A very long one, cited bare, with its passage in the conclusion.
    let long = w.capture("https://harbour.example/act", &weeks(4_000));
    w.read_first(&long);
    let out = w.ok(&["finding", "save", "--question", "q", "--conclusion", &format!("The log says {}", quote(2)), "--status", "confirmed", "--evidence", &long]);
    assert!(out.contains("(confirmed, ") && !sources(&out).contains("far enough"), "{out}");
}

#[test]
fn lib_27_lines_named_in_an_earlier_text_are_told_apart() {
    let w = World::new();
    let address = "https://harbour.example/tide";
    let id = w.capture(address, &text_of("tide"));
    w.read(&id);
    let memo = w.put("notes.txt", text_of("gauge"));
    w.read("notes.txt");
    let out = w.confirmed(&[&format!("{id}#L1"), "notes.txt#L1"]);
    let finding = w.saved_at(&out);
    let bytes = std::fs::read_to_string(&finding).unwrap();
    let check = || w.run(&["check", finding.to_str().unwrap()]).0;
    let earlier = |name: &str| format!("note: the lines of {name} were named in an earlier text of it");
    assert!(!check().contains("earlier text"), "{}", check());
    w.capture(address, &format!("A paragraph that came later.\n\n{}", text_of("tide")));
    w.read(&id);
    let out = check();
    assert!(out.contains(&earlier(&id)) && !out.contains(&earlier("notes.txt")), "{out}");
    std::fs::write(&memo, format!("A new line.\n{}", text_of("gauge"))).unwrap();
    w.read("notes.txt");
    assert!(check().contains(&earlier("notes.txt")), "{}", check());
    assert_eq!(std::fs::read_to_string(&finding).unwrap(), bytes);
}

#[test]
fn lib_27_a_text_that_was_cut_says_so_when_a_part_of_it_counts() {
    let w = World::new();
    let id = w.capture("https://harbour.example/long", &weeks(480));
    let record = w.library(&format!("projects/{}/sources/{}.md", w.id, &id[2..]));
    let text = std::fs::read_to_string(&record).unwrap();
    std::fs::write(&record, text.replacen("\nread: none\n", "\ncut: yes\nread: none\n", 1)).unwrap();
    w.read_first(&id);
    let (out, record) = w.backed(&format!("{id}#L3"));
    assert!(record.contains("\nstatus: confirmed\n") && out.contains("The text itself was cut when it was saved"), "{out}");
}

/// The command in an output that saves the full text, as arguments, with `file` where it leaves the file open.
fn full_text_command(out: &str, file: &str) -> Vec<String> {
    let line = out.split_once("save the full text with `delphi ").unwrap_or_else(|| panic!("{out}")).1.split_once('`').unwrap().0;
    line.split(' ').map(|a| if a == "<file>" { file.into() } else { a.trim_matches('\'').to_string() }).collect()
}

#[test]
fn lib_27_cap_1_the_command_given_for_a_marked_summary_leads_to_a_confirmed_finding() {
    let w = World::new();
    // A file of the project under one name, first the abstract and then all of it.
    let file = w.put("report.txt", text_of("abstract"));
    w.ok(&["capture", "report.txt", "--summary-only"]);
    let out = w.likely(&["report.txt"]);
    std::fs::write(&file, text_of("report")).unwrap();
    let command = full_text_command(&out, "");
    w.ok(&command.iter().map(String::as_str).collect::<Vec<_>>());
    w.read("report.txt");
    w.confirmed(&["report.txt"]);
    // A page that was handed over with its address.
    let page = w.root.join("outside/page.txt");
    std::fs::write(&page, text_of("page")).unwrap();
    let id = w.ok(&["capture", page.to_str().unwrap(), "--address", "https://harbour.example/page", "--summary-only"]).lines().find_map(|l| l.strip_prefix("source: ")).unwrap().to_string();
    let out = w.likely(&[&id]);
    std::fs::write(&page, text_of("whole page")).unwrap();
    let command = full_text_command(&out, page.to_str().unwrap());
    assert!(command.contains(&"https://harbour.example/page".to_string()), "{command:?}");
    w.ok(&command.iter().map(String::as_str).collect::<Vec<_>>());
    w.read(&id);
    w.confirmed(&[&id]);
}

#[test]
fn lib_27_4_a_summary_is_known_by_its_text_whichever_record_is_cited() {
    let w = World::new();
    let text = text_of("tide");
    let id = w.capture("https://harbour.example/tide", &text);
    w.read(&id);
    let finding = w.saved_at(&w.confirmed(&[&id]));
    let marked = w.capture("https://harbour.example/abstract", &text);
    w.ok(&["capture", w.root.join("outside/page.txt").to_str().unwrap(), "--address", "https://harbour.example/abstract", "--summary-only"]);
    let out = w.likely(&[&id]);
    assert!(out.contains(&format!("{id} was not read far enough: it is only a summary page")) && out.contains(&format!("{marked}, a record of the same text, says so")), "{out}");
    let sources = || w.ok(&["check", "sources", finding.to_str().unwrap()]);
    assert!(sources().contains(&format!("{id} holds only a summary")), "{}", sources());
    // The mark was wrong: the command is for the record that holds it.
    let command = full_text_command(&out, w.root.join("outside/page.txt").to_str().unwrap());
    w.ok(&command.iter().map(String::as_str).collect::<Vec<_>>());
    w.confirmed(&[&id]);
    assert!(!sources().contains("only a summary"));
}

#[test]
fn cap_6_lib_27_a_phrase_among_rows_of_data_refuses_nothing_and_a_page_under_a_datas_name_is_none() {
    let w = World::new();
    let rows: String = (1..=300).map(|i| format!("{i},{}\n", 50 + i)).collect();
    let taken = |name: &str, text: &str| {
        let file = w.root.join("outside").join(name);
        std::fs::write(&file, text).unwrap();
        let out = w.ok(&["capture", file.to_str().unwrap(), "--address", &format!("https://data.example/{name}")]);
        w.record_of(out.lines().find_map(|l| l.strip_prefix("source: ")).unwrap())
    };
    for (name, text) in [("lags.csv", format!("{rows}301,gauge no longer available\n")), ("errors.log", (1..=300).map(|i| format!("2026-12-01 10:{i} /srv/{i}.txt: does not exist\n")).collect())] {
        let record = taken(name, &text);
        assert!(record.contains("\ncitable: yes\n") && record.contains("\ndata: yes\n"), "{record}");
    }
    for (name, text) in [("robot.csv", "Verify you are human\nPress and hold\n".to_string()), ("gone.json", "404 page not found\n".into()), ("none.csv", "\n".into())] {
        let record = taken(name, &text);
        assert!(record.contains("\ncitable: no\n"), "{record}");
    }
    for (name, head) in [("export.csv", "<!DOCTYPE html>\n<html>"), ("export.log", "\n <HTML>")] {
        let record = taken(name, &format!("{head}<body>\n{rows}</body></html>\n"));
        assert!(record.contains("\ndata: no\n") && record.contains("\ncitable: no\n"), "{record}");
    }
}

#[test]
fn lib_27_words_taken_for_a_title_are_said_to_be_that() {
    let w = World::new();
    // Plain text whose lines are broken wherever they are full.
    let id = w.capture("https://harbour.example/wrapped", &format!("The harbour tide lags the gauge by an hour and\nmore in spring.\n{}", weeks(480)));
    w.read_first(&id);
    let out = w.backed(&format!("\"The harbour tide lags the gauge\" [{id}]")).0;
    assert!(out.contains("the words quoted stand in its title or in a first line that looks like one") && out.contains("name the line"), "{out}");
    assert!(w.backed(&format!("{id}#L1")).1.contains("\nstatus: confirmed\n"));
}

#[test]
fn lib_5_lib_27_what_a_finding_keeps_of_its_texts_is_found_by_no_search() {
    let w = World::new();
    let id = w.read_source("tide");
    let out = w.confirmed(&[&format!("{id}#L1")]);
    let record = std::fs::read_to_string(w.saved_at(&out)).unwrap();
    let digits = record.split_once("\nlines_of:\n").unwrap().1.lines().next().unwrap().trim_end_matches('"').rsplit_once(' ').unwrap().1.to_string();
    assert_eq!(digits.len(), 16);
    let hits = w.run(&["library", "search", &digits]).0;
    assert!(!hits.contains("findings/") && !hits.contains("sources/"), "{hits}");
}

impl World {
    /// Read a text that is known to be only a summary.
    fn read_abstract(&self, id: &str) {
        let out = self.ok(&["library", "read", id]);
        let word = out.split_once("Its word: ").unwrap().1.lines().next().unwrap().to_string();
        self.ok(&["library", "read", id, "--next", &word]);
    }

    /// The same command from another folder.
    fn from(&self, dir: &str, args: &[&str]) -> (String, i32) {
        let dir = self.root.join(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_delphi")).args(args).arg("--library").arg(self.root.join("library")).current_dir(dir).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").env_remove("XDG_CONFIG_HOME").output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap_or(-1))
    }
}

const SAVE: [&str; 7] = ["finding", "save", "--question", "When does it turn?", "--conclusion", "It turns later in the estuary", "--status"];

#[test]
fn lib_27_the_printed_command_leads_there_from_a_folder_below() {
    let w = World::new();
    w.put("docs/tide.md", text_of("tide"));
    let (out, _) = w.from("project/src", &[&SAVE[..], &["confirmed", "--evidence", "docs/tide.md"]].concat());
    assert!(out.contains("`delphi library read 'docs/tide.md'`"), "{out}");
    let (read, code) = w.from("project/src", &["library", "read", "docs/tide.md"]);
    let (made, code2) = w.from("project/src", &["library", "made", "docs/tide.md", "--as", "planning"]);
    assert!(code == 0 && code2 == 0, "SAVE {out}\nREAD {read}\nMADE {made}");
}

#[test]
fn lib_27_reads_of_one_session_at_once_all_count() {
    let mut lost = Vec::new();
    for round in 0..5 {
        let w = World::new();
        let text: String = (0..1200).map(|i| format!("In week {i} the tide in the estuary turned later than on the open coast.\n")).collect();
        let file = w.put("docs/weeks.md", &text);
        let lines: Vec<&str> = text.lines().collect();
        std::thread::scope(|s| {
            for part in lines.chunks(200) {
                let (w, file) = (&w, &file);
                s.spawn(move || w.saw_read("s", file, &part.join("\n")));
            }
        });
        let (out, _) = w.save(&["docs/weeks.md"]);
        if out.contains("Saved as likely") { lost.push(format!("round {round}: {}", out.lines().filter(|l| l.contains("read far enough")).collect::<String>())); }
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}

#[test]
fn lib_25_reads_of_a_saved_source_at_once_all_count() {
    let w = World::new();
    let text: String = (0..1200).map(|i| format!("In week {i} the tide in the estuary turned later than on the open coast.\n")).collect();
    let id = w.capture("https://harbour.example/weeks", &text);
    let file = w.library(&format!(".captures/{}.txt", sha256_hex(text.as_bytes())));
    let lines: Vec<&str> = text.lines().collect();
    std::thread::scope(|s| {
        for part in lines.chunks(200) {
            let (w, file) = (&w, &file);
            s.spawn(move || w.saw_read("s", file, &part.join("\n")));
        }
    });
    w.confirmed(&[&id]);
}

#[test]
fn lib_27_cap_1_a_mark_in_unfiled_can_be_taken_off_by_the_command_given() {
    let w = World::new();
    let page = w.root.join("outside/page.txt");
    std::fs::write(&page, text_of("page")).unwrap();
    let args = ["capture", page.to_str().unwrap(), "--address", "https://harbour.example/page"];
    let (out, code) = w.from("outside", &[&args[..], &["--summary-only"]].concat());
    assert_eq!(code, 0, "{out}");
    let id = w.capture("https://harbour.example/page", &text_of("page"));
    w.read(&id);
    let first = w.likely(&[&id]);
    w.ok(&[&args[..], &["--full-text"]].concat());
    let (again, _) = w.save(&[&id]);
    assert!(!again.contains("Saved as likely"), "FIRST {first}\nAGAIN {again}");
}

#[test]
fn lib_27_a_source_behind_a_record_of_unfiled_is_read_where_the_command_says() {
    let w = World::new();
    let page = w.root.join("outside/page.txt");
    std::fs::write(&page, text_of("page")).unwrap();
    let args = ["capture", page.to_str().unwrap(), "--address", "https://harbour.example/page"];
    let (out, code) = w.from("outside", &args);
    assert_eq!(code, 0, "{out}");
    let id = w.capture("https://harbour.example/page", &text_of("page"));
    let (saved, _) = w.from("outside", &[&SAVE[..], &["likely", "--evidence", &id]].concat());
    let path = w.saved_at(&saved);
    let rel = path.strip_prefix(w.root.join("library").canonicalize().unwrap()).unwrap().to_str().unwrap().to_string();
    let evidence = format!("[source: {rel}#L1-L3]");
    let first = w.likely(&[&evidence]);
    w.read(&id);
    let (again, _) = w.save(&[&evidence]);
    assert!(!again.contains("Saved as likely"), "FIRST {first}\nAGAIN {again}");
}

#[test]
fn lib_27_a_document_this_finding_does_not_name_is_not_spoken_of() {
    let w = World::new();
    let old = w.put("docs/old.md", text_of("old"));
    w.save(&["docs/old.md"]);
    std::fs::write(&old, text_of("older")).unwrap();
    let before = all_in(&w.library(&format!("projects/{}/sources", w.id)));
    let (out, _) = w.save(&["docs/new.md"].map(|f| { w.put(f, text_of("new")); f }));
    let after = all_in(&w.library(&format!("projects/{}/sources", w.id)));
    let changed: Vec<_> = before.iter().filter(|b| !after.contains(b)).map(|b| &b.0).collect();
    assert!(!out.contains("docs/old.md") && changed.is_empty(), "{changed:?}\n{out}");
}

#[test]
fn lib_27_a_file_with_a_byte_mark_that_the_host_returned_whole_is_read_in_full() {
    let w = World::new();
    let file = w.put("bom.md", format!("\u{feff}{}", text_of("bom")));
    w.saw_read("s", &file, &text_of("bom"));
    w.confirmed(&["bom.md"]);
}

/// Two pages, the second one blank, as a printed report has them.
fn pdf_with_a_blank_page(line: &str) -> Vec<u8> {
    let content = format!("BT /F1 12 Tf 72 700 Td ({line}) Tj ET");
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Resources << >> >>".to_string(),
    ];
    let (mut out, mut at) = (b"%PDF-1.7\n".to_vec(), Vec::new());
    for (i, body) in objs.iter().enumerate() {
        at.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    at.iter().for_each(|o| out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes()));
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

#[test]
fn lib_27_a_report_with_a_blank_page_can_be_read_in_full() {
    let w = World::new();
    w.put("report.pdf", pdf_with_a_blank_page("The tide in the estuary turns later than on the open coast, by 62 minutes."));
    let out = w.ok(&["library", "read", "report.pdf"]);
    let word = out.split_once("Its word: ").unwrap().1.lines().next().unwrap().to_string();
    let read = w.ok(&["library", "read", "report.pdf", "--next", &word]);
    let (saved, _) = w.save(&["report.pdf"]);
    assert!(!saved.contains("Saved as likely"), "READ {read}\nSAVE {saved}");
}

#[test]
fn lib_27_a_file_whose_text_cannot_be_kept_is_not_handed_out_as_it_was() {
    let w = World::new();
    let file = w.put("docs/plan.md", text_of("tide"));
    w.read("docs/plan.md");
    let read = || w.run(&["library", "read", "docs/plan.md"]);
    for (text, why) in [(&b"\n---\n"[..], "the stored text is empty"), (b"The tide \xe9t\xe9 turned.\n", "nothing was read")] {
        std::fs::write(&file, text).unwrap();
        let (out, code) = read();
        assert!(code != 0 && out.contains("docs/plan.md") && out.contains(why) && !out.contains("In the estuary"), "{code} {out}");
    }
    // A file that was never saved says what is wrong with it too.
    w.put("latin.txt", b"The tide \xe9t\xe9 turned.\n");
    let (out, code) = w.run(&["library", "read", "latin.txt"]);
    assert!(code != 0 && out.contains("cannot be kept") && !out.contains("capture it"), "{out}");
}

#[test]
fn lib_27_the_way_to_an_arxiv_paper_is_through_its_pdf_file() {
    let w = World::new();
    let id = w.capture("https://arxiv.org/abs/3101.00007v2", &text_of("abstract"));
    w.read_abstract(&id);
    let out = w.likely(&[&id]);
    assert!(out.contains("save the full text from the PDF at https://arxiv.org/pdf/3101.00007v2: download it, then run `delphi capture <file> --address https://arxiv.org/pdf/3101.00007v2`"), "{out}");
    // It leads there.
    let pdf = w.root.join("outside/paper.pdf");
    std::fs::write(&pdf, pdf_with_a_blank_page("The tide in the estuary turns later than on the open coast, by 62 minutes.")).unwrap();
    let full = w.ok(&["capture", pdf.to_str().unwrap(), "--address", "https://arxiv.org/pdf/3101.00007v2"]).split_once("source: ").unwrap().1.lines().next().unwrap().to_string();
    w.read(&full);
    w.confirmed(&[&id]);
}

#[test]
fn lib_27_what_delphi_fetched_itself_is_not_ours_though_a_session_has_a_copy() {
    for (handed_over, ours) in [("", false), ("handed_over: yes\n", true)] {
        let w = World::new();
        let text = text_of("tide");
        let sha = sha256_hex(text.as_bytes());
        w.put("copy.md", &text);
        w.ok(&["library", "made", "copy.md", "--as", "research"]);
        std::fs::create_dir_all(w.library(".captures")).unwrap();
        std::fs::write(w.library(&format!(".captures/{sha}.txt")), &text).unwrap();
        w.record("sources/tide.md", &format!("---\ntitle: \"The tide\"\naddress: \"https://harbour.example/tide\"\ncaptured: 2026-12-01T10:00:00Z\nsha256: {sha}\nreader: html\n{handed_over}citable: yes\nread_full: \"2026-12-02T10:00:00Z; text {}\"\n---\n", &sha[..16]));
        let (out, _) = w.save(&["s-tide"]);
        assert_eq!(out.contains("Saved as likely"), ours, "{out}");
    }
}

#[test]
fn lib_27_of_two_records_of_one_text_the_one_read_in_full_counts() {
    let w = World::new();
    let text = text_of("tide");
    let ids = ["a", "b", "c"].map(|n| w.capture(&format!("https://harbour.example/{n}"), &text));
    w.put("tide.md", &text);
    let first = ids.iter().min().unwrap();
    let read = ids.iter().find(|id| *id != first).unwrap();
    w.read(read);
    let out = w.confirmed(&["tide.md"]);
    assert!(!out.contains("far enough"), "{out}");
    w.confirmed(&[first]);
}

#[test]
fn lib_29_code_that_is_work_output_is_not_said_to_rest_on_nothing() {
    let w = World::new();
    for (file, tag, says) in [("lag.py", "work-output", false), ("lag.py", "research", true), ("memo.md", "work-output", true)] {
        w.put(file, "The lag is 62 minutes.\n");
        assert_eq!(w.ok(&["library", "made", file, "--as", tag]).contains(NO_SOURCE), says, "{file} {tag}");
    }
}

#[test]
fn lib_26_a_file_is_found_by_its_path_and_a_page_is_checked_in_its_project() {
    let w = World::in_git();
    w.put("docs/tide.md", text_of("tide"));
    w.read("docs/tide.md");
    w.record("pages/tide.md", "---\ntitle: \"The tide\"\n---\nIt turned later [source: docs/tide.md]. The lag is 62 [source: src/tide.rs#L1-L2].\n");
    let out = w.ok(&["library", "map", "docs/tide.md"]);
    assert!(out.contains("pages that rest on it: 1") && out.contains("how far read: in full") && !out.contains("(check: failed"), "{out}");
    // One of ours is a work, also when it was read as a source.
    w.put("memo.md", "It turned later [source: docs/tide.md].\n");
    w.ok(&["library", "read", "memo.md"]);
    w.ok(&["library", "made", "memo.md", "--as", "research"]);
    assert!(w.ok(&["library", "map", "memo.md"]).contains("behind it"), "{}", w.ok(&["library", "map", "memo.md"]));
}

#[test]
fn lib_29_a_moved_file_keeps_what_it_is_for() {
    let w = World::new();
    w.put("old.md", text_of("tide"));
    w.ok(&["library", "made", "old.md", "--as", "research", "--for", "the harbour board"]);
    std::fs::rename(w.root.join("project/old.md"), w.root.join("project/new.md")).unwrap();
    w.ok(&["library", "made", "new.md", "--as", "planning"]);
    assert!(w.list().contains("- new.md | planning | the harbour board | ") && !w.list().contains("old.md"), "{}", w.list());
}

#[test]
fn cap_12_a_record_that_lost_its_fields_is_not_written_over() {
    let w = World::new();
    let id = w.source("tide");
    let record = w.library(&format!("projects/{}/sources/{}.md", w.id, &id[2..]));
    let mine = "What I noted by hand about the tide.\n";
    std::fs::write(&record, mine).unwrap();
    let page = w.root.join("outside/page.txt");
    let (out, code) = w.run(&["capture", page.to_str().unwrap(), "--address", "https://harbour.example/tide"]);
    assert!(code != 0 && out.contains("it was left as it is"), "{out}");
    assert_eq!(std::fs::read_to_string(&record).unwrap(), mine);
}

#[test]
fn lib_25_a_part_of_one_long_line_is_no_line_read() {
    let w = World::new();
    let id = w.capture("https://harbour.example/line", &format!("{}\n", "The tide turned later in the estuary. ".repeat(900)));
    let out = w.ok(&["library", "read", &id]);
    let word = out.split_once("Its word: ").unwrap().1.lines().next().unwrap().to_string();
    let out = w.ok(&["library", "read", &id, "--next", &word]);
    let record = std::fs::read_to_string(w.library(&format!("projects/{}/sources/{}.md", w.id, &id[2..]))).unwrap();
    assert!(record.contains("\nread: none\n") && !record.contains("read_part"), "{out}\n{record}");
}

#[test]
fn lib_27_a_file_whose_name_begins_like_an_id_is_that_file() {
    let w = World::new();
    w.put("c-api/client.c", "int lag = 62;\n");
    w.put("s-report.md", text_of("tide"));
    w.read("s-report.md");
    w.confirmed(&["c-api/client.c#L1", "[source: s-report.md]"]);
}

#[test]
fn lib_27_9_a_page_that_was_refused_is_no_full_text_of_a_paper() {
    let w = World::new();
    let id = w.capture("https://arxiv.org/abs/3101.00007v2", &text_of("abstract"));
    let refused = w.capture("https://arxiv.org/pdf/3101.00007v2", "[Home](/)\n[News](/news)\n[About](/about)\nMenu\nLogin\n");
    w.read(&refused);
    assert!(w.likely(&[&id]).contains("only a summary page"));
}

#[test]
fn lib_29_a_saved_text_of_ours_is_judged_by_its_own_digits() {
    let w = World::new();
    let tide = w.read_source("tide");
    let file = w.put("memo.md", "It turned later in the estuary each week.\n");
    let id = w.ok(&["capture", "memo.md"]).split_once("source: ").unwrap().1.lines().next().unwrap().to_string();
    w.read(&id);
    w.ok(&["library", "made", "memo.md", "--as", "research"]);
    std::fs::write(&file, format!("It turned later than before [{tide}].\n")).unwrap();
    w.ok(&["library", "made", "memo.md", "--as", "research", "--from", &tide]);
    // The text that was saved named no source.
    w.likely(&[&id]);
    w.confirmed(&["memo.md"]);
}

#[test]
fn chk_4_a_source_named_in_a_pointer_is_compared() {
    let w = World::new();
    let id = w.read_source("tide");
    let check = |evidence: &str| {
        let rel = w.finding("lag", "likely", &[evidence]);
        let path = w.library(&rel);
        std::fs::write(&path, std::fs::read_to_string(&path).unwrap().replace("The lag turns later", "The lag is \\\"ninety whole minutes long\\\"")).unwrap();
        w.run(&["check", path.to_str().unwrap()]).0
    };
    let (plain, pointed) = (check(&format!("[{id}]")), check(&format!("[source: {id}]")));
    let failed = "CHK-4 failed: the quotation is in nothing the finding cites";
    assert!(plain.contains(failed) && pointed.contains(failed), "{plain}\n{pointed}");
}

#[test]
fn lib_27_a_source_named_under_ruled_out_must_be_read_too_and_the_map_shows_the_finding_under_it() {
    let w = World::new();
    let (tide, gauge) = (w.read_source("tide"), w.source("gauge"));
    let ruled = format!("The wind causes it: {gauge}");
    let (out, record) = w.saved(&["--evidence", &tide, "--ruled-out", &ruled]);
    assert!(record.contains("\nstatus: likely\n") && out.contains(&format!("- {gauge} was not read far enough: unread")), "{out}\n{record}");
    w.read(&gauge);
    let (out, record) = w.saved(&["--evidence", &tide, "--ruled-out", &ruled]);
    assert!(record.contains("\nstatus: confirmed\n") && !out.contains("Saved as likely"), "{out}\n{record}");
    let map = w.ok(&["library", "map", &gauge]);
    assert!(map.contains("findings that rest on it: 2"), "{map}");
}

#[test]
fn cap_6_a_plan_in_short_bullets_and_a_text_with_no_spaces_can_be_cited_once_read() {
    let w = World::new();
    let plan: String = (1..=30).map(|i| format!("- tide {i}\n")).collect();
    w.put("plan.md", &plan);
    w.read("plan.md");
    w.confirmed(&["plan.md#L1"]);
    let jp: String = (1..=30).map(|i| format!("満潮は{i}分遅れる。\n")).collect();
    w.put("jp.txt", &jp);
    w.read("jp.txt");
    w.confirmed(&["jp.txt#L1"]);
}

#[test]
fn cap_6_a_refused_web_page_of_the_same_text_does_not_keep_the_file_from_being_cited() {
    let w = World::new();
    let plan: String = (1..=30).map(|i| format!("- tide {i}\n")).collect();
    let page = w.put("outside/page.txt", &plan);
    let said = w.ok(&["capture", page.to_str().unwrap(), "--address", "https://harbour.example/plan", "--http-status", "404"]);
    assert!(said.contains("citable: no"), "{said}");
    w.put("plan.md", &plan);
    w.read("plan.md");
    w.confirmed(&["plan.md#L1"]);
}

#[test]
fn cap_6_a_record_an_older_rule_refused_for_want_of_running_text_is_judged_again() {
    let w = World::new();
    let plan: String = (1..=30).map(|i| format!("- tide {i}\n")).collect();
    let file = w.put("plan.md", &plan);
    let said = w.ok(&["capture", file.to_str().unwrap()]);
    let id = said.split_once("source: ").unwrap().1.lines().next().unwrap().to_string();
    let record = w.library(&format!("projects/{}/sources/{}.md", w.id, &id[2..]));
    let text = std::fs::read_to_string(&record).unwrap();
    assert!(text.contains("citable: yes\n"), "{text}");
    std::fs::write(&record, text.replace("citable: yes\n", "citable: no\nreason: \"the text is only navigation (links, menus and repeated lines)\"\n")).unwrap();
    w.read("plan.md");
    w.confirmed(&["plan.md#L1"]);
}

#[test]
fn cap_6_what_it_refuses_still_holds_for_a_project_file() {
    let w = World::new();
    w.put("blank.txt", "\n \n\n");
    assert!(w.likely(&["blank.txt#L1"]).contains("blank.txt"));
    let banner = "Subscribe to continue reading.\n".repeat(20);
    w.put("wall.txt", &banner);
    w.read("wall.txt");
    let out = w.likely(&["wall.txt#L1"]);
    assert!(out.contains("not citable"), "{out}");
    // A web page saved under a plain name is not judged as a file of the project is.
    let page: String = std::iter::once("<html>\n".to_string()).chain((1..=30).map(|i| format!("<li>tide {i}</li>\n"))).collect();
    w.put("saved.html", &page);
    w.read("saved.html");
    assert!(w.likely(&["saved.html#L1"]).contains("not citable"));
}

#[test]
fn lib_29_12_a_listed_memo_renamed_and_then_changed_gets_the_line_and_names_the_listed_file_as_gone() {
    let w = World::new();
    w.write("memo.md", &text_of("memo"));
    w.ok(&["library", "made", "memo.md", "--as", "research", "--for", "the tide memo"]);
    let at = |rel: &str| w.root.join("project").join(rel);
    std::fs::rename(at("memo.md"), at("final.md")).unwrap();
    std::fs::write(at("final.md"), format!("{}One more line, written by hand.\n", text_of("memo"))).unwrap();
    let out = w.likely(&["final.md#L1"]);
    assert!(out.contains(NOT_KNOWN) && out.contains("Listed files that are gone: memo.md"), "{out}");
    // Not named when nothing listed is gone.
    let w = World::new();
    w.write("other.md", &text_of("other"));
    let out = w.likely(&["other.md#L1"]);
    assert!(!out.contains("Listed files that are gone"), "{out}");
}

#[test]
fn lib_29_13_one_entry_cut_short_is_named_and_a_line_of_the_operators_with_no_bar_changes_nothing() {
    let w = World::new();
    let tide = w.read_source("tide");
    w.put("listed.md", format!("{}[{tide}]\n", text_of("listed")));
    w.ok(&["library", "made", "listed.md", "--as", "research"]);
    w.put("other.md", text_of("other"));
    w.read("other.md");
    let path = w.library(&format!("projects/{}/made.md", w.id));
    let text = std::fs::read_to_string(&path).unwrap();
    // A line of the operator's own, with no `|`.
    std::fs::write(&path, format!("{text}\nThe tide memos are the ones to keep.\n")).unwrap();
    w.confirmed(&["other.md#L1"]);
    // An entry that is cut short.
    std::fs::write(&path, format!("{text}- cut.md | resea\n")).unwrap();
    let out = w.likely(&["other.md#L1"]);
    assert!(out.contains("cannot be read") && out.contains("made.md"), "{out}");
}

#[test]
fn cap_6_a_page_under_a_plain_name_and_a_text_outside_the_project_keep_the_strict_test() {
    let w = World::new();
    // A web page kept as .txt: refused at capture, by `source` and in a finding.
    let page: String = std::iter::once("<!doctype html>\n".to_string()).chain((1..=10).map(|_| "Home\nAbout\nMenu\n".to_string())).collect();
    let file = w.put("page.txt", &page);
    let said = w.ok(&["capture", file.to_str().unwrap()]);
    assert!(said.contains("citable: no"), "{said}");
    let id = said.split_once("source: ").unwrap().1.lines().next().unwrap().to_string();
    w.read(&id);
    let out = w.likely(&["page.txt#L1"]);
    assert!(out.contains("not citable") && !out.contains("unread"), "{out}");
    assert!(w.run(&["finding", "save", "--question", "q", "--conclusion", "It is so", "--status", "confirmed", "--evidence", &id]).1 != 0);
    // Short lines in a file that is not of the project.
    let plan: String = (1..=30).map(|i| format!("- tide {i}\n")).collect();
    let outside = w.root.join("outside/plan.md");
    std::fs::write(&outside, &plan).unwrap();
    let said = w.ok(&["capture", outside.to_str().unwrap()]);
    assert!(said.contains("citable: no"), "{said}");
    let id = said.split_once("source: ").unwrap().1.lines().next().unwrap().to_string();
    w.read(&id);
    assert!(w.run(&["finding", "save", "--question", "q", "--conclusion", "It is so", "--status", "confirmed", "--evidence", &id]).1 != 0);
}

#[test]
fn cap_6_a_plan_of_the_project_confirms_also_when_captured_by_hand_and_from_a_subfolder() {
    let w = World::new();
    let plan: String = (1..=30).map(|i| format!("- tide {i}\n")).collect();
    w.put("plan.md", &plan);
    let said = w.ok(&["capture", "plan.md"]);
    assert!(said.contains("citable: yes"), "{said}");
    w.read("plan.md");
    w.confirmed(&["plan.md#L1"]);
    w.put("sub/deep.md", plan.replace("tide", "wall"));
    let said = w.ok_in("sub", &["capture", "deep.md"]);
    assert!(said.contains("citable: yes"), "{said}");
    w.read("sub/deep.md");
    w.confirmed(&["sub/deep.md#L1"]);
}

#[test]
fn cap_6_a_menu_page_outside_the_project_is_refused_by_command_and_by_hook() {
    let w = World::new();
    let menu: String = "Home\nAbout\nMenu\nNews\nTides\nMaps\nShop\nHelp\nLogin\nSearch\nSubscribe to continue reading\n".into();
    let file = w.root.join("outside/menu.txt");
    std::fs::write(&file, &menu).unwrap();
    let said = w.ok(&["capture", file.to_str().unwrap()]);
    assert!(said.contains("citable: no"), "{said}");
    let id = said.split_once("source: ").unwrap().1.lines().next().unwrap().to_string();
    w.read(&id);
    let (out, code) = w.run(&["finding", "save", "--question", "q", "--conclusion", "It is so", "--status", "confirmed", "--evidence", &id]);
    assert!(code != 0 && out.contains("cannot be cited"), "{out}");
    let by_hook = w.root.join("outside/menu2.txt");
    std::fs::write(&by_hook, &menu).unwrap();
    let input = json!({"session_id": "m", "cwd": w.root.join("project"), "model": "claude-x", "hook_event_name": "PostToolUse", "tool_name": "Read", "tool_input": {"file_path": by_hook}, "tool_response": {"type": "text", "file": {"filePath": by_hook, "content": menu, "numLines": 11, "startLine": 1, "totalLines": 11}}});
    let (out, code) = w.run_with(&["capture", "--hook", "post-tool", "--host", "claude-code"], &input.to_string());
    assert!(code == 0 && out.contains("not citable"), "{out}");
}

#[test]
fn cap_6_a_web_page_saved_under_a_plain_name_is_refused_whatever_the_name() {
    for name in ["saved.txt", "saved.csv", "saved.md"] {
        let w = World::new();
        let page: String = std::iter::once("<html>\n".to_string()).chain((1..=30).map(|i| format!("<li>tide {i}</li>\n"))).collect();
        w.put(name, &page);
        w.read(name);
        let out = w.likely(&[&format!("{name}#L1")]);
        // Read to the end, so that what refuses it is that it cannot be cited, and not that it is unread.
        assert!(out.contains("not citable") && !out.contains("unread"), "{name}: {out}");
    }
}

#[test]
fn cap_6_what_the_hook_saw_whole_of_a_file_that_cannot_be_cited_is_not_confirmed() {
    let w = World::new();
    let wall = "Subscribe to continue reading.\n".repeat(20);
    let file = w.put("wall.txt", &wall);
    w.saw_read("h", &file, &wall);
    let page = w.record("pages/wall.md", "# Wall\n\nThe wall says so [source: wall.txt#L1].\n");
    let out = w.ok(&["check", "sources", w.library(&page).to_str().unwrap()]);
    assert!(out.contains("wall.txt") && out.contains("not citable"), "{out}");
}

#[test]
fn cap_6_the_files_own_record_is_tried_when_a_refused_page_of_the_text_was_read_in_full() {
    let w = World::new();
    let plan: String = (1..=30).map(|i| format!("- tide {i}\n")).collect();
    let page = w.put("outside/page.txt", &plan);
    let said = w.ok(&["capture", page.to_str().unwrap(), "--address", "https://harbour.example/plan", "--http-status", "404"]);
    let web = said.split_once("source: ").unwrap().1.lines().next().unwrap().to_string();
    w.read(&web);
    w.put("plan.md", &plan);
    let (out, _) = w.save(&["plan.md#L1"]);
    assert!(!out.contains("changed since"), "{out}");
    w.read("plan.md");
    w.confirmed(&["plan.md#L1"]);
}

#[test]
fn cap_6_a_plan_of_project_a_read_first_from_project_b_confirms_in_a() {
    let w = World::new();
    let other = w.root.join("alpha");
    std::fs::create_dir_all(&other).unwrap();
    let run_in_b = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
        for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "COPILOT_CLI", "COPILOT_AGENT_SESSION_ID", "ANTIGRAVITY_CONVERSATION_ID", "DELPHI_NEXT_HOME", "XDG_CONFIG_HOME"] {
            c.env_remove(k);
        }
        let o = c.args(args).arg("--library").arg(w.root.join("library")).current_dir(&other).env("HOME", "/nonexistent-delphi-home").output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "{args:?}: {out}");
        out
    };
    run_in_b(&["project", "start", "--name", "Alpha", "--json"]);
    let plan: String = (1..=30).map(|i| format!("- tide {i}\n")).collect();
    let file = w.put("plan.md", &plan);
    // Project B reads project A's plan first: saved in B's part with `own_file: no`.
    let said = run_in_b(&["capture", file.to_str().unwrap()]);
    let id = said.split_once("source: ").unwrap().1.lines().next().unwrap().to_string();
    let mut read_b = run_in_b(&["library", "read", &id]);
    while let Some((_, word)) = read_b.split_once("Its word: ") {
        let word = word.lines().next().unwrap().to_string();
        read_b = run_in_b(&["library", "read", &id, "--next", &word]);
    }
    // Project A's own hook read confirms the finding even before A has its own record.
    w.saw_read("a", &file, &plan);
    w.confirmed(&["plan.md#L1"]);
    // Also when both projects hold read-in-full records with the file's own id.
    w.read("plan.md");
    w.confirmed(&["plan.md#L1"]);
}

#[test]
fn cap_6_a_web_page_kept_as_csv_seen_whole_by_hook_is_noted_by_check_sources() {
    let w = World::new();
    let page: String = std::iter::once("<html>\n".to_string()).chain((1..=30).map(|i| format!("<li>tide {i}</li>\n"))).collect();
    let file = w.put("saved.csv", &page);
    w.saw_read("h", &file, &page);
    let work = w.record("pages/page.md", "# Page\n\nThe page says so [source: saved.csv#L1].\n");
    let out = w.ok(&["check", "sources", w.library(&work).to_str().unwrap()]);
    assert!(out.contains("saved.csv") && out.contains("not citable"), "{out}");
}

#[test]
fn cap_6_a_file_with_no_record_seen_in_part_by_hook_is_checked_as_citable() {
    let w = World::new();
    let wall: String = (1..=20).map(|i| format!("Subscribe to continue reading, item {i}.\n")).collect();
    let file = w.put("wall.csv", &wall);
    w.saw_read("h", &file, "Subscribe to continue reading, item 1.");
    let work = w.record("pages/wall.md", "# Wall\n\nThe wall says so [source: wall.csv#L1].\n");
    let out = w.ok(&["check", "sources", w.library(&work).to_str().unwrap()]);
    assert!(out.contains("wall.csv") && out.contains("not citable"), "{out}");
}

#[test]
fn lib_25_reading_a_source_keeps_the_second_line_of_a_note_in_its_record() {
    let w = World::new();
    let id = w.source("tide");
    let path = w.library(&format!("projects/{}/sources/{}.md", w.id, &id[2..]));
    let text = std::fs::read_to_string(&path).unwrap();
    // At the end of the front matter, where a person adds a line.
    let edited = text.replacen("\n---\n", "\n# Maya rang the harbour office on 3 December,\n  and the second gauge was broken.\n---\n", 1);
    std::fs::write(&path, &edited).unwrap();
    w.read(&id);
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.contains("# Maya rang the harbour office") && after.contains("  and the second gauge was broken."), "before:\n{edited}\nafter:\n{after}");
}

#[test]
fn lib_25_writing_a_record_back_keeps_every_line_a_person_wrote_in_order() {
    let w = World::new();
    let id = w.source("tide");
    let path = w.library(&format!("projects/{}/sources/{}.md", w.id, &id[2..]));
    let text = std::fs::read_to_string(&path).unwrap();
    let theirs = [
        "  indented note right after read",
        "",
        "# Maya rang the harbour office on 3 December,",
        "and the second gauge was broken.",
        "harbour_office: \"south quay\"",
        "gauges:",
        "  - north pier",
        "  - south pier",
        "",
    ];
    let added = format!("\n{}\n---\n", theirs.join("\n"));
    let edited = text.replacen("\n---\n", &added, 1);
    assert_ne!(edited, text);
    std::fs::write(&path, &edited).unwrap();
    w.read(&id);
    let after = std::fs::read_to_string(&path).unwrap();
    let head: Vec<&str> = after.lines().skip(1).take_while(|l| *l != "---").collect();
    let mut pos = 0;
    for want in theirs {
        let found = head[pos..].iter().position(|l| *l == want);
        assert!(found.is_some(), "missing {want:?} after line {pos} in:\n{after}");
        pos += found.unwrap() + 1;
    }
}

#[test]
fn lib_25_a_bullet_under_read_stays_out_of_the_list_above() {
    let w = World::new();
    let id = w.source("tide");
    let path = w.library(&format!("projects/{}/sources/{}.md", w.id, &id[2..]));
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replacen("\n---\n", "\n  - ask Maya about the gauge\n---\n", 1)).unwrap();
    w.read(&id);
    let after = std::fs::read_to_string(&path).unwrap();
    let captures = delphi_next::frontmatter::split(&after).0.list("captures");
    assert!(captures.len() == 1 && after.contains("  - ask Maya about the gauge\n"), "{captures:?}\n{after}");
}
