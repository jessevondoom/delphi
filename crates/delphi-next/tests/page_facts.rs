//! Contract tests for what a source states about itself and its licence (CAP-11, CAP-12). Every library is temporary; the one page that is
//! fetched comes from a server in the test.

use delphi_fetch::fact_fetch::FetchPolicy;
use delphi_next::library::Library;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const WORDS: &str = "The tide in the estuary turns later than on the open coast, as the engineers at the harbour wall found in 2004.";

struct World {
    _temp: tempfile::TempDir,
    root: PathBuf,
}

impl World {
    fn new() -> World {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        for dir in ["library", "project", "outside"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        World { root, _temp: temp }
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let out = Command::new(env!("CARGO_BIN_EXE_delphi")).args(args).arg("--library").arg(self.root.join("library")).current_dir(self.root.join("project")).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").env_remove("XDG_CONFIG_HOME").output().unwrap();
        (String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr), out.status.code().unwrap_or(-1))
    }

    /// Hand over `bytes` as `name`, saved from `address`: the output and the record.
    fn capture(&self, name: &str, address: &str, bytes: &[u8], more: &[&str]) -> (String, String) {
        let file = self.root.join("outside").join(name);
        std::fs::write(&file, bytes).unwrap();
        let mut args = vec!["capture", file.to_str().unwrap(), "--address", address];
        args.extend(more);
        let (out, code) = self.run(&args);
        assert_eq!(code, 0, "{out}");
        (out, self.record(address))
    }

    fn record_path(&self, address: &str) -> PathBuf {
        self.root.join(format!("library/projects/unfiled/sources/{}.md", delphi_next::capture::source_id(address)))
    }

    fn record(&self, address: &str) -> String {
        std::fs::read_to_string(self.record_path(address)).unwrap()
    }

    fn page(&self, address: &str, head: &str, body: &str) -> (String, String) {
        self.capture("page.html", address, format!("<html lang=\"en\"><head><title>The estuary tide</title>{head}</head><body><p>{WORDS}</p>{body}</body></html>").as_bytes(), &[])
    }
}

/// A PDF of one page with these lines of words.
fn pdf(lines: &[&str]) -> Vec<u8> {
    let content: String = lines.iter().enumerate().map(|(i, l)| format!("BT /F1 12 Tf 40 {} Td ({l}) Tj ET\n", 700 - 20 * i)).collect();
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".into(),
        format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ];
    let (mut out, mut at) = ("%PDF-1.4\n".to_string(), Vec::new());
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        out.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let xref = out.len();
    out.push_str("xref\n0 6\n0000000000 65535 f \n");
    at.iter().for_each(|a| out.push_str(&format!("{a:010} 00000 n \n")));
    out.push_str(&format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"));
    out.into_bytes()
}

fn has(record: &str, line: &str) -> bool {
    record.lines().any(|l| l == line)
}

#[test]
fn cap_11_1_2_3_4_a_licence_as_stated_with_its_place_and_day() {
    let w = World::new();
    let today = delphi_next::status::format_date(std::time::SystemTime::now());
    let (out, record) = w.page("https://quay.example/a", "", "<a rel=\"license\" href=\"https://creativecommons.org/licenses/by/4.0/\">CC BY</a>");
    assert!(has(&record, "licence: \"https://creativecommons.org/licenses/by/4.0/\"") && has(&record, "licence_from: \"a licence link in the page\"") && has(&record, &format!("licence_seen: \"{today}\"")), "{record}");
    assert!(out.contains("licence: https://creativecommons.org/licenses/by/4.0/ (a licence link in the page); it may cover only part of the page\n"), "{out}");

    let (out, record) = w.page("https://quay.example/b", "", "<p>This page is under the MIT License.</p>");
    assert!(out.contains("no licence found: the text may still state one, and this does not mean free to use\n") && !record.contains("licence"), "{out}{record}");

    let (_, record) = w.page("https://arxiv.org/abs/2101.00001", "", "<div class=\"abs-license\"><a href=\"http://arxiv.org/licenses/nonexclusive-distrib/1.0/\">view license</a></div>");
    assert!(has(&record, "licence: \"http://arxiv.org/licenses/nonexclusive-distrib/1.0/\"") && has(&record, "licence_from: \"the licence link on the arXiv page\""), "{record}");

    let (_, record) = w.page("https://quay.example/c", "<meta name=\"dcterms.license\" content=\"https://a.example/two\">", "<a rel=license href=https://a.example/one>one</a>");
    assert!(record.contains("licence:\n  - \"https://a.example/two\"\n  - \"https://a.example/one\"\nlicence_from:\n") && record.matches(&format!("  - \"{today}\"")).count() == 2, "{record}");
}

