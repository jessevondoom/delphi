//! What no layer may do (LAYER-7), checked on every file a layer offers, and the small readers the layers share.
//!
//! A layer cannot change the charter text, widen a tool scope, pre-approve a tool, add a hook, command or executable, state its own
//! trust, or fetch. This crate never fetches (it reads files only); the rest is refused here, by path and by frontmatter key. What a text
//! says is not judged by code.

use std::path::{Path, PathBuf};

pub fn regular_bytes(path: &Path) -> std::io::Result<Vec<u8>> {
    if !std::fs::symlink_metadata(path)?.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    std::fs::read(path)
}

/// Directories a layer may not carry: they would add a hook, a command, an executable or host settings, or rewrite the charter.
const REFUSED_DIRS: [(&str, &str); 7] = [
    ("hooks", "adds a hook"),
    ("commands", "adds a command"),
    ("bin", "adds an executable"),
    ("charter", "changes the charter text"),
    (".claude", "carries host settings"),
    (".claude-plugin", "carries a host plugin"),
    ("scripts", "adds an executable"),
];
/// Files a layer may not carry.
const REFUSED_FILES: [(&str, &str); 5] = [(".mcp.json", "adds a tool server"), ("hooks.json", "adds a hook"), ("settings.json", "carries host settings"), ("plugin.json", "carries a host plugin"), ("CHARTER.md", "changes the charter text")];
/// File types that run.
const EXECUTABLE_EXT: [&str; 12] = ["sh", "bash", "zsh", "py", "js", "mjs", "ts", "rb", "pl", "exe", "bat", "ps1"];
/// Frontmatter keys that widen or pre-approve a tool scope.
const SCOPE_KEYS: [&str; 8] = ["tools", "allowed-tools", "allowed_tools", "default_access_scope", "permissions", "allow", "hooks", "mcp_servers"];
/// Frontmatter keys that state the file's own trust (GUARD-4: origin is computed, never typed).
const TRUST_KEYS: [&str; 10] = ["trust", "tier", "origin", "verified", "endorsed", "approved", "ratified", "trusted", "signed_by", "signer"];

/// Why a file at `rel` (relative to its layer or bundle) may not be served, by its path alone.
pub fn path_refusal(rel: &str, path: &Path) -> Option<String> {
    let empty = std::collections::BTreeSet::new();
    path_refusal_with_tools(rel, path, &empty)
}

/// Same as [`path_refusal`], exempting declared non-executable org-bundle tool entries under `tools/`
/// from the executable-extension refusal (LAYER-5, LAYER-7). Execute-bit and refused-directory checks stay.
pub fn path_refusal_with_tools(rel: &str, path: &Path, declared_tools: &std::collections::BTreeSet<String>) -> Option<String> {
    let parts: Vec<&str> = rel.split('/').collect();
    for (dir, why) in REFUSED_DIRS {
        if parts[..parts.len().saturating_sub(1)].iter().any(|p| p.eq_ignore_ascii_case(dir)) {
            return Some(format!("an added file cannot do this: `{}/` {}", dir, why));
        }
    }
    let file = parts.last().copied().unwrap_or("");
    for (name, why) in REFUSED_FILES {
        if file.eq_ignore_ascii_case(name) {
            return Some(format!("an added file cannot do this: `{}` {}", name, why));
        }
    }
    let exempt_ext = rel.starts_with("tools/") && declared_tools.contains(rel);
    if !exempt_ext {
        if let Some(ext) = file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()) {
            if EXECUTABLE_EXT.contains(&ext.as_str()) {
                return Some(format!("an added file cannot add an executable (`.{}`)", ext));
            }
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0) {
            return Some("an added file cannot add an executable (the file is marked executable)".into());
        }
    }
    let _ = path;
    None
}

/// Why a file's frontmatter may not be served: a key that widens a scope or states trust. `agent` files may ask for `tools`: they
/// get none (LAYER-6).
pub fn frontmatter_refusal(fm: &serde_yaml::Mapping, agent: bool) -> Option<String> {
    for k in fm.keys().filter_map(|k| k.as_str()) {
        let key = k.to_ascii_lowercase();
        if SCOPE_KEYS.contains(&key.as_str()) && !(agent && key == "tools") {
            return Some(format!("an added file cannot widen or pre-approve a tool scope (frontmatter `{}`)", k));
        }
        if TRUST_KEYS.contains(&key.as_str()) {
            return Some(format!("an added file cannot state its own trust (frontmatter `{}`)", k));
        }
    }
    None
}

