//! Visual choices for the Decisions page (REV-7): validation, single-read loading, magic-byte & SVG XML safety,
//! base64 embedding, and safe `file://` links.
//!
//! No external crates added: base64 encoding and strict SVG XML well-formedness live here.

use serde_json::{json, Value};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// Hard cap per image (2 MiB raw bytes).
pub(crate) const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
/// Hard cap summed across all questions on the Decisions page (10 MiB raw bytes).
pub(crate) const MAX_TOTAL_IMAGE_BYTES: usize = 10 * 1024 * 1024;
/// Fixed hash marker used when an image is missing, unreadable, invalid, forbidden, or overgrown at render.
pub(crate) const MISSING_SHA256: &str = "missing";

/// An image reference declared on a question and stored in `open.md` (never raw base64 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImageRef {
    pub(crate) path: String,
    pub(crate) alt: String,
    pub(crate) variant: Option<String>,
    pub(crate) sha256: String,
}

/// The result of resolving one image reference from disk in a single read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedImage {
    pub(crate) path: String,
    pub(crate) alt: String,
    pub(crate) variant: Option<String>,
    /// Live SHA-256 hex digest of the validated bytes, or [`MISSING_SHA256`] when missing/invalid.
    pub(crate) sha256: String,
    pub(crate) filename: String,
    pub(crate) valid: bool,
    pub(crate) mime: Option<String>,
    pub(crate) data_uri: Option<String>,
    /// Percent-encoded `file://` link for validated raster images only (never for SVG).
    pub(crate) file_link: Option<String>,
    pub(crate) reason: Option<String>,
    pub(crate) byte_len: usize,
}

impl ResolvedImage {
    pub(crate) fn missing(img: &ImageRef, reason: impl Into<String>) -> Self {
        let filename = display_filename(&img.path);
        Self {
            path: img.path.clone(),
            alt: img.alt.clone(),
            variant: img.variant.clone(),
            sha256: MISSING_SHA256.into(),
            filename,
            valid: false,
            mime: None,
            data_uri: None,
            file_link: None,
            reason: Some(reason.into()),
            byte_len: 0,
        }
    }

    pub(crate) fn json(&self) -> Value {
        let mut obj = json!({
            "path": self.path,
            "alt": self.alt,
            "variant": self.variant,
            "sha256": self.sha256,
            "filename": self.filename,
            "valid": self.valid,
        });
        let m = obj.as_object_mut().expect("object");
        if self.valid {
            if let Some(mime) = &self.mime {
                m.insert("mime".into(), json!(mime));
            }
            if let Some(uri) = &self.data_uri {
                m.insert("data_uri".into(), json!(uri));
            }
            // Never emit a clickable file:// link for SVG (REV-7).
            if self.mime.as_deref() != Some("image/svg+xml") {
                if let Some(link) = &self.file_link {
                    m.insert("file_link".into(), json!(link));
                }
            }
        } else if let Some(reason) = &self.reason {
            m.insert("reason".into(), json!(reason));
        }
        obj
    }
}

/// Extract a plain basename for display.
pub(crate) fn display_filename(path: &str) -> String {
    let trimmed = path.trim();
    trimmed
        .rsplit(['/', '\\'])
        .find(|s| !s.is_empty())
        .unwrap_or(trimmed)
        .to_string()
}

/// True when `raw` (trimmed) starts with any URI scheme `<scheme>:` (RFC 3986, case-insensitive).
pub(crate) fn has_scheme(raw: &str) -> bool {
    let s = raw.trim();
    let Some((prefix, _)) = s.split_once(':') else {
        return false;
    };
    let mut chars = prefix.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// True when any `/` or `\`-separated segment is `..`.
pub(crate) fn has_parent_traversal(raw: &str) -> bool {
    raw.split(['/', '\\']).any(|seg| seg == "..")
}

/// True when a path (local or URL path before `?`/`#`) ends with `.svg` (case-insensitive).
pub(crate) fn is_svg_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    let before_query = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    before_query.to_ascii_lowercase().ends_with(".svg")
}