#[test]
fn cap_11_5_no_second_address_is_opened() {
    let w = World::new();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let seen = hits.clone();
    std::thread::spawn(move || {
        for mut s in listener.incoming().flatten() {
            seen.fetch_add(1, Ordering::SeqCst);
            let _ = s.read(&mut [0u8; 8192]);
            let body = format!("<html><head><title>Tides</title><link rel=license href=\"http://{addr}/licence\"></head><body><p>{WORDS} {WORDS}</p></body></html>");
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes());
        }
    });
    let lib = Library::new(w.root.join("library"));
    let url = format!("http://{addr}/page");
    let got = delphi_next::capture::capture_url(&lib, &url, FetchPolicy::default().with_fixture_addrs([addr])).unwrap();
    assert!(got.stated.iter().any(|l| l.starts_with(&format!("licence: http://{addr}/licence"))), "{:?}", got.stated);
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[test]
fn cap_11_6_cap_12_8_a_later_capture_and_an_earlier_licence() {
    let w = World::new();
    let at = "https://quay.example/a";
    let link = |to: &str| format!("<link rel=license href=\"{to}\">");
    w.page(at, &link("https://l.example/one"), "");
    let day = |s: &str| s.lines().find(|l| l.starts_with("licence_seen: ")).unwrap().to_string();
    let old = w.record(at).replace(&day(&w.record(at)), "licence_seen: \"2026-01-02\"");
    std::fs::write(w.record_path(at), &old).unwrap();
    let (out, record) = w.page(at, "", "");
    assert!(has(&record, "licence: \"https://l.example/one\"") && has(&record, "licence_seen: \"2026-01-02\""), "{record}");
    assert!(out.contains("no licence found") && out.contains("the record keeps the licence seen on 2026-01-02: https://l.example/one"), "{out}");

    // What `lookup` wrote from Crossref stays beside what the page says now.
    let both = record.replace("licence: \"https://l.example/one\"", "licence:\n  - \"https://l.example/one\"\n  - \"https://l.example/crossref\"").replace("licence_from: \"a licence link in the page\"", "licence_from:\n  - \"a licence link in the page\"\n  - \"Crossref\"").replace("licence_seen: \"2026-01-02\"", "licence_seen:\n  - \"2026-01-02\"\n  - \"2026-01-03\"");
    std::fs::write(w.record_path(at), both).unwrap();
    let (out, record) = w.page(at, &link("https://l.example/two"), "");
    assert!(out.contains("the licence has changed: it was https://l.example/one on 2026-01-02, it is now https://l.example/two"), "{out}");
    assert!(record.contains("licence:\n  - \"https://l.example/two\"\n  - \"https://l.example/crossref\"\n") && record.contains("  - \"Crossref\"\n") && record.contains("  - \"2026-01-03\"\n") && !record.contains("l.example/one"), "{record}");
}

