//! `delphi capture <file|url> [--address <url>] [--http-status <n>]` (CAP-1, CAP-4 to CAP-6, CAP-8, C24).
//!
//! `capture <url>` uses the guarded fetcher (`delphi-fetch`), then normalises the page, writes its text under its hash (LIB-6) and writes
//! or updates the source record. Its one network act is that address and its same-origin redirects. Before each request, in this order:
//! the sites the operator lists as never opened (CAP-8), then the fetcher's own rules (public https addresses only). A refusal or a
//! failed fetch is a failed capture (CAP-4). A page saved by a host's guarded raw-fetch tool may instead be handed over as a file.
//!
//! The hook form, `capture --hook post-tool --host <host>`, reads a host-native post-tool input: a file read is captured with a
//! `file://` address; a `WebFetch` is not, because the host returns a summary and a summary is never stored as source text (CAP-3). The
//! hook only adds context; it never blocks a tool, and on any error it says nothing. After a `WebFetch` it names `capture <url>` first,
//! so every redirect is checked by the guarded fetcher.

use crate::citable::{citable_data, citable_text, Exclusion};
use crate::page_facts::LICENCE;
use crate::source_record::Block;
use crate::library::{sha256_hex, Library};
use delphi_guard::secret::{credential_query_key, secret_listed};
use delphi_fetch::fact_fetch::{fetch_snapshot, Address, FetchPolicy, Snapshot};
use serde_json::Value;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Read as IoRead, Write as IoWrite};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// How long reading one handed-over file may take (CAP-4). A fetch has the policy's own limit, for the whole fetch.
pub const READ_LIMIT: Duration = Duration::from_secs(60);
/// The age after which a capture lock is a killed capture's leftover: well past the read limit and the fetch limit.
pub const STALE_LOCK: Duration = Duration::from_secs(300);
/// The largest file a capture reads; a bigger one is a failed capture, not a memory load.
pub const MAX_FILE_BYTES: u64 = 256 << 20;
/// What a record says among its reader's losses when the text was cut.
pub const CUT_NOTES: [&str; 2] = ["the text was cut at the capture limit", "the page was cut at the fetch limit"];
/// The fields `capture` writes. A later capture replaces these and keeps every other line (CAP-12).
const WRITTEN: [&str; 16] = ["own_file", "data", "title", "address", "captured", "project", "capture", "sha256", "reason", "http_status", "reader", "handed_over", "reader_loss", "citable", "captures", "last_attempt_failed"];
/// The file types read as text by this module. Every other file goes through the moved document readers (CAP-7, `delphi-docs`).
pub const TEXT_TYPES: [&str; 9] = ["md", "markdown", "txt", "text", "rst", "csv", "tsv", "html", "htm"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captured {
    pub id: String,
    pub record: String,
    pub sha256: Option<String>,
    /// Path to the captured text file relative to the library root (`.captures/<sha256>.txt`), when stored (CAP-1).
    pub text_path: Option<String>,
    /// `Ok` when citable, else why not (CAP-6, C24).
    pub citable: Result<(), String>,
    /// Non-network notice when an `arxiv.org` address pins a version by trailing `v<number>` (CAP-1).
    pub version_note: Option<String>,
    /// What the source states about itself, one line each for the output (CAP-11, CAP-12).
    pub stated: Vec<String>,
}

/// The normalised address (LIB-8): scheme and host lowercase, no fragment, no trailing slash.
pub fn normalise_address(a: &str) -> String {
    let a = a.trim();
    let a = a.split('#').next().unwrap_or(a);
    let (scheme, rest) = match a.split_once("://") {
        Some((s, r)) => (s.to_lowercase(), r),
        None => return a.trim_end_matches('/').to_string(),
    };
    let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, suffix) = rest.split_at(authority_end);
    let host_start = authority.rfind('@').map_or(0, |at| at + 1);
    let host_end = if authority[host_start..].starts_with('[') {
        authority[host_start..].find(']').map_or(authority.len(), |end| host_start + end + 1)
    } else {
        authority[host_start..].rfind(':').filter(|colon| authority[host_start + *colon + 1..].chars().all(|c| c.is_ascii_digit())).map_or(authority.len(), |colon| host_start + colon)
    };
    let authority = format!("{}{}{}", &authority[..host_start], authority[host_start..host_end].to_lowercase(), &authority[host_end..]);
    let suffix = if let Some(path) = suffix.strip_prefix('/') {
        let (path, query) = path.split_once('?').map_or((path, None), |(path, query)| (path, Some(query)));
        let path = path.trim_end_matches('/');
        match (path.is_empty(), query) {
            (true, None) => String::new(),
            (true, Some(query)) => format!("?{query}"),
            (false, None) => format!("/{path}"),
            (false, Some(query)) => format!("/{path}?{query}"),
        }
    } else {
        suffix.to_string()
    };
    format!("{scheme}://{authority}{suffix}")
}

/// A source id derived from the normalised address (LIB-8): a readable slug and eight hex characters of its hash.
pub fn source_id(address: &str) -> String {
    let n = normalise_address(address);
    let tail = if let Some(path) = n.strip_prefix("file://") { Path::new(path).file_name().and_then(|name| name.to_str()).unwrap_or("file") } else { n.split("://").nth(1).unwrap_or(&n) };
    let mut slug: String = tail.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-');
    let slug = if slug.chars().count() <= 40 {
        slug
    } else {
        let byte = slug.char_indices().nth(40).map_or(slug.len(), |(i, _)| i);
        slug[..byte].rfind('-').filter(|cut| *cut > 0).map_or(&slug[..byte], |cut| &slug[..cut])
    };
    format!("{}-{}", if slug.is_empty() { "source" } else { slug }, &sha256_hex(n.as_bytes())[..8])
}

/// UTC time as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn now_utc() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn decode_entities(s: &str) -> String {
    crate::html::decode_entities(s)
}

