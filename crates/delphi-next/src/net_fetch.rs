//! Shared plain-HTTPS fetch, checksum verification, GitHub `owner/repo` validation, `LATEST.json` manifest parsing,
//! and safe `.tar.gz` extraction used by `update` (HOST-19, HOST-20), `setup` (HOST-12), and `bundle add` (SHARE-6).

use crate::library::sha256_hex;
use crate::release::PROGRAM;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

pub const DEFAULT_REPO: &str = "jessevondoom/delphi";
pub const LATEST_FILE: &str = "LATEST.json";
pub const MANIFEST_TIMEOUT: Duration = Duration::from_secs(30);
pub const ARCHIVE_TIMEOUT: Duration = Duration::from_secs(120);
pub const MANIFEST_CAP: usize = 1024 * 1024;
pub const ARCHIVE_CAP: usize = 256 * 1024 * 1024;
pub const EXTRACTED_CAP: u64 = 512 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 10_000;
pub const MAX_REDIRECTS: usize = 10;

/// Removes a private (`0700`) temporary staging folder when dropped.
pub struct Staging(pub PathBuf);

impl Staging {
    pub fn new(prefix: &str) -> Result<Self, String> {
        use std::os::unix::fs::DirBuilderExt;
        let base = std::env::temp_dir();
        let pid = std::process::id();
        for attempt in 0u32..16 {
            let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
            let mut salt = nanos ^ ((pid as u128) << 64) ^ (attempt as u128);
            if let Ok(mut f) = File::open("/dev/urandom") {
                let mut buf = [0u8; 8];
                if f.read_exact(&mut buf).is_ok() {
                    salt ^= u64::from_le_bytes(buf) as u128;
                }
            }
            let dir = base.join(format!("{prefix}-{pid}-{salt:x}"));
            match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
                Ok(()) => return Ok(Self(dir)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("cannot create temporary folder {}: {e}", dir.display())),
            }
        }
        Err("could not create a unique temporary folder".into())
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatestAsset {
    pub file: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Latest {
    pub version: String,
    pub build: String,
    pub date: String,
    pub assets: BTreeMap<String, LatestAsset>,
}

pub fn valid_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn valid_bare_filename(s: &str) -> bool {
    !s.is_empty() && !s.contains('/') && !s.contains('\\') && s != "." && s != ".." && !s.contains("..") && !s.contains(char::is_control)
}

/// Normalize and validate a GitHub repository slug (`owner/repo`, or `https://github.com/owner/repo[.git]`).
pub fn parse_repo_slug(raw: &str) -> Result<String, String> {
    if raw.contains(char::is_control) {
        return Err("repository name contains control characters".into());
    }
    let trimmed = raw.trim().trim_end_matches('/');
    let slug = trimmed
        .strip_prefix("https://github.com/")
        .unwrap_or(trimmed)
        .strip_suffix(".git")
        .unwrap_or_else(|| trimmed.strip_prefix("https://github.com/").unwrap_or(trimmed));
    let Some((owner, repo)) = slug.split_once('/') else {
        return Err(format!("expected <owner>/<repo>, got `{raw}`"));
    };
    if repo.contains('/') {
        return Err(format!("expected <owner>/<repo>, got `{raw}`"));
    }
    let owner_ok = !owner.is_empty()
        && owner.len() <= 39
        && owner.as_bytes()[0].is_ascii_alphanumeric()
        && owner.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let repo_ok = !repo.is_empty()
        && repo.len() <= 100
        && repo != "."
        && repo != ".."
        && !repo.contains("..")
        && repo.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-');
    if !owner_ok || !repo_ok {
        return Err(format!("invalid GitHub repository `{raw}`; expected <owner>/<repo>"));
    }
    Ok(format!("{owner}/{repo}"))
}

pub fn release_base_url(repo_slug: &str) -> String {
    format!("https://github.com/{repo_slug}/releases/latest/download")
}

/// Ensure a URL is `https://` with a valid host, no control characters, and no embedded userinfo/credentials (`user:pass@`).
pub fn validate_https_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.contains(char::is_control) {
        return Err("URL contains control characters".into());
    }
    let parsed = reqwest::Url::parse(trimmed).map_err(|e| format!("invalid URL: {e}"))?;
    if parsed.scheme() != "https" {
        return Err("only https:// URLs are allowed".into());
    }
    if parsed.host_str().is_none() {
        return Err("URL has no host".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URLs carrying user information or credentials are refused".into());
    }
    Ok(())
}

pub fn parse_latest(text: &str) -> Result<Latest, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("{LATEST_FILE} is not valid JSON: {e}"))?;
    let word = |k: &str| {
        v[k].as_str()
            .filter(|s| !s.is_empty() && !s.contains(char::is_control))
            .map(String::from)
            .ok_or_else(|| format!("{LATEST_FILE} has no `{k}`"))
    };
    let obj = v["assets"].as_object().ok_or_else(|| format!("{LATEST_FILE} has no `assets`"))?;
    let mut assets = BTreeMap::new();
    for (target, entry) in obj {
        let file = entry["file"]
            .as_str()
            .filter(|s| valid_bare_filename(s))
            .ok_or_else(|| format!("{LATEST_FILE} has an invalid `file` for {target}"))?;
        let sha256 = entry["sha256"]
            .as_str()
            .filter(|s| valid_hex64(s))
            .ok_or_else(|| format!("{LATEST_FILE} has an invalid `sha256` for {target}"))?;
        assets.insert(target.clone(), LatestAsset { file: file.to_string(), sha256: sha256.to_string() });
    }
    Ok(Latest { version: word("version")?, build: word("build")?, date: word("date")?, assets })
}

