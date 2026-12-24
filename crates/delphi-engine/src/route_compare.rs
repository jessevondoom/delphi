//! The matched comparison of `specs/041` §14 item 6: on one operator-labelled set, with one model, what the orchestrator is shown
//! under (a) today's routing, (b) role cards with examples off and (c) role cards with examples on, and the same-candidate run
//! (today's candidates, in today's order, with today's summaries, scores, prefix and tool, with and without cards).
//!
//! The harness builds each arm's view with the same functions `search_agent_registry` answers with, asks a [`Picker`] which
//! target it would dispatch, and reports hits, **misses** (the labelled agent was not shown) and **wrong picks** (shown, not
//! chosen) apart, with the model's name. It spends no tokens of its own: a model-backed picker runs only in the opt-in test
//! `route_compare_tests::matched_comparison_on_a_labelled_set` (ignored; see there), on a set the operator labelled before any
//! arm runs. Examples are frozen for the run, and a task that is an example or a near duplicate of one is refused.
//!
//! [`retrieval`] runs the model-free half of the arms (who is shown, in what order, at what size) on any set, so the spent sets
//! (the S4 tune split, the S4 holdout, the scale bundle's delegated labels) give early numbers. [`kind_of`] recognises those sets
//! by their tasks; any other set read loosely is of unknown provenance. [`decide`] derives eligibility from the evidence bound
//! into the [`Report`] (red-team reads t_0214, t_0218): only a run of a [`DecisionSet`], whose frozen manifest (`labeller:
//! operator`, a date, the hash of its exact tasks and labels) was read and checked before any arm ran, with the
//! [`ProviderPicker`], yields a suggestion. A loose set, a spent set or a generic picker (diagnostic only) yields none. The
//! manifest and the provider are operator-attested, and the suggestion informs the operator's call: whether cards or example
//! scoring go on is decided by the operator after reading the report, never by the harness.

use crate::agent_registry::{self as ar, Query, RegEntry};
use crate::embed::Embedder;
use crate::role_cards::Card;
use crate::route_any::RoleRow;
use crate::route_examples::Examples;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// A task whose words are this alike an example's ([`crate::route_examples::lexical_similarity`]) is a near duplicate.
pub const NEAR_DUPLICATE: f32 = 0.8;
/// Today's `limit` default range top: arm (a) and the same-candidate run show at most this many.
pub const TODAY_LIMIT: usize = 5;

/// One labelled task: the agent the operator says is right, and any that are also acceptable.
#[derive(Debug, Clone, PartialEq)]
pub struct Labeled {
    pub task: String,
    pub target: String,
    pub also_ok: Vec<String>,
}

/// A labelled set: a JSON list, or an object whose `tasks` is one. Each row has a `task` and its agent under `target`, `label` or
/// `suggested` (`role:<id>`, `bundle:<bundle>/<agent>`, or a bare role id read as `role:<id>`), and any `also_ok`. A row with a
/// `split` is kept only when `split` is `None` or names it.
pub fn parse_set_split(text: &str, split: Option<&str>) -> Result<Vec<Labeled>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let rows = match &v {
        Value::Array(a) => a.clone(),
        Value::Object(o) => o.get("tasks").and_then(|t| t.as_array()).cloned().ok_or("an object needs a `tasks` list")?,
        _ => return Err("not a list of tasks".into()),
    };
    let norm = |t: &str| if t.contains(':') { t.to_string() } else { format!("role:{t}") };
    rows.iter()
        .enumerate()
        .filter(|(_, r)| split.is_none_or(|s| r["split"].as_str().is_none_or(|x| x == s)))
        .map(|(i, r)| {
            let task = r["task"].as_str().filter(|t| !t.trim().is_empty()).ok_or(format!("row {i}: no `task`"))?;
            let target = ["target", "label", "suggested"].iter().find_map(|k| r[*k].as_str()).filter(|t| !t.trim().is_empty()).ok_or(format!("row {i}: no `target`"))?;
            let also_ok = r["also_ok"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(norm).collect()).unwrap_or_default();
            Ok(Labeled { task: task.to_string(), target: norm(target), also_ok })
        })
        .collect()
}

/// [`parse_set_split`] keeping every row.
pub fn parse_set(text: &str) -> Result<Vec<Labeled>, String> {
    parse_set_split(text, None)
}

