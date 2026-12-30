//! `capture <url>` (CAP-1, CAP-3 to CAP-6, CAP-8, LIB-8). The fetching tests call the library function in-process with a policy
//! that admits their own loopback fixture; the binary always uses the default policy, so its tests cover refusals. No test leaves the
//! machine.

use delphi_fetch::fact_fetch::FetchPolicy;
use delphi_next::capture::{capture_file, capture_url, source_id, Captured};
use delphi_next::library::Library;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::sync::{Arc, Barrier, Mutex};
use std::time::Duration;

const PAGE: &str =
    "<html><head><title>Estuary tides</title></head><body><p>The tide in the estuary turns later than on the open coast.</p><p>Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.</p></body></html>";
const ARTICLE: &str = "# The estuary tide\n\nThe tide in the estuary turns later than on the open coast. Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.\n\nThe lag grows in spring, when the river runs high and the channel holds more water.\n";

/// A loopback web server: `answer` maps a path to a raw response; every request received is kept.
struct Site {
    addr: SocketAddr,
    seen: Arc<Mutex<Vec<String>>>,
}

fn site(answer: impl Fn(&str) -> Vec<u8> + Send + Sync + 'static) -> Site {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 8192];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
            log.lock().unwrap().push(req);
            let _ = stream.write_all(&answer(&path));
        }
    });
    Site { addr, seen }
}

fn respond(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let mut out = format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n{headers}\r\n", body.len()).into_bytes();
    out.extend_from_slice(body);
    out
}

fn html(body: &str) -> Vec<u8> {
    respond("200 OK", "Content-Type: text/html; charset=utf-8\r\n", body.as_bytes())
}

