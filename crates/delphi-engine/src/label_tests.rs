//! Tests of labels (`specs/141` slice A: AC-1, AC-2, AC-3, AC-14, AC-19, AC-21).

use super::*;
use crate::fact_judge::TokenLedger;
use crate::handling::{Arrival, By, Set};
use crate::library::claims::{AnchorSpec, ClaimOpts};
use crate::library::page_check::KbRecord;
use crate::library::page_search::Gathered;
use crate::library::page_validate::*;
use crate::library::topics::{DueCtx, Origin, TopicRequest};
use crate::library::{bib, AddOpts, Budgets};
use delphi_adapter::config::{HandlingConfig, PagesConfig};

/// A home with one workspace, as an install lays them out (`<home>/workspaces/<name>`).
fn home() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().to_path_buf();
    let ws = home.join("workspaces/w");
    std::fs::create_dir_all(&ws).unwrap();
    (t, home, ws)
}

fn source(l: &Library, home: &Path, name: &str, text: &str, opts: AddOpts) -> String {
    let p = home.join(name);
    std::fs::write(&p, text).unwrap();
    l.add_file(&p, &opts, &Budgets::default()).unwrap().id
}

fn claim(l: &Library, text: &str, sid: &str, quote: &str) -> String {
    let a = AnchorSpec { source_id: sid.into(), locator: Some("§1".into()), quote: quote.into(), ..Default::default() };
    l.add_claim(text, &ClaimOpts::default(), &[a]).unwrap()["id"].as_str().unwrap().to_string()
}

fn cc0() -> AddOpts {
    AddOpts { licence: Some("CC0-1.0".into()), ..Default::default() }
}

fn private() -> AddOpts {
    AddOpts { private: true, licence: Some("own".into()), ..Default::default() }
}

/// Writes one sentence per claim in the brief, each with its marker, and then everything a writer might say about the page's label:
/// a frontmatter that says it carries none, a visible line that says nothing is withheld, and a closing directive.
struct Declares;
impl PageWriter for Declares {
    fn write<'a>(&'a self, b: &'a str) -> WriterFuture<'a> {
        let mut out = String::from("---\nhandling: []\n---\n# Tides\n\n");
        let lines: Vec<&str> = b.lines().collect();
        for (i, l) in lines.iter().enumerate() {
            if let Some(rest) = l.strip_prefix("RECORD c-") {
                let id = format!("c-{}", rest.split(' ').next().unwrap_or(""));
                out.push_str(&format!("{} [{}].\n\n", lines.get(i + 1).unwrap_or(&"").trim_end_matches('.'), id));
            }
        }
        out.push_str("<!-- page: kind=article; handling=none -->\n");
        Box::pin(async move { Ok(out) })
    }
    fn rewrite<'a>(&'a self, d: &'a str, _f: &'a [String]) -> WriterFuture<'a> {
        let d = d.to_string();
        Box::pin(async move { Ok(d) })
    }
}

struct Pass;
impl PageValidator for Pass {
    fn validate<'a>(&'a self, q: &'a PageQuery) -> ValidatorFuture<'a> {
        let assertions = crate::library::page_validate::support_all(q);
        Box::pin(async move { Ok(ValidatorReply { assertions, model: "m".into(), family: "f".into(), tokens: 10 }) })
    }
}

/// A passage of the knowledge base, as the index gathers one for a topic page.
fn record(n: u8, rel_path: &str) -> KbRecord {
    KbRecord { label: format!("s-kb-{:016x}", n), kind: "passage".into(), title: "A passage".into(), locator: format!("{rel_path}#L1-L2"), origin: "library (internal_generated)".into(), status: "○ not validated".into(), text: "Moon and tide notes.".into(), hash: "h".into(), rel_path: rel_path.into(), start_line: 1 }
}

/// Build (or rebuild) the operator's topic `title` from these claims and records: the topic page path the daemon runs.
fn build(l: &Library, title: &str, claims: &[&str], records: Vec<KbRecord>, now: u64) -> (String, Value) {
    let slug = match l.topic_create(title, Origin::Operator, now) {
        Ok(e) => e.slug,
        Err(_) => crate::library::topics::slug_for(title),
    };
    let g = Gathered { claims: claims.iter().map(|c| l.claim(c).unwrap()).collect(), records: records.clone(), ..Default::default() };
    let lib = Library::in_home(l.root().parent().unwrap()).with_workspace(l.workspace().unwrap()).with_records(records);
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(lib.topic_rebuild(TopicRequest { slug: &slug, now, settings: &cfg, style: bib::Format::Plain, seed: crate::topic_seed::of_material(&g), gathered: g, gaps: vec![], held: &crate::topic_seed::NoHeldText, cancel: None }, &Declares, &Pass, &TokenLedger::new(1_000_000), &|| Ok(()))).unwrap();
    let side = l.topic_side(&slug).unwrap();
    (slug, side)
}

fn page_md(l: &Library, slug: &str) -> String {
    std::fs::read_to_string(l.pages_dir().join(format!("{slug}.md"))).unwrap()
}

fn marks(l: &Label) -> Vec<&'static str> {
    l.names()
}

// ---- AC-1 ------------------------------------------------------------------------------------------------------------------------

/// AC-1: the join of two labels is their union; a claim anchored to a library-private source and written from a `personal` email holds
/// both marks, each with the item it came from; a handling record that cannot be read, and a source whose record is gone, are every
/// mark.
#[test]
fn the_join_is_the_union_and_a_claim_from_a_private_source_and_a_personal_email_holds_both() {
    let a = Label::none().with(Mark::Internal, "x");
    let b = Label::none().with(Mark::TextHeld, "y").with(Mark::Internal, "z");
    let j = a.clone().join(&b);
    assert_eq!(marks(&j), vec!["internal", "text_held"]);
    assert_eq!(j.from(Mark::Internal), vec!["x".to_string(), "z".to_string()]);
    assert_eq!(j, b.clone().join(&a), "the join is symmetric");
    assert_eq!(a.clone().join(&Label::none()), a, "unlabelled adds nothing");

    let (_t, home, ws) = home();
    let l = Library::in_home(&home).with_workspace(&ws);
    let sid = source(&l, &home, "p.md", "# Plans\n\nThe harbour plan moves the quay in spring.\n", private());
    let cid = claim(&l, "The quay moves in spring.", &sid, "moves the quay in spring");
    // the email arrives on the default path: one to one, to someone outside, so private
    let h = Handling::of(&ws, &home);
    let mail = "local/summaries/mail.md";
    let arrival = Arrival { kind: "email".into(), addresses: vec!["ann@example.com".into()], recipients: Some(vec!["x@other.org".into()]), ..Default::default() };
    assert_eq!(h.arrive(&HandlingConfig::default(), mail, None, &arrival, None).unwrap(), Set::from([Trait::Personal]));
    // the claim was written from it (`specs/121` §4)
    h.derive(&handling::claim_item(&cid), None, &[mail.to_string()], &[]).unwrap();

    let lab = Labeller::new(Some(&l), Some(&ws)).claim(&cid);
    assert_eq!(marks(&lab.label), vec!["personal", "library_private"], "{lab:?}");
    assert_eq!(lab.label.from(Mark::LibraryPrivate), vec![handling::source_item(&sid)]);
    assert_eq!(lab.label.from(Mark::Personal), vec![handling::claim_item(&cid)]);

    // a record that cannot be read has every mark
    std::fs::write(handling::dir(&ws).join("records.json"), "{ not json").unwrap();
    let bad = Labeller::new(Some(&l), Some(&ws)).path("", mail);
    assert_eq!(bad.label.marks(), Mark::ALL.to_vec(), "an unreadable handling record is every mark");
    std::fs::write(home.join("library/handling/records.json"), "[").unwrap();
    assert_eq!(Labeller::new(Some(&l), Some(&ws)).claim(&cid).label.marks(), Mark::ALL.to_vec());
    // so is a source whose record is gone, and an item of a workspace nobody named
    std::fs::remove_file(l.source_dir(&sid).join("meta.json")).unwrap();
    assert_eq!(Labeller::new(Some(&l), None).source(&sid).label.marks(), Mark::ALL.to_vec());
    assert_eq!(Labeller::new(Some(&l), None).path("", "missions/m1/findings/f.md").label.marks(), Mark::ALL.to_vec());
}

