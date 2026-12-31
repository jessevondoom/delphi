//! Step 12 of `specs/023` §10 (§8): shipped vectors are a verified cache, never trusted on their own say.

use crate::manifest::Manifest;
use crate::tree::Tree;
use crate::{Host, Report};
use serde_json::Value;
use std::collections::HashSet;

pub const MAX_CACHE_BYTES: u64 = 256 * 1024 * 1024;
pub const MAX_CHUNKS: u64 = 100_000;
pub const MAX_DIM: usize = 65_536;
/// More than this share of a cache's keys unreachable from the bundle's own text means it was built from other text.
const UNREACHABLE_ERROR: f64 = 0.01;
const MAGIC: &[u8; 8] = b"DLPHVEC1";

/// The header of a `DLPHVEC1` file (`specs/004` §3.6): model id, dimension, embedding format and entry count.
#[derive(Debug, PartialEq)]
pub struct Header {
    pub model_id: String,
    pub dim: usize,
    pub format: String,
    pub count: usize,
    /// Bytes before the first entry.
    pub body_at: usize,
}

pub fn read_header(bytes: &[u8]) -> Result<Header, String> {
    if bytes.len() < 16 || &bytes[..8] != MAGIC {
        return Err("not a DLPHVEC1 file".into());
    }
    let n = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
    let body_at = 16usize.checked_add(n).ok_or("truncated header")?;
    let head: Value = serde_json::from_slice(bytes.get(16..body_at).ok_or("truncated header")?).map_err(|e| format!("header is not JSON: {}", e))?;
    let text = |k: &str| head[k].as_str().map(String::from).ok_or_else(|| format!("header lacks {}", k));
    let dim = usize::try_from(head["dim"].as_u64().ok_or("header lacks dim")?).map_err(|_| "header dim is out of range")?;
    if dim == 0 || dim > MAX_DIM {
        return Err(format!("header dim {} is outside 1..={}", dim, MAX_DIM));
    }
    let count = usize::try_from(head["count"].as_u64().ok_or("header lacks count")?).map_err(|_| "header count is out of range")?;
    Ok(Header { model_id: text("model_id")?, format: text("format")?, dim, count, body_at })
}

/// Every entry key of a cache, walking the length-prefixed windows without keeping the vectors.
pub fn read_keys(bytes: &[u8], h: &Header) -> Result<Vec<[u8; 32]>, String> {
    if h.dim == 0 || h.dim > MAX_DIM {
        return Err(format!("invalid dim {} (must be in 1..={})", h.dim, MAX_DIM));
    }
    if h.count as u64 > MAX_CHUNKS {
        return Err(format!("entry count {} exceeds cap {}", h.count, MAX_CHUNKS));
    }
    let mut rest = bytes.get(h.body_at..).ok_or("truncated")?;
    let mut keys = Vec::with_capacity(h.count);
    for _ in 0..h.count {
        if rest.len() < 33 {
            return Err("truncated".into());
        }
        let need = (rest[32] as usize)
            .checked_mul(h.dim)
            .and_then(|n| n.checked_mul(4))
            .and_then(|n| n.checked_add(33))
            .ok_or("entry size overflow")?;
        if rest.len() < need {
            return Err("truncated".into());
        }
        keys.push(rest[..32].try_into().unwrap());
        rest = &rest[need..];
    }
    Ok(keys)
}

