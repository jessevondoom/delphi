//! Contract tests for a reader's reply on file (CHK-18), and for what `check` may write (CHK-1).

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "fixtures/ask/stand_in.rs"]
mod stand_in;

const LIMIT: &str = "Code cannot tell who wrote a reply, or whether it is right.";
const NONE: &str = "No reader's reply is on file for this text.";
const HELD: &str = "A reader's reply is on file for this text.";
const CHANGED: &str = "The text has changed since the reader's reply on file.";

struct World {
    _temp: tempfile::TempDir,
    project: PathBuf,
    home: PathBuf,
    library: PathBuf,
}

impl World {
    /// A project with a source file and a work whose one pointer and quote are right.
    fn new() -> World {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let w = World { project: root.join("project"), home: root.join("home"), library: root.join("library"), _temp: temp };
        for dir in [&w.project, &w.home, &w.library] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(w.home.join("config.toml"), format!("library = {:?}\n", w.library.display().to_string())).unwrap();
        w.write("tide.md", "The harbour tide lags by sixty two minutes.\nThe quay is dry at noon.\n");
        w.write("work.md", "The tide is late [source: tide.md#L1-L1] \"lags by sixty two minutes\".\n");
        assert_eq!(w.run(&["project", "start", "--name", "Harbour"]).1, 0);
        w
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.project.join(name), text).unwrap();
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let out = Command::new(env!("CARGO_BIN_EXE_delphi")).args(args).arg("--home").arg(&self.home).current_dir(&self.project).env("HOME", "/nonexistent-delphi-home").env_remove("XDG_CONFIG_HOME").env_remove("DELPHI_NEXT_HOME").output().unwrap();
        (String::from_utf8_lossy(&out.stdout).into_owned(), out.status.code().unwrap_or(-1))
    }

    /// The fingerprint `check` prints for a file.
    fn print(&self, file: &str) -> String {
        let (out, code) = self.run(&["check", file]);
        assert_eq!(code, 0, "{out}");
        out.split_once("Fingerprint: ").expect(&out).1[..16].to_string()
    }

    fn reply(&self, print: &str, body: &str) -> (String, i32) {
        self.write("reply.md", &format!("Read: {print}\n{body}\n"));
        self.run(&["check", "reply", "reply.md", "--of", "work.md"])
    }

    /// The replies on file, each with the folder it lies in.
    fn filed(&self) -> Vec<(String, String)> {
        let reply = |(p, text): (PathBuf, Vec<u8>)| p.to_string_lossy().ends_with("-reply.md").then(|| (p.parent().unwrap().file_name().unwrap().to_string_lossy().into_owned(), String::from_utf8(text).unwrap()));
        tree(&self.library).into_iter().filter_map(reply).collect()
    }
}

fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out: Vec<(PathBuf, Vec<u8>)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().path())
        .flat_map(|p| if p.is_dir() { tree(&p) } else { vec![(p.clone(), std::fs::read(&p).unwrap())] })
        .collect();
    out.sort();
    out
}

#[test]
fn chk_18_three_lines_and_same_exit() {
    let w = World::new();
    let same = |out: &str, code: i32, line: &str| {
        assert!(code == 0 && out.contains(line) && out.contains(LIMIT), "{out}");
        assert_eq!([NONE, HELD, CHANGED].iter().filter(|l| out.contains(**l)).count(), 1, "{out}");
        assert!(out.contains("verdict: ok: 0 failed, 0 noted, 1 checked"), "the verdict stays: {out}");
        assert_eq!(out.contains("Skill: `fresh-read`"), line != HELD, "{out}");
    };
    let (out, code) = w.run(&["check", "work.md"]);
    same(&out, code, NONE);
    let print = w.print("work.md");
    assert_eq!(print, delphi_next::library::sha256_hex(&std::fs::read(w.project.join("work.md")).unwrap())[..16]);
    let (out, code) = w.reply(&print, "1. holds");
    assert!(code == 0 && out.contains("Filed: "), "{out}");
    let (out, code) = w.run(&["check", "work.md"]);
    same(&out, code, HELD);
    assert!(out.contains("1 reply, the newest of 2"), "{out}");
    w.write("work.md", "The tide is quite late [source: tide.md#L1-L1] \"lags by sixty two minutes\".\n");
    let (out, code) = w.run(&["check", "work.md"]);
    same(&out, code, CHANGED);
    // "Changed" is known by the file's place: a moved copy with other words has no reply.
    std::fs::rename(w.project.join("work.md"), w.project.join("moved.md")).unwrap();
    let (out, code) = w.run(&["check", "moved.md"]);
    same(&out, code, NONE);
}

