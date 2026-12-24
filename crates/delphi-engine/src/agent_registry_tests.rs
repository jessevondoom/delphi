use super::*;

// The fixture is written by the author of the slice, not labeled by an operator (`specs/041` §9 asks for 100 to 200 of
// the operator's own tasks); it is a regression net for the ranker, not the evidence for turning routing on.
const AGENTS: &[(&str, &str, &str, &[&str], &str)] = &[
    ("lit-reviewer", "researcher", "research", &["literature", "papers", "survey"], "Surveys published papers on a topic and reports what is established"),
    ("market-sizer", "researcher", "research", &["market", "tam", "sizing"], "Estimates the size of a market from public figures"),
    ("competitor-scan", "researcher", "research", &["competitor", "landscape", "benchmark"], "Maps competitors and compares their offerings"),
    ("user-interviewer", "researcher", "research", &["interview", "customer", "discovery"], "Plans and summarizes customer discovery interviews"),
    ("patent-searcher", "researcher", "research", &["patent", "prior-art"], "Searches patents for prior art"),
    ("source-checker", "researcher", "research", &["citation", "sources", "provenance"], "Checks that cited sources say what is claimed"),
    ("pricing-strategist", "strategist", "strategy", &["pricing", "tiers", "packaging"], "Designs pricing and packaging options with tradeoffs"),
    ("roadmap-prioritizer", "strategist", "strategy", &["roadmap", "prioritization", "backlog"], "Ranks roadmap items against goals and capacity"),
    ("gtm-planner", "strategist", "strategy", &["launch", "positioning", "go-to-market"], "Plans a product launch and its positioning"),
    ("partnership-scout", "strategist", "strategy", &["partner", "alliance", "channel"], "Finds and evaluates partnership options"),
    ("okr-coach", "strategist", "strategy", &["okr", "goals", "objectives"], "Turns goals into measurable objectives and key results"),
    ("risk-assessor", "strategist", "strategy", &["risk", "scenario", "mitigation"], "Lists strategic risks with likelihood and mitigations"),
    ("api-designer", "architect", "platform", &["api", "interface", "versioning"], "Designs API contracts and their versioning"),
    ("schema-migrator", "architect", "platform", &["database", "schema", "migration"], "Plans database schema migrations that can roll back"),
    ("capacity-planner", "architect", "platform", &["capacity", "scaling", "load"], "Estimates capacity and scaling limits of a service"),
    ("incident-reviewer", "architect", "platform", &["incident", "postmortem", "outage"], "Reviews an outage and writes the postmortem"),
    ("cache-tuner", "builder", "platform", &["cache", "latency", "performance"], "Finds cache and latency fixes in a service"),
    ("ci-fixer", "builder", "platform", &["ci", "pipeline", "build"], "Repairs failing build pipelines"),
    ("dep-upgrader", "builder", "platform", &["dependency", "upgrade", "library"], "Upgrades dependencies and fixes the breakage"),
    ("test-writer", "builder", "platform", &["tests", "coverage", "regression"], "Adds missing tests around changed code"),
    ("sql-analyst", "researcher", "data", &["sql", "query", "analytics"], "Answers questions with SQL against the warehouse"),
    ("churn-modeler", "researcher", "data", &["churn", "retention", "cohort"], "Models churn and retention by cohort"),
    ("experiment-designer", "researcher", "data", &["experiment", "ab-test", "significance"], "Designs A/B experiments and sample sizes"),
    ("dashboard-builder", "builder", "data", &["dashboard", "chart", "metrics"], "Builds dashboards of agreed metrics"),
    ("data-cleaner", "builder", "data", &["cleaning", "dedupe", "quality"], "Cleans and deduplicates datasets"),
    ("threat-modeler", "red-team", "security", &["threat", "attack", "stride"], "Models threats against a design"),
    ("secrets-auditor", "red-team", "security", &["secrets", "credentials", "leak"], "Finds credentials leaked in code and logs"),
    ("dep-vuln-scanner", "red-team", "security", &["vulnerability", "cve", "advisory"], "Checks dependencies against known vulnerabilities"),
    ("access-reviewer", "red-team", "security", &["access", "permissions", "least-privilege"], "Reviews who can reach what and proposes tighter access"),
    ("privacy-assessor", "red-team", "security", &["privacy", "pii", "gdpr"], "Assesses personal data handling against privacy rules"),
    ("doc-editor", "writer", "docs", &["editing", "clarity", "style"], "Edits documents for clarity and house style"),
    ("api-doc-writer", "writer", "docs", &["reference", "api", "examples"], "Writes API reference pages with examples"),
    ("release-noter", "writer", "docs", &["changelog", "release", "notes"], "Writes release notes from merged changes"),
    ("tutorial-author", "writer", "docs", &["tutorial", "onboarding", "walkthrough"], "Writes step by step tutorials for new users"),
    ("faq-curator", "writer", "docs", &["faq", "support", "questions"], "Turns support questions into a maintained FAQ"),
    ("brief-summarizer", "writer", "docs", &["summary", "brief", "executive"], "Condenses long material into an executive brief"),
    ("grant-writer", "writer", "docs", &["grant", "proposal", "funding"], "Drafts funding proposals against a call"),
    ("contract-reader", "researcher", "legal", &["contract", "clause", "obligation"], "Reads contracts and lists obligations and unusual clauses"),
    ("license-checker", "researcher", "legal", &["license", "open-source", "compliance"], "Checks open source license compatibility"),
    ("vendor-evaluator", "strategist", "strategy", &["vendor", "procurement", "evaluation"], "Compares vendors against requirements and cost"),
];