#[test]
fn cap_12_1_2_day_publisher_and_only_the_pages_own_ids() {
    let w = World::new();
    let (_, record) = w.page("https://journal.example/x", "<meta name=\"citation_publication_date\" content=\"2031/04/05\"><meta name=\"citation_publisher\" content=\"Quay Press\"><meta name=\"citation_doi\" content=\"10.1000/tide.7\"><meta name=\"citation_pmid\" content=\"99000001\">", "<p>doi:10.1000/other</p>");
    for line in ["published: \"2031-04-05\"", "publisher: \"Quay Press\"", "  - \"PMID:99000001\"", "  - \"doi:10.1000/tide.7\""] {
        assert!(has(&record, line), "{line}: {record}");
    }
    let (_, record) = w.page("https://news.example/study", "", "<p>A study (doi:10.1000/tide.7, arXiv:2101.00001v2) says so.</p><h2>References</h2><p>PMID: 99000001 https://arxiv.org/abs/2101.00002</p>");
    assert!(!["published", "publisher", "paper"].iter().any(|k| record.contains(&format!("\n{k}:"))), "{record}");
    // Two ids of one kind: neither, and both are named.
    let (out, record) = w.page("https://doi.org/10.1000/tide.8", "<meta name=\"citation_doi\" content=\"10.1000/tide.7\">", "");
    assert!(!record.contains("\npaper:") && out.contains("two different ids") && out.contains("doi:10.1000/tide.8 in the address and doi:10.1000/tide.7 in the page's tags"), "{out}{record}");
}

#[test]
fn cap_12_3_keywords_are_the_same_on_every_run() {
    let w = World::new();
    let body = "<h2>The harbour wall</h2><p>The harbour wall leans. The harbour wall was built twice. Gulls sit on the harbour wall. The estuary tide lifts it; the estuary tide drops it. The estuary tide.</p>";
    let first = w.page("https://quay.example/a", "<meta name=\"keywords\" content=\"Ports\">", body).1;
    let line = |r: &str| r.split_once("keywords:").unwrap().1.split("\nread:").next().unwrap().to_string();
    assert!(line(&first).starts_with("\n  - \"Ports\"\n  - \"harbour wall\"\n  - \"estuary\"\n  - \"tide\"\n  - \"estuary tide\""), "{first}");
    for _ in 0..3 {
        assert_eq!(line(&w.page("https://quay.example/a", "<meta name=\"keywords\" content=\"Ports\">", body).1), line(&first));
    }
}

