//! `specs/141` §10 and §11, errata 141-E1 and 141-E2: a topic's title and slug keep their origin's label, captured with the text
//! (AC-141-E1-1 to 7, AC-141-E2-1 to 5, slice F).

use super::*;
use crate::label::{at_sink, decide, Mark, Sink};
use crate::library::claims::{AnchorSpec, ClaimOpts};
use crate::library::page_validate::{support_all, PageQuery, PageValidator, PageWriter, ValidatorFuture, ValidatorReply, WriterFuture};
use crate::library::{AddOpts, Budgets};
use crate::research_record::{Asker, Begin, Topic};
use crate::topic_origin;
use delphi_adapter::config::PrivateToModels::{self, All, Allow, Deny};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Mutex;

// ---- hooks the production code calls under `cfg(test)` ----------------------------------------------------------------------------

type PublishHook = Option<Box<dyn Fn() -> Result<(), String>>>;

std::thread_local! {
    /// Run just before a title is published with its new origin record (`topic_set_title`, `topic_reorigin`): an `Err` is the failure
    /// injected between writing the origin record and writing the topic's record (AC-141-E2-5); anything else it does happens in that
    /// window (AC-141-E2-1).
    static PUBLISH: std::cell::RefCell<PublishHook> = std::cell::RefCell::new(None);
    /// Where a first-time creator waits after it found no sidecar and before it takes the lock (AC-141-E2-5).
    static CREATOR: std::cell::RefCell<Option<std::sync::Arc<std::sync::Barrier>>> = const { std::cell::RefCell::new(None) };
    /// Run by a rebuild from a new origin after it read the research records and before it makes the new origin record (AC-141-E2-1).
    static AFTER_READ: std::cell::RefCell<Option<Box<dyn Fn()>>> = std::cell::RefCell::new(None);
    /// Where a page's publication waits once it holds its own topic's lock, before it reads anything of another topic (AC-141-E2-5).
    static STORE_LOCKED: std::cell::RefCell<Option<std::sync::Arc<std::sync::Barrier>>> = const { std::cell::RefCell::new(None) };
}

pub(super) fn store_locked() {
    if let Some(b) = STORE_LOCKED.with(|c| c.borrow().clone()) {
        b.wait();
    }
}

/// How many first-time creators reached the point between the absence check and the lock.
static CREATORS_PAUSED: AtomicUsize = AtomicUsize::new(0);

/// The manifest digest of a logged entry recomputed after a test changed it, so the refusal tested is the one after it.
fn rehash(d: &mut Value) {
    let items: Vec<String> = d["brief_items"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    let origins = d["origin_records"].as_array().cloned().unwrap_or_default();
    d["brief_manifest"] = json!(topic_origin::manifest_digest(&items, &origins, &d["brief_label"]));
}

pub(super) fn after_read() {
    AFTER_READ.with(|a| {
        if let Some(f) = a.borrow().as_ref() {
            f()
        }
    });
}

pub(super) fn publish_may_fail() -> Result<(), String> {
    PUBLISH.with(|p| p.borrow().as_ref().map(|f| f()).unwrap_or(Ok(())))
}

pub(super) fn creator_paused() {
    if let Some(b) = CREATOR.with(|c| c.borrow().clone()) {
        CREATORS_PAUSED.fetch_add(1, SeqCst);
        b.wait();
    }
}

fn on_publish(f: impl Fn() -> Result<(), String> + 'static) {
    PUBLISH.with(|p| *p.borrow_mut() = Some(Box::new(f)));
}

fn no_publish_hook() {
    PUBLISH.with(|p| *p.borrow_mut() = None);
}

/// A new origin record with these items, captured label and dependencies (a test's own).
fn record(l: &Library, ws: &Path, key: &str, items: &[String], captured: &Label, deps: &[String]) -> String {
    topic_origin::create(l, &topic_origin::NewOrigin { topic_key: key, title: key, slug: key, query: key, items, captured, deps, slug_from: None, now: 1, ws: Some(ws) }).unwrap()
}

/// Point the topic `slug` at the origin record `id`.
fn point(l: &Library, slug: &str, id: &str) {
    let mut side = l.topic_side(slug).unwrap();
    side[topic_origin::SIDE_KEY] = json!(id);
    l.write_topic_side(slug, &side).unwrap();
}

/// The private question's canary: a word that only the question holds.
const CANARY: &str = "zarquon";
const QUESTION: &str = "Where is the zarquon ledger kept?";
const PUBLIC_CLAIM: &str = "Tidal gauges at the public quay are read every morning.";

struct Fx {
    _t: tempfile::TempDir,
    home: PathBuf,
    ws: PathBuf,
    topic: Topic,
    slug: String,
}

impl Fx {
    fn lib(&self, mode: PrivateToModels) -> Library {
        Library::in_home(&self.home).with_workspace(&self.ws).with_private_to_models(mode)
    }
    fn side(&self) -> Value {
        self.lib(All).topic_side(&self.slug).unwrap()
    }
    fn title(&self) -> String {
        self.side()["title"].as_str().unwrap().to_string()
    }
    fn origin(&self) -> String {
        self.side()[topic_origin::SIDE_KEY].as_str().unwrap().to_string()
    }
    fn origin_label(&self) -> crate::label::Label {
        let l = self.lib(All);
        topic_origin::resolve(&l, Some(&self.ws), Some(&self.origin()))
    }
    /// The research record's own `private` flag, as the operator sets it.
    fn set_private(&self, private: bool) {
        self.topic.amend(|r| r["private"] = json!(private)).unwrap();
    }
    /// The topic no longer follows its research record: the record is out of the page's material.
    fn drop_record(&self) {
        let l = self.lib(All);
        let mut side = l.topic_side(&self.slug).unwrap();
        side["research_topics"] = json!([]);
        l.write_topic_side(&self.slug, &side).unwrap();
    }
    fn page_path(&self) -> PathBuf {
        self.lib(All).pages_dir().join(format!("{}.md", self.slug))
    }
    fn export(&self) -> Result<crate::egress::Sent, String> {
        crate::egress::check_path(&self.home, Some(&self.ws), &self.page_path(), Sink::PageExport, crate::egress::Confirm::Nobody)
    }
}

/// Every mark, from wherever.
fn every(l: &crate::label::Label) -> bool {
    Mark::ALL.iter().all(|m| l.has(*m))
}

fn add(l: &Library, home: &Path, name: &str, text: &str) -> String {
    let p = home.join(name);
    std::fs::write(&p, text).unwrap();
    l.add_file(&p, &AddOpts { licence: Some("CC0-1.0".into()), ..Default::default() }, &Budgets::default()).unwrap().id
}

/// A research topic on [`QUESTION`] (private when `private`), its run done with no answer, and the topic made from it.
fn fx(private: bool) -> Fx {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().to_path_buf();
    let ws = home.join("workspaces/w");
    std::fs::create_dir_all(ws.join("local")).unwrap();
    let l = Library::in_home(&home).with_workspace(&ws);
    let topic = Topic::begin(&ws, &Begin { question: QUESTION, asked_by: Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: "r-1" }).unwrap();
    topic.finish("r-1", "done", Some(&json!({"answer": "The ledger notes are kept with the keeper.", "claims": []})), &[], None, 0).unwrap();
    topic.amend(|r| r["private"] = json!(private)).unwrap();
    let slug = l.topics_from_research(&ws, 1).into_iter().next().expect("a topic");
    Fx { _t: t, home, ws, topic, slug }
}

/// A public claim gathered for the page: what a writer may still be given under `deny`.
fn public_material(l: &Library, home: &Path) -> Gathered {
    let sid = add(l, home, "pub.md", "# Gauges\n\nTidal gauges at the public quay are read every morning.\n");
    let a = AnchorSpec { source_id: sid, locator: Some("§1".into()), quote: "read every morning".into(), ..Default::default() };
    let cid = l.add_claim(PUBLIC_CLAIM, &ClaimOpts::default(), &[a]).unwrap()["id"].as_str().unwrap().to_string();
    Gathered { claims: vec![l.claim(&cid).unwrap()], ..Default::default() }
}

/// Writes one sentence per claim in the brief, with its marker, and keeps every brief.
struct Keeps(Mutex<Vec<String>>);
impl PageWriter for Keeps {
    fn write<'a>(&'a self, b: &'a str) -> WriterFuture<'a> {
        self.0.lock().unwrap().push(b.to_string());
        let mut out = String::from("# Tides\n\n");
        let lines: Vec<&str> = b.lines().collect();
        for (i, l) in lines.iter().enumerate() {
            if let Some(rest) = l.strip_prefix("RECORD c-") {
                let id = format!("c-{}", rest.split(' ').next().unwrap_or(""));
                out.push_str(&format!("{} [{}].\n\n", lines.get(i + 1).unwrap_or(&"").trim_end_matches('.'), id));
            }
        }
        Box::pin(async move { Ok(out) })
    }
    fn rewrite<'a>(&'a self, d: &'a str, _f: &'a [String]) -> WriterFuture<'a> {
        let d = d.to_string();
        Box::pin(async move { Ok(d) })
    }
}
impl Keeps {
    fn new() -> Keeps {
        Keeps(Default::default())
    }
    fn briefs(&self) -> String {
        self.0.lock().unwrap().join("\n")
    }
}

/// Writes [`Keeps`]'s draft and one sentence citing a public claim the brief did not give: the page check fails it, and the draft is
/// logged.
struct Bad(String);
impl PageWriter for Bad {
    fn write<'a>(&'a self, b: &'a str) -> WriterFuture<'a> {
        let b = b.to_string();
        Box::pin(async move {
            let d = Keeps::new().write(&b).await?;
            Ok(format!("{d}The quay keeper also logs the wind [{}].\n", self.0))
        })
    }
    fn rewrite<'a>(&'a self, d: &'a str, _f: &'a [String]) -> WriterFuture<'a> {
        let d = d.to_string();
        Box::pin(async move { Ok(d) })
    }
}

