//! `specs/139` §10, amendment A1: a seed from passages alone (AC-A1).

use super::*;
use crate::library::page_validate::{PageWriter, WriterFuture};
use crate::research_record::{Asker, Begin, Topic};
use crate::topic_seed::{assemble_linked, seed_page, NoHeldText, Row, OUTLINE_BANNER, OUTLINE_LEAD, SEED_BANNER, WAITING};
use std::sync::Mutex;

const QUESTION: &str = "Why do harbour tides lag?";

/// Three sources that hold citable text, each with headings of its own and sentences under them.
const SOURCES: [(&str, &str); 3] = [
    ("quay.md", "# Quay gauge notes\n\n## Arrival times\n\nWater at the quay arrives sixty minutes after the open coast on most days of the year.\n\n## Instruments\n\nThe quay gauge is a float in a stilling well that the keeper reads each morning.\n"),
    ("basin.md", "# Basin survey\n\n## Depth of the basin\n\nThe basin is shallow, and a shallow channel slows the tide as it fills the harbour.\n\n### Silt\n\nSilt builds up near the inner wall and makes the channel shallower each winter.\n"),
    ("almanac.md", "# Harbour almanac\n\nThe almanac lists the high water times for each day, and they run an hour behind the coast.\n"),
];

/// A writer that keeps every brief and writes, per source record it is given, the first sentence of a source that the record's passage
/// holds, cited by the record's marker.
struct FromSources(Mutex<Vec<String>>);

impl PageWriter for FromSources {
    fn write<'a>(&'a self, b: &'a str) -> WriterFuture<'a> {
        self.0.lock().unwrap().push(b.to_string());
        let lines: Vec<&str> = b.lines().collect();
        let mut out = String::from("# Harbour tides\n\n");
        for (i, l) in lines.iter().enumerate() {
            let Some(rest) = l.strip_prefix("RECORD s-") else { continue };
            let id = rest.split(' ').next().unwrap_or("");
            let passage = lines.get(i + 1).copied().unwrap_or("");
            if let Some(p) = SOURCES.iter().filter_map(|(_, t)| t.lines().find(|x| x.ends_with('.'))).find(|s| passage.contains(*s)) {
                out.push_str(&format!("{} [s-{}]\n\n", p.trim(), id));
            }
        }
        Box::pin(async move { Ok(out) })
    }
    fn rewrite<'a>(&'a self, d: &'a str, _f: &'a [String]) -> WriterFuture<'a> {
        let d = d.to_string();
        Box::pin(async move { Ok(d) })
    }
}

struct Fx {
    _t: tempfile::TempDir,
    ws: PathBuf,
    lib: Library,
    sources: Vec<String>,
    slug: String,
}

/// A research topic whose run read `texts` (by file name and text) and drew no claim: no answer, finding or note gives its seed a span.
fn fx(texts: &[(&str, &str)]) -> Fx {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().to_path_buf();
    let ws = home.join("workspaces/w");
    std::fs::create_dir_all(&ws).unwrap();
    let lib = Library::in_home(&home).with_workspace(&ws);
    let mut sources = Vec::new();
    for (name, text) in texts {
        let p = home.join(name);
        std::fs::write(&p, text).unwrap();
        sources.push(lib.add_file(&p, &crate::library::AddOpts { licence: Some("CC0-1.0".into()), ..Default::default() }, &crate::library::Budgets::default()).unwrap().id);
    }
    let topic = Topic::begin(&ws, &Begin { question: QUESTION, asked_by: Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: "r-1" }).unwrap();
    for (i, s) in sources.iter().enumerate() {
        topic.page("r-1", &format!("https://e.org/{i}"), s, None).unwrap();
    }
    let answer = format!("{} {} page(s) were read and none stated an answer. (not validated)", crate::topic_seed::NO_CLAIM, sources.len());
    topic.finish("r-1", "done", Some(&json!({"answer": answer, "claims": []})), &[], None, 0).unwrap();
    let slug = lib.topics_from_research(&ws, 1).remove(0);
    Fx { _t: t, ws, lib, sources, slug }
}