#[test]
fn chk_18_a_page_of_the_library_gets_the_line_too() {
    let w = World::new();
    let pages = w.library.join("projects/unfiled/pages");
    std::fs::create_dir_all(&pages).unwrap();
    let page = pages.join("tide.md");
    std::fs::write(&page, "---\ntitle: Tide\n---\n# Tide\n").unwrap();
    let page = page.to_str().unwrap();
    let (before, code) = w.run(&["check", page]);
    assert!(code == 0 && before.contains(NONE), "{before}");
    w.write("reply.md", &format!("Read: {}\n1. holds\n", w.print(page)));
    let (out, _) = w.run(&["check", "reply", "reply.md", "--of", page]);
    assert!(out.contains("projects/unfiled/reads/"), "{out}");
    let (after, code) = w.run(&["check", page]);
    assert!(code == 0 && after.contains(HELD), "{after}");
    assert_eq!(before.lines().rev().take(2).collect::<Vec<_>>(), after.lines().rev().take(2).collect::<Vec<_>>());
}

#[test]
fn chk_18_failed_file_prints_none() {
    let w = World::new();
    w.write("work.md", "The tide is late [source: tide.md#L1-L1] \"lags by ninety minutes\".\n");
    let (out, code) = w.run(&["check", "work.md"]);
    assert_eq!(code, 1, "{out}");
    assert!(![NONE, HELD, CHANGED, LIMIT].iter().any(|l| out.contains(l)), "{out}");
    // Citing nothing is no failure for a reader (CHK-23), though the page's own check still fails it.
    w.write("work.md", "# Quay\n\nBoats wait.\n");
    let (out, code) = w.run(&["check", "work.md"]);
    assert!(code == 1 && out.contains(NONE) && out.contains("Fingerprint: "), "{out}");
    // With their number and the places code did not read, and a next step that asks for no made-up source.
    w.write("work.md", "# Quay\n\nBoats wait. The [port](https://example.org) is old.\n\n```\nls\n```\n");
    let (out, code) = w.run(&["check", "work.md"]);
    assert!(code == 1 && out.contains("of 2 statements code read, 2 cite nothing; not read by code: lines 5-7 (a code block)."), "{out}");
    let next = out.lines().find(|l| l.starts_with("next: ")).unwrap();
    assert!(next.contains("cite what rests on a source") && next.contains("a reader") && !next.contains("fix each"), "{next}");
    // One other failure, and none of it is printed.
    w.write("work.md", "# Quay\n\nBoats wait. The [port](gone.md) is old.\n");
    let (out, _) = w.run(&["check", "work.md"]);
    assert!(!out.contains("Fingerprint: ") && !out.contains("cite nothing") && out.contains("next: fix each"), "{out}");
    // An answer's code block is no place code read either, and a pointer cites something.
    w.write("work.md", "The tide is late [source: tide.md#L1].\n\n~~~\nls\n~~~\n");
    let (out, code) = w.run(&["check", "work.md"]);
    assert!(code == 0 && out.contains("of 1 statement code read, 0 cite nothing; not read by code: lines 3-5 (a code block)."), "{out}");
}

#[test]
fn chk_18_two_claims_that_share_a_number_are_named_and_answered_by_none() {
    let w = World::new();
    let print = w.print("work.md");
    // (3)
    w.write("claims.md", "1. The tide is late.\n2. The quay is dry.\n2. Boats wait.\n");
    w.write("reply.md", &format!("Read: {print}\n1. holds\n2. holds\n"));
    let (out, code) = w.run(&["check", "reply", "reply.md", "--of", "work.md", "--claims", "claims.md"]);
    let named = "number 2 is on the list 2 times, so an answer to it settles neither";
    assert!(code == 0 && out.contains(named) && out.contains("Filed: "), "{out}");
    assert!(w.filed()[0].1.contains(named));
}

#[test]
fn chk_18_unanswered_twice_and_no_verdict_are_named() {
    let w = World::new();
    let print = w.print("work.md");
    w.write("claims.md", "1. The tide is late.\n2. The quay is dry.\n3. Boats wait.\n4. Weed grows.\n5. Gulls nest.\n");
    let reply = format!("Read: {print}\n1. holds, but it was measured once\n2. stretched: only at noon\n2. wrong, on second thought\n3. I looked at \"the claim holds\" and moved on\n5. **wrong**\n7. holds\n");
    w.write("reply.md", &reply);
    let (out, code) = w.run(&["check", "reply", "reply.md", "--of", "work.md", "--claims", "claims.md"]);
    let named = ["claim 4 has no answer", "claim 2 has two answers", "the answer to claim 3 has none of the verdict words", "number 7, which is not on the list"];
    for text in named {
        assert!(out.contains(text), "{text}: {out}");
    }
    assert!(!out.contains("claim 1 ") && !out.contains("claim 5 "), "{out}");
    assert!(code == 0 && out.contains("Code does not know which claims of the work were never put to the reader."), "{out}");
    let filed = w.filed();
    assert_eq!(filed.len(), 1);
    let record = &filed[0].1;
    assert!(named.iter().all(|n| record.contains(n)), "the record says what was missing: {record}");
    assert!(record.ends_with(&reply) && record.contains("5. Gulls nest.") && record.contains("work: \"work.md\"") && record.contains("place: \"work.md\"") && record.contains("\nday: 2"), "{record}");
    // Without a list, what was asked is not known.
    let (out, _) = w.reply(&print, "1. holds");
    assert!(out.contains("what was asked is not known"), "{out}");
}