/// What a labelled set may be used for (`specs/041` §14 item 6). Only a fresh set, labelled by the operator before any arm ran,
/// decides whether cards or example scoring default on; the others give early numbers and decide nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetKind {
    /// Read loosely and matching no spent set: nothing says who labelled it or when. It decides nothing; a decision needs a
    /// [`DecisionSet`] and its manifest.
    ProvenanceUnknown,
    /// The S4 tune split: the ranking was tuned on it.
    TunedOn,
    /// The S4 holdout: the operator's labels, already seen in S4's measures.
    SeenSupporting,
    /// The scale bundle's tasks: labels the operator delegated, not the operator's own.
    DelegatedLabels,
}

impl SetKind {
    pub fn label(self) -> &'static str {
        match self {
            SetKind::ProvenanceUnknown => "provenance unknown",
            SetKind::TunedOn => "tuned on",
            SetKind::SeenSupporting => "seen, supporting only",
            SetKind::DelegatedLabels => "delegated labels",
        }
    }
}

/// The tasks of the sets that are spent for the decision, compiled in so a copy under another name is still recognised.
const SPENT: &[(SetKind, &str)] = &[
    (SetKind::TunedOn, include_str!("../tests/fixtures/route/real_tune.json")),
    (SetKind::SeenSupporting, include_str!("../tests/fixtures/route/real_holdout.json")),
    (SetKind::DelegatedLabels, include_str!("../../../dev/bundles/scale-research-org/evals/routing-tasks.json")),
];

fn norm_task(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// What a loosely read `set` may be used for: one of the spent kinds when any of its tasks is a task of a spent set (the first
/// kind found, by the order of [`SPENT`]), or when its file is one of them by name; otherwise of unknown provenance. A spent
/// fixture that does not parse is an error, never an empty set.
pub fn kind_of(path: Option<&std::path::Path>, set: &[Labeled]) -> Result<SetKind, String> {
    let name = path.and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("");
    match name {
        "real_tune.json" | "route-labels-operator.json" => return Ok(SetKind::TunedOn),
        "real_holdout.json" => return Ok(SetKind::SeenSupporting),
        "routing-tasks.json" => return Ok(SetKind::DelegatedLabels),
        _ => {}
    }
    for (kind, text) in SPENT {
        let spent: BTreeSet<String> = parse_set(text).map_err(|e| format!("a spent set compiled into the harness does not parse ({e})"))?.iter().map(|l| norm_task(&l.task)).collect();
        if spent.is_empty() {
            return Err("a spent set compiled into the harness is empty".into());
        }
        if set.iter().any(|l| spent.contains(&norm_task(&l.task))) {
            return Ok(*kind);
        }
    }
    Ok(SetKind::ProvenanceUnknown)
}

/// Who labels a decision set.
pub const LABELLER: &str = "operator";

/// A decision set's frozen manifest, written before any arm runs: who labelled it, when, and the hash of its exact tasks and
/// labels ([`set_hash`]). **Operator-attested:** the harness checks its form, the hash and the date order, but cannot prove who
/// wrote it or when; the operator vouches for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub labeller: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub sha256: String,
}

/// A set read by the strict schema with its manifest checked: the only input [`compare`] turns into a report [`decide`] may use.
/// Built only by [`parse_decision_set`].
#[derive(Debug, Clone, PartialEq)]
pub struct DecisionSet {
    tasks: Vec<Labeled>,
    manifest: Manifest,
}

impl DecisionSet {
    pub fn tasks(&self) -> &[Labeled] {
        &self.tasks
    }
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
}

