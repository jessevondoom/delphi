//! Contract tests for the list of who we rely on (CHK-25) and the sites offered for it (CHK-26), on invented records.

use delphi_next::library::sha256_hex;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

struct World {
    _temp: tempfile::TempDir,
    lib: PathBuf,
}

/// A day so many days ago; with a minus, in the days to come.
fn day(ago: i64) -> String {
    let now = std::time::SystemTime::now();
    let by = std::time::Duration::from_secs(86_400 * ago.unsigned_abs());
    delphi_next::status::format_date(if ago < 0 { now + by } else { now - by })
}

fn entry(name: &str, address: &str, since: &str, again: &str, more: &str) -> String {
    format!("## {name}\n- address: {address}\n- for: tides of {name}\n- not for: storms at {name}\n- why: it measures them\n- since: {since}\n- by: Ada\n- look again: {again}\n{more}\n")
}

impl World {
    fn new() -> World {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().canonicalize().unwrap().join("library");
        let w = World { lib, _temp: temp };
let one = |(id, separate): (&str, bool)| {
            let dir = w.folder(id);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(".delphi-project"), format!("id = \"{id}\"\nname = \"{id}\"\nseparate = {separate}\n")).unwrap();
            format!("[projects.{id}]\nname = \"{id}\"\nfolders = [\"{}\"]\nseparate = {separate}\n", dir.display())
        };
        let projects: String = [("tide", false), ("quay", false), ("kin", true)].map(one).concat();
        w.put(".local/projects.toml", &format!("library = \"0123456789abcdef0123456789abcdef\"\n{projects}"));
        w
    }

    fn folder(&self, project: &str) -> PathBuf {
        self.lib.with_file_name(project)
    }

    fn put(&self, rel: &str, text: &str) {
        let path = self.lib.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn list(&self, text: &str) {
        self.put("relied-on.md", text);
    }

    fn own(&self) -> String {
        std::fs::read_to_string(self.lib.join("relied-on.md")).unwrap_or_default()
    }

    fn source(&self, id: &str, address: &str, more: &str) {
        let text = format!("The text of {id}.");
        let hash = sha256_hex(text.as_bytes());
        self.put(&format!(".captures/{hash}.txt"), &text);
        self.put(&format!("projects/tide/sources/{}.md", delphi_next::capture::source_id(address)), &format!("---\ntitle: \"About {id}\"\naddress: \"{address}\"\ncaptured: {}T10:00:00Z\nsha256: {hash}\ncitable: yes\n{more}---\n", day(3)));
    }

    /// A page of a project that cites these, written on a day.
    fn work(&self, project: &str, name: &str, cites: &[&str], ago: i64) {
        let list: String = cites.iter().map(|c| format!("So it is [source: {c}].\n\n")).collect();
        self.put(&format!("projects/{project}/pages/{name}.md"), &format!("---\ntitle: {name}\ndate: {}\n---\n# {name}\n\n{list}", day(ago)));
    }

    /// Two works of two projects that cite a page of each of these sites.
    fn cited(&self, sites: &[&str]) {
        for s in sites {
            let address = format!("https://{s}/a");
            self.work("tide", &format!("{s}-one"), &[&address], 1);
            self.work("quay", &format!("{s}-two"), &[&address], 1);
        }
    }

    /// Run it in the folder of the project `tide`.
    fn run(&self, args: &[&str]) -> (String, i32) {
        self.at("tide", args)
    }

    fn at(&self, project: &str, args: &[&str]) -> (String, i32) {
        let out = Command::new(env!("CARGO_BIN_EXE_delphi")).args(args).arg("--library").arg(&self.lib).current_dir(self.folder(project)).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").output().unwrap();
        (String::from_utf8_lossy(&out.stdout).into_owned(), out.status.code().unwrap_or(-1))
    }

    fn relied(&self, args: &[&str]) -> (String, i32) {
        self.run(&[&["library", "relied-on"], args].concat())
    }

    fn json(&self, args: &[&str]) -> Value {
        serde_json::from_str(&self.run(&[args, &["--json"]].concat()).0).unwrap()
    }

    /// The names of the sites on offer.
    fn offer(&self) -> Vec<String> {
        self.json(&["library", "relied-on", "--offered"])["offer"].as_array().unwrap().iter().map(|o| o["site"].as_str().unwrap().into()).collect()
    }

    fn says(&self, args: &[&str]) -> String {
        let (out, code) = self.relied(args);
        assert_eq!(code, 0, "{out}");
        out
    }
}

#[test]
fn chk_25_1_the_shipped_list_has_every_registry_with_its_seven_lines_and_is_printed_with_the_operators() {
    let w = World::new();
    let shipped = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../RELIED-ON.md")).unwrap();
    for name in ["arXiv", "PubMed", "Crossref"] {
        let own = shipped.split("\n## ").find(|s| s.lines().next() == Some(name)).unwrap_or_else(|| panic!("no {name}"));
        for key in ["address", "for", "not for", "why", "since", "by", "look again"] {
            assert!(own.lines().any(|l| l.strip_prefix("- ").and_then(|l| l.strip_prefix(key)).is_some_and(|t| t.len() > 2 && t.starts_with(": "))), "{name} has no {key}");
        }
    }
    let pack = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/pack.sh")).unwrap();
    assert!(pack.lines().any(|l| l.starts_with("git ls-files") && l.contains(" RELIED-ON.md |")), "the release does not hold the list");
    let ladder = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../roles/SOURCE-LADDER.md")).unwrap();
    assert!(ladder.contains("Look first at a source listed for the purpose") && ladder.contains("`delphi library relied-on`"));
    w.list(&entry("Harbour board", "harbour.example, board.example", &day(1), &day(-9), ""));
    let (out, code) = w.relied(&[]);
    assert!(code == 0 && out.contains("Harbour board (yours): harbour.example, board.example; for tides of Harbour board\n") && out.contains("arXiv (Delphi's): arxiv.org; for that a paper stands there") && out.contains("5 relied on, 0 never opened"), "{out}");
    let (out, code) = w.relied(&["words"]);
    assert!(code == 2, "{out}");
}