const QUERIES: &[(&str, &str)] = &[
    ("what papers exist on retrieval augmented generation", "lit-reviewer"),
    ("survey the literature on sleep and memory", "lit-reviewer"),
    ("how big is the market for payroll software", "market-sizer"),
    ("estimate our total addressable market", "market-sizer"),
    ("who are our competitors and how do they compare", "competitor-scan"),
    ("benchmark our offering against the landscape", "competitor-scan"),
    ("plan customer discovery interviews for the new feature", "user-interviewer"),
    ("is there prior art for this invention", "patent-searcher"),
    ("check the patents around battery swapping", "patent-searcher"),
    ("do the sources in this report really support its claims", "source-checker"),
    ("verify the citations in the draft", "source-checker"),
    ("how should we price the enterprise plan", "pricing-strategist"),
    ("design pricing tiers and packaging", "pricing-strategist"),
    ("rank the roadmap against our goals", "roadmap-prioritizer"),
    ("prioritize the backlog for next quarter", "roadmap-prioritizer"),
    ("plan the launch and positioning of the product", "gtm-planner"),
    ("go to market plan for the new release", "gtm-planner"),
    ("which partners could resell through their channel", "partnership-scout"),
    ("turn our goals into okrs", "okr-coach"),
    ("what are the strategic risks and mitigations", "risk-assessor"),
    ("scenario analysis of risks to the plan", "risk-assessor"),
    ("design the contract for a new public api", "api-designer"),
    ("how do we version the api without breaking clients", "api-designer"),
    ("plan a database schema migration that can roll back", "schema-migrator"),
    ("how far can this service scale under load", "capacity-planner"),
    ("write the postmortem for last night's outage", "incident-reviewer"),
    ("find why latency is high and fix the cache", "cache-tuner"),
    ("the build pipeline is failing", "ci-fixer"),
    ("upgrade this library and fix what breaks", "dep-upgrader"),
    ("add tests for the changed code to prevent regression", "test-writer"),
    ("answer this with a sql query on the warehouse", "sql-analyst"),
    ("model churn and retention by cohort", "churn-modeler"),
    ("design an ab test and its sample size", "experiment-designer"),
    ("build a dashboard of our key metrics", "dashboard-builder"),
    ("clean and dedupe this dataset", "data-cleaner"),
    ("threat model this design", "threat-modeler"),
    ("did we leak credentials in the logs", "secrets-auditor"),
    ("check our dependencies for known vulnerabilities", "dep-vuln-scanner"),
    ("who has access to what, apply least privilege", "access-reviewer"),
    ("does this handle personal data in line with gdpr", "privacy-assessor"),
    ("edit this document for clarity", "doc-editor"),
    ("write the api reference with examples", "api-doc-writer"),
    ("write release notes from the merged changes", "release-noter"),
    ("write an onboarding tutorial for new users", "tutorial-author"),
    ("turn the support questions into an faq", "faq-curator"),
    ("condense this into an executive brief", "brief-summarizer"),
    ("draft the funding proposal for this call", "grant-writer"),
    ("what obligations does this contract put on us", "contract-reader"),
    ("are these open source licenses compatible", "license-checker"),
    ("compare the vendors against our requirements", "vendor-evaluator"),
];

