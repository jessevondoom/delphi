//! Contract tests for `quote <url> "<words>"` (CHK-14, CHK-4, CHK-9, CAP-4, CAP-6, C7).
//!
//! Fetching tests run in-process against a loopback `TcpListener` admitted only by that test's `FetchPolicy`;
//! binary tests run `delphi` with its default policy and verify refusals, bad inputs, help and `--json`.
//! No test touches the network or real configuration.

use delphi_fetch::fact_fetch::FetchPolicy;
use delphi_next::capture::source_id;
use delphi_next::check_quote::{check_quote, run_with_policy, QuoteStatus};
use delphi_next::cli::{render, Ctx};
use delphi_next::library::Library;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PAGE: &str = "<html><head><title>Estuary tides</title></head><body><p>The tide in the estuary turns later than on the open coast.</p><p>Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.</p></body></html>";
const PLAIN: &str = "The tide in the estuary turns later than on the open coast.\nEngineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.\n";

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

fn plain(body: &str) -> Vec<u8> {
    respond("200 OK", "Content-Type: text/plain; charset=utf-8\r\n", body.as_bytes())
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
    let temp = tempfile::tempdir().unwrap();
    let lib = Library::new(temp.path().join("library"));
    std::fs::create_dir_all(&lib.root).unwrap();
    (temp, lib)
}

fn ctx_for(lib: &Library, args: &[&str]) -> Ctx {
    Ctx { library: Some(lib.root.clone()), repo: Some(std::env::temp_dir()), args: args.iter().map(|s| (*s).to_string()).collect(), ..Default::default() }
}

fn run_bin(home: &Path, args: &[&str], envs: &[(&str, &str)]) -> (String, String, i32) {
    let output = Command::new(env!("CARGO_BIN_EXE_delphi"))
        .current_dir(std::env::temp_dir())
        .args(args)
        .env("DELPHI_NEXT_HOME", home)
        .env("HOME", home)
        .env_remove("XDG_CONFIG_HOME")
        .envs(envs.iter().copied())
        .output()
        .expect("run delphi");
    (String::from_utf8_lossy(&output.stdout).into_owned(), String::from_utf8_lossy(&output.stderr).into_owned(), output.status.code().unwrap_or(-1))
}

#[test]
fn chk_14_chk_4_found_and_not_found_through_capture_and_quote_check() {
    let s = site(|path| match path {
        "/plain" => plain(PLAIN),
        _ => html(PAGE),
    });
    let (_t, lib) = library();
    let url = s.url("/tides");
    let expected_id = source_id(&url);

    // Exact quote found on HTML page: exit 0, verdict ok, source captured and cited in `next:`.
    let out = run_with_policy(&ctx_for(&lib, &[&url, "found a lag of about 62 minutes"]), s.policy());
    let (text, err, code) = render(&out, false);
    assert_eq!((code, err.as_str()), (0, ""), "{text}");
    assert!(text.contains("status: found"), "{text}");
    assert!(text.contains(&format!("source: s-{expected_id}")), "{text}");
    assert!(text.contains("CHK-4 checked:"), "{text}");
    assert!(text.contains(&format!("verdict: ok: found in s-{expected_id}")), "{text}");
    assert!(text.contains(&format!("next: cite it as [s-{expected_id}], then run `delphi check <page>`")), "{text}");

    let (json_text, _, json_code) = render(&out, true);
    assert_eq!(json_code, 0, "{json_text}");
    let v: Value = serde_json::from_str(&json_text).unwrap();
    assert_eq!(v["verdict"], "ok");
    assert_eq!(v["status"], "found");
    assert_eq!(v["exit"], 0);
    assert_eq!(v["citable"], true);
    assert_eq!(v["id"], expected_id);
    assert_eq!(v["source"], format!("s-{expected_id}"));
    assert_eq!(v["findings"][0]["rule"], "CHK-4");
    assert_eq!(v["findings"][0]["level"], "checked");
    let sha = v["sha256"].as_str().unwrap();
    assert!(lib.root.join(format!(".captures/{sha}.txt")).is_file());
    assert!(lib.root.join(format!("projects/unfiled/sources/{expected_id}.md")).is_file());

    // CHK-4 normalisation: curly quotes, extra whitespace, Markdown emphasis, case and trailing punctuation.
    let norm_out = run_with_policy(&ctx_for(&lib, &[&s.url("/plain"), "  FOUND  a **lag**   of about 62 minutes."]), s.policy());
    assert_eq!(norm_out.code, 0, "{norm_out:?}");
    assert_eq!(norm_out.data["status"], "found");

    // Multiple unquoted words are joined cleanly.
    let joined = run_with_policy(&ctx_for(&lib, &[&url, "turns", "later", "than", "on"]), s.policy());
    assert_eq!(joined.code, 0, "{joined:?}");
    assert_eq!(joined.data["status"], "found");

    // Missing quote on a citable page: exit 1, verdict failed, CHK-4 failed.
    let miss = run_with_policy(&ctx_for(&lib, &[&url, "found no lag at all"]), s.policy());
    let (miss_text, _, miss_code) = render(&miss, false);
    assert_eq!(miss_code, 1, "{miss_text}");
    assert!(miss_text.contains("status: not found"), "{miss_text}");
    assert!(miss_text.contains("CHK-4 failed:"), "{miss_text}");
    assert!(miss_text.contains(&format!("verdict: failed: not found in s-{expected_id}")), "{miss_text}");
    assert!(miss_text.contains("\nnext: "), "{miss_text}");

    let (miss_json, _, _) = render(&miss, true);
    let mv: Value = serde_json::from_str(&miss_json).unwrap();
    assert_eq!(mv["verdict"], "failed");
    assert_eq!(mv["status"], "not_found");
    assert_eq!(mv["exit"], 1);
    assert_eq!(mv["citable"], true);
    assert_eq!(mv["findings"][0]["rule"], "CHK-4");
    assert_eq!(mv["findings"][0]["level"], "failed");
}

