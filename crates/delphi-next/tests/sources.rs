//! Contract tests for `check sources` (CHK-20), on invented records.

use delphi_next::library::sha256_hex;
use delphi_next::sources::{kind, Kind};
use std::path::{Path, PathBuf};
use std::process::Command;

const RECORDS: &str = include_str!("fixtures/sources/records.txt");

struct World {
    _temp: tempfile::TempDir,
    lib: PathBuf,
}

impl World {
    fn new() -> World {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("library");
        for dir in ["projects/unfiled/sources", "projects/unfiled/claims", "projects/unfiled/pages", ".captures"] {
            std::fs::create_dir_all(lib.join(dir)).unwrap();
        }
        World { lib, _temp: temp }
    }

    fn source(&self, id: &str, address: &str, text: &str) {
        let hash = sha256_hex(text.as_bytes());
        std::fs::write(self.lib.join(format!(".captures/{hash}.txt")), text).unwrap();
        std::fs::write(self.lib.join(format!("projects/unfiled/sources/{id}.md")), format!("---\ntitle: \"About {id}\"\naddress: \"{address}\"\ncaptured: 2026-04-03T10:00:00Z\nsha256: {hash}\ncitable: yes\nread_full: \"2026-04-04T10:00:00Z; text {}\"\n---\n", &hash[..16])).unwrap();
    }

    fn claim(&self, id: &str, sources: &str, day: &str) {
        let list: String = sources.split_whitespace().map(|s| format!("  - {s}\n")).collect();
        let day = if day.is_empty() { String::new() } else { format!("valid_until: {day}\n") };
        std::fs::write(self.lib.join(format!("projects/unfiled/claims/{id}.md")), format!("---\nstatement: \"The {id} is as it was\"\nsources:\n{list}{day}---\n")).unwrap();
    }

    fn page(&self, name: &str, body: &str) -> PathBuf {
        let path = self.lib.join(format!("projects/unfiled/pages/{name}.md"));
        std::fs::write(&path, format!("---\ntitle: {name}\n---\n# {name}\n\n{body}\n")).unwrap();
        path
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let out = Command::new(env!("CARGO_BIN_EXE_delphi")).args(args).arg("--library").arg(&self.lib).current_dir(&self.lib).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").output().unwrap();
        (String::from_utf8_lossy(&out.stdout).into_owned(), out.status.code().unwrap_or(-1))
    }

    fn sources(&self, file: &Path) -> String {
        let (out, code) = self.run(&["check", "sources", file.to_str().unwrap()]);
        assert_eq!(code, 0, "{out}");
        assert_eq!(out.matches(&format!("Retractions: not looked up. Run `delphi lookup {}`.\n", file.display())).count(), 1, "{out}");
        out
    }
}

fn rows(kind: &str) -> Vec<Vec<&'static str>> {
    let rows = RECORDS.lines().filter(|l| !l.starts_with('#')).map(|l| l.split('|').map(str::trim).collect::<Vec<_>>());
    rows.filter(|r| if kind == "record" { !matches!(r[0], "source" | "claim") } else { r[0] == kind }).collect()
}

fn invented() -> World {
    let w = World::new();
    rows("source").iter().for_each(|r| w.source(r[1], r[2], r[3]));
    rows("claim").iter().for_each(|r| w.claim(r[1], r[2], r[3]));
    w
}

fn cites(list: &str) -> String {
    list.split_whitespace().map(|c| format!("[{c}]")).collect::<Vec<_>>().join(" ")
}

#[test]
fn chk_20_the_24_records_18_are_noted_and_no_clean_one() {
    let w = invented();
    let records = rows("record");
    assert_eq!(records.len(), 24);
    for r in records {
        let (name, group, list) = (r[0], r[1], r[2]);
        let out = w.sources(&w.page(name, &format!("This is so {}.", cites(list))));
        assert_eq!(out.contains("\nnote: "), group != "clean", "{name}: {out}");
        let told = match group {
            "summary only" => "is the summary page of a paper",
            "past its day" => "was valid until 20",
            "clean" => "nothing to note",
            _ => "one source",
        };
        assert!(out.contains(told), "{name}: {out}");
        assert!(group != "press in place of an original" || out.contains("known secondary, by its address only"), "{name}: {out}");
    }
}

