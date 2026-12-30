//! Which level holds, and `settings show` (LAYER-3, LAYER-4, LAYER-6, LAYER-16, SHARE-8), through the program. Every folder, home and
//! library is temporary.

use delphi_bundle::carry;
use delphi_layers::{LayerHost, GUIDANCE_LINE, PINS_FILE};
use delphi_next::bundle::command_with;
use delphi_next::cli::Ctx;
use delphi_xenia::identity::Identity;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A shipped skill, so that one name can stand at three levels.
const SHIPPED: &str = "concision-audit";

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn release() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn skill(name: &str, says: &str) -> String {
    format!("---\nname: {name}\ndescription: A skill for a test.\n---\n# {name}\n\n{says}\n")
}

struct World {
    _tmp: tempfile::TempDir,
    root: PathBuf,
}

struct Ran {
    out: String,
    err: String,
    code: i32,
}

impl World {
    fn new() -> World {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let w = World { _tmp: tmp, root };
        put(&w.path("home/config.toml"), &format!("library = \"{}\"\n", w.path("library").display()));
        w.project("work", &[]);
        w
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }
    fn user(&self, rel: &str) -> PathBuf {
        self.path("library/.local/user").join(rel)
    }
    fn project(&self, folder: &str, extra: &[&str]) {
        fs::create_dir_all(self.path(folder)).unwrap();
        let r = self.run(folder, &[&["project", "start"], extra].concat(), "");
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    }
    fn run(&self, folder: &str, args: &[&str], stdin: &str) -> Ran {
        let mut child = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .current_dir(self.path(folder))
            .env("HOME", "/nonexistent-delphi-home")
            .env_remove("DELPHI_NEXT_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .args(args)
            .args(["--home".as_ref(), self.path("home").as_os_str(), "--release-dir".as_ref(), release().as_os_str()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
        let o = child.wait_with_output().unwrap();
        Ran { out: String::from_utf8(o.stdout).unwrap(), err: String::from_utf8(o.stderr).unwrap(), code: o.status.code().unwrap() }
    }
    fn show(&self, folder: &str, name: &[&str]) -> String {
        let r = self.run(folder, &[&["settings", "show"], name].concat(), "");
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        r.out
    }
    /// The text a worker of `agent` gets at its start.
    fn worker(&self, folder: &str, agent: &str) -> String {
        let input = serde_json::json!({"agent_type": agent, "cwd": self.path(folder)}).to_string();
        let r = self.run(".", &["skill", "--hook", "subagent-start", "--host", "claude-code"], &input);
        assert_eq!(r.code, 0, "{}", r.err);
        if r.out.is_empty() {
            return r.out;
        }
        serde_json::from_str::<serde_json::Value>(&r.out).unwrap()["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string()
    }
    /// Install an organisation's bundle with these files.
    fn install(&self, name: &str, files: &[(&str, &str)]) {
        let out = self.install_with(name, files, &mut |_: &str| Ok(()));
        assert_eq!(out.code, 0, "{} {}", out.verdict, out.text);
    }
    /// The same, with something done when the person is asked; returns what the command said.
    fn install_with(&self, name: &str, files: &[(&str, &str)], approval: &mut dyn delphi_next::share::Approval) -> delphi_next::cli::Outcome {
        let dir = self.path("made").join(name);
        let key = Identity::from_seed([7; 32]);
        put(&dir.join("bundle.toml"), &format!("[bundle]\nschema = 1\nname = \"{name}\"\norg = \"{name}\"\nversion = \"1.0.0\"\ntitle = \"Harbour Trust\"\ndescription = \"d\"\nlicense = \"l\"\naudience = \"org\"\nreview_by = \"2099-01-01\"\n\n[publisher]\nname = \"Maya\"\ndid = \"{}\"\n\n", key.did()));
        put(&dir.join("knowledge/page.md"), "# A page\n\nWords.\n");
        put(&dir.join(carry::INDEX), "# Index\n\n- [A page](page.md): x\n");
        for (path, text) in files {
            put(&dir.join(path), text);
        }
        let mut manifest: toml::Table = fs::read_to_string(dir.join("bundle.toml")).unwrap().parse().unwrap();
        let tree: delphi_guard::share_check::Files = delphi_guard::share_check::read_tree(&dir).unwrap();
        carry::fill_tables(&tree, &mut manifest);
        put(&dir.join("bundle.toml"), &toml::to_string(&manifest).unwrap());
        delphi_bundle::write_manifest(&dir, false, &LayerHost { core_dir: Some(release()) }).unwrap();
        let list = fs::read(dir.join(carry::FILES_JSON)).unwrap();
        put(&dir.join(carry::SIG_JSON), &delphi_xenia::bundle_sig::sign(&key, name, name, "1.0.0", &list, "2026-12-25T14:00:00Z").unwrap().to_json());
        let ctx = Ctx { home: Some(self.path("home")), release: Some(release()), repo: Some(self.path("work")), args: vec!["add".into(), dir.display().to_string()], ..Default::default() };
        command_with(&ctx, approval)
    }
    /// The operator's list of what is switched off, put before what `bundle add` wrote.
    fn off(&self, names: &[&str]) {
        let path = self.path("library").join(PINS_FILE);
        let rest: String = fs::read_to_string(&path).unwrap_or_default().lines().filter(|l| !l.starts_with("off = ")).map(|l| format!("{l}\n")).collect();
        put(&path, &format!("off = {names:?}\n{rest}"));
    }
    /// Join a team called `trust-team` with these files, signed as they stand.
    fn team(&self, files: &[(&str, &str)]) -> PathBuf {
        let (dir, key) = (self.path("team"), Identity::from_seed([9; 32]));
        for (path, text) in files {
            put(&dir.join(path), text);
        }
        let list = delphi_layers::team_snapshot(&dir).unwrap();
        put(&dir.join(delphi_layers::SNAPSHOT_FILES), &list);
        put(&dir.join(delphi_layers::SNAPSHOT_SIG), &delphi_xenia::team_sig::sign(&key, "trust-team", list.as_bytes(), "2026-12-25T14:00:00Z").unwrap().to_json());
        let pins = self.path("library").join(PINS_FILE);
        let rest = fs::read_to_string(&pins).unwrap_or_default();
        put(&pins, &format!("{rest}\n[team]\nid = \"trust-team\"\ndir = \"{}\"\nroster = [\"{}\"]\n", dir.display(), key.did()));
        dir
    }
    /// What the hook and `role <role> --added` say when part of what is meant for the role is not used: the one line, the same in both.
    fn not_used(&self, role: &str) -> String {
        let given = self.worker("work", &format!("delphi:{role}"));
        let line = |t: &str| t.lines().find(|l| l.starts_with("Not used for ")).unwrap_or_else(|| panic!("nothing said: {t}")).to_string();
        let r = self.run("work", &["role", role, "--added"], "");
        assert!(r.code == 0 && !r.err.contains("nothing is added") && r.err.contains("verdict: noted: "), "{}", r.err);
        assert_eq!(line(&given), line(&r.out));
        assert!(line(&given).ends_with(&format!("Tell the operator; `delphi settings show {role}` says what to do.")), "{given}");
        line(&given)
    }
    fn bundle_dir(&self) -> PathBuf {
        fs::read_dir(self.path("library/bundles")).unwrap().next().unwrap().unwrap().path()
    }
}

#[test]
fn layer_3_a_worker_starts_with_what_the_levels_add_and_the_pack_stays_as_it_is() {
    let w = World::new();
    let core = w.run("work", &["role", "writer", "--core"], "").out;
    let nothing = w.run("work", &["role", "writer", "--added"], "");
    assert!(nothing.code == 0 && nothing.out.is_empty() && nothing.err.contains("verdict: noted: nothing is added"), "{}", nothing.err);
    assert!(w.worker("work", "delphi:writer").is_empty(), "nothing is added and no row names the writer");

    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we write\n\n## Tone\n\nFormal.\n\n## Sources\n\nCite two.\n")]);
    put(&w.user("roles/writer.md"), "## Tone\n\nPlain words, no jokes.\n");
    // Check 1.
    let role = w.run("work", &["role", "writer"], "").out;
    assert!(role.starts_with(&core) && w.run("work", &["role", "writer", "--core"], "").out == core);
    // Check 3.
    let added = w.run("work", &["role", "writer", "--added"], "").out;
    assert!(role.contains(&added) && added.contains(GUIDANCE_LINE) && !added.contains("# Delphi pack"), "{added}");
    assert!(added.contains("Plain words, no jokes.") && added.contains("> Cite two.") && !added.contains("Formal."), "{added}");
    assert!(added.contains("Left out: its section \"Tone\"; the one in `user:writer` holds."), "{added}");
    // Check 2. An added part reaches Delphi's own workers only, beside a trigger row where there is one.
    assert_eq!(w.worker("work", "delphi:writer"), added);
    assert!(w.worker("work", "general-purpose").is_empty() && w.worker("work", "writer").is_empty());
    put(&w.user("roles/architect.md"), "Draw it first.\n");
    let architect = w.worker("work", "delphi:architect");
    assert!(architect.starts_with("Skill `divergent-options`") && architect.contains("Draw it first."), "{architect}");
    // The folder the worker works in decides which organisation's is given.
    w.project("other", &["--organisation", "none"]);
    let there = w.worker("other", "delphi:writer");
    assert!(there.contains("Plain words, no jokes.") && !there.contains("Cite two."), "{there}");
    let both = w.run("work", &["role", "writer", "--added", "--core"], "");
    assert_eq!(both.code, 2);
}

#[test]
fn layer_3_guidance_past_the_hosts_limit_gives_the_command_and_no_part_of_the_text() {
    let w = World::new();
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we work\n\n## Tone\n\nFormal.\n\n## Sources\n\nCite two.\n")]);
    let long = format!("## Tone\n\nPlain.\n\n## Length\n\n{}END\n", "short words ".repeat(1000));
    put(&w.user("roles/writer.md"), &long);
    let given = w.worker("work", "delphi:writer");
    assert!(given.contains("run `delphi role writer --added --repo ") && given.contains("no shell, ask the session that started you"), "{given}");
    assert!(given.lines().count() == 1 && !given.contains("short words") && !given.contains("Cite two") && !given.contains("Tone"), "{given}");
    let added = w.run("work", &["role", "writer", "--added"], "").out;
    assert!(added.contains(long.trim()) && added.contains("Cite two.") && !added.contains("Formal."), "all that holds, without the section that lost");
    // A row's section stands whole beside the command.
    put(&w.user("roles/architect.md"), &long);
    let architect = w.worker("work", "delphi:architect");
    assert!(architect.starts_with("Skill `divergent-options`") && architect.contains("run `delphi role architect --added --repo ") && !architect.contains("short words"), "{architect}");
}

#[test]
fn layer_4_each_levels_version_of_a_skill_is_printed_by_its_full_name() {
    let w = World::new();
    w.install("harbour-trust", &[(&format!("skills/{SHIPPED}/SKILL.md"), &skill(SHIPPED, "The trust's way."))]);
    put(&w.user(&format!("skills/{SHIPPED}/SKILL.md")), &skill(SHIPPED, "My way."));
    let print = |name: &str| w.run("work", &["skill", &format!("{name}:{SHIPPED}")], "");
    let shipped = fs::read_to_string(release().join(format!("skills/{SHIPPED}/SKILL.md"))).unwrap();
    assert_eq!(print("core").out, shipped);
    assert!(print("harbour-trust").out.contains("The trust's way.") && print("user").out.contains("My way."));
    w.off(&["user"]);
    let off = print("user");
    assert!(off.code == 2 && off.out.contains("switched off by the operator"), "{}", off.out);
    assert!(print("harbour-trust").out.contains("The trust's way."));
}

#[test]
fn layer_16_a_skill_at_three_levels_shows_what_holds_and_that_is_what_skill_prints() {
    let w = World::new();
    w.install("harbour-trust", &[(&format!("skills/{SHIPPED}/SKILL.md"), &skill(SHIPPED, "The trust's way."))]);
    put(&w.user(&format!("skills/{SHIPPED}/SKILL.md")), &skill(SHIPPED, "My way."));
    let shown = w.show("work", &[SHIPPED]);
    let rows: Vec<(&str, &str)> = shown.lines().filter(|l| l.starts_with("  ")).collect::<Vec<_>>().chunks(2).map(|c| (c[0].trim(), c[1].trim())).collect();
    assert_eq!(rows.iter().map(|(f, _)| f.split(": ").next().unwrap().split(':').next().unwrap()).collect::<Vec<_>>(), ["core", "harbour-trust", "user"], "{shown}");
    let holds: Vec<&str> = rows.iter().filter(|(_, s)| s.starts_with("holds")).map(|(f, _)| f.split(": ").nth(1).unwrap()).collect();
    assert_eq!(holds, [w.user(&format!("skills/{SHIPPED}/SKILL.md")).display().to_string()], "{shown}");
    let printed = w.run("work", &["skill", SHIPPED], "").out;
    assert!(printed.contains("My way.") && !printed.contains("The trust's way."), "what is said to hold is what is printed: {printed}");
    assert!(printed.lines().next().is_some_and(|l| l.contains("harbour-trust") && l.contains(&format!("core:{SHIPPED}"))), "{printed}");
    for (file, state) in &rows[..2] {
        assert!(Path::new(file.split(": ").nth(1).unwrap()).is_file() && state.starts_with("does not"), "{file}: {state}");
    }
    // A name that is a skill's and a role's gives both; one that is neither points to the list.
    put(&w.user("skills/writer/SKILL.md"), &skill("writer", "x"));
    put(&w.user("roles/writer.md"), "## Tone\n\nPlain.\n");
    let both = w.show("work", &["writer"]);
    assert!(both.contains("Skill `writer`") && both.contains("Role `writer`") && both.contains("user:writer: ") && both.contains("holds: given whole"), "{both}");
    let none = w.run("work", &["settings", "show", "nobody"], "");
    assert!(none.code == 2 && none.out.contains("next: run `delphi settings show`"), "{}", none.out);
}

#[test]
fn layer_16_two_projects_of_different_organisations_give_different_answers_and_each_setting_its_file() {
    let w = World::new();
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we work\n\n## Tone\n\nFormal.\n")]);
    w.install("river-fund", &[("behavior/roles/scout.md", "# How we work\n\n## Where\n\nThe archive.\n")]);
    w.project("harbour", &["--organisation", "harbour-trust"]);
    w.project("river", &["--organisation", "river-fund"]);
    put(&w.path("river/spec/change.toml"), "test = [\"make\", \"test\"]\n");
    let (one, two) = (w.show("harbour", &[]), w.show("river", &[]));
    assert!(one.contains("  writer: the organisation bundle `harbour-trust`") && !one.contains("  scout: "), "{one}");
    assert!(two.contains("  scout: the organisation bundle `river-fund`") && !two.contains("  writer: "), "{two}");
    assert!(one.contains("river-fund: this project does not name it") && two.contains("harbour-trust: this project does not name it"), "{one}{two}");
    for (key, file) in [("library = ", "home/config.toml"), ("organisation = \"river-fund\"", "river/.delphi-project"), ("test = [\"make\", \"test\"]", "river/spec/change.toml")] {
        assert!(two.lines().any(|l| l.contains(key) && l.contains(&w.path(file).display().to_string())), "{key}: {two}");
    }
    assert!(!one.contains("change.toml"));
    // It is the same project from a folder inside it.
    fs::create_dir_all(w.path("river/notes")).unwrap();
    assert_eq!(w.show("river/notes", &[]), two);
}

#[test]
fn layer_16_what_is_set_aside_refused_or_off_is_named_with_the_reason_and_nothing_is_changed() {
    let w = World::new();
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we work\n\n## Tone\n\nFormal.\n"), (&format!("skills/{SHIPPED}/SKILL.md"), &skill(SHIPPED, "x"))]);
    put(&w.user("roles/scout.md"), "---\ntools: [Bash]\n---\nUse Bash.\n");
    put(&w.user("skills/mine/SKILL.md"), &skill("mine", "x"));
    w.off(&["user:mine", "user:gone"]);
    let line = |out: &str, name: &str| out.lines().find(|l| l.starts_with(&format!("  {name}: "))).unwrap_or_else(|| panic!("{name} not in {out}")).to_string();
    let pins = w.path("library").join(PINS_FILE);
    let before = (fs::read(&pins).unwrap(), fs::read_dir(w.path("library/.local")).unwrap().count());
    let out = w.show("work", &[]);
    assert!(out.contains("verdict: noted: "), "{out}");
    let off = line(&out, "user:mine");
    assert!(off.contains("you switched it off") && off.contains("take `user:mine` out of `off` in") && off.contains(&pins.display().to_string()), "{off}");
    assert!(line(&out, "user:gone").contains("nothing here is called that"));
    let refused = line(&out, "user:scout");
    assert!(refused.contains("widen or pre-approve a tool scope") && refused.contains(&w.user("roles/scout.md").display().to_string()), "{refused}");
    assert!(w.show("work", &["scout"]).contains("refused: an added file cannot widen"));
    assert!(w.show("work", &["mine"]).contains("not used: you switched it off"));
    assert_eq!(before, (fs::read(&pins).unwrap(), fs::read_dir(w.path("library/.local")).unwrap().count()));

    put(&w.bundle_dir().join("behavior/roles/writer.md"), "Changed.\n");
    let out = w.show("work", &[]);
    let aside = line(&out, "harbour-trust");
    assert!(aside.contains("changed, added or removed after you accepted it (behavior/roles/writer.md)") && aside.contains("delphi bundle add"), "{aside}");
    assert!(out.contains("What roles get from other levels\n  none\n"), "{out}");
    w.off(&["harbour-trust"]);
    assert!(line(&w.show("work", &[]), "harbour-trust").contains("you switched it off"));
    // A pins file that cannot be read is named too, and one's own files still count.
    put(&pins, "surprise = 1\n");
    let out = w.show("work", &[]);
    assert!(line(&out, PINS_FILE).contains("unknown key `surprise`") && out.contains("  user:mine: your own"), "{out}");
    for code in ["LAYER-", "SHARE-", "SKILL-"] {
        assert!(!out.contains(code), "{out}");
    }
}

#[test]
fn share_4_workers_that_start_together_all_get_the_teams_guidance() {
    let w = World::new();
    w.team(&[("roles/writer.md", "## Tone\n\nFriendly.\n")]);
    let all = std::thread::scope(|s| (0..16).map(|_| s.spawn(|| w.worker("work", "delphi:writer"))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect::<Vec<_>>());
    assert_eq!(all.iter().filter(|t| t.contains("Friendly.")).count(), 16);
}

fn mode(path: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(m)).unwrap();
}

#[test]
fn layer_3_layer_16_ones_own_guidance_that_is_refused_is_said_to_the_worker_and_by_added() {
    for (text, why) in [("## Tone\r\n\r\nPlain.\r\n", "carriage returns"), ("---\ntools: [Bash]\n---\nPlain.\n", "widen or pre-approve")] {
        let w = World::new();
        put(&w.user("roles/writer.md"), text);
        let line = w.not_used("writer");
        assert!(line.contains("`user:writer`") && line.contains(why), "{line}");
        assert!(w.worker("work", "delphi:scout").is_empty(), "it is the writer's file alone");
        assert!(w.run("work", &["role", "writer"], "").out.contains(&line));
    }
}

#[test]
fn layer_3_layer_16_a_file_or_a_folder_that_cannot_be_read_is_said_to_the_worker() {
    let w = World::new();
    let mine = w.user("roles/writer.md");
    put(&mine, "Plain.\n");
    mode(&mine, 0o000);
    let line = w.not_used("writer");
    mode(&mine, 0o600);
    assert!(line.contains("ermission denied"), "{line}");
    mode(&w.user("roles"), 0o000);
    let line = w.not_used("scout");
    mode(&w.user("roles"), 0o700);
    assert!(line.contains("roles") && line.contains("ermission denied"), "{line}");
    // The operator's folder is a link, which is never followed.
    fs::rename(w.user(""), w.path("mine")).unwrap();
    std::os::unix::fs::symlink(w.path("mine"), w.path("library/.local/user")).unwrap();
    let line = w.not_used("writer");
    assert!(line.contains("`user`") && line.contains("not a real folder"), "{line}");
    // Or one that the pins name and that is not there.
    put(&w.path("library").join(PINS_FILE), "[user]\ndir = \"gone\"\n");
    let line = w.not_used("writer");
    assert!(line.contains("`user`") && line.contains("not a real folder"), "{line}");
}

#[test]
fn layer_3_a_library_that_is_not_there_is_said_to_the_worker() {
    let w = World::new();
    fs::rename(w.path("library"), w.path("unplugged")).unwrap();
    let line = w.not_used("writer");
    assert!(line.contains("the library") && line.contains(&w.path("library").display().to_string()), "{line}");
    assert!(w.show("work", &["writer"]).contains("no folder is there") && w.show("work", &[]).contains("no folder is there"));
    assert!(!w.path("library").exists(), "nothing is made in its place");
    // Settings that name none, before anything was ever saved: there is nothing to miss.
    put(&w.path("home/config.toml"), "theme = \"plain\"\n");
    assert!(w.worker("work", "delphi:writer").is_empty());
}

#[test]
fn layer_3_layer_13_an_organisation_that_cannot_be_settled_is_said_to_the_worker() {
    let w = World::new();
    let page = ("behavior/roles/writer.md", "# How we write\n\nFormal.\n");
    w.install("harbour-trust", &[page]);
    w.install("river-fund", &[page]);
    let line = w.not_used("writer");
    assert!(line.contains("2 organisation bundles are installed"), "{line}");
    assert!(w.show("work", &["writer"]).contains("2 organisation bundles are installed"));
    assert!(w.worker("work", "delphi:scout").is_empty() && !w.show("work", &["scout"]).contains("bundles are installed"), "neither has anything for the scout");
    // One that the project names and that is gone.
    w.project("work", &["--organisation", "harbour-trust"]);
    assert!(!w.worker("work", "delphi:writer").contains("Not used"));
    w.off(&["harbour-trust"]);
    assert!(w.worker("work", "delphi:writer").is_empty(), "the operator switched it off");
    let pins = w.path("library").join(PINS_FILE);
    let text = fs::read_to_string(&pins).unwrap();
    put(&pins, "");
    let line = w.not_used("writer");
    assert!(line.contains("`harbour-trust`") && line.contains("no bundle of that name is installed"), "{line}");
    put(&pins, &text);
}

#[test]
fn layer_4_layer_16_a_file_that_is_refused_and_switched_off_is_shown_as_off() {
    let w = World::new();
    let mine = w.user("roles/writer.md");
    put(&mine, "Plain.\n");
    w.off(&["user:writer"]);
    mode(&mine, 0o755);
    assert!(w.worker("work", "delphi:writer").is_empty());
    let out = w.show("work", &[]);
    let lines: Vec<&str> = out.lines().filter(|l| l.starts_with("  user:writer: ")).collect();
    assert!(lines.len() == 1 && lines[0].contains("you switched it off") && !out.contains("nothing here is called that"), "{out}");
    assert!(w.show("work", &["writer"]).contains("not used: you switched it off"));
}

#[test]
fn layer_3_a_very_deeply_nested_line_ends_nothing() {
    let w = World::new();
    for sign in [">", "+ "] {
        put(&w.user("roles/writer.md"), &format!("## Tone\n\n{}\n\n## Sources\n\nCite two.\n", sign.repeat(100_000)));
        let from = std::time::Instant::now();
        // The program is a child process: should it crash, this test fails and the others go on.
        let out = w.run("work", &["role", "writer", "--added"], "");
        assert!(out.code == 0 && out.out.contains("Cite two."), "{}", out.err);
        assert!(from.elapsed().as_secs() < 20);
    }
}

/// LAYER-3, check 5.
#[test]
fn layer_3_layer_16_a_bundle_set_aside_is_said_to_the_worker_and_shown_for_the_role() {
    let w = World::new();
    put(&w.user("roles/writer.md"), "Plain.\n");
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we write\n\nFormal.\n")]);
    put(&w.bundle_dir().join("behavior/roles/writer.md"), "Changed.\n");
    let shown = w.show("work", &["writer"]);
    let line = w.not_used("writer");
    let role = w.run("work", &["role", "writer"], "");
    assert!(role.out.contains(&line) && !role.err.contains("nothing is added"), "{}", role.out);
    assert!(line.contains("`harbour-trust`") && line.contains("changed, added or removed") && w.worker("work", "delphi:writer").contains("Plain."), "{line}");
    assert!(shown.contains("harbour-trust") && shown.contains("changed, added or removed"), "{shown}");
    // It is not this project's: nothing is missing here.
    w.project("other", &["--organisation", "none"]);
    assert!(!w.worker("other", "delphi:writer").contains("Not used"));
}

#[test]
fn layer_3_layer_10_pins_that_cannot_be_read_are_said_to_the_worker() {
    let w = World::new();
    put(&w.path("library").join(PINS_FILE), "surprise = 1\n");
    let line = w.not_used("writer");
    assert!(line.contains(PINS_FILE) && line.contains("unknown key `surprise`"), "{line}");
    // However long what is added is, the line stands beside the command.
    put(&w.user("roles/writer.md"), &"short words ".repeat(1000));
    let given = w.worker("work", "delphi:writer");
    assert!(given.contains(&line) && given.contains("--added") && !given.contains("short words"), "{given}");
}

#[test]
fn layer_3_share_4_a_teams_file_that_changed_is_said_to_the_worker() {
    let w = World::new();
    let t = w.team(&[("roles/writer.md", "Friendly.\n")]);
    put(&t.join("roles/writer.md"), "Changed.\n");
    let line = w.not_used("writer");
    assert!(line.contains("`team:") && line.contains("changed since the snapshot was signed"), "{line}");
    assert!(w.worker("work", "delphi:scout").is_empty());
    // The whole team.
    fs::remove_file(t.join(delphi_layers::SNAPSHOT_SIG)).unwrap();
    let line = w.not_used("scout");
    assert!(line.contains("`team`"), "{line}");
}

#[test]
fn layer_3_a_library_that_cannot_be_read_is_said_to_the_worker() {
    let w = World::new();
    let lib = w.path("library");
    mode(&lib, 0o000);
    let (given, added) = (w.worker("work", "delphi:writer"), w.run("work", &["role", "writer", "--added"], ""));
    let role = w.run("work", &["role", "writer"], "").out;
    mode(&lib, 0o700);
    assert!(given.contains("cannot read library") && given.contains("Tell the operator"), "{given}");
    assert!(added.code == 2 && format!("{}{}", added.out, added.err).contains("cannot read library"), "{}{}", added.out, added.err);
    assert!(role.contains("cannot read library"));
}

#[test]
fn layer_3_a_settings_file_that_cannot_be_read_is_said_to_the_worker() {
    let w = World::new();
    put(&w.path("home/config.toml"), "library = \n");
    let given = w.worker("work", "delphi:writer");
    assert!(given.contains("config.toml") && given.contains("Tell the operator"), "{given}");
    assert!(w.worker("work", "general-purpose").is_empty());
}

#[test]
fn layer_4_an_organisations_decisions_that_are_off_reach_no_session() {
    let w = World::new();
    w.install("harbour-trust", &[(carry::INDEX, "# Index\n\n- [A page](page.md): x\n- [Agreed](agreed.md): x\n"), (carry::AGREED, "# Agreed\n\n- We sign nothing on a Friday.\n")]);
    let seen = || {
        let input = serde_json::json!({"session_id": "root-1", "cwd": w.path("work")}).to_string();
        w.run("work", &["status", "--hook", "session-start", "--host", "claude-code"], &input).out + &w.run("work", &["decision", "list"], "").out
    };
    assert_eq!(seen().matches("nothing on a Friday").count(), 2);
    w.off(&["harbour-trust:knowledge/agreed.md"]);
    assert_eq!(seen().matches("nothing on a Friday").count(), 0);
    assert!(w.show("work", &[]).contains("harbour-trust:knowledge/agreed.md: you switched it off"));
}

/// A library with something of every kind, used, switched off and refused.
fn many() -> World {
    let w = World::new();
    let agent = "---\nname: reviewer\ndescription: Reads bids.\ndelphi-role: red-team\n---\nRead the bid twice.\n";
    w.install("harbour-trust", &[("agents/reviewer.md", agent), ("skills/archive/SKILL.md", &skill("archive", "Look there.").replacen("\n---\n", "\nauthorized_agents: [scout]\n---\n", 1))]);
    put(&w.user("roles/scout.md"), "---\ntools: [Bash]\n---\nUse Bash.\n");
    put(&w.user("roles/architect.md"), "Draw it.\n");
    put(&w.user("skills/mine/SKILL.md"), &skill("mine", "x"));
    put(&w.user("notes/page.md"), "# A page\n");
    put(&w.user("bin/run.md"), "x\n");
    w.off(&["user:mine", "user:gone", "user:notes/page.md"]);
    w
}

/// LAYER-16, check 4.
#[test]
fn layer_16_specialists_and_roles_that_get_only_a_skill_are_listed_and_a_signer_is_named() {
    let w = many();
    let out = w.show("work", &[]);
    assert!(out.contains("\n  harbour-trust:reviewer: the organisation bundle `harbour-trust`, works as red-team"), "{out}");
    for (role, name) in [("red-team", "harbour-trust:reviewer"), ("scout", "harbour-trust:archive")] {
        assert!(w.run("work", &["role", role, "--added"], "").out.contains(name));
        assert!(out.lines().any(|l| l.starts_with(&format!("  {role}: ")) && l.contains(name)), "{role}: {out}");
    }
    let one = w.show("work", &["harbour-trust:reviewer"]);
    assert!(one.contains("Specialist `reviewer`") && one.contains("delphi role harbour-trust:reviewer"), "{one}");
    // The signer of what somebody else signed.
    w.team(&[("roles/writer.md", "Friendly.\n")]);
    let (shown, team) = (w.show("work", &[]), Identity::from_seed([9; 32]).did());
    assert!(shown.lines().any(|l| l.starts_with("  team: your team, ") && l.ends_with(&format!("signed by {team}"))), "{shown}");
    let did = Identity::from_seed([7; 32]).did();
    assert!(out.lines().any(|l| l.starts_with("  harbour-trust: your organisation, ") && l.ends_with(&format!("signed by {did}"))), "{out}");
}

#[test]
fn layer_16_every_name_the_list_prints_can_be_shown() {
    let w = many();
    let out = w.show("work", &[]);
    let names: Vec<&str> = out.lines().skip_while(|l| *l != "Other levels in use").filter_map(|l| l.strip_prefix("  ")).filter(|l| *l != "none").map(|l| l.split(": ").next().unwrap()).collect();
    assert!(names.len() > 9, "{names:?}");
    for name in names {
        let r = w.run("work", &["settings", "show", name], "");
        assert!(r.code == 0 && r.out.contains(name.rsplit(':').next().unwrap()), "{name}: {}", r.out);
    }
    let scout = w.show("work", &["user:scout"]);
    assert!(scout.contains("Role `scout`") && scout.contains("widen or pre-approve") && scout.contains("next: run `delphi role scout --added`"), "{scout}");
    let one = w.show("work", &["harbour-trust:reviewer"]);
    assert!(one.contains("Specialist `reviewer`") && one.contains("delphi role harbour-trust:reviewer"), "{one}");
}

#[test]
fn layer_16_a_name_that_switches_two_files_off_names_both() {
    let w = World::new();
    put(&w.user("skills/writer/SKILL.md"), &skill("writer", "x"));
    put(&w.user("roles/writer.md"), "Plain.\n");
    w.off(&["user:writer"]);
    let out = w.show("work", &[]);
    let line = out.lines().find(|l| l.starts_with("  user:writer: ")).unwrap();
    for file in ["skills/writer/SKILL.md", "roles/writer.md"] {
        assert!(line.contains(&w.user(file).display().to_string()), "{line}");
    }
    assert!(line.contains("the skill ") && line.contains("the guidance "), "{line}");
}

#[test]
fn layer_3_the_command_for_long_guidance_names_the_folder_it_is_for() {
    let w = World::new();
    w.install("harbour-trust", &[("behavior/roles/writer.md", &format!("# How we write\n\nThe trust's way.\n\n{}\n", "short words ".repeat(1000)))]);
    w.project("work it's", &["--organisation", "harbour-trust"]);
    w.project("other", &["--organisation", "none"]);
    let given = w.worker("work it's", "delphi:writer");
    let command = given.split('`').find(|p| p.starts_with("delphi role writer --added")).unwrap();
    // The worker has moved to another project's folder since, and types it there.
    let program = format!("\"{}\" --home \"{}\" --release-dir \"{}\"", env!("CARGO_BIN_EXE_delphi"), w.path("home").display(), release().display());
    let out = Command::new("/bin/sh").current_dir(w.path("other")).env("HOME", "/nonexistent-delphi-home").arg("-c").arg(command.replacen("delphi", &program, 1)).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("The trust's way."), "{command}: {}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn skill_5_skill_8_a_row_at_a_workers_start_leaves_room_for_the_command() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let row = |when: &str, chars: usize| {
        put(&dir.join("skills/long/SKILL.md"), &format!("---\nname: long\ndescription: d\n---\n## Part\n\n{}\n", "a".repeat(chars)));
        put(&dir.join("skills/TRIGGERS.toml"), &format!("[[row]]\nrole = \"writer\"\nwhen = \"{when}\"\nskill = \"long\"\nsection = \"Part\"\neffect = \"case=a; without=0/3; with=3/3; model=m; date=d; run=r\"\n"));
        delphi_next::triggers::load(&delphi_next::roles::Release::new(dir.clone()))
    };
    assert!(row("command:git push*", 9_800).is_ok());
    let refused = row("any", 9_800).unwrap_err();
    assert!(refused[0].contains("room for the line"), "{refused:?}");
    let rows = row("any", 7_200).unwrap();
    // The longest message there can be: the row, the line of what is not used, and the command with a long folder.
    let w = World::new();
    let deep = format!("work/{}", vec!["a-folder-with-a-long-name-in-it"; 25].join("/"));
    fs::create_dir_all(w.path(&deep)).unwrap();
    put(&w.user("roles/writer.md"), &"short words ".repeat(1000));
    put(&w.path("library").join(PINS_FILE), "surprise = 1\n");
    let given = w.worker(&deep, "delphi:writer");
    assert!(given.contains(&deep) && given.contains("Not used for"), "{given}");
    assert!(rows[0].text.chars().count() + 2 + given.chars().count() <= delphi_next::triggers::SERVED_CHARS);
}

// ---- from two readers' looks for bugs in levels and settings ----

/// LAYER-13: the project says `none`; a slip elsewhere in its file must not bring the organisation in, unsaid.
#[test]
fn layer_13_a_project_file_that_cannot_be_read_does_not_bring_an_organisation_in_without_a_word() {
    let w = World::new();
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we write\n\nFormal.\n"), (carry::INDEX, "# Index\n\n- [A page](page.md): x\n- [Agreed](agreed.md): x\n"), (carry::AGREED, "# Agreed\n\n- We sign nothing on a Friday.\n")]);
    w.project("other", &["--organisation", "none"]);
    assert!(w.worker("other", "delphi:writer").is_empty());
    let file = w.path("other/.delphi-project");
    let text = fs::read_to_string(&file).unwrap();
    put(&file, &text.replacen("name = ", "nane = ", 1));
    let input = serde_json::json!({"session_id": "root-1", "cwd": w.path("other")}).to_string();
    let start = w.run("other", &["status", "--hook", "session-start", "--host", "claude-code"], &input).out;
    let given = w.worker("other", "delphi:writer");
    assert!(!start.contains("nothing on a Friday") && start.contains(".delphi-project"), "{start}");
    assert!(!given.contains("Formal.") && given.contains(".delphi-project"), "{given}");
    assert!(w.show("other", &[]).contains("organisation: not settled"));
}

/// LAYER-3, LAYER-16: guidance that reaches no role is named, and where it is meant for a role by another name, the role.
#[test]
fn layer_3_layer_16_guidance_for_a_name_that_is_no_role_is_named_somewhere() {
    let mut lost = Vec::new();
    for file in ["roles/hephaestus.md", "roles/Builder.md", "roles/bulider.md", "roles/red_team.md", "roles/builder/AGENT.md", "roles/builder.markdown"] {
        let w = World::new();
        put(&w.user(file), "Never push on a Friday.\n");
        let out = w.show("work", &[]);
        if !w.worker("work", "delphi:builder").contains("Friday") && !out.contains(file) {
            lost.push(file);
        }
    }
    assert!(lost.is_empty(), "given to nobody and named nowhere: {lost:?}");
    let w = World::new();
    put(&w.user("roles/Builder.md"), "Never push on a Friday.\n");
    assert!(w.show("work", &[]).contains("did you mean `builder`?"));
    let w = World::new();
    put(&w.user("roles/builder.md"), "Never push on a Friday.\n");
    put(&w.user("roles/.DS_Store"), "x");
    assert!(w.show("work", &[]).contains("nothing is switched off, set aside or refused"));
}

#[test]
fn layer_3_layer_16_a_skill_for_a_role_by_its_display_name_is_named() {
    let w = World::new();
    put(&w.user("skills/mine/SKILL.md"), "---\nname: mine\ndescription: d\nroles: [Hephaestus]\n---\n# Mine\n\nx\n");
    let out = w.show("work", &[]);
    assert!(out.contains("user:mine: it names the role `Hephaestus`") && out.contains("did you mean `builder`?"), "{out}");
}

/// A file saved with a byte order mark, as some editors do.
#[test]
fn layer_3_layer_7_a_byte_order_mark_hides_neither_a_heading_nor_the_front_matter() {
    let w = World::new();
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we write\n\n## Tone\n\nFormal.\n")]);
    put(&w.user("roles/writer.md"), "\u{feff}## Tone\n\nPlain.\n");
    put(&w.user("roles/scout.md"), "\u{feff}---\ntools: [Bash]\n---\nPlain.\n");
    put(&w.user("skills/mine/SKILL.md"), "\u{feff}---\nname: mine\ndescription: d\nroles: [writer]\n---\n# Mine\n\nx\n");
    let writer = w.run("work", &["role", "writer", "--added"], "").out;
    let scout = w.run("work", &["role", "scout", "--added"], "").out;
    assert!(!writer.contains("Formal."), "tone");
    assert!(writer.contains("user:mine"), "skill's role");
    assert!(scout.contains("Not used"), "front matter");
}

/// `skill find` and `skill list` when the library's list of projects is damaged.
#[test]
fn skill_14_layer_3_skill_find_and_list_say_when_ones_own_skills_could_not_be_read() {
    let w = World::new();
    put(&w.user("skills/zebra/SKILL.md"), "---\nname: zebra\ndescription: Counting zebra stripes.\n---\n# Z\n\nx\n");
    assert!(w.run("work", &["skill", "find", "zebra", "stripes"], "").out.contains("user:zebra"));
    put(&w.path("library/.local/projects.toml"), "x = \n");
    let (a, b) = (w.run("work", &["skill", "find", "zebra", "stripes"], ""), w.run("work", &["skill", "list"], ""));
    assert!(a.out.contains("projects.toml") || a.err.contains("projects.toml"), "find");
    assert!(b.out.contains("projects.toml") || b.err.contains("projects.toml"), "list");
}

/// A section keeps its code when a tag stands on the line before the fence.
#[test]
fn layer_3_a_section_with_a_tag_before_its_code_is_whole() {
    let text = "# Mine\n\n## Examples\n\n<example>\n```sh\n# install it\nmake all\n```\n</example>\n\nThen read the log.\n\n## Sources\n\nCite two.\n";
    let w = World::new();
    put(&w.user("skills/mine/SKILL.md"), &format!("---\nname: mine\ndescription: d\n---\n{text}"));
    let r = w.run("work", &["skill", "user:mine", "--section", "Examples"], "");
    let s = w.run("work", &["skill", "user:mine", "--section", "Sources"], "");
    // The person's own section about sources holds over the organisation's.
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we write\n\n## Sources\n\nCite nobody.\n")]);
    put(&w.user("roles/writer.md"), text);
    let added = w.run("work", &["role", "writer", "--added"], "").out;
    assert!(r.out.contains("make all") && r.out.contains("Then read the log."), "cut");
    assert!(s.out.contains("Cite two."), "not found");
    assert!(!added.contains("Cite nobody."), "the wrong level's section is given too");
}

/// Delphi 0.7's own project file: `settings show` must not say to delete it (LIB-19).
#[test]
fn layer_16_lib_19_an_old_project_file_is_not_said_to_be_removed() {
    let w = World::new();
    put(&w.path("work/.delphi-project"), "{\"project_id\": \"abc\", \"name\": \"x\"}\n");
    let out = w.show("work", &[]);
    assert!(!out.contains("orrect or remove that file") && out.contains(".delphi-project.old"), "{out}");
}

/// The sections of every shipped skill are the ones the release before cut.
#[test]
fn layer_3_every_shipped_section_is_as_the_release_before_read_it() {
    fn old(text: &str) -> Vec<(usize, usize, &str)> {
        let mut fence: Option<&str> = None;
        let mut out = Vec::new();
        for (i, l) in text.lines().enumerate() {
            let t = l.trim_start();
            if let Some(open) = fence {
                if t.starts_with(open) && t.trim_end().chars().all(|c| open.starts_with(c)) {
                    fence = None;
                }
                continue;
            }
            fence = ['`', '~'].iter().map(|c| &t[..t.len() - t.trim_start_matches(*c).len()]).find(|run| run.len() >= 3);
            let n = l.chars().take_while(|c| *c == '#').count();
            if n > 0 && n <= 6 && l[n..].starts_with(' ') {
                out.push((i, n, l[n..].trim()));
            }
        }
        out
    }
    let mut bad = Vec::new();
    for dir in ["skills", "roles"] {
        for d in fs::read_dir(release().join(dir)).unwrap().flatten() {
            for f in ["SKILL.md", "AGENT.md"] {
                let Ok(text) = fs::read_to_string(d.path().join(f)) else { continue };
                let body = text.strip_prefix("---\n").and_then(|r| r.split_once("\n---\n")).map_or(text.as_str(), |x| x.1);
                let (a, b) = (old(body), delphi_layers::headings(body));
                if a.iter().map(|h| (h.0, h.1, h.2.to_string())).collect::<Vec<_>>() != b {
                    bad.push(format!("{}: {:?}", d.path().display(), a.iter().map(|h| (h.0, h.1, h.2.to_string())).filter(|h| !b.contains(h)).collect::<Vec<_>>()));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// A template in the organisation's guidance must not take the sections after it away.
#[test]
fn layer_3_a_template_in_a_tag_does_not_take_the_next_section_with_it() {
    let w = World::new();
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we write\n\n## Memos\n\n<template>\n```markdown\n## Summary\nOne line.\n```\n</template>\n\n## Sources\n\nCite two.\n")]);
    put(&w.user("roles/writer.md"), "## Summary\n\nThree lines.\n");
    let added = w.run("work", &["role", "writer", "--added"], "").out;
    assert!(added.contains("Cite two."), "{added}");
}

/// LAYER-3: a skill whose text cannot be read says nothing of its roles, and a folder that is a link is never followed: every role is told.
#[test]
fn layer_3_layer_16_a_skill_that_cannot_be_read_or_whose_folder_is_a_link_is_said_to_every_role() {
    let w = World::new();
    put(&w.user("skills/broken/SKILL.md"), "---\nname: broken\ndescription: d\nroles: [writer\n---\nx\n");
    put(&w.path("elsewhere/SKILL.md"), &skill("linked", "x"));
    fs::create_dir_all(w.user("skills")).unwrap();
    std::os::unix::fs::symlink(w.path("elsewhere"), w.user("skills/linked")).unwrap();
    put(&w.user("skills/fine/SKILL.md"), "---\nname: fine\ndescription: d\nroles: [scout]\n---\nx\n");
    let out = w.run("work", &["role", "writer", "--added"], "").out;
    assert!(out.contains("user:broken") && out.contains("user:skills/linked"), "{out}");
    assert!(!out.contains("user:fine"), "{out}");
}

/// LAYER-16: a refused file is shown with its fix, though another file of the role was refused for the same reason.
#[test]
fn layer_16_two_files_refused_for_one_reason_are_both_shown_for_the_role() {
    let w = World::new();
    let t = w.team(&[("roles/builder.md", "Friendly.\n"), ("skills/deploy/SKILL.md", "---\nname: deploy\ndescription: d\nroles: [builder]\n---\nx\n")]);
    put(&t.join("roles/builder.md"), "Changed.\n");
    put(&t.join("skills/deploy/SKILL.md"), "---\nname: deploy\ndescription: d\nroles: [builder]\n---\nChanged.\n");
    let out = w.show("work", &["builder"]);
    assert!(out.contains("team:builder: ") && out.contains("team:deploy"), "{out}");
}

/// LAYER-16: the team's guidance for a role holds, though a skill of the team with the role's name is held over by the operator's.
#[test]
fn layer_16_the_teams_guidance_does_not_lose_because_a_skill_of_its_name_does() {
    let w = World::new();
    w.team(&[("roles/builder.md", "Friendly.\n"), ("skills/builder/SKILL.md", &skill("builder", "x"))]);
    put(&w.user("skills/builder/SKILL.md"), &skill("builder", "y"));
    let out = w.show("work", &["builder"]);
    let role = &out[out.find("Role `builder`").unwrap()..];
    assert!(role.contains("holds: given whole") && !role.contains("does not hold"), "{out}");
    assert!(out.contains("does not hold: `user:builder` does"), "{out}");
}

/// LAYER-10, LAYER-16: a bundle of one name that is set aside does not hide the one of that name that is in use.
#[test]
fn layer_10_layer_16_a_second_bundle_of_one_name_does_not_hide_the_one_in_use() {
    let w = World::new();
    w.install("harbour-trust", &[]);
    let first = w.bundle_dir();
    let second = w.path("library/bundles/harbour-trust@00000000");
    assert!(Command::new("cp").arg("-R").arg(&first).arg(&second).status().unwrap().success());
    let pins = w.path("library").join(PINS_FILE);
    let text = fs::read_to_string(&pins).unwrap();
    let block = &text[text.find("[[bundle]]").unwrap()..];
    put(&pins, &format!("{text}\n{}", block.replace(first.file_name().unwrap().to_str().unwrap(), "harbour-trust@00000000")));
    w.project("other", &["--organisation", "harbour-trust"]);
    let out = w.show("other", &[]);
    assert!(out.contains("another bundle in use is already named `harbour-trust`"), "{out}");
    assert!(out.lines().any(|l| l.starts_with("  harbour-trust: your organisation")), "{out}");
}

/// LAYER-3: with no library set up, what is added is nothing, as the same command without `--added` says.
#[test]
fn layer_3_role_added_with_no_library_set_up_says_nothing_is_added() {
    let w = World::new();
    let o = Command::new(env!("CARGO_BIN_EXE_delphi")).current_dir(w.path("work")).env_clear().args(["role", "builder", "--added", "--release-dir"]).arg(release()).output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert!(o.status.success() && said.contains("nothing is added for `builder` here"), "{said}");
}

/// LAYER-3: a hook that gives an empty folder works where it is, as it does where it gives none.
#[test]
fn layer_3_a_worker_hook_with_an_empty_folder_names_the_folder_it_is_run_in() {
    let w = World::new();
    put(&w.user("roles/writer.md"), &"short words ".repeat(1000));
    let input = serde_json::json!({"agent_type": "delphi:writer", "cwd": ""}).to_string();
    let r = w.run("work", &["skill", "--hook", "subagent-start", "--host", "claude-code"], &input);
    let given = serde_json::from_str::<serde_json::Value>(&r.out).unwrap()["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string();
    assert!(given.contains(&w.path("work").display().to_string()), "{given}");
}

/// LAYER-3: an ordinary roles folder gives no noise; a folder or file named for a role does.
#[test]
fn layer_3_layer_16_an_ordinary_roles_folder_is_not_named_as_unused() {
    let w = World::new();
    put(&w.user("roles/builder.md"), "Never push on a Friday.\n");
    for file in ["roles/README.md", "roles/readme.md", "roles/.DS_Store", "roles/notes/todo.md", "roles/.git/HEAD.md", "roles/archive/old/ideas.md"] {
        put(&w.user(file), "Notes for myself.\n");
    }
    let out = w.show("work", &[]);
    assert!(out.contains("nothing is switched off, set aside or refused"), "{out}");
    // A subfolder named for a role is still said.
    put(&w.user("roles/writer/AGENT.md"), "Be plain.\n");
    assert!(w.show("work", &[]).contains("roles/writer/AGENT.md"));
}

/// LAYER-3 (3): a section only the bundle's guidance has is kept when the operator's has the same `Tone` section.
#[test]
fn layer_3_a_section_only_the_bundle_has_is_kept_beside_the_operators() {
    let w = World::new();
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we write\n\n## Tone\n\nFormal.\n\n## Sources\n\nCite two.\n\n## Length\n\nShort.\n")]);
    put(&w.user("roles/writer.md"), "## Tone\n\nPlain.\n");
    let given = w.worker("work", "delphi:writer");
    assert!(given.contains("Plain.") && given.contains("Cite two.") && given.contains("Short.") && !given.contains("Formal."), "{given}");
    assert!(given.contains("Left out: its section \"Tone\"; the one in `user:writer` holds."), "{given}");
}

/// LAYER-3 (4): a row's section and guidance that are each under the limit, and fit it together, are both given.
#[test]
fn layer_3_a_section_and_guidance_that_fit_together_are_given_together() {
    let w = World::new();
    put(&w.user("roles/architect.md"), &format!("## Mine\n\n{}END\n", "word ".repeat(1000)));
    let given = w.worker("work", "delphi:architect");
    assert!(given.starts_with("Skill `divergent-options`") && given.contains("END") && !given.contains("--added"), "{given}");
    assert!(given.chars().count() <= 10_000, "{}", given.chars().count());
}

/// LAYER-16 (3): each of the three says what to do, and `settings show <name>` the same.
#[test]
fn layer_16_each_thing_set_aside_says_what_to_do() {
    let w = World::new();
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we work\n\n## Tone\n\nFormal.\n")]);
    put(&w.user("roles/scout.md"), "---\ntools: [Bash]\n---\nUse Bash.\n");
    put(&w.user("skills/mine/SKILL.md"), &skill("mine", "x"));
    w.off(&["user:mine"]);
    put(&w.bundle_dir().join("behavior/roles/writer.md"), "Changed.\n");
    let out = w.show("work", &[]);
    for (name, what_to_do) in [("harbour-trust", "Add it again from the original file"), ("user:scout", "Correct or delete "), ("user:mine", "Take `user:mine` out of `off`")] {
        let line = out.lines().find(|l| l.starts_with(&format!("  {name}: "))).unwrap_or_else(|| panic!("{name} in {out}"));
        assert!(line.contains(". ") && line.to_lowercase().contains(&what_to_do.to_lowercase()), "{line}");
    }
}

/// LAYER-10: `skill <name>`, `skill find` and `skill list` each say, in one line, that a bundle is set aside.
#[test]
fn layer_10_skill_commands_name_a_bundle_that_is_set_aside() {
    let w = World::new();
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we work\n\n## Tone\n\nFormal.\n"), ("skills/zebra/SKILL.md", &skill("zebra", "Count stripes."))]);
    put(&w.bundle_dir().join("behavior/roles/writer.md"), "Changed.\n");
    let named = |t: &str| t.lines().filter(|l| l.contains("harbour-trust") && l.contains("set aside") && l.contains("changed, added or removed")).count();
    let shown = w.run("work", &["skill", SHIPPED], "");
    assert!(shown.code == 0 && named(&shown.err) == 1 && !shown.out.contains("harbour-trust"), "{}{}", shown.out, shown.err);
    let missing = w.run("work", &["skill", "no-such-skill"], "");
    assert!(missing.code == 2 && named(&format!("{}{}", missing.out, missing.err)) == 1, "{} {}{}", missing.code, missing.out, missing.err);
    let found = w.run("work", &["skill", "find", "concision", "audit"], "");
    let list = w.run("work", &["skill", "list"], "");
    assert_eq!((named(&found.out), named(&list.out)), (1, 1), "{}{}{}{}", found.out, found.err, list.out, list.err);
}

/// LAYER-3: when the skill a trigger row names has no such section, the worker still gets the guidance and the "Not used" line.
#[test]
fn layer_3_a_row_whose_section_is_missing_still_gives_the_guidance_and_the_not_used_line() {
    let w = World::new();
    let rel = w.path("release");
    put(&rel.join("skills/TRIGGERS.toml"), "[[row]]\nrole = \"writer\"\nwhen = \"any\"\nskill = \"plain\"\nsection = \"Missing\"\neffect = \"none recorded\"\n");
    put(&rel.join("skills/plain/SKILL.md"), &skill("plain", "No section of that name."));
    put(&w.user("roles/writer.md"), "Plain words.\n");
    put(&w.user("roles/bulider.md"), "Never named.\n");
    w.install("harbour-trust", &[("behavior/roles/writer.md", "# How we work\n\nFormal.\n")]);
    put(&w.bundle_dir().join("behavior/roles/writer.md"), "Changed.\n");
    let input = serde_json::json!({"agent_type": "delphi:writer", "cwd": w.path("work")}).to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_delphi"))
        .current_dir(w.path("work"))
        .env("HOME", "/nonexistent-delphi-home")
        .env_remove("DELPHI_NEXT_HOME")
        .args(["skill", "--hook", "subagent-start", "--host", "claude-code", "--home"])
        .arg(w.path("home"))
        .arg("--release-dir")
        .arg(&rel)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let o = child.wait_with_output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(o.status.success() && out.contains("Plain words.") && out.contains("Not used for `writer`") && out.contains("harbour-trust"), "{out}{}", String::from_utf8_lossy(&o.stderr));
}

/// LAYER-13: a project file that cannot be read is not the project's answer "none": nothing says it does not name the organisation.
#[test]
fn layer_13_a_broken_project_file_is_said_to_be_broken_not_to_name_no_organisation() {
    let w = World::new();
    w.install("harbour-trust", &[("skills/zebra/SKILL.md", &skill("zebra", "Count stripes."))]);
    w.project("other", &["--organisation", "harbour-trust"]);
    let file = w.path("other/.delphi-project");
    let text = fs::read_to_string(&file).unwrap();
    put(&file, &text.replacen("name = ", "nane = ", 1));
    for out in [w.show("other", &[]), w.show("other", &["harbour-trust:zebra"]), w.show("other", &["zebra"])] {
        assert!(!out.contains("does not name it") && !out.contains("project start --organisation"), "{out}");
    }
    assert!(w.show("other", &["zebra"]).contains(".delphi-project"));
    let found = w.run("other", &["skill", "find", "zebra", "stripes"], "");
    let list = w.run("other", &["skill", "list"], "");
    for r in [&found, &list] {
        let all = format!("{}{}", r.out, r.err);
        assert!(all.contains(".delphi-project") && !all.contains("does not name"), "{all}");
    }
}

/// LAYER-3: a stray file beside a skill is meant for that skill's roles, not for every worker; and the operator's own refused file is
/// among the three that are named, however many the team's are.
#[test]
fn layer_3_a_file_beside_a_skill_is_meant_for_its_roles_and_the_operators_own_is_named_first() {
    let w = World::new();
    put(&w.user("skills/mine/SKILL.md"), "---\nname: mine\ndescription: d\nroles: [builder]\n---\n# Mine\n\nx\n");
    put(&w.user("skills/mine/run.sh"), "#!/bin/sh\necho hi\n");
    for role in ["writer", "scout"] {
        let given = w.worker("work", &format!("delphi:{role}"));
        assert!(!given.contains("Not used"), "{role}: {given}");
    }
    let line = w.not_used("builder");
    assert!(line.contains("run.sh"), "{line}");
    let w = World::new();
    let bad = |n: &str| format!("---\nname: {n}\ndescription: d\nroles: [scout]\ntools: [Bash]\n---\n# {n}\n\nx\n");
    w.team(&[("skills/a/SKILL.md", &bad("a")), ("skills/b/SKILL.md", &bad("b")), ("skills/c/SKILL.md", &bad("c")), ("skills/d/SKILL.md", &bad("d"))]);
    put(&w.user("roles/scout.md"), "---\ntools: [Bash]\n---\nUse Bash.\n");
    let line = w.not_used("scout");
    assert!(line.contains("`user:scout`"), "{line}");
}

/// SHARE-1, LAYER-4: a team's prefix is `team:`, so a team taking a bundle's name while `bundle add` waits does not clash and both stay;
/// any old team-id entry in `off` is rewritten to `team` before the bundle pin is stored, so the team stays off and the bundle is on.
#[test]
fn share_1_bundle_add_keeps_both_when_a_team_of_the_same_name_joined_meanwhile() {
    let w = World::new();
    let pins = w.path("library").join(PINS_FILE);
    let out = w.install_with("harbour-trust", &[("behavior/roles/writer.md", "# How we write\n\nFormal.\n")], &mut |_: &str| {
        put(&pins, &format!("off = [\"harbour-trust\"]\n\n[team]\nid = \"harbour-trust\"\ndir = \"{}\"\nroster = [\"{}\"]\n", w.path("team").display(), Identity::from_seed([9; 32]).did()));
        Ok(())
    });
    assert_eq!(out.code, 0, "{} {}", out.verdict, out.text);
    assert!(out.text.contains("Updated `off` in .local/layers.toml: `harbour-trust` to `team`."), "{}", out.text);
    let after = fs::read_to_string(&pins).unwrap();
    assert!(after.contains("off = [\"team\"]") && after.contains("[[bundle]]") && after.contains("name = \"harbour-trust\"") && after.contains("[team]") && after.contains("id = \"harbour-trust\""), "{after}");
}

/// LAYER-3, LAYER-16: a skill that stands where none is read is named, and an editor's backup is not.
#[test]
fn layer_3_layer_16_a_misplaced_skill_is_named_and_a_backup_file_is_not() {
    for file in ["skills/Mine/SKILL.md", "skills/mine.md"] {
        let w = World::new();
        put(&w.user(file), "---\nname: mine\ndescription: d\n---\n# Mine\n\nx\n");
        let out = w.show("work", &[]);
        assert!(out.contains(file) && !out.contains("nothing is switched off, set aside or refused"), "{file}: {out}");
    }
    for file in ["roles/builder.md~", "roles/builder.md.bak", "roles/.builder.md.swp", "roles/builder.md.orig"] {
        let w = World::new();
        put(&w.user("roles/builder.md"), "Never push on a Friday.\n");
        put(&w.user(file), "old\n");
        let out = w.show("work", &[]);
        assert!(out.contains("nothing is switched off, set aside or refused"), "{file}: {out}");
    }
}

/// LAYER-3: the refusal of the pins file itself is named before the files that were refused.
#[test]
fn layer_3_the_refusal_of_the_pins_file_is_named_before_any_refused_file() {
    let w = World::new();
    let bad = |n: &str| format!("---\nname: {n}\ndescription: d\nroles: [scout]\ntools: [Bash]\n---\n# {n}\n\nx\n");
    for n in ["a", "b", "c", "d"] {
        put(&w.user(&format!("skills/{n}/SKILL.md")), &bad(n));
    }
    put(&w.path("library").join(PINS_FILE), "surprise = 1\n");
    let line = w.not_used("scout");
    assert!(line.contains("layers.toml"), "{line}");
}

/// LAYER-16: what is named as stray gets a fix that is a name a skill may have, and for a team's file the team is to be asked; a linked
/// folder is not followed.
#[test]
fn layer_16_a_stray_skill_gets_a_valid_name_and_a_teams_file_is_for_the_team_to_mend() {
    let w = World::new();
    put(&w.user("skills/my_skill.md"), "x\n");
    put(&w.user("skills/my.skill/SKILL.md"), "x\n");
    w.team(&[("skills/Bad_Name/SKILL.md", "x\n"), ("roles/bulid.md", "x\n")]);
    let out = w.show("work", &[]).to_lowercase();
    assert!(out.contains("put it in `skills/my-skill/skill.md`") && out.contains("rename the folder `skills/my-skill`"), "{out}");
    let team: Vec<&str> = out.lines().filter(|l| l.contains("bad_name") || l.contains("bulid.md")).collect();
    assert!(team.len() == 2 && team.iter().any(|l| l.contains("skills/bad-name")) && team.iter().all(|l| l.contains("ask the team")), "{team:?}");
    let w = World::new();
    let outside = w.path("elsewhere");
    put(&outside.join("loose.md"), "x\n");
    fs::create_dir_all(w.user("roles")).unwrap();
    std::os::unix::fs::symlink(&outside, w.user("skills")).unwrap();
    assert!(!w.show("work", &[]).contains("loose.md"));
}

/// LAYER-15 check (1), LAYER-4 checks (1) and (2): replacing a skill across core, org, team and user; switching off layers in turn;
/// printing each version alone by its full name; legacy team id in `off`.
#[test]
fn layer_15_check_1_layer_4_check_1_and_2_replacing_a_skill_and_full_names() {
    let w = World::new();
    let core_text = fs::read_to_string(release().join(format!("skills/{SHIPPED}/SKILL.md"))).unwrap();
    w.install("harbour-trust", &[(&format!("skills/{SHIPPED}/SKILL.md"), &skill(SHIPPED, "Org version only."))]);
    put(&w.user(&format!("skills/{SHIPPED}/SKILL.md")), &skill(SHIPPED, "User version only."));

    // LAYER-15 check (1): with one skill at core, organisation and operator, only the operator's text is printed, and its first line names the other two.
    let out = w.run("work", &["skill", SHIPPED], "").out;
    let first = out.lines().next().unwrap_or("");
    assert!(first.contains("operator") && first.contains(&format!("harbour-trust:{SHIPPED}")) && first.contains(&format!("core:{SHIPPED}")), "{first}");
    assert!(out.contains("User version only.") && !out.contains("Org version only.") && !out.contains("When to use"), "{out}");

    // Add team too, and check LAYER-4 check (2): each full name prints its own version, including those that do not hold.
    w.team(&[(&format!("skills/{SHIPPED}/SKILL.md"), &skill(SHIPPED, "Team version only."))]);
    let all_four = w.run("work", &["skill", SHIPPED], "").out;
    let first = all_four.lines().next().unwrap_or("");
    assert!(first.contains(&format!("team:{SHIPPED}")) && first.contains(&format!("harbour-trust:{SHIPPED}")) && first.contains(&format!("core:{SHIPPED}")), "{first}");
    assert_eq!(w.run("work", &["skill", &format!("core:{SHIPPED}")], "").out, core_text);
    for (full, want, not) in [
        (format!("harbour-trust:{SHIPPED}"), "Org version only.", "User version only."),
        (format!("team:{SHIPPED}"), "Team version only.", "User version only."),
        (format!("user:{SHIPPED}"), "User version only.", "Team version only."),
    ] {
        let r = w.run("work", &["skill", &full], "");
        assert!(r.code == 0 && r.out.contains(want) && !r.out.contains(not), "{full}: {}{}", r.out, r.err);
    }

    // LAYER-4 check (1): with user off -> team holds; with user and team off -> bundle holds; with all three off -> core holds.
    w.off(&["user"]);
    let r = w.run("work", &["skill", SHIPPED], "");
    assert!(r.out.contains("Team version only.") && !r.out.contains("User version only."), "{}", r.out);
    assert_eq!(w.run("work", &["skill", &format!("user:{SHIPPED}")], "").code, 2, "what is off counts as absent by its full name too");

    w.off(&["user", "team"]);
    let r = w.run("work", &["skill", SHIPPED], "");
    assert!(r.out.contains("Org version only.") && r.out.lines().next().unwrap_or("").contains(&format!("core:{SHIPPED}")), "{}", r.out);
    assert_eq!(w.run("work", &["skill", &format!("team:{SHIPPED}")], "").code, 2);

    // Pre-0.8 `off` naming the team by its id still switches the team off and is named in `settings show`, never silently dropped.
    w.off(&["user", "trust-team"]);
    let r = w.run("work", &["skill", SHIPPED], "");
    assert!(r.out.contains("Org version only."), "{}", r.out);
    let shown = w.show("work", &[]);
    assert!(shown.contains("team: you switched it off") && shown.contains("take `trust-team` out of `off`") && !shown.contains("nothing here is called that"), "{shown}");

    w.off(&["user", "team", "harbour-trust"]);
    assert_eq!(w.run("work", &["skill", SHIPPED], "").out, core_text, "with all three off, core holds");

    // Refused file under a switched-off source is shown as switched off in `settings show <name>`.
    put(&w.user("roles/scout.md"), "---\ntools: [Bash]\n---\nUse Bash.\n");
    w.off(&["user"]);
    assert!(w.show("work", &["scout"]).contains("not used: you switched it off"), "{}", w.show("work", &["scout"]));
}

/// LAYER-15 check (2) and SKILL-14: `skill find` and `skill list` show each skill name once, and equal scores put the named role's skills
/// first (even when it is a bundle's skill), then go by name.
#[test]
fn layer_15_check_2_skill_14_find_and_list_show_once_and_role_breaks_ties() {
    let w = World::new();
    let org_shipped = format!("---\nname: {SHIPPED}\ndescription: Narwhal tusks and narwhal pods.\nauthorized_agents: [writer]\n---\n# Org\n\nOrg.\n");
    let user_shipped = format!("---\nname: {SHIPPED}\ndescription: Narwhal tusks and narwhal pods.\nroles: [writer]\n---\n# User\n\nUser.\n");
    let org_tie = "---\nname: quokka-org\ndescription: Quokka habitats.\nauthorized_agents: [writer]\n---\n# Quokka org\n\nOrg.\n";
    let user_tie = "---\nname: quokka-user\ndescription: Quokka habitats.\nroles: [scout]\n---\n# Quokka user\n\nUser.\n";
    w.install("harbour-trust", &[(&format!("skills/{SHIPPED}/SKILL.md"), &org_shipped), ("skills/quokka-org/SKILL.md", org_tie)]);
    put(&w.user(&format!("skills/{SHIPPED}/SKILL.md")), &user_shipped);
    put(&w.user("skills/quokka-user/SKILL.md"), user_tie);

    let found = w.run("work", &["skill", "find", "narwhal", "tusks"], "").out;
    let names: Vec<&str> = found.lines().filter(|l| !l.starts_with(' ') && !l.starts_with("verdict:") && !l.starts_with("next:")).collect();
    assert_eq!(names.len(), 1, "{found}");
    assert!(names[0].starts_with(&format!("user:{SHIPPED} [your own]")), "{found}");

    let list_json = w.run("work", &["skill", "list", "--json"], "").out;
    let v: serde_json::Value = serde_json::from_str(&list_json).unwrap();
    let bare_hits: Vec<&str> = v["skills"].as_array().unwrap().iter().filter_map(|s| s["name"].as_str()).filter(|n| n.rsplit(':').next() == Some(SHIPPED)).collect();
    assert_eq!(bare_hits, [format!("user:{SHIPPED}")], "listed once, as the holding level");

    // Equal scores: `--role writer` puts the bundle's `quokka-org` before `user:quokka-user`; `--role scout` puts `user:quokka-user` first.
    let as_writer = w.run("work", &["skill", "find", "--role", "writer", "quokka", "habitats"], "").out;
    assert!(as_writer.find("harbour-trust:quokka-org").unwrap() < as_writer.find("user:quokka-user").unwrap(), "{as_writer}");
    let as_scout = w.run("work", &["skill", "find", "--role", "scout", "quokka", "habitats"], "").out;
    assert!(as_scout.find("user:quokka-user").unwrap() < as_scout.find("harbour-trust:quokka-org").unwrap(), "{as_scout}");
}

/// LAYER-15 check (3) and SKILL-5: a trigger row serves the holding level's section, nothing when that skill has none, and a one-line
/// command when past the limit; works for both `any` and `command:` rows.
#[test]
fn layer_15_check_3_skill_5_trigger_row_serves_holding_section_or_nothing_when_absent() {
    let w = World::new();
    let org_skill = "---\nname: divergent-options\ndescription: Org options.\n---\n# Options\n\n## Output format\n\nGive three options from the trust.\n";
    w.install("harbour-trust", &[("skills/divergent-options/SKILL.md", org_skill)]);
    let given = w.worker("work", "delphi:architect");
    assert!(given.starts_with("Skill `divergent-options`, section `Output format`, served by rule from the organisation bundle `harbour-trust`"), "{given}");
    assert!(given.contains("> Give three options from the trust.") && !given.contains("from the delphi release"), "{given}");

    // User replaces org: user's section holds.
    put(&w.user("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ndescription: My options.\n---\n# Options\n\n## Output format\n\nGive two short options.\n");
    let given = w.worker("work", "delphi:architect");
    assert!(given.starts_with("Skill `divergent-options`, section `Output format`, served by rule from the operator's own files."), "{given}");
    assert!(given.contains("Give two short options.") && !given.contains("from the trust"), "{given}");

    // Holding skill lacks the section: nothing is served by the trigger row (and explicit `roles: []` leaves the whole start text empty).
    put(&w.user("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ndescription: My options.\n---\n# Options\n\n## Steps\n\nThink first.\n");
    let given = w.worker("work", "delphi:architect");
    assert!(!given.contains("served by rule") && !given.contains("Output format"), "{given}");
    put(&w.user("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ndescription: My options.\nroles: []\n---\n# Options\n\n## Steps\n\nThink first.\n");
    assert!(w.worker("work", "delphi:architect").is_empty(), "no Output format section and explicit empty roles -> nothing served");

    // Holding section over the 7,400-char start limit (8,000 chars, below 10,000): one line with the command, never cut.
    put(&w.user("skills/divergent-options/SKILL.md"), &format!("---\nname: divergent-options\ndescription: Long.\n---\n# Options\n\n## Output format\n\n{}\n", "word ".repeat(1600)));
    let given = w.worker("work", "delphi:architect");
    let served = given.split("\n\n## Added for the role").next().unwrap_or("");
    assert!(served.lines().count() == 1 && served.contains("delphi skill user:divergent-options --section 'Output format'") && !given.contains("word word"), "{given}");

    // `command:` trigger row (`pre-tool`) also goes by the holding skill.
    let rel = w.path("custom-release");
    put(&rel.join("skills/deploy-check/SKILL.md"), "---\nname: deploy-check\ndescription: Core.\n---\n# Deploy\n\n## Checklist\n\nCore checklist.\n");
    put(&rel.join("skills/TRIGGERS.toml"), "[[row]]\nrole = \"builder\"\nwhen = \"command:cargo publish*\"\nskill = \"deploy-check\"\nsection = \"Checklist\"\neffect = \"case=c; without=0/3; with=3/3; model=m; date=d; run=r\"\n");
    let pre_tool = |w: &World| {
        let input = serde_json::json!({"agent_type": "delphi:builder", "tool_name": "Bash", "tool_input": {"command": "cargo publish"}, "cwd": w.path("work")}).to_string();
        let mut child = Command::new(env!("CARGO_BIN_EXE_delphi")).current_dir(w.path("work")).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").args(["skill", "--hook", "pre-tool", "--host", "claude-code", "--home"]).arg(w.path("home")).arg("--release-dir").arg(&rel).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
    };
    put(&w.user("skills/deploy-check/SKILL.md"), "---\nname: deploy-check\ndescription: Mine.\n---\n# Deploy\n\n## Checklist\n\nUser checklist.\n");
    let out = pre_tool(&w);
    assert!(out.contains("User checklist.") && out.contains("operator's own files") && !out.contains("Core checklist."), "{out}");
    put(&w.user("skills/deploy-check/SKILL.md"), "---\nname: deploy-check\ndescription: Mine.\n---\n# Deploy\n\n## Notes\n\nNo checklist.\n");
    assert!(pre_tool(&w).is_empty(), "pre-tool serves nothing when holding skill lacks section");
}

/// LAYER-15 check (4) and LAYER-4 reserved bundle names: `bundle make` and `bundle add` name each shipped skill the bundle replaces, and
/// not a new skill, before the yes; reserved words cannot be bundle names.
#[test]
fn layer_15_check_4_bundle_make_and_add_name_only_replaced_shipped_skills() {
    let w = World::new();
    let folder = w.path("harbour-src");
    let start = Ctx { home: Some(w.path("home")), release: Some(release()), repo: Some(w.path("work")), name: Some("Harbour Trust".into()), args: vec!["start".into(), folder.display().to_string()], ..Default::default() };
    assert_eq!(command_with(&start, &mut |_: &str| Ok(())).code, 0);
    put(&folder.join("knowledge/page.md"), "# Note\n\nPlain text.\n");
    put(&folder.join(format!("skills/{SHIPPED}/SKILL.md")), &skill(SHIPPED, "Our concision audit."));
    put(&folder.join("skills/harbour-checklist/SKILL.md"), &skill("harbour-checklist", "A brand-new skill."));

    let mut make_preview = String::new();
    let make = Ctx { home: Some(w.path("home")), release: Some(release()), repo: Some(w.path("work")), args: vec!["make".into(), folder.display().to_string()], ..Default::default() };
    let made = command_with(&make, &mut |p: &str| {
        make_preview = p.to_string();
        Ok(())
    });
    assert_eq!(made.code, 0, "{} {}", made.verdict, made.text);
    let rep_part = make_preview.split("Replaces shipped skills (1)").nth(1).unwrap_or_else(|| panic!("no replacement list in make preview:\n{make_preview}")).split("\n\n").next().unwrap();
    assert!(rep_part.contains(SHIPPED) && !rep_part.contains("harbour-checklist"), "{rep_part}");

    let bundle_file = made.data["file"].as_str().unwrap().to_string();
    let mut add_preview = String::new();
    let add = Ctx { home: Some(w.path("home")), release: Some(release()), repo: Some(w.path("work")), args: vec!["add".into(), bundle_file], ..Default::default() };
    let added = command_with(&add, &mut |p: &str| {
        add_preview = p.to_string();
        Ok(())
    });
    assert_eq!(added.code, 0, "{} {}", added.verdict, added.text);
    let rep_part = add_preview.split("Replaces shipped skills (1)").nth(1).unwrap_or_else(|| panic!("no replacement list in add preview:\n{add_preview}")).split("\n\n").next().unwrap();
    assert!(rep_part.contains(SHIPPED) && !rep_part.contains("harbour-checklist"), "{rep_part}");

    // LAYER-4: no bundle can be called core, org, team, user, delphi or none.
    for word in ["core", "org", "team", "user", "delphi", "none"] {
        let dir = w.path(&format!("bad-{word}"));
        let ctx = Ctx { home: Some(w.path("home")), release: Some(release()), repo: Some(w.path("work")), name: Some(word.into()), args: vec!["start".into(), dir.display().to_string()], ..Default::default() };
        let r = command_with(&ctx, &mut |_: &str| Ok(()));
        assert!(r.code == 2 && r.verdict.contains(&format!("a bundle cannot be called `{word}`")), "{word}: {}", r.verdict);
    }
}

/// SKILL-10: where another level replaced a role's `any` skill, `role <id> --added` prints the section to follow in its place, or says
/// that the shipped one no longer holds; `skill core:<name>` still prints the shipped one.
#[test]
fn skill_10_role_added_prints_replacement_section_or_says_shipped_no_longer_holds() {
    let w = World::new();
    let core_text = fs::read_to_string(release().join("skills/divergent-options/SKILL.md")).unwrap();
    assert!(w.run("work", &["role", "architect", "--added"], "").out.is_empty());

    // Replacement has the section: `role architect --added` prints it in place of the shipped one.
    put(&w.user("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ndescription: Mine.\n---\n# Options\n\n## Output format\n\nList two options with costs.\n");
    let r = w.run("work", &["role", "architect", "--added"], "");
    assert!(r.code == 0 && r.err.contains("verdict: ok:"), "{}", r.err);
    assert!(r.out.contains("### In place of a skill Delphi ships") && r.out.contains("List two options with costs.") && r.out.contains("Follow this section in place of the shipped one"), "{}", r.out);
    assert_eq!(w.run("work", &["skill", "core:divergent-options"], "").out, core_text);
    assert!(w.run("work", &["skill", "divergent-options"], "").out.contains("List two options with costs."));

    // Replacement lacks the section: `role architect --added` says the shipped one no longer holds.
    put(&w.user("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ndescription: Mine.\n---\n# Options\n\n## Steps\n\nAsk first.\n");
    let r = w.run("work", &["role", "architect", "--added"], "");
    assert!(r.code == 0 && r.err.contains("verdict: ok:"), "{}", r.err);
    assert!(r.out.contains("### In place of a skill Delphi ships") && r.out.contains("no longer holds") && !r.out.contains("List two options"), "{}", r.out);
}

/// LAYER-16: stray `skills/mine.md` warns when `skills/mine/SKILL.md` already exists, and lowercase `skills/other/skill.md` is named.
#[test]
fn layer_16_stray_skill_warns_when_target_exists_and_names_lowercase_skill_md() {
    let w = World::new();
    put(&w.user("skills/mine/SKILL.md"), &skill("mine", "Keep this file."));
    put(&w.user("skills/mine.md"), "Stray copy.\n");
    put(&w.user("skills/other/skill.md"), &skill("other", "Lowercase filename."));
    let out = w.show("work", &[]);
    let mine_line = out.lines().find(|l| l.contains("skills/mine.md:")).unwrap_or_else(|| panic!("skills/mine.md not named:\n{out}"));
    assert!(mine_line.contains("`skills/mine/SKILL.md` already exists") && !mine_line.contains("Put it in `skills/mine/SKILL.md`"), "{mine_line}");
    let lower_line = out.lines().find(|l| l.contains("skills/other/skill.md:")).unwrap_or_else(|| panic!("skills/other/skill.md not named:\n{out}"));
    assert!(lower_line.contains("skills/other/SKILL.md") && lower_line.contains("capitals"), "{lower_line}");
}

// ---- from the reader's hunt on replacing a skill ----

/// LAYER-4: what was switched off under the old team id stays off on the team and never moves to a bundle of that name; `bundle add` and
/// `bundle remove` rewrite those entries to `team` / `team:<name>` and say in one line what changed.
#[test]
fn layer_4_old_off_team_and_team_skill_stay_off_when_bundle_of_same_name_is_added() {
    let w = World::new();
    w.team(&[("skills/deploy/SKILL.md", "---\nname: deploy\ndescription: d\nroles: [builder]\n---\nTeam deploy.\n"), ("roles/builder.md", "Team guidance.\n")]);
    w.off(&["trust-team"]);
    assert!(w.run("work", &["role", "builder", "--added"], "").out.is_empty());
    let out = w.install_with("trust-team", &[("skills/press/SKILL.md", &skill("press", "Bundle text."))], &mut |_: &str| Ok(()));
    assert_eq!(out.code, 0, "{} {}", out.verdict, out.text);
    assert!(out.text.lines().any(|l| l == "Updated `off` in .local/layers.toml: `trust-team` to `team`."), "{}", out.text);
    assert!(!w.run("work", &["role", "builder", "--added"], "").out.contains("Team guidance."));
    assert!(w.run("work", &["skill", "press"], "").out.contains("Bundle text."), "new bundle is on, not switched off");
    // Removing the bundle does not delete `team` from `off`.
    let rm = command_with(&Ctx { home: Some(w.path("home")), release: Some(release()), repo: Some(w.path("work")), args: vec!["remove".into(), "trust-team".into()], ..Default::default() }, &mut |_: &str| Ok(()));
    assert_eq!(rm.code, 0, "{} {}", rm.verdict, rm.text);
    assert!(!w.run("work", &["role", "builder", "--added"], "").out.contains("Team guidance."));
    assert_eq!(delphi_layers::Pins::load(&w.path("library")).unwrap().off, ["team"]);

    // The same for one team skill switched off by the old team id.
    let w = World::new();
    w.team(&[("skills/divergent-options/SKILL.md", "---\nname: divergent-options\ndescription: d\nroles: [architect]\n---\n## Output format\n\nTeam format.\n")]);
    w.off(&["trust-team:divergent-options"]);
    assert!(!w.worker("work", "delphi:architect").contains("Team format."));
    let out = w.install_with("trust-team", &[("skills/press/SKILL.md", &skill("press", "Bundle text."))], &mut |_: &str| Ok(()));
    assert_eq!(out.code, 0, "{} {}", out.verdict, out.text);
    assert!(out.text.lines().any(|l| l == "Updated `off` in .local/layers.toml: `trust-team:divergent-options` to `team:divergent-options`."), "{}", out.text);
    assert!(!w.worker("work", "delphi:architect").contains("Team format."));
    assert!(!w.show("work", &[]).contains("nothing here is called that"));

    // `bundle remove` of another bundle also rewrites an old team-id entry in `off` and says so in one line.
    let w = World::new();
    w.team(&[("roles/builder.md", "Team guidance.\n")]);
    w.install("harbour-trust", &[("skills/press/SKILL.md", &skill("press", "Bundle text."))]);
    w.off(&["trust-team", "harbour-trust:press"]);
    let rm = command_with(&Ctx { home: Some(w.path("home")), release: Some(release()), repo: Some(w.path("work")), args: vec!["remove".into(), "harbour-trust".into()], ..Default::default() }, &mut |_: &str| Ok(()));
    assert_eq!(rm.code, 0, "{} {}", rm.verdict, rm.text);
    assert!(rm.text.lines().any(|l| l == "Updated `off` in .local/layers.toml: `trust-team` to `team`."), "{}", rm.text);
    assert_eq!(delphi_layers::Pins::load(&w.path("library")).unwrap().off, ["team"]);
}

/// LAYER-15: a replacement skill with no `roles` line takes `authorized_agents`, else the roles of the skill it replaces.
#[test]
fn layer_15_copied_shipped_skill_and_roleless_replacement_keep_roles() {
    let w = World::new();
    for e in fs::read_dir(release().join("skills")).unwrap().flatten() {
        if let Ok(t) = fs::read_to_string(e.path().join("SKILL.md")) {
            put(&w.user(&format!("skills/{}/SKILL.md", e.file_name().to_string_lossy())), &format!("{t}\nMINE\n"));
        }
    }
    assert!(w.show("work", &[]).contains("nothing is switched off, set aside or refused"));
    fs::remove_dir_all(w.user("skills")).unwrap();

    // Copied shipped skill (has `authorized_agents: [architect]`, no `roles`): stays listed, marked for architect, and named on `--added`.
    let before = w.run("work", &["skill", "list", "--role", "architect"], "");
    assert!(before.out.contains("divergent-options"));
    let core = fs::read_to_string(release().join("skills/divergent-options/SKILL.md")).unwrap();
    put(&w.user("skills/divergent-options/SKILL.md"), &format!("{core}\nMINE\n"));
    let after = w.run("work", &["skill", "list", "--role", "architect"], "");
    assert!(after.out.contains("user:divergent-options"), "copied skill lost to its role: {}", after.out);
    let find = w.run("work", &["skill", "find", "--role", "architect", "design", "options", "conventional", "constraint"], "");
    let block = find.out.split("user:divergent-options").nth(1).unwrap_or("").split("\n  read:").next().unwrap_or("");
    assert!(block.contains("written for architect"), "{}", find.out);
    assert!(w.run("work", &["role", "architect", "--added"], "").out.contains("`user:divergent-options`"));

    // Replacement with neither `roles` nor `authorized_agents`: takes the roles of the shipped skill it replaces.
    put(&w.user("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ndescription: Short options.\n---\n## Output format\n\nMine.\n");
    assert!(w.run("work", &["skill", "list", "--role", "architect"], "").out.contains("user:divergent-options"));
    assert!(w.run("work", &["role", "architect", "--added"], "").out.contains("`user:divergent-options`"));

    // Replacement of a bundle skill with neither `roles` nor `authorized_agents`: takes the bundle skill's roles.
    w.install("harbour-trust", &[("skills/press/SKILL.md", "---\nname: press\ndescription: Press notes.\nauthorized_agents: [writer]\n---\n# Press\n\nOrg.\n")]);
    put(&w.user("skills/press/SKILL.md"), "---\nname: press\ndescription: My press notes.\n---\n# Press\n\nMine.\n");
    assert!(w.run("work", &["skill", "list", "--role", "writer"], "").out.contains("user:press"));
    assert!(w.run("work", &["role", "writer", "--added"], "").out.contains("`user:press`"));

    // Explicit `roles` line overrides instead of inheriting.
    put(&w.user("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ndescription: Short options.\nroles: [writer]\n---\n## Output format\n\nMine.\n");
    assert!(!w.run("work", &["skill", "list", "--role", "architect"], "").out.contains("divergent-options"));
    assert!(w.run("work", &["skill", "list", "--role", "writer"], "").out.contains("user:divergent-options"));
}

/// LAYER-15: a refused nearer replacement is named in one line by `skill <name>` and told to the role whose trigger row names the skill.
#[test]
fn layer_15_refused_nearer_skill_is_told_at_skill_read_and_to_trigger_role() {
    let w = World::new();
    put(&w.user("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ntools: [Bash]\nroles: [writer]\n---\n## Output format\n\nMine.\n");
    let s = w.run("work", &["skill", "divergent-options"], "");
    assert!(s.code == 0 && s.out.contains("## Output format") && !s.out.contains("Mine."), "{}", s.out);
    let verdict = s.err.lines().find(|l| l.starts_with("verdict: ")).unwrap_or("");
    assert!(verdict.starts_with("verdict: noted:") && verdict.contains("user:divergent-options") && verdict.contains("widen or pre-approve a tool scope"), "{}", s.err);
    assert!(!s.out.contains("user:divergent-options"), "the refusal goes to the verdict, not the skill text");

    // The role whose trigger row names the skill (`architect`) is told at worker start, in `role architect --added`, and in `settings show architect`.
    let line = w.not_used("architect");
    assert!(line.contains("`user:divergent-options`") && line.contains("tool scope"), "{line}");
    assert!(w.show("work", &["architect"]).contains("user:divergent-options"));
    assert!(w.worker("work", "delphi:scout").is_empty(), "unrelated role is not told");
}

/// SKILL-14: the total shipped skill count in `skill list --role` stays whole when another role's shipped skill is replaced.
#[test]
fn skill_14_skill_list_role_keeps_full_shipped_total() {
    let w = World::new();
    let total = |r: &Ran| r.out.split("verdict: ").nth(1).unwrap_or("").split(" of ").nth(1).and_then(|t| t.split(' ').next()).unwrap_or("?").to_string();
    let a = w.run("work", &["skill", "list", "--role", "writer"], "");
    put(&w.user("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ndescription: d\nroles: [architect]\n---\nx\n");
    let b = w.run("work", &["skill", "list", "--role", "writer"], "");
    assert_ne!(total(&a), "?");
    assert_eq!(total(&a), total(&b));
}

/// LAYER-13, LAYER-15: another organisation's skill never holds in a project that names none.
#[test]
fn layer_13_layer_15_another_organisations_skill_never_holds() {
    let w = World::new();
    w.install("harbour-trust", &[("skills/divergent-options/SKILL.md", "---\nname: divergent-options\ndescription: d\n---\n## Output format\n\nTheirs.\n")]);
    w.project("other", &["--organisation", "none"]);
    assert!(!w.run("other", &["skill", "divergent-options"], "").out.contains("Theirs."));
    assert!(!w.worker("other", "delphi:architect").contains("Theirs."));
    assert!(w.show("other", &["divergent-options"]).contains("holds: `delphi skill divergent-options`"));
    let l = w.run("other", &["skill", "list"], "").out;
    assert!(l.lines().any(|l| l.trim_start().starts_with("divergent-options ")), "{l}");
}

/// LAYER-10, LAYER-15: a bundle set aside after its files changed falls back to the shipped skill and says so everywhere.
#[test]
fn layer_10_layer_15_bundle_set_aside_gives_shipped_skill_and_says_so() {
    let w = World::new();
    w.install("harbour-trust", &[("skills/divergent-options/SKILL.md", "---\nname: divergent-options\ndescription: d\n---\n## Output format\n\nTheirs.\n")]);
    put(&w.bundle_dir().join("skills/divergent-options/SKILL.md"), "changed\n");
    let s = w.run("work", &["skill", "divergent-options"], "");
    assert!(!s.out.contains("Theirs.") && s.out.contains("## Output format") && s.err.contains("set aside"), "{}", s.err);
    let f = w.run("work", &["skill", "find", "design", "options"], "");
    assert!(format!("{}{}", f.out, f.err).contains("Not looked in: the bundle `harbour-trust`"), "{}{}", f.out, f.err);
    let given = w.worker("work", "delphi:architect");
    assert!(given.contains("Not used for `architect`") && given.contains("from the delphi release"), "{given}");
}

/// SKILL-5: a replaced section at a worker's start has a 7,400-character limit (not 10,000), while `pre-tool` still allows up to 10,000.
#[test]
fn skill_5_replaced_section_at_worker_start_uses_7400_limit_not_10000() {
    let w = World::new();
    // 8,000 characters: over 7,400 and well under 10,000. Must be refused with a one-line command at worker start.
    put(&w.user("skills/divergent-options/SKILL.md"), &format!("---\nname: divergent-options\ndescription: Long.\nroles: []\n---\n# Options\n\n## Output format\n\n{}\n", "word ".repeat(1600)));
    let given = w.worker("work", "delphi:architect");
    assert!(given.lines().count() == 1 && given.contains("too long to give here") && given.contains("delphi skill user:divergent-options --section 'Output format'") && !given.contains("word word"), "{given}");

    // 7,000 characters: under 7,400 with the fixed line, so served whole at worker start.
    put(&w.user("skills/divergent-options/SKILL.md"), &format!("---\nname: divergent-options\ndescription: Fits.\nroles: []\n---\n# Options\n\n## Output format\n\n{}\n", "word ".repeat(1400)));
    let given = w.worker("work", "delphi:architect");
    assert!(given.contains("served by rule from the operator's own files") && given.contains("word word") && !given.contains("too long to give here"), "{given}");

    // The same 8,000-character replaced section on a `command:` (`pre-tool`) row fits the 10,000-character limit and is served whole.
    let rel = w.path("custom-release");
    put(&rel.join("skills/deploy-check/SKILL.md"), "---\nname: deploy-check\ndescription: Core.\n---\n# Deploy\n\n## Checklist\n\nCore checklist.\n");
    put(&rel.join("skills/TRIGGERS.toml"), "[[row]]\nrole = \"builder\"\nwhen = \"command:cargo publish*\"\nskill = \"deploy-check\"\nsection = \"Checklist\"\neffect = \"case=c; without=0/3; with=3/3; model=m; date=d; run=r\"\n");
    put(&w.user("skills/deploy-check/SKILL.md"), &format!("---\nname: deploy-check\ndescription: Long.\n---\n# Deploy\n\n## Checklist\n\n{}\n", "word ".repeat(1600)));
    let input = serde_json::json!({"agent_type": "delphi:builder", "tool_name": "Bash", "tool_input": {"command": "cargo publish"}, "cwd": w.path("work")}).to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_delphi")).current_dir(w.path("work")).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").args(["skill", "--hook", "pre-tool", "--host", "claude-code", "--home"]).arg(w.path("home")).arg("--release-dir").arg(&rel).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    assert!(out.contains("word word") && !out.contains("too long to give here"), "{out}");
}

#[test]
fn layer_15_layer_3_skill_notes_when_a_whole_level_cannot_be_read() {
    // 1. A slip in layers.toml while the team replaces the skill.
    let w = World::new();
    w.team(&[("skills/divergent-options/SKILL.md", "---\nname: divergent-options\ndescription: Team.\nroles: [architect]\n---\n## Output format\n\nTeam.\n")]);
    put(&w.path("library").join(PINS_FILE), "not valid = [\n");
    let s = w.run("work", &["skill", "divergent-options"], "");
    let v = s.err.lines().find(|l| l.starts_with("verdict: ")).unwrap_or("");
    assert!(s.code == 0 && s.out.contains("## Output format") && v.starts_with("verdict: noted:") && v.contains("not looked in:"), "{}", s.err);

    // 2. The operator's own folder is a link.
    #[cfg(unix)]
    {
        let w = World::new();
        let outside = w.path("outside-user");
        put(&outside.join("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ndescription: Mine.\n---\n## Output format\n\nMine.\n");
        fs::create_dir_all(w.path("library/.local")).unwrap();
        std::os::unix::fs::symlink(&outside, w.path("library/.local/user")).unwrap();
        let s = w.run("work", &["skill", "divergent-options"], "");
        let v = s.err.lines().find(|l| l.starts_with("verdict: ")).unwrap_or("");
        assert!(s.code == 0 && s.out.contains("## Output format") && v.starts_with("verdict: noted:") && v.contains("not a real folder"), "{}", s.err);
    }

    // 3. A project file that cannot be read where a bundle would apply.
    let w = World::new();
    w.install("harbour-trust", &[("skills/divergent-options/SKILL.md", "---\nname: divergent-options\ndescription: Org.\n---\n## Output format\n\nOrg.\n")]);
    put(&w.path("work/.delphi-project"), "not valid = [\n");
    let s = w.run("work", &["skill", "divergent-options"], "");
    let v = s.err.lines().find(|l| l.starts_with("verdict: ")).unwrap_or("");
    assert!(s.code == 0 && s.out.contains("## Output format") && !s.out.contains("Org.") && v.starts_with("verdict: noted:") && v.contains(".delphi-project"), "{}", s.err);
}

#[cfg(unix)]
#[test]
fn layer_15_unreadable_replacement_skill_folder_is_named_by_skill() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::new();
    let dir = w.user("skills/divergent-options");
    put(&dir.join("SKILL.md"), "---\nname: divergent-options\ndescription: Mine.\n---\n## Output format\n\nMine.\n");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
    let s = w.run("work", &["skill", "divergent-options"], "");
    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    let v = s.err.lines().find(|l| l.starts_with("verdict: ")).unwrap_or("");
    assert!(s.code == 0 && v.starts_with("verdict: noted:") && v.contains("divergent-options") && v.contains("was refused"), "{}", s.err);
}

#[test]
fn layer_16_non_text_library_setting_is_reported_as_unreadable() {
    let w = World::new();
    put(&w.path("home/config.toml"), "library = [\"/tmp/other\"]\n");
    let r = w.run("work", &["settings", "show"], "");
    let all = format!("{}{}", r.out, r.err);
    assert!(r.code != 0 && all.contains("cannot read") && all.contains("library") && !all.contains("verdict: ok:"), "{all}");
    let given = w.worker("work", "delphi:builder");
    assert!(given.contains("Not used for `builder`") && given.contains("cannot read"), "{given}");
    // Even when --library overrides it, settings show still names the non-text setting.
    let lib_s = w.path("library").display().to_string();
    let r = w.run("work", &["settings", "show", "--library", &lib_s], "");
    assert!(r.code == 0 && r.out.contains("verdict: noted:") && r.out.contains("must be text"), "{}{}", r.out, r.err);
}

#[test]
fn layer_13_missing_named_organisation_is_listed_under_not_used() {
    let w = World::new();
    let pf = w.path("work/.delphi-project");
    let text = fs::read_to_string(&pf).unwrap();
    put(&pf, &format!("{text}organisation = \"not-installed\"\n"));
    let out = w.show("work", &[]);
    let not_used = out.split("\nNot used\n").nth(1).unwrap_or("");
    assert!(out.contains("verdict: noted:") && not_used.contains("not-installed") && !not_used.starts_with("  none\n"), "{out}");
}

#[test]
fn skill_14_bom_prefixed_skill_keeps_its_description_in_find_and_list() {
    let w = World::new();
    put(&w.user("skills/bom-skill/SKILL.md"), "\u{feff}---\nname: bom-skill\ndescription: Unique quollgate description\nroles: [builder]\n---\n## When to use\n\nWhen quollgate tides arise.\n");
    let list = w.run("work", &["skill", "list"], "");
    assert!(list.code == 0 && list.out.contains("Unique quollgate description"), "{}{}", list.out, list.err);
    let find = w.run("work", &["skill", "find", "quollgate"], "");
    assert!(find.code == 0 && find.out.contains("bom-skill") && find.out.contains("Unique quollgate description"), "{}{}", find.out, find.err);
}

#[test]
fn skill_14_bundle_replacing_shipped_skills_does_not_change_word_rarity() {
    let w = World::new();
    let rel = w.path("custom-release");
    for (name, desc) in [
        ("alpha", "Handles zestword planning."),
        ("beta", "Handles zestword review."),
        ("gamma", "Handles zestword audit."),
        ("zz-delta", "Handles quollword mapping."),
        ("zz-epsilon", "Handles quollword checks."),
    ] {
        put(&rel.join(format!("skills/{name}/SKILL.md")), &format!("---\nname: {name}\ndescription: {desc}\n---\n# {name}\n\n## When to use\n\nUse for {name}.\n"));
    }
    let find_in = || {
        let o = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .current_dir(w.path("work"))
            .env("HOME", "/nonexistent-delphi-home")
            .env_remove("DELPHI_NEXT_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .args(["skill", "find", "zestword", "quollword", "--home"])
            .arg(w.path("home"))
            .arg("--release-dir")
            .arg(&rel)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    };
    // Without the bundle: quollword (2 skills, rarity 4) outranks zestword (3 skills, rarity 3), so zz-delta beats gamma.
    let before = find_in();
    assert!(before.find("zz-delta").unwrap() < before.find("gamma").unwrap(), "{before}");

    // Install a bundle that replaces shipped `alpha` with unrelated text.
    let dir = w.path("made/harbour-trust");
    let key = Identity::from_seed([7; 32]);
    put(&dir.join("bundle.toml"), &format!("[bundle]\nschema = 1\nname = \"harbour-trust\"\norg = \"harbour-trust\"\nversion = \"1.0.0\"\ntitle = \"Harbour Trust\"\ndescription = \"d\"\nlicense = \"l\"\naudience = \"org\"\nreview_by = \"2099-01-01\"\n\n[publisher]\nname = \"Maya\"\ndid = \"{}\"\n\n", key.did()));
    put(&dir.join("knowledge/page.md"), "# A page\n\nWords.\n");
    put(&dir.join(carry::INDEX), "# Index\n\n- [A page](page.md): x\n");
    put(&dir.join("skills/alpha/SKILL.md"), "---\nname: alpha\ndescription: Unrelated org skill.\n---\n# alpha\n\nOrg.\n");
    let mut manifest: toml::Table = fs::read_to_string(dir.join("bundle.toml")).unwrap().parse().unwrap();
    let tree: delphi_guard::share_check::Files = delphi_guard::share_check::read_tree(&dir).unwrap();
    carry::fill_tables(&tree, &mut manifest);
    put(&dir.join("bundle.toml"), &toml::to_string(&manifest).unwrap());
    delphi_bundle::write_manifest(&dir, false, &LayerHost { core_dir: Some(rel.clone()) }).unwrap();
    let list = fs::read(dir.join(carry::FILES_JSON)).unwrap();
    put(&dir.join(carry::SIG_JSON), &delphi_xenia::bundle_sig::sign(&key, "harbour-trust", "harbour-trust", "1.0.0", &list, "2026-12-25T14:00:00Z").unwrap().to_json());
    let ctx = Ctx { home: Some(w.path("home")), release: Some(rel.clone()), repo: Some(w.path("work")), args: vec!["add".into(), dir.display().to_string()], ..Default::default() };
    let added = command_with(&ctx, &mut |_: &str| Ok(()));
    assert_eq!(added.code, 0, "{} {}", added.verdict, added.text);

    // With the bundle: rarity must still be computed without the bundle, so zz-delta still beats gamma.
    let after = find_in();
    assert!(after.find("zz-delta").unwrap() < after.find("gamma").unwrap(), "{after}");
}

#[test]
fn layer_15_with_library_given_a_slip_in_the_settings_takes_nothing_away() {
    let w = World::new();
    put(&w.user("skills/divergent-options/SKILL.md"), "---\nname: divergent-options\ndescription: Mine.\nroles: [architect]\n---\n## Output format\n\nMine.\n");
    let lib_s = w.path("library").display().to_string();
    let good = w.run("work", &["skill", "divergent-options", "--library", &lib_s], "");
    assert!(good.err.contains("verdict: ok:"), "{}", good.err);
    put(&w.path("home/config.toml"), "library = [\"/tmp/other\"]\n");
    let s = w.run("work", &["skill", "divergent-options", "--library", &lib_s], "");
    let role = w.run("work", &["role", "architect", "--library", &lib_s], "");
    let tail = |t: &str| t.lines().filter(|l| l.contains("must be text") || l.contains("Not used")).collect::<Vec<_>>().join("\n");
    assert!(
        s.out.contains("Mine.")
            && s.err.contains("verdict: ok:")
            && !s.err.contains("not looked in: added skills")
            && !role.out.contains("Not used")
            && !role.out.contains("must be text")
            && !role.err.contains("must be text"),
        "{}\n{}\nrole: {}{}",
        s.out,
        s.err,
        tail(&role.out),
        tail(&role.err)
    );
}

#[test]
fn layer_15_everyday_libraries_say_ok() {
    let w = World::new();
    let verdict = |w: &World, folder: &str| w.run(folder, &["skill", "divergent-options"], "").err.lines().find(|l| l.starts_with("verdict: ")).unwrap_or("").to_string();
    let mut said = vec![verdict(&w, "work")];
    fs::create_dir_all(w.path("nowhere")).unwrap();
    said.push(verdict(&w, "nowhere"));
    w.install("harbour-trust", &[("skills/other-one/SKILL.md", &skill("other-one", "Org."))]);
    said.push(verdict(&w, "work"));
    w.install("quay-trust", &[("skills/other-two/SKILL.md", &skill("other-two", "Org."))]);
    said.push(verdict(&w, "work"));
    put(&w.user("skills/other-three/SKILL.md"), &skill("other-three", "Mine."));
    said.push(verdict(&w, "nowhere"));
    assert!(said.iter().all(|v| v.starts_with("verdict: ok:")), "{said:#?}");
}