fn extension_mime(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

fn detect_raster_magic(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("image/png");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    None
}

/// Percent-encode a canonical absolute file path as a `file://` URI.
pub(crate) fn file_uri(real: &Path) -> Option<String> {
    let plain = |b: u8| {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            char::from(b).to_string()
        } else {
            format!("%{b:02X}")
        }
    };
    Some(format!("file://{}", real.to_str()?.bytes().map(plain).collect::<String>()))
}

/// Standard RFC 4648 base64 encoding with `=` padding.
pub(crate) fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Validate that `bytes` is a safe, well-formed UTF-8 SVG XML document with root `<svg>`.
/// Refuses `<!DOCTYPE` and `<!ENTITY` (case-insensitive) BEFORE parsing XML.
pub(crate) fn validate_svg(bytes: &[u8]) -> Result<(), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "SVG is not valid UTF-8".to_string())?;
    // Pre-parse check required by REV-7: refuse <!DOCTYPE and <!ENTITY (case-insensitive).
    let lower = text.to_ascii_lowercase();
    if lower.contains("<!doctype") {
        return Err("SVG contains forbidden <!DOCTYPE".into());
    }
    if lower.contains("<!entity") {
        return Err("SVG contains forbidden <!ENTITY".into());
    }
    if text
        .chars()
        .any(|c| matches!(c, '\0'..='\x08' | '\x0B' | '\x0C' | '\x0E'..='\x1F'))
    {
        return Err("SVG contains invalid XML control character".into());
    }
    let body = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    parse_svg_xml(body)
}

fn is_xml_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

fn is_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b == b':' || b >= 0x80
}

fn is_name_char(b: u8) -> bool {
    is_name_start(b) || b.is_ascii_digit() || b == b'-' || b == b'.'
}

struct Xml<'a> {
    s: &'a [u8],
    pos: usize,
}

impl<'a> Xml<'a> {
    fn new(text: &'a str) -> Self {
        Self { s: text.as_bytes(), pos: 0 }
    }

    fn rest(&self) -> &[u8] {
        &self.s[self.pos..]
    }

    fn skip_ws(&mut self) {
        while self.pos < self.s.len() && is_xml_ws(self.s[self.pos]) {
            self.pos += 1;
        }
    }

    fn skip_comment(&mut self) -> Result<(), String> {
        if !self.rest().starts_with(b"<!--") {
            return Err("invalid XML comment".into());
        }
        self.pos += 4;
        let rest = &self.s[self.pos..];
        let Some(end) = rest.windows(3).position(|w| w == b"-->") else {
            return Err("unclosed XML comment".into());
        };
        if rest[..end].windows(2).any(|w| w == b"--") {
            return Err("invalid `--` inside XML comment".into());
        }
        self.pos += end + 3;
        Ok(())
    }

    fn skip_pi(&mut self) -> Result<(), String> {
        if !self.rest().starts_with(b"<?") {
            return Err("invalid XML processing instruction".into());
        }
        self.pos += 2;
        let rest = &self.s[self.pos..];
        let Some(end) = rest.windows(2).position(|w| w == b"?>") else {
            return Err("unclosed XML processing instruction".into());
        };
        self.pos += end + 2;
        Ok(())
    }

    fn skip_cdata(&mut self) -> Result<(), String> {
        if !self.rest().starts_with(b"<![CDATA[") {
            return Err("invalid CDATA section".into());
        }
        self.pos += 9;
        let rest = &self.s[self.pos..];
        let Some(end) = rest.windows(3).position(|w| w == b"]]>") else {
            return Err("unclosed CDATA section".into());
        };
        self.pos += end + 3;
        Ok(())
    }