#[test]
fn chk_20_each_kind_by_address_only() {
    let w = World::new();
    let planted = [
        ("official", "https://www.sec.gov/Archives/edgar/data/1/x.htm", "original or official"),
        ("paper", "https://www.reuters.com/tide", "known secondary"),
        ("wiki", "https://en.wikipedia.org/wiki/Tide", "points to sources"),
        ("preprint", "https://arxiv.org/pdf/3101.00009", "a preprint"),
        ("code", "https://github.com/o/r/blob/v1.2.3/README.md", "original or official"),
        ("forum", "https://www.reddit.com/r/tides", "points to sources"),
        ("personal", "https://cs.harbour.example/~keeper/notes", "points to sources"),
        ("short", "https://bit.ly/abc", "a copy or short address"),
        ("blog", "https://unknown-blog.example/post", "unfamiliar"),
    ];
    for (id, address, _) in planted {
        w.source(id, address, &format!("Words of {id}."));
    }
    w.source("local", "/home/someone/tide.pdf", "Words of a file.");
    let list: String = planted.iter().map(|p| format!("Said by {0} [s-{0}].\n\n", p.0)).collect();
    let out = w.sources(&w.page("kinds", &format!("{list}Said by the file [s-local].\n\nAgain [s-blog].")));
    for (id, address, kind) in planted {
        let line = out.lines().find(|l| l.starts_with(&format!("s-{id};"))).expect(&out);
        assert!(line.contains(address) && line.contains(&format!("{kind}, by its address only")) && line.contains("saved 2026-04-03"), "{line}");
    }
    assert!(out.lines().any(|l| l.starts_with("s-local;") && l.contains("; a file;") && !l.contains("by its address")), "{out}");
    assert!(out.lines().any(|l| l.starts_with("s-blog;") && l.ends_with("(lines 22, 26)")), "one line each, with every line that rests on it: {out}");
    // Anyone can put a file on github.com, so one that counts as original says for what.
    let only = "original or official, by its address only; original only for facts about that project, support for anything else";
    assert!(out.lines().any(|l| l.starts_with("s-code;") && l.contains(only)) && out.matches("only for facts about that project").count() == 1, "{out}");
    // The pointers of an answer are files too, and one that is nowhere in the library is said.
    let answer = w.lib.join("answer.md");
    std::fs::write(&answer, "The lag is an hour [source: tide.md#L1-L2].\nIt is said [s-nowhere].\n").unwrap();
    let out = w.sources(&answer);
    assert!(out.contains("tide.md; a file; not saved (line 1)") && out.contains("s-nowhere; not held in this library"), "{out}");
}

#[test]
fn chk_20_1_the_kind_of_each_address() {
    for (address, expected) in [
        ("https://www.rfc-editor.org/rfc/rfc2324", Kind::Original),
        ("https://www.britannica.com/topic/x", Kind::Secondary),
        ("https://en.wikipedia.org/wiki/One_(song)", Kind::Points),
        ("https://arxiv.org/abs/3101.00001", Kind::Preprint),
        ("https://export.arxiv.org/pdf/3101.00001", Kind::Preprint),
        ("https://link.springer.com/article/1", Kind::Secondary),
        ("https://commons.wikimedia.org/wiki/File:x.png", Kind::Points),
        ("https://www.biorxiv.org/content/1v1", Kind::Unfamiliar),
        ("https://www.discogs.com/release/1", Kind::Points),
        ("https://web.archive.org/web/2020/https://x.org", Kind::Copy),
        ("https://www.state.gov/briefing", Kind::Original),
        ("https://cs.example.edu/research", Kind::Secondary),
        ("https://cs.example.edu/~student/notes", Kind::Points),
        ("https://github.com/o/r/blob/v1.2.3/README.md", Kind::Original),
        ("https://github.com/o/r/issues/4", Kind::Points),
        ("https://github.com/o/r/blob/main/README.md", Kind::Points),
        ("https://gist.github.com/o/7f3a9b", Kind::Points),
        ("https://docs.github.com/en/actions", Kind::Original),
        ("https://docs.gitlab.com/ee/ci/", Kind::Original),
        ("https://huggingface.co/docs/transformers", Kind::Original),
        ("https://huggingface.co/someone/model", Kind::Points),
        ("https://raw.githubusercontent.com/o/r/v1.2.3/README.md", Kind::Original),
        ("https://raw.githubusercontent.com/o/r/main/README.md", Kind::Points),
        ("https://raw.githubusercontent.com/o/r/refs/tags/v1.0.0/README.md", Kind::Original),
        ("https://raw.githubusercontent.com/o/r/refs/heads/main/README.md", Kind::Points),
        ("https://raw.githubusercontent.com/o/r/v1.0.0", Kind::Points),
        ("https://tides.s3.amazonaws.com/a.pdf", Kind::Points),
        // The address is the host's, not what a path or a look-alike says.
        ("https://notreuters.com/x", Kind::Unfamiliar),
        ("https://sec.gov.example/x", Kind::Unfamiliar),
        ("https://someone@unknown.example:8443/www.sec.gov/", Kind::Unfamiliar),
    ] {
        assert_eq!(kind(address), expected, "{address}");
    }
}