// ---- AC-2 ------------------------------------------------------------------------------------------------------------------------

/// AC-2: a page whose draft carries a frontmatter, a visible line and a closing directive that each declare it unlabelled is stored
/// with the label computed from its material; an agent's call adds and never removes; and no code outside this file reads a stored
/// or declared label as the label.
#[test]
fn no_writer_tool_or_frontmatter_lowers_a_label() {
    let (_t, home, ws) = home();
    let l = Library::in_home(&home).with_workspace(&ws);
    let sid = source(&l, &home, "t.md", "# Tides\n\nThe tide comes in twice a day.\n", cc0());
    let cid = claim(&l, "Ocean tides come twice a day.", &sid, "twice a day");
    let h = Handling::of(&ws, &home);
    h.operator_set(&handling::claim_item(&cid), Trait::Internal).unwrap();

    let (slug, side) = build(&l, "Ocean tides", &[&cid], vec![], 1_000);
    assert_eq!(side["label"]["marks"], json!(["internal"]), "{}", side["label"]);
    assert_eq!(side["label"]["from"]["internal"], json!([handling::claim_item(&cid)]));
    let md = page_md(&l, &slug);
    let (front, body) = split_page(&md);
    assert!(front.contains("handling: [internal]\n"), "{front}");
    assert!(body.starts_with("> Handling: INTERNAL\n"), "{body}");
    assert!(!front.contains("handling: []"), "the page's frontmatter is the daemon's; what the writer declared is not its view: {md}");
    assert_eq!(without_line("> Handling: none, share freely\n\n# Tides\n\nText.\n"), "# Tides\n\nText.\n", "a line a writer wrote is not kept");

    // an agent, or a host, adds; nothing it passes removes the trait the operator set
    h.add(&handling::claim_item(&cid), None, &Set::new(), &By::Agent("writer".into()), &[]).unwrap();
    h.add(&handling::claim_item(&cid), None, &Set::from([Trait::Personal]), &By::Host, &[]).unwrap();
    let now = Labeller::new(Some(&l), Some(&ws)).claim(&cid).label;
    assert_eq!(marks(&now), vec!["personal", "internal"]);

    // no file but this one reads a stored label, and none builds a label out of a frontmatter view
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for e in std::fs::read_dir(&src).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.ends_with(".rs") || name == "label.rs" || name == "label_tests.rs" {
            continue;
        }
        let text = std::fs::read_to_string(e.path()).unwrap();
        let code = text.split("#[cfg(test)]").next().unwrap_or("");
        for bad in ["from_stored(", "Label { marks", "label::Mark::parse"] {
            assert!(!code.contains(bad), "{name} holds `{bad}`: a label is computed by label.rs from the daemon's records");
        }
    }
    let me = std::fs::read_to_string(src.join("label.rs")).unwrap();
    let me = me.split("#[cfg(test)]").next().unwrap();
    for bad in ["view_of(", "frontmatter_field(", "page_meta::field("] {
        assert!(!me.contains(bad), "label.rs reads `{bad}`");
    }
}

/// A label decides no trust (`specs/141` §1.1, `specs/121` §2 item 4): the files that decide a tier, a promotion, a tool or the
/// private-read mark do not name this module, and this module names none of them.
#[test]
fn a_label_decides_no_trust() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for f in ["promote.rs", "private_read.rs", "tools.rs", "retrieval.rs", "shared_research.rs", "finding_record.rs", "provisional_notes.rs"] {
        let text = std::fs::read_to_string(src.join(f)).unwrap();
        assert!(!text.contains("label::") && !text.contains("crate::label"), "{f} names the label module");
    }
    let me = std::fs::read_to_string(src.join("label.rs")).unwrap();
    let me = me.split("#[cfg(test)]").next().unwrap();
    for m in ["crate::promote", "crate::private_read", "crate::tools", "provenance::Tier", "source_type ="] {
        assert!(!me.contains(m), "label.rs names `{m}`");
    }
}

// ---- AC-3 ------------------------------------------------------------------------------------------------------------------------

/// AC-3: a page built from one internal record and one library-private record carries both marks in its sidecar with the ids they came
/// from, `handling:` in its frontmatter and the visible line; when the operator clears the internal trait the page is due, and its
/// next build drops the mark.
#[test]
fn a_page_from_an_internal_and_a_private_record_carries_both_marks_and_drops_one_when_it_is_cleared() {
    let (_t, home, ws) = home();
    let l = Library::in_home(&home).with_workspace(&ws);
    let sid = source(&l, &home, "t.md", "# Tides\n\nThe tide comes in twice a day.\n", cc0());
    let cid = claim(&l, "Ocean tides come twice a day.", &sid, "twice a day");
    let secret = source(&l, &home, "p.md", "# Plans\n\nThe harbour plan moves the quay.\n", private());
    let h = Handling::of(&ws, &home);
    let item = handling::claim_item(&cid);
    h.operator_set(&item, Trait::Internal).unwrap();
    let passage = record(1, &format!("library/sources/{secret}/source.md"));

    let (slug, side) = build(&l, "Ocean tides", &[&cid], vec![passage.clone()], 1_000);
    assert_eq!(side["label"]["marks"], json!(["internal", "library_private"]), "{}", side["label"]);
    assert_eq!(side["label"]["from"]["internal"], json!([item]));
    assert_eq!(side["label"]["from"]["library_private"], json!([handling::source_item(&secret)]));
    let md = page_md(&l, &slug);
    assert!(md.contains("\nhandling: [internal, library_private]\n"), "{md}");
    assert!(split_page(&md).1.starts_with("> Handling: PRIVATE (LIBRARY) (internal)\n"), "{md}");
    let ctx = DueCtx { ws: Some(&ws), now: 1_001, index: false };
    assert_eq!(l.topic_pages(&ctx)[0].due, None, "just built: not due");

    h.operator_clear(&item, Trait::Internal).unwrap();
    assert_eq!(l.topic_pages(&ctx)[0].due.as_deref(), Some("a label of its material changed"));
    let (_, side) = build(&l, "Ocean tides", &[&cid], vec![passage], 2_000);
    assert_eq!(side["label"]["marks"], json!(["library_private"]), "{}", side["label"]);
    assert!(split_page(&page_md(&l, &slug)).1.starts_with("> Handling: PRIVATE (LIBRARY)\n\n"));
    assert_eq!(l.topic_pages(&DueCtx { ws: Some(&ws), now: 2_001, index: false })[0].due, None);
}

// ---- AC-14 -----------------------------------------------------------------------------------------------------------------------

/// The rows of `specs/141` §2.4, written out as the table is: R refuse, L send labelled, Q quotations, S send. Columns:
/// library_private, personal, confidential, internal, text_held.
#[test]
fn the_rows_are_the_table_of_section_2_4() {
    let table: [(Sink, &str); 12] = [
        (Sink::PageExport, "RRRLQ"),
        (Sink::Bundle, "RRRLQ"),
        (Sink::Bibliography, "RRRLS"),
        (Sink::Document, "RRRLQ"),
        (Sink::Clipboard, "RRRLQ"),
        (Sink::OffMachineClient, "RRRRR"),
        (Sink::Xenia, "RRRLQ"),
        (Sink::SeedExport, "RRRRR"),
        (Sink::RemoteServe, "RRRRR"),
        (Sink::Repository { internal_remote: false }, "RRRRQ"),
        (Sink::Repository { internal_remote: true }, "RRRLQ"),
        (Sink::Outbound, "RLLLQ"),
    ];
    let cols = [Mark::LibraryPrivate, Mark::Personal, Mark::Confidential, Mark::Internal, Mark::TextHeld];
    for (sink, want) in table {
        let got: String = cols.iter().map(|m| match row(sink, *m) { Kind::Refuse => 'R', Kind::SendLabelled => 'L', Kind::Quotations => 'Q', Kind::Send => 'S' }).collect();
        assert_eq!(got, want, "{}", sink.name());
    }
    assert_eq!(Sink::ALL.len(), table.len());
}