/// AC-A1, third item: the outline seed carries no sentence beyond titles and headings, and passes the seed check.
#[test]
fn the_outline_seed_holds_only_titles_and_headings_and_passes_the_seed_check() {
    let f = fx(&SOURCES);
    let side = f.lib.topic_side(&f.slug).unwrap();
    let seed = assemble_linked(&f.lib, &f.ws, &side);
    assert!(seed.is_outline(), "{:?}", seed.spans);
    assert_eq!(seed.counts()[..4], [0, 0, 0, 0], "no answer, finding or note gives a span");
    let mut want = f.sources.clone();
    want.sort();
    assert_eq!(seed.outline_sources(), want, "one section per source, by id");
    assert!(seed.named_sources.is_empty(), "a source with a section is not only named");
    assert!(seed.records().is_empty() && seed.citable_records().is_empty(), "an outline span is no record: a source is cited for its title only");

    let page = seed_page(side["title"].as_str().unwrap(), &seed, &NoHeldText).unwrap();
    assert!(page.dropped.is_empty(), "{:?}", page.dropped);
    assert_eq!(page.cited.len(), 3, "each source is cited, the lead is not: {:?}", page.cited);
    // Every line is the page's title, the lead (the question), a source's title or one of its headings: no sentence of a source.
    let mut allowed: Vec<String> = vec![QUESTION.to_string(), side["title"].as_str().unwrap().to_string()];
    // A file source's title is its file name; its `# ` heading is one of its headings.
    allowed.extend(SOURCES.iter().map(|(name, _)| name.to_string()));
    for (_, text) in SOURCES {
        allowed.extend(text.lines().filter_map(|l| l.trim_start_matches('#').strip_prefix(' ')).filter(|l| l.len() < 40 && !l.ends_with('.')).map(String::from));
    }
    for line in page.body.lines().filter(|l| !l.trim().is_empty()) {
        let words = crate::library::page_check::strip_markers(line);
        let words = words.trim().trim_start_matches('#').trim_start_matches("- ").trim();
        assert!(allowed.iter().any(|a| a == words), "a line beyond titles and headings: {line:?}\n{}", page.body);
    }
    for (_, text) in SOURCES {
        for sentence in text.lines().filter(|l| l.ends_with('.')) {
            assert!(!page.body.contains(sentence), "{sentence}");
        }
    }
    assert!(page.body.contains("## basin.md\n\n- Basin survey\n- Depth of the basin\n- Silt ["), "{}", page.body);
    assert!(page.body.contains(&format!("\n\n{QUESTION}\n\n")), "the question is the lead, with no marker: {}", page.body);
    assert!(seed.spans.iter().any(|s| s.kind == OUTLINE_LEAD));

    // Stored as the seed page: the outline banner, a bibliography of the three sources, outcome `seed`, no model.
    let cfg = PagesConfig::default();
    let built = f.lib.topic_seed_build(SeedRequest { slug: &f.slug, now: 100, settings: &cfg, style: bib::Format::Plain, seed: &seed, held: &NoHeldText, gaps: &[], cancel: None }).unwrap();
    assert_eq!(built.outcome.as_deref(), Some("seed"));
    let md = std::fs::read_to_string(f.lib.pages_dir().join(format!("{}.md", f.slug))).unwrap();
    assert!(md.contains(OUTLINE_BANNER) && OUTLINE_BANNER.contains("outline from sources; not validated") && !md.contains(SEED_BANNER), "{md}");
    for title in ["quay.md", "basin.md", "almanac.md"] {
        assert!(md.matches(title).count() >= 2, "a section and a bibliography row: {title}\n{md}");
    }
    let listed = f.lib.topic_pages(&DueCtx { ws: Some(&f.ws), now: 101, index: false }).remove(0);
    assert!(!listed.waiting && listed.due.as_deref() == Some(SEED_EXPANSION), "{listed:?}");
}