/// HTML to plain text: scripts, styles, hidden elements and MathML annotations removed,
/// table rows joined on one line, images kept as placeholders, block ends made line breaks.
pub fn html_text(html: &str) -> String {
    crate::html::html_text(html)
}

/// Why a handed-over page is not citable beyond the moved rule (C24): an HTTP refusal, a redirect stub, or a page that says in its
/// JSON-LD that it is not free.
fn handover_exclusion(raw: &str, text: &str, status: Option<u16>) -> Option<String> {
    if let Some(s) = status.filter(|s| !(200..300).contains(s)) {
        return Some(format!("HTTP status {}", s));
    }
    let l = raw.to_lowercase();
    let compact: String = l.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.contains("\"isaccessibleforfree\":false") || compact.contains("\"isaccessibleforfree\":\"false\"") {
        return Some("the page says in its JSON-LD that it is not free (paywalled)".into());
    }
    let words = text.split_whitespace().count();
    if words < 60 && (l.contains("http-equiv=\"refresh\"") || l.contains("redirecting") || l.contains("you are being redirected") || l.contains("this page has moved")) {
        return Some("a redirect stub, not the page".into());
    }
    None
}

fn shortened(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let byte = text.char_indices().nth(limit).map_or(text.len(), |(i, _)| i);
    let cut = text[..byte].rfind(char::is_whitespace).filter(|cut| *cut > 0).unwrap_or(byte);
    format!("{}…", text[..cut].trim_end())
}

/// The page's own `<title>`.
fn html_title(raw: &str) -> Option<String> {
    let l = raw.to_ascii_lowercase();
    let start = l.find("<title").and_then(|s| l[s..].find('>').map(|gt| s + gt + 1))?;
    let len = l[start..].find("</title>")?;
    let t = decode_entities(raw[start..start + len].trim()).split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then(|| shortened(&t, 300))
}

/// The title of a fetched page or a Markdown file.
fn title_of(raw: &str, text: &str, html: bool) -> String {
    let own = if html { html_title(raw) } else { None };
    own.or_else(|| text.lines().find_map(|l| l.trim_start().strip_prefix("# ").map(|t| shortened(t.trim(), 300)))).or_else(|| text.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| shortened(l, 80))).unwrap_or_else(|| "untitled".into())
}

pub(crate) fn yaml(s: &str) -> String {
    // A control character would end the line and start another key (LIB-1): it becomes a space.
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// What a reader made of a file: the raw text the handover rules look at, the normalised text that is stored, the reader's name, what the
/// read lost, and a reason the text cannot be cited whatever its content.
struct Read {
    raw: String,
    text: String,
    reader: String,
    notes: Vec<String>,
    not_citable: Option<String>,
    /// Set for a file that is not Markdown, or is from outside the project: an HTML page's own `<title>`, else the file name. Its text never becomes a title, because a
    /// record is tracked and the text is not (LIB-6).
    title: Option<String>,
}

/// The bounds of a document read for capture: the readers' own, except that the whole text is kept (it is stored, not shown).
fn capture_limits() -> delphi_docs::Limits {
    delphi_docs::Limits { max_output: 16 << 20, ..delphi_docs::Limits::default() }
}

/// A document through the moved readers (CAP-7): PDF, office files, e-books, mail, archives and the rest of `delphi-docs`. A reader
/// error, or a format with no reader, is a failed capture with the reason (CAP-4). An archive's member list and a picture's
/// description are kept but are not citable text: they are not the document's words.
fn read_document(bytes: &[u8], name: &str) -> Result<Read, String> {
    use delphi_docs::{Format, Unit};
    let e = delphi_docs::extract(bytes, name, &delphi_docs::Request::default(), &capture_limits()).map_err(|e| format!("the document reader refused the file: {}", e))?;
    if !e.supported {
        return Err(format!("no reader for this file: {}", e.text.trim()));
    }
    let reader = e.format.name().to_lowercase();
    let mut notes = e.loss.clone();
    if e.truncated {
        notes.push(CUT_NOTES[0].into());
    }
    let not_citable = if e.unit == Unit::Member {
        Some(format!("a {} lists its members, not their text; extract a member and capture that file", reader))
    } else if matches!(e.format, Format::Png | Format::Jpeg | Format::Gif | Format::Webp) {
        Some("a picture: the reader describes it but reads no text from it".into())
    } else {
        None
    };
    let text = e.text.replace("\r\n", "\n");
    let text = if text.ends_with('\n') { text } else { text + "\n" };
    Ok(Read { raw: text.clone(), text, reader, notes, not_citable, title: None })
}

/// Text or HTML bytes as a capture reads them: one normaliser for a handed-over file and a fetched page.
fn read_text(bytes: Vec<u8>, html: bool, what: &str) -> Result<Read, String> {
    let raw = String::from_utf8(bytes).map_err(|_| format!("the {} is not UTF-8 text", what))?;
    let text = if html { html_text(&raw) } else { raw.replace("\r\n", "\n") };
    Ok(Read { raw, text, reader: if html { "html" } else { "text" }.into(), notes: vec![], not_citable: None, title: None })
}

/// Read one regular file in cancellable chunks under the CAP-4 deadline. Non-regular files can block indefinitely and are refused.
fn read_file(path: &Path, limit: Duration) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path).map_err(|e| format!("cannot inspect the file: {e}"))?;
    if !metadata.file_type().is_file() {
        return Err("the input is not a regular file".into());
    }
    let mut file = std::fs::File::open(path).map_err(|e| format!("cannot read the file: {e}"))?;
    let metadata = file.metadata().map_err(|e| format!("cannot inspect the file: {e}"))?;
    if !metadata.file_type().is_file() {
        return Err("the input is not a regular file".into());
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(format!("the file is larger than the capture limit of {} MiB", MAX_FILE_BYTES >> 20));
    }
    let start = Instant::now();
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 64 * 1024];
    loop {
        if start.elapsed() >= limit {
            return Err(format!("the read passed its time limit of {} s", limit.as_secs()));
        }
        let read = file.read(&mut chunk).map_err(|e| format!("cannot read the file: {e}"))?;
        if read == 0 {
            return Ok(bytes);
        }
        if (bytes.len() + read) as u64 > MAX_FILE_BYTES {
            return Err(format!("the file is larger than the capture limit of {} MiB", MAX_FILE_BYTES >> 20));
        }
        bytes.extend_from_slice(&chunk[..read]);
    }
}