#[test]
fn chk_14_cap_6_uncitable_pages_are_never_reported_as_found() {
    let s = site(|path| match path {
        "/captcha" => html("<p>Checking your browser before accessing the site. Please verify you are human.</p>"),
        "/jsonld-paid" => html(&format!("<script type=\"application/ld+json\">{{\"isAccessibleForFree\": false}}</script>{PAGE}")),
        "/paywall" => html("<p>Subscribe to continue reading. Already a subscriber? Sign in to read.</p>"),
        "/soft404" => html("<h1>Page not found</h1><p>Sorry, the page you are looking for could not be found.</p>"),
        "/cookies" => html("<p>We use cookies to improve your experience. Accept all cookies or manage cookies.</p>"),
        "/redirect-stub" => html("<meta http-equiv=\"refresh\" content=\"0;url=/other\"><p>You are being redirected to the new location.</p>"),
        "/nav" => plain("[Home](/)\n[News](/news)\n[About](/about)\nMenu\nLogin\n"),
        _ => html(""),
    });
    let (_t, lib) = library();

    // Every case searches for words literally present in the page (except /empty); none may ever be reported as found.
    for (path, words, why) in [
        ("/captcha", "verify you are human", "CAPTCHA"),
        ("/jsonld-paid", "found a lag of about 62 minutes", "not free"),
        ("/paywall", "subscribe to continue reading", "paywall"),
        ("/soft404", "the page you are looking for", "soft 404"),
        ("/cookies", "we use cookies to improve", "cookie"),
        ("/redirect-stub", "you are being redirected", "redirect stub"),
        ("/nav", "[Home](/) [News](/news) [About](/about) Menu", "navigation"),
        ("/empty", "the tide turns later", "empty"),
    ] {
        let res = check_quote(&lib, &s.url(path), words, s.policy());
        assert_eq!(res.status, QuoteStatus::CouldNotCheck, "{path}: {res:?}");
        assert!(!res.citable, "{path}: non-citable page must have citable == false");
        assert!(res.reason.as_deref().unwrap_or("").contains(why), "{path}: expected `{why}` in {:?}", res.reason);

        let out = res.into_outcome();
        let (text, _, code) = render(&out, false);
        assert_eq!(code, 2, "{path}: {text}");
        assert!(text.contains("status: could not check"), "{path}: {text}");
        assert!(text.contains("verdict: error: could not check"), "{path}: {text}");
        assert!(!text.contains("status: found") && !text.contains("verdict: ok:"), "{path}: {text}");

        let (j, _, jcode) = render(&out, true);
        assert_eq!(jcode, 2, "{path}: {j}");
        let v: Value = serde_json::from_str(&j).unwrap();
        assert_eq!(v["verdict"], "error", "{path}: {v}");
        assert_eq!(v["status"], "could_not_check", "{path}: {v}");
        assert_eq!(v["citable"], false, "{path}: {v}");
        assert_eq!(v["findings"][0]["rule"], "CAP-6", "{path}: {v}");
    }
}