/// A validator that supports every unit, and counts its calls.
struct Spy(AtomicUsize);
impl PageValidator for Spy {
    fn validate<'a>(&'a self, q: &'a PageQuery) -> ValidatorFuture<'a> {
        self.0.fetch_add(1, SeqCst);
        let assertions = support_all(q);
        Box::pin(async move { Ok(ValidatorReply { assertions, model: "m".into(), family: "f".into(), tokens: 10 }) })
    }
}
fn pass() -> Spy {
    Spy(AtomicUsize::new(0))
}

fn rebuild_with(l: &Library, f: &Fx, slug: &str, w: &dyn PageWriter, v: &dyn PageValidator) -> Result<TopicEntry, String> {
    let side = l.topic_side(slug).unwrap();
    let mut seed = crate::topic_seed::assemble_linked(l, &f.ws, &side);
    let gathered = public_material(l, &f.home);
    seed.spans.extend(crate::topic_seed::of_material(&gathered).spans);
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(l.topic_rebuild(TopicRequest { slug, now: 10, settings: &cfg, style: bib::Format::Plain, gathered, gaps: vec![], seed, held: &crate::topic_seed::NoHeldText, cancel: None }, w, v, &TokenLedger::new(1_000_000), &|| Ok(())))
}

fn rebuild(l: &Library, f: &Fx, w: &Keeps) {
    rebuild_with(l, f, &f.slug, w, &pass()).unwrap_or_else(|e| panic!("the rebuild failed: {e}"));
}

fn page_md(f: &Fx) -> String {
    std::fs::read_to_string(f.page_path()).unwrap()
}

/// What a model is given must not hold the private title, its canary or the slug.
fn assert_masked(briefs: &str, f: &Fx, title: &str, what: &str) {
    assert!(!briefs.is_empty(), "{what}: the writer was not called");
    assert!(briefs.contains("Tidal gauges at the public quay"), "{what}: the writer is given the public claim: {briefs}");
    assert!(!briefs.contains(CANARY) && !briefs.contains(title) && !briefs.contains(&f.slug), "{what}: the private title, slug or question reached a model: {briefs}");
}

/// AC-141-E1-1: a topic made from a private research record keeps `library_private` on its page label after a rebuild whose material
/// no longer holds that record, and the page-export sink refuses it.
#[test]
fn title_origin_survives_rebuild() {
    let f = fx(true);
    let item = format!("research/topics/{}", f.topic.id);
    assert!(f.origin_label().has(Mark::LibraryPrivate), "the origin is the private record");
    for mode in [All, Deny] {
        let l = f.lib(mode);
        rebuild(&l, &f, &Keeps::new());
        f.drop_record();
        let w = Keeps::new();
        rebuild(&l, &f, &w);
        let side = l.topic_side(&f.slug).unwrap();
        assert!(side["research_topics"].as_array().unwrap().is_empty(), "{mode:?}: the record is out of the material");
        let stored = side["label"]["marks"].as_array().unwrap();
        assert!(stored.iter().any(|m| m == "library_private"), "{mode:?}: the stored label lost the origin: {}", side["label"]);
        let label = at_sink(&l, Some(&f.ws), &side);
        assert!(label.has(Mark::LibraryPrivate) && label.from(Mark::LibraryPrivate).contains(&item), "{mode:?}: the mark comes from the origin record: {:?}", label.from(Mark::LibraryPrivate));
        assert!(decide(&label, Sink::PageExport).refused(), "{mode:?}");
        let err = f.export().unwrap_err();
        assert!(err.contains("refused") && err.contains("private"), "{mode:?}: {err}");
        // Without its origin the same page is public: its material alone carries no mark.
        let mut bare = side.clone();
        let o = record(&l, &f.ws, "bare", &[], &Label::none(), &[]);
        bare[topic_origin::SIDE_KEY] = json!(o);
        assert!(crate::label::Labeller::new(Some(&l), Some(&f.ws)).page(&bare).0.is_empty(), "{mode:?}: only the origin carries the mark");
        // Back to following the record, for the next mode.
        let mut side = l.topic_side(&f.slug).unwrap();
        side["research_topics"] = json!([f.topic.id]);
        l.write_topic_side(&f.slug, &side).unwrap();
    }
}

/// AC-141-E1-2: under `deny`, the writer's brief receives a neutral placeholder for the title and slug on the first and on the second
/// rebuild (the second with the record out of the material); the local page keeps the original.
#[test]
fn deny_masks_title_on_every_rebuild() {
    let f = fx(true);
    let title = f.title();
    assert!(title.to_lowercase().contains(CANARY), "the fixture's title holds the canary: {title}");
    let l = f.lib(Deny);
    let first = Keeps::new();
    rebuild(&l, &f, &first);
    assert_masked(&first.briefs(), &f, &title, "first rebuild");
    assert!(first.briefs().contains(PRIVATE_TOPIC_TITLE), "the placeholder stands in for the title");
    assert!(page_md(&f).contains(&title), "the local page keeps its title");
    f.drop_record();
    let second = Keeps::new();
    rebuild(&l, &f, &second);
    assert_masked(&second.briefs(), &f, &title, "second rebuild, the record out of the material");
    assert!(page_md(&f).contains(&title), "the local page keeps its title");
    // The topic's title in the record is unchanged, and a writer's proposed title is never taken from this brief.
    assert_eq!(f.title(), title);
}

/// AC-141-E1-3: with a private-question canary and only public source material, the fallback outline's lead in the model-facing
/// outline does not contain the canary; the local seed does.
#[test]
fn fallback_lead_carries_origin() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().to_path_buf();
    let ws = home.join("workspaces/w");
    std::fs::create_dir_all(&ws).unwrap();
    let l = Library::in_home(&home).with_workspace(&ws).with_private_to_models(Deny);
    let src = add(&l, &home, "quay.md", "# Quay gauge notes\n\n## Arrival times\n\nWater at the quay arrives sixty minutes after the open coast on most days of the year.\n");
    let topic = Topic::begin(&ws, &Begin { question: "Why does the zarquon basin flood at the quay?", asked_by: Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: "r-1" }).unwrap();
    topic.page("r-1", "https://e.org/quay", &src, None).unwrap();
    let answer = format!("{} 1 page(s) were read and none stated an answer. (not validated)", crate::topic_seed::NO_CLAIM);
    topic.finish("r-1", "done", Some(&json!({"answer": answer, "claims": []})), &[], None, 0).unwrap();
    topic.amend(|r| r["private"] = json!(true)).unwrap();
    let slug = l.topics_from_research(&ws, 1).remove(0);
    let side = l.topic_side(&slug).unwrap();
    let seed = crate::topic_seed::assemble_linked(&l, &ws, &side);
    assert!(seed.is_outline(), "the fallback outline: {:?}", seed.spans);
    let lead = seed.spans.iter().find(|s| s.kind == crate::topic_seed::OUTLINE_LEAD).expect("an outline lead");
    assert!(lead.text.contains(CANARY), "the local seed's lead is the question: {}", lead.text);
    assert!(!seed.private_labels.contains(&lead.label), "the lead is not among the private spans: only the origin marks it");
    assert!(crate::topic_seed::seed_page(side["title"].as_str().unwrap(), &seed, &crate::topic_seed::NoHeldText).unwrap().body.contains(CANARY), "the local seed page shows it");
    // The model-facing seed and outline.
    let masked = seed.with_leads(PRIVATE_TOPIC_TITLE);
    assert!(masked.spans.iter().all(|s| !s.text.contains(CANARY) && !s.title.contains(CANARY)));
    assert!(seed.spans.iter().any(|s| s.text.contains(CANARY)), "the local seed is unchanged");
    // The writer of a rebuild under `deny`, given only the public source.
    let w = Keeps::new();
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let _ = rt.block_on(l.topic_rebuild(TopicRequest { slug: &slug, now: 10, settings: &cfg, style: bib::Format::Plain, gathered: Gathered::default(), gaps: vec![], seed: seed.clone(), held: &crate::topic_seed::NoHeldText, cancel: None }, &w, &pass(), &TokenLedger::new(1_000_000), &|| Ok(())));
    let briefs = w.briefs();
    assert!(!briefs.is_empty() && briefs.contains("quay.md"), "the writer was given the outline: {briefs}");
    assert!(!briefs.contains(CANARY), "the private question reached the writer through the outline's lead: {briefs}");
    // the outline's own lead line (after the outline note) is the placeholder, besides the heading
    let outline = briefs.split(OUTLINE_NOTE).nth(1).expect("the outline part of the brief");
    assert!(outline.lines().any(|l| l.trim() == PRIVATE_TOPIC_TITLE), "the lead line itself is masked: {outline}");
    // and the local seed page, which no model writes, still holds the question
    let kept = l.topic_seed_build(SeedRequest { slug: &slug, now: 20, settings: &cfg, style: bib::Format::Plain, seed: &seed, held: &crate::topic_seed::NoHeldText, gaps: &[], cancel: None }).unwrap();
    assert_eq!(kept.outcome.as_deref(), Some("seed"));
    assert!(std::fs::read_to_string(l.pages_dir().join(format!("{slug}.md"))).unwrap().contains(CANARY));
}

