//! The central library, sources layer (`specs/055` §2, §3; slice SK1).
//!
//! One store per install, `<home>/library/` (`sources/`, and `claims/` and `pages/` for later slices). A source is
//! untrusted material kept whole, as excerpts or as a pointer, with CSL-JSON metadata and a licence record. Capture goes
//! through the V2a fetcher only (`fact_fetch`: its SSRF guard, size cap and cloaking check); nothing here opens a
//! network path of its own. The Markdown of a stored source is never edited: a change arrives as a new version.
//!
//! Licence logic is `delphi_bundle::sources::classify`, the same function that gates a bundle's `sources/`.

use crate::fact_fetch::{fetch_snapshot_checked, FetchPolicy, Refusal};
use crate::fact_sources::SourceList;
use delphi_bundle::sources::{classify, Licence};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[path = "library_acquire.rs"]
pub mod acquire;
#[path = "library_assets.rs"]
pub mod assets;
#[path = "library_bib.rs"]
pub mod bib;
#[path = "library_capture.rs"]
pub mod capture;
#[path = "library_claims.rs"]
pub mod claims;
#[path = "library_extract.rs"]
pub mod extract;
#[path = "library_excerpts.rs"]
pub mod excerpts;
#[path = "library_figures.rs"]
pub mod figures;
#[path = "library_history.rs"]
pub mod history;
#[path = "library_meta.rs"]
pub mod meta;
#[path = "library_retraction.rs"]
pub mod retraction;
#[path = "library_export.rs"]
mod export;
pub use export::Exported;
#[path = "library_page_check.rs"]
pub(crate) mod page_check;
#[path = "library_pages.rs"]
pub mod pages;
#[path = "library_page_learn.rs"]
pub mod page_learn;
#[path = "library_page_meta.rs"]
pub mod page_meta;
#[path = "library_page_search.rs"]
pub mod page_search;
#[path = "library_page_units.rs"]
pub mod page_units;
#[path = "library_page_validate.rs"]
pub mod page_validate;
#[path = "library_topics.rs"]
pub mod topics;
#[path = "library_reading.rs"]
mod reading;
#[path = "library_workspace.rs"]
pub mod workspace;
#[path = "library_review.rs"]
pub mod review;
#[path = "library_recheck.rs"]
mod recheck;
pub use recheck::Recheck;
#[path = "library_archive.rs"]
pub mod archive;
#[path = "library_private.rs"]
pub mod private;
pub use archive::{ArchiveConfig, ArchiveOutcome, RunLookup};

const MIB: u64 = 1024 * 1024;

/// The budgets of `specs/055` §3.6. Full capture only; excerpts have their own bounds (SK2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budgets {
    /// Text of one source: 64 MiB.
    pub text: u64,
    /// Text and assets of one source: 512 MiB.
    pub source: u64,
    /// The whole library: 20 GiB.
    pub library: u64,
}

impl Default for Budgets {
    fn default() -> Self {
        Budgets { text: 64 * MIB, source: 512 * MIB, library: 20 * 1024 * MIB }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Pointer,
    Excerpts,
    Full,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Pointer => "pointer",
            Level::Excerpts => "excerpts",
            Level::Full => "full",
        }
    }

    pub fn parse(s: &str) -> Option<Level> {
        match s {
            "pointer" => Some(Level::Pointer),
            "excerpts" => Some(Level::Excerpts),
            "full" => Some(Level::Full),
            _ => None,
        }
    }
}

/// What the operator chose for one add. An agent has no way to build one (`specs/055` §10).
#[derive(Debug, Clone, Default)]
pub struct AddOpts {
    pub licence: Option<String>,
    pub level: Option<Level>,
    /// Operator-flagged private archival: full capture of restricted material for the operator's own use (§3.3).
    pub private: bool,
    pub title: Option<String>,
    pub rights_holder: Option<String>,
    pub attribution_text: Option<String>,
    pub doi: Option<String>,
    /// Raise the text or per-source limit for this one source (§3.6).
    pub raise_text: Option<u64>,
    pub raise_source: Option<u64>,
    /// Capture and decode licensed inline image assets into `assets/` for encyclopedia pages.
    pub save_images: bool,
    /// `[research] svg` (`specs/118` §11): with `save_images`, an SVG picture is drawn and kept too. Off by default.
    pub save_svg: bool,
    /// `[library] unknown_licence = "private_text"` (`specs/119` §3 item 2): a fetched page whose licence is unknown or closed, and
    /// whose text was read whole, is kept in full as a private source (`kept_privately`), never as a pointer. Set by the research
    /// run's keep step from the operator's setting, and only when the page shows no rights notice (§3 item 3).
    pub keep_closed_privately: bool,
    /// `[library] unknown_licence = "local_text"` (`specs/142` §2.5 item 2): a fetched page whose licence is unknown or closed, and whose
    /// text was read whole, is kept in full for local reading with `rights: held` and the `text_held` mark. It is not private: it is
    /// indexed at `external_untrusted`, and what of it may leave in any output is decided by [`crate::held_text`]. Set by the research
    /// run's keep step, and only when the page shows no rights notice and its trusted-list entry allows more than a summary (§2.5 item 6).
    pub keep_closed_held: bool,
    /// The operator added this by hand (`delphi sources add`): the capture says `captured_by: operator` (`specs/142` §2.1). Unset, a
    /// page the daemon fetched says `daemon`.
    pub by_operator: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Added,
    NewVersion(u64),
    /// Same content as the stored capture: only `last_checked` moved.
    Unchanged,
    /// The stored capture holds more than the new one would; nothing was changed.
    KeptRicher,
}

#[derive(Debug, Clone)]
pub struct Stored {
    pub id: String,
    pub level: Level,
    pub outcome: Outcome,
    /// Why the level is lower than asked, or anything else the operator should be told.
    pub notes: Vec<String>,
}

/// Every way a source's body may leave the install (`specs/055` §10.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Bundle,
    Xenia,
    Export,
    DebugBundle,
    Log,
    Relay,
    Connector,
    Mail,
    WebSearch,
    Outbound,
    Telemetry,
    /// A public URL sent to a web archive to ask whether it holds a copy (`specs/101` §5): read-only, no entry text, and never for a
    /// private source or a record that cannot be read.
    ArchiveLookup,
    /// A public DOI sent to the citation index to ask what a work cites and what cites it (`specs/101` §6): read-only, no entry text, and
    /// never for a source that is private, whose record cannot be read, or that names no DOI.
    CitationLookup,
    /// A public DOI sent to the DOI-resolution endpoint to ask where the work lives (`specs/101` §6 item 8): read-only, no entry text, and
    /// never for a source that is private, whose record cannot be read, or that names no DOI.
    DoiResolve,
    /// Text of a project-history record (`specs/102` §7 item 2): every record is private, so no record leaves the install by any
    /// channel, and its text enters a model prompt only under `[history] to_models` (`history_record::for_prompt`).
    History,
}

impl Channel {
    pub const ALL: [Channel; 15] = [
        Channel::Bundle,
        Channel::Xenia,
        Channel::Export,
        Channel::DebugBundle,
        Channel::Log,
        Channel::Relay,
        Channel::Connector,
        Channel::Mail,
        Channel::WebSearch,
        Channel::Outbound,
        Channel::Telemetry,
        Channel::ArchiveLookup,
        Channel::CitationLookup,
        Channel::DoiResolve,
        Channel::History,
    ];
}

pub fn is_private(meta: &Value) -> bool {
    meta["private"].as_bool() == Some(true) || meta["licence"].as_str().is_some_and(|l| l.trim().eq_ignore_ascii_case("private"))
}

/// Is this source's whole text kept for local reading though no licence lets the library copy it (`specs/142` §2.5, the `text_held`
/// mark of `specs/141` §2.1)? The mark the capture wrote, or, deny by default, any public source held whole under a licence that is
/// neither open nor the operator's own and that was not adopted from a bundle.
pub fn is_held(meta: &Value) -> bool {
    if meta["text_held"] == true {
        return true;
    }
    let licence = meta["licence"].as_str().unwrap_or("unknown");
    meta.is_object() && !is_private(meta) && meta["capture_level"] == "full" && meta["imported_from"].is_null() && !matches!(classify(licence), Licence::Open { .. } | Licence::Internal)
}