static NEXT_CAPTURE_TEMP: AtomicU64 = AtomicU64::new(0);

/// Install complete capture bytes atomically, so captures of different sources with the same hash cannot truncate each other.
fn write_capture(path: &Path, text: &[u8]) -> Result<(), String> {
    if path.is_file() {
        return Ok(());
    }
    let parent = path.parent().ok_or_else(|| "the capture path has no parent".to_string())?;
    let name = path.file_name().and_then(|name| name.to_str()).ok_or_else(|| "the capture path has no file name".to_string())?;
    let tmp = loop {
        let serial = NEXT_CAPTURE_TEMP.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{name}.{}.{}.tmp", std::process::id(), serial));
        match OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(text).and_then(|()| file.sync_all()) {
                    let _ = std::fs::remove_file(&candidate);
                    return Err(error.to_string());
                }
                break candidate;
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.to_string()),
        }
    };
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists && path.is_file() => std::fs::remove_file(&tmp).map_err(|cleanup| format!("cannot remove capture temporary file after a concurrent write: {cleanup}")),
        Err(error) => {
            let _ = std::fs::remove_file(&tmp);
            Err(format!("cannot install the capture file: {error}"))
        }
    }
}

pub(crate) struct SourceLock {
    path: Option<PathBuf>,
}

impl SourceLock {
    pub(crate) fn acquire(lib: &Library, id: &str) -> Result<Self, String> {
        let dir = lib.root.join(".local/.capture-locks");
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create capture lock folder: {e}"))?;
        let path = dir.join(format!("{id}.lock"));
        let start = Instant::now();
        let step = crate::wait::start("waiting for another capture of this source", Some(READ_LIMIT)).kept("Nothing was captured. Wait five minutes, then run the same command again.");
        loop {
            if crate::wait::stopped() {
                return Err("stopped".into());
            }
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok(Self { path: Some(path) }),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    // A killed capture leaves its lock; one older than any capture can run is reclaimed.
                    let stale = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > STALE_LOCK);
                    if stale {
                        let _ = std::fs::remove_file(&path);
                    } else if start.elapsed() < READ_LIMIT {
                        std::thread::sleep(Duration::from_millis(10));
                    } else {
                        step.gave_up();
                        return Err("another capture of this source did not finish".into());
                    }
                }
                Err(e) => return Err(format!("cannot lock the source record: {e}")),
            }
        }
    }

    pub(crate) fn release(mut self) -> Result<(), String> {
        let Some(path) = self.path.take() else {
            return Ok(());
        };
        std::fs::remove_file(path).map_err(|e| format!("cannot release the source record lock: {e}"))
    }
}

