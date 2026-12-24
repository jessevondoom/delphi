//! Spec 074 C1 and C2: `delphi connect claude-code [--dry-run | --status | --remove]`. `--dry-run` and `--status` execute nothing and write nothing,
//! and never runs the host CLI (not even `--version`). The execution path (C2) is in `connect_run`.

use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use delphi_engine::{mcp_check, path_trust};

use crate::connect_run;

/// The marketplace repository this build installs from by default (spec 074 §11): Delphi's own, or a fork's when it was built
/// with `DELPHI_MARKETPLACE_REPO`.
pub const SOURCE: &str = delphi_engine::mcp_hosts::MARKETPLACE_REPO;
/// Where a template's add row takes the source the operator consented to.
const SOURCE_SLOT: &str = "{source}";
/// Spec 074 §10.4: the branch a host follows by default.
pub const CHANNEL: &str = delphi_engine::mcp_hosts::CHANNEL;

/// The marketplace a connect installs from, or expects the host to have: a GitHub repository and, optionally, a branch.
/// It comes from this build's default, from `--source` typed on the command line, or from the record of an earlier connect.
/// Never from the environment or a file an agent could write (spec 074 §11 item 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub repo: String,
    pub reference: Option<String>,
}

impl Default for Source {
    fn default() -> Self {
        // This build's repository at the release channel.
        Source { repo: SOURCE.to_string(), reference: Some(CHANNEL.to_string()) }
    }
}

impl Source {
    pub fn parse(s: &str) -> Result<Source, String> {
        delphi_engine::mcp_hosts::parse_source(s).map(|(repo, reference)| Source { repo, reference })
    }

    /// The one argv element a host is given: `owner/repo` or `owner/repo#branch`.
    pub fn arg(&self) -> String {
        match &self.reference {
            Some(r) => format!("{}#{r}", self.repo),
            None => self.repo.clone(),
        }
    }

    /// Whether this is the repository the build installs from by default.
    pub fn is_builtin(&self) -> bool {
        self.repo == SOURCE
    }
}
const MAX_EXE: u64 = 1024 * 1024 * 1024;

/// One host's fixed commands (spec 074 C3 table). Every element is a constant: nothing from the operator, an agent, the environment or a file.
pub struct Template {
    pub host: &'static str,
    pub exe: &'static str,
    pub id: &'static str,
    /// The host version the add and remove rows were run on.
    pub proven_on: &'static str,
    /// The host version the update rows were run on (spec 074 §10.5): its own proof, not the add row's.
    pub proven_update: &'static str,
    pub dirs: &'static [&'static str],
    pub add: [&'static [&'static str]; 2],
    pub remove: [&'static [&'static str]; 2],
    /// Spec 074 §10.2: the host's own update of an installed plugin. Empty for a host with no proven row.
    pub update: &'static [&'static [&'static str]],
    pub writes: &'static str,
    pub manual_remove: &'static str,
    pub manual_update: &'static str,
    /// Spec 074-A1 (b): whether the plugin files the host's own command produces become a delivery input (by verification
    /// against the release's payload) or not. `None` until the spec names the host: removal stays narrowed to the old manifest.
    pub delivery_input: DeliveryInput,
}

/// Spec 074-A1 (b): the host table's `delivery_input`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryInput {
    /// The host's own plugin files are never a delivery input; nothing about the update changes.
    None,
    /// `release-payload`: under the `connections` lock and before the host command, the verified plugin tree is snapshotted and
    /// every operator edit copied durably; after it, the files that equal the release's expected payload enter a new verified
    /// delivery manifest (`delphi_engine::host_payload`).
    ReleasePayload,
}

mod release_payload {
    include!(concat!(env!("OUT_DIR"), "/release_payload.rs"));
}

/// The release's expected plugin payload for `host` (path and sha256 of every file), from the checked-in plugin tree this release
/// ships, hashed at build time. The marketplace hosts install the one tree the `delphi` marketplace publishes; a host with no tree
/// (a file host, whose files Delphi writes itself) has no expected payload.
pub fn release_payload(host: &str) -> Option<&'static [(&'static str, &'static str)]> {
    let tree = match host {
        "claude-code" | "copilot" | "codex" => "claude-code",
        _ => return None,
    };
    release_payload::RELEASE_PAYLOAD.iter().find(|(name, _)| *name == tree).map(|(_, files)| *files)
}

/// The folder the host's own command writes the plugin into, relative to the home folder (which anchors it: every component below
/// is opened with no-follow), where it is a fixed path: Copilot's installed copy. `None` where the folder is versioned by the host
/// (Claude Code's and Codex's caches name the release), so no fixed root is known.
pub fn plugin_root(host: &str) -> Option<&'static str> {
    (host == "copilot").then_some(".copilot/installed-plugins/delphi/delphi")
}

/// The generator of the release's expected payload, shared with `build.rs`, so its refusals are tested here.
#[cfg(test)]
#[path = "../build_payload.rs"]
pub(crate) mod build_payload;

#[cfg(test)]
mod payload_list_tests {
    use super::build_payload::{membership, parse, pin, table, LIST, TREES};
    use std::path::Path;

    fn repo() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
    }

    fn table_at(root: &Path, list: &str) -> Result<String, String> {
        table(&pin(root).unwrap(), root, &parse(list)?, &mut |_| {})
    }

    /// The compiled table is exactly the checked-in list, hashed as the build hashes it. That the list names exactly the tracked
    /// files of each shipped tree is `tests/release_payload_list.rs`.
    #[test]
    fn the_compiled_table_is_exactly_the_list_hashed_as_the_build_hashes_it() {
        let list = parse(&std::fs::read_to_string(repo().join(LIST)).unwrap()).unwrap();
        let compiled = super::release_payload("claude-code").unwrap();
        let mut names: Vec<&str> = compiled.iter().map(|(p, _)| *p).collect();
        names.sort_unstable();
        let mut want: Vec<&str> = list.iter().map(|(_, p)| p.as_str()).collect();
        want.sort_unstable();
        assert_eq!(names, want);
        let generated = table(&pin(repo()).unwrap(), repo(), &list, &mut |_| {}).unwrap();
        for (p, sha) in compiled {
            assert!(generated.contains(&format!("({p:?}, {sha:?})")), "{p}");
        }
    }

    fn tree_with(files: &[(&str, &[u8])]) -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        for (p, b) in files {
            let f = t.path().join(TREES[0].1).join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, b).unwrap();
        }
        t
    }

    #[test]
    fn a_file_on_disk_that_the_list_does_not_name_never_enters_the_table() {
        let t = tree_with(&[("a.md", b"a"), (".DS_Store", b"junk"), ("agents/x.md~", b"backup")]);
        let out = table_at(t.path(), "claude-code a.md\n").unwrap();
        assert!(out.contains("\"a.md\"") && !out.contains("DS_Store") && !out.contains("x.md~"), "{out}");
    }

    /// Round 2 P2 2: membership is exact both ways, and a configured tree with no listed file is refused (an empty table would
    /// make every host file unverifiable).
    #[test]
    fn membership_is_exact_and_an_empty_tree_is_refused() {
        let dir = TREES[0].1;
        let list = parse("claude-code a.md\nclaude-code sub/b.md\n").unwrap();
        let tracked = |names: &[&str]| names.iter().map(|n| format!("{dir}/{n}")).collect::<Vec<_>>();
        assert!(membership(&list, "claude-code", &tracked(&["a.md", "sub/b.md"])).is_ok());
        let e = membership(&list, "claude-code", &tracked(&["a.md", "sub/b.md", "c.md"])).unwrap_err();
        assert!(e.contains("c.md"), "tracked but unlisted is named: {e}");
        let e = membership(&list, "claude-code", &tracked(&["a.md"])).unwrap_err();
        assert!(e.contains("sub/b.md"), "listed but untracked is named: {e}");
        assert!(membership(&list, "claude-code", &["elsewhere/a.md".to_string()]).is_err());
        let t = tree_with(&[("a.md", b"a")]);
        assert!(table_at(t.path(), "# nothing\n").unwrap_err().contains("names no file"));
    }

    #[test]
    fn the_list_refuses_what_is_not_a_plain_listed_regular_file() {
        for bad in ["other a.md", "claude-code ../a.md", "claude-code /a.md", "claude-code a//b", "claude-code a/", "claude-code", "claude-code a.md\nclaude-code a.md"] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
        assert_eq!(parse("# c\n\nclaude-code a.md\n").unwrap(), vec![("claude-code".to_string(), "a.md".to_string())]);
        let t = tree_with(&[("a.md", b"a")]);
        let dir = t.path().join(TREES[0].1);
        assert!(table_at(t.path(), "claude-code missing.md").is_err(), "a missing file");
        std::os::unix::fs::symlink(dir.join("a.md"), dir.join("link.md")).unwrap();
        assert!(table_at(t.path(), "claude-code link.md").is_err(), "a link");
        std::fs::create_dir(dir.join("sub")).unwrap();
        assert!(table_at(t.path(), "claude-code sub").is_err(), "a folder");
        std::fs::write(dir.join("sub/b.md"), b"b").unwrap();
        std::os::unix::fs::symlink(dir.join("sub"), dir.join("lsub")).unwrap();
        assert!(table_at(t.path(), "claude-code lsub/b.md").is_err(), "a link on the way");
        let fifo = std::ffi::CString::new(dir.join("pipe").as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: a valid NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        assert!(table_at(t.path(), "claude-code pipe").is_err(), "a FIFO is refused without blocking");
        assert!(table_at(t.path(), "claude-code sub/b.md").is_ok());
    }

    /// Round 2 P2 1: everything is read below the pinned root, so a root path relinked after the pin reads nothing of the new target.
    #[test]
    fn the_table_is_read_from_the_pinned_root() {
        let t = tree_with(&[("a.md", b"a")]);
        let other = tree_with(&[("a.md", b"evil")]);
        let link_dir = tempfile::tempdir().unwrap();
        let link = link_dir.path().join("repo");
        std::os::unix::fs::symlink(t.path(), &link).unwrap();
        let pinned = pin(&link).unwrap();
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(other.path(), &link).unwrap();
        let out = table(&pinned, &link, &parse("claude-code a.md").unwrap(), &mut |_| {}).unwrap();
        let sha_a = "ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb";
        assert!(out.contains(sha_a), "hashed the pinned tree's bytes: {out}");
    }
}