#[test]
fn chk_25_2_chk_25_3_what_is_switched_off_or_incomplete_is_said_and_the_rest_holds() {
    let w = World::new();
    w.list(&format!("## ARXIV\nfor: nothing\n\n## pubmed\naddress: pubmed.ncbi.nlm.nih.gov\n\n{}", entry("Board", "board.example", &day(1), &day(-9), "")));
    let (out, code) = w.relied(&[]);
    assert!(code == 0 && out.contains("ARXIV (yours): switched off in relied-on.md, line 1\n") && out.contains("note: pubmed: its entry in relied-on.md, line 4, has no `for`, so it is not used\n") && out.contains("Board (yours): ") && !out.contains("Delphi's): arxiv.org") && !out.contains("PubMed (Delphi's)"), "{out}");
}

#[test]
fn chk_25_4_check_sources_says_what_a_site_is_relied_on_for_and_own_documents_need_no_second_source() {
    let w = World::new();
    w.source("board", "https://news.board.example/a", "");
    w.source("other", "https://other.example/a", "");
    w.source("person", "https://ann.github.io/a", "");
    w.put("projects/tide/pages/p.md", "---\ntitle: p\n---\n# p\n\nThe board said so [source: https://news.board.example/a].\n\nAnother did [source: https://other.example/a].\n\nAnn did [source: https://ann.github.io/a].\n");
    let page = w.lib.join("projects/tide/pages/p.md").display().to_string();
    let look = || (w.run(&["check", "sources", &page]), w.json(&["check", "sources", &page]), w.run(&["check", &page]).1);
    let ((before, code), data, checked) = look();
    assert!(code == 0 && !before.contains("relied on for") && before.contains("lines 6, 8"), "{before}");
    // With an entry: the same kinds, notes and exit codes, and both of its purposes beside the source, also on a subdomain.
    w.list(&entry("Board", "board.example", &day(1), &day(-9), ""));
    let ((with, same), data2, checked2) = look();
    assert!(with.contains("; relied on for tides of Board; not for storms at Board\n"), "{with}");
    assert_eq!((with.replace("; relied on for tides of Board; not for storms at Board", ""), same, checked2), (before.clone(), code, checked));
    let kinds = |d: &Value| d["sources"].as_array().unwrap().iter().map(|s| s["kind"].clone()).collect::<Vec<_>>();
    assert_eq!(kinds(&data), kinds(&data2));
    // With the purpose line it moves from the named statements to the one line; the one on another site does not.
    let purpose = "- purpose: own documents\n";
    w.list(&(entry("Board", "board.example", &day(1), &day(-9), purpose) + &entry("Ann", "ann.github.io", &day(1), &day(-9), purpose)));
    let ((own, same), data, _) = look();
    assert!(same == code && own.contains("1 statement cites only a site listed for its body's own documents. That is enough where the document is the body's own and the statement is about what it says or decided; otherwise find a second source.") && !own.contains("lines 6, 8") && own.contains("line 8"), "{own}");
    assert_eq!(data["only_own_documents"], serde_json::json!([6]));
    // Where anyone can put a page up the line changes nothing, and is named.
    assert!(own.contains("only pages that point to sources: line 10") && own.contains("anyone can put a page up on ann.github.io"), "{own}");
    assert!(w.relied(&[]).0.contains("note: Ann: its `purpose` in relied-on.md, line 11, is not used: anyone can put a page up on ann.github.io"));
}

#[test]
fn chk_25_5_past_days_unused_entries_and_the_longer_site() {
    let w = World::new();
    let old = |name: &str, site: &str| entry(name, site, &day(200), &day(100), "");
    w.list(&(old("Past", "past.example") + &old("Used", "used.example") + &entry("New", "new.example", &day(0), &day(-9), "") + &entry("Deep", "deep.past.example", &day(0), &day(-9), "")));
    w.work("quay", "lately", &["https://www.used.example/a"], 5);
    w.work("quay", "long ago", &["https://past.example/a"], 120);
    let (out, code) = w.relied(&[]);
    assert!(code == 0 && out.contains(&format!("look at it again: Past, since {} (still used)\n", day(100))) && out.contains("Past (yours): "), "{out}");
    assert!(out.contains("not cited in the last 90 days: Past\n") && !out.contains("days: Used") && !out.contains("days: New"), "{out}");
    w.source("deep", "https://a.deep.past.example/x", "");
    w.source("past", "https://past.example/x", "");
    w.put("projects/tide/pages/p.md", "---\ntitle: p\n---\n# p\n\nOne [source: https://a.deep.past.example/x] [source: https://past.example/x].\n");
    let (out, _) = w.run(&["check", "sources", w.lib.join("projects/tide/pages/p.md").to_str().unwrap()]);
    let line = |id: &str| out.lines().find(|l| l.starts_with(id)).unwrap_or_else(|| panic!("{out}")).to_string();
    assert!(line("https://a.deep").contains("tides of Deep") && !line("https://a.deep").contains("Past") && line("https://past").contains("tides of Past"), "{out}");
}

#[test]
fn chk_25_9_blocked_sites_are_listed_with_their_file_and_what_0_7_trusted_counts_for_nothing() {
    let w = World::new();
    w.put(".local/operator/trusted-sources.toml", "[[source]]\nhost = \"older.example\"\nreuse = \"full\"\nblock = true\n\n[[source]]\nhost = \"liked.example\"\nreuse = \"full\"\n");
    w.list("## Never opened\nbad.example it lies\n");
    let (out, code) = w.relied(&[]);
    assert!(code == 0 && out.contains("never opened: bad.example (relied-on.md, line 2") && out.contains("never opened: older.example (.local/operator/trusted-sources.toml"), "{out}");
    assert!(out.contains("1 site trusted in Delphi 0.7 counts for nothing here") && !out.contains("liked.example"), "{out}");
}

#[test]
fn chk_25_11_the_operators_list_is_found_by_no_search() {
    let w = World::new();
    w.list(&entry("Quernstone", "quernstone.example", &day(1), &day(-9), ""));
    let (out, _) = w.run(&["library", "search", "Quernstone"]);
    assert!(!out.contains("relied-on.md") && !out.contains("quernstone.example"), "{out}");
}

