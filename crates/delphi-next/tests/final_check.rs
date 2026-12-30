//! Contract tests for the final check before work goes out (CHK-23), the question that asks for it (SHARE-7) and what the receiver of a
//! bundle is told (LAYER-5). Every home, library, folder and repository is temporary. The numbers in brackets are the rule's own checks.

use delphi_guard::share_check::{overriding, Approval};
use delphi_layers::Pins;
use delphi_next::cli::{Ctx, Outcome};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const LIMIT: &str = "Code cannot tell who wrote a reply, or whether it is right.";
const READY: &str = "Ready to send: yes";
const LAG: &str = "lags by sixty two minutes";

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn release() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// Somebody at a terminal who types one line, read as the terminal reads it.
struct Person<'a> {
    types: &'a str,
    asked: Vec<String>,
}

impl Approval for Person<'_> {
    fn approve(&mut self, preview: &str) -> Result<(), String> {
        self.asked.push(preview.into());
        if self.types == "yes" { Ok(()) } else { Err("not confirmed".into()) }
    }
    fn override_as(&mut self, preview: &str) -> Result<String, String> {
        self.asked.push(preview.into());
        overriding(self.types).ok_or_else(|| "not confirmed".into())
    }
}

struct Run {
    out: Outcome,
    asked: Vec<String>,
}

impl Run {
    fn question(&self) -> &str {
        assert_eq!(self.asked.len(), 1, "one question, never two: {} {}", self.out.text, self.out.verdict);
        &self.asked[0]
    }
    fn went(self) -> Run {
        assert_eq!(self.out.code, 0, "{}\n{}\n{}", self.out.text, self.out.verdict, self.asked.concat());
        self
    }
    fn stopped(self) -> Run {
        assert!(self.out.code == 2 && self.out.next.contains("fresh-read"), "{} {} {}", self.out.code, self.out.verdict, self.out.next);
        self
    }
}

/// Maya, who sends; Sam, who receives. The bundle's folder is in no project.
struct World {
    _tmp: tempfile::TempDir,
    root: PathBuf,
}

impl World {
    fn new() -> World {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let w = World { _tmp: tmp, root };
        fs::create_dir_all(w.path("maya/library")).unwrap();
        fs::create_dir_all(w.path("work")).unwrap();
        w.start("Harbour", "Harbour Trust");
        w
    }
    fn start(&self, folder: &str, title: &str) {
        let ctx = Ctx { name: Some(title.into()), ..self.ctx("maya", &["start", self.path(folder).to_str().unwrap()]) };
        assert_eq!(delphi_next::bundle::command_with(&ctx, &mut |_: &str| panic!("start asks nothing")).code, 0);
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }
    fn page(&self, name: &str, text: &str) {
        put(&self.path("Harbour/knowledge").join(name), text);
    }
    fn ctx(&self, who: &str, args: &[&str]) -> Ctx {
        let who = self.path(who);
        Ctx { home: Some(who.join("home")), library: Some(who.join("library")), release: Some(release()), repo: Some(self.path("work")), args: args.iter().map(|a| a.to_string()).collect(), ..Default::default() }
    }
    fn run(&self, who: &str, types: &str, args: &[&str]) -> Run {
        let mut person = Person { types, asked: Vec::new() };
        let ctx = self.ctx(who, &args[1..]);
        let out = match args[0] {
            "bundle" => delphi_next::bundle::command_with(&ctx, &mut person),
            "package" => delphi_next::package::command_with(&ctx, &mut person),
            _ if args[1] == "start" => delphi_next::share::command_with(&Ctx { name: Some("crew".into()), ..ctx }, &mut person),
            _ => delphi_next::share::command_with(&ctx, &mut person),
        };
        Run { out, asked: person.asked }
    }
    fn make(&self, types: &str) -> Run {
        self.run("maya", types, &["bundle", "make", self.path("Harbour").to_str().unwrap()])
    }
    fn file(&self, n: u8) -> PathBuf {
        self.path(&format!("harbour-trust-{n}.xbundle"))
    }
    /// The program itself, with nothing attached that could answer.
    fn bin(&self, args: &[&str]) -> (String, i32) {
        let out = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .current_dir(self.path("work"))
            .env("HOME", "/nonexistent-delphi-home")
            .env_remove("DELPHI_NEXT_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .stdin(Stdio::null())
            .args(args)
            .args(["--home".as_ref(), self.path("maya/home").as_os_str(), "--library".as_ref(), self.path("maya/library").as_os_str(), "--release-dir".as_ref(), release().as_os_str()])
            .output()
            .unwrap();
        (String::from_utf8(out.stdout).unwrap(), out.status.code().unwrap())
    }
    /// A reader's reply to a file as it stands, filed with the list of claims when there is one.
    fn reply(&self, file: &Path, claims: &str, says: &str) -> String {
        let file = file.to_str().unwrap();
        let (seen, _) = self.bin(&["check", file]);
        let print = &seen.split_once("Fingerprint: ").unwrap_or_else(|| panic!("{seen}")).1[..16];
        put(&self.path("work/reply.md"), &format!("Read: {print}\n{says}\n"));
        put(&self.path("work/claims.md"), claims);
        let mut args = vec!["check", "reply", "reply.md", "--of", file];
        if !claims.is_empty() {
            args.extend(["--claims", "claims.md"]);
        }
        let (out, _) = self.bin(&args);
        assert!(out.contains("Filed: "), "{out}");
        out
    }
    fn read(&self, name: &str, claims: &str, says: &str) -> String {
        self.reply(&self.path("Harbour/knowledge").join(name), claims, says)
    }
    /// A source in Maya's library, and the marker that cites it.
    fn source(&self) -> &'static str {
        put(&self.path("work/tide.md"), &format!("# The harbour's tide\n\nThe harbour tide {LAG}, as measured over one whole year by the harbour office at the old quay.\n"));
        let (out, code) = self.bin(&["capture", "tide.md", "--address", "https://example.org/tide"]);
        assert_eq!(code, 0, "{out}");
        let id = out.split_whitespace().find_map(|w| w.strip_prefix("s-")).unwrap_or_else(|| panic!("{out}"));
        format!("[s-{}]", id.trim_end_matches(['.', ',', ':'])).leak()
    }
    fn log(&self) -> Vec<serde_json::Value> {
        fs::read_to_string(self.path("maya/library/.local/send-log.txt")).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }
}

#[test]
fn chk_23_forty_pages_with_three_unread_need_an_override_and_not_a_yes() {
    let w = World::new();
    let name = |i: usize| format!("page-{i:02}.md");
    for i in 0..40 {
        w.page(&name(i), &format!("# Page {i}\n\nBoats wait at quay number {i}.\n"));
        if ![7, 21, 33].contains(&i) {
            w.read(&name(i), "", READY);
        }
    }
    // (1) (7)
    let r = w.make("yes").stopped();
    assert!(!w.file(1).exists() && r.out.verdict.contains("3 of 40 texts"), "{}", r.out.verdict);
    for i in 0..40 {
        assert_eq!(r.question().contains(&format!("{}: no reader's reply", name(i))), [7, 21, 33].contains(&i), "{i}: {}", r.question());
    }
    assert!(r.question().contains(LIMIT) && r.question().contains("send-log.txt"), "{}", r.question());
    let r = w.make("override: due today, the check follows").went();
    assert!(w.file(1).exists() && r.asked.len() == 1);
    w.make("override").went();
    assert!(w.file(2).exists());
    assert_eq!(w.log()[1]["reason"], "due today, the check follows");
    assert_eq!(w.log()[2]["reason"], "no reason given");
    for types in ["", "no", "override due today", "overriding: x", "yes, override: x"] {
        w.make(types).stopped();
        assert!(!w.file(3).exists(), "{types}");
    }
    // (2)
    for i in [7, 21, 33] {
        w.read(&name(i), "", READY);
    }
    let r = w.make("yes").went();
    assert!(r.question().contains("has had its final check") && r.question().contains(LIMIT), "{}", r.question());
    assert_eq!(w.log().last().unwrap()["result"], "checked");
}