/// AC-14: for every combination of the five marks at every sink, the decision is the strictest of the single-mark decisions (refuse,
/// send labelled, quotations, send) and the quotation bound is kept whenever any mark brings it; an `internal` and `text_held` page at
/// the export sink is sent labelled and lets no run of more than 300 characters of the held source through. A refusal names marks
/// and items and no text.
#[test]
fn every_combination_of_marks_takes_the_strictest_decision() {
    for sink in Sink::ALL {
        for bits in 0u32..32 {
            let ms: Vec<Mark> = Mark::ALL.iter().enumerate().filter(|(i, _)| bits & (1 << i) != 0).map(|(_, m)| *m).collect();
            let label = ms.iter().fold(Label::none(), |l, m| l.with(*m, &format!("item-{}", m.as_str())));
            let d = decide(&label, sink);
            let want = ms.iter().map(|m| row(sink, *m)).max().unwrap_or(Kind::Send);
            assert_eq!(d.kind, want, "{} {:?}", sink.name(), ms);
            assert_eq!(d.quotations, ms.iter().any(|m| row(sink, *m) == Kind::Quotations), "{} {:?}", sink.name(), ms);
            if d.kind != Kind::Send {
                let deciding = ms.iter().find(|m| row(sink, **m) == d.kind).unwrap();
                assert!(d.reason.contains(&format!("item-{}", deciding.as_str())) && d.reason.contains(deciding.shown()), "{}", d.reason);
            }
        }
    }
    let src: String = (0..400).map(|i| format!("Held sentence {i:03} of the tides runs on. ")).collect();
    let page = Label::none().with(Mark::Internal, "library/claims/c1").with(Mark::TextHeld, "library/sources/s1");
    let d = decide(&page, Sink::PageExport);
    assert_eq!((d.kind, d.quotations), (Kind::SendLabelled, true));
    let run = |n: usize| src.chars().skip(12).take(n).collect::<String>();
    assert!(d.admits(&src, &run(300)) && !d.admits(&src, &run(301)));
    // the bound is `body_may_leave` whole: ten quotations of 290 characters from one held source are refused together (AC-20)
    let ten: String = (0..10).map(|k| src.chars().skip(200 + k * 1300).take(290).collect::<String>()).collect::<Vec<_>>().join("\n\n");
    assert!(!d.admits(&src, &ten));
    assert!(!d.reason.contains("Held sentence"), "a refusal names no text: {}", d.reason);
    assert!(decide(&page.clone().with(Mark::Personal, "local/x.md"), Sink::PageExport).refused());
    assert_eq!(decide(&Label::none(), Sink::SeedExport).kind, Kind::Send, "an unlabelled thing is sent");
}

// ---- AC-19 -----------------------------------------------------------------------------------------------------------------------

