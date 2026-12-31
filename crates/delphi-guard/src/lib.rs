//! Local origin and the share check. Verified layer origins come from the layer loader.

pub use delphi_core::{secret, share_check};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    External,
    Agent,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::External => "external",
            Self::Agent => "agent",
        }
    }
}

/// GUARD-4. Only a readable file named by its plain relative path, spelled as on disk, can be more than `external`: `Sources/x.md` or
/// `pages/../sources/x.md` would otherwise slip past the folder test.
pub fn origin(root: &std::path::Path, rel: &str) -> Origin {
    let rel = rel.strip_prefix("./").unwrap_or(rel);
    if std::path::Path::new(rel).is_absolute() || rel.is_empty() {
        return Origin::External;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains('\\')) {
        return Origin::External;
    }
    let named_as_on_disk = root.canonicalize().is_ok_and(|root| root.join(rel).canonicalize().is_ok_and(|real| real == root.join(rel)));
    let path = root.join(rel);
    let folder = match parts.as_slice() {
        [top, _, kind, ..] if top.eq_ignore_ascii_case("projects") => *kind,
        [top, ..] => *top,
        [] => "",
    };
    let unreadable = !named_as_on_disk || !path.is_file() || std::fs::File::open(&path).is_err();
    if unreadable || ["sources", ".captures", "bundles"].iter().any(|f| folder.eq_ignore_ascii_case(f)) {
        Origin::External
    } else {
        Origin::Agent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        for rel in [
            "projects/unfiled/pages/plan.md",
            "projects/unfiled/sources/tide.md",
            "projects/brand-123456/sources/report.md",
            "projects/brand-123456/pages/notes.md",
            ".captures/ab.txt",
            "bundles/acme/x.md",
        ] {
            std::fs::create_dir_all(t.path().join(rel).parent().unwrap()).unwrap();
            std::fs::write(t.path().join(rel), "text").unwrap();
        }
        t
    }

    #[test]
    fn guard_4_origin_follows_the_folder() {
        let t = library();
        assert_eq!(origin(t.path(), "projects/unfiled/pages/plan.md"), Origin::Agent);
        assert_eq!(origin(t.path(), "./projects/unfiled/pages/plan.md"), Origin::Agent);
        assert_eq!(origin(t.path(), "projects/brand-123456/pages/notes.md"), Origin::Agent);
        for rel in [
            "projects/unfiled/sources/tide.md",
            "projects/brand-123456/sources/report.md",
            ".captures/ab.txt",
            "bundles/acme/x.md",
            "projects/unfiled/pages/none.md",
            "projects/unfiled/pages",
            "",
        ] {
            assert_eq!(origin(t.path(), rel), Origin::External, "{rel}");
        }
    }

    #[test]
    fn guard_4_projects_section_sources_are_external_and_private_has_no_special_case() {
        let t = library();
        for rel in ["private/sources/old.md", "private/pages/old.md"] {
            std::fs::create_dir_all(t.path().join(rel).parent().unwrap()).unwrap();
            std::fs::write(t.path().join(rel), "text").unwrap();
        }
        assert_eq!(origin(t.path(), "projects/brand-123456/sources/report.md"), Origin::External);
        assert_eq!(origin(t.path(), "private/sources/old.md"), Origin::Agent);
        assert_eq!(origin(t.path(), "private/pages/old.md"), Origin::Agent);
    }

    #[test]
    fn guard_4_a_path_not_spelled_as_on_disk_is_external() {
        let t = library();
        for rel in [
            "projects/unfiled/pages/../sources/tide.md",
            "projects/unfiled/Sources/tide.md",
            "projects/unfiled/SOURCES/tide.md",
            "projects/unfiled/Pages/plan.md",
            "projects/unfiled/pages/../pages/plan.md",
            ".//projects/unfiled/sources/tide.md",
            "projects//unfiled/sources/tide.md",
            "projects/./unfiled/sources/tide.md",
            "projects/unfiled/./sources/tide.md",
            "projects/unfiled/sources//tide.md",
            "projects\\unfiled\\sources\\tide.md",
            "projects/unfiled/pages//plan.md",
            "projects/./unfiled/pages/plan.md",
        ] {
            assert_eq!(origin(t.path(), rel), Origin::External, "{rel}");
        }
        assert_eq!(origin(t.path(), &t.path().join("projects/unfiled/pages/plan.md").to_string_lossy()), Origin::External, "an absolute path");
        std::fs::create_dir_all(t.path().join("x")).unwrap();
        std::fs::rename(t.path().join("projects/unfiled/sources"), t.path().join("x/s")).unwrap();
        std::fs::rename(t.path().join("x/s"), t.path().join("projects/unfiled/Sources")).unwrap();
        assert_eq!(origin(t.path(), "projects/unfiled/Sources/tide.md"), Origin::External, "a folder really named Sources");
    }

    #[cfg(unix)]
    #[test]
    fn guard_4_an_unreadable_file_and_a_link_are_external() {
        use std::os::unix::fs::PermissionsExt;
        let t = library();
        let page = t.path().join("projects/unfiled/pages/plan.md");
        std::os::unix::fs::symlink(t.path().join("projects/unfiled/sources/tide.md"), t.path().join("projects/unfiled/pages/link.md")).unwrap();
        assert_eq!(origin(t.path(), "projects/unfiled/pages/link.md"), Origin::External);
        std::fs::set_permissions(&page, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::File::open(&page).is_err() {
            assert_eq!(origin(t.path(), "projects/unfiled/pages/plan.md"), Origin::External);
        }
    }
}
