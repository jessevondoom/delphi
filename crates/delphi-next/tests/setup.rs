//! Contract tests for `setup`, `setup --check`, `setup --undo` and `update` (HOST-7, HOST-12, HOST-18, HOST-19, HOST-20). Every host is a script in a temporary home
//! that keeps a list as the real ones do (plan/SETUP.md, section 7). Nothing here starts a program without that home.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::FromRawFd;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;

const OWN: &str = env!("CARGO_PKG_VERSION");

/// A fake host. Its state is under `$HOME/fake/<name>/`: `mode`, `log`, `market` (the folder added), `plugin` (what it lists).
const FAKE: &str = r#"#!/bin/sh
me=$(basename "$0"); d="$HOME/fake/$me"; mkdir -p "$d"
echo "$*" >> "$d/log"
[ -z "$(ls -A .)" ] || echo "not an empty folder: $PWD" >> "$HOME/fake/complaints"
mode=$(cat "$d/mode" 2>/dev/null)
case "$*" in
  --version) case $me in claude) echo "2.1.358 (Claude Code)";; copilot) echo "GitHub Copilot CLI 1.0.129.";; agy) echo 1.6.4;; esac; exit 0;;
  "plugin list"*)
    if [ $me = agy ]; then echo "Plugins:"; [ ! -f "$d/plugin" ] || echo "- delphi (enabled, $(cat "$d/plugin"))"; exit 0; fi
    printf '[';
    if [ -f "$d/plugin" ]; then
      f=$(cat "$d/plugin")
      if [ $me = claude ]; then printf '{"id":"delphi@delphi","enabled":true'; [ ! -d "$f" ] || printf ',"readFromFolder":"%s"' "$f"; printf '},'
      elif [ -d "$f" ]; then printf '{"name":"delphi","marketplace":"delphi","enabled":true,"rootPath":"%s"},' "$f"; fi
    fi
    printf '{"id":"own@builtin","name":"own","marketplace":"builtin","enabled":true}]\nA newer version is out [see the site]\n'; exit 0;;
esac
[ "$mode" != hang ] || exec sleep 30
[ "$mode" != slow ] || { touch "$HOME/waiting"; until [ -f "$HOME/go" ]; do sleep 0.1; done; }
[ "$mode" != fail ] || { echo "working"; echo "Error: no disk space left" >&2; exit 3; }
[ "$mode" != lie ] || { echo "Successfully installed"; exit 0; }
sub=claude-code; [ $me = claude ] || sub=copilot
case "$*" in
  "plugin marketplace add "*) [ $me != copilot ] || [ ! -f "$d/market" ] || { echo "Marketplace \"delphi\" already registered" >&2; exit 1; }
    [ -f "$4/.claude-plugin/marketplace.json" ] || { echo "no marketplace there" >&2; exit 1; }
    printf %s "$4" > "$d/market";;
  "plugin install delphi@delphi") printf %s "$(cat "$d/market")/plugins/$sub" > "$d/plugin";;
  "plugin install /"*) sed -n 's/.*"version": "\(.*\)".*/\1/p' "$3/plugin.json" > "$d/plugin";;
  "plugin update delphi@delphi") [ $me = claude ] || exit 2;;
  "plugin uninstall delphi"*) [ -f "$d/plugin" ] || { echo "not installed" >&2; exit 1; }; rm "$d/plugin";;
  "plugin marketplace remove delphi") [ -f "$d/market" ] || { echo "no such marketplace" >&2; exit 1; }; rm "$d/market";;
  *) echo "unknown: $*" >> "$HOME/fake/complaints"; exit 2;;
esac
"#;

fn put(path: impl AsRef<Path>, text: &str) {
    fs::create_dir_all(path.as_ref().parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn script(path: impl AsRef<Path>, text: &str) {
    put(&path, text);
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

struct World {
    _t: tempfile::TempDir,
    home: PathBuf,
    release: PathBuf,
}

/// The real program with one role, listed as a release. `mark` makes another release of the same version.
fn release_at(dir: &Path, mark: &str) {
    put(dir.join("roles/builder/AGENT.md"), "---\nid: builder\nrole: \"Builds\"\n---\n");
    put(dir.join("skills/x/SKILL.md"), "---\nname: x\n---\n");
    put(dir.join("CHANGES.md"), mark);
    for file in [".claude-plugin/marketplace.json", ".github/plugin/marketplace.json"] {
        put(dir.join(file), "{}");
    }
    for host in ["claude-code", "copilot"] {
        put(dir.join("plugins").join(host).join(".claude-plugin/plugin.json"), "{}");
    }
    put(dir.join("plugins/antigravity/plugin.json"), &format!("{{\n  \"version\": \"{OWN}\"\n}}\n"));
    fs::copy(env!("CARGO_BIN_EXE_delphi"), dir.join("delphi")).unwrap();
    delphi_next::release::write(dir, OWN, "abc123", "2026-01-02").unwrap();
}

impl World {
    /// A temporary home with a shell that finds `~/.local/bin`, an older `~/.delphi`, a release folder and these fake hosts.
    fn new(hosts: &[&str]) -> World {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().canonicalize().unwrap();
        let w = World { home: root.join("home"), release: root.join("Delphi release"), _t: t };
        put(w.home.join(".profile"), "PATH=\"$HOME/.local/bin:$PATH\"\n");
        put(w.home.join(".delphi/memory/note.md"), "an older note\n");
        release_at(&w.release, "one");
        for host in hosts {
            script(w.home.join("hosts").join(host), FAKE);
        }
        w
    }

    fn command(&self, program: &Path, args: &[&str]) -> Command {
        // The one door to the program: no test can reach a real home.
        let temp = std::env::temp_dir().canonicalize().unwrap();
        assert!(self.home.starts_with(&temp) && self.home != temp, "{} is not a temporary home", self.home.display());
        assert!(std::env::var_os("HOME").is_none_or(|real| Path::new(&real) != self.home));
        let mut c = Command::new(program);
        c.args(args).env_clear().env("HOME", &self.home).env("TMPDIR", &temp).env("SHELL", "/bin/sh");
        c.env("PATH", format!("{}:/usr/bin:/bin", self.home.join("hosts").display())).current_dir(&self.home).stdin(Stdio::null());
        c
    }

    fn setup(&self, args: &[&str]) -> Command {
        let mut all = vec!["setup"];
        all.extend(args);
        self.command(&self.release.join("delphi"), &all)
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        said(self.setup(args).output().unwrap())
    }

    fn mode(&self, host: &str, mode: &str) {
        put(self.home.join("fake").join(host).join("mode"), mode);
    }

    fn log(&self, host: &str) -> Vec<String> {
        fs::read_to_string(self.home.join("fake").join(host).join("log")).unwrap_or_default().lines().filter(|l| *l != "--version" && !l.starts_with("plugin list")).map(String::from).collect()
    }

    fn programs(&self) -> PathBuf {
        self.home.join(".local/share/delphi")
    }

    fn versions(&self) -> usize {
        fs::read_dir(self.programs().join("versions")).map_or(0, |d| d.count())
    }

    /// What must hold at every moment: no host is told of a folder that is not there, the older library is as it was, the shell's file
    /// is as it was, and the hosts saw no command they do not know.
    fn sound(&self) {
        for host in ["claude", "copilot"] {
            for file in ["market", "plugin"] {
                if let Ok(folder) = fs::read_to_string(self.home.join("fake").join(host).join(file)) {
                    assert!(Path::new(&folder).is_dir(), "{host} is left with a missing folder: {folder}");
                }
            }
        }
        assert_eq!(files(&self.home.join(".delphi")), [("memory/note.md".to_string(), b"an older note\n".to_vec())]);
        assert_eq!(fs::read_to_string(self.home.join(".profile")).unwrap(), "PATH=\"$HOME/.local/bin:$PATH\"\n");
        assert_eq!(fs::read_to_string(self.home.join("fake/complaints")).unwrap_or_default(), "");
    }

    fn whole(&self) {
        let (text, code) = self.run(&["--check"]);
        assert_eq!(code, 0, "{text}");
        for host in ["Claude Code", "Copilot CLI", "Antigravity"] {
            assert!(text.contains(&format!("ok       {host}: installed")), "{text}");
        }
        self.sound();
    }
}

fn said(out: Output) -> (String, i32) {
    (String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr), out.status.code().unwrap_or(-1))
}

fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut all: Vec<_> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| (e.path().strip_prefix(dir).unwrap().display().to_string(), fs::read(e.path()).unwrap())).collect();
    all.sort();
    all
}