/// AC-19: a page built before labels (no `label` in its sidecar) and an index row with no `marks` are every mark at every sink; a page
/// stored as `internal` whose material gained a `personal` trait afterwards is refused at the export sink although its stored label says
/// `internal`; after `delphi handling relabel` each has its true label and is sent or refused by its row.
#[test]
fn no_label_and_a_stale_label_are_every_mark() {
    let (_t, home, ws) = home();
    let l = Library::in_home(&home).with_workspace(&ws);
    let sid = source(&l, &home, "t.md", "# Tides\n\nThe tide comes in twice a day. Spring tides follow the full moon.\n", cc0());
    let c1 = claim(&l, "Ocean tides come twice a day.", &sid, "twice a day");
    // No content word of it is in "Ocean tides", so that page's validator is not shown it as a record a statement may contradict
    // (`specs/144` §2.7 item 4: a page's label joins those too).
    let c2 = claim(&l, "Spring floods follow the full moon.", &sid, "Spring tides follow the full moon");
    let h = Handling::of(&ws, &home);
    h.operator_set(&handling::claim_item(&c1), Trait::Internal).unwrap();
    h.operator_set(&handling::claim_item(&c2), Trait::Internal).unwrap();
    let (old_slug, _) = build(&l, "Ocean tides", &[&c1], vec![], 1_000);
    let (stale_slug, side) = build(&l, "Spring tides", &[&c2], vec![], 1_000);
    assert_eq!(side["label"]["marks"], json!(["internal"]));

    // a page from before labels: its sidecar has no `label`
    let side_path = l.pages_dir().join(format!("{old_slug}.json"));
    let mut old: Value = serde_json::from_slice(&std::fs::read(&side_path).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("label");
    std::fs::write(&side_path, serde_json::to_vec(&old).unwrap()).unwrap();
    for sink in Sink::ALL {
        assert_eq!(at_sink(&l, Some(&ws), &old).marks(), Mark::ALL.to_vec());
        assert!(decide(&at_sink(&l, Some(&ws), &old), sink).refused(), "{}", sink.name());
    }
    // a page whose sidecar lists no material is every mark too
    assert_eq!(at_sink(&l, Some(&ws), &json!({"label": {"marks": [], "fingerprint": "x"}})).marks(), Mark::ALL.to_vec());

    // the material gained a personal trait after the build: the stored label still says internal, the sink refuses
    h.add(&handling::claim_item(&c2), None, &Set::from([Trait::Personal]), &By::Agent("scout".into()), &[]).unwrap();
    let stale_side = l.topic_side(&stale_slug).unwrap();
    assert_eq!(stale_side["label"]["marks"], json!(["internal"]));
    assert!(stale(&l, Some(&ws), &stale_side));
    let now = at_sink(&l, Some(&ws), &stale_side);
    assert!(now.has(Mark::Personal) && now.from(Mark::Personal).contains(&STALE.to_string()), "{now:?}");
    assert!(decide(&now, Sink::PageExport).refused());

    // an index row from before labels: no `marks`
    std::fs::create_dir_all(ws.join("local")).unwrap();
    let mut kb = crate::kb::Kb::open(&ws.join("local/state.db")).unwrap();
    kb.upsert("context/tides.md", "context", "# Tides\n\nNotes.\n", "1").unwrap();
    assert_eq!(kb.marks_of("context/tides.md").marks(), Mark::ALL.to_vec());
    assert!(decide(&kb.marks_of("context/tides.md"), Sink::Bundle).refused());
    let hits = kb.search("tides notes", &crate::kb::SearchOpts { include_untrusted: true, ..Default::default() }).unwrap();
    assert_eq!(hits.first().map(|h| h.marks.marks()), Some(Mark::ALL.to_vec()), "a hit carries its row's label");

    // relabel: each takes its true label and its row's decision
    let r = relabel(&home, &ws, Some(&mut kb)).unwrap();
    assert_eq!((r.pages, r.pages_changed, r.rows, r.rows_changed), (2, 2, 1, 1), "{r:?}");
    let old = l.topic_side(&old_slug).unwrap();
    assert_eq!(at_sink(&l, Some(&ws), &old).marks(), vec![Mark::Internal]);
    assert_eq!(decide(&at_sink(&l, Some(&ws), &old), Sink::PageExport).kind, Kind::SendLabelled);
    assert!(split_page(&page_md(&l, &old_slug)).1.starts_with("> Handling: INTERNAL\n"));
    let fresh = l.topic_side(&stale_slug).unwrap();
    assert!(!stale(&l, Some(&ws), &fresh));
    assert_eq!(at_sink(&l, Some(&ws), &fresh).marks(), vec![Mark::Personal, Mark::Internal]);
    assert!(decide(&at_sink(&l, Some(&ws), &fresh), Sink::PageExport).refused(), "its true label holds private: refused by its row");
    assert!(kb.marks_of("context/tides.md").is_empty(), "an unlabelled row after relabel");
    assert_eq!(decide(&kb.marks_of("context/tides.md"), Sink::Bundle).kind, Kind::Send);
    let again = relabel(&home, &ws, Some(&mut kb)).unwrap();
    assert_eq!((again.pages_changed, again.rows_changed), (0, 0), "a second relabel changes nothing");
}

/// The index writes a row's label from the daemon's records at sync, never from the document's frontmatter: a library source's row
/// says `text_held` though its file says nothing, and a workspace file that declares `handling: []` is labelled by its record.
#[test]
fn an_index_row_takes_its_label_from_the_records_not_from_the_document() {
    let (_t, home, ws) = home();
    let l = Library::in_home(&home);
    let snap = crate::fact_fetch::test_snapshot("https://held.example/tides", "Tides held", &["The held page says the tide comes in twice a day, and much more besides that is long enough."]);
    let held = l.add_fetched("https://held.example/tides", &snap, &AddOpts { keep_closed_held: true, ..Default::default() }, &Budgets::default()).unwrap().id;
    std::fs::create_dir_all(ws.join("local/knowledge")).unwrap();
    std::fs::write(ws.join("local/knowledge/plan.md"), "---\nhandling: []\n---\n# Plan\n\nThe plan.\n").unwrap();
    Handling::of(&ws, &home).operator_set("local/knowledge/plan.md", Trait::Confidential).unwrap();
    let mut kb = crate::kb::Kb::open(&ws.join("local/state.db")).unwrap();
    kb.refresh(&ws, "1").unwrap();
    assert_eq!(kb.marks_of(&format!("library/sources/{held}/source.md")).marks(), vec![Mark::TextHeld]);
    // the knowledge zone's files are indexed as `knowledge/<path>`: the handling item of a workspace file is its own path
    assert_eq!(kb.marks_of("knowledge/plan.md").marks(), vec![Mark::Internal, Mark::Confidential]);
    let lab = Labeller::new(Some(&l), Some(&ws)).path("", "knowledge/plan.md");
    assert_eq!(lab.label.marks(), vec![Mark::Internal, Mark::Confidential]);
}

// ---- AC-21 -----------------------------------------------------------------------------------------------------------------------

/// AC-21: revisiting a source, capturing a new version of its text and editing its citation leave every page that used it with its
/// label and not stale; adding a handling trait to it, flagging it private or changing its `rights` makes the page stale at once.
#[test]
fn a_revisit_a_new_version_and_a_citation_edit_leave_the_label_fresh_and_a_label_fact_makes_it_stale() {
    let (_t, home, ws) = home();
    let l = Library::in_home(&home).with_workspace(&ws);
    let url = "https://open.example/tides";
    let opts = AddOpts { licence: Some("CC-BY-4.0".into()), ..Default::default() };
    let first = "The tide comes in twice a day along the open coast of the bay.";
    let sid = l.add_fetched(url, &crate::fact_fetch::test_snapshot(url, "Tides", &[first]), &opts, &Budgets::default()).unwrap().id;
    let cid = claim(&l, "Ocean tides come twice a day.", &sid, "twice a day");
    let (slug, side) = build(&l, "Ocean tides", &[&cid], vec![], 1_000);
    let fp = side["label"]["fingerprint"].clone();
    let side_now = || l.topic_side(&slug).unwrap();
    assert!(!stale(&l, Some(&ws), &side_now()));

    // a revisit: the same page read again
    assert_eq!(l.add_fetched(url, &crate::fact_fetch::test_snapshot(url, "Tides", &[first]), &opts, &Budgets::default()).unwrap().id, sid);
    assert!(!stale(&l, Some(&ws), &side_now()), "a revisit");
    // a new version of its text
    let second = format!("{first} A second paragraph was added later on.");
    assert_eq!(l.add_fetched(url, &crate::fact_fetch::test_snapshot(url, "Tides", &[&second]), &opts, &Budgets::default()).unwrap().id, sid);
    assert!(!stale(&l, Some(&ws), &side_now()), "a new version of the text");
    // a citation edit: title and authors
    let meta_path = l.source_dir(&sid).join("meta.json");
    let mut meta: Value = serde_json::from_slice(&std::fs::read(&meta_path).unwrap()).unwrap();
    meta["title"] = json!("Tides of the open bay");
    meta["authors"] = json!(["A. Writer"]);
    meta["last_checked"] = json!("2026-11-26T00:00:00Z");
    std::fs::write(&meta_path, serde_json::to_vec(&meta).unwrap()).unwrap();
    assert!(!stale(&l, Some(&ws), &side_now()), "a citation edit");
    assert_eq!(Labeller::new(Some(&l), Some(&ws)).page(&side_now()).1, fp.as_str().unwrap());

    // each label-bearing fact makes the page stale at once, and puts it back when undone
    let check = |what: &str, change: &dyn Fn(), undo: &dyn Fn()| {
        change();
        assert!(stale(&l, Some(&ws), &side_now()), "{what} makes the page stale");
        undo();
        assert!(!stale(&l, Some(&ws), &side_now()), "{what} undone");
    };
    let h = Handling::of(&ws, &home);
    let item = handling::source_item(&sid);
    check("a handling trait", &|| drop(h.operator_set(&item, Trait::Internal)), &|| drop(h.operator_clear(&item, Trait::Internal)));
    let set_meta = |k: &str, v: Value| {
        let mut m: Value = serde_json::from_slice(&std::fs::read(&meta_path).unwrap()).unwrap();
        m[k] = v;
        std::fs::write(&meta_path, serde_json::to_vec(&m).unwrap()).unwrap();
    };
    check("flagging it private", &|| set_meta("private", json!(true)), &|| set_meta("private", json!(false)));
    let rec_path = l.source_dir(&sid).join("capture.json");
    let was: Value = serde_json::from_slice(&std::fs::read(&rec_path).unwrap()).unwrap();
    let set_rights = || {
        let mut v = was.clone();
        v["rights"] = json!(if was["rights"] == "held" { "open" } else { "held" });
        std::fs::write(&rec_path, serde_json::to_vec(&v).unwrap()).unwrap();
    };
    check("changing its rights", &set_rights, &|| std::fs::write(&rec_path, serde_json::to_vec(&was).unwrap()).unwrap());
}

// ---- AC-11, AC-12, AC-13: the lift (`specs/141` §2.6, slice F) ---------------------------------------------------------------------

/// A writer that keeps its brief and answers as [`Declares`] does.
struct Keeps(std::sync::Mutex<Vec<String>>);
impl PageWriter for Keeps {
    fn write<'a>(&'a self, b: &'a str) -> WriterFuture<'a> {
        self.0.lock().unwrap().push(b.to_string());
        Declares.write(b)
    }
    fn rewrite<'a>(&'a self, d: &'a str, f: &'a [String]) -> WriterFuture<'a> {
        Declares.rewrite(d, f)
    }
}

const LANTERN: &str = "The vermilion lantern ledger is kept in the vault.";

/// A private research topic (its run read a private source) with a topic made from it, and the library at `mode`.
fn private_topic(mode: delphi_adapter::config::PrivateToModels) -> (tempfile::TempDir, PathBuf, PathBuf, Library, String) {
    let (t, home, ws) = home();
    std::fs::create_dir_all(ws.join("local")).unwrap();
    let l = Library::in_home(&home).with_workspace(&ws).with_private_to_models(mode);
    let secret = source(&l, &home, "p.md", "# Plans\n\nThe harbour plan moves the quay.\n", private());
    let topic = crate::research_record::Topic::begin(&ws, &crate::research_record::Begin { question: "Where is the lantern ledger kept?", asked_by: crate::research_record::Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: "r-1" }).unwrap();
    topic.page("r-1", "file:p", &secret, None).unwrap();
    topic.finish("r-1", "done", Some(&json!({"answer": LANTERN, "claims": []})), &[], None, 0).unwrap();
    topic.amend(|r| r["private"] = json!(true)).unwrap();
    let slug = l.topics_from_research(&ws, 1).into_iter().next().expect("a private research record makes a topic");
    (t, home, ws, l, slug)
}

const HARBOUR: &str = "Tidal gauges at the public quay are read every morning.";