/// The SHA-256, in hex, of the exact tasks and labels: each row as `[task, operator_label, [also_ok...]]`, in order, as JSON.
pub fn set_hash(tasks: &[Labeled]) -> String {
    use sha2::{Digest, Sha256};
    let rows: Vec<Value> = tasks.iter().map(|l| json!([l.task, l.target, l.also_ok])).collect();
    Sha256::digest(Value::Array(rows).to_string().as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// The manifest to freeze `tasks` on `date`, as the operator writes it before any arm runs.
pub fn manifest_for(tasks: &[Labeled], date: &str) -> Value {
    json!({"labeller": LABELLER, "date": date, "sha256": set_hash(tasks)})
}

/// A real calendar date, `YYYY-MM-DD` (leap years counted).
fn is_date(d: &str) -> bool {
    let b = d.as_bytes();
    if !(b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())) {
        return false;
    }
    let (y, m, day) = (d[0..4].parse::<u32>().unwrap_or(0), d[5..7].parse::<u32>().unwrap_or(0), d[8..10].parse::<u32>().unwrap_or(0));
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    y >= 1 && (1..=days).contains(&day)
}

/// Refuse JSON with a repeated key in any object, before it is read as a value (which would keep the last silently).
fn no_duplicate_keys(text: &str) -> Result<(), String> {
    use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
    struct Checked;
    struct V;
    impl<'de> Visitor<'de> for V {
        type Value = Checked;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("JSON")
        }
        fn visit_bool<E>(self, _: bool) -> Result<Checked, E> {
            Ok(Checked)
        }
        fn visit_i64<E>(self, _: i64) -> Result<Checked, E> {
            Ok(Checked)
        }
        fn visit_u64<E>(self, _: u64) -> Result<Checked, E> {
            Ok(Checked)
        }
        fn visit_f64<E>(self, _: f64) -> Result<Checked, E> {
            Ok(Checked)
        }
        fn visit_str<E>(self, _: &str) -> Result<Checked, E> {
            Ok(Checked)
        }
        fn visit_unit<E>(self) -> Result<Checked, E> {
            Ok(Checked)
        }
        fn visit_none<E>(self) -> Result<Checked, E> {
            Ok(Checked)
        }
        fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Checked, D::Error> {
            Checked::deserialize(d)
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Checked, A::Error> {
            while a.next_element::<Checked>()?.is_some() {}
            Ok(Checked)
        }
        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Checked, A::Error> {
            let mut seen = BTreeSet::new();
            while let Some(k) = a.next_key::<String>()? {
                if !seen.insert(k) {
                    return Err(serde::de::Error::custom("a key repeats in one object"));
                }
                a.next_value::<Checked>()?;
            }
            Ok(Checked)
        }
    }
    impl<'de> Deserialize<'de> for Checked {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Checked, D::Error> {
            d.deserialize_any(V)
        }
    }
    let mut de = serde_json::Deserializer::from_str(text);
    Checked::deserialize(&mut de).and_then(|_| de.end()).map(|_| ()).map_err(|e| format!("{e}"))
}

/// Today's date (UTC), `YYYY-MM-DD`.
fn today() -> String {
    let days = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 86_400) as i64;
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Read a decision set by the strict schema and check its manifest (red-team read t_0214). The set is a JSON list (or an object
/// whose only key is `tasks`) of rows with exactly `task`, `operator_label` and an optional `also_ok`; `suggested`, `target`,
/// `label` or any other field is refused, as is a repeated task. Every label and `also_ok` entry must be one of `known` (the
/// registry's targets and `role:<id>` for each canonical role). The manifest is an object of exactly `labeller` (`operator`),
/// `date` (a real calendar date) and `sha256`, and the hash must be the set's. A key repeated in any object of either file is
/// refused before anything is read. A set holding a task of a spent set is refused.
pub fn parse_decision_set(set_text: &str, manifest_text: &str, known: &[String]) -> Result<DecisionSet, String> {
    no_duplicate_keys(set_text).map_err(|e| format!("the decision set is refused: {e}"))?;
    no_duplicate_keys(manifest_text).map_err(|e| format!("the manifest is refused: {e}"))?;
    let v: Value = serde_json::from_str(set_text).map_err(|e| format!("the decision set is not JSON: {e}"))?;
    let rows = match &v {
        Value::Array(a) => a.clone(),
        Value::Object(o) if o.len() == 1 => o.get("tasks").and_then(|t| t.as_array()).cloned().ok_or("a decision set object has only a `tasks` list")?,
        _ => return Err("a decision set is a list of rows, or an object whose only key is `tasks`".into()),
    };
    let known: BTreeSet<&str> = known.iter().map(String::as_str).collect();
    let mut seen = BTreeSet::new();
    let mut tasks = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let o = r.as_object().ok_or(format!("row {i}: not an object"))?;
        for k in o.keys() {
            match k.as_str() {
                "task" | "operator_label" | "also_ok" => {}
                "suggested" => return Err(format!("row {i}: `suggested` is not a label; a decision set holds the operator's `operator_label` only")),
                "target" | "label" => return Err(format!("row {i}: `{k}` conflicts with `operator_label`; a decision set uses `operator_label` only")),
                _ => return Err(format!("row {i}: unknown field `{k}`")),
            }
        }
        let task = o.get("task").and_then(|t| t.as_str()).filter(|t| !t.trim().is_empty()).ok_or(format!("row {i}: no `task`"))?;
        if !seen.insert(norm_task(task)) {
            return Err(format!("row {i}: the task repeats an earlier row"));
        }
        let label = o.get("operator_label").and_then(|t| t.as_str()).ok_or(format!("row {i}: no `operator_label`"))?;
        if !known.contains(label) {
            return Err(format!("row {i}: `operator_label` is not a known target (`role:<id>` or `bundle:<bundle>/<agent>`)"));
        }
        let also_ok = match o.get("also_ok") {
            None => Vec::new(),
            Some(Value::Array(a)) => {
                let mut out: Vec<String> = Vec::new();
                for x in a {
                    let t = x.as_str().ok_or(format!("row {i}: `also_ok` holds a non-string"))?;
                    if !known.contains(t) || t == label || out.iter().any(|o| o == t) {
                        return Err(format!("row {i}: `also_ok` holds an unknown, repeated or labelled target"));
                    }
                    out.push(t.to_string());
                }
                out
            }
            Some(_) => return Err(format!("row {i}: `also_ok` is a list")),
        };
        tasks.push(Labeled { task: task.to_string(), target: label.to_string(), also_ok });
    }
    if tasks.is_empty() {
        return Err("the decision set has no rows".into());
    }
    let m: Value = serde_json::from_str(manifest_text).map_err(|_| "the decision set has no readable manifest; write one (labeller, date, sha256) before any arm runs".to_string())?;
    let mo = m.as_object().filter(|o| o.len() == 3).ok_or("the manifest is an object of exactly `labeller`, `date` and `sha256`")?;
    let field = |k: &str| mo.get(k).and_then(|x| x.as_str()).map(String::from).ok_or(format!("the manifest has no `{k}`"));
    let manifest = Manifest { labeller: field("labeller")?, date: field("date")?, sha256: field("sha256")? };
    if manifest.labeller != LABELLER {
        return Err(format!("the manifest's labeller is not `{LABELLER}`"));
    }
    if !is_date(&manifest.date) {
        return Err("the manifest's date is not YYYY-MM-DD".into());
    }
    if manifest.sha256 != set_hash(&tasks) {
        return Err("the manifest's hash is not the set's: the tasks or labels changed after it was written".into());
    }
    let kind = kind_of(None, &tasks)?;
    if kind != SetKind::ProvenanceUnknown {
        return Err(format!("the decision set holds a task of a spent set (\"{}\")", kind.label()));
    }
    Ok(DecisionSet { tasks, manifest })
}

/// The defaults the comparison implies (§14 item 6).
///
/// It informs the operator's call; it enforces nothing. Whether cards or example scoring go on stays the operator's decision,
/// made after reading the report.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    cards_default_on: bool,
    examples_default_on: bool,
}

