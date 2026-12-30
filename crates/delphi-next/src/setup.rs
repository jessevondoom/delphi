//! `setup`, `setup --check` and `setup --undo` (HOST-12, HOST-18): put the release this program came in where it stays, and add the
//! plugin to each host through that host's own commands. Every path comes from `HOME`, but for the settings file (ARCH-8).
//!
//! The order is what makes a stop harmless: the program is whole before a link leads to it, and the links stand before a host is told of
//! them. Every step looks first at what is there, so running it again finishes or repairs it.

use crate::cli::{fail, Ctx, Outcome};
use crate::release::{self, Manifest, PROGRAM};
use crate::update;
use crate::wait::{self, Bounds, End};
use serde_json::{json, Value};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// The plugin in its marketplace: both have the program's name.
pub(crate) const PLUGIN: &str = "delphi@delphi";
/// How long a question to a host may take.
const LOOK: Duration = Duration::from_secs(20);
/// A host shows its answer, not its log.
const MAX_BYTES: u64 = 8 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Host {
    Claude,
    Copilot,
    Antigravity,
}
use Host::{Antigravity, Claude, Copilot};
const HOSTS: [Host; 3] = [Claude, Copilot, Antigravity];

impl Host {
    pub(crate) fn id(self) -> &'static str {
        ["claude-code", "copilot", "antigravity"][self as usize]
    }
    fn name(self) -> &'static str {
        ["Claude Code", "Copilot CLI", "Antigravity"][self as usize]
    }
    fn program(self) -> &'static str {
        ["claude", "copilot", "agy"][self as usize]
    }
    fn parse(name: &str) -> Option<Host> {
        HOSTS.into_iter().find(|h| name == h.id() || name == h.program())
    }
    pub(crate) fn add(self, p: &Places) -> Vec<Vec<String>> {
        match self {
            Antigravity => vec![words(&["plugin", "install", &p.plugin(self).display().to_string()])],
            _ => vec![words(&["plugin", "marketplace", "add", &p.current().display().to_string()]), words(&["plugin", "install", PLUGIN])],
        }
    }
    fn remove(self) -> Vec<Vec<String>> {
        match self {
            Antigravity => vec![words(&["plugin", "uninstall", PROGRAM])],
            _ => vec![words(&["plugin", "uninstall", PLUGIN]), words(&["plugin", "marketplace", "remove", PROGRAM])],
        }
    }
}

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| s.to_string()).collect()
}

/// Where everything goes, from the home folder.
pub(crate) struct Places {
    home: PathBuf,
    config: PathBuf,
}

impl Places {
    pub(crate) fn new(ctx: &Ctx) -> Result<Places, String> {
        let home = std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute() && h.is_dir()).ok_or("HOME does not name your home folder")?;
        let config = crate::cli::config_path(ctx).ok_or("no settings folder is known")?;
        Ok(Places { home, config })
    }
    pub(crate) fn programs(&self) -> PathBuf {
        self.home.join(".local/share/delphi")
    }
    pub(crate) fn versions(&self) -> PathBuf {
        self.programs().join("versions")
    }
    pub(crate) fn current(&self) -> PathBuf {
        self.programs().join("current")
    }
    fn command(&self) -> PathBuf {
        self.home.join(".local/bin").join(PROGRAM)
    }
    fn plugin(&self, host: Host) -> PathBuf {
        self.current().join("plugins").join(host.id())
    }
    /// The hosts setup has added the plugin to, one id a line, written before the host is told: `--undo` touches no other.
    fn record(&self) -> PathBuf {
        self.programs().join("hosts")
    }
    pub(crate) fn recorded(&self) -> Vec<Host> {
        std::fs::read_to_string(self.record()).unwrap_or_default().lines().filter_map(Host::parse).collect()
    }
    fn set_recorded(&self, hosts: &[Host]) -> Result<(), String> {
        crate::project::atomic_write(&self.record(), hosts.iter().map(|h| format!("{}\n", h.id())).collect::<String>().as_bytes())
    }
    /// A path as a person reads it.
    pub(crate) fn short(&self, path: &Path) -> String {
        path.strip_prefix(&self.home).map_or(path.display().to_string(), |rest| format!("~/{}", rest.display()))
    }
    pub(crate) fn shown(&self, host: Host, args: &[String]) -> String {
        format!("{} {}", host.program(), args.iter().map(|a| if a.starts_with('/') { quoted(&self.short(Path::new(a))) } else { a.clone() }).collect::<Vec<_>>().join(" "))
    }
    /// Whether a folder a host names is `want`, which lies under the `current` link: the link itself, not the version it leads to now.
    fn is(&self, named: &str, want: &Path) -> bool {
        let real_home = self.home.canonicalize().unwrap_or(self.home.clone());
        let real = want.strip_prefix(&self.home).map(|rest| real_home.join(rest));
        Path::new(named) == want || real.is_ok_and(|r| Path::new(named) == r)
    }
    fn command_is_ours(&self) -> bool {
        std::fs::read_link(self.command()).is_ok_and(|to| to == self.current().join(PROGRAM))
    }
    /// `delphi`, or its full path where the shell would not find it.
    fn me(&self, found: bool) -> String {
        if found { PROGRAM.into() } else { self.short(&self.command()) }
    }
}

fn quoted(path: &str) -> String {
    if path.contains(char::is_whitespace) { format!("\"{}\"", path.replacen('~', "$HOME", 1)) } else { path.into() }
}

/// What the person sees while it happens. Under `--json`, nothing.
#[derive(Clone, Copy)]
pub(crate) struct Screen {
    on: bool,
    pub(crate) person: bool,
}

impl Screen {
    pub(crate) fn new(ctx: &Ctx) -> Screen {
        Screen { on: !ctx.json, person: !ctx.json && std::io::stdin().is_terminal() && std::io::stdout().is_terminal() }
    }
    pub(crate) fn say(self, text: impl AsRef<str>) {
        if self.on {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{}", text.as_ref());
            let _ = out.flush();
        }
    }
    /// One line from the person; `None` when the input has ended.
    fn ask(self, question: &str, kept: &str) -> Option<String> {
        let _step = wait::start("waiting for your answer", None).kept(kept);
        let _person = wait::person();
        let mut out = std::io::stdout().lock();
        let _ = write!(out, "{question} ").and_then(|()| out.flush());
        drop(out);
        let mut line = String::new();
        let n = std::io::stdin().lock().read_line(&mut line).unwrap_or(0);
        (n > 0).then(|| line.trim().to_string())
    }
    /// One of `keys`, by first letter; an ended input is the last of them, which is always "no".
    pub(crate) fn choose(self, question: &str, keys: &str, kept: &str) -> char {
        loop {
            let Some(answer) = self.ask(question, kept) else { return keys.chars().last().unwrap_or('n') };
            match answer.to_lowercase().chars().next().filter(|c| keys.contains(*c)) {
                Some(c) => return c,
                None => self.say(format!("Please type one of these letters, then press Enter: {}", keys.chars().map(String::from).collect::<Vec<_>>().join(", "))),
            }
        }
    }
}