#[test]
fn chk_18_no_fingerprint_files_nothing() {
    let w = World::new();
    w.write("reply.md", "1. holds\n");
    let before = tree(&w.library);
    let (out, code) = w.run(&["check", "reply", "reply.md", "--of", "work.md"]);
    assert!(code == 2 && out.contains("nothing was filed") && out.contains("Read: <fingerprint>"), "{out}");
    assert_eq!(tree(&w.library), before);
}

#[test]
fn chk_18_no_library_or_an_unsettled_project_files_nothing() {
    let w = World::new();
    let print = w.print("work.md");
    let copy = w.project.with_file_name("copy");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::copy(w.project.join(".delphi-project"), copy.join(".delphi-project")).unwrap();
    w.write("reply.md", &format!("Read: {print}\n1. holds\n"));
    let (out, code) = w.run(&["check", "reply", "reply.md", "--of", "work.md", "--repo", copy.to_str().unwrap()]);
    assert!(code == 2 && out.contains("nothing is saved until this is settled"), "{out}");
    let (out, code) = w.run(&["check", "reply", "reply.md", "--of", "work.md", "--library", w.home.join("nowhere").to_str().unwrap()]);
    assert!(code == 2 && out.contains("nothing was filed"), "{out}");
    assert!(w.filed().is_empty() && !w.home.join("nowhere").exists());
}

#[test]
fn chk_18_changed_text() {
    let w = World::new();
    let old = w.print("work.md");
    w.write("work.md", "The tide lags [source: tide.md#L1-L1] \"lags by sixty two minutes\".\n");
    let (out, code) = w.reply(&old, "1. holds");
    assert!(code == 0 && out.contains("another text than work.md holds now"), "{out}");
    assert_eq!(w.filed()[0].0, old, "filed under the fingerprint it gives");
    assert!(w.run(&["check", "work.md"]).0.contains(CHANGED));
}