#[test]
fn cap_12_cap_2_a_file_from_outside_the_project_gives_none_of_its_words() {
    let w = World::new();
    let text = "# Falcon layoffs\n\nThe Falcon layoffs start in May. The Falcon layoffs are not announced. Nobody speaks of the Falcon layoffs yet, and the harbour office waits for the word from the board.\n";
    let record = |file: &std::path::Path| std::fs::read_to_string(w.record_path(&format!("file://{}", file.display()))).unwrap();
    let words = |r: &str| r.contains("\nkeywords:");
    let outside = w.root.join("outside/plan.md");
    let page = format!("<html lang=\"en\"><head><title>Falcon layoffs</title></head><body><p>{}</p></body></html>", text.trim_start_matches("# Falcon layoffs"));
    std::fs::write(&outside, text).unwrap();
    std::fs::write(w.root.join("outside/plan.html"), &page).unwrap();
    // By hand, with a heading and without.
    std::fs::write(w.root.join("outside/bare.markdown"), text.trim_start_matches("# Falcon layoffs")).unwrap();
    for (name, title) in [("plan.md", "plan.md"), ("bare.markdown", "bare.markdown"), ("plan.html", "Falcon layoffs")] {
        let file = w.root.join("outside").join(name);
        assert_eq!(w.run(&["capture", file.to_str().unwrap()]).1, 0);
        assert!(!words(&record(&file)) && record(&file).contains(&format!("\ntitle: \"{title}\"\n")), "{}", record(&file));
        assert!(title != name || !record(&file).to_lowercase().contains("falcon"), "{}", record(&file));
    }
    // By the hook, which also takes away what an earlier version wrote.
    std::fs::write(w.record_path(&format!("file://{}", outside.display())), record(&outside).replacen("\n---\n", "\nkeywords:\n  - \"falcon layoffs\"\n---\n", 1)).unwrap();
    let input = format!("{{\"session_id\":\"s\",\"cwd\":{:?},\"tool_name\":\"Read\",\"tool_input\":{{\"file_path\":{outside:?}}},\"tool_response\":{{}}}}", w.root.join("project"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_delphi")).args(["capture", "--hook", "post-tool", "--host", "claude-code", "--library"]).arg(w.root.join("library")).current_dir(w.root.join("project")).env("HOME", "/nonexistent-delphi-home").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("delphi captured"), "{out:?}");
    assert!(!words(&record(&outside)) && record(&outside).contains("\ntitle: \"plan.md\"\n") && !record(&outside).to_lowercase().contains("falcon"), "{}", record(&outside));
    // A file of the project keeps them, and so does a page saved from the web.
    assert!(Command::new("git").arg("init").arg("-q").arg(w.root.join("project")).status().unwrap().success());
    let own = w.root.join("project/plan.md");
    std::fs::write(&own, text).unwrap();
    assert_eq!(w.run(&["capture", own.to_str().unwrap()]).1, 0);
    assert!(record(&own).contains("\nkeywords: \"falcon layoffs\"\n") && record(&own).contains("\ntitle: \"Falcon layoffs\"\n"), "{}", record(&own));
    assert!(w.capture("page.md", "https://news.example/plan", text.as_bytes(), &[]).1.contains("\ntitle: \"Falcon layoffs\"\n"));
    assert!(words(&w.capture("plan.html", "https://news.example/falcon", page.as_bytes(), &[]).1));
}

#[test]
fn cap_12_4_a_cut_text_says_so() {
    let w = World::new();
    let words = format!("{WORDS}\n").repeat(20);
    let i = |cut| delphi_next::page_facts::Input { address: "https://quay.example/a", name: "a", html: None, text: &words, reader: "text", own_words: true, cut };
    assert!(delphi_next::page_facts::read(&i(true)).fields.contains(&("cut", vec!["yes".into()])));
    assert!(delphi_next::page_facts::read(&i(false)).fields.is_empty());

    // A page longer than the fetch limit, through `capture` itself.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let mut s = listener.incoming().flatten().next().unwrap();
        let _ = s.read(&mut [0u8; 8192]);
        let body = format!("{WORDS}\n").repeat(200);
        let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/plain\r\n\r\n{body}").as_bytes());
    });
    let lib = Library::new(w.root.join("library"));
    let mut policy = FetchPolicy::default().with_fixture_addrs([addr]);
    policy.max_bytes = 5_000;
    let got = delphi_next::capture::capture_url(&lib, &format!("http://{addr}/long"), policy).unwrap();
    let record = std::fs::read_to_string(lib.root.join(&got.record)).unwrap();
    assert!(has(&record, "cut: yes"), "{record}");
}

#[test]
fn cap_12_5_an_original_and_every_other_line_outlive_a_later_capture() {
    let w = World::new();
    let at = "https://news.example/study";
    let page = |more: &str| format!("<html><head><title>A study</title></head><body><p>{WORDS}{more}</p></body></html>");
    let (_, record) = w.capture("a.html", at, page("").as_bytes(), &["--original", "https://doi.org/10.1000/tide.7"]);
    assert!(record.contains("original: \"https://doi.org/10.1000/tide.7\"\noriginal_from: \"the caller's word\"\n"), "{record}");
    let written = record.replacen("\n---\n", "\nregistry:\n  - \"Crossref 2026-12-01: not known\"\nlooked_up: 2026-12-01\nsummary_only: yes\nseen_by: \"a colleague\"\n---\nA note under it.\n", 1);
    std::fs::write(w.record_path(at), written).unwrap();
    let (_, record) = w.capture("a.html", at, page(" More of it.").as_bytes(), &[]);
    for line in ["original: \"https://doi.org/10.1000/tide.7\"", "  - \"Crossref 2026-12-01: not known\"", "looked_up: 2026-12-01", "summary_only: yes", "seen_by: \"a colleague\"", "A note under it."] {
        assert_eq!(record.lines().filter(|l| *l == line).count(), 1, "{line}: {record}");
    }
    // A failed attempt beside a good record keeps the original it was given, and all else.
    let empty = w.root.join("outside/empty.html");
    std::fs::write(&empty, "").unwrap();
    w.run(&["capture", empty.to_str().unwrap(), "--address", at, "--original", "https://doi.org/10.1000/tide.9"]);
    let after = w.record(at);
    assert!(after.contains("original: \"https://doi.org/10.1000/tide.9\"") && after.contains("last_attempt_failed") && after.contains("A note under it."), "{after}");
    assert_eq!(w.run(&["capture", empty.to_str().unwrap(), "--original", "a paper I saw"]).1, 2);
}

