//! Contract tests for `lookup <file>` (CHK-11). The registries are one stand-in on localhost, on invented papers. The tests of the binary
//! give it a proxy on localhost that refuses every connection and keeps what was asked for, so none of them leaves the machine.

use delphi_next::cli::{render, Ctx};
use delphi_next::library::{sha256_hex, Library};
use delphi_next::lookup::{run_with, Registries};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const LAST: &str = "Nothing on record is not proof that a paper is right.\n";
const SICI: &str = "10.1002/(SICI)1097-4636(1998)43:3<258::AID-X6>3.0.CO;2-K";

type Seen = Arc<Mutex<Vec<String>>>;

/// A server on localhost: every request's bytes are kept, and `answer` maps its path to a status and a body.
fn server(answer: impl Fn(&str) -> (u16, String) + Send + 'static) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Seen::default();
    let log = seen.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 16384];
            let n = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
            log.lock().unwrap().push(request);
            let (status, body) = answer(&path);
            let head_and_body = format!("HTTP/1.1 {status} X\r\nConnection: close\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            send(&mut stream, head_and_body.as_bytes());
        }
    });
    (base, seen)
}

/// All of `bytes`, in pieces. A loaded machine can be out of socket buffers for a moment (macOS: error 55); that is waited out.
fn send(stream: &mut std::net::TcpStream, bytes: &[u8]) {
    let mut rest = bytes;
    while !rest.is_empty() {
        match stream.write(&rest[..rest.len().min(32 << 10)]) {
            Ok(n) if n > 0 => rest = &rest[n..],
            Err(e) if e.raw_os_error() == Some(55) => std::thread::sleep(Duration::from_millis(5)),
            _ => return,
        }
    }
}

fn arxiv(id: &str, title: &str, versions: &[(&str, &str)]) -> String {
    let versions: String = versions.iter().enumerate().map(|(i, (day, kind))| format!("<version version=\"v{}\">\n<date>{day}</date><size>9kb</size><source_type>{kind}</source_type></version>\n", i + 1)).collect();
    format!("<?xml version=\"1.0\"?><OAI-PMH><GetRecord><record><metadata><arXivRaw><id>{id}</id>{versions}<title>{title}</title><comments>none</comments></arXivRaw></metadata></record></GetRecord></OAI-PMH>")
}

fn with_doi(id: &str, doi: &str) -> String {
    format!("{{\"uid\":\"{id}\",\"title\":\"A Paper with a DOI\",\"pubtype\":[\"Journal Article\"],\"articleids\":[{{\"idtype\":\"doi\",\"value\":\"{doi}\"}}]}}")
}

fn pubmed(id: &str) -> String {
    let record = |title: &str, refs: &str| format!("{{\"uid\":\"{id}\",\"title\":\"{title}\",\"pubtype\":[\"Journal Article\"],\"articleids\":[],\"references\":[{refs}]}}");
    match id {
        "111" => record("Tide tables of the north harbour.", "{\"refsource\":\"Tide J. 2011 Jan 2;1(1):1.\",\"reftype\":\"Comment in\",\"pmid\":901,\"note\":\"\"}"),
        "222" => record(
            "Salt in harbour bread.",
            "{\"refsource\":\"Bread J. 2012 Feb 6;3(1):4. doi: 10.5555/n1.\",\"reftype\":\"Retraction in\",\"pmid\":902,\"note\":\"\"},{\"refsource\":\"Bread J. 2011 Nov;2(1):4.\",\"reftype\":\"Expression of concern in\",\"pmid\":903,\"note\":\"\"},{\"refsource\":\"Bread J. 2010;1(1):4.\",\"reftype\":\"Erratum in\",\"pmid\":904,\"note\":\"\"}",
        ),
        "666" => record("Bread, first edition.", "{\"refsource\":\"Bread J. 2022 May 6;1(1):4.\",\"reftype\":\"Update in\",\"pmid\":667,\"note\":\"\"}"),
        "555" => with_doi("555", "10.5555/corrected"),
        "556" => with_doi("556", "10.5555/nowhere"),
        "557" => with_doi("557", "10.5555/newer"),
        "558" => with_doi("558", "10.48550/arXiv.2601.00003"),
        "559" => with_doi("559", "10.5555/clean").replace("Journal Article", "Retracted Publication"),
        _ => format!("{{\"uid\":\"{id}\",\"error\":\"cannot get document summary\"}}"),
    }
}

/// The three registries on invented papers.
fn registries(path: &str) -> (u16, String) {
    if let Some(id) = path.split("identifier=oai:arXiv.org:").nth(1) {
        let (a, b) = ("Mon, 05 Jan 2026 10:00:00 GMT", "Fri, 06 Mar 2026 10:00:00 GMT");
        return (200, match id {
            "2601.00001" => arxiv(id, "Tides &amp; Harbour  Walls", &[(a, "D")]),
            "2601.00002" => arxiv(id, "Lagging Tides in Spring", &[(a, "D"), (b, "D")]),
            "2601.00003" => arxiv(id, "A Withdrawn Tide", &[(a, "D"), (b, "I")]),
            _ => "<?xml version=\"1.0\"?><OAI-PMH><error code='idDoesNotExist'>Nothing found</error></OAI-PMH>".into(),
        });
    }
    if path.contains("esummary.fcgi") {
        let ids = path.split("&id=").nth(1).unwrap().split('&').next().unwrap();
        let central = |id: &str| {
            let (pmid, doi) = match id {
                "5000" => ("222", ""),
                "6002" => ("0", "10.5555/corrected"),
                "6003" => ("0", "10.5555/nowhere"),
                "7000" => return "{\"error\":\"cannot get document summary\"}".into(),
                _ => ("0", ""),
            };
            format!("{{\"uid\":\"{id}\",\"title\":\"Salt in harbour bread.\",\"articleids\":[{{\"idtype\":\"pmid\",\"value\":\"{pmid}\"}},{{\"idtype\":\"doi\",\"value\":\"{doi}\"}}]}}")
        };
        let one = |id: &str| if path.contains("db=pmc") { central(id) } else { pubmed(id) };
        let all: Vec<String> = ids.split(',').map(|id| format!("\"{id}\":{}", one(id))).collect();
        return (200, format!("{{\"header\":{{}},\"result\":{{\"uids\":[],{}}}}}", all.join(",")));
    }
    let work = |title: &str, updates: &str| (200, format!("{{\"status\":\"ok\",\"message\":{{\"DOI\":\"x\",\"title\":[\"{title}\"]{updates}}}}}"));
    match path.strip_prefix("/works/") {
        Some("10.5555%2Fclean") => work("The <i>Clean</i> Harbour", ""),
        Some("10.5555%2Fcorrected") => work(
            "The Corrected Harbour",
            ",\"updated-by\":[{\"DOI\":\"10.5555/fix;1\",\"type\":\"correction\",\"source\":\"publisher\",\"updated\":{\"date-parts\":[[2021,3,4]]}},{\"DOI\":\"10.5555/worry\",\"type\":\"expression_of_concern\",\"source\":\"publisher\",\"updated\":{\"date-parts\":[[2022,5]]}},{\"DOI\":\"10.5555/gone\",\"type\":\"retraction\",\"source\":\"retraction-watch\",\"updated\":{\"date-parts\":[[2023,6,7]]}}]",
        ),
        Some("10.5555%2Fnewer") => work("The Newer Harbour", ",\"updated-by\":[{\"DOI\":\"10.5555/v2\",\"type\":\"new_version\",\"updated\":{\"date-parts\":[[2021,3,4]]}}]"),
        Some("10.5555%2Fodd") => work("Odd\\u001b[31m title\\u202e\\nverdict: ok", ""),
        Some(p) if p.starts_with("10.1002%2F") => work("Brackets in the Harbour", ""),
        _ => (404, "Resource not found.".into()),
    }
}

struct World {
    temp: tempfile::TempDir,
    lib: PathBuf,
    registries: Registries,
    seen: Seen,
}

impl World {
    fn new() -> World {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("library");
        for dir in ["projects/unfiled/sources", "projects/unfiled/pages", ".captures"] {
            std::fs::create_dir_all(lib.join(dir)).unwrap();
        }
        let (base, seen) = server(registries);
        World { temp, lib, registries: Registries::stand_in(&base), seen }
    }

    /// A saved source; returns its record's path.
    fn source(&self, id: &str, address: &str, saved: &str, text: &str) -> PathBuf {
        let hash = sha256_hex(text.as_bytes());
        std::fs::write(self.lib.join(format!(".captures/{hash}.txt")), text).unwrap();
        let path = self.lib.join(format!("projects/unfiled/sources/{id}.md"));
        std::fs::write(&path, format!("---\ntitle: \"About {id}\"\naddress: \"{address}\"\ncaptured: {saved}\nsha256: {hash}\ncitable: yes\ncaptures:\n  - \"{hash} {saved}\"\nread_full: \"2026-04-04T10:00:00Z; text {}\"\n---\nA note by hand.\n", &hash[..16])).unwrap();
        path
    }

    fn file(&self, text: &str) -> PathBuf {
        let path = self.temp.path().join("a-private-file-name.md");
        std::fs::write(&path, text).unwrap();
        path
    }

    fn look(&self, text: &str) -> String {
        let (out, code) = self.look_with(text, false);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains(&format!("{LAST}verdict: ")), "the fixed line is the last before the verdict: {out}");
        out
    }

    fn look_with(&self, text: &str, json: bool) -> (String, i32) {
        let ctx = Ctx { library: Some(self.lib.clone()), repo: Some(self.temp.path().into()), args: vec![self.file(text).display().to_string()], json, ..Default::default() };
        let (out, _, code) = render(&run_with(&ctx, &self.registries), json);
        (out, code)
    }

    fn paths(&self) -> Vec<String> {
        self.seen.lock().unwrap().iter().map(|r| r.split_whitespace().nth(1).unwrap().to_string()).collect()
    }
}