pub const TEMPLATES: [Template; 2] = [
    Template {
        host: "claude-code",
        exe: "claude",
        // v2: the update row was added (spec 074 §10.2). v3: the add row names the release channel (§10.4). An audit line
        // tells the sets of rows apart.
        id: "claude-v3",
        proven_on: "Claude Code 2.1.325",
        proven_update: "Claude Code 2.1.325",
        dirs: &[".local/bin", ".claude/local", "/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"],
        add: [&["plugin", "marketplace", "add", SOURCE_SLOT], &["plugin", "install", "delphi@delphi"]],
        remove: [&["plugin", "uninstall", "delphi@delphi"], &["plugin", "marketplace", "remove", "delphi"]],
        writes: "~/.claude/plugins/ (marketplace and plugin files), ~/.claude/settings.json (enabledPlugins, extraKnownMarketplaces)",
        manual_remove: "claude plugin uninstall delphi@delphi && claude plugin marketplace remove delphi",
        // Proven on Claude Code 2.1.325 to refresh a stale marketplace clone by itself (spec 074 §10.5).
        update: &[&["plugin", "update", "delphi@delphi"]],
        manual_update: "claude plugin update delphi@delphi",
        delivery_input: DeliveryInput::None,
    },
    Template {
        host: "copilot",
        exe: "copilot",
        id: "copilot-v3",
        proven_on: "Copilot CLI 1.0.111",
        proven_update: "Copilot CLI 1.0.111",
        dirs: &[".local/bin", "/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"],
        add: [&["plugin", "marketplace", "add", SOURCE_SLOT], &["plugin", "install", "delphi@delphi"]],
        remove: [&["plugin", "uninstall", "delphi@delphi"], &["plugin", "marketplace", "remove", "delphi"]],
        writes: "~/.copilot/ (settings.json: enabledPlugins, extraKnownMarketplaces; installed-plugins/)",
        manual_remove: "copilot plugin uninstall delphi@delphi && copilot plugin marketplace remove delphi",
        // Both proven to run on Copilot CLI 1.0.111; whether the second refreshes the catalog alone was not established.
        update: &[&["plugin", "marketplace", "update", "delphi"], &["plugin", "update", "delphi@delphi"]],
        manual_update: "copilot plugin marketplace update delphi && copilot plugin update delphi@delphi",
        delivery_input: DeliveryInput::None,
    },
];

/// Spec 074 §12.2 (U3b): Codex's update row, and only that. It is not in [`TEMPLATES`], so `delphi connect codex` keeps writing
/// Delphi's own files (spec 110) and only `--update` uses it. Its add and remove rows are the commands an operator would type by
/// hand and are never run by connect.
pub const CODEX_UPDATE_TEMPLATE: Template = Template {
    host: "codex",
    exe: "codex",
    id: "codex-v1",
    proven_on: "Codex CLI 0.166.0",
    // §12.6: it refreshed the snapshot and the installed plugin together, followed a branch moved under an unchanged ref, and left a
    // second marketplace alone.
    proven_update: "Codex CLI 0.166.0",
    dirs: &[".local/bin", "/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"],
    add: [&["plugin", "marketplace", "add", SOURCE_SLOT], &["plugin", "add", "delphi@delphi"]],
    remove: [&["plugin", "remove", "delphi@delphi"], &["plugin", "marketplace", "remove", "delphi"]],
    update: &[&["plugin", "marketplace", "upgrade", "delphi"]],
    writes: "Codex's folder (CODEX_HOME, else ~/.codex): its marketplace snapshot under .tmp/marketplaces/delphi/ and the plugin cache under plugins/cache/delphi/",
    manual_remove: "codex plugin remove delphi@delphi && codex plugin marketplace remove delphi",
    manual_update: delphi_engine::mcp_check::CODEX_UPDATE,
    delivery_input: DeliveryInput::None,
};

/// The template `delphi connect <host> --update` uses: a host's full template, or Codex's update row.
pub fn update_template(host: &str) -> Option<&'static Template> {
    template(host).or_else(|| (host == "codex").then_some(&CODEX_UPDATE_TEMPLATE))
}

impl Template {
    /// The two commands an operator would type to do by hand what an add does, for `source`.
    pub fn manual_add(&self, source: &Source) -> String {
        if self.host == "codex" {
            let reference = source.reference.as_deref().map(|r| format!(" --ref {r}")).unwrap_or_default();
            return format!("codex plugin marketplace add {}{reference} && codex plugin add delphi@delphi", source.repo);
        }
        format!("{} plugin marketplace add {} && {} plugin install delphi@delphi", self.exe, source.arg(), self.exe)
    }
}

pub fn template(host: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.host == host)
}

/// A host CLI found in a fixed directory, resolved and checked.
#[derive(Debug, PartialEq, Eq)]
pub struct HostExe {
    pub listed: PathBuf,
    pub canonical: PathBuf,
    pub uid: u32,
    pub mode: u32,
    pub sha256: String,
    /// The folders above it that pass only because the macOS `admin` group may write them (spec 074 §13.2), each a caution.
    pub admin_writable: Vec<PathBuf>,
}

/// Replace every control character so a path or value cannot forge a line of the plan or move the cursor.
pub fn sanitize(s: &str) -> String {
    s.chars().flat_map(|c| if c.is_control() { c.escape_default().collect::<Vec<_>>() } else { vec![c] }).collect()
}

/// The fixed directories searched for the host CLI, in order (relative entries are under `home`). The operator's `PATH` is never a source.
pub fn search_dirs(t: &Template, home: &Path) -> Vec<PathBuf> {
    t.dirs.iter().map(|d| if d.starts_with('/') { PathBuf::from(d) } else { home.join(d) }).collect()
}

/// Every component of `canonical` must be owned by the user or root and not writable by group or others, and the file regular and
/// executable. On macOS a component only the local `admin` group may write passes (spec 074 §13.2); those are returned, so the
/// plan can name each as a caution before consent.
fn path_is_safe(canonical: &Path, floor: Option<&Path>) -> Result<Vec<PathBuf>, String> {
    path_is_safe_with(canonical, floor, &path_trust::Probes::host())
}

/// [`path_is_safe`] with the group lookup and the ACL probe given (tests inject them; spec 074 AC-U3e-3, -4).
fn path_is_safe_with(canonical: &Path, floor: Option<&Path>, probes: &path_trust::Probes) -> Result<Vec<PathBuf>, String> {
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    let mut admin = Vec::new();
    let mut cur = Some(canonical);
    while let Some(p) = cur {
        if Some(p) == floor {
            break;
        }
        let m = std::fs::symlink_metadata(p).map_err(|_| format!("{} cannot be inspected", sanitize(&p.display().to_string())))?;
        if m.file_type().is_symlink() {
            return Err(format!("{} is a symlink after resolution", sanitize(&p.display().to_string())));
        }
        if m.uid() != me && m.uid() != 0 {
            return Err(format!("{} is owned by another user", sanitize(&p.display().to_string())));
        }
        match path_trust::write_check(p, m.mode(), m.gid(), probes) {
            path_trust::Write::Safe => {}
            path_trust::Write::Admin => admin.push(p.to_path_buf()),
            path_trust::Write::Unsafe => return Err(format!("{} is writable by group or others, {}", sanitize(&p.display().to_string()), path_trust::CURE)),
        }
        cur = p.parent().filter(|q| !q.as_os_str().is_empty());
    }
    Ok(admin)
}

/// The plan's caution lines for the host CLI (spec 074 §13.2): one per folder passed only because the `admin` group may write it.
pub fn caution_lines(exe: &HostExe) -> String {
    exe.admin_writable.iter().map(|p| format!("caution: {}.\n", sanitize(&path_trust::admin_caution(p)))).collect()
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC).open(path).map_err(|_| "the host CLI cannot be opened".to_string())?;
    let m = f.metadata().map_err(|_| "the host CLI cannot be inspected".to_string())?;
    if !m.is_file() || m.len() > MAX_EXE {
        return Err("the host CLI is not a regular file of a sane size".into());
    }
    let mut h = Sha256::new();
    let mut f = f.take(MAX_EXE);
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|_| "the host CLI cannot be read".to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Find and check the host CLI named `name` in `dirs`; the first existing candidate decides (a later one is never a fallback for an unsafe one).
pub fn find_host(dirs: &[PathBuf], name: &str) -> Result<HostExe, String> {
    find_host_above(dirs, name, None)
}