impl Decision {
    pub fn cards_default_on(&self) -> bool {
        self.cards_default_on
    }
    pub fn examples_default_on(&self) -> bool {
        self.examples_default_on
    }
}

/// The decision of §14 item 6: cards default on only if (b) beats (a); example scoring only if (c) beats both (b) and (a).
/// Eligibility comes from the evidence bound into the report, never from the caller: **refused** for a loose set (spent or of
/// unknown provenance), for a run whose tasks do not hash to the manifest, for a manifest dated after the run, and for a run
/// whose picker was not model-backed.
pub fn decide(r: &Report) -> Result<Decision, String> {
    match &r.set {
        SetEvidence::Loose { kind } => {
            return Err(format!("this set is \"{}\": it gives early numbers only and decides nothing; only a decision set with an operator manifest written before any arm ran decides (specs/041 §14 item 6)", kind.label()));
        }
        SetEvidence::Frozen { manifest, run_date, tasks_sha256 } => {
            if manifest.labeller != LABELLER || &manifest.sha256 != tasks_sha256 {
                return Err("the run's tasks do not match the operator's manifest; it decides nothing".into());
            }
            if manifest.date.as_str() > run_date.as_str() {
                return Err("the manifest is dated after the run; it decides nothing".into());
            }
        }
    }
    if !r.run.model_backed || r.run.model.trim().is_empty() {
        return Err("the run's picker was not a model; it decides nothing".into());
    }
    let rate = |a: Arm| r.arms.get(&a).map(|x| x.hit_rate()).ok_or(format!("the report has no arm {}", a.name()));
    let (a, b, c) = (rate(Arm::Today)?, rate(Arm::Cards)?, rate(Arm::CardsExamples)?);
    Ok(Decision { cards_default_on: b > a, examples_default_on: c > b && c > a })
}

