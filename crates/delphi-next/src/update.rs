//! `update` and `update --back` (HOST-19): change the installed version from a release folder the person names, or named last time.
//! It looks nowhere else and uses no network. `setup` changes versions through the same code: [`refuse_older`], [`guard`], [`switch`],
//! [`tell_new_version`] and [`finish`].

use crate::cli::{fail, Ctx, Outcome};
use crate::release::{self, Manifest, PROGRAM};
use crate::setup::{self, done, Host, Line, Places, Screen, Seen, UNTOUCHED};
use crate::wait;
use serde_json::json;
use std::cmp::Ordering;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a program may take to say its version.
const START: Duration = Duration::from_secs(10);
const NOTES: usize = 40;

/// What installs and updates keep beside `versions/` in the program folder.
impl Places {
    fn target(&self, link: &str) -> Option<String> {
        let name = std::fs::read_link(self.programs().join(link)).ok()?.file_name()?.to_str()?.to_string();
        self.versions().join(&name).is_dir().then_some(name)
    }
    /// The version in use, by its folder's name: `<version>-<first digits of the hash of its RELEASE.json>`.
    pub(crate) fn now(&self) -> Option<String> {
        self.target("current")
    }
    /// The version before. A stop between the two links leaves both on one version; the only other one there is then meant.
    pub(crate) fn before(&self) -> Option<String> {
        let now = self.now()?;
        self.target("previous").filter(|b| *b != now).or_else(|| {
            let mut others = self.kept().into_iter().filter(|v| *v != now);
            others.next().filter(|_| others.next().is_none())
        })
    }
    /// Every whole version folder.
    fn kept(&self) -> Vec<String> {
        std::fs::read_dir(self.versions()).into_iter().flatten().flatten().filter(|e| e.path().join(release::FILE).is_file()).filter_map(|e| e.file_name().into_string().ok()).filter(|n| n != ".incoming").collect()
    }
    /// The folder the last release came from: where `update` looks when none is named.
    pub(crate) fn came_from(&self) -> PathBuf {
        self.programs().join("came-from")
    }
    /// There while a change of version is not finished: `to <version>` or `back <version>`.
    pub(crate) fn unfinished(&self) -> PathBuf {
        self.programs().join("unfinished")
    }
    pub(crate) fn lock_file(&self) -> PathBuf {
        self.programs().join("lock")
    }
}

pub(crate) fn id_of(manifest: &Manifest, list: &[u8]) -> String {
    format!("{}-{}", manifest.version, &crate::library::sha256_hex(list)[..12])
}

pub(crate) fn version_of(id: &str) -> &str {
    id.rsplit_once('-').map_or(id, |(v, _)| v)
}