fn notes(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("note: ")).collect()
}

/// The binary, with a proxy on localhost that refuses everything.
fn binary(w: &World, args: &[&str]) -> (String, i32, Vec<String>) {
    let (proxy, seen) = server(|_| (403, String::new()));
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_delphi"));
    for name in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
        cmd.env(name, &proxy);
    }
    let out = cmd.env_remove("NO_PROXY").env_remove("no_proxy").args(["--home", w.temp.path().to_str().unwrap(), "--library", w.lib.to_str().unwrap()]).args(args).current_dir(w.temp.path()).output().unwrap();
    let asked = seen.lock().unwrap().iter().map(|r| r.lines().next().unwrap_or_default().to_string()).collect();
    (String::from_utf8_lossy(&out.stdout).into_owned(), out.status.code().unwrap_or(-1), asked)
}

#[test]
fn chk_11_1_each_finding_gives_its_note_and_a_clean_paper_none() {
    let w = World::new();
    let out = w.look("Clean: https://arxiv.org/abs/2601.00001, PMID: 111 and doi:10.5555/clean.\n");
    assert!(notes(&out).is_empty(), "{out}");
    assert!(out.contains("arXiv 2601.00001; \"Tides & Harbour Walls\"; newest version v1, 2026-01-05; no note (line 1)\n"), "{out}");
    assert!(out.contains("PubMed 111; \"Tide tables of the north harbour.\"") && out.contains("Crossref 10.5555/clean; \"The Clean Harbour\""), "{out}");
    assert!(out.contains("verdict: ok: "), "{out}");

    let out = w.look("Older: https://arxiv.org/pdf/2601.00002v1.pdf\n\nGone: arXiv:2601.00003\n");
    assert_eq!(notes(&out).len(), 2, "{out}");
    assert!(out.contains("note: arXiv 2601.00002: a newer version is out: v2, 2026-03-06, https://arxiv.org/abs/2601.00002v2; this work names v1\n"), "{out}");
    assert!(out.contains("note: arXiv 2601.00003: withdrawn, 2026-03-06, https://arxiv.org/abs/2601.00003v2\n"), "{out}");
    assert!(out.contains("verdict: noted: "), "{out}");

    let out = w.look("See https://doi.org/10.5555/corrected and https://pubmed.ncbi.nlm.nih.gov/222/ here.\n");
    for note in [
        "Crossref 10.5555/corrected: a correction, 2021-03-04, https://doi.org/10.5555/fix%3B1 (from the publisher)",
        "Crossref 10.5555/corrected: an expression of concern, 2022-05, https://doi.org/10.5555/worry (from the publisher)",
        "Crossref 10.5555/corrected: withdrawn, 2023-06-07, https://doi.org/10.5555/gone (from retraction-watch)",
        "PubMed 222: withdrawn, 2012-02-06, https://pubmed.ncbi.nlm.nih.gov/902/",
        "PubMed 222: an expression of concern, 2011-11, https://pubmed.ncbi.nlm.nih.gov/903/",
        "PubMed 222: a correction, 2010, https://pubmed.ncbi.nlm.nih.gov/904/",
    ] {
        assert!(out.contains(&format!("note: {note}\n")), "{note}: {out}");
    }
    assert_eq!(notes(&out).len(), 6, "{out}");

    let out = w.look("Read [\"A History of Lighthouse Paint\"](https://doi.org/10.5555/clean) and \"Lagging tides, in spring.\" https://arxiv.org/abs/2601.00002v2.\n");
    assert_eq!(notes(&out).len(), 1, "{out}");
    assert!(out.contains("note: Crossref 10.5555/clean: this link may lead to another paper: the work says \"A History of Lighthouse Paint\", registered is \"The Clean Harbour\" (line 1)\n"), "{out}");

    let out = w.look("Unknown: arXiv:2601.99999, PMID 987654 and doi:10.5555/nowhere\n");
    assert_eq!(notes(&out).len(), 3, "{out}");
    for id in ["arXiv 2601.99999", "PubMed 987654", "Crossref 10.5555/nowhere"] {
        assert!(out.contains(&format!("note: {id}: not known there; it may be mistyped, very new or registered elsewhere\n")), "{out}");
    }
}

#[test]
fn chk_11_11_a_paper_of_pubmed_central_is_asked_about_through_pubmed_or_its_doi() {
    let w = World::new();
    let lone = |id: &str| w.source(id, &format!("https://pmc.ncbi.nlm.nih.gov/articles/{id}"), "2026-01-01T10:00:00Z", "Words.");
    let records = ["PMC6000", "PMC6002", "PMC6003", "PMC7000"].map(lone);
    let out = w.look("See https://pmc.ncbi.nlm.nih.gov/articles/PMC5000/ and PMC6000, PMC6002, PMC6003 and PMC7000.\n");
    assert!(out.contains("note: PubMed PMC5000: withdrawn, 2012-02-06, https://pubmed.ncbi.nlm.nih.gov/902/\n"), "{out}");
    assert!(out.contains("not looked up: PubMed Central knows this paper, but PubMed has no record of it, nor Crossref by a DOI: PMC6000, PMC6003\n"), "{out}");
    assert!(out.contains("note: PubMed PMC6002: withdrawn, 2023-06-07, https://doi.org/10.5555/gone (at Crossref, from retraction-watch)\n"), "{out}");
    assert!(out.contains("note: PubMed PMC7000: not known there"), "{out}");
    let [none, crossref, unknown, nowhere] = records.map(|r| std::fs::read_to_string(r).unwrap());
    for text in [none, unknown] {
        assert!(text.contains("\nlast_asked: ") && !text.contains("registry:") && !text.contains("looked_up:"), "{text}");
    }
    assert!(crossref.contains("  - \"Crossref 20") && !crossref.contains("  - \"PubMed"), "{crossref}");
    assert!(nowhere.contains(": not known\"\nlooked_up: "), "{nowhere}");
}

#[test]
fn chk_11_2_ids_and_nothing_else_are_sent() {
    let w = World::new();
    w.source("mine", "https://arxiv.org/abs/2601.00002", "2026-02-01T10:00:00Z", "Confidential saved words.");
    w.look("# Secret plan of Ada Keeper\n\nThe merger with \"Harbour Bread\" [\"Tides\"](https://arxiv.org/abs/2601.00001?token=hush#part) [s-mine].\n\nPMID: 111, doi:10.5555/clean, https://example.com/private-page\n");
    let mut paths = w.paths();
    paths.sort();
    assert_eq!(
        paths,
        [
            "/entrez/eutils/esummary.fcgi?db=pubmed&retmode=json&tool=delphi&id=111",
            "/oai?verb=GetRecord&metadataPrefix=arXivRaw&identifier=oai:arXiv.org:2601.00001",
            "/oai?verb=GetRecord&metadataPrefix=arXivRaw&identifier=oai:arXiv.org:2601.00002",
            "/works/10.5555%2Fclean",
        ]
    );
    for request in w.seen.lock().unwrap().iter() {
        let mut names: Vec<String> = request.lines().skip(1).filter_map(|l| l.split_once(':')).map(|(k, _)| k.to_lowercase()).collect();
        names.sort();
        assert_eq!(names, ["accept", "host", "user-agent"], "{request}");
        assert!(request.to_lowercase().contains(&format!("user-agent: delphi-lookup/{}\r\n", env!("CARGO_PKG_VERSION"))), "{request}");
    }
}

#[test]
fn chk_11_2_the_program_asks_the_three_registries_and_no_other_address() {
    let w = World::new();
    let file = w.file("https://arxiv.org/abs/2601.00001 PMID: 111 doi:10.5555/clean https://example.com/x\n");
    let (out, code, mut asked) = binary(&w, &["lookup", file.to_str().unwrap()]);
    asked.sort();
    asked.dedup();
    assert_eq!(asked, ["CONNECT api.crossref.org:443 HTTP/1.1", "CONNECT eutils.ncbi.nlm.nih.gov:443 HTTP/1.1", "CONNECT oaipmh.arxiv.org:443 HTTP/1.1"], "{out}");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("verdict: noted: 0 of 3 papers looked up"), "{out}");
}