/// AC-141-E1-4: a real failed-draft log entry, passed through the production replay decision under `deny`, is rejected when the brief's
/// title has a private origin, with a validator spy showing no validator call; an eligible control with a public origin is accepted. A
/// legacy entry falsely marked `private_brief: false` that carries a private-origin title is also rejected, before any validator call.
#[test]
fn replay_reads_origin() {
    // Every entry goes to the validator's dispatch (`replay_topic_draft`), whatever a caller decided first: the dispatch itself refuses
    // (the red-team reads t_0163, t_0164 of 141-E2). `admitted` is the decision `replay_target` gives, for the message.
    fn decide_and_replay(l: &Library, d: &Value, g: &Gathered) -> (bool, usize) {
        let spy = pass();
        let admitted = l.replay_target(d, l.strips()).is_ok();
        let t = crate::library::page_validate::TopicPage { gathered: g, hatnote: None, see_also: Vec::new() };
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let _ = rt.block_on(l.replay_topic_draft(d, &spy, &TokenLedger::new(1_000_000), &t));
        (admitted, spy.0.load(SeqCst))
    }
    // the private origin: the record is out of the material, so only the origin makes the brief private
    let f = fx(true);
    f.drop_record();
    let l = f.lib(Deny);
    // a public claim that no brief gives
    let wid = add(&l, &f.home, "wind.md", "# Wind\n\nThe quay keeper logs the wind each day.\n");
    let a = AnchorSpec { source_id: wid, locator: Some("§1".into()), quote: "logs the wind".into(), ..Default::default() };
    let other = l.add_claim("The quay keeper logs the wind.", &ClaimOpts::default(), &[a]).unwrap()["id"].as_str().unwrap().to_string();
    let bad = Bad(other);
    let _ = rebuild_with(&l, &f, &f.slug, &bad, &pass());
    let logged = l.failed_drafts(None);
    let entry = logged.iter().rev().find(|e| e["data"]["topic_slug"] == f.slug.as_str()).unwrap_or_else(|| panic!("the failed draft is logged: {}", std::fs::read_to_string(l.root().join("log.jsonl")).unwrap_or_default().lines().map(|x| x.chars().take(300).collect::<String>()).collect::<Vec<_>>().join("\n")))["data"].clone();
    assert_eq!(entry["origin_record"], json!(f.origin()), "the entry names the origin it was captured under");
    let g = public_material(&l, &f.home);
    assert_eq!(decide_and_replay(&l, &entry, &g), (false, 0), "a private-origin title is refused before any validator call");
    assert!(l.replay_target(&entry, true).unwrap_err().contains("is labelled"), "refused for the logged origin itself");
    // a legacy entry: no origin record, falsely marked public
    let mut legacy = entry.clone();
    legacy.as_object_mut().unwrap().remove("origin_record");
    legacy["private_brief"] = json!(false);
    assert_eq!(decide_and_replay(&l, &legacy, &g), (false, 0), "a legacy entry is refused");
    // an entry whose bit was forged to public keeps its private origin
    let mut forged = entry.clone();
    forged["private_brief"] = json!(false);
    assert_eq!(decide_and_replay(&l, &forged, &g), (false, 0), "the stored bit is not trusted");
    // the control: an operator's public topic, its failed draft logged the same way, is admitted and judged
    let pub_slug = l.topic_create("Harbour gauges", Origin::Operator, 1).unwrap().slug;
    let _ = rebuild_with(&l, &f, &pub_slug, &bad, &pass());
    let control = l.failed_drafts(None).iter().rev().find(|e| e["data"]["topic_slug"] == pub_slug.as_str()).expect("the control is logged")["data"].clone();
    assert!(control["origin_record"].is_string() && control["brief_items"].is_array());
    let (admitted, _) = decide_and_replay(&l, &control, &g);
    assert!(admitted, "the eligible control is admitted: {:?}", l.replay_target(&control, true));
    // and an admitted draft whose sentences all check reaches the validator
    let mut clean = control.clone();
    clean["draft"] = json!(PUBLIC_CLAIM);
    let (admitted, calls) = decide_and_replay(&l, &clean, &g);
    assert!(admitted && calls > 0, "the eligible control reaches the validator: {admitted} {calls}");
    // a brief that held a labelled item is refused, whatever the bit says
    let mut held = control.clone();
    held["brief_items"] = json!([format!("research/topics/{}", f.topic.id)]);
    assert!(l.replay_target(&held, true).unwrap_err().contains("not whole"), "a manifest changed after it was logged is refused");
    rehash(&mut held);
    assert!(l.replay_target(&held, true).unwrap_err().contains("is labelled"), "the brief's own items are read again");
    assert_eq!(decide_and_replay(&l, &held, &g), (false, 0), "and the dispatch makes no validator call");
    // a topic title the writer was shown, from a labelled origin, and an entry that does not name its origin records
    let mut shown = control.clone();
    shown["origin_records"].as_array_mut().unwrap().push(json!(f.origin()));
    rehash(&mut shown);
    assert!(l.replay_target(&shown, true).unwrap_err().contains("is labelled"), "a labelled navigation origin is refused");
    assert_eq!(decide_and_replay(&l, &shown, &g), (false, 0), "and the dispatch makes no validator call");
    // a manifest that lost an origin record of a title it showed (a partial manifest) is refused
    let mut partial = shown.clone();
    partial["origin_records"].as_array_mut().unwrap().pop();
    assert!(l.replay_target(&partial, true).unwrap_err().contains("not whole"), "a partial manifest is refused");
    assert_eq!(decide_and_replay(&l, &partial, &g), (false, 0));
    let mut unnamed = control.clone();
    unnamed.as_object_mut().unwrap().remove("origin_records");
    assert_eq!(decide_and_replay(&l, &unnamed, &g), (false, 0), "an entry with no origin records is refused");
    // under `all` the private entry is admitted
    assert!(f.lib(All).replay_target(&entry, false).is_ok());
}

/// AC-141-E1-5, as 141-E2 (§11 item 3) replaces its lowering: changing `private_to_models`, rebuilding or a clean read never lowers an
/// origin label, and neither does the operator lowering the origin item's own mark followed by a plain `delphi handling relabel`; only
/// `delphi handling relabel --topic --record` does. A public origin item later marked private masks the title under `deny` and is refused
/// at export on the next use, with no rebuild, and still after a later clean read. An origin that was unreadable once stays at every
/// mark after it becomes readable again, until the operator relabels the topic. Two concurrent uses that observe different new marks
/// leave both marks stored (an interleaving test).
#[test]
fn origin_lowered_only_by_operator() {
    // 1. Neither the setting, a rebuild, a clean read nor a plain relabel lowers it; the operator's relabel of the topic does.
    let f = fx(true);
    for mode in [All, Deny, Allow] {
        rebuild(&f.lib(mode), &f, &Keeps::new());
        assert!(f.origin_label().has(Mark::LibraryPrivate), "{mode:?}");
    }
    f.set_private(false);
    assert!(f.origin_label().has(Mark::LibraryPrivate), "a clean read does not lower it");
    rebuild(&f.lib(All), &f, &Keeps::new());
    assert!(f.origin_label().has(Mark::LibraryPrivate), "a rebuild does not lower it");
    crate::label::relabel(&f.home, &f.ws, None).unwrap();
    assert!(f.origin_label().has(Mark::LibraryPrivate), "a plain relabel does not lower it");
    let l = f.lib(All);
    topic_origin::relabel_topic(&l, &f.slug, &f.origin(), &[]).unwrap();
    assert!(f.origin_label().is_empty(), "the operator relabelled the topic: {:?}", f.origin_label().names());

    // 2. A public origin item later marked private: masked and refused on the next use, with no rebuild, and after a clean read.
    let f = fx(false);
    let title = f.title();
    rebuild(&f.lib(All), &f, &Keeps::new());
    f.export().expect("a public page may be exported");
    f.set_private(true);
    let err = f.export().unwrap_err();
    assert!(err.contains("refused"), "refused at the next use, with no rebuild: {err}");
    f.set_private(false);
    assert!(f.export().is_err(), "still refused after a clean read, with no relabel");
    assert!(f.origin_label().has(Mark::LibraryPrivate), "the mark was written back");
    let w = Keeps::new();
    rebuild(&f.lib(Deny), &f, &w);
    assert_masked(&w.briefs(), &f, &title, "deny after the mark was added");

    // 3. Unreadable once: every mark, kept after it is readable again, until the operator relabels the topic.
    let f = fx(false);
    assert!(f.origin_label().is_empty());
    let dir = f.topic.dir.clone();
    let away = dir.with_extension("away");
    std::fs::rename(&dir, &away).unwrap();
    assert!(every(&f.origin_label()), "an unreadable origin item is every mark");
    std::fs::rename(&away, &dir).unwrap();
    assert!(every(&f.origin_label()), "and stays so once it is readable again");
    crate::label::relabel(&f.home, &f.ws, None).unwrap();
    assert!(every(&f.origin_label()), "a plain relabel does not lower it");
    topic_origin::relabel_topic(&f.lib(All), &f.slug, &f.origin(), &[]).unwrap();
    assert!(f.origin_label().is_empty(), "the operator's relabel of the topic does");

    // 4. Two concurrent uses that observe different new marks both keep theirs. The origin holds a research record and a claim; use 1
    //    reads the record private, then, paused inside the use, the record turns public and the claim `personal`; use 2 runs whole and
    //    observes only the claim's mark. Both write back: the stored label holds both.
    let f = fx(false);
    let l = f.lib(All);
    let cid = public_material(&l, &f.home).claims[0]["id"].as_str().unwrap().to_string();
    let items = vec![format!("research/topics/{}", f.topic.id), format!("claim/{cid}")];
    let id = record(&l, &f.ws, "race", &items, &Label::none(), &[]);
    f.set_private(true);
    let (home, ws) = (f.home.clone(), f.ws.clone());
    let paused = std::sync::Arc::new(std::sync::Barrier::new(2));
    let go = std::sync::Arc::new(std::sync::Barrier::new(2));
    let (p1, g1, id1, h1, w1) = (paused.clone(), go.clone(), id.clone(), home.clone(), ws.clone());
    let first = std::thread::spawn(move || {
        let l = Library::in_home(&h1).with_workspace(&w1);
        let once = std::sync::atomic::AtomicBool::new(false);
        let hook = |item: &str| {
            if item.starts_with("claim/") && !once.swap(true, std::sync::atomic::Ordering::SeqCst) {
                p1.wait();
                g1.wait();
            }
        };
        topic_origin::resolve_with(&l, Some(&w1), Some(&id1), Some(&hook))
    });
    paused.wait();
    f.set_private(false);
    crate::handling::Handling::of(&ws, &home).operator_set(&crate::handling::claim_item(&cid), crate::handling::Trait::Personal).unwrap();
    let two = topic_origin::resolve(&l, Some(&ws), Some(&id));
    go.wait();
    let one = first.join().unwrap();
    assert!(one.has(Mark::LibraryPrivate), "use 1 observed the record's mark: {:?}", one.names());
    assert!(two.has(Mark::Personal), "use 2 observed the claim's mark: {:?}", two.names());
    let stored = topic_origin::read(&l, &id).unwrap().label;
    assert!(stored.has(Mark::LibraryPrivate) && stored.has(Mark::Personal), "both marks are stored: {:?}", stored.names());
}

