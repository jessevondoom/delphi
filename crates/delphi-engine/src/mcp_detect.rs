//! `specs/062` §3.3.1 (amendment 062-A2) Rule 1, sources 3 to 5 and 7: which folder `delphi mcp` resolves its project from.
//!
//! Order: `--cwd`, then `DELPHI_PROJECT_DIR` (the flag wins), then the launch folder. Every source passes `scope::admit`. A named source
//! (flag or environment) that is refused does not fall through to the launch folder: it gives the home layer and a note that names the
//! source, never a project or a path (R8). The launch folder keeps today's behaviour: it is used as it is. The session pointer (sources 1
//! and 2) and the client's `roots` (source 6) are later parts of slice S13a and are not consulted here.

use crate::scope::{self, Admission, Candidate};
use std::path::{Path, PathBuf};

/// Which source decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Flag,
    Env,
    Launch,
}

impl Source {
    /// The fixed label of `specs/062` §3.3.1 Rule 5 for the `session_brief` line.
    pub fn label(self) -> &'static str {
        match self {
            Source::Flag => "flag",
            Source::Env => "env",
            Source::Launch => "launch-folder",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Source::Flag => "--cwd",
            Source::Env => "DELPHI_PROJECT_DIR",
            Source::Launch => "the launch folder",
        }
    }
}

/// What detection decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detected {
    pub source: Source,
    /// The folder the project is resolved from: the admitted folder, or `None` for the home layer after a refused named source.
    pub folder: Option<PathBuf>,
    pub admission: Admission,
}

impl Detected {
    /// A host-safe note, or `None` when nothing needs saying: it names the source and the reason code, never a project or a path.
    pub fn note(&self) -> Option<String> {
        match (&self.admission, self.source) {
            (Admission::Project(_), _) => None,
            (Admission::Home(r), Source::Launch) => self.folder.is_none().then(|| format!("{} was not used ({}): the home layer applies and no project is selected", Source::Launch.name(), r.code())),
            (Admission::Home(r), s) => Some(format!("{} was not used ({}): the home layer applies and no project is selected", s.name(), r.code())),
        }
    }

    /// The one-line source of the scope, for a status surface: names the source, never the project.
    pub fn source_line(&self) -> String {
        match &self.admission {
            Admission::Project(_) => format!("project chosen from {}", self.source.name()),
            Admission::Home(r) => format!("home layer ({}: {})", self.source.name(), r.code()),
        }
    }
}

/// Resolve sources 3, 4, 5 and 7. `flag` is `--cwd`'s value and `env` is `DELPHI_PROJECT_DIR`'s: `None` is absent, and `Some("")` is
/// supplied but empty, which is invalid (Rule 2), so it stops detection with the home layer and falls through to nothing.
pub fn detect(ws_dir: &Path, launch: &Path, flag: Option<&str>, env: Option<&str>) -> Detected {
    let named = flag.map(|s| (Source::Flag, s)).or_else(|| env.map(|s| (Source::Env, s)));
    if let Some((source, raw)) = named {
        // The folder applied is the one `admit` validated: the path is never canonicalized a second time.
        let (admission, folder) = scope::admit_checked(ws_dir, launch, Candidate::Folder(Path::new(raw)));
        return Detected { source, folder, admission };
    }
    let admission = scope::admit(ws_dir, launch, Candidate::Folder(launch));
    // The launch folder is kept as it is (today's behaviour): a held or unregistered launch folder resolves as it always did. A launch
    // path that is not valid UTF-8 is not bound: the daemon protocol carries a folder as text and would rewrite it into another spelling.
    Detected { source: Source::Launch, folder: launch.to_str().map(|_| launch.to_path_buf()), admission }
}