impl Drop for SourceLock {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// What one capture read, before it is recorded.
struct Taken {
    address: String,
    /// The title of a failed capture whose source has no record yet.
    name: String,
    html: bool,
    http_status: Option<u16>,
    /// A file handed over with its address (CAP-1): its provenance is the caller's word, and the record says so.
    handed_over: bool,
    /// Whether the record, which is tracked, may hold words of the text: not those of a file from outside the project (CAP-2).
    own_words: bool,
    read: Result<Read, String>,
}

fn name_of(file: &Path) -> String {
    file.file_name().map_or("untitled".into(), |n| n.to_string_lossy().into_owned())
}

/// The ending of a file's name, in lower case.
pub(crate) fn ending(file: &Path) -> String {
    file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn read_any(file: &Path) -> Result<Read, String> {
    let ext = ending(file);
    let bytes = read_file(file, READ_LIMIT)?;
    if TEXT_TYPES.contains(&ext.as_str()) { read_text(bytes, ext == "html" || ext == "htm", "file") } else { read_document(&bytes, &name_of(file)) }
}

/// The text a capture of this file would keep now (LIB-27). Nothing is written.
pub(crate) fn text_of(file: &Path) -> Result<String, String> {
    text_and_cut(file).map(|(text, _)| text)
}

/// The same, and whether that text would be cut.
pub(crate) fn text_and_cut(file: &Path) -> Result<(String, bool), String> {
    read_any(file).map(|r| (r.text, r.notes.iter().any(|n| CUT_NOTES.contains(&n.as_str()))))
}

/// Capture one file into the library, as one from outside the project.
pub fn capture_file(lib: &Library, file: &Path, address: Option<&str>, http_status: Option<u16>) -> Result<Captured, String> {
    capture_file_of(lib, file, address, http_status, None)
}

/// Capture one file into the library. `project` is the project's folder, where there is one.
pub fn capture_file_of(lib: &Library, file: &Path, address: Option<&str>, http_status: Option<u16>, project: Option<&Path>) -> Result<Captured, String> {
    let abs = file.canonicalize().map_err(|e| format!("cannot read {}: {}", file.display(), e))?;
    let _reading = crate::wait::start("reading the file", None).kept("Nothing was captured; run the same command again.");
    if address.is_some_and(|a| a.chars().any(char::is_control)) {
        return Err("the address holds a control character".into());
    }
    let address = address.map(|address| if is_web_address(address) { recorded_address(address) } else { address.to_string() }).unwrap_or_else(|| format!("file://{}", abs.display()));
    let (name, ext) = (name_of(&abs), ending(&abs));
    let html = ext == "html" || ext == "htm";
    let mut read = read_any(&abs);
    let own_words = is_web_address(&address) || project.and_then(|p| p.canonicalize().ok()).is_some_and(|p| abs.starts_with(p));
    // CAP-2: only a Markdown file whose words the record may hold is titled by its text.
    if let (Ok(read), false) = (&mut read, own_words && (ext == "md" || ext == "markdown")) {
        read.title = html.then(|| html_title(&read.raw)).flatten().or_else(|| Some(name.clone()));
    }
    record(lib, Taken { address, name, html, http_status, handed_over: true, own_words, read })
}

fn redact_credential_query(rest: &str) -> String {
    let before_fragment = rest.split_once('#').map_or(rest, |(address, _)| address);
    let Some((base, query)) = before_fragment.split_once('?') else {
        return before_fragment.to_string();
    };
    let query = query
        .split('&')
        .map(|part| {
            let (key, value) = part.split_once('=').map_or((part, None), |(key, value)| (key, Some(value)));
            if credential_query_key(key) {
                format!("{key}=REDACTED")
            } else {
                value.map_or_else(|| key.to_string(), |value| format!("{key}={value}"))
            }
        })
        .collect::<Vec<_>>()
        .join("&");
    format!("{base}?{query}")
}

/// The address a record names: credentials in user info or query values must not reach the library or its source id.
pub(crate) fn recorded_address(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].rfind('@').map_or(0, |at| at + 1);
    format!("{}://{}", scheme, redact_credential_query(&rest[host..]))
}

/// Whether `s` is a web address, for [`capture_url`], rather than a file.
pub fn is_web_address(s: &str) -> bool {
    s.split_once("://").is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
}

/// Capture the page at `url` through the guarded fetcher. `policy` is the caller's; the binary
/// always passes the default one, and only a test's policy admits its loopback fixture. The sites the operator lists as never opened
/// ([`crate::relied_on`]) are set here, so no caller can leave them out. `Err` is a word that is no web
/// address: nothing is recorded for it.
pub fn capture_url(lib: &Library, url: &str, policy: FetchPolicy) -> Result<Captured, String> {
    let url = url.trim();
    if !is_web_address(url) || url.contains(|c: char| c.is_control() || c.is_whitespace() || c == '\\') || Address::parse(url).is_err() {
        return Err("not a web address".into());
    }
    let policy = policy.with_gate(crate::relied_on::List::read(Some(&lib.root)).gate());
    let address = recorded_address(url);
    let step = crate::wait::start(format!("fetching the page from {}", address.split('/').nth(2).unwrap_or("the web")), Some(policy.timeout)).kept("Nothing was captured; run the same command again.");
    let fetched = fetch(&policy, url);
    if fetched.as_ref().is_err_and(|why| why == PASSED_LIMIT) {
        step.gave_up();
    }
    let (html, http_status, read) = match fetched {
        Err(reason) => (false, None, Err(reason)),
        Ok(page) => {
            let html = matches!(page.content_type.as_str(), "text/html" | "application/xhtml+xml");
            (html, Some(page.status), read_page(&page, html))
        }
    };
    record(lib, Taken { name: address.clone(), address, html, http_status, handed_over: false, own_words: true, read })
}

const PASSED_LIMIT: &str = "the fetch passed its time limit";

/// One fetch, no retry (CAP-4). The policy's time limit covers all of it: name resolution, redirects and body.
fn fetch(policy: &FetchPolicy, url: &str) -> Result<Snapshot, String> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| format!("cannot start the fetcher: {}", e))?;
    let got = runtime.block_on(async { tokio::time::timeout(policy.timeout, fetch_snapshot(policy, url)).await });
    // A name lookup that hangs is not waited for.
    runtime.shutdown_background();
    match got {
        Ok(page) => page.map_err(|e| e.to_string()),
        Err(_) => Err(PASSED_LIMIT.into()),
    }
}

fn read_page(page: &Snapshot, html: bool) -> Result<Read, String> {
    let mut bytes = page.body_for_daemon().to_vec();
    if page.truncated {
        // The cut can fall inside a character; only that broken tail is dropped.
        if let Err(e) = std::str::from_utf8(&bytes) {
            if e.error_len().is_none() {
                bytes.truncate(e.valid_up_to());
            }
        }
    }
    let mut read = read_text(bytes, html, "page")?;
    if page.truncated {
        read.notes.push(CUT_NOTES[1].into());
    }
    Ok(read)
}

/// Whether a text may be cited: a page by its running text, and rows of data without (CAP-6).
pub(crate) fn citable(text: &str, http_status: Option<u16>, data: bool) -> Result<(), Exclusion> {
    if data { citable_data(text, http_status) } else { citable_text(text, http_status) }
}

/// Whether a text is a page of the web, whatever its file is called.
pub(crate) fn is_page(raw: &str) -> bool {
    let head: String = raw.trim_start_matches('\u{feff}').trim_start().chars().take(9).collect::<String>().to_lowercase();
    head.starts_with("<html") || head.starts_with("<!doctype")
}

/// Why this attempt gives no citable text, if it does not (CAP-4, CAP-6).
fn unusable(read: &Result<Read, String>, http_status: Option<u16>, data: bool) -> Option<String> {
    match read {
        Err(why) => Some(why.clone()),
        Ok(r) => r
            .not_citable
            .clone()
            .or_else(|| handover_exclusion(&r.raw, &r.text, http_status))
            .or_else(|| citable(&r.text, http_status, data).err().map(|e| e.to_string())),
    }
}

/// Rewrite the record byte for byte, with only its `last_attempt_failed` line added or replaced.
fn keep_with_note(lib: &Library, rel: &str, note: &str) -> Result<(), String> {
    let target = lib.root.join(rel);
    let text = std::fs::read_to_string(&target).map_err(|e| format!("cannot read the source record: {e}"))?;
    let rest = text.strip_prefix("---\n").ok_or("the source record has no front matter")?;
    let rest = match rest.strip_prefix("last_attempt_failed: ") {
        Some(tail) => tail.split_once('\n').map_or("", |(_, r)| r),
        None => rest,
    };
    let tmp = target.with_extension("md.tmp");
    std::fs::write(&tmp, format!("---\nlast_attempt_failed: {}\n{}", yaml(note), rest)).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &target).map_err(|e| format!("cannot replace the source record: {e}"))
}