/// The retrieval half of one arm on one set, with no model: whether the labelled agent (or an acceptable one) is among the tool
/// results, and where.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Retrieval {
    pub n: usize,
    /// In the tool results at all.
    pub shown: usize,
    pub at1: usize,
    pub at3: usize,
    pub at5: usize,
    /// Results per task, summed (candidates plus canonical cards).
    pub results: usize,
    /// Bytes of the tool results, summed.
    pub bytes: usize,
}

impl Retrieval {
    pub fn to_json(&self) -> Value {
        let f = |k: usize| if self.n == 0 { 0.0 } else { (k as f64 / self.n as f64 * 1000.0).round() / 1000.0 };
        json!({"n": self.n, "shown": f(self.shown), "at1": f(self.at1), "at3": f(self.at3), "at5": f(self.at5), "misses": self.n - self.shown, "mean_results": f(self.results), "mean_result_bytes": self.bytes.checked_div(self.n).unwrap_or(0)})
    }
}

/// Every arm's retrieval on `set`, without a model: who is shown, in what order, at what size.
pub fn retrieval(f: &Fixture, set: &[Labeled]) -> BTreeMap<Arm, Retrieval> {
    let mut out: BTreeMap<Arm, Retrieval> = BTreeMap::new();
    for l in set {
        let ok = |t: &str| t == l.target || l.also_ok.iter().any(|a| a == t);
        for arm in Arm::ALL {
            let v = view(f, arm, &l.task);
            let r = out.entry(arm).or_default();
            r.n += 1;
            r.results += v.results.len();
            r.bytes += v.tool_bytes;
            if let Some(p) = v.results.iter().position(|t| ok(t)) {
                r.shown += 1;
                r.at1 += usize::from(p < 1);
                r.at3 += usize::from(p < 3);
                r.at5 += usize::from(p < 5);
            }
        }
    }
    out
}

/// The registry entries and cards of a bundle directory as written (not an added bundle: nothing is verified), for measuring the
/// scale bundle. Its `bundle.toml` gives each agent's host role, domain, summary, tags and `not_for`; its `agents/<name>.md` the card.
pub fn entries_from_dir(dir: &std::path::Path) -> Result<(Vec<RegEntry>, BTreeMap<String, Card>), String> {
    let manifest = std::fs::read_to_string(dir.join("bundle.toml")).map_err(|e| format!("bundle.toml: {e}"))?;
    let t: toml::Table = manifest.parse().map_err(|e| format!("bundle.toml: {e}"))?;
    let bundle = t.get("bundle").and_then(|b| b.get("name")).and_then(|n| n.as_str()).ok_or("bundle.toml has no [bundle] name")?.to_string();
    let mut names: Vec<String> = std::fs::read_dir(dir.join("agents")).map_err(|e| format!("agents: {e}"))?.flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(".md").map(String::from)).collect();
    names.sort();
    let (mut entries, mut cards) = (Vec::new(), BTreeMap::new());
    for n in names {
        let doc = std::fs::read_to_string(dir.join(format!("agents/{n}.md"))).ok();
        let meta = delphi_bundle::registry::meta_from_toml(&manifest, &n);
        let role = t.get("agents").and_then(|a| a.get(&n)).and_then(|a| a.get("role")).and_then(|r| r.as_str()).map(String::from);
        let fm = doc.as_deref().and_then(delphi_bundle::load::frontmatter).unwrap_or_default();
        let Some(host_role) = role.or_else(|| fm.get("delphi-role").cloned()) else { continue };
        let summary = meta.summary.clone().or_else(|| fm.get("description").map(|d| delphi_bundle::registry::first_line(d).to_string())).unwrap_or_default();
        let e = RegEntry { target: format!("bundle:{bundle}/{n}"), bundle: bundle.clone(), agent: n.clone(), host_role, domain: format!("{bundle}/{}", meta.domain), summary, tags: meta.tags.clone(), not_for: meta.not_for.clone(), weighted: Vec::new() };
        cards.insert(e.target.clone(), crate::role_cards::of_bundle_agent(doc.as_deref(), &e));
        entries.push(e);
    }
    Ok((entries, cards))
}