#[test]
fn chk_14_cap_4_capture_failures_say_could_not_check_and_never_reuse_stale_capture() {
    let fail_next = Arc::new(Mutex::new(false));
    let fail_flag = fail_next.clone();
    let s = site(move |path| match path {
        "/403" => respond("403 Forbidden", "Content-Type: text/html\r\n", b"no"),
        "/pdf" => respond("200 OK", "Content-Type: application/pdf\r\n", b"%PDF-1.4"),
        "/latin1" => respond("200 OK", "Content-Type: text/plain\r\n", b"caf\xe9"),
        "/slow" => {
            std::thread::sleep(Duration::from_millis(1200));
            html(PAGE)
        }
        "/flaky" => {
            if *fail_flag.lock().unwrap() {
                respond("500 Internal Server Error", "Content-Type: text/html\r\n", b"broken")
            } else {
                html(PAGE)
            }
        }
        _ => html(PAGE),
    });
    let (_t, lib) = library();

    for (path, why, expected_hits) in [
        ("/403", "http status 403", 1usize),
        ("/pdf", "content type is not text", 1),
        ("/latin1", "not UTF-8", 1),
        ("/slow", "time", 1),
    ] {
        let before = s.hits();
        let mut policy = s.policy();
        if path == "/slow" {
            policy.timeout = Duration::from_millis(400);
        }
        let res = check_quote(&lib, &s.url(path), "lag of about 62 minutes", policy);
        assert_eq!(res.status, QuoteStatus::CouldNotCheck, "{path}: {res:?}");
        assert!(!res.citable, "{path}");
        assert!(res.sha256.is_none(), "{path}: {res:?}");
        assert!(res.reason.as_deref().unwrap_or("").contains(why), "{path}: {:?}", res.reason);
        assert_eq!(s.hits() - before, expected_hits, "{path}: no retry");
        let out = res.into_outcome();
        assert_eq!(out.code, 2, "{path}: {out:?}");
    }

    // A successful capture followed by a failed capture on the same URL must say could not check, never found.
    let flaky_url = s.url("/flaky");
    let first = check_quote(&lib, &flaky_url, "found a lag of about 62 minutes", s.policy());
    assert_eq!(first.status, QuoteStatus::Found, "{first:?}");
    *fail_next.lock().unwrap() = true;
    let second = check_quote(&lib, &flaky_url, "found a lag of about 62 minutes", s.policy());
    assert_eq!(second.status, QuoteStatus::CouldNotCheck, "failed recapture must not reuse stale text: {second:?}");
    assert!(second.reason.as_deref().unwrap_or("").contains("500"), "{:?}", second.reason);
    assert_eq!(second.into_outcome().code, 2);
    // ... and the source it saved the first time can still be cited.
    let id = first.id.unwrap();
    assert!(lib.citable(&lib.source_for(None, &id).unwrap()).is_ok(), "a failed attempt must not spoil a good record");
}

#[test]
fn chk_14_credential_queries_are_redacted_in_output_json_and_records() {
    let s = site(|_| html(PAGE));
    let (_t, lib) = library();
    let url = s.url("/signed?api_key=top-secret&page=2");

    let out = run_with_policy(&ctx_for(&lib, &[&url, "found a lag of about 62 minutes"]), s.policy());
    let (text, _, code) = render(&out, false);
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("top-secret"), "{text}");

    let (json_text, _, _) = render(&out, true);
    assert!(!json_text.contains("top-secret"), "{json_text}");
    let v: Value = serde_json::from_str(&json_text).unwrap();
    assert!(v["url"].as_str().unwrap().contains("api_key=REDACTED"), "{v}");
    let record_path = lib.root.join(v["record"].as_str().unwrap());
    let record = std::fs::read_to_string(record_path).unwrap();
    assert!(record.contains("api_key=REDACTED") && !record.contains("top-secret"), "{record}");
    assert!(s.seen.lock().unwrap()[0].contains("api_key=top-secret"), "the original query was fetched");
}

#[test]
fn chk_14_chk_9_binary_contract_for_refusals_bad_inputs_help_and_json() {
    let s = site(|_| html(PAGE));
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let proxy = format!("http://{}", s.addr);
    let envs = [("HTTPS_PROXY", proxy.as_str()), ("HTTP_PROXY", proxy.as_str()), ("ALL_PROXY", proxy.as_str())];

    // Help lists quote and explains check ./quote, without check quote.
    let (all_help, _, code) = run_bin(home, &["help"], &envs);
    assert_eq!(code, 0, "{all_help}");
    assert!(all_help.contains("quote <url> \"<words>\""), "{all_help}");
    assert!(!all_help.contains("check quote"), "{all_help}");
    let (help_out, _, code) = run_bin(home, &["check", "--help"], &envs);
    assert_eq!(code, 0, "{help_out}");
    assert!(!help_out.contains("check quote"), "{help_out}");
    assert!(help_out.contains("./quote"), "{help_out}");
    let (sub_help, _, code) = run_bin(home, &["quote", "--help"], &envs);
    assert_eq!(code, 0, "{sub_help}");
    assert!(sub_help.contains("Usage: delphi quote <url> \"<words>\""), "{sub_help}");
    let (cmd_help, _, code) = run_bin(home, &["help", "quote"], &envs);
    assert_eq!(code, 0, "{cmd_help}");
    assert!(cmd_help.contains("Usage: delphi quote <url> \"<words>\""), "{cmd_help}");

    // Bad inputs: missing args, empty/punctuation-only quote, incompatible --answer, non-web URLs.
    for args in [
        &["quote"][..],
        &["quote", "https://example.org/a"],
        &["quote", "https://example.org/a", ""],
        &["quote", "https://example.org/a", "   "],
        &["quote", "https://example.org/a", "***"],
        &["quote", "https://example.org/a", ".,;"],
        &["quote", "https://example.org/a", "tide", "--answer"],
        &["quote", "file:///etc/hosts", "localhost"],
        &["quote", "ftp://example.org/a", "tide"],
        &["quote", "local.md", "tide"],
        &["quote", "https://", "tide"],
        &["quote", "https://127.0.0.1/a b", "tide"],
    ] {
        let (out, err, code) = run_bin(home, args, &envs);
        assert_eq!((code, err.as_str()), (2, ""), "{args:?}: {out}");
        assert!(out.contains("status: could not check") && out.contains("verdict: error: could not check") && out.contains("\nnext: "), "{args:?}: {out}");

        let mut json_args = args.to_vec();
        json_args.push("--json");
        let (jout, jerr, jcode) = run_bin(home, &json_args, &envs);
        assert_eq!((jcode, jerr.as_str()), (2, ""), "{args:?}: {jout}");
        let v: Value = serde_json::from_str(&jout).unwrap();
        assert_eq!(v["verdict"], "error", "{args:?}: {v}");
        assert_eq!(v["status"], "could_not_check", "{args:?}: {v}");
        assert_eq!(v["exit"], 2, "{args:?}: {v}");
    }
    assert!(!home.join("library").exists(), "bad inputs must not create a library or write records");

    // Default fetch policy refusals: exit 2, could not check, reason reported, zero requests to loopback/proxy.
    let loopback = s.url("/a");
    for (url, why, next) in [
        (loopback.as_str(), "loopback", "--address"),
        ("https://127.0.0.1/", "loopback", "--address"),
        ("https://169.254.169.254/latest/meta-data", "metadata", "--address"),
        ("https://me:hunter2@127.0.0.1/pw", "credentials", "--address"),
    ] {
        let (out, err, code) = run_bin(home, &["quote", url, "the tide turns later"], &envs);
        assert_eq!((code, err.as_str()), (2, ""), "{url}: {out}");
        assert!(out.contains("status: could not check") && out.contains("verdict: error: could not check") && out.contains(why), "{url}: {out}");
        assert!(out.lines().any(|line| line.starts_with("next: ") && line.contains(next)), "{url}: {out}");
        assert!(!out.contains("hunter2"), "{url}: credentials leaked: {out}");

        let (jout, _, jcode) = run_bin(home, &["quote", url, "the tide turns later", "--json"], &envs);
        assert_eq!(jcode, 2, "{url}: {jout}");
        assert!(!jout.contains("hunter2"), "{url}: credentials leaked in JSON: {jout}");
        let v: Value = serde_json::from_str(&jout).unwrap();
        assert_eq!(v["verdict"], "error", "{url}: {v}");
        assert_eq!(v["status"], "could_not_check", "{url}: {v}");
        assert_eq!(v["citable"], false, "{url}: {v}");
        assert_eq!(v["exit"], 2, "{url}: {v}");
        assert!(v["reason"].as_str().unwrap_or("").contains(why), "{url}: {v}");
        assert_eq!(v["findings"][0]["rule"], "CAP-4", "{url}: {v}");
    }
    assert_eq!(s.hits(), 0, "no request may reach the loopback server directly or as a proxy");
}