/// What a source's record holds from the registries (CHK-11): their last answers, the oldest day of those, the moment they were last
/// asked, and each licence stated (CAP-11) with where it was found and the day.
#[derive(Default)]
pub(crate) struct Looked {
    pub registry: Vec<String>,
    pub looked_up: Option<String>,
    pub last_asked: Option<String>,
    pub licences: Vec<[String; 3]>,
}

impl Looked {
    fn of(front: &crate::frontmatter::Front) -> Looked {
        let text = |key: &str| front.text(key).map(String::from);
        Looked { registry: front.list("registry"), looked_up: text("looked_up"), last_asked: text("last_asked"), licences: crate::page_facts::licences_of(front) }
    }

    fn fields(&self) -> Vec<Block> {
        let mut out = Vec::new();
        let mut list = |key: &str, all: Vec<&String>| {
            if !all.is_empty() {
                out.push(Block { key: key.into(), lines: std::iter::once(format!("{key}:")).chain(all.into_iter().map(|a| format!("  - {}", yaml(a)))).collect() });
            }
        };
        if self.looked_up.is_some() {
            list("registry", self.registry.iter().collect());
        }
        for (i, key) in LICENCE.iter().enumerate() {
            list(key, self.licences.iter().map(|l| &l[i]).collect());
        }
        let days = [("looked_up", &self.looked_up), ("last_asked", &self.last_asked)];
        out.extend(days.into_iter().filter_map(|(key, day)| Some(Block::new(key, &[day.clone()?]))));
        out
    }
}

/// Change what the record at `rel` holds from the registries. Nothing else in it changes.
pub(crate) fn write_registry(lib: &Library, rel: &str, change: impl FnOnce(&mut Looked)) -> Result<(), String> {
    let _hold = crate::wait::hold();
    let lock = SourceLock::acquire(lib, Path::new(rel).file_stem().and_then(|s| s.to_str()).unwrap_or_default())?;
    crate::source_record::change(lib, rel, |front, fields| {
        let mut looked = Looked::of(front);
        change(&mut looked);
        fields.retain(|b| !["registry", "looked_up", "last_asked"].contains(&b.key.as_str()) && !LICENCE.contains(&b.key.as_str()));
        fields.extend(looked.fields());
        Ok(())
    })?;
    lock.release()
}