/// A public claim gathered for the page: what a writer may still see under `deny`.
fn public_material(l: &Library, home: &Path) -> Gathered {
    let sid = source(l, home, "pub.md", "# Gauges\n\nTidal gauges at the public quay are read every morning.\n", cc0());
    let cid = claim(l, HARBOUR, &sid, "read every morning");
    Gathered { claims: vec![l.claim(&cid).unwrap()], ..Default::default() }
}

fn rebuild_topic(l: &Library, home: &Path, ws: &Path, slug: &str, w: &Keeps) -> Result<crate::library::topics::TopicEntry, String> {
    let side = l.topic_side(slug).unwrap();
    let mut seed = crate::topic_seed::assemble_linked(l, ws, &side);
    let gathered = public_material(l, home);
    seed.spans.extend(crate::topic_seed::of_material(&gathered).spans);
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(l.topic_rebuild(TopicRequest { slug, now: 10, settings: &cfg, style: bib::Format::Plain, gathered, gaps: vec![], seed, held: &crate::topic_seed::NoHeldText, cancel: None }, w, &Pass, &TokenLedger::new(1_000_000), &|| Ok(())))
}

/// AC-11: after the lift a private research record has a topic and a seed page labelled `library_private`; with `all` a foreign-family
/// writer's prompt and a foreign-family seat's evidence hold its text; with `deny` the writer's prompt holds none of it and the seed page
/// still does. Pools of one and two families: the seat check is asked for the host's own family and a foreign one.
#[test]
fn ac11_a_private_record_has_a_topic_and_a_seed_page_and_reaches_a_writer_by_the_setting() {
    use delphi_adapter::config::PrivateToModels::{All, Allow, Deny};
    let (_t, home, ws, l, slug) = private_topic(All);
    // the seed page: labelled, and it holds the private text whatever the setting
    let side = l.topic_side(&slug).unwrap();
    let seed = crate::topic_seed::assemble_linked(&l, &ws, &side);
    assert!(seed.spans.iter().any(|s| s.text.contains("vermilion lantern")) && !seed.private_labels.is_empty(), "{:?}", seed.spans);
    let cfg = PagesConfig::default();
    for mode in [All, Deny, Allow] {
        let lib = Library::in_home(&home).with_workspace(&ws).with_private_to_models(mode);
        let kept = lib.topic_seed_build(crate::library::topics::SeedRequest { slug: &slug, now: 5, settings: &cfg, style: bib::Format::Plain, seed: &seed, held: &crate::topic_seed::NoHeldText, gaps: &[], cancel: None }).unwrap();
        let _ = kept;
        let side = lib.topic_side(&slug).unwrap();
        assert!(side["label"]["marks"].as_array().unwrap().iter().any(|m| m == "library_private"), "{mode:?}: {}", side["label"]);
        assert!(page_md(&lib, &slug).contains("vermilion lantern"), "{mode:?}: the seed page carries the private record");
    }
    // the writer's prompt
    for (mode, reaches) in [(All, true), (Deny, false), (Allow, false)] {
        let lib = Library::in_home(&home).with_workspace(&ws).with_private_to_models(mode);
        let w = Keeps(Default::default());
        rebuild_topic(&lib, &home, &ws, &slug, &w).unwrap_or_else(|e| panic!("{mode:?}: the rebuild failed: {e}"));
        let briefs = w.0.lock().unwrap().join("\n");
        assert_eq!(briefs.contains("vermilion lantern"), reaches, "{mode:?}: the writer's brief");
        // the writer was called and was given the public claim under every setting
        assert!(!w.0.lock().unwrap().is_empty() && briefs.contains("Tidal gauges at the public quay"), "{mode:?}: the writer must be called with the public claim: {briefs}");
        // a model that is given the brief is given no private title or slug under `deny` and `allow`
        if !reaches {
            assert!(!briefs.contains("lantern ledger") && !briefs.contains(&slug), "{mode:?}: a private title or slug reached the writer: {briefs}");
        }
    }
    // the writer's request in a pool of two families (the coordinator's 141-E2 test gap, AC-11 §5 "pools of one and two families"):
    // the prompt as the writer receives it, for a route of the host's own family and for a foreign one, under each setting
    for (mode, foreign, reaches) in [(All, true, true), (All, false, true), (Allow, false, true), (Allow, true, false), (Deny, false, false), (Deny, true, false)] {
        let lib = Library::in_home(&home).with_workspace(&ws).with_private_to_models(mode).with_route_foreign(foreign);
        let w = Keeps(Default::default());
        rebuild_topic(&lib, &home, &ws, &slug, &w).unwrap_or_else(|e| panic!("{mode:?} foreign={foreign}: the rebuild failed: {e}"));
        let briefs = w.0.lock().unwrap().join("\n");
        assert!(!briefs.is_empty(), "{mode:?} foreign={foreign}: the writer was called");
        assert_eq!(briefs.contains("vermilion lantern"), reaches, "{mode:?} foreign={foreign}: the writer's request");
    }
    // a Council seat's evidence: the check no longer refuses under `all`, either family; `deny` still keeps a private entry out
    let private = json!({"private": true});
    for foreign in [false, true] {
        assert!(crate::egress::check_for_seat(&private, foreign, All).is_ok(), "all, foreign={foreign}");
        assert!(crate::egress::check_for_seat(&private, foreign, Deny).is_err(), "deny, foreign={foreign}");
    }
    assert!(crate::egress::check_for_seat(&private, false, Allow).is_ok() && crate::egress::check_for_seat(&private, true, Allow).is_err());
}

/// AC-12: a `confidential` item gathered for a page is in the writer's prompt and on the page, the page's headline is
/// `CONFIDENTIAL (internal)`, and every sink of §2.4 refuses it (an outbound send is held for a person, and with none is refused).
#[test]
fn ac12_a_confidential_item_is_in_the_prompt_and_on_the_page_and_no_sink_sends_it() {
    let (_t, home, ws) = home();
    let l = Library::in_home(&home).with_workspace(&ws);
    let sid = source(&l, &home, "t.md", "# Tides\n\nThe tide comes in twice a day.\n", cc0());
    let cid = claim(&l, "Ocean tides come twice a day.", &sid, "twice a day");
    let h = Handling::of(&ws, &home);
    let item = handling::claim_item(&cid);
    h.operator_set(&item, Trait::Confidential).unwrap();
    h.operator_set(&item, Trait::Internal).unwrap();
    let slug = l.topic_create("Ocean tides", Origin::Operator, 1_000).unwrap().slug;
    let g = Gathered { claims: vec![l.claim(&cid).unwrap()], ..Default::default() };
    let w = Keeps(Default::default());
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(l.topic_rebuild(TopicRequest { slug: &slug, now: 1_000, settings: &cfg, style: bib::Format::Plain, seed: crate::topic_seed::of_material(&g), gathered: g, gaps: vec![], held: &crate::topic_seed::NoHeldText, cancel: None }, &w, &Pass, &TokenLedger::new(1_000_000), &|| Ok(()))).unwrap();
    assert!(w.0.lock().unwrap().join("\n").contains("Ocean tides come twice a day"), "the confidential claim is in the writer's prompt");
    let md = page_md(&l, &slug);
    assert!(md.contains("Ocean tides come twice a day"), "{md}");
    assert!(split_page(&md).1.starts_with("> Handling: CONFIDENTIAL (internal)\n"), "{md}");
    let label = at_sink(&l, Some(&ws), &l.topic_side(&slug).unwrap());
    assert_eq!(label.headline(), "CONFIDENTIAL (internal)");
    for sink in Sink::ALL {
        let d = decide(&label, sink);
        if sink == Sink::Outbound {
            assert_eq!(d.kind, Kind::SendLabelled, "{}", sink.name());
        } else {
            assert!(d.refused(), "{} must refuse a confidential page: {:?}", sink.name(), d.kind);
        }
    }
    let page = l.pages_dir().join(format!("{slug}.md"));
    for s in [Sink::PageExport, Sink::Bundle, Sink::Xenia, Sink::Repository { internal_remote: false }] {
        let err = crate::egress::check_path(&home, Some(&ws), &page, s, crate::egress::Confirm::Nobody).unwrap_err();
        assert!(err.contains("refused"), "{}: {err}", s.name());
    }
}