const ALL: [&str; 3] = ["claude", "copilot", "agy"];

#[test]
fn host_12_host_7_setup_shows_the_plan_and_acts_only_on_a_yes_then_installs_through_each_hosts_own_commands() {
    let w = World::new(&ALL);
    let before = files(&w.home.join(".local"));
    let (plan, code) = w.run(&[]);
    assert_eq!(code, 0, "{plan}");
    for part in ["Claude Code 2.1.358, Copilot CLI 1.0.129, Antigravity 1.6.4", "~/Delphi (a new folder", "claude plugin marketplace add ~/.local/share/delphi/current", "copilot plugin install delphi@delphi", "agy plugin install ~/.local/share/delphi/current/plugins/antigravity", "nothing was changed", "--yes"] {
        assert!(plan.contains(part), "{part}: {plan}");
    }
    assert!(before.is_empty() && !w.home.join(".local").exists() && !w.home.join("Delphi").exists() && !w.home.join(".config").exists());
    assert!(ALL.iter().all(|h| w.log(h).is_empty()));

    let (text, code) = w.run(&["--yes"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("Installed in Claude Code, Copilot CLI and Antigravity") && text.contains("Which Delphi roles are on call?") && !text.contains("PROBLEM"), "{text}");
    let current = w.programs().join("current").display().to_string();
    assert_eq!(w.log("claude"), [format!("plugin marketplace add {current}"), "plugin install delphi@delphi".into()]);
    assert_eq!(w.log("copilot"), w.log("claude"));
    assert_eq!(w.log("agy"), [format!("plugin install {current}/plugins/antigravity")]);
    assert_eq!(fs::read_to_string(w.home.join(".config/delphi/config.toml")).unwrap(), format!("library = \"{}\"\n", w.home.join("Delphi").display()));
    assert!(w.home.join("Delphi").is_dir());
    w.whole();

    // The installed command works by itself, and setup can be run from it again, after the first folder is gone.
    fs::remove_dir_all(&w.release).unwrap();
    let command = w.home.join(".local/bin/delphi");
    let (text, code) = said(w.command(&command, &["setup", "--yes"]).output().unwrap());
    assert_eq!((code, w.versions()), (0, 1), "{text}");
    let (text, code) = said(w.command(&command, &["setup", "--check"]).output().unwrap());
    assert_eq!(code, 0, "{text}");
    w.sound();
}

#[test]
fn host_12_setup_run_again_repairs_what_is_damaged_and_keeps_the_version_before() {
    let w = World::new(&ALL);
    assert_eq!(w.run(&["--yes"]).1, 0);
    let dir = w.programs().join("current").canonicalize().unwrap();
    fs::remove_file(dir.join("roles/builder/AGENT.md")).unwrap();
    put(dir.join("CHANGES.md"), "changed");
    put(dir.join("roles/extra.md"), "extra");
    symlink("/etc/hosts", dir.join("hosts")).unwrap();
    fs::remove_file(w.programs().join("current")).unwrap();
    fs::remove_file(w.home.join(".local/bin/delphi")).unwrap();
    let (text, code) = w.run(&["--check"]);
    assert!(code == 1 && text.contains("not installed here"), "{text}");
    let (text, code) = w.run(&["--yes"]);
    assert_eq!((code, w.versions()), (0, 1), "{text}");
    delphi_next::release::verify(&dir).unwrap();
    w.whole();

    release_at(&w.release, "two");
    let (text, code) = w.run(&["--yes"]);
    assert_eq!((code, w.versions()), (0, 2), "{text}");
    assert_eq!(w.programs().join("previous").canonicalize().unwrap(), dir);
    assert_eq!(fs::read_to_string(w.programs().join("current/CHANGES.md")).unwrap(), "two");
    w.whole();
}

#[test]
fn host_12_host_18_one_host_that_fails_hangs_or_lies_does_not_stop_the_others() {
    for (mode, why) in [("fail", "Error: no disk space left"), ("hang", "it did not answer within"), ("lie", "it does not list the Delphi plugin")] {
        let w = World::new(&ALL);
        w.mode("copilot", mode);
        let (text, code) = said(w.setup(&["--yes"]).env("DELPHI_NEXT_TEST_HOST_LIMIT_MS", "3000").output().unwrap());
        assert_eq!(code, 1, "{mode}: {text}");
        assert!(text.contains(why) && text.contains("ok       Claude Code: installed") && text.contains("ok       Antigravity: installed"), "{mode}: {text}");
        assert!(text.contains("installed in Claude Code and Antigravity; not in Copilot CLI") && text.contains("next: delphi setup --host copilot"), "{mode}: {text}");
        w.sound();
        // Then the one command it named.
        w.mode("copilot", "");
        let (text, code) = w.run(&["--host", "copilot", "--yes"]);
        assert_eq!(code, 0, "{mode}: {text}");
        w.whole();
    }
}

#[test]
fn host_12_with_no_host_setup_installs_the_command_and_says_what_is_missing() {
    let w = World::new(&[]);
    let (text, code) = w.run(&["--yes"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("no program has the plugin yet") && w.home.join(".local/bin/delphi").exists(), "{text}");
    let (text, code) = w.run(&["--host", "copilot", "--yes"]);
    assert!(code == 2 && text.contains("there is no command `copilot`"), "{text}");
}

#[test]
fn host_12_a_name_already_taken_is_left_alone() {
    let w = World::new(&ALL);
    // The command.
    let command = w.home.join(".local/bin/delphi");
    put(&command, "someone's own");
    let (text, code) = w.run(&["--yes"]);
    assert!(code == 2 && text.contains("another delphi is already at ~/.local/bin/delphi"), "{text}");
    assert!(fs::read_to_string(&command).unwrap() == "someone's own" && !w.programs().exists() && !w.home.join("Delphi").exists());
    fs::remove_file(&command).unwrap();
    // The plugin's name in one host.
    let other = w.home.join("other/plugins/claude-code");
    fs::create_dir_all(&other).unwrap();
    put(w.home.join("fake/claude/plugin"), other.to_str().unwrap());
    let (text, code) = w.run(&["--yes"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("leave Claude Code alone: it already has another plugin called delphi, from ~/other") && text.contains("ok       Copilot CLI: installed"), "{text}");
    assert!(w.log("claude").is_empty());
    // Undo does not touch it either.
    let (text, code) = w.run(&["--undo", "--yes"]);
    assert_eq!(code, 0, "{text}");
    assert!(w.log("claude").is_empty() && w.home.join("fake/claude/plugin").exists() && !w.home.join("fake/copilot/plugin").exists());
}

#[test]
fn host_12_setup_killed_after_any_step_is_finished_by_running_it_again() {
    let steps = ["staged", "copied", "previous", "current", "command", "library", "settings", "claude-code-recorded", "claude-code-1", "claude-code-2", "copilot-1", "copilot-2", "antigravity-1"];
    let w = World::new(&ALL);
    for step in steps {
        let (text, code) = said(w.setup(&["--yes"]).env("DELPHI_NEXT_TEST_SETUP_DIES_AFTER", step).output().unwrap());
        assert_eq!(code, 99, "{step}: {text}");
        w.sound();
        let (text, code) = w.run(&["--yes"]);
        assert_eq!((code, w.versions()), (0, 1), "{step}: {text}");
        w.whole();
        // The way out can be stopped too.
        let (text, code) = said(w.setup(&["--undo", "--yes"]).env("DELPHI_NEXT_TEST_SETUP_DIES_AFTER", "claude-code-removed").output().unwrap());
        assert_eq!(code, 99, "{step}: {text}");
        w.sound();
        let (text, code) = w.run(&["--undo", "--yes"]);
        assert_eq!(code, 0, "{step}: {text}");
        assert!(!w.programs().exists() && !w.home.join(".local/bin/delphi").exists(), "{step}");
        fs::remove_dir_all(w.home.join("Delphi")).unwrap();
        fs::remove_dir_all(w.home.join(".config")).unwrap();
    }
    // An update stopped before its one rename leaves the version that was there.
    assert_eq!(w.run(&["--yes"]).1, 0);
    release_at(&w.release, "two");
    assert_eq!(said(w.setup(&["--yes"]).env("DELPHI_NEXT_TEST_SETUP_DIES_AFTER", "previous").output().unwrap()).1, 99);
    assert_eq!(fs::read_to_string(w.programs().join("current/CHANGES.md")).unwrap(), "one");
    w.whole();
}

#[test]
fn host_12_undo_removes_only_what_setup_made() {
    let w = World::new(&ALL);
    assert_eq!(w.run(&["--yes"]).1, 0);
    put(w.home.join("Delphi/projects/unfiled/findings/f.md"), "a finding\n");
    let kept = [files(&w.home.join("Delphi")), files(&w.home.join(".config"))];
    let (text, code) = w.run(&["--undo"]);
    assert!(code == 0 && text.contains("nothing was changed") && text.contains("Kept:     your library, ~/Delphi; your settings, ~/.config/delphi/config.toml"), "{text}");
    w.whole();
    // A host that fails keeps its program.
    w.mode("copilot", "fail");
    let (text, code) = w.run(&["--undo", "--yes"]);
    assert!(code == 1 && text.contains("still in Copilot CLI, so the program was kept for it"), "{text}");
    w.sound();
    w.mode("copilot", "");
    put(w.programs().join("mine.txt"), "not setup's");
    let (text, code) = w.run(&["--undo", "--yes"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("left ~/.local/share/delphi/mine.txt") && text.contains("the library and the settings are kept"), "{text}");
    assert!(!w.programs().join("versions").exists() && !w.programs().join("current").exists() && w.programs().join("mine.txt").exists());
    assert!(ALL.iter().all(|h| !w.home.join("fake").join(h).join("plugin").exists() && !w.home.join("fake").join(h).join("market").exists()));
    assert_eq!([files(&w.home.join("Delphi")), files(&w.home.join(".config"))], kept);
    fs::remove_file(w.programs().join("mine.txt")).unwrap();
    fs::remove_dir(w.programs()).unwrap();
    let (text, code) = w.run(&["--undo", "--yes"]);
    assert!(code == 0 && text.contains("nothing to take out"), "{text}");
    w.sound();
}

#[test]
fn host_12_an_existing_library_is_kept_and_a_new_one_can_be_chosen() {
    let w = World::new(&["agy"]);
    let config = w.home.join(".config/delphi/config.toml");
    let mine = w.home.join("My notes");
    fs::create_dir(&mine).unwrap();
    let settings = format!("library = \"{}\"\n[projects.harbour]\nshare = false\n", mine.display());
    put(&config, &settings);
    let (text, code) = w.run(&["--yes"]);
    assert!(code == 0 && text.contains("~/My notes (the one you have"), "{text}");
    assert!(fs::read_to_string(&config).unwrap() == settings && files(&mine).is_empty() && !w.home.join("Delphi").exists());
    let (text, code) = w.run(&["--yes", "--library", "elsewhere"]);
    assert!(code == 2 && text.contains("you already have a library, ~/My notes, and setup keeps it"), "{text}");
    // Settings with no library keep every other line, and the new line stands before the first table.
    put(&config, "[projects.harbour]\nshare = false\n");
    for (bad, why) in [(".delphi/new", "cannot be the library"), (".", "cannot be the library"), (".profile", "is a file"), ("a/../b", "without `..`")] {
        let (text, code) = w.run(&["--yes", "--library", bad]);
        assert!(code == 2 && text.contains(why), "{bad}: {text}");
    }
    let (text, code) = w.run(&["--yes", "--library", "Shelf"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(fs::read_to_string(&config).unwrap(), format!("library = \"{}\"\n[projects.harbour]\nshare = false\n", w.home.join("Shelf").display()));
    // The default of earlier versions is a library in use, though no line names it.
    fs::write(&config, "").unwrap();
    fs::create_dir(config.with_file_name("library")).unwrap();
    let (text, _) = w.run(&[]);
    assert!(text.contains("~/.config/delphi/library (the one you have"), "{text}");
    fs::write(&config, "not toml").unwrap();
    let (text, code) = w.run(&["--yes"]);
    assert!(code == 2 && text.contains("cannot read") && text.contains("Nothing was changed."), "{text}");
    w.sound();
}

#[test]
fn host_12_only_a_whole_release_folder_is_installed() {
    let w = World::new(&["claude"]);
    let source = w.command(Path::new(env!("CARGO_BIN_EXE_delphi")), &["setup", "--yes"]).output().unwrap();
    let (text, code) = said(source);
    assert!(code == 2 && text.contains("built from source") && text.contains("scripts/pack.sh"), "{text}");
    put(w.release.join("CHANGES.md"), "changed");
    let (text, code) = w.run(&["--yes"]);
    assert!(code == 2 && text.contains("changed: CHANGES.md") && text.contains("nothing was changed"), "{text}");
    assert!(!w.home.join(".local").exists() && !w.home.join("Delphi").exists() && !w.home.join("fake").exists());
}

#[test]
fn host_18_check_names_each_failure_with_the_step_that_fixes_it() {
    let w = World::new(&ALL);
    let (text, code) = w.run(&["--yes"]);
    assert_eq!(code, 0, "{text}");
    // A host that says "enabled" but reads the plugin from no folder of ours; one with an old copy; a shell that does not look there.
    fs::write(w.home.join("fake/claude/plugin"), "/nowhere").unwrap();
    fs::write(w.home.join("fake/agy/plugin"), "0.0.1").unwrap();
    fs::remove_file(w.home.join(".profile")).unwrap();
    fs::write(w.programs().join("current/CHANGES.md"), "changed").unwrap();
    let (text, code) = w.run(&["--check"]);
    assert_eq!(code, 1, "{text}");
    for part in [
        "PROBLEM  A new terminal ",
        "To fix it: add this line at the end of your shell's start-up file, then open a new terminal window:  export PATH=\"$HOME/.local/bin:$PATH\"",
        "The program is damaged: changed: CHANGES.md",
        "To fix it: run setup again from the folder Delphi came in",
        "Claude Code: not installed: it lists the plugin but reads it from no folder",
        "To fix it: ~/.local/bin/delphi setup --host claude-code",
        "Antigravity: not installed: it has a copy of version 0.0.1, not",
        "ok       Copilot CLI: installed",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    // Which of the two depends on whether this computer has a `delphi` in one of the system's own folders.
    assert!(text.contains("does not find the command delphi") || text.contains("finds another delphi first"), "{text}");
    assert!(!text.contains("working:") && !text.to_lowercase().contains("is working"), "{text}");
    // A link resolved to the version it leads to now would miss the next one.
    let version = w.programs().join("current").canonicalize().unwrap().join("plugins/claude-code");
    fs::write(w.home.join("fake/claude/plugin"), version.to_str().unwrap()).unwrap();
    assert!(w.run(&["--check"]).0.contains("Claude Code: not installed: it has another plugin called delphi, from ~/.local/share/delphi/versions/"));
    // The command gone, or somebody else's in its place: each has its own step.
    let bin = w.home.join(".local/bin/delphi");
    fs::remove_file(&bin).unwrap();
    let (text, code) = w.run(&["--check"]);
    assert!(code == 1 && text.contains("The command ~/.local/bin/delphi is not there\n") && text.contains("To fix it: run setup again from the folder Delphi came in; it puts the command back"), "{text}");
    script(&bin, "#!/bin/sh\n");
    let (text, code) = w.run(&["--check"]);
    assert!(code == 1 && text.contains("is not the one setup made") && text.contains("To fix it: move or remove ~/.local/bin/delphi, then run setup again"), "{text}");
    fs::remove_file(&bin).unwrap();
    w.run(&["--yes"]);
    assert!(!w.run(&["--check"]).0.contains("The command ~/.local/bin/delphi is not"), "the step fixes it");
    // A host nobody chose is not a failure.
    let w = World::new(&ALL);
    assert_eq!(w.run(&["--yes", "--host", "agy"]).1, 0);
    let (text, code) = w.run(&["--check"]);
    assert!(code == 0 && text.contains("Claude Code: found, but Delphi was not added to it. To add it: delphi setup --host claude-code"), "{text}");
    let json: serde_json::Value = serde_json::from_slice(&w.setup(&["--check", "--json"]).output().unwrap().stdout).unwrap();
    assert!(json["checks"].as_array().unwrap().iter().all(|c| c["ok"] == true) && json["checks"][2]["host"] == "antigravity");
}

/// A pseudo-terminal: our end, and the end to give a command.
fn terminal() -> (File, File) {
    unsafe extern "C" {
        fn posix_openpt(flags: i32) -> i32;
        fn grantpt(fd: i32) -> i32;
        fn unlockpt(fd: i32) -> i32;
        fn ptsname(fd: i32) -> *const std::ffi::c_char;
    }
    static ONE: OnceLock<std::sync::Mutex<()>> = OnceLock::new();
    let _one = ONE.get_or_init(Default::default).lock().unwrap();
    // SAFETY: plain system calls; `ptsname`'s buffer is copied before another call can change it.
    let (ours, name) = unsafe {
        let fd = posix_openpt(2);
        assert!(fd >= 0 && grantpt(fd) == 0 && unlockpt(fd) == 0);
        (File::from_raw_fd(fd), std::ffi::CStr::from_ptr(ptsname(fd)).to_string_lossy().into_owned())
    };
    (ours, File::options().read(true).write(true).open(name).unwrap())
}

/// Run setup at a terminal. Each answer is typed once its question has been shown. What the screen showed, and the exit code.
fn typed(mut c: Command, talk: &[(&str, &str)]) -> (String, i32) {
    let (mut ours, theirs) = terminal();
    let mut child = c.stdin(theirs.try_clone().unwrap()).stdout(theirs.try_clone().unwrap()).stderr(theirs.try_clone().unwrap()).spawn().unwrap();
    drop(c);
    let (mut all, mut from, mut buf) = (String::new(), 0, [0u8; 4096]);
    for (question, answer) in talk.iter().chain([&("next: ", "")]) {
        while !all[from..].contains(question) {
            match ours.read(&mut buf) {
                Ok(n) if n > 0 => all.push_str(&String::from_utf8_lossy(&buf[..n])),
                other => panic!("the terminal ended without {question:?}: {other:?}: {all}"),
            }
        }
        from += all[from..].find(question).unwrap() + question.len();
        if !answer.is_empty() {
            ours.write_all(answer.as_bytes()).unwrap();
        }
    }
    let code = child.wait().unwrap().code().unwrap_or(-1);
    drop(theirs);
    (all.replace('\r', ""), code)
}

#[test]
fn host_12_at_a_terminal_a_person_can_change_the_plan_say_no_or_copy_an_old_library() {
    let w = World::new(&ALL);
    const GO: &str = "n = no]";
    let (text, code) = typed(w.setup(&[]), &[(GO, "what\n"), ("Please type one of these letters", ""), (GO, "n\n")]);
    assert!(code == 0 && text.contains("nothing was changed") && !w.home.join(".local").exists(), "{text}");

    let shelf = format!("{}\n", w.home.join("My Shelf").display().to_string().replace(' ', "\\ "));
    let old = w.home.join("old one");
    put(old.join("memory/a.md"), "---\nid: note-a\ntitle: A\n---\nA note worth keeping.\n");
    let empty = w.home.join("empty");
    fs::create_dir(&empty).unwrap();
    let was = files(&old);
    let talk = [
        (GO, "c\n"),
        ("Folder for the library?", "~/.delphi\n"),
        ("cannot be the library", ""),
        ("Folder for the library?", shelf.as_str()),
        ("Add Delphi to Claude Code?", "y\n"),
        ("Add Delphi to Copilot CLI?", "n\n"),
        ("Add Delphi to Antigravity?", "y\n"),
        ("leave Copilot CLI alone", ""),
        (GO, "yes\n"),
        ("Copy an older Delphi library?", "~/empty\n"),
        ("nothing was copied", ""),
        ("Copy an older Delphi library?", "'~/old one'\n"),
        ("Copy these into ~/My Shelf?", "y\n"),
    ];
    let (text, code) = typed(w.setup(&[]), &talk);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("Copied 1 files. The old library is unchanged.") && text.contains("Installed in Claude Code and Antigravity"), "{text}");
    assert!(w.log("copilot").is_empty() && !w.home.join("Delphi").exists());
    let copied = files(&w.home.join("My Shelf"));
    assert!(copied.iter().any(|(_, b)| String::from_utf8_lossy(b).contains("A note worth keeping.")), "{copied:?}");
    // The same folder again has nothing new; a no copies nothing; Enter skips.
    let (text, _) = typed(w.setup(&[]), &[(GO, "y\n"), ("Copy an older Delphi library?", "~/old one\n")]);
    assert!(text.contains("There is nothing new to copy."), "{text}");
    put(old.join("memory/b.md"), "---\nid: note-b\ntitle: B\n---\nAnother.\n");
    let (text, _) = typed(w.setup(&[]), &[(GO, "y\n"), ("Copy an older Delphi library?", "~/old one\n"), ("Copy these into", "n\n")]);
    assert!(text.contains("Nothing was copied."), "{text}");
    let (text, code) = typed(w.setup(&[]), &[(GO, "y\n"), ("Copy an older Delphi library?", "\n")]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(files(&w.home.join("My Shelf")), copied);
    fs::remove_file(old.join("memory/b.md")).unwrap();
    assert_eq!(files(&old), was);
    let (text, code) = typed(w.setup(&["--undo"]), &[("Take it out?", "n\n")]);
    assert!(code == 0 && text.contains("nothing was changed"), "{text}");
    let (text, code) = typed(w.setup(&["--undo"]), &[("Take it out?", "y\n")]);
    assert!(code == 0 && !w.programs().exists(), "{text}");
    w.sound();
}

#[test]
fn host_12_undo_warns_of_every_window_still_open_with_delphi_and_the_same_yes_removes_it() {
    use std::os::unix::fs::PermissionsExt;
    const LOST: &str = "Delphi's decisions, checks and messages stop working there until it is installed again.\n";
    let w = World::new(&ALL);
    assert_eq!(w.run(&["--yes"]).1, 0);
    let messages = w.home.join("Delphi/.local/messages");
    let projects = "library = \"a1b2c3\"\n".to_string() + &[("tides", false), ("moors", false), ("secret", true)].map(|(id, separate)| format!("\n[projects.{id}-a1b2c3]\nname = \"The {id}\"\nseparate = {separate}\nfolders = []\n")).concat();
    put(w.home.join("Delphi/.local/projects.toml"), &projects);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let record = |id: &str, text: &str| {
        let file = messages.join(format!("{id}-a1b2c3/presence.json"));
        put(&file, text);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(file.parent().unwrap(), fs::Permissions::from_mode(0o700)).unwrap();
    };
    let row = |host: &str, pid: u32, minutes: u64, ended: bool| serde_json::json!({"host": host, "session": format!("s{minutes}"), "pid": pid, "role": null, "last_active_ms": now - minutes * 60_000, "ended_ms": ended.then_some(now), "about": "WHAT-WAS-ASKED"});
    let rows = |rows: &[serde_json::Value]| serde_json::json!(rows).to_string();
    let (own, other) = (std::process::id(), std::os::unix::process::parent_id());

    // (3) Closed, or its process gone: no line at all, and none that says so.
    record("tides", &rows(&[row("copilot", other, 1, true), row("copilot", i32::MAX as u32, 2, false)]));
    let (text, code) = w.run(&["--undo"]);
    assert!(code == 0 && !text.contains("open with Delphi") && !text.contains("stop working") && !text.contains("window"), "{text}");

    // (1) (2) (5) Two projects, seen from a third folder, the last active first; the separate one without its name.
    record("tides", &rows(&[row("claude-code", other, 5, false), row("copilot", other, 1, true)]));
    record("moors", &rows(&[row("claude-code", own, 3, false)]));
    record("secret", &rows(&[row("copilot", other, 4, false)]));
    let want = format!("Still open with Delphi:\n  - Claude Code, project The moors, active 3 min ago (this window)\n  - Copilot CLI, active 4 min ago\n  - Claude Code, project The tides, active 5 min ago\n{LOST}");
    let was = files(&w.home.join("Delphi"));
    let (text, code) = w.run(&["--undo"]);
    assert!(code == 0 && text.contains(&want) && !text.contains("secret") && !text.contains("WHAT-WAS-ASKED"), "{text}");
    let json = String::from_utf8(w.setup(&["--undo", "--json"]).output().unwrap().stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(v["windows"]["open"].as_array().unwrap().len() == 3 && v["windows"]["open"][1]["projects"].is_null() && !json.contains("secret"), "{json}");
    let (text, code) = typed(w.setup(&["--undo"]), &[("stop working there until it is installed again.", ""), ("Take it out?", "n\n")]);
    assert!(code == 0 && text.contains("nothing was changed"), "{text}");
    assert_eq!(files(&w.home.join("Delphi")), was, "reading writes nothing");
    w.whole();

    // One session with a row in two projects is one window, where it was last; a session that ended there is none.
    let of = |session: &str, mut row: serde_json::Value| {
        row["session"] = session.into();
        row
    };
    record("tides", &rows(&[of("moved", row("claude-code", other, 5, false)), of("done", row("copilot", other, 5, false))]));
    record("moors", &rows(&[of("moved", row("claude-code", other, 3, false)), of("done", row("copilot", other, 4, true))]));
    record("secret", "[]");
    let (text, _) = w.run(&["--undo"]);
    assert!(text.contains(&format!("Still open with Delphi:\n  - Claude Code, project The moors, active 3 min ago\n{LOST}")), "{text}");

    // A process that began another session, in another project and with no word of the first one's end, is one window too.
    record("tides", &rows(&[row("claude-code", other, 5, false)]));
    record("moors", &rows(&[row("claude-code", other, 3, false)]));
    let (text, _) = w.run(&["--undo"]);
    assert!(text.contains(&format!("Still open with Delphi:\n  - Claude Code, project The moors, active 3 min ago\n{LOST}")), "{text}");

    // An older row of a session that ended elsewhere does not stand for its process: another session of that process is still named.
    record("tides", &rows(&[of("done", row("claude-code", other, 4, false)), of("live", row("claude-code", other, 5, false))]));
    record("moors", &rows(&[of("done", row("claude-code", other, 3, true))]));
    let (text, _) = w.run(&["--undo"]);
    assert!(text.contains(&format!("Still open with Delphi:\n  - Claude Code, project The tides, active 5 min ago\n{LOST}")), "{text}");

    // An end written down after the last activity in another project is the newer word, though the row it stands in was active earlier.
    record("tides", &rows(&[of("done", row("claude-code", other, 5, true))]));
    record("moors", &rows(&[of("done", row("claude-code", other, 3, false))]));
    let (text, _) = w.run(&["--undo"]);
    assert!(!text.contains("open with Delphi") && !text.contains("stop working"), "{text}");

    // (6) A host that never tells of a session's end: one line for each process, however many sessions it had.
    record("tides", &rows(&[row("antigravity", other, 5, false), row("antigravity", other, 7, false)]));
    record("moors", "[]");
    let (text, _) = w.run(&["--undo"]);
    assert!(text.contains(&format!("Still open with Delphi:\n  - Antigravity, project The tides, active 5 min ago, 2 sessions in the last 7 days; some may be closed\n{LOST}")), "{text}");
    record("tides", &rows(&[row("antigravity", other, 5, false), row("antigravity", other, 7, false), row("antigravity", own, 9, false)]));
    record("moors", &rows(&[row("antigravity", other, 6, false), row("claude-code", other, 8, false)]));
    let agy = "  - Antigravity, projects The tides and The moors, active 5 min ago, 3 sessions in the last 7 days; some may be closed\n";
    let rest = "  - Claude Code, project The moors, active 8 min ago\n  - Antigravity, project The tides, active 9 min ago (this window), 1 session in the last 7 days; it may be closed\n";
    let (text, _) = w.run(&["--undo"]);
    assert!(text.contains(&format!("Still open with Delphi:\n{agy}{rest}{LOST}")), "{text}");
    record("secret", &rows(&[row("antigravity", other, 4, false)]));
    let (text, _) = w.run(&["--undo"]);
    assert!(text.contains("  - Antigravity, active 4 min ago, 4 sessions in the last 7 days; some may be closed\n") && !text.contains("secret"), "{text}");
    record("secret", &rows(&[row("copilot", other, 4, false)]));

    // (4) One record that cannot be read: said, and the others are still named, however many they are.
    record("tides", "[{");
    let mut running: Vec<_> = (0..6).map(|_| std::process::Command::new("/bin/sleep").arg("600").spawn().unwrap()).collect();
    record("moors", &rows(&running.iter().zip(6..).map(|(p, m)| row("copilot", p.id(), m, false)).collect::<Vec<_>>()));
    let (text, code) = typed(w.setup(&["--undo"]), &[("cannot be told for project The tides", ""), ("Take it out?", "y\n")]);
    assert!(code == 0 && !w.programs().exists(), "{text}");
    assert!(text.contains("  - Copilot CLI, active 4 min ago\n") && (6..12).all(|m| text.contains(&format!("  - Copilot CLI, project The moors, active {m} min ago\n"))) && !text.contains(" more\n"), "{text}");
    for p in &mut running {
        p.kill().unwrap();
        p.wait().unwrap();
    }

    // (4) Records that belong to no project that may be named are counted; with no library where it stood, nothing can be told.
    assert_eq!(w.run(&["--yes"]).1, 0);
    let ghosts: Vec<PathBuf> = ["ghost-0a1b2c", "ghost-3d4e5f"].iter().map(|g| w.home.join("Delphi/.local/messages").join(g)).collect();
    for g in &ghosts {
        put(g.join("presence.json"), "[{");
        fs::set_permissions(g, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
        fs::set_permissions(g.join("presence.json"), std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
    }
    let (text, _) = w.run(&["--undo"]);
    assert!(text.contains("cannot be told for project The tides, 2 projects not named here: the record cannot be read."), "{text}");
    ghosts.iter().for_each(|g| fs::remove_dir_all(g).unwrap());
    fs::rename(w.home.join("Delphi"), w.home.join("Moved")).unwrap();
    let (text, code) = w.run(&["--undo"]);
    assert!(code == 0 && text.contains("Whether a window is open cannot be told for any project: the record cannot be read."), "{text}");
    fs::rename(w.home.join("Moved"), w.home.join("Delphi")).unwrap();
    let (text, code) = w.run(&["--undo", "--yes"]);
    assert!(code == 0 && text.contains(LOST) && text.find(LOST) < text.find("removed the plugin") && !w.programs().exists(), "{text}");
}

/// The two promises of the spec draft's MIG-14. An id that is not in `spec/CORE.md` yet cannot stand in a test's name.
#[test]
fn host_12_coming_from_0_7_open_sessions_are_not_blocked_and_an_old_library_is_copied_only_from_a_typed_folder() {
    let w = World::new(&ALL);
    let old = w.home.join(".delphi");
    put(old.join("memory/a.md"), "---\nid: note-a\ntitle: A\n---\nA note from before.\n");
    let was = files(&old);
    let copied = |w: &World| files(&w.home.join("Delphi")).iter().any(|(_, b)| String::from_utf8_lossy(b).contains("A note from before."));
    let (text, code) = w.run(&["--yes"]);
    assert!(code == 0 && !text.contains(".delphi") && !copied(&w), "it went looking: {text}");
    let (text, _) = typed(w.setup(&[]), &[("n = no]", "y\n"), ("Copy an older Delphi library?", "\n")]);
    assert!(!text.contains("~/.delphi") && !text.contains("files to copy") && !copied(&w), "{text}");
    let (text, _) = typed(w.setup(&[]), &[("n = no]", "y\n"), ("Copy an older Delphi library?", "~/.delphi\n"), ("Copy these into ~/Delphi?", "y\n")]);
    assert!(text.contains(" files to copy, 0 already in the library") && copied(&w), "{text}");
    assert_eq!(files(&old), was);

    // What a session of 0.7 goes on calling: success and no words, whatever it sends.
    for event in ["pre-tool", "post-tool", "session-start", "prompt", "stop"] {
        let out = w.command(&w.home.join(".local/bin/delphi"), &["mcp", "--hook", event, "--host", "claude-code"]).stdin(std::process::Stdio::null()).output().unwrap();
        assert_eq!((out.status.code(), out.stdout.len(), out.stderr.len()), (Some(0), 0, 0), "{event}");
    }
}

#[test]
fn host_12_host_21_ctrl_c_while_a_host_hangs_leaves_a_run_that_can_be_finished() {
    let w = World::new(&ALL);
    w.mode("copilot", "hang");
    let child = w.setup(&["--yes"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let log = w.home.join("fake/copilot/log");
    let begun = std::time::Instant::now();
    while !fs::read_to_string(&log).unwrap_or_default().contains("marketplace add") {
        assert!(begun.elapsed().as_secs() < 60);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(Command::new("kill").args(["-INT", &child.id().to_string()]).status().unwrap().success());
    let (text, code) = said(child.wait_with_output().unwrap());
    assert!(code == 130 && text.contains("stopped after") && text.contains("again to finish"), "{text}");
    assert!(w.log("agy").is_empty());
    w.sound();
    w.mode("copilot", "");
    assert_eq!(w.run(&["--yes"]).1, 0);
    w.whole();
}

/// A release of another version. Its program says that version and leaves the rest to the real one; `trouble` is shell run first.
fn other_release(dir: &Path, version: &str, build: &str, trouble: &str) {
    release_at(dir, &format!("# What changed\n\n## {version}\n\n- New in {version}.\n\n## {OWN}\n\n- Old news.\n"));
    let real = env!("CARGO_BIN_EXE_delphi");
    script(
        dir.join("delphi"),
        &format!("#!/bin/sh\n{trouble}\nd=$(cd \"$(dirname \"$0\")\" && pwd -P)\n[ \"$1\" != --version ] || {{ echo 'delphi {version}, build {build}, 2026-02-03'; exit; }}\n[ \"$1\" != mcp ] || exec '{real}' mcp\nexec '{real}' --release-dir \"$d\" \"$@\"\n"),
    );
    put(dir.join("plugins/antigravity/plugin.json"), &format!("{{\n  \"version\": \"{version}\"\n}}\n"));
    delphi_next::release::write(dir, version, build, "2026-02-03").unwrap();
}

impl World {
    fn installed() -> World {
        let w = World::new(&ALL);
        let (text, code) = w.run(&["--yes"]);
        assert_eq!(code, 0, "{text}");
        put(w.home.join("Delphi/projects/unfiled/findings/f.md"), "a finding\n");
        w
    }

    fn releases(&self, name: &str) -> PathBuf {
        self.home.join("releases").join(name)
    }

    fn update_command(&self, args: &[&str]) -> Command {
        let mut all = vec!["update"];
        all.extend(args);
        self.command(Path::new(env!("CARGO_BIN_EXE_delphi")), &all)
    }

    fn update(&self, args: &[&str]) -> (String, i32) {
        said(self.update_command(args).output().unwrap())
    }

    /// The version in use, by its list, after a check that the version folder is whole and its program starts.
    fn version(&self) -> String {
        let current = self.programs().join("current");
        let m = delphi_next::release::verify(&current).unwrap();
        let (text, code) = said(self.command(&self.home.join(".local/bin/delphi"), &["--version"]).output().unwrap());
        assert!(code == 0 && text.contains(&m.version) && text.contains(&m.build), "{text}");
        format!("{} {}", m.version, m.build)
    }

    fn kept(&self) -> [Vec<(String, Vec<u8>)>; 2] {
        [files(&self.home.join("Delphi")), files(&self.home.join(".config"))]
    }
}

#[test]
fn host_19_an_update_shows_what_changes_asks_once_and_goes_back_and_forward() {
    let w = World::installed();
    let kept = w.kept();
    let two = w.releases("two");
    other_release(&two, "0.9.0", "two222", "");
    let folder = two.to_str().unwrap();
    let (plan, code) = w.update(&[folder]);
    assert_eq!(code, 0, "{plan}");
    let installed = format!("Installed:  {OWN}, build abc123, 2026-01-02");
    for part in [installed.as_str(), "New:        0.9.0, build two222, 2026-02-03", "not signed: you are trusting where it came from", "- New in 0.9.0.", "claude plugin update delphi@delphi", "leave Copilot CLI as it is", "agy plugin install ~/.local/share", "nothing was changed"] {
        assert!(plan.contains(part), "{part}: {plan}");
    }
    assert!(!plan.contains("Old news"), "{plan}");
    assert_eq!((w.version(), w.versions()), (format!("{OWN} abc123"), 1));

    let (text, code) = w.update(&[folder, "--yes"]);
    assert_eq!(code, 0, "{text}");
    for part in ["Delphi is updated from 0.8.0 to 0.9.0", "Open sessions go on with the version they started with", "/reload-plugins", "agy server restart"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert_eq!(w.version(), "0.9.0 two222");
    assert_eq!(w.log("claude").last().unwrap(), "plugin update delphi@delphi");
    assert_eq!((w.log("copilot").len(), w.log("agy").len()), (2, 2));
    assert_eq!(fs::read_to_string(w.home.join("fake/agy/plugin")).unwrap().trim(), "0.9.0");
    w.whole();

    // Back, and forward again.
    for want in [format!("{OWN} abc123"), "0.9.0 two222".to_string()] {
        let (text, code) = w.update(&["--back", "--yes"]);
        assert_eq!((code, w.version()), (0, want), "{text}");
        assert!(text.contains("Delphi is back from"), "{text}");
        w.whole();
    }
    // The place is remembered; there is nothing newer in it until there is.
    let (text, code) = w.update(&["--yes"]);
    assert!(code == 0 && text.contains("nothing newer in ~/releases/two; you have 0.9.0"), "{text}");
    other_release(&two, "0.10.0", "three3", "");
    let (text, code) = w.update(&["--yes"]);
    assert_eq!((code, w.version().as_str(), w.versions()), (0, "0.10.0 three3", 2), "{text}");
    assert!(text.contains(&format!("removed what is older than the version before: {OWN}")), "{text}");
    w.whole();
    assert_eq!(w.kept(), kept);
}

#[test]
fn host_19_another_build_is_an_update_the_same_one_a_repair_and_an_older_one_is_refused() {
    let w = World::installed();
    let again = w.releases("again");
    release_at(&again, "another build");
    let (text, code) = w.update(&[again.to_str().unwrap(), "--yes"]);
    assert_eq!((code, w.versions()), (0, 2), "{text}");
    fs::write(w.programs().join("current/CHANGES.md"), "changed").unwrap();
    let (text, code) = w.update(&[again.to_str().unwrap(), "--yes"]);
    assert!(code == 0 && text.contains("repair them if needed") && w.versions() == 2, "{text}");
    assert_eq!(fs::read_to_string(w.programs().join("current/CHANGES.md")).unwrap(), "another build");
    // A folder that holds release folders: the newest of them.
    let two = w.releases("two");
    other_release(&two, "0.9.0", "two222", "");
    let (text, code) = w.update(&["~/releases", "--yes"]);
    assert_eq!((code, w.version().as_str()), (0, "0.9.0 two222"), "{text}");
    // Older, by either command: refused, with the way back named.
    let old = w.releases("old");
    other_release(&old, "0.0.9", "old999", "");
    for (text, code) in [w.update(&[old.to_str().unwrap(), "--yes"]), w.run(&["--yes"])] {
        assert!(code == 2 && text.contains("older than 0.9.0, which is installed") && text.contains("delphi update --back"), "{text}");
    }
    assert_eq!(w.version(), "0.9.0 two222");
    let (text, _) = w.update(&["--yes"]);
    assert!(text.contains("nothing newer in ~/releases; you have 0.9.0"), "{text}");
    w.sound();
}

#[test]
fn host_19_with_nowhere_to_look_or_nothing_there_update_says_so() {
    let w = World::new(&["claude"]);
    let (text, code) = w.update(&["--yes"]);
    assert!(code == 2 && text.contains("not installed here"), "{text}");
    let w = World::installed();
    let (text, code) = w.update(&["--back", "--yes"]);
    assert!(code == 2 && text.contains("no earlier version is kept here"), "{text}");
    fs::remove_dir_all(&w.release).unwrap();
    let (text, code) = w.update(&["--yes"]);
    assert!(code == 2 && text.contains("cannot read") && text.contains("you have 0.8.0"), "{text}");
    fs::create_dir(w.home.join("bare")).unwrap();
    let (text, code) = w.update(&["~/bare", "--yes"]);
    assert!(code == 2 && text.contains("~/bare is not a release folder and holds none"), "{text}");
    fs::remove_file(w.programs().join("came-from")).unwrap();
    let (text, code) = w.update(&["--yes"]);
    assert!(code == 2 && text.contains("nowhere to look"), "{text}");
}

#[test]
fn host_20_host_19_a_damaged_folder_or_a_program_that_does_not_start_changes_nothing() {
    let w = World::installed();
    let kept = w.kept();
    let was = w.version();
    let new = w.releases("new");
    other_release(&new, "0.9.0", "two222", "");
    put(new.join("roles/builder/AGENT.md"), "changed");
    let (text, code) = w.update(&[new.to_str().unwrap(), "--yes"]);
    assert!(code == 2 && text.contains("changed: roles/builder/AGENT.md") && text.contains("Nothing was changed."), "{text}");
    other_release(&new, "0.9.0", "two222", "echo 'cannot run here' >&2; exit 1");
    let (text, code) = w.update(&[new.to_str().unwrap(), "--yes"]);
    assert!(code == 2 && text.contains("its program does not start") && text.contains("cannot run here"), "{text}");
    assert_eq!((w.version(), w.versions(), w.log("claude").len()), (was.clone(), 1, 2));
    // One that starts in its folder and not where it is installed: the version before is in use again.
    other_release(&new, "0.9.0", "two222", "case $0 in */current/*) echo 'cannot run here' >&2; exit 1;; esac");
    for (text, code) in [w.update(&[new.to_str().unwrap(), "--yes"]), said(w.update_command(&["~/releases", "--yes"]).output().unwrap())] {
        assert!(code == 2 && text.contains("the new program did not start") && text.contains(&format!("version {OWN} is in use again, as before")), "{text}");
        assert_eq!((w.version(), w.versions(), w.log("claude").len()), (was.clone(), 1, 2));
        assert!(!w.programs().join("previous").exists() && !w.programs().join("unfinished").exists());
    }
    w.whole();
    assert_eq!(w.kept(), kept);
}

#[test]
fn host_19_an_update_killed_after_any_step_leaves_a_working_version_and_can_be_finished() {
    let w = World::installed();
    let kept = w.kept();
    let two = w.releases("two");
    other_release(&two, "0.9.0", "two222", "");
    let folder = two.to_str().unwrap();
    let first = format!("{OWN} abc123");
    for step in ["staged", "copied", "previous", "current", "claude-code-told", "antigravity-1", "antigravity-told"] {
        let (text, code) = said(w.update_command(&[folder, "--yes"]).env("DELPHI_NEXT_TEST_SETUP_DIES_AFTER", step).output().unwrap());
        assert_eq!(code, 99, "{step}: {text}");
        let swapped = !["staged", "copied", "previous"].contains(&step);
        assert_eq!(w.version(), if swapped { "0.9.0 two222" } else { &first }, "{step}");
        w.sound();
        // Once swapped, it finishes by itself, the folder gone or not.
        let away = w.releases("away");
        if swapped {
            fs::rename(&two, &away).unwrap();
        }
        let (text, code) = if swapped { w.update(&["--yes"]) } else { w.update(&[folder, "--yes"]) };
        assert_eq!((code, w.version().as_str()), (0, "0.9.0 two222"), "{step}: {text}");
        assert!(!w.programs().join("unfinished").exists());
        w.whole();
        if swapped {
            fs::rename(&away, &two).unwrap();
        }
        // The way back, killed at the same step, is finished and not turned round.
        if !["staged"].contains(&step) {
            let (text, code) = said(w.update_command(&["--back", "--yes"]).env("DELPHI_NEXT_TEST_SETUP_DIES_AFTER", step).output().unwrap());
            assert_eq!(code, 99, "{step}: {text}");
            w.version();
            w.sound();
        }
        let (text, code) = w.update(&["--back", "--yes"]);
        assert_eq!((code, w.version()), (0, first.clone()), "{step}: {text}");
        w.whole();
        // From the start again.
        fs::remove_dir_all(w.programs().join("previous").canonicalize().unwrap()).unwrap();
        fs::remove_file(w.programs().join("previous")).unwrap();
    }
    assert_eq!(w.kept(), kept);
}

#[test]
fn host_19_two_runs_at_once_do_not_mix() {
    let w = World::installed();
    let two = w.releases("two");
    other_release(&two, "0.9.0", "two222", "");
    w.mode("agy", "slow");
    let first = w.update_command(&[two.to_str().unwrap(), "--yes"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let begun = std::time::Instant::now();
    while !w.home.join("waiting").exists() {
        assert!(begun.elapsed().as_secs() < 60);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let (text, code) = w.run(&["--undo", "--yes"]);
    assert!(code == 2 && text.contains("another setup or update is running, so this one changed nothing"), "{text}");
    put(w.home.join("go"), "");
    let (text, code) = said(first.wait_with_output().unwrap());
    assert_eq!((code, w.version().as_str()), (0, "0.9.0 two222"), "{text}");
    w.whole();
}

#[test]
fn host_19_host_12_setup_from_another_build_changes_the_version_as_update_does() {
    let w = World::installed();
    let kept = w.kept();
    release_at(&w.release, "## 0.8.1\n\n- A later build.\n");
    let (plan, code) = w.run(&[]);
    assert!(code == 0 && plan.contains("It is not signed: you are trusting where it came from."), "{plan}");
    let (text, code) = w.run(&["--yes"]);
    assert_eq!((code, w.versions()), (0, 2), "{text}");
    let end = text.find("Open sessions go on with the version they started with.").unwrap_or_else(|| panic!("{text}"));
    assert!(end > text.find("Installed in").unwrap() && text[end..].contains("/reload-plugins") && text[end..].contains("agy server restart"), "{text}");
    assert!(text.contains("- A later build.") && w.log("claude").last().unwrap() == "plugin update delphi@delphi", "{text}");
    release_at(&w.release, "third");
    let (text, code) = w.run(&["--yes"]);
    assert_eq!((code, w.versions()), (0, 2), "{text}");
    assert!(text.contains("removed what is older than the version before"), "{text}");
    let (text, code) = w.update(&["--back", "--yes"]);
    assert_eq!(code, 0, "{text}");
    assert!(fs::read_to_string(w.programs().join("current/CHANGES.md")).unwrap().contains("A later build."));
    w.whole();
    assert_eq!(w.kept(), kept);
}

#[test]
fn host_19_status_says_the_version_its_age_and_the_command_in_one_line() {
    let w = World::installed();
    let line = |program: &Path| said(w.command(program, &["status"]).output().unwrap()).0.lines().find(|l| l.starts_with("Delphi ")).unwrap_or_default().to_string();
    let command = w.home.join(".local/bin/delphi");
    assert_eq!(line(&command), format!("Delphi {OWN}, installed today. Look for a newer one: `delphi update`"));
    assert!(Command::new("touch").args(["-h", "-t", "202001010000"]).arg(w.programs().join("current")).status().unwrap().success());
    let old = line(&command);
    assert!(old.starts_with(&format!("Delphi {OWN}, installed ")) && old.contains(" days ago."), "{old}");
    assert_eq!(line(Path::new(env!("CARGO_BIN_EXE_delphi"))), format!("Delphi {OWN}, built from source"));
}

#[test]
fn arch_1_arch_2_setup_and_update_start_nothing_at_login_and_keep_only_what_the_rule_names() {
    let w = World::installed();
    let two = w.releases("two");
    other_release(&two, "0.9.0", "two222", "");
    let (text, code) = w.update(&[two.to_str().unwrap(), "--yes"]);
    assert_eq!(code, 0, "{text}");
    // The links, the lock, the folder the last release came from and the hosts; no mark, since nothing is unfinished.
    let mut held: Vec<String> = fs::read_dir(w.programs()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    held.sort();
    assert_eq!(held, ["came-from", "current", "hosts", "lock", "previous", "versions"]);
    assert_eq!(w.versions(), 2);
    let ours = [".local", ".local/bin", ".local/bin/delphi", ".local/share", ".local/share/delphi", ".config", ".config/delphi", ".config/delphi/config.toml", "Delphi"];
    let test = [".profile", ".delphi", "hosts", "fake", "releases"];
    for e in walkdir::WalkDir::new(&w.home).min_depth(1).into_iter().flatten() {
        let rel = e.path().strip_prefix(&w.home).unwrap();
        let known = ours.iter().any(|p| rel == Path::new(p)) || rel.starts_with(".local/share/delphi") || rel.starts_with("Delphi") || test.iter().any(|p| rel.starts_with(p));
        assert!(known, "setup made {}", rel.display());
    }
    let left = Command::new("/usr/bin/pgrep").args(["-f", w.home.to_str().unwrap()]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&left.stdout), "", "a process runs on");
}