#[test]
fn chk_20_one_site_counts_once() {
    let w = invented();
    let out = w.sources(&w.page("sites", "Two pages of one site [s-town] [s-town-2].\n\nTwo sites [s-town] [s-bird].\n\nTwo copies of one text [s-town] [s-mirror]."));
    assert!(out.contains("note: line 6 rests on one source: s-town, s-town-2 are pages of harbour-town.example\n"), "{out}");
    assert!(out.contains("note: line 10 rests on one source: s-town, s-mirror hold one text"), "{out}");
    assert!(!out.contains("line 8 rests"), "{out}");
}

#[test]
fn chk_20_past_day() {
    let w = invented();
    let today = delphi_next::status::format_date(std::time::SystemTime::now());
    w.claim("today", "town bird", &today);
    w.claim("odd", "town bird", "next spring");
    w.claim("never", "town bird", "2023-02-30");
    let out = w.sources(&w.page("days", "One [c-fee]. Two [c-today].\n\nThree [c-odd].\n\nFour [c-never].\n\nAgain [c-fee]."));
    assert_eq!(out.matches("note: c-fee was valid until 2024-03-31\n").count(), 1, "{out}");
    assert!(!out.contains("c-today was"), "{out}");
    for (id, day) in [("c-odd", "next spring"), ("c-never", "2023-02-30")] {
        assert!(out.contains(&format!("note: the `valid_until` of {id} is not a day (YYYY-MM-DD): {day}\n")) && !out.contains(&format!("{id} was valid")), "{out}");
    }
    assert!(out.contains("1 claim is past its day, 2 claims have a day that cannot be read"), "{out}");
    // An empty one, and one that is a list.
    std::fs::write(w.lib.join("projects/unfiled/claims/bare.md"), "---\nstatement: \"The bare is as it was\"\nsources: [town]\nvalid_until:\n---\n").unwrap();
    w.claim("twice", "town bird", "[2020-01-01]");
    let out = w.sources(&w.page("bare", "One [c-bare]. Two [c-twice]."));
    assert!(out.contains("note: the `valid_until` of c-bare is not a day (YYYY-MM-DD): it is empty\n") && out.contains("note: the `valid_until` of c-twice is not a day (YYYY-MM-DD): a list, 2020-01-01\n"), "{out}");
    let out = w.sources(&w.lib.join("projects/unfiled/claims/lease.md"));
    assert!(out.contains("note: this claim was valid until 2020-01-01\n") && out.contains("s-town;"), "{out}");
}

#[test]
fn chk_20_summary_only() {
    let w = invented();
    let out = w.sources(&w.page("papers", "One [s-abs-b] [s-bird].\n\nTwo [s-abs-e] [s-bird].\n\nThree [s-full-e] [s-bird]."));
    assert!(out.contains("note: s-abs-b is the summary page of a paper"), "{out}");
    assert!(!out.contains("s-abs-e is the") && !out.contains("s-full-e is the"), "{out}");
}

