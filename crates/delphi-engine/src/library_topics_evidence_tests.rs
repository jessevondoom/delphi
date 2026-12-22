//! `specs/144` slice D: pages built from evidence (§2.7 items 1 to 4; AC-14, AC-17).

use super::*;
use crate::egress::{Confirm, Sink};
use crate::label::Mark;
use crate::library::page_validate::{support_all, PageQuery, PageValidator, PageWriter, ValidatorFuture, ValidatorReply, WriterFuture, NOT_GIVEN};
use crate::research_record::{Asker, Begin, Topic};
use crate::topic_seed::{assemble_linked, NoHeldText, Row};
use std::sync::Mutex;

/// The source the research rests on. No word of it is in the topic's question, so the library's own gather does not find it: only
/// the topic's evidence pack brings it to the writer.
const QUAY: &str = "# Gauge notes\n\nWater at the quay arrives sixty minutes after the coast. Gauges at the quay show it every day.\n\nA second paragraph about boats moored in the basin at night.\n";
/// A source the run read and no claim quotes.
const KEEPER: &str = "# Keeper notes\n\nThe keeper logs the gauge every morning at six and keeps the book in the office.\n";
/// A source the writer is never given.
const BEES: &str = "# Bees\n\nBees dance to tell the hive where flowers are found in spring.\n";

struct Fx {
    _t: tempfile::TempDir,
    home: PathBuf,
    ws: PathBuf,
    lib: Library,
    quay: String,
    keeper: String,
    claim: String,
    slug: String,
    topic: Topic,
}

fn add(lib: &Library, dir: &Path, name: &str, text: &str) -> String {
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    lib.add_file(&p, &crate::library::AddOpts { licence: Some("CC0-1.0".into()), ..Default::default() }, &crate::library::Budgets::default()).unwrap().id
}

/// A research topic whose run read the quay notes and the keeper's, kept one claim anchored in the quay notes, and answered in two
/// paragraphs: one that names the claim, one that rests on nothing.
fn fx() -> Fx {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().to_path_buf();
    let ws = home.join("workspaces/w");
    std::fs::create_dir_all(ws.join("local")).unwrap();
    let lib = Library::in_home(&home).with_workspace(&ws);
    let quay = add(&lib, &home, "quay.md", QUAY);
    let keeper = add(&lib, &home, "keeper.md", KEEPER);
    let quote = "Water at the quay arrives sixty minutes after the coast.";
    let claim = lib.add_claim(quote, &Default::default(), &[crate::library::claims::AnchorSpec { source_id: quay.clone(), locator: Some("¶1".into()), quote: quote.into(), ..Default::default() }]).unwrap()["id"].as_str().unwrap().to_string();
    let topic = Topic::begin(&ws, &Begin { question: "Why is the harbour tide late?", asked_by: Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: "r-1" }).unwrap();
    topic.page("r-1", "https://example.org/quay", &quay, None).unwrap();
    topic.page("r-1", "file:keeper", &keeper, None).unwrap();
    let answer = format!("The harbour tide is an hour late at the quay [{claim}].\n\nThe keeper blames the moon for the delay.");
    topic.finish("r-1", "done", Some(&json!({"answer": answer, "claims": [&claim]})), std::slice::from_ref(&claim), None, 0).unwrap();
    crate::evidence_pack::write(&lib, &topic).unwrap();
    let slug = lib.topics_from_research(&ws, 1).remove(0);
    Fx { _t: t, home, ws, lib, quay, keeper, claim, slug, topic }
}

/// A writer that keeps its brief and answers with one fixed draft.
struct Writer {
    draft: String,
    briefs: Mutex<Vec<String>>,
}
impl PageWriter for Writer {
    fn write<'a>(&'a self, b: &'a str) -> WriterFuture<'a> {
        self.briefs.lock().unwrap().push(b.to_string());
        let d = self.draft.clone();
        Box::pin(async move { Ok(d) })
    }
    fn rewrite<'a>(&'a self, d: &'a str, _f: &'a [String]) -> WriterFuture<'a> {
        let d = d.to_string();
        Box::pin(async move { Ok(d) })
    }
}

/// A validator that keeps what it was shown and supports every unit with its first cited record's source text.
#[derive(Default)]
struct Shown(Mutex<Vec<(String, bool, Vec<String>)>>);
impl PageValidator for Shown {
    fn validate<'a>(&'a self, q: &'a PageQuery) -> ValidatorFuture<'a> {
        *self.0.lock().unwrap() = q.material.iter().map(|m| (m.id.clone(), m.cited, m.parts.iter().map(|p| p.shown.clone()).collect())).collect();
        let assertions = support_all(q);
        Box::pin(async move { Ok(ValidatorReply { assertions, model: "m".into(), family: "f".into(), tokens: 10 }) })
    }
}