/// As `find_host`, trusting everything at and above `floor` (tests only: a scratch directory sits under a sticky, world-writable `/tmp`).
pub fn find_host_above(dirs: &[PathBuf], name: &str, floor: Option<&Path>) -> Result<HostExe, String> {
    for d in dirs {
        let listed = d.join(name);
        if std::fs::symlink_metadata(&listed).is_err() {
            continue;
        }
        let canonical = std::fs::canonicalize(&listed).map_err(|_| format!("{} does not resolve", sanitize(&listed.display().to_string())))?;
        let admin_writable = path_is_safe(&canonical, floor)?;
        let m = std::fs::symlink_metadata(&canonical).map_err(|_| "the host CLI cannot be inspected".to_string())?;
        if !m.is_file() || m.mode() & 0o111 == 0 {
            return Err(format!("{} is not an executable regular file", sanitize(&canonical.display().to_string())));
        }
        let sha256 = sha256_file(&canonical)?;
        return Ok(HostExe { listed, canonical, uid: m.uid(), mode: m.mode() & 0o7777, sha256, admin_writable });
    }
    Err(format!("`{name}` was not found in {}", dirs.iter().map(|d| sanitize(&d.display().to_string())).collect::<Vec<_>>().join(", ")))
}

/// The fixed argv of each step (no shell; every element is a constant).
pub fn argv(exe: &Path, steps: &[&[&str]]) -> Vec<Vec<String>> {
    steps.iter().map(|st| std::iter::once(exe.display().to_string()).chain(st.iter().map(|x| x.to_string())).collect()).collect()
}

/// The argv of an add for `source`: the template's rows with the source slot filled. The source was parsed as a GitHub
/// `owner/repo[#branch]`, so it is one element that no host CLI can read as a flag.
pub fn add_argv(exe: &Path, t: &Template, source: &Source) -> Vec<Vec<String>> {
    let mut steps = argv(exe, &t.add);
    for step in &mut steps {
        for x in step.iter_mut().filter(|x| *x == SOURCE_SLOT) {
            *x = source.arg();
        }
    }
    steps
}

/// [`render_plan_from`] for this build's own repository.
#[cfg(test)]
pub fn render_plan(t: &Template, exe: &HostExe, pre: &mcp_check::Check, addable: bool, link: &connect_run::Link, home: &Path) -> String {
    render_plan_from(t, exe, pre, addable, link, home, &Source::default())
}

/// The plan text: everything the operator would consent to. Dynamic values are sanitised.
pub fn render_plan_from(t: &Template, exe: &HostExe, pre: &mcp_check::Check, addable: bool, link: &connect_run::Link, home: &Path, source: &Source) -> String {
    let mut o = String::new();
    o.push_str(&format!("delphi connect {}: plan (nothing has been run or written)\n", t.host));
    o.push_str(&format!("host CLI: {} (resolves to {})\n", sanitize(&exe.listed.display().to_string()), sanitize(&exe.canonical.display().to_string())));
    o.push_str(&format!("  owner uid {}, mode {:o}, sha256 {}\n", exe.uid, exe.mode, exe.sha256));
    o.push_str(&caution_lines(exe));
    o.push_str(&format!("  the host version is not probed (that would run a program you have not consented to); the argv below was proven on {}\n", t.proven_on));
    for (i, a) in add_argv(&exe.canonical, t, source).iter().enumerate() {
        o.push_str(&format!("step {}: {}\n", i + 1, a.iter().map(|x| sanitize(x)).collect::<Vec<_>>().join(" ")));
    }
    o.push_str("working directory: a private temporary directory made at run time\n");
    o.push_str("environment: only a fixed safe PATH, HOME, LANG and LC_*, TERM and a private TMPDIR; proxy, token, loader, Git, npm, Python, Ruby and XDG variables are dropped\n");
    let follows = source.reference.as_deref().map_or_else(|| "its default branch".to_string(), |r| format!("its branch `{}`", sanitize(r)));
    let channel = if source.reference.as_deref() == Some(CHANNEL) { format!(" `{CHANNEL}` is the release channel: the release workflow moves it to each release, so the host follows releases and not `main`.") } else { String::new() };
    o.push_str(&format!("source: {}, a GitHub repository ({follows}), fetched by {} at connect time; the host then tracks it (no commit or version is pinned: spec 071 D-5(B)).{channel}\n", sanitize(&source.repo), t.exe));
    if !source.is_builtin() {
        o.push_str(&format!("WARNING: {} is not the repository this build of Delphi installs from ({SOURCE}). The skill text, hooks and server declaration that steer {} will come from it, now and at every update. Go on only if you trust everyone who can push there\n", sanitize(&source.repo), t.exe));
    }
    o.push_str(&format!("expected writes: {}\n", t.writes));
    o.push_str(&connect_run::link_line(link, home));
    o.push_str("network: github.com, as the host decides\n");
    o.push_str(&format!("state found now: {}: {}\n", pre.state.name(), sanitize(&pre.detail)));
    if addable {
        o.push_str("this would add: the `delphi` marketplace and the `delphi@delphi` plugin\n");
    } else {
        o.push_str(&format!("connect would refuse: it only adds what is absent. Use `delphi connect {} --status` for the cure\n", t.host));
    }
    o.push_str(&format!("removal: `delphi connect {} --remove`, only for what connect added and only while the host's state still matches its record\n", t.host));
    o.push_str("failure: there is no automatic rollback; a partial result is reported with the manual cure\n");
    o
}

/// The confirmation the execution path will require for this plan, bound to the whole plan text.
pub fn confirmation(host: &str, plan: &str) -> String {
    let h: String = Sha256::digest(plan.as_bytes()).iter().take(6).map(|b| format!("{b:02x}")).collect();
    format!("CONNECT {host} {h}")
}

/// Spec 074 §10.2 item 1 and §12.1 (U3a): what `delphi update` says about the host plugins once the program is current. One line
/// for each connected host whose Delphi files are older than this release, with the cure, and one when a plugin is installed and
/// cannot be launched. Read-only: it runs no host CLI and writes nothing. The hosts' own folders come from `HOME` alone; see
/// [`host_plugin_notes_env`] for the one that reads `CODEX_HOME` and `GEMINI_CLI_HOME`.
#[cfg(test)]
fn host_plugin_notes(home: &Path, release: &str, launch: &mcp_check::Launchable) -> Vec<String> {
    let h = home.to_string_lossy().to_string();
    host_plugin_notes_env(home, release, launch, &move |k: &str| (k == "HOME").then(|| h.clone())).into_iter().filter(|l| l != RESTART_NOTE).collect()
}

/// Printed once when any host has Delphi installed: the MCP server is the program just updated, but a host session that stayed
/// open keeps the server it started (spec 074 §12, "the MCP server needs nothing here").
pub const RESTART_NOTE: &str = "host plugins: the Delphi MCP server is this program, so it is current; a host session that was already open keeps the old server until you restart it (or reconnect with `/mcp`)";

/// Spec 074 §12.4 (U3d): the marketplace hosts (Claude Code, Copilot CLI, Codex) whose Delphi plugin is older than `release` and
/// that `delphi connect <host> --update` updates: the ones `delphi update` may ask about.
pub fn stale_marketplace_hosts(home: &Path, release: &str, env: &dyn Fn(&str) -> Option<String>) -> Vec<&'static str> {
    use mcp_check::State;
    ["claude-code", "copilot", "codex"]
        .into_iter()
        .filter(|host| {
            let c = if *host == "codex" { Some(mcp_check::check_codex_at(&mcp_check::codex_root(home, env("CODEX_HOME").as_deref()), release)) } else { mcp_check::check_host(host, home, release).ok() };
            c.is_some_and(|c| c.state == State::Stale) && update_template(host).is_some_and(|t| !t.update.is_empty())
        })
        .collect()
}

/// Spec 074 §12.4: ask once per host, default no; a yes runs exactly `delphi connect <host> --update` (by `run`), whose own plan and
/// typed phrase remain the gate. Returns the lines to print.
pub fn ask_marketplace_updates(hosts: &[&str], ask: &mut dyn FnMut(&str) -> Option<String>, run: &mut dyn FnMut(&[String]) -> Option<i32>) -> Vec<String> {
    let mut out = Vec::new();
    for host in hosts {
        let Some(answer) = ask(&format!("update the Delphi plugin in {host} now? [y/N] ")) else { break };
        if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            continue;
        }
        let argv = connect_update_argv(host);
        match run(&argv) {
            Some(0) => {}
            code => out.push(format!("{host}: `delphi connect {host} --update` did not complete ({}); run it yourself to see why", code.map_or("signal".to_string(), |c| format!("exit {c}")))),
        }
    }
    out
}

/// The one command a yes runs (spec 074 §12.4): no `--source`, nothing from the question.
pub fn connect_update_argv(host: &str) -> Vec<String> {
    vec!["connect".into(), host.into(), "--update".into()]
}