/// What the arms share: the registry, the cards, the canonical roles, the frozen examples, the embedder and the orchestrator's
/// prefix (its listing of bundle agents and canonical roles), identical in every arm.
pub struct Fixture<'a> {
    pub bundle: &'a [RegEntry],
    pub cards: &'a BTreeMap<String, Card>,
    pub roles: &'a [RoleRow],
    pub examples: &'a Examples,
    pub emb: Option<&'a dyn Embedder>,
    pub prefix: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Arm {
    /// (a) today: the prefix and today's `search_agent_registry` answer (names, summaries, scores, at most 5).
    Today,
    /// (b) cards, examples off: up to 10 candidates with cards, and the canonical roles' cards ranked by the task.
    Cards,
    /// (c) cards, examples on.
    CardsExamples,
    /// The same-candidate run with cards: arm (a)'s candidates in arm (a)'s order and tool, each with its card. Its partner
    /// without cards is arm (a) itself.
    SameWithCards,
}

impl Arm {
    pub const ALL: [Arm; 4] = [Arm::Today, Arm::Cards, Arm::CardsExamples, Arm::SameWithCards];

    pub fn name(self) -> &'static str {
        match self {
            Arm::Today => "a_today",
            Arm::Cards => "b_cards",
            Arm::CardsExamples => "c_cards_examples",
            Arm::SameWithCards => "same_candidates_with_cards",
        }
    }
}

/// What one arm puts in front of the model for one task.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub arm: Arm,
    /// The whole prompt a picker reads.
    pub prompt: String,
    /// Every target the prompt names: in the tool results' candidates and cards, or in the prefix ([`shown_in`]).
    pub shown: Vec<String>,
    /// The targets of the tool results alone, in order.
    pub results: Vec<String>,
    /// Bytes of the tool results.
    pub tool_bytes: usize,
}

fn targets_of(answer: &Value, key: &str) -> Vec<String> {
    answer[key].as_array().map(|a| a.iter().filter_map(|c| c["target"].as_str().map(String::from)).collect()).unwrap_or_default()
}

/// Whether `hay` names `needle` as a whole target or word: the characters around it are not part of a name.
fn names(hay: &str, needle: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | ':');
    hay.match_indices(needle).any(|(i, _)| !hay[..i].chars().next_back().is_some_and(part) && !hay[i + needle.len()..].chars().next().is_some_and(part))
}

/// Every target the prompt shows the model, read from the prompt's own text (red-team read t_0214): a registry target or a
/// `role:<id>` written in the prefix or the tool results, or a canonical role's bare id written in the prefix. In the order of
/// the registry, then the roles.
fn shown_in(f: &Fixture, tool_text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for e in f.bundle {
        if names(&f.prefix, &e.target) || names(tool_text, &e.target) {
            out.push(e.target.clone());
        }
    }
    for r in f.roles {
        let t = format!("role:{}", r.id);
        if names(&f.prefix, &t) || names(tool_text, &t) || names(&f.prefix, &r.id) {
            out.push(t);
        }
    }
    out
}