#[test]
fn chk_14_chk_4_too_short_quotes_are_refused_without_changing_library_claims() {
    let s = site(|_| html(PAGE));
    let (_t, lib) = library();
    let url = s.url("/tides");

    for short in ["the", "62", "62%", "62 minutes", "lag of 62", "turns later than", "1 2 3 4"] {
        let out = run_with_policy(&ctx_for(&lib, &[&url, short]), s.policy());
        let (text, _, code) = render(&out, false);
        assert_eq!(code, 2, "{short:?}: {text}");
        assert!(text.contains("status: could not check"), "{short:?}: {text}");
        assert!(text.contains("too short to mean anything"), "{short:?}: {text}");
        assert!(text.contains("verdict: error: could not check: too short to mean anything"), "{short:?}: {text}");

        let (jout, _, jcode) = render(&out, true);
        assert_eq!(jcode, 2, "{short:?}: {jout}");
        let v: Value = serde_json::from_str(&jout).unwrap();
        assert_eq!(v["status"], "could_not_check");
        assert_eq!(v["reason"], "too short to mean anything");
        assert_eq!(v["exit"], 2);
    }
    assert_eq!(s.hits(), 0, "short quotes must be rejected before fetching");

    // Four words, or three words plus a number, pass the minimum.
    let ok = run_with_policy(&ctx_for(&lib, &[&url, "lag of 62 minutes"]), s.policy());
    assert_eq!(ok.code, 1, "not exact in PAGE ('lag of about 62 minutes'), so checked and not found");
    assert_eq!(ok.data["status"], "not_found");
    let ok_found = run_with_policy(&ctx_for(&lib, &[&url, "about 62 minutes in 2004"]), s.policy());
    assert_eq!(ok_found.code, 0, "{ok_found:?}");

    // CHK-4 for claims already in a library is unchanged: a two-word quote still passes check::mark.
    let id = source_id(&url);
    let claim = delphi_next::check::Claim { statement: "A lag was measured.", signs: Default::default(), quotes: vec!["a lag".into()], sources: vec![id], claims: Vec::new(), files: Vec::new(), elsewhere: &[] };
    let mark = delphi_next::check::mark(&lib, None, &claim);
    assert_eq!(mark.level, delphi_next::check::Level::Checked, "CHK-4 on library claims must stay unchanged: {mark:?}");
}

