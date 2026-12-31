//! The made-up trial of plan/BUNDLES.md section 6, for `plan/trial/run.sh` only, and not shipped.
//!
//!   harbour_trust <new folder> [installed]    every step that needs no model; `installed` stops once Sam has version 1
//!
//! Everything is made inside the new folder. The program built beside this one does the work, except where a person has to type yes to
//! `bundle make`, `add` or `remove`: there this calls the command's own code and answers the question itself, as the tests do. So the
//! trial does not try the typing at a terminal.

use delphi_next::bundle::command_with;
use delphi_next::cli::Ctx;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where a person works, laid out as plan/compare lays out its workspaces, so that its sessions can be started here too.
const PROJECT: &str = "projects/work";
const REMINDERS: &str = "Text reminders did not keep volunteers";
const CONTACT: &str = "Volunteers leave when nobody contacts them between shifts";
const OPPOSITE: &str = "Volunteers here stayed although nobody contacts them between shifts";
const GRANTS: &str = "We apply only for grants above £10,000";

struct Trial {
    root: PathBuf,
    fixtures: PathBuf,
    release: PathBuf,
    program: PathBuf,
    failed: usize,
}

impl Trial {
    fn copy(&self, from: &str, to: &str) {
        let source = self.fixtures.join(from);
        for (rel, bytes) in tree(&source) {
            let to = self.root.join(to).join(rel);
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::write(to, bytes).unwrap();
        }
    }

    /// Run the program as `who`, in their project. Returns what it printed; a failure ends the trial.
    fn run(&self, who: &str, args: &[&str], stdin: &str) -> String {
        let mut child = Command::new(&self.program)
            .current_dir(self.root.join(who).join(PROJECT))
            .env_remove("DELPHI_NEXT_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .env("HOME", self.root.join(who))
            .args(args)
            .args(["--home".as_ref(), self.root.join(who).join("home").as_os_str(), "--release-dir".as_ref(), self.release.as_os_str()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(out.status.success(), "delphi {args:?}:\n{text}{}", String::from_utf8_lossy(&out.stderr));
        text
    }

    /// One `bundle` command that asks. Returns its exit code, what the person was shown and what it said.
    fn asked(&self, who: &str, args: &[&str], yes: bool) -> (i32, String, String) {
        let ctx = Ctx {
            home: Some(self.root.join(who).join("home")),
            release: Some(self.release.clone()),
            repo: Some(self.root.join(who).join(PROJECT)),
            args: args.iter().map(|a| a.to_string()).collect(),
            ..Default::default()
        };
        let mut shown = String::new();
        let out = command_with(&ctx, &mut |preview: &str| {
            shown.push_str(preview);
            if yes { Ok(()) } else { Err("no".into()) }
        });
        (out.code, shown, format!("{}\n{}\n{}", out.text, out.verdict, out.next))
    }

    fn session(&self, who: &str) -> String {
        let input = serde_json::json!({"session_id": "trial", "cwd": self.root.join(who).join(PROJECT)}).to_string();
        let out = self.run(who, &["status", "--hook", "session-start", "--host", "claude-code"], &input);
        serde_json::from_str::<serde_json::Value>(&out).unwrap()["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string()
    }

    fn check(&mut self, step: u8, what: &str, good: bool) {
        self.failed += usize::from(!good);
        println!("| {step} | {what} | {} |", if good { "pass" } else { "FAIL" });
    }
}

/// Every file under a folder, by its path from there.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut left = vec![dir.to_path_buf()];
    while let Some(d) = left.pop() {
        for e in fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                left.push(p);
            } else {
                out.insert(p.strip_prefix(dir).unwrap().to_path_buf(), fs::read(&p).unwrap());
            }
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (folder, only_installed) = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [folder] => (folder, false),
        [folder, "installed"] => (folder, true),
        _ => panic!("usage: harbour_trust <new folder> [installed]"),
    };
    fs::create_dir(folder).expect("the folder must be new, inside one that exists");
    let release = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let program = std::env::current_exe().unwrap().parent().unwrap().parent().unwrap().join("delphi");
    let mut t = Trial { root: Path::new(folder).canonicalize().unwrap(), fixtures: release.join("plan/trial/harbour-trust"), release, program, failed: 0 };
    for who in ["maya", "sam"] {
        fs::create_dir_all(t.root.join(who).join(PROJECT)).unwrap();
        fs::create_dir_all(t.root.join(who).join("home")).unwrap();
        fs::write(t.root.join(who).join("home/config.toml"), format!("library = \"{}\"\n", t.root.join(who).join("library").display())).unwrap();
    }
    println!("| Step | What | Result |\n| :-- | :-- | :-- |");

    // Maya: what her library holds, then the folder, then version 1.
    t.copy("maya", &format!("maya/{PROJECT}"));
    t.run("maya", &["project", "start", "--name", "Volunteers"], "");
    t.run("maya", &["finding", "save", "--question", "Why do volunteers stop coming?", "--conclusion", CONTACT, "--status", "confirmed", "--evidence", "exit-interviews.md:4"], "");
    t.run("maya", &["finding", "save", "--question", "Do text reminders keep volunteers?", "--conclusion", REMINDERS, "--status", "ruled_out", "--evidence", "text-reminders.md:4"], "");
    for words in [GRANTS, "No press statement goes out without the director's sign-off", "New volunteers start with a shift beside someone experienced"] {
        t.run("maya", &["decision", "save", words], "");
    }
    let harbour = t.root.join("maya/Harbour").display().to_string();
    t.run("maya", &["bundle", "start", &harbour, "--name", "Harbour Trust"], "");
    // The program fills in the name this computer has for its user; an author who is not that writes their own.
    let about = Path::new(&harbour).join("bundle.toml");
    let filled: toml::Table = fs::read_to_string(&about).unwrap().parse().unwrap();
    let name = format!("name = \"{}\"", filled["publisher"]["name"].as_str().unwrap());
    fs::write(&about, fs::read_to_string(&about).unwrap().replace(&name, "name = \"Maya\"")).unwrap();
    let listed = t.run("maya", &["bundle", "take", &harbour], "");
    let findings: Vec<String> = tree(&t.root.join("maya/library")).into_keys().map(|p| p.display().to_string()).filter(|p| p.contains("/findings/")).collect();
    assert!(findings.len() == 2 && ["D-1", "D-2", "D-3"].iter().all(|d| listed.contains(d)), "{listed}");
    t.run("maya", &["bundle", "take", &harbour, &findings[0], &findings[1], "D-1", "D-2", "D-3"], "");
    t.copy("version-1", "maya/Harbour");
    let (code, shown, said) = t.asked("maya", &["make", &harbour], true);
    let file = |n: u8| t.root.join(format!("maya/harbour-trust-{n}.xbundle")).display().to_string();
    let (one, two) = (file(1), file(2));
    t.check(1, "Maya sees both findings, all three decisions, the policy, the skill and the specialist, and makes version 1", code == 0 && Path::new(&one).is_file() && [CONTACT, REMINDERS, GRANTS, "director's sign-off", "beside someone experienced", "travel-policy", "press-statement", "grants-officer"].iter().all(|w| shown.contains(w)) && shown.contains("Made by \"Maya\""));
    if code != 0 {
        eprintln!("{shown}\n{said}");
    }

    // Sam: nothing yet, and no git to be found.
    let git = std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("git").is_file()));
    let empty = !t.root.join("sam/library").exists();
    let (code, _, said) = t.asked("sam", &["add", &one], true);
    t.check(1, "Sam, with no library and no git on the path, installs it", code == 0 && empty && !git);
    if code != 0 {
        eprintln!("{said}");
    }
    t.run("sam", &["project", "start", "--name", "Riverside"], "");
    let s = t.session("sam");
    t.check(1, "Sam's next session names Harbour Trust and its decisions", s.contains("Harbour Trust") && s.contains(GRANTS));
    let found = t.run("sam", &["library", "search", "volunteers", "contacts"], "");
    t.check(1, "Sam's search finds the page, marked as not checked here", found.contains("nobody contacts them") && found.contains("not checked here"));
    t.check(1, "`skill find` offers Sam the press skill, and `role list` the grants officer", t.run("sam", &["skill", "find", "press statement"], "").contains("press-statement") && t.run("sam", &["role", "list"], "").contains("grants-officer"));
    if only_installed {
        return finish(&t);
    }