#[test]
fn chk_11_3_one_registry_down_leaves_the_others_and_its_earlier_answer() {
    let mut w = World::new();
    let record = w.source("bread", "https://pubmed.ncbi.nlm.nih.gov/222", "2026-01-01T10:00:00Z", "Salt in bread.");
    let work = "Bread [s-bread]. See arXiv:2601.00003 and doi:10.5555/clean, PMID: 111.\n";
    w.look(work);
    let text = std::fs::read_to_string(&record).unwrap();
    let today = delphi_next::status::format_date(std::time::SystemTime::now());
    assert!(text.contains(&format!("\nlooked_up: {today}\n")), "{text}");
    std::fs::write(&record, text.replace(&today, "2026-03-04")).unwrap();

    w.registries.pubmed.base = "http://127.0.0.1:1".into();
    let out = w.look(work);
    assert!(out.contains("not looked up: PubMed did not answer (could not connect): 222, 111\n"), "{out}");
    assert!(out.contains("note: arXiv 2601.00003: withdrawn") && out.contains("\"The Clean Harbour\""), "{out}");
    assert!(!out.contains("not known"), "{out}");
    let kept = std::fs::read_to_string(&record).unwrap();
    assert!(kept.contains("PubMed 2026-03-04: found; withdrawn") && kept.contains("\nlooked_up: 2026-03-04\n"), "{kept}");

    let page = w.lib.join("projects/unfiled/pages/bread.md");
    std::fs::write(&page, "---\ntitle: Bread\n---\nBread [s-bread].\n").unwrap();
    let (out, code, _) = binary(&w, &["check", "sources", page.to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(out.contains("s-bread: withdrawn, 2012-02-06, https://pubmed.ncbi.nlm.nih.gov/902/ (PubMed, asked 2026-03-04)\n"), "{out}");
    assert!(out.contains("Registries: 1 of 1 source has an answer, 0 of them not known to their own registry, the oldest answer from 2026-03-04; an answer older than 30 days should be asked for again, and this one is: `delphi lookup "), "{out}");
}

#[test]
fn chk_11_3_an_answer_that_is_none_is_never_nothing_found() {
    let w = World::new();
    let big = "x".repeat(9 << 20);
    for (status, body, why) in [
        (503, "later".to_string(), "it answered with status 503"),
        (429, String::new(), "it asked to be left alone for now, status 429"),
        (302, String::new(), "it answered with status 302"),
        (404, "<html>a proxy's own page</html>".into(), "it answered with status 404"),
        (200, "<html>please sign in</html>".into(), "its answer could not be read"),
        (200, big, "its answer was too large"),
    ] {
        let mut w = World { temp: tempfile::tempdir().unwrap(), lib: w.lib.clone(), registries: w.registries.clone(), seen: w.seen.clone() };
        let (base, _) = server(move |_| (status, body.clone()));
        w.registries = Registries::stand_in(&base);
        let out = w.look("arXiv:2601.00001, PMID 111, doi:10.5555/clean\n");
        for (name, id) in [("arXiv", "2601.00001"), ("PubMed", "111"), ("Crossref", "10.5555/clean")] {
            assert!(out.contains(&format!("not looked up: {name} did not answer ({why}): {id}\n")), "{name} {why}: {out}");
        }
        assert!(notes(&out).is_empty(), "{out}");
    }
}

#[test]
fn chk_11_3_a_registry_that_hangs_is_left_after_its_limit() {
    let mut w = World::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    w.registries.crossref.base = format!("http://{}", listener.local_addr().unwrap());
    w.registries.limit = Duration::from_millis(300);
    let from = std::time::Instant::now();
    let out = w.look("doi:10.5555/a1 doi:10.5555/a2 doi:10.5555/a3 doi:10.5555/a4 arXiv:2601.00001\n");
    assert!(from.elapsed() < Duration::from_secs(5), "two in a row are enough");
    assert!(out.contains("not looked up: Crossref did not answer (timed out): 10.5555/a1, 10.5555/a2, 10.5555/a3, 10.5555/a4\n") && out.contains("newest version v1"), "{out}");
}

#[test]
fn chk_11_4_a_doi_crossref_does_not_hold_is_not_called_invented() {
    let w = World::new();
    let out = w.look("doi:10.5555/nowhere\n").to_lowercase();
    assert!(out.contains("may be mistyped, very new or registered elsewhere"), "{out}");
    for word in ["invented", "fake", "fabricated", "does not exist", "made up"] {
        assert!(!out.contains(word), "{out}");
    }
    // arXiv registers its own DOIs elsewhere: such a DOI names an arXiv paper, and arXiv is asked.
    let out = w.look("https://doi.org/10.48550/arXiv.2601.00001\n");
    assert!(notes(&out).is_empty() && out.contains("arXiv 2601.00001; "), "{out}");
    assert!(w.paths().iter().all(|p| !p.contains("48550")));
}

#[test]
fn chk_11_5_only_an_id_of_the_right_form_is_sent_and_a_doi_encoded() {
    let w = World::new();
    let out = w.look(&format!("https://arxiv.org/abs/2613.00001 arXiv:26.1 PMID: 1234567890 https://doi.org/10.5555/a%20b https://doi.org/10.x/1 https://pmc.ncbi.nlm.nih.gov/articles/PMCx1/\n\ndoi:{SICI}, and [again](https://doi.org/{SICI}) (doi: 10.5555/clean).\n"));
    assert_eq!(w.paths(), ["/works/10.1002%2F%28SICI%291097-4636%281998%2943%3A3%3C258%3A%3AAID-X6%3E3.0.CO%3B2-K", "/works/10.5555%2Fclean"], "{out}");
    for (id, form) in [("2613.00001", "an arXiv id"), ("26.1", "an arXiv id"), ("1234567890", "a PubMed id"), ("10.5555/a b", "a DOI"), ("10.x/1", "a DOI"), ("PMCx1", "a PubMed Central id")] {
        assert!(out.contains(&format!("not sent: \"{id}\" does not have the form of {form} (line 1)\n")), "{id}: {out}");
    }
    assert!(out.contains("6 sources carry no such id and cannot be looked up"), "{out}");
}

#[test]
fn chk_11_5_ids_are_read_as_people_write_them() {
    let w = World::new();
    let out = w.look(
        "- <https://doi.org/10.5555/clean>\n- https://dl.example.org/doi/full/10.5555/clean\n- [10.5555/clean](https://doi.org/10.5555/clean).\n- | 10.5555/CLEAN |\n- doi = {10.5555/clean},\n- arxiv.org/abs/2601.00001v1\n- https://arxiv.org/html/2601.00001v1/#S1\n- https://www.ncbi.nlm.nih.gov/pubmed/111\n- Not ids: 10.5/7 points, 2601.00001, https://arxiv.org/list/cs.CL/recent\n",
    );
    assert_eq!(w.paths().len(), 3, "each paper is asked about once: {out}");
    assert!(out.contains("Crossref 10.5555/clean; \"The Clean Harbour\"; no note (lines 1, 2, 3, 4, 5)\n") && out.contains("2026-01-05; no note (lines 6, 7)\n"), "{out}");
    assert!(notes(&out).is_empty(), "{out}");
}

#[test]
fn chk_11_a_source_without_an_id_is_counted() {
    let w = World::new();
    w.source("web", "https://example.com/a", "2026-01-01T10:00:00Z", "Words.");
    let out = w.look("One [s-web], two https://example.org/b and [the same](https://example.org/b).\n\n## Sources\n\n- A. Keeper, Tides, 1990.\n- A. Keeper, Walls, https://example.net/w, doi:10.5555/clean\n");
    assert!(out.contains("3 sources carry no such id and cannot be looked up (lines 1, 5)\n"), "{out}");
    let out = w.look("Nothing here.\n");
    assert!(out.contains("verdict: ok: no paper named by an id"), "{out}");
}

#[test]
fn chk_11_6_the_offline_checks_open_no_connection_and_nothing_else_starts_it() {
    let w = World::new();
    let page = w.lib.join("projects/unfiled/pages/p.md");
    w.source("tides", "https://arxiv.org/abs/2601.00002v1", "2026-01-06T10:00:00Z", "The tide lags by an hour in the spring at the harbour wall.");
    std::fs::write(&page, "---\ntitle: P\n---\nThe tide lags [s-tides], https://doi.org/10.5555/clean, PMID: 111.\n").unwrap();
    let page = page.to_str().unwrap();
    for args in [&["check", page][..], &["check", "sources", page][..]] {
        let (out, _, asked) = binary(&w, args);
        assert!(out.contains("verdict: ") && asked.is_empty(), "{asked:?} {out}");
    }
    // The same proxy sees `lookup`, so it would have seen them.
    assert!(!binary(&w, &["lookup", page]).2.is_empty());
    assert!(!delphi_next::mcp::TOOL_NAMES.contains(&"lookup"));
    let plugins = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    for e in walkdir::WalkDir::new(plugins).into_iter().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")) {
        assert!(!std::fs::read_to_string(e.path()).unwrap().contains("lookup"), "{}", e.path().display());
    }
}

#[test]
fn chk_11_7_a_later_capture_keeps_both_fields() {
    let w = World::new();
    let lib = Library::new(&w.lib);
    let address = "https://doi.org/10.5555/corrected";
    let page = w.temp.path().join("page.txt");
    let words = |n: usize| (0..60).map(|i| format!("Sentence {i} of edition {n} about the harbour and its long walls. ")).collect::<String>();
    std::fs::write(&page, words(1)).unwrap();
    let c = delphi_next::capture::capture_file(&lib, &page, Some(address), None).unwrap();
    let read = || std::fs::read_to_string(w.lib.join(&c.record)).unwrap();
    let before = read();
    w.look(&format!("{address}\n"));
    let after = read();
    let fields = |t: &str| t.lines().skip_while(|l| *l != "registry:").take_while(|l| *l != "---").map(String::from).collect::<Vec<_>>();
    let written = fields(&after);
    assert!(written.len() == 4 && written[1].contains(": found; ") && written[1].contains("withdrawn, 2023-06-07") && written[2].starts_with("looked_up: 20") && written[3].starts_with("last_asked: 20"), "{after}");
    assert_eq!(after.replace(&(written.join("\n") + "\n"), ""), before, "nothing else in it changes");
    // Asked again, the answer takes the place of the one before.
    w.look(&format!("{address}\n"));
    let timeless = |t: &str| t.lines().filter(|l| !l.starts_with("last_asked: ")).map(String::from).collect::<Vec<_>>();
    assert_eq!(timeless(&read()), timeless(&after));
    let after = read();
    let written = fields(&after);
    std::fs::write(&page, words(2)).unwrap();
    delphi_next::capture::capture_file(&lib, &page, Some(address), None).unwrap();
    let recaptured = read();
    assert!(recaptured != after && written.iter().all(|l| recaptured.contains(&format!("\n{l}\n"))), "{recaptured}");
}

#[test]
fn chk_11_7_a_failed_capture_keeps_them_too() {
    let w = World::new();
    let lib = Library::new(&w.lib);
    let address = "https://doi.org/10.5555/clean";
    let page = w.temp.path().join("page.txt");
    std::fs::write(&page, "").unwrap();
    let c = delphi_next::capture::capture_file(&lib, &page, Some(address), None).unwrap();
    assert!(c.citable.is_err());
    w.look(&format!("{address}\n"));
    delphi_next::capture::capture_file(&lib, &page, Some(address), None).unwrap();
    let text = std::fs::read_to_string(w.lib.join(&c.record)).unwrap();
    assert!(text.contains(": found\"\nlooked_up: "), "{text}");
}

#[test]
fn chk_11_8_text_saved_before_a_newer_version_gets_the_note() {
    let w = World::new();
    w.source("early", "https://arxiv.org/abs/2601.00002", "2026-03-06T09:59:59Z", "Early words.");
    let out = w.look("Said [s-early].\n");
    assert!(out.contains("note: arXiv 2601.00002: a newer version is out: v2, 2026-03-06, https://arxiv.org/abs/2601.00002v2; the text here was saved 2026-03-06, before it\n"), "{out}");
    w.source("early", "https://arxiv.org/abs/2601.00002", "2026-03-06T10:00:01Z", "Late words.");
    let out = w.look("Said [s-early].\n");
    assert!(notes(&out).is_empty(), "{out}");
    // The record's own address names a version.
    w.source("early", "https://arxiv.org/pdf/2601.00002v1", "2026-04-01T10:00:00Z", "Pinned words.");
    let out = w.look("Said [s-early].\n");
    assert!(out.contains("; the source saved here is v1\n"), "{out}");
    // Neither the work nor a record says which: the newest is given, and that is no note.
    std::fs::remove_file(w.lib.join("projects/unfiled/sources/early.md")).unwrap();
    let out = w.look("See arXiv:2601.00002.\n");
    assert!(notes(&out).is_empty() && out.contains("newest version v2, 2026-03-06"), "{out}");
}

#[test]
fn chk_11_9_what_this_one_work_says_is_not_written_and_a_quotation_is_no_title() {
    let w = World::new();
    let record = w.source("tides", "https://arxiv.org/abs/2601.00001", "2026-02-01T10:00:00Z", "At the wall, the water turns an hour late in spring.");
    let link = "https://arxiv.org/abs/2601.00001";
    let out = w.look(&format!("[\"A History of Lighthouse Paint\"]({link})\n"));
    assert!(out.contains("may lead to another paper"), "{out}");
    let text = std::fs::read_to_string(&record).unwrap();
    assert!(!text.contains("Lighthouse") && !text.contains("another paper") && text.contains(": found\"\nlooked_up: "), "{text}");

    let quiet = [
        format!("They say “the water turns an hour late” ({link})."),
        format!("[Smith et al. (2023)]({link})"),
        format!("Smith et al. (2023), {link}"),
        format!("\"Something else entirely\" is said by others, not here: {link}"),
        format!("[\"Tides and Harbour Walls\"]({link})"),
        "He says \"nothing like it was ever seen\" [s-tides].".into(),
    ];
    for line in quiet {
        let out = w.look(&format!("{line}\n"));
        assert!(notes(&out).is_empty(), "{line}: {out}");
    }
    // In a sentence such words may be a quotation, for which no more than the summary is here to look; in a list of sources they are a title.
    for line in [format!("\"A History of Lighthouse Paint,\" [PDF]({link})"), "“A History of\n  Lighthouse Paint” arXiv:2601.00001".to_string()] {
        assert!(notes(&w.look(&format!("{line}\n"))).is_empty(), "{line}");
        assert!(notes(&w.look(&format!("- {line}\n\n## Notes\n\n- {line}\n"))).is_empty(), "{line}");
        for heading in ["## Sources", "# References and notes", "**Bibliography**"] {
            assert!(w.look(&format!("{heading}\n\n- {line}\n")).contains("may lead to another paper"), "{heading} {line}");
        }
    }
    // With the full text here, words that are not in it are no quotation from it.
    w.source("full", "https://arxiv.org/pdf/2601.00001", "2026-02-01T10:00:00Z", "At the wall, the water turns an hour late in spring. The end.");
    assert!(w.look(&format!("\"A History of Lighthouse Paint,\" [PDF]({link})\n")).contains("may lead to another paper"));
}

#[test]
fn chk_11_what_a_registry_sends_is_shown_escaped() {
    let w = World::new();
    let out = w.look("doi:10.5555/odd\n");
    assert!(!out.contains('\u{1b}') && !out.contains('\u{202e}') && out.contains("\\u{001b}"), "{out:?}");
    assert_eq!(out.matches("\nverdict: ").count(), 1, "{out}");
}

#[test]
fn chk_11_a_file_that_cannot_be_read_is_exit_2() {
    let w = World::new();
    let (out, code, asked) = binary(&w, &["lookup", "nowhere.md"]);
    assert!(code == 2 && out.contains("verdict: error: cannot read nowhere.md") && asked.is_empty(), "{out}");
    assert_eq!(binary(&w, &["lookup"]).1, 2);
    let (help, code, _) = binary(&w, &["lookup", "--help"]);
    assert!(code == 0 && help.contains("Usage: delphi lookup <file>"), "{help}");
}

#[test]
fn chk_11_json_says_the_same() {
    let w = World::new();
    let (out, code) = w.look_with("arXiv:2601.00003, doi:10.5555/nowhere, https://example.com/a\n", true);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, v["verdict"].as_str(), v["without_id"].as_u64()), (0, Some("noted"), Some(1)), "{out}");
    assert_eq!(v["papers"][0]["id"], "2601.00003");
    assert_eq!(v["papers"][0]["notes"][0]["kind"], "withdrawn");
    assert_eq!(v["reminder"], LAST.trim_end());
}