#[test]
fn cap_12_6_7_an_arxiv_version_from_the_stamp_and_two_that_differ() {
    let w = World::new();
    let paper = |stamp: &str| pdf(&[stamp, "The lag of an estuary tide", WORDS, "It is as long as arXiv:2101.00009v4 [cs.CL] says."]);
    let (out, record) = w.capture("a.pdf", "https://arxiv.org/pdf/2101.00001", &paper("arXiv:2101.00001v3  [cs.CL]  2 Aug 2023"), &[]);
    assert!(has(&record, "paper: \"arXiv:2101.00001v3\""), "{out}{record}");
    let (out, record) = w.capture("b.pdf", "https://arxiv.org/pdf/2101.00002", &paper("arXiv:2101.00003v3  [cs.CL]  2 Aug 2023"), &[]);
    assert!(has(&record, "paper: \"arXiv:2101.00002\"") && out.contains("names another paper, arXiv:2101.00003v3") && out.contains("https://arxiv.org/pdf/2101.00002v<n>"), "{out}{record}");

    let (out, record) = w.page("https://arxiv.org/abs/2101.00004v1", "", "<td class=\"tablecell arxividv\">(or <span class=\"arxivid\"><a href=\"https://arxiv.org/abs/2101.00004v2\">arXiv:2101.00004v2</a> [cs.CL]</span> for this version)</td>");
    assert!(has(&record, "paper: \"arXiv:2101.00004\"") && out.contains("v1 in the address and v2 in arXiv's page"), "{out}{record}");
    let (_, record) = w.page("https://arxiv.org/abs/2101.00005", "", "<td class=\"tablecell arxividv\">(or <a href=\"https://arxiv.org/abs/2101.00005v2\">arXiv:2101.00005v2</a> for this version)</td>");
    assert!(has(&record, "paper: \"arXiv:2101.00005v2\""), "{record}");
}

#[test]
fn cap_12_what_a_page_states_cannot_start_a_line_of_its_own() {
    let w = World::new();
    let (_, record) = w.page("https://quay.example/a", "<meta name=\"citation_publisher\" content=\"Quay&#10;citable: no&#10;read_full: x\"><link rel=license href=\"x&#10;y: z\">", "");
    assert!(has(&record, "publisher: \"Quay citable: no read_full: x\"") && has(&record, "licence: \"x y: z\"") && has(&record, "citable: yes"), "{record}");
}

#[test]
fn cap_11_cap_12_as_json_what_was_stated_is_there_too() {
    let w = World::new();
    let file = w.root.join("outside/page.html");
    std::fs::write(&file, format!("<html lang=\"en\"><head><meta name=\"citation_publisher\" content=\"The Quay\"><link rel=license href=\"https://l.example/by\"></head><body><p>{WORDS}</p></body></html>")).unwrap();
    let (out, code) = w.run(&["capture", file.to_str().unwrap(), "--address", "https://quay.example/a", "--json"]);
    let data: serde_json::Value = serde_json::from_str(&out).unwrap();
    let stated: Vec<&str> = data["stated"].as_array().unwrap_or(&Vec::new()).iter().filter_map(|l| l.as_str()).map(|l| Box::leak(l.to_string().into_boxed_str()) as &str).collect();
    assert!(code == 0 && stated.contains(&"publisher: The Quay") && stated.iter().any(|l| l.starts_with("licence: https://l.example/by")), "{out}");
}