#[test]
fn cap_1_chk_20_the_mark_of_a_summary_stays_until_a_capture_with_the_full_text() {
    let w = World::new();
    let file = w.lib.join("../tide.txt");
    let take = |text: &str, more: &[&str]| {
        std::fs::write(&file, text).unwrap();
        w.run(&[&["capture", file.to_str().unwrap(), "--address", "https://harbour.example/tide"], more].concat())
    };
    let marked = || {
        let folder = std::fs::read_dir(w.lib.join("projects/unfiled/sources")).unwrap();
        let records: Vec<String> = folder.map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap()).collect();
        assert_eq!(records.len(), 1);
        records[0].matches("\nsummary_only: yes\n").count()
    };
    let summary = "The harbour tide lags the gauge by sixty two minutes at the outer wall.";
    let (out, code) = take(summary, &["--summary-only"]);
    assert!(code == 0 && marked() == 1 && out.contains("only a summary of it is held, by the word of whoever saved it; that stays until a capture with `--full-text` saves a text that can be cited\n"), "{out}");
    let id = out.lines().find_map(|l| l.strip_prefix("source: ")).unwrap().to_string();
    let page = w.page("tide", &format!("The tide lags [{id}]."));
    let named = || w.sources(&page).contains(&format!("note: {id} holds only a summary"));
    assert!(named());
    // The same summary again, and another text: the mark stays, and `capture` says so each time.
    for text in [summary, "The harbour tide lags the gauge by about an hour at the outer wall."] {
        let (out, code) = take(text, &[]);
        assert!(code == 0 && marked() == 1 && named() && out.contains("only a summary of it is held"), "{out}");
    }
    // An attempt that saves no text says nothing about the one that is held.
    let (out, _) = take("", &["--full-text"]);
    assert!(marked() == 1 && !out.contains("no longer marked"), "{out}");
    let (out, code) = take(summary, &["--summary-only", "--full-text"]);
    assert!(code == 2 && marked() == 1, "{out}");
    let (out, code) = take(&format!("{summary} The gauge was read each hour for a year."), &["--full-text"]);
    assert!(code == 0 && marked() == 0 && !named() && out.contains("no longer marked as only a summary\n"), "{out}");
    let (out, _) = take(summary, &[]);
    assert!(marked() == 0 && !out.contains("summary"), "{out}");
}

#[test]
fn cap_1_a_text_that_cannot_be_cited_takes_no_mark_off() {
    let w = World::new();
    let file = w.lib.join("../tide.txt");
    let take = |text: &str, more: &str| {
        std::fs::write(&file, text).unwrap();
        w.run(&["capture", file.to_str().unwrap(), "--address", "https://harbour.example/tide", more]).0
    };
    // A first text that cannot be cited either, so that the second one takes its place.
    take("Verify you are human\n", "--summary-only");
    let out = take("Press and hold\n", "--full-text");
    assert!(out.contains("citable: no") && out.contains("only a summary of it is held") && !out.contains("no longer marked"), "{out}");
}

#[test]
fn cap_1_the_page_of_a_summary_stays_one_whatever_was_said_of_it() {
    let w = World::new();
    let file = w.lib.join("../tide.txt");
    std::fs::write(&file, "The harbour tide lags the gauge by sixty two minutes.").unwrap();
    let (out, _) = w.run(&["capture", file.to_str().unwrap(), "--address", "https://arxiv.org/abs/2401.00001", "--full-text"]);
    assert!(out.contains("its address is that of a summary page, so it still counts as only a summary\n"), "{out}");
}

#[test]
fn chk_20_clean_page_and_retraction_line() {
    let w = invented();
    let clean = w.page("clean", "This is so [s-act] [s-press-a].");
    let out = w.sources(&clean);
    assert!(!out.contains("note: ") && out.contains("`.\nverdict: ok: 2 sources, nothing to note"), "{out}");
    assert!(!w.run(&["check", clean.to_str().unwrap()]).0.contains("Sources: "));
    let (out, code) = w.run(&["check", "sources", "nowhere.md"]);
    assert!(code == 2 && out.contains("cannot read"), "{out}");
}

#[test]
fn chk_20_notes_change_no_verdict() {
    let w = World::new();
    w.source("one", "https://one.example/a", "The harbour tide lags by sixty two minutes.");
    w.source("two", "https://two.example/b", "The harbour tide lags by sixty two minutes, it says.");
    for (body, expected) in [("The harbour tide lags \"tide lags by sixty two minutes\" [s-one] [s-two].", 0), ("The tide lags \"tide lags by ninety minutes\" [s-one] [s-two].", 1)] {
        let page = w.page("tide", body);
        let page = page.to_str().unwrap();
        w.source("two", "https://two.example/b", "The harbour tide lags by sixty two minutes, it says.");
        let (without, code) = w.run(&["check", page]);
        assert!(code == expected && !without.contains("Sources: "), "{without}");
        w.source("two", "https://one.example/b", "The harbour tide lags by sixty two minutes, it says.");
        let (with, same) = w.run(&["check", page]);
        assert_eq!(same, code, "{with}");
        let line = format!("Sources: 1 statement rests on one source. See `delphi check sources {page}`.\n");
        assert_eq!(with.matches(&line).count(), 1, "{with}");
        assert_eq!(with.replace(&line, ""), without, "nothing else changes");
    }
}