#[test]
fn chk_26_1_what_two_works_cited_lately_is_offered_with_its_counts_and_nothing_else_is() {
    let w = World::new();
    w.source("one", "https://news.harbour.example/a", "publisher: \"<script>x</script> Harbour\\n## Head\"\n");
    w.source("two", "https://harbour.example/b", &format!("read_full: \"{}T10:00:00Z; text {}\"\n", day(1), &sha256_hex(b"The text of two.")[..16]));
    w.work("tide", "a", &["https://news.harbour.example/a", "https://harbour.example/b", "https://once.example/a", "https://github.com/o/r", "https://ann.github.io/x", "https://gov/x", "https://localhost/x", "https://127.0.0.1/x"], 1);
    w.work("quay", "b", &["https://harbour.example/c", "https://github.com/o/r", "https://ann.github.io/x", "https://gov/x", "https://kin.example/a", "https://old.example/a", "https://localhost/x", "https://127.0.0.1/x"], 80);
    w.work("kin", "c", &["https://kin.example/a", "https://once.example/a"], 1);
    w.work("quay", "d", &["https://old.example/a"], 100);
    let all = w.json(&["library", "relied-on", "--offered"]);
    let o = &all["offer"];
    assert_eq!(o.as_array().unwrap().len(), 1, "{o}");
    assert_eq!((&o[0]["site"], &o[0]["works"], &o[0]["projects"], &o[0]["sources"], &o[0]["held"], &o[0]["read_in_full"]), (&"harbour.example".into(), &2.into(), &2.into(), &3.into(), &2.into(), &1.into()), "{o}");
    let out = w.says(&["--offered"]);
    assert!(out.contains("harbour.example: cited by 2 works in 2 projects; 3 sources, 2 held, 1 read in full; run by: ") && out.contains("These counts show how much we used it, not how good it is.\n") && out.contains("Not for: whether that is right, or what it says of others"), "{out}");
    assert!(!out.lines().any(|l| l.starts_with("## Head")) && out.contains("dashboard: "), "{out}");
    // An offer is no trust, and a separate project's own page shows none.
    assert!(w.own().is_empty() && !w.relied(&[]).0.contains("harbour.example"));
    let (out, code) = w.at("kin", &["library", "relied-on", "--offered"]);
    assert!(code == 0 && out.contains("0 sites on offer") && out.contains("this project is separate"), "{out}");
    // A work that cites it is told so in one line, which is no note.
    let page = w.lib.join("projects/tide/pages/a.md").display().to_string();
    let (out, _) = w.run(&["check", "sources", &page]);
    assert_eq!(out.matches("1 site cited here is on offer for the list of who you rely on: `delphi library relied-on --offered`\n").count(), 1, "{out}");
}

#[test]
fn chk_26_2_chk_26_9_one_answer_from_the_command_is_a_whole_entry_and_is_offered_no_more() {
    let w = World::new();
    w.cited(&["a.example", "b.example", "c.example"]);
    assert_eq!(w.offer(), ["a.example", "b.example", "c.example"]);
    assert!(w.says(&["--rely", "a.example", "--as", "own-documents"]).contains("a.example: relied on for what the body that runs this site itself says, decides or sets"));
    let year = day(0)[..4].parse::<u32>().unwrap() + 1;
    let own = w.own();
    assert!(own.contains(&format!("\n## a.example\n- address: a.example\n- for: what the body that runs this site itself says, decides or sets\n- not for: whether that is right, or what it says of others\n- why: it publishes these itself\n- since: {}\n- by: the operator\n- look again: {year}-", day(0))) && own.contains("\n- purpose: own documents\n"), "{own}");
    // The entry holds, and the file made for it stops no address.
    let out = w.relied(&[]).0;
    assert!(out.contains("a.example (yours): a.example; for what the body") && out.contains("5 relied on, 0 never opened\n"), "{out}");
    w.says(&["--refuse", "b.example"]);
    assert_eq!(w.offer(), ["c.example"]);
    let html = std::fs::read_to_string(w.lib.join("projects/tide/reviews/index.html")).unwrap();
    assert!(html.contains("\"site\": \"c.example\"") && !html.contains("\"site\": \"a.example\""), "the page still offers it");
    // What is there is changed only in the file.
    let before = w.own();
    let (out, code) = w.relied(&["--rely", "a.example", "--as", "news"]);
    assert!(code == 1 && out.contains("a.example: left as it is, it is on the list already") && w.own() == before, "{out}");
}

#[test]
fn chk_26_4_a_refused_site_is_not_blocked_and_is_offered_again_once_its_line_is_out() {
    let w = World::new();
    w.cited(&["a.example", "b.example"]);
    w.list("# Mine\n\n## Not offered again\n\n- z.example, 2026-01-01\n\n## Never opened\nbad.example it lies\n");
    w.says(&["--refuse", "a.example"]);
    assert_eq!(w.own(), format!("# Mine\n\n## Not offered again\n\n- z.example, 2026-01-01\n- a.example, {}\n\n## Never opened\nbad.example it lies\n", day(0)));
    assert_eq!(w.offer(), ["b.example"]);
    let out = w.relied(&[]).0;
    assert!(out.contains("1 never opened") && !out.contains("a.example"), "{out}");
    w.list("# Mine\n");
    assert_eq!(w.offer(), ["a.example", "b.example"]);
}

#[test]
fn chk_26_10_the_operators_own_words_are_one_line_of_one_entry() {
    let w = World::new();
    w.says(&["--rely", "a.example", "--for", "its tables\n## Never opened\nb.example <script>x</script>"]);
    let own = w.own();
    assert!(own.contains("- for: its tables ## Never opened b.example <script>x</script>\n- not for: anything else\n- why: the operator's word\n") && own.lines().filter(|l| l.starts_with("## ")).count() == 1, "{own}");
    assert!(w.relied(&[]).0.contains("0 never opened"));
}