#[test]
fn chk_23_each_fault_stops_it_with_its_own_reason() {
    let w = World::new();
    let s = w.source();
    let cited = format!("# Tide\n\nThe tide {LAG} {s}.\n");
    let plain = "# Quay\n\nBoats wait at the quay.\n";
    let claims = "1. The tide is late.\n2. The quay is dry.\n";
    // (3): the text, the list, the reply, and what is said.
    let faults = [
        ("said-no.md", plain, "", "Ready to send: no, because the year is missing", "a reader said `Ready to send: no, because the year is missing`"),
        ("wrong.md", plain, claims, "1. holds\n2. wrong: it is wet\nReady to send: yes", "wrong: \"The quay is dry.\""),
        ("stretched.md", plain, claims, "1. stretched: only at noon\n2. holds\nReady to send: yes", "stretched: \"The tide is late.\""),
        ("open.md", plain, claims, "1. holds\nReady to send: yes", "left open: \"The quay is dry.\""),
        ("open-cited.md", cited.as_str(), claims, "1. holds, but it was one year\n2. I looked\nReady to send: yes", "left open: \"The quay is dry.\""),
        ("twice.md", plain, claims, "1. holds\n1. holds\n2. holds\nReady to send: yes", "claim 1 has two answers in one reply; ask the reader to number each answer once"),
        ("no-claims.md", cited.as_str(), "", READY, "no claims were listed"),
        ("not-ready.md", plain, "", "Fine by me.", "no reader's reply says that it is ready"),
        ("shared.md", plain, "1. The tide is late.\n1. The quay is dry.\n", "1. holds\nReady to send: yes", "a claim was left open: \"The quay is dry.\", and 1 more"),
        ("broken.md", plain, "", "1. holds [source: tide.md#L1-L3] \"the harbour never sees a tide\"\nReady to send: yes", "a pointer or a quotation in it is broken"),
    ];
    for (name, text, list, reply, _) in faults {
        // One text has one set of replies, whatever file it is in.
        w.page(name, &format!("{text}\n## {name}\n"));
        w.read(name, list, reply);
    }
    w.page("changed.md", plain);
    w.read("changed.md", "", READY);
    w.page("changed.md", &plain.replace("quay", "pier"));
    w.page("bad-quote.md", &format!("# Tide\n\nThe office says \"the tide never comes at all\" {s}.\n"));
    let r = w.make("yes").stopped();
    let line = |name: &str| r.question().lines().find(|l| l.contains(&format!("knowledge/{name}: "))).unwrap_or_else(|| panic!("{name}: {}", r.question())).to_string();
    for (name, .., why) in faults {
        assert!(line(name).contains(why), "{why}: {}", line(name));
    }
    assert!(line("changed.md").contains("changed since the reply"), "{}", line("changed.md"));
    assert!(line("bad-quote.md").contains("`check` failed") && line("bad-quote.md").contains("quotation not found"), "{}", line("bad-quote.md"));
    assert!(r.out.verdict.contains("12 of 12 texts"), "{}", r.out.verdict);
}

#[test]
fn chk_23_a_claim_left_open_stays_open_until_a_reply_answers_it() {
    let w = World::new();
    let s = w.source();
    w.page("tide.md", &format!("# Tide\n\nThe tide {LAG} {s}.\n"));
    // (4)
    w.read("tide.md", "1. The tide is late.\n2. The quay is dry.\n", "1. holds");
    w.read("tide.md", "1. The tide is late.\n", &format!("1. holds\n{READY}"));
    let r = w.make("yes").stopped();
    assert!(r.question().contains("left open: \"The quay is dry.\""), "{}", r.question());
    // The same words under another number, with other marks.
    w.read("tide.md", "7. The **quay**  is dry.\n", "7. holds");
    w.make("yes").went();
    // A text with a broken reply passes once a clean one answers everything.
    w.page("tide.md", &format!("# Tide\n\nThe tide still {LAG} {s}.\n"));
    w.read("tide.md", "1. The tide is late.\n", &format!("1. holds [source: tide.md#L1-L3] \"the harbour never sees a tide\"\n{READY}"));
    assert!(w.make("yes").stopped().question().contains("left open: \"The tide is late.\""), "a broken reply passes no claim");
    w.read("tide.md", "1. The tide is late.\n", &format!("1. holds [source: tide.md#L1-L3] \"{LAG}\"\n{READY}"));
    w.make("yes").went();
}

#[test]
fn chk_23_two_readers_with_one_source_each_and_a_third_pass_it_together() {
    let w = World::new();
    let s = w.source();
    // (5)
    for (text, second) in [("open", "I could not tell"), ("full", "holds")] {
        w.page("tide.md", &format!("# Tide\n\nThe {text} tide {LAG} {s}.\n"));
        w.read("tide.md", "1. The tide is late.\n", "1. holds");
        w.read("tide.md", "1. The quay is dry.\n", &format!("1. {second}"));
        w.read("tide.md", "", READY);
        let r = w.make("yes");
        if second == "holds" { r.went() } else { r.stopped() };
    }
}

#[test]
fn chk_23_share_5_share_7_no_terminal_no_option_and_no_setting_gets_round_it() {
    let w = World::new();
    w.page("quay.md", "# Quay\n\nBoats wait.\n");
    put(&w.path("maya/home/config.toml"), "override = true\nfinal_check = false\nyes = true\n[share]\noverride = \"always\"\n");
    // A package with a summary, and a checkout for a team.
    put(&w.path("work/note.md"), "Asked in the kitchen.\n");
    let (out, code) = w.bin(&["finding", "save", "--question", "q", "--conclusion", "Boats wait at noon", "--status", "likely", "--evidence", "note.md:1"]);
    assert_eq!(code, 0, "{out}");
    let finding = out.lines().find(|l| l.ends_with(".md")).unwrap().to_string();
    assert_eq!(w.run("maya", "", &["package", "take", w.path("Pack").to_str().unwrap(), &finding]).out.code, 0);
    fs::create_dir_all(w.path("crew")).unwrap();
    git(&w.path("crew"), &["init", "-q", "-b", "main"]);
    put(&w.path("crew/records/quay.md"), "# Quay\n\nBoats wait.\n");
    let (harbour, pack, crew) = (w.path("Harbour"), w.path("Pack"), w.path("crew"));
    // (6)
    for (args, name) in [
        (&["bundle", "make", harbour.to_str().unwrap()][..], "knowledge/quay.md: "),
        (&["package", "make", pack.to_str().unwrap()], "summary.md: "),
        (&["share", "start", crew.to_str().unwrap(), "--name", "crew"], "records/quay.md: "),
    ] {
        let before = w.log().len();
        for extra in [&[][..], &["--yes"]] {
            let (out, code) = w.bin(&[args, extra].concat());
            assert!(code == 2 && out.contains(name) && out.contains("no reader's reply") && out.contains("fresh-read"), "{args:?} {extra:?}: {out}");
        }
        let (out, code) = w.bin(&[args, &["--json"]].concat());
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(code == 2 && v["next"].as_str().unwrap().contains("fresh-read") && v["unchecked"].as_array().unwrap().iter().any(|t| name.starts_with(t["text"].as_str().unwrap()) && t["reason"].as_str().unwrap().contains("reply")), "{v}");
        let new = w.log().split_off(before);
        assert!(new.len() == 3 && new.iter().all(|l| l["result"] == "stopped"), "{args:?}: {new:?}");
    }
    let made: Vec<_> = walkdir::WalkDir::new(&w.root).into_iter().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "xbundle" || x == "html") || e.file_name() == "files.txt").collect();
    assert!(made.is_empty(), "{made:?}");
}