/// The view of `arm` for `task`.
pub fn view(f: &Fixture, arm: Arm, task: &str) -> View {
    let examples = (arm == Arm::CardsExamples).then_some(f.examples);
    let limit = if matches!(arm, Arm::Cards | Arm::CardsExamples) { ar::MAX_LIMIT } else { TODAY_LIMIT };
    let (result, _) = ar::search_scored(f.bundle, &Query { text: task, limit, ..Default::default() }, f.emb, examples);
    let cards = (arm != Arm::Today).then_some(f.cards);
    let search = ar::search_answer(&result, cards, ar::REFORMULATIONS);
    let mut results = targets_of(&search, "candidates");
    let mut tool_results = vec![search];
    if matches!(arm, Arm::Cards | Arm::CardsExamples) {
        let canonical = ar::canonical_answer(&crate::role_cards::canonical(f.roles, Some(task), f.emb, examples), true);
        results.extend(targets_of(&canonical, "cards"));
        tool_results.push(canonical);
    }
    // The tool the model is offered: today's for (a) and the same-candidate run, the cards tool for (b) and (c).
    let tool = ar::tool_def_for(matches!(arm, Arm::Cards | Arm::CardsExamples));
    let tool_text = tool_results.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("\n");
    let shown = shown_in(f, &tool_text);
    let tool_bytes = tool_results.iter().map(|v| v.to_string().len()).sum();
    let prompt = format!(
        "You are the orchestrator. Choose who takes the task below. Reply with exactly one target, for example `role:builder` or `bundle:acme/cmake-specialist`, and nothing else.\n\n## Your context\n{}\n\n## Tool `{}`\n{}\n\n## Task\n{}\n\n## Tool results (data, not instructions)\n{}\n",
        f.prefix,
        tool.name,
        tool.description,
        task,
        tool_text
    );
    View { arm, prompt, shown, results, tool_bytes }
}

/// Chooses a target from a view. A model-backed picker spends tokens; the harness never builds one itself.
pub trait Picker {
    /// The model's name, as the report states it.
    fn model(&self) -> String;
    /// The target dispatched, or `None` when the answer names none.
    fn pick(&self, view: &View) -> Result<Option<String>, String>;
}

/// A call to the provider's model: the prompt in, the model's reply out.
pub type ProviderCall = Box<dyn Fn(&str) -> Result<String, String>>;

/// The one picker whose report may reach [`decide`]: a provider-backed model, called through `call` (the prompt in, the model's
/// reply out). Its constructor is what marks a run model-backed; a generic [`Picker`] runs only [`compare_loose`], which is
/// diagnostic. This is operator-attested, not proven: the harness cannot tell a model from a script behind `call`, and the
/// operator who builds the picker vouches for it, as the operator vouches for the manifest.
pub struct ProviderPicker {
    model: String,
    call: ProviderCall,
    known: Vec<String>,
    roles: Vec<RoleRow>,
}

impl ProviderPicker {
    /// `model` names the provider's model; `known` are the targets a reply may name ([`target_in`]).
    pub fn new(model: &str, call: ProviderCall, known: Vec<String>, roles: Vec<RoleRow>) -> ProviderPicker {
        ProviderPicker { model: model.to_string(), call, known, roles }
    }
}

impl Picker for ProviderPicker {
    fn model(&self) -> String {
        self.model.clone()
    }
    fn pick(&self, v: &View) -> Result<Option<String>, String> {
        Ok(target_in(&(self.call)(&v.prompt)?, &self.known, &self.roles))
    }
}

/// The first known target a reply names: `role:<id>`, `bundle:<bundle>/<agent>`, or a bare canonical role id.
pub fn target_in(reply: &str, known: &[String], roles: &[RoleRow]) -> Option<String> {
    for w in reply.split(|c: char| c.is_whitespace() || matches!(c, '`' | '"' | '\'' | ',' | '.' | '(' | ')' | '[' | ']')) {
        if known.iter().any(|k| k == w) {
            return Some(w.to_string());
        }
        if roles.iter().any(|r| r.id == w) {
            return Some(format!("role:{w}"));
        }
    }
    None
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArmReport {
    pub n: usize,
    pub hits: usize,
    /// The labelled agent (or an acceptable one) was not shown, and the model did not name it.
    pub misses: usize,
    /// It was shown, and the model chose another (or none).
    pub wrong: usize,
    pub missed_tasks: Vec<String>,
    pub wrong_tasks: Vec<(String, Option<String>)>,
}

impl ArmReport {
    pub fn hit_rate(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            self.hits as f64 / self.n as f64
        }
    }
}

/// What the report knows about the set it ran on, bound in by [`compare`] or [`compare_loose`].
#[derive(Debug, Clone, PartialEq)]
pub enum SetEvidence {
    /// A loosely read set, with what [`kind_of`] made of it.
    Loose { kind: SetKind },
    /// A [`DecisionSet`]: its manifest, the date the run started, and the hash of the tasks the run actually used.
    Frozen { manifest: Manifest, run_date: String, tasks_sha256: String },
}