/// AC-141-E1-6, as 141-E2 replaces its version checks: a queued export and a brief made before an origin item is replaced by a private
/// version are refused or masked when used after it; a copy with no topic id, or with a topic id and no origin record id, is every mark;
/// after a private origin item is replaced by public content under the same key and a plain relabel, the old title keeps its mark, and
/// only a rebuild from the new origin gives a public title; a rebuild waits for a use that holds the lock; a captured brief carries one
/// consistent pair.
#[test]
fn detached_copy_resolves_origin() {
    let f = fx(false);
    let l = f.lib(Deny);
    rebuild(&f.lib(All), &f, &Keeps::new());
    // the copies: a queued export (the page's record as it was), and a brief captured under the lock
    let queued = l.topic_side(&f.slug).unwrap();
    let brief = topic_origin::capture(&l, &f.slug).unwrap();
    assert!(brief.origin_label.is_empty() && decide(&at_sink(&l, Some(&f.ws), &queued), Sink::PageExport).kind != crate::label::Kind::Refuse, "public before the replacement");
    // the origin item is replaced by a private version under the same research id
    f.topic.amend(|r| {
        r["question"] = json!("What does the harbour master keep in the zarquon drawer?");
        r["private"] = json!(true);
    })
    .unwrap();
    assert!(at_sink(&l, Some(&f.ws), &queued).has(Mark::LibraryPrivate), "the queued export carries the new mark");
    assert!(f.export().is_err());
    assert!(topic_origin::resolve(&l, Some(&f.ws), brief.origin_record.as_deref()).has(Mark::LibraryPrivate), "the brief's origin carries it");
    assert!(l.title_is_private(&brief.side), "and its title is masked");
    // a copy with no topic id, and one with a topic id but no origin record id
    for strip in [vec!["slug", topic_origin::SIDE_KEY, topic_origin::TOPIC_KEY], vec![topic_origin::SIDE_KEY]] {
        let mut copy = queued.clone();
        for k in &strip {
            copy.as_object_mut().unwrap().remove(*k);
        }
        assert!(every(&at_sink(&l, Some(&f.ws), &copy)), "{strip:?}");
    }
    assert!(every(&topic_origin::resolve(&l, Some(&f.ws), None)));
    assert!(every(&topic_origin::resolve(&l, Some(&f.ws), Some("o-ffffffffffffffffffffffff"))), "an unknown origin record");

    // A private origin replaced by public content under the same key, then a plain relabel: the old title keeps its mark (captured
    // with its text); only a rebuild from the new origin gives a public title (a topic with no writer's page takes a new slug).
    let g = fx(true);
    let gl = g.lib(Deny);
    let old_id = g.origin();
    let old_title = g.title();
    g.topic.amend(|r| {
        r["question"] = json!("How are tidal gauges at the public quay read?");
        r["private"] = json!(false);
    })
    .unwrap();
    crate::label::relabel(&g.home, &g.ws, None).unwrap();
    assert!(topic_origin::resolve(&gl, Some(&g.ws), Some(&old_id)).has(Mark::LibraryPrivate), "a plain relabel does not lower it");
    assert!(gl.title_is_private(&gl.topic_side(&g.slug).unwrap()), "the old title is still masked");
    // a rebuild from the new origin waits for a use holding the topic's lock
    let held = std::sync::Arc::new(std::sync::Barrier::new(2));
    let (h, hh, ww, key) = (held.clone(), g.home.clone(), g.ws.clone(), topic_origin::key_of(&gl.topic_side(&g.slug).unwrap()));
    let holder = std::thread::spawn(move || {
        let l = Library::in_home(&hh).with_workspace(&ww);
        let _lock = topic_origin::lock(&l, &key).unwrap();
        h.wait();
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::time::Instant::now()
    });
    held.wait();
    let (new_slug, made) = gl.topic_reorigin(&g.slug, 50).unwrap();
    let after = std::time::Instant::now();
    let released = holder.join().unwrap();
    assert!(made && after >= released, "the rebuild from a new origin waited for the lock");
    let new_side = gl.topic_side(&new_slug).unwrap();
    assert_ne!(new_slug, g.slug, "a topic with no writer's page takes the new slug");
    assert_ne!(new_side["title"].as_str().unwrap(), old_title);
    assert_ne!(new_side[topic_origin::SIDE_KEY].as_str().unwrap(), old_id, "a new origin record");
    assert!(topic_origin::read(&gl, &old_id).is_some(), "the old one is kept");
    assert!(gl.origin_label(&new_side).is_empty(), "the new origin is public: {:?}", gl.origin_label(&new_side).names());
    assert!(!gl.title_is_private(&new_side), "only the rebuild from the new origin gives a public title");
    assert!(topic_origin::resolve(&gl, Some(&g.ws), Some(&old_id)).has(Mark::LibraryPrivate), "a copy of the old title is still refused");

    // A brief captured while a rebuild publishes a new origin carries one consistent pair.
    let p = fx(false);
    let pl = p.lib(All);
    let side = pl.topic_side(&p.slug).unwrap();
    let key = topic_origin::key_of(&side);
    let (hh, ww, slug, k2) = (p.home.clone(), p.ws.clone(), p.slug.clone(), key.clone());
    let started = std::sync::Arc::new(std::sync::Barrier::new(2));
    let s2 = started.clone();
    let publisher = std::thread::spawn(move || {
        let l = Library::in_home(&hh).with_workspace(&ww);
        let _lock = topic_origin::lock(&l, &k2).unwrap();
        s2.wait();
        let mut side = l.topic_side(&slug).unwrap();
        let id = record(&l, &ww, &k2, &[], &Label::none(), &[]);
        // the title first, the record id a moment later: a reader without the lock could see the new title with the old id
        side["title"] = json!("New harbour title");
        l.write_topic_side(&slug, &side).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        side[topic_origin::SIDE_KEY] = json!(id);
        l.write_topic_side(&slug, &side).unwrap();
        id
    });
    started.wait();
    let cap = topic_origin::capture(&pl, &p.slug).unwrap();
    let new_id = publisher.join().unwrap();
    assert_eq!(cap.title.as_str(), "New harbour title", "one consistent pair");
    assert_eq!(cap.origin_record.as_deref(), Some(new_id.as_str()), "one consistent pair");
}

/// AC-141-E1-7: for one private-origin title, the model-facing brief masks it under `deny` and under `allow` on a route `allow` excludes,
/// and shows it unchanged under `all` and under `allow` on a route it permits; the local page shows it in every case.
#[test]
fn policy_matrix() {
    let f = fx(true);
    f.drop_record();
    let title = f.title();
    let cases: [(&str, Library, bool); 5] = [
        ("deny", f.lib(Deny), true),
        ("allow, a foreign route", f.lib(Allow).with_route_foreign(true), true),
        ("allow, a route not known", f.lib(Allow), true),
        ("all", f.lib(All), false),
        ("allow, the host's own family", f.lib(Allow).with_route_foreign(false), false),
    ];
    for (what, l, masked) in cases {
        let w = Keeps::new();
        rebuild(&l, &f, &w);
        let briefs = w.briefs();
        if masked {
            assert_masked(&briefs, &f, &title, what);
        } else {
            assert!(briefs.contains(&title), "{what}: the title is shown unchanged: {briefs}");
        }
        assert!(page_md(&f).contains(&title), "{what}: the local page shows the title");
    }
}

/// AC-141-E1-6 (creation): an origin made without a workspace to read its research record is every mark, and neither a read with a
/// workspace nor a plain relabel lowers it; an origin keeps the label taken in the read its text came from, so a record that turns
/// public between that read and the origin's own keeps its mark.
#[test]
fn detached_copy_resolves_origin_at_creation() {
    let f = fx(false);
    let bare = Library::in_home(&f.home);
    let slug = bare.topic_create("Harbour lanterns", Origin::Research(f.topic.id.clone()), 1).unwrap().slug;
    let side = bare.topic_side(&slug).unwrap();
    let l = f.lib(All);
    assert!(every(&l.origin_label(&side)), "recorded with no workspace: every mark");
    assert!(every(&l.origin_label(&side)), "and a read with a workspace does not lower it");
    crate::label::relabel(&f.home, &f.ws, None).unwrap();
    assert!(every(&l.origin_label(&l.topic_side(&slug).unwrap())), "nor does a plain relabel");
    // the text was read from a private version; the record is public by the time the origin is made
    let item = format!("research/topics/{}", f.topic.id);
    let mut private = f.topic.read().unwrap();
    private["private"] = json!(true);
    let id = record(&l, &f.ws, "snap", std::slice::from_ref(&item), &topic_origin::research_label(&item, &private), &[]);
    assert!(topic_origin::resolve(&l, Some(&f.ws), Some(&id)).has(Mark::LibraryPrivate), "the label taken with the text is kept");
    let id = record(&l, &f.ws, "snap2", std::slice::from_ref(&item), &Label::none(), &[]);
    assert!(topic_origin::resolve(&l, Some(&f.ws), Some(&id)).is_empty(), "a public read is public");
}

// ---- 141-E2 (§11) ------------------------------------------------------------------------------------------------------------------

/// Writes [`Keeps`]'s draft (or [`Bad`]'s, citing `bad`), proposes `title`, and runs `during` while it writes: after the brief was built,
/// before the page and its title are published.
struct During {
    title: Option<String>,
    bad: Option<String>,
    during: Box<dyn Fn() + Send + Sync>,
    briefs: Mutex<Vec<String>>,
}
fn during(title: Option<&str>, bad: Option<&str>, f: impl Fn() + Send + Sync + 'static) -> During {
    During { title: title.map(String::from), bad: bad.map(String::from), during: Box::new(f), briefs: Default::default() }
}
impl PageWriter for During {
    fn write<'a>(&'a self, b: &'a str) -> WriterFuture<'a> {
        self.briefs.lock().unwrap().push(b.to_string());
        (self.during)();
        let b = b.to_string();
        Box::pin(async move {
            let mut d = match &self.bad {
                Some(c) => Bad(c.clone()).write(&b).await?,
                None => Keeps::new().write(&b).await?,
            };
            if let Some(t) = &self.title {
                d.push_str(&format!("\n<!-- page: kind=article; volatility=low; days=90; reason=settled; title={t} -->"));
            }
            Ok(d)
        })
    }
    fn rewrite<'a>(&'a self, d: &'a str, _f: &'a [String]) -> WriterFuture<'a> {
        let d = d.to_string();
        Box::pin(async move { Ok(d) })
    }
}

