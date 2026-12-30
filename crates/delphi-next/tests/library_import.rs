//! Contract tests for the numbered checks of LIB-9: an old 0.7 library brought across with its days, its findings and its projects.
//! Every library here is made up.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const OLD: &str = "0123456789abcdef0123456789abcdef";

struct World {
    t: tempfile::TempDir,
}

impl World {
    fn new() -> World {
        let w = World { t: tempfile::tempdir().unwrap() };
        for d in ["old", "home", "work"] {
            std::fs::create_dir_all(w.path(d)).unwrap();
        }
        w.old("workspaces/w/local/projects.json", &format!(r#"{{"schema":1,"projects":{{"{OLD}":{{"project_id":"{OLD}","display_name":"tide-work","root":"/gone/tides"}}}}}}"#));
        w
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.t.path().join(rel)
    }

    fn old(&self, rel: &str, text: &str) {
        let path = self.path("old").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A finding as 0.7 wrote it, in a session that names its project.
    fn old_finding(&self, session: &str, name: &str, status: &str, title: &str, conclusion: &str, more: &str) {
        self.old(&format!("workspaces/w/local/sessions/{session}/scope"), OLD);
        self.old(
            &format!("workspaces/w/local/sessions/{session}/findings/{name}.md"),
            &format!(
                "---\nid: {session}/{name}\ntitle: {title}\nauthor: scout\nrole: scout\ntimestamp: 2026-11-03T09:10:11.123Z\nstatus: active\nsource_type: external_untrusted\nkind: finding\nlabel: agent finding, not validated\nfinding_status: {status}\nconfidence: medium\nsource_mission: {session}\n{more}tags:\n- finding\n---\n# {title}\n\nConclusion ({}): {conclusion}\n\nWhat this is for (the writer's note, not evidence): a test.\n\n## Evidence\n\n- `src/gone.rs#L1-L2`: the line [s-nothing-1]\n\n## Ruled out\n\n- The wind: it blew the other way\n\n## How verified\n\nBy hand.\n",
                status.replace('_', " ")
            ),
        );
    }

    fn project(&self) -> String {
        let (out, code) = self.run(&["project", "start", "--name", "Harbour", "--json"]);
        assert_eq!(code, 0, "{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        v["id"].as_str().unwrap().to_string()
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        self.run_with(args, "")
    }

    fn run_with(&self, args: &[&str], stdin: &str) -> (String, i32) {
        use std::io::Write;
        let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
        c.env("HOME", self.path("home")).env("DELPHI_NEXT_HOME", self.path("home/settings")).env_remove("DELPHI_SEAT").env_remove("CLAUDECODE");
        std::fs::create_dir_all(self.path("home/settings")).unwrap();
        std::fs::write(self.path("home/settings/config.toml"), format!("library = \"{}\"\n", self.path("lib").display())).unwrap();
        let mut child = c.current_dir(self.path("work")).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
        let o = child.wait_with_output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap_or(-1))
    }

    fn import(&self, more: &[&str]) -> (String, i32) {
        let old = self.path("old").display().to_string();
        self.run(&[&["import", &old][..], more].concat())
    }

    fn lib(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path("lib").join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    fn start_text(&self) -> String {
        let input = serde_json::json!({"session_id": "s1", "cwd": self.path("work"), "hook_event_name": "SessionStart", "source": "startup"}).to_string();
        let mut all = String::new();
        for event in ["session-start", "session-start-more"] {
            let (out, code) = self.run_with(&["status", "--hook", event, "--host", "claude-code"], &input);
            assert_eq!(code, 0, "{out}");
            all.push_str(&out);
        }
        all
    }
}

fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    walkdir::WalkDir::new(root).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| (e.path().strip_prefix(root).unwrap().to_path_buf(), std::fs::read(e.path()).unwrap())).collect()
}

fn records(all: &BTreeMap<PathBuf, Vec<u8>>) -> BTreeMap<PathBuf, Vec<u8>> {
    all.iter().filter(|(p, _)| p.starts_with("projects") || p.starts_with(".captures")).map(|(p, b)| (p.clone(), b.clone())).collect()
}

#[test]
fn lib_9_1_an_old_finding_keeps_its_day_and_is_not_confirmed() {
    let w = World::new();
    let id = w.project();
    w.old_finding("host-1", "why-tides-lag", "confirmed", "Why do tides lag?", "the \"channel\" holds 62 minutes of water", "");
    let (out, code) = w.import(&["--project", &format!("{OLD}={id}")]);
    assert_eq!(code, 0, "{out}");
    let rel = format!("projects/{id}/findings/2026-11-03-why-tides-lag.md");
    let text = w.lib(&rel);
    let (front, body) = delphi_next::frontmatter::split(&text);
    assert_eq!(front.text("title"), Some("Why do tides lag?"));
    assert_eq!(front.text("conclusion"), Some("the \"channel\" holds 62 minutes of water"), "{text}");
    assert!(text.contains("\ndate: 2026-11-03\n") && text.contains("\nimported: yes\n"), "{text}");
    assert_eq!(front.text("old_status"), Some("confirmed"));
    assert_eq!(front.text("status"), None);
    assert_eq!(front.text("old_path"), Some("workspaces/w/local/sessions/host-1/findings/why-tides-lag.md"));
    assert!(body.contains("## How verified\n\nBy hand."), "the text is whole: {body}");
    for mark in ["label:", "confidence:", "author:", "tags:"] {
        assert!(!text.contains(mark), "{mark} crossed: {text}");
    }

    let (found, code) = w.run(&["library", "search", "channel"]);
    assert!(code == 0 && found.contains("imported, not checked here") && !found.contains("failed)"), "{found}");
    let (found, _) = w.run(&["library", "search", "channel", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&found).unwrap();
    assert_eq!(v["hits"][0]["mark"], "imported, not checked here", "{found}");

    let file = w.path("lib").join(&rel).display().to_string();
    let (checked, code) = w.run(&["check", &file]);
    assert_eq!(code, 0, "{checked}");
    assert!(checked.contains("noted: imported, not checked here") && checked.contains(" 0 failed"), "{checked}");
}

#[test]
fn lib_9_1_a_status_given_here_is_held_to_the_evidence_again() {
    let w = World::new();
    let id = w.project();
    w.old_finding("host-1", "tide", "confirmed", "Why?", "the channel", "");
    assert_eq!(w.import(&["--project", &format!("{OLD}={id}")]).1, 0);
    let path = w.path("lib").join(format!("projects/{id}/findings/2026-11-03-tide.md"));
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("imported: yes\n", "imported: yes\nstatus: confirmed\n")).unwrap();
    let (out, code) = w.run(&["check", path.to_str().unwrap()]);
    assert!(code == 1 && out.contains("LIB-10 failed") && !out.contains("not checked here"), "{out}");
    let (found, _) = w.run(&["library", "search", "channel"]);
    assert!(!found.contains("not checked here"), "{found}");
}

#[test]
fn lib_9_1_a_replaced_old_finding_says_so_and_its_link_is_listed() {
    let w = World::new();
    w.old_finding("host-1", "tide", "likely", "Why?", "the channel", "superseded_by: host-2/tide\n");
    let path = w.path("old/workspaces/w/local/sessions/host-1/findings/tide.md");
    let text = std::fs::read_to_string(&path).unwrap().replace("status: active", "status: superseded");
    std::fs::write(&path, text).unwrap();
    let (out, code) = w.import(&["--json"]);
    assert_eq!(code, 0, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let id = v["projects"][0]["id"].as_str().unwrap();
    assert!(w.lib(&format!("projects/{id}/findings/2026-11-03-tide.md")).contains("old_status: \"likely, superseded\"\n"));
    assert!(v["skipped"].to_string().contains("tide.md: the link in `superseded_by`"), "{v}");
}

#[test]
fn lib_9_2_an_old_ruled_out_finding_stops_nobody() {
    let w = World::new();
    let id = w.project();
    w.old_finding("host-1", "wind", "ruled_out", "Does the wind do it?", "quollgate winds cause the lag", "");
    assert_eq!(w.import(&["--project", &format!("{OLD}={id}")]).1, 0);
    let rel = format!("projects/{id}/findings/2026-11-03-wind.md");
    assert!(w.lib(&rel).contains("old_status: \"ruled_out\"\n"));
    // One saved here, so that both texts do hold what was ruled out.
    std::fs::write(w.path("lib").join(format!("projects/{id}/findings/2026-12-01-moon.md")), "---\nquestion: Q\nconclusion: zorblatt moons cause the lag\nstatus: ruled_out\ndate: 2026-12-01\nevidence:\n  - \"[s-x]\"\n---\n").unwrap();
    let (list, code) = w.run(&["decision", "list"]);
    assert!(code == 0 && list.contains("zorblatt") && !list.contains("quollgate"), "{list}");
    let start = w.start_text();
    assert!(start.contains("zorblatt") && !start.contains("quollgate"), "{start}");
    // Where its conclusion is shown, what 0.7 called it stands beside it: read alone it says the opposite.
    let (found, _) = w.run(&["library", "search", "quollgate"]);
    assert!(found.contains("imported, not checked here; 0.7 called it ruled out"), "{found}");
    let note = std::fs::read_to_string(w.path("work/DELPHI-INDEX.md")).unwrap();
    let (_, findings) = note.split_once("## Findings").unwrap();
    assert!(findings.contains("quollgate winds cause the lag (imported, not checked here; 0.7 called it ruled out, findings/"), "{note}");
}

#[test]
fn lib_9_3_every_record_keeps_its_day_or_says_it_is_unknown() {
    let w = World::new();
    let id = w.project();
    let p = format!("project: {OLD}\n");
    w.old("memory/shared/dated.md", &format!("---\n{p}created: 2026-10-01T23:59:59.999Z\n---\nA pelican note.\n"));
    w.old("memory/agents/scout/lessons.md", &format!("---\n{p}timestamp: 2026-10-02T00:00:00Z\n---\n# Lessons\n\nA pelican lesson.\n"));
    w.old("memory/shared/undated.md", &format!("---\n{p}---\nA pelican without a day.\n"));
    w.old("memory/shared/garbled.md", &format!("---\n{p}created: 2026-02-31\n---\nA pelican on a day that is none.\n"));
    w.old("library/pages/dated.md", &format!("---\n{p}created: 2026-10-03\nlast_confirmed: 2026-10-09\n---\n# Pelicans\n\nA page.\n"));
    w.old("library/pages/undated.md", &format!("---\n{p}---\n# Pelicans\n\nA page.\n"));
    w.old("workspaces/w/local/summaries/read.md", &format!("---\n{p}retrieved: 2026-10-04\nimported: 2026-10-08\n---\n# Pelicans\n\nA summary.\n"));
    w.old("library/sources/dated/meta.json", &format!(r#"{{"title":"Dated","project":"{OLD}","retrieved":"2026-10-05T01:02:03.004Z","last_checked":"2026-10-08T01:02:03.004Z"}}"#));
    w.old("library/sources/undated/meta.json", &format!(r#"{{"title":"Undated","project":"{OLD}"}}"#));
    w.old("research/topics/t1/record.json", &format!(r#"{{"topic_id":"t1","question":"Q","project":"{OLD}","created":"2026-10-06T00:00:00Z","updated":"2026-10-08T00:00:00Z"}}"#));
    w.old("research/topics/t2/record.json", &format!(r#"{{"topic_id":"t2","question":"Q","project":"{OLD}"}}"#));
    w.old_finding("host-1", "undated", "open", "Why?", "unknown", "");
    let f = w.path("old/workspaces/w/local/sessions/host-1/findings/undated.md");
    let text = std::fs::read_to_string(&f).unwrap().replace("timestamp: 2026-11-03T09:10:11.123Z\n", "");
    std::fs::write(&f, text).unwrap();

    let (out, code) = w.import(&["--project", &format!("{OLD}={id}")]);
    assert_eq!(code, 0, "{out}");
    for (rel, line) in [
        ("research/memory-shared-dated.md", "date: 2026-10-01"),
        ("research/memory-agents-scout-lessons.md", "date: 2026-10-02"),
        ("research/memory-shared-undated.md", "date: day unknown"),
        ("research/memory-shared-garbled.md", "date: day unknown"),
        ("pages/dated.md", "date: 2026-10-03"),
        ("pages/undated.md", "date: day unknown"),
        ("pages/read.md", "date: 2026-10-04"),
        ("sources/dated.md", "captured: 2026-10-05"),
        ("sources/undated.md", "captured: day unknown"),
        ("research/t1.md", "date: 2026-10-06"),
        ("research/t2.md", "date: day unknown"),
        ("findings/undated.md", "date: day unknown"),
    ] {
        let text = w.lib(&format!("projects/{id}/{rel}"));
        assert!(text.contains(&format!("\n{line}\n")), "{rel}: {text}");
    }
    // Nothing that lists records by day gives the day of the import, and one saved here is newer than all of them.
    std::fs::write(w.path("lib").join(format!("projects/{id}/pages/ours.md")), "# Written here\n\nToday.\n").unwrap();
    let (status, _) = w.run(&["status"]);
    let newest: Vec<&str> = status.lines().skip_while(|l| *l != "newest:").skip(1).take(5).collect();
    assert!(newest[0].ends_with("page: Written here") && newest[1].starts_with("- 2026-10-06 research") && newest[2].starts_with("- 2026-10-05 source"), "{status}");
    assert_eq!(w.run(&["project", "index"]).1, 0);
    let note = std::fs::read_to_string(w.path("work/DELPHI-INDEX.md")).unwrap();
    let pages: Vec<&str> = note.split_once("## Pages").unwrap().1.lines().filter(|l| l.starts_with("- ")).collect();
    assert!(pages[0].contains("pages/ours.md") && pages[1].contains("pages/read.md") && pages[2].contains("pages/dated.md") && pages[3].contains("pages/undated.md"), "{note}");
}

#[test]
fn lib_9_3_status_says_day_unknown_and_never_today() {
    let w = World::new();
    let id = w.project();
    w.old("library/pages/undated.md", &format!("---\nproject: {OLD}\n---\n# Pelicans\n\nA page.\n"));
    assert_eq!(w.import(&["--project", &format!("{OLD}={id}")]).1, 0);
    let (status, _) = w.run(&["status"]);
    assert!(status.contains("- day unknown page: Pelicans\n"), "{status}");
}

#[test]
fn lib_9_4_an_old_project_goes_into_the_named_one() {
    let w = World::new();
    let id = w.project();
    w.old("memory/shared/a.md", &format!("---\nproject: {OLD}\n---\nOne.\n"));
    w.old("memory/shared/b.md", "---\nproject: Old = Two\n---\nTwo.\n");
    w.old("memory/shared/c.md", "---\nproject: Third\n---\nThree.\n");
    w.old_finding("host-1", "tide", "likely", "Why?", "the channel", "");
    let maps = [format!("{OLD}={id}"), format!("Old = Two={id}")];
    let args = ["--project", &maps[0], "--project", &maps[1]];
    let (dry, code) = w.import(&[&args[..], &["--dry-run"]].concat());
    assert_eq!(code, 0, "{dry}");
    assert!(dry.contains("Harbour: 3 records\n") && dry.contains("Third: 1 records\n"), "{dry}");
    assert!(dry.contains(&format!("--project '{}' --project '{}'", maps[0], maps[1])), "the next command keeps the projects: {dry}");
    let (out, code) = w.import(&args);
    assert_eq!(code, 0, "{out}");
    let sections: Vec<String> = std::fs::read_dir(w.path("lib/projects")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(sections.len(), 2, "{sections:?}");
    assert!(sections.iter().all(|s| *s == id || s.starts_with("third-")), "{sections:?}");
    let registry = w.lib(".local/projects.toml");
    assert!(!registry.contains(OLD) && !registry.contains("tide-work") && !registry.contains("Old = Two"), "{registry}");
    let text = w.lib(&format!("projects/{id}/research/memory-shared-a.md"));
    assert!(text.contains(&format!("project: \"{id}\"")), "{text}");
}

#[test]
fn lib_9_5_a_wrong_old_name_or_project_id_writes_nothing() {
    let w = World::new();
    let id = w.project();
    w.old("memory/shared/a.md", &format!("---\nproject: {OLD}\n---\nOne.\n"));
    let before = tree(&w.path("lib"));
    let cases = [
        (vec![format!("{OLD}=nowhere-123456")], "no project `nowhere-123456`"),
        (vec![format!("{OLD}=Harbour")], "no project `Harbour`"),
        (vec![format!("{OLD}={id}"), format!("other={id}")], "no old project `other`"),
        (vec![OLD.to_string()], "<old name>=<project id>"),
        (vec![format!("={id}")], "<old name>=<project id>"),
    ];
    for (maps, says) in &cases {
        for dry in [&["--dry-run"][..], &[]] {
            let args: Vec<&str> = maps.iter().flat_map(|m| ["--project", m.as_str()]).chain(dry.iter().copied()).collect();
            let (out, code) = w.import(&args);
            assert!(code == 2 && out.contains(says), "{maps:?}: {out}");
            assert_eq!(tree(&w.path("lib")), before, "{maps:?} wrote something");
        }
    }
    let (out, _) = w.import(&["--project", &format!("other={id}")]);
    assert!(out.contains(OLD), "it names the old projects there are: {out}");
    // A library that does not exist yet stays that way.
    let (none, code) = w.import(&["--library", w.path("new").to_str().unwrap(), "--project", &format!("{OLD}={id}")]);
    assert!(code == 2 && !w.path("new").exists(), "{none}");
}

/// Two projects, a shared name, sources with a text, and findings.
fn whole_library(w: &World) {
    w.old("library/pages/tide.md", &format!("---\nproject: {OLD}\ncreated: 2026-10-03\n---\n# Tide\n\nOne.\n"));
    w.old("workspaces/w/local/summaries/tide.md", "---\nproject: Other\nretrieved: 2026-10-04\n---\n# Tide\n\nTwo.\n");
    w.old("memory/shared/note.md", "A note.\n");
    for (n, p) in [("a", OLD), ("b", "Other"), ("c", OLD)] {
        w.old(&format!("library/sources/{n}/meta.json"), &format!(r#"{{"title":"{n}","project":"{p}","address":"https://example.org/{n}","retrieved":"2026-10-05T00:00:00Z","capture_level":"full"}}"#));
        w.old(&format!("library/sources/{n}/source.md"), &format!("The whole text of {n}.\n"));
    }
    w.old_finding("host-1", "tide", "confirmed", "Why?", "the channel", "");
    w.old_finding("host-2", "tide", "ruled_out", "Why else?", "the wind", "");
}

#[test]
fn lib_9_6_a_second_import_writes_nothing_and_lists_what_stands_here() {
    let w = World::new();
    let id = w.project();
    whole_library(&w);
    let old = tree(&w.path("old"));
    let map = format!("{OLD}={id}");
    let (first, code) = w.import(&["--project", &map, "--json"]);
    assert_eq!(code, 0, "{first}");
    let first: serde_json::Value = serde_json::from_str(&first).unwrap();
    let before = tree(&w.path("lib"));
    let (again, code) = w.import(&["--project", &map]);
    assert_eq!(code, 0, "{again}");
    assert_eq!(tree(&w.path("lib")), before, "the second import changed the library");
    assert!(again.contains("wrote 0 files"), "{again}");
    for rel in first["writes"].as_array().unwrap().iter().filter(|r| r.as_str().unwrap().starts_with("projects")) {
        assert!(again.contains(&format!("already here: {}\n", rel.as_str().unwrap())), "{rel}: {again}");
    }
    // One the person changed since is left as it is, and listed.
    let page = first["writes"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).find(|r| r.starts_with(&format!("projects/{id}/pages/tide-"))).unwrap();
    let page = w.path("lib").join(page);
    std::fs::write(&page, "Mine now.\n").unwrap();
    let (third, _) = w.import(&["--project", &map]);
    assert_eq!(std::fs::read_to_string(&page).unwrap(), "Mine now.\n");
    assert!(third.contains("wrote 0 files") && third.contains("library/pages/tide.md: its name is already taken here, by projects/"), "{third}");
    assert_eq!(tree(&w.path("old")), old, "the old library changed");
}

#[test]
fn lib_9_6_a_stopped_import_leaves_each_record_once_with_its_text() {
    let w = World::new();
    let id = w.project();
    whole_library(&w);
    let map = format!("{OLD}={id}");
    let (out, code) = w.import(&["--project", &map, "--json"]);
    assert_eq!(code, 0, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let writes: Vec<&str> = v["writes"].as_array().unwrap().iter().map(|w| w.as_str().unwrap()).collect();
    let whole = records(&tree(&w.path("lib")));
    assert_eq!(whole.keys().filter(|p| p.starts_with(".captures")).count(), 3);
    // However far it came: the files are written in this order, each whole.
    for done in 0..=writes.len() {
        for rel in &writes[done..] {
            std::fs::remove_file(w.path("lib").join(rel)).unwrap();
        }
        let (out, code) = w.import(&["--project", &map]);
        assert_eq!(code, 0, "{out}");
        assert_eq!(records(&tree(&w.path("lib"))), whole, "stopped after {done}");
    }
}

#[test]
fn lib_9_6_a_name_does_not_depend_on_where_a_project_goes() {
    let w = World::new();
    let id = w.project();
    whole_library(&w);
    let names = |lib: &str, maps: &[&str]| {
        let args: Vec<&str> = maps.iter().flat_map(|m| ["--project", m]).chain(["--dry-run", "--json"]).collect();
        let (out, code) = w.import(&args);
        assert_eq!(code, 0, "{lib}{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        let mut all: Vec<String> = v["writes"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().splitn(3, '/').last().unwrap().to_string()).collect();
        all.sort();
        all
    };
    let (one, two) = (format!("{OLD}={id}"), format!("Other={id}"));
    let plain = names("", &[]);
    assert_eq!(plain.iter().filter(|n| n.starts_with("pages/tide")).count(), 2);
    for maps in [&[one.as_str()][..], &[&two], &[&one, &two]] {
        assert_eq!(names("", maps), plain, "{maps:?}");
    }
}

#[test]
fn lib_9_notes_not_yet_filed_and_councils_are_listed_and_not_dropped_in_silence() {
    let w = World::new();
    w.old("workspaces/w/local/projects/p/staged/host-1/n.md", "---\nstatus: active\n---\nStaged.\n");
    w.old("workspaces/w/local/sessions/host-1/councils/001-q.md", "# Council\n");
    w.old("memory/shared/a.md", "One.\n");
    let (out, code) = w.import(&["--dry-run"]);
    assert_eq!(code, 0, "{out}");
    for rel in ["workspaces/w/local/projects/p/staged/host-1/n.md", "workspaces/w/local/sessions/host-1/councils/001-q.md"] {
        assert!(out.contains(&format!("skipped: {rel}: ")), "{rel}: {out}");
    }
}

const SECOND: &str = "aaaabbbbccccddddaaaabbbbccccdddd";
const NAMELESS: &str = "99998888777766669999888877776666";

fn json(w: &World, args: &[&str]) -> serde_json::Value {
    let (out, code) = w.import(&[args, &["--json"]].concat());
    assert_eq!(code, 0, "{out}");
    serde_json::from_str(&out).unwrap()
}

fn has(list: &serde_json::Value, words: &str) -> bool {
    list.as_array().unwrap().iter().any(|line| line.as_str().unwrap().contains(words))
}

#[test]
fn lib_9_an_old_id_becomes_the_projects_name_and_default_is_no_project() {
    let w = World::new();
    let two = format!(r#"{{"projects":{{"{SECOND}":{{"project_id":"{SECOND}","display_name":"","root":"/gone/harbour-wall"}}}}}}"#);
    w.old("workspaces/v/local/projects.json", &two);
    w.old_finding("host-1", "tide", "likely", "Why?", "the channel", "");
    w.old_finding("host-2", "loose", "likely", "Why?", "the wall", "");
    w.old("workspaces/w/local/sessions/host-2/scope", "default\n");
    // A record without a field takes the project its path names, and its own field goes first.
    w.old(&format!("workspaces/v/local/projects/{SECOND}/memory/shared/a.md"), "One.\n");
    w.old(&format!("workspaces/v/local/projects/{SECOND}/memory/shared/b.md"), "---\nproject: tide-work\n---\nTwo.\n");
    w.old("workspaces/v/local/projects/default/memory/shared/c.md", "Three.\n");
    let v = json(&w, &[]);
    let found: Vec<(&str, u64)> = v["projects"].as_array().unwrap().iter().map(|p| (p["name"].as_str().unwrap(), p["records"].as_u64().unwrap())).collect();
    assert_eq!(found, [("harbour-wall", 1), ("tide-work", 2), ("unfiled", 2)], "{v}");
    let registry = w.lib(".local/projects.toml");
    assert!(!registry.contains(OLD) && !registry.contains(SECOND), "{registry}");
}

#[test]
fn lib_9_4_an_old_project_is_sent_by_its_name_or_its_id() {
    for old in [OLD, "tide-work"] {
        let w = World::new();
        let id = w.project();
        w.old_finding("host-1", "tide", "likely", "Why?", "the channel", "");
        w.old("memory/shared/a.md", "---\nproject: tide-work\n---\nOne.\n");
        let v = json(&w, &["--project", &format!("{old}={id}")]);
        assert_eq!(v["projects"], serde_json::json!([{"id": id, "name": "Harbour", "records": 2}]), "{old}");
    }
    let w = World::new();
    let id = w.project();
    std::fs::create_dir_all(w.path("two")).unwrap();
    let (out, _) = w.run(&["project", "start", "--repo", w.path("two").to_str().unwrap(), "--json"]);
    let other = serde_json::from_str::<serde_json::Value>(&out).unwrap()["id"].as_str().unwrap().to_string();
    w.old_finding("host-1", "tide", "likely", "Why?", "the channel", "");
    let before = tree(&w.path("lib"));
    let (out, code) = w.import(&["--project", &format!("{OLD}={id}"), "--project", &format!("tide-work={other}")]);
    assert!(code == 2 && out.contains("into two projects"), "{out}");
    assert_eq!(tree(&w.path("lib")), before);
}

#[test]
fn lib_9_an_old_id_without_a_name_is_listed_and_makes_no_project() {
    let w = World::new();
    let id = w.project();
    let before = std::fs::read(w.path("lib/.local/projects.toml")).unwrap();
    w.old_finding("host-1", "tide", "likely", "Why?", "the channel", "");
    w.old("workspaces/w/local/sessions/host-1/scope", NAMELESS);
    // It has the same name as one that does arrive: which of them gets it stays the same once the first is placed.
    w.old("library/pages/tide.md", &format!("---\nproject: {NAMELESS}\n---\n# Tide\n"));
    w.old("workspaces/w/local/summaries/tide.md", "# Tide\n\nTwo.\n");
    let v = json(&w, &[]);
    assert!(has(&v["notes"], &format!("old project `{NAMELESS}` has no name in the old library: 2 records left out; ")) && has(&v["notes"], &format!("--project {NAMELESS}=<project id>")), "{v}");
    assert!(has(&v["skipped"], "findings/tide.md: ") && has(&v["skipped"], "library/pages/tide.md: "), "{v}");
    assert_eq!(v["writes"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(std::fs::read(w.path("lib/.local/projects.toml")).unwrap(), before, "no project is made of it");
    let (text, _) = w.import(&["--dry-run"]);
    assert!(text.contains(&format!("note: old project `{NAMELESS}`")), "{text}");

    let v = json(&w, &["--project", &format!("{NAMELESS}={id}")]);
    assert!(v["writes"].as_array().unwrap().len() == 2 && has(&v["already_here"], "projects/unfiled/pages/tide-") && !v["writes"].to_string().contains("pages/tide.md"), "{v}");
}

#[test]
fn lib_9_side_files_links_and_folders_not_looked_at_are_told() {
    let w = World::new();
    for n in ["a", "b"] {
        w.old(&format!("library/sources/{n}/meta.json"), &format!(r#"{{"title":"{n}"}}"#));
        w.old(&format!("library/sources/{n}/capture.json"), "{}");
        w.old(&format!("library/sources/{n}/raw"), "<html>");
    }
    w.old("library/sources/a/source.md", "The text.\n");
    w.old("library/sources/a/versions/1/meta.json", "{}");
    w.old("library/sources/a/summary.md", "What it says.\n");
    w.old("ci/junit/1/x.xml", "x");
    w.old("ci/junit/2/x.xml", "x");
    w.old(".hidden/x", "x");
    std::os::unix::fs::symlink(w.path("home"), w.path("old/library/pages")).unwrap();
    std::os::unix::fs::symlink(w.path("nowhere"), w.path("old/library/gone.md")).unwrap();
    let v = json(&w, &["--dry-run"]);
    assert!(has(&v["notes"], "4 side files of 2 sources (raw bytes, capture records) are not copied"), "{v}");
    assert!(!v["skipped"].to_string().contains("capture.json") && !v["skipped"].to_string().contains("a/raw"), "{v}");
    // Where no text was kept, the raw bytes are all there is; and a text is never only counted.
    assert!(has(&v["skipped"], "library/sources/b/raw: ") && has(&v["skipped"], "library/sources/a/summary.md: "), "{v}");
    for link in ["library/pages", "library/gone.md"] {
        assert!(has(&v["skipped"], &format!("{link}: a symbolic link, not followed")), "{link}: {v}");
    }
    assert!(has(&v["notes"], "not looked into: ci (2 files)") && has(&v["notes"], "not looked into: .hidden (1 file)"), "{v}");
    assert!(!v["notes"].to_string().contains("not looked into: library"), "{v}");
}

#[test]
fn lib_9_no_record_arrives_under_the_name_of_the_operators_own_lists() {
    let w = World::new();
    for name in ["decisions", "Open"] {
        w.old(&format!("library/pages/{name}.md"), "---\ncreated: 2026-10-03\n---\n# Pelican\n\nSomebody decided this.\n");
        w.old(&format!("research/topics/{name}/record.json"), &format!(r#"{{"topic_id":"{name}","question":"Pelican?"}}"#));
        w.old(&format!("library/sources/{name}/meta.json"), r#"{"title":"Pelican"}"#);
    }
    let v = json(&w, &[]);
    let writes = v["writes"].to_string();
    for folder in ["pages", "research", "sources"] {
        for name in ["decisions", "open"] {
            assert!(writes.contains(&format!("projects/unfiled/{folder}/old-{name}.md")), "{writes}");
        }
    }
    assert!(!writes.contains("/decisions.md") && !writes.contains("/open.md"), "{writes}");
}

#[test]
fn lib_9_1_what_0_7_was_unsure_of_is_said_beside_the_note() {
    let w = World::new();
    let id = w.project();
    for (name, status) in [("a", "open"), ("b", "likely"), ("c", "confirmed")] {
        w.old_finding("host-1", name, status, "Why?", &format!("pelican{name} causes it"), "");
    }
    json(&w, &["--project", &format!("{OLD}={id}")]);
    for (name, says) in [("a", "imported, not checked here; 0.7 called it open\n"), ("b", "imported, not checked here; 0.7 called it likely\n"), ("c", "imported, not checked here\n")] {
        let (found, _) = w.run(&["library", "search", &format!("pelican{name}")]);
        assert!(found.contains(says), "{name}: {found}");
    }
}

#[test]
fn lib_9_1_every_kind_says_it_was_imported_and_check_fails_none() {
    let w = World::new();
    let id = w.project();
    let p = format!("project: {OLD}\n");
    w.old("library/pages/ran-out.md", &format!("---\n{p}status: expired\ncreated: 2026-10-03\nvalid_until: 2026-11-01\n---\n# Pelican page\n\nIt rose 99% [c-gone] [[raw]] [there](nowhere.md).\n"));
    w.old("memory/shared/note.md", &format!("---\n{p}status: active\nvalid_until: someday\nauthor: scout\n---\nA pelican note.\n"));
    w.old("library/sources/s/meta.json", &format!(r#"{{"title":"Pelican source","project":"{OLD}","status":"not validated","capture":"failed","retrieved":"2026-10-05","licence":"x"}}"#));
    w.old_finding("host-1", "why", "confirmed", "Why pelican?", "it is 62%", "");
    let v = json(&w, &["--project", &format!("{OLD}={id}")]);
    for (rel, old, says) in [
        ("pages/ran-out.md", "library/pages/ran-out.md", vec!["date: 2026-10-03", "old_status: \"expired\"", "old_valid_until: \"2026-11-01\""]),
        ("research/memory-shared-note.md", "memory/shared/note.md", vec!["date: day unknown", "old_status: \"active\""]),
        ("sources/s.md", "library/sources/s/meta.json", vec!["captured: 2026-10-05", "old_status: \"not validated\""]),
        ("findings/2026-11-03-why.md", "workspaces/w/local/sessions/host-1/findings/why.md", vec!["date: 2026-11-03", "old_status: \"confirmed\""]),
    ] {
        let rel = format!("projects/{id}/{rel}");
        let text = w.lib(&rel);
        for line in says.iter().map(|s| s.to_string()).chain(["imported: yes".into(), format!("old_path: \"{old}\"")]) {
            assert!(text.contains(&format!("\n{line}\n")), "{line}: {text}");
        }
        assert!(!text.contains("\nstatus:"), "{text}");
        let (checked, code) = w.run(&["check", w.path("lib").join(&rel).to_str().unwrap()]);
        assert!(code == 0 && checked.contains("imported, not checked here") && checked.contains(" 0 failed"), "{rel}: {checked}");
        // Its place in the old library is no word of it.
        let word = Path::new(old).components().next().unwrap().as_os_str().to_str().unwrap();
        let (found, _) = w.run(&["library", "search", word, "--json"]);
        assert!(!found.contains("old_path") && !found.contains(&rel), "{word}: {found}");
    }
    let (page, _) = w.run(&["check", w.path("lib").join(format!("projects/{id}/pages/ran-out.md")).to_str().unwrap()]);
    assert!(page.contains("CHK-3 noted") && page.contains("CHK-7 noted"), "what is wrong is still said: {page}");
    let (found, _) = w.run(&["library", "search", "pelican"]);
    assert_eq!(found.matches("mark: imported, not checked here").count(), 4, "{found}");
    let (found, _) = w.run(&["library", "search", "pelican", "--json"]);
    let hits: serde_json::Value = serde_json::from_str(&found).unwrap();
    assert!(hits["hits"].as_array().unwrap().iter().all(|h| h["mark"].as_str().unwrap().starts_with("imported, not checked here")), "{found}");
    // What was left out of a record is told.
    assert!(has(&v["skipped"], "memory/shared/note.md: `valid_until` is no day") && has(&v["notes"], "author (2)") && has(&v["notes"], "licence (1)"), "{v}");
}

#[test]
fn lib_9_a_second_import_writes_nothing_after_a_rename_and_mends_a_stop_inside_a_source() {
    let w = World::new();
    whole_library(&w);
    // An address that two old projects hold: once, whatever the projects are called.
    w.old("library/sources/z/meta.json", r#"{"title":"z","project":"Other","address":"https://example.org/a","retrieved":"2026-10-05"}"#);
    let v = json(&w, &[]);
    assert!(has(&v["skipped"], "library/sources/z/meta.json: a second source of one address, which `library/sources/a/meta.json` has"), "{v}");
    let registry = w.path("lib/.local/projects.toml");
    let text = std::fs::read_to_string(&registry).unwrap();
    std::fs::write(&registry, text.replace("name = \"tide-work\"", "name = \"Renamed\"").replace("name = \"Other\"", "name = \"Else\"")).unwrap();
    let before = tree(&w.path("lib"));
    let again = json(&w, &[]);
    assert_eq!(again["writes"], serde_json::json!([]), "{again}");
    assert!(tree(&w.path("lib")) == before);

    // Stopped between a source's text and its record.
    let record = v["writes"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).find(|r| r.contains("/sources/example-org-b")).unwrap();
    std::fs::remove_file(w.path("lib").join(record)).unwrap();
    std::fs::write(&registry, &text).unwrap();
    let mended = json(&w, &[]);
    assert_eq!(mended["writes"], serde_json::json!([record]), "{mended}");
    assert_eq!(records(&tree(&w.path("lib"))), records(&before));
}

#[test]
fn lib_9_an_old_source_id_leads_to_its_source_or_is_reported() {
    let w = World::new();
    let id = w.project();
    let p = format!("project: {OLD}\n");
    w.old("library/sources/tide-table-0a1b2c3d/meta.json", &format!(r#"{{"title":"T","project":"{OLD}","address":"https://example.org/tides"}}"#));
    w.old("library/sources/wall/meta.json", &format!(r#"{{"title":"W","project":"{OLD}"}}"#));
    w.old("library/sources/secret/meta.json", r#"{"title":"S","private":true}"#);
    w.old("library/pages/p.md", &format!("---\n{p}---\n# P\n\nOne [s-tide-table-0a1b2c3d]. Two [s-wall, s-tide-table-0a1b2c3d]. See tide-table-0a1b2c3d, the wall, and library/sources/tide-table-0a1b2c3d/meta.json.\n"));
    w.old("library/pages/q.md", &format!("---\n{p}---\n# Q\n\nThree [s-secret] and [s-never-was].\n"));
    let v = json(&w, &["--project", &format!("{OLD}={id}")]);
    let new = delphi_next::capture::source_id("https://example.org/tides");
    assert!(w.path("lib").join(format!("projects/{id}/sources/{new}.md")).is_file());
    let page = w.lib(&format!("projects/{id}/pages/p.md"));
    assert!(page.contains(&format!("One [s-{new}]. Two [s-wall, s-{new}]. See {new}, the wall, and library/sources/tide-table-0a1b2c3d/meta.json.")), "{page}");
    assert!(w.lib(&format!("projects/{id}/pages/q.md")).contains("[s-secret] and [s-never-was]"));
    for lost in ["secret", "never-was"] {
        assert!(has(&v["skipped"], &format!("library/pages/q.md: cites the old source `{lost}`, which is not here")), "{v}");
    }
    assert!(!has(&v["skipped"], "library/pages/p.md: "), "{v}");
    // A text that comes later finds the source that is already here.
    w.old("library/pages/r.md", &format!("---\n{p}---\n# R\n\nFour [s-tide-table-0a1b2c3d].\n"));
    let v = json(&w, &["--project", &format!("{OLD}={id}")]);
    assert_eq!(v["writes"].as_array().unwrap().len(), 1, "{v}");
    assert!(w.lib(&format!("projects/{id}/pages/r.md")).contains(&format!("[s-{new}]")));
}

#[test]
fn lib_9_7_a_private_record_is_named_and_nothing_of_it_is_written() {
    let w = World::new();
    w.old("library/sources/secret/meta.json", r#"{"title":"Zorblatt","private":true}"#);
    w.old("library/sources/secret/source.md", "Zorblatt text.\n");
    w.old("memory/shared/mine.md", "---\nprivate: true\n---\nZorblatt note.\n");
    w.old("memory/shared/a.md", "One.\n");
    let v = json(&w, &[]);
    assert!(has(&v["skipped"], "library/sources/secret/meta.json: marked private, and its text with it") && has(&v["skipped"], "memory/shared/mine.md: marked private"), "{v}");
    assert_eq!(v["writes"], serde_json::json!(["projects/unfiled/research/memory-shared-a.md"]));
    assert!(tree(&w.path("lib")).values().all(|b| !String::from_utf8_lossy(b).contains("Zorblatt")));
}

#[test]
fn lib_9_the_report_and_dry_run_name_what_was_left_and_count_side_files() {
    let w = World::new();
    w.old("library/sources/a/meta.json", r#"{"title":"a"}"#);
    for n in 0..50 {
        w.old(&format!("library/sources/a/versions/{n}/capture.json"), "{}");
    }
    w.old("library/claims/c1.json", "{}");
    w.old("research/runs/r1.json", "{}");
    w.old("library/.staging/x", "x");
    w.old("library/quarantine/sources/bad/meta.json", "{}");
    w.old("strange/deep/x.bin", "x");
    w.old("workspaces/v/local/sessions/s1/log.jsonl", "x");
    w.old("workspaces/w/local/sessions/s2/log.jsonl", "x");
    w.old("workspaces/w/scratch/t1/deep/x", "x");
    w.old("workspaces/w/scratch/t1/.agents/x", "x");
    w.old("workspaces/v/scratch/t2/deep/.agents/x", "x");
    w.old("top.json", "{}");
    std::fs::write(w.path("old/library/broken.md"), "").unwrap();
    std::fs::create_dir_all(w.path("old/library/pages")).unwrap();
    std::fs::write(w.path("old/library/pages/broken.md"), [0xff, 0xfe, 0x00]).unwrap();
    w.old("library/sources/garbled/meta.json", "{");
    std::os::unix::fs::symlink(w.path("home"), w.path("old/link")).unwrap();
    let dry = json(&w, &["--dry-run"]);
    assert!(!w.path("lib").exists(), "a dry run writes nothing");
    let real = json(&w, &[]);
    assert_eq!((&dry["skipped"], &dry["notes"], &dry["writes"]), (&real["skipped"], &real["notes"], &real["writes"]));
    let notes = &real["notes"];
    assert!(has(notes, "50 side files of 1 source ("), "{notes}");
    for (folder, n) in [("library/.staging", "1 file"), ("library/quarantine", "1 file"), ("strange", "1 file"), ("workspaces/*/local/sessions", "2 files"), ("workspaces/*/scratch", "1 file"), ("workspaces/*/scratch/**/.agents", "2 files"), ("loose files at the top", "1 file")] {
        assert!(has(notes, &format!("not looked into: {folder} ({n})")), "{folder}: {notes}");
    }
    for left in ["library/claims/c1.json: not a kind", "research/runs/r1.json: not a kind", "link: a symbolic link", "library/pages/broken.md: cannot be read", "library/sources/garbled/meta.json: cannot be read"] {
        assert!(has(&real["skipped"], left), "{left}: {real}");
    }
}

#[test]
fn lib_9_an_expired_note_stays_and_a_text_that_cannot_be_read_is_told() {
    let w = World::new();
    w.old("memory/shared/ran-out.md", "---\nvalid_until: 2026-01-02\n---\nOne.\n");
    w.old("memory/shared/called-so.md", "---\nstatus: expired\n---\nTwo.\n");
    w.old("library/sources/s/meta.json", r#"{"title":"S"}"#);
    std::fs::create_dir_all(w.path("old/library/sources/s/source.md")).unwrap();
    w.old("research/topics/t/record.json", r#"{"question":"Why?","result":{"answer":"So."}}"#);
    std::fs::write(w.path("old/research/topics/t/answer.md"), [0xff, 0xfe]).unwrap();
    let v = json(&w, &[]);
    for said in ["memory/shared/ran-out.md: an expired note", "memory/shared/called-so.md: an expired note", "library/sources/s/meta.json: its text `source.md` cannot be read", "research/topics/t/record.json: its text `answer.md` cannot be read"] {
        assert!(has(&v["skipped"], said), "{said}: {v}");
    }
    assert_eq!(v["writes"].as_array().unwrap().len(), 2, "{v}");
}

#[test]
fn lib_9_two_records_of_one_name_both_arrive_and_a_taken_name_is_reported() {
    let w = World::new();
    w.old("memory/shared/n.md", "One.\n");
    w.old("workspaces/w/memory/shared/n.md", "Two.\n");
    w.old("memory/shared/taken.md", "Three.\n");
    let ours = w.path("lib/projects/unfiled/research/memory-shared-taken.md");
    std::fs::create_dir_all(ours.parent().unwrap()).unwrap();
    std::fs::write(&ours, "Ours.\n").unwrap();
    let v = json(&w, &[]);
    let writes: Vec<&str> = v["writes"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
    assert!(writes.len() == 2 && writes.iter().all(|r| r.starts_with("projects/unfiled/research/memory-shared-n-")), "both names take in the old path: {writes:?}");
    assert_eq!(std::fs::read_to_string(&ours).unwrap(), "Ours.\n");
    assert!(has(&v["skipped"], "memory/shared/taken.md: its name is already taken here, by projects/unfiled/research/memory-shared-taken.md"), "{v}");
}

#[test]
fn lib_9_4_an_old_project_can_go_to_unfiled_and_a_known_one_without_records_is_no_error() {
    let w = World::new();
    w.old("workspaces/v/local/projects.json", &format!(r#"{{"projects":{{"{SECOND}":{{"display_name":"empty"}}}}}}"#));
    w.old("memory/shared/a.md", "---\nproject: tide-work\n---\nOne.\n");
    let v = json(&w, &["--project", "tide-work=unfiled", "--project", "empty=unfiled"]);
    assert_eq!(v["writes"], serde_json::json!(["projects/unfiled/research/memory-shared-a.md"]));
}

#[test]
fn lib_9_7_what_0_7_held_as_private_in_another_form_stays_behind_too() {
    let w = World::new();
    w.old("library/sources/lic/meta.json", r#"{"title":"Zorblatt","licence":" Private "}"#);
    w.old("library/sources/lic/source.md", "Zorblatt text.\n");
    w.old("library/sources/lab/meta.json", r#"{"title":"Zorblatt"}"#);
    w.old("library/handling/records.json", r#"{"v":1,"items":{"library/sources/lab":{"traits":[{"trait":"confidential"}]},"library/sources/fine":{"traits":[{"trait":"internal"}]}}}"#);
    w.old("library/sources/fine/meta.json", r#"{"title":"Fine"}"#);
    w.old_finding("host-1", "seen", "confirmed", "Zorblatt?", "yes", "handling: [internal, personal]\n");
    // The record of labels decides, also where the file shows none; it knows a session by one name.
    w.old("workspaces/w/local/missions/m1/findings/kept.md", "---\nkind: finding\nfinding_status: open\n---\n# Zorblatt\n");
    w.old("workspaces/w/local/handling/records.json", r#"{"v":1,"items":{"local/sessions/m1/findings/kept.md":{"traits":[{"trait":"personal"}]}}}"#);
    w.old("workspaces/v/local/handling/records.json", "{broken");
    let v = json(&w, &[]);
    for said in [
        "library/sources/lic/meta.json: marked private, and its text with it",
        "library/sources/lab/meta.json: labelled confidential",
        "workspaces/w/local/sessions/host-1/findings/seen.md: labelled personal",
        "workspaces/w/local/missions/m1/findings/kept.md: labelled personal",
        "workspaces/v/local/handling/records.json: cannot be read, so what it labels personal or confidential is not known",
    ] {
        assert!(has(&v["skipped"], said), "{said}: {v}");
    }
    assert_eq!(v["writes"], serde_json::json!(["projects/unfiled/sources/fine.md"]), "{v}");
    assert!(tree(&w.path("lib")).values().all(|b| !String::from_utf8_lossy(b).contains("Zorblatt")));
}

#[test]
fn lib_9_a_private_old_project_becomes_a_separate_one() {
    let w = World::new();
    w.old("workspaces/v/local/projects.json", &format!(r#"{{"projects":{{"{SECOND}":{{"display_name":"hushed","private":true}}}}}}"#));
    w.old(&format!("workspaces/v/local/projects/{SECOND}/memory/shared/a.md"), "A pelican.\n");
    w.old("memory/shared/b.md", "---\nproject: tide-work\n---\nTwo.\n");
    let v = json(&w, &["--dry-run"]);
    assert!(has(&v["notes"], "old project `hushed` was private: it becomes a separate project here"), "{v}");
    json(&w, &[]);
    let registry = std::fs::read_to_string(w.path("lib/.local/projects.toml")).unwrap();
    assert_eq!((registry.matches("separate = true").count(), registry.matches("separate = false").count()), (1, 1), "{registry}");

    // Sent into an open one, it is said.
    let w = World::new();
    w.old("workspaces/v/local/projects.json", &format!(r#"{{"projects":{{"{SECOND}":{{"display_name":"hushed","private":true}}}}}}"#));
    w.old(&format!("workspaces/v/local/projects/{SECOND}/memory/shared/a.md"), "A pelican.\n");
    let v = json(&w, &["--project", "hushed=unfiled"]);
    assert!(has(&v["notes"], "old project `hushed` was private, and `unfiled`, where its records go, is not separate: every project's search shows them"), "{v}");
}

#[test]
fn lib_9_1_a_research_run_says_what_became_of_it() {
    let w = World::new();
    for (topic, state) in [("a", "done"), ("b", "partial"), ("c", "failed"), ("d", "cancelled")] {
        w.old(&format!("research/topics/{topic}/record.json"), &format!(r#"{{"question":"Pelican {topic}?","state":"{state}","result":{{"answer":"So."}}}}"#));
    }
    w.old("library/pages/p.md", "---\nstatus: unverified\n---\n# Pelican page\n\nWords.\n");
    let v = json(&w, &[]);
    assert!(!v["notes"].to_string().contains("state"), "{v}");
    assert!(w.lib("projects/unfiled/research/a.md").contains("\nold_status: \"done\"\n"));
    let (found, _) = w.run(&["library", "search", "pelican"]);
    for word in ["partial", "failed", "cancelled", "unverified"] {
        assert!(found.contains(&format!("mark: imported, not checked here; 0.7 called it {word}\n")), "{word}: {found}");
    }
    assert!(!found.contains("called it done"), "{found}");
}

#[test]
fn lib_9_older_texts_of_a_source_are_named() {
    let w = World::new();
    w.old("library/sources/s/meta.json", r#"{"title":"S"}"#);
    w.old("library/sources/s/source.md", "Now.\n");
    w.old("library/sources/s/versions/1/meta.json", r#"{"title":"S"}"#);
    w.old("library/sources/s/versions/1/source.md", "Before.\n");
    w.old("library/sources/s/versions/2/excerpts.md", "Before that.\n");
    let v = json(&w, &[]);
    for said in ["library/sources/s/versions/1/source.md: an older text of a source", "library/sources/s/versions/2/excerpts.md: an older text of a source"] {
        assert!(has(&v["skipped"], said), "{said}: {v}");
    }
    assert!(!has(&v["skipped"], "library/sources/s/source.md"), "{v}");
}

#[test]
fn lib_9_a_retracted_source_is_not_citable_and_a_hosts_text_says_handed_over() {
    let w = World::new();
    for (id, kind) in [("r", "retracted"), ("e", "expression_of_concern"), ("c", "corrected")] {
        w.old(&format!("library/sources/{id}/meta.json"), &format!(r#"{{"title":"{id}","retraction":{{"kind":"{kind}","date":"2026-01-02"}}}}"#));
        w.old(&format!("library/sources/{id}/source.md"), &format!("Text {id}.\n"));
    }
    // One whose capture had failed has a reason already.
    w.old("library/sources/e/meta.json", r#"{"title":"e","capture":"failed","reason":"gone","retraction":{"kind":"expression_of_concern"}}"#);
    w.old("library/sources/c/capture.json", r#"{"captured_by":"host:tool/model"}"#);
    let v = json(&w, &[]);
    for (id, called) in [("r", "retracted"), ("e", "expression of concern")] {
        let text = w.lib(&format!("projects/unfiled/sources/{id}.md"));
        assert!(text.contains("\ncitable: \"no\"\n") && text.matches("\nreason: ").count() == 1 && text.contains(called), "{text}");
        assert!(has(&v["skipped"], &format!("library/sources/{id}/meta.json: 0.7 marks it `{called}`, so it is not citable here")), "{v}");
        let (checked, _) = w.run(&["check", w.path("lib").join(format!("projects/unfiled/sources/{id}.md")).to_str().unwrap()]);
        assert!(checked.contains(called), "{checked}");
    }
    let corrected = w.lib("projects/unfiled/sources/c.md");
    assert!(!corrected.contains("\ncitable: ") && corrected.contains("\nhanded_over: \"yes\"\n"), "{corrected}");
    assert!(has(&v["skipped"], "library/sources/c/meta.json: 0.7 marks it `corrected`"), "{v}");
}

#[test]
fn lib_9_3_a_name_two_old_projects_share_can_be_sent_and_the_source_with_a_text_is_the_one_kept() {
    let w = World::new();
    w.old("workspaces/v/local/projects.json", &format!(r#"{{"projects":{{"{SECOND}":{{"display_name":"tide-work"}}}}}}"#));
    w.old("memory/shared/a.md", "---\nproject: tide-work\n---\nOne.\n");
    w.old(&format!("workspaces/v/local/projects/{SECOND}/memory/shared/b.md"), "Two.\n");
    w.old("library/sources/a/meta.json", r#"{"title":"a","address":"https://example.org/x"}"#);
    w.old("library/sources/b/meta.json", r#"{"title":"b","address":"https://example.org/x/"}"#);
    w.old("library/sources/b/source.md", "Its text.\n");
    let id = w.project();
    let v = json(&w, &["--project", &format!("tide-work={id}")]);
    assert!(w.path("lib").join(format!("projects/{id}/research/memory-shared-a.md")).is_file(), "{v}");
    // A record that gives an id is not one of them.
    assert!(has(&v["notes"], &format!("--project {SECOND}=<project id>")), "{v}");
    if delphi_next::capture::source_id("https://example.org/x") == delphi_next::capture::source_id("https://example.org/x/") {
        assert!(has(&v["skipped"], "library/sources/a/meta.json: a second source of one address, which `library/sources/b/meta.json` has"), "{v}");
    }
}

#[test]
fn lib_9_a_source_0_7_retired_or_purged_is_not_citable_and_is_named() {
    let w = World::new();
    w.old("library/sources/t/meta.json", r#"{"title":"t","retired":"2026-10-02T03:04:05Z","purged":null}"#);
    w.old("library/sources/t/source.md", "Text t.\n");
    w.old("library/sources/p/meta.json", r#"{"title":"p","purged":"2026-10-02T03:04:05Z"}"#);
    w.old("library/sources/n/meta.json", r#"{"title":"n","retired":null}"#);
    w.old("library/sources/n/source.md", "Text n.\n");
    let v = json(&w, &[]);
    for (id, said) in [("t", "0.7 retired it"), ("p", "0.7 removed its text")] {
        let text = w.lib(&format!("projects/unfiled/sources/{id}.md"));
        assert!(text.contains("\ncitable: \"no\"\n") && text.contains(&format!("\nreason: \"{said}\"\n")), "{text}");
        assert!(has(&v["skipped"], &format!("library/sources/{id}/meta.json: {said}, so it is not citable here")), "{v}");
    }
    assert!(!w.lib("projects/unfiled/sources/n.md").contains("citable") && !has(&v["skipped"], "library/sources/n/"), "{v}");
}

#[test]
fn lib_9_7_labels_hold_when_one_workspace_is_imported() {
    let w = World::new();
    w.old("local/missions/m1/findings/kept.md", "---\nkind: finding\nfinding_status: open\n---\n# Zorblatt\n");
    w.old("local/sessions/m2/findings/also.md", "---\nkind: finding\nfinding_status: open\n---\n# Zorblatt\n");
    w.old("local/handling/records.json", r#"{"v":1,"items":{"local/sessions/m1/findings/kept.md":{"traits":[{"trait":"personal"}]},"local/sessions/m2/findings/also.md":{"traits":[{"trait":"confidential"}]}}}"#);
    let v = json(&w, &[]);
    assert!(has(&v["skipped"], "local/missions/m1/findings/kept.md: labelled personal") && has(&v["skipped"], "local/sessions/m2/findings/also.md: labelled confidential"), "{v}");
    assert_eq!(v["writes"], serde_json::json!([]), "{v}");
}

#[test]
fn lib_25_7_lib_9_a_source_that_came_by_import_is_never_full_until_it_is_captured_again() {
    let w = World::new();
    let old = |name: &str, more: &str, file: &str| {
        w.old(&format!("library/sources/{name}/meta.json"), &format!(r#"{{"title":"{name}","address":"https://example.org/{name}"{more}}}"#));
        w.old(&format!("library/sources/{name}/{file}"), &format!("The {name} tide turns later in the estuary than on the open coast.\nIt lags in spring.\n"));
    };
    old("full", r#","capture_level":"full""#, "source.md");
    old("excerpt", "", "excerpts.md");
    old("pointer", r#","capture_level":"pointer""#, "source.md");
    old("partial", r#","partial":true"#, "source.md");
    let (out, code) = w.import(&[]);
    assert_eq!(code, 0, "{out}");
    let record = |name: &str| {
        let id = delphi_next::capture::source_id(&format!("https://example.org/{name}"));
        let rel = format!("projects/unfiled/sources/{id}.md");
        (id, w.lib(&rel), rel)
    };
    let whole = |name: &str| {
        let id = record(name).0;
        let (out, code) = w.run(&["library", "read", &id]);
        assert_eq!(code, 0, "{out}");
        let word = out.split_once("--next ").unwrap().1.split(|c: char| !c.is_alphanumeric()).next().unwrap().to_string();
        w.run(&["library", "read", &id, "--next", &word]).0
    };
    let (_, unread, rel) = record("excerpt");
    // Import knows of these that the text is not the whole.
    for name in ["excerpt", "pointer", "partial"] {
        assert!(record(name).1.contains("\ncut: yes\n"), "{name}: {}", record(name).1);
        assert!(whole(name).contains("how far read: in part"), "{name}");
    }
    // Of a full one it has only the old record's word, and a record already imported has no line at all.
    assert!(!record("full").1.contains("\ncut:"), "{}", record("full").1);
    std::fs::write(w.path("lib").join(rel), unread.replace("cut: yes\n", "")).unwrap();
    for name in ["full", "excerpt"] {
        for _ in 0..2 {
            let out = whole(name);
            assert!(out.contains("how far read: in part") && out.contains("saved by an earlier version") && out.contains("capture it again"), "{name}: {out}");
        }
        assert!(record(name).1.contains("\ncut: not known\n") && !record(name).1.contains("read_full"), "{name}: {}", record(name).1);
        // Saved again, with the same words, it is known to be whole.
        let file = w.path(&format!("work/{name}.txt"));
        std::fs::write(&file, format!("The {name} tide turns later in the estuary than on the open coast.\nIt lags in spring.\n")).unwrap();
        let (out, code) = w.run(&["capture", file.to_str().unwrap(), "--address", &format!("https://example.org/{name}")]);
        assert_eq!(code, 0, "{out}");
        assert!(whole(name).contains("how far read: in full"), "{name}: {}", record(name).1);
    }
}