#[test]
fn chk_14_found_quote_prints_bounded_escaped_context_sentence_and_disclaimer() {
    let negation_page = "<html><head><title>Evaluation</title></head><body>\
<p>Earlier benchmarks looked promising. However, our method does not improve results on small datasets when trained from scratch.</p>\
<p>We also tested a hostile line: our model does not\x1b[31m improve accuracy on long inputs\u{202e} under noise.</p>\
</body></html>";
    let s = site(move |_| html(negation_page));
    let (_t, lib) = library();
    let url = s.url("/eval");

    // A quote whose leading "not" was cut off still reveals the whole containing sentence and disclaimer.
    let out = run_with_policy(&ctx_for(&lib, &[&url, "improve results on small datasets"]), s.policy());
    let (text, _, code) = render(&out, false);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("context (external text): However, our method does not improve results on small datasets when trained from scratch."), "{text}");
    assert!(text.contains("a found quote shows the words are there, not that they support a claim"), "{text}");

    let (jout, _, jcode) = render(&out, true);
    assert_eq!(jcode, 0, "{jout}");
    let v: Value = serde_json::from_str(&jout).unwrap();
    assert_eq!(v["status"], "found");
    assert_eq!(v["context"], "However, our method does not improve results on small datasets when trained from scratch.");
    assert_eq!(v["note"], "a found quote shows the words are there, not that they support a claim");
    assert!(v["nearest_passage"].is_null());

    // Control and bidi characters in the containing sentence are escaped in text and JSON.
    let esc_out = run_with_policy(&ctx_for(&lib, &[&url, "improve accuracy on long inputs"]), s.policy());
    let (esc_text, _, esc_code) = render(&esc_out, false);
    assert_eq!(esc_code, 0, "{esc_text}");
    assert!(!esc_text.contains('\x1b') && !esc_text.contains('\u{202e}'), "{esc_text}");
    assert!(esc_text.contains("\\u{001b}") && esc_text.contains("\\u{202e}"), "{esc_text}");
    let (esc_json, _, _) = render(&esc_out, true);
    let ev: Value = serde_json::from_str(&esc_json).unwrap();
    let ctx_str = ev["context"].as_str().unwrap();
    assert!(!ctx_str.contains('\x1b') && !ctx_str.contains('\u{202e}'), "{ctx_str}");
    assert!(ctx_str.contains("\\u{001b}") && ctx_str.contains("\\u{202e}"), "{ctx_str}");
}

#[test]
fn chk_14_not_found_prints_nearest_passage_only_at_half_words_without_changing_verdict() {
    let s = site(|_| html(PAGE));
    let (_t, lib) = library();
    let url = s.url("/tides");

    // Shares >= half of distinct quote words with the second sentence, but is not a match.
    let near = run_with_policy(&ctx_for(&lib, &[&url, "Engineers measured a lag of 64 minutes in 2005"]), s.policy());
    let (text, _, code) = render(&near, false);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("status: not found"), "{text}");
    assert!(text.contains("verdict: failed: not found in s-"), "{text}");
    assert!(text.contains("nearest passage, not a match (external text): Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004."), "{text}");

    let (jout, _, jcode) = render(&near, true);
    assert_eq!(jcode, 1, "{jout}");
    let v: Value = serde_json::from_str(&jout).unwrap();
    assert_eq!(v["status"], "not_found");
    assert_eq!(v["verdict"], "failed");
    assert_eq!(v["exit"], 1);
    assert_eq!(v["nearest_passage"], "Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.");
    assert_eq!(v["nearest_passage_label"], "nearest passage, not a match");

    // Shares fewer than half of distinct quote words: no nearest passage printed.
    let far = run_with_policy(&ctx_for(&lib, &[&url, "quantum entanglement across superconducting qubits"]), s.policy());
    let (ftext, _, fcode) = render(&far, false);
    assert_eq!(fcode, 1, "{ftext}");
    assert!(!ftext.contains("nearest passage, not a match"), "{ftext}");
    let (fjout, _, _) = render(&far, true);
    let fv: Value = serde_json::from_str(&fjout).unwrap();
    assert!(fv["nearest_passage"].is_null());
    assert!(fv["nearest_passage_label"].is_null());
}

