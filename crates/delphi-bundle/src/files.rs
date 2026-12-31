//! Steps 5 and 6 of `specs/023` §10: the file manifest `.delphi-bundle/files.json` (§3.4) and the signature slot.

use crate::manifest::Manifest;
use crate::tree::Tree;
use crate::Report;
use std::collections::{BTreeMap, BTreeSet};

pub const BUNDLE_HASH_PREFIX: &str = "blake3:";
const FILES_JSON: &str = ".delphi-bundle/files.json";
const MAX_FILES_JSON: u64 = 4 * 1024 * 1024;
/// The machine-written files that are not themselves listed in the manifest.
const UNLISTED: [&str; 4] = [".delphi-bundle/files.json", ".delphi-bundle/sig.json", ".delphi-bundle/eval.json", ".delphi-bundle/report.json"];

fn hex(b: &blake3::Hash) -> String {
    format!("{}{}", BUNDLE_HASH_PREFIX, b.to_hex())
}

/// The bundle hash: `blake3` of the raw bytes of `files.json`. It is the bundle's identity everywhere.
pub fn bundle_hash(files_json: &[u8]) -> String {
    hex(&blake3::hash(files_json))
}

/// The `files.json` the packager writes: every regular file except the three machine-written ones, keys sorted bytewise,
/// one entry per line. The bytes are deterministic, so two packagings of the same tree have the same bundle hash.
pub fn build_files_json(tree: &Tree, m: &Manifest) -> String {
    let mut entries: BTreeMap<&str, (String, u64)> = BTreeMap::new();
    for e in &tree.entries {
        if UNLISTED.contains(&e.path.as_str()) {
            continue;
        }
        if let Some(bytes) = tree.read(&e.path) {
            entries.insert(&e.path, (hex(&blake3::hash(&bytes)), bytes.len() as u64));
        }
    }
    let q = |s: &str| serde_json::to_string(s).unwrap();
    let mut out = format!("{{\n  \"bundle\": 1,\n  \"name\": {}, \"org\": {}, \"version\": {},\n  \"files\": {{\n", q(&m.name), q(&m.org), q(&m.version));
    let last = entries.len().saturating_sub(1);
    for (i, (path, (h, n))) in entries.iter().enumerate() {
        out.push_str(&format!("    {}: {{ \"blake3\": {}, \"bytes\": {} }}{}\n", q(path), q(h), n, if i == last { "" } else { "," }));
    }
    out.push_str("  }\n}\n");
    out
}

pub fn check(tree: &Tree, m: Option<&Manifest>, r: &mut Report) {
    let Some(entry) = tree.get(FILES_JSON) else {
        r.note(5, FILES_JSON, "absent: a directory under development may omit it (`package` writes it)");
        return;
    };
    if entry.bytes > MAX_FILES_JSON {
        return r.fail(5, FILES_JSON, "over 4 MiB");
    }
    let Some(raw) = tree.read(FILES_JSON) else {
        return;
    };
    let v: serde_json::Value = match serde_json::from_slice(&raw) {
        Ok(v) => v,
        Err(e) => return r.fail(5, FILES_JSON, format!("not strict JSON: {}", e)),
    };
    let Some(obj) = v.as_object() else {
        return r.fail(5, FILES_JSON, "must be a JSON object");
    };
    for k in obj.keys() {
        if !["bundle", "name", "org", "version", "files"].contains(&k.as_str()) {
            r.fail(5, FILES_JSON, format!("unknown key `{}`", k));
        }
    }
    if obj.get("bundle").and_then(|x| x.as_u64()) != Some(1) {
        r.fail(5, FILES_JSON, "`bundle` must be 1");
    }
    if let Some(m) = m {
        for (k, want) in [("name", &m.name), ("org", &m.org), ("version", &m.version)] {
            if obj.get(k).and_then(|x| x.as_str()) != Some(want.as_str()) {
                r.fail(5, FILES_JSON, format!("`{}` disagrees with bundle.toml (`{}`)", k, want));
            }
        }
    }
    let Some(files) = obj.get("files").and_then(|x| x.as_object()) else {
        return r.fail(5, FILES_JSON, "`files` must be an object");
    };
    // serde_json stores object keys in a map, so duplicate keys and bytewise order are checked directly on the raw JSON.
    let text = match std::str::from_utf8(&raw) {
        Ok(t) => t,
        Err(e) => return r.fail(5, FILES_JSON, format!("not valid UTF-8: {}", e)),
    };
    match raw_files_keys(text) {
        Err(why) => r.fail(5, FILES_JSON, why),
        Ok(keys) => {
            if keys.windows(2).any(|w| w[0].as_bytes() >= w[1].as_bytes()) {
                r.fail(5, FILES_JSON, "keys are not in strictly increasing bytewise order");
            }
        }
    }
    let listed: BTreeSet<&String> = files.keys().collect();
    let on_disk: BTreeSet<&str> = tree.entries.iter().map(|e| e.path.as_str()).filter(|p| !UNLISTED.contains(p)).collect();
    for p in &on_disk {
        let Some(want) = files.get(*p) else {
            r.fail(5, p, "is not listed in files.json");
            continue;
        };
        let bytes = tree.read(p).unwrap_or_default();
        let got = hex(&blake3::hash(&bytes));
        if want.get("blake3").and_then(|x| x.as_str()) != Some(got.as_str()) {
            r.fail(5, p, "hash differs from files.json");
        } else if want.get("bytes").and_then(|x| x.as_u64()) != Some(bytes.len() as u64) {
            r.fail(5, p, "size differs from files.json");
        }
        if let Some(o) = want.as_object() {
            if o.keys().any(|k| k != "blake3" && k != "bytes") {
                r.fail(5, p, "files.json entry has keys other than blake3 and bytes");
            }
        }
    }
    for p in listed {
        if !on_disk.contains(p.as_str()) {
            r.fail(5, p, "is listed in files.json but missing from the tree");
        }
    }
    r.bundle_hash = Some(bundle_hash(&raw));
}