/// AC-A1, first item: a topic with three citable sources and no answer gets an outline seed, and its rebuild reaches the writer, who
/// writes from the sources' passages; every check applies and the page passes.
#[test]
fn a_topic_with_three_citable_sources_and_no_answer_reaches_the_writer() {
    let f = fx(&SOURCES);
    let side = f.lib.topic_side(&f.slug).unwrap();
    assert_eq!(f.lib.topic_due(&side, &DueCtx { ws: Some(&f.ws), now: 10, index: false }).as_deref(), Some("not built yet"), "not waiting for material");
    let seed = assemble_linked(&f.lib, &f.ws, &side);
    assert!(seed.is_outline() && f.lib.topic_has_citable_evidence(&seed, &side));
    let g = f.lib.topic_gather_library(&side, Some(&f.ws));
    let cfg = PagesConfig::default();
    let w = FromSources(Mutex::new(Vec::new()));
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let built = rt
        .block_on(f.lib.topic_rebuild(TopicRequest { slug: &f.slug, now: 100, settings: &cfg, style: bib::Format::Plain, gathered: g, gaps: vec![], seed, held: &NoHeldText, cancel: None }, &w, &rebuild_tests::Pass, &TokenLedger::new(1_000_000), &|| Ok(())))
        .unwrap();
    assert_eq!(built.outcome.as_deref(), Some("pass"), "{built:?}");
    let briefs = w.0.lock().unwrap().clone();
    assert_eq!(briefs.len(), 1, "the writer is asked once");
    let brief = &briefs[0];
    // The sources' passages are its records; none is listed for its title only.
    for s in &f.sources {
        assert!(brief.contains(&format!("RECORD s-{s} |")), "{s}: {brief}");
    }
    assert!(!brief.contains(crate::library::page_search::SOURCES_READ), "{brief}");
    assert!(brief.contains("sixty minutes after the open coast"), "a passage, not only a heading: {brief}");
    // The seed reaches it as the outline: the headings under each source's title, re-pointed to the source.
    let at = brief.rfind("\nDRAFT TO EXPAND (").expect("the draft is in the brief");
    let draft = &brief[at..];
    assert!(draft.contains("## basin.md") && draft.contains("- Depth of the basin") && draft.contains(QUESTION), "{draft}");
    assert!(f.sources.iter().all(|s| draft.contains(&format!("[s-{s}]"))), "{draft}");
    let md = std::fs::read_to_string(f.lib.pages_dir().join(format!("{}.md", f.slug))).unwrap();
    assert!(md.contains("sixty minutes after the open coast") && !md.contains(OUTLINE_BANNER), "{md}");
}

/// AC-A1, second item: a topic whose sources hold no citable text, and no answer, is still waiting for material.
#[test]
fn a_topic_with_no_citable_source_still_waits_for_material() {
    let f = fx(&[("menu.md", "# Menu\n\n[Home](https://e.org/) [About](https://e.org/about) [Contact](https://e.org/contact)\n")]);
    let side = f.lib.topic_side(&f.slug).unwrap();
    let seed = assemble_linked(&f.lib, &f.ws, &side);
    assert!(seed.is_empty() && !seed.is_outline(), "{:?}", seed.spans);
    assert_eq!(seed.named_sources, f.sources, "read for its title only");
    let cfg = PagesConfig::default();
    let err = f.lib.topic_seed_build(SeedRequest { slug: &f.slug, now: 10, settings: &cfg, style: bib::Format::Plain, seed: &seed, held: &NoHeldText, gaps: &[], cancel: None }).unwrap_err();
    assert!(err.starts_with(WAITING) && err.contains("no source it read holds citable text"), "{err}");
    let listed = f.lib.topic_pages(&DueCtx { ws: Some(&f.ws), now: 11, index: false }).remove(0);
    assert!(listed.waiting && listed.due.is_none(), "{listed:?}");
    assert!(!f.lib.pages_dir().join(format!("{}.md", f.slug)).exists());
}

/// The outline seed is only for a topic whose rows 1 to 4 give nothing: once an answer gives a span, the seed is the ordinary one and
/// the outline page is due.
#[test]
fn an_answer_replaces_the_outline_and_makes_the_page_due() {
    let f = fx(&SOURCES);
    let cfg = PagesConfig::default();
    let seed = assemble_linked(&f.lib, &f.ws, &f.lib.topic_side(&f.slug).unwrap());
    f.lib.topic_seed_build(SeedRequest { slug: &f.slug, now: 100, settings: &cfg, style: bib::Format::Plain, seed: &seed, held: &NoHeldText, gaps: &[], cancel: None }).unwrap();
    let topic = crate::research_record::find(&f.ws, f.lib.topic_side(&f.slug).unwrap()["research_topics"][0].as_str().unwrap()).unwrap();
    topic.amend(|_| {}).unwrap();
    std::fs::write(topic.answer_path(), "Harbour tides lag because the basin is shallow.\n").unwrap();
    let side = f.lib.topic_side(&f.slug).unwrap();
    let now = assemble_linked(&f.lib, &f.ws, &side);
    assert!(!now.is_outline() && now.spans.iter().any(|s| s.row == Row::Answer), "{:?}", now.spans);
    let due = f.lib.topic_due(&side, &DueCtx { ws: Some(&f.ws), now: 101, index: false });
    assert!(due.is_some() && due.as_deref() != Some(SEED_EXPANSION), "{due:?}");
}
