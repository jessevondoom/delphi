//! The operator's home folder out of written records (`specs/123` §18.2): `<home>/x` and `file://<home>/x` become `~/x`, and
//! `<home>` alone becomes `~`. The prefix is replaced only at a path boundary: `/u/al` inside `/u/alice` or inside
//! `/mnt/u/al/x` is left alone. This is not `elog::sanitize`, which also masks and truncates, for logs only.

use serde_json::Value;

/// A byte that can continue a path segment: the home string followed by one of these is a longer name, not the home folder.
fn continues(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'~' | b'+' | b'@' | b'%' | b'$') || b >= 0x80
}

/// `text` with every boundary-delimited occurrence of `home` (and of `file://<home>`) replaced by `~`. A home of `/` or none at
/// all, or one that is not absolute, changes nothing.
pub fn redact_home(text: &str, home: &str) -> String {
    let home = home.trim_end_matches('/');
    if home.len() < 2 || !home.starts_with('/') || !text.contains(home) {
        return text.to_string();
    }
    const FILE: &str = "file://";
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut copied = 0;
    while let Some(off) = text[i..].find(home) {
        let at = i + off;
        let end = at + home.len();
        // A `file://` URL under home loses its scheme too.
        let start = if text[..at].ends_with(FILE) { at - FILE.len() } else { at };
        let before_ok = start == 0 || !(continues(b[start - 1]) || b[start - 1] == b'/');
        // A full stop that ends a sentence is not part of the name: `/u/al.` is home, `/u/al.bak` is not.
        let ends_at = |j: usize| j == b.len() || b[j] == b'/' || !continues(b[j]);
        let after_ok = ends_at(end) || (b[end] == b'.' && (end + 1 == b.len() || (b[end + 1] != b'/' && !continues(b[end + 1]))));
        if before_ok && after_ok {
            out.push_str(&text[copied..start]);
            out.push('~');
            copied = end;
        }
        i = end;
    }
    out.push_str(&text[copied..]);
    out
}

/// The operator's home folder, from `HOME`.
pub fn operator_home() -> Option<String> {
    std::env::var("HOME").ok().filter(|h| h.starts_with('/'))
}

/// [`redact_home`] with the operator's own home folder.
pub fn redact(text: &str) -> String {
    match operator_home() {
        Some(h) => redact_home(text, &h),
        None => text.to_string(),
    }
}

/// [`redact_home`] over every string in `v` (object keys too), in place.
pub fn redact_value_home(v: &mut Value, home: &str) {
    match v {
        Value::String(s) => {
            if s.contains(home.trim_end_matches('/')) {
                *s = redact_home(s, home);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| redact_value_home(x, home)),
        Value::Object(o) => {
            let old = std::mem::take(o);
            for (k, mut x) in old {
                redact_value_home(&mut x, home);
                o.insert(redact_home(&k, home), x);
            }
        }
        _ => {}
    }
}

/// [`redact_value_home`] with the operator's own home folder.
pub fn redact_value(v: &mut Value) {
    if let Some(h) = operator_home() {
        redact_value_home(v, &h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const H: &str = "/u/alice";

    #[test]
    fn home_paths_file_urls_and_home_alone_become_tilde() {
        assert_eq!(redact_home("see /u/alice/x and file:///u/alice/x, home is /u/alice", H), "see ~/x and ~/x, home is ~");
        assert_eq!(redact_home("/u/alice", H), "~");
        assert_eq!(redact_home("file:///u/alice", H), "~");
        assert_eq!(redact_home("(/u/alice/.delphi/workspaces/w/a.md)", H), "(~/.delphi/workspaces/w/a.md)");
        assert_eq!(redact_home("[a](file:///u/alice/a.md#L3) `/u/alice/b`", H), "[a](~/a.md#L3) `~/b`");
        assert_eq!(redact_home("/u/alice/a /u/alice/b", H), "~/a ~/b");
        assert_eq!(redact_home("\"/u/alice\"", H), "\"~\"");
        assert_eq!(redact_home("at /u/alice.", H), "at ~.", "a full stop that ends a sentence");
        assert_eq!(redact_home("/u/alice. Next", H), "~. Next");
    }

    #[test]
    fn only_at_a_path_boundary() {
        for s in ["/u/alice2", "/u/alice2/x", "/u/alice_old/x", "/u/alice-b", "/mnt/u/alice/x", "x/u/alice/y", "file:///u/alicex/y", "/u/aliceé/x", "/u/alice.bak/x", "/u/alice.old"] {
            assert_eq!(redact_home(s, H), s, "{s}");
        }
        assert_eq!(redact_home("/u/jessica/x /u/jess/x", "/u/jess"), "/u/jessica/x ~/x");
    }

    #[test]
    fn a_trailing_slash_root_or_relative_home_is_handled() {
        assert_eq!(redact_home("/u/alice/x", "/u/alice/"), "~/x");
        assert_eq!(redact_home("/x/y", "/"), "/x/y");
        assert_eq!(redact_home("/x/y", ""), "/x/y");
        assert_eq!(redact_home("alice/x", "alice"), "alice/x");
        assert_eq!(redact_home("nothing here", H), "nothing here");
    }

    #[test]
    fn every_string_in_a_value() {
        let mut v = json!({"text": "read /u/alice/x", "n": 3, "list": ["file:///u/alice/y", "/u/alice2"], "/u/alice/k": true});
        redact_value_home(&mut v, H);
        assert_eq!(v, json!({"text": "read ~/x", "n": 3, "list": ["~/y", "/u/alice2"], "~/k": true}));
    }
}
