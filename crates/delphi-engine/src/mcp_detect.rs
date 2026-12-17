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
            (Admission::Home(_), Source::Launch) => None,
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

/// Resolve sources 3, 4, 5 and 7. `flag` is `--cwd`'s value and `env` is `DELPHI_PROJECT_DIR`'s; an empty value is treated as unset.
pub fn detect(ws_dir: &Path, launch: &Path, flag: Option<&str>, env: Option<&str>) -> Detected {
    let named = flag.filter(|s| !s.is_empty()).map(|s| (Source::Flag, s)).or_else(|| env.filter(|s| !s.is_empty()).map(|s| (Source::Env, s)));
    if let Some((source, raw)) = named {
        let p = PathBuf::from(raw);
        let admission = scope::admit(ws_dir, launch, Candidate::Folder(&p));
        let folder = matches!(admission, Admission::Project(_)).then(|| std::fs::canonicalize(&p).unwrap_or(p));
        return Detected { source, folder, admission };
    }
    let admission = scope::admit(ws_dir, launch, Candidate::Folder(launch));
    // The launch folder is kept as it is (today's behaviour): a held or unregistered launch folder resolves as it always did.
    Detected { source: Source::Launch, folder: Some(launch.to_path_buf()), admission }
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
        let d = detect(&ws, &c, Some(""), Some(""));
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
        let d = detect(&ws, &other, Some(a.to_str().unwrap()), None);
        assert_eq!(d.admission, Admission::Project(scope::ProjectId::parse("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap()));
    }
}