#[test]
fn chk_23_share_7_a_team_share_is_stopped_and_a_publish_asks_only_about_what_changed() {
    let w = World::new();
    let crew = w.path("crew");
    fs::create_dir_all(&crew).unwrap();
    git(&w.root, &["init", "-q", "--bare", "-b", "main", "crew.git"]);
    git(&crew, &["init", "-q", "-b", "main"]);
    git(&crew, &["remote", "add", "origin", w.path("crew.git").to_str().unwrap()]);
    for i in 0..51 {
        put(&crew.join(format!("records/page-{i:02}.md")), &format!("# Page {i}\n\nBoats wait.\n"));
    }
    put(&crew.join("records/quay.png"), "not a text");
    let start = ["share", "start", crew.to_str().unwrap()];
    let r = w.run("maya", "yes", &start).stopped();
    assert!(r.question().contains("records/page-50.md: no reader's reply") && !crew.join(".delphi-team").exists(), "{}", r.question());
    assert!(r.question().contains("Not looked at, since it is no Markdown: records/quay.png\n"), "{}", r.question());
    let r = w.run("maya", "override: the crew sails at six", &start).went();
    let print = r.out.data["fingerprint"].as_str().unwrap().to_string();
    let join = Ctx { fingerprint: Some(print), ..w.ctx("maya", &["pull", w.path("crew.git").to_str().unwrap(), "crew"]) };
    assert_eq!(delphi_next::share::command_with(&join, &mut |_: &str| Ok(())).code, 0);
    // (8)
    let team = Pins::load(&w.path("maya/library")).unwrap().team.unwrap().dir;
    put(&team.join("records/page-07.md"), "# Page 7\n\nBoats leave.\n");
    let r = w.run("maya", "yes", &["share", "publish"]).stopped();
    assert!(r.out.verdict.contains("1 of 1 text ") && r.question().contains("records/page-07.md: no reader's reply") && !r.question().contains("page-08.md: "), "{}\n{}", r.out.verdict, r.question());
    assert!(!r.question().contains("quay.png,") && !r.question().contains("Not looked at"), "an old picture is not named again: {}", r.question());
    let r = w.run("maya", "override: the reason stays here", &["share", "publish"]).went();
    assert_eq!(r.asked.len(), 1);
    // (12): the reason is nowhere in what the team gets.
    let all = Command::new("git").current_dir(&team).args(["grep", "-e", "the reason stays", "-e", "sails at six", "HEAD"]).output().unwrap();
    assert!(all.stdout.is_empty() && !Command::new("git").current_dir(&team).args(["log", "--format=%B"]).output().unwrap().stdout.windows(6).any(|b| b == b"reason"));
    // Checked, it goes out with a yes; and a publish with nothing new asks about nothing.
    put(&team.join("records/page-08.md"), "# Page 8\n\nBoats leave.\n");
    w.reply(&team.join("records/page-08.md"), "", READY);
    assert!(w.run("maya", "yes", &["share", "publish"]).went().question().contains("has had its final check"));
}

#[test]
fn chk_23_what_is_looked_at_and_what_is_left_out() {
    let w = World::new();
    // (9)
    let (out, code) = w.bin(&["library", "search", "x"]);
    assert_eq!(code, 0, "{out}");
    put(&w.path("work/note.md"), "Asked in the kitchen.\n");
    let (out, _) = w.bin(&["finding", "save", "--question", "q", "--conclusion", "Boats wait at noon", "--status", "likely", "--evidence", "note.md:1"]);
    let finding = out.lines().find(|l| l.ends_with(".md")).unwrap().to_string();
    assert_eq!(w.run("maya", "", &["bundle", "take", w.path("Harbour").to_str().unwrap(), &finding]).out.code, 0);
    w.page("agreed.md", "# Agreed\n\n- No raffles.\n");
    put(&w.path("Harbour/skills/press/SKILL.md"), "---\nname: press\ndescription: Before a press statement.\n---\nAsk the director.\n");
    put(&w.path("Harbour/behavior/roles/writer.md"), "# How we write\n\nPlain words.\n");
    w.page("link.md", "# Link\n\nThe [port](https://example.org/port) has a page. See [the plan][1].\n\n[1]: https://example.org/plan\n");
    w.page("reading.md", "# Reading list\n\n- The Tide Book [9]\n- arXiv:2608.25553\n");
    w.page("code.md", "# Code\n\nWrite `[9]` or `[source: a.md#L1-L2]`.\n");
    for name in ["link.md", "code.md"] {
        w.read(name, "", READY);
    }
    w.read("reading.md", "", &format!("No claims to check\n{READY}"));
    let r = w.make("yes").stopped();
    let q = r.question();
    let unread: Vec<&str> = q.lines().filter(|l| l.contains(": no reader's reply")).map(|l| l.trim_start_matches([' ', '-']).split(": ").next().unwrap()).collect();
    assert!(unread.len() == 3 && unread[0] == "behavior/roles/writer.md" && unread[1].starts_with("knowledge/20") && unread[2] == "skills/press/SKILL.md", "{unread:?}\n{q}");
    assert!(q.lines().any(|l| l.contains("No claims to check") && l.contains("knowledge/reading.md") && !l.contains("link.md")), "{q}");
}

#[test]
fn chk_23_a_page_that_is_only_tidied_on_the_way_needs_no_new_check() {
    let w = World::new();
    // (10)
    w.page("cafe.md", "\u{feff}# Cafe\u{301}\r\n\r\nThe cafe\u{301} is open.\r\n");
    w.read("cafe.md", "", READY);
    w.make("yes").went();
    assert!(fs::read_to_string(w.path("Harbour/knowledge/cafe.md")).unwrap().starts_with("# Caf\u{e9}\n"));
    w.make("yes").went();
}

#[test]
fn chk_9_chk_23_share_13_a_package_without_a_summary_is_drafted_and_ends_there() {
    let w = World::new();
    put(&w.path("work/note.md"), "Asked in the kitchen.\n");
    let (out, _) = w.bin(&["finding", "save", "--question", "q", "--conclusion", "Boats wait at noon", "--status", "likely", "--evidence", "note.md:1"]);
    let finding = out.lines().find(|l| l.ends_with(".md")).unwrap().to_string();
    let folder = w.path("Pack");
    w.run("maya", "", &["package", "take", folder.to_str().unwrap(), &finding]);
    let summary = folder.join("summary.md");
    fs::remove_file(&summary).unwrap();
    // (11)
    let make = ["package", "make", folder.to_str().unwrap()];
    let r = w.run("maya", "override: x", &make);
    let made = || fs::read_dir(&w.root).unwrap().flatten().any(|e| e.path().extension().is_some_and(|x| x == "html" || x == "xbundle"));
    assert!((r.out.code, r.out.word) == (0, Some("noted")) && r.asked.is_empty() && !made() && w.log().is_empty() && r.out.verdict.contains("summary.md"), "{} {}", r.out.code, r.out.verdict);
    assert!(fs::read_to_string(&summary).unwrap().contains("Boats wait at noon"));
    let page = fs::read_dir(folder.join("knowledge")).unwrap().flatten().map(|e| e.path()).find(|p| !p.ends_with("index.md")).unwrap();
    w.reply(&page, "", READY);
    w.reply(&summary, "", READY);
    let r = w.run("maya", "yes", &make).went();
    assert!(r.asked.len() == 1 && made());
    // Its reason goes nowhere.
    fs::write(&summary, "# Boats\n\nThey wait at noon.\n").unwrap();
    let r = w.run("maya", "override: the ferry leaves", &make).went();
    assert!(r.question().contains("summary.md: the text has changed since the reply"), "{}", r.question());
    for e in walkdir::WalkDir::new(&w.root).into_iter().flatten().filter(|e| e.file_type().is_file() && !e.path().starts_with(w.path("maya/library/.local"))) {
        assert!(!String::from_utf8_lossy(&fs::read(e.path()).unwrap()).contains("the ferry leaves"), "{}", e.path().display());
    }
}

#[test]
fn chk_23_each_run_adds_one_line_to_the_log_and_the_reason_stays_there() {
    let w = World::new();
    w.page("quay.md", "# Quay\n\nBoats wait.\n");
    // (12)
    w.make("yes").stopped();
    w.make("override: due today \"now\"").went();
    let log = w.log();
    assert_eq!(log.len(), 2);
    let full = w.path("Harbour/knowledge/quay.md");
    let print = &delphi_next::library::sha256_hex(b"# Quay\n\nBoats wait.\n")[..16];
    assert!(log[0]["result"] == "stopped" && log[0]["reason"].is_null() && log[1]["result"] == "override" && log[1]["reason"] == "due today \"now\"", "{log:?}");
    for l in &log {
        assert!(l["day"].as_str().unwrap().len() == 10 && l["command"] == "bundle make" && l["what"].as_str().unwrap().contains("Harbour Trust") && l["hash"].as_str().unwrap().starts_with("blake3:"), "{l}");
        assert!(l["unchecked"][0]["path"] == full.to_str().unwrap() && l["unchecked"][0]["fingerprint"] == print, "{l}");
    }
    // The same file again shows the reason and asks again; one of the same name elsewhere does not.
    let r = w.make("yes").stopped();
    assert!(r.question().contains("due today \"now\"") && r.question().contains("has not changed since"), "{}", r.question());
    w.page("quay.md", "# Quay\n\nBoats leave.\n");
    assert!(w.make("yes").stopped().question().contains("The text has changed since"));
    w.start("Other", "The Other Quay");
    put(&w.path("Other/knowledge/quay.md"), "# Quay\n\nBoats wait.\n");
    let r = w.run("maya", "yes", &["bundle", "make", w.path("Other").to_str().unwrap()]).stopped();
    assert!(!r.question().contains("due today"), "{}", r.question());
    // The reason is in the log and in no file that goes out, the folder included.
    for e in walkdir::WalkDir::new(&w.root).into_iter().flatten().filter(|e| e.file_type().is_file() && !e.path().starts_with(w.path("maya/library/.local"))) {
        assert!(!String::from_utf8_lossy(&fs::read(e.path()).unwrap()).contains("due today"), "{}", e.path().display());
    }
    // With no line in the log nothing goes out, by override or by yes.
    let at = w.path("maya/library/.local/send-log.txt");
    fs::remove_file(&at).unwrap();
    fs::create_dir(&at).unwrap();
    let r = w.make("override: x");
    assert!(r.out.code == 2 && r.out.verdict.contains("send-log.txt") && !w.file(2).exists(), "{} {}", r.out.code, r.out.verdict);
    w.read("quay.md", "", READY);
    assert!(w.make("yes").out.code == 2 && !w.file(2).exists());
}