impl Site {
    fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }
    fn policy(&self) -> FetchPolicy {
        FetchPolicy::default().with_fixture_addrs([self.addr])
    }
    fn hits(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

fn library() -> (tempfile::TempDir, Library) {
    let t = tempfile::tempdir().unwrap();
    let lib = Library::new(t.path().join("library"));
    std::fs::create_dir_all(&lib.root).unwrap();
    (t, lib)
}

fn record(lib: &Library, c: &Captured) -> String {
    std::fs::read_to_string(lib.root.join(&c.record)).unwrap()
}

fn text(lib: &Library, sha: &str) -> String {
    std::fs::read_to_string(lib.root.join(format!(".captures/{sha}.txt"))).unwrap()
}

/// A record without the lines that name when, where, or how it was captured.
fn shape(rec: &str) -> Vec<String> {
    rec.lines().filter(|l| !["address:", "captured:", "handed_over:", "  - "].iter().any(|k| l.starts_with(k))).map(String::from).collect()
}

#[test]
fn cap_1_cap_3_lib_8_a_fetched_page_gives_the_record_a_handover_gives() {
    let s = site(|_| html(PAGE));
    let (t, lib) = library();
    let c = capture_url(&lib, &s.url("/tides"), s.policy()).unwrap();
    assert_eq!(c.citable, Ok(()));
    assert_eq!(c.id, source_id(&s.url("/tides/#top")), "LIB-8: one address is one source");
    let rec = record(&lib, &c);
    for want in [format!("address: \"{}\"", s.url("/tides")).as_str(), "title: \"Estuary tides\"", "http_status: 200", "reader: html", "citable: yes"] {
        assert!(rec.contains(want), "{want} missing from {rec}");
    }
    // The same bytes handed over give the same text, hash and record keys.
    let saved = t.path().join("saved.html");
    std::fs::write(&saved, PAGE).unwrap();
    let h = capture_file(&lib, &saved, Some("https://example.org/tides"), Some(200)).unwrap();
    assert_eq!(h.sha256, c.sha256);
    assert_eq!(shape(&record(&lib, &h)), shape(&rec));
    assert!(text(&lib, c.sha256.as_ref().unwrap()).contains("a lag of about 62 minutes in 2004"));
}

#[test]
fn cap_5_a_changed_page_is_a_new_file_and_the_record_lists_both() {
    let n = Mutex::new(0);
    let s = site(move |_| {
        let mut n = n.lock().unwrap();
        *n += 1;
        html(&if *n < 3 { PAGE.to_string() } else { PAGE.replace("62 minutes", "64 minutes") })
    });
    let (_t, lib) = library();
    let take = || capture_url(&lib, &s.url("/a"), s.policy()).unwrap();
    let first = take();
    let sha = first.sha256.clone().unwrap();
    let written = || std::fs::metadata(lib.root.join(format!(".captures/{sha}.txt"))).unwrap().modified().unwrap();
    let before = written();
    assert_eq!(take().sha256, first.sha256, "the same text is the same file");
    let third = take();
    let sha3 = third.sha256.clone().unwrap();
    assert_ne!(sha3, sha);
    assert!(text(&lib, &sha).contains("62 minutes") && text(&lib, &sha3).contains("64 minutes"));
    assert_eq!(written(), before, "never written again");
    let rec = record(&lib, &third);
    let listed: Vec<&str> = rec.lines().filter(|l| l.starts_with("  - ")).collect();
    assert_eq!(listed.len(), 2, "{rec}");
    assert!(listed[0].contains(&sha) && listed[1].contains(&sha3) && listed.iter().all(|l| l.trim_end_matches('"').ends_with('Z')), "each hash with its time: {rec}");
}

#[test]
fn cap_4_a_failed_fetch_writes_the_record_with_the_reason_and_tries_once() {
    let s = site(|path| match path {
        "/403" => respond("403 Forbidden", "Content-Type: text/html\r\n", b"no"),
        "/pdf" => respond("200 OK", "Content-Type: application/pdf\r\n", b"%PDF-1.4"),
        "/away" => respond("302 Found", "Location: http://127.0.0.1:1/x\r\n", b""),
        "/latin1" => respond("200 OK", "Content-Type: text/plain\r\n", b"caf\xe9"),
        _ => {
            std::thread::sleep(Duration::from_millis(1500));
            html(PAGE)
        }
    });
    let (_t, lib) = library();
    for (path, why) in [("/403", "http status 403"), ("/pdf", "content type is not text"), ("/away", "private, loopback"), ("/latin1", "not UTF-8"), ("/slow", "time")] {
        let before = s.hits();
        let mut policy = s.policy();
        if path == "/slow" {
            policy.timeout = Duration::from_millis(500);
        }
        let c = capture_url(&lib, &s.url(path), policy).unwrap();
        assert!(c.sha256.is_none() && c.citable.as_ref().unwrap_err().contains(why), "{path}: {c:?}");
        let rec = record(&lib, &c);
        assert!(rec.contains("capture: failed") && rec.contains(why) && !rec.contains("sha256:"), "{rec}");
        assert_eq!(s.hits() - before, 1, "{path}: no retry");
    }
    assert!(!lib.root.join(".captures").exists(), "no text is stored for a failed capture");
}

#[test]
fn cap_4_a_page_cut_at_the_size_limit_says_so_and_keeps_whole_characters() {
    // No declared length: a longer body is cut, not refused. The cut falls inside the `é`.
    let s = site(|_| [b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/plain\r\n\r\n".as_slice(), "The tide turns é".repeat(20).as_bytes()].concat());
    let (_t, lib) = library();
    let c = capture_url(&lib, &s.url("/long"), s.policy().with_max_bytes(16)).unwrap();
    assert!(record(&lib, &c).contains("the page was cut at the fetch limit"));
    assert_eq!(text(&lib, c.sha256.as_ref().unwrap()), "The tide turns ");
}

#[test]
fn cap_6_the_citable_rule_applies_to_a_fetched_page() {
    let s = site(|path| match path {
        "/captcha" => html("<p>Checking your browser before you continue. Verify you are human.</p>"),
        "/paid" => html(&format!("<script type=\"application/ld+json\">{{\"isAccessibleForFree\": false}}</script>{PAGE}")),
        _ => html(""),
    });
    let (_t, lib) = library();
    for (path, why) in [("/captcha", "CAPTCHA"), ("/paid", "not free"), ("/empty", "empty")] {
        let c = capture_url(&lib, &s.url(path), s.policy()).unwrap();
        assert!(c.sha256.is_some() && c.citable.as_ref().unwrap_err().contains(why), "{path}: {c:?}");
        assert!(record(&lib, &c).contains("citable: no"));
    }
}

#[test]
fn cap_8_one_record_per_address_and_only_the_address_is_sent() {
    let s = site(|_| html(PAGE));
    let (t, lib) = library();
    let c = capture_url(&lib, &s.url("/p"), s.policy()).unwrap();
    assert!(c.record.starts_with("projects/unfiled/sources/"));
    let again = capture_url(&lib, &s.url("/p"), s.policy()).unwrap();
    assert_eq!(again.record, c.record);
    let seen = s.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 2);
    for req in &seen {
        let low = req.to_lowercase();
        assert!(req.starts_with("GET /p HTTP/1.1\r\n") && req.ends_with("\r\n\r\n"), "one request for the address, with no body: {req}");
        assert!(["cookie", "authorization", "referer"].iter().all(|h| !low.contains(h)), "{req}");
    }
    let file = t.path().join("memo.md");
    std::fs::write(&file, "The harbour memo says the lag is about 62 minutes in spring.\n").unwrap();
    assert!(capture_file(&lib, &file, None, None).unwrap().record.starts_with("projects/unfiled/sources/"));
    let inside = lib.root.join("memo.md");
    std::fs::copy(&file, &inside).unwrap();
    assert!(capture_file(&lib, &inside, None, None).unwrap().record.starts_with("projects/unfiled/sources/"));
    assert_eq!(s.hits(), 2, "a handover sends nothing");
}

#[test]
fn cap_8_credential_queries_are_redacted_before_the_public_record_and_id() {
    let s = site(|_| html(PAGE));
    let (t, lib) = library();
    let url = s.url("/signed?X-Amz-Credential=AKIA123%2Fdate&X-Amz-Signature=hunter2&page=2");
    let c = capture_url(&lib, &url, s.policy()).unwrap();
    let rec = record(&lib, &c);
    assert!(rec.contains("X-Amz-Credential=REDACTED") && rec.contains("X-Amz-Signature=REDACTED") && rec.contains("page=2"), "{rec}");
    assert!(!rec.contains("AKIA123") && !rec.contains("hunter2"), "{rec}");
    let redacted = url.replace("AKIA123%2Fdate", "REDACTED").replace("hunter2", "REDACTED");
    assert_eq!(c.id, source_id(&redacted));
    assert!(s.seen.lock().unwrap()[0].contains("X-Amz-Signature=hunter2"), "the original signed address is fetched");

    let saved = t.path().join("saved.md");
    std::fs::write(&saved, ARTICLE).unwrap();
    let handed = capture_file(&lib, &saved, Some("https://example.org/a?api_key=top-secret&part=1"), None).unwrap();
    let handed_record = record(&lib, &handed);
    assert!(handed_record.contains("api_key=REDACTED") && handed_record.contains("part=1") && !handed_record.contains("top-secret"), "{handed_record}");
}

#[test]
fn cap_5_concurrent_captures_keep_both_versions() {
    let (t, lib) = library();
    let public_file = t.path().join("public.md");
    let private_file = t.path().join("private.md");
    std::fs::write(&public_file, ARTICLE).unwrap();
    std::fs::write(&private_file, PAGE.replace("62 minutes", "64 minutes")).unwrap();
    let address = "https://example.org/concurrent";
    let barrier = Arc::new(Barrier::new(3));
    let public = {
        let barrier = barrier.clone();
        let lib = lib.clone();
        let file = public_file.clone();
        std::thread::spawn(move || {
            barrier.wait();
            capture_file(&lib, &file, Some(address), None).unwrap()
        })
    };
    let private = {
        let barrier = barrier.clone();
        let lib = lib.clone();
        let file = private_file.clone();
        std::thread::spawn(move || {
            barrier.wait();
            capture_file(&lib, &file, Some(address), None).unwrap()
        })
    };
    barrier.wait();
    let public = public.join().unwrap();
    let private = private.join().unwrap();
    let id = source_id(address);
    assert_eq!(public.id, id);
    assert_eq!(private.id, id);
    let private_path = lib.root.join(format!("projects/unfiled/sources/{id}.md"));
    assert!(private_path.is_file());
    let history = std::fs::read_to_string(private_path).unwrap();
    assert_eq!(history.lines().filter(|line| line.starts_with("  - ")).count(), 2, "{history}");
}

#[test]
fn cap_1_the_operators_source_list_in_the_library_refuses_before_any_request() {
    let s = site(|_| html(PAGE));
    let (_t, lib) = library();
    std::fs::create_dir_all(lib.root.join(".local/operator")).unwrap();
    let list = lib.root.join(".local/operator/trusted-sources.toml");
    for (body, why) in [("[[source]]\nhost = \"127.0.0.1\"\nreuse = \"full\"\nblock = true\n", "rejected by the operator"), ("[[source]\nnot toml", "does not parse")] {
        std::fs::write(&list, body).unwrap();
        let c = capture_url(&lib, &s.url("/a"), s.policy()).unwrap();
        assert!(c.citable.as_ref().unwrap_err().contains(why), "{c:?}");
        assert_eq!(s.hits(), 0, "nothing was sent");
    }
}

#[test]
fn cap_8_a_site_listed_as_never_opened_is_not_contacted_also_by_a_redirect() {
    let s = site(|_| html(PAGE));
    let (_t, lib) = library();
    let list = lib.root.join("relied-on.md");
    let why = |list_text: &str, url: &str| {
        std::fs::write(&list, list_text).unwrap();
        capture_url(&lib, url, s.policy()).unwrap().citable.unwrap_err()
    };
    let blocked = why("## Never opened\n127.0.0.1 it lies\n", &s.url("/a"));
    assert!(blocked.contains("127.0.0.1 is never opened: relied-on.md, line 2: it lies"), "{blocked}");
    for (host, listed) in [("www.Bad.example", "bad.example"), ("bad.example.", "BAD.example"), ("b\u{fc}cher.example", "xn--bcher-kva.example"), ("xn--bcher-kva.example", "B\u{fc}cher.example.")] {
        let blocked = why(&format!("### never OPENED\n- {listed}\n"), &format!("https://{host}/x"));
        assert!(blocked.contains("is never opened: relied-on.md, line 2, no reason given"), "{host}: {blocked}");
    }
    let stopped = why("## Never open\n- bad.example\n", &s.url("/a"));
    assert!(stopped.contains("relied-on.md, line 2, begins with a site"), "{stopped}");
    assert_eq!(s.hits(), 0, "nothing was sent");

    let away = site(|_| respond("302 Found", "Location: https://www.bad.example/x\r\n", b""));
    std::fs::write(&list, "## Never opened\n- bad.example it lies\n").unwrap();
    let sent_on = capture_url(&lib, &away.url("/b"), away.policy()).unwrap().citable.unwrap_err();
    assert!(sent_on.contains("www.bad.example is never opened: relied-on.md, line 2: it lies"), "{sent_on}");
    // One that was refused for the list is not blocked (CHK-26, check 4).
    std::fs::write(&list, "## Not offered again\n\n- 127.0.0.1, 2026-01-01\n").unwrap();
    assert!(capture_url(&lib, &s.url("/refused"), s.policy()).unwrap().citable.is_ok());
    std::fs::write(&list, "## Never opened\n- bad.example it lies\n").unwrap();
    // Another site is opened as usual.
    assert!(capture_url(&lib, &s.url("/a"), s.policy()).unwrap().citable.is_ok());
}

// ---- the binary: the default policy, always ----

fn capture(home: &Path, args: &[&str], envs: &[(&str, &str)]) -> (String, i32) {
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_delphi")).current_dir(std::env::temp_dir()).arg("capture").args(args).env("DELPHI_NEXT_HOME", home).env("HOME", home).envs(envs.iter().copied()).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap())
}

fn records(home: &Path) -> Vec<String> {
    std::fs::read_dir(home.join("library/projects/unfiled/sources")).map(|d| d.flatten().map(|e| std::fs::read_to_string(e.path()).unwrap()).collect()).unwrap_or_default()
}

#[test]
fn cap_4_the_binary_refuses_and_records_why() {
    let s = site(|_| html(PAGE));
    let t = tempfile::tempdir().unwrap();
    let home = t.path();
    let proxy = format!("http://{}", s.addr);
    let envs = [("HTTPS_PROXY", proxy.as_str()), ("HTTP_PROXY", proxy.as_str()), ("ALL_PROXY", proxy.as_str())];
    for (url, why, next) in [
        (s.url("/a").as_str(), "loopback", "--address"),
        ("https://127.0.0.1/", "loopback", "--address"),
        ("https://169.254.169.254/latest/meta-data", "metadata", "--address"),
        ("https://me:hunter2@127.0.0.1/pw", "credentials", "--address"),
    ] {
        let (out, code) = capture(home, &[url], &envs);
        assert_eq!(code, 1, "{url}: {out}");
        assert!(out.contains("verdict: failed: capture failed") && out.contains(why), "{url}: {out}");
        assert!(out.lines().any(|l| l.starts_with("next: ") && l.contains(next)), "{url}: {out}");
    }
    assert_eq!(s.hits(), 0, "no request reached the loopback server, directly or as a proxy");
    let all = records(home);
    assert_eq!(all.len(), 4, "{all:#?}");
    assert!(all.iter().all(|r| r.contains("capture: failed") && r.contains("reason: ") && !r.contains("hunter2")), "{all:#?}");
    // A host the operator rejected is refused before its name is resolved.
    std::fs::create_dir_all(home.join("library/.local/operator")).unwrap();
    std::fs::write(home.join("library/.local/operator/trusted-sources.toml"), "[[source]]\nhost = \"example.org\"\nreuse = \"full\"\nblock = true\n").unwrap();
    let (out, code) = capture(home, &["https://www.example.org/a"], &envs);
    assert!(code == 1 && out.contains("rejected by the operator"), "{out}");
}

#[test]
fn cap_1_the_binary_takes_a_web_address_alone_and_has_no_way_to_admit_another() {
    let t = tempfile::tempdir().unwrap();
    for args in [&["file:///etc/hosts"][..], &["ftp://example.org/a"], &["https://127.0.0.1/", "--address", "https://example.org/"], &["https://127.0.0.1/", "--http-status", "200"], &["https://"], &["https://127.0.0.1/a b"]] {
        let (out, code) = capture(t.path(), args, &[]);
        assert_eq!(code, 2, "{args:?}: {out}");
    }
    assert!(records(t.path()).is_empty(), "a word that is no web address leaves no record");
    // Only a test's own policy admits an address: the binary's source never calls the fixture door.
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten() {
        assert!(!std::fs::read_to_string(f.path()).unwrap().contains("with_fixture_addrs"), "{}", f.path().display());
    }
}

#[test]
fn cap_1_capture_prints_relative_text_path_in_text_and_json() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path();
    let page = home.join("tides.html");
    std::fs::write(&page, PAGE).unwrap();

    let (out, code) = capture(home, &[page.to_str().unwrap(), "--address", "https://example.org/tides"], &[]);
    assert_eq!(code, 0, "{out}");
    let text_line = out.lines().find_map(|l| l.strip_prefix("text: ")).expect("capture text output prints relative text path");
    assert!(text_line.starts_with(".captures/") && text_line.ends_with(".txt"), "{text_line}");
    assert!(home.join("library").join(text_line).is_file(), "relative text path exists in library");

    let (jout, jcode) = capture(home, &[page.to_str().unwrap(), "--address", "https://example.org/tides", "--json"], &[]);
    assert_eq!(jcode, 0, "{jout}");
    let v: serde_json::Value = serde_json::from_str(&jout).unwrap();
    assert_eq!(v["text_path"].as_str(), Some(text_line));
    assert_eq!(v["text_path"].as_str(), Some(format!(".captures/{}.txt", v["sha256"].as_str().unwrap()).as_str()));

    // A failed capture that stored no text reports text_path as null and omits `text:`.
    let bad_pdf = home.join("broken.pdf");
    std::fs::write(&bad_pdf, b"%PDF-1.4").unwrap();
    let (fout, fcode) = capture(home, &[bad_pdf.to_str().unwrap()], &[]);
    assert_eq!(fcode, 1, "{fout}");
    assert!(!fout.lines().any(|l| l.starts_with("text: ")), "{fout}");
    let (fjout, fjcode) = capture(home, &[bad_pdf.to_str().unwrap(), "--json"], &[]);
    assert_eq!(fjcode, 1, "{fjout}");
    let fv: serde_json::Value = serde_json::from_str(&fjout).unwrap();
    assert!(fv["text_path"].is_null(), "{fv}");
}

#[test]
fn cap_a_record_on_disk_that_cannot_be_read_is_never_written_over() {
    let (t, lib) = library();
    let file = t.path().join("memo.md");
    std::fs::write(&file, "The harbour memo says the lag is about 62 minutes in spring.\n").unwrap();
    let first = capture_file(&lib, &file, None, None).unwrap();
    let path = lib.root.join(&first.record);
    let theirs = b"---\ntitle: \"\xff\xfe\"\n---\nTheir own notes.\n".to_vec();
    std::fs::write(&path, &theirs).unwrap();
    let err = capture_file(&lib, &file, None, None).unwrap_err();
    assert!(err.contains("cannot read the source record") && err.contains("left as it is"), "{err}");
    assert_eq!(std::fs::read(&path).unwrap(), theirs);
}

#[test]
fn cap_12_a_comment_line_under_a_field_capture_writes_stays_at_the_next_capture() {
    let (t, lib) = library();
    let file = t.path().join("memo.md");
    std::fs::write(&file, "The harbour memo says the lag is about 62 minutes in spring.\n").unwrap();
    let first = capture_file(&lib, &file, None, None).unwrap();
    let path = lib.root.join(&first.record);
    let text = std::fs::read_to_string(&path).unwrap();
    let edited = text.replacen("captured: ", "# checked by hand on the quay\ncaptured: ", 1).replacen("\nsha256: ", "\n# the text, as kept\nsha256: ", 1);
    assert_ne!(edited, text);
    std::fs::write(&path, &edited).unwrap();
    capture_file(&lib, &file, None, None).unwrap();
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.contains("# checked by hand on the quay\n") && after.contains("# the text, as kept\n"), "{after}");
}