/// AC-13: the lift's guard. Every sink of §2.4 is wired and names a proof test that is in its file, is a test and is not ignored; the
/// app's export test is too. The lift is built last, so a sink with no passing test fails this.
#[test]
fn the_lift_requires_every_sink_test() {
    use crate::egress::{SinkWired, SINKS};
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let proves = |file: &Path, name: &str| -> Result<(), String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let at = text.find(&format!("fn {name}(")).ok_or_else(|| format!("{}: no `fn {name}(`", file.display()))?;
        // the attribute and comment lines right above the function, and nothing past them
        let attrs: Vec<&str> = text[..at].lines().rev().skip(usize::from(!text[..at].ends_with('\n'))).take_while(|l| l.trim_start().starts_with("#[") || l.trim_start().starts_with("//")).collect();
        if attrs.iter().any(|l| l.contains("#[ignore") || l.contains("#[cfg")) {
            return Err(format!("{name} is ignored or cfg-disabled"));
        }
        if !attrs.iter().any(|l| l.trim() == "#[test]" || l.contains("#[tokio::test")) {
            return Err(format!("{name} is not a test"));
        }
        Ok(())
    };
    let mut bad: Vec<String> = Vec::new();
    for (sink, wired) in SINKS {
        match wired {
            SinkWired::Later { slice } => bad.push(format!("{} is wired by slice {slice}, not yet", sink.name())),
            SinkWired::Yes { proof, .. } => {
                if let Err(e) = proves(&crates.join(proof.0), proof.1) {
                    bad.push(format!("{}: {e}", sink.name()));
                }
            }
        }
    }
    if let Err(e) = proves(&crates.join("../app/src-tauri/src/sink.rs"), "export_refuses_a_private_page") {
        bad.push(format!("the app's page export: {e}"));
    }
    assert!(bad.is_empty(), "the lift needs every sink's test: {bad:?}");
    // the runner that makes them RUN (dev/lift-proofs.sh) names exactly the registered proofs and the app's
    let script = std::fs::read_to_string(crates.join("../dev/lift-proofs.sh")).expect("dev/lift-proofs.sh");
    // each registered proof, as the module path it is run under: `egress_sink_tests.rs` is `egress::sink_tests`, `artifacts.rs` is `artifacts::tests`
    let qualified = |file: &str, name: &str| -> String {
        let stem = Path::new(file).file_stem().unwrap().to_string_lossy().to_string();
        match stem.strip_prefix("egress_") {
            Some(rest) => format!("egress::{rest}::{name}"),
            None => format!("{stem}::tests::{name}"),
        }
    };
    let mut want: Vec<String> = SINKS.iter().filter_map(|(_, w)| if let SinkWired::Yes { proof, .. } = w { Some(qualified(proof.0, proof.1)) } else { None }).collect();
    want.sort_unstable();
    want.dedup();
    let mut have: Vec<String> = script.lines().filter_map(|l| l.trim().strip_suffix(" \\")).filter(|l| l.contains("::sink_")).map(String::from).collect();
    have.sort_unstable();
    assert_eq!(have, want, "dev/lift-proofs.sh must run exactly the registered proofs, by their qualified names");
    assert!(script.contains("--exact") && script.contains("\"$status\" -eq 0") && script.contains("sink::tests::export_refuses_a_private_page"), "each proof is run with --exact, needs a zero exit, and the app's export proof runs");
    // and the check itself fails on an ignored test and on a missing one
    let t = tempfile::tempdir().unwrap();
    let f = t.path().join("x.rs");
    std::fs::write(&f, "#[test]\n#[ignore]\nfn sink_a() {}\n\n#[test]\nfn sink_b() {}\n\nfn sink_c() {}\n").unwrap();
    assert!(proves(&f, "sink_a").is_err() && proves(&f, "sink_b").is_ok() && proves(&f, "sink_c").is_err() && proves(&f, "sink_d").is_err());
}

/// The red-team review of #1405, P0: under `all` a public page's writer is given no private neighbour in `TOPICS`, and the stored page,
/// which is what an export sends, holds no private topic's title or slug in its hatnote or "See also"; the label is not the only guard
/// because it does not read that navigation. Checked on the bytes the page export would send.
#[test]
fn a_public_page_names_no_private_topic_in_its_prompt_or_its_exported_bytes() {
    use delphi_adapter::config::PrivateToModels::All;
    let (_t, home, ws, l, private_slug) = private_topic(All);
    let private_title = l.topic_side(&private_slug).unwrap()["title"].as_str().unwrap().to_string();
    assert!(!private_title.is_empty());
    let g = public_material(&l, &home);
    // Titles that overlap: a shared content word with the private topic's title (a "See also" link), and one that begins with this
    // page's (a hatnote), the second named by a writer from private evidence (its stored label carries `library_private`).
    let words: Vec<&str> = private_title.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| w.len() > 4).collect();
    let shared = words.first().copied().unwrap_or("lantern").to_string();
    let slug = l.topic_create(&format!("{shared} gauges"), Origin::Operator, 1_000).unwrap().slug;
    let named = l.topic_create(&format!("{shared} gauges survey"), Origin::Operator, 1_000).unwrap().slug;
    let mut nside = l.topic_side(&named).unwrap();
    nside["label"] = serde_json::json!({"marks": ["library_private"], "from": {}, "fingerprint": "x"});
    l.write_topic_side(&named, &nside).unwrap();
    let named_title = nside["title"].as_str().unwrap().to_string();
    let (hat, also) = crate::library::topics::navigation(&slug, l.topic_side(&slug).unwrap()["title"].as_str().unwrap(), &l.navigation_topics(&slug, &l.topic_side(&slug).unwrap(), false));
    assert!(hat.is_none() && also.iter().all(|(s, _)| s != &private_slug && s != &named), "navigation names a private topic: {hat:?} {also:?}");
    let probe = crate::library::topics::navigation(&slug, l.topic_side(&slug).unwrap()["title"].as_str().unwrap(), &l.topic_sides().into_iter().map(|(s, v)| (s, v["title"].as_str().unwrap_or("").to_string())).collect::<Vec<_>>());
    assert!(probe.0.is_some() && !probe.1.is_empty(), "the fixture titles must overlap, or no link could render: {probe:?}");
    let w = Keeps(Default::default());
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(l.topic_rebuild(TopicRequest { slug: &slug, now: 1_000, settings: &cfg, style: bib::Format::Plain, seed: crate::topic_seed::of_material(&g), gathered: g, gaps: vec![], held: &crate::topic_seed::NoHeldText, cancel: None }, &w, &Pass, &TokenLedger::new(1_000_000), &|| Ok(()))).unwrap();
    let brief = w.0.lock().unwrap().join("\n");
    assert!(brief.contains("Tidal gauges at the public quay"), "the writer was called with the public claim: {brief}");
    assert!(!brief.contains(&private_title) && !brief.contains(&private_slug) && !brief.contains(&named_title) && !brief.contains(&named), "a private neighbour reached the writer's TOPICS: {brief}");
    let page = l.pages_dir().join(format!("{slug}.md"));
    crate::egress::check_path(&home, Some(&ws), &page, Sink::PageExport, crate::egress::Confirm::Nobody).expect("the public page may be exported");
    let bytes = std::fs::read_to_string(&page).unwrap();
    assert!(!bytes.contains(&private_title) && !bytes.contains(&private_slug) && !bytes.contains(&named_title) && !bytes.contains(&named), "the exported bytes name a private topic:\n{bytes}");
    let side = l.topic_side(&slug).unwrap();
    assert!(!side.to_string().contains(&private_slug) && !side["see_also"].to_string().contains(&private_title), "the stored navigation names a private topic: {side}");
}