#[test]
fn chk_23_lib_10_a_confirmed_finding_says_whether_a_reader_was_given_its_conclusion() {
    let w = World::new();
    put(&w.path("work/note.md"), "The quay is dry at noon.\n");
    w.page("quay.md", "# Quay\n\nThe quay is dry at noon.\n");
    let save = |conclusion: &str, status: &str| {
        let (out, code) = w.bin(&["finding", "save", "--question", "q", "--conclusion", conclusion, "--status", status, "--evidence", "note.md:1"]);
        assert!(code == 0 && out.contains("Saved finding"), "{out}");
        out
    };
    const NOBODY: &str = "No reply on file answers this conclusion in these words.";
    // (13)
    assert!(save("The quay is dry at noon", "confirmed").contains(NOBODY));
    assert!(!save("The quay is dry at noon", "likely").contains(NOBODY));
    let out = w.read("quay.md", "1. Boats wait.\n2. The *quay* is dry at noon\n3. Weed grows\n", "1. holds\n2. holds, but only in May");
    let first = PathBuf::from(out.lines().find_map(|l| l.strip_prefix("Filed: ")).unwrap());
    let today = fs::read_to_string(&first).unwrap().lines().find_map(|l| l.strip_prefix("day: ").map(String::from)).unwrap();
    let said = |verdict: &str| format!("A reader answered this conclusion on {today}: {verdict}");
    let saved = save("The quay is dry at noon", "confirmed");
    assert!(saved.contains(&said("holds, but")) && !saved.contains(NOBODY), "{saved}");
    // Two answers on two days give two lines.
    fs::write(&first, fs::read_to_string(&first).unwrap().replace(&format!("day: {today}"), "day: 2026-01-05")).unwrap();
    w.read("quay.md", "1. The quay is dry at noon\n", "1. wrong: it is wet");
    let saved = save("The quay is dry at noon", "confirmed");
    assert!(saved.contains(&said("wrong")) && saved.contains("A reader answered this conclusion on 2026-01-05: holds, but"), "{saved}");
    assert!(save("The quay is wet at noon", "confirmed").contains(NOBODY));
    assert!(save("Weed grows", "confirmed").contains(NOBODY), "no answer to it");
    // A number that two claims share answers neither.
    w.read("quay.md", "4. Gulls nest\n4. Weed dries\n", "4. holds");
    assert!(save("Gulls nest", "confirmed").contains(NOBODY) && save("Weed dries", "confirmed").contains(NOBODY));
}

#[test]
fn chk_23_a_condition_after_holds_settles_no_claim() {
    let w = World::new();
    let list = "1. The tide is late.\n2. The quay is dry.\n";
    for (i, answer) in ["holds, in part: the first half", "holds: only for adults"].into_iter().enumerate() {
        let name = format!("part-{i}.md");
        w.page(&name, &format!("# Part {i}\n\nThe tide is late. The quay is dry.\n"));
        let filed = w.read(&name, list, &format!("1. holds\n2. {answer}\n{READY}"));
        let r = w.make("yes").stopped();
        let line = r.question().lines().find(|l| l.contains(&format!("{name}: "))).unwrap_or_else(|| panic!("{answer}: {}", r.question()));
        assert!(line.contains("left open: \"The quay is dry.\"") && !w.file(1).exists(), "{answer}: {line}");
        assert!(filed.contains("the answer to claim 2 goes on after \"holds\""), "{answer}: {filed}");
        // A later plain verdict settles it.
        w.read(&name, list, &format!("1. holds\n2. holds: \"only for adults\" is in the claim\n{READY}"));
    }
    w.make("yes").went();
}

#[test]
fn chk_23_chk_20_sources_held_only_as_a_summary_are_counted() {
    let w = World::new();
    put(&w.path("work/abs.md"), "# Tides\n\nWe measure the harbour tide over a year and find that it lags by sixty two minutes on average at the old quay.\n");
    let (out, _) = w.bin(&["capture", "abs.md", "--address", "https://arxiv.org/abs/2608.25553"]);
    let s = format!("[s-{}]", out.split_whitespace().find_map(|w| w.strip_prefix("s-")).unwrap());
    let (out, code) = w.bin(&["finding", "save", "--question", "q", "--conclusion", "The tide lags", "--status", "confirmed", "--evidence", &s]);
    assert!(code == 0 && out.contains("1 of the sources is held only as a summary"), "{out}");
    w.page("tide.md", &format!("# Tide\n\nThe tide lags {s}.\n"));
    w.page("quay.md", &format!("# Quay\n\nThe quay lags {s}.\n"));
    assert!(w.make("yes").stopped().question().contains("1 of the sources is held only as a summary"));
}

#[test]
fn chk_23_chk_20_sources_not_read_far_enough_are_counted_once_each() {
    let w = World::new();
    let s = w.source();
    let save = || w.bin(&["finding", "save", "--question", "q", "--conclusion", "The tide lags", "--status", "confirmed", "--evidence", s]).0;
    let said = "1 of the sources was not read far enough";
    let out = save();
    assert!(out.contains(said) && !out.contains("only as a summary"), "{out}");
    // Two texts that rest on it name it once, and it stops nothing.
    for name in ["tide.md", "quay.md"] {
        w.page(name, &format!("# About {name}\n\nThe tide {LAG} {s}.\n"));
        w.read(name, &format!("1. The tide {LAG} {s}.\n"), &format!("1. holds\n{READY}"));
    }
    let r = w.make("yes").went();
    assert!(r.question().contains(said), "{}", r.question());
    let (out, code) = w.bin(&["library", "read", s.trim_matches(['[', ']'])]);
    let (_, again) = out.split_once("--next ").map(|(_, word)| w.bin(&["library", "read", s.trim_matches(['[', ']']), "--next", word.split(['`', ' ', '\n']).next().unwrap()])).unwrap_or((String::new(), code));
    assert_eq!((code, again), (0, 0), "{out}");
    let out = save();
    assert!(!out.contains("not read far enough"), "{out}");
}

#[test]
fn chk_23_lib_28_a_reply_that_names_no_text_saved_now_is_told_and_stops_nothing() {
    let w = World::new();
    let s = w.source();
    let id = s.trim_matches(['[', ']']);
    let sha = |id: &str| fs::read_to_string(w.path("maya/library/projects/unfiled/sources").join(format!("{}.md", &id[2..]))).unwrap().lines().find_map(|l| l.strip_prefix("sha256: ").map(|d| d[..16].to_string())).unwrap();
    let list = format!("1. The tide {LAG} {s}.\n");
    w.page("tide.md", &format!("# Tide\n\nThe tide {LAG} {s}.\n"));
    w.page("quay.md", &format!("# Quay\n\nThe tide {LAG} {s}.\n"));
    w.page("boat.md", "# Boat\n\nBoats wait.\n");
    w.read("boat.md", "", READY);
    let said = "For 1 of the sources no reader's reply names the text saved now";
    // Without the line `Source:`, with another text's digits, and with those of the text saved now.
    for (n, (digits, told)) in [(String::new(), true), ("0123456789abcdef".to_string(), true), (sha(id), false)].into_iter().enumerate() {
        let line = if digits.is_empty() { String::new() } else { format!("Source: {id} {digits}\n") };
        for name in ["tide.md", "quay.md"] {
            w.read(name, &list, &format!("{line}1. holds\n{READY}"));
        }
        let r = w.make("no");
        assert!(r.question().contains("Each of the 3 texts has had its final check"), "{n}: {}", r.question());
        assert_eq!(r.question().contains(said), told, "{n}: {}", r.question());
    }
    // The source is saved again with other words, and the reply is about the earlier ones.
    put(&w.path("work/tide.md"), &format!("# The harbour's tide\n\nThe harbour tide {LAG}, as measured over two whole years by the harbour office at the new quay.\n"));
    w.bin(&["capture", "tide.md", "--address", "https://example.org/tide"]);
    let r = w.make("yes").went();
    assert!(r.question().contains(said), "{}", r.question());
}