/// As [`host_plugin_notes`], with the host folders resolved by `env` (`CODEX_HOME`, `GEMINI_CLI_HOME`, `AGY_HOME`, `HOME`), as
/// `delphi connect` resolves them.
pub fn host_plugin_notes_env(home: &Path, release: &str, launch: &mcp_check::Launchable, env: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    use delphi_engine::host_install as hi;
    use mcp_check::State;
    let mut out = Vec::new();
    let mut installed = false;
    for host in ["claude-code", "copilot", "codex", "agy"] {
        let c = if host == "codex" {
            mcp_check::check_codex_at(&mcp_check::codex_root(home, env("CODEX_HOME").as_deref()), release)
        } else {
            let Ok(c) = mcp_check::check_host(host, home, release) else { continue };
            c
        };
        installed |= matches!(c.state, State::Configured | State::Stale | State::Incompatible);
        if c.state == State::Stale {
            let cure = match update_template(host).filter(|t| !t.update.is_empty()) {
                Some(t) => format!("`delphi connect {host} --update` (or `{}`)", t.manual_update),
                None => c.fix.as_deref().map_or_else(|| format!("see `delphi mcp --check {host}`"), |f| format!("`{}`", sanitize(f))),
            };
            out.push(format!("{host}: the Delphi plugin there was not updated with the program: {}. Update it: {cure}", sanitize(&c.detail)));
        } else if host == "agy" && c.state == State::Configured {
            // §12.1 item 5: the release matches but the capability map the plugin carries is not this binary's.
            let adapter = delphi_engine::mcp_hosts::adapter_json("agy").and_then(|want| mcp_check::check_agy_adapter(home, &want));
            if let Some((false, detail)) = adapter {
                out.push(format!("agy: the Delphi plugin there was not updated with the program: {}. Update it: `delphi connect agy`", sanitize(&detail)));
            }
        }
    }
    // §12.1 items 2 and 3: the hosts whose Delphi files `delphi connect` writes itself (Codex by connect, Gemini CLI), judged by
    // the server entry and the instruction section. The role files are left out: a model mapping makes them differ on purpose.
    for host in ["codex", "gemini"] {
        let Ok(root) = hi::host_root(host, env) else { continue };
        let rows = hi::check(host, &root, release);
        let judged: Vec<_> = rows.iter().filter(|(item, _, _)| matches!(*item, "server" | "instruction section")).collect();
        if judged.iter().all(|(_, st, _)| *st == hi::Status::Absent) {
            continue;
        }
        installed = true;
        let stale: Vec<String> = judged.iter().filter(|(_, st, _)| *st == hi::Status::Stale).map(|(item, _, d)| format!("{item} ({})", sanitize(d))).collect();
        if stale.is_empty() {
            continue;
        }
        let (label, caveat) = if host == "codex" { ("codex (by `delphi connect`)", "") } else { ("gemini", "; unverified on a live Gemini CLI (spec 110 §8)") };
        out.push(format!("{label}: Delphi's files there were not updated with the program: {}{caveat}. Update them: `delphi connect {host}`", stale.join("; ")));
    }
    // Not launchable, or launchable as another install: either way the plugin does not run the program just updated.
    if installed && (!launch.ok || !launch.this_binary) {
        out.push(format!("host plugins: launchable: {}", sanitize(&launch.line())));
    }
    if installed {
        out.push(RESTART_NOTE.to_string());
    }
    out
}

/// Spec 074 §10.3 item 1: beside the host's own command, the consented way to cure a stale plugin, for a host with an update row.
pub fn update_pointer(host: &str, state: mcp_check::State) -> Option<String> {
    (state == mcp_check::State::Stale && update_template(host).is_some_and(|t| !t.update.is_empty())).then(|| format!("delphi connect {host} --update"))
}

/// Spec 074 §10.3 item 2: how to let Claude Code keep the plugin current by itself. Claude Code documents only this interactive
/// route for a marketplace the operator added, so Delphi neither sets nor reads the setting.
pub const AUTO_UPDATE_TIP: &str = "tip: Claude Code does not auto-update a marketplace you added yourself. To let it keep the Delphi plugin current, run `/plugin` in a session, open Marketplaces, select `delphi` and choose Enable auto-update. Until then, `delphi update` tells you when the plugin falls behind";

/// A fix the read-only check printed names this build's repository; for a host connected to another source, name that one.
pub fn localize(fix: &str, source: &Source) -> String {
    if *source == Source::default() {
        fix.to_string()
    } else {
        fix.replace(&format!("marketplace add {SOURCE}#{CHANNEL}"), &format!("marketplace add {}", source.arg()))
    }
}

/// `specs/141` §2.4 item 10: every `delphi connect` says whether the pre-push label check is installed in the project here, and
/// the one command that installs it. A host pushes with its own git, which Delphi cannot stop; the hook can refuse.
fn print_hook_line() {
    let dir = std::env::current_dir().unwrap_or_else(|_| ".".into());
    println!("{}", crate::handling_cmd::hook_line(&dir));
}

/// `specs/001` §6H.19 item 1: a plain `delphi connect copilot` with the plugin present (installed, enabled and current: the
/// `configured` state, checked here, not merely "not addable") reports the plugin and still runs the hooks step instead of stopping at
/// "already present". A stale, incompatible or partial plugin keeps the refusal, which points at `--update`.
pub fn copilot_plugin_present(host: &str, state: mcp_check::State, remove: bool, update: bool) -> bool {
    host == "copilot" && state == mcp_check::State::Configured && !remove && !update
}

/// The report for a plugin that is already present: its state, and the command that updates it when one would.
fn present_lines(t: &Template, pre: &mcp_check::Check, source: &Source) -> Vec<String> {
    let mut lines = vec![format!("{}: plugin: already present, left as it is: {}: {}", t.host, pre.state.name(), sanitize(&pre.detail))];
    if let Some(f) = pre.fix.as_deref() {
        lines.push(format!("next: {}", sanitize(&localize(f, source))));
    }
    if let Some(p) = update_pointer(t.host, pre.state) {
        lines.push(format!("or:   {p}"));
    }
    lines
}

fn usage() -> i32 {
    eprintln!("usage: delphi connect claude-code|copilot|codex|agy|gemini [--dry-run | --status | --remove]\n       delphi connect agy --statusline\n       delphi connect claude-code|copilot --update [--dry-run]\n       delphi connect claude-code|copilot --remove [--dry-run]\n       delphi connect claude-code|copilot [--dry-run | --update | --status] --source owner/repo[#branch]\n       delphi connect claude-code --theme [--dry-run | --remove] [--light | --dark]");
    2
}