/// By number, part for part; `0.2.0-dev` comes before `0.2.0`.
fn compare(a: &str, b: &str) -> Ordering {
    let key = |v: &str| {
        let (numbers, rest) = v.split_once('-').unwrap_or((v, ""));
        (numbers.split('.').map(|n| n.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>(), rest.is_empty(), rest.to_string())
    };
    key(a).cmp(&key(b))
}

/// An older version never comes in as new, from `setup` or `update`: what it wrote may be read wrongly by the older one.
pub(crate) fn refuse_older(p: &Places, manifest: &Manifest) -> Result<(), (String, String)> {
    let Some(now) = p.now().filter(|now| compare(&manifest.version, version_of(now)) == Ordering::Less) else { return Ok(()) };
    let next = match p.before() {
        Some(b) => format!("to go back to {}, run `delphi update --back`", version_of(&b)),
        None => "keep the version you have; no earlier one is kept here to go back to".into(),
    };
    Err((format!("that folder holds version {}, older than {}, which is installed. {UNTOUCHED}", manifest.version, version_of(&now)), next))
}

/// One setup or update at a time. Taken after the yes; `seen` is the version in use when the plan was shown.
pub(crate) fn guard(p: &Places, seen: &Option<String>) -> Result<File, String> {
    let path = p.lock_file();
    std::fs::create_dir_all(p.programs()).map_err(|e| format!("{}: {e}", p.short(&p.programs())))?;
    let file = File::options().create(true).truncate(false).write(true).open(&path).map_err(|e| format!("{}: {e}", p.short(&path)))?;
    if !wait::lock(&file, "waiting for another setup or update to finish", Duration::from_secs(5)) {
        return Err("another setup or update is running, so this one changed nothing".into());
    }
    if p.now() != *seen {
        return Err("another setup or update has just changed the version, so this one changed nothing".into());
    }
    Ok(file)
}

/// Whether the program starts and is the one its list says.
fn starts(program: &Path, manifest: &Manifest) -> Result<(), String> {
    let said = setup::run(program, &["--version".to_string()], b"", "starting the new program", START, &[])?;
    match said.ok && said.out.contains(&manifest.version) && said.out.contains(&manifest.build) {
        true => Ok(()),
        false => Err(format!("asked for its version, it said: {}", said.reason())),
    }
}

/// Put version `id` in use, copied first when it comes `from` a folder, and start it. If it does not start, the version that was in
/// use is in use again. A version is whole before the one rename that changes to it.
pub(crate) fn switch(p: &Places, id: &str, from: Option<&Path>, manifest: &Manifest, how: &str) -> Result<(), String> {
    let io = |path: &Path, e: std::io::Error| format!("{}: {e}", p.short(path));
    let (current, previous, dest) = (p.current(), p.programs().join("previous"), p.versions().join(id));
    let (now, new) = (p.now(), !dest.exists());
    let changed = now.as_deref() != Some(id);
    if let Some(from) = from {
        let _step = wait::start("copying the program", None);
        std::fs::create_dir_all(p.versions()).map_err(|e| io(&p.versions(), e))?;
        if new {
            let arriving = p.versions().join(".incoming");
            if arriving.exists() {
                std::fs::remove_dir_all(&arriving).map_err(|e| io(&arriving, e))?;
            }
            release::copy(from, &arriving, manifest)?;
            done("staged");
            std::fs::rename(&arriving, &dest).map_err(|e| io(&dest, e))?;
        } else if from.canonicalize().ok() != dest.canonicalize().ok() {
            release::copy(from, &dest, manifest)?;
        }
    }
    done("copied");
    let _hold = wait::hold();
    let target = |id: &str| Path::new("versions").join(id);
    let was = [std::fs::read_link(&current).ok(), std::fs::read_link(&previous).ok()];
    if changed {
        crate::project::atomic_write(&p.unfinished(), format!("{how} {id}\n").as_bytes())?;
        if let Some(now) = &now {
            setup::point(&previous, &target(now)).map_err(|e| io(&previous, e))?;
        }
    }
    done("previous");
    setup::point(&current, &target(id)).map_err(|e| io(&current, e))?;
    done("current");
    let Err(why) = starts(&current.join(PROGRAM), manifest) else { return Ok(()) };
    if !changed {
        return Err(format!("the program does not start: {why}"));
    }
    for (link, was) in [&current, &previous].into_iter().zip(was) {
        match was {
            Some(was) => setup::point(link, &was).map_err(|e| io(link, e))?,
            None => drop(std::fs::remove_file(link)),
        }
    }
    let _ = std::fs::remove_file(p.unfinished());
    if new {
        let _ = std::fs::remove_dir_all(&dest);
    }
    let again = now.map_or("nothing is installed".into(), |n| format!("version {} is in use again, as before", version_of(&n)));
    Err(format!("the new program did not start ({why}), so {again}"))
}

/// The host's own steps after a change of version. Copilot reads the new files by itself.
fn steps(p: &Places, host: Host) -> Vec<Vec<String>> {
    match host {
        Host::Claude => vec![["plugin", "update", setup::PLUGIN].map(String::from).to_vec()],
        Host::Copilot => Vec::new(),
        Host::Antigravity => host.add(p),
    }
}

/// Tell Claude Code its new version number. It reads the new files either way, so a failure is only named.
pub(crate) fn tell_new_version(p: &Places, screen: Screen, s: &Seen) {
    for args in steps(p, Host::Claude).iter().filter(|_| s.host == Host::Claude) {
        let ok = setup::run(&s.program, args, b"", "telling Claude Code its new version", setup::host_limit(), &[]).is_ok_and(|said| said.ok);
        if ok {
            screen.say("  done     Claude Code: told its new version number");
        } else {
            screen.say(format!("  note     Claude Code reads the new version, but its own list may show the old number until you run: {}", p.shown(s.host, args)));
        }
    }
}

/// Remember the folder a release came from. The installed copy is no such place.
pub(crate) fn remember(p: &Places, place: &Path) -> Result<(), String> {
    if place.canonicalize().is_ok_and(|f| p.programs().canonicalize().is_ok_and(|own| f.starts_with(own))) {
        return Ok(());
    }
    crate::project::atomic_write(&p.came_from(), format!("{}\n", place.display()).as_bytes())
}

/// The change is complete: keep the version in use and the one before, and nothing older.
pub(crate) fn finish(p: &Places, screen: Screen) -> Result<(), String> {
    let (now, before) = (p.now(), p.before());
    // Which one is before is unclear only after a stop; then nothing is removed.
    let old: Vec<String> = p.kept().into_iter().filter(|v| before.is_some() && Some(v) != now.as_ref() && Some(v) != before.as_ref()).collect();
    let gone: Vec<&str> = old.iter().filter(|v| std::fs::remove_dir_all(p.versions().join(v)).is_ok()).map(|v| version_of(v)).collect();
    if !gone.is_empty() {
        screen.say(format!("  done     removed what is older than the version before: {}", gone.join(", ")));
    }
    match std::fs::remove_file(p.unfinished()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", p.short(&p.unfinished()))),
        _ => Ok(()),
    }
}

struct Arrival {
    folder: PathBuf,
    manifest: Manifest,
    id: String,
}

/// The release in `place`, or, when `place` holds release folders, the newest of them. Read, not yet verified.
fn find(place: &Path) -> Result<Option<Arrival>, String> {
    let read = |folder: PathBuf| -> Result<Arrival, String> {
        let list = std::fs::read(folder.join(release::FILE)).map_err(|e| e.to_string())?;
        let manifest = release::read(&folder)?;
        Ok(Arrival { id: id_of(&manifest, &list), folder, manifest })
    };
    if place.join(release::FILE).is_file() {
        return read(place.to_path_buf()).map(Some);
    }
    let entries = std::fs::read_dir(place).map_err(|e| e.to_string())?;
    let mut all: Vec<Arrival> = entries.flatten().map(|e| e.path()).filter(|f| f.join(release::FILE).is_file()).filter_map(|f| read(f).ok()).collect();
    let written = |a: &Arrival| a.folder.join(release::FILE).metadata().and_then(|m| m.modified()).ok();
    all.sort_by(|a, b| compare(&a.manifest.version, &b.manifest.version).then_with(|| a.manifest.date.cmp(&b.manifest.date)).then_with(|| written(a).cmp(&written(b))));
    Ok(all.pop())
}

/// The parts of CHANGES.md about versions after `installed`, as plain lines.
fn changes(folder: &Path, installed: &str) -> Vec<String> {
    let text = std::fs::read_to_string(folder.join("CHANGES.md")).unwrap_or_default();
    let mut newer = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        if let Some(version) = line.strip_prefix("## ") {
            newer = compare(version.trim(), installed) == Ordering::Greater;
        }
        if newer && !line.trim().is_empty() {
            lines.push(format!("  {}", line.trim_start_matches("## ").chars().filter(|c| !c.is_control()).collect::<String>()));
        }
    }
    if lines.len() > NOTES {
        let more = lines.len() - NOTES;
        lines.truncate(NOTES);
        lines.push(format!("  and {more} more lines in CHANGES.md there"));
    }
    lines
}