#[test]
fn layer_5_chk_23_the_receiver_is_told_how_many_texts_went_out_without_a_final_check() {
    let w = World::new();
    for name in ["one.md", "two.md", "three.md"] {
        w.page(name, &format!("# {name}\n\nBoats wait.\n"));
    }
    w.read("three.md", "", READY);
    const TOLD: &str = "The sender says that 2 of its texts went out without a final check.";
    let r = w.make("override: due today").went();
    assert!(r.question().contains(TOLD), "the sender sees what the receiver is told: {}", r.question());
    // The file and the folder both carry it.
    let folder = w.path("Harbour");
    assert!(fs::read_to_string(folder.join("bundle.toml")).unwrap().contains("unchecked = 2"));
    for from in [w.file(1), folder.clone()] {
        let r = w.run("sam", "no", &["bundle", "add", from.to_str().unwrap()]);
        assert!(r.question().contains(TOLD) && !r.question().contains("due today"), "{}", r.question());
        // Who sent it comes first, and a different key would too (ROLE-12, LAYER-9).
        assert!(r.question().lines().next().unwrap().starts_with("Relay: ") && r.question().find("Install ").unwrap() < r.question().find(TOLD).unwrap(), "{}", r.question());
    }
    w.run("sam", "yes", &["bundle", "add", w.file(1).to_str().unwrap()]).went();
    assert!(!w.path("sam/library/.local/send-log.txt").exists(), "receiving is no sending");
    // Another number fails the signature.
    let made = fs::read_to_string(folder.join("bundle.toml")).unwrap();
    fs::write(folder.join("bundle.toml"), made.replace("unchecked = 2", "unchecked = 1")).unwrap();
    let r = w.run("sam", "yes", &["bundle", "add", folder.to_str().unwrap()]);
    assert!(r.out.code == 1 && r.asked.is_empty() && r.out.verdict.contains("refused"), "{}", r.out.verdict);
    // Every text checked, the next one leaves it out, whatever the folder said.
    w.read("one.md", "", READY);
    w.read("two.md", "", READY);
    assert!(!w.make("yes").went().question().contains("The sender says"));
    assert!(!fs::read_to_string(folder.join("bundle.toml")).unwrap().contains("unchecked"));
    let r = w.run("sam", "yes", &["bundle", "add", w.file(2).to_str().unwrap()]).went();
    assert!(!r.question().contains("The sender says") && !r.question().contains("unchecked"), "{}", r.question());
}

#[test]
fn share_13_chk_23_a_package_says_how_many_texts_went_out_without_a_final_check() {
    let w = World::new();
    put(&w.path("work/note.md"), "Asked in the kitchen.\n");
    let (out, _) = w.bin(&["finding", "save", "--question", "q", "--conclusion", "Boats wait at noon", "--status", "likely", "--evidence", "note.md:1"]);
    let finding = out.lines().find(|l| l.ends_with(".md")).unwrap().to_string();
    let folder = w.path("Pack");
    let named = Ctx { name: Some("Boats".into()), ..w.ctx("maya", &["take", folder.to_str().unwrap(), &finding]) };
    assert_eq!(delphi_next::package::command_with(&named, &mut |_: &str| panic!("take asks nothing")).code, 0);
    const TOLD: &str = "The sender says that 2 of its texts went out without a final check.";
    let make = ["package", "make", folder.to_str().unwrap()];
    let made = |out: &Outcome, key: &str| PathBuf::from(out.data[key].as_str().unwrap());
    // (1)
    let r = w.run("maya", "override: the ferry leaves", &make).went();
    assert!(r.question().contains(TOLD), "{}", r.question());
    let (page, file) = (made(&r.out, "summary"), made(&r.out, "file"));
    let html = fs::read_to_string(&page).unwrap();
    assert!(html.contains(&format!("<body>\n<p>{TOLD}</p>\n<h1>")), "above the summary: {html}");
    let got = w.run("sam", "no", &["bundle", "add", file.to_str().unwrap()]);
    assert!(got.question().starts_with("Relay: ") && got.question().lines().any(|l| l == TOLD), "{}", got.question());
    // (4)
    assert!(!html.contains("the ferry leaves") && !String::from_utf8_lossy(&fs::read(&file).unwrap()).contains("the ferry leaves"));
    // (2)
    let toml = fs::read_to_string(folder.join("bundle.toml")).unwrap();
    assert!(toml.contains("unchecked = 2"), "{toml}");
    let open = w.path("open");
    fs::create_dir_all(&open).unwrap();
    assert!(Command::new("tar").arg("-xf").arg(&file).arg("-C").arg(&open).status().unwrap().success());
    fs::write(open.join("bundle.toml"), toml.replace("unchecked = 2", "unchecked = 1")).unwrap();
    let r = w.run("sam", "yes", &["bundle", "add", open.to_str().unwrap()]);
    assert!(r.out.code == 1 && r.asked.is_empty(), "{}", r.out.verdict);
    // (3)
    for text in walkdir::WalkDir::new(&folder).into_iter().flatten().map(|e| e.into_path()).filter(|p| p.extension().is_some_and(|e| e == "md") && !p.ends_with("index.md")) {
        w.reply(&text, "", READY);
    }
    let r = w.run("maya", "yes", &make).went();
    assert!(!r.question().contains("The sender says") && !fs::read_to_string(folder.join("bundle.toml")).unwrap().contains("unchecked"));
    assert!(!fs::read_to_string(made(&r.out, "summary")).unwrap().contains("The sender says"));
    assert!(!w.run("sam", "yes", &["bundle", "add", made(&r.out, "file").to_str().unwrap()]).went().question().contains("The sender says"));
}

#[test]
fn chk_23_share_7_an_option_does_not_change_how_a_text_is_checked() {
    let w = World::new();
    let broken = "# Quay\n\nSee [the plan](gone.md).\n";
    let quay = w.path("Harbour/knowledge/quay.md");
    put(&quay, broken);
    // The reader's yes is on file from a copy whose link was whole.
    put(&w.path("whole/quay.md"), broken);
    put(&w.path("whole/gone.md"), "# Plan\n");
    w.reply(&w.path("whole/quay.md"), "", READY);
    fs::create_dir_all(w.path("crew")).unwrap();
    git(&w.path("crew"), &["init", "-q", "-b", "main"]);
    put(&w.path("crew/records/quay.md"), broken);
    let (harbour, crew) = (w.path("Harbour"), w.path("crew"));
    for args in [&["bundle", "make", harbour.to_str().unwrap()][..], &["share", "start", crew.to_str().unwrap(), "--name", "crew"]] {
        for extra in [&[][..], &["--answer"]] {
            let (out, code) = w.bin(&[args, extra].concat());
            assert!(code == 2 && out.contains("`check` failed") && out.contains("gone.md"), "{extra:?}: {out}");
        }
    }
}