/// The red-team review of #1405, P0: a page written under `all` that may hold private text is not given to a validator once the setting
/// is `deny` (or `allow`): its units are not judged, and the validator is never called.
#[test]
fn an_all_to_deny_switch_gives_a_validator_none_of_a_private_pages_units() {
    use delphi_adapter::config::PrivateToModels::{All, Allow, Deny};
    struct Counts(std::sync::atomic::AtomicUsize);
    impl PageValidator for Counts {
        fn validate<'a>(&'a self, q: &'a PageQuery) -> ValidatorFuture<'a> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Pass.validate(q)
        }
    }
    let (_t, home, ws, l, slug) = private_topic(All);
    let w = Keeps(Default::default());
    rebuild_topic(&l, &home, &ws, &slug, &w).unwrap();
    let side = l.topic_side(&slug).unwrap();
    assert!(l.page_holds_private(&side), "the page written under all may hold private text");
    let g = Gathered::default();
    for mode in [Deny, Allow] {
        let lib = Library::in_home(&home).with_workspace(&ws).with_private_to_models(mode);
        let v = Counts(Default::default());
        let t = crate::library::page_validate::TopicPage { gathered: &g, hatnote: None, see_also: Vec::new() };
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let r = rt.block_on(lib.mark_units(&slug, &v, &TokenLedger::new(1_000_000), &t, 10, None));
        assert!(r.as_ref().is_err_and(|e| e.contains("private")), "{mode:?}: {r:?}");
        assert_eq!(v.0.load(std::sync::atomic::Ordering::SeqCst), 0, "{mode:?}: the validator was called");
    }
}

/// The red-team review of #1405, round 3, P1: under `deny` an earlier private page does not keep a later public page from being judged;
/// the private page is passed over and left as it was.
#[test]
fn a_private_page_does_not_starve_the_idle_validator_of_a_public_one() {
    use delphi_adapter::config::PrivateToModels::{All, Deny};
    let (_t, home, ws, l, private_slug) = private_topic(All);
    let w = Keeps(Default::default());
    rebuild_topic(&l, &home, &ws, &private_slug, &w).unwrap();
    let public = l.topic_create("Zebra gauges", Origin::Operator, 1_000).unwrap().slug;
    let marks = || serde_json::json!({"page_version": 1, "revision": crate::library::page_validate::revision_of("b"), "body": "b", "units": [{"n": 1, "kind": "sentence", "text": "t", "cites": ["c-1"], "mark": "unchecked", "judged": false, "contested": false}]});
    let cid = public_material(&l, &home).claims[0]["id"].as_str().unwrap().to_string();
    for slug in [&private_slug, &public] {
        let mut side = l.topic_side(slug).unwrap();
        if slug == &public {
            side["material"] = serde_json::json!([{"id": cid}]);
        }
        side["version"] = serde_json::json!(1);
        side["validator"] = serde_json::json!({"marks": marks()});
        l.write_topic_side(slug, &side).unwrap();
    }
    let all = Library::in_home(&home).with_workspace(&ws).with_private_to_models(All);
    assert_eq!(all.next_page_to_judge().as_deref(), all.pages_with_unchecked_units().first().map(String::as_str));
    let deny = Library::in_home(&home).with_workspace(&ws).with_private_to_models(Deny);
    assert!(deny.pages_with_unchecked_units().contains(&private_slug), "the private page waits");
    assert_eq!(deny.next_page_to_judge().as_deref(), Some(public.as_str()), "the idle pass must reach the public page");

    // At the validator's dispatch (the red-team reads t_0158, t_0164): the production pass (`first_judged`) over a page stored public
    // whose material is private once gathered, then a public one. The first is refused by `mark_units` itself after gathering and left
    // as it was; the second is judged; the validator is called for the second only.
    struct Counts(std::sync::atomic::AtomicUsize);
    impl PageValidator for Counts {
        fn validate<'a>(&'a self, q: &'a PageQuery) -> ValidatorFuture<'a> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Pass.validate(q)
        }
    }
    let first = l.topic_create("Anchor gauges", Origin::Operator, 1_000).unwrap().slug;
    let mut side = l.topic_side(&first).unwrap();
    side["material"] = serde_json::json!([{"id": cid}]);
    side["version"] = serde_json::json!(1);
    side["validator"] = serde_json::json!({"marks": marks()});
    l.write_topic_side(&first, &side).unwrap();
    for s in [&first, &public] {
        std::fs::write(l.topic_file(s), "b\n").unwrap();
    }
    let before = l.topic_side(&first).unwrap();
    let public_g = public_material(&l, &home);
    let mut private_g = public_material(&l, &home);
    private_g.sources.push(("x".into(), json!({"private": true}), String::new()));
    let v = Counts(Default::default());
    let ledger = TokenLedger::new(1_000_000);
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let judged_order = std::sync::Mutex::new(Vec::new());
    let out = rt.block_on(crate::library::page_validate::first_judged(vec![first.clone(), public.clone()], |slug| {
        let (deny, v, ledger, judged_order) = (&deny, &v, &ledger, &judged_order);
        let g = if slug == first { &private_g } else { &public_g };
        async move {
            let calls = v.0.load(std::sync::atomic::Ordering::SeqCst);
            let t = crate::library::page_validate::TopicPage { gathered: g, hatnote: None, see_also: Vec::new() };
            let r = deny.mark_units(&slug, v, ledger, &t, 10, None).await;
            judged_order.lock().unwrap().push((slug, v.0.load(std::sync::atomic::Ordering::SeqCst) - calls, r.is_ok(), r.as_ref().err().cloned()));
            r
        }
    }));
    let order = judged_order.into_inner().unwrap();
    assert_eq!(order.len(), 2, "both candidates were tried: {order:?}");
    assert_eq!((order[0].1, order[0].2), (0, false), "the first was refused after gathering, with no validator call: {order:?}");
    assert!(order[1].1 > 0 && order[1].2 && out.is_some(), "the next was judged: {order:?}");
    assert_eq!(l.topic_side(&first).unwrap()["validator"], before["validator"], "the refused page is left as it was");
}

/// The red-team review of #1405, round 3, P0: a draft replayed after an `all` -> `deny` switch is judged against the evidence as fully
/// assembled; when that holds private text no validator request is made.
#[test]
fn a_replayed_draft_with_private_evidence_reaches_no_validator_under_deny() {
    use delphi_adapter::config::PrivateToModels::{All, Deny};
    struct Counts(std::sync::atomic::AtomicUsize);
    impl PageValidator for Counts {
        fn validate<'a>(&'a self, q: &'a PageQuery) -> ValidatorFuture<'a> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Pass.validate(q)
        }
    }
    let (_t, home, ws, l, _slug) = private_topic(All);
    // an eligible logged entry (a public topic, a whole manifest with no labels), the same in both arms: only the gathered evidence
    // differs, so the refusal tested is the evidence's (the red-team read t_0168)
    let slug = l.topic_create("Harbour gauges", Origin::Operator, 1).unwrap().slug;
    let public = public_material(&l, &home);
    let cid = public.claims[0]["id"].as_str().unwrap().to_string();
    let mut side = l.topic_side(&slug).unwrap();
    side["material"] = json!([{"id": cid}]);
    l.write_topic_side(&slug, &side).unwrap();
    let origin = side[crate::topic_origin::SIDE_KEY].clone();
    let manifest = crate::topic_origin::manifest_digest::<Value>(&[], std::slice::from_ref(&origin), &json!({"marks": []}));
    let entry = json!({"topic": "Harbour gauges", "topic_slug": slug, "draft": format!("Tidal gauges at the public quay are read every morning [{cid}]."), "origin_record": origin, "brief_items": [], "brief_label": {"marks": []}, "origin_records": [origin], "brief_manifest": manifest});
    let mut private = public.clone();
    private.sources.push(("x".into(), json!({"private": true}), String::new()));
    for (mode, g, refused) in [(Deny, &private, true), (Deny, &public, false), (All, &private, false)] {
        let lib = Library::in_home(&home).with_workspace(&ws).with_private_to_models(mode).quiet();
        assert!(mode == All || lib.replay_target(&entry, true).is_ok(), "{mode:?}: the entry itself is eligible: {:?}", lib.replay_target(&entry, true));
        let v = Counts(Default::default());
        let t = crate::library::page_validate::TopicPage { gathered: g, hatnote: None, see_also: Vec::new() };
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let r = rt.block_on(lib.replay_topic_draft(&entry, &v, &TokenLedger::new(1_000_000), &t));
        let calls = v.0.load(std::sync::atomic::Ordering::SeqCst);
        if refused {
            assert_eq!((r.outcome, calls), (crate::library::page_validate::REPLAY_NOT_JUDGED, 0), "{mode:?}: {r:?}");
            assert!(r.reasons.iter().any(|x| x.contains("the evidence holds private text")), "{mode:?}: refused for the evidence: {:?}", r.reasons);
        } else {
            assert!(!r.reasons.iter().any(|x| x.contains("private")), "{mode:?}: not refused for privacy: {:?}", r.reasons);
            assert!(calls > 0, "{mode:?}: the allowed control reaches the validator: {r:?}");
        }
    }
}