/// [`detect`] with the values as the operating system gives them. A value that is not valid UTF-8 is refused `not_admitted` before any
/// path lookup: it is never rewritten into a spelling that could match a registered folder.
pub fn detect_os(ws_dir: &Path, launch: &Path, flag: Option<&std::ffi::OsStr>, env: Option<&std::ffi::OsStr>) -> Detected {
    let named = flag.map(|s| (Source::Flag, s)).or_else(|| env.map(|s| (Source::Env, s)));
    if let Some((source, raw)) = named {
        if raw.to_str().is_none() {
            return Detected { source, folder: None, admission: Admission::Home(scope::Refusal::NotAdmitted) };
        }
    }
    detect(ws_dir, launch, flag.and_then(|s| s.to_str()), env.and_then(|s| s.to_str()))
}

/// What `delphi mcp --check` knows about the host's own variable (spec 062 §3.3.3 Rule 3): the variable `project_arg` names, if any, and
/// whether this terminal has it set. Only the name is ever printed, never a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostPass<'a> {
    pub var: Option<&'a str>,
    pub set_here: bool,
}

fn admission_word(a: &Admission) -> String {
    match a {
        Admission::Project(_) => "project".into(),
        Admission::Home(r) => format!("home ({})", r.code()),
    }
}

/// The `project:` block of `delphi mcp --check` (spec 062 §3.3.3 Rule 3), as lines. Diagnostic only. It calls [`detect`] (there is no second
/// resolver) and prints fixed labels and reason codes: never a project name, a project id or a path.
pub fn check_block(ws_dir: &Path, launch: &Path, flag: Option<&str>, env: Option<&str>, host: Option<HostPass<'_>>) -> Vec<String> {
    check_block_os(ws_dir, launch, flag.map(std::ffi::OsStr::new), env.map(std::ffi::OsStr::new), host, Some(ws_dir))
}