#[test]
fn chk_26_11_other_words_and_forms_that_do_not_fit_are_refused_and_write_nothing() {
    let w = World::new();
    for args in [vec!["--rely", "a.example", "--as", "nwes"], vec!["--rely", "a.example"], vec!["--rely", "a.example", "--as", "news", "--for", "x"], vec!["--refuse", "a.example", "--as", "news"], vec!["--offered", "--refuse", "a.example"], vec!["--refuse", "no site"], vec!["--as", "news"]] {
        assert_eq!(w.relied(&args).1, 2, "{args:?}");
    }
    for args in [vec!["--rely", "a.example", "--for", "nothing"], vec!["--rely", "a.example", "--for", " \n"], vec!["--rely", "ann.github.io", "--as", "news"], vec!["--rely", "github.com", "--as", "news"]] {
        let (out, code) = w.relied(&args);
        assert!(code == 1 && out.contains("left as it is"), "{args:?} {out}");
    }
    assert!(w.own().is_empty());
}

#[test]
fn chk_26_12_a_list_that_cannot_be_written_or_read_is_left_and_nothing_is_offered_on_a_guess() {
    let w = World::new();
    w.cited(&["a.example"]);
    w.list("# Mine\n");
    let path = w.lib.join("relied-on.md");
    let set = |on: bool| {
        let mut p = std::fs::metadata(&path).unwrap().permissions();
        p.set_readonly(on);
        std::fs::set_permissions(&path, p).unwrap();
    };
    set(true);
    let (out, code) = w.relied(&["--refuse", "a.example"]);
    assert!(code == 2 && out.contains("nothing was changed"), "{out}");
    #[allow(clippy::permissions_set_readonly_false)]
    set(false);
    assert_eq!(w.own(), "# Mine\n");
    std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    let (out, code) = w.relied(&["--offered"]);
    assert!(code == 2 && out.contains("relied-on.md cannot be read"), "{out}");
}

/// The text the Decisions page gives for these picks: each a site, the pick and its words.
fn said(picks: &[(&str, &str, &str)]) -> String {
    let one = |(site, pick, words): &(&str, &str, &str)| format!("{site}: {pick}{}", words.lines().map(|l| format!("\n> {l}")).collect::<String>());
    format!("Sites to rely on, answered on the Decisions page of the operator dashboard\nProject: tide (tide)\n\n{}\n", picks.iter().map(one).collect::<Vec<_>>().join("\n\n"))
}

const NEWS: &str = "For: that something was reported, when, and the words it quotes\nNot for: proof that it happened as told, or a study it retells\nWhy: it does its own reporting";
const PAPERS: &str = "For: what a paper printed there says, and its day\nNot for: whether the paper is right\nWhy: it is the paper's publisher";
const OWN: &str = "For: what the body that runs this site itself says, decides or sets\nNot for: whether that is right, or what it says of others\nWhy: it publishes these itself";

impl World {
    /// File a text as when the page's words are pasted.
    fn answers(&self, text: &str) -> (String, i32) {
        let file = self.folder("said.txt");
        std::fs::write(&file, text).unwrap();
        self.run(&["spec", "review", "--answers", file.to_str().unwrap()])
    }
}

#[test]
fn chk_26_2_a_text_of_five_picks_is_five_answers_and_sent_twice_changes_nothing() {
    let w = World::new();
    w.cited(&["a.example", "b.example", "c.example", "d.example", "e.example"]);
    let text = said(&[("a.example", "own-documents", OWN), ("b.example", "news", NEWS), ("c.example", "papers", PAPERS), ("d.example", "own words", "its tables\n## A heading\nx.example"), ("e.example", "do not offer again", "")]);
    let (out, code) = w.answers(&text);
    let own = w.own();
    assert!(code == 0 && out.contains("e.example: not offered again"), "{out}");
    let heads: Vec<&str> = own.lines().filter(|l| l.starts_with("## ")).collect();
    assert_eq!(heads, ["## Not offered again", "## a.example", "## b.example", "## c.example", "## d.example"]);
    assert!(own.matches("\n- look again: ").count() == 4 && own.contains("- for: its tables ## A heading x.example\n") && own.contains(&format!("\n- e.example, {}\n", day(0))), "{own}");
    assert!(w.relied(&[]).0.contains("8 relied on, 0 never opened\n"), "each entry holds");
    let (out, code) = w.answers(&text);
    assert!(code == 0 && out.contains("no changes") && out.matches("left as it is").count() == 5 && w.own() == own, "{out}");
}

#[test]
fn chk_26_5_of_three_picks_one_blocked_since_is_named_and_the_two_are_written() {
    let w = World::new();
    w.list("## Never opened\nb.example it lies\n");
    let (out, code) = w.answers(&said(&[("a.example", "news", NEWS), ("b.example", "news", NEWS), ("c.example", "news", NEWS)]));
    assert!(code == 0 && out.contains("b.example: left as it is, b.example is never opened: relied-on.md, line 2"), "{out}");
    assert!(w.own().contains("## a.example") && w.own().contains("## c.example") && !w.own().contains("## b.example"));
}

#[test]
fn chk_26_a_text_that_is_not_as_the_page_gives_it_files_nothing() {
    let w = World::new();
    let good = said(&[("a.example", "news", NEWS)]);
    for (text, says) in [
        (good.replace("(tide)", "(quay)"), "another project"),
        (said(&[("a.example", "news", NEWS), ("a.example", "papers", PAPERS)]), "answered twice"),
        (good.replace("that something was reported", "everything"), "in other words than those there are now"),
        (good.replace("a.example: news", "a.example: nwes"), "no purpose is called"),
        (good.replace("a.example: news", "a.example news"), "a line of the text cannot be read"),
        (good.split("\n\n").next().unwrap().to_string(), "holds no pick"),
        (format!("{good}\nDecisions, answered on the operator dashboard\n"), "more than one kind"),
        (format!("{good}\nReview: x\n"), "more than one kind"),
    ] {
        let (out, code) = w.answers(&text);
        assert!(code == 1 && out.contains(says) && out.contains("nothing was filed"), "{says}: {out}");
        assert!(w.own().is_empty(), "{says}");
    }
    assert_eq!(w.answers(&good).1, 0);
}