/// Write the text under its hash and the source record.
fn record(lib: &Library, taken: Taken) -> Result<Captured, String> {
    let Taken { address, name, html, http_status, handed_over, own_words, read } = taken;
    let id = source_id(&address);
    let named_data = crate::ground::is_data(Path::new(&name)) || crate::ground::is_data_address(&address);
    let data = named_data && !html && !read.as_ref().is_ok_and(|r| r.reader == "html" || is_page(&r.raw));
    // A file of the project saved from its own path, that is no code and no web page, is judged as data is (CAP-6).
    let own_plain = address.starts_with("file://") && own_words && read.as_ref().is_ok_and(|r| crate::ground::is_plain_file(Path::new(&name), html || r.reader == "html", &r.raw));
    let loose = data || own_plain;
    // A stop leaves no lock behind and no half-made record.
    let _hold = crate::wait::hold();
    let lock = SourceLock::acquire(lib, &id)?;
    crate::library_ignore::ensure(&lib.root).map_err(|e| format!("cannot update the library's .gitignore: {e}"))?;
    let rel = format!("projects/{}/sources/{}.md", lib.current, id);
    let now = now_utc();
    let previous = lib.read(&rel);
    let old = previous.as_ref();
    if let Some(good) = old.filter(|r| r.front.text("capture") != Some("failed") && (r.front.text("citable") == Some("yes") || lib.citable(r).is_ok())) {
        if let Some(why) = unusable(&read, http_status, loose) {
            // CAP-4: a good record is never replaced by a failed attempt; the attempt is noted beside it.
            keep_with_note(lib, &good.rel, &format!("{now} {why}"))?;
            lock.release()?;
            let version_note = crate::quote_context::arxiv_version_note(&address);
            return Ok(Captured { id, record: rel, sha256: None, text_path: None, citable: Err(format!("{why}; the earlier capture is kept unchanged")), version_note, stated: vec![] });
        }
    }
    let mut captures = old.map(|record| record.front.list("captures")).unwrap_or_default();
    let mut lines: Vec<String> = vec![format!("address: {}", yaml(&address)), format!("captured: {}", now), format!("project: {}", yaml(&lib.current))];
    let version_note = crate::quote_context::arxiv_version_note(&address);
    let mut facts = None;
    let documents = read.as_ref().is_ok_and(|r| crate::reading::by_document_reader(&r.reader));
    let mut out = match read {
        Err(reason) => {
            // CAP-4: a failed capture writes the record with the reason; nothing tries again.
            lines.insert(0, format!("title: {}", yaml(&old.map_or(name.clone(), |r| r.title()))));
            lines.push("capture: failed".into());
            // The last good text stays named, so a transient failure does not make the earlier capture unfindable.
            if let Some(good) = old.and_then(|r| r.front.text("sha256")) {
                lines.push(format!("sha256: {}", good));
            }
            lines.push(format!("reason: {}", yaml(&reason)));
            Captured { id, record: rel.clone(), sha256: None, text_path: None, citable: Err(reason), version_note, stated: vec![] }
        }
        Ok(Read { raw, text, reader, notes, not_citable, title }) => {
            let error_page = http_status.is_some_and(|s| s >= 400);
            facts = Some(crate::page_facts::read(&crate::page_facts::Input {
                address: &address,
                name: &name,
                html: (html && !error_page).then_some(raw.as_str()),
                text: if error_page { "" } else { &text },
                reader: &reader,
                own_words,
                cut: notes.iter().any(|n| CUT_NOTES.contains(&n.as_str())),
            }));
            let sha = sha256_hex(text.as_bytes());
            let dir = lib.root.join(".captures");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let text_rel = format!(".captures/{}.txt", sha);
            let path = lib.root.join(&text_rel);
            // CAP-5: a capture file is immutable; the same text is the same file.
            write_capture(&path, text.as_bytes())?;
            let citable = match not_citable.or_else(|| handover_exclusion(&raw, &text, http_status)) {
                Some(why) => Err(why),
                None => citable(&text, http_status, loose).map_err(|e| e.to_string()),
            };
            lines.insert(0, format!("title: {}", yaml(&title.unwrap_or_else(|| title_of(&raw, &text, html)))));
            lines.push(format!("sha256: {}", sha));
            if let Some(s) = http_status {
                lines.push(format!("http_status: {}", s));
            }
            lines.push(format!("reader: {}", reader));
            if handed_over {
                lines.push("handed_over: yes".into());
            }
            if named_data {
                lines.push(format!("data: {}", if data { "yes" } else { "no" }));
            }
            // Decided here, where the project's folder is known: whether CAP-6 judges this file as data is judged.
            if address.starts_with("file://") {
                lines.push(format!("own_file: {}", if own_plain { "yes" } else { "no" }));
            }
            if !notes.is_empty() {
                lines.push("reader_loss:".into());
                for n in &notes {
                    lines.push(format!("  - {}", yaml(n)));
                }
            }
            let entry = format!("{} {}", sha, now);
            if !captures.iter().any(|c| c.starts_with(&sha)) {
                captures.push(entry);
            }
            match &citable {
                Ok(()) => lines.push("citable: yes".into()),
                Err(why) => {
                    lines.push("citable: no".into());
                    lines.push(format!("reason: {}", yaml(why)));
                }
            }
            Captured { id, record: rel.clone(), sha256: Some(sha), text_path: Some(text_rel), citable, version_note, stated: vec![] }
        }
    };
    if !captures.is_empty() {
        lines.push("captures:".into());
        for c in &captures {
            lines.push(format!("  - {}", yaml(c)));
        }
    }
    // A record that is there and cannot be read (it is no text, say) is somebody's too: only a missing one is a new record.
    let before = match std::fs::read_to_string(lib.root.join(&rel)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("cannot read the source record {rel}: {e}; it was left as it is")),
    };
    // What stands in a record that cannot be taken apart is somebody's, and is not written over.
    let (kept, body) = match crate::source_record::blocks(&before) {
        None if !before.trim().is_empty() => return Err(format!("the source record {rel} does not begin with fields between two lines `---`; it was left as it is. Put them back, or move the file away")),
        taken => taken.unwrap_or_default(),
    };
    let mut kept: Vec<_> = kept.into_iter().filter(|b| !WRITTEN.contains(&b.key.as_str())).collect();
    // LIB-25: nobody has read a new record's text, or one that has just taken another's place. An older record's own text stays "not known".
    let new_text = old.is_none_or(|r| out.sha256.is_some() && r.front.text("sha256") != out.sha256.as_deref());
    if new_text {
        kept.retain(|b| b.key != "read");
    }
    if new_text && !kept.iter().any(|b| b.key == "read" || b.key.starts_with("read_")) {
        lines.push(format!("read: {}", crate::reading::NONE));
    } else if documents && !kept.iter().any(|b| b.key == "read" || b.key.starts_with("read_")) {
        // This version says when it leaves something out, so the text is no longer one that may be cut without a word.
        lines.push(format!("read: {}", crate::reading::NOT_KNOWN));
    }
    if let Some(facts) = &facts {
        out.stated = crate::page_facts::put(facts, &mut kept, &old.map(|r| crate::page_facts::licences_of(&r.front)).unwrap_or_default());
    }
    lines.extend(kept.into_iter().flat_map(|b| b.lines));
    crate::source_record::write(lib, &rel, &format!("---\n{}\n---\n{body}", lines.join("\n")))?;
    lock.release()?;
    Ok(out)
}

/// One shell word, quoted without changing the address.
pub fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

/// What the hook takes for a source: a file kept in the open. A hidden folder (its name starts with a dot) holds a program's own state,
/// such as a host's tool schemas, skills, settings and caches, which nobody put there to be cited. Only the part of the path the
/// project does not share counts, so a project that itself lives in a hidden folder keeps its neighbours. A page Claude Code
/// fetched and saved (`tool-results/webfetch-*`) is a source wherever the host keeps it. `capture <file>` still takes any.
fn kept_in_the_open(file: &Path, project: &Path) -> bool {
    let folder = file.parent().unwrap_or(file);
    let fetched = file.file_name().is_some_and(|n| n.to_string_lossy().starts_with("webfetch-"));
    if fetched && folder.file_name().is_some_and(|n| n == "tool-results") {
        return true;
    }
    let shared = folder.components().zip(project.components()).take_while(|(a, b)| a == b).count();
    !folder.components().skip(shared).any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
}