    fn read_name(&mut self) -> Result<&'a str, String> {
        let start = self.pos;
        if start >= self.s.len() || !is_name_start(self.s[start]) {
            return Err("expected XML name".into());
        }
        self.pos += 1;
        while self.pos < self.s.len() && is_name_char(self.s[self.pos]) {
            self.pos += 1;
        }
        std::str::from_utf8(&self.s[start..self.pos]).map_err(|_| "invalid UTF-8 in XML name".into())
    }

    fn skip_attrs(&mut self) -> Result<bool, String> {
        loop {
            let had_ws = self.pos < self.s.len() && is_xml_ws(self.s[self.pos]);
            self.skip_ws();
            if self.rest().starts_with(b"/>") {
                self.pos += 2;
                return Ok(true);
            }
            if self.rest().starts_with(b">") {
                self.pos += 1;
                return Ok(false);
            }
            if self.pos >= self.s.len() {
                return Err("unclosed XML start tag".into());
            }
            if !had_ws {
                return Err("expected whitespace before XML attribute".into());
            }
            let _attr_name = self.read_name()?;
            self.skip_ws();
            if self.pos >= self.s.len() || self.s[self.pos] != b'=' {
                return Err("expected `=` after XML attribute name".into());
            }
            self.pos += 1;
            self.skip_ws();
            if self.pos >= self.s.len() || !matches!(self.s[self.pos], b'"' | b'\'') {
                return Err("expected quoted XML attribute value".into());
            }
            let quote = self.s[self.pos];
            self.pos += 1;
            while self.pos < self.s.len() && self.s[self.pos] != quote {
                if self.s[self.pos] == b'<' {
                    return Err("unescaped `<` inside XML attribute value".into());
                }
                self.pos += 1;
            }
            if self.pos >= self.s.len() {
                return Err("unclosed XML attribute value".into());
            }
            self.pos += 1;
        }
    }

    fn skip_misc(&mut self) -> Result<(), String> {
        loop {
            self.skip_ws();
            if self.rest().starts_with(b"<!--") {
                self.skip_comment()?;
            } else if self.rest().starts_with(b"<?") {
                self.skip_pi()?;
            } else {
                break;
            }
        }
        Ok(())
    }
}

fn parse_svg_xml(text: &str) -> Result<(), String> {
    let mut xml = Xml::new(text);
    xml.skip_misc()?;
    if !xml.rest().starts_with(b"<") || xml.rest().starts_with(b"<!") || xml.rest().starts_with(b"</") {
        return Err("SVG has no valid root <svg> element".into());
    }
    xml.pos += 1;
    let root = xml.read_name()?;
    if root != "svg" {
        return Err(format!("SVG root element must be <svg>, not <{root}>"));
    }
    let self_closing = xml.skip_attrs()?;
    if !self_closing {
        let mut stack = vec![root];
        while !stack.is_empty() {
            let Some(rel_lt) = xml.rest().iter().position(|&b| b == b'<') else {
                return Err(format!("unclosed XML element <{}>", stack.last().unwrap()));
            };
            xml.pos += rel_lt;
            let rest = xml.rest();
            if rest.starts_with(b"<!--") {
                xml.skip_comment()?;
            } else if rest.starts_with(b"<?") {
                xml.skip_pi()?;
            } else if rest.starts_with(b"<![CDATA[") {
                xml.skip_cdata()?;
            } else if rest.starts_with(b"<!") {
                return Err("SVG contains unsupported XML declaration".into());
            } else if rest.starts_with(b"</") {
                xml.pos += 2;
                let name = xml.read_name()?;
                xml.skip_ws();
                if xml.pos >= xml.s.len() || xml.s[xml.pos] != b'>' {
                    return Err(format!("malformed closing tag </{name}>"));
                }
                xml.pos += 1;
                let expected = stack.pop().unwrap();
                if name != expected {
                    return Err(format!("mismatched closing tag </{name}> for <{expected}>"));
                }
            } else {
                xml.pos += 1;
                let name = xml.read_name()?;
                let closed = xml.skip_attrs()?;
                if !closed {
                    stack.push(name);
                }
            }
        }
    }
    xml.skip_misc()?;
    if xml.pos != xml.s.len() {
        return Err("unexpected content after closing </svg>".into());
    }
    Ok(())
}