/// A passage of the knowledge base at `rel_path`, as the index gathers one for a topic page.
fn passage(rel_path: &str) -> crate::library::page_check::KbRecord {
    crate::library::page_check::KbRecord { label: "s-kb-00000000000000a1".into(), kind: "passage".into(), title: "Ledger notes".into(), locator: format!("{rel_path}#L1-L2"), origin: "library (internal_generated)".into(), status: "○ not validated".into(), text: "The ledger notes are kept with the keeper.".into(), hash: "h".into(), rel_path: rel_path.into(), start_line: 1 }
}

/// The handling item of a workspace passage at `knowledge/<name>`.
const PASSAGE: &str = "knowledge/ledger.md";
const PASSAGE_ITEM: &str = "local/knowledge/ledger.md";

/// Rebuild `slug` with the public claim and the passage [`PASSAGE`] in its material.
fn rebuild_with_passage(l: &Library, f: &Fx, slug: &str, w: &dyn PageWriter) -> Result<TopicEntry, String> {
    let side = l.topic_side(slug).unwrap();
    let mut gathered = public_material(l, &f.home);
    gathered.records = vec![passage(PASSAGE)];
    let seed = crate::topic_seed::of_material(&gathered);
    let lib = Library::in_home(&f.home).with_workspace(&f.ws).with_private_to_models(l.private_to_models()).with_records(gathered.records.clone());
    let cfg = PagesConfig::default();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let _ = side;
    rt.block_on(lib.topic_rebuild(TopicRequest { slug, now: 10, settings: &cfg, style: bib::Format::Plain, gathered, gaps: vec![], seed, held: &crate::topic_seed::NoHeldText, cancel: None }, w, &pass(), &TokenLedger::new(1_000_000), &|| Ok(())))
}

fn handling(f: &Fx) -> crate::handling::Handling {
    crate::handling::Handling::of(&f.ws, &f.home)
}

/// AC-141-E2-1: an evidence item is replaced by a public version after the writer's brief is built and before the title is published;
/// the published title's origin label keeps the private mark. Once with a `research/` item (a rebuild from a new origin, the record
/// turning public between its read and the publish) and once with a `record/` item lowered in place while the writer writes.
#[test]
fn label_captured_with_brief() {
    // `record/`: a passage marked `personal` is in the brief; while the writer writes, it is made public in place.
    let f = fx(false);
    let l = f.lib(All);
    handling(&f).operator_set(PASSAGE_ITEM, crate::handling::Trait::Personal).unwrap();
    let (h, w) = (f.home.clone(), f.ws.clone());
    let writer = during(Some("Zarquon ledger"), None, move || {
        crate::handling::Handling::of(&w, &h).operator_clear(PASSAGE_ITEM, crate::handling::Trait::Personal).unwrap();
    });
    let e = rebuild_with_passage(&l, &f, &f.slug, &writer).unwrap();
    assert!(writer.briefs.lock().unwrap().join("\n").contains("The ledger notes are kept with the keeper."), "the passage's text reached the writer");
    let side = l.topic_side(&e.slug).unwrap();
    assert_eq!((side["title"].as_str(), side["title_source"].as_str()), (Some("Zarquon ledger"), Some("writer")), "the writer's title is published");
    assert!(topic_origin::items_label(&l, Some(&f.ws), &[format!("record/{PASSAGE}")]).is_empty(), "the passage is public now");
    let origin = l.origin_label(&side);
    assert!(origin.has(Mark::Personal), "the title keeps the mark taken with the brief: {:?}", origin.names());
    let rec = topic_origin::read(&l, side[topic_origin::SIDE_KEY].as_str().unwrap()).unwrap();
    assert!(rec.items.contains(&format!("record/{PASSAGE}")) && rec.slug_from.is_some(), "the record holds the brief's items and keeps the slug's origin");

    // `research/`: the record gives a new question while private; it turns public between the read and the publish.
    let g = fx(true);
    let gl = g.lib(All);
    g.topic.amend(|r| r["question"] = json!("How does the harbour keeper count the boats?")).unwrap();
    // turned public after the read that gave the new title and before the origin record is made
    let t = g.topic.clone();
    AFTER_READ.with(|a| *a.borrow_mut() = Some(Box::new(move || t.amend(|r| r["private"] = json!(false)).unwrap())));
    let (new_slug, made) = gl.topic_reorigin(&g.slug, 50).unwrap();
    AFTER_READ.with(|a| *a.borrow_mut() = None);
    assert!(made);
    assert_eq!(g.topic.read().unwrap()["private"], json!(false), "the record is public by the time the title is published");
    let side = gl.topic_side(&new_slug).unwrap();
    assert!(side["title"].as_str().unwrap().to_lowercase().contains("boats"), "the new title: {}", side["title"]);
    assert!(gl.origin_label(&side).has(Mark::LibraryPrivate), "the title keeps the mark taken in the read: {:?}", gl.origin_label(&side).names());
    let rec = topic_origin::read(&gl, side[topic_origin::SIDE_KEY].as_str().unwrap()).unwrap();
    assert!(rec.deps.is_empty() && rec.slug_from.is_none(), "nothing is inherited from the old origin: the mark is the read's own");
    assert!(rec.label.has(Mark::LibraryPrivate), "it is stored in the new record");
}

/// AC-141-E2-2: A's title depends on peer B's origin record. With no rebuild of either: a mark added to an item under B masks A on A's
/// first use, B never resolved; a mark added to B's origin label masks A on its next use. A renamed (new slug, question kept) still
/// resolves B's marks. A missing or corrupt dependency is every mark. A resolution during which one item is raised and another lowered
/// starts again and never returns a label without the raised mark.
/// AC-141-E2-2 (the red-team reads t_0159, t_0164): a resolution that overlaps a lowering never reads it as stable. A real lowering
/// (an item's `personal` cleared) is held after its record is written and before its epoch is even again; a resolution started then
/// is seen to wait (it starts over at least once while the lowering is held) and, once the lowering ends, reads the lowered state. A
/// lowering that stopped part way is settled by the next reader.
#[test]
fn lowering_in_progress_is_never_read_as_stable() {
    use std::sync::mpsc::channel;
    let f = fx(false);
    let l = f.lib(All);
    let cid = public_material(&l, &f.home).claims[0]["id"].as_str().unwrap().to_string();
    let (item, handled) = (format!("claim/{cid}"), crate::handling::claim_item(&cid));
    // the record is made while the item is public, then the item is raised (not resolved, so nothing is written back to the record)
    let id = record(&l, &f.ws, "inprog", std::slice::from_ref(&item), &Label::none(), &[]);
    assert!(topic_origin::items_label(&l, Some(&f.ws), std::slice::from_ref(&item)).is_empty(), "public at first");
    handling(&f).operator_set(&handled, crate::handling::Trait::Personal).unwrap();
    assert!(topic_origin::items_label(&l, Some(&f.ws), std::slice::from_ref(&item)).has(Mark::Personal), "marked before the lowering");
    // the lowering: written, then held odd until `go`
    let (written_tx, written_rx) = channel::<()>();
    let (go_tx, go_rx) = channel::<()>();
    let (home, ws, it) = (f.home.clone(), f.ws.clone(), handled.clone());
    let lowerer = std::thread::spawn(move || {
        let go_rx = std::sync::Mutex::new(go_rx);
        crate::handling::LOWERED_WRITTEN.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                written_tx.send(()).unwrap();
                go_rx.lock().unwrap().recv_timeout(std::time::Duration::from_secs(60)).unwrap();
            }))
        });
        crate::handling::Handling::of(&ws, &home).operator_clear(&it, crate::handling::Trait::Personal).unwrap();
    });
    written_rx.recv_timeout(std::time::Duration::from_secs(60)).expect("the lowering wrote its record");
    assert!(topic_origin::epoch(&l, Some(&f.ws)).is_none(), "odd while the lowering is held");
    // a resolution started now: it says when it starts over
    let (waited_tx, waited_rx) = channel::<()>();
    let (done_tx, done_rx) = channel();
    let (home, ws, id2) = (f.home.clone(), f.ws.clone(), id.clone());
    std::thread::spawn(move || {
        topic_origin::ON_SETTLE_WAIT.with(|h| *h.borrow_mut() = Some(Box::new(move || {
            let _ = waited_tx.send(());
        })));
        let l = Library::in_home(&home).with_workspace(&ws);
        done_tx.send(topic_origin::resolve(&l, Some(&ws), Some(&id2))).unwrap();
    });
    waited_rx.recv_timeout(std::time::Duration::from_secs(60)).expect("the resolution met the lowering in progress and started over");
    assert!(done_rx.try_recv().is_err(), "and has not returned while it is held");
    go_tx.send(()).unwrap();
    lowerer.join().unwrap();
    let got = done_rx.recv_timeout(std::time::Duration::from_secs(60)).unwrap();
    assert!(!got.has(Mark::Personal), "after the end it reads the lowered item, not a mix: {:?}", got.names());
    assert!(topic_origin::epoch(&l, Some(&f.ws)).is_some(), "even again");
    // one that stopped part way (dropped without its end) is settled by the next reader, never left odd
    let epoch_file = crate::handling::dir(&f.ws).join("lowering-epoch");
    drop(crate::handling::begin_lowering(&epoch_file).unwrap());
    assert!(topic_origin::epoch(&l, Some(&f.ws)).is_none(), "read as in progress once");
    assert!(topic_origin::epoch(&l, Some(&f.ws)).is_some(), "then settled");
}