pub(crate) fn say_changes(screen: Screen, folder: &Path, installed: &str) {
    let lines = changes(folder, installed);
    if lines.is_empty() {
        screen.say("What changed: its CHANGES.md names nothing newer than what you have");
    } else {
        screen.say(format!("What changed:\n{}", lines.join("\n")));
    }
}

fn describe(folder: &Path, id: &str) -> String {
    release::read(folder).map_or(version_of(id).to_string(), |m| format!("{}, build {}, {}", m.version, m.build, m.date))
}

pub fn command(ctx: &Ctx) -> Outcome {
    if ctx.args.len() > 1 || (ctx.back && !ctx.args.is_empty()) {
        return fail(2, "usage: update [<folder>] [--yes] | update --back [--yes]", "run `delphi update --help`");
    }
    let p = match Places::new(ctx) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "open a new terminal window and try again"),
    };
    let Some(now) = p.now() else {
        return fail(2, "Delphi is not installed here, so there is nothing to update", "run `./delphi setup` in the folder Delphi came in");
    };
    let unfinished = std::fs::read_to_string(p.unfinished()).unwrap_or_default();
    let screen = Screen::new(ctx);
    if ctx.back { back(ctx, &p, screen, &now, unfinished.trim()) } else { forward(ctx, &p, screen, &now, unfinished.trim()) }
}