/// Validate and read a single image from disk in ONE open/read pass.
/// On success returns the `ResolvedImage` with `valid: true`, live `sha256`, optional `data_uri`, and raster-only `file_link`.
pub(crate) fn validate_and_read(
    img: &ImageRef,
    project_root: &Path,
    reviews_root: Option<&Path>,
    total_used: usize,
    include_data: bool,
) -> Result<ResolvedImage, String> {
    let trimmed = img.path.trim();
    if trimmed.is_empty() {
        return Err("image path is empty".into());
    }
    if trimmed.chars().any(char::is_control) {
        return Err("image path contains control characters".into());
    }
    if has_scheme(trimmed) {
        return Err("image path must not use a URI scheme".into());
    }
    if has_parent_traversal(trimmed) {
        return Err("image path must not contain `..` traversal".into());
    }
    if delphi_guard::secret::secret_listed(trimmed) {
        return Err("image path matches SHARE-7 secret list".into());
    }

    let project_canon = project_root
        .canonicalize()
        .map_err(|_| "project root could not be resolved".to_string())?;
    let reviews_canon = reviews_root.and_then(|r| r.canonicalize().ok());

    let candidate = resolve_candidate(trimmed, project_root, reviews_root)
        .ok_or_else(|| "image file is missing".to_string())?;
    let real = candidate
        .canonicalize()
        .map_err(|_| "image file is missing or unreadable".to_string())?;

    // Must lie strictly inside project root or this project's reviews/.
    let rel = strict_relative(&real, &project_canon)
        .or_else(|| reviews_canon.as_deref().and_then(|rr| strict_relative(&real, rr)))
        .ok_or_else(|| "image path is outside this project root and its reviews/ folder".to_string())?;

    // Hidden-component check RELATIVE to the allowed root (never ancestor directories above it).
    if has_hidden_component(rel) {
        return Err("image path contains a hidden component".into());
    }
    if delphi_guard::secret::secret_listed(&rel.to_string_lossy()) {
        return Err("image path matches SHARE-7 secret list".into());
    }

    let expected_mime = extension_mime(&real)
        .ok_or_else(|| "unsupported image extension (allowed: .png, .jpg, .jpeg, .webp, .svg)".to_string())?;

    // Single non-blocking open + fstat + bounded single read (no check-then-reopen race, and FIFOs never hang).
    let file = open_nonblocking(&real).map_err(|_| "image file is unreadable".to_string())?;
    let meta = file.metadata().map_err(|_| "image metadata unreadable".to_string())?;
    if !meta.is_file() {
        return Err("image path is not a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take((MAX_IMAGE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "image file could not be read".to_string())?;

    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("image exceeds 2 MiB per-image limit".into());
    }
    if total_used.saturating_add(bytes.len()) > MAX_TOTAL_IMAGE_BYTES {
        return Err("total images on page exceed 10 MiB limit".into());
    }

    if expected_mime == "image/svg+xml" {
        validate_svg(&bytes)?;
    } else {
        let detected = detect_raster_magic(&bytes)
            .ok_or_else(|| "file content does not match PNG, JPEG or WebP magic bytes".to_string())?;
        if detected != expected_mime {
            return Err(format!("extension expects {expected_mime} but file bytes are {detected}"));
        }
    }

    let sha256 = crate::library::sha256_hex(&bytes);
    let data_uri = include_data.then(|| format!("data:{expected_mime};base64,{}", encode_base64(&bytes)));
    let file_link = if expected_mime == "image/svg+xml" { None } else { file_uri(&real) };
    let filename = real
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| display_filename(&img.path));

    Ok(ResolvedImage {
        path: img.path.clone(),
        alt: img.alt.clone(),
        variant: img.variant.clone(),
        sha256,
        filename,
        valid: true,
        mime: Some(expected_mime.into()),
        data_uri,
        file_link,
        reason: None,
        byte_len: bytes.len(),
    })
}