/// The red-team reads t_0162, t_0163 of 141-E2 (§10 item 4): each title a page may copy is matched to its own binding by slug. A
/// binding missing for one linked or shown topic, two bindings of one slug standing in for two titles, a binding whose record was made for
/// another topic, and a binding not of its form each make the page every mark; the matched bindings leave a public page public.
#[test]
fn link_bindings_match_each_title() {
    let f = fx(false);
    let l = f.lib(All);
    rebuild(&l, &f, &Keeps::new());
    let b = l.topic_create("Harbour gauges", Origin::Operator, 1).unwrap().slug;
    let c = l.topic_create("Harbour lanterns", Origin::Operator, 1).unwrap().slug;
    let origin_of = |s: &str| l.topic_side(s).unwrap()[topic_origin::SIDE_KEY].as_str().unwrap().to_string();
    let (ob, oc) = (origin_of(&b), origin_of(&c));
    let mut side = l.topic_side(&f.slug).unwrap();
    side[topic_origin::SIDE_KEY] = json!(record(&l, &f.ws, &f.slug, &[], &Label::none(), &[]));
    side["links"] = json!([b]);
    side[topic_origin::SHOWN_KEY] = json!([c]);
    let page = |side: &Value| crate::label::Labeller::new(Some(&l), Some(&f.ws)).page(side).0;
    let every = |x: &Label| x.marks().len() == Label::every("x").marks().len();
    side[topic_origin::LINKS_KEY] = json!([{"slug": b, "origin": ob}, {"slug": c, "origin": oc}]);
    assert!(page(&side).is_empty(), "each title bound to its own record: public: {:?}", page(&side).names());
    side[topic_origin::LINKS_KEY] = json!([{"slug": b, "origin": ob}, {"slug": b, "origin": ob}]);
    assert!(every(&page(&side)), "two bindings of one slug do not bind the other title");
    side[topic_origin::LINKS_KEY] = json!([{"slug": b, "origin": ob}, {"slug": c, "origin": ob}]);
    assert!(every(&page(&side)), "a binding whose record was made for another topic");
    side[topic_origin::LINKS_KEY] = json!([{"slug": b, "origin": ob}]);
    assert!(every(&page(&side)), "a title the writer was shown, not linked, with no binding");
    side[topic_origin::LINKS_KEY] = json!([{"slug": c, "origin": oc}]);
    assert!(every(&page(&side)), "a linked title with no binding");
    side[topic_origin::LINKS_KEY] = json!([{"slug": b, "origin": ob}, {"slug": c, "origin": oc}]);
    let mut unshown = side.clone();
    unshown.as_object_mut().unwrap().remove(topic_origin::SHOWN_KEY);
    assert!(every(&page(&unshown)), "bindings with no record of the titles shown");
    // a malformed entry in either list is every mark, never skipped (the red-team read t_0169)
    let mut null_shown = side.clone();
    null_shown[topic_origin::SHOWN_KEY] = json!([c, null]);
    assert!(every(&page(&null_shown)), "a shown-only title whose slug is null");
    let mut odd_link = side.clone();
    odd_link["links"] = json!([b, 7]);
    assert!(every(&page(&odd_link)), "a linked title that is not a slug");
    // with no bindings at all (the red-team read t_0170): both lists are still checked
    let mut none = side.clone();
    none.as_object_mut().unwrap().remove(topic_origin::LINKS_KEY);
    none["links"] = json!([]);
    none[topic_origin::SHOWN_KEY] = json!([]);
    assert!(page(&none).is_empty(), "no bindings, nothing linked or shown: public: {:?}", page(&none).names());
    let mut v = none.clone();
    v[topic_origin::SHOWN_KEY] = json!([null]);
    assert!(every(&page(&v)), "no bindings, a shown title whose slug is null");
    let mut v = none.clone();
    v[topic_origin::SHOWN_KEY] = json!([c]);
    assert!(every(&page(&v)), "no bindings, a shown title with no binding");
    let mut v = none.clone();
    v["links"] = Value::Null;
    assert!(every(&page(&v)), "no bindings, an explicit null link list");
    let mut v = none.clone();
    v[topic_origin::SHOWN_KEY] = Value::Null;
    assert!(every(&page(&v)), "no bindings, an explicit null shown list");
    let mut v = none.clone();
    v[topic_origin::LINKS_KEY] = Value::Null;
    v[topic_origin::SHOWN_KEY] = json!([c]);
    assert!(every(&page(&v)), "null bindings, a shown title with no binding");
    let mut v = side.clone();
    v["links"] = Value::Null;
    assert!(every(&page(&v)), "with bindings, an explicit null link list");
    let mut gone = side.clone();
    gone[topic_origin::LINKS_KEY] = json!([{"slug": b, "origin": ob}, {"slug": c, "origin": oc}, {"slug": "no-such-topic", "origin": ob}]);
    assert!(every(&page(&gone)), "a binding whose slug names no topic now");
    side[topic_origin::LINKS_KEY] = json!([ob, oc]);
    assert!(every(&page(&side)), "a binding not of its form (the count-only form)");
    side[topic_origin::LINKS_KEY] = Value::Null;
    assert!(every(&page(&side)), "links with no bindings at all");
}

/// The red-team read t_0162 of 141-E2 (§11 item 6): a retitle planned, then overtaken by an operator's rename that kept the slug,
/// is not applied over the rename.
#[test]
fn a_stale_retitle_plan_is_not_applied() {
    let f = fx(false);
    let l = f.lib(All);
    // the topic's title is code's (derived): the plan would replace it
    let mut side = l.topic_side(&f.slug).unwrap();
    side["title_source"] = json!(TitleSource::Derived.as_str());
    side["title"] = json!("Quay keeper logs");
    l.write_topic_side(&f.slug, &side).unwrap();
    let planned = l.topic_retitle(&f.ws, false);
    let p = planned.iter().find(|p| p.slug == f.slug).cloned().expect("a plan for the topic");
    // the operator renames it meanwhile, keeping its slug
    let mut side = l.topic_side(&f.slug).unwrap();
    side["title"] = json!("The operator's title");
    side["title_source"] = json!(TitleSource::Operator.as_str());
    l.write_topic_side(&f.slug, &side).unwrap();
    let e = l.topic_retitle_one(&p).unwrap_err();
    assert!(e.contains("changed since the retitle was planned"), "{e}");
    assert_eq!(l.topic_side(&f.slug).unwrap()["title"], "The operator's title", "the rename stands");
}

/// The red-team read t_0162 of 141-E2 (§11 item 6): a topic that moves through a vacant slug and on keeps it reserved; a creator
/// that found the slug vacant before the move does not publish there, and takes the next free slug.
#[test]
fn a_slug_moved_through_is_not_taken_by_a_creator() {
    let f = fx(false);
    let l = f.lib(All);
    let moving = l.topic_create("Harbour gauges", Origin::Operator, 1).unwrap().slug;
    // the move into `quay-ledger` and on, as a rename publishes it
    let side = l.topic_side(&moving).unwrap();
    l.write_topic_side_new("quay-ledger", &side).unwrap();
    std::fs::remove_file(l.root().join("pages").join("quay-ledger.json")).ok();
    assert!(l.topic_side("quay-ledger").is_none(), "the slug is vacant again");
    // a creator for that slug now
    let e = l.topic_create("Quay ledger", Origin::Operator, 2).unwrap();
    assert_ne!(e.slug, "quay-ledger", "the reserved slug is not taken: {}", e.slug);
    // the moving topic may come back to it
    assert!(l.write_topic_side_new("quay-ledger", &side).is_ok(), "its own reservation lets it back");
}

/// The red-team read t_0169: a temporary name left by a process that stopped between linking it into place and removing it is the
/// live file's other name; a new write never goes through it, and takes the next name.
#[test]
fn a_left_temporary_name_never_writes_through_the_live_file() {
    let t = tempfile::tempdir().unwrap();
    let live = t.path().join("quay-ledger");
    std::fs::write(&live, "the-live-owner").unwrap();
    let left = t.path().join("left-0");
    std::fs::hard_link(&live, &left).unwrap();
    let name = |n: u32| t.path().join(format!("left-{n}"));
    let p = super::write_exclusive_temp(b"another-key", &name).unwrap();
    assert_eq!(p, name(1), "the taken name is passed over");
    assert_eq!(std::fs::read_to_string(&live).unwrap(), "the-live-owner", "the live file is untouched");
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "another-key");
}