#[test]
fn chk_11_1_an_older_withdrawn_arxiv_paper_is_told_by_its_empty_version() {
    let mut w = World::new();
    let old = |sizes: &[&str], comments: &str| {
        let versions: String = sizes.iter().enumerate().map(|(i, s)| format!("<version version=\"v{}\"><date>Fri, 05 Apr 1996 00:00:00 GMT</date><size>{s}</size></version>", i + 1)).collect();
        format!("<OAI-PMH><arXivRaw><id>x</id>{versions}<title>Hard Tides</title><comments>{comments}</comments></arXivRaw></OAI-PMH>")
    };
    let (base, _) = server(move |path| {
        (200, match path.rsplit(':').next().unwrap() {
            "math/9604001" => old(&["65kb", "0kb"], "This paper has been withdrawn by the authors"),
            // Many say why and not the word.
            "math/9604002" => old(&["24kb", "0kb"], "Superseded by a later paper"),
            "math/9604003" => old(&["22kb", "10kb"], "It replaces a withdrawn paper"),
            _ => old(&["0kb", "12kb"], "Put back"),
        })
    });
    w.registries = Registries::stand_in(&base);
    let out = w.look("arXiv:math/9604001, arXiv:math/9604002, arXiv:math/9604003, arXiv:math/9604004\n");
    for n in [1, 2] {
        assert!(out.contains(&format!("note: arXiv math/960400{n}: withdrawn, 1996-04-05, https://arxiv.org/abs/math/960400{n}v2\n")), "{out}");
    }
    assert_eq!(notes(&out).len(), 2, "{out}");
}

#[test]
fn chk_11_1_a_doi_that_moved_is_followed_within_crossref_only() {
    let mut w = World::new();
    let (base, seen) = moving();
    w.registries = Registries::stand_in(&base);
    let out = w.look("doi:10.5555/old doi:10.5555/away doi:10.5555/circle\n");
    assert!(out.contains("Crossref 10.5555/old; \"The Clean Harbour\"; no note"), "{out}");
    assert!(out.contains("not looked up: Crossref did not answer (it answered with status 301): 10.5555/away, 10.5555/circle\n"), "{out}");
    let paths: Vec<String> = seen.lock().unwrap().iter().map(|r| r.split_whitespace().nth(1).unwrap().to_string()).collect();
    assert_eq!(paths, ["/works/10.5555%2Fold", "/works/10.5555/clean", "/works/10.5555%2Faway", "/works/10.5555%2Fcircle", "/works/10.5555/circle"]);
}

/// Crossref's way with a DOI that has another name now.
fn moving() -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Seen::default();
    let log = seen.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 16384];
            let n = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
            log.lock().unwrap().push(request);
            let to = |place: &str| format!("HTTP/1.1 301 X\r\nConnection: close\r\nLocation: {place}\r\nContent-Length: 0\r\n\r\n");
            let answer = match path.as_str() {
                "/works/10.5555%2Fold" => to("/works/10.5555/clean"),
                "/works/10.5555%2Faway" => to("http://127.0.0.1:1/works/10.5555/clean"),
                "/works/10.5555/clean" => {
                    let body = registries("/works/10.5555%2Fclean").1;
                    format!("HTTP/1.1 200 X\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len())
                }
                _ => to("/works/10.5555/circle"),
            };
            send(&mut stream, answer.as_bytes());
        }
    });
    (base, seen)
}

#[test]
fn chk_11_1_the_title_of_the_item_before_is_not_this_ones() {
    let w = World::new();
    let (a, b) = ("https://arxiv.org/abs/2601.00001", "https://arxiv.org/abs/2601.00002");
    let (one, two) = ("\"Tides and Harbour Walls\"", "\"Lagging Tides in Spring\"");
    for text in [
        format!("- {a} {one}\n- {b} {two}\n"),
        format!("* {a} {one}\n\n* {b} {two}\n"),
        format!("{a} {one}\n{b} {two}\n"),
        format!("They call it {one}.\n\n{b} is another.\n"),
        format!("## Sources\n\n- {a} {one}; {b}\n- [one]({a}) ({one}), {b}\n- {a}, {one}; {b}\n"),
        format!("## Sources\n\n- {a}; {two} {b}\n"),
    ] {
        let out = w.look(&text);
        assert!(notes(&out).is_empty(), "{text}{out}");
    }
    let out = w.look(&format!("## Sources\n\n- {a}, {one} {b}\n"));
    assert_eq!(notes(&out).len(), 1, "a title before the second address of a line is still its own: {out}");
}