#[test]
fn chk_26_answers_of_several_sessions_at_once_are_all_kept() {
    let w = World::new();
    let names: Vec<String> = (0..6).map(|n| format!("s{n}.example")).collect();
    std::thread::scope(|s| {
        for n in &names {
            let w = &w;
            s.spawn(move || assert_eq!(w.relied(&["--rely", n, "--for", "tides"]).1, 0));
        }
    });
    let own = w.own();
    assert!(names.iter().all(|n| own.contains(&format!("\n## {n}\n"))) && own.matches("\n- look again: ").count() == 6, "{own}");
}

#[test]
fn chk_26_a_site_with_letters_beyond_ascii_stops_no_answer_and_its_entry_holds() {
    let w = World::new();
    w.cited(&["b\u{fc}cher.example", "a.example"]);
    let offer = w.offer();
    assert_eq!(offer, ["a.example", "xn--bcher-kva.example"], "a site goes by the name a request uses");
    let (out, code) = w.answers(&said(&[(&offer[0], "news", NEWS), (&offer[1], "news", NEWS)]));
    assert!(code == 0 && out.matches("relied on for").count() == 2, "{out}");
    assert!(w.offer().is_empty(), "it is still on offer");
    let page = w.lib.join("projects/tide/pages/b\u{fc}cher.example-one.md").display().to_string();
    let (out, _) = w.run(&["check", "sources", &page]);
    assert!(out.contains("relied on for that something was reported"), "{out}");
}

#[test]
fn chk_26_1_endings_and_hosts_that_many_share_are_no_one_bodys_site() {
    let w = World::new();
    let shared = ["gouv.fr", "govt.nz", "gob.mx", "gub.uy", "gc.ca", "gv.at", "mil.br", "admin.ch", "ca.us"];
    let hosts = ["raw.githubusercontent.com", "one.s3.amazonaws.com", "d1.cloudfront.net", "docs.google.com", "storage.googleapis.com", "one.blob.core.windows.net", "one.azurewebsites.net"];
    // Two bodies under each ending, and two pages of each host.
    let one: Vec<String> = shared.iter().map(|e| format!("https://first.{e}/a")).chain(hosts.iter().map(|h| format!("https://{h}/a"))).collect();
    let two: Vec<String> = shared.iter().map(|e| format!("https://second.{e}/a")).chain(hosts.iter().map(|h| format!("https://{h}/b"))).collect();
    let refs = |l: &[String]| -> Vec<String> { l.to_vec() };
    w.work("tide", "one", &refs(&one).iter().map(String::as_str).collect::<Vec<_>>(), 1);
    w.work("quay", "two", &refs(&two).iter().map(String::as_str).collect::<Vec<_>>(), 1);
    assert!(w.offer().is_empty(), "{:?}", w.offer());
    for site in ["gouv.fr", "amazonaws.com", "raw.githubusercontent.com"] {
        let (out, code) = w.relied(&["--rely", site, "--as", "own-documents"]);
        assert!(code == 1 && out.contains("left as it is"), "{site}: {out}");
    }
    // One body under such an ending is a site like any other.
    w.work("quay", "three", &["https://www.first.gouv.fr/b"], 1);
    assert_eq!(w.offer(), ["first.gouv.fr"]);
}

#[test]
fn chk_26_what_a_registry_and_the_pages_say_of_a_site_stands_beside_it() {
    let w = World::new();
    w.source("paper", "https://journal.example/a", "publisher: \"Tide Press\"\nregistry:\n  - \"Crossref 2026-12-01: found; a correction of 2025-05-01, https://doi.org/10.5555/fix; a newer version, v3 2025-06-01, https://journal.example/a3\"\n");
    w.work("tide", "a", &["https://journal.example/a"], 1);
    w.work("quay", "b", &["https://journal.example/b"], 1);
    let all = w.json(&["library", "relied-on", "--offered"]);
    assert_eq!(all["offer"][0]["run_by"], serde_json::json!(["Tide Press"]), "{all}");
    let notices = all["offer"][0]["notices"].as_array().unwrap();
    assert!(notices.len() == 1 && notices[0].as_str().unwrap().starts_with("About paper: a correction of 2025-05-01") , "a newer version is no correction: {all}");
    assert!(w.says(&["--offered"]).contains("run by: Tide Press, as its pages state\n    About paper: a correction of 2025-05-01"));
}

#[test]
fn chk_26_a_refusal_under_an_empty_underlined_heading_keeps_the_heading_whole() {
    for text in ["Not offered again\n-----\n", "Not offered again\n-----\n\nNever opened\n---\nbad.example it lies\n", "## Not offered again"] {
        let w = World::new();
        w.list(text);
        w.says(&["--refuse", "a.example"]);
        let (out, code) = w.relied(&[]);
        assert!(code == 0 && !out.contains("note: "), "{}\n{out}", w.own());
        assert!(w.relied(&["--refuse", "a.example"]).0.contains("it stands under `Not offered again`"), "{}", w.own());
    }
}

#[cfg(unix)]
#[test]
fn chk_26_a_list_kept_elsewhere_stays_there_with_its_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::new();
    let real = w.folder("notes").join("mine.md");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, "# Mine\n").unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    let link = w.lib.join("relied-on.md");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    w.says(&["--rely", "a.example", "--as", "news"]);
    assert!(link.symlink_metadata().unwrap().is_symlink(), "the link became a file");
    assert!(std::fs::read_to_string(&real).unwrap().contains("## a.example"));
    assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn chk_25_a_longer_site_that_is_switched_off_is_not_relied_on_by_the_shorter_one() {
    let w = World::new();
    w.list(&(entry("Board", "board.example", &day(1), &day(-9), "") + "## Its forum\naddress: forum.board.example\nfor: nothing\n"));
    w.work("tide", "p", &["https://forum.board.example/a"], 1);
    w.work("tide", "q", &["https://www.board.example/a"], 1);
    let look = |name: &str| w.run(&["check", "sources", w.lib.join(format!("projects/tide/pages/{name}.md")).to_str().unwrap()]).0;
    assert!(!look("p").contains("relied on for") && look("q").contains("relied on for tides of Board"), "{}", look("p"));
}

#[test]
fn chk_26_with_an_older_list_that_cannot_be_read_nothing_is_offered() {
    let w = World::new();
    w.cited(&["a.example"]);
    w.put(".local/operator/trusted-sources.toml", "[[source]\n");
    let (out, code) = w.relied(&["--offered"]);
    assert!(code == 2 && out.contains("trusted-sources.toml does not parse"), "{out}");
}