/// No release is signed yet (HOST-20): said wherever another version is about to be put in use.
pub(crate) const UNSIGNED: &str = "It is not signed: you are trusting where it came from.";

fn forward(ctx: &Ctx, p: &Places, screen: Screen, now: &str, unfinished: &str) -> Outcome {
    let have = format!("you have {}", describe(&p.current(), now));
    let named = ctx.args.first().map(|a| setup::typed(p, a));
    // An update stopped after its rename is finished from the version in use: the folder may be gone by now.
    let resume = named.is_none() && unfinished.ends_with(&format!(" {now}"));
    let place = match &named {
        None if resume => p.current(),
        Some(folder) => std::path::absolute(folder).unwrap_or(folder.clone()),
        None => match std::fs::read_to_string(p.came_from()) {
            Ok(t) if !t.trim().is_empty() => PathBuf::from(t.trim_end_matches('\n')),
            _ => return fail(2, format!("setup did not note where this version came from, so there is nowhere to look; {have}"), "run `delphi update <folder>` with the folder of the new version"),
        },
    };
    let shown = p.short(&place);
    let new = match find(&place) {
        Ok(Some(a)) => a,
        Ok(None) => return fail(2, format!("{shown} is not a release folder and holds none; {have}"), "run `delphi update <folder>` with the folder of the new version"),
        Err(e) => return fail(2, format!("cannot read {shown}: {e}; {have}"), "connect that place, or run `delphi update <folder>` with another one"),
    };
    let old = named.is_none() && compare(&new.manifest.version, version_of(now)).then_with(|| new.manifest.date.cmp(&release::read(&p.current()).map(|m| m.date).unwrap_or_default())) == Ordering::Less;
    if named.is_none() && !resume && (new.id == now || old) {
        return Outcome { verdict: format!("nothing newer in {shown}; {have}"), next: "run `delphi update <folder>` when you are given a new version".into(), word: Some("noted"), data: json!({"changed": false, "version": version_of(now)}), ..Default::default() };
    }
    if let Err((why, next)) = refuse_older(p, &new.manifest) {
        return fail(2, why, next);
    }
    let whole = {
        let _step = wait::start("checking the new version", None).kept(UNTOUCHED);
        release::verify(&new.folder).map_err(|f| format!("it is damaged: {}", f.join("; "))).and_then(|m| if m == new.manifest { starts(&new.folder.join(PROGRAM), &m).map_err(|e| format!("its program does not start: {e}")) } else { Err("it changed while it was read".into()) })
    };
    if let Err(e) = whole {
        return fail(2, format!("{} cannot be installed; {e}. {UNTOUCHED}", p.short(&new.folder)), "get that folder again, then run the same command");
    }
    let same = new.id == now;
    let place = (!resume).then_some(place.as_path());
    let text = if resume {
        "finish the update that was stopped".to_string()
    } else if same {
        "check the installed files against that folder and repair them if needed (it is the same build)".to_string()
    } else {
        "put the new version in use, and keep the one you have now beside it".to_string()
    };
    let head = || {
        screen.say(format!("Installed:  {}\nNew:        {}\nFrom:       {}\n{UNSIGNED}\n", describe(&p.current(), now), describe(&new.folder, &new.id), p.short(&new.folder)));
        if !same {
            say_changes(screen, &new.folder, version_of(now));
        }
    };
    let what = if same { format!("Delphi {} is in order", new.manifest.version) } else { format!("Delphi is updated from {} to {}", version_of(now), new.manifest.version) };
    let from = (!resume).then_some(new.folder.as_path());
    change(ctx, p, screen, &Change { now, id: &new.id, manifest: &new.manifest, from, place, how: "to", text: &text, what: &what }, &head)
}