#[test]
fn cap_12_list_items_after_a_comment_inside_a_list_belong_to_the_field() {
    let (t, lib) = library();
    let file = t.path().join("memo.md");
    std::fs::write(&file, "# Harbour Tide Lag\n\nThe harbour tide lag is 62 minutes. The harbour tide lag repeats. The harbour tide lag holds.\n").unwrap();
    let first = capture_file(&lib, &file, Some("https://harbour.example/memo"), None).unwrap();
    let path = lib.root.join(&first.record);
    let text = std::fs::read_to_string(&path).unwrap();
    let edited = text.replacen("\n---\n", "\nkeywords:\n  - alpha\n# operator note\n  - beta\n---\n", 1);
    assert_ne!(edited, text);
    std::fs::write(&path, &edited).unwrap();
    capture_file(&lib, &file, Some("https://harbour.example/memo"), None).unwrap();
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.contains("# operator note\n") && !after.contains("  - beta\n"), "{after}");
}

#[test]
fn cap_12_a_note_that_runs_over_two_lines_stays_whole() {
    let mut lost = Vec::new();
    for second in ["  and the second gauge was broken.", "and the second gauge was broken."] {
        let (t, lib) = library();
        let file = t.path().join("memo.md");
        std::fs::write(&file, "# Harbour Tide Lag\n\nThe harbour tide lag is 62 minutes. The harbour tide lag repeats. The harbour tide lag holds.\n").unwrap();
        let first = capture_file(&lib, &file, Some("https://harbour.example/memo"), None).unwrap();
        let path = lib.root.join(&first.record);
        let text = std::fs::read_to_string(&path).unwrap();
        let at = text.find("\nsha256: ").unwrap() + 1;
        let end = at + text[at..].find('\n').unwrap() + 1;
        std::fs::write(&path, format!("{}# Maya rang the harbour office on 3 December,\n{second}\n{}", &text[..end], &text[end..])).unwrap();
        capture_file(&lib, &file, Some("https://harbour.example/memo"), None).unwrap();
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(after.contains("# Maya rang"), "{after}");
        if !after.contains(second) {
            lost.push(format!("{second:?} is gone from:\n{after}"));
        }
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}