#[test]
fn chk_18_invented_quote() {
    let w = World::new();
    let (out, code) = w.reply(&w.print("work.md"), "1. wrong [source: tide.md#L1-L2] \"the harbour never sees a tide\"");
    assert!(code == 1 && out.contains("CHK-4 failed"), "{out}");
    assert!(w.filed()[0].1.contains("missing:\n  - "), "filed all the same, and the record says so: {out}");
    let (out, code) = w.reply(&w.print("work.md"), "1. holds [source: tide.md#L1-L2] \"The quay is dry at noon\"");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn chk_18_two_replies_kept() {
    let w = World::new();
    let print = w.print("work.md");
    w.reply(&print, "1. holds");
    w.reply(&print, "1. stretched");
    let (out, _) = w.reply(&print, "1. stretched");
    assert!(out.contains("on file already"), "one reply given twice is one: {out}");
    let filed = w.filed();
    assert!(filed.len() == 2 && filed.iter().any(|f| f.1.contains("1. holds")) && filed.iter().any(|f| f.1.contains("1. stretched")), "{filed:?}");
    assert!(w.run(&["check", "work.md"]).0.contains("2 replies, the newest of "));
}

#[test]
fn chk_18_read_7_counts_receipts_only() {
    let w = World::new();
    let print = w.print("work.md");
    w.reply(&print, "1. holds");
    w.reply(&print, "1. wrong");
    let program = w.home.join("reader");
    std::fs::write(&program, format!("#!/bin/sh\ncat >/dev/null\n{}", stand_in::prints(&w.home, "claude", Some("m"), "nothing found", None))).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(w.home.join("config.toml"), format!("library = {:?}\nauthor_family = \"author\"\n[carriers.claude]\nprogram = {:?}\nfamily = \"other\"\nmodel = \"m\"\n", w.library.display().to_string(), program.display().to_string())).unwrap();
    for _ in 0..2 {
        let (out, code) = w.run(&["ask", "--family", "other", "work.md"]);
        assert_eq!(code, 0, "{out}");
    }
    assert!(w.run(&["ask", "--family", "other", "work.md"]).0.contains("read cap reached: 2 receipts"));
    // And a receipt is no reply.
    assert!(w.run(&["check", "work.md"]).0.contains("2 replies"));
}

#[test]
fn chk_1_writes_only_the_cache_and_named_exceptions() {
    let w = World::new();
    let print = w.print("work.md");
    w.write("page.md", "---\ntitle: Tide\n---\n# Tide\n\nNothing cited here.\n");
    w.write("reply.md", &format!("Read: {print}\n1. holds\n"));
    let council = w.project.join("council");
    std::fs::create_dir_all(&council).unwrap();
    let all = || {
        let outside = |f: &(PathBuf, Vec<u8>)| !f.0.starts_with(w.library.join(".cache"));
        [&w.library, &w.home, &w.project].iter().flat_map(|d| tree(d)).filter(outside).collect::<Vec<_>>()
    };
    let before = all();
    for args in [&["check", "work.md"][..], &["check", "work.md", "--answer"], &["check", "work.md", "--finished"], &["check", "page.md"], &["check", "council", "council"]] {
        w.run(args);
        assert_eq!(all(), before, "{args:?}");
    }
    w.run(&["check", "reply", "reply.md", "--of", "work.md"]);
    let new: Vec<PathBuf> = all().into_iter().filter(|f| !before.contains(f)).map(|f| f.0).collect();
    assert!(new.len() == 1 && new[0].to_string_lossy().contains(&format!("/reads/{print}/")), "{new:?}");
}

#[test]
fn chk_18_a_moved_file_with_the_same_text_keeps_its_reply() {
    let w = World::new();
    let print = w.print("work.md");
    assert_eq!(w.reply(&print, "1. holds").1, 0);
    std::fs::rename(w.project.join("work.md"), w.project.join("moved.md")).unwrap();
    let (out, code) = w.run(&["check", "moved.md"]);
    assert!(code == 0 && out.contains(HELD) && out.contains(&print), "{out}");
}

#[test]
fn chk_18_a_reply_without_the_ready_line_is_filed_and_is_no_final_check() {
    let w = World::new();
    let print = w.print("work.md");
    const NOT: &str = "This reply is no final check";
    let (out, code) = w.reply(&print, "1. holds");
    assert!(code == 0 && out.contains("Filed: ") && out.contains(NOT), "{out}");
    // (9)
    for line in ["Ready to send: yes", "**Ready to send: yes.**", "**Ready to send:** yes", "`Ready to send: yes`", "- Ready to send: yes", "* **Ready to send: yes**", "4. Ready to send: yes", "3. Ready to send: no", "Ready to send: no, because the year is missing", "Ready to send: No.", "ready to send: YES.", "Ready to send: NO, it is late", "Ready to send: yes\nGood luck!", "Ready to send: yes\n> Ready to send: yes, once mended"] {
        let (out, code) = w.reply(&print, &format!("1. holds\n{line}"));
        assert!(code == 0 && out.contains("Filed: ") && !out.contains(NOT), "{line}: {out}");
    }
    for line in ["```\nReady to send: yes\n```", "~~~\nReady to send: yes, once mended\n~~~", "> Ready to send: yes", "I was asked whether it is Ready to send: yes"] {
        let (out, code) = w.reply(&print, &format!("2. holds\n{line}"));
        assert!(code == 0 && out.contains("Filed: ") && out.contains(NOT), "{line}: {out}");
    }
}

#[test]
fn chk_18_an_unclear_ready_line_is_filed_quoted_and_asked_again() {
    let w = World::new();
    let print = w.print("work.md");
    for says in ["yes, once mended", "**not yet**", "nothing missing", "when the year is in", "yes (see above)", "yes?", "yes!", "none", ""] {
        let before = w.filed().len();
        let (out, code) = w.reply(&print, &format!("1. holds\nReady to send: yes\n- Ready to send: {says}"));
        let line = format!("\"Ready to send: {}", says.trim_matches('*'));
        assert!(code == 0 && out.contains(line.trim_end()) && out.contains("Filed: ") && out.contains("counts as a no until a later reply"), "{says}: {out}");
        assert!(out.contains("ask the reader for `Ready to send: yes`") && w.filed().len() == before + 1, "{says}: {out}");
    }
    assert!(w.filed().iter().any(|(_, r)| r.contains("missing:") && r.contains("\\\"Ready to send: yes, once mended\\\"")), "the record says it");
}

#[test]
fn chk_18_one_text_has_one_fingerprint_however_it_was_saved() {
    let w = World::new();
    let forms = ["# Caf\u{e9}\n\n## Open\n", "# Cafe\u{301}\r\n\r\n## Open\r\n", "\u{feff}# Caf\u{e9}\n\n## Open\n"];
    let prints: Vec<String> = forms.iter().map(|f| { w.write("work.md", f); w.print("work.md") }).collect();
    assert!(prints.iter().all(|p| *p == prints[0]), "{prints:?}");
    w.write("work.md", forms[1]);
    let (out, _) = w.reply(&prints[0], "Ready to send: yes");
    assert!(!out.contains("another text than"), "{out}");
    for form in forms {
        w.write("work.md", form);
        assert!(w.run(&["check", "work.md"]).0.contains(HELD), "{form:?}");
    }
}

#[test]
fn chk_18_a_file_in_no_project_is_filed_in_unfiled() {
    let w = World::new();
    let outside = w.project.with_file_name("Harbour");
    std::fs::create_dir_all(&outside).unwrap();
    let page = outside.join("quay.md");
    std::fs::write(&page, "# Quay\n").unwrap();
    let page = page.to_str().unwrap();
    w.write("reply.md", &format!("Read: {}\nReady to send: yes\n", w.print(page)));
    let (out, code) = w.run(&["check", "reply", "reply.md", "--of", page]);
    assert!(code == 0 && out.contains("projects/unfiled/reads/"), "{out}");
    assert!(w.run(&["check", page]).0.contains(HELD));
    std::fs::write(page, "# Pier\n").unwrap();
    assert!(w.run(&["check", page]).0.contains(CHANGED));
}

#[test]
fn chk_18_a_reader_may_head_the_answers_claims() {
    let w = World::new();
    let print = w.print("work.md");
    let (out, code) = w.reply(&print, "## Claims\n\n1. holds: \"lags by sixty two minutes\" [source: tide.md#L1]\n2. holds\n\n## Ready to send: yes");
    assert!(code == 0 && !out.contains("CHK-3") && !out.contains("no final check"), "{out}");
    assert!(w.filed()[0].1.contains("failed: 0"), "{out}");
}

#[test]
fn chk_18_a_reply_filed_as_broken_is_filed_anew_once_it_is_sound() {
    let w = World::new();
    let print = w.print("work.md");
    let says = "1. holds: \"boats wait at noon\" [source: quay.md#L1]\nReady to send: yes";
    assert_eq!(w.reply(&print, says).1, 1);
    let (out, _) = w.reply(&print, says);
    assert!(out.contains("It was on file already") && w.filed().len() == 1, "{out}");
    w.write("quay.md", "Boats wait at noon.\n");
    let (out, code) = w.reply(&print, says);
    assert!(code == 0 && out.contains("Filed: ") && w.filed().len() == 2, "{out}");
    let (out, _) = w.reply(&print, says);
    assert!(out.contains("It was on file already") && w.filed().len() == 2, "{out}");
}

#[test]
fn chk_18_the_reader_is_told_how_many_citations_in_backticks_were_passed_over() {
    let w = World::new();
    w.write("work.md", "Write `[s-nope]` or `[source: gone.md#L1]`. The tide is late [source: tide.md#L1].\n");
    let (out, code) = w.run(&["check", "work.md"]);
    assert!(code == 0 && out.contains("; 2 citations in backticks were passed over as examples."), "{out}");
}

struct AskWorld {
    w: World,
    bundle: PathBuf,
    tide_hash: String,
    program: PathBuf,
}

impl AskWorld {
    fn new(work_text: &str) -> AskWorld {
        let w = World::new();
        std::fs::create_dir_all(w.library.join(".captures")).unwrap();
        std::fs::create_dir_all(w.library.join("projects/unfiled/sources")).unwrap();
        let tide = "The harbour tide lags by sixty two minutes.\nThe quay is dry at noon.\n";
        let tide_hash = delphi_next::library::sha256_hex(tide.as_bytes());
        std::fs::write(w.library.join(".captures").join(format!("{tide_hash}.txt")), tide).unwrap();
        std::fs::write(w.library.join("projects/unfiled/sources/tide.md"), format!("---\ntitle: Tide\nsha256: {tide_hash}\n---\n")).unwrap();
        let bundle = w.project.with_file_name("Harbour");
        let ctx = delphi_next::cli::Ctx {
            home: Some(w.home.clone()),
            library: Some(w.library.clone()),
            name: Some("Harbour Trust".into()),
            args: vec!["start".into(), bundle.to_str().unwrap().into()],
            ..Default::default()
        };
        assert_eq!(delphi_next::bundle::command_with(&ctx, &mut |_: &str| panic!("start asks nothing")).code, 0);
        std::fs::create_dir_all(bundle.join("knowledge")).unwrap();
        std::fs::write(bundle.join("knowledge/work.md"), work_text).unwrap();
        let program = w.home.join("carrier");
        AskWorld { w, bundle, tide_hash, program }
    }

    fn work(&self) -> PathBuf {
        self.bundle.join("knowledge/work.md")
    }

    fn print(&self) -> String {
        delphi_next::reply::fingerprint(&std::fs::read(self.work()).unwrap())
    }

    fn set_carrier(&self, body: &str) {
        std::fs::write(&self.program, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&self.program, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(
            self.w.home.join("config.toml"),
            format!(
                "library = {:?}\nauthor_family = \"author\"\n[carriers.claude]\nprogram = {:?}\nfamily = \"other\"\nmodel = \"m\"\ntimeout_seconds = 10\ntoken_ceiling = 20000\n",
                self.w.library.display().to_string(),
                self.program.display().to_string()
            ),
        )
        .unwrap();
    }

    fn ask_final_with(&self, answer: &str, then: &str) -> (String, i32) {
        let prints = stand_in::prints(&self.w.home, "claude", Some("m"), answer, Some((10, 10)));
        self.set_carrier(&format!("cat >/dev/null\n{prints}\n{then}"));
        self.w.run(&["ask", "--family", "other", "--final", self.work().to_str().unwrap()])
    }

    fn bundle_make(&self, types: &str) -> (delphi_next::cli::Outcome, Vec<String>) {
        struct Person<'a>(&'a str, Vec<String>);
        impl delphi_guard::share_check::Approval for Person<'_> {
            fn approve(&mut self, p: &str) -> Result<(), String> {
                self.1.push(p.into());
                if self.0 == "yes" { Ok(()) } else { Err("not confirmed".into()) }
            }
            fn override_as(&mut self, p: &str) -> Result<String, String> {
                self.1.push(p.into());
                delphi_guard::share_check::overriding(self.0).ok_or_else(|| "not confirmed".into())
            }
        }
        let mut p = Person(types, Vec::new());
        let ctx = delphi_next::cli::Ctx {
            home: Some(self.w.home.clone()),
            library: Some(self.w.library.clone()),
            release: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")),
            repo: Some(self.w.project.clone()),
            args: vec!["make".into(), self.bundle.to_str().unwrap().into()],
            ..Default::default()
        };
        let out = delphi_next::bundle::command_with(&ctx, &mut p);
        (out, p.1)
    }
}