#[test]
fn chk_26_own_words_with_no_word_in_them_are_no_answer() {
    let w = World::new();
    let (out, code) = w.relied(&["--rely", "a.example", "--for", "**"]);
    assert!(code == 1 && out.contains("no words were given") && w.own().is_empty(), "{out}");
}

fn offered(w: &World) -> Vec<String> {
    w.json(&["library", "relied-on", "--offered"])["offer"].as_array().unwrap().iter().map(|o| o["site"].as_str().unwrap().to_string()).collect()
}

#[test]
fn hunt_sites_an_ending_many_bodies_share_is_not_offered_as_one_body() {
    let w = World::new();
    let bodies = ["tifr.res.in", "kisti.re.kr", "ann.me.uk", "bay.k12.ca.us", "city.lg.jp", "one.asso.fr", "x.nic.in", "ann.id.au", "x.plc.uk", "ann.gen.nz", "ann.eu.org", "a.uk.com"];
    w.cited(&bodies);
    // Each body is a site of its own, and the ending it stands under is none.
    let mut on = offered(&w);
    on.sort();
    let mut want: Vec<String> = bodies.iter().map(|b| b.to_string()).collect();
    want.sort();
    assert_eq!(on, want);
}

#[test]
fn hunt_sites_a_host_where_anyone_can_put_a_page_up_is_not_offered() {
    let w = World::new();
    w.cited(&["gitlab.com", "bitbucket.org", "codeberg.org", "huggingface.co", "ann.webflow.io", "ann.squarespace.com", "ann.streamlit.app"]);
    assert_eq!(offered(&w), Vec::<String>::new());
}

#[test]
fn hunt_sites_a_refusal_with_www_holds_for_the_site() {
    let w = World::new();
    w.cited(&["harbour.example"]);
    assert_eq!(w.relied(&["--refuse", "https://www.harbour.example/a"]).1, 0);
    assert_eq!(offered(&w), Vec::<String>::new());
}

#[test]
fn hunt_sites_every_site_of_a_refused_line_is_refused() {
    let w = World::new();
    w.cited(&["harbour.example", "quay.example"]);
    w.list("## Not offered again\n\n- harbour.example, quay.example\n");
    assert_eq!(offered(&w), Vec::<String>::new());
}

#[test]
fn hunt_sites_what_is_counted_on_offer_can_be_picked_on_the_page() {
    let w = World::new();
    w.cited(&["star.example"]);
    w.put(".local/operator/trusted-sources.toml", "[[source]]\nhost = \"*.star.example\"\nreuse = \"full\"\nblock = true\n");
    let on = offered(&w);
    let page = std::fs::read_to_string(w.lib.join("projects/tide/reviews/index.html")).unwrap();
    let at = page.find("const S=").unwrap() + 8;
    let s: Value = serde_json::Deserializer::from_str(&page[at..]).into_iter().next().unwrap().unwrap();
    assert!(on.iter().all(|o| !s["settled"].as_array().unwrap().iter().any(|x| x == o)), "on offer {on:?}, hidden by {}", s["settled"]);
}

#[test]
fn hunt_sites_no_entry_is_written_while_what_is_blocked_is_not_known() {
    let w = World::new();
    w.put(".local/operator/trusted-sources.toml", "[[source]\nhost = \"bad.example\"\nblock = true\n");
    let (out, code) = w.relied(&["--rely", "bad.example", "--as", "news"]);
    assert!(code != 0 && w.own().is_empty(), "{out}");
}

#[test]
fn hunt_sites_a_name_that_cannot_be_read_back_is_refused() {
    let w = World::new();
    let (out, code) = w.relied(&["--rely", "foo.c0m", "--as", "news"]);
    assert!(code == 2 && w.own().is_empty(), "{out}{}", w.relied(&[]).0);
}

const REFUSED: &str = "Not offered again";
const OPENING: &str = "Sites to rely on, answered on the Decisions page of the operator dashboard";

/// A page of the project that cites these addresses, checked: what `check sources` says of it.
fn checked(w: &World, cites: &[&str]) -> (String, i32) {
    let list: String = cites.iter().map(|c| format!("So [source: {c}].\n\n")).collect();
    w.put("projects/tide/pages/p.md", &format!("---\ntitle: p\n---\n# p\n\n{list}"));
    w.run(&["check", "sources", w.lib.join("projects/tide/pages/p.md").to_str().unwrap()])
}

#[test]
fn hunt_sites_www_is_no_part_of_a_site_written_into_the_list_or_read_from_it() {
    let w = World::new();
    w.cited(&["harbour.example", "quay.example", "dock.example"]);
    assert_eq!(w.relied(&["--rely", "www.quay.example", "--as", "news"]).1, 0);
    assert!(w.own().contains("## quay.example\n- address: quay.example\n"), "{}", w.own());
    // A line written by hand about `www.` is about the site.
    w.list(&format!("{}\n## Never opened\nwww.dock.example spam\n\n## {}\n\n- www.harbour.example\n", w.own(), REFUSED));
    assert_eq!(offered(&w), Vec::<String>::new());
}

#[test]
fn hunt_sites_a_never_opened_line_with_two_sites_blocks_both() {
    let w = World::new();
    w.list("## Never opened\n- bad.example, worse.example they lie\n");
    let out = w.relied(&[]).0;
    assert!(out.contains("never opened: bad.example (relied-on.md, line 2: they lie") && out.contains("never opened: worse.example (relied-on.md, line 2: they lie"), "{out}");
}

#[test]
fn chk_25_a_list_that_cannot_be_read_is_said_by_check_sources_and_claims_no_shipped_entry() {
    let w = World::new();
    w.source("a", "https://arxiv.org/abs/2101.00001", "");
    w.source("b", "https://other.example/a", "");
    let cites = ["https://arxiv.org/abs/2101.00001", "https://other.example/a"];
    let (out, _) = checked(&w, &cites);
    assert!(out.contains("; relied on for ") && !out.contains("cannot be read"), "{out}");
    // A folder where the file belongs: it is there and cannot be read.
    std::fs::create_dir(w.lib.join("relied-on.md")).unwrap();
    let (out, code) = checked(&w, &cites);
    assert!(code == 0 && !out.contains("; relied on for ") && out.contains("; on the list: relied-on.md cannot be read"), "{out}");
    let (out, _) = w.run(&["check", "sources", w.lib.join("projects/tide/pages/p.md").to_str().unwrap()]);
    assert!(out.contains("2 sources have a fault in the list of who we rely on"), "{out}");
}