#[test]
fn chk_11_5_a_part_of_a_web_address_is_not_taken_for_a_doi() {
    let w = World::new();
    let out = w.look("https://files.corp.example/reports/10.2023/layoffs-plan.pdf\n\nhttps://files.corp.example/get?file=10.2023/layoffs-plan.pdf\n");
    assert!(w.paths().is_empty(), "{:?} {out}", w.paths());
    assert!(out.contains("2 sources carry no such id"), "{out}");
}

#[test]
fn chk_11_5_a_local_path_is_never_read_for_a_doi() {
    let w = World::new();
    let path = "clients/doi/10.2023/layoffs-plan.pdf";
    for text in [
        format!("/{path}"),
        path.into(),
        format!("[plan]({path})"),
        format!("[plan](</{path}>)"),
        format!("file:///home/ada/{path}"),
        format!("C:\\{}", path.replacen('/', "\\", 2)),
        format!("~/my {path}"),
        "[plan](10.2023/layoffs-plan.pdf)".into(),
        "see 10.2023/layoffs-plan.pdf".into(),
        "/home/ada/plans of 10.2023/layoffs-plan.DOCX".into(),
        "see 10.2023/layoffs-plan.html#top, 10.2023/a.md, 10.2023/a.xlsx, 10.2023/a.pptx, 10.2023/a.txt and 10.2023/a.csv.".into(),
        "<a href=\"10.2023/layoffs-plan.pdf\">".into(),
        "It says so [source: 10.2023/layoffs-plan.md#L1-L3].".into(),
    ] {
        let out = w.look(&format!("{text}\n"));
        assert!(w.paths().is_empty(), "{text}: {:?} {out}", w.paths());
    }
    for end in "jpg jpeg png gif svg webp tiff zip tar gz 7z json xml yaml yml toml doc xls ppt odt ods odp rtf epub tex bib py js ts rs sh sql css log mp3 mp4 mov ipynb JPG".split(' ') {
        let out = w.look(&format!("see 10.2023/photo.{end}\n"));
        assert!(w.paths().is_empty(), "{end}: {:?} {out}", w.paths());
    }
    for text in ["10.2023/layoffs plan.pdf", "`10.2023/layoffs plan of may.docx`"] {
        let out = w.look(&format!("see {text}\n"));
        assert!(w.paths().is_empty(), "{text}: {:?} {out}", w.paths());
    }
    // An id beside a file's name is still one.
    let near = World::new();
    near.look("10.5555/clean, see plan.pdf; 10.5555/fix1 plan.pdf\n");
    assert_eq!(near.paths(), ["/works/10.5555%2Fclean", "/works/10.5555%2Ffix1"]);
    // With a word or an address that says it is a DOI, it is one.
    w.look("doi:10.2023/plan.pdf https://doi.org/10.2023/other.md\n");
    assert_eq!(w.paths(), ["/works/10.2023%2Fplan.pdf", "/works/10.2023%2Fother.md"]);
}

#[test]
fn chk_11_5_what_a_site_puts_after_a_doi_is_not_sent() {
    let w = World::new();
    w.look("https://dl.example.org/doi/10.5555/clean;jsessionid=ABC123\n\nhttps://link.springer.com/article/10.5555/clean/figures/2\n\nhttps://www.example.org/doi/abs/10.5555/clean/tables/1?x=1\n\nhttps://example.org/abs?doi=10.5555/clean\n");
    assert_eq!(w.paths(), ["/works/10.5555%2Fclean"]);
}

#[test]
fn chk_11_5_every_id_of_a_list_is_asked_about() {
    let w = World::new();
    let out = w.look("PMID: 111, 222; PMIDs: 333 and 444. PMID: 31452104, 2019, 5 tables. PMID 10000001, 10000002. arXiv:2601.00001, 2601.00002v1\n");
    assert!(w.paths().iter().any(|p| p.ends_with("&id=10000001,10000002,111,222,31452104,333,444")), "{:?}", w.paths());
    assert!(out.contains("note: PubMed 222: withdrawn") && out.contains("this work names v1"), "{out}");
}

#[test]
fn chk_11_a_library_that_cannot_be_read_is_said() {
    let w = World::new();
    std::fs::create_dir_all(w.lib.join("sources")).unwrap();
    std::fs::write(w.lib.join("sources/old.md"), "---\ntitle: Old\n---\n").unwrap();
    let out = w.look("One [s-tides], two [s-tides] [c-lag].\n");
    assert!(out.contains("the library could not be read (") && out.contains("): 2 cited records were not looked up\n"), "{out}");
    assert!(out.contains("verdict: noted: no paper named by an id"), "{out}");
    let out = w.look("PMID: 111\n");
    assert!(out.contains("): nothing was written into it\n") && out.contains("verdict: noted: 1 of 1 paper looked up"), "{out}");
}

#[test]
fn chk_11_10_the_doi_pubmed_names_is_asked_about_too() {
    let w = World::new();
    let record = w.source("doi", "https://pubmed.ncbi.nlm.nih.gov/555/", "2026-01-01T10:00:00Z", "Words.");
    let out = w.look("PMID: 555, PMID: 556, PMID: 557, PMID: 558 and doi:10.5555/corrected\n");
    for note in [
        "note: PubMed 555: a correction, 2021-03-04, https://doi.org/10.5555/fix%3B1 (at Crossref, from the publisher)\n",
        "note: PubMed 558: withdrawn, 2026-03-06, https://arxiv.org/abs/2601.00003v2 (at arXiv)\n",
    ] {
        assert!(out.contains(note), "{out}");
    }
    for clean in ["PubMed 556; \"A Paper with a DOI\"; no note", "PubMed 557; \"A Paper with a DOI\"; no note"] {
        assert!(out.contains(clean), "{out}");
    }
    let mut paths = w.paths();
    let all = paths.len();
    paths.sort();
    paths.dedup();
    assert_eq!((all, paths.len()), (5, 5), "PubMed once for all, three DOIs and one arXiv id, none twice: {paths:?}");
    let text = std::fs::read_to_string(record).unwrap();
    assert!(text.contains("  - \"PubMed 20") && text.contains(": found\"\n  - \"Crossref 20"), "{text}");
}

#[test]
fn chk_11_10_a_second_registry_that_is_down_is_named() {
    let mut w = World::new();
    w.registries.crossref.base = "http://127.0.0.1:1".into();
    let out = w.look("PMID: 555\n");
    assert!(out.contains("not looked up: Crossref did not answer (could not connect): 10.5555/corrected, named by PubMed 555\n") && out.contains("verdict: noted: 1 of 1 paper looked up, nothing to note; Crossref not looked up for 1\n"), "{out}");
    assert!(out.contains("PubMed 555; \"A Paper with a DOI\"; no note from PubMed; Crossref not looked up (line 1)\n"), "{out}");
}

#[test]
fn chk_11_12_a_withdrawal_stated_only_in_the_title_the_type_or_the_comment() {
    let mut w = World::new();
    let (base, _) = server(|path| {
        if path.contains("esummary") {
            return registries(path);
        }
        if path.starts_with("/works/") {
            return (200, "{\"message\":{\"title\":[\"Retracted Article: Tides\"]}}".into());
        }
        let comment = match path.rsplit('.').next().unwrap() {
            "00001" => "12 pages. This paper has been withdrawn by the author",
            "00002" => "It replaces our withdrawn paper arXiv:2601.00001",
            // The comment of an arXiv paper of 1994 that its page marks as withdrawn and its record does not.
            "00005" => "8 pages RevTeX, Temporarily withdrawn pending additional corrections",
            "00007" => "12 pages; this work has been withdrawn due to an error",
            "00008" => "Paper has been withdrawn by the authors",
            "00009" => "Our companion paper has been withdrawn",
            "00006" => "Withdrawn from the conference; 8 pages",
            "00003" => "This paper has been withdrawn from the journal and is under review elsewhere",
            _ => "withdrawn. A mistake in section 2",
        };
        (200, arxiv("x", "Tides", &[("Mon, 05 Jan 2026 10:00:00 GMT", "D")]).replace("<comments>none", &format!("<comments>{comment}")))
    });
    w.registries = Registries::stand_in(&base);
    let out = w.look("PMID: 559, doi:10.5555/clean, arXiv:2601.00001, arXiv:2601.00002, arXiv:2601.00003, arXiv:2601.00004, arXiv:2601.00005, arXiv:2601.00006, arXiv:2601.00007, arXiv:2601.00008, arXiv:2601.00009\n");
    for note in ["PubMed 559: withdrawn, no day given, https://pubmed.ncbi.nlm.nih.gov/559/", "Crossref 10.5555/clean: withdrawn, no day given, https://doi.org/10.5555/clean", "arXiv 2601.00001: withdrawn, 2026-01-05, https://arxiv.org/abs/2601.00001v1", "arXiv 2601.00004: withdrawn, 2026-01-05, https://arxiv.org/abs/2601.00004v1", "arXiv 2601.00005: withdrawn, 2026-01-05, https://arxiv.org/abs/2601.00005v1", "arXiv 2601.00007: withdrawn, 2026-01-05, https://arxiv.org/abs/2601.00007v1", "arXiv 2601.00008: withdrawn, 2026-01-05, https://arxiv.org/abs/2601.00008v1"] {
        assert!(out.contains(&format!("note: {note}\n")), "{note}: {out}");
    }
    assert!(!out.contains("note: arXiv 2601.00002") && !out.contains("note: arXiv 2601.00003") && !out.contains("note: arXiv 2601.00006") && !out.contains("note: arXiv 2601.00009"), "{out}");
}