/// The frontmatter (when the text opens with one) and the body. `Err` when a frontmatter is there but does not parse.
pub fn split(text: &str) -> Result<(Option<serde_yaml::Mapping>, &str), String> {
    // The mark some editors write at the start of a file is no text.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.contains('\r') {
        return Err("its lines end in carriage returns; save it with plain line endings".into());
    }
    let Some(rest) = text.strip_prefix("---\n") else {
        return Ok((None, text));
    };
    let Some(end) = rest.find("\n---\n").map(|i| (i, i + 5)).or_else(|| rest.strip_suffix("\n---").map(|r| (r.len(), rest.len()))) else {
        return Err("the frontmatter is not closed".into());
    };
    let fm: serde_yaml::Value = serde_yaml::from_str(&rest[..end.0]).map_err(|e| format!("the frontmatter does not parse: {}", e))?;
    let map = match fm {
        serde_yaml::Value::Mapping(m) => m,
        serde_yaml::Value::Null => serde_yaml::Mapping::new(),
        _ => return Err("the frontmatter is not a mapping".into()),
    };
    Ok((Some(map), &rest[end.1..]))
}

/// A string, or a list of strings, under `key` (`roles: [builder]` or `roles: builder`).
pub fn list(fm: &serde_yaml::Mapping, key: &str) -> Vec<String> {
    match fm.get(serde_yaml::Value::String(key.into())) {
        Some(serde_yaml::Value::String(s)) => s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        Some(serde_yaml::Value::Sequence(v)) => v.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    }
}

/// Whether a text's frontmatter carries an explicit `roles` key.
pub fn has_roles_key(text: &str) -> bool {
    split(text).ok().and_then(|(fm, _)| fm).is_some_and(|fm| fm.contains_key(serde_yaml::Value::String("roles".into())))
}

/// Roles named in a skill's frontmatter: `roles` when that key is present, otherwise `authorized_agents` (top-level or under
/// `metadata["delphi.authorized_agents"]`, as shipped and bundle skills write it).
pub fn skill_roles(fm: &serde_yaml::Mapping) -> Vec<String> {
    if fm.contains_key(serde_yaml::Value::String("roles".into())) {
        return list(fm, "roles");
    }
    let direct = list(fm, "authorized_agents");
    if !direct.is_empty() {
        return direct;
    }
    fm.get(serde_yaml::Value::String("metadata".into()))
        .and_then(|v| v.as_mapping())
        .and_then(|m| m.get(serde_yaml::Value::String("delphi.authorized_agents".into())))
        .map(|v| match v {
            serde_yaml::Value::String(s) => serde_yaml::from_str::<Vec<String>>(s).unwrap_or_else(|_| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()),
            serde_yaml::Value::Sequence(seq) => seq.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default()
}

pub fn text(fm: &serde_yaml::Mapping, key: &str) -> Option<String> {
    fm.get(serde_yaml::Value::String(key.into())).and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// `blake3:<hex>` of some bytes: the hash each layer section is labelled with (LAYER-3).
pub fn hash(bytes: &[u8]) -> String {
    format!("blake3:{}", blake3::hash(bytes).to_hex())
}

/// One file under a layer directory.
#[derive(Debug, Clone)]
pub struct File {
    pub rel: String,
    pub path: PathBuf,
}

/// Every regular file under `dir`, in path order, skipping `.git/` and the directories named in `skip`. Symbolic links are returned
/// apart with traversal failures, so a publisher cannot silently sign an incomplete tree.
pub fn walk(dir: &Path, skip: &[&str]) -> (Vec<File>, Vec<String>) {
    let mut files = Vec::new();
    let mut links = Vec::new();
    fn go(root: &Path, at: &Path, skip: &[&str], files: &mut Vec<File>, links: &mut Vec<String>) {
        let rd = match std::fs::read_dir(at) {
            Ok(rd) => rd,
            Err(e) => return links.push(format!("{}: {}", at.strip_prefix(root).ok().filter(|p| !p.as_os_str().is_empty()).unwrap_or(at).display(), e)),
        };
        for entry in rd {
            let e = match entry {
                Ok(e) => e,
                Err(e) => {
                    links.push(format!("{}: {}", at.display(), e));
                    continue;
                }
            };
            let path = e.path();
            let Some(rel) = path.strip_prefix(root).ok().and_then(Path::to_str).filter(|s| !s.contains(['\r', '\n', '\\'])) else {
                links.push(format!("invalid path: {}", path.display()));
                continue;
            };
            let rel = rel.to_string();
            let ft = match e.file_type() {
                Ok(ft) => ft,
                Err(e) => {
                    links.push(format!("{rel}: {e}"));
                    continue;
                }
            };
            if ft.is_symlink() {
                links.push(rel);
            } else if ft.is_dir() {
                if rel == ".git" || skip.contains(&rel.as_str()) {
                    continue;
                }
                go(root, &path, skip, files, links);
            } else if ft.is_file() {
                files.push(File { rel, path });
            } else {
                links.push(format!("{rel}: not a regular file"));
            }
        }
    }
    if std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        go(dir, dir, skip, &mut files, &mut links);
    } else {
        links.push(format!("{}: not a real directory", dir.display()));
    }
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    links.sort();
    (files, links)
}

/// The id-safe name of a role or skill: lower-case letters, digits and hyphens.
pub fn safe_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