pub(crate) const UNTOUCHED: &str = "Nothing was changed.";

/// A debug build's tests stop setup dead after the step they name.
pub(crate) fn done(step: &str) {
    if cfg!(debug_assertions) && std::env::var("DELPHI_NEXT_TEST_SETUP_DIES_AFTER").is_ok_and(|s| s == step) {
        std::process::exit(99);
    }
}

/// How long one command of a host may take. A debug build's tests shorten it.
pub(crate) fn host_limit() -> Duration {
    let set = if cfg!(debug_assertions) { std::env::var("DELPHI_NEXT_TEST_HOST_LIMIT_MS").ok().and_then(|v| v.parse().ok()) } else { None };
    set.map_or(Duration::from_secs(60), Duration::from_millis)
}

/// An empty folder to run a host's command in, so that no project's settings take part. Removed when dropped.
struct Empty(PathBuf);

impl Empty {
    fn new() -> Result<Empty, String> {
        let dir = std::env::temp_dir().join(format!("delphi-setup-{}-{}", std::process::id(), crate::messaging::random_hex(6)?));
        std::fs::create_dir(&dir).map_err(|e| format!("cannot make a temporary folder: {e}"))?;
        Ok(Empty(dir))
    }
}

impl Drop for Empty {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

pub(crate) struct Said {
    pub(crate) ok: bool,
    pub(crate) out: String,
    /// Everything it said, for a look at its reason.
    all: String,
}

impl Said {
    /// The line that most likely holds the reason.
    pub(crate) fn reason(&self) -> String {
        let plain = |l: &str| l.chars().filter(|c| !c.is_control()).take(200).collect::<String>().trim().to_string();
        let lines: Vec<String> = self.all.lines().map(plain).filter(|l| !l.is_empty()).collect();
        lines.iter().find(|l| l.to_lowercase().contains("error")).or(lines.last()).cloned().unwrap_or("it gave no reason".into())
    }
}

/// Run a program in an empty folder with a limit. `Err` when it did not run to its end.
pub(crate) fn run(program: &Path, args: &[String], input: &[u8], what: &str, limit: Duration, env: &[(&str, &str)]) -> Result<Said, String> {
    let empty = Empty::new()?;
    let step = wait::start(what, Some(limit)).kept("Run the same command again to finish; nothing is left half done.");
    let mut cmd = Command::new(program);
    cmd.args(args).current_dir(&empty.0).env("NO_COLOR", "1").envs(env.iter().copied());
    let ran = wait::run(&mut cmd, &Bounds { input, limit, max_bytes: MAX_BYTES, stop: None, into: None }).map_err(|e| format!("it could not be started: {e}"))?;
    let (out, err) = (String::from_utf8_lossy(&ran.stdout).into_owned(), String::from_utf8_lossy(&ran.stderr).into_owned());
    match ran.end {
        End::Exited(status) => Ok(Said { ok: status.success(), all: format!("{out}\n{err}"), out }),
        End::Limit => {
            step.gave_up();
            Err(format!("it did not answer within {} s", limit.as_secs_f64().ceil()))
        }
        End::Stopped => Err("it was stopped".into()),
        End::TooMuch => Err("it printed far more than expected".into()),
    }
}

fn on_path(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| p.is_absolute() && p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    enabled: bool,
    folder: Option<String>,
    version: Option<String>,
}

/// What a host says of its plugins, as far as it concerns Delphi.
#[derive(Debug, Default, PartialEq, Eq)]
struct Listed {
    ours: Option<Entry>,
}

fn parse_list(host: Host, text: &str) -> Result<Listed, String> {
    let mut found = Listed::default();
    if host == Antigravity {
        // Text only: `- delphi (enabled, 0.1.0)`.
        for line in text.lines() {
            let Some((name, rest)) = line.trim().strip_prefix("- ").and_then(|l| l.split_once(" (")) else { continue };
            let mut parts = rest.trim_end_matches(')').split(", ");
            if name.trim() == PROGRAM {
                found.ours = Some(Entry { enabled: parts.next() == Some("enabled"), folder: None, version: parts.next().map(String::from) });
            }
        }
        return Ok(found);
    }
    // Other text can come before or after the list: only the first JSON value counts.
    let start = text.find(['[', '{']).ok_or("its plugin list could not be read")?;
    let list = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Value>().next().and_then(Result::ok).ok_or("its plugin list could not be read")?;
    let entries: Vec<&Value> = match &list {
        Value::Array(a) => a.iter().collect(),
        Value::Object(o) => o.values().filter_map(Value::as_array).flatten().collect(),
        _ => Vec::new(),
    };
    for e in entries {
        let id = e[if host == Claude { "id" } else { "name" }].as_str().unwrap_or_default();
        let (name, market) = id.split_once('@').unwrap_or((id, e["marketplace"].as_str().unwrap_or_default()));
        if name == PROGRAM && market == PROGRAM {
            let folder = e[if host == Claude { "readFromFolder" } else { "rootPath" }].as_str().map(String::from);
            found.ours = Some(Entry { enabled: e["enabled"].as_bool() == Some(true), folder, version: None });
        }
    }
    Ok(found)
}

fn list(host: Host, program: &Path) -> Result<Listed, String> {
    let args = if host == Antigravity { words(&["plugin", "list"]) } else { words(&["plugin", "list", "--json"]) };
    let said = run(program, &args, b"", &format!("asking {} which plugins it has", host.name()), LOOK.min(host_limit()), &[])?;
    if !said.ok {
        return Err(said.reason());
    }
    parse_list(host, &said.out)
}

/// The place of another plugin that already has our name, if there is one.
fn taken(p: &Places, host: Host, listed: &Listed) -> Option<String> {
    listed.ours.as_ref().and_then(|e| e.folder.clone()).filter(|f| !p.is(f, &p.plugin(host)))
}

/// Whether a host has the plugin as setup leaves it; else what is wrong.
fn judge(p: &Places, host: Host, listed: &Listed) -> Result<(), String> {
    let Some(e) = &listed.ours else { return Err("it does not list the Delphi plugin".into()) };
    if let Some(folder) = taken(p, host, listed) {
        return Err(format!("it has another plugin called delphi, from {}. Remove that one there first", p.short(Path::new(&folder))));
    }
    if host == Antigravity {
        let now = release::read(&p.current())?.version;
        if e.version.as_ref() != Some(&now) {
            return Err(format!("it has a copy of version {}, not {now}", e.version.as_deref().unwrap_or("unknown")));
        }
    } else if e.folder.is_none() {
        return Err("it lists the plugin but reads it from no folder".into());
    }
    if e.enabled { Ok(()) } else { Err("the plugin is there but turned off. Turn it on in that program's own plugin list".into()) }
}

pub(crate) struct Seen {
    pub(crate) host: Host,
    pub(crate) program: PathBuf,
    version: String,
    listed: Result<Listed, String>,
}

pub(crate) fn look(chosen: impl Fn(Host) -> bool) -> Vec<Seen> {
    let _step = wait::start("looking for Claude Code, Copilot CLI and Antigravity", None).kept(UNTOUCHED);
    HOSTS
        .into_iter()
        .filter(|h| chosen(*h) && !wait::stopped())
        .filter_map(|host| {
            let program = on_path(host.program())?;
            let said = run(&program, &words(&["--version"]), b"", &format!("asking {} for its version", host.name()), LOOK.min(host_limit()), &[]).map(|s| s.out).unwrap_or_default();
            let version = said.split_whitespace().find(|w| w.starts_with(|c: char| c.is_ascii_digit())).unwrap_or("").trim_end_matches(['.', ',']).chars().filter(|c| !c.is_control()).take(40).collect();
            Some(Seen { host, listed: list(host, &program), program, version })
        })
        .collect()
}

/// One finding of the check.
pub(crate) struct Line {
    host: Option<Host>,
    good: bool,
    text: String,
    fix: Option<String>,
}

fn first_shell_finds() -> Option<PathBuf> {
    // A new terminal window starts a login shell that is also interactive; it must not inherit this one's PATH.
    let shell = std::env::var_os("SHELL").map(PathBuf::from).filter(|s| s.is_absolute()).unwrap_or("/bin/sh".into());
    let said = run(&shell, &words(&["-l", "-i", "-c", "command -v delphi"]), b"", "asking a new terminal for the command", LOOK, &[("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")]).ok()?;
    said.out.lines().map(|l| PathBuf::from(l.trim())).rfind(|p| p.is_absolute() && p.ends_with(PROGRAM))
}

fn check_command(p: &Places) -> Line {
    let line = |good, text: String, fix| Line { host: None, good, text, fix };
    if !p.command_is_ours() {
        let bin = p.short(&p.command());
        return match std::fs::symlink_metadata(p.command()) {
            Ok(_) => line(false, format!("The command {bin} is not the one setup made"), Some(format!("move or remove {bin}, then run setup again from the folder Delphi came in"))),
            Err(_) => line(false, format!("The command {bin} is not there"), Some("run setup again from the folder Delphi came in; it puts the command back".into())),
        };
    }
    let same = |found: &Path| found == p.command() || found.canonicalize().is_ok_and(|f| p.command().canonicalize().is_ok_and(|c| c == f));
    const ADD: &str = "export PATH=\"$HOME/.local/bin:$PATH\"";
    let paste = |line: String| format!("paste this line into the terminal and press Enter, then open a new terminal window:  {line}");
    let fix = Some(match std::env::var("SHELL").unwrap_or_default().rsplit('/').next() {
        Some("zsh") => paste(format!("echo '{ADD}' >> ~/.zshrc")),
        Some("bash") => paste(format!("echo '{ADD}' >> ~/.bash_profile")),
        Some("fish") => paste("fish_add_path ~/.local/bin".into()),
        _ => format!("add this line at the end of your shell's start-up file, then open a new terminal window:  {ADD}"),
    });
    match first_shell_finds() {
        Some(found) if same(&found) => line(true, "A new terminal finds the command delphi".into(), None),
        Some(other) => line(false, format!("A new terminal finds another delphi first: {}", p.short(&other)), fix),
        None => line(false, "A new terminal does not find the command delphi, and neither would the plugin".into(), fix),
    }
}

fn check_program(p: &Places) -> Line {
    let answer = || -> Result<Manifest, String> {
        let _step = wait::start("checking the program", None);
        let manifest = release::verify(&p.current()).map_err(|f| f.join("; "))?;
        let program = p.current().join(PROGRAM);
        let roles = run(&program, &words(&["role", "list"]), b"", "asking the program for its roles", LOOK, &[])?;
        if !roles.ok || !roles.out.contains("roles served") || roles.out.contains(" 0 roles served") {
            return Err(format!("it does not find its roles: {}", roles.reason()));
        }
        let hello = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n";
        let tools = run(&program, &words(&["mcp"]), hello, "asking the program for its tools", LOOK, &[])?;
        if !tools.out.contains("\"serverInfo\"") {
            return Err("its tools do not answer".into());
        }
        Ok(manifest)
    };
    match answer() {
        Ok(m) => Line { host: None, good: true, text: format!("The program is whole, finds its roles and answers (version {}, build {})", m.version, m.build), fix: None },
        Err(e) => Line { host: None, good: false, text: format!("The program is damaged: {e}"), fix: Some("run setup again from the folder Delphi came in".into()) },
    }
}

fn check_host(p: &Places, host: Host, listed: &Result<Listed, String>, me: &str) -> Line {
    match listed.as_ref().map_err(Clone::clone).and_then(|l| judge(p, host, l)) {
        Ok(()) => Line { host: Some(host), good: true, text: format!("{}: installed", host.name()), fix: None },
        Err(e) => Line { host: Some(host), good: false, text: format!("{}: not installed: {e}", host.name()), fix: Some(format!("{me} setup --host {}", host.id())) },
    }
}

/// The command, the program, and each of `hosts`; a host whose command failed just now is not asked again.
pub(crate) fn check_all(p: &Places, hosts: &[Host], seen: &[Seen], troubles: &[(Host, String)]) -> Vec<Line> {
    let command = check_command(p);
    let me = p.me(command.good);
    let mut lines = vec![command, check_program(p)];
    for host in hosts.iter().copied().take_while(|_| !wait::stopped()) {
        lines.push(match (troubles.iter().find(|t| t.0 == host), seen.iter().find(|s| s.host == host)) {
            (Some((_, e)), _) => check_host(p, host, &Err(e.clone()), &me),
            (None, Some(s)) => check_host(p, host, &list(host, &s.program), &me),
            (None, None) => Line { host: Some(host), good: false, text: format!("{}: its command `{}` was not found", host.name(), host.program()), fix: Some(format!("install {} again, then {me} setup --host {}", host.name(), host.id())) },
        });
    }
    lines
}

pub(crate) fn show(screen: Screen, lines: &[Line]) {
    for l in lines {
        screen.say(format!("  {}  {}", if l.good { "ok     " } else { "PROBLEM" }, l.text));
        if let Some(fix) = &l.fix {
            screen.say(format!("           To fix it: {fix}"));
        }
    }
}

fn joined(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

fn lines_json(lines: &[Line]) -> Value {
    lines.iter().map(|l| json!({"host": l.host.map(Host::id), "ok": l.good, "text": l.text, "fix": l.fix})).collect()
}

/// The verdict on what the check found, with the first thing to do next.
pub(crate) fn verdict(lines: &[Line], hosts: &[Host], what: &str) -> Outcome {
    let installed: Vec<&str> = lines.iter().filter(|l| l.good).filter_map(|l| l.host).map(Host::name).collect();
    let bad: Vec<&Line> = lines.iter().filter(|l| !l.good).collect();
    let mut text = String::new();
    if !installed.is_empty() {
        let first = if bad.iter().any(|l| l.host.is_none()) { "Fix the first PROBLEM above, then open" } else { "To see it working, open" };
        text = format!("\nInstalled in {}. {first} a new session there and ask: Which Delphi roles are on call?\nThe program may ask your permission the first time; that is expected.\n", joined(&installed));
    }
    let data = json!({"checks": lines_json(lines)});
    if let Some(first) = bad.first() {
        let next = bad.iter().find_map(|l| l.fix.clone()).unwrap_or("run setup again from the folder Delphi came in".into());
        let failed: Vec<&str> = bad.iter().filter_map(|l| l.host).map(Host::name).collect();
        let detail = match (installed.is_empty(), failed.is_empty()) {
            (_, true) => first.text.clone(),
            (true, false) => format!("not installed in {}", joined(&failed)),
            (false, false) => format!("installed in {}; not in {}", joined(&installed), joined(&failed)),
        };
        let also = if first.host.is_none() && !failed.is_empty() { format!(". Also: {}", first.text) } else { String::new() };
        return Outcome { code: 1, text, verdict: detail + &also, next, data, ..Default::default() };
    }
    let (detail, next, word) = if hosts.is_empty() {
        (format!("{what}, but no program has the plugin yet"), "install Claude Code, Copilot CLI or Antigravity, then run `delphi setup` again".to_string(), Some("noted"))
    } else {
        (format!("{what}, in {}", joined(&installed)), "open a new session and ask which Delphi roles are on call".to_string(), None)
    };
    Outcome { text, verdict: detail, next, data, word, ..Default::default() }
}

pub(crate) fn stopped_outcome() -> Outcome {
    fail(2, "setup was stopped before it finished", "run the same command again")
}

pub fn command(ctx: &Ctx) -> Outcome {
    if !ctx.args.is_empty() || (ctx.check && ctx.undo) {
        return fail(2, "usage: setup [--library <folder>] [--host <name>] [--yes] | setup --check | setup --undo [--yes]", "run `delphi setup --help`");
    }
    let only = match ctx.host.as_deref().map(|h| Host::parse(h).ok_or(h)) {
        None => None,
        Some(Ok(h)) => Some(h),
        Some(Err(other)) => return fail(2, format!("`{other}` is not a program setup knows"), "use --host claude-code, --host copilot or --host antigravity"),
    };
    let p = match Places::new(ctx) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "open a new terminal window and try again"),
    };
    let screen = Screen::new(ctx);
    if ctx.check {
        check(&p, screen, only)
    } else if ctx.undo {
        undo(ctx, &p, screen)
    } else {
        install(ctx, &p, screen, only)
    }
}