#[test]
fn chk_11_13_a_run_cut_off_keeps_what_it_learned_and_the_next_goes_on() {
    let mut w = World::new();
    let ids = ["2601.00001", "10.5555/clean", "2601.00002"];
    let address = |id: &str| if id.starts_with("10.") { format!("https://doi.org/{id}") } else { format!("https://arxiv.org/abs/{id}") };
    let records: Vec<PathBuf> = ids.iter().enumerate().map(|(i, id)| w.source(&format!("s{i}"), &address(id), "2026-04-01T10:00:00Z", "Words.")).collect();
    let work = "arXiv:2601.00001 doi:10.5555/clean arXiv:2601.00002\n";
    // The library as it stands at the moment the third is asked about: all that a run killed there leaves.
    let (left, kept) = (records.clone(), Arc::new(Mutex::new(Vec::new())));
    let at_third = kept.clone();
    let (base, _) = server(move |path| {
        if path.ends_with("2601.00002") {
            *at_third.lock().unwrap() = left.iter().map(|r| std::fs::read_to_string(r).unwrap()).collect();
        }
        // The registry of the second does not answer.
        if path.starts_with("/works/") { (503, String::new()) } else { registries(path) }
    });
    let whole = w.registries.clone();
    w.registries = Registries::stand_in(&base);
    w.look(work);
    let kept = kept.lock().unwrap().clone();
    assert!(kept[0].contains(": found\"\nlooked_up: ") && kept[0].contains("\nlast_asked: "), "{}", kept[0]);
    assert!(!kept[1].contains("registry:") && kept[1].contains("\nlast_asked: "), "{}", kept[1]);
    assert!(!kept[2].contains("last_asked"), "{}", kept[2]);
    for (record, text) in records.iter().zip(&kept) {
        std::fs::write(record, text).unwrap();
    }
    w.registries = whole;
    let out = w.look(work);
    assert!(w.paths()[0].ends_with("2601.00002"), "{:?}", w.paths());
    assert!(out.starts_with("arXiv 2601.00001; "), "it is printed in the order of the work: {out}");
}

#[test]
fn chk_20_8_a_source_no_registry_of_its_own_knows_is_counted_and_gives_no_note() {
    let mut w = World::new();
    w.source("found", "https://doi.org/10.5555/clean", "2026-01-01T10:00:00Z", "Words one.");
    w.source("lost", "https://doi.org/10.5555/nowhere", "2026-01-01T10:00:00Z", "Words two.");
    w.source("down", "https://pubmed.ncbi.nlm.nih.gov/111", "2026-01-01T10:00:00Z", "Words three.");
    w.registries.pubmed.base = "http://127.0.0.1:1".into();
    w.look("One [s-found] [s-lost] [s-down].\n");
    let sources = |body: &str| {
        let page = w.lib.join("projects/unfiled/pages/p.md");
        std::fs::write(&page, format!("---\ntitle: P\n---\n{body}\n")).unwrap();
        binary(&w, &["check", "sources", page.to_str().unwrap()]).0
    };
    let out = sources("One [s-found] [s-lost] [s-down].");
    assert!(out.contains("Registries: 2 of 3 sources have an answer, 1 of them not known to their own registry, the oldest answer from 20"), "{out}");
    assert!(!notes(&out).iter().any(|n| !n.contains("is the summary page")) && !out.contains("not known there"), "{out}");
    assert!(sources("One [s-down].").contains("Retractions: not looked up. Run `delphi lookup "));
}

#[test]
fn chk_11_3_asked_to_wait_once_is_no_reason_to_give_up() {
    let mut w = World::new();
    let (base, seen) = server({
        let asked = std::sync::atomic::AtomicUsize::new(0);
        move |path| if asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 { (429, String::new()) } else { registries(path) }
    });
    w.registries = Registries::stand_in(&base);
    let out = w.look("doi:10.5555/clean doi:10.5555/corrected\n");
    assert!(out.contains("2 of 2 papers looked up"), "{out}");
    assert_eq!(seen.lock().unwrap().len(), 3);
}

// ---- who may be asked (CHK-25) ----

const OWN: &str = "- address: arxiv.org\n- for: tides\n- not for: storms\n- why: it says so\n- since: 2026-01-01\n- by: Ada\n- look again: 2027-01-01\n";

/// The operator's own list, and what the next look says.
fn listed(w: &World, list: &str, text: &str) -> (String, i32) {
    std::fs::write(w.lib.join("relied-on.md"), list).unwrap();
    w.look_with(text, false)
}

const ALL: &str = "arXiv:2601.00001, PMID: 111 and doi:10.5555/clean\n";

#[test]
fn chk_11_it_says_once_what_each_asked_registry_is_relied_on_for() {
    let w = World::new();
    let out = w.look("PMID: 111, PMID: 222 and doi:10.5555/clean\n");
    assert_eq!(out.matches("PubMed is relied on for the record of a medical or life science paper").count(), 1, "{out}");
    assert_eq!(out.matches("Crossref is relied on for what is registered").count(), 1, "{out}");
    assert!(out.contains("; not for whether the paper is right, or that no notice exists\n") && !out.contains("arXiv is relied on"), "{out}");
    // The shipped list has every registry that can be asked, each whole (CHK-25, check 1).
    assert!(w.look(ALL).contains("arXiv is relied on for that a paper stands there"));
}

#[test]
fn chk_11_6_with_the_only_registry_switched_off_each_id_is_named_and_the_exit_code_is_2() {
    let w = World::new();
    let record = w.source("bread", "https://pubmed.ncbi.nlm.nih.gov/222", "2026-01-01T10:00:00Z", "Salt in bread.");
    let before = std::fs::read_to_string(&record).unwrap();
    let off = "## PUBMED\n- for: nothing\n";
    let (out, code) = listed(&w, off, "PMID: 111, PMC5000 and https://pubmed.ncbi.nlm.nih.gov/222\n");
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("not looked up: PubMed was not asked (switched off in relied-on.md, line 1): 111, PMC5000, 222\n"), "{out}");
    assert!(w.paths().is_empty(), "{:?}", w.paths());
    assert_eq!(std::fs::read_to_string(&record).unwrap(), before, "a registry that was not asked leaves no trace");
    // With another registry left for one paper of the file, the run is no failure.
    let (out, code) = listed(&w, off, ALL);
    assert_eq!((code, w.paths().len()), (0, 2), "{out}");
    // A file that names no paper is no failure either.
    assert_eq!(listed(&w, off, "https://example.com/a\n").1, 0);
}

#[test]
fn chk_11_a_second_registry_left_out_is_named() {
    let w = World::new();
    let (out, code) = listed(&w, "## Crossref\n- for: nothing\n", "PMID: 555, PMC6002\n");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("not looked up: Crossref was not asked (switched off in relied-on.md, line 1): 10.5555/corrected, named by PubMed 555\n"), "{out}");
    assert!(out.contains("not looked up: PubMed Central knows this paper, but PubMed has no record of it, and Crossref was not asked (switched off in relied-on.md, line 1): PMC6002\n"), "{out}");
    assert!(!w.paths().iter().any(|p| p.starts_with("/works/")));
}

#[test]
fn chk_25_2_an_own_entry_takes_the_shipped_ones_place_also_when_it_is_incomplete() {
    let w = World::new();
    let (out, _) = listed(&w, &format!("# Mine\n\n## arxiv\n{OWN}"), ALL);
    assert!(out.contains("arXiv is relied on for tides; not for storms\n"), "{out}");
    let (out, _) = listed(&w, &format!("## arXiv\n{}", OWN.replace("- why: it says so\n", "")), ALL);
    assert!(out.contains("arXiv was not asked (its entry in relied-on.md, line 1, has no `why`): 2601.00001\n") && out.contains("PubMed is relied on"), "{out}");
    for off in ["nothing.", "**Nothing**", "`nothing`"] {
        assert!(listed(&w, &format!("## arXiv\n- for: {off}\n"), ALL).0.contains("arXiv was not asked (switched off in relied-on.md, line 1)"), "{off}");
    }
    let (out, _) = listed(&w, &format!("### arXiv\n{OWN}"), ALL);
    assert!(out.contains("arXiv was not asked (its entry in relied-on.md, line 1, is not under a heading with two `#`): 2601.00001\n"), "{out}");
    let (out, _) = listed(&w, &format!("## arXiv\n{}", OWN.replace("2027-01-01", "next year")), ALL);
    assert!(out.contains("arXiv was not asked (its entry in relied-on.md, line 1, has a `look again` that is no day): 2601.00001\n"), "{out}");
}

#[test]
fn chk_25_8_a_registry_with_a_blocked_address_is_sent_nothing() {
    for site in ["127.0.0.1", "crossref.org", "https://API.Crossref.org./works", "Doi.org"] {
        let mut w = World::new();
        let (other, seen) = server(registries);
        // The two others stand at a name of their own, so that only Crossref's address is blocked.
        if site == "127.0.0.1" {
            for r in [&mut w.registries.arxiv, &mut w.registries.pubmed] {
                r.base = other.replace("127.0.0.1", "localhost");
            }
        }
        let own = OWN.replace("arxiv.org", "crossref.org, api.crossref.org, doi.org");
        let (out, code) = listed(&w, &format!("## Crossref\n{own}\n## Never opened\n\n- {site} it sold our list\n"), ALL);
        assert_eq!(code, 0, "{out}");
        assert!(!w.paths().iter().any(|p| p.starts_with("/works/")) && !out.contains("Crossref is relied on"), "{site}: {out}");
        assert!(out.contains("not looked up: Crossref was not asked (") && out.contains("is never opened: relied-on.md, line 12: it sold our list): 10.5555/clean\n"), "{site}: {out}");
        assert!(out.contains("2 of 3 papers looked up"), "{site}: {out}");
        drop(seen);
    }
}

