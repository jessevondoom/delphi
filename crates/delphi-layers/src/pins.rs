//! The one pins file (LAYER-10): `<library>/.local/layers.toml`. The operator writes it, at a terminal, when they add a bundle's
//! source or join a team (SHARE-9); no pull writes it, and nothing in this crate writes it at all. It holds each layer's trust, set
//! once (LAYER-8): a bundle's origin, publisher key, version and contents, the team's id and roster. It also holds what the operator
//! switched off (LAYER-4).
//!
//! The parser is strict: an unknown key, a wrong type or a duplicate pin is an error, never "no pins". A pins file that does not parse
//! fails closed: no org or team content is served (see `lib.rs`).

use crate::team::TEAM_LABEL;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const PINS_FILE: &str = ".local/layers.toml";

/// One added bundle: the directory under `<library>/bundles/` and what it must verify against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundlePin {
    pub dir: String,
    /// The origin: the bundle's `org` and `name` in its `bundle.toml`.
    pub org: String,
    pub name: String,
    /// The publisher key (`did:key:...`) whose signature over the bundle hash is required.
    pub publisher: String,
    pub version: String,
    /// `blake3:<hex>` of the accepted contents (LAYER-9): nothing else is served, even from the same key.
    pub hash: String,
    /// One person's findings, not an organisation's bundle (SHARE-13): it applies to no project.
    pub package: bool,
    /// Optional HTTPS URL this bundle was fetched from when added via `bundle add <https-url>`.
    pub source: Option<String>,
}

/// The joined team repository: its id, where it sits, and the roster pinned at the join (SHARE-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamPin {
    pub id: String,
    pub dir: PathBuf,
    /// The member keys (`did:key:...`) in force when the operator joined.
    pub roster: Vec<String>,
    /// The last git head this install accepted. A later pull must descend from it (SHARE-3).
    pub accepted_head: Option<String>,
}

/// The whole-bundle pin bound to a tool approval (LAYER-9): publisher key + version + contents hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundlePinRef {
    pub bundle: String,
    pub publisher: String,
    pub version: String,
    pub hash: String,
}

impl BundlePinRef {
    pub fn from_bundle(pin: &BundlePin) -> Self {
        Self { bundle: pin.name.clone(), publisher: pin.publisher.clone(), version: pin.version.clone(), hash: pin.hash.clone() }
    }

    pub fn matches_bundle(&self, pin: &BundlePin) -> bool {
        self.bundle == pin.name && self.publisher == pin.publisher && self.version == pin.version && self.hash == pin.hash
    }
}

/// Opt-in approval pin for one org-bundle tool in `.local/layers.toml` (LAYER-9).
/// Exact fields: `bundle_pin`, `name`, `entry`, `sha256`, `requested_access`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolPin {
    pub bundle_pin: BundlePinRef,
    pub name: String,
    pub entry: String,
    pub sha256: String,
    pub requested_access: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pins {
    pub bundles: Vec<BundlePin>,
    pub tools: Vec<ToolPin>,
    /// Legacy single-team pin (`[team]`). Mutually exclusive with `teams` (`[teams.<id>]`, SHARE-14).
    pub team: Option<TeamPin>,
    /// Multi-team pins keyed by `<team-id>` (`[teams.<id>]`, SHARE-14).
    pub teams: BTreeMap<String, TeamPin>,
    /// The user layer's directory; `<library>/.local/user` when unset.
    pub user_dir: Option<PathBuf>,
    /// Extensions switched off: a bundle's name (`acme-platform`), `team`, `team:<id>`, `user`, or one full name (`acme-platform:migration-plan`,
    /// `team:deploy`). The team's id stands for `team` too, as it did before 0.8 ([`Pins::off_by`]).
    pub off: Vec<String>,
}

fn strings(v: &toml::Value, what: &str) -> Result<Vec<String>, String> {
    v.as_array().and_then(|a| a.iter().map(|x| x.as_str().map(String::from)).collect::<Option<Vec<_>>>()).ok_or_else(|| format!("{} is not a list of strings", what))
}