/// The hook form: the additional context to give the model, if any. Never blocks, never errors.
pub fn hook(input: &Value, lib: Option<&Library>, place: Option<&crate::project::Place>) -> Option<String> {
    let tool = input["tool_name"].as_str()?;
    let context = match tool {
        "Read" | "view" | "read_file" | "Write" | "Edit" => {
            let lib = lib.filter(|l| l.root.is_dir())?;
            let cwd = PathBuf::from(input["cwd"].as_str()?).canonicalize().ok()?;
            let file = PathBuf::from(input["tool_input"]["file_path"].as_str().or(input["tool_input"]["path"].as_str())?);
            let file = if file.is_absolute() { file } else { cwd.join(file) };
            let abs = file.canonicalize().ok()?;
            if tool == "Write" || tool == "Edit" {
                crate::made::written(lib, place?, &abs, input);
                return None;
            }
            // CAP-2: files under the project folder (holding `.delphi-project`, else git root, else `cwd`) and the library are not captured.
            let place_folder = place.and_then(crate::project::Place::folder);
            let project_folder = match place_folder {
                Some(pf) if cwd.starts_with(pf) => pf.to_path_buf(),
                _ => crate::project::git_root(&cwd).unwrap_or_else(|| cwd.clone()),
            };
            // A captured text read through the host counts for its source (LIB-25); it is no new source.
            if lib.root.canonicalize().is_ok_and(|r| abs.parent() == Some(&r.join(".captures"))) {
                crate::reading::note_capture_read(lib, &abs, input);
                return None;
            }
            if lib.root.canonicalize().is_ok_and(|r| abs.starts_with(r)) {
                return None;
            }
            if abs.starts_with(&project_folder) || place_folder.is_some_and(|pf| abs.starts_with(pf)) {
                // LIB-27: no source yet, and what was read of it is kept for the day it is cited.
                if crate::ground::is_document(&abs) && !secret_listed(&file.to_string_lossy()) && !secret_listed(&abs.to_string_lossy()) {
                    crate::reading::note_seen(lib, &abs, input);
                }
                return None;
            }
            if !kept_in_the_open(&abs, &project_folder) {
                return None;
            }
            // Nothing asked for this capture, and the record is tracked: a likely credential file, by either name, leaves no trace.
            if secret_listed(&file.to_string_lossy()) || secret_listed(&abs.to_string_lossy()) {
                return None;
            }
            if let Some(p) = place {
                if p.is_unsettled() {
                    return Some(format!("{}\n{}", p.status_line(), p.next()));
                }
                crate::project::settle(&lib.root, p).ok()?;
            }
            let c = capture_file_of(lib, &abs, None, None, Some(&project_folder)).ok()?;
            let mut msg = match c.citable {
                Ok(()) => format!("delphi captured {} as [s-{}] (citable text). Cite it with that marker.", abs.display(), c.id),
                Err(why) => format!("delphi captured {} as [s-{}], not citable: {}.", abs.display(), c.id, why),
            };
            if let Some(read) = crate::reading::note_returned(lib, &c.record, input) {
                msg.push_str(&format!(" How far read: {}.", read.words()));
            }
            if let Some(p) = place {
                if let Some(note) = crate::index_note::refresh_note(lib, p) {
                    msg.push('\n');
                    msg.push_str(&note);
                }
            }
            msg
        }
        "WebFetch" | "web_fetch" | "search_web" => {
            let args = &input["tool_input"];
            // Antigravity's one web tool sends a `query`, which may be an address or plain words.
            let Some(url) = args["url"].as_str().or(args["query"].as_str().filter(|q| is_web_address(q))) else {
                args["query"].as_str()?;
                return Some("delphi kept nothing from this web search: its result is a model's summary, and a summary is not a source (CAP-3). To cite a page it names, run `delphi capture '<address>'` first; it fetches through the guarded fetcher.".into());
            };
            let quoted = shell_quote(url);
            format!(
                "delphi did not capture {url}: WebFetch returns a model's summary of the page, and a summary is not a source (CAP-3). To cite the page, run `delphi capture {quoted}` first; it fetches through the guarded fetcher. If that fails and the host has a guarded raw-fetch tool, save the page and run `delphi capture <tmpfile> --address {quoted}`."
            )
        }
        _ => return None,
    };
    Some(context)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_8_one_address_is_one_source_id() {
        assert_eq!(source_id("HTTPS://Example.org/a/b/#x"), source_id("https://example.org/a/b"));
        assert_ne!(source_id("https://example.org/a"), source_id("https://example.org/b"));
        assert!(source_id("https://example.org/tides").starts_with("example-org-tides-"));
        assert!(source_id("file:///private/tmp/scratch/repo/page.html").starts_with("page-html-"));
        assert!(source_id("https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html").starts_with("docs-rs-tokio-latest-tokio-task-"));
        assert!(!source_id("https://example.org/abcdefghijklmnopqrstuvwxyz0123456789").split('-').next_back().unwrap_or("").is_empty());
    }

    #[test]
    fn lib_8_query_values_keep_their_case() {
        assert_eq!(normalise_address("HTTPS://Example.ORG?x=ABC"), "https://example.org?x=ABC");
        assert_ne!(source_id("https://example.org?x=ABC"), source_id("https://example.org?x=abc"));
    }

    #[test]
    fn cap_1_time_is_utc() {
        let t = now_utc();
        assert_eq!(t.len(), 20);
        assert!(t.starts_with("20") && t.ends_with('Z'));
    }

    #[test]
    fn c24_html_handover_text_and_exclusions() {
        let page = "<html><head><title>Tides</title><script>var x=1;</script></head><body><p>The tide turns later in the estuary than on the coast.</p></body></html>";
        let t = html_text(page);
        assert!(t.contains("The tide turns later") && !t.contains("var x"), "{t}");
        assert_eq!(title_of(page, &t, true), "Tides");
        assert!(handover_exclusion("{\"isAccessibleForFree\": false}", "x", None).is_some());
        assert!(handover_exclusion("<meta http-equiv=\"refresh\" content=\"0;url=/b\">", "Redirecting", None).is_some());
        assert_eq!(handover_exclusion("ok", "ok", Some(403)), Some("HTTP status 403".into()));
        assert_eq!(title_of("", "spawn_blocking moves work off the async executor and onto a blocking worker pool safely", false), "spawn_blocking moves work off the async executor and onto a blocking worker…");
    }

    #[test]
    fn cap_4_a_hostile_page_does_not_stop_the_reader() {
        // `İ` is longer in lower case, so offsets into a lowercased copy would fall inside a character or past the end.
        let page = format!("<title>{}</title><p>é{}</p><script>x</script>", "İ".repeat(9), "İé".repeat(9));
        assert_eq!(title_of(&page, "", true), "İ".repeat(9));
        assert!(html_text(&page).contains("éİé"));
        for page in ["</title><title>", "<title", "<title>x", "<", "<script", "<!--", "é<é"] {
            let _ = (html_text(page), title_of(page, "", true));
        }
        assert_eq!(title_of("</title><title>Real</title>", "", true), "Real");
    }

    #[test]
    fn cap_3_template_content_is_not_captured() {
        let text = html_text("<main>Visible fact.</main><template>Fabricated hidden claim.</template>");
        assert!(text.contains("Visible fact") && !text.contains("Fabricated hidden claim"), "{text}");
    }

    #[test]
    fn cap_4_a_killed_captures_lock_is_reclaimed_and_a_huge_file_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let lib = Library::new(temp.path().to_path_buf());
        let lock = temp.path().join(".local/.capture-locks/s-1.lock");
        std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
        std::fs::write(&lock, "").unwrap();
        std::fs::File::options().write(true).open(&lock).unwrap().set_modified(std::time::SystemTime::now() - STALE_LOCK - Duration::from_secs(5)).unwrap();
        let held = SourceLock::acquire(&lib, "s-1").expect("a stale lock is reclaimed");
        held.release().unwrap();
        let big = temp.path().join("big.txt");
        std::fs::File::create(&big).unwrap().set_len(MAX_FILE_BYTES + 1).unwrap();
        assert!(read_file(&big, Duration::from_secs(5)).unwrap_err().contains("capture limit"));
    }

    #[test]
    fn lib_1_a_control_character_never_reaches_a_record_line() {
        assert_eq!(yaml("a\nhttp_status: 200"), "\"a http_status: 200\"");
        assert!(!yaml("x\r\ny\u{2028}z").contains(['\n', '\r']));
    }

    #[test]
    fn cap_4_a_failed_recapture_leaves_a_good_record_as_it_was() {
        let article = |year: u32| {
            (1..9).map(|n| format!("In week {n} of {year} the tide in the estuary turned {} minutes later than on the open coast, as engineers at the harbour wall recorded.\n", 55 + n)).collect::<String>()
        };
        let temp = tempfile::tempdir().unwrap();
        let lib = Library::new(temp.path().to_path_buf());
        let file = temp.path().join("page.txt");
        std::fs::write(&file, article(2004)).unwrap();
        let first = capture_file(&lib, &file, Some("https://example.org/page"), None).unwrap();
        assert!(first.citable.is_ok());
        let read = || std::fs::read_to_string(temp.path().join(&first.record)).unwrap();
        let good = read();
        std::fs::write(&file, vec![0xff_u8, 0xfe, 0xfd]).unwrap();
        let second = capture_file(&lib, &file, Some("https://example.org/page"), None).unwrap();
        assert!(second.citable.is_err() && second.sha256.is_none());
        let once = read();
        let (note, rest) = once.strip_prefix("---\n").unwrap().split_once('\n').unwrap();
        assert!(note.starts_with("last_attempt_failed: "), "{once}");
        assert_eq!(format!("---\n{rest}"), good, "everything else is byte for byte the same");
        // A page that loads but is only a paywall does not replace it either, and the note is replaced, not stacked.
        std::fs::write(&file, "Subscribe to continue reading. Already a subscriber? Sign in to read.").unwrap();
        assert!(capture_file(&lib, &file, Some("https://example.org/page"), None).unwrap().citable.is_err());
        let twice = read();
        assert_eq!(twice.matches("last_attempt_failed").count(), 1, "{twice}");
        assert!(lib.citable(&lib.source_for(None, &first.id).unwrap()).is_ok(), "the source can still be cited");
        // A later good attempt replaces the record and drops the note.
        std::fs::write(&file, article(2006)).unwrap();
        assert!(capture_file(&lib, &file, Some("https://example.org/page"), None).unwrap().citable.is_ok());
        assert!(!read().contains("last_attempt_failed"));
    }

    #[test]
    fn cap_4_non_regular_inputs_are_refused_and_reads_are_cancellable() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("source.txt");
        std::fs::write(&file, "text").unwrap();
        assert!(read_file(&file, Duration::ZERO).unwrap_err().contains("time limit"));
        assert_eq!(read_file(&file, Duration::from_secs(1)).unwrap(), b"text");
        assert!(read_file(temp.path(), Duration::from_secs(1)).unwrap_err().contains("not a regular file"));
    }

    #[test]
    fn cap_5_identical_content_is_installed_atomically_from_unique_temporaries() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("capture.txt");
        let text = vec![b'x'; 2 * 1024 * 1024];
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));
        let writers: Vec<_> = (0..2)
            .map(|_| {
                let path = path.clone();
                let text = text.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    write_capture(&path, &text)
                })
            })
            .collect();
        barrier.wait();
        for writer in writers {
            writer.join().unwrap().unwrap();
        }
        assert_eq!(std::fs::read(&path).unwrap(), text);
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
    }

    #[test]
    fn cap_8_credentials_in_an_address_are_not_recorded_or_hashed() {
        assert_eq!(recorded_address("https://me:pw@example.org/a?x=@y"), "https://example.org/a?x=@y");
        assert_eq!(recorded_address("https://example.org/@me"), "https://example.org/@me");
        let redacted = recorded_address("https://example.org/a?X-Amz-Credential=AKIA%2Fdate&X-Amz-Signature=hunter2&page=2");
        assert_eq!(redacted, "https://example.org/a?X-Amz-Credential=REDACTED&X-Amz-Signature=REDACTED&page=2");
        assert!(!redacted.contains("AKIA") && !redacted.contains("hunter2"));
        assert_eq!(source_id(&redacted), source_id("https://example.org/a?X-Amz-Credential=REDACTED&X-Amz-Signature=REDACTED&page=2"));
        assert_eq!(shell_quote("https://example.org/'; rm x\n"), "'https://example.org/'\\''; rm x\n'");
    }
}