#[test]
fn peer_raise_propagates() {
    let b = fx(false);
    let l = b.lib(Deny);
    let a = l.topic_create("Harbour gauges", Origin::Operator, 1).unwrap().slug;
    let b_origin = b.origin();
    let a_origin = record(&l, &b.ws, "harbour-gauges", &[], &Label::none(), std::slice::from_ref(&b_origin));
    point(&l, &a, &a_origin);
    assert!(!l.title_is_private(&l.topic_side(&a).unwrap()), "public at first");
    // an item under B gains `library_private`: A's first use masks it; B's record was never resolved
    b.set_private(true);
    assert!(l.title_is_private(&l.topic_side(&a).unwrap()), "A's first use sees the mark under B");
    assert!(topic_origin::read(&l, &b_origin).unwrap().label.is_empty(), "B was never resolved (its stored label is untouched)");
    b.set_private(false);
    let a_label = topic_origin::read(&l, &a_origin).unwrap().label;
    assert!(a_label.has(Mark::LibraryPrivate), "the mark was written back into A's record");

    // B's origin label gains a mark: A's next use masks the title
    let b2 = fx(false);
    let l2 = b2.lib(Deny);
    let a2 = l2.topic_create("Harbour gauges", Origin::Operator, 1).unwrap().slug;
    let a2_origin = record(&l2, &b2.ws, "harbour-gauges", &[], &Label::none(), &[b2.origin()]);
    point(&l2, &a2, &a2_origin);
    assert!(!l2.title_is_private(&l2.topic_side(&a2).unwrap()));
    topic_origin::union_into(&l2, &b2.origin(), &Label::none().with(Mark::Confidential, "test")).unwrap();
    assert!(l2.origin_label(&l2.topic_side(&a2).unwrap()).has(Mark::Confidential), "A's next use carries B's new mark");
    // A renamed, its slug changed and its question kept: it still resolves B's marks
    let renamed = l2.topic_rename(&a2, "Quay gauge readings").unwrap();
    assert_ne!(renamed.slug, a2, "the slug changed");
    let side = l2.topic_side(&renamed.slug).unwrap();
    assert_eq!(side["query"].as_str(), Some("Harbour gauges"), "the question is kept");
    assert!(l2.origin_label(&side).has(Mark::Confidential), "the renamed topic still carries B's mark");

    // a missing or a corrupt dependency
    let d = record(&l2, &b2.ws, "dep", &[], &Label::none(), &[]);
    let c = record(&l2, &b2.ws, "child", &[], &Label::none(), std::slice::from_ref(&d));
    assert!(topic_origin::resolve(&l2, Some(&b2.ws), Some(&c)).is_empty());
    let dp = l2.root().join(topic_origin::DIR).join(format!("{d}.json"));
    std::fs::write(&dp, "not json").unwrap();
    assert!(every(&topic_origin::resolve(&l2, Some(&b2.ws), Some(&c))), "a corrupt dependency is every mark");
    // a fresh child for the missing one, so a mark the corrupt case wrote back cannot stand in for it
    let d2 = record(&l2, &b2.ws, "dep2", &[], &Label::none(), &[]);
    let c2 = record(&l2, &b2.ws, "child2", &[], &Label::none(), std::slice::from_ref(&d2));
    assert!(topic_origin::resolve(&l2, Some(&b2.ws), Some(&c2)).is_empty());
    std::fs::remove_file(l2.root().join(topic_origin::DIR).join(format!("{d2}.json"))).unwrap();
    assert!(every(&topic_origin::resolve(&l2, Some(&b2.ws), Some(&c2))), "a missing dependency is every mark");

    // the interleaving: after the research item is read public, it is raised and a claim of the same record is lowered
    let f = fx(false);
    let fl = f.lib(Deny);
    let cid = public_material(&fl, &f.home).claims[0]["id"].as_str().unwrap().to_string();
    handling(&f).operator_set(&crate::handling::claim_item(&cid), crate::handling::Trait::Personal).unwrap();
    let items = vec![format!("research/topics/{}", f.topic.id), format!("claim/{cid}")];
    let id = record(&fl, &f.ws, "inter", &items, &Label::none(), &[]);
    // after the research item is read public, it is raised and the claim, read next, is lowered: a resolver that did not start over
    // would return the claim read after the lowering beside the research item read before the raise
    let reads = AtomicUsize::new(0);
    let (t, h, w) = (f.topic.clone(), f.home.clone(), f.ws.clone());
    let hook = |item: &str| {
        if item.starts_with("research/") && reads.fetch_add(1, SeqCst) == 0 {
            t.amend(|r| r["private"] = json!(true)).unwrap();
            crate::handling::Handling::of(&w, &h).operator_clear(&crate::handling::claim_item(&cid), crate::handling::Trait::Personal).unwrap();
        }
    };
    let got = topic_origin::resolve_with(&fl, Some(&f.ws), Some(&id), Some(&hook));
    assert!(reads.load(SeqCst) >= 2, "the resolver started over: the research item was read {} time(s)", reads.load(SeqCst));
    assert!(got.has(Mark::LibraryPrivate), "and saw the raise: {:?}", got.names());
}