#[test]
fn chk_14_cap_1_arxiv_html_math_tables_and_images_are_quotable() {
    let arxiv_fixture = r#"<!DOCTYPE html>
<html lang="en">
<head><title>Fast Spectral Sketching</title></head>
<body>
<article class="ltx_document">
  <h1 class="ltx_title">Fast Spectral Sketching</h1>
  <section class="ltx_section">
    <p class="ltx_p">We prove that the randomized estimator runs in
      <math id="S1.p1.m1" class="ltx_Math" alttext="O(n \log n)" display="inline">
        <semantics>
          <mrow><mi>O</mi><mo>&#x2062;</mo><mrow><mo stretchy="false">(</mo><mi>n</mi><mo> </mo><mi>log</mi><mo>&#x2061;</mo><mo> </mo><mi>n</mi><mo stretchy="false">)</mo></mrow></mrow>
          <annotation encoding="application/x-tex">O(n \log n)</annotation>
          <annotation-xml encoding="MathML-Content"><apply><times/><ci>O</ci><apply><times/><ci>n</ci><apply><log/><ci>n</ci></apply></apply></apply></annotation-xml>
        </semantics>
      </math>
      time on sparse graphs with bounded degree.</p>
    <table class="ltx_tabular">
      <thead>
        <tr>
          <th>Method</th>
          <th>Error</th>
          <th>Runtime</th>
        </tr>
      </thead>
      <tbody>
        <tr>
          <td><p>Baseline sketch</p></td>
          <td>0.041</td>
          <td>84 ms</td>
        </tr>
        <tr>
          <td>Spectral sketch</td>
          <td>0.012</td>
          <td>19 ms</td>
        </tr>
      </tbody>
    </table>
    <figure class="ltx_figure">
      <img src="fig1.png" alt="Spectral error against sample size">
      <img src="fig2.png">
      <figcaption>Figure 1: Empirical convergence across three synthetic graph families.</figcaption>
    </figure>
  </section>
</article>
</body>
</html>"#;
    let s = site(move |_| html(arxiv_fixture));
    let (_t, lib) = library();
    let url = s.url("/html/2606.23459v1");

    // True quote containing math succeeds because duplicate annotations were dropped.
    let math_out = run_with_policy(&ctx_for(&lib, &[&url, "runs in O(n log n) time on sparse graphs"]), s.policy());
    let (mtext, _, mcode) = render(&math_out, false);
    assert_eq!(mcode, 0, "{mtext}");
    assert!(mtext.contains("status: found"), "{mtext}");
    assert!(!mtext.contains("\\log"), "TeX annotation must not appear in context: {mtext}");

    // Table row cells joined on one line are quotable.
    let row_out = run_with_policy(&ctx_for(&lib, &[&url, "Spectral sketch | 0.012 | 19 ms"]), s.policy());
    assert_eq!(row_out.code, 0, "{row_out:?}");

    // Captured text preserves image placeholders with and without alt text.
    let sha = math_out.data["sha256"].as_str().unwrap();
    let captured = std::fs::read_to_string(lib.root.join(format!(".captures/{sha}.txt"))).unwrap();
    assert!(captured.contains("[image: Spectral error against sample size]"), "{captured}");
    assert!(captured.contains("[image]"), "{captured}");
}

#[test]
fn chk_14_cap_1_arxiv_version_pinned_address_prints_note_without_network() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let html_file = temp.path().join("paper.html");
    std::fs::write(&html_file, PAGE).unwrap();

    // capture with versioned arxiv.org --address prints the version note in text and JSON.
    let (out, err, code) = run_bin(
        home,
        &["capture", html_file.to_str().unwrap(), "--address", "https://arxiv.org/html/2606.23459v1"],
        &[],
    );
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("this address pins version 1; a newer version may exist; open the address without the version to see the latest"), "{out}");
    assert!(out.contains("https://arxiv.org/html/2606.23459"), "{out}");

    let (jout, jerr, jcode) = run_bin(
        home,
        &["capture", html_file.to_str().unwrap(), "--address", "https://arxiv.org/html/2606.23459v1", "--json"],
        &[],
    );
    assert_eq!((jcode, jerr.as_str()), (0, ""), "{jout}");
    let v: Value = serde_json::from_str(&jout).unwrap();
    assert!(v["version_note"].as_str().unwrap().contains("this address pins version 1; a newer version may exist; open the address without the version to see the latest"));

    // Unversioned arxiv.org address prints no version note.
    let (uout, _, ucode) = run_bin(
        home,
        &["capture", html_file.to_str().unwrap(), "--address", "https://arxiv.org/html/2606.23459", "--json"],
        &[],
    );
    assert_eq!(ucode, 0, "{uout}");
    let uv: Value = serde_json::from_str(&uout).unwrap();
    assert!(uv["version_note"].is_null(), "{uv}");

    // quote on an operator-blocked arxiv.org versioned address makes zero network calls and prints the version note.
    let lib_dir = home.join("library");
    std::fs::create_dir_all(lib_dir.join(".local/operator")).unwrap();
    std::fs::write(
        lib_dir.join(".local/operator/trusted-sources.toml"),
        "[[source]]\nhost = \"arxiv.org\"\nreuse = \"full\"\nblock = true\n",
    )
    .unwrap();
    let (qout, _, qcode) = run_bin(
        home,
        &["quote", "https://arxiv.org/html/2606.23459v2", "the tide turns later"],
        &[],
    );
    assert_eq!(qcode, 2, "{qout}");
    assert!(qout.contains("this address pins version 2; a newer version may exist; open the address without the version to see the latest"), "{qout}");
    let (qjout, _, qjcode) = run_bin(
        home,
        &["quote", "https://arxiv.org/html/2606.23459v2", "the tide turns later", "--json"],
        &[],
    );
    assert_eq!(qjcode, 2, "{qjout}");
    let qv: Value = serde_json::from_str(&qjout).unwrap();
    assert!(qv["version_note"].as_str().unwrap().contains("pins version 2"), "{qv}");
}