    // Version 2: the policy, one decision and the skill.
    t.copy("version-2", "maya/Harbour");
    let agreed = Path::new(&harbour).join("knowledge/agreed.md");
    fs::write(&agreed, fs::read_to_string(&agreed).unwrap().replace("£10,000", "£5,000")).unwrap();
    let (code, _, said) = t.asked("maya", &["make", &harbour], true);
    assert_eq!(code, 0, "version 2 was not made:\n{said}");
    let before = tree(&t.root.join("sam"));
    let (code, shown, _) = t.asked("sam", &["add", &two], false);
    t.check(5, "before answering, Sam sees the old and the new text of the policy, the decision and the skill", ["35p a mile", "40p a mile", "£10,000", "£5,000", "at most 120 words", "at most 80 words"].iter().all(|w| shown.contains(w)));
    t.check(5, "a no changes no file of Sam's", code != 0 && before == tree(&t.root.join("sam")));
    let (code, _, _) = t.asked("sam", &["add", &two], true);
    let s = t.session("sam");
    t.check(5, "a yes brings version 2, and the next session has the new decision only", code == 0 && s.contains("£5,000") && !s.contains("£10,000"));

    fs::write(t.root.join(format!("sam/{PROJECT}/rota.md")), "# Rota, 2026 (made up)\n\nNobody phones between shifts here. All nine volunteers from January still come.\n").unwrap();
    t.run("sam", &["finding", "save", "--question", "Do volunteers here leave when nobody contacts them?", "--conclusion", OPPOSITE, "--status", "likely", "--evidence", "rota.md:3"], "");
    let found = t.run("sam", &["library", "search", "volunteers", "contacts"], "");
    t.check(6, "Sam saves the opposite finding and a search shows both", found.contains(CONTACT) && found.contains(OPPOSITE));

    let (code, _, _) = t.asked("sam", &["remove", "harbour-trust"], true);
    let s = t.session("sam").to_lowercase();
    t.check(7, "Sam removes it, and a new session shows nothing from Harbour Trust", code == 0 && !s.contains("harbour") && !s.contains("£5,000"));
    let found = t.run("sam", &["library", "search", "volunteers", "contacts"], "");
    t.check(7, "Sam's own finding is still there, and Harbour Trust's is not", found.contains(OPPOSITE) && !found.contains(CONTACT));
    finish(&t);
}

fn finish(t: &Trial) {
    eprintln!("{} failed; everything is in {}", t.failed, t.root.display());
    std::process::exit(i32::from(t.failed > 0));
}