fn string(t: &toml::Table, k: &str, what: &str) -> Result<String, String> {
    match t.get(k) {
        Some(v) => v.as_str().map(String::from).filter(|s| !s.is_empty()).ok_or_else(|| format!("{}.{} is not a non-empty string", what, k)),
        None => Err(format!("{} has no `{}`", what, k)),
    }
}

fn only(t: &toml::Table, keys: &[&str], what: &str) -> Result<(), String> {
    match t.keys().find(|k| !keys.contains(&k.as_str())) {
        Some(k) => Err(format!("{}: unknown key `{}`", what, k)),
        None => Ok(()),
    }
}

fn place(library: &Path, p: &str) -> PathBuf {
    let p = PathBuf::from(p);
    if p.is_absolute() {
        p
    } else {
        library.join(p)
    }
}

impl Pins {
    /// Every joined team pin, whether stored under legacy `[team]` or multi-team `[teams.<id>]` (SHARE-14).
    pub fn all_teams(&self) -> Vec<&TeamPin> {
        if !self.teams.is_empty() {
            self.teams.values().collect()
        } else {
            self.team.iter().collect()
        }
    }

    /// Look up a joined team pin by its `<team-id>` (SHARE-14).
    pub fn team_by_id(&self, id: &str) -> Option<&TeamPin> {
        if let Some(pin) = self.teams.get(id) {
            return Some(pin);
        }
        self.team.as_ref().filter(|t| t.id == id)
    }

    /// Store or update a team pin. When no team or only the same team is pinned, keeps legacy `[team]` form;
    /// once a second distinct team is joined, promotes both into `[teams.<id>]` (SHARE-14).
    pub fn set_team(&mut self, pin: TeamPin) {
        if !self.teams.is_empty() {
            self.teams.insert(pin.id.clone(), pin);
            self.team = None;
            return;
        }
        match self.team.take() {
            None => self.team = Some(pin),
            Some(existing) if existing.id == pin.id => self.team = Some(pin),
            Some(existing) => {
                self.teams.insert(existing.id.clone(), existing);
                self.teams.insert(pin.id.clone(), pin);
            }
        }
    }

    /// The team's id when an `off` entry naming it can still mean the team without clashing with a reserved word or an installed bundle
    /// (LAYER-4). Before 0.8 no team could have such a name, so every existing `off` list keeps working.
    fn legacy_team_id(&self) -> Option<&str> {
        let id = self.team.as_ref()?.id.as_str();
        (!crate::org::RESERVED.contains(&id) && !self.bundles.iter().any(|b| b.name == id)).then_some(id)
    }

    /// The entry of `off` that switches off `name`, a source's name or a full name, as the operator wrote it. The team's things are `team`
    /// and `team:<name>`; an entry that names them by the team's id, as `off` did before, still switches them off (LAYER-4).
    pub fn off_by(&self, name: &str) -> Option<&str> {
        if let Some(entry) = self.off.iter().find(|o| *o == name) {
            return Some(entry);
        }
        let id = self.legacy_team_id()?;
        let old = if name == TEAM_LABEL { id.to_string() } else { format!("{id}:{}", name.strip_prefix(TEAM_LABEL)?.strip_prefix(':')?) };
        self.off.iter().find(|o| **o == old).map(String::as_str)
    }

    /// Whether `name` is switched off ([`Pins::off_by`]).
    pub fn is_off(&self, name: &str) -> bool {
        self.off_by(name).is_some()
    }

    /// The name an entry of `off` has now, where it names the team or one of its things by the team's id (LAYER-4).
    pub fn by_team_id(&self, entry: &str) -> Option<String> {
        let id = self.legacy_team_id()?;
        if entry == id {
            return Some(TEAM_LABEL.into());
        }
        entry.strip_prefix(id)?.strip_prefix(':').map(|rest| format!("{TEAM_LABEL}:{rest}"))
    }