pub fn cmd(args: &[String]) -> i32 {
    let rest: Vec<&str> = args.iter().map(String::as_str).collect();
    let status = rest.contains(&"--status");
    let dry = rest.contains(&"--dry-run");
    let remove = rest.contains(&"--remove");
    let update = rest.contains(&"--update");
    // Spec 074 §11: `--source owner/repo[#branch]`, typed here and nowhere else. Its value is taken out before a host is looked for.
    let mut rest = rest;
    let named = match rest.iter().position(|a| *a == "--source") {
        Some(i) => {
            let Some(value) = rest.get(i + 1).copied().filter(|v| !v.starts_with("--")) else {
                eprintln!("delphi connect: `--source` needs a GitHub repository: owner/repo, or owner/repo#branch");
                return 2;
            };
            rest.drain(i..=i + 1);
            match Source::parse(value) {
                Ok(s) => Some(s),
                Err(e) => {
                    eprintln!("delphi connect: {e}");
                    return 2;
                }
            }
        }
        None => None,
    };
    let Some(host) = rest.iter().find(|a| !a.starts_with("--")) else { return usage() };
    // `specs/147` §2.7 (AC-16): AGY 24-bit True Color statusline opt-in in `~/.gemini/antigravity-cli/settings.json`.
    if *host == "agy" && rest.contains(&"--statusline") {
        let Some(home) = std::env::var("HOME").ok().filter(|h| Path::new(h).is_absolute()) else {
            eprintln!("delphi connect: HOME is unset or not an absolute path");
            return 2;
        };
        let flags: Vec<&str> = rest.iter().copied().filter(|a| a.starts_with("--")).collect();
        if rest.iter().filter(|a| !a.starts_with("--")).count() != 1 {
            return usage();
        }
        return crate::connect_agy_statusline::cmd(&flags, Path::new(&home), &crate::home::delphi_home(None));
    }
    // Spec 074 §12.2 (U3b): Codex's marketplace plugin has its own update row; every other Codex mode stays on Delphi's own files.
    let codex_update = *host == "codex" && update;
    if codex_update && named.is_some() {
        eprintln!("delphi connect: `--source` is not taken for codex (spec 074 §11 item 8); its update follows the marketplace Codex already has, and only {SOURCE}");
        return 2;
    }
    // Spec 110 X2: Codex, Gemini CLI and AGY install Delphi's own files, not a marketplace plugin. `--remove --dry-run` previews a removal.
    if crate::connect_files::handles(host) && !codex_update {
        if named.is_some() {
            eprintln!("delphi connect: `--source` is for the hosts that install the Delphi plugin from a marketplace (claude-code, copilot); {host} gets Delphi's own files");
            return 2;
        }
        if update {
            // Spec 074 §10.2 item 6 as §12.2 amends it: Gemini CLI and Antigravity have no marketplace plugin that connect manages.
            eprintln!("delphi connect: `--update` is for the hosts that install the Delphi plugin from a marketplace (claude-code, copilot, codex). For {host}, `delphi connect {host} --status` says what is stale and `delphi connect {host}` writes Delphi's files again");
            return 2;
        }
        if [status, dry, remove].iter().filter(|x| **x).count() > 1 && !(dry && remove && !status) || rest.iter().any(|a| a.starts_with("--") && !matches!(*a, "--status" | "--dry-run" | "--remove")) {
            return usage();
        }
        let models = crate::host_models(args, host).unwrap_or_default();
        return crate::connect_files::cmd(host, status, dry, remove, &models);
    }
    // Spec 106 §12 G7: Claude Code's theme is its own small step, with its own plan and a [Y/n], not the typed phrase.
    if rest.contains(&"--theme") {
        if *host != "claude-code" {
            eprintln!("delphi connect: `--theme` is for claude-code, the one host with colours a theme can set");
            return 2;
        }
        let Some(home) = std::env::var("HOME").ok().filter(|h| Path::new(h).is_absolute()) else {
            eprintln!("delphi connect: HOME is unset or not an absolute path");
            return 2;
        };
        let flags: Vec<&str> = rest.iter().copied().filter(|a| a.starts_with("--")).collect();
        if rest.iter().filter(|a| !a.starts_with("--")).count() != 1 {
            return usage();
        }
        return crate::connect_theme::cmd(&flags, Path::new(&home), &crate::home::delphi_home(None));
    }
    let Some(t) = (if codex_update { update_template(host) } else { template(host) }) else {
        eprintln!("delphi connect: `{}` is not a host connect supports (claude-code, copilot, codex, gemini); use the manual commands from `delphi mcp --print-config {}`", sanitize(host), sanitize(host));
        return 2;
    };
    // One mode at a time; `--update --dry-run` previews an update.
    if [status, dry, remove, update].iter().filter(|x| **x).count() > 1 && !(update && dry && !status && !remove) && !(remove && dry && !status && !update) || rest.iter().any(|a| a.starts_with("--") && !matches!(*a, "--status" | "--dry-run" | "--remove" | "--update")) {
        return usage();
    }
    let Some(home) = std::env::var("HOME").ok().filter(|h| Path::new(h).is_absolute()) else {
        eprintln!("delphi connect: HOME is unset or not an absolute path");
        return 2;
    };
    let home = Path::new(&home);
    let release = env!("CARGO_PKG_VERSION");
    let delphi_home = crate::home::delphi_home(None);
    // The source: what was typed, else what an earlier connect recorded for this host, else this build's own repository.
    let source = named.clone().or_else(|| connect_run::recorded_source(&delphi_home, t.host)).unwrap_or_default();
    let pre = match mcp_check::check_host(t.host, home, release) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("delphi connect: {e}");
            return 2;
        }
    };
    if status {
        println!("{}: {}: {}", t.host, pre.state.name(), sanitize(&pre.detail));
        println!("{}: launchable: {}", t.host, sanitize(&crate::launchable_now(home).line()));
        println!("{}: launch path: {}", t.host, crate::launch_path_line(home));
        println!("{}: source: {}", t.host, sanitize(&connect_run::source_line(t, home, &source)));
        if let Some(c) = connect_run::channel_line(t, home) {
            println!("{}: channel: {}", t.host, sanitize(&c));
        }
        if t.host == "copilot" {
            println!("copilot: hooks file: {}", sanitize(&crate::connect_copilot_hooks::status_line(&crate::connect_copilot_hooks::Ctx::now(home))));
        }
        println!("next: {}", pre.fix.as_deref().map(|f| sanitize(&localize(f, &source))).unwrap_or_else(|| "nothing to do".into()));
        if let Some(p) = update_pointer(t.host, pre.state) {
            println!("or:   {p} (the same update, run for you after you confirm its plan)");
        }
        print_hook_line();
        return 0;
    }
    if !dry {
        if let Err(e) = connect_run::may_run_here() {
            eprintln!("delphi connect: {e}");
            return 2;
        }
    }
    // `specs/001` §6H.19 item 1: Copilot's own hooks file is part of the same setup. Its plan is prepared after the Copilot executable
    // is found and the plugin's plan is made (below), so both plans exist before either change, and a dry run prints what a real run
    // would show.
    let hooks_op = if remove { crate::connect_copilot_hooks::Op::Remove } else if update { crate::connect_copilot_hooks::Op::Update } else { crate::connect_copilot_hooks::Op::Install };
    let addable = connect_run::addable(t, &pre, home);
    let link = connect_run::link_now(home);
    let exe = match find_host(&search_dirs(t, home), t.exe) {
        Ok(exe) => exe,
        Err(e) => {
            eprintln!("delphi connect: {e}. Manual commands: {}", if remove { t.manual_remove.to_string() } else if update { t.manual_update.to_string() } else { t.manual_add(&source) });
            return 1;
        }
    };
    if update {
        if let Err(e) = connect_run::updatable_from(t, home, &source) {
            eprintln!("delphi connect: {e}");
            return 2;
        }
    }
    // `specs/001` §6H.19 item 1: on a machine where the Copilot plugin is present (installed, enabled and current), a plain
    // `delphi connect copilot` still runs the hooks step and reports the plugin as present, so every Copilot user gets the file by
    // default. Any other state that is not addable (stale, incompatible, partial) keeps the refusal below.
    let present = copilot_plugin_present(t.host, pre.state, remove, update).then(|| present_lines(t, &pre, &source));
    // The same read-only preflight for a dry run and a real one (review t_0240), so both report the same blocker.
    if remove {
        if let Err(e) = connect_run::removable(t, home, &delphi_home) {
            eprintln!("delphi connect: {e}");
            return 2;
        }
    } else if !update && present.is_none() && !addable {
        eprintln!("delphi connect: something of Delphi's is already present, and connect only adds what is absent: {}: {}", pre.state.name(), sanitize(&pre.detail));
        eprintln!("next: {}", pre.fix.as_deref().map(|f| sanitize(&localize(f, &source))).unwrap_or_else(|| format!("see `delphi connect {} --status`", t.host)));
        if let Some(p) = update_pointer(t.host, pre.state) {
            eprintln!("or:   {p}");
        }
        return 2;
    }
    let (plan, expect) = if remove {
        let plan = connect_run::remove_plan(t, &exe);
        let expect = connect_run::remove_confirmation(t.host, &plan);
        (plan, expect)
    } else if update {
        let plan = connect_run::update_plan_from(t, &exe, &pre, &link, home, &source);
        let expect = connect_run::update_confirmation(t.host, &plan);
        (plan, expect)
    } else if present.is_some() {
        (String::new(), String::new())
    } else {
        let plan = render_plan_from(t, &exe, &pre, true, &link, home, &source);
        let expect = confirmation(t.host, &plan);
        (plan, expect)
    };
    if dry {
        // The hooks file's plan first, as a real run asks it first; then the plugin's.
        if t.host == "copilot" {
            let code = crate::connect_copilot_hooks::connect_dry(hooks_op, home);
            if code != 0 {
                return code;
            }
        }
        if let Some(lines) = &present {
            for l in lines {
                println!("{l}");
            }
        } else {
            let flag = if remove { " --remove" } else if update { " --update" } else { "" };
            print!("{plan}");
            println!("confirmation that `delphi connect {}{flag}` will require for exactly this plan: {expect}", t.host);
        }
        print_hook_line();
        return 0;
    }
    let mut ack = None;
    let mut plugin_step = || -> i32 {
        if let Some(lines) = &present {
            for l in lines {
                println!("{l}");
            }
            return 0;
        }
        let proof = match connect_run::consent::ask(&plan, &expect) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("delphi connect: {e}");
                return 2;
            }
        };
        let result = if remove {
            connect_run::remove(t, &proof, &exe, home, &delphi_home)
        } else if update {
            // Spec 074-A1 (b): the list of saved changes is cleared only after the result naming every copy has been printed.
            let (r, a) = connect_run::update_from_acked(t, &proof, &exe, home, &delphi_home, release, &link, &source);
            ack = a;
            r
        } else {
            connect_run::connect_from(t, &proof, &exe, home, &delphi_home, release, &link, &source)
        };
        match result {
            Ok(m) => {
                println!("{m}");
                print_hook_line();
                if !remove && t.host == "claude-code" {
                    println!("{AUTO_UPDATE_TIP}");
                }
                if !remove && !update && t.host == "claude-code" {
                    // Spec 106 §12 G6 item 3: a role's name is bold in the host's own text with `badge_style = "markdown"`, and in colour in a
                    // status line Delphi never writes for you.
                    println!("tip: `[mcp] badge_style = \"markdown\"` in config.toml makes a role's name bold where it signs; for a status line naming the adopted role in its colour, add \"statusLine\": {{\"type\": \"command\", \"command\": \"delphi mcp --statusline --host claude-code\"}} to Claude Code's settings.json yourself");
                    // Spec 106 §12 G7: offer the role colours once, here, where the operator is already at a terminal.
                    crate::connect_theme::offer(home, &delphi_home);
                }
                0
            }
            Err(e) => {
                eprintln!("delphi connect: {}", e.message());
                if matches!(e, connect_run::Refusal::NotAllowed(_)) {
                    2
                } else {
                    1
                }
            }
        }
    };
    // Review t_0237: the Copilot executable is resolved and the plugin's plan prepared above; the hooks file's own plan, confirmation
    // and change come next, then the plugin's confirmation and change. A refused hooks step stops before the plugin; a plugin step that
    // fails after the hooks file changed says so and names the command that finishes or undoes it.
    let code = if t.host == "copilot" {
        crate::connect_copilot_hooks::sequence(hooks_op, &mut || crate::connect_copilot_hooks::connect_change(hooks_op, home), &mut plugin_step, &mut |l: &str| println!("{l}"), &mut |l: &str| eprintln!("{l}"))
    } else {
        plugin_step()
    };
    if let Some(a) = ack {
        if let Err(e) = connect_run::clear_saved(&delphi_home, a) {
            eprintln!("delphi connect: {e}");
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// The canonical scratch directory's parent: trusted, because the system temp directory is sticky and world-writable.
    fn root(t: &tempfile::TempDir) -> PathBuf {
        std::fs::canonicalize(t.path()).unwrap().parent().unwrap().to_path_buf()
    }

    fn exe_in(dir: &Path, mode: u32) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let p = dir.join("claude");
        std::fs::write(&p, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
        p
    }

    #[test]
    fn a_symlinked_install_is_resolved_and_hashed_and_a_missing_cli_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let real = exe_in(&t.path().join("share/versions"), 0o755);
        std::fs::create_dir_all(t.path().join("bin")).unwrap();
        std::os::unix::fs::symlink(&real, t.path().join("bin/claude")).unwrap();
        let h = find_host_above(&[t.path().join("bin")], "claude", Some(&root(&t))).unwrap();
        assert_eq!(h.canonical, std::fs::canonicalize(&real).unwrap());
        assert_eq!(h.sha256.len(), 64);
        assert!(find_host_above(&[t.path().join("none")], "claude", Some(&root(&t))).unwrap_err().contains("was not found"));
    }

    #[test]
    fn a_writable_parent_a_writable_file_and_a_non_executable_are_refused() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("a");
        exe_in(&d, 0o755);
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o775)).unwrap();
        assert!(find_host_above(std::slice::from_ref(&d), "claude", Some(&root(&t))).unwrap_err().contains("writable by group or others"));
        let d2 = t.path().join("b");
        exe_in(&d2, 0o757);
        assert!(find_host_above(&[d2], "claude", Some(&root(&t))).unwrap_err().contains("writable"));
        let d3 = t.path().join("c");
        exe_in(&d3, 0o644);
        assert!(find_host_above(&[d3], "claude", Some(&root(&t))).unwrap_err().contains("not an executable"));
    }

    /// Spec 074 AC-U3e-6: the refusal keeps its first words and gains §13.2's plain cure.
    #[test]
    fn ac_u3e_6_the_refusal_names_the_folder_and_the_cure() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("a");
        exe_in(&d, 0o755);
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o777)).unwrap();
        let e = find_host_above(std::slice::from_ref(&d), "claude", Some(&root(&t))).unwrap_err();
        let shown = std::fs::canonicalize(&d).unwrap().display().to_string();
        assert_eq!(e, format!("{shown} is writable by group or others, so Delphi will not run the program under it. Fix the folder's permissions, or run the commands below yourself"));
    }

    /// A probe set for the injected tests: the allowance on, whatever this machine is.
    fn probes(group_name: fn(u32) -> Option<String>, has_acl: fn(&Path) -> bool) -> path_trust::Probes {
        path_trust::Probes { allowance: true, group_name, has_acl }
    }

    /// Give `dir` the group id 80 when this account may (it is in `admin`); false where it cannot, so a test can skip.
    fn chgrp_admin(dir: &Path) -> bool {
        std::os::unix::fs::chown(dir, None, Some(path_trust::ADMIN_GID)).is_ok() && std::fs::metadata(dir).map(|m| m.gid() == path_trust::ADMIN_GID).unwrap_or(false)
    }

    /// Spec 074 AC-U3e-3 and -4 through `path_is_safe` itself, with the group lookup and the ACL probe injected: (80, admin) passes
    /// and is returned as a caution; (80, wheel), a failed lookup and an ACL are refused. Needs a folder of gid 80 (skipped otherwise).
    #[test]
    fn ac_u3e_3_and_4_injected_lookup_and_acl_decide_an_admin_folder() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Caskroom");
        let exe = exe_in(&d, 0o755);
        if !chgrp_admin(&d) {
            eprintln!("skipped: this account cannot give a folder group id 80");
            return;
        }
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o775)).unwrap();
        let exe = std::fs::canonicalize(exe).unwrap();
        let floor = root(&t);
        let admin = |_: u32| Some("admin".to_string());
        let ok = path_is_safe_with(&exe, Some(&floor), &probes(admin, |_| false)).unwrap();
        assert_eq!(ok, vec![std::fs::canonicalize(&d).unwrap()], "(80, admin), no ACL: passes, named");
        for (why, p) in [("(80, wheel)", probes(|_| Some("wheel".into()), |_| false)), ("a failed lookup", probes(|_| None, |_| false)), ("an ACL", probes(admin, |_| true))] {
            let e = path_is_safe_with(&exe, Some(&floor), &p).unwrap_err();
            assert!(e.contains("writable by group or others") && e.contains("Fix the folder's permissions"), "{why}: {e}");
        }
        assert!(path_is_safe_with(&exe, Some(&floor), &path_trust::Probes { allowance: false, ..probes(admin, |_| false) }).is_err(), "no allowance, no pass");
    }

    /// Spec 074 AC-U3e-1 and -4 on this Mac's own group database and ACLs: a `0775` folder of the `admin` group passes and the plan
    /// carries the caution; another group, `0777`, or a real extended ACL (`chmod +a`) is refused.
    #[cfg(target_os = "macos")]
    #[test]
    fn ac_u3e_1_and_4_a_real_admin_folder_passes_with_the_caution_and_an_acl_refuses() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Caskroom");
        exe_in(&d, 0o755);
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o775)).unwrap();
        let find = || find_host_above(std::slice::from_ref(&d), "claude", Some(&root(&t)));
        assert!(find().unwrap_err().contains("writable by group or others"), "group not admin: refused");
        if !chgrp_admin(&d) {
            eprintln!("skipped: this account cannot give a folder group id 80");
            return;
        }
        let h = find().expect("an admin-group folder passes on macOS");
        let shown = std::fs::canonicalize(&d).unwrap();
        assert_eq!(h.admin_writable, vec![shown.clone()]);
        let pre = mcp_check::Check { state: mcp_check::State::Missing, detail: "not installed".into(), fix: None };
        let caution = format!("caution: {} is writable by the admin group (Homebrew's default): any administrator account on this Mac can change the program Delphi runs here, without a password.\n", shown.display());
        let plan = render_plan(template("copilot").unwrap(), &h, &pre, true, &connect_run::Link::Unavailable, t.path());
        assert!(plan.contains(&caution), "the plan names it before consent: {plan}");
        assert!(connect_run::update_plan(template("copilot").unwrap(), &h, &pre, &connect_run::Link::Unavailable, t.path()).contains(&caution), "and the update plan");
        assert!(connect_run::remove_plan(template("copilot").unwrap(), &h).contains(&caution), "and the remove plan");
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(find().unwrap_err().contains("writable by group or others"), "0777: refused whatever the group");
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o775)).unwrap();
        // A real extended ACL; a runner that cannot set one skips this part (the injected probe above still runs).
        let acl = std::process::Command::new("/bin/chmod").args(["+a", "everyone deny delete"]).arg(&d).status().map(|s| s.success()).unwrap_or(false);
        if !acl {
            eprintln!("skipped: chmod +a cannot set an ACL here");
            return;
        }
        assert!(find().unwrap_err().contains("writable by group or others"), "any ACL on an admin-group folder refuses, even a deny entry");
        let _ = std::process::Command::new("/bin/chmod").args(["-N"]).arg(&d).status();
        assert!(find().is_ok(), "the ACL removed, it passes again");
    }

    /// Spec 074 AC-U3e-2: off macOS a `0775` folder is refused whatever its group, as before §13.
    #[cfg(target_os = "linux")]
    #[test]
    fn ac_u3e_2_linux_refuses_a_group_writable_folder_of_any_group() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("a");
        exe_in(&d, 0o755);
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o775)).unwrap();
        let _ = chgrp_admin(&d);
        assert!(!path_trust::Probes::host().allowance);
        assert!(find_host_above(std::slice::from_ref(&d), "claude", Some(&root(&t))).unwrap_err().contains("writable by group or others"));
    }

    #[test]
    fn the_first_candidate_decides_and_an_unsafe_one_is_not_skipped() {
        let t = tempfile::tempdir().unwrap();
        let bad = t.path().join("bad");
        exe_in(&bad, 0o777);
        let good = t.path().join("good");
        exe_in(&good, 0o755);
        assert!(find_host_above(&[bad, good], "claude", Some(&root(&t))).is_err());
    }

    #[test]
    fn the_plan_is_fixed_argv_sanitised_and_the_confirmation_binds_the_whole_plan() {
        let t = tempfile::tempdir().unwrap();
        exe_in(&t.path().join("x"), 0o755);
        let mut h = find_host_above(&[t.path().join("x")], "claude", Some(&root(&t))).unwrap();
        let pre = mcp_check::Check { state: mcp_check::State::Missing, detail: "not installed\nFORGED: yes".into(), fix: None };
        let none = connect_run::Link::Unavailable;
        let plan = render_plan(template("copilot").unwrap(), &h, &pre, true, &none, t.path());
        assert!(plan.contains(&format!("plugin marketplace add {SOURCE}#{CHANNEL}\n")) && plan.contains("plugin install delphi@delphi"));
        assert!(plan.contains("(its branch `stable`)") && plan.contains("`stable` is the release channel"), "the plan names the channel: {plan}");
        assert_eq!(Source::default().arg(), format!("{SOURCE}#{CHANNEL}"));
        for tm in &TEMPLATES {
            assert!(tm.manual_add(&Source::default()).contains(&format!("{SOURCE}#{CHANNEL}")), "{}", tm.host);
        }
        assert!(!plan.contains("WARNING: "), "this build's own repository needs no warning: {plan}");

        // Spec 074 §11: a source the operator named is the one argv element, is warned about, and changes the confirmation.
        let fork = Source::parse("fastly/delphi#stable").unwrap();
        let forked = render_plan_from(template("copilot").unwrap(), &h, &pre, true, &none, t.path(), &fork);
        assert!(forked.contains("plugin marketplace add fastly/delphi#stable\n") && !forked.contains(SOURCE_SLOT), "{forked}");
        assert!(forked.contains("source: fastly/delphi, a GitHub repository (its branch `stable`)") && forked.contains("WARNING: fastly/delphi is not the repository this build"), "{forked}");
        assert_ne!(confirmation("copilot", &forked), confirmation("copilot", &plan), "another source is another plan");
        assert_eq!(add_argv(Path::new("/x/copilot"), template("copilot").unwrap(), &fork)[0], ["/x/copilot", "plugin", "marketplace", "add", "fastly/delphi#stable"]);
        assert_eq!(add_argv(Path::new("/x/claude"), template("claude-code").unwrap(), &Source::default())[0][4], format!("{SOURCE}#{CHANNEL}"));
        // A source named without a branch follows that repository's default branch, and the plan does not call it the channel.
        let plain = render_plan_from(template("copilot").unwrap(), &h, &pre, true, &none, t.path(), &Source::parse("fastly/delphi").unwrap());
        assert!(plain.contains("plugin marketplace add fastly/delphi\n") && plain.contains("(its default branch)") && !plain.contains("is the release channel"), "{plain}");
        assert_eq!(template("claude-code").unwrap().manual_add(&fork), "claude plugin marketplace add fastly/delphi#stable && claude plugin install delphi@delphi");
        assert_eq!(localize(&format!("claude plugin marketplace add {SOURCE}#{CHANNEL} && claude plugin install delphi@delphi"), &fork), "claude plugin marketplace add fastly/delphi#stable && claude plugin install delphi@delphi");
        assert_eq!(localize("claude plugin update delphi@delphi", &fork), "claude plugin update delphi@delphi");
        assert!(plan.contains("launch path: the plugin runs") && plan.contains("no link is made"), "the plan says what happens to the launch path: {plan}");
        let made = render_plan(template("copilot").unwrap(), &h, &pre, true, &connect_run::Link::Make("/opt/homebrew/bin/delphi".into()), t.path());
        assert!(made.contains("this would make it a link to /opt/homebrew/bin/delphi"));
        assert_ne!(confirmation("copilot", &made), confirmation("copilot", &plan), "the link is part of what is confirmed");
        assert!(plan.contains("not probed") && plan.contains("this would add"));
        assert!(!plan.contains("\nFORGED"), "a control character cannot start a new line");
        let c = confirmation("copilot", &plan);
        assert!(c.starts_with("CONNECT copilot ") && c.len() == "CONNECT copilot ".len() + 12);
        h.sha256 = "0".repeat(64);
        assert_ne!(confirmation("copilot", &render_plan(template("copilot").unwrap(), &h, &pre, true, &none, t.path())), c, "another plan needs another confirmation");
        let present = mcp_check::Check { state: mcp_check::State::Configured, detail: "x".into(), fix: None };
        assert!(render_plan(template("copilot").unwrap(), &h, &present, false, &none, t.path()).contains("connect would refuse"));
    }

    /// Spec 074 §10.2 item 1: `delphi update` names a plugin the program has outrun, and stays silent otherwise.
    #[test]
    fn update_names_a_stale_plugin_with_its_cure_and_says_nothing_for_a_host_without_one() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        let ok = mcp_check::Launchable { ok: true, this_binary: true, detail: "x".into() };
        let no = mcp_check::Launchable { ok: false, this_binary: false, detail: "nothing at the launch path".into() };
        let other = mcp_check::Launchable { ok: true, this_binary: false, detail: "a different `delphi`".into() };
        assert!(host_plugin_notes(home, "0.6.2", &no).is_empty(), "no plugin anywhere: nothing to say, even about the launch path");
        std::fs::create_dir_all(home.join(".claude/plugins")).unwrap();
        std::fs::write(home.join(".claude/plugins/installed_plugins.json"), r#"{"version":2,"plugins":{"delphi@delphi":[{"scope":"user","version":"0.5.4"}]}}"#).unwrap();
        std::fs::write(home.join(".claude/settings.json"), r#"{"enabledPlugins":{"delphi@delphi":true}}"#).unwrap();
        let notes = host_plugin_notes(home, "0.6.2", &ok);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].starts_with("claude-code: ") && notes[0].contains("plugin 0.5.4 is older than this binary (0.6.2)"), "{notes:?}");
        assert!(notes[0].contains("`delphi connect claude-code --update`") && notes[0].contains("`claude plugin update delphi@delphi`"), "{notes:?}");
        let notes = host_plugin_notes(home, "0.6.2", &no);
        assert!(notes.len() == 2 && notes[1].starts_with("host plugins: launchable: no (nothing at the launch path)"), "{notes:?}");
        // Current: silent about the release, and still says when it cannot be launched or when the plugin runs another install.
        assert!(host_plugin_notes(home, "0.5.4", &ok).is_empty());
        let skew = host_plugin_notes(home, "0.5.4", &other);
        assert!(skew.len() == 1 && skew[0].contains("launchable: yes (a different `delphi`)"), "{skew:?}");
        for tm in &TEMPLATES {
            assert!(tm.id.ends_with("-v3") && !tm.proven_update.is_empty(), "{}: the update rows carry their own proof", tm.host);
            assert!(tm.proven_on.ends_with(if tm.host == "copilot" { "1.0.111" } else { "2.1.325" }), "{}: the add row names the version `#stable` was run on", tm.host);
        }
        assert_eq!(host_plugin_notes(home, "0.5.4", &no).len(), 1);
        // Codex has no update row: its own fix is printed.
        std::fs::create_dir_all(home.join(".codex/plugins/cache/delphi/delphi/0.5.4")).unwrap();
        std::fs::write(home.join(".codex/config.toml"), "[plugins.\"delphi@delphi\"]\nenabled = true\n").unwrap();
        let notes = host_plugin_notes(home, "0.6.2", &ok);
        // §12.2 (U3b): Codex now has an update row, so the consented update is named beside its own command.
        assert!(notes.iter().any(|n| n.starts_with("codex: ") && n.contains("`delphi connect codex --update` (or `codex plugin marketplace upgrade delphi`)")), "{notes:?}");
    }

    /// specs/074 §12.1 items 2, 3 and 5 (U3a): a Codex install made by `delphi connect`, Gemini CLI and Antigravity's adapter are
    /// named when they fall behind, with `delphi connect <host>` as the cure; the folders follow the hosts' own variables; nothing
    /// is said for a host with nothing installed.
    #[test]
    fn spec_074_u3a_update_names_connect_installs_gemini_and_the_agy_adapter() {
        use delphi_engine::host_install as hi;
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        let ok = mcp_check::Launchable { ok: true, this_binary: true, detail: "x".into() };
        let h = home.to_string_lossy().to_string();
        let env_home = move |k: &str| (k == "HOME").then(|| h.clone());
        // An operator's own AGENTS.md with no Delphi block is not an install: silent.
        std::fs::create_dir_all(home.join(".codex")).unwrap();
        std::fs::write(home.join(".codex/AGENTS.md"), "my own rules\n").unwrap();
        assert!(host_plugin_notes_env(home, "0.7.2", &ok, &env_home).is_empty());
        // Codex by connect: a block written by an older release is stale; the cure is connect, not a marketplace command.
        std::fs::write(home.join(".codex/AGENTS.md"), format!("my own rules\n\n{}", hi::block("codex", "0.7.0"))).unwrap();
        let notes: Vec<String> = host_plugin_notes_env(home, "0.7.2", &ok, &env_home).into_iter().filter(|l| l != RESTART_NOTE).collect();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].starts_with("codex (by `delphi connect`): ") && notes[0].contains("instruction section") && notes[0].ends_with("`delphi connect codex`"), "{notes:?}");
        std::fs::write(home.join(".codex/AGENTS.md"), format!("my own rules\n\n{}", hi::block("codex", "0.7.2"))).unwrap();
        assert_eq!(host_plugin_notes_env(home, "0.7.2", &ok, &env_home), vec![RESTART_NOTE.to_string()], "current: only the restart note");
        // Gemini CLI: the extension declares the server for another release.
        let ext = home.join(".gemini/extensions/delphi");
        std::fs::create_dir_all(&ext).unwrap();
        std::fs::write(ext.join("gemini-extension.json"), hi::gemini_extension_json("0.7.0", "/x/delphi")).unwrap();
        let notes: Vec<String> = host_plugin_notes_env(home, "0.7.2", &ok, &env_home).into_iter().filter(|l| l != RESTART_NOTE).collect();
        assert!(notes.len() == 1 && notes[0].starts_with("gemini: ") && notes[0].contains("unverified on a live Gemini CLI") && notes[0].ends_with("`delphi connect gemini`"), "{notes:?}");
        std::fs::remove_dir_all(home.join(".gemini")).unwrap();
        // CODEX_HOME moves the folder that is read: the stale block under ~/.codex is no longer looked at.
        let elsewhere = home.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(home.join(".codex/AGENTS.md"), hi::block("codex", "0.7.0")).unwrap();
        let (h2, e2) = (home.to_string_lossy().to_string(), elsewhere.to_string_lossy().to_string());
        let env_codex = move |k: &str| match k {
            "HOME" => Some(h2.clone()),
            "CODEX_HOME" => Some(e2.clone()),
            _ => None,
        };
        assert!(host_plugin_notes_env(home, "0.7.2", &ok, &env_codex).is_empty(), "CODEX_HOME names a folder with nothing installed");
        std::fs::remove_file(home.join(".codex/AGENTS.md")).unwrap();
        // Antigravity: the release matches but the adapter is not this binary's.
        let agy = home.join(".gemini/config/plugins/delphi");
        std::fs::create_dir_all(&agy).unwrap();
        std::fs::write(agy.join("plugin.json"), r#"{"name":"delphi","version":"0.7.2"}"#).unwrap();
        std::fs::write(agy.join("adapter.json"), "{}").unwrap();
        let notes: Vec<String> = host_plugin_notes_env(home, "0.7.2", &ok, &env_home).into_iter().filter(|l| l != RESTART_NOTE).collect();
        assert!(notes.len() == 1 && notes[0].starts_with("agy: ") && notes[0].contains("adapter") && notes[0].ends_with("`delphi connect agy`"), "{notes:?}");
        std::fs::write(agy.join("adapter.json"), delphi_engine::mcp_hosts::adapter_json("agy").unwrap()).unwrap();
        let all = host_plugin_notes_env(home, "0.7.2", &ok, &env_home);
        assert_eq!(all, vec![RESTART_NOTE.to_string()], "the adapter this binary writes: only the restart note, since a host is connected");
        std::fs::remove_dir_all(home.join(".gemini")).unwrap();
        assert!(host_plugin_notes_env(home, "0.7.2", &ok, &env_home).is_empty(), "nothing connected: not even the restart note");
    }

    /// Spec 074 §10.3: the consented update is named beside the host's own command only where it exists and only for a stale plugin.
    #[test]
    fn the_update_pointer_is_for_a_stale_plugin_on_a_host_with_an_update_row() {
        use mcp_check::State;
        assert_eq!(update_pointer("claude-code", State::Stale).as_deref(), Some("delphi connect claude-code --update"));
        assert_eq!(update_pointer("copilot", State::Stale).as_deref(), Some("delphi connect copilot --update"));
        assert_eq!(update_pointer("codex", State::Stale).as_deref(), Some("delphi connect codex --update"), "specs/074 §12.2: codex has an update row");
        assert_eq!(update_pointer("gemini", State::Stale), None, "gemini has no row");
        for s in [State::Configured, State::Missing, State::Incompatible, State::Unknown, State::Unverified] {
            assert_eq!(update_pointer("claude-code", s), None);
        }
        assert!(AUTO_UPDATE_TIP.contains("/plugin") && AUTO_UPDATE_TIP.contains("Enable auto-update") && !AUTO_UPDATE_TIP.contains('\n'));
    }

    /// specs/074 §12.4 (U3d): only the marketplace hosts whose plugin is older than this release are asked about; none are with
    /// nothing installed or with a current plugin.
    #[test]
    fn spec_074_u3d_asks_only_about_stale_marketplace_hosts() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        let none = |_: &str| None;
        assert!(stale_marketplace_hosts(home, "0.7.3", &none).is_empty());
        std::fs::create_dir_all(home.join(".claude/plugins")).unwrap();
        std::fs::write(home.join(".claude/plugins/installed_plugins.json"), r#"{"version":2,"plugins":{"delphi@delphi":[{"scope":"user","version":"0.5.4"}]}}"#).unwrap();
        std::fs::write(home.join(".claude/settings.json"), r#"{"enabledPlugins":{"delphi@delphi":true}}"#).unwrap();
        std::fs::create_dir_all(home.join(".codex/plugins/cache/delphi/delphi/0.7.3")).unwrap();
        std::fs::write(home.join(".codex/config.toml"), "[plugins.\"delphi@delphi\"]\nenabled = true\n").unwrap();
        assert_eq!(stale_marketplace_hosts(home, "0.7.3", &none), ["claude-code"], "codex is current; gemini and agy are never asked about");
        std::fs::rename(home.join(".codex/plugins/cache/delphi/delphi/0.7.3"), home.join(".codex/plugins/cache/delphi/delphi/0.5.4")).unwrap();
        assert_eq!(stale_marketplace_hosts(home, "0.7.3", &none), ["claude-code", "codex"]);
    }

    /// specs/074 §12.4 (U3d): one question per stale marketplace host, default no; only `y` or `yes` runs, and it runs exactly
    /// `connect <host> --update`; no answer (no terminal) stops asking; a failed run is reported, not hidden.
    #[test]
    fn spec_074_u3d_one_question_per_host_default_no_runs_exactly_connect_update() {
        let hosts = ["claude-code", "copilot", "codex"];
        let mut answers = vec![Some("".to_string()), Some("YES\n".to_string()), Some("y".to_string())].into_iter();
        let (mut asked, mut ran) = (Vec::new(), Vec::new());
        let out = ask_marketplace_updates(
            &hosts,
            &mut |q| {
                asked.push(q.to_string());
                answers.next().flatten()
            },
            &mut |argv| {
                ran.push(argv.to_vec());
                Some(if argv[1] == "codex" { 1 } else { 0 })
            },
        );
        assert_eq!(asked, ["update the Delphi plugin in claude-code now? [y/N] ", "update the Delphi plugin in copilot now? [y/N] ", "update the Delphi plugin in codex now? [y/N] "]);
        assert_eq!(ran, [connect_update_argv("copilot"), connect_update_argv("codex")], "an empty answer is no");
        assert_eq!(connect_update_argv("codex"), ["connect", "codex", "--update"]);
        assert!(out.len() == 1 && out[0].starts_with("codex:") && out[0].contains("exit 1"), "{out:?}");
        let mut none_ran = 0;
        assert!(ask_marketplace_updates(&hosts, &mut |_| None, &mut |_| { none_ran += 1; Some(0) }).is_empty());
        assert_eq!(none_ran, 0, "with no terminal to answer on, nothing runs");
        for no in ["n", "no", "nope", "yess", "1"] {
            let mut r = 0;
            ask_marketplace_updates(&["copilot"], &mut |_| Some(no.into()), &mut |_| { r += 1; Some(0) });
            assert_eq!(r, 0, "{no:?} is not a yes");
        }
    }

    #[test]
    fn nothing_executes_without_a_terminal_and_flags_are_exclusive() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(cmd(&a(&["claude-code"])), 2);
        assert_eq!(cmd(&a(&["copilot"])), 2);
        assert_eq!(cmd(&a(&["vim", "--dry-run"])), 2);
        assert_eq!(cmd(&a(&["codex", "--status", "--remove"])), 2, "codex flags are exclusive too");
        assert_eq!(cmd(&a(&["claude-code", "--dry-run", "--status"])), 2);
        assert_eq!(cmd(&a(&["claude-code", "--update", "--remove"])), 2, "one mode at a time");
        assert_eq!(cmd(&a(&["claude-code", "--update", "--status"])), 2);
        assert_eq!(cmd(&a(&["codex", "--update"])), 2, "specs/074 §12.2: codex's update needs a terminal like the others");
        assert_eq!(cmd(&a(&["codex", "--update", "--source", "fastly/delphi"])), 2, "specs/074 §12.2: no --source for codex");
        assert_eq!(cmd(&a(&["gemini", "--update", "--dry-run"])), 2);
        // Spec 074 §11: a source is a GitHub owner/repo and nothing else, and only for the hosts with a marketplace.
        assert_eq!(cmd(&a(&["claude-code", "--dry-run", "--source"])), 2, "a value is needed");
        assert_eq!(cmd(&a(&["claude-code", "--dry-run", "--source", "--status"])), 2, "a flag is not a value");
        assert_eq!(cmd(&a(&["claude-code", "--dry-run", "--source", "https://example.com/x.git"])), 2);
        assert_eq!(cmd(&a(&["claude-code", "--dry-run", "--source", "fastly/delphi; rm -rf"])), 2);
        assert_eq!(cmd(&a(&["codex", "--source", "fastly/delphi"])), 2, "codex has no marketplace that connect manages");
        assert_eq!(cmd(&a(&["--source", "fastly/delphi"])), 2, "the value of --source is never taken for a host");
        assert_eq!(cmd(&a(&[])), 2);
    }
}