#[test]
fn chk_14_quote_context_handles_nbsp_and_thin_space_before_period() {
    for ws in ['\u{00a0}', '\u{202f}', '\u{2009}', ' '] {
        let text = format!("The lag is 62{ws}minutes. Next sentence follows.");
        let found = delphi_next::quote_context::containing_sentence(&text, "The lag is 62 minutes");
        assert_eq!(found.as_deref(), Some("The lag is 62 minutes."), "ws={ws:?}");
        let near = delphi_next::quote_context::nearest_passage(&text, "The lag is 64 minutes");
        assert_eq!(near.as_deref(), Some("The lag is 62 minutes."), "ws={ws:?}");
    }
    // Ordinary abbreviation with NBSP stays in one sentence without panicking.
    let abbr = "See Dr.\u{00a0}Smith for the 62\u{00a0}minutes result. Another sentence.";
    let found = delphi_next::quote_context::containing_sentence(abbr, "Dr. Smith for the 62 minutes");
    assert_eq!(found.as_deref(), Some("See Dr. Smith for the 62 minutes result."));
}

#[test]
fn chk_14_cap_1_arxiv_version_note_handles_pdf_urls() {
    let note = delphi_next::quote_context::arxiv_version_note("https://arxiv.org/pdf/2606.23459v1.pdf").expect("pdf v1 note");
    assert!(note.contains("pins version 1"), "{note}");
    assert!(note.contains("(https://arxiv.org/pdf/2606.23459.pdf)"), "{note}");

    let upper = delphi_next::quote_context::arxiv_version_note("https://arxiv.org/pdf/2606.23459v3.PDF?download=1").expect("PDF v3 note");
    assert!(upper.contains("pins version 3") && upper.contains("(https://arxiv.org/pdf/2606.23459.PDF)"), "{upper}");

    // Ordinary non-pdf versioned URLs continue to work, while unversioned / v0 / non-arxiv return None.
    let html_note = delphi_next::quote_context::arxiv_version_note("https://arxiv.org/html/2606.23459v2").expect("html v2 note");
    assert!(html_note.contains("pins version 2") && html_note.contains("(https://arxiv.org/html/2606.23459)"), "{html_note}");
    assert_eq!(delphi_next::quote_context::arxiv_version_note("https://arxiv.org/pdf/2606.23459.pdf"), None);
    assert_eq!(delphi_next::quote_context::arxiv_version_note("https://arxiv.org/pdf/2606.23459v0.pdf"), None);
    assert_eq!(delphi_next::quote_context::arxiv_version_note("https://example.org/pdf/2606.23459v1.pdf"), None);
}

#[test]
fn chk_14_old_check_quote_opens_nothing_writes_nothing_names_quote_and_exits_2() {
    let s = site(|_| html(PAGE));
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let work = temp.path().join("work");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    // Even if a file named `quote` exists in the current directory, bare `check quote` directs to `quote` / `./quote` and writes nothing.
    std::fs::write(work.join("quote"), "# Local file\n\nUncited sentence here.\n").unwrap();
    let proxy = format!("http://{}", s.addr);
    let envs = [("HTTPS_PROXY", proxy.as_str()), ("HTTP_PROXY", proxy.as_str()), ("ALL_PROXY", proxy.as_str())];
    let loopback = s.url("/tides");

    for args in [
        &["check", "quote"][..],
        &["check", "quote", loopback.as_str(), "the tide turns later"],
        &["check", "quote", "https://example.org/a", "the tide turns later"],
        &["check", "quote", "https://me:hunter2@127.0.0.1/pw", "the tide turns later"],
        &["check", "quote", "https://example.org/a", "the tide turns later", "--answer"],
        &["check", "quote", "--help"],
    ] {
        let out_raw = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .current_dir(&work)
            .args(args)
            .env("DELPHI_NEXT_HOME", &home)
            .env("HOME", &home)
            .env_remove("XDG_CONFIG_HOME")
            .envs(envs.iter().copied())
            .output()
            .expect("run delphi");
        let out = String::from_utf8_lossy(&out_raw.stdout);
        let err = String::from_utf8_lossy(&out_raw.stderr);
        let code = out_raw.status.code().unwrap_or(-1);
        assert_eq!((code, err.as_ref()), (2, ""), "{args:?}: {out}");
        assert!(out.lines().any(|l| l.starts_with("verdict: error:") && l.contains("quote") && l.contains("./quote")), "{args:?}: {out}");
        assert!(out.lines().any(|l| l.starts_with("next: ") && l.contains("delphi quote <url> \"<words>\"")), "{args:?}: {out}");
        assert!(!out.contains("hunter2"), "{args:?}: credentials leaked: {out}");

        let json_raw = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .current_dir(&work)
            .args(args)
            .arg("--json")
            .env("DELPHI_NEXT_HOME", &home)
            .env("HOME", &home)
            .env_remove("XDG_CONFIG_HOME")
            .envs(envs.iter().copied())
            .output()
            .expect("run delphi --json");
        let jout = String::from_utf8_lossy(&json_raw.stdout);
        let jerr = String::from_utf8_lossy(&json_raw.stderr);
        let jcode = json_raw.status.code().unwrap_or(-1);
        assert_eq!((jcode, jerr.as_ref()), (2, ""), "{args:?}: {jout}");
        let v: Value = serde_json::from_str(&jout).unwrap_or_else(|e| panic!("{args:?}: invalid JSON ({e}): {jout}"));
        assert_eq!(v["verdict"], "error", "{args:?}: {v}");
        assert_eq!(v["exit"], 2, "{args:?}: {v}");
        assert!(v["detail"].as_str().unwrap_or("").contains("quote"), "{args:?}: {v}");
        assert!(v["next"].as_str().unwrap_or("").contains("delphi quote <url> \"<words>\""), "{args:?}: {v}");
        assert!(!jout.contains("hunter2"), "{args:?}: credentials leaked in JSON: {jout}");
    }
    assert_eq!(s.hits(), 0, "check quote must make zero requests");
    assert!(!home.join("library").exists(), "check quote must write nothing");
}