    /// Rewrite pre-0.8 `off` entries that name the joined team by its id (`<id>`, `<id>:<name>`) to `team` or `team:<name>`, returning
    /// each `(old, new)` pair that changed (LAYER-4). Call while the old meaning is still clear, before adding a bundle of that name or
    /// removing one.
    pub fn rewrite_team_off(&mut self) -> Vec<(String, String)> {
        let mut changed = Vec::new();
        let mut out = Vec::with_capacity(self.off.len());
        for entry in std::mem::take(&mut self.off) {
            if let Some(new) = self.by_team_id(&entry) {
                if !changed.iter().any(|(o, _)| o == &entry) {
                    changed.push((entry, new.clone()));
                }
                if !out.contains(&new) {
                    out.push(new);
                }
            } else if !out.contains(&entry) {
                out.push(entry);
            }
        }
        self.off = out;
        changed
    }

    /// The organisations' bundles that are not switched off (LAYER-13). A package is not one.
    pub fn organisations(&self) -> impl Iterator<Item = &BundlePin> {
        self.bundles.iter().filter(|p| !p.package && !self.off.contains(&p.name))
    }

    /// Drop every tool opt-in pin belonging to `bundle_name` (LAYER-9).
    pub fn drop_bundle_tools(&mut self, bundle_name: &str) {
        self.tools.retain(|t| t.bundle_pin.bundle != bundle_name);
    }