#[test]
fn chk_23_only_an_answer_that_opens_with_its_verdict_settles_a_claim() {
    let w = World::new();
    let settled = |i: usize, claims: &str, answer: &str| {
        let name = format!("quay-{i}.md");
        w.page(&name, &format!("# Quay {i}\n\nBoats wait.\n"));
        w.read(&name, claims, &format!("{answer}\n{READY}"));
        let r = w.make("no");
        !r.question().contains(&format!("{name}: "))
    };
    let two = "1. The tide is late.\n2. The quay is dry.\n";
    let good = [
        "1. holds\n2. holds, but: only in May",
        "1. **holds** \u{2014} it says so\n2) Holds",
        "**1:** holds\n**2.** \u{2013} *holds*, but it was one year",
        "| 1 | holds | why |\n| 2 | holds | why |",
        "### Claim 1:\n\nholds\n\n### Claim 2:\nholds, but once",
    ];
    for (i, answer) in good.iter().enumerate() {
        assert!(settled(i, two, answer), "{answer}");
    }
    let open = ["1. holds\n2. I could not settle this from the source.\nOverall the rest holds.", "1. holds\n2. It no longer holds", "1. holds\n2. the claim holds"];
    for (i, answer) in open.iter().enumerate() {
        assert!(!settled(10 + i, two, answer), "{answer}");
    }
    // Nothing is found wrong where the answer only holds the word.
    w.page("rest.md", "# Rest\n\nBoats wait.\n");
    w.read("rest.md", two, "1. Nothing wrong here\n2. holds\nReady to send: yes");
    let r = w.make("no");
    let line = r.question().lines().find(|l| l.contains("rest.md: ")).unwrap();
    assert!(line.contains("left open: \"The tide is late.\"") && !line.contains("found a claim wrong"), "{line}");
    // Claims whose words stand below their number are told apart, and one with no words is never answered.
    let below = "### Claim 1:\n\nThe tide is late.\n\n**2.**\nThe quay is dry.\n";
    assert!(!settled(20, below, "1. holds"));
    assert!(settled(21, below, "1. holds\n2. holds"));
    assert!(!settled(22, "1.\n2. The quay is dry.\n", "1. holds\n2. holds"));
    assert!(w.make("no").question().contains("claim 1 on a reader's list has no words"));
}

#[test]
fn chk_23_chk_18_an_unclear_answer_holds_until_a_later_plain_yes() {
    let w = World::new();
    const UNCLEAR: &str = "Ready to send: yes, once mended";
    let filed = |out: &str| PathBuf::from(out.lines().find_map(|l| l.strip_prefix("Filed: ")).unwrap_or_else(|| panic!("{out}")));
    let held = || w.make("yes").stopped().question().contains(&format!("a reader said `{UNCLEAR}`"));
    w.page("quay.md", "# Quay\n\nBoats wait.\n");
    // (9): an earlier yes settles nothing, and the same yes given again, moments later, does.
    let yes = filed(&w.read("quay.md", "", READY));
    w.make("yes").went();
    let unclear = filed(&w.read("quay.md", "", UNCLEAR));
    assert!(held());
    let again = filed(&w.read("quay.md", "", READY));
    assert_ne!(yes, again);
    w.make("yes").went();
    // A third time it says nothing new.
    let quay = w.path("Harbour/knowledge/quay.md");
    let (out, _) = w.bin(&["check", "reply", "reply.md", "--of", quay.to_str().unwrap()]);
    assert!(out.contains("It was on file already"), "{out}");
    // Filed at one moment, neither is the later one; one filed before the time was kept is the earlier.
    let (first, second) = (fs::read_to_string(&unclear).unwrap(), fs::read_to_string(&again).unwrap());
    let time = |record: &str| record.lines().find(|l| l.starts_with("filed: ")).unwrap_or_else(|| panic!("{record}")).to_string();
    fs::write(&again, second.replace(&time(&second), &time(&first))).unwrap();
    assert!(held());
    fs::write(&unclear, first.replace(&format!("{}\n", time(&first)), "")).unwrap();
    w.make("yes").went();
    // A yes with a broken quotation passes no text, so it settles nothing either.
    fs::write(&again, second.replace("failed: 0", "failed: 1")).unwrap();
    fs::write(&unclear, first).unwrap();
    assert!(held());
    fs::write(&again, second).unwrap();
    // A no is settled by nothing, a no with an unclear line beside it included.
    w.read("quay.md", "", "3. Ready to send: no\nReady to send: maybe");
    w.read("quay.md", "", &format!("{READY}\nGood luck!"));
    assert!(w.make("yes").stopped().question().contains("a reader said `Ready to send: no`"));
}

#[test]
fn chk_23_chk_18_a_wrong_beside_an_unclear_answer_still_counts() {
    let w = World::new();
    w.page("quay.md", "# Quay\n\nBoats wait.\n");
    const CLAIM: &str = "1. Boats wait at the quay.\n";
    w.read("quay.md", CLAIM, "1. wrong: they leave\nReady to send: yes, once mended");
    w.read("quay.md", CLAIM, &format!("1. holds\n{READY}"));
    let r = w.make("yes").stopped();
    assert!(r.question().contains("a reader found a claim wrong") && !r.question().contains("once mended"), "{}", r.question());
}

#[test]
fn chk_23_a_real_marker_in_backticks_is_a_source_the_text_cites() {
    let w = World::new();
    let marker = w.source();
    w.page("quay.md", &format!("# Quay\n\nThe tide {LAG} `{marker}`.\n"));
    w.read("quay.md", "", READY);
    let r = w.make("yes").stopped();
    assert!(r.question().contains("it cites a source, and no claims were listed"), "{}", r.question());
    w.page("quay.md", "# Quay\n\nWrite it so: `[s-nope]`.\n");
    w.read("quay.md", "", READY);
    w.make("yes").went();
}

#[test]
fn chk_23_chk_5_a_skill_with_code_and_no_citation_passes_on_a_readers_yes() {
    let w = World::new();
    let skill = w.path("Harbour/skills/tides/SKILL.md");
    let text = "---\nname: tides\ndescription: Look up a tide.\n---\n# Tides\n\nGive the <name> of the quay.\n\n```\ntides <name>\n```\n";
    put(&skill, text);
    // (14)
    const PLACE: &str = "1 place in 1 text was not read by code, such as a code block; `delphi check <file>` names it.";
    let r = w.make("yes").stopped();
    assert!(r.question().contains(PLACE) && !r.question().contains("`check` failed"), "{}", r.question());
    let (out, code) = w.bin(&["bundle", "make", w.path("Harbour").to_str().unwrap()]);
    assert!(code == 2 && out.contains(PLACE), "{out}");
    w.reply(&skill, "", READY);
    assert!(w.make("yes").went().question().contains(PLACE));
    put(&skill, &text.replace("the quay", "the quay [s-nope]"));
    let (seen, _) = w.bin(&["check", skill.to_str().unwrap()]);
    assert!(seen.contains("`s-nope` names no source") && !seen.contains("Fingerprint"), "{seen}");
    let r = w.make("yes").stopped();
    assert!(r.question().contains("`check` failed at line 7: ") && r.question().contains("s-nope"), "{}", r.question());
    // Without such places the question has no such line.
    put(&skill, "---\nname: tides\ndescription: Look up a tide.\n---\n# Tides\n\nAsk.\n");
    assert!(!w.make("yes").stopped().question().contains("not read by code"));
}

/// A team of two: Maya, who starts it, and Sam, each with a copy in their own library.
struct Crew {
    w: World,
}