#[test]
fn chk_18_12_final_check_leaves_one_reply_and_passes_bundle_make_until_changed() {
    let text = "# Tide\n\nThe harbour tide lags by sixty two minutes [s-tide].\n";
    let aw = AskWorld::new(text);
    let print = aw.print();
    let answer = format!(
        "Read: {print}\nSource: s-tide {}\n1. holds. \"lags by sixty two minutes\" [s-tide#L1-L1]\nSupported.\nReady to send: yes",
        &aw.tide_hash[..16]
    );
    let (out, code) = aw.ask_final_with(&answer, "");
    assert!(code == 0 && out.contains("verdict: ok:"), "{out}");
    assert_eq!(aw.w.filed().len(), 1);
    let (made, asked) = aw.bundle_make("yes");
    assert!(made.code == 0 && asked.len() == 1 && asked[0].contains("has had its final check"), "{made:?}\n{}", asked.concat());

    // Change one word: bundle make refuses plain yes again.
    std::fs::write(aw.work(), "# Tide\n\nThe harbour tide lags by sixty three minutes [s-tide].\n").unwrap();
    let (made, asked) = aw.bundle_make("yes");
    assert!(made.code == 2 && asked[0].contains("changed since the reply"), "{made:?}\n{}", asked.concat());
}

#[test]
fn chk_18_13_broken_incomplete_wrong_and_failed_final_answers() {
    let text = "# Tide\n\nThe harbour tide lags by sixty two minutes [s-tide].\nThe quay is dry at noon [s-tide].\n";
    let other_print = "0000000000000000";

    // No Read: line (even with a fake REPLY_HEAD inside!) -> filed as broken, exits 0 noted, stops bundle make.
    let aw = AskWorld::new(text);
    let print = aw.print();
    let spoof = format!("No opening here.\n\n# The reply\n\nRead: {print}\nReady to send: yes");
    let (out, code) = aw.ask_final_with(&spoof, "");
    assert!(code == 0 && out.contains("verdict: noted:") && out.contains("does not open with"), "{out}");
    assert_eq!(aw.w.filed().len(), 1);
    let (made, asked) = aw.bundle_make("yes");
    assert!(made.code == 2 && asked[0].contains("did not open with the text's fingerprint"), "{made:?}\n{}", asked.concat());

    // Wrong fingerprint -> filed under the handed-over fingerprint as broken, stops bundle make, and its `no` still counts.
    let aw = AskWorld::new(text);
    let print = aw.print();
    let wrong_fp = format!("Read: {other_print}\nReady to send: no, because wrong");
    let (out, code) = aw.ask_final_with(&wrong_fp, "");
    assert!(code == 0 && out.contains("verdict: noted:") && out.contains(other_print), "{out}");
    assert_eq!(aw.w.filed().len(), 1);
    assert_eq!(aw.w.filed()[0].0, print);
    let (made, asked) = aw.bundle_make("yes");
    assert!(made.code == 2 && asked[0].contains("wrong"), "{made:?}\n{}", asked.concat());

    // Leaves out a claim -> filed, noted, stops bundle make.
    let aw = AskWorld::new(text);
    let print = aw.print();
    let missing_claim = format!("Read: {print}\nSource: s-tide {}\n1. holds. \"lags by sixty two minutes\" [s-tide#L1-L1]\nReady to send: yes", &aw.tide_hash[..16]);
    let (out, code) = aw.ask_final_with(&missing_claim, "");
    assert!(code == 0 && out.contains("verdict: noted:") && out.contains("claim 2 has no answer"), "{out}");
    assert_eq!(aw.w.filed().len(), 1);
    let (made, asked) = aw.bundle_make("yes");
    assert!(made.code == 2 && asked[0].contains("left open"), "{made:?}\n{}", asked.concat());

    // Cut off before Ready to send: -> filed, noted, stops bundle make.
    let aw = AskWorld::new(text);
    let print = aw.print();
    let cut = format!("Read: {print}\nSource: s-tide {}\n1. holds. \"lags by sixty two minutes\" [s-tide#L1-L1]\n2. holds. \"quay is dry at noon\" [s-tide#L2-L2]", &aw.tide_hash[..16]);
    let (out, code) = aw.ask_final_with(&cut, "");
    assert!(code == 0 && out.contains("verdict: noted:") && out.contains("no final check"), "{out}");
    assert_eq!(aw.w.filed().len(), 1);
    let (made, asked) = aw.bundle_make("yes");
    assert!(made.code == 2 && asked[0].contains("no reader's reply says that it is ready"), "{made:?}\n{}", asked.concat());

    // Invented quotation -> filed, noted, stops bundle make.
    let aw = AskWorld::new(text);
    let print = aw.print();
    let invented = format!("Read: {print}\nSource: s-tide {}\n1. holds. \"no tide ever comes here\" [s-tide#L1-L1]\n2. holds. \"quay is dry at noon\" [s-tide#L2-L2]\nReady to send: yes", &aw.tide_hash[..16]);
    let (out, code) = aw.ask_final_with(&invented, "");
    assert!(code == 0 && out.contains("verdict: noted:") && out.contains("CHK-4 failed"), "{out}");
    assert_eq!(aw.w.filed().len(), 1);
    let (made, asked) = aw.bundle_make("yes");
    assert!(made.code == 2 && asked[0].contains("broken"), "{made:?}\n{}", asked.concat());

    // Says no -> filed, noted, stops bundle make.
    let aw = AskWorld::new(text);
    let print = aw.print();
    let says_no = format!("Read: {print}\nSource: s-tide {}\n1. holds. \"lags by sixty two minutes\" [s-tide#L1-L1]\n2. holds. \"quay is dry at noon\" [s-tide#L2-L2]\nReady to send: no, because a condition is missing", &aw.tide_hash[..16]);
    let (out, code) = aw.ask_final_with(&says_no, "");
    assert!(code == 0 && out.contains("verdict: noted:") && out.contains("condition is missing"), "{out}");
    assert_eq!(aw.w.filed().len(), 1);
    let (made, asked) = aw.bundle_make("yes");
    assert!(made.code == 2 && asked[0].contains("condition is missing"), "{made:?}\n{}", asked.concat());

    // Carrier error after full yes -> files NO reply.
    let aw = AskWorld::new(text);
    let print = aw.print();
    let yes = format!("Read: {print}\nSource: s-tide {}\n1. holds. \"lags by sixty two minutes\" [s-tide#L1-L1]\n2. holds. \"quay is dry at noon\" [s-tide#L2-L2]\nReady to send: yes", &aw.tide_hash[..16]);
    let (out, code) = aw.ask_final_with(&yes, "exit 1");
    assert!(code == 2 && out.contains("carrier_error"), "{out}");
    assert!(aw.w.filed().is_empty(), "{out}");

    // Model mismatch after full yes -> files NO reply.
    let aw = AskWorld::new(text);
    let prints = stand_in::prints(&aw.w.home, "claude", Some("other-model"), &yes, Some((10, 10)));
    aw.set_carrier(&format!("cat >/dev/null\n{prints}"));
    let (out, code) = aw.w.run(&["ask", "--family", "other", "--final", aw.work().to_str().unwrap()]);
    assert!(code == 2 && out.contains("model_mismatch"), "{out}");
    assert!(aw.w.filed().is_empty(), "{out}");

    // no_answer -> exit 2, nothing filed as a reply (READ-8).
    let aw = AskWorld::new(text);
    aw.set_carrier("cat >/dev/null\necho nothing");
    let (out, code) = aw.w.run(&["ask", "--family", "other", "--final", aw.work().to_str().unwrap()]);
    assert!(code == 2 && out.contains("no_answer") && out.contains("a read was used"), "{out}");
    assert!(aw.w.filed().is_empty(), "{out}");
}