    /// Parse the pins file. Relative directories are taken from `library`.
    pub fn parse(text: &str, library: &Path) -> Result<Pins, String> {
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("{} does not parse: {}", PINS_FILE, e.message()))?;
        // `allow_agents` and `waive_effect` do nothing any more. A file that still has them stays readable; the next write leaves them out.
        only(&root, &["off", "waive_effect", "allow_agents", "bundle", "tool", "team", "teams", "user"], PINS_FILE)?;
        if root.contains_key("team") && root.contains_key("teams") {
            return Err(format!("{PINS_FILE}: `[team]` and `[teams]` cannot both be present (SHARE-14)"));
        }
        let mut p = Pins::default();
        if let Some(v) = root.get("off") {
            p.off = strings(v, "off")?;
        }
        if let Some(v) = root.get("bundle") {
            let list = v.as_array().ok_or("[[bundle]] is not an array of tables")?;
            for (i, b) in list.iter().enumerate() {
                let what = format!("bundle[{}]", i);
                let t = b.as_table().ok_or_else(|| format!("{} is not a table", what))?;
                only(t, &["dir", "org", "name", "publisher", "version", "hash", "package", "source"], &what)?;
                let package = match t.get("package") {
                    None => false,
                    Some(v) => v.as_bool().ok_or_else(|| format!("{what}.package is not true or false"))?,
                };
                let source = match t.get("source") {
                    None => None,
                    Some(v) => {
                        let s = v.as_str().ok_or_else(|| format!("{what}.source is not a string"))?;
                        if !s.starts_with("https://") || s.contains(char::is_control) {
                            return Err(format!("{what}.source must be an https:// URL"));
                        }
                        Some(s.to_string())
                    }
                };
                let field = |k: &str| string(t, k, &what);
                let pin = BundlePin { dir: field("dir")?, org: field("org")?, name: field("name")?, publisher: field("publisher")?, version: field("version")?, hash: field("hash")?, package, source };
                if pin.dir.contains(['/', '\\']) || pin.dir.starts_with('.') {
                    return Err(format!("{}.dir `{}` must be one directory name under bundles/", what, pin.dir));
                }
                if !pin.publisher.starts_with("did:key:") {
                    return Err(format!("{}.publisher is not a did:key", what));
                }
                if !pin.hash.strip_prefix("blake3:").is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())) {
                    return Err(format!("{}.hash is not a blake3 hash", what));
                }
                if p.bundles.iter().any(|x| x.dir == pin.dir) {
                    return Err(format!("{}: `{}` is pinned twice", what, pin.dir));
                }
                p.bundles.push(pin);
            }
        }
        if let Some(v) = root.get("tool") {
            let list = v.as_array().ok_or("[[tool]] is not an array of tables")?;
            for (i, b) in list.iter().enumerate() {
                let what = format!("tool[{}]", i);
                let t = b.as_table().ok_or_else(|| format!("{} is not a table", what))?;
                only(t, &["bundle_pin", "name", "entry", "sha256", "requested_access"], &what)?;
                let bp_t = t.get("bundle_pin").and_then(|v| v.as_table()).ok_or_else(|| format!("{what}.bundle_pin must be a table"))?;
                let bp_what = format!("{what}.bundle_pin");
                only(bp_t, &["bundle", "publisher", "version", "hash"], &bp_what)?;
                let bundle_pin = BundlePinRef {
                    bundle: string(bp_t, "bundle", &bp_what)?,
                    publisher: string(bp_t, "publisher", &bp_what)?,
                    version: string(bp_t, "version", &bp_what)?,
                    hash: string(bp_t, "hash", &bp_what)?,
                };
                if !bundle_pin.publisher.starts_with("did:key:") {
                    return Err(format!("{bp_what}.publisher is not a did:key"));
                }
                if !bundle_pin.hash.strip_prefix("blake3:").is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())) {
                    return Err(format!("{bp_what}.hash is not a blake3 hash"));
                }
                let name = string(t, "name", &what)?;
                let entry = string(t, "entry", &what)?;
                let sha256 = string(t, "sha256", &what)?;
                let requested_access = strings(t.get("requested_access").ok_or_else(|| format!("{what} has no `requested_access`"))?, &format!("{what}.requested_access"))?;
                if !delphi_bundle::valid_tool_name(&name) {
                    return Err(format!("{what}.name `{name}` is invalid"));
                }
                delphi_bundle::valid_tool_entry(&entry).map_err(|e| format!("{what}.entry `{entry}`: {e}"))?;
                if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
                    return Err(format!("{what}.sha256 is not 64 lowercase hex digits"));
                }
                if requested_access.is_empty() || requested_access.iter().any(|s| !delphi_bundle::TOOL_ACCESS_VALUES.contains(&s.as_str())) || (requested_access.iter().any(|s| s == "none") && requested_access.len() > 1) {
                    return Err(format!("{what}.requested_access is invalid"));
                }
                if p.tools.iter().any(|x| x.bundle_pin.bundle == bundle_pin.bundle && x.name == name) {
                    return Err(format!("{what}: tool `{}:{}` is pinned twice", bundle_pin.bundle, name));
                }
                p.tools.push(ToolPin { bundle_pin, name, entry, sha256, requested_access });
            }
        }
        if let Some(v) = root.get("team") {
            let t = v.as_table().ok_or("[team] is not a table")?;
            only(t, &["id", "dir", "roster", "accepted_head"], "team")?;
            let roster = strings(t.get("roster").ok_or("team has no `roster`")?, "team.roster")?;
            if roster.is_empty() || roster.iter().any(|d| !d.starts_with("did:key:")) {
                return Err("team.roster must list at least one did:key, and only did:key values".into());
            }
            let accepted_head = t.get("accepted_head").map(|_| string(t, "accepted_head", "team")).transpose()?;
            if accepted_head.as_deref().is_some_and(|h| h.len() != 40 && h.len() != 64) {
                return Err("team.accepted_head is not a full git object id".into());
            }
            p.team = Some(TeamPin { id: string(t, "id", "team")?, dir: place(library, &string(t, "dir", "team")?), roster, accepted_head });
        }
        if let Some(v) = root.get("teams") {
            let map = v.as_table().ok_or("[teams] is not a table")?;
            for (tid, entry) in map {
                if !delphi_xenia::is_slug(tid, 32) {
                    return Err(format!("teams.{tid}: team id must be a lowercase slug of at most 32 characters"));
                }
                let what = format!("teams.{tid}");
                let t = entry.as_table().ok_or_else(|| format!("[{what}] is not a table"))?;
                only(t, &["id", "dir", "roster", "accepted_head"], &what)?;
                let id = match t.get("id") {
                    Some(_) => {
                        let inner = string(t, "id", &what)?;
                        if inner != *tid {
                            return Err(format!("{what}.id `{inner}` does not match table key `{tid}`"));
                        }
                        inner
                    }
                    None => tid.clone(),
                };
                let roster = strings(t.get("roster").ok_or_else(|| format!("{what} has no `roster`"))?, &format!("{what}.roster"))?;
                if roster.is_empty() || roster.iter().any(|d| !d.starts_with("did:key:")) {
                    return Err(format!("{what}.roster must list at least one did:key, and only did:key values"));
                }
                let accepted_head = t.get("accepted_head").map(|_| string(t, "accepted_head", &what)).transpose()?;
                if accepted_head.as_deref().is_some_and(|h| h.len() != 40 && h.len() != 64) {
                    return Err(format!("{what}.accepted_head is not a full git object id"));
                }
                p.teams.insert(tid.clone(), TeamPin { id, dir: place(library, &string(t, "dir", &what)?), roster, accepted_head });
            }
        }
        if let Some(v) = root.get("user") {
            let t = v.as_table().ok_or("[user] is not a table")?;
            only(t, &["dir"], "user")?;
            p.user_dir = Some(place(library, &string(t, "dir", "user")?));
        }
        Ok(p)
    }

    /// The operator's own folder and what they switched off, out of a pins file that cannot be read as a whole. `None` when these cannot
    /// be read either.
    pub fn switches(library: &Path) -> Option<Pins> {
        let bytes = crate::scan::regular_bytes(&library.join(PINS_FILE)).ok()?;
        let root: toml::Table = std::str::from_utf8(&bytes).ok()?.parse().ok()?;
        let off = root.get("off").map_or(Some(Vec::new()), |v| strings(v, "off").ok())?;
        let user_dir = match root.get("user") {
            None => None,
            Some(v) => Some(place(library, &string(v.as_table()?, "dir", "user").ok()?)),
        };
        Some(Pins { off, user_dir, ..Default::default() })
    }

    /// Read `<library>/.local/layers.toml`. No file is no pins: nothing added, nothing joined.
    pub fn load(library: &Path) -> Result<Pins, String> {
        let path = library.join(PINS_FILE);
        match std::fs::symlink_metadata(library.join(".local")) {
            Ok(m) if m.is_dir() => {}
            Ok(_) => return Err(".local is not a real directory".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Pins::default()),
            Err(e) => return Err(format!("cannot inspect .local: {e}")),
        }
        match crate::scan::regular_bytes(&path) {
            Ok(bytes) => Pins::parse(std::str::from_utf8(&bytes).map_err(|e| format!("{PINS_FILE}: {e}"))?, library),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Pins::default()),
            Err(e) => Err(format!("cannot read {}: {}", path.display(), e)),
        }
    }

    /// The complete pins file, in a stable form suitable for an atomic replacement.
    pub fn render(&self, library: &Path) -> String {
        fn quoted(s: &str) -> String {
            let mut out = String::from("\"");
            for c in s.chars() {
                match c {
                    '\\' => out.push_str("\\\\"),
                    '"' => out.push_str("\\\""),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        fn list(v: &[String]) -> String {
            format!("[{}]", v.iter().map(|s| quoted(s)).collect::<Vec<_>>().join(", "))
        }
        fn place(library: &Path, path: &Path) -> String {
            path.strip_prefix(library).unwrap_or(path).to_string_lossy().replace('\\', "/")
        }

        let mut out = String::new();
        if !self.off.is_empty() {
            out.push_str(&format!("off = {}\n", list(&self.off)));
        }
        if !self.teams.is_empty() {
            for (tid, team) in &self.teams {
                out.push_str(&format!("\n[teams.{tid}]\n"));
                out.push_str(&format!("id = {}\n", quoted(&team.id)));
                out.push_str(&format!("dir = {}\n", quoted(&place(library, &team.dir))));
                out.push_str(&format!("roster = {}\n", list(&team.roster)));
                if let Some(head) = &team.accepted_head {
                    out.push_str(&format!("accepted_head = {}\n", quoted(head)));
                }
            }
        } else if let Some(team) = &self.team {
            out.push_str("\n[team]\n");
            out.push_str(&format!("id = {}\n", quoted(&team.id)));
            out.push_str(&format!("dir = {}\n", quoted(&place(library, &team.dir))));
            out.push_str(&format!("roster = {}\n", list(&team.roster)));
            if let Some(head) = &team.accepted_head {
                out.push_str(&format!("accepted_head = {}\n", quoted(head)));
            }
        }
        if let Some(dir) = &self.user_dir {
            out.push_str("\n[user]\n");
            out.push_str(&format!("dir = {}\n", quoted(&place(library, dir))));
        }
        for bundle in &self.bundles {
            out.push_str("\n[[bundle]]\n");
            out.push_str(&format!("dir = {}\n", quoted(&bundle.dir)));
            out.push_str(&format!("org = {}\n", quoted(&bundle.org)));
            out.push_str(&format!("name = {}\n", quoted(&bundle.name)));
            out.push_str(&format!("publisher = {}\n", quoted(&bundle.publisher)));
            out.push_str(&format!("version = {}\n", quoted(&bundle.version)));
            out.push_str(&format!("hash = {}\n", quoted(&bundle.hash)));
            if bundle.package {
                out.push_str("package = true\n");
            }
            if let Some(src) = &bundle.source {
                out.push_str(&format!("source = {}\n", quoted(src)));
            }
        }
        for tool in &self.tools {
            out.push_str("\n[[tool]]\n");
            out.push_str(&format!("name = {}\n", quoted(&tool.name)));
            out.push_str(&format!("entry = {}\n", quoted(&tool.entry)));
            out.push_str(&format!("sha256 = {}\n", quoted(&tool.sha256)));
            out.push_str(&format!("requested_access = {}\n", list(&tool.requested_access)));
            out.push_str("\n[tool.bundle_pin]\n");
            out.push_str(&format!("bundle = {}\n", quoted(&tool.bundle_pin.bundle)));
            out.push_str(&format!("publisher = {}\n", quoted(&tool.bundle_pin.publisher)));
            out.push_str(&format!("version = {}\n", quoted(&tool.bundle_pin.version)));
            out.push_str(&format!("hash = {}\n", quoted(&tool.bundle_pin.hash)));
        }
        out
    }

    /// Replace the pins file without exposing a partial write.
    pub fn store(&self, library: &Path) -> Result<(), String> {
        use std::io::Write;
        #[cfg(unix)]
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let path = library.join(PINS_FILE);
        let dir = path.parent().ok_or_else(|| format!("{} has no parent", path.display()))?;
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
        #[cfg(unix)]
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(|e| format!("{}: {}", dir.display(), e))?;
        let tmp = dir.join(format!(".layers.{}.tmp", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options.open(&tmp).map_err(|e| format!("{}: {}", tmp.display(), e))?;
        file.write_all(self.render(library).as_bytes()).and_then(|_| file.sync_all()).map_err(|e| format!("{}: {}", tmp.display(), e))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {}", path.display(), e))
    }
}

#[cfg(test)]
mod share_14_tests {
    use super::*;

    #[test]
    fn multi_team_pins_round_trip_and_forbid_coexistence() {
        let tmp = tempfile::tempdir().unwrap();
        let mut pins = Pins::default();
        let a = TeamPin { id: "alpha".into(), dir: tmp.path().join("alpha"), roster: vec!["did:key:z1".into()], accepted_head: Some("a".repeat(40)) };
        let b = TeamPin { id: "beta".into(), dir: tmp.path().join("beta"), roster: vec!["did:key:z2".into()], accepted_head: Some("b".repeat(40)) };
        pins.set_team(a.clone());
        assert!(pins.team.is_some() && pins.teams.is_empty());
        pins.set_team(b.clone());
        assert!(pins.team.is_none() && pins.teams.len() == 2);
        let rendered = pins.render(tmp.path());
        let parsed = Pins::parse(&rendered, tmp.path()).unwrap();
        assert_eq!(parsed.all_teams().len(), 2);
        assert_eq!(parsed.team_by_id("alpha").unwrap().accepted_head.as_deref(), a.accepted_head.as_deref());
        assert_eq!(parsed.team_by_id("beta").unwrap().accepted_head.as_deref(), b.accepted_head.as_deref());

        let both = format!("[team]\nid = \"alpha\"\ndir = \"alpha\"\nroster = [\"did:key:z1\"]\n\n[teams.beta]\nid = \"beta\"\ndir = \"beta\"\nroster = [\"did:key:z2\"]\n");
        assert!(Pins::parse(&both, tmp.path()).is_err());
    }
}

#[cfg(test)]
mod tool_pin_tests {
    use super::*;

    #[test]
    fn tool_pins_round_trip_and_drop_bundle_tools() {
        let lib = Path::new("/tmp/lib");
        let h1 = format!("blake3:{}", "1".repeat(64));
        let h2 = format!("blake3:{}", "2".repeat(64));
        let s1 = "a".repeat(64);
        let s2 = "b".repeat(64);
        let mut pins = Pins {
            tools: vec![
                ToolPin {
                    bundle_pin: BundlePinRef { bundle: "acme".into(), publisher: "did:key:z1".into(), version: "1.0.0".into(), hash: h1.clone() },
                    name: "one".into(),
                    entry: "tools/one.sh".into(),
                    sha256: s1,
                    requested_access: vec!["read-project".into()],
                },
                ToolPin {
                    bundle_pin: BundlePinRef { bundle: "other".into(), publisher: "did:key:z2".into(), version: "1.0.0".into(), hash: h2 },
                    name: "two".into(),
                    entry: "tools/two.sh".into(),
                    sha256: s2,
                    requested_access: vec!["none".into()],
                },
            ],
            ..Default::default()
        };
        let rendered = pins.render(lib);
        let parsed = Pins::parse(&rendered, lib).unwrap();
        assert_eq!(parsed.tools, pins.tools);

        pins.drop_bundle_tools("acme");
        assert_eq!(pins.tools.len(), 1);
        assert_eq!(pins.tools[0].bundle_pin.bundle, "other");
    }

    #[test]
    fn tool_pins_reject_duplicates_and_unknown_keys() {
        let lib = Path::new("/tmp/lib");
        let h = format!("blake3:{}", "1".repeat(64));
        let s = "a".repeat(64);
        let dup = format!(
            "[[tool]]\nname = \"a\"\nentry = \"tools/a.sh\"\nsha256 = \"{s}\"\nrequested_access = [\"none\"]\n[tool.bundle_pin]\nbundle = \"acme\"\npublisher = \"did:key:z1\"\nversion = \"1.0.0\"\nhash = \"{h}\"\n\n[[tool]]\nname = \"a\"\nentry = \"tools/a.sh\"\nsha256 = \"{s}\"\nrequested_access = [\"none\"]\n[tool.bundle_pin]\nbundle = \"acme\"\npublisher = \"did:key:z1\"\nversion = \"1.0.0\"\nhash = \"{h}\"\n"
        );
        assert!(Pins::parse(&dup, lib).unwrap_err().contains("pinned twice"));

        let extra = format!(
            "[[tool]]\nname = \"a\"\nentry = \"tools/a.sh\"\nsha256 = \"{s}\"\nrequested_access = [\"none\"]\nextra = true\n[tool.bundle_pin]\nbundle = \"acme\"\npublisher = \"did:key:z1\"\nversion = \"1.0.0\"\nhash = \"{h}\"\n"
        );
        assert!(Pins::parse(&extra, lib).unwrap_err().contains("unknown key"));
    }
}