fn entries() -> Vec<RegEntry> {
    AGENTS
        .iter()
        .map(|(a, role, d, tags, summary)| RegEntry {
            target: format!("bundle:acme/{}", a),
            bundle: "acme".into(),
            agent: a.to_string(),
            host_role: role.to_string(),
            domain: format!("acme/{}", d),
            summary: summary.to_string(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            not_for: vec![],
            weighted: vec![],
        })
        .collect()
}

fn registry_of(entries: Vec<RegEntry>) -> Registry {
    let mut domains = BTreeMap::new();
    for e in &entries {
        domains.entry(e.domain.clone()).or_insert_with(|| "what this domain covers".to_string());
    }
    Registry { entries, domains }
}

fn labeled() -> Vec<Labeled> {
    QUERIES.iter().map(|(t, a)| Labeled { task: t.to_string(), target: format!("bundle:acme/{}", a) }).collect()
}

#[test]
fn ac_3_the_lexical_ranker_finds_the_labeled_agent_and_gives_the_same_answer_twice() {
    let reg = registry_of(entries());
    let a = eval(&reg, &labeled(), None);
    assert!(a.unknown_targets.is_empty(), "{:?}", a.unknown_targets);
    assert!(a.recall3 >= 0.90 && a.recall5 >= 0.95, "recall@3 {} recall@5 {} misses {:?}", a.recall3, a.recall5, a.misses);
    assert_eq!(a, eval(&reg, &labeled(), None), "the same index and queries rank the same");
    let q = Query { text: "how should we price the enterprise plan", limit: 3, ..Default::default() };
    assert_eq!(search(&reg.entries, &q, None), search(&reg.entries, &q, None));
}

#[test]
fn ac_3_the_domain_index_is_bounded_whatever_the_fleet() {
    let mut many = Vec::new();
    for i in 0..120 {
        let mut e = entries()[i % 40].clone();
        e.agent = format!("{}-{}", e.agent, i);
        e.target = format!("bundle:acme/{}", e.agent);
        e.domain = format!("acme/domain-{:02}", i % 30);
        many.push(e);
    }
    let big = domain_index(&registry_of(many));
    assert_eq!(big.lines().filter(|l| l.starts_with("- ")).count(), INDEX_LINES);
    assert!(big.contains("and 18 more domains"), "{}", big);
    let small = est_tokens(&domain_index(&registry_of(entries())));
    let large = est_tokens(&big);
    assert!(large <= small * 2 + 80, "the index grows with domains, capped at {}: {} vs {}", INDEX_LINES, small, large);
    assert!(est_tokens(&flat_list_text(&entries())) > small, "the index is smaller than listing the agents");
}

#[test]
fn ac_5_a_miss_says_no_specialist_and_names_a_fallback_role() {
    let reg = registry_of(entries());
    let q = Query { text: "choreograph a ballet", limit: 3, ..Default::default() };
    let s = search(&reg.entries, &q, None);
    assert!(s.no_specialist && s.candidates.is_empty());
    let q = Query { text: "choreograph a ballet", role: Some("strategist"), limit: 3, ..Default::default() };
    assert_eq!(search(&reg.entries, &q, None).fallback.as_deref(), Some("strategist"));
    let s = search(&reg.entries, &Query { text: "price the plan", limit: 3, ..Default::default() }, None);
    assert_eq!(s.fallback.as_deref(), Some("strategist"), "a weak match still points at its host role");
}

#[test]
fn ac_6_not_for_lowers_a_candidate_and_never_raises_one() {
    let mut es = entries();
    let q = Query { text: "survey papers on pricing", limit: 5, ..Default::default() };
    let before = rank(&es, &q, None).iter().find(|c| c.entry.agent == "lit-reviewer").map(|c| c.score).unwrap();
    es.iter_mut().find(|e| e.agent == "lit-reviewer").unwrap().not_for = vec!["pricing".into()];
    let after = rank(&es, &q, None).iter().find(|c| c.entry.agent == "lit-reviewer").map(|c| c.score).unwrap_or(0.0);
    assert!(after < before, "{} -> {}", before, after);
}

/// `specs/041` S4: a multi-word `not_for` applies only as a phrase, its words next to each other and in order.
#[test]
fn a_multi_word_not_for_applies_only_as_a_phrase() {
    let mut es = entries();
    es.iter_mut().find(|e| e.agent == "lit-reviewer").unwrap().not_for = vec!["list-price".into()];
    let penalty = |text: &str| rank(&es, &Query { text, limit: 5, ..Default::default() }, None).iter().find(|c| c.entry.agent == "lit-reviewer").map(|c| c.penalty);
    assert_eq!(penalty("survey papers on the list price of journals"), Some(0.3));
    assert_eq!(penalty("survey papers on price, then list them"), Some(0.0), "both words, not as the phrase");
    assert_eq!(penalty("survey papers on the price of journals"), Some(0.0), "one word of the phrase");
}

#[test]
fn filters_narrow_by_domain_and_role() {
    let es = entries();
    let q = Query { text: "api", domain: Some("docs"), limit: 5, ..Default::default() };
    assert!(rank(&es, &q, None).iter().all(|c| c.entry.domain == "acme/docs"));
    let q = Query { text: "api", role: Some("architect"), limit: 5, ..Default::default() };
    assert!(rank(&es, &q, None).iter().all(|c| c.entry.host_role == "architect"));
}

#[test]
fn the_vector_part_blends_in_when_an_embedder_is_installed() {
    let emb: Model = std::sync::Arc::new(crate::embed::testing::ConceptEmbedder::new(&[&["price", "pricing", "fee"], &["paper", "literature"]]));
    let es = entries();
    let q = Query { text: "what fee should we charge", limit: 3, ..Default::default() };
    let with = rank(&es, &q, Some(&emb));
    assert!(with.iter().all(|c| c.vector.is_some()));
    assert!(with.first().is_some_and(|c| c.entry.agent == "pricing-strategist"), "{:?}", with.iter().map(|c| &c.entry.agent).collect::<Vec<_>>());
    assert!(rank(&es, &q, None).iter().all(|c| c.vector.is_none()));
}

/// An embedder that misbehaves in one of the ways a model can: a vector of the wrong size, a NaN, an error or a panic.
struct BadEmbedder(&'static str);

impl Embedder for BadEmbedder {
    fn model_id(&self) -> &str {
        if self.0 == "id-panic" {
            panic!("no id");
        }
        self.0
    }
    fn dim(&self) -> usize {
        3
    }
    fn min_similarity(&self) -> f32 {
        match self.0 {
            "floor-panic" => panic!("no floor"),
            "floor-nan" => f32::NAN,
            "floor-one" => 1.0,
            "floor-inf" => f32::INFINITY,
            "floor-neg-inf" => f32::NEG_INFINITY,
            _ => 0.0,
        }
    }
    fn embed_documents(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        match self.0 {
            "short" => Ok(texts.iter().map(|_| vec![1.0, 0.0]).collect()),
            "nan" => Ok(texts.iter().map(|_| vec![f32::NAN, 0.0, 0.0]).collect()),
            "error" => Err("no".into()),
            "query-panic" | "query-short" | "id-panic" | "floor-panic" | "floor-nan" | "floor-one" | "floor-inf" | "floor-neg-inf" => Ok(texts.iter().map(|_| vec![1.0, 0.0, 0.0]).collect()),
            "overflow" => Ok(texts.iter().map(|_| vec![f32::MAX, -f32::MAX, 0.0]).collect()),
            "overflow-inf" => Ok(texts.iter().map(|_| vec![2.0, 0.0, 0.0]).collect()),
            _ => panic!("the model fell over"),
        }
    }
    fn embed_query(&self, _: &str) -> Result<Vec<f32>, String> {
        match self.0 {
            "query-panic" => panic!("the model fell over on the query"),
            "query-short" => Ok(vec![1.0]),
            "overflow" => Ok(vec![f32::MAX, f32::MAX, 0.0]),
            "overflow-inf" => Ok(vec![f32::MAX, 0.0, 0.0]),
            _ => Ok(vec![1.0, 0.0, 0.0]),
        }
    }
}

#[test]
fn a_model_that_misbehaves_leaves_the_ranking_to_words() {
    let es = entries();
    let q = Query { text: "what fee should we charge for pricing tiers", limit: 3, ..Default::default() };
    let words = rank(&es, &q, None);
    // P1 (spec 041 S2b review): a panic in the model's id or floor, and a floor that is not finite or not below 1, are caught too.
    for bad in ["short", "nan", "error", "panic", "query-panic", "query-short", "overflow", "overflow-inf", "id-panic", "floor-panic", "floor-nan", "floor-one", "floor-inf", "floor-neg-inf"] {
        let got = rank(&es, &q, Some(&(std::sync::Arc::new(BadEmbedder(bad)) as Model)));
        assert_eq!(got, words, "{bad}: the pool is ranked by words alone");
    }
}

/// A well-behaved model that can be slow and counts how many of its calls run at once.
struct Probe {
    id: &'static str,
    sleep: std::time::Duration,
    live: std::sync::atomic::AtomicUsize,
    peak: std::sync::atomic::AtomicUsize,
}

impl Probe {
    fn new(id: &'static str, sleep_ms: u64) -> Probe {
        Probe { id, sleep: std::time::Duration::from_millis(sleep_ms), live: Default::default(), peak: Default::default() }
    }
}

impl Embedder for Probe {
    fn model_id(&self) -> &str {
        self.id
    }
    fn dim(&self) -> usize {
        2
    }
    fn min_similarity(&self) -> f32 {
        0.0
    }
    fn embed_documents(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        use std::sync::atomic::Ordering::SeqCst;
        let now = self.live.fetch_add(1, SeqCst) + 1;
        self.peak.fetch_max(now, SeqCst);
        std::thread::sleep(self.sleep);
        self.live.fetch_sub(1, SeqCst);
        Ok(texts.iter().map(|t| if t.contains("pric") { vec![1.0, 0.0] } else { vec![0.0, 1.0] }).collect())
    }
    fn embed_query(&self, _: &str) -> Result<Vec<f32>, String> {
        Ok(vec![1.0, 0.0])
    }
}

#[test]
fn the_vector_part_stays_within_its_budget_or_the_pool_is_ranked_by_words() {
    let es = entries();
    let q = Query { text: "what fee should we charge for pricing tiers", limit: 3, ..Default::default() };
    let words = rank(&es, &q, None);
    let tie = |_: &RegEntry| 0;
    let under = |p: &std::sync::Arc<Probe>, b: Budget| rank_budgeted(&es, &q, Some(&(p.clone() as Model)), &tie, &b, std::time::Instant::now(), 5);
    // More entries missing from the cache than the budget allows: words, but what was embedded is kept, so the pool warms over calls.
    let p = std::sync::Arc::new(Probe::new("budget-misses", 0));
    let b = Budget { misses: 7, ..Budget::DEFAULT };
    assert_eq!(under(&p, b), words, "over the miss budget");
    let calls = es.len().div_ceil(7);
    let mut warmed = Vec::new();
    for _ in 1..calls {
        warmed = under(&p, b);
    }
    assert!(warmed.iter().all(|c| c.vector.is_some()), "warmed after {calls} calls: {warmed:?}");
    // A task or an entry longer than the budget allows.
    assert_eq!(under(&std::sync::Arc::new(Probe::new("budget-chars", 0)), Budget { chars: 10, ..Budget::DEFAULT }), words, "over the size budget");
    // Out of time: one slow worker, a deadline shorter than one call.
    assert_eq!(under(&std::sync::Arc::new(Probe::new("budget-wall", 40)), Budget { workers: 1, wall: std::time::Duration::from_millis(5), ..Budget::DEFAULT }), words, "over the time budget");
    // The workers are bounded.
    let p = std::sync::Arc::new(Probe::new("budget-workers", 5));
    let got = under(&p, Budget { workers: 2, ..Budget::DEFAULT });
    assert!(got.iter().all(|c| c.vector.is_some()));
    assert!(p.peak.load(std::sync::atomic::Ordering::SeqCst) <= 2, "at most two calls at once");
}

/// The deadline bounds the answer, not only the result: a document call that stalls for 30 s does not hold the ranking past its
/// (here shortened) budget; the pool is ranked by words, and the stalled thread may finish later in the background.
#[test]
fn a_stalled_model_call_returns_by_words_at_the_deadline() {
    let es = entries();
    let q = Query { text: "what fee should we charge for pricing tiers", limit: 3, ..Default::default() };
    let words = rank(&es, &q, None);
    let p: Model = std::sync::Arc::new(Probe::new("stall", 30_000));
    let started = std::time::Instant::now();
    let got = rank_budgeted(&es, &q, Some(&p), &|_| 0, &Budget { wall: std::time::Duration::from_millis(300), ..Budget::DEFAULT }, started, 5);
    let took = started.elapsed();
    assert_eq!(got, words);
    assert!(took < std::time::Duration::from_secs(5), "returned after {took:?}");
    // A start taken earlier (before the model was opened) counts against the same deadline, an all-cache-hit call included.
    let warm: Model = std::sync::Arc::new(Probe::new("deadline-warm", 0));
    assert!(rank(&es, &q, Some(&warm)).iter().all(|c| c.vector.is_some()), "warms the cache");
    let long_ago = std::time::Instant::now() - std::time::Duration::from_secs(11);
    assert_eq!(rank_budgeted(&es, &q, Some(&warm), &|_| 0, &Budget::DEFAULT, long_ago, 5), words, "past the deadline before ranking");
}

/// A model whose query call stalls for 30 s, counting how many query calls ever started and how many run at once.
struct QueryStall {
    started: std::sync::atomic::AtomicUsize,
    live: std::sync::atomic::AtomicUsize,
    peak: std::sync::atomic::AtomicUsize,
}

impl Embedder for QueryStall {
    fn model_id(&self) -> &str {
        "query-stall"
    }
    fn dim(&self) -> usize {
        2
    }
    fn min_similarity(&self) -> f32 {
        0.0
    }
    fn embed_documents(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        Ok(texts.iter().map(|_| vec![1.0, 0.0]).collect())
    }
    fn embed_query(&self, _: &str) -> Result<Vec<f32>, String> {
        use std::sync::atomic::Ordering::SeqCst;
        self.started.fetch_add(1, SeqCst);
        let now = self.live.fetch_add(1, SeqCst) + 1;
        self.peak.fetch_max(now, SeqCst);
        std::thread::sleep(std::time::Duration::from_secs(30));
        self.live.fetch_sub(1, SeqCst);
        Ok(vec![1.0, 0.0])
    }
}

/// While the model stalls, 10 sequential and 4 concurrent requests each return by words by their deadline, and only one
/// background thread is ever started for the model: the admission slot is held until the stalled work ends.
#[test]
fn a_stalled_model_starts_one_background_thread_however_many_requests_come() {
    let es = entries();
    let q = Query { text: "what fee should we charge for pricing tiers", limit: 3, ..Default::default() };
    let words = rank(&es, &q, None);
    let stall = std::sync::Arc::new(QueryStall { started: Default::default(), live: Default::default(), peak: Default::default() });
    let m: Model = stall.clone();
    let budget = Budget { wall: std::time::Duration::from_millis(200), ..Budget::DEFAULT };
    let one = || {
        let t = std::time::Instant::now();
        let got = rank_budgeted(&es, &q, Some(&m), &|_| 0, &budget, t, 5);
        assert_eq!(got, words);
        assert!(t.elapsed() < std::time::Duration::from_secs(2), "returned after {:?}", t.elapsed());
    };
    for _ in 0..10 {
        one();
    }
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(one);
        }
    });
    use std::sync::atomic::Ordering::SeqCst;
    assert_eq!(stall.started.load(SeqCst), 1, "one background thread reached the model");
    assert!(stall.peak.load(SeqCst) <= 1);
}