/// Strict raw-JSON object scanner: rejects duplicate keys in every object and returns the decoded keys of the
/// top-level `"files"` object in document order.
fn raw_files_keys(text: &str) -> Result<Vec<String>, String> {
    struct Scanner<'a> {
        src: &'a [u8],
        pos: usize,
        files_keys: Vec<String>,
    }

    impl<'a> Scanner<'a> {
        fn ws(&mut self) {
            while self.pos < self.src.len() && matches!(self.src[self.pos], b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            }
        }

        fn take(&mut self, b: u8) -> Result<(), String> {
            self.ws();
            if self.src.get(self.pos) == Some(&b) {
                self.pos += 1;
                Ok(())
            } else {
                Err(format!("expected `{}` in strict JSON", b as char))
            }
        }

        fn string(&mut self) -> Result<String, String> {
            self.ws();
            if self.src.get(self.pos) != Some(&b'"') {
                return Err("expected JSON string".into());
            }
            let start = self.pos;
            self.pos += 1;
            while self.pos < self.src.len() {
                match self.src[self.pos] {
                    b'\\' => self.pos += 2,
                    b'"' => {
                        self.pos += 1;
                        let raw = std::str::from_utf8(&self.src[start..self.pos]).map_err(|e| format!("not valid UTF-8: {}", e))?;
                        return serde_json::from_str(raw).map_err(|e| format!("invalid JSON string: {}", e));
                    }
                    _ => self.pos += 1,
                }
            }
            Err("unterminated JSON string".into())
        }

        fn value(&mut self, collect_keys: bool) -> Result<(), String> {
            self.ws();
            match self.src.get(self.pos) {
                Some(b'{') => self.object(collect_keys, false),
                Some(b'[') => {
                    self.pos += 1;
                    self.ws();
                    if self.src.get(self.pos) == Some(&b']') {
                        self.pos += 1;
                        return Ok(());
                    }
                    loop {
                        self.value(false)?;
                        self.ws();
                        match self.src.get(self.pos) {
                            Some(b',') => self.pos += 1,
                            Some(b']') => {
                                self.pos += 1;
                                return Ok(());
                            }
                            _ => return Err("expected `,` or `]` in JSON array".into()),
                        }
                    }
                }
                Some(b'"') => {
                    self.string()?;
                    Ok(())
                }
                Some(_) => {
                    while self.pos < self.src.len() && !matches!(self.src[self.pos], b' ' | b'\t' | b'\r' | b'\n' | b',' | b']' | b'}') {
                        self.pos += 1;
                    }
                    Ok(())
                }
                None => Err("unexpected end of JSON".into()),
            }
        }

        fn object(&mut self, collect_keys: bool, is_root: bool) -> Result<(), String> {
            self.take(b'{')?;
            self.ws();
            if self.src.get(self.pos) == Some(&b'}') {
                self.pos += 1;
                return Ok(());
            }
            let mut seen = BTreeSet::new();
            loop {
                let key = self.string()?;
                if !seen.insert(key.clone()) {
                    return Err(format!("duplicate key `{}`", key));
                }
                let is_files = is_root && key == "files";
                if collect_keys {
                    self.files_keys.push(key);
                }
                self.take(b':')?;
                self.value(is_files)?;
                self.ws();
                match self.src.get(self.pos) {
                    Some(b',') => self.pos += 1,
                    Some(b'}') => {
                        self.pos += 1;
                        return Ok(());
                    }
                    _ => return Err("expected `,` or `}` in JSON object".into()),
                }
            }
        }
    }

    let mut sc = Scanner { src: text.as_bytes(), pos: 0, files_keys: Vec::new() };
    sc.object(false, true)?;
    sc.ws();
    if sc.pos != sc.src.len() {
        return Err("trailing content after JSON object".into());
    }
    Ok(sc.files_keys)
}