/// [`check_block`] over the values as the operating system gives them, as [`detect_os`] reads them at startup.
pub fn check_block_os(ws_dir: &Path, launch: &Path, flag: Option<&std::ffi::OsStr>, env: Option<&std::ffi::OsStr>, host: Option<HostPass<'_>>, hooks_ws: Option<&Path>) -> Vec<String> {
    let d = detect_os(ws_dir, launch, flag, env);
    let mut out = vec!["project:".to_string()];
    out.push(format!("  server: source {}; admission {}", d.source.label(), admission_word(&d.admission)));
    // Each source ranked below the winner that was supplied, with the code it would get by itself.
    let mut shadowed = Vec::new();
    if flag.is_some() {
        if let Some(e) = env {
            let own = detect_os(ws_dir, launch, Some(e), None);
            shadowed.push(format!("env ({})", admission_word(&own.admission)));
        }
    }
    if d.source != Source::Launch {
        shadowed.push(format!("launch-folder ({})", admission_word(&scope::admit(ws_dir, launch, Candidate::Folder(launch)))));
    }
    out.push(format!("  shadowed: {}", if shadowed.is_empty() { "none".to_string() } else { shadowed.join(", ") }));
    out.push("  roots: decided by the host at start; not checked here".into());
    out.push("  pointers: not built".into());
    match host {
        None => {}
        Some(HostPass { var: None, .. }) => out.push("  host passes: nothing".into()),
        Some(HostPass { var: Some(v), set_here }) => {
            out.push(format!("  host passes: --cwd from ${v} ({} in this terminal)", if set_here { "set" } else { "unset" }));
            if !set_here {
                out.push("  host context: unknown here".into());
            }
        }
    }
    // The hooks pick their own workspace from their stdin `cwd` (here, this terminal's folder; `hooks_ws` is that choice, made by the hook's own
    // selector) and resolve the project there. Identities are workspace-qualified: the same id in another workspace is another project.
    // The `default` project is the home layer's own.
    let hooks = hooks_ws.and_then(|hw| scope::resolve(hw, launch).project.filter(|p| *p != scope::ProjectId::default_project()).map(|p| (hw.to_path_buf(), p)));
    let server = match &d.admission {
        Admission::Project(p) => Some((ws_dir.to_path_buf(), p.clone())),
        Admission::Home(_) => None,
    };
    out.push(format!("  hooks: {}", if hooks.is_some() { "project" } else { "home" }));
    if hooks != server {
        out.push("  mismatch: the hooks and the server would resolve different projects".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scope::Refusal;

    /// A workspace `<home>/workspaces/w` with the projects `(id, root)` registered.
    fn fixture(roots: &[(&str, &Path)]) -> (tempfile::TempDir, PathBuf) {
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w");
        std::fs::create_dir_all(ws.join("local")).unwrap();
        let mut projects = serde_json::Map::new();
        for (id, root) in roots {
            std::fs::create_dir_all(root).unwrap();
            projects.insert((*id).into(), serde_json::json!({"project_id": id, "root": std::fs::canonicalize(root).unwrap(), "display_name": id}));
        }
        std::fs::write(ws.join("local/projects.json"), serde_json::json!({"schema": 1, "projects": projects}).to_string()).unwrap();
        (home, ws)
    }

    #[test]
    fn flag_beats_env_beats_launch() {
        let t = tempfile::tempdir().unwrap();
        let (a, b, c) = (t.path().join("a"), t.path().join("b"), t.path().join("c"));
        let (_h, ws) = fixture(&[("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &a), ("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", &b), ("cccccccccccccccccccccccccccccccc", &c)]);
        let d = detect(&ws, &c, Some(a.to_str().unwrap()), Some(b.to_str().unwrap()));
        assert_eq!((d.source, d.admission.clone()), (Source::Flag, Admission::Project(scope::ProjectId::parse("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap())));
        let d = detect(&ws, &c, None, Some(b.to_str().unwrap()));
        assert_eq!((d.source, d.admission.clone()), (Source::Env, Admission::Project(scope::ProjectId::parse("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb").unwrap())));
        let d = detect(&ws, &c, None, None);
        assert_eq!((d.source, d.admission.clone()), (Source::Launch, Admission::Project(scope::ProjectId::parse("cccccccccccccccccccccccccccccccc").unwrap())));
        assert_eq!(d.note(), None);
    }

    #[test]
    fn a_refused_named_source_does_not_fall_through_to_the_launch_folder() {
        let t = tempfile::tempdir().unwrap();
        let (a, outside) = (t.path().join("a"), t.path().join("outside"));
        std::fs::create_dir_all(&outside).unwrap();
        let (_h, ws) = fixture(&[("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &a)]);
        // The launch folder is a healthy project, yet the refused flag gives the home layer.
        let d = detect(&ws, &a, Some(outside.to_str().unwrap()), None);
        assert_eq!(d.admission, Admission::Home(Refusal::Unregistered));
        assert_eq!(d.folder, None);
        let note = d.note().unwrap();
        assert!(note.contains("--cwd") && note.contains("unregistered"), "{note}");
        assert!(!note.contains(outside.to_str().unwrap()) && !note.contains("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"), "R8: {note}");
        // A relative or missing path is refused too, and never replaced.
        assert_eq!(detect(&ws, &a, Some("rel/path"), None).admission, Admission::Home(Refusal::NotAdmitted));
        assert_eq!(detect(&ws, &a, None, Some("/no/such/dir/at/all")).admission, Admission::Home(Refusal::Stale));
        assert_eq!(detect(&ws, &a, None, Some("/no/such/dir/at/all")).source, Source::Env);
    }

    #[test]
    fn the_launch_folder_is_kept_as_it_is_even_outside_every_project() {
        let t = tempfile::tempdir().unwrap();
        let (a, outside) = (t.path().join("a"), t.path().join("outside"));
        std::fs::create_dir_all(&outside).unwrap();
        let (_h, ws) = fixture(&[("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &a)]);
        let d = detect(&ws, &outside, None, None);
        assert_eq!(d.admission, Admission::Home(Refusal::Unregistered));
        assert_eq!(d.folder.as_deref(), Some(outside.as_path()));
        assert_eq!(d.note(), None);
    }

    #[test]
    fn a_flag_names_a_private_project_from_elsewhere() {
        // Selection is separate from sharing: privacy is not an admission rule.
        let t = tempfile::tempdir().unwrap();
        let (a, other) = (t.path().join("a"), t.path().join("other"));
        std::fs::create_dir_all(&other).unwrap();
        let (_h, ws) = fixture(&[("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &a)]);
        let reg = ws.join("local/projects.json");
        let text = std::fs::read_to_string(&reg).unwrap().replace("\"display_name\"", "\"private\":true,\"display_name\"");
        std::fs::write(&reg, text).unwrap();
        let d = detect(&ws, &a, Some(a.to_str().unwrap()), None);
        assert_eq!(d.admission, Admission::Project(scope::ProjectId::parse(&"a".repeat(32)).unwrap()));
    }

    #[test]
    fn a_supplied_empty_value_is_invalid_and_stops_detection() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a"), t.path().join("b"));
        let (_h, ws) = fixture(&[(&"a".repeat(32), &a), (&"b".repeat(32), &b)]);
        // An empty `--cwd` does not fall through to the variable or the launch folder, both of which are healthy projects.
        let d = detect(&ws, &a, Some(""), Some(b.to_str().unwrap()));
        assert_eq!((d.source, d.folder.clone(), d.admission.clone()), (Source::Flag, None, Admission::Home(Refusal::NotAdmitted)));
        let d = detect(&ws, &a, None, Some(""));
        assert_eq!((d.source, d.folder.clone(), d.admission.clone()), (Source::Env, None, Admission::Home(Refusal::NotAdmitted)));
        assert!(d.note().unwrap().contains("DELPHI_PROJECT_DIR"));
    }

    #[test]
    fn a_refusal_is_home_only_when_the_delphi_home_is_inside_a_project_and_the_held_check_keeps_the_launch_folder() {
        let t = tempfile::tempdir().unwrap();
        let proj = t.path().join("proj");
        let aid = "a".repeat(32);
        let (_h, ws) = fixture(&[(&aid, &proj)]);
        // The workspace folder lies inside the registered project: resolving from it would select that project.
        let inside = proj.join("dhome/workspaces/w");
        std::fs::create_dir_all(inside.join("local")).unwrap();
        std::fs::copy(ws.join("local/projects.json"), inside.join("local/projects.json")).unwrap();
        assert_eq!(scope::resolve(&inside, &inside).project, Some(scope::ProjectId::parse(&aid).unwrap()), "the fixture would select the project");
        let d = detect(&inside, &proj, Some("/no/such/dir"), None);
        let s = crate::mcp_host::Server::new(&inside).with_detected(&inside, &proj, &d);
        assert_eq!(s.project_description_for_tests().unwrap(), "no registered project contains this folder (home layer only)");
        // A held launch folder stays what the held check reads, and a healthy named candidate is refused `launch_held`.
        let held = t.path().join("held");
        std::fs::create_dir_all(&held).unwrap();
        delphi_core::project_marker::write(&proj, &aid).unwrap();
        delphi_core::project_marker::write(&held, &aid).unwrap();
        let d = detect(&ws, &held, Some(proj.to_str().unwrap()), None);
        assert_eq!(d.admission, Admission::Home(Refusal::LaunchHeld));
        let s = crate::mcp_host::Server::new(&ws).with_detected(&ws, &held, &d);
        assert!(s.held_line_for_tests().is_some(), "the held launch folder is still what the held check reads");
    }

    #[cfg(unix)]
    #[test]
    fn a_value_that_is_not_valid_utf8_is_refused_before_any_path_lookup() {
        use std::os::unix::ffi::OsStrExt;
        let t = tempfile::tempdir().unwrap();
        // A registered folder whose name holds U+FFFD: the lossy spelling of the bytes below.
        let lookalike = t.path().join("p\u{FFFD}");
        let (_h, ws) = fixture(&[("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &lookalike)]);
        let mut bytes = t.path().as_os_str().as_bytes().to_vec();
        bytes.extend_from_slice(b"/p\xFF");
        let raw = std::ffi::OsStr::from_bytes(&bytes);
        assert_eq!(detect(&ws, t.path(), None, Some(raw.to_string_lossy().as_ref())).admission, Admission::Project(scope::ProjectId::parse("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap()), "the fixture: the lossy spelling would match");
        for (flag, env, source) in [(Some(raw), None, Source::Flag), (None, Some(raw), Source::Env)] {
            let d = detect_os(&ws, t.path(), flag, env);
            assert_eq!((d.source, d.admission.clone(), d.folder.clone()), (source, Admission::Home(Refusal::NotAdmitted), None));
        }
        // A valid value passes through unchanged.
        let ok = detect_os(&ws, t.path(), None, Some(lookalike.as_os_str()));
        assert!(matches!(ok.admission, Admission::Project(_)));
    }

    #[cfg(unix)]
    #[test]
    fn a_launch_path_that_is_not_valid_utf8_is_not_bound() {
        use std::os::unix::ffi::OsStrExt;
        let t = tempfile::tempdir().unwrap();
        let (_h, ws) = fixture(&[]);
        let mut bytes = t.path().as_os_str().as_bytes().to_vec();
        bytes.extend_from_slice(b"/launch\xFF");
        let launch = PathBuf::from(std::ffi::OsStr::from_bytes(&bytes));
        let d = detect(&ws, &launch, None, None);
        assert_eq!((d.source, d.folder.clone()), (Source::Launch, None));
        assert!(d.note().unwrap().contains("the launch folder was not used"), "{:?}", d.note());
        let s = crate::mcp_host::Server::new(&ws).with_detected(&ws, &launch, &d);
        assert!(s.link_for_tests().is_none(), "no daemon link carries the lossy spelling");
        assert_eq!(s.project_description_for_tests().unwrap(), "no registered project contains this folder (home layer only)");
        // A valid launch path is bound as before.
        assert_eq!(detect(&ws, t.path(), None, None).folder.as_deref(), Some(t.path()));
    }

    #[test]
    fn the_folder_applied_is_the_one_admit_validated() {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a");
        let (_h, ws) = fixture(&[("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &a)]);
        let link = t.path().join("link");
        std::os::unix::fs::symlink(&a, &link).unwrap();
        let (adm, folder) = scope::admit_checked(&ws, t.path(), Candidate::Folder(&link));
        assert!(matches!(adm, Admission::Project(_)));
        assert_eq!(folder.as_deref(), Some(std::fs::canonicalize(&a).unwrap().as_path()), "admit returns the canonical folder");
        // Detection applies exactly that result, not a spelling of its own.
        let d = detect(&ws, t.path(), Some(link.to_str().unwrap()), None);
        assert_eq!(d.folder, folder);
        // A refusal carries no folder.
        assert_eq!(scope::admit_checked(&ws, t.path(), Candidate::Folder(t.path())).1, None);
    }

    const PA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const PB: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn block(ws: &Path, launch: &Path, flag: Option<&str>, env: Option<&str>) -> Vec<String> {
        check_block(ws, launch, flag, env, None)
    }

    /// AC-A5-3: the block's source and admission are `detect`'s for the same inputs.
    #[test]
    fn a5_check_equals_server_resolution() {
        let t = tempfile::tempdir().unwrap();
        let (a, b, out) = (t.path().join("a"), t.path().join("b"), t.path().join("out"));
        std::fs::create_dir_all(&out).unwrap();
        let (_h, ws) = fixture(&[(PA, &a), (PB, &b)]);
        let (sa, sb, so) = (a.to_str().unwrap(), b.to_str().unwrap(), out.to_str().unwrap());
        for (launch, flag, env) in [(&a, None, None), (&a, Some(sb), None), (&a, None, Some(sb)), (&a, Some(sa), Some(sb)), (&a, Some(so), None), (&a, None, Some(so)), (&out, None, None), (&a, Some("rel"), None), (&a, Some(so), Some(sa))] {
            let d = detect(&ws, launch, flag, env);
            let lines = block(&ws, launch, flag, env);
            let want = format!("  server: source {}; admission {}", d.source.label(), admission_word(&d.admission));
            assert!(lines.contains(&want), "{want} in {lines:?}");
        }
        // Launch folder in a project; flag beats env; a refused env value gives home with its code and no fall-through.
        assert!(block(&ws, &a, None, None).contains(&"  server: source launch-folder; admission project".to_string()));
        let l = block(&ws, &a, Some(sa), Some(sb));
        assert!(l.contains(&"  server: source flag; admission project".to_string()) && l.contains(&"  shadowed: env (project), launch-folder (project)".to_string()), "{l:?}");
        let l = block(&ws, &a, None, Some(so));
        assert!(l.contains(&"  server: source env; admission home (unregistered)".to_string()) && l.contains(&"  shadowed: launch-folder (project)".to_string()), "{l:?}");
    }

    /// AC-A5-4 (engine part): sentinel names and paths never appear in the block.
    #[test]
    fn a5_check_project_block_prints_no_name_or_path() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("SENTINEL_PATH_A"), t.path().join("SENTINEL_PATH_B"));
        let (_h, ws) = fixture(&[(PA, &a), (PB, &b)]);
        for (flag, env) in [(None, None), (Some(b.to_str().unwrap()), None), (None, Some(b.to_str().unwrap())), (Some("/SENTINEL_PATH_X"), Some("/SENTINEL_PATH_Y"))] {
            let text = check_block(&ws, &a, flag, env, Some(HostPass { var: Some("COPILOT_PROJECT_DIR"), set_here: true })).join("\n");
            for bad in ["SENTINEL", PA, PB, t.path().to_str().unwrap()] {
                assert!(!text.contains(bad), "{bad} in {text}");
            }
        }
    }

    /// AC-A5-6 (engine part): a hooks folder and a server resolution that differ print the mismatch line.
    #[test]
    fn a5_check_reports_hooks_mismatch() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a"), t.path().join("b"));
        let (_h, ws) = fixture(&[(PA, &a), (PB, &b)]);
        let line = "  mismatch: the hooks and the server would resolve different projects";
        assert!(!block(&ws, &a, None, None).contains(&line.to_string()));
        assert!(!block(&ws, &a, Some(a.to_str().unwrap()), None).contains(&line.to_string()));
        assert!(block(&ws, &a, None, Some(b.to_str().unwrap())).contains(&line.to_string()));
        assert!(block(&ws, &a, Some(b.to_str().unwrap()), None).contains(&line.to_string()));
    }

    #[test]
    fn a5_check_host_lines() {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a");
        let (_h, ws) = fixture(&[(PA, &a)]);
        let l = check_block(&ws, &a, None, None, Some(HostPass { var: None, set_here: false }));
        assert!(l.contains(&"  host passes: nothing".to_string()) && l.contains(&"  roots: decided by the host at start; not checked here".to_string()) && l.contains(&"  pointers: not built".to_string()));
        let l = check_block(&ws, &a, None, None, Some(HostPass { var: Some("COPILOT_PROJECT_DIR"), set_here: false }));
        assert!(l.contains(&"  host passes: --cwd from $COPILOT_PROJECT_DIR (unset in this terminal)".to_string()) && l.contains(&"  host context: unknown here".to_string()), "{l:?}");
    }
}
