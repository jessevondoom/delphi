//! The claim-key allowlist (`specs/001` §6H.2 item 1).
//!
//! A presence row lists the claim keys its session holds, for display. Each key is checked at write and again at render, and
//! shows the key only, **never its holder** (`--by` is free text and is never read here). Presence shows a claim for display
//! only: binding (§6H.6 item 2) never reads one.
//!
//! Two kinds of key pass:
//! * a slice claim `<spec> <slice>`: spec `[0-9]{3}`, slice `[A-Za-z0-9.-]{1,16}`;
//! * a free task key `<kind>:<slug>`, written under the #1295 draft §21.2 item 1: the kind is `fix | review | deps | task`, the slug
//!   matches `^[a-z0-9][a-z0-9._-]{0,39}$`, holds no `..`, does not end in `.` or `.lock`, and the whole key is at most 47
//!   characters, folded to lower case.
//!
//! Anything else is refused.

use serde::Deserialize;

/// The most keys a presence line shows; the rest are counted as `+N`.
pub const SHOWN: usize = 3;
/// The longest free task key.
pub const MAX_FREE_KEY: usize = 47;

/// The canonical form of a claim key, or `None` when the key is not on the allowlist. A free task key is folded to lower case;
/// a slice claim keeps the case of its slice (`135 T2`).
pub fn check_key(key: &str) -> Option<String> {
    if let Some((spec, slice)) = key.split_once(' ') {
        let spec_ok = spec.len() == 3 && spec.bytes().all(|c| c.is_ascii_digit());
        let slice_ok = !slice.is_empty() && slice.len() <= 16 && slice.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-');
        return (spec_ok && slice_ok).then(|| key.to_string());
    }
    let folded = key.to_lowercase();
    if folded.len() > MAX_FREE_KEY || !folded.is_ascii() {
        return None;
    }
    let (kind, slug) = folded.split_once(':')?;
    if !matches!(kind, "fix" | "review" | "deps" | "task") {
        return None;
    }
    let b = slug.as_bytes();
    let slug_ok = !b.is_empty()
        && b.len() <= 40
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-'))
        && !slug.contains("..")
        && !slug.ends_with('.')
        && !slug.ends_with(".lock");
    slug_ok.then_some(folded)
}

/// The keys of `keys` that pass, canonical, sorted in byte order of the folded key, without duplicates. What a presence row
/// stores, and what [`shown`] renders (the second check, the same rule again).
pub fn allowed(keys: &[String]) -> Vec<String> {
    let mut out: Vec<String> = keys.iter().filter_map(|k| check_key(k)).collect();
    out.sort_by_key(|k| k.to_lowercase());
    out.dedup();
    out
}

/// The text a presence line shows for `keys`: those that pass the check again, sorted, at most [`SHOWN`], then `+N` for the
/// rest. A key that fails is left out and not counted. `None` when there is none to show.
pub fn shown(keys: &[String]) -> Option<String> {
    let ok = allowed(keys);
    if ok.is_empty() {
        return None;
    }
    let mut parts: Vec<String> = ok.iter().take(SHOWN).cloned().collect();
    if ok.len() > SHOWN {
        parts.push(format!("+{}", ok.len() - SHOWN));
    }
    Some(parts.join(", "))
}

/// The slice claims of a `claims.json` (`$DELPHI_HOME/forge/claims.json`, spec 135 §4) that are live at `now_secs` and were made
/// for `worktree`, as keys. Reads each claim's `spec`, `slice`, `expires` and `worktree` only: **never `by`, the holder**, which
/// is free text and is never evidence of anything (§6H.6 item 2). A claim whose key fails the allowlist is left out; an
/// unreadable file gives none.
pub fn slice_keys_from_claims_json(text: &str, now_secs: i64, worktree: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct File {
        #[serde(default)]
        claims: Vec<Claim>,
    }
    #[derive(Deserialize)]
    struct Claim {
        spec: String,
        slice: String,
        #[serde(default)]
        worktree: Option<String>,
        expires: String,
    }
    let Ok(f) = serde_json::from_str::<File>(text) else { return Vec::new() };
    let keys: Vec<String> = f
        .claims
        .into_iter()
        .filter(|c| c.worktree.as_deref() == Some(worktree))
        .filter(|c| delphi_core::time::parse_rfc3339(&c.expires).is_some_and(|e| e > now_secs))
        .map(|c| format!("{} {}", c.spec, c.slice))
        .collect();
    allowed(&keys)
}