pub fn check(tree: &Tree, m: Option<&Manifest>, host: &dyn Host, r: &mut Report) {
    if !tree.has_dir("vectors") {
        return;
    }
    let idx = "vectors/index.json";
    let Some(text) = tree.text(idx) else {
        return r.fail(12, idx, "missing (vectors/ exists but nothing names its caches)");
    };
    let v: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return r.fail(12, idx, format!("not valid JSON: {}", e)),
    };
    if v["vectors"].as_u64() != Some(1) {
        r.fail(12, idx, "`vectors` must be 1");
    }
    let Some(caches) = v["caches"].as_array() else {
        return r.fail(12, idx, "`caches` must be a list");
    };
    let named: HashSet<String> = caches.iter().filter_map(|c| c["file"].as_str().map(|f| format!("vectors/{}", f))).collect();
    for e in tree.under("vectors/").filter(|e| e.path != idx && !named.contains(&e.path)) {
        r.note(12, &e.path, "is not named in vectors/index.json; ignored");
    }
    let mut reachable: Option<Option<HashSet<[u8; 32]>>> = None;
    for c in caches {
        let Some(file) = c["file"].as_str() else {
            r.fail(12, idx, "a cache entry has no `file`");
            continue;
        };
        let path = format!("vectors/{}", file);
        if file.contains('/') || file.contains("..") {
            r.fail(12, idx, format!("`{}` must be a file name inside vectors/", file));
            continue;
        }
        let Some(entry) = tree.get(&path) else {
            r.fail(12, idx, format!("names {} which does not exist", file));
            continue;
        };
        if entry.bytes > MAX_CACHE_BYTES {
            r.warn(12, &path, format!("{} MiB is over the {} MiB cap; ignored, the install embeds locally", entry.bytes / (1024 * 1024), MAX_CACHE_BYTES / (1024 * 1024)));
            continue;
        }
        if let Some(n) = c["chunks"].as_u64().filter(|n| *n > MAX_CHUNKS) {
            r.warn(12, &path, format!("{} chunks is over the {} cap; ignored, the install embeds locally", n, MAX_CHUNKS));
            continue;
        }
        if c["dtype"].as_str().is_some_and(|d| d != "f32") {
            r.warn(12, &path, format!("dtype `{}` needs the DLPHVEC1 reader revision; ignored by this build", c["dtype"].as_str().unwrap_or("")));
            continue;
        }
        let Some(bytes) = tree.read(&path) else {
            continue;
        };
        let h = match read_header(&bytes) {
            Ok(h) => h,
            Err(e) => {
                r.fail(12, &path, e);
                continue;
            }
        };
        let mut disagree = |what: &str, index: String, file: String| r.fail(12, &path, format!("header {} is `{}` but vectors/index.json says `{}`", what, file, index));
        if c["model_id"].as_str() != Some(h.model_id.as_str()) {
            disagree("model_id", c["model_id"].to_string(), h.model_id.clone());
        }
        if c["dim"].as_u64() != Some(h.dim as u64) {
            disagree("dim", c["dim"].to_string(), h.dim.to_string());
        }
        if c["embedding_format"].as_str() != Some(h.format.as_str()) {
            disagree("format", c["embedding_format"].to_string(), h.format.clone());
        }
        if c["chunks"].as_u64().is_some_and(|n| n != h.count as u64) {
            disagree("count", c["chunks"].to_string(), h.count.to_string());
        }
        if h.count as u64 > MAX_CHUNKS {
            r.warn(12, &path, format!("{} chunks is over the {} cap; ignored, the install embeds locally", h.count, MAX_CHUNKS));
            continue;
        }
        let keys = match read_keys(&bytes, &h) {
            Ok(k) => k,
            Err(e) => {
                r.fail(12, &path, format!("{} (the header promises {} entries)", e, h.count));
                continue;
            }
        };
        let set = reachable.get_or_insert_with(|| m.and_then(|m| host.chunk_keys(&m.org, &m.name, &crate::tree::Tree::texts(tree, "knowledge/", ".md"))));
        match set {
            None => r.note(12, &path, "key reachability was not checked: this build cannot chunk (the install re-checks at add)"),
            Some(set) => {
                let missing = keys.iter().filter(|k| !set.contains(*k)).count();
                if keys.is_empty() || missing == 0 {
                    continue;
                }
                let share = missing as f64 / keys.len() as f64;
                let msg = format!("{} of {} keys are not the hash of any chunk of the bundle's own text ({:.1}%)", missing, keys.len(), share * 100.0);
                if share > UNREACHABLE_ERROR {
                    r.fail(12, &path, format!("{}: the cache was built from other text", msg));
                } else {
                    r.warn(12, &path, msg);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_header(json: &str) -> Vec<u8> {
        let mut out = Vec::from(MAGIC.as_slice());
        out.extend_from_slice(&(json.len() as u64).to_le_bytes());
        out.extend_from_slice(json.as_bytes());
        out
    }

    #[test]
    fn read_header_rejects_zero_and_oversized_dim() {
        let zero = pack_header(r#"{"model_id":"m","format":"f","dim":0,"count":0}"#);
        assert!(read_header(&zero).unwrap_err().contains("dim"));
        let huge = pack_header(&format!(r#"{{"model_id":"m","format":"f","dim":{},"count":0}}"#, MAX_DIM + 1));
        assert!(read_header(&huge).unwrap_err().contains("dim"));
        let ok = pack_header(r#"{"model_id":"m","format":"f","dim":8,"count":0}"#);
        assert_eq!(read_header(&ok).unwrap().dim, 8);
    }

    #[test]
    fn read_keys_rejects_overflow_and_excess_count() {
        let mut bytes = vec![0u8; 40];
        bytes[32] = 255;
        let overflow = Header { model_id: "m".into(), format: "f".into(), dim: usize::MAX / 2, count: 1, body_at: 0 };
        assert!(read_keys(&bytes, &overflow).is_err());
        let too_many = Header { model_id: "m".into(), format: "f".into(), dim: 4, count: (MAX_CHUNKS as usize) + 1, body_at: 0 };
        assert!(read_keys(&bytes, &too_many).unwrap_err().contains("exceeds cap"));
        let bad_body = Header { model_id: "m".into(), format: "f".into(), dim: 4, count: 1, body_at: 999 };
        assert!(read_keys(&bytes, &bad_body).is_err());
    }
}