fn check(p: &Places, screen: Screen, only: Option<Host>) -> Outcome {
    if std::fs::symlink_metadata(p.current()).is_err() {
        return fail(1, "Delphi is not installed here", "run `./delphi setup` in the folder Delphi came in");
    }
    let recorded = p.recorded();
    let seen = look(|h| only.is_none_or(|o| o == h));
    let asked: Vec<Host> = recorded.iter().copied().filter(|h| only.is_none_or(|o| o == *h)).collect();
    let lines = check_all(p, &asked, &seen, &[]);
    let me = p.me(lines[0].good);
    if wait::stopped() {
        return stopped_outcome();
    }
    show(screen, &lines);
    for s in seen.iter().filter(|s| !recorded.contains(&s.host)) {
        screen.say(format!("  -        {}: found, but Delphi was not added to it. To add it: {me} setup --host {}", s.host.name(), s.host.id()));
    }
    verdict(&lines, &recorded, "everything setup can check is in order")
}

/// The library in use or to be made.
struct Shelf {
    root: PathBuf,
    /// The settings already name it, or it is the default and exists: it is kept, and the settings are not touched.
    kept: bool,
}

fn shelf(ctx: &Ctx, p: &Places) -> Result<Shelf, String> {
    let set = crate::cli::library_root(&Ctx { library: None, ..ctx.clone() })?.root;
    let named = match std::fs::read_to_string(&p.config) {
        Ok(text) => text.parse::<toml::Table>().map_err(|e| format!("cannot read {}: {e}", p.config.display()))?.contains_key("library"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(format!("cannot read {}: {e}", p.config.display())),
    };
    if named || set.exists() {
        if let Some(asked) = ctx.library.as_ref().filter(|l| std::path::absolute(l).ok() != std::path::absolute(&set).ok()) {
            return Err(format!("you already have a library, {}, and setup keeps it. To use {} instead, change `library` in {}", p.short(&set), asked.display(), p.short(&p.config)));
        }
        return Ok(Shelf { root: set, kept: true });
    }
    let root = match &ctx.library {
        Some(l) => new_library(p, l.to_str().ok_or("the library's folder name is not plain text")?)?,
        None => p.home.join("Delphi"),
    };
    Ok(Shelf { root, kept: false })
}

/// A folder as a person types it or drops it on the terminal: quotes, `\ ` for a space, `~`.
pub(crate) fn typed(p: &Places, text: &str) -> PathBuf {
    let t = text.trim();
    let bare = ['"', '\''].into_iter().find_map(|q| t.strip_prefix(q)?.strip_suffix(q));
    let t = bare.map_or_else(|| t.replace("\\ ", " "), String::from);
    match t.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => p.home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(t),
    }
}