/// Does `channel` carry a source's body? The three lookups send a public address or a DOI and nothing of the text (`specs/101`
/// §5, §6); the bibliography export (`Channel::Export`) sends the citation fields only, each scanned by `held_text` (`specs/141`
/// §2.4 item 7); a web search sends a source's tags. Every other channel can carry text.
fn carries_body(channel: Channel) -> bool {
    !matches!(channel, Channel::ArchiveLookup | Channel::CitationLookup | Channel::DoiResolve | Channel::Export | Channel::WebSearch)
}

/// May the body of this source go out through `channel`? A private source is refused on every channel. A held source
/// (`specs/142` §2.5 item 4 (a), the interim guard) is refused on every channel that carries a body, as a private one is: its text was
/// kept for local reading and leaves by none of them. A licence is otherwise information, not a gate (`specs/055` §7, §11.1): it
/// yields warnings, and publishing outside the org needs the operator's confirmation where the bundle is validated, packaged and
/// published (`specs/023` §2.1). The citation is a separate question and is not decided here.
pub fn may_leave(meta: &Value, channel: Channel) -> Result<(), String> {
    if is_private(meta) {
        return Err(format!("a private source never leaves the install ({:?})", channel));
    }
    if is_held(meta) && carries_body(channel) {
        return Err(format!("the text of this source is kept for local reading only (text_held) and never leaves the install ({:?}); quote at most 300 characters of it in a page", channel));
    }
    Ok(())
}

pub struct Library {
    root: PathBuf,
    /// The numbers the corroboration count uses (`specs/098` §7.6, §18): the defaults unless the caller sets the operator's `[research]`
    /// values with [`Library::with_support`].
    support: crate::corroboration::Params,
    /// The local Retraction Watch snapshot sources are checked against (`specs/101` §4). Off by default: [`Library::in_home`] checks nothing,
    /// which is the library as spec 098 left it. The caller that has the operator's `[research] retractions` sets it with
    /// [`Library::with_retractions`].
    retractions: crate::retractions::Policy,
    /// The knowledge-base passages and findings a topic page's material holds (`specs/117` §2 item 4): the only ones a page check
    /// on this library resolves. Empty unless the caller sets them with [`Library::with_records`].
    records: Vec<page_check::KbRecord>,
    /// The topic slugs a topic page's `## See also` may name (`specs/117` §2 item 5). `None`: the page is not a topic's, and its
    /// sections are not checked as one.
    topic_slugs: Option<std::collections::BTreeSet<String>>,
    /// `[library] text_cache_max_mib`, in bytes (`specs/142` §2.4): set, every capture this library stores is followed by the cap on
    /// what is kept with no open licence ([`Library::cap_text_cache`]). `None` (the default): this library evicts nothing.
    text_cache: Option<u64>,
    /// A dry run (`specs/142` §2.2 item 10): set, [`Library::store`] writes nothing and leaves here the record it would have written
    /// (`meta.json` and `capture.json`), so the dry run and the call it previews run one function.
    preview: Option<std::sync::Arc<std::sync::Mutex<Option<Value>>>>,
    /// The time a capture is stamped with, for a dry run and the call after it to write the same record; `None` is now.
    fixed_now: Option<String>,
    /// The workspace whose handling records and research records a page's label reads (`specs/141` §2.2). `None`: an item of a
    /// workspace reads as every mark ([`Library::with_workspace`]).
    workspace: Option<PathBuf>,
    /// A replay (`specs/144` §11 item 2): set, this library appends nothing to its log ([`Library::quiet`]).
    quiet: bool,
    /// The writer's pack as a long page's call would carry it now, read once per library value by the due check (`specs/139` §2.6
    /// item 4, [`Library::writer_pack_now`]).
    writer_pack: std::sync::OnceLock<Option<String>>,
    /// `[library] private_to_models` (`specs/141` §2.4 item 2, §2.6 item 6): what a model that writes a topic page is given. `all`, the
    /// shipped default, gives the writer every labelled item of the page's material; `deny` and `allow` keep a written page to the
    /// older material (the seed page, which no model writes, carries the private material either way).
    private_to_models: delphi_adapter::config::PrivateToModels,
    /// Is the model a page's brief goes to of another family than the host's? `None`: not known, which `allow` reads as foreign.
    route_foreign: Option<bool>,
}

/// The id of a private pointer (`Library::add_private_pointer`): a hash of the kind and the locator, each as one cleaned line, so the
/// locator is not spelled in it. A host's capture of the same source (`specs/142` §2.2) is kept under the same id, so `record_research`
/// finds it by its locator.
pub fn private_pointer_id(kind: &str, locator: &str) -> String {
    let one = |s: &str, n: usize| -> String { s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect() };
    format!("private-{}", &sha256_hex(format!("{}\0{}", one(kind, 20), one(locator, 500)).as_bytes())[..16])
}

/// A short stable id from the canonical URL or identifier, not from content (`specs/055` §3.2).
pub fn source_id(canonical: &str) -> String {
    let mut slug = String::new();
    let bare = canonical.split_once("://").map(|(_, r)| r).unwrap_or(canonical);
    for c in bare.to_ascii_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(40).collect();
    let slug = slug.trim_end_matches('-');
    let h = sha256_hex(canonical.as_bytes());
    if slug.is_empty() { format!("src-{}", &h[..8]) } else { format!("{}-{}", slug, &h[..8]) }
}

/// The id a source added from the local file `canon` is given (`specs/109` §13.3, defect 3): `local-<base name>-<hash>`, where the
/// hash is the one the older scheme used, of `file:<absolute path>`. The path itself is never spelled in the id, so a pointer a host
/// is shown cannot carry the operator's home directory or user name. Stable for one path.
pub fn local_file_id(canon: &Path) -> String {
    let h = sha256_hex(format!("file:{}", canon.display()).as_bytes());
    let name = canon.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let slug: String = name.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let slug: String = slug.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-").chars().take(40).collect();
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() { format!("local-{}", &h[..8]) } else { format!("local-{}-{}", slug, &h[..8]) }
}

/// The id the same file got before [`local_file_id`]: a slug of its absolute path. Kept only to find a source already in a library.
fn legacy_file_id(canon: &Path) -> String {
    source_id(&format!("file:{}", canon.display()))
}

/// What a host is shown for a library pointer or path. A source added from a local file before [`local_file_id`] has an id that
/// spells the file's absolute path (`file-<path slug>-<hash>`); in what a host sees that segment becomes `file-<hash>`. Everything
/// else is returned as it was. The stored id and the index are untouched.
pub fn host_pointer(pointer: &str) -> String {
    const PREFIX: &str = "library/sources/";
    let Some(rest) = pointer.strip_prefix(PREFIX) else { return pointer.to_string() };
    let (id, tail) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    match id.strip_prefix("file-").and_then(|r| r.rsplit_once('-')) {
        Some((_, hash)) => format!("{PREFIX}file-{hash}{tail}"),
        None => pointer.to_string(),
    }
}

impl Library {
    /// The id for a source added from the local file `canon`: the one an earlier release gave it when that source is already here (so
    /// it is found, not added twice), else [`local_file_id`].
    pub(crate) fn id_for_local_file(&self, canon: &Path) -> String {
        let old = legacy_file_id(canon);
        if self.source_dir(&old).is_dir() { old } else { local_file_id(canon) }
    }
}