fn rebuild(f: &Fx, w: &Writer, v: &Shown, now: u64) -> Result<TopicEntry, String> {
    let side = f.lib.topic_side(&f.slug).unwrap();
    let seed = assemble_linked(&f.lib, &f.ws, &side);
    let g = f.lib.topic_gather_library(&side, Some(&f.ws));
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(f.lib.topic_rebuild(TopicRequest { slug: &f.slug, now, settings: &cfg, style: bib::Format::Plain, gathered: g, gaps: vec![], seed, held: &NoHeldText, cancel: None }, w, v, &TokenLedger::new(1_000_000), &|| Ok(())))
}

fn writer(draft: String) -> Writer {
    Writer { draft, briefs: Mutex::new(Vec::new()) }
}

/// AC-14: a topic page is written from the topic's evidence merged (its evidence pack brings the quay notes and the claim the library's
/// own gather did not find); the seed reaches the writer as an outline whose markers are re-pointed to the claims the answer rests on,
/// and the answer's unmarked paragraph comes with no marker; the validator is shown that same evidence, with the passage the writer saw,
/// and the topic's claims; the sidecar names the pack. The page is never written from the previous page: the canary test
/// `expand_tests::no_brief_holds_text_of_the_previous_page` stands for §2.3 item 6 of `specs/139`.
#[test]
fn a_topic_page_is_written_from_merged_evidence_with_the_seed_as_an_outline() {
    let f = fx();
    let side = f.lib.topic_side(&f.slug).unwrap();
    let before = f.lib.topic_gather_library(&side, Some(&f.ws));
    assert!(!before.sources.iter().any(|(id, _, _)| *id == f.quay), "the library's gather alone does not find the quay notes");
    let w = writer(format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [s-{}].\n", f.quay));
    let v = Shown::default();
    let built = rebuild(&f, &w, &v, 100).unwrap();
    assert_eq!(built.outcome.as_deref(), Some("pass"), "{built:?}");
    let brief = w.briefs.lock().unwrap().remove(0);
    // The pack's evidence: the claim and the paragraph of the quay notes that holds its quote, as a record.
    let record = format!("RECORD s-{} |", f.quay);
    let at = brief.find(&record).unwrap_or_else(|| panic!("the pack's source is a record:\n{brief}"));
    assert!(brief[at..].contains("Water at the quay arrives sixty minutes after the coast. Gauges at the quay show it every day."), "{brief}");
    assert!(brief.contains(&format!("RECORD {} |", f.claim)), "{brief}");
    // The seed as outline: structure and order, the answer's markers re-pointed to the claim, the unmarked prose with no marker.
    let draft = &brief[brief.rfind("\nDRAFT TO EXPAND (").expect("the outline is in the brief")..];
    let seed = assemble_linked(&f.lib, &f.ws, &side);
    let answer = seed.spans.iter().find(|s| s.row == Row::Answer).unwrap().label.clone();
    assert!(draft.contains(&format!("The harbour tide is an hour late at the quay. [{}]", f.claim)) || draft.contains(&format!("The harbour tide is an hour late at the quay [{}]", f.claim)), "{draft}");
    assert!(!draft.contains(&answer), "the answer's own marker is gone: {draft}");
    assert!(!draft.contains(&format!("({})", f.claim)), "the claim marks in the prose are taken out: {draft}");
    let unmarked = draft.lines().find(|l| l.contains("blames the moon")).unwrap();
    assert!(!unmarked.contains('['), "text that rests on nothing carries no marker: {unmarked}");
    assert!(brief.contains(OUTLINE_NOTE));
    // The validator: the writer's evidence and the contradicting records, nothing else; the cited source with the cut the writer saw.
    let shown = v.0.lock().unwrap().clone();
    let g = {
        let mut g = f.lib.expansion_material(&seed, f.lib.topic_gather_library(&side, Some(&f.ws)));
        f.lib.merge_packs(&mut g, &side);
        g
    };
    let given = writer_evidence(&g);
    let stored = f.lib.topic_side(&f.slug).unwrap();
    let contradicting: Vec<&str> = stored[CONTRADICTING].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    for (id, _, _) in &shown {
        assert!(given.contains(id) || contradicting.contains(&id.as_str()), "the validator was shown `{id}`, which the writer was not given");
    }
    let (_, cited, parts) = shown.iter().find(|(id, _, _)| *id == format!("s-{}", f.quay)).expect("the cited source is shown");
    let cut = g.sources.iter().find(|(id, _, _)| *id == f.quay).unwrap().2.clone();
    assert!(*cited && parts == &vec![cut], "{parts:?}");
    // The A4 fix (2026-11-29): a record the writer was given that no judged unit cites and that is not a contradicting record (a claim
    // of the topic) is not shown. The page cites only the quay notes, so the evidence pack's claim stays out.
    assert!(!shown.iter().any(|(id, _, _)| *id == f.claim), "a given record no judged unit cites is not shown: {shown:?}");
    for (id, cited, _) in &shown {
        assert!(*cited || contradicting.contains(&id.as_str()) || f.lib.topic_claims(&norm_ws(side["title"].as_str().unwrap())).0.iter().any(|c| c["id"] == id.as_str()), "`{id}` is neither cited by a judged unit nor a contradicting record");
    }
    // The sidecar names what the writer was given besides its material.
    assert_eq!(stored[EVIDENCE_PACKS], json!([format!("research/topics/{}/{}", f.topic.id, crate::evidence_pack::FILE)]), "{stored}");
    assert!(stored[OUTLINE].as_array().is_some_and(|o| o.iter().any(|s| s["label"] == answer.as_str())), "{stored}");
}

/// §2.7 item 3: the validator checks against exactly the writer's evidence. A draft that cites a library source the brief did not
/// hold fails the page check, before any validator is asked, and the seed stands.
#[test]
fn a_marker_naming_a_record_the_writer_was_not_given_fails_the_page() {
    let f = fx();
    let bees = add(&f.lib, &f.home, "bees.md", BEES);
    let w = writer(format!("# Harbour tide\n\nBees dance to tell the hive where flowers are found in spring [s-{bees}].\n"));
    let v = Shown::default();
    let err = rebuild(&f, &w, &v, 100).unwrap_err();
    assert!(err.starts_with(SEED_STANDS) && err.contains(NOT_GIVEN) && err.contains(&format!("s-{bees}")), "{err}");
    assert!(v.0.lock().unwrap().is_empty(), "no validator was asked");
}

/// AC-17: a written page's label is the join over everything its writer and validator were given, cited or not. It cites only the
/// quay notes (open), yet its research topic's run also read the keeper's notes: when those are made private after the build, the page
/// is private at the next exit check, and a bundle, an export or a push of it is refused.
#[test]
fn a_source_reclassified_after_the_build_changes_the_pages_label_at_the_next_exit() {
    let f = fx();
    let w = writer(format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [s-{}].\n", f.quay));
    let built = rebuild(&f, &w, &Shown::default(), 100).unwrap();
    assert_eq!(built.outcome.as_deref(), Some("pass"), "{built:?}");
    let side = f.lib.topic_side(&f.slug).unwrap();
    let page = f.lib.pages_dir().join(format!("{}.md", f.slug));
    assert!(!crate::label::at_sink(&f.lib, Some(&f.ws), &side).has(Mark::LibraryPrivate));
    assert!(crate::egress::check_path(&f.home, Some(&f.ws), &page, Sink::Bundle, Confirm::Nobody).is_ok(), "an open page may leave");
    // The keeper's notes, which the page does not cite, are made private.
    let meta = f.lib.source_dir(&f.keeper).join("meta.json");
    let mut m: Value = serde_json::from_str(&std::fs::read_to_string(&meta).unwrap()).unwrap();
    m["private"] = json!(true);
    std::fs::write(&meta, m.to_string()).unwrap();
    let label = crate::label::at_sink(&f.lib, Some(&f.ws), &side);
    assert!(label.has(Mark::LibraryPrivate), "{:?}", label.names());
    for s in [Sink::Bundle, Sink::PageExport, Sink::Repository { internal_remote: false }] {
        let err = crate::egress::check_path(&f.home, Some(&f.ws), &page, s, Confirm::Nobody).unwrap_err();
        assert!(err.contains("private"), "{}: {err}", s.name());
    }
}

/// AC-17: a page that paraphrases private seed material while citing only a public source is private. The page's material is the open
/// quay notes alone; its outline holds a kept excerpt of a private source, its packs one of a run that read a private source: each
/// makes the page private, and so does a research topic it follows whose run read one. A contradicting claim is labelled as a claim.
#[test]
fn a_page_that_paraphrases_private_seed_material_while_citing_only_a_public_source_is_private() {
    let f = fx();
    let secret = add(&f.lib, &f.home, "secret.md", "# Secret\n\nThe gate code of the quay office is written under the desk.\n");
    let meta = f.lib.source_dir(&secret).join("meta.json");
    let mut m: Value = serde_json::from_str(&std::fs::read_to_string(&meta).unwrap()).unwrap();
    m["private"] = json!(true);
    std::fs::write(&meta, m.to_string()).unwrap();
    let l = crate::label::Labeller::new(Some(&f.lib), Some(&f.ws));
    // A topic page's label joins its topic's origin (`specs/141` §10): this one's, a public research question.
    let origin = f.lib.topic_side(&f.slug).unwrap()[crate::topic_origin::SIDE_KEY].clone();
    let base = json!({"kind": KIND, "material": [{"id": format!("s-{}", f.quay)}], "origin_record": origin});
    assert!(!l.page(&base).0.has(Mark::LibraryPrivate), "the cited source alone is open");
    let mut outline = base.clone();
    outline[OUTLINE] = json!([{"label": "s-kb-0123456789abcdef", "rel_path": format!("library/sources/{secret}/excerpts.json")}]);
    assert!(l.page(&outline).0.has(Mark::LibraryPrivate), "a private span of the outline");
    // A pack of a run that read the private source, which it does not quote.
    let t = Topic::begin(&f.ws, &Begin { question: "Who keeps the quay office?", asked_by: Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: "r-2" }).unwrap();
    t.page("r-2", "file:secret", &secret, None).unwrap();
    t.finish("r-2", "done", Some(&json!({"answer": "The office is kept.", "claims": [&f.claim]})), std::slice::from_ref(&f.claim), None, 0).unwrap();
    let mut packed = base.clone();
    packed[EVIDENCE_PACKS] = json!([format!("research/topics/{}/{}", t.id, crate::evidence_pack::FILE)]);
    assert!(l.page(&packed).0.has(Mark::LibraryPrivate), "a pack of a run that read a private source");
    // A research topic the page follows: its answer is in the seed, and its run read the private source.
    let mut followed = base.clone();
    followed["research_topics"] = json!([t.id]);
    assert!(l.page(&followed).0.has(Mark::LibraryPrivate), "a followed topic whose run read a private source");
    let mut contra = base;
    contra[CONTRADICTING] = json!([f.claim]);
    assert!(!l.page(&contra).0.has(Mark::LibraryPrivate), "a contradicting claim on an open source adds nothing");
}

/// AC-A4 (`specs/144` §13 item 4): units the validator did not judge at build start `unchecked`; a later idle pass judges them, and
/// updates their marks, the page's spot-check line and the tokens on its record, in place. A second pass finds nothing waiting.
#[test]
fn a_later_idle_pass_updates_the_marks_of_a_published_page() {
    use crate::library::page_units::SAMPLED;
    use crate::library::page_validate::{stored_marks, StatementMark, IDLE_UNITS};
    let f = fx();
    let q = format!("s-{}", f.quay);
    let plain = format!("Gauges at the quay show it every day [{q}].\n\n").repeat(SAMPLED + 3);
    let w = writer(format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [{q}].\n\n## Gauges\n\n{plain}"));
    let v = Shown::default();
    let built = rebuild(&f, &w, &v, 100).unwrap();
    assert_eq!(built.outcome.as_deref(), Some("pass"), "{built:?}");
    let side = f.lib.topic_side(&f.slug).unwrap();
    let marks = stored_marks(&side);
    let waiting: Vec<usize> = marks.iter().filter(|u| !u.judged).map(|u| u.n).collect();
    assert_eq!(waiting.len(), 3, "{marks:?}");
    let md = std::fs::read_to_string(f.lib.topic_file(&f.slug)).unwrap();
    assert!(md.contains(&format!("spot-checked: {} of {} supported, 0 repaired, 3 unchecked", marks.len() - 5, marks.len() - 2)), "{md}");
    // The idle pass, on the material a rebuild would give.
    let seed = assemble_linked(&f.lib, &f.ws, &side);
    let g = f.lib.topic_writer_material(&seed, f.lib.topic_gather_library(&side, Some(&f.ws)), &side, side["title"].as_str().unwrap());
    let t = crate::library::page_validate::TopicPage { gathered: &g, hatnote: None, see_also: Vec::new() };
    let lib = f.lib.with_more_records(&g.records);
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let idle = Shown::default();
    let done = rt.block_on(lib.mark_unchecked_units(&f.slug, &idle, &TokenLedger::new(1_000_000), &t, IDLE_UNITS)).unwrap();
    assert_eq!(done.judged, waiting);
    let side = f.lib.topic_side(&f.slug).unwrap();
    let marks = stored_marks(&side);
    assert!(marks.iter().filter(|u| waiting.contains(&u.n)).all(|u| u.judged && u.mark == StatementMark::Supported), "{marks:?}");
    let md = std::fs::read_to_string(f.lib.topic_file(&f.slug)).unwrap();
    assert!(md.contains(&format!("spot-checked: {} of {} supported, 0 repaired, 0 unchecked", marks.len() - 2, marks.len() - 2)), "{md}");
    assert_eq!(side["validator"]["page_tokens"]["idle_validator"].as_u64(), Some(10));
    assert_eq!(side["validator"]["page_tokens"]["total"].as_u64(), Some(20));
    assert!(rt.block_on(lib.mark_unchecked_units(&f.slug, &idle, &TokenLedger::new(1_000_000), &t, IDLE_UNITS)).is_err(), "nothing waits now");
}

/// A validator that says the record a unit cites does not state it when the unit holds `fail`, keeps the units it was asked about, and
/// supports every other unit as [`Shown`] does.
struct Fails {
    fail: &'static str,
    asked: Mutex<Vec<Vec<usize>>>,
}
impl PageValidator for Fails {
    fn validate<'a>(&'a self, q: &'a PageQuery) -> ValidatorFuture<'a> {
        use crate::library::page_validate::Judgement;
        self.asked.lock().unwrap().push(q.units.iter().map(|u| u.n).collect());
        let mut assertions = support_all(q);
        for a in &mut assertions {
            if let Some(u) = q.units.iter().find(|u| Some(u.n) == a.unit && u.text.contains(self.fail)) {
                a.judgement = Judgement::FabricatedCitation;
                a.record = u.cites.first().cloned();
                a.passage = None;
            }
        }
        Box::pin(async move { Ok(ValidatorReply { assertions, model: "m".into(), family: "f".into(), tokens: 10 }) })
    }
}

fn fails(fail: &'static str) -> Fails {
    Fails { fail, asked: Mutex::new(Vec::new()) }
}

fn rebuild_with(f: &Fx, w: &Writer, v: &dyn PageValidator, now: u64) -> Result<TopicEntry, String> {
    let side = f.lib.topic_side(&f.slug).unwrap();
    let seed = assemble_linked(&f.lib, &f.ws, &side);
    let g = f.lib.topic_gather_library(&side, Some(&f.ws));
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(f.lib.topic_rebuild(TopicRequest { slug: &f.slug, now, settings: &cfg, style: bib::Format::Plain, gathered: g, gaps: vec![], seed, held: &NoHeldText, cancel: None }, w, v, &TokenLedger::new(1_000_000), &|| Ok(())))
}

/// The idle pass's material for `f`'s page, then `run` on it.
fn with_material<T>(f: &Fx, run: impl FnOnce(&Library, &crate::library::page_validate::TopicPage<'_>) -> T) -> T {
    let side = f.lib.topic_side(&f.slug).unwrap();
    let seed = assemble_linked(&f.lib, &f.ws, &side);
    let g = f.lib.topic_writer_material(&seed, f.lib.topic_gather_library(&side, Some(&f.ws)), &side, side["title"].as_str().unwrap());
    let t = crate::library::page_validate::TopicPage { gathered: &g, hatnote: None, see_also: Vec::new() };
    let lib = f.lib.with_more_records(&g.records);
    run(&lib, &t)
}

/// `specs/139` §11 item 1: `pages history` lists each version of the topic's page, the current one first, with its marks by class,
/// the citations repointed, the spot-check line and its tokens.
#[test]
fn history_lists_each_version_with_its_marks() {
    let f = fx();
    let q = format!("s-{}", f.quay);
    let v = Shown::default();
    rebuild(&f, &writer(format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [{q}].\n")), &v, 100).unwrap();
    rebuild(&f, &writer(format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [{q}].\n\nThe keeper blames the moon.\n")), &v, 200).unwrap();
    let h = f.lib.page_history(&f.slug).unwrap();
    assert_eq!(h.len(), 2, "{h:?}");
    assert_eq!((h[0]["version"].as_str(), h[0]["number"].as_u64()), (Some("current"), Some(2)));
    assert_eq!(h[0]["marks"]["citation_needed"].as_u64(), Some(1), "{}", h[0]);
    assert_eq!(h[1]["number"].as_u64(), Some(1));
    assert_eq!(h[1]["marks"]["citation_needed"].as_u64(), Some(0), "{}", h[1]);
    for r in &h {
        assert!(r["marks"]["supported"].as_u64().unwrap() >= 1, "{r}");
        assert!(r["spot_check"].as_str().unwrap().starts_with("spot-checked: "), "{r}");
        assert!(r["tokens"].as_u64().is_some() && r["citations_repointed"].as_u64() == Some(0) && r["date"].is_string(), "{r}");
    }
    assert!(h[0]["spot_check"].as_str().unwrap().contains("1 citation needed"), "{}", h[0]);
    assert!(f.lib.page_history("no-such-topic").is_none());
}

/// `specs/139` §11 item 3: a `failed verification` unit is in the disputes queue; the operator's answer is recorded and that unit
/// alone is judged again (the other units that wait are not asked about); it then leaves the queue, its inline mark and the banner's
/// count with it.
#[test]
fn a_failed_unit_is_in_the_disputes_queue_and_its_answer_re_validates_only_that_unit() {
    use crate::library::page_learn::Answer;
    use crate::library::page_units::SAMPLED;
    use crate::library::page_validate::{stored_marks, StatementMark};
    let f = fx();
    let q = format!("s-{}", f.quay);
    let plain = format!("Gauges at the quay show it every day [{q}].\n\n").repeat(SAMPLED + 3);
    let draft = format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [{q}].\n\nBoats moor in the basin at night [{}].\n\n## Gauges\n\n{plain}", f.claim);
    let built = rebuild_with(&f, &writer(draft), &fails("Boats"), 100).unwrap();
    assert_eq!(built.outcome.as_deref(), Some("pass"), "{built:?}");
    let md = std::fs::read_to_string(f.lib.topic_file(&f.slug)).unwrap();
    assert!(md.contains("[failed verification]") && md.contains("1 failed verification"), "{md}");
    let queue = f.lib.page_disputes();
    assert_eq!(queue.len(), 1, "{queue:?}");
    assert_eq!((queue[0]["slug"].as_str(), queue[0]["mark"].as_str()), (Some(f.slug.as_str()), Some("failed verification")));
    let n = queue[0]["unit"].as_u64().unwrap() as usize;
    let waiting = stored_marks(&f.lib.topic_side(&f.slug).unwrap()).iter().filter(|u| crate::library::page_learn::awaiting(u)).count();
    assert!(waiting > 0, "other units wait for the idle pass");
    // Not in the queue: refused.
    assert!(f.lib.answer_dispute(&f.slug, 1, &Answer::Keep, 150).is_err());

    f.lib.answer_dispute(&f.slug, n, &Answer::Note("the basin notes say so".into()), 150).unwrap();
    let side = f.lib.topic_side(&f.slug).unwrap();
    assert_eq!(side["page_disputes"][0]["answer"], "note");
    assert_eq!(side["page_disputes"][0]["note"], "the basin notes say so");
    assert!(f.lib.page_disputes().is_empty(), "answered, it leaves the queue");
    let md = std::fs::read_to_string(f.lib.topic_file(&f.slug)).unwrap();
    assert!(!md.contains("[failed verification]") && !md.contains("failed verification"), "its inline mark and count are gone: {md}");

    let v = fails("no unit holds this");
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let done = with_material(&f, |lib, t| rt.block_on(lib.mark_units(&f.slug, &v, &TokenLedger::new(1_000_000), t, crate::library::page_validate::IDLE_UNITS, Some(&[n])))).unwrap();
    assert_eq!(done.judged, vec![n]);
    assert_eq!(*v.asked.lock().unwrap(), vec![vec![n]], "the validator is asked about that unit only");
    let marks = stored_marks(&f.lib.topic_side(&f.slug).unwrap());
    let u = marks.iter().find(|u| u.n == n).unwrap();
    assert!(u.judged && u.mark == StatementMark::Supported, "{u:?}");
    assert_eq!(marks.iter().filter(|u| crate::library::page_learn::awaiting(u)).count(), waiting, "the others still wait");
    assert_eq!(f.lib.topic_side(&f.slug).unwrap()["version"], side["version"], "the page keeps its version");
}

/// `specs/139` §11 item 3: dropping a statement makes the page due.
#[test]
fn a_dropped_statement_makes_the_page_due() {
    use crate::library::page_learn::Answer;
    let f = fx();
    let q = format!("s-{}", f.quay);
    rebuild_with(&f, &writer(format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [{q}].\n\nBoats moor in the basin at night [{}].\n", f.claim)), &fails("Boats"), 100).unwrap();
    let n = f.lib.page_disputes()[0]["unit"].as_u64().unwrap() as usize;
    let ctx = DueCtx { ws: Some(&f.ws), now: 150, index: true };
    assert!(f.lib.topic_due(&f.lib.topic_side(&f.slug).unwrap(), &ctx).is_none_or(|d| !d.contains("dropped")));
    f.lib.answer_dispute(&f.slug, n, &Answer::Drop, 150).unwrap();
    assert!(f.lib.topic_due(&f.lib.topic_side(&f.slug).unwrap(), &ctx).is_some_and(|d| d.contains("dropped")));
}

/// `specs/139` §11 item 4: a cited source whose stored text changed sends only the units that cite it back to `unchecked`; the page is
/// not due for it and keeps its version. A claim the source gains later does the same, once.
#[test]
fn a_changed_source_sends_only_its_units_back_to_unchecked() {
    use crate::library::page_validate::{stored_marks, StatementMark};
    let f = fx();
    let q = format!("s-{}", f.quay);
    let draft = format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [{q}].\n\nThe tide is an hour late at the quay [{}].\n", f.claim);
    let built = rebuild(&f, &writer(draft), &Shown::default(), 100).unwrap();
    assert_eq!(built.outcome.as_deref(), Some("pass"), "{built:?}");
    let before = stored_marks(&f.lib.topic_side(&f.slug).unwrap());
    let on_quay: Vec<usize> = before.iter().filter(|u| u.cites.contains(&q)).map(|u| u.n).collect();
    let on_claim: Vec<usize> = before.iter().filter(|u| u.cites.contains(&f.claim)).map(|u| u.n).collect();
    assert!(!on_quay.is_empty() && !on_claim.is_empty(), "{before:?}");
    assert!(before.iter().all(|u| !crate::library::page_learn::awaiting(u)), "{before:?}");
    // The quay notes' stored text changes.
    let meta = f.lib.source_dir(&f.quay).join("meta.json");
    let mut m: Value = serde_json::from_slice(&std::fs::read(&meta).unwrap()).unwrap();
    m["content_hash"] = json!("a-newer-capture");
    std::fs::write(&meta, serde_json::to_vec(&m).unwrap()).unwrap();
    let ctx = DueCtx { ws: Some(&f.ws), now: 150, index: true };
    let side = f.lib.topic_side(&f.slug).unwrap();
    let due = f.lib.topic_due(&side, &ctx);
    assert!(due.as_deref().is_none_or(|d| !d.contains(&q)), "the page is not rebuilt for it: {due:?}");
    let refreshed = f.lib.refresh_unit_marks(150);
    assert_eq!(refreshed, vec![(f.slug.clone(), on_quay.clone())]);
    let after = stored_marks(&f.lib.topic_side(&f.slug).unwrap());
    for u in &after {
        if on_quay.contains(&u.n) {
            assert!(!u.judged && u.mark == StatementMark::Unchecked, "{u:?}");
        } else {
            assert_eq!(Some(u), before.iter().find(|b| b.n == u.n), "untouched");
        }
    }
    assert_eq!(f.lib.topic_side(&f.slug).unwrap()["version"], side["version"]);
    assert!(f.lib.refresh_unit_marks(160).is_empty(), "the same change is not counted twice");
    // The quay notes gain a claim: the same units, once. (Their marks are set judged again first, as the idle pass would.)
    let quote = "Gauges at the quay show it every day.";
    f.lib.add_claim(quote, &Default::default(), &[crate::library::claims::AnchorSpec { source_id: f.quay.clone(), locator: Some("¶1".into()), quote: quote.into(), ..Default::default() }]).unwrap();
    let mut side = f.lib.topic_side(&f.slug).unwrap();
    let mut marks = stored_marks(&side);
    for u in &mut marks {
        u.judged = true;
        u.mark = StatementMark::Supported;
    }
    side["validator"]["marks"]["units"] = json!(marks.iter().map(|u| u.to_json()).collect::<Vec<_>>());
    f.lib.write_topic_side(&f.slug, &side).unwrap();
    assert_eq!(f.lib.refresh_unit_marks(170), vec![(f.slug.clone(), on_quay.clone())]);
    assert!(f.lib.refresh_unit_marks(180).is_empty());
}

/// `specs/139` §11 item 5: a mark class that repeats across the latest pages stages exactly one provisional note for the writer, of
/// kind `pitfall`, in words made by code; it is never applied (no lessons file is written), and running again stages nothing more.
#[test]
fn a_repeated_class_stages_exactly_one_note_which_is_not_applied() {
    let f = fx();
    let q = format!("s-{}", f.quay);
    rebuild(&f, &writer(format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [{q}].\n\nThe keeper blames the moon.\n")), &Shown::default(), 100).unwrap();
    assert!(f.lib.repeated_mark_classes().is_empty(), "one page is not a repetition");
    assert!(f.lib.stage_repeated_classes(&f.ws, "2026-11-29T00:00:00Z").is_empty());
    // Two more pages with the same marks.
    let side = f.lib.topic_side(&f.slug).unwrap();
    let md = std::fs::read_to_string(f.lib.topic_file(&f.slug)).unwrap();
    for (i, s) in ["harbour-copy-one", "harbour-copy-two"].iter().enumerate() {
        let mut v = side.clone();
        v["slug"] = json!(s);
        v["built"] = json!(110 + i as u64);
        f.lib.write_topic_side(s, &v).unwrap();
        std::fs::write(f.lib.topic_file(s), &md).unwrap();
    }
    let classes = f.lib.repeated_mark_classes();
    assert_eq!(classes.iter().map(|c| c.class).collect::<Vec<_>>(), vec!["citation needed"], "{classes:?}");
    let staged = f.lib.stage_repeated_classes(&f.ws, "2026-11-29T00:00:00Z");
    assert_eq!(staged.len(), 1, "{staged:?}");
    assert!(f.lib.stage_repeated_classes(&f.ws, "2026-11-30T00:00:00Z").is_empty(), "one note for a class");
    let notes = crate::provisional_notes::list(&f.ws);
    assert_eq!(notes.len(), 1, "{notes:?}");
    let n = &notes[0];
    assert_eq!((n.role.as_str(), n.kind.as_str(), n.trigger.as_str()), ("writer", "pitfall", crate::provisional_notes::PAGE_MARKS_TRIGGER));
    assert!(n.text.starts_with("In 3 or more of the last 10 topic pages") && n.text.contains("citation needed"), "{}", n.text);
    assert!(!n.text.contains("moon") && !n.text.contains("quay"), "no word of a page is in the note: {}", n.text);
    // Never applied: nothing of the writer's lessons exists.
    for p in [f.ws.join("local/ratified/memory/agents/writer/lessons.md"), f.home.join("operator/ratified/memory/agents/writer/lessons.md"), f.ws.join("memory/agents/writer/lessons.md")] {
        assert!(!p.exists(), "{}", p.display());
    }
    // The health line counts the three pages.
    let h = f.lib.marks_health();
    assert_eq!((h.pages, h.units.citation_needed, h.pages_with.citation_needed), (3, 3, 3), "{h:?}");
    assert!(h.line().starts_with("topic page marks, 3 pages: supported "), "{}", h.line());
}

/// Rebuild with the writer also given `extra` sources (as the brief would hold them), whatever the library's own gather finds.
fn rebuild_given(f: &Fx, w: &Writer, v: &Shown, extra: &[String]) -> Result<TopicEntry, String> {
    rebuild_given_in(&f.lib, f, w, v, extra)
}

fn rebuild_given_in(lib: &Library, f: &Fx, w: &Writer, v: &Shown, extra: &[String]) -> Result<TopicEntry, String> {
    let side = lib.topic_side(&f.slug).unwrap();
    let seed = assemble_linked(&f.lib, &f.ws, &side);
    let mut g = lib.topic_gather_library(&side, Some(&f.ws));
    for id in extra {
        g.sources.push((id.clone(), lib.read_meta(id).unwrap(), lib.stored_text(id).unwrap()));
    }
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(lib.topic_rebuild(TopicRequest { slug: &f.slug, now: 100, settings: &cfg, style: bib::Format::Plain, gathered: g, gaps: vec![], seed, held: &NoHeldText, cancel: None }, w, v, &TokenLedger::new(1_000_000), &|| Ok(())))
}

/// The A4 fix (`specs/144` §13 item 1.3, 2026-11-29), live on the operator's test copy: the dataset-licences topic kept its seed because
/// its page "carries more of `s-…` than may leave this machine". Held text is not a hard line of the local page: a page quoting 600
/// characters of a held source is published, and every exit refuses it (`specs/141` §2.4): a bundle, an export, a Xenia publish, a push
/// and `delphi pages show`. A private source on the page still fails the build, and the seed stands.
#[test]
fn a_page_quoting_a_held_source_past_the_bound_is_published_and_refused_at_every_exit() {
    let f = fx();
    // One long sentence, so the page quotes it as one unit and no mark breaks the run.
    let text: String = format!("Held clauses{}.", (0..400).map(|i| format!(" {i:03} of the tides runs on,")).collect::<String>());
    let snap = crate::fact_fetch::test_snapshot("https://held.example/tides", "Tides held", &[&text]);
    let held = f.lib.add_fetched("https://held.example/tides", &snap, &crate::library::AddOpts { keep_closed_held: true, ..Default::default() }, &crate::library::Budgets::default()).unwrap().id;
    let stored = f.lib.stored_text(&held).unwrap();
    let at = stored.find(" 010 of the tides").unwrap() + 1;
    let quoted: String = stored[at..].chars().take(600).collect();
    assert!(!crate::held_text::body_may_leave(&stored, &quoted), "600 characters in one run are more than may leave");
    let w = writer(format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [s-{}].\n\n{} [s-{held}].\n", f.quay, quoted.trim_end().trim_end_matches(',')));
    let built = rebuild_given(&f, &w, &Shown::default(), std::slice::from_ref(&held)).unwrap();
    assert_eq!(built.outcome.as_deref(), Some("pass"), "{built:?}");
    let page = f.lib.topic_file(&f.slug);
    let md = std::fs::read_to_string(&page).unwrap();
    let opening = quoted.split_whitespace().take(40).collect::<Vec<_>>().join(" ");
    assert!(md.contains(&opening), "the local page keeps the quotation whole: {md}");
    // Every exit refuses it.
    let printed = crate::held_text::check_in_home(&f.home, &md, &[]).unwrap_err();
    assert!(printed.contains(&format!("s-{held}")), "{printed}");
    for s in [Sink::Bundle, Sink::PageExport, Sink::Xenia, Sink::Repository { internal_remote: false }] {
        let err = crate::egress::check_path(&f.home, Some(&f.ws), &page, s, Confirm::Nobody).unwrap_err();
        assert!(err.contains("refused"), "{}: {err}", s.name());
    }
    let bundled = crate::held_text::check_files(&f.home, &[(format!("pages/{}.md", f.slug), md.into_bytes())]).unwrap_err();
    assert!(bundled.contains(&format!("s-{held}")), "{bundled}");
    // A private source on the page still fails the build.
    let secret = add(&f.lib, &f.home, "vault.md", "# Vault\n\nThe harbour vault code is kept in the office.\n");
    let meta = f.lib.source_dir(&secret).join("meta.json");
    let mut m: Value = serde_json::from_str(&std::fs::read_to_string(&meta).unwrap()).unwrap();
    m["private"] = json!(true);
    std::fs::write(&meta, m.to_string()).unwrap();
    let w = writer(format!("# Harbour tide\n\nWater at the quay arrives sixty minutes after the coast [s-{}].\n\nThe harbour vault code is kept in the office [s-{secret}].\n", f.quay));
    // With `private_to_models = "deny"` the older behaviour holds (`specs/141` §2.6 item 6); under `all` the page is built.
    let deny = Library::in_home(&f.home).with_workspace(&f.ws).with_private_to_models(delphi_adapter::config::PrivateToModels::Deny);
    let err = rebuild_given_in(&deny, &f, &w, &Shown::default(), std::slice::from_ref(&secret)).unwrap_err();
    // The page written above stands (a first build would keep the seed), and the draft that cites the private source is not written.
    assert!(err.contains("failed a hard line") && err.contains("a private source"), "{err}");
    assert!(!std::fs::read_to_string(&page).unwrap().contains("vault"), "the draft with the private source is not written");
}