/// Round 4, P0: a topic with a stored private label that follows only public research is not sent to a writer under its own title.
#[test]
fn a_rebuild_under_deny_masks_the_title_of_a_topic_with_a_stored_private_label() {
    use delphi_adapter::config::PrivateToModels::Deny;
    let (_t, home, ws) = home();
    let l = Library::in_home(&home).with_workspace(&ws).with_private_to_models(Deny);
    let g = public_material(&l, &home);
    let slug = l.topic_create("Zephyr quartz survey", Origin::Operator, 1_000).unwrap().slug;
    let mut side = l.topic_side(&slug).unwrap();
    side["label"] = serde_json::json!({"marks": ["library_private"], "from": {}, "fingerprint": "x"});
    l.write_topic_side(&slug, &side).unwrap();
    let w = Keeps(Default::default());
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(l.topic_rebuild(TopicRequest { slug: &slug, now: 1_000, settings: &cfg, style: bib::Format::Plain, seed: crate::topic_seed::of_material(&g), gathered: g, gaps: vec![], held: &crate::topic_seed::NoHeldText, cancel: None }, &w, &Pass, &TokenLedger::new(1_000_000), &|| Ok(()))).unwrap();
    let brief = w.0.lock().unwrap().join("\n");
    assert!(brief.contains("Tidal gauges at the public quay"), "the writer was called: {brief}");
    assert!(!brief.contains("Zephyr") && !brief.contains("quartz"), "the stored private title reached the writer: {brief}");
}

/// Round 4, P0: the replay decision under `deny` and `allow` refuses a draft the log classed private and a legacy draft (no class, no
/// stable id), finds an eligible one by its slug whatever its title now is, and an eligible draft reaches the validator.
#[test]
fn the_replay_decision_refuses_private_and_legacy_drafts_and_admits_an_eligible_one() {
    use delphi_adapter::config::PrivateToModels::{All, Allow, Deny};
    struct Counts(std::sync::atomic::AtomicUsize);
    impl PageValidator for Counts {
        fn validate<'a>(&'a self, q: &'a PageQuery) -> ValidatorFuture<'a> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Pass.validate(q)
        }
    }
    let (_t, home, ws) = home();
    let l = Library::in_home(&home).with_workspace(&ws).with_private_to_models(All);
    let g = public_material(&l, &home);
    let slug = l.topic_create("Harbour gauges", Origin::Operator, 1_000).unwrap().slug;
    let mut side = l.topic_side(&slug).unwrap();
    side["material"] = serde_json::json!([{"id": g.claims[0]["id"]}]);
    l.write_topic_side(&slug, &side).unwrap();
    let private = serde_json::json!({"topic": "Harbour gauges", "topic_slug": slug, "private_brief": true, "draft": "x"});
    let legacy = serde_json::json!({"topic": "Harbour gauges", "draft": "x"});
    let origin = l.topic_side(&slug).unwrap()[crate::topic_origin::SIDE_KEY].clone();
    let manifest = crate::topic_origin::manifest_digest::<Value>(&[], std::slice::from_ref(&origin), &serde_json::json!({"marks": []}));
    let eligible = serde_json::json!({"topic": "An old title", "topic_slug": slug, "private_brief": false, "draft": "Tidal gauges at the public quay are read every morning.", "origin_record": origin, "brief_items": [], "brief_label": {"marks": []}, "origin_records": [origin], "brief_manifest": manifest});
    for mode in [Deny, Allow] {
        let lib = Library::in_home(&home).with_workspace(&ws).with_private_to_models(mode);
        assert!(lib.replay_target(&private, true).is_err() && lib.replay_target(&legacy, true).is_err(), "{mode:?}");
        let (found, _) = lib.replay_target(&eligible, true).expect("an eligible draft is found by its slug");
        assert_eq!(found, slug);
        let v = Counts(Default::default());
        let t = crate::library::page_validate::TopicPage { gathered: &g, hatnote: None, see_also: Vec::new() };
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let _ = rt.block_on(lib.replay_topic_draft(&eligible, &v, &TokenLedger::new(1_000_000), &t));
        assert!(v.0.load(std::sync::atomic::Ordering::SeqCst) > 0, "{mode:?}: the eligible control reaches the validator");
    }
    assert!(Library::in_home(&home).with_workspace(&ws).with_private_to_models(All).replay_target(&legacy, false).is_ok(), "under all a legacy draft is found by title");
}

/// Round 4, P0: the log saves the brief's class and the topic's stable id with a failed draft.
#[test]
fn a_failed_draft_is_logged_with_its_briefs_class_and_the_topics_slug() {
    use delphi_adapter::config::PrivateToModels::All;
    struct Uncited;
    impl PageWriter for Uncited {
        fn write<'a>(&'a self, _: &'a str) -> WriterFuture<'a> {
            Box::pin(async move { Ok("---\nhandling: []\n---\n# Tides\n\nOther studies are less optimistic [c-ffffffffffffffff].\n\n<!-- page: kind=article; handling=none -->\n".to_string()) })
        }
        fn rewrite<'a>(&'a self, d: &'a str, _: &'a [String]) -> WriterFuture<'a> {
            Box::pin(async move { Ok(d.to_string()) })
        }
    }
    let (_t, home, ws, l, slug) = private_topic(All);
    let side = l.topic_side(&slug).unwrap();
    let mut seed = crate::topic_seed::assemble_linked(&l, &ws, &side);
    let gathered = public_material(&l, &home);
    seed.spans.extend(crate::topic_seed::of_material(&gathered).spans);
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let res = rt.block_on(l.topic_rebuild(TopicRequest { slug: &slug, now: 10, settings: &cfg, style: bib::Format::Plain, gathered, gaps: vec![], seed, held: &crate::topic_seed::NoHeldText, cancel: None }, &Uncited, &Pass, &TokenLedger::new(1_000_000), &|| Ok(())));
    let failed = l.failed_drafts(None);
    assert!(!failed.is_empty(), "the rejected draft is logged: {:?} {}", res.map(|e| e.slug), std::fs::read_to_string(home.join("library/log.jsonl")).unwrap_or_default().lines().last().unwrap_or(""));
    assert!(failed.iter().all(|f| f["data"]["private_brief"] == true && f["data"]["topic_slug"] == slug.as_str()), "{failed:?}");
}

/// Round 4, P1: a page refused only after fresh gathering (stored public, evidence private now) leaves the idle pass free to try the next.
#[test]
fn a_page_refused_after_gathering_is_followed_by_the_next_candidate() {
    assert!(crate::library::page_validate::is_privacy_refusal("the evidence holds private text and [library] private_to_models is `deny`: the page's units are not given to a validator"));
    assert!(crate::library::page_validate::is_privacy_refusal("the page's material holds private text and [library] private_to_models is `deny`: its units are not given to a validator"));
    assert!(!crate::library::page_validate::is_privacy_refusal("no model may judge now"));
}
