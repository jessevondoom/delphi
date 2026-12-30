//! Likely credential paths in a proposed share, never a restriction on reads.

/// File names on the secret list, matched case-blind on the last path segment: `name`, `prefix*` or `*suffix`.
pub const SECRET_NAMES: [&str; 10] = [".env", ".env.*", "*.pem", "*.key", "*.p12", "id_rsa*", "id_ed25519*", ".npmrc", ".pypirc", ".netrc"];
/// Directories on the secret list: a path with any segment of these names is on it.
pub const SECRET_DIRS: [&str; 4] = [".aws", ".ssh", ".delphi", ".git"];

/// Whether a path is on the secret list: a segment named as one of [`SECRET_DIRS`], or a last segment matching [`SECRET_NAMES`].
/// Both `/` and `\` separate segments.
pub fn secret_listed(path: &str) -> bool {
    let segs: Vec<&str> = path.split(['/', '\\']).filter(|s| !s.is_empty() && *s != ".").collect();
    let Some(last) = segs.last() else {
        return false;
    };
    if segs.iter().any(|s| SECRET_DIRS.iter().any(|d| s.eq_ignore_ascii_case(d))) {
        return true;
    }
    let name = last.to_lowercase();
    SECRET_NAMES.iter().any(|p| match (p.strip_prefix('*'), p.strip_suffix('*')) {
        (Some(suffix), _) => name.ends_with(suffix),
        (_, Some(prefix)) => name.starts_with(prefix),
        _ => name == *p,
    })
}

/// Whether a URL query key names a credential, percent-encoded or not.
pub fn credential_query_key(key: &str) -> bool {
    let mut key = key.to_ascii_lowercase();
    for _ in 0..2 {
        let decoded = percent_encoding::percent_decode_str(&key).decode_utf8_lossy().into_owned();
        if decoded == key {
            break;
        }
        key = decoded;
    }
    let key = key.replace('-', "_");
    key == "key"
        || key == "sig"
        || key.contains("token")
        || key.contains("secret")
        || key.contains("password")
        || key.contains("passwd")
        || key.contains("credential")
        || key.contains("signature")
        || key.contains("authorization")
        || key == "auth"
        || key.contains("api_key")
        || key.contains("apikey")
        || key.contains("access_key")
        || key.contains("accesskey")
        || key.contains("accessid")
        || key.contains("key_pair")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The old engine's `the_secret_list_matches_names_directories_and_refused_paths`, with the cut applied: its names and folders
    /// still match, on every segment; the paths it listed only because its resolver refused them (`../x`, `/etc/passwd`, `a//b`,
    /// `a\b`, the empty path) are no longer secret by shape.
    #[test]
    fn the_secret_list_matches_names_and_directories_on_every_segment() {
        for p in [".env", "app/.env.local", "certs/a.PEM", "x.key", "c.p12", "id_rsa.pub", "keys/id_ed25519", ".npmrc", ".pypirc", ".netrc", ".aws/credentials", "a/.ssh/config", ".delphi/x", ".git/config"] {
            assert!(secret_listed(p), "{p}");
        }
        for p in ["src/lib.rs", "env.md", "docs/keys.md", "README.md", "a/.environment"] {
            assert!(!secret_listed(p), "{p}");
        }
        // the cut: shape alone no longer lists a path
        for p in ["../x", "/etc/passwd", "a//b", ""] {
            assert!(!secret_listed(p), "{p}");
        }
        // absolute paths and backslashes are matched segment by segment
        for p in ["/home/u/.ssh/config", "/repo/.git/config", "C:\\Users\\u\\.aws\\credentials", "/p/.ENV", "/srv/keys/server.Pem"] {
            assert!(secret_listed(p), "{p}");
        }
        for p in ["/home/u/projects/a.txt", "git/notes.md", "/srv/environment.md", "/a/ssh/config"] {
            assert!(!secret_listed(p), "{p}");
        }
    }
}