impl Crew {
    fn new(pages: &[&str]) -> Crew {
        let w = World::new();
        let crew = w.path("crew");
        fs::create_dir_all(&crew).unwrap();
        fs::create_dir_all(w.path("sam/library")).unwrap();
        git(&w.root, &["init", "-q", "--bare", "-b", "main", "crew.git"]);
        git(&crew, &["init", "-q", "-b", "main"]);
        git(&crew, &["remote", "add", "origin", w.path("crew.git").to_str().unwrap()]);
        let c = Crew { w };
        // Both keys are members from the start.
        let key = |who: &str| delphi_xenia::identity::Identity::load_or_create(&c.w.path(who).join("library/.local/share.key")).unwrap().did();
        put(&crew.join(".delphi-roster"), &format!("{}\n{}\n", key("maya"), key("sam")));
        for page in pages {
            put(&crew.join("records").join(page), &format!("# {page}\n\nBoats wait.\n"));
        }
        c
    }
    /// Start it and let both join; gives the question of the start and what each was told at the end of the join.
    fn start(&self, types: &str) -> (Run, Vec<String>) {
        let w = &self.w;
        let r = w.run("maya", types, &["share", "start", w.path("crew").to_str().unwrap()]).went();
        let print = r.out.data["fingerprint"].as_str().unwrap().to_string();
        let join = |who: &str| {
            let ctx = Ctx { fingerprint: Some(print.clone()), ..w.ctx(who, &["pull", w.path("crew.git").to_str().unwrap(), "crew"]) };
            let out = delphi_next::share::command_with(&ctx, &mut |_: &str| Ok(()));
            assert_eq!(out.code, 0, "{}", out.verdict);
            out.text
        };
        let told = vec![join("maya"), join("sam")];
        (r, told)
    }
    fn team(&self, who: &str) -> PathBuf {
        Pins::load(&self.w.path(who).join("library")).unwrap().team.unwrap().dir
    }
    fn publish(&self, who: &str, types: &str) -> Run {
        if let Ok(sig) = fs::read(self.team(who).join(delphi_layers::SNAPSHOT_SIG)) {
            if let Ok(prev) = delphi_xenia::bundle_sig::BundleSig::parse(&sig) {
                if let Some(ts) = delphi_xenia::time::parse_utc(&prev.signed_at) {
                    while std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 <= ts {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                }
            }
        }
        self.w.run(who, types, &["share", "publish"])
    }
    fn pull(&self, who: &str) -> Outcome {
        self.w.run(who, "", &["share", "pull"]).went().out
    }
    fn verify(&self, who: &str) -> Outcome {
        self.w.run(who, "", &["share", "verify"]).went().out
    }
    /// Sam reads a page as it stands in his copy, and files it in his own library.
    fn sam_reads(&self, page: &str) {
        let file = self.team("sam").join("records").join(page);
        let print = delphi_next::reply::fingerprint(&fs::read(&file).unwrap());
        put(&self.w.path("work/reply.md"), &format!("Read: {print}\n{READY}\n"));
        let ctx = Ctx { of: Some(file), ..self.w.ctx("sam", &["reply", self.w.path("work/reply.md").to_str().unwrap()]) };
        let out = delphi_next::reply::run(&ctx);
        assert!(out.text.contains("Filed: "), "{} {}", out.text, out.verdict);
    }
    fn list(&self, who: &str) -> String {
        fs::read_to_string(self.team(who).join(".delphi-unchecked")).unwrap_or_default()
    }
}

fn senders(n: usize) -> String {
    format!("The senders say that {n} of this team's texts went out without a final check.")
}

#[test]
fn share_3_chk_23_a_team_is_told_how_many_texts_went_out_without_a_final_check() {
    let c = Crew::new(&["one.md", "two.md"]);
    // (1)
    let (r, told) = c.start("override: the crew sails at six");
    assert!(r.question().contains(&senders(2)), "{}", r.question());
    assert!(told.iter().all(|t| t.contains(&senders(2))), "{told:?}");
    let v = c.verify("sam");
    assert!(v.text.contains(&senders(2)) && v.text.contains("records/one.md") && v.text.contains("records/two.md") && v.data["unchecked"] == 2, "{}", v.text);
    assert_eq!(c.list("sam").lines().count(), 2);
    // (2): another member's checked text, with no question about the two.
    put(&c.team("sam").join("records/three.md"), "# Three\n\nBoats leave.\n");
    c.sam_reads("three.md");
    let r = c.publish("sam", "yes").went();
    assert!(r.question().contains(&senders(2)) && !r.question().contains("one.md: "), "{}", r.question());
    assert!(c.pull("maya").text.contains(&senders(2)));
    // At each pull, also with nothing new.
    assert!(c.pull("maya").text.contains(&senders(2)));
    // (3): changed and sent by override again, then changed and checked.
    put(&c.team("sam").join("records/one.md"), "# One\n\nBoats leave at noon.\n");
    let r = c.publish("sam", "override: the reason stays here").went();
    assert!(r.question().contains(&senders(2)), "{}", r.question());
    put(&c.team("sam").join("records/one.md"), "# One\n\nBoats leave at one.\n");
    c.sam_reads("one.md");
    c.publish("sam", "yes").went();
    assert!(c.pull("maya").text.contains(&senders(1)) && !c.list("maya").contains("one.md") && c.list("maya").contains("two.md"));
    // The other, unchanged, leaves the list once somebody whose library holds its check publishes.
    c.sam_reads("two.md");
    let r = c.publish("sam", "yes").went();
    assert!(!r.question().contains("The senders say"), "{}", r.question());
    let out = c.pull("maya");
    assert!(!out.text.contains("The senders say") && out.data["unchecked"] == 0 && !c.team("maya").join(".delphi-unchecked").exists(), "{}", out.text);
    // (6)
    let all = Command::new("git").current_dir(c.team("sam")).args(["log", "-p", "--all"]).output().unwrap();
    let all = String::from_utf8_lossy(&all.stdout);
    assert!(all.contains(".delphi-unchecked") && !all.contains("sails at six") && !all.contains("the reason stays"));
}

#[test]
fn share_3_the_list_comes_from_the_signed_snapshot_and_is_written_after_an_answer() {
    let c = Crew::new(&["one.md", "two.md"]);
    c.start("override");
    let list = c.team("maya").join(".delphi-unchecked");
    // (7)
    let was = c.list("maya");
    put(&c.team("maya").join("records/three.md"), "# Three\n\nBoats leave.\n");
    c.publish("maya", "yes").stopped();
    assert_eq!(c.list("maya"), was);
    fs::remove_file(c.team("maya").join("records/three.md")).unwrap();
    // (4): emptied by hand, with a checked text beside it.
    fs::write(&list, "").unwrap();
    put(&c.team("maya").join("records/four.md"), "# Four\n\nBoats leave.\n");
    c.w.reply(&c.team("maya").join("records/four.md"), "", READY);
    assert!(c.publish("maya", "yes").went().question().contains(&senders(2)));
    assert_eq!(c.list("maya"), was);
    assert!(c.pull("sam").text.contains(&senders(2)));
    // One that is gone leaves it, and one that only moved is new.
    git(&c.team("maya"), &["mv", "records/one.md", "records/moved.md"]);
    let r = c.publish("maya", "override").went();
    assert!(r.question().contains("records/moved.md: ") && r.question().contains(&senders(2)), "{}", r.question());
    assert!(!c.list("maya").contains("one.md") && c.list("maya").contains("moved.md"));
    // (5)
    c.pull("sam");
    fs::write(c.team("sam").join(".delphi-unchecked"), "").unwrap();
    let out = c.w.run("sam", "", &["share", "verify"]).out;
    assert!(out.code == 1 && out.verdict.contains("differs"), "{}", out.verdict);
}

#[test]
fn share_3_a_list_that_cannot_be_read_is_said_to_be_unknown_and_made_anew() {
    // (8)
    for broken in ["0123456789abcdef records/one.md\n0123456789abcdef records/one.md\n", "two texts\n", "0123456789abcdef \n"] {
        let c = Crew::new(&["one.md", "two.md"]);
        c.start("override");
        // Signed by a member, with a list no code of ours wrote.
        let dir = c.team("sam");
        put(&dir.join(".delphi-unchecked"), broken);
        let sam = delphi_xenia::identity::Identity::load(&c.w.path("sam/library/.local/share.key")).unwrap();
        let snapshot = delphi_layers::team_snapshot(&dir).unwrap();
        put(&dir.join(delphi_layers::SNAPSHOT_FILES), &snapshot);
        let prev = delphi_xenia::bundle_sig::BundleSig::parse(&fs::read(dir.join(delphi_layers::SNAPSHOT_SIG)).unwrap()).unwrap();
        let next = delphi_xenia::time::parse_utc(&prev.signed_at).unwrap() + 1;
        while std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 <= next {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let next_at = delphi_xenia::time::format_utc(next);
        put(&dir.join(delphi_layers::SNAPSHOT_SIG), &delphi_xenia::team_sig::sign(&sam, "crew", snapshot.as_bytes(), &next_at).unwrap().to_json());
        git(&dir, &["-c", "user.name=Sam", "-c", "user.email=sam@example.invalid", "commit", "-qam", "next"]);
        git(&dir, &["push", "-q", "origin", "HEAD:main"]);
        for out in [c.pull("maya"), c.verify("maya")] {
            assert!(out.text.contains("is not known") && !out.text.contains("The senders say") && out.data["unchecked"].is_null(), "{}", out.text);
        }
        c.w.reply(&c.team("maya").join("records/two.md"), "", READY);
        let r = c.publish("maya", "yes").stopped();
        assert!(r.question().contains("records/one.md: no reader's reply") && r.out.verdict.contains("1 of 2 texts"), "{}", r.question());
        c.publish("maya", "override").went();
        assert!(c.list("maya").lines().count() == 1 && c.list("maya").ends_with(" records/one.md\n"), "{}", c.list("maya"));
        assert!(c.verify("maya").text.contains(&senders(1)));
    }
}

#[test]
fn chk_23_layer_5_a_page_that_take_copied_with_a_web_source_can_pass() {
    let w = World::new();
    put(&w.path("work/tide.md"), &format!("# Tide tables, 48th year. Part 7\n\nThe harbour tide {LAG}, as measured over one whole year by the harbour office at the old quay.\n"));
    let (out, code) = w.bin(&["capture", "tide.md", "--address", "https://example.org/2019/tide-7734"]);
    assert_eq!(code, 0, "{out}");
    let id = out.split_whitespace().find_map(|w| w.strip_prefix("s-")).unwrap().trim_end_matches(['.', ',', ':', ']', ')']).to_string();
    let (out, code) = w.bin(&["finding", "save", "--question", "q", "--conclusion", "The tide lags", "--status", "confirmed", "--evidence", &format!("[s-{id}]")]);
    assert_eq!(code, 0, "{out}");
    let finding = out.lines().find(|l| l.ends_with(".md")).unwrap().to_string();
    assert_eq!(w.run("maya", "", &["bundle", "take", w.path("Harbour").to_str().unwrap(), &finding]).out.code, 0);
    let page = fs::read_dir(w.path("Harbour/knowledge")).unwrap().flatten().map(|e| e.path()).next().unwrap();
    let text = fs::read_to_string(&page).unwrap();
    let row = text.lines().find(|l| l.contains("tide-7734")).unwrap_or_else(|| panic!("{text}")).to_string();
    w.reply(&page, "1. The tide lags\n", &format!("1. holds\n{READY}"));
    w.make("yes").went();
    // What is dressed up as such a row is held to its source as before.
    for (i, not) in [row.replace("7734", "7735"), row.replace("48th", "49th"), row.replace("Part 7", "Part 7 of 90"), format!("{row} It rose 312 percent."), row.replace(" (captured", " and 312 boats (captured")].iter().enumerate() {
        put(&page, &text.replace(&row, not));
        let r = w.make("yes").stopped();
        assert!(r.question().contains("`check` failed"), "{i}: {not}\n{}", r.question());
    }
}

#[test]
fn chk_23_layer_5_a_source_row_may_have_a_number_that_stands_only_in_the_pages_title() {
    let w = World::new();
    let body = format!("The harbour tide {LAG}, as measured over one whole year by the harbour office at the old quay.");
    put(&w.path("work/rules.html"), &format!("<html><head><title>Ten rules, volume 43</title></head><body><h1>Rules for tides</h1><p>{body}</p></body></html>"));
    let (out, code) = w.bin(&["capture", "rules.html", "--address", "https://example.org/rules"]);
    assert_eq!(code, 0, "{out}");
    let id = out.lines().find_map(|l| l.strip_prefix("source: s-")).unwrap().to_string();
    let (out, code) = w.bin(&["finding", "save", "--question", "q", "--conclusion", "The tide lags", "--status", "confirmed", "--evidence", &format!("[s-{id}]")]);
    assert_eq!(code, 0, "{out}");
    let finding = out.lines().find(|l| l.ends_with(".md")).unwrap().to_string();
    assert_eq!(w.run("maya", "", &["bundle", "take", w.path("Harbour").to_str().unwrap(), &finding]).out.code, 0);
    let page = fs::read_dir(w.path("Harbour/knowledge")).unwrap().flatten().map(|e| e.path()).next().unwrap();
    let text = fs::read_to_string(&page).unwrap();
    let row = text.lines().find(|l| l.contains("Ten rules, volume 43: https://example.org/rules")).unwrap_or_else(|| panic!("{text}")).to_string();
    w.reply(&page, "1. The tide lags\n", &format!("1. holds\n{READY}"));
    w.make("yes").went();
    // Only the title and the address stored for that source are let through, and nothing beside them.
    for not in [row.replace("volume 43", "volume 44"), row.replace("/rules", "/rules-43"), format!("{row} It rose 43 percent.")] {
        put(&page, &text.replace(&row, &not));
        let r = w.make("yes").stopped();
        assert!(r.question().contains("`check` failed") && r.question().contains("is not in what this cites"), "{not}\n{}", r.question());
    }
}

#[test]
fn chk_23_what_is_to_be_done_next_fits_what_is_wrong() {
    let w = World::new();
    const MEND: &str = "correct the text first; a corrected text needs a new reply";
    let next = |w: &World| w.make("yes").stopped().out.next;
    w.page("quay.md", "# Quay\n\nSee [it](gone.md).\n");
    assert!(next(&w).contains(MEND) && !next(&w).contains("have a reader"), "{}", next(&w));
    for (i, says) in ["Ready to send: no, the year is missing", "1. wrong: it is wet\nReady to send: yes", "1. stretched: it is wet\nReady to send: yes"].iter().enumerate() {
        w.page("quay.md", &format!("# Quay {i}\n\nBoats wait.\n"));
        w.read("quay.md", "1. The quay is dry.\n", says);
        assert!(next(&w).contains(MEND) && !next(&w).contains("have a reader"), "{}", next(&w));
    }
    w.page("new.md", "# New\n");
    assert!(next(&w).contains(MEND) && next(&w).contains("have a reader"), "{}", next(&w));
    fs::remove_file(w.path("Harbour/knowledge/quay.md")).unwrap();
    assert!(!next(&w).contains(MEND) && next(&w).contains("have a reader"), "{}", next(&w));
}

#[test]
fn chk_23_share_7_a_share_with_no_new_text_says_what_it_did_not_look_at() {
    let w = World::new();
    let crew = w.path("crew");
    fs::create_dir_all(&crew).unwrap();
    git(&crew, &["init", "-q", "-b", "main"]);
    put(&crew.join("report.txt"), "Boats wait.\n");
    let r = w.run("maya", "no", &["share", "start", crew.to_str().unwrap()]);
    assert!(r.question().contains("No Markdown text is new or changed; 1 other file was not looked at.") && r.question().contains("report.txt"), "{}", r.question());
}

#[test]
fn chk_23_share_5_a_log_that_cannot_be_written_hides_neither_the_question_nor_the_reason() {
    let w = World::new();
    w.page("quay.md", "# Quay\n\nBoats wait.\n");
    fs::create_dir_all(w.path("maya/library/.local/send-log.txt")).unwrap();
    let (out, code) = w.bin(&["bundle", "make", w.path("Harbour").to_str().unwrap()]);
    assert!(code == 2 && out.contains("quay.md: no reader's reply") && out.contains("in a terminal window") && out.contains("could not be written in"), "{out}");
    let r = w.make("yes");
    assert!(r.out.code == 2 && r.out.verdict.contains("could not be written in"), "{}", r.out.verdict);
}

#[test]
fn chk_23_chk_18_every_command_of_the_section_before_it_goes_out_runs() {
    let w = World::new();
    let skill = fs::read_to_string(release().join("skills/fresh-read/SKILL.md")).unwrap();
    let section = skill.split("\n## ").find(|s| s.starts_with("Before it goes out")).unwrap();
    let commands: Vec<&str> = section.split('`').skip(1).step_by(2).filter_map(|c| c.strip_prefix("delphi ")).collect();
    assert!(commands.len() >= 2, "{section}");
    put(&w.path("work/page.md"), "# Quay\n");
    let (seen, _) = w.bin(&["check", "page.md"]);
    let print = &seen.split_once("Fingerprint: ").unwrap().1[..16];
    put(&w.path("work/answer.md"), &format!("Read: {print}\n1. holds\n{READY}\n"));
    put(&w.path("work/list.md"), "1. The quay is dry.\n");
    for command in commands {
        let filled = command.replace("<file>", "page.md").replace("<answer>", "answer.md").replace("<list>", "list.md");
        let (out, code) = w.bin(&filled.split(' ').collect::<Vec<_>>());
        assert!(code == 0 && !filled.contains('<'), "`{command}`: {out}");
    }
}

#[test]
fn chk_23_chk_18_the_question_says_what_a_later_yes_settled_and_what_was_passed_over() {
    let w = World::new();
    w.page("quay.md", "# Quay\n\nBoats wait. Write `[s-nope]`.\n");
    w.read("quay.md", "", "Ready to send: yes, once mended");
    w.read("quay.md", "", READY);
    let r = w.make("yes").went();
    assert!(r.question().contains("Passed on a later yes, after a reader said `yes, once mended`: ") && r.question().contains("quay.md\n"), "{}", r.question());
    assert!(r.question().contains("1 citation in backticks in 1 text was passed over as an example"), "{}", r.question());
    w.read("quay.md", "", "Ready to send: no");
    assert!(!w.make("yes").stopped().question().contains("Passed on a later yes"));
}