#[test]
fn chk_11_3_a_redirect_to_a_blocked_site_is_no_answer() {
    let mut w = World::new();
    let record = w.source("bread", "https://doi.org/10.5555/corrected", "2026-01-01T10:00:00Z", "Salt in bread.");
    w.look("doi:10.5555/corrected\n");
    let before = std::fs::read_to_string(&record).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    w.registries.crossref.base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0u8; 16384]);
            send(&mut stream, b"HTTP/1.1 302 X\r\nConnection: close\r\nLocation: https://www.bad.example/works/1\r\nContent-Length: 0\r\n\r\n");
        }
    });
    let (out, code) = listed(&w, "### never OPENED\nbad.example\n", "arXiv:2601.00001, PMID: 111 and doi:10.5555/corrected\n");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("not looked up: Crossref did not answer (it sent on to www.bad.example, which is never opened: relied-on.md, line 2, no reason given): 10.5555/corrected\n"), "{out}");
    assert!(out.contains("2 of 3 papers looked up"), "{out}");
    let kept = |t: &str| t.lines().filter(|l| !l.starts_with("last_asked")).map(String::from).collect::<Vec<_>>();
    assert_eq!(kept(&std::fs::read_to_string(&record).unwrap()), kept(&before));
}

#[test]
fn chk_25_7_a_list_that_cannot_be_read_for_sure_stops_every_address() {
    let w = World::new();
    for (list, line) in [
        ("## Never opened\n\n- the bad one\n", "relied-on.md, line 3, names no site"),
        ("# Mine\n\n## Never open\n- bad.example it lies\n", "relied-on.md, line 4, begins with a site"),
        ("Never open\n---\nhttps://bad.example\n", "relied-on.md, line 3, begins with a site"),
        // Before the first heading, and under a bold line after a whole entry.
        ("bad.example it lies\n\n## Mine\n", "relied-on.md, line 1, begins with a site"),
        (&format!("## arXiv\n{OWN}\n**Never opened**\n- bad.example it lies\n"), "relied-on.md, line 11, begins with a site"),
        (&format!("## arXiv\n{OWN}bad.example\n"), "relied-on.md, line 9, begins with a site"),
        // Below an `address:`, a line that says more than sites is none of its own, nor is one after a gap.
        ("## Shop\n- address: shop.example\n- bad.example it lies\n", "relied-on.md, line 3, begins with a site"),
        ("## Shop\n- address: shop.example\n\nbad.example\n", "relied-on.md, line 4, begins with a site"),
        // An address that ends like a file is a site all the same.
        ("https://bad.example/index.html it lies\n", "relied-on.md, line 1, begins with a site"),
        ("## Never open\nhttps://bad.example/index.html it lies\n", "relied-on.md, line 2, begins with a site"),
        (&format!("## arXiv\n{OWN}\n**Never opened**\nbad.example/a.pdf it lies\n"), "relied-on.md, line 11, begins with a site"),
        // A site written as a heading.
        ("## Never opened\n\n### bad.example\nit lies\n", "relied-on.md, line 3, begins with a site"),
        // A line above a rule is no heading when it is a site.
        ("Never open\n===\nbad.example it lies\n---\n", "relied-on.md, line 3, begins with a site"),
    ] {
        let (out, code) = listed(&w, list, ALL);
        assert_eq!(code, 2, "{list}{out}");
        assert!(out.contains(line) && out.contains("0 of 3 papers looked up"), "{list}{out}");
    }
    assert!(w.paths().is_empty(), "{:?}", w.paths());
    // A title with a sentence under it, a refused site and a block that is no registry's stop nothing.
    let fine = "# Who I rely on\n\nWhat I use, e.g. for tides.\n\n## Not offered again\n- shop.example 2026-12-01\n\n## Never opened\n1. bad.example, it lies\n* `worse.example`\n";
    let (out, code) = listed(&w, fine, ALL);
    assert_eq!((code, w.paths().len()), (0, 3), "{out}");
    // Nor do prose with a file's name in it, an entry's text that goes on, sites under `address:`, and a rule between two parts.
    let fine = "# relied-on.md\n\nnotes.md says more about this list.\n\n## arXiv\n- address:\n  - arxiv.org\n  - export.arxiv.org\n- for: tides\n- not for: storms\n- why: its papers stand on\n  arxiv.org and nowhere else\n- since: 2026-01-01\n- by: Ada\n- look again: 2027-01-01\n\n---\n\n## Never opened\nbad.example it lies\n---\n";
    let (out, code) = listed(&w, fine, ALL);
    assert_eq!((code, w.paths().len()), (0, 6), "{out}");
    assert!(out.contains("arXiv is relied on for tides"), "{out}");
    // The line above a rule is read as what it is: a site that is blocked, and a registry switched off.
    let (out, _) = listed(&w, "## Never opened\ncrossref.org it lies\n---\n\n## PubMed\nfor: nothing\n---\n", ALL);
    assert!(out.contains("crossref.org is never opened: relied-on.md, line 2: it lies") && out.contains("PubMed was not asked (switched off in relied-on.md, line 5)"), "{out}");
    std::fs::remove_file(w.lib.join("relied-on.md")).unwrap();
    std::fs::create_dir(w.lib.join("relied-on.md")).unwrap();
    let (out, code) = w.look_with(ALL, false);
    assert!(code == 2 && out.contains("relied-on.md cannot be read"), "{out}");
}

#[test]
fn chk_25_9_a_block_in_the_older_file_holds_and_neither_file_is_changed() {
    let w = World::new();
    let old = w.lib.join(".local/operator/trusted-sources.toml");
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    let text = "[[source]]\nhost = \"crossref.org\"\nreuse = \"full\"\nblock = true\n";
    std::fs::write(&old, text).unwrap();
    for _ in 0..2 {
        let (out, code) = w.look_with(ALL, false);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("Crossref was not asked (crossref.org is never opened: .local/operator/trusted-sources.toml, line 2"), "{out}");
    }
    assert_eq!(std::fs::read_to_string(&old).unwrap(), text);
    assert_eq!(std::fs::read_dir(old.parent().unwrap()).unwrap().count(), 1, "nothing is copied");
    for (host, page) in [("b\u{fc}cher.example", "xn--bcher-kva.example"), ("B\u{dc}CHER.example.", "xn--bcher-kva.example"), ("crossref.org.", "api.crossref.org"), ("*.crossref.org", "api.crossref.org")] {
        std::fs::write(&old, text.replace("crossref.org", host)).unwrap();
        let why = delphi_next::relied_on::List::read(Some(&w.lib)).refuses(page).unwrap_or_default();
        assert!(why.starts_with(&format!("{page} is never opened: .local/operator/trusted-sources.toml, line 2")), "{host}: {why}");
    }
    assert_eq!(delphi_next::relied_on::List::read(Some(&w.lib)).refuses("crossref.org"), None, "`*.` means the subdomains alone");
    std::fs::write(&old, "[[source]\n").unwrap();
    let (out, code) = w.look_with(ALL, false);
    assert!(code == 2 && out.contains(".local/operator/trusted-sources.toml does not parse"), "{out}");
}

// ---- the licence (CAP-11, for what Crossref states) ----

#[test]
fn chk_11_7_the_licence_crossref_states_is_kept_and_a_later_capture_keeps_it() {
    let mut w = World::new();
    let answer = |licences: &'static str| server(move |_| (200, format!("{{\"message\":{{\"title\":[\"The Clean Harbour\"]{licences}}}}}")));
    let record = w.source(&delphi_next::capture::source_id("https://doi.org/10.5555/clean"), "https://doi.org/10.5555/clean", "2026-01-01T10:00:00Z", "Words.");
    let read = || std::fs::read_to_string(&record).unwrap();
    let by = "https://creativecommons.org/licenses/by/4.0/";
    let (base, _s) = answer(",\"license\":[{\"URL\":\"https://creativecommons.org/licenses/by/4.0/\",\"content-version\":\"vor\"},{\"URL\":\"https://creativecommons.org/licenses/by/4.0/\",\"content-version\":\"am\"}]");
    w.registries.crossref.base = base;
    w.look("doi:10.5555/clean\n");
    let today = delphi_next::status::format_date(std::time::SystemTime::now());
    let first = format!("licence:\n  - \"{by}\"\nlicence_from:\n  - \"Crossref\"\nlicence_seen:\n  - \"{today}\"\n");
    assert!(read().contains(&first), "{}", read());
    // Two that differ are both kept, and one no longer stated stays with its day.
    std::fs::write(&record, read().replace(&today, "2026-03-04")).unwrap();
    let (base, _s) = answer(",\"license\":[{\"URL\":\"https://publisher.example/terms\"}]");
    w.registries.crossref.base = base;
    w.look("doi:10.5555/clean\n");
    let both = format!("licence:\n  - \"{by}\"\n  - \"https://publisher.example/terms\"\nlicence_from:\n  - \"Crossref\"\n  - \"Crossref\"\nlicence_seen:\n  - \"2026-03-04\"\n  - \"{today}\"\n");
    assert!(read().contains(&both), "{}", read());
    let page = w.file("The tide at the harbour wall lags behind the moon by an hour in the spring, and the bread is baked with salt from the sea all year round.");
    let lib = Library::new(w.lib.clone());
    delphi_next::capture::capture_file(&lib, &page, Some("https://doi.org/10.5555/clean"), None).unwrap();
    assert!(read().contains(&both) && read().contains("\nlast_asked: "), "{}", read());
    // A paper that PubMed names has another id of its own.
    let other = w.source("other", "https://pubmed.ncbi.nlm.nih.gov/555", "2026-01-01T10:00:00Z", "Words.");
    w.look("PMID: 555\n");
    assert!(!std::fs::read_to_string(other).unwrap().contains("licence"));
}