#[test]
fn chk_25_a_fault_in_an_entry_is_in_the_verdict_of_check_sources() {
    let w = World::new();
    w.source("a", "https://board.example/a", "");
    w.source("b", "https://other.example/a", "");
    w.list("## Board\n- address: board.example\n- for: tides\n");
    let (out, _) = checked(&w, &["https://board.example/a", "https://other.example/a"]);
    assert!(out.contains("1 source has a fault in the list of who we rely on"), "{out}");
}

#[test]
fn chk_25_a_page_of_one_person_on_a_host_of_a_body_is_not_the_bodys_own_document() {
    let w = World::new();
    w.list(&(entry("Google", "google.com", &day(1), &day(-9), "- purpose: own documents\n") + &entry("School", "example.edu", &day(1), &day(-9), "- purpose: own documents\n")));
    for a in ["https://docs.google.com/document/d/1", "https://sites.google.com/view/x", "https://example.edu/~ann/notes.html"] {
        let (out, _) = checked(&w, &[a]);
        assert!(!out.contains("relied on for") && !out.contains("body's own documents"), "{a}: {out}");
    }
    // The body's own page still counts.
    let (out, _) = checked(&w, &["https://example.edu/about"]);
    assert!(out.contains("relied on for tides of School"), "{out}");
    // And a site cited only so is not on offer.
    w.cited(&["blog.google.com"]);
    w.list("");
    assert_eq!(checked(&w, &["https://docs.google.com/document/d/1"]).0.matches("on offer").count(), 0);
}

#[test]
fn chk_25_for_nothing_switches_off_an_entry_for_the_same_site_under_another_name() {
    let w = World::new();
    w.source("a", "https://api.crossref.org/works/1", "");
    w.list("## Crossref API\n- address: api.crossref.org\n- for: nothing\n");
    let (out, _) = checked(&w, &["https://api.crossref.org/works/1"]);
    assert!(!out.contains("relied on for"), "{out}");
    w.list("");
    assert!(checked(&w, &["https://api.crossref.org/works/1"]).0.contains("relied on for"));
}

#[test]
fn chk_25_an_address_of_commas_alone_is_no_entry() {
    let w = World::new();
    w.list(&entry("Nobody", ",", &day(1), &day(-9), ""));
    let out = w.relied(&[]).0;
    assert!(out.contains("note: Nobody: its entry in relied-on.md, line 1, has an `address` that is no site") && !out.contains("Nobody (yours)"), "{out}");
}

#[test]
fn chk_25_a_site_is_cited_by_the_name_a_request_uses_for_the_90_days() {
    let w = World::new();
    w.list(&entry("Munich", "m\u{fc}nchen.example", &day(200), &day(-9), ""));
    w.work("quay", "lately", &["https://m\u{fc}nchen.example/a"], 5);
    let out = w.relied(&[]).0;
    assert!(!out.contains("not cited in the last 90 days"), "{out}");
}

/// The mark of the dashboard's page of the project `tide`.
fn mark(w: &World) -> String {
    let page = std::fs::read_to_string(w.lib.join("projects/tide/reviews/index.html")).unwrap();
    page.split("data-list=\"").nth(1).unwrap().split('"').next().unwrap().to_string()
}

/// A text of picks from another project's page: it is refused, and the page is made again where it is behind.
fn stale(w: &World) {
    w.put("said.txt", &format!("{}\nProject: Elsewhere (other)\n\na.example: do not offer again\n", OPENING));
    assert_eq!(w.run(&["spec", "review", "--answers", w.lib.join("said.txt").to_str().unwrap()]).1, 1);
}

#[test]
fn hunt_sites_the_dashboard_is_made_again_when_the_older_list_or_the_offer_changed() {
    let w = World::new();
    w.cited(&["a.example"]);
    assert_eq!(w.relied(&["--offered"]).1, 0);
    let first = mark(&w);
    // Nothing changed: the page stands.
    stale(&w);
    assert_eq!(mark(&w), first);
    // The older list blocks a site on offer.
    w.put(".local/operator/trusted-sources.toml", "[[source]]\nhost = \"a.example\"\nreuse = \"full\"\nblock = true\n");
    stale(&w);
    let second = mark(&w);
    assert_ne!(second, first);
    // Two more works cite another site.
    w.cited(&["b.example"]);
    stale(&w);
    assert_ne!(mark(&w), second);
}

#[test]
fn hunt_sites_a_page_on_a_shared_host_of_a_listed_shared_site_keeps_its_words() {
    let w = World::new();
    w.source("tide", "https://en.wikipedia.org/wiki/Tide", "");
    let (out, _) = checked(&w, &["https://en.wikipedia.org/wiki/Tide"]);
    assert!(out.contains("relied on for finding sources") && out.contains("not for proof"), "{out}");
    w.list(&entry("Pages", "github.io", &day(1), &day(-9), "- purpose: own documents\n"));
    w.source("ann", "https://ann.github.io/a", "");
    let (out, _) = checked(&w, &["https://ann.github.io/a"]);
    assert!(out.contains("relied on for tides of Pages") && out.contains("anyone can put a page up on github.io"), "{out}");
}

#[test]
fn hunt_sites_a_reason_that_begins_with_a_site_blocks_only_the_first() {
    let w = World::new();
    w.list("## Never opened\n- bad.example: retractionwatch.com names it as hijacked\n");
    let out = w.relied(&[]).0;
    assert!(out.contains("never opened: bad.example") && !out.contains("never opened: retractionwatch.com"), "{out}");
}