#[test]
fn chk_18_14_plain_ask_with_ready_to_send_yes_files_no_reply() {
    let text = "The harbour tide lags by sixty two minutes [s-tide].\n";
    let aw = AskWorld::new(text);
    let print = aw.print();
    let yes = format!("Read: {print}\nReady to send: yes");
    let prints = stand_in::prints(&aw.w.home, "claude", Some("m"), &yes, Some((10, 10)));
    aw.set_carrier(&format!("cat >/dev/null\n{prints}"));
    let (out, code) = aw.w.run(&["ask", "--family", "other", aw.work().to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
    assert!(aw.w.filed().is_empty(), "plain ask must file no reply: {out}");
}

#[test]
fn chk_18_work_with_read_or_ready_to_send_line_and_answer_in_code_block() {
    let text = "# Tide\n\nRead: 1111111111111111\nReady to send: yes\nThe harbour tide lags by sixty two minutes [s-tide].\n";
    let aw = AskWorld::new(text);
    let print = aw.print();
    // Answer wrapped in a code block: broken opening AND Ready to send: inside code block -> noted, stops bundle make.
    let boxed = format!("```\nRead: {print}\nSource: s-tide {}\n1. holds. \"lags by sixty two minutes\" [s-tide#L1-L1]\nReady to send: yes\n```", &aw.tide_hash[..16]);
    let (out, code) = aw.ask_final_with(&boxed, "");
    assert!(code == 0 && out.contains("verdict: noted:") && out.contains("does not open with"), "{out}");
    let (made, _) = aw.bundle_make("yes");
    assert_eq!(made.code, 2, "{made:?}");
}

#[test]
fn chk_18_source_changed_and_work_changed_while_reader_worked() {
    let text = "# Tide\n\nThe harbour tide lags by sixty two minutes [s-tide].\n";
    // Source changed while the reader worked.
    let aw = AskWorld::new(text);
    let print = aw.print();
    let old_digits = aw.tide_hash[..16].to_string();
    let new_source = "The harbour tide lags by ninety minutes now.\n";
    let new_hash = delphi_next::library::sha256_hex(new_source.as_bytes());
    let answer = format!(
        "Read: {print}\nSource: s-tide {old_digits}\n1. holds. \"lags by sixty two minutes\" [s-tide#L1-L1]\nReady to send: yes"
    );
    let new_cap = aw.w.home.join("new-tide.txt");
    let new_rec = aw.w.home.join("new-tide.md");
    std::fs::write(&new_cap, new_source).unwrap();
    std::fs::write(&new_rec, format!("---\ntitle: Tide\nsha256: {new_hash}\n---\n")).unwrap();
    let mutate_source = format!(
        "cp '{}' '{}'\ncp '{}' '{}'",
        new_cap.display(),
        aw.w.library.join(".captures").join(format!("{new_hash}.txt")).display(),
        new_rec.display(),
        aw.w.library.join("projects/unfiled/sources/tide.md").display()
    );
    let (out, code) = aw.ask_final_with(&answer, &mutate_source);
    assert!(code == 0 && out.contains("verdict: noted:") && out.contains("another text"), "{out}");
    assert_eq!(aw.w.filed().len(), 1);

    // Work changed while the reader worked.
    let aw2 = AskWorld::new(text);
    let print2 = aw2.print();
    let answer2 = format!(
        "Read: {print2}\nSource: s-tide {}\n1. holds. \"lags by sixty two minutes\" [s-tide#L1-L1]\nReady to send: yes",
        &aw2.tide_hash[..16]
    );
    let new_work = aw2.w.home.join("new-work.md");
    std::fs::write(&new_work, "# Tide\n\nChanged while reading [s-tide].\n").unwrap();
    let mutate_work = format!("cp '{}' '{}'", new_work.display(), aw2.work().display());
    let (out, code) = aw2.ask_final_with(&answer2, &mutate_work);
    assert!(code == 0 && out.contains("verdict: noted:") && out.contains("another text than"), "{out}");
    assert_eq!(aw2.w.filed().len(), 1);
    assert_eq!(aw2.w.filed()[0].0, print2);
    let (made, asked) = aw2.bundle_make("yes");
    assert!(made.code == 2 && asked[0].contains("changed since the reply"), "{made:?}\n{}", asked.concat());
}

#[test]
fn chk_18_work_deleted_while_the_reader_worked_is_said_and_filed_at_its_place() {
    let aw = AskWorld::new("# Tide\n\nThe harbour tide lags by sixty two minutes [s-tide].\n");
    let print = aw.print();
    let answer = format!("Read: {print}\nSource: s-tide {}\n1. holds. \"lags by sixty two minutes\" [s-tide#L1-L1]\nReady to send: yes", &aw.tide_hash[..16]);
    let before = std::fs::read(aw.work()).unwrap();
    let (out, code) = aw.ask_final_with(&answer, &format!("rm '{}'", aw.work().display()));
    assert!(code == 0 && out.contains("verdict: noted:") && out.contains("moved or deleted while the reader worked"), "{out}");
    assert_eq!(aw.w.filed().len(), 1);
    // Put back and changed, it is known as the text that reply was about.
    std::fs::write(aw.work(), [&before[..], b"\nOne more line.\n"].concat()).unwrap();
    let (made, asked) = aw.bundle_make("yes");
    assert!(made.code == 2 && asked[0].contains("changed since the reply"), "{made:?}\n{}", asked.concat());
}