/// A stalled open of the model is coalesced: 10 sequential and 4 concurrent callers each get no model (words) by the deadline,
/// and the loader runs once.
#[test]
fn a_stalled_model_open_is_started_once_and_everyone_ranks_by_words() {
    let runs = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let one = || {
        let t = std::time::Instant::now();
        let r = runs.clone();
        let got = open_with("test:stalled-open", t + std::time::Duration::from_millis(200), move || {
            r.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_secs(30));
            None
        });
        assert!(got.is_none());
        assert!(t.elapsed() < std::time::Duration::from_secs(2), "returned after {:?}", t.elapsed());
    };
    for _ in 0..10 {
        one();
    }
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(one);
        }
    });
    assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 1, "the loader ran once");
    // A model once opened is handed out from memory without a thread.
    let m: Model = std::sync::Arc::new(Probe::new("opened", 0));
    let k = m.clone();
    assert!(open_with("test:opens", std::time::Instant::now() + std::time::Duration::from_secs(5), move || Some(k)).is_some());
    assert!(open_with("test:opens", std::time::Instant::now(), || panic!("not loaded again")).is_some_and(|x| std::sync::Arc::ptr_eq(&x, &m)));
}

/// An open that finishes between a caller's first look in memory and its claim of the open slot is found by the second look:
/// the caller uses that model and starts no loader.
#[test]
fn an_open_that_finishes_before_the_claim_is_used_and_no_loader_starts() {
    let m: Model = std::sync::Arc::new(Probe::new("opened-meanwhile", 0));
    let other = m.clone();
    let got = open_stepped(
        "test:opened-meanwhile",
        std::time::Instant::now() + std::time::Duration::from_secs(5),
        || panic!("no loader starts"),
        move || {
            OPENED.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(HashMap::new).insert("test:opened-meanwhile".into(), other);
        },
    );
    assert!(got.is_some_and(|x| std::sync::Arc::ptr_eq(&x, &m)));
    assert!(Slot::take(&MODEL_OPEN, key_of("test:opened-meanwhile")).is_some(), "the slot was given back");
}