#[test]
fn chk_14_check_dot_slash_quote_still_checks_a_file_named_quote() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let lib = home.join("library");
    let work = temp.path().join("work");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("quote"), "---\ntitle: Quote file\n---\n\nThe harbour wall was finished in 1911.\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_delphi"))
        .current_dir(&work)
        .args(["check", "./quote", "--library", lib.to_str().unwrap()])
        .env("DELPHI_NEXT_HOME", &home)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .expect("run delphi check ./quote");
    let out = String::from_utf8_lossy(&output.stdout);
    let err = String::from_utf8_lossy(&output.stderr);
    let code = output.status.code().unwrap_or(-1);
    assert_eq!((code, err.as_ref()), (1, ""), "{out}");
    assert!(out.contains("./quote:5: CHK-5 failed"), "{out}");
    assert!(!out.contains("`check quote` is now `quote`"), "{out}");

    // Help tells the operator how to check a file named `quote`.
    let (help, _, hcode) = run_bin(&home, &["check", "--help"], &[]);
    assert_eq!(hcode, 0, "{help}");
    assert!(help.contains("./quote"), "{help}");
}

#[test]
fn chk_14_unknown_command_suggestions_distinguish_quota_and_quote_and_run_nothing() {
    let s = site(|_| html(PAGE));
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let proxy = format!("http://{}", s.addr);
    let envs = [("HTTPS_PROXY", proxy.as_str()), ("HTTP_PROXY", proxy.as_str()), ("ALL_PROXY", proxy.as_str())];
    let loopback = s.url("/tides");
    let long = "a".repeat(100_000);

    for (args, must_have, must_not_have) in [
        (&["qoute", loopback.as_str(), "the tide turns later"][..], &["did you mean `quote`?"][..], &["quota"][..]),
        (&["qouta", "--host", "copilot"][..], &["did you mean `quota`?"][..], &["quote"][..]),
        (&["quoto"][..], &["`quote`", "`quota`"][..], &[][..]),
        (&["help", "qoute"][..], &["did you mean `quote`?"][..], &["quota"][..]),
        (&["help", "qouta"][..], &["did you mean `quota`?"][..], &["quote"][..]),
        (&["no-such-command"][..], &["unknown command `no-such-command`"][..], &["did you mean"][..]),
        (&["list"][..], &["unknown command `list`"][..], &["did you mean"][..]),
        (&["updte"][..], &["did you mean `update`?", "run `delphi help update`"][..], &["run `delphi update`"][..]),
        (&["qoute\u{1b}[31m"][..], &["unknown command `qoute [31m`"][..], &["\u{1b}"][..]),
        (&[long.as_str()][..], &["unknown command `aaaa"][..], &["did you mean", long.as_str()][..]),
    ] {
        let (out, err, code) = run_bin(home, args, &envs);
        assert_eq!((code, err.as_str()), (2, ""), "{args:?}: {out}");
        for want in must_have {
            assert!(out.contains(want), "{args:?}: expected `{want}` in:\n{out}");
        }
        for forbid in must_not_have {
            assert!(!out.contains(forbid), "{args:?}: did not expect `{forbid}` in:\n{out}");
        }

        let mut jargs = args.to_vec();
        jargs.push("--json");
        let (jout, jerr, jcode) = run_bin(home, &jargs, &envs);
        assert_eq!((jcode, jerr.as_str()), (2, ""), "{args:?}: {jout}");
        let v: Value = serde_json::from_str(&jout).unwrap();
        assert_eq!((v["verdict"].as_str(), v["exit"].as_i64()), (Some("error"), Some(2)), "{args:?}: {v}");
    }
    assert_eq!(s.hits(), 0, "typing slips must never open an address");
    assert!(!home.join("library").exists(), "typing slips must write nothing");
}

#[test]
fn chk_14_host_21_command_table_wait_and_mcp_know_quote() {
    assert!(delphi_next::cli::COMMANDS.iter().any(|c| c.name == "quote"));
    let check_cmd = delphi_next::cli::COMMANDS.iter().find(|c| c.name == "check").unwrap();
    assert!(!check_cmd.usage.contains("check quote"), "{}", check_cmd.usage);
    assert!(check_cmd.summary.contains("./quote"), "{}", check_cmd.summary);
    match delphi_next::wait::speed("quote", None) {
        Some(delphi_next::wait::Speed::Slow(what, _)) => assert!(what.contains("fetching"), "{what}"),
        _ => panic!("expected quote to have Slow wait notice"),
    }
    assert!(!delphi_next::wait::SPEEDS.iter().any(|(n, _)| *n == "check quote"));
    assert!(!delphi_next::mcp::TOOL_NAMES.contains(&"quote"));
}