pub(crate) fn sha256_hex(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{:02x}", x)).collect()
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.as_bytes()[0].is_ascii_alphanumeric() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn dir_bytes(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_bytes(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let t = e.file_type()?;
        if t.is_symlink() {
            continue;
        }
        if t.is_dir() {
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        } else {
            std::fs::copy(e.path(), to.join(e.file_name()))?;
        }
    }
    Ok(())
}

fn headings(text: &str) -> Vec<&str> {
    text.lines().filter(|l| l.starts_with('#')).map(str::trim).collect()
}

/// A short change note with no model: sizes, and the headings that came or went.
fn change_note(old: &str, new: &str) -> String {
    let (oh, nh) = (headings(old), headings(new));
    let added: Vec<&&str> = nh.iter().filter(|h| !oh.contains(h)).take(5).collect();
    let removed: Vec<&&str> = oh.iter().filter(|h| !nh.contains(h)).take(5).collect();
    let mut s = format!("size {} -> {} bytes", old.len(), new.len());
    if !added.is_empty() {
        s.push_str(&format!("; new sections: {}", added.iter().map(|h| h.trim_start_matches('#').trim()).collect::<Vec<_>>().join(", ")));
    }
    if !removed.is_empty() {
        s.push_str(&format!("; removed sections: {}", removed.iter().map(|h| h.trim_start_matches('#').trim()).collect::<Vec<_>>().join(", ")));
    }
    s
}

struct Prepared {
    id: String,
    meta: Map<String, Value>,
    text: Option<String>,
    assets: Option<PathBuf>,
    requested: Option<Level>,
    excerpts: Option<Value>,
    /// Adopted from an added bundle at `bundle add`: the operator's add is the act of trust, so the licence is not a ceiling.
    imported: bool,
    /// What was read, as it came (`specs/142` §2.1): its bytes, who captured it and what made the text. `None` for a record that
    /// reads nothing (a private pointer, a page over the size limit).
    capture: Option<capture::Capture>,
}

impl Library {
    pub fn in_home(home: &Path) -> Library {
        Library { root: home.join("library"), support: crate::corroboration::Params::default(), retractions: crate::retractions::Policy::off(), records: Vec::new(), topic_slugs: None, text_cache: None, preview: None, fixed_now: None, workspace: None, quiet: false, writer_pack: Default::default(), private_to_models: Default::default(), route_foreign: None }
    }

    /// The same library, appending nothing to its log: what a replay of failed drafts reads with (`specs/144` §11 item 2), so it
    /// writes nothing of the library.
    pub fn quiet(mut self) -> Library {
        self.quiet = true;
        self
    }

    /// The same library holding its text cache to `max_bytes` after every capture it stores (`specs/142` §2.4 item 3).
    pub fn with_text_cache(mut self, max_bytes: Option<u64>) -> Library {
        self.text_cache = max_bytes;
        self
    }

    /// The same library, writing nothing: [`Library::store`] leaves in `slot` the record it would have written (a dry run).
    pub(crate) fn previewing(mut self, slot: std::sync::Arc<std::sync::Mutex<Option<Value>>>) -> Library {
        self.preview = Some(slot);
        self
    }

    /// The same library, stamping what it stores with `now` (RFC 3339) instead of the clock.
    pub(crate) fn stamped(mut self, now: &str) -> Library {
        self.fixed_now = Some(now.to_string());
        self
    }

    /// The same library, whose page check resolves `[s-kb-...]` and `[f-...]` markers against `records` (and nothing else).
    pub fn with_records(mut self, records: Vec<page_check::KbRecord>) -> Library {
        self.records = records;
        self
    }

    /// The same library, whose page check also checks a topic page's key terms, start here and see also against `slugs`.
    pub fn with_topic_slugs(mut self, slugs: std::collections::BTreeSet<String>) -> Library {
        self.topic_slugs = Some(slugs);
        self
    }

    /// The same library, whose pages are labelled with the handling and research records of the workspace `ws` (`specs/141` §2.2).
    pub fn with_workspace(mut self, ws: &Path) -> Library {
        self.workspace = Some(ws.to_path_buf());
        self
    }

    /// The workspace a page's label reads, if one was given.
    pub fn workspace(&self) -> Option<&Path> {
        self.workspace.as_deref()
    }

    /// The same library with the operator's `[library] private_to_models`: the default is `all` (`specs/141` §2.4 item 2).
    pub fn with_private_to_models(mut self, mode: delphi_adapter::config::PrivateToModels) -> Library {
        self.private_to_models = mode;
        self
    }

    /// The same library for a brief whose model route is (`true`) or is not (`false`) of another family than the host's: what
    /// `[library] private_to_models = "allow"` decides by (`specs/141` §10 item 4).
    pub fn with_route_foreign(mut self, foreign: bool) -> Library {
        self.route_foreign = Some(foreign);
        self
    }

    /// What `[library] private_to_models` says for this library.
    pub fn private_to_models(&self) -> delphi_adapter::config::PrivateToModels {
        self.private_to_models
    }

    /// The same library counting corroboration with the operator's numbers.
    pub fn with_support(mut self, p: crate::corroboration::Params) -> Library {
        self.support = p;
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn sources_dir(&self) -> PathBuf {
        self.root.join("sources")
    }

    pub fn source_dir(&self, id: &str) -> PathBuf {
        self.sources_dir().join(id)
    }

    fn ensure(&self) -> std::io::Result<()> {
        for d in ["sources", "claims", "pages"] {
            std::fs::create_dir_all(self.root.join(d))?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&self.root, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }

    /// Bytes the sources hold now.
    pub fn used_bytes(&self) -> u64 {
        dir_bytes(&self.sources_dir())
    }

    pub fn read_meta(&self, id: &str) -> Option<Value> {
        if !valid_id(id) {
            return None;
        }
        serde_json::from_slice(&std::fs::read(self.source_dir(id).join("meta.json")).ok()?).ok()
    }

    /// Every source's record, by id.
    pub fn list(&self) -> Vec<(String, Value)> {
        let Ok(rd) = std::fs::read_dir(self.sources_dir()) else { return Vec::new() };
        let mut out: Vec<(String, Value)> = rd.flatten().filter_map(|e| e.file_name().to_str().map(String::from)).filter_map(|id| self.read_meta(&id).map(|m| (id, m))).collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// The full-text sources the knowledge index may read: not private, not purged, with text (`specs/055` §2). A private
    /// source stays out of the index, so no search, serve or export path can carry it.
    pub fn indexable(&self) -> Vec<(String, PathBuf)> {
        self.list()
            .into_iter()
            .filter(|(_, m)| !is_private(m) && m["purged"].is_null() && m["capture_level"] == "full")
            .map(|(id, _)| {
                let p = self.source_dir(&id).join("source.md");
                (id, p)
            })
            .filter(|(_, p)| p.is_file())
            .collect()
    }

    /// The sources kept as excerpts that the knowledge index may read (`specs/119` §3 item 6): not private, not purged, held as
    /// excerpts, by their `excerpts.md` (the passages only, never their context).
    pub fn indexable_excerpts(&self) -> Vec<(String, PathBuf)> {
        self.list()
            .into_iter()
            .filter(|(_, m)| !is_private(m) && m["purged"].is_null() && m["capture_level"] == "excerpts")
            .map(|(id, _)| {
                let p = self.source_dir(&id).join("excerpts.md");
                (id, p)
            })
            .filter(|(_, p)| p.is_file())
            .collect()
    }

    /// The bytes of a source's kept text (`source.md`), 0 when none is held. A size; no text.
    pub(crate) fn held_text_bytes(&self, id: &str) -> u64 {
        if !valid_id(id) {
            return 0;
        }
        std::fs::metadata(self.source_dir(id).join("source.md")).map(|m| m.len()).unwrap_or(0)
    }

    pub(crate) fn log(&self, event: &str, data: Value) {
        use std::io::Write;
        if self.quiet {
            return;
        }
        // `specs/138a` §14.2 item 3: a forget, a redaction or a retention cut of the library raises the app cache's forget epoch.
        if let Some(why) = crate::app_cache::library_event(event, &data) {
            crate::app_cache::raise_or_log(&self.root, why);
        }
        let line = json!({"ts": delphi_core::time::now_rfc3339(), "event": event, "data": data});
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.root.join("log.jsonl")) {
            let _ = writeln!(f, "{}", line);
        }
    }

    /// The level a capture ends at, and why it is not the one asked for. Licence first (`specs/055` §3.3), then the
    /// budgets (§3.6).
    fn decide(&self, meta: &Map<String, Value>, requested: Option<Level>, text: Option<&str>, asset_bytes: u64, imported: bool, b: &Budgets) -> Result<(Level, Vec<String>), String> {
        let licence = meta.get("licence").and_then(Value::as_str).unwrap_or("unknown");
        let private = is_private(&Value::Object(meta.clone()));
        let unknown = licence.trim().eq_ignore_ascii_case("unknown");
        let held = meta.get("text_held").is_some_and(|v| v == true);
        let ceiling = if private || held || imported || matches!(classify(licence), Licence::Open { .. } | Licence::Internal) { Level::Full } else { Level::Excerpts };
        let default = if unknown { Level::Pointer } else { ceiling };
        let mut level = requested.unwrap_or(default);
        if level > ceiling {
            return Err(format!("licence `{}` allows at most excerpts; pass --private to keep a full copy for your own use (it never leaves the install)", licence));
        }
        let mut notes = Vec::new();
        if level == Level::Full && text.is_none() {
            level = Level::Pointer;
            notes.push("no text was captured; kept as a pointer".into());
        }
        if level == Level::Full {
            let tl = text.map(|t| t.len() as u64).unwrap_or(0);
            if tl > b.text {
                notes.push(format!("the text is {} bytes, over the {}-byte limit for one source's text; kept as excerpts (raise it for this source with --max-text-mib)", tl, b.text));
                level = Level::Excerpts;
            } else if tl + asset_bytes > b.source {
                notes.push(format!("text and assets are {} bytes, over the {}-byte limit for one source; kept as excerpts (raise it with --max-source-mib)", tl + asset_bytes, b.source));
                level = Level::Excerpts;
            } else if self.used_bytes() + tl + asset_bytes > b.library {
                notes.push(format!("the library budget of {} bytes would be exceeded; kept as a pointer (nothing is evicted)", b.library));
                level = Level::Pointer;
            }
        }
        Ok((level, notes))
    }

    fn store(&self, mut p: Prepared, b: &Budgets) -> Result<Stored, String> {
        if !valid_id(&p.id) {
            return Err(format!("`{}` is not a valid source id", p.id));
        }
        let licence = p.meta.get("licence").and_then(Value::as_str).unwrap_or("unknown").to_string();
        // `specs/142` §2.3 item 1: the text is stored in one normal form, and `text_sha256` is the hash of exactly what is stored. It is
        // taken here, before a level below full drops the text, so a pointer still records what was read.
        // A record with no capture (an archived copy, a workspace document) is stored as it always was.
        if p.capture.is_some() {
            p.text = p.text.map(|t| capture::normalise(&t));
        }
        let text_sha = p.text.as_deref().map(|t| sha256_hex(t.as_bytes()));
        let asset_bytes = p.assets.as_deref().map(dir_bytes).unwrap_or(0) + p.capture.as_ref().map_or(0, |c| c.raw.len() as u64);
        let (mut level, notes) = self.decide(&p.meta, p.requested, p.text.as_deref(), asset_bytes, p.imported, b)?;
        if let Some(t) = &p.text {
            p.meta.insert("work_bytes".into(), json!(t.len()));
        }
        // `specs/142` §2.6 item 1: whatever level this capture is kept at, a text read now is summarised. What the model is sent waits
        // in the summary queue on this machine until the summary is written.
        let in_hand = if p.capture.is_some() && self.preview.is_none() { p.text.clone().zip(text_sha.clone()) } else { None };
        let summarise = |id: &str| {
            if let Some((t, sha)) = &in_hand {
                crate::source_summary::queue(self, id, sha, t);
            }
        };
        if level != Level::Full {
            p.text = None;
            p.assets = None;
        }
        if self.preview.is_none() {
            self.ensure().map_err(|e| e.to_string())?;
        }
        let old = self.read_meta(&p.id);
        let old_level = old.as_ref().and_then(|m| m["capture_level"].as_str()).and_then(Level::parse);
        // Passages a research run kept (`specs/119` §3 item 6) make a pointer an excerpts source; capturing the page again as a pointer
        // keeps them, so the same page read again is the same capture and a changed one carries them forward.
        if level == Level::Pointer && old_level == Some(Level::Excerpts) && old.as_ref().is_some_and(|o| o["purged"].is_null()) && !self.excerpts(&p.id).is_empty() {
            level = Level::Excerpts;
        }
        let old_text = std::fs::read_to_string(self.source_dir(&p.id).join("source.md")).ok();
        let now = self.fixed_now.clone().unwrap_or_else(delphi_core::time::now_rfc3339);
        // `specs/142` §2.2 item 3: the daemon reading an address a host handed over. The same text confirms the host's capture; other
        // text is the daemon's own new version, whatever level each is kept at.
        let confirming = p.capture.as_ref().is_some_and(|c| c.captured_by == "daemon") && self.capture_record(&p.id).is_some_and(|r| capture::unconfirmed_host(&r));
        if let Some(o) = &old {
            let purged = !o["purged"].is_null();
            // A pointer with no hash is the same capture when its citation and licence are.
            let hash = p.meta.get("content_hash").cloned().unwrap_or(Value::Null);
            let same = o["content_hash"] == hash && old_level == Some(level) && (hash.is_string() || (o["licence"] == p.meta["licence"] && o["title"] == p.meta["title"] && o["canonical_url"] == p.meta.get("canonical_url").cloned().unwrap_or(Value::Null)));
            // A re-extraction (`specs/142` §2.1 item 5) brings the same bytes on purpose: its text is checked to differ before it comes here.
            let remade = p.capture.as_ref().is_some_and(|c| c.remade);
            if same && !purged && !remade {
                let mut m = o.clone();
                m["last_checked"] = json!(now);
                if let Some(slot) = &self.preview {
                    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(json!({"meta": m, "capture": self.capture_record(&p.id), "revisit": true}));
                    return Ok(Stored { id: p.id, level, outcome: Outcome::Unchanged, notes });
                }
                if confirming {
                    self.confirm_host_capture(&p.id, &p.meta, &now, &mut m)?;
                }
                self.write_json(&self.source_dir(&p.id).join("meta.json"), &m)?;
                // The same bytes again: a revisit on the capture's record, not a second copy (`specs/142` §2.1 item 3).
                self.revisit(&p.id, &now, p.capture.as_ref(), text_sha.as_deref(), false)?;
                summarise(&p.id);
                // a revisit is a use (`specs/142` §2.4 item 2)
                self.note_use(&[p.id.as_str()], delphi_core::time::parse_rfc3339(&now).unwrap_or(0));
                if confirming {
                    self.refresh_citing(&p.id);
                }
                return Ok(Stored { id: p.id, level, outcome: Outcome::Unchanged, notes });
            }
            // Other bytes and the same text (the markup or a timestamp changed, the words did not): a revisit marked `raw_changed`,
            // no new version and no re-anchoring. Only against a capture whose record states its text and whose text was not removed.
            let same_text = text_sha.as_deref().is_some_and(|t| self.capture_record(&p.id).is_some_and(|r| r["text_sha256"] == t && r["evicted"]["text"].is_null() && r["purged"].is_null()));
            if same_text && !purged && (old_level == Some(level) || confirming) && p.capture.is_some() {
                let mut m = o.clone();
                m["last_checked"] = json!(now);
                if let Some(slot) = &self.preview {
                    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(json!({"meta": m, "capture": self.capture_record(&p.id), "revisit": true}));
                    return Ok(Stored { id: p.id, level, outcome: Outcome::Unchanged, notes });
                }
                if confirming {
                    self.confirm_host_capture(&p.id, &p.meta, &now, &mut m)?;
                }
                self.write_json(&self.source_dir(&p.id).join("meta.json"), &m)?;
                self.revisit(&p.id, &now, p.capture.as_ref(), text_sha.as_deref(), true)?;
                summarise(&p.id);
                self.note_use(&[p.id.as_str()], delphi_core::time::parse_rfc3339(&now).unwrap_or(0));
                if confirming {
                    self.refresh_citing(&p.id);
                }
                return Ok(Stored { id: p.id, level, outcome: Outcome::Unchanged, notes });
            }
            if !purged && !confirming && old_level.is_some_and(|ol| ol > level) && old_text.is_some() {
                let mut notes = notes;
                notes.push(format!("the stored capture is {} and this one would be {}; nothing was changed (`delphi sources purge {}` first to replace it)", old_level.unwrap().as_str(), level.as_str(), p.id));
                return Ok(Stored { id: p.id, level, outcome: Outcome::KeptRicher, notes });
            }
        }
        let version = old.as_ref().and_then(|o| o["version"].as_str()).and_then(|v| v.parse::<u64>().ok()).map(|v| v + 1).unwrap_or(1);
        p.meta.insert("capture_level".into(), json!(level.as_str()));
        p.meta.insert("version".into(), json!(version.to_string()));
        p.meta.insert("last_checked".into(), json!(now));
        p.meta.entry("retrieved").or_insert(json!(now));
        p.meta.insert("licence".into(), json!(licence));
        p.meta.insert("status".into(), json!("not validated"));
        p.meta.entry("cited_by").or_insert(json!([]));
        if let Some(o) = &old {
            // `cited_by` is the daemon's record of who relied on the source; a new capture keeps it
            if let Some(c) = o.get("cited_by").filter(|c| c.as_array().is_some_and(|a| !a.is_empty())) {
                p.meta.insert("cited_by".into(), c.clone());
            }
            // where an acquired source came from stays with it across versions (`specs/055` §8)
            for k in ["acquired", "archive_notice"] {
                if let Some(v) = o.get(k) {
                    p.meta.entry(k.to_string()).or_insert(v.clone());
                }
            }
            if !p.meta.contains_key("work_bytes") {
                if let Some(w) = o.get("work_bytes") {
                    p.meta.insert("work_bytes".into(), w.clone());
                }
            }
            if p.excerpts.is_none() && level != Level::Pointer {
                let old_ex = self.excerpts(&p.id);
                if !old_ex.is_empty() {
                    p.excerpts = Some(Value::Array(excerpts::carry_forward(&old_ex, p.text.as_deref(), version)));
                }
            }
        }
        if let (Some(ot), Some(nt)) = (&old_text, &p.text) {
            p.meta.insert("change_note".into(), json!(change_note(ot, nt)));
        }
        // A retraction mark survives a new version of the capture (`specs/101` §4): the new record would otherwise drop it and the source
        // would count again. It is carried whether or not the caller has a snapshot; only a snapshot lifts it.
        if let Some(r) = old.as_ref().map(|o| &o["retraction"]).filter(|r| r.is_object()) {
            p.meta.insert("retraction".into(), r.clone());
        }

        // A dry run stops here, with the record exactly as it would be written.
        if let Some(slot) = &self.preview {
            let capture = p.capture.as_ref().map(|c| capture::record(c, text_sha.as_deref(), &p.meta["retrieved"], capture::rights_of(&p.meta, p.imported), version));
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(json!({"meta": Value::Object(p.meta.clone()), "capture": capture, "revisit": false}));
            let outcome = if old.is_some() { Outcome::NewVersion(version) } else { Outcome::Added };
            return Ok(Stored { id: p.id, level, outcome, notes });
        }
        let stage = self.root.join(".staging").join(format!("{}-{}", p.id, std::process::id()));
        let _ = std::fs::remove_dir_all(&stage);
        let built = (|| -> Result<(), String> {
            std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
            self.write_json(&stage.join("meta.json"), &Value::Object(p.meta.clone()))?;
            if let Some(t) = &p.text {
                std::fs::write(stage.join("source.md"), t).map_err(|e| e.to_string())?;
            }
            // The capture's record, and its bytes where its text is kept (`specs/142` §2.1 item 1). Written once, here.
            if let Some(c) = &p.capture {
                if p.text.is_some() {
                    std::fs::write(stage.join(capture::RAW), &c.raw).map_err(|e| e.to_string())?;
                }
                let rights = capture::rights_of(&p.meta, p.imported);
                self.write_json(&stage.join(capture::RECORD), &capture::record(c, text_sha.as_deref(), &p.meta["retrieved"], rights, version))?;
            }
            if level != Level::Pointer {
                let empty = json!([]);
                if let Some(x) = p.excerpts.as_ref().or((level == Level::Excerpts).then_some(&empty)) {
                    self.write_excerpts(&stage, &Value::Object(p.meta.clone()), x.as_array().map(Vec::as_slice).unwrap_or_default())?;
                }
            }
            if let Some(a) = &p.assets {
                if a.is_dir() {
                    copy_tree(a, &stage.join("assets")).map_err(|e| e.to_string())?;
                }
            }
            Ok(())
        })();
        if let Err(e) = built {
            let _ = std::fs::remove_dir_all(&stage);
            return Err(e);
        }
        let dest = self.source_dir(&p.id);
        let outcome = if old.is_some() {
            let purged = old.as_ref().is_some_and(|o| !o["purged"].is_null());
            let keep = dest.join("versions");
            let old_n = version - 1;
            for e in std::fs::read_dir(&dest).map_err(|e| e.to_string())?.flatten() {
                let name = e.file_name();
                // Pinned excerpts belong to the source, not to one version (`specs/142` §2.3 item 5); a takedown has removed them.
                if name == "versions" || (name == excerpts::PINNED && !purged) {
                    continue;
                }
                if purged {
                    let _ = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
                } else {
                    let to = keep.join(old_n.to_string());
                    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
                    std::fs::rename(e.path(), to.join(&name)).map_err(|e| e.to_string())?;
                }
            }
            for e in std::fs::read_dir(&stage).map_err(|e| e.to_string())?.flatten() {
                std::fs::rename(e.path(), dest.join(e.file_name())).map_err(|e| e.to_string())?;
            }
            let _ = std::fs::remove_dir_all(&stage);
            Outcome::NewVersion(version)
        } else {
            std::fs::rename(&stage, &dest).map_err(|e| e.to_string())?;
            Outcome::Added
        };
        if old.is_some() {
            self.reanchor_claims(&p.id, p.text.as_deref(), version);
        }
        // The block index of held text (`specs/142` §2.5 item 4): a held capture's blocks are written as it is kept.
        crate::held_text::index_source(self, &p.id);
        summarise(&p.id);
        self.log("capture", json!({"id": p.id, "level": level.as_str(), "version": version, "content_hash": p.meta.get("content_hash")}));
        // Checked against the local snapshot after the capture is in place, so it adds no step before a source is kept (`specs/101` §4 item 3).
        self.check_retraction(&p.id);
        // The cache cap (`specs/142` §2.4 item 3): what this capture took the cache past, the least recently used give up.
        if let Some(max) = self.text_cache {
            self.cap_text_cache(max, &p.id, delphi_core::time::parse_rfc3339(&now).unwrap_or(0));
        }
        Ok(Stored { id: p.id, level, outcome, notes })
    }

    fn write_json(&self, path: &Path, v: &Value) -> Result<(), String> {
        std::fs::write(path, serde_json::to_vec_pretty(v).unwrap_or_default()).map_err(|e| format!("{}: {}", path.display(), e))
    }

    fn base_meta(opts: &AddOpts, kind: &str, title: &str) -> Map<String, Value> {
        let licence = opts.licence.clone().unwrap_or_else(|| "unknown".into());
        let mut m = Map::new();
        m.insert("type".into(), json!(kind));
        m.insert("title".into(), json!(opts.title.clone().unwrap_or_else(|| title.to_string())));
        m.insert("licence".into(), json!(licence.trim()));
        if let Some(r) = &opts.rights_holder {
            m.insert("rights_holder".into(), json!(r));
        }
        let share_alike = matches!(classify(&licence), Licence::Open { share_alike: true, .. });
        m.insert("share_alike".into(), json!(share_alike));
        if let Some(d) = &opts.doi {
            m.insert("DOI".into(), json!(d));
        }
        if opts.private {
            m.insert("private".into(), json!(true));
        }
        m.insert("fetch_mode".into(), json!("operator"));
        m
    }

    /// Fill `attribution_text` where the licence needs one, from the record alone.
    fn attribute(meta: &mut Map<String, Value>, given: Option<&String>, origin_hint: &str) {
        let licence = meta["licence"].as_str().unwrap_or("").to_string();
        let needs = matches!(classify(&licence), Licence::Open { attribution: true, .. });
        let text = match given {
            Some(t) => Some(t.clone()),
            None if needs => {
                let who = meta.get("rights_holder").and_then(Value::as_str).unwrap_or(origin_hint).to_string();
                let sa = if meta["share_alike"] == true { " Share-alike: derivatives carry the same licence." } else { "" };
                Some(format!("\"{}\", {}, licensed {}.{}", meta["title"].as_str().unwrap_or(""), who, licence, sa))
            }
            None => None,
        };
        if let Some(t) = text {
            meta.insert("attribution_text".into(), json!(t));
        }
    }

    /// The record a web page starts from: its address without a fragment, the source id that address gives, and the fields every capture has.
    /// The text a snapshot is stored as: its title as a heading, then its text, in the stored normal form. What `text_sha256` is the
    /// hash of, and what an anchor's position counts in.
    pub fn capture_text(snap: &crate::fact_fetch::Snapshot) -> String {
        capture::stored_text(snap.title.for_daemon(), snap.text.for_daemon())
    }

    fn url_record(url: &str, opts: &AddOpts) -> Result<(String, String, Map<String, Value>), String> {
        let canonical = delphi_adapter::reqwest::Url::parse(url).map_err(|_| "not a URL".to_string()).map(|mut u| {
            u.set_fragment(None);
            u.to_string()
        })?;
        let id = source_id(&canonical);
        let host = delphi_adapter::reqwest::Url::parse(&canonical).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
        let mut meta = Self::base_meta(opts, "webpage", &host);
        meta.insert("URL".into(), json!(canonical));
        meta.insert("canonical_url".into(), json!(canonical));
        Ok((canonical, id, meta))
    }

    /// `policy`, refusing the hosts this library's operator rejected (`specs/098` §20.3 R6) when the caller set no home of its own:
    /// every fetch the library makes (a capture, a re-check, an archive lookup) goes through it.
    pub(crate) fn guarded(&self, policy: &FetchPolicy) -> FetchPolicy {
        let mut p = policy.clone();
        if p.operator_home.is_none() {
            p.operator_home = Some(self.root.parent().unwrap_or(&self.root).to_path_buf());
        }
        p
    }

    /// Capture a URL through the V2a fetcher (`specs/055` §3.4).
    pub async fn add_url(&self, policy: &FetchPolicy, url: &str, opts: &AddOpts, budgets: &Budgets) -> Result<Stored, String> {
        let b = Budgets { text: opts.raise_text.unwrap_or(budgets.text), source: opts.raise_source.unwrap_or(budgets.source), ..*budgets };
        let (canonical, id, meta) = Self::url_record(url, opts)?;
        let mut policy = self.guarded(policy);
        policy.max_bytes = b.text as usize;
        match fetch_snapshot_checked(&policy, &canonical).await {
            Err(e) if e.refusal == Refusal::TooLarge => {
                let mut notes = vec![format!("the page is over the {}-byte text limit; kept as a pointer (raise it with --max-text-mib)", b.text)];
                let mut s = self.store(Prepared { id, meta, text: None, assets: None, requested: Some(Level::Pointer), excerpts: None, imported: false, capture: None }, &b)?;
                s.notes.append(&mut notes);
                Ok(s)
            }
            Err(e) => Err(e.to_string()),
            Ok((snap, _evidence)) => self.store_snapshot(id, meta, &canonical, &snap, opts, &b, b.text),
        }
    }

    /// Capture a page the daemon has already fetched (`specs/112` §4.3): the snapshot a research run read is the one that is kept and
    /// hashed, so the page is not fetched a second time. Everything else is what [`Library::add_url`] does with the snapshot it fetches
    /// itself: the same record, the same licence reading, the same cloaking and size rules. No request leaves from here (unless
    /// `opts.save_images` asks for the page's images, which a research run never does: its pictures are its keep step's).
    pub fn add_fetched(&self, url: &str, snap: &crate::fact_fetch::Snapshot, opts: &AddOpts, budgets: &Budgets) -> Result<Stored, String> {
        let b = Budgets { text: opts.raise_text.unwrap_or(budgets.text), source: opts.raise_source.unwrap_or(budgets.source), ..*budgets };
        let (canonical, id, meta) = Self::url_record(url, opts)?;
        self.store_snapshot(id, meta, &canonical, snap, opts, &b, snap.size as u64)
    }

    /// Keep the pictures a research run saved for a source whose text is kept (`specs/112` §4 item 1; the picture step is
    /// `research_images`, which decided each picture's licence by code and wrote the files into `dir`). The files go to the
    /// source's `assets/`, where pages find them, and each one's record (file, address, licence, author, attribution line) goes into
    /// the source's own record as `images` (the licence record of `specs/118` §2 item 1, merged with the records it already lists by
    /// file). Only a source held in full, not purged, takes pictures; a file whose name is not a plain picture name is left out; the per-source and library budgets hold.
    /// Returns how many pictures the source now lists.
    pub fn attach_pictures(&self, id: &str, dir: &Path, records: &[Value], budgets: &Budgets) -> Result<usize, String> {
        let meta = self.read_meta(id).ok_or("no such source")?;
        if meta["capture_level"] != "full" || !meta["purged"].is_null() {
            return Err("pictures are kept only with a source whose text is kept".into());
        }
        let plain = |name: &str| !name.is_empty() && name.len() <= 100 && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') && matches!(name.rsplit_once('.').map(|(_, e)| e), Some("png" | "jpg" | "gif" | "webp"));
        let kept: Vec<&Value> = records.iter().filter(|r| r["file"].as_str().is_some_and(|f| plain(f) && dir.join(f).is_file())).collect();
        // A PNG drawn from an SVG brings the SVG with it, for the record (`specs/118` §4 item 2); it counts against the budgets too.
        let originals: Vec<&str> = kept.iter().filter_map(|r| assets::svg_original(r)).filter(|f| dir.join(f).is_file()).collect();
        let bytes: u64 = kept.iter().filter_map(|r| r["file"].as_str()).chain(originals.iter().copied()).filter_map(|f| std::fs::metadata(dir.join(f)).ok()).map(|m| m.len()).sum();
        let held = dir_bytes(&self.source_dir(id));
        if held + bytes > budgets.source || self.used_bytes() + bytes > budgets.library {
            return Err("the pictures would pass the source's or the library's budget; none was kept".into());
        }
        let assets = self.source_dir(id).join("assets");
        std::fs::create_dir_all(&assets).map_err(|e| e.to_string())?;
        for f in kept.iter().filter_map(|r| r["file"].as_str()).chain(originals.iter().copied()) {
            std::fs::copy(dir.join(f), assets.join(f)).map_err(|e| format!("{}: {}", f, e))?;
        }
        drop(meta);
        let records: Vec<Value> = kept.iter().map(|r| (*r).clone()).collect();
        let listed = self.set_asset_records(id, &records)?;
        self.log("pictures", json!({"id": id, "count": kept.len(), "bytes": bytes}));
        Ok(listed)
    }

    /// Keep one snapshot as a source. `limit` is the byte cap the snapshot was fetched under, for the note a truncated page gets.
    #[allow(clippy::too_many_arguments)]
    fn store_snapshot(&self, id: String, mut meta: Map<String, Value>, canonical: &str, snap: &crate::fact_fetch::Snapshot, opts: &AddOpts, b: &Budgets, limit: u64) -> Result<Stored, String> {
        let title = snap.title.for_daemon().clone();
        if !title.is_empty() && opts.title.is_none() {
            meta.insert("title".into(), json!(title));
        }
        meta.insert("retrieved".into(), json!(snap.retrieved));
        meta.insert("content_hash".into(), json!(format!("sha256:{}", snap.id)));
        meta.insert("origin".into(), json!(snap.origin));
        meta.insert("source_class".into(), json!(SourceList::default().classify(snap.final_url.for_daemon()).class.as_str()));
        // What corroboration (`specs/098` §7.6) needs to know, frozen at capture so that a list edited later cannot count for a
        // claim captured earlier: whether the class is Weak only by default, and the trusted-list entry that covered the host.
        meta.insert("source_unfamiliar".into(), json!(SourceList::default().unfamiliar(snap.final_url.for_daemon())));
        if let Some(entry) = crate::research_setup::lists(&self.root, self.root.parent().unwrap_or(&self.root)).ok().and_then(|l| l.allows_url(canonical).cloned()) {
            meta.insert("trusted_entry".into(), json!({"host": entry.host, "topics": entry.topics, "added": entry.added}));
        }
        meta.insert("tags".into(), json!([]));
        if let Some((_, l)) = snap.headers.for_daemon().iter().find(|(k, _)| k == "content-language") {
            meta.insert("language".into(), json!(l.split(',').next().unwrap_or("").trim()));
        }
        let found = meta::read(canonical, snap.headers.for_daemon(), &String::from_utf8_lossy(snap.body_for_daemon()), snap.text.for_daemon(), opts.doi.as_deref());
        for (k, v) in found.fields {
            let set_by_operator = (k == "title" && opts.title.is_some()) || (k == "licence" && opts.licence.is_some()) || (k == "rights_holder" && opts.rights_holder.is_some());
            if !set_by_operator {
                meta.insert(k, v);
            }
        }
        let licence = meta["licence"].as_str().unwrap_or("unknown").to_string();
        meta.insert("share_alike".into(), json!(matches!(classify(&licence), Licence::Open { share_alike: true, .. })));
        Self::attribute(&mut meta, opts.attribution_text.as_ref(), &snap.origin);
        let mut notes = found.notes;
        let mut requested = opts.level;
        if snap.cloaked {
            meta.insert("cloaked".into(), json!(true));
            notes.push("the page showed different text to a browser than to the daemon (cloaking); kept as a pointer".into());
            requested = Some(Level::Pointer);
        }
        let (text, over) = if snap.truncated { (None, true) } else { (Some(Self::capture_text(snap)), false) };
        if over {
            notes.push(format!("the page is over the {}-byte text limit; kept as a pointer", limit));
            requested = Some(Level::Pointer);
        }
        // `specs/119` §3 item 2: under `private_text` a page that no licence lets the library keep whole is kept whole as a private source.
        let closed = !matches!(classify(&licence), Licence::Open { .. } | Licence::Internal);
        if opts.keep_closed_privately && closed && requested.is_none() && text.is_some() && !is_private(&Value::Object(meta.clone())) {
            meta.insert("private".into(), json!(true));
            meta.insert("kept_privately".into(), json!("unknown_licence"));
            notes.push("no licence lets the library keep this page whole; kept in full as a private source (`[library] unknown_licence = \"private_text\"`)".into());
            requested = Some(Level::Full);
        }
        // `specs/142` §2.5 item 2: under `local_text` such a page is kept whole for local reading, `rights: held`, marked `text_held`.
        if opts.keep_closed_held && !opts.keep_closed_privately && closed && requested.is_none() && text.is_some() && !is_private(&Value::Object(meta.clone())) {
            meta.insert("text_held".into(), json!(true));
            notes.push("no licence lets the library copy this page; its whole text is kept for local reading only (`text_held`): searched here, quoted at most 300 characters at a time in anything that leaves".into());
            requested = Some(Level::Full);
        }
        let by = if opts.by_operator { "operator" } else { "daemon" };
        let capture = capture::Capture { raw: snap.body_for_daemon().to_vec(), media_type: snap.content_type.clone(), captured_by: by.into(), fetched: Some((snap.final_url.for_daemon().clone(), snap.status)), extractor: (crate::fact_fetch::EXTRACTOR_NAME, Some(crate::fact_fetch::EXTRACTOR_VERSION)), remade: false };
        let mut s = self.store(Prepared { id, meta, text, assets: None, requested, excerpts: None, imported: false, capture: Some(capture) }, b)?;
        // A page expanded with its pictures (`specs/118` §1 E-3): the same gates, licence decision and record as a research run's
        // pictures (`research_images::keep_for_source`), so a picture kept here has its licence record. At most three a page.
        if opts.save_images && s.level == Level::Full && matches!(s.outcome, Outcome::Added | Outcome::NewVersion(_)) {
            let trusted = crate::research_setup::lists(&self.root, self.root.parent().unwrap_or(&self.root)).unwrap_or_else(|_| delphi_adapter::research::trusted::TrustedList::parse(include_str!("../../../context/sources/trusted.toml"), None).unwrap());
            if let Ok(transport) = delphi_adapter::research::transport::HttpTransport::new() {
                let rules = crate::research_images::PictureRules { transport: &transport, list: &trusted, per_source: 3, left: 3, svg: opts.save_svg };
                let got = crate::research_images::keep_for_source(self, &s.id, canonical, &String::from_utf8_lossy(snap.body_for_daemon()), &rules, None);
                if !got.kept.is_empty() {
                    notes.push(format!("{} picture(s) kept with their licence record", got.kept.len()));
                }
            }
        }
        notes.append(&mut s.notes);
        s.notes = notes;
        Ok(s)
    }

    /// A source Delphi did not read and does not hold (`specs/113` §2 item 4, §3 item 1): what a host read through its own tools, a
    /// file of the operator's ingested by reference, a person. It is stored as a private pointer: the locator, the title, the date and
    /// (for a file) its hash, never a body. It is private, so it never leaves the install, is never indexed, and is never fetched; it has
    /// no address and no origin of the daemon's, so it never counts as an origin for corroboration (`Library::cites_of`). The id is a
    /// hash of the kind and locator, so the locator is not spelled in it. Returns the source id.
    pub fn add_private_pointer(&self, kind: &str, locator: &str, title: &str, retrieved: &str, content_hash: Option<&str>) -> Result<String, String> {
        let one = |s: &str, n: usize| -> String { s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect() };
        let (locator, title) = (one(locator, 500), one(title, 300));
        if locator.is_empty() {
            return Err("a private source names where it is (its locator)".into());
        }
        let kind = one(kind, 20);
        let id = private_pointer_id(&kind, &locator);
        let opts = AddOpts { private: true, ..Default::default() };
        let mut meta = Self::base_meta(&opts, if kind == "file" { "document" } else { kind.as_str() }, if title.is_empty() { "untitled" } else { title.as_str() });
        meta.insert("source_kind".into(), json!(kind));
        meta.insert("locator".into(), json!(locator));
        meta.insert("fetch_mode".into(), json!("host_reported"));
        meta.insert("retrieved".into(), json!(one(retrieved, 40)));
        if let Some(h) = content_hash {
            meta.insert("content_hash".into(), json!(one(h, 80)));
        }
        meta.insert("tags".into(), json!([]));
        Ok(self.store(Prepared { id, meta, text: None, assets: None, requested: Some(Level::Pointer), excerpts: None, imported: false, capture: None }, &Budgets::default())?.id)
    }

    /// Capture a local text or Markdown file the operator names.
    pub fn add_file(&self, path: &Path, opts: &AddOpts, budgets: &Budgets) -> Result<Stored, String> {
        let b = Budgets { text: opts.raise_text.unwrap_or(budgets.text), source: opts.raise_source.unwrap_or(budgets.source), ..*budgets };
        let canon = path.canonicalize().map_err(|e| format!("{}: {}", path.display(), e))?;
        let len = std::fs::metadata(&canon).map_err(|e| e.to_string())?.len();
        let bytes = if len > b.text { Vec::new() } else { std::fs::read(&canon).map_err(|e| format!("{}: {}", canon.display(), e))? };
        let name = canon.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        let (text, requested, mut notes) = if len > b.text {
            (None, Some(opts.level.map_or(Level::Excerpts, |l| l.min(Level::Excerpts))), vec![format!("the file is {} bytes, over the {}-byte limit for one source's text, so it was not read; raise it with --max-text-mib", len, b.text)])
        } else {
            let t = String::from_utf8(bytes.clone()).map_err(|_| "not a UTF-8 text or Markdown file".to_string())?;
            (Some(t), opts.level, Vec::new())
        };
        let id = self.id_for_local_file(&canon);
        let mut meta = Self::base_meta(opts, "document", name);
        meta.insert("retrieved".into(), json!(delphi_core::time::now_rfc3339()));
        if len <= b.text {
            meta.insert("content_hash".into(), json!(format!("sha256:{}", sha256_hex(&bytes))));
        }
        meta.insert("tags".into(), json!([]));
        Self::attribute(&mut meta, opts.attribution_text.as_ref(), "operator");
        // The file's own bytes are the capture's `raw`; its text is those bytes in the stored normal form, so nothing extracted it.
        let capture = (len <= b.text).then(|| capture::Capture { raw: bytes, media_type: if name.ends_with(".md") { "text/markdown" } else { "text/plain" }.into(), captured_by: "operator".into(), fetched: None, extractor: ("plain-text", None), remade: false });
        let mut s = self.store(Prepared { id, meta, text, assets: None, requested, excerpts: None, imported: false, capture }, &b)?;
        notes.append(&mut s.notes);
        s.notes = notes;
        Ok(s)
    }

    /// Takedown (`specs/055` §3.7): delete the capture (text, assets, versions, excerpts), keep the citation and the hash.
    /// Returns the bytes removed, or `None` if the source is unknown. Logged.
    pub fn purge(&self, id: &str) -> Result<Option<u64>, String> {
        let Some(mut meta) = self.read_meta(id) else { return Ok(None) };
        let dir = self.source_dir(id);
        let before = dir_bytes(&dir);
        for e in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            if e.file_name() == "meta.json" || e.file_name() == capture::RECORD {
                continue;
            }
            let _ = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
        }
        meta["capture_level"] = json!("pointer");
        meta["purged"] = json!(delphi_core::time::now_rfc3339());
        // The bodies are gone; the capture's record stays with its digests and says so (`specs/142` §2.1 item 2).
        if let Some(mut rec) = self.capture_record(id) {
            rec["purged"] = meta["purged"].clone();
            self.write_json(&dir.join(capture::RECORD), &rec)?;
        }
        self.write_json(&dir.join("meta.json"), &meta)?;
        let removed = before.saturating_sub(dir_bytes(&dir));
        crate::held_text::index_source(self, id);
        // A takedown removes the summary too (`specs/142` §2.6 item 7); the loop above removed its files.
        crate::source_summary::remove(self, id);
        self.source_purged(id);
        self.log("purge", json!({"id": id, "content_hash": meta["content_hash"], "bytes_removed": removed}));
        Ok(Some(removed))
    }

    /// Adopt a bundle's `sources/` at `bundle add` (`specs/024` §4.1a): each enters at the capture level the bundle
    /// shipped, with its licence record intact, and `bundle_origin = { bundle, hash, kid? }` recorded. Licence never
    /// refuses an adoption; a private source does. Whether the content reads as vouched is not stored here: it is derived
    /// from the lock entry (`vouched_by`), so a field in a bundle's own `meta.json` can give nothing. Indexing is by
    /// `indexable`. A re-add that finds the same content restores a vouching that had ended.
    pub fn import_bundle(&self, bundle_dir: &Path, label: &str, origin: &Origin, budgets: &Budgets) -> Vec<(String, Result<Stored, String>)> {
        let root = bundle_dir.join("sources");
        let Ok(rd) = std::fs::read_dir(&root) else { return Vec::new() };
        let mut ids: Vec<String> = rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).filter_map(|e| e.file_name().to_str().map(String::from)).collect();
        ids.sort();
        ids.into_iter()
            .map(|id| {
                let r = self.import_one(&root.join(&id), &id, label, origin, budgets);
                if let Ok(s) = &r {
                    if matches!(s.outcome, Outcome::Added | Outcome::NewVersion(_) | Outcome::Unchanged) {
                        self.record_origin(&id, origin, s.outcome != Outcome::Unchanged);
                    }
                }
                (id, r)
            })
            .collect()
    }

    fn import_one(&self, dir: &Path, id: &str, label: &str, _origin: &Origin, budgets: &Budgets) -> Result<Stored, String> {
        let mut meta = match serde_json::from_slice::<Value>(&std::fs::read(dir.join("meta.json")).map_err(|e| e.to_string())?) {
            Ok(Value::Object(m)) => m,
            _ => return Err("meta.json is not a JSON object".into()),
        };
        if is_private(&Value::Object(meta.clone())) {
            return Err("private sources are never adopted from a bundle".into());
        }
        // what a bundle's own file says about its status or origin is not read
        for k in ["status", "bundle_origin", "cited_by", "purged"] {
            meta.remove(k);
        }
        // The bundle's records of its pictures are read only through `record_bundle_pictures`, which keeps one only when its licence
        // passes the picture licence decision (`specs/118` §2 item 1).
        let given: Vec<Value> = meta.remove("images").and_then(|v| v.as_array().cloned()).unwrap_or_default();
        let text = std::fs::read_to_string(dir.join("source.md")).ok();
        let level = meta.get("capture_level").and_then(Value::as_str).and_then(Level::parse).unwrap_or(if text.is_some() { Level::Full } else { Level::Pointer });
        if !meta.get("content_hash").is_some_and(Value::is_string) {
            if let Some(t) = &text {
                meta.insert("content_hash".into(), json!(format!("sha256:{}", sha256_hex(t.as_bytes()))));
            }
        }
        meta.insert("imported_from".into(), json!(label));
        let assets = dir.join("assets");
        // What the bundle shipped is what was handed over: its `source.md` is the capture's `raw`.
        let capture = text.as_ref().map(|t| capture::Capture { raw: t.clone().into_bytes(), media_type: "text/markdown".into(), captured_by: "ingest".into(), fetched: None, extractor: ("bundle", None), remade: false });
        let stored = self.store(Prepared { id: id.to_string(), meta, text, assets: assets.is_dir().then_some(assets), requested: Some(level), excerpts: std::fs::read(dir.join("excerpts.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()), imported: true, capture }, budgets)?;
        if matches!(stored.outcome, Outcome::Added | Outcome::NewVersion(_)) {
            self.record_bundle_pictures(id, label, &given);
        }
        Ok(stored)
    }

    fn excerpts_hash(&self, id: &str) -> String {
        sha256_hex(&std::fs::read(self.source_dir(id).join("excerpts.json")).unwrap_or_default())
    }

    /// `fresh`: the files on disk are what the bundle shipped, so their excerpts are the baseline; an unchanged source keeps
    /// the baseline it had, so an excerpt the operator added since still counts as theirs.
    fn record_origin(&self, id: &str, origin: &Origin, fresh: bool) {
        let Some(mut m) = self.read_meta(id) else { return };
        let was_revoked = m["bundle_origin"]["revoked"].is_string();
        let baseline = if fresh { json!(self.excerpts_hash(id)) } else { m["bundle_origin"]["excerpts_hash"].clone() };
        let mut o = json!({"bundle": origin.bundle, "hash": origin.hash, "excerpts_hash": baseline});
        if let Some(k) = &origin.kid {
            o["kid"] = json!(k);
        }
        m["bundle_origin"] = o;
        if self.write_json(&self.source_dir(id).join("meta.json"), &m).is_ok() && was_revoked {
            self.source_revouched(id);
        }
    }

    /// The org that vouches for this source now: the lock entry of the bundle it came in with, still at the hash and
    /// publisher key it came in with, and the vouching not ended. `None` for a source received any other way, and for
    /// every source whose bundle has left or changed (`specs/024` §4.1a, `specs/052` §3.1).
    pub fn vouched_by(&self, meta: &Value, entries: &[delphi_core::bundles::Entry]) -> Option<String> {
        let o = meta.get("bundle_origin").filter(|o| o.is_object() && o["revoked"].is_null())?;
        delphi_core::bundles::vouched_org(entries, o["bundle"].as_str()?, o["hash"].as_str()?, o["kid"].as_str()).map(String::from)
    }

    /// The vouching of `bundle` ends for every imported source that does not belong to the version now held
    /// (`keep` = `Some((hash, kid))` of the entry that stays, `None` when the bundle is gone). Sources the operator has not
    /// cited or excerpted are deleted; the others are kept and read *not validated · no longer vouched*, and every claim
    /// anchored in them is marked contested (`specs/024` §4.1a). Returns the ids deleted and the ids kept.
    pub fn revoke_bundle(&self, bundle: &str, keep: Option<(&str, Option<&str>)>) -> Revoked {
        let mut out = Revoked::default();
        for (id, mut m) in self.list() {
            let o = &m["bundle_origin"];
            if o["bundle"] != bundle || o["revoked"].is_string() {
                continue;
            }
            if keep.is_some_and(|(h, k)| o["hash"] == h && o["kid"].as_str() == k) {
                continue;
            }
            let cited = m["cited_by"].as_array().is_some_and(|a| !a.is_empty()) || !self.citing(&id).is_empty();
            let touched = o["excerpts_hash"].as_str().is_some_and(|h| h != self.excerpts_hash(&id));
            if !cited && !touched {
                if std::fs::remove_dir_all(self.source_dir(&id)).is_ok() {
                    self.log("unvouch_delete", json!({"id": id, "bundle": bundle}));
                    out.deleted.push(id);
                }
                continue;
            }
            m["bundle_origin"]["revoked"] = json!(delphi_core::time::now_rfc3339());
            if self.write_json(&self.source_dir(&id).join("meta.json"), &m).is_ok() {
                self.source_unvouched(&id);
                self.log("unvouch_keep", json!({"id": id, "bundle": bundle}));
                out.kept.push(id);
            }
        }
        out
    }
}

/// Where an imported source came from: the lock entry's bundle, hash and publisher key (`None` when unsigned).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub bundle: String,
    pub hash: String,
    pub kid: Option<String>,
}

/// What a revocation did to the bundle's imported sources.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Revoked {
    pub deleted: Vec<String>,
    pub kept: Vec<String>,
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