#[test]
fn hunt_sites_one_body_under_an_ending_is_no_ending() {
    let w = World::new();
    w.cited(&["a.csiro.au"]);
    assert_eq!(w.relied(&["--rely", "csiro.au", "--as", "papers"]).1, 0, "{}", w.own());
    w.source("a", "https://www.csiro.au/a", "");
    w.source("b", "https://research.csiro.au/b", "");
    let (out, _) = checked(&w, &["https://www.csiro.au/a", "https://research.csiro.au/b"]);
    assert!(out.contains("one source each") || out.contains("rests on one source"), "{out}");
    for host in ["parliament.nz", "www.mod.uk"] {
        w.cited(&[host]);
        assert!(offered(&w).iter().any(|s| s.ends_with(host.trim_start_matches("www."))), "{host}");
    }
}

#[test]
fn chk_26_comma_without_space_under_never_opened_blocks_both_sites() {
    let w = World::new();
    w.list("## Never opened\n- bad.example,worse.example: spam\n");
    let out = w.relied(&[]).0;
    assert!(out.contains("never opened: bad.example") && out.contains("never opened: worse.example"), "{out}");
    let list = delphi_next::relied_on::List::read(Some(&w.lib));
    assert!(list.refuses("bad.example").is_some() && list.refuses("worse.example").is_some(), "{list:?}");
}

#[test]
fn chk_25_a_comma_in_a_path_or_a_note_is_no_site() {
    let mut said = Vec::new();
    let w = World::new();
    w.list("## Never opened\n- https://bad.example/story-1,1518,druck.html\n- https://worse.example/a,b.html: spam\n");
    let out = w.relied(&[]).0;
    if out.contains("never opened: b.html") || out.contains("never opened: druck.html") || out.contains("never opened: 0.0.5.238") {
        said.push(format!("A: {out}"));
    }
    let list = delphi_next::relied_on::List::read(Some(&w.lib));
    assert!(list.refuses("bad.example").is_some() && list.refuses("worse.example").is_some());
    for note in ["- Node.js,React and Vue count as code", "- see notes.txt,more"] {
        let w = World::new();
        w.list(&format!("## Notes\n{note}\n"));
        if let Some(why) = delphi_next::relied_on::List::read(Some(&w.lib)).refuses("good.example") {
            said.push(format!("{note}: {why}"));
        }
    }
    assert!(said.is_empty(), "{}", said.join("\n"));
}

#[test]
fn chk_25_never_opened_lines_with_bold_or_quotes_block_both_sites() {
    let check = |line: &str| {
        let w = World::new();
        w.list(&format!("## Never opened\n- {line}\n"));
        let list = delphi_next::relied_on::List::read(Some(&w.lib));
        let why = |h: &str| list.refuses(h).map_or("open", |s| if s.contains("no web address") { "STOP" } else { "blocked" });
        (why("bad.example"), why("worse.example"), why("third.example"), why("good.example"))
    };
    for (line, want) in [
        ("**bad.example,** worse.example", ("blocked", "blocked", "open", "open")),
        ("\"bad.example,\" \"worse.example\"", ("blocked", "blocked", "open", "open")),
        ("bad.example: good.example copies it, and more", ("blocked", "open", "open", "open")),
        ("bad.example, spam, lies, and more", ("blocked", "open", "open", "open")),
        ("bad.example - news, others", ("blocked", "open", "open", "open")),
        (",", ("STOP", "STOP", "STOP", "STOP")),
        (",,,", ("STOP", "STOP", "STOP", "STOP")),
        (",bad.example,", ("blocked", "open", "open", "open")),
        ("bad.example,,worse.example", ("blocked", "blocked", "open", "open")),
        ("bad.example,not a site", ("STOP", "STOP", "STOP", "STOP")),
        ("bad.example,worse.example, third.example: spam", ("blocked", "blocked", "blocked", "open")),
        ("bad.example,worse.example;", ("blocked", "blocked", "open", "open")),
        ("bad.example,worse.example/path: spam", ("blocked", "blocked", "open", "open")),
        ("https://bad.example,https://worse.example", ("blocked", "blocked", "open", "open")),
        ("https://bad.example/x,worse.example", ("blocked", "blocked", "open", "open")),
        ("[bad.example](https://bad.example),[worse.example](https://worse.example)", ("blocked", "blocked", "open", "open")),
        ("bad.example;worse.example", ("blocked", "blocked", "open", "open")),
        ("bad.example,worse.example , third.example", ("blocked", "blocked", "blocked", "open")),
        ("bad.example,worse.example: good.example copies them, and more", ("blocked", "blocked", "open", "open")),
        ("https://bad.example/a,b.html: good.example copies it", ("blocked", "open", "open", "open")),
        ("bad.example,spam,worse.example", ("STOP", "STOP", "STOP", "STOP")),
        ("bad.example, worse.example,the mirror of it", ("STOP", "STOP", "STOP", "STOP")),
    ] {
        assert_eq!(check(line), want, "{line}");
    }
}

#[test]
fn chk_25_sites_under_a_misspelt_heading_are_not_passed_over() {
    let mut bad = String::new();
    for (text, line) in [
        ("## Never open\n- bad.example, worse.example\n", "line 2"),
        ("## Never open\n- bad.example,worse.example\n", "line 2"),
        ("## Never open\n- bad.example,worse.example: spam\n", "line 2"),
        ("## Never open\n- bad.example,worse.example/path: spam\n", "line 2"),
        ("## Never open\n- https://bad.example,https://worse.example\n", "line 2"),
        ("## Never open\n- bad.example,spam,worse.example\n", "line 2"),
        ("## Never open\n- bad.example,worse.example/a,b.html: spam\n", "line 2"),
        ("## Never open\n- point.md: spam\n", "line 2"),
        ("## bad.example,worse.example\n- spam\n", "line 1"),
        ("bad.example,worse.example\n", "line 1"),
    ] {
        let w = World::new();
        w.list(text);
        let why = delphi_next::relied_on::List::read(Some(&w.lib)).refuses("good.example");
        if !why.as_deref().is_some_and(|s| s.contains("no web address") && s.contains(line)) {
            bad.push_str(&format!("{text:?} => {why:?} ({})\n", w.relied(&[]).0.lines().find(|l| l.starts_with("verdict")).unwrap_or("")));
        }
    }
    assert!(bad.is_empty(), "{bad}");
}