pub fn target_triple() -> Result<&'static str, String> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        (os, arch) => Err(format!("no published release target for {arch}-{os}")),
    }
}

pub fn https_client(timeout: Duration) -> Result<reqwest::blocking::Client, String> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS {
            return attempt.error("too many redirects");
        }
        if attempt.url().scheme() != "https" {
            return attempt.error("refused redirect off HTTPS");
        }
        if !attempt.url().username().is_empty() || attempt.url().password().is_some() {
            return attempt.error("refused redirect with credentials");
        }
        attempt.follow()
    });
    reqwest::blocking::Client::builder()
        .timeout(timeout)
        .redirect(policy)
        .user_agent(format!("delphi/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("cannot start HTTPS client: {e}"))
}

pub fn get_bytes(url: &str, timeout: Duration, cap: usize, label: &str) -> Result<Vec<u8>, String> {
    get_bytes_with_progress(url, timeout, cap, label, &mut |_, _| {})
}

pub fn get_bytes_with_progress(
    url: &str,
    timeout: Duration,
    cap: usize,
    label: &str,
    on_progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, String> {
    validate_https_url(url).map_err(|e| format!("refused URL for {label}: {e}"))?;
    let client = https_client(timeout)?;
    let resp = client.get(url).send().map_err(|e| format!("could not fetch {label}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("fetching {label} returned HTTP {}", resp.status()));
    }
    let total = resp.content_length();
    if let Some(len) = total.filter(|&n| n > cap as u64) {
        return Err(format!("{label} is larger than allowed ({len} bytes > {cap} bytes)"));
    }
    read_capped_with_progress(resp, cap, label, total, on_progress)
}

pub fn read_capped(reader: impl Read, cap: usize, label: &str) -> Result<Vec<u8>, String> {
    read_capped_with_progress(reader, cap, label, None, &mut |_, _| {})
}

fn read_capped_with_progress(
    mut reader: impl Read,
    cap: usize,
    label: &str,
    total: Option<u64>,
    on_progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("could not read {label}: {e}"))?;
        if n == 0 {
            break;
        }
        if out.len().saturating_add(n) > cap {
            return Err(format!("{label} exceeded the {cap}-byte limit"));
        }
        out.extend_from_slice(&buf[..n]);
        on_progress(out.len() as u64, total);
    }
    Ok(out)
}

pub fn verify_sha256(bytes: &[u8], expected_hex: &str, label: &str) -> Result<(), String> {
    let got = sha256_hex(bytes);
    if got != expected_hex {
        return Err(format!("checksum mismatch for {label}: expected {expected_hex}, got {got}"));
    }
    Ok(())
}

/// Extract a `.tar.gz` archive containing only plain files and directories, bounded in decompressed bytes and entry count.
pub fn extract_tar_gz(bytes: &[u8], dest: &Path, max_bytes: u64, mark_program_exec: bool) -> Result<(), String> {
    let decoder = flate2::read::GzDecoder::new(bytes).take(max_bytes.saturating_add(64 * 1024 * 1024));
    let mut archive = tar::Archive::new(decoder);
    let mut total: u64 = 0;
    let mut count: usize = 0;
    let entries = archive.entries().map_err(|e| format!("cannot read archive: {e}"))?;
    for entry in entries {
        count += 1;
        if count > MAX_ENTRIES {
            return Err(format!("archive contains more than {MAX_ENTRIES} entries"));
        }
        let mut entry = entry.map_err(|e| format!("damaged entry in archive: {e}"))?;
        let kind = entry.header().entry_type();
        if !matches!(kind, tar::EntryType::Regular | tar::EntryType::Directory) {
            return Err(format!("archive contains disallowed entry type ({kind:?})"));
        }
        let path = entry.path().map_err(|e| format!("invalid path in archive: {e}"))?;
        let mut clean = PathBuf::new();
        for comp in path.components() {
            match comp {
                Component::Normal(part) => clean.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(format!("archive contains unsafe path: {}", path.display()));
                }
            }
        }
        if clean.as_os_str().is_empty() {
            continue;
        }
        let out_path = dest.join(&clean);
        if kind == tar::EntryType::Directory {
            std::fs::create_dir_all(&out_path).map_err(|e| format!("cannot create {}: {e}", out_path.display()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
            }
            let size = entry.header().size().map_err(|e| format!("cannot read size of {}: {e}", clean.display()))?;
            total = total.saturating_add(size);
            if total > max_bytes {
                return Err(format!("archive expands past the {max_bytes}-byte limit"));
            }
            let mut file = File::create(&out_path).map_err(|e| format!("cannot create {}: {e}", out_path.display()))?;
            std::io::copy(&mut entry, &mut file).map_err(|e| format!("cannot write {}: {e}", out_path.display()))?;
            if mark_program_exec && clean.file_name().is_some_and(|n| n == PROGRAM) {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| format!("cannot make {} runnable: {e}", out_path.display()))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_tar_gz(entries: &[(&str, tar::EntryType, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        for (path, kind, body) in entries {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(*kind);
            h.set_mode(0o644);
            let payload = if *kind == tar::EntryType::Regular { *body } else { &[][..] };
            h.set_size(payload.len() as u64);
            if matches!(kind, tar::EntryType::Symlink | tar::EntryType::Link) {
                h.set_link_name("target").unwrap();
            }
            let name = h.as_mut_bytes();
            name[..path.len()].copy_from_slice(path.as_bytes());
            h.set_cksum();
            gz.write_all(h.as_bytes()).unwrap();
            gz.write_all(payload).unwrap();
            let rem = payload.len() % 512;
            if rem != 0 {
                gz.write_all(&vec![0u8; 512 - rem]).unwrap();
            }
        }
        gz.write_all(&[0u8; 1024]).unwrap();
        gz.finish().unwrap()
    }

    #[test]
    fn host_19_parse_repo_slug_normalizes_and_rejects_bad_values() {
        assert_eq!(parse_repo_slug("jessevondoom/delphi").unwrap(), "jessevondoom/delphi");
        assert_eq!(parse_repo_slug("alice/delphi-fork").unwrap(), "alice/delphi-fork");
        assert_eq!(parse_repo_slug("https://github.com/alice/delphi.git").unwrap(), "alice/delphi");
        assert_eq!(parse_repo_slug("https://github.com/alice/delphi/").unwrap(), "alice/delphi");
        for bad in ["", "no-slash", "a/b/c", "-bad/repo", "owner/..", "owner/bad..name", "http://github.com/a/b", "owner/repo\n"] {
            assert!(parse_repo_slug(bad).is_err(), "should reject {bad:?}");
        }
    }

    #[test]
    fn share_6_validate_https_url_refuses_http_and_userinfo() {
        assert!(validate_https_url("https://github.com/jessevondoom/delphi/releases/latest/download/LATEST.json").is_ok());
        assert!(validate_https_url("https://example.org/bundle.xbundle").is_ok());
        for bad in [
            "http://example.org/bundle.xbundle",
            "https://user:pass@example.org/bundle.xbundle",
            "https://token@example.org/bundle.xbundle",
            "file:///tmp/bundle.xbundle",
            "https://",
        ] {
            assert!(validate_https_url(bad).is_err(), "should reject {bad}");
        }
    }

    #[test]
    fn host_20_latest_manifest_validates_fields_and_rejects_bad_paths_and_hashes() {
        let good_hash = "a".repeat(64);
        let ok = format!(
            r#"{{"version":"0.9.0","build":"abc123def456","date":"2026-12-30","assets":{{"aarch64-apple-darwin":{{"file":"delphi-0.9.0-aarch64-apple-darwin.tar.gz","sha256":"{good_hash}"}}}}}}"#
        );
        let parsed = parse_latest(&ok).unwrap();
        assert_eq!(parsed.version, "0.9.0");
        assert_eq!(parsed.build, "abc123def456");
        assert_eq!(parsed.assets["aarch64-apple-darwin"].sha256, good_hash);
        assert!(parse_latest(&ok.replace("delphi-0.9.0-aarch64-apple-darwin.tar.gz", "../evil.tar.gz")).is_err());
        assert!(parse_latest(&ok.replace(&good_hash, "not-a-hash")).is_err());
    }

    #[test]
    fn host_19_read_capped_and_verify_sha256() {
        let data = b"hello world";
        assert_eq!(read_capped(&data[..], 20, "test").unwrap(), data);
        assert!(read_capped(&data[..], 5, "test").is_err());
        assert!(verify_sha256(data, &sha256_hex(data), "test").is_ok());
        assert!(verify_sha256(data, &"0".repeat(64), "test").unwrap_err().contains("checksum mismatch"));
    }

    #[test]
    fn host_19_extract_tar_gz_accepts_plain_files_and_rejects_links_traversal_and_oversize() {
        let dir = tempfile::tempdir().unwrap();
        let good = make_tar_gz(&[("pkg/RELEASE.json", tar::EntryType::Regular, b"{}"), ("pkg/delphi", tar::EntryType::Regular, b"#!/bin/sh\n")]);
        extract_tar_gz(&good, dir.path(), EXTRACTED_CAP, true).unwrap();
        assert!(dir.path().join("pkg/RELEASE.json").is_file());
        assert!(dir.path().join("pkg/delphi").is_file());

        let too_big = tempfile::tempdir().unwrap();
        assert!(extract_tar_gz(&good, too_big.path(), 4, true).is_err());

        for bad_entry in [
            ("pkg/link", tar::EntryType::Symlink, &b""[..]),
            ("pkg/hard", tar::EntryType::Link, &b""[..]),
            ("pkg/../escape", tar::EntryType::Regular, b"x"),
            ("/etc/passwd", tar::EntryType::Regular, b"x"),
        ] {
            let out = tempfile::tempdir().unwrap();
            let bad = make_tar_gz(&[bad_entry]);
            assert!(extract_tar_gz(&bad, out.path(), EXTRACTED_CAP, true).is_err(), "should reject {}", bad_entry.0);
        }
    }
}