/// Step 6 (`specs/023` §10, `specs/024` §2.1): a `sig.json` must verify, strictly, over this bundle's `org`, `name`,
/// `version` and the bytes of `files.json`, and its key must be `publisher.did`. No `sig.json` is not a failure.
pub fn check_signature(tree: &Tree, m: Option<&Manifest>, r: &mut Report) {
    const SIG: &str = ".delphi-bundle/sig.json";
    let Some(entry) = tree.get(SIG) else {
        // Signing is recommended whenever a publisher says who they are (`specs/024` §2.4).
        if m.is_some_and(|m| m.publisher_did.is_some()) {
            r.note(6, "", "unsigned: publisher.did is set, so `delphi bundle sign` is recommended");
        } else {
            r.note(6, "", "unsigned");
        }
        return;
    };
    let Some(m) = m else {
        return r.fail(6, SIG, "present but bundle.toml could not be read, so it cannot be verified");
    };
    if entry.bytes > delphi_xenia::bundle_sig::MAX_SIG_BYTES as u64 {
        return r.fail(6, SIG, "over 1 KiB");
    }
    let (Some(files_json), Some(sig_bytes)) = (tree.read(FILES_JSON), tree.read(SIG)) else {
        return r.fail(6, SIG, "present but there is no files.json to verify it against");
    };
    // A flipped byte in any file is a step 5 failure; a signed bundle also fails here, because what was signed is the
    // manifest that no longer describes this tree (`specs/024` AC-1: each fails at the signature step).
    if r.fails.iter().any(|f| f.step == 5) {
        r.fail(6, SIG, "its files are not the ones its maker signed");
    }
    match delphi_xenia::bundle_sig::verify(&m.org, &m.name, &m.version, &files_json, &sig_bytes) {
        Err(e) => r.fail(6, SIG, format!("does not verify under `{}/{}@{}`: {}", m.org, m.name, m.version, e)),
        Ok(car) => match m.publisher_did.as_deref() {
            None => r.fail(6, SIG, "present but publisher.did is not set in bundle.toml"),
            Some(did) if did != car.kid => r.fail(6, SIG, "signed by a key other than publisher.did"),
            Some(_) => {
                r.note(6, SIG, format!("signed by {} at {}", car.kid, car.signed_at));
                if r.fails.iter().all(|f| f.step != 5 && f.step != 6) {
                    r.signer = Some(car.kid);
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;

    fn test_manifest() -> Manifest {
        Manifest { name: "demo".into(), org: "acme".into(), version: "1.0.0".into(), ..Manifest::default() }
    }

    #[test]
    fn raw_files_keys_checks_order_when_bytes_precedes_blake3() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path();
        std::fs::create_dir_all(dir.join(".delphi-bundle")).unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        std::fs::write(dir.join("b.txt"), "b").unwrap();
        let ha = hex(&blake3::hash(b"a"));
        let hb = hex(&blake3::hash(b"b"));
        let out_of_order = format!(
            "{{\n  \"bundle\": 1, \"name\": \"demo\", \"org\": \"acme\", \"version\": \"1.0.0\",\n  \"files\": {{\n    \"b.txt\": {{ \"bytes\": 1, \"blake3\": \"{hb}\" }},\n    \"a.txt\": {{ \"bytes\": 1, \"blake3\": \"{ha}\" }}\n  }}\n}}\n"
        );
        std::fs::write(dir.join(FILES_JSON), out_of_order).unwrap();
        let mut r = Report::default();
        check(&Tree::open(dir), Some(&test_manifest()), &mut r);
        assert!(r.fails.iter().any(|f| f.step == 5 && f.msg.contains("bytewise order")), "{:?}", r.fails);
    }

    #[test]
    fn raw_files_keys_rejects_duplicate_keys() {
        let dup_entry = r#"{"bundle":1,"name":"demo","org":"acme","version":"1.0.0","files":{"a.txt":{"blake3":"x","bytes":1},"a.txt":{"blake3":"y","bytes":1}}}"#;
        assert!(raw_files_keys(dup_entry).unwrap_err().contains("duplicate key `a.txt`"));
        let dup_inner = r#"{"bundle":1,"files":{"a.txt":{"blake3":"x","blake3":"y","bytes":1}}}"#;
        assert!(raw_files_keys(dup_inner).unwrap_err().contains("duplicate key `blake3`"));
    }
}