fn new_library(p: &Places, text: &str) -> Result<PathBuf, String> {
    let root = std::path::absolute(typed(p, text)).map_err(|e| e.to_string())?;
    let shown = p.short(&root);
    if root.components().any(|c| c == std::path::Component::ParentDir) {
        return Err("write the library's folder without `..`".into());
    }
    if root == p.home || root.starts_with(p.programs()) || p.programs().starts_with(&root) || root.starts_with(p.home.join(".delphi")) {
        return Err(format!("{shown} cannot be the library: choose a folder of its own"));
    }
    if root.exists() && !root.is_dir() {
        return Err(format!("{shown} is a file, not a folder"));
    }
    Ok(root)
}

fn install(ctx: &Ctx, p: &Places, screen: Screen, only: Option<Host>) -> Outcome {
    // The release this program came in. It must be whole before anything else is looked at.
    let from = match release::program_dir() {
        Ok(d) => d,
        Err(e) => return fail(2, e, "run setup again from the folder Delphi came in"),
    };
    if !from.join(release::FILE).exists() {
        return fail(2, "this program was built from source and is not in a release folder, so setup cannot install it", "run `scripts/pack.sh` in the source folder, then `<the folder it names>/delphi setup`");
    }
    let whole = {
        let _step = wait::start("checking the folder Delphi came in", None).kept(UNTOUCHED);
        std::fs::read(from.join(release::FILE)).map_err(|e| e.to_string()).and_then(|b| release::verify(&from).map(|m| (m, b)).map_err(|f| f.join("; ")))
    };
    let (manifest, list_bytes) = match whole {
        Ok(x) => x,
        Err(e) => return fail(2, format!("the folder {} is damaged, so nothing was changed: {e}", from.display()), "get the folder again, or make it again with `scripts/pack.sh`, and run its `delphi setup`"),
    };
    let id = update::id_of(&manifest, &list_bytes);
    let now = p.now();
    // One rule for the version, from either command: another build is an update, the same one a repair, an older one is refused.
    if let Err((why, next)) = update::refuse_older(p, &manifest) {
        return fail(2, why, next);
    }
    if std::fs::symlink_metadata(p.command()).is_ok() && !p.command_is_ours() {
        return fail(2, format!("another delphi is already at {}, so nothing was changed", p.short(&p.command())), format!("move or remove {}, then run setup again", p.short(&p.command())));
    }
    let mut shelf = match shelf(ctx, p) {
        Ok(s) => s,
        Err(e) => return fail(2, format!("{e}. {UNTOUCHED}"), "correct that, then run setup again"),
    };

    let seen = look(|h| only.is_none_or(|o| o == h));
    if wait::stopped() {
        return stopped_outcome();
    }
    if let Some(h) = only.filter(|_| seen.is_empty()) {
        return fail(2, format!("{} was not found: there is no command `{}`. {UNTOUCHED}", h.name(), h.program()), format!("install {}, then run setup again", h.name()));
    }
    let origin = match ctx.origin.as_deref() {
        Some(raw) => match crate::net_fetch::parse_repo_slug(raw) {
            Ok(slug) => Some(slug),
            Err(e) => return fail(2, format!("{e}. {UNTOUCHED}"), "pass `--origin <owner/repo>` or omit it for a local install"),
        },
        None => None,
    };
    let mut left_out: Vec<Host> = Vec::new();
    screen.say(format!("Delphi setup, version {}. Nothing changes until you say yes.\n", manifest.version));
    loop {
        plan(p, screen, &shelf, &seen, &left_out, &id, &from, origin.as_deref());
        if ctx.yes {
            break;
        }
        if !screen.person {
            return Outcome { verdict: "this is only the plan; nothing was changed".into(), next: "run the same command with --yes to do it, or in a terminal to be asked".into(), word: Some("noted"), data: json!({"changed": false}), ..Default::default() };
        }
        match screen.choose("Go ahead? [y = yes, c = change something first, n = no]", "ycn", UNTOUCHED) {
            'y' => break,
            'c' => change(p, screen, &mut shelf, &seen, &mut left_out),
            _ => return Outcome { verdict: "nothing was changed".into(), next: "run setup again when you are ready".into(), word: Some("noted"), ..Default::default() },
        }
    }

    screen.say("");
    let _guard = match update::guard(p, &now) {
        Ok(g) => g,
        Err(e) => return fail(2, e, "wait until it has finished, then run setup again"),
    };
    if let Err(e) = place(p, screen, &from, &id, &manifest, &shelf, origin.as_deref()) {
        return fail(2, format!("setup stopped: {e}. Claude Code, Copilot CLI and Antigravity were told nothing in this run"), "correct that, then run setup again; it goes on from here");
    }
    let mut troubles: Vec<(Host, String)> = Vec::new();
    let chosen: Vec<&Seen> = seen.iter().filter(|s| !left_out.contains(&s.host)).collect();
    for s in &chosen {
        if wait::stopped() {
            return stopped_outcome();
        }
        match add(p, s) {
            Ok(()) => {
                screen.say(format!("  done     {}: added the plugin", s.host.name()));
                if now.as_ref().is_some_and(|n| *n != id) {
                    update::tell_new_version(p, screen, s);
                }
            }
            Err(e) => {
                screen.say(format!("  FAILED   {}: {e}", s.host.name()));
                troubles.push((s.host, e));
            }
        }
    }

    if let Err(e) = update::finish(p, screen) {
        return fail(2, format!("setup stopped: {e}"), "correct that, then run setup again; it goes on from here");
    }

    screen.say("\nChecking the result:");
    let hosts: Vec<Host> = chosen.iter().map(|s| s.host).collect();
    let lines = check_all(p, &hosts, &seen, &troubles);
    if wait::stopped() {
        return stopped_outcome();
    }
    show(screen, &lines);
    let mut out = verdict(&lines, &hosts, &format!("Delphi {} is installed", manifest.version));
    screen.say(std::mem::take(&mut out.text).trim_end());
    if screen.person {
        old_library(p, screen, &shelf.root);
    }
    // As after `update`: with another version in use, the sessions that are open need a word.
    if now.is_some_and(|n| n != id) {
        out.text = update::open_sessions(&p.recorded());
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn plan(p: &Places, screen: Screen, shelf: &Shelf, seen: &[Seen], left_out: &[Host], id: &str, from: &Path, origin: Option<&str>) {
    let found: Vec<String> = seen.iter().map(|s| format!("{} {}", s.host.name(), s.version).trim().to_string()).collect();
    screen.say(format!("Found:    {}", if found.is_empty() { "none of Claude Code, Copilot CLI and Antigravity".into() } else { found.join(", ") }));
    if let Some(repo) = origin {
        screen.say(format!("Origin:   github.com/{repo}"));
    }
    let note = match (shelf.kept, shelf.root.exists()) {
        (true, true) => "the one you have; it is kept as it is",
        (true, false) => "named in your settings, but the folder is not there now; setup does not make it",
        (false, true) => "this folder exists; what is in it stays",
        (false, false) => "a new folder for what Delphi keeps: decisions, findings, sources",
    };
    screen.say(format!("Library:  {} ({note})", p.short(&shelf.root)));
    screen.say("This will:");
    let mut n = 0;
    let mut item = |text: String| {
        n += 1;
        screen.say(format!("  {n}. {text}"));
    };
    let now = p.now();
    item(match &now {
        Some(now) if now == id => format!("check the program in {} and repair it if needed (this version is already there)", p.short(&p.programs())),
        Some(now) => format!("copy the program to {} (the version there now, {}, is kept beside it)", p.short(&p.programs()), update::version_of(now)),
        None => format!("copy the program to {}", p.short(&p.programs())),
    });
    item(format!("add the command {}", p.short(&p.command())));
    if !shelf.kept {
        item(format!("make the library, and write its place in your settings, {}", p.short(&p.config)));
    }
    for s in seen {
        if left_out.contains(&s.host) {
            screen.say(format!("  -  leave {} alone", s.host.name()));
        } else if let Some(folder) = s.listed.as_ref().ok().and_then(|l| taken(p, s.host, l)) {
            screen.say(format!("  -  leave {} alone: it already has another plugin called delphi, from {}", s.host.name(), p.short(Path::new(&folder))));
        } else {
            let commands: Vec<String> = s.host.add(p).iter().map(|c| p.shown(s.host, c)).collect();
            item(format!("add the plugin to {}, with its own command{}:\n       {}", s.host.name(), if commands.len() > 1 { "s" } else { "" }, commands.join("\n       ")));
        }
    }
    if let Some(now) = now.filter(|n| n != id) {
        screen.say(format!("{}\n", update::UNSIGNED));
        update::say_changes(screen, from, update::version_of(&now));
    }
    screen.say("To take it all out again later: delphi setup --undo\nSetup works on this computer only, and removes none of your files.\n");
}

fn change(p: &Places, screen: Screen, shelf: &mut Shelf, seen: &[Seen], left_out: &mut Vec<Host>) {
    if shelf.kept {
        screen.say(format!("The library stays {}: your settings, {}, name it.", p.short(&shelf.root), p.short(&p.config)));
    } else {
        while let Some(answer) = screen.ask(&format!("Folder for the library? Type or drop one here, or press Enter for {}:", p.short(&shelf.root)), UNTOUCHED).filter(|a| !a.is_empty()) {
            match new_library(p, &answer) {
                Ok(root) => {
                    shelf.root = root;
                    break;
                }
                Err(e) => screen.say(format!("That does not work: {e}.")),
            }
        }
    }
    left_out.clear();
    for s in seen {
        if screen.choose(&format!("Add Delphi to {}? [y = yes, n = no]", s.host.name()), "yn", UNTOUCHED) == 'n' {
            left_out.push(s.host);
        }
    }
    screen.say("");
}

/// Everything on our side: the program, its links, the library and the settings.
fn place(p: &Places, screen: Screen, from: &Path, id: &str, manifest: &Manifest, shelf: &Shelf, origin: Option<&str>) -> Result<(), String> {
    let io = |path: &Path, e: std::io::Error| format!("{}: {e}", p.short(path));
    update::switch(p, id, Some(from), manifest, "to")?;
    if let Some(repo) = origin {
        update::write_origin(p, repo)?;
        screen.say(format!("  done     origin recorded as github.com/{repo}"));
    }
    screen.say(format!("  done     the program is in {}", p.short(&p.programs())));
    let bin = p.command();
    std::fs::create_dir_all(bin.parent().unwrap_or(&p.home)).map_err(|e| io(&bin, e))?;
    if !p.command_is_ours() {
        std::os::unix::fs::symlink(p.current().join(PROGRAM), &bin).map_err(|e| io(&bin, e))?;
    }
    screen.say(format!("  done     the command is {}", p.short(&bin)));
    done("command");
    if !shelf.kept {
        crate::library_ignore::ensure(&shelf.root).map_err(|e| io(&shelf.root, e))?;
        done("library");
        let before = match std::fs::read_to_string(&p.config) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(io(&p.config, e)),
        };
        std::fs::create_dir_all(p.config.parent().unwrap_or(&p.home)).map_err(|e| io(&p.config, e))?;
        // First in the file: after a `[table]` it would belong to that table.
        crate::project::atomic_write(&p.config, format!("library = {}\n{before}", crate::project::toml_string(&shelf.root.to_string_lossy())).as_bytes())?;
        screen.say(format!("  done     the library is {}", p.short(&shelf.root)));
    }
    done("settings");
    Ok(())
}

/// Make `link` lead to `target` in one rename: there is no moment without it.
pub(crate) fn point(link: &Path, target: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(link).is_ok_and(|m| !m.file_type().is_symlink()) {
        return Err(std::io::Error::other("this is not a link, so setup will not replace it"));
    }
    let new = link.with_extension("new");
    let _ = std::fs::remove_file(&new);
    std::os::unix::fs::symlink(target, &new)?;
    std::fs::rename(&new, link)
}

pub(crate) fn add(p: &Places, s: &Seen) -> Result<(), String> {
    if let Some(folder) = s.listed.as_ref().ok().and_then(|l| taken(p, s.host, l)) {
        return Err(format!("left alone, because it has another plugin called delphi, from {}. Remove that one there first", p.short(Path::new(&folder))));
    }
    let mut recorded = p.recorded();
    if !recorded.contains(&s.host) {
        recorded.push(s.host);
        p.set_recorded(&recorded)?;
    }
    done(&format!("{}-recorded", s.host.id()));
    for (n, args) in s.host.add(p).iter().enumerate() {
        let said = run(&s.program, args, b"", &format!("adding the plugin to {}", s.host.name()), host_limit(), &[])?;
        // Copilot calls a marketplace it already has an error. Whose it is shows in the list afterwards.
        if !said.ok && !(n == 0 && said.all.contains("already registered")) {
            return Err(format!("`{}` said: {}", p.shown(s.host, args), said.reason()));
        }
        done(&format!("{}-{}", s.host.id(), n + 1));
    }
    Ok(())
}

/// Slice 6: an old library, only when the person names its folder.
fn old_library(p: &Places, screen: Screen, root: &Path) {
    const KEPT: &str = "Delphi itself is set up. To copy an older library later: `delphi import <folder> --dry-run`.";
    screen.say("\nIf you used an older Delphi, its library can be copied into the new one. The old one is only read.");
    while let Some(answer) = screen.ask("Copy an older Delphi library? Type its folder, or press Enter to skip:", KEPT).filter(|a| !a.is_empty()) {
        let old = typed(p, &answer);
        let library = crate::library::Library::new(root.to_path_buf());
        let found = {
            let _step = wait::start("reading the old library", None).kept(KEPT);
            crate::import::import(&old, &library, true)
        };
        let report = match found {
            Ok(r) => r,
            Err(e) => {
                screen.say(format!("That did not work, and nothing was copied: {e}."));
                continue;
            }
        };
        screen.say(format!("Found {} files to copy, {} already in the library, {} to leave out.", report.writes.len(), report.unchanged, report.skipped.len()));
        for project in &report.projects {
            screen.say(format!("  {}: {}", project.name, project.records));
        }
        for left in report.skipped.iter().take(10) {
            screen.say(format!("  left out: {left}"));
        }
        if report.skipped.len() > 10 {
            screen.say(format!("  and {} more", report.skipped.len() - 10));
        }
        for note in &report.notes {
            screen.say(format!("  {note}"));
        }
        if report.writes.is_empty() {
            screen.say("There is nothing new to copy.");
            return;
        }
        if screen.choose(&format!("Copy these into {}? [y = yes, n = no]", p.short(root)), "yn", KEPT) == 'n' {
            screen.say("Nothing was copied.");
            return;
        }
        let kept = "Files already copied are whole. To finish: `delphi import <folder>` with the same folder.";
        let copied = {
            let _step = wait::start("copying the old library", None).kept(kept);
            crate::import::import(&old, &library, false)
        };
        match copied {
            Ok(r) => screen.say(format!("Copied {} files. The old library is unchanged.", r.writes.len())),
            Err(e) => screen.say(format!("The copy stopped: {e}. {kept}")),
        }
        return;
    }
}

/// What the removal takes from windows that are still open, for the person and as data; no text when none was found (HOST-12).
fn open_windows(library: Result<crate::library::Library, String>) -> (String, serde_json::Value) {
    let (windows, unread, registry) = match &library {
        Ok(l) => {
            let (windows, unread) = crate::messaging::open_anywhere(&l.root);
            (windows, unread, crate::project::load_registry(&l.root).ok())
        }
        Err(_) => (Vec::new(), vec![String::new()], None),
    };
    // A project that is separate, or that cannot be looked up, is not named (LIB-3).
    let project = |id: &str| registry.as_ref().and_then(|r| r.projects.get(id)).filter(|e| !e.separate).map(|e| crate::status::clean(&e.name));
    // All of them or none: a list with one left out would name the wrong place.
    let projects = |w: &crate::messaging::Open| w.projects.iter().map(|id| project(id)).collect::<Option<Vec<_>>>();
    let mut text = String::new();
    if !windows.is_empty() {
        text.push_str("Still open with Delphi:\n");
        for w in &windows {
            let host = Host::parse(&w.host).map_or(w.host.as_str(), |h| h.name());
            let of = projects(w).map_or(String::new(), |n| format!(", project{} {}", if n.len() == 1 { "" } else { "s" }, n.join(" and ")));
            let sessions = match (w.sure, w.sessions) {
                (true, _) => String::new(),
                (false, 1) => ", 1 session in the last 7 days; it may be closed".to_string(),
                (false, n) => format!(", {n} sessions in the last 7 days; some may be closed"),
            };
            let own = if w.own { " (this window)" } else { "" };
            text.push_str(&format!("  - {host}{of}, active {}{own}{sessions}\n", crate::messaging::ago(w.active_minutes_ago)));
        }
        text.push_str("Delphi's decisions, checks and messages stop working there until it is installed again.\n");
    }
    let (named, nameless): (Vec<_>, Vec<_>) = unread.iter().filter(|id| !id.is_empty()).map(|id| project(id)).partition(Option::is_some);
    let mut unread: Vec<String> = unread.iter().filter(|id| id.is_empty()).map(|_| "any project".into()).chain(named.into_iter().flatten().map(|n| format!("project {n}"))).collect();
    match nameless.len() {
        0 => {}
        1 => unread.push("a project not named here".into()),
        n => unread.push(format!("{n} projects not named here")),
    }
    if !unread.is_empty() {
        text.push_str(&format!("Whether a window is open cannot be told for {}: the record cannot be read.\n", unread.join(", ")));
    }
    let rows: Vec<_> = windows.iter().map(|w| json!({"host": w.host, "projects": projects(w), "sessions": w.sessions, "may_be_closed": !w.sure, "active_minutes_ago": w.active_minutes_ago, "this_window": w.own})).collect();
    (text, json!({"open": rows, "unknown": unread}))
}

fn undo(ctx: &Ctx, p: &Places, screen: Screen) -> Outcome {
    if ctx.host.is_some() || ctx.library.is_some() {
        return fail(2, "setup --undo takes out all of it, and never the library", "run `delphi setup --undo`");
    }
    let library = crate::cli::library_root(ctx).map(|l| l.root).ok().filter(|r| r.exists());
    let keeps = {
        let kept: Vec<String> = library.iter().map(|l| format!("your library, {}", p.short(l))).chain(p.config.exists().then(|| format!("your settings, {}", p.short(&p.config)))).collect();
        if kept.is_empty() { "nothing else was found".to_string() } else { kept.join("; ") }
    };
    let recorded = p.recorded();
    let ours = p.command_is_ours();
    if !ours && std::fs::symlink_metadata(p.programs()).is_err() {
        return Outcome { verdict: "Delphi is not installed here, so there is nothing to take out".into(), next: "nothing".into(), text: format!("Kept: {keeps}.\n"), word: Some("noted"), ..Default::default() };
    }
    let seen = look(|h| recorded.contains(&h));
    if wait::stopped() {
        return stopped_outcome();
    }
    let foreign = |s: &Seen| s.listed.as_ref().ok().and_then(|l| taken(p, s.host, l));
    screen.say("This takes out what setup made. Nothing changes until you say yes.\n\nThis will:");
    let mut n = 0;
    let mut item = |text: String| {
        n += 1;
        screen.say(format!("  {n}. {text}"));
    };
    for s in seen.iter().filter(|s| foreign(s).is_none()) {
        item(format!("remove the plugin from {}:\n       {}", s.host.name(), s.host.remove().iter().map(|c| p.shown(s.host, c)).collect::<Vec<_>>().join("\n       ")));
    }
    if ours {
        item(format!("remove the command {}", p.short(&p.command())));
    }
    item(format!("remove the program, {}", p.short(&p.programs())));
    screen.say(format!("Kept:     {keeps}\n"));
    let (warning, windows) = open_windows(crate::cli::library_root(ctx));
    if !warning.is_empty() {
        screen.say(warning);
    }
    if !ctx.yes {
        if !screen.person {
            return Outcome { verdict: "this is only the plan; nothing was changed".into(), next: "run `delphi setup --undo --yes` to do it, or in a terminal to be asked".into(), word: Some("noted"), data: json!({"changed": false, "windows": windows}), ..Default::default() };
        }
        if screen.choose("Take it out? [y = yes, n = no]", "yn", UNTOUCHED) == 'n' {
            return Outcome { verdict: "nothing was changed".into(), next: "nothing".into(), word: Some("noted"), ..Default::default() };
        }
        screen.say("");
    }

    let _guard = match p.programs().is_dir().then(|| update::guard(p, &p.now())).transpose() {
        Ok(g) => g,
        Err(e) => return fail(2, e, "wait until it has finished, then run it again"),
    };
    let mut left = recorded.clone();
    let mut failed: Vec<&str> = Vec::new();
    for host in recorded {
        if wait::stopped() {
            return stopped_outcome();
        }
        let result = match seen.iter().find(|s| s.host == host) {
            None => {
                screen.say(format!("  -        {}: its command `{}` is not here any more, so nothing was removed from it", host.name(), host.program()));
                Ok(())
            }
            Some(s) if foreign(s).is_some() => {
                screen.say(format!("  -        {}: left alone; the delphi plugin there is not the one setup added", host.name()));
                Ok(())
            }
            Some(s) => take_out(p, s).map(|()| screen.say(format!("  done     {}: removed the plugin", host.name()))),
        };
        match result {
            Ok(()) => {
                left.retain(|h| *h != host);
                if let Err(e) = p.set_recorded(&left) {
                    return fail(2, format!("setup --undo stopped: {e}"), "run it again");
                }
                done(&format!("{}-removed", host.id()));
            }
            Err(e) => {
                screen.say(format!("  FAILED   {}: {e}", host.name()));
                failed.push(host.name());
            }
        }
    }
    if !failed.is_empty() {
        return Outcome {
            code: 1,
            verdict: format!("the plugin is still in {}, so the program was kept for it", joined(&failed)),
            next: format!("run `{} setup --undo` again", if on_path(PROGRAM).is_some() { PROGRAM.to_string() } else { p.short(&p.command()) }),
            text: format!("Kept: {keeps}.\n"),
            data: json!({"windows": windows}),
            ..Default::default()
        };
    }
    let stays = {
        let _hold = wait::hold();
        remove_program(p, ours)
    };
    match stays {
        Err(e) => fail(2, format!("setup --undo stopped: {e}"), "correct that, then run `./delphi setup --undo` in the folder Delphi came in"),
        Ok(stays) => {
            screen.say("  done     removed the program and its command");
            for s in &stays {
                screen.say(format!("  -        left {}: setup did not make it", p.short(s)));
            }
            Outcome { verdict: "Delphi is taken out; the library and the settings are kept".into(), next: "nothing".into(), text: format!("Kept: {keeps}.\n"), data: json!({"library": library, "settings": p.config, "windows": windows}), ..Default::default() }
        }
    }
}

fn take_out(p: &Places, s: &Seen) -> Result<(), String> {
    let mut trouble = None;
    let listed = s.listed.as_ref().is_ok_and(|l| l.ours.is_some());
    for args in s.host.remove() {
        let said = run(&s.program, &args, b"", &format!("removing the plugin from {}", s.host.name()), host_limit(), &[])?;
        if !said.ok {
            trouble.get_or_insert(format!("`{}` said: {}", p.shown(s.host, &args), said.reason()));
        }
    }
    if list(s.host, &s.program)?.ours.is_some() {
        return Err(trouble.unwrap_or("it still lists the plugin".into()));
    }
    // Removing what an earlier stop had already removed, or never added, is refused by a host and does no harm.
    trouble.filter(|_| listed).map_or(Ok(()), Err)
}

/// Remove the links and every version. What setup did not make stays, and is returned.
fn remove_program(p: &Places, ours: bool) -> Result<Vec<PathBuf>, String> {
    let gone = |path: &Path, r: std::io::Result<()>| match r {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("cannot remove {}: {e}", p.short(path))),
        _ => Ok(()),
    };
    for name in ["current", "current.new", "previous", "previous.new"] {
        let link = p.programs().join(name);
        if std::fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink()) {
            gone(&link, std::fs::remove_file(&link))?;
        }
    }
    for entry in std::fs::read_dir(p.versions()).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) && (entry.file_name() == ".incoming" || entry.path().join(release::FILE).is_file()) {
            gone(&entry.path(), std::fs::remove_dir_all(entry.path()))?;
        }
    }
    for file in [p.record(), p.origin(), p.came_from(), p.unfinished(), p.lock_file()] {
        gone(&file, std::fs::remove_file(&file))?;
    }
    if ours {
        gone(&p.command(), std::fs::remove_file(p.command()))?;
    }
    let mut stays = Vec::new();
    for dir in [p.versions(), p.programs()] {
        let _ = std::fs::remove_file(dir.join(".DS_Store"));
        if std::fs::remove_dir(&dir).is_err() {
            stays.extend(std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|x| *x != p.versions()));
        }
    }
    Ok(stays)
}