fn back(ctx: &Ctx, p: &Places, screen: Screen, now: &str, unfinished: &str) -> Outcome {
    // Stopped after its rename: go on, and do not swap again.
    let resume = unfinished == format!("back {now}");
    let Some(id) = (if resume { Some(now.to_string()) } else { p.before() }) else {
        return fail(2, format!("no earlier version is kept here; you have {}", describe(&p.current(), now)), "run `delphi update <folder>` with the folder of the version you want");
    };
    let folder = p.versions().join(&id);
    let whole = {
        let _step = wait::start("checking the version before", None).kept(UNTOUCHED);
        release::verify(&folder).map_err(|f| f.join("; ")).and_then(|m| starts(&folder.join(PROGRAM), &m).map(|()| m))
    };
    let manifest = match whole {
        Ok(m) => m,
        Err(e) => return fail(2, format!("the version before, {}, is damaged: {e}. {UNTOUCHED}", version_of(&id)), "run `delphi update <folder>` with a whole folder"),
    };
    let text = if resume { "finish going back, which was stopped" } else { "put that version in use, and keep the one you have now beside it" };
    let head = || screen.say(format!("Installed:  {}\nBack to:    {}\n", describe(&p.current(), now), describe(&folder, &id)));
    let what = if resume { format!("Delphi {} is in use", manifest.version) } else { format!("Delphi is back from {} to {}", version_of(now), manifest.version) };
    change(ctx, p, screen, &Change { now, id: &id, manifest: &manifest, from: None, place: None, how: "back", text, what: &what }, &head)
}

struct Change<'a> {
    now: &'a str,
    id: &'a str,
    manifest: &'a Manifest,
    from: Option<&'a Path>,
    place: Option<&'a Path>,
    how: &'a str,
    text: &'a str,
    what: &'a str,
}