#[test]
fn chk_20_one_text_on_two_sites_is_one_source() {
    let w = World::new();
    w.source("here", "https://harbour.example/a", "One text.");
    w.source("there", "https://elsewhere.example/b", "One text.");
    w.source("third", "https://third.example/c", "Another text.");
    let page = w.page("copies", "Two copies [s-here] [s-there].\n\nTwo copies and another text [s-here] [s-there] [s-third].");
    let out = w.sources(&page);
    assert!(out.contains("note: line 6 rests on one source: s-here, s-there hold one text"), "{out}");
    assert!(!out.contains("line 8 rests"), "{out}");
}

#[test]
fn chk_20_pages_anyone_can_put_up_never_stand_alone() {
    let w = World::new();
    w.source("ann", "https://ann.github.io/tides", "Ann says the tide lags.");
    w.source("ben", "https://ben.github.io/tides", "Ben says the tide lags too.");
    w.source("board", "https://www.ietf.org/tides", "The board measured the tide.");
    w.source("alike", "https://github.io.example/tides", "This page stands on another site and tells of the tide in the harbour.");
    let page = w.page("anyone", "One such page \"Ann says the tide\" [s-ann].\n\nTwo of two people \"Ann says the tide\" [s-ann] [s-ben].\n\nOne beside an original \"Ann says the tide\" [s-ann] [s-board].\n\nA look-alike \"stands on another site\" [s-alike].");
    let out = w.sources(&page);
    assert!(out.contains("note: only pages that point to sources: lines 6, 8. Such a page can support a better source, not replace one.\n"), "{out}");
    assert!(out.contains("s-ann; \"About ann\"; https://ann.github.io/tides; points to sources, by its address only"), "{out}");
    // Each statement gets one note, and the one beside an original none.
    assert!(out.contains("note: one source each: line 12\n") && !out.contains("rests on one source: s-ann"), "{out}");
    assert!(out.contains("2 statements rest only on pages that point to sources"), "{out}");
    let (checked, code) = w.run(&["check", page.to_str().unwrap()]);
    assert!(code == 0 && checked.contains("2 statements rest only on pages that point to sources"), "{checked}");
    let (json, _) = w.run(&["check", "sources", page.to_str().unwrap(), "--json"]);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&json).unwrap()["only_points"], serde_json::json!([6, 8]), "{json}");
    let one = w.page("one", "One such page [s-ann].");
    assert!(w.sources(&one).contains("1 statement rests only on pages that point to sources"));
}

#[test]
fn chk_20_7_a_held_source_cited_by_its_web_address_counts_as_by_its_id() {
    let w = World::new();
    let id = |a: &str| delphi_next::capture::source_id(a);
    let (part, whole, short) = ("https://harbour.example/part", "https://port.example/whole", "https://quay.example/short");
    let text = |n: &str| format!("The {n} tide in the estuary turns later than on the open coast.\nIt lags in spring.\n");
    for a in [part, whole, short] {
        w.source(&id(a), a, &text(a));
    }
    let change = |a: &str, from: &str, to: &str| {
        let path = w.lib.join(format!("projects/unfiled/sources/{}.md", id(a)));
        let old = std::fs::read_to_string(&path).unwrap();
        assert!(old.contains(from));
        let line = old.lines().find(|l| l.starts_with(from)).unwrap().to_string();
        std::fs::write(&path, old.replace(&line, to)).unwrap();
    };
    change(part, "read_full", "read: none");
    change(short, "citable", "citable: yes\nsummary_only: yes");
    let out = w.sources(&w.page("web", &format!("One [source: {part}] [source: {whole}] [source: {short}] [source: https://nowhere.example/a].")));
    assert!(out.contains(&format!("note: s-{} was not read far enough", id(part))) && out.contains(" 1 source was not read far enough"), "{out}");
    assert!(out.contains("holds only a summary") && out.contains("1 source is held as a summary only") && !out.contains(&format!("s-{} was not", id(whole))), "{out}");
    // The summary page of a paper too goes by one name, so the final check does not count it twice.
    let paper = "https://arxiv.org/abs/3101.00009";
    w.source(&id(paper), paper, &text("spring"));
    let out = w.sources(&w.page("paper", &format!("One [source: {paper}]. Two [s-{}].", id(paper))));
    assert!(out.matches("is the summary page of a paper").count() == 1 && out.contains(&format!("note: s-{} is the summary page", id(paper))), "{out}");
    // Cited both ways it is still one.
    let out = w.sources(&w.page("both", &format!("One [source: {part}] [s-{}].\n\nTwo [source: {short}] [s-{}].", id(part), id(short))));
    assert!(out.contains(" 1 source was not read far enough") && out.contains("1 source is held as a summary only"), "{out}");
}