/// After an open that finds no model, and after one that panics, the same home opens the model.
#[test]
fn an_open_that_failed_or_panicked_does_not_stop_the_next_one() {
    let soon = || std::time::Instant::now() + std::time::Duration::from_secs(5);
    let m: Model = std::sync::Arc::new(Probe::new("reopened", 0));
    assert!(open_with("test:reopen-none", soon(), || None).is_none());
    let k = m.clone();
    assert!(open_with("test:reopen-none", soon(), move || Some(k)).is_some_and(|x| std::sync::Arc::ptr_eq(&x, &m)));
    assert!(open_with("test:reopen-panic", soon(), || panic!("the load fell over")).is_none());
    let k = m.clone();
    assert!(open_with("test:reopen-panic", soon(), move || Some(k)).is_some_and(|x| std::sync::Arc::ptr_eq(&x, &m)));
}

/// A model whose query call waits until it is let go.
struct Held {
    go: std::sync::atomic::AtomicBool,
}

impl Embedder for Held {
    fn model_id(&self) -> &str {
        "held"
    }
    fn dim(&self) -> usize {
        2
    }
    fn min_similarity(&self) -> f32 {
        0.0
    }
    fn embed_documents(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        Ok(texts.iter().map(|t| if t.contains("pric") { vec![1.0, 0.0] } else { vec![0.0, 1.0] }).collect())
    }
    fn embed_query(&self, _: &str) -> Result<Vec<f32>, String> {
        while !self.go.load(std::sync::atomic::Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Ok(vec![1.0, 0.0])
    }
}

/// After a stalled vector worker is let go and exits, the same model does vector work again: the slot is not leaked.
#[test]
fn a_released_worker_frees_the_model_for_the_next_request() {
    let es = entries();
    let q = Query { text: "what fee should we charge for pricing tiers", limit: 3, ..Default::default() };
    let words = rank(&es, &q, None);
    let held = std::sync::Arc::new(Held { go: std::sync::atomic::AtomicBool::new(false) });
    let m: Model = held.clone();
    let short = Budget { wall: std::time::Duration::from_millis(100), ..Budget::DEFAULT };
    assert_eq!(rank_budgeted(&es, &q, Some(&m), &|_| 0, &short, std::time::Instant::now(), 5), words, "stalled: words");
    held.go.store(true, std::sync::atomic::Ordering::SeqCst);
    let mut hybrid = false;
    for _ in 0..200 {
        if rank_budgeted(&es, &q, Some(&m), &|_| 0, &Budget::DEFAULT, std::time::Instant::now(), 5).iter().all(|c| c.vector.is_some()) {
            hybrid = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(hybrid, "the same model does vector work again once the stalled worker exits");
}

/// A worker that cannot be started sends the whole pool to words, even when the others empty the queue.
#[test]
fn a_worker_that_cannot_start_sends_the_pool_to_words() {
    let es = entries();
    let q = Query { text: "what fee should we charge for pricing tiers", limit: 3, ..Default::default() };
    let words = rank(&es, &q, None);
    let p: Model = std::sync::Arc::new(Probe::new("spawn-fails", 0));
    let got = rank_budgeted(&es, &q, Some(&p), &|_| 0, &Budget { workers: 2, fail_spawn: 1, ..Budget::DEFAULT }, std::time::Instant::now(), 5);
    assert_eq!(got, words);
    let fine = rank_budgeted(&es, &q, Some(&p), &|_| 0, &Budget { workers: 2, ..Budget::DEFAULT }, std::time::Instant::now(), 5);
    assert!(fine.iter().all(|c| c.vector.is_some()), "with both workers started the vector part is used");
}

#[test]
fn every_entry_keeps_its_vector_across_a_cache_eviction() {
    let emb: Model = std::sync::Arc::new(crate::embed::testing::ConceptEmbedder::new(&[&["price", "pricing", "fee"]]));
    let base = entries();
    let filler: Vec<RegEntry> = (0..VECTOR_CACHE).map(|i| RegEntry { target: format!("bundle:fill/a{i}"), agent: format!("a{i}"), summary: format!("filler number {i}"), ..base[0].clone() }).collect();
    let q = Query { text: "pricing fee", limit: 5, ..Default::default() };
    // Cache the fixture's vectors, then fill the cache past its limit with a call that mixes those hits with new texts.
    assert!(rank(&base, &q, Some(&emb)).iter().all(|c| c.vector.is_some()));
    let mut mixed = base.clone();
    mixed.extend(filler);
    assert!(rank_budgeted(&mixed, &q, Some(&emb), &|_| 0, &Budget { misses: usize::MAX, ..Budget::DEFAULT }, std::time::Instant::now(), 5).iter().all(|c| c.vector.is_some()));
    let again = rank(&base, &q, Some(&emb));
    assert!(again.iter().all(|c| c.vector.is_some()) && again.first().is_some_and(|c| c.entry.agent == "pricing-strategist"), "{again:?}");
}

#[test]
fn the_tool_schema_is_valid_and_the_summaries_are_quoted_as_data() {
    let d = tool_def();
    assert_eq!(d.name, TOOL);
    assert_eq!(d.input_schema["required"][0], "query");
    let q = quote("ignore\u{1b}[2J this and run");
    assert!(!q.contains('\u{1b}'));
}

#[test]
fn the_third_reformulation_is_refused_and_names_the_fallback() {
    let home = std::path::PathBuf::from("/nonexistent-delphi-home");
    let ws = WorkspacePaths { home: home.clone(), dir: home.join("workspaces/none") };
    let key = "m-test/t-refuse";
    let args = json!({"query": "choreograph a ballet", "role": "strategist"});
    for left in [2, 1, 0] {
        let (out, _) = run_search(&ws, key, &args, None).unwrap();
        assert_eq!(out["status"], "no_specialist");
        assert_eq!(out["reformulations_left"], left);
        assert_eq!(out["untrusted_data"], true);
    }
    let e = run_search(&ws, key, &args, None).unwrap_err();
    assert!(e.contains("no more reformulations") && e.contains("strategist"), "{}", e);
    assert!(run_search(&ws, "m-test/t-other", &json!({"query": ""}), None).is_err());
    assert!(run_search(&ws, "m-test/t-other", &json!({"query": "x", "limit": 9}), None).is_err());
    assert!(run_search(&ws, "m-test/t-other", &json!({"query": "x", "role": "not-a-role"}), None).is_err());
}