/// The plan, one yes, the change, each host's step, the check, and what open sessions need.
fn change(ctx: &Ctx, p: &Places, screen: Screen, c: &Change, head: &dyn Fn()) -> Outcome {
    let recorded = p.recorded();
    let seen = setup::look(|h| recorded.contains(&h));
    if wait::stopped() {
        return setup::stopped_outcome();
    }
    screen.say("Delphi update. Nothing changes until you say yes.\n");
    head();
    screen.say(format!("This will:\n  1. {}", c.text));
    for (n, s) in seen.iter().enumerate() {
        let what = match s.host {
            Host::Claude => "tell Claude Code its new version number",
            Host::Copilot => "leave Copilot CLI as it is: it reads the new files by itself",
            Host::Antigravity => "install the plugin in Antigravity again, because it keeps a copy",
        };
        let commands: String = steps(p, s.host).iter().map(|args| format!("\n       {}", p.shown(s.host, args))).collect();
        screen.say(format!("  {}. {what}{}{commands}", n + 2, if commands.is_empty() { "" } else { ":" }));
    }
    screen.say("Kept:       your library and your settings, untouched\n");
    if !ctx.yes {
        if !screen.person {
            return Outcome { verdict: "this is only the plan; nothing was changed".into(), next: "run the same command with --yes to do it, or in a terminal to be asked".into(), word: Some("noted"), data: json!({"changed": false}), ..Default::default() };
        }
        if screen.choose("Go ahead? [y = yes, n = no]", "yn", UNTOUCHED) == 'n' {
            return Outcome { verdict: "nothing was changed".into(), next: "nothing".into(), word: Some("noted"), ..Default::default() };
        }
        screen.say("");
    }
    let _guard = match guard(p, &Some(c.now.to_string())) {
        Ok(g) => g,
        Err(e) => return fail(2, e, "wait until it has finished, then run the same command again"),
    };
    if let Err(e) = switch(p, c.id, c.from, c.manifest, c.how) {
        return fail(2, e, "run `delphi setup --check` to see that all is well, and tell whoever gave you the new version");
    }
    screen.say(format!("  done     version {} is in use", c.manifest.version));
    if let Some(Err(e)) = c.place.map(|place| remember(p, place)) {
        screen.say(format!("  note     the folder it came from could not be noted: {e}"));
    }
    let mut troubles: Vec<(Host, String)> = Vec::new();
    for s in &seen {
        if wait::stopped() {
            return setup::stopped_outcome();
        }
        match s.host {
            Host::Claude => tell_new_version(p, screen, s),
            Host::Copilot => {}
            Host::Antigravity => match setup::add(p, s) {
                Ok(()) => screen.say("  done     Antigravity: installed the plugin again"),
                Err(e) => {
                    screen.say(format!("  FAILED   Antigravity: {e}"));
                    troubles.push((s.host, e));
                }
            },
        }
        done(&format!("{}-told", s.host.id()));
    }
    if let Err(e) = finish(p, screen) {
        return fail(2, format!("version {} is in use, but the update could not finish: {e}", c.manifest.version), "correct that, then run `delphi update` again");
    }
    screen.say("\nChecking the result:");
    let lines: Vec<Line> = setup::check_all(p, &recorded, &seen, &troubles);
    if wait::stopped() {
        return setup::stopped_outcome();
    }
    setup::show(screen, &lines);
    let mut out = setup::verdict(&lines, &recorded, c.what);
    out.text = open_sessions(&recorded);
    out
}

pub(crate) fn open_sessions(hosts: &[Host]) -> String {
    let mut text = "\nOpen sessions go on with the version they started with. Start new ones to use this one.\n".to_string();
    if hosts.contains(&Host::Claude) {
        text.push_str("In an open Claude Code session, typing /reload-plugins is enough.\n");
    }
    if hosts.contains(&Host::Antigravity) {
        text.push_str("For Antigravity, first run: agy server restart   (this ends what its open sessions are doing)\n");
    }
    text
}

/// One line for `status`: the version, its age and how to look for a newer one. From local files only.
pub fn status_line(ctx: &Ctx) -> String {
    let (own, _) = release::version();
    let own = own.trim_end().replacen(PROGRAM, "Delphi", 1);
    let installed = Places::new(ctx).ok().filter(|p| p.current().canonicalize().is_ok_and(|c| release::program_dir().is_ok_and(|d| d == c)));
    let age = installed.and_then(|p| std::fs::symlink_metadata(p.current()).ok()?.modified().ok()?.elapsed().ok());
    match age.map(|a| a.as_secs() / 86_400) {
        Some(days) => {
            let when = match days {
                0 => "installed today".to_string(),
                1 => "installed 1 day ago".to_string(),
                n => format!("installed {n} days ago"),
            };
            format!("Delphi {}, {when}. Look for a newer one: `delphi update`", env!("CARGO_PKG_VERSION"))
        }
        None => own,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_19_versions_compare_by_number_and_a_trial_comes_before_its_release() {
        for (a, b) in [("0.9.0", "0.10.0"), ("0.2.0-dev", "0.2.0"), ("1.0.0", "1.0.1"), ("0.1.9", "0.2.0-dev")] {
            assert_eq!((compare(a, b), compare(b, a), compare(a, a)), (Ordering::Less, Ordering::Greater, Ordering::Equal), "{a} {b}");
        }
        assert_eq!(version_of("0.2.0-dev-0123456789ab"), "0.2.0-dev");
    }
}