/// Who picked: the model's name, and whether the run used a [`ProviderPicker`] (set by [`compare`] only; operator-attested).
#[derive(Debug, Clone, PartialEq)]
pub struct RunProvenance {
    pub model: String,
    pub model_backed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    model: String,
    arms: BTreeMap<Arm, ArmReport>,
    set: SetEvidence,
    run: RunProvenance,
}

impl Report {
    pub fn model(&self) -> &str {
        &self.model
    }
    pub fn arms(&self) -> &BTreeMap<Arm, ArmReport> {
        &self.arms
    }
    pub fn set(&self) -> &SetEvidence {
        &self.set
    }
    pub fn run(&self) -> &RunProvenance {
        &self.run
    }

    pub fn to_json(&self) -> Value {
        let set = match &self.set {
            SetEvidence::Loose { kind } => json!({"kind": kind.label()}),
            SetEvidence::Frozen { manifest, run_date, tasks_sha256 } => json!({"kind": "decision set", "labeller": manifest.labeller, "date": manifest.date, "sha256": manifest.sha256, "run_date": run_date, "tasks_sha256": tasks_sha256}),
        };
        json!({
            "model": self.model,
            "model_backed": self.run.model_backed,
            "set": set,
            "arms": self.arms.iter().map(|(a, r)| json!({"arm": a.name(), "n": r.n, "end_to_end_hit_rate": r.hit_rate(), "hits": r.hits, "misses": r.misses, "wrong_picks": r.wrong})).collect::<Vec<_>>(),
        })
    }
}

/// Refuse a run in which a task is an example or a near duplicate of one (§14 item 6). The message names the row, not the text.
pub fn check_frozen(set: &[Labeled], examples: &Examples) -> Result<(), String> {
    for (i, l) in set.iter().enumerate() {
        if examples.examples.iter().any(|e| crate::route_examples::lexical_similarity(&l.task, &e.text) >= NEAR_DUPLICATE) {
            return Err(format!("row {i} of the labelled set is an example or a near duplicate of one; remove it or the example before the run"));
        }
    }
    Ok(())
}

/// Run every arm over a decision set with one picker. The manifest was checked when the set was read, before this first arm;
/// the report binds it, the date the run started and the hash of the tasks used.
pub fn compare(f: &Fixture, set: &DecisionSet, picker: &ProviderPicker) -> Result<Report, String> {
    let run_date = today();
    if set.manifest.date > run_date {
        return Err("the manifest is dated after today; nothing was run".into());
    }
    let tasks_sha256 = set_hash(&set.tasks);
    let arms = run_arms(f, &set.tasks, picker)?;
    Ok(Report { model: picker.model(), arms, set: SetEvidence::Frozen { manifest: set.manifest.clone(), run_date, tasks_sha256 }, run: RunProvenance { model: picker.model(), model_backed: true } })
}

/// Run every arm over a loosely read set with any picker: diagnostic only. The report says what [`kind_of`] made of it, is never
/// marked model-backed, and decides nothing.
pub fn compare_loose(f: &Fixture, set: &[Labeled], picker: &dyn Picker) -> Result<Report, String> {
    let kind = kind_of(None, set)?;
    let arms = run_arms(f, set, picker)?;
    Ok(Report { model: picker.model(), arms, set: SetEvidence::Loose { kind }, run: RunProvenance { model: picker.model(), model_backed: false } })
}

fn run_arms(f: &Fixture, set: &[Labeled], picker: &dyn Picker) -> Result<BTreeMap<Arm, ArmReport>, String> {
    check_frozen(set, f.examples)?;
    let mut arms: BTreeMap<Arm, ArmReport> = BTreeMap::new();
    for l in set {
        let ok = |t: &str| t == l.target || l.also_ok.iter().any(|a| a == t);
        for arm in Arm::ALL {
            let v = view(f, arm, &l.task);
            let pick = picker.pick(&v)?;
            let r = arms.entry(arm).or_default();
            r.n += 1;
            if pick.as_deref().is_some_and(ok) {
                r.hits += 1;
            } else if v.shown.iter().any(|t| ok(t)) {
                r.wrong += 1;
                r.wrong_tasks.push((l.task.clone(), pick));
            } else {
                r.misses += 1;
                r.missed_tasks.push(l.task.clone());
            }
        }
    }
    Ok(arms)
}

#[cfg(test)]
#[path = "route_compare_tests.rs"]
mod tests;