/// AC-141-E2-3: an item replaced by a public version between the writer receiving its brief and the failed draft being logged, and one
/// replaced after logging: replay under `deny` rejects both before any validator call. A direct brief item captured public and raised
/// before replay makes the gate reject the entry. An entry with no stored labels is rejected.
#[test]
fn replay_uses_captured_labels() {
    let f = fx(false);
    let l = f.lib(All);
    let deny = f.lib(Deny);
    let wid = add(&l, &f.home, "wind.md", "# Wind\n\nThe quay keeper logs the wind each day.\n");
    let a = AnchorSpec { source_id: wid, locator: Some("§1".into()), quote: "logs the wind".into(), ..Default::default() };
    let other = l.add_claim("The quay keeper logs the wind.", &ClaimOpts::default(), &[a]).unwrap()["id"].as_str().unwrap().to_string();
    let logged = |slug: &str| l.failed_drafts(None).iter().rev().find(|e| e["data"]["topic_slug"] == slug).map(|e| e["data"].clone()).expect("the failed draft is logged");

    // replaced between the brief and the log: the passage is lowered while the writer writes
    handling(&f).operator_set(PASSAGE_ITEM, crate::handling::Trait::Personal).unwrap();
    let (h, w) = (f.home.clone(), f.ws.clone());
    let lowers = during(None, Some(&other), move || {
        crate::handling::Handling::of(&w, &h).operator_clear(PASSAGE_ITEM, crate::handling::Trait::Personal).unwrap();
    });
    let _ = rebuild_with_passage(&l, &f, &f.slug, &lowers);
    let entry = logged(&f.slug);
    assert!(Label::from_stored_marks(&entry["brief_label"]).unwrap().has(Mark::Personal), "the brief's label was taken before the writer wrote: {}", entry["brief_label"]);
    assert!(topic_origin::items_label(&l, Some(&f.ws), &[format!("record/{PASSAGE}")]).is_empty(), "the passage is public now");
    let why = deny.replay_target(&entry, true).unwrap_err();
    assert!(why.contains("brief, its title's origin or a topic title it showed is labelled"), "rejected for the captured label: {why}");
    let mut stripped = entry.clone();
    stripped["brief_label"] = json!({"marks": []});
    assert!(deny.replay_target(&stripped, true).unwrap_err().contains("manifest"), "a label not logged with the manifest is refused");
    let origins = stripped["origin_records"].as_array().unwrap().clone();
    let items: Vec<String> = stripped["brief_items"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    stripped["brief_manifest"] = json!(topic_origin::manifest_digest(&items, &origins, &stripped["brief_label"]));
    assert!(deny.replay_target(&stripped, true).is_ok(), "the captured label is the only reason: {:?}", deny.replay_target(&stripped, true));

    // replaced after the log: logged while private, lowered afterwards
    let g = fx(false);
    let gl = g.lib(All);
    let gid = add(&gl, &g.home, "wind.md", "# Wind\n\nThe quay keeper logs the wind each day.\n");
    let a = AnchorSpec { source_id: gid, locator: Some("§1".into()), quote: "logs the wind".into(), ..Default::default() };
    let gother = gl.add_claim("The quay keeper logs the wind.", &ClaimOpts::default(), &[a]).unwrap()["id"].as_str().unwrap().to_string();
    handling(&g).operator_set(PASSAGE_ITEM, crate::handling::Trait::Personal).unwrap();
    let _ = rebuild_with_passage(&gl, &g, &g.slug, &during(None, Some(&gother), || {}));
    let entry = gl.failed_drafts(None).iter().rev().find(|e| e["data"]["topic_slug"] == g.slug.as_str()).map(|e| e["data"].clone()).unwrap();
    handling(&g).operator_clear(PASSAGE_ITEM, crate::handling::Trait::Personal).unwrap();
    let why = g.lib(Deny).replay_target(&entry, true).unwrap_err();
    assert!(why.contains("is labelled"), "rejected after the item was lowered, for its captured label: {why}");

    // a direct item captured public, raised before the replay
    let p = fx(false);
    let pl = p.lib(All);
    let pid = add(&pl, &p.home, "wind.md", "# Wind\n\nThe quay keeper logs the wind each day.\n");
    let a = AnchorSpec { source_id: pid, locator: Some("§1".into()), quote: "logs the wind".into(), ..Default::default() };
    let pother = pl.add_claim("The quay keeper logs the wind.", &ClaimOpts::default(), &[a]).unwrap()["id"].as_str().unwrap().to_string();
    let _ = rebuild_with(&pl, &p, &p.slug, &Bad(pother), &pass());
    let entry = pl.failed_drafts(None).iter().rev().find(|e| e["data"]["topic_slug"] == p.slug.as_str()).map(|e| e["data"].clone()).unwrap();
    assert!(p.lib(Deny).replay_target(&entry, true).is_ok(), "the public control is admitted: {:?}", p.lib(Deny).replay_target(&entry, true));
    let direct = entry["brief_items"].as_array().unwrap().iter().filter_map(Value::as_str).find(|i| i.starts_with("claim/")).unwrap().to_string();
    handling(&p).operator_set(&crate::handling::claim_item(direct.strip_prefix("claim/").unwrap()), crate::handling::Trait::Personal).unwrap();
    let why = p.lib(Deny).replay_target(&entry, true).unwrap_err();
    assert!(why.contains("is labelled"), "a direct item raised since is read now: {why}");
    let mut unbound = entry.clone();
    unbound["origin_records"] = json!([]);
    assert!(p.lib(Deny).replay_target(&unbound, true).unwrap_err().contains("do not include"), "the title's own origin must be among them");
    // no stored labels
    let mut legacy = entry.clone();
    legacy.as_object_mut().unwrap().remove("brief_label");
    assert!(p.lib(Deny).replay_target(&legacy, true).unwrap_err().contains("no labels"), "an entry with no stored labels is rejected");
}

/// AC-141-E2-4: lowering an item's mark does not lower the topic's origin label; `relabel --topic` does, by a new record. A resolver
/// writing back into the old record afterwards does not raise the relabelled topic. A dependency's mark comes back after relabelling A
/// and after relabelling B, and goes only with `--drop-dependency`. A relabel whose `--record` no longer matches is refused. A rebuild
/// that keeps the slug keeps the old origin's marks.
#[test]
fn relabel_is_per_topic() {
    let f = fx(true);
    let l = f.lib(All);
    let old = f.origin();
    f.set_private(false);
    assert!(f.origin_label().has(Mark::LibraryPrivate), "lowering the item does not lower the topic");
    let new = topic_origin::relabel_topic(&l, &f.slug, &old, &[]).unwrap();
    assert_ne!(new, old, "a new record");
    assert!(f.origin_label().is_empty(), "the operator's relabel lowered it");
    assert!(topic_origin::read(&l, &old).unwrap().label.has(Mark::LibraryPrivate), "the old record is kept as it was");
    // a resolver that read the old record before the relabel writes back after it: the topic is not raised
    topic_origin::union_into(&l, &old, &Label::every("late write-back")).unwrap();
    assert!(f.origin_label().is_empty(), "a write-back into the old record does not reach the topic");
    // a stale preview
    let err = topic_origin::relabel_topic(&l, &f.slug, &old, &[]).unwrap_err();
    assert!(err.starts_with("refused") && err.contains(&new), "{err}");

    // a dependency's mark
    let b = fx(false);
    let bl = b.lib(All);
    topic_origin::union_into(&bl, &b.origin(), &Label::none().with(Mark::Confidential, "test")).unwrap();
    let b_pinned = b.origin();
    let a = bl.topic_create("Harbour gauges", Origin::Operator, 1).unwrap().slug;
    let a_origin = record(&bl, &b.ws, "harbour-gauges", &[], &Label::none(), std::slice::from_ref(&b_pinned));
    point(&bl, &a, &a_origin);
    let a_label = |l: &Library| l.origin_label(&l.topic_side(&a).unwrap());
    assert!(a_label(&bl).has(Mark::Confidential));
    let a1 = topic_origin::relabel_topic(&bl, &a, &a_origin, &[]).unwrap();
    assert!(a_label(&bl).has(Mark::Confidential), "back after relabelling A");
    topic_origin::relabel_topic(&bl, &b.slug, &b_pinned, &[]).unwrap();
    assert!(b.origin_label().is_empty(), "B itself is lowered");
    assert!(a_label(&bl).has(Mark::Confidential), "back after relabelling B: A is pinned to the record it used");
    let err = topic_origin::relabel_topic(&bl, &a, &a1, &["o-000000000000000000000000".into()]).unwrap_err();
    assert!(err.contains("not a dependency"), "{err}");
    topic_origin::relabel_topic(&bl, &a, &a1, std::slice::from_ref(&b_pinned)).unwrap();
    assert!(a_label(&bl).is_empty(), "gone only with --drop-dependency");

    // a rebuild that keeps the slug (a topic with a writer's page) keeps the old origin's marks
    let k = fx(true);
    let kl = k.lib(All);
    rebuild(&kl, &k, &Keeps::new());
    let before = k.origin();
    k.topic.amend(|r| {
        r["question"] = json!("How are tidal gauges at the public quay read?");
        r["private"] = json!(false);
    })
    .unwrap();
    let (slug, made) = kl.topic_reorigin(&k.slug, 60).unwrap();
    assert!(made && slug == k.slug, "the slug is kept: {slug}");
    let side = kl.topic_side(&slug).unwrap();
    assert_ne!(side[topic_origin::SIDE_KEY].as_str(), Some(before.as_str()));
    assert_eq!(topic_origin::read(&kl, side[topic_origin::SIDE_KEY].as_str().unwrap()).unwrap().slug_from.as_deref(), Some(before.as_str()));
    assert!(kl.origin_label(&side).has(Mark::LibraryPrivate), "the kept slug keeps the old origin's mark");
}

/// AC-141-E2-5: a failure injected between writing the origin record and writing the topic's record leaves the old title with the old
/// origin. Two concurrent publications whose titles use each other's topics both finish. Two concurrent first-time creators of a sidecar,
/// both driven past the first absence check before either takes the lock, both keep their research association. A task holds one topic
/// lock at a time.
#[test]
fn publish_atomic_no_deadlock() {
    // the injected failure, on a rename and on a rebuild from a new origin, each on its own topic, checked at once
    for what in ["rename", "reorigin"] {
        let f = fx(false);
        let l = f.lib(All);
        let (title, origin) = (f.title(), f.origin());
        on_publish(|| Err("injected".into()));
        let r = if what == "rename" {
            l.topic_rename(&f.slug, "Harbour lantern ledger").map(|e| e.slug)
        } else {
            f.topic.amend(|r| r["question"] = json!("How does the quay keeper log lanterns?")).unwrap();
            l.topic_reorigin(&f.slug, 50).map(|(s, _)| s)
        };
        no_publish_hook();
        assert!(r.unwrap_err().contains("injected"), "{what}");
        let side = l.topic_side(&f.slug).unwrap();
        assert_eq!((side["title"].as_str(), side[topic_origin::SIDE_KEY].as_str()), (Some(title.as_str()), Some(origin.as_str())), "{what}: the old title with the old origin");
        let sides: Vec<String> = l.topic_sides().into_iter().map(|(s, _)| s).collect();
        assert_eq!(sides, vec![f.slug.clone()], "{what}: no destination was published");
    }
    let l = fx(false).lib(All);

    // two publications whose titles use each other's topics
    let t = tempfile::tempdir().unwrap();
    let home = t.path().to_path_buf();
    let ws = home.join("workspaces/w");
    std::fs::create_dir_all(ws.join("local")).unwrap();
    let base = Library::in_home(&home).with_workspace(&ws);
    for (n, q) in [("r-1", "Where is the zarquon ledger kept?"), ("r-2", "How do harbour tides turn?")] {
        let t = Topic::begin(&ws, &Begin { question: q, asked_by: Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: n }).unwrap();
        t.finish(n, "done", Some(&json!({"answer": "Notes.", "claims": []})), &[], None, 0).unwrap();
        t.amend(|r| r["private"] = json!(false)).unwrap();
    }
    let mut slugs = base.topics_from_research(&ws, 1);
    slugs.sort();
    assert_eq!(slugs.len(), 2);
    let claim = public_material(&base, &home).claims.remove(0);
    let first: Vec<String> = slugs.iter().map(|s| base.topic_side(s).unwrap()[topic_origin::SIDE_KEY].as_str().unwrap().to_string()).collect();
    let (tx, rx) = std::sync::mpsc::channel();
    // both publications hold their own topic's lock at once, then each reads the other topic's origin
    let go = std::sync::Arc::new(std::sync::Barrier::new(2));
    for (slug, title) in [(slugs[0].clone(), "Harbour tides"), (slugs[1].clone(), "Zarquon ledger")] {
        let (tx, go, home, ws, claim) = (tx.clone(), go.clone(), home.clone(), ws.clone(), claim.clone());
        std::thread::spawn(move || {
            let l = Library::in_home(&home).with_workspace(&ws);
            let gathered = Gathered { claims: vec![claim], ..Default::default() };
            let seed = crate::topic_seed::of_material(&gathered);
            let cfg = PagesConfig::default();
            STORE_LOCKED.with(|c| *c.borrow_mut() = Some(go));
            let w = during(Some(title), None, || {});
            let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
            let r = rt.block_on(l.topic_rebuild(TopicRequest { slug: &slug, now: 10, settings: &cfg, style: bib::Format::Plain, gathered, gaps: vec![], seed, held: &crate::topic_seed::NoHeldText, cancel: None }, &w, &pass(), &TokenLedger::new(1_000_000), &|| Ok(()))).map(|e| e.slug);
            let _ = tx.send((slug, r));
        });
    }
    drop(tx);
    let mut done = Vec::new();
    for _ in 0..2 {
        done.push(rx.recv_timeout(std::time::Duration::from_secs(60)).expect("both publications finish (no deadlock)"));
    }
    for (slug, r) in &done {
        assert!(r.is_ok(), "{slug}: {r:?}");
    }
    let deps_of = |slug: &str| topic_origin::read(&base, base.topic_side(slug).unwrap()[topic_origin::SIDE_KEY].as_str().unwrap()).unwrap().deps;
    for (i, j) in [(0, 1), (1, 0)] {
        let side = base.topic_side(&slugs[i]).unwrap();
        assert_eq!(side["title_source"].as_str(), Some("writer"), "{}: the writer's title was published", slugs[i]);
        assert!(deps_of(&slugs[i]).contains(&first[j]), "{} depends on the exact origin record of {} it was shown: {:?}", slugs[i], slugs[j], deps_of(&slugs[i]));
    }

    // two first-time creators past the absence check before either locks
    let c = fx(false);
    let mut ids = Vec::new();
    for (n, q) in [("r-a", "What do lantern keepers log?"), ("r-b", "What do lantern keepers note?")] {
        let t = Topic::begin(&c.ws, &Begin { question: q, asked_by: Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: n }).unwrap();
        t.amend(|r| r["private"] = json!(false)).unwrap();
        ids.push(t.id.clone());
    }
    let both = std::sync::Arc::new(std::sync::Barrier::new(2));
    let (ctx, crx) = std::sync::mpsc::channel();
    for id in ids.iter().cloned() {
        let (both, home, ws, ctx) = (both.clone(), c.home.clone(), c.ws.clone(), ctx.clone());
        std::thread::spawn(move || {
            CREATOR.with(|cr| *cr.borrow_mut() = Some(both));
            let l = Library::in_home(&home).with_workspace(&ws);
            let _ = ctx.send(l.topic_create_titled("Lantern keeper logs", TitleSource::Derived, "What do lantern keepers log?", Origin::Research(id), 5).map(|e| e.slug));
        });
    }
    let made: Vec<String> = (0..2).map(|_| crx.recv_timeout(std::time::Duration::from_secs(60)).expect("both creators finish").unwrap()).collect();
    assert_eq!(CREATORS_PAUSED.load(SeqCst), 2, "both creators passed the absence check before either took the lock");
    assert_eq!(made[0], made[1], "one topic");
    let side = c.lib(All).topic_side(&made[0]).unwrap();
    let followed: Vec<&str> = side["research_topics"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(ids.iter().all(|i| followed.contains(&i.as_str())), "both creators kept their research association: {followed:?}");

    // one topic lock at a time
    let _one = topic_origin::lock(&l, "one").unwrap();
    let again = topic_origin::lock(&l, "one");
    assert!(again.is_ok(), "the same topic again is allowed");
    assert!(topic_origin::lock(&l, "two").unwrap_err().contains("one topic lock at a time"));
}