fn open_nonblocking(path: &Path) -> Result<std::fs::File, std::io::Error> {
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // O_NONBLOCK prevents opening a FIFO/named pipe from hanging before fstat/is_file rejects it.
        #[cfg(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd",
            target_os = "dragonfly"
        ))]
        const O_NONBLOCK: i32 = 0x0004;
        #[cfg(not(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd",
            target_os = "dragonfly"
        )))]
        const O_NONBLOCK: i32 = 0x0800;
        opts.custom_flags(O_NONBLOCK);
    }
    opts.open(path)
}

fn resolve_candidate(trimmed: &str, project_root: &Path, reviews_root: Option<&Path>) -> Option<PathBuf> {
    let p = Path::new(trimmed);
    if p.is_absolute() {
        return Some(p.to_path_buf());
    }
    let in_project = project_root.join(p);
    if in_project.exists() || in_project.symlink_metadata().is_ok() {
        return Some(in_project);
    }
    if let Some(rr) = reviews_root {
        let in_reviews = rr.join(p);
        if in_reviews.exists() || in_reviews.symlink_metadata().is_ok() {
            return Some(in_reviews);
        }
    }
    None
}

fn strict_relative<'a>(real: &'a Path, root: &Path) -> Option<&'a Path> {
    let rel = real.strip_prefix(root).ok()?;
    (!rel.as_os_str().is_empty()).then_some(rel)
}

fn has_hidden_component(rel: &Path) -> bool {
    rel.components().any(|c| match c {
        Component::Normal(name) => name.to_string_lossy().starts_with('.'),
        _ => false,
    })
}

/// Resolve all images for a list of questions, enforcing the 10 MiB total raw byte cap across all questions on the page.
pub(crate) fn resolve_question_images(
    images: &[ImageRef],
    project_root: &Path,
    reviews_root: Option<&Path>,
    total_used: &mut usize,
    include_data: bool,
) -> Vec<ResolvedImage> {
    let mut out = Vec::with_capacity(images.len());
    for img in images {
        match validate_and_read(img, project_root, reviews_root, *total_used, include_data) {
            Ok(resolved) => {
                *total_used = total_used.saturating_add(resolved.byte_len);
                out.push(resolved);
            }
            Err(reason) => out.push(ResolvedImage::missing(img, reason)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foob"), "Zm9vYg==");
        assert_eq!(encode_base64(b"fooba"), "Zm9vYmE=");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn scheme_refusal_is_trimmed_and_case_insensitive() {
        for bad in [
            "http://example.com/a.png",
            "  HTTPS://example.com/a.png",
            "DATA:image/png;base64,abc",
            "  javaScript:alert(1)",
            "File:///etc/passwd",
            "ftp://example.com/a.png",
            "blob:https://example.com/123",
            "custom+scheme:foo",
        ] {
            assert!(has_scheme(bad), "expected scheme refusal for {bad:?}");
        }
        for ok in ["assets/shot.png", "light.svg", "./shot.webp", "/abs/path/img.jpg"] {
            assert!(!has_scheme(ok), "did not expect scheme refusal for {ok:?}");
        }
    }

    #[test]
    fn svg_validation_refuses_doctype_entity_and_malformed_xml() {
        assert!(validate_svg(br#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="1" height="1"/></svg>"#).is_ok());
        assert!(validate_svg(br#"<?xml version="1.0" encoding="UTF-8"?><svg><g><circle r="1"/></g></svg>"#).is_ok());
        assert!(validate_svg(br#"<!DOCTYPE svg><svg></svg>"#).is_err());
        assert!(validate_svg(br#"<!doctype svg SYSTEM "evil"><svg></svg>"#).is_err());
        assert!(validate_svg(br#"<svg><!ENTITY x "y"></svg>"#).is_err());
        assert!(validate_svg(br#"<svg><!entity x "y"></svg>"#).is_err());
        assert!(validate_svg(br#"<html><body>no</body></html>"#).is_err());
        assert!(validate_svg(br#"<SVG></SVG>"#).is_err());
        assert!(validate_svg(br#"<svg><g></svg>"#).is_err());
        assert!(validate_svg(br#"<svg><g></g></svg><svg/>"#).is_err());
        assert!(validate_svg(b"\xff\xfe<svg/>").is_err());
    }
}