#[test]
fn chk_11_3_a_record_from_arxiv_that_is_cut_off_is_no_answer() {
    let mut w = World::new();
    let whole = arxiv("x", "Tides", &[("Mon, 05 Jan 2026 10:00:00 GMT", "D")]);
    let cut = whole.split("<title>").next().unwrap().to_string();
    let (base, _s) = server(move |_| (200, cut.clone()));
    w.registries = Registries::stand_in(&base);
    let out = w.look("arXiv:2601.00001\n");
    assert!(out.contains("not looked up: arXiv did not answer (its answer could not be read): 2601.00001\n"), "{out}");
}

#[test]
fn chk_20_a_newer_version_with_an_address_of_its_own_is_told_however_late_the_text_was_saved() {
    let w = World::new();
    w.source("book", "https://doi.org/10.5555/newer", "2026-04-01T10:00:00Z", "Words one.");
    w.source("med", "https://pubmed.ncbi.nlm.nih.gov/666", "2026-04-01T10:00:00Z", "Words two.");
    let out = w.look("[s-book] and [s-med]\n");
    assert_eq!(notes(&out).len(), 2, "{out}");
    let page = w.lib.join("projects/unfiled/pages/p.md");
    std::fs::write(&page, "---\ntitle: P\n---\nOne [s-book], two [s-med].\n").unwrap();
    let out = binary(&w, &["check", "sources", page.to_str().unwrap()]).0;
    for held in ["s-book: a newer version, 2021-03-04, https://doi.org/10.5555/v2 (Crossref", "s-med: a newer version, 2022-05-06, https://pubmed.ncbi.nlm.nih.gov/667/ (PubMed"] {
        assert!(out.contains(held), "{held}: {out}");
    }
}

#[test]
fn chk_25_8_sites_on_lines_below_an_address_belong_to_it_and_a_block_on_one_holds() {
    for below in ["  crossref.org", "crossref.org", "  - crossref.org", "- crossref.org", "  doi.org, crossref.org,\n  other.example"] {
        for first in ["api.example.org", "api.example.org,", ""] {
            let w = World::new();
            let entry = format!("## Crossref\n{}", OWN.replace("arxiv.org\n", &format!("{first}\n{below}\n")));
            let (out, code) = listed(&w, &entry, ALL);
            assert!(code == 0 && out.contains("Crossref is relied on for tides"), "{entry}{out}");
            let asked = w.paths().len();
            let (out, code) = listed(&w, &format!("## Never opened\n- crossref.org it lies\n\n{entry}"), ALL);
            assert!(code == 0 && out.contains("Crossref was not asked (crossref.org is never opened: relied-on.md, line 2: it lies)"), "{entry}{out}");
            assert_eq!((asked, w.paths().len()), (3, 5), "{entry}");
        }
    }
}

// ---- beside what `capture` and `library read` write (CAP-12, LIB-25) ----

/// A page of a paper, its licence link and enough words to be cited.
fn paper_page(w: &World, licence: &str, more: &str) -> PathBuf {
    let path = w.temp.path().join("paper.html");
    let words = (0..60).map(|i| format!("<p>Sentence {i} is about the harbour and its long walls.</p>")).collect::<String>();
    std::fs::write(&path, format!("<html><head><title>Walls</title><meta name=\"citation_publisher\" content=\"Quay Press\"><link rel=license href=\"{licence}\"></head><body>{words}{more}</body></html>")).unwrap();
    path
}

fn save(w: &World, page: &Path) -> String {
    let c = delphi_next::capture::capture_file(&Library::new(&w.lib), page, Some("https://doi.org/10.5555/clean"), None).unwrap();
    std::fs::read_to_string(w.lib.join(&c.record)).unwrap()
}

/// Crossref with a licence for every paper.
fn with_licence(w: &mut World) {
    let (base, _s) = server(|_| (200, "{\"message\":{\"title\":[\"The Clean Harbour\"],\"license\":[{\"URL\":\"https://l.example/crossref\"}]}}".into()));
    w.registries.crossref.base = base;
}

#[test]
fn cap_12_a_later_capture_keeps_what_lookup_wrote_and_changes_its_own() {
    let mut w = World::new();
    with_licence(&mut w);
    save(&w, &paper_page(&w, "https://l.example/one", ""));
    w.look("doi:10.5555/clean\n");
    let id = delphi_next::capture::source_id("https://doi.org/10.5555/clean");
    let before = std::fs::read_to_string(w.lib.join(format!("projects/unfiled/sources/{id}.md"))).unwrap();
    let registry: Vec<&str> = before.lines().filter(|l| l.contains(": found") || l.starts_with("registry:") || l.starts_with("looked_up: ") || l.starts_with("last_asked: ")).collect();
    assert!(registry.len() == 4 && before.contains("licence:\n  - \"https://l.example/one\"\n  - \"https://l.example/crossref\"\n"), "{before}");
    let after = save(&w, &paper_page(&w, "https://l.example/two", "<p>And more.</p>"));
    for line in registry {
        assert_eq!(after.lines().filter(|l| *l == line).count(), 1, "{line}: {after}");
    }
    assert!(after.contains("licence:\n  - \"https://l.example/two\"\n  - \"https://l.example/crossref\"\nlicence_from:\n  - \"a licence link in the page\"\n  - \"Crossref\"\n"), "{after}");
}

#[test]
fn chk_11_lib_25_lookup_keeps_how_far_a_source_was_read_and_what_it_states() {
    let mut w = World::new();
    with_licence(&mut w);
    let page = paper_page(&w, "https://l.example/one", "");
    save(&w, &page);
    let id = delphi_next::capture::source_id("https://doi.org/10.5555/clean");
    let path = w.lib.join(format!("projects/unfiled/sources/{id}.md"));
    let (part, code, _) = binary(&w, &["library", "read", &id]);
    assert_eq!(code, 0, "{part}");
    let word = part.split_once("--next ").unwrap_or_else(|| panic!("{part}")).1.split(['`', ' ', '\n']).next().unwrap();
    assert_eq!(binary(&w, &["library", "read", &id, "--next", word]).1, 0);
    // A line of a kind this version does not know, and the operator's own words under the record.
    let written = std::fs::read_to_string(&path).unwrap().replacen("\n---\n", "\nread_aloud: \"2026-12-01; by Ada\"\n---\nA note under it.\n", 1);
    std::fs::write(&path, &written).unwrap();
    assert!(written.lines().any(|l| l.starts_with("read_full: ")), "{written}");
    let state = || binary(&w, &["library", "search", "walls"]).0.lines().filter(|l| l.contains("read")).map(String::from).collect::<Vec<_>>();
    let was = state();
    w.look("doi:10.5555/clean\n");
    let after = std::fs::read_to_string(&path).unwrap();
    for line in written.lines().filter(|l| !l.starts_with("licence")) {
        assert!(after.lines().any(|l| l == line), "{line}: {after}");
    }
    assert!(after.contains("looked_up: ") && after.contains("  - \"https://l.example/one\"\n  - \"https://l.example/crossref\"\n"), "{after}");
    assert!(was.len() == 1 && was[0].contains("in full") && was == state(), "{was:?} {:?}", state());
    // Reading on afterwards keeps what `lookup` wrote.
    binary(&w, &["library", "read", &id, "--part", "1"]);
    let last = std::fs::read_to_string(&path).unwrap();
    for line in after.lines().filter(|l| !l.starts_with("read_")) {
        assert!(last.lines().any(|l| l == line), "{line}: {last}");
    }
}

#[test]
fn chk_11_8_a_version_from_the_stamp_is_the_records_own() {
    let w = World::new();
    let path = w.source("stamped", "https://arxiv.org/pdf/2601.00002", "2026-04-01T10:00:00Z", "Stamped words.");
    assert!(notes(&w.look("Said [s-stamped].\n")).is_empty());
    let record = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, record.replacen("\ncitable:", "\npaper: \"arXiv:2601.00002v1\"\ncitable:", 1)).unwrap();
    let out = w.look("Said [s-stamped].\n");
    assert!(out.contains("; the source saved here is v1\n"), "{out}");
    assert!(std::fs::read_to_string(&path).unwrap().contains("a newer version, v2"), "in its record too");
}

#[test]
fn chk_11_a_newer_version_is_no_news_once_it_is_the_one_saved() {
    let w = World::new();
    let path = w.source("paper", "https://arxiv.org/pdf/2601.00002", "2026-02-01T10:00:00Z", "Early words.");
    w.look("Said [s-paper].\n");
    let noted = std::fs::read_to_string(&path).unwrap();
    assert!(noted.contains("a newer version, v2 2026-03-06"), "{noted}");
    let page = w.lib.join("projects/unfiled/pages/p.md");
    std::fs::write(&page, "---\ntitle: P\n---\nOne [s-paper].\n").unwrap();
    // What `capture` writes when the stamp names a version.
    let sources = |version: &str| {
        std::fs::write(&path, noted.replacen("\ncitable:", &format!("\npaper: \"arXiv:2601.00002{version}\"\ncitable:"), 1)).unwrap();
        binary(&w, &["check", "sources", page.to_str().unwrap()]).0
    };
    for (version, news) in [("", true), ("v1", true), ("v2", false), ("v3", false)] {
        let out = sources(version);
        assert_eq!(out.contains("a newer version, v2"), news, "{version}: {out}");
    }
}

#[test]
fn chk_11_a_newer_version_is_told_when_the_day_of_saving_is_not_known() {
    let w = World::new();
    let path = w.source("paper", "https://arxiv.org/pdf/2601.00002", "2026-02-01T10:00:00Z", "Early words.");
    w.look("Said [s-paper].\n");
    let noted = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, noted.replacen("captured: 2026-02-01T10:00:00Z", "captured: day unknown", 1)).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("day unknown"));
    let page = w.lib.join("projects/unfiled/pages/p.md");
    std::fs::write(&page, "---\ntitle: P\n---\nOne [s-paper].\n").unwrap();
    let out = binary(&w, &["check", "sources", page.to_str().unwrap()]).0;
    assert!(out.contains("a newer version, v2"), "{out}");
}
