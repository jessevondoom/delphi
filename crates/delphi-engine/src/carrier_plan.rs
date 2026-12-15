//! The carrier choice rule for a Panel's foreign seats (`specs/086` §6.4, built as C3b).
//!
//! Static and deterministic: no model call, no event, nothing spent, nothing started. Given the question, the stakes, the pointers and
//! what is configured and usable, it proposes which seats Delphi could run on another family, through which carrier, with or without
//! tools, and what that would cost at most. `council_frame` shows the plan so the operator's yes is informed; `council_open` still
//! refuses without `operator_confirmed`, and still judges every cap itself.
//!
//! The rule:
//! - a critique or second-opinion seat gets NO tools when the question needs no repo reading, and its verdict is labelled
//!   `unverified-against-repo`; a seat whose job is to verify a claim against the repo (the question or a pointer names files, specs or
//!   code) gets read-only tools;
//! - a family other than the host's, and other than the other proposed seats', is preferred; when none is left, the plan says so
//!   (the Panel runs labelled `homogeneous`, never refused for it unless `require_families` was asked);
//! - never more seats than `[seats] max_foreign_seats`, never a ceiling above `max_foreign_tokens`: the plan refuses and names the cap;
//! - only an endpoint that is configured, allowed and usable now is proposed; when availability could not be read, nothing is proposed;
//! - a Copilot seat shows its model's multiplier and cost class (`specs/132` §5.3), and a `premium` one is said in the note before
//!   anything runs. The cost class is a display and a cost input only: it never changes which carrier, family or tier is chosen. A
//!   model a fresh catalog lacks makes that endpoint unusable for the seat, said in the note, never swapped.

use serde_json::{json, Value};
use std::collections::BTreeMap;

use crate::model_catalog::ModelCost;
use crate::seat::{over_budget, Diversity, UNKNOWN, UNVERIFIED_AGAINST_REPO};

/// Where the default estimates come from. Small samples: say so wherever they are shown.
pub const ESTIMATE_SOURCE: &str = "measured 2026-11-07, small samples";

/// One configured, usable endpoint a seat could ride.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarrierOpt {
    pub endpoint: String,
    pub family: String,
    /// `copilot-acp`, `claude-cli`, `agy`, `codex-cli` or `api`.
    pub kind: &'static str,
    /// Tier to the model's cost, for a carrier that meters by model (Copilot); empty otherwise. Display and cost input only.
    pub cost: BTreeMap<String, ModelCost>,
    /// What the carrier's quota meter says (`specs/149`): `about 12% of the weekly window left, read 3m ago`. Display only; `None` when
    /// no meter is cached.
    pub headroom: Option<String>,
    /// The tightest window's use, in percent, from a meter young enough to route on; `None` is unknown or stale and counts as neutral.
    pub used_pct: Option<u32>,
    /// A fresh meter says the limit is reached and going past it is not billed.
    pub reached: bool,
}

/// `[quota] routing` (`specs/149` §5). A meter can only lower a seat's preference: it never changes a family or a tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuotaRouting {
    #[default]
    Off,
    Advise,
    Avoid,
}

impl QuotaRouting {
    pub fn parse(s: Option<&str>) -> QuotaRouting {
        match s {
            Some("advise") => QuotaRouting::Advise,
            Some("avoid") => QuotaRouting::Avoid,
            _ => QuotaRouting::Off,
        }
    }
}

/// What `council_frame` knows about the machine. `known: false` means the daemon could not be asked.
#[derive(Debug, Clone, Default)]
pub struct CarrierEnv {
    pub known: bool,
    pub options: Vec<CarrierOpt>,
    pub max_seats: u32,
    pub max_tokens: u64,
    /// The engine's per-seat ceiling (two calls at the configured output limit, plus input): the figure `council_open` checks.
    pub ceiling_per_seat: u64,
    pub require_families: Option<u32>,
    /// The tier each proposed role runs on (its default tier); `workhorse` when a role is not listed.
    pub seat_tiers: BTreeMap<String, String>,
    pub routing: QuotaRouting,
    /// `avoid` leaves a seat out above this use, in percent.
    pub avoid_above_pct: u32,
}

/// The carrier kind of a harness endpoint (`None` harness defaults to `claude`, as the config does).
pub fn kind_of(is_harness: bool, harness: Option<&str>) -> &'static str {
    if !is_harness {
        return "api";
    }
    match harness.unwrap_or("claude") {
        "copilot" => "copilot-acp",
        "agy" => "agy",
        "codex" => "codex-cli",
        _ => "claude-cli",
    }
}

/// Typical input tokens per seat, (low, high): the measured medians, used as defaults until more data exists. Also the app's Council
/// estimate (`specs/138b` §19.6 item 2).
pub fn estimate(kind: &str) -> (u64, u64) {
    match kind {
        "copilot-acp" => (10_000, 17_000),
        "claude-cli" => (31_000, 48_000),
        "agy" => (26_000, 283_000),
        _ => (12_000, 24_000),
    }
}

/// Does the question, or a pointer, name something in the repo to be read? Files, specs, code.
pub fn needs_repo(question: &str, pointers: &[String]) -> bool {
    if !pointers.is_empty() {
        return true;
    }
    let q = question.to_lowercase();
    ["specs/", "crates/", "src/", "docs/", ".rs", ".ts", ".toml", ".md", ".py", "::", "()", "this repo", "the codebase", "the code "].iter().any(|k| q.contains(k))
        || q.match_indices("spec").any(|(i, _)| q[i + 4..].trim_start_matches(['-', ' ']).starts_with(|c: char| c.is_ascii_digit()))
}

/// Cheapest first for a seat with no tools; a tool seat prefers the carriers whose tools Delphi gates itself.
fn rank(kind: &str, tools: bool) -> u8 {
    match (tools, kind) {
        (false, "copilot-acp") | (true, "claude-cli") => 0,
        (false, "api") | (true, "api") => 1,
        (false, "claude-cli") | (true, "agy") => 2,
        (false, "agy") | (true, "copilot-acp") => 3,
        _ => 4,
    }
}

/// The plan. `host_family` is host-reported or unknown. Returns the fields `council_frame` adds: `proposed_seats`, `plan_budget`,
/// `plan_note`.
pub fn plan(question: &str, stakes: &str, pointers: &[String], host_family: Option<&str>, env: &CarrierEnv, require_families: Option<u32>) -> Value {
    let refuse = |note: String, seats: Value| {
        json!({"proposed_seats": seats, "plan_budget": Value::Null, "plan_note": note, "starts_nothing": true})
    };
    if !env.known {
        return refuse("No plan: Delphi's daemon could not be asked which endpoints are configured and usable, so no foreign seat is proposed (availability unknown). Run a Panel on your host's seats, or start Delphi and ask again.".into(), json!([]));
    }
    let repo = needs_repo(question, pointers);
    // Roles in the order they are proposed: the critique seat first; a high-stakes question adds a second opinion.
    let mut wanted: Vec<(&str, bool)> = vec![("red-team", repo)];
    if stakes == "high" {
        wanted.push(("strategist", false));
    }
    // The count cap first: say which cap, before choosing anything.
    if let Some(why) = over_budget(1, env.ceiling_per_seat, env.max_seats, env.max_tokens) {
        return refuse(format!("No foreign seat proposed. {why}"), json!([]));
    }
    let mut seats: Vec<Value> = Vec::new();
    let mut used: Vec<String> = Vec::new();
    let mut total_low = 0u64;
    let mut total_high = 0u64;
    let mut notes: Vec<String> = Vec::new();
    for (role, tools) in wanted {
        // A cap the next seat would break stops the plan; the earlier seats stay.
        let n = seats.len() as u32 + 1;
        if let Some(why) = over_budget(n, env.ceiling_per_seat * n as u64, env.max_seats, env.max_tokens) {
            notes.push(format!("The {role} seat is not proposed: {why}"));
            break;
        }
        let tier = env.seat_tiers.get(role).map(String::as_str).unwrap_or("workhorse");
        let mut cands: Vec<&CarrierOpt> = Vec::new();
        for o in env.options.iter().filter(|o| Some(o.family.as_str()) != host_family) {
            match o.cost.get(tier) {
                Some(c) if c.in_catalog == Some(false) => notes.push(format!("`{}` is not usable for the {role} seat: its {tier} model `{}` is missing from (or disabled in) the account's Copilot catalog.", o.endpoint, c.model)),
                _ => cands.push(o),
            }
        }
        let fresh: Vec<&CarrierOpt> = cands.iter().copied().filter(|o| !used.contains(&o.family)).collect();
        if !fresh.is_empty() {
            cands = fresh;
        } else if !used.is_empty() && !cands.is_empty() {
            notes.push(format!("No unused family remains for the {role} seat: it shares a family with another proposed seat (counts as one family)."));
        }
        if env.routing == QuotaRouting::Avoid {
            let over = |o: &CarrierOpt| o.reached || o.used_pct.is_some_and(|u| u > env.avoid_above_pct);
            let all = cands.clone();
            cands.retain(|o| {
                let skip = over(o) && all.iter().any(|p| p.family == o.family && p.endpoint != o.endpoint && !over(p));
                if skip {
                    notes.push(format!("`{}` is left out of the {role} seat: its quota meter is over {}% and another endpoint of the same family has headroom.", o.endpoint, env.avoid_above_pct));
                }
                !skip
            });
        }
        if env.routing == QuotaRouting::Off {
            cands.sort_by_key(|o| (rank(o.kind, tools), o.endpoint.clone()));
        } else {
            // Headroom only breaks a tie between equally ranked carriers; an unknown or stale meter is neutral.
            cands.sort_by_key(|o| (rank(o.kind, tools), o.reached, o.used_pct.unwrap_or(50), o.endpoint.clone()));
        }
        let Some(c) = cands.first() else {
            notes.push(if host_family.is_some() {
                format!("The {role} seat is not proposed: no configured, usable endpoint is on a family other than your host's.")
            } else {
                format!("The {role} seat is not proposed: no configured, usable endpoint.")
            });
            continue;
        };
        if env.routing == QuotaRouting::Avoid && (c.reached || c.used_pct.is_some_and(|u| u > env.avoid_above_pct)) {
            notes.push(format!("The {role} seat rides `{}` although its quota meter is over {}%: no other endpoint of that family has headroom. A meter never stops a seat.", c.endpoint, env.avoid_above_pct));
        }
        let cost = c.cost.get(tier);
        if let Some(ModelCost { model, multiplier: Some(m), class: Some("premium"), .. }) = cost {
            notes.push(format!("The {role} seat would run `{model}` on `{}`, a premium model ({m} premium requests a call); change the endpoint's `models` if that is not wanted. Delphi never picks a cheaper model by itself.", c.endpoint));
        }
        let (lo, hi) = estimate(c.kind);
        total_low += lo;
        total_high += hi;
        used.push(c.family.clone());
        seats.push(json!({
            "role": role,
            "family": c.family,
            "endpoint": c.endpoint,
            "carrier": c.kind,
            "tools": if tools { "readonly" } else { "none" },
            "label": if tools { Value::Null } else { json!(UNVERIFIED_AGAINST_REPO) },
            "why": if tools { "its job is to verify a claim against the repo (the question or a pointer names repo files), so it gets read-only tools" } else { "a critique or second opinion that needs no repo reading, so it gets no tools; its verdict is labelled unverified-against-repo" },
            "estimate_tokens": {"low": lo, "high": hi, "source": ESTIMATE_SOURCE},
            "ceiling_tokens": env.ceiling_per_seat,
            "model": cost.map(|c| json!(c.model)).unwrap_or(Value::Null),
            "cost": cost.map(|c| json!({"multiplier": c.multiplier, "class": c.class, "use": "display and cost input only"})).unwrap_or(Value::Null),
            "headroom": c.headroom.as_ref().map(|h| json!({"reading": h, "use": "display only; nothing is chosen on it unless [quota] routing is set"})).unwrap_or(Value::Null),
            "council_open": {"role": role, "family": c.family, "tools": if tools { "readonly" } else { "none" }},
        }));
    }
    if seats.is_empty() {
        notes.insert(0, "No foreign seat is proposed.".into());
        return refuse(notes.join(" "), json!([]));
    }
    let n = seats.len() as u32;
    let ceiling_total = env.ceiling_per_seat * n as u64;
    let planned: Vec<String> = used.clone();
    let diversity = Diversity::of(Some(host_family.unwrap_or(UNKNOWN)), &planned);
    let required = require_families.or(env.require_families);
    let unmet = required.and_then(|r| diversity.unmet(r, "by this plan (the host's family is host-reported)"));
    if diversity.homogeneous() {
        notes.push("Homogeneous: fewer than two distinct known families would sit; the ruling is labelled homogeneous.".into());
    }
    if let Some(u) = &unmet {
        notes.push(u.split(". Nothing more").next().unwrap_or(u).to_string());
    }
    if total_high > env.max_tokens {
        notes.push(format!("The high estimate ({total_high}) is above max_foreign_tokens ({}); the ceiling check passes, but a heavy seat may run past it and Round 2 would then be skipped.", env.max_tokens));
    }
    notes.push(format!("Estimates are {ESTIMATE_SOURCE}; the ceiling is the check council_open applies. Nothing is started until the operator says yes and you call council_open with foreign_seats and operator_confirmed: true."));
    json!({
        "proposed_seats": seats,
        "plan_budget": {
            "seats": n,
            "estimate_tokens": {"low": total_low, "high": total_high, "source": ESTIMATE_SOURCE},
            "ceiling_tokens_total": ceiling_total,
            "cap": {"max_foreign_seats": env.max_seats, "max_foreign_tokens": env.max_tokens},
            "fits_cap": true,
            "families": diversity.families,
            "homogeneous": diversity.homogeneous(),
            "require_families": required,
            "require_families_met": required.map(|_| unmet.is_none()),
        },
        "plan_note": notes.join(" "),
        "starts_nothing": true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opt(endpoint: &str, family: &str, kind: &'static str) -> CarrierOpt {
        CarrierOpt { endpoint: endpoint.into(), family: family.into(), kind, cost: BTreeMap::new(), headroom: None, used_pct: None, reached: false }
    }
    fn env(options: Vec<CarrierOpt>) -> CarrierEnv {
        CarrierEnv { known: true, options, max_seats: 2, max_tokens: 100_000, ceiling_per_seat: 40_000, require_families: None, seat_tiers: BTreeMap::new(), routing: QuotaRouting::Off, avoid_above_pct: 90 }
    }
    fn mixed() -> CarrierEnv {
        env(vec![opt("cop", "openai", "copilot-acp"), opt("cl", "claude", "claude-cli"), opt("ag", "gemini", "agy")])
    }

    #[test]
    fn an_opinion_question_gets_a_toolless_seat_on_the_cheapest_other_family() {
        let p = plan("Table or file for the retry queue?", "normal", &[], Some("claude"), &mixed(), None);
        let s = &p["proposed_seats"][0];
        assert_eq!((s["role"].as_str(), s["tools"].as_str(), s["carrier"].as_str(), s["family"].as_str()), (Some("red-team"), Some("none"), Some("copilot-acp"), Some("openai")), "{p}");
        assert_eq!(s["label"], UNVERIFIED_AGAINST_REPO);
        assert_eq!(p["plan_budget"]["estimate_tokens"]["source"], ESTIMATE_SOURCE);
        assert_eq!(p["plan_budget"]["ceiling_tokens_total"], 40_000);
    }

    #[test]
    fn a_question_naming_repo_files_gets_a_tool_seat_without_the_label() {
        for (q, ptrs) in [("Does crates/delphi-engine/src/seat.rs refuse right?", vec![]), ("Is spec 091 met?", vec![]), ("Is this sound?", vec!["- specs/091.md: the spec".to_string()])] {
            let p = plan(q, "normal", &ptrs, Some("claude"), &mixed(), None);
            let s = &p["proposed_seats"][0];
            assert_eq!(s["tools"], "readonly", "{q}: {p}");
            assert!(s["label"].is_null());
        }
        assert!(!needs_repo("Should we pick Postgres or SQLite?", &[]));
    }

    #[test]
    fn the_cap_refusal_names_the_cap() {
        let mut e = mixed();
        e.max_seats = 0;
        let p = plan("q?", "normal", &[], Some("claude"), &e, None);
        assert!(p["proposed_seats"].as_array().unwrap().is_empty());
        assert!(p["plan_note"].as_str().unwrap().contains("max_foreign_seats = 0"), "{p}");
        let mut e = mixed();
        e.max_tokens = 10;
        let p = plan("q?", "normal", &[], Some("claude"), &e, None);
        assert!(p["plan_note"].as_str().unwrap().contains("max_foreign_tokens = 10"), "{p}");
        // The second seat of a high-stakes plan is the one the cap stops.
        let mut e = mixed();
        e.max_seats = 1;
        let p = plan("q?", "high", &[], Some("claude"), &e, None);
        assert_eq!(p["proposed_seats"].as_array().unwrap().len(), 1);
        assert!(p["plan_note"].as_str().unwrap().contains("max_foreign_seats = 1"), "{p}");
    }

    #[test]
    fn an_unconfigured_endpoint_is_never_proposed_and_unknown_availability_proposes_nothing() {
        let p = plan("q?", "normal", &[], Some("claude"), &env(vec![opt("cl", "claude", "claude-cli")]), None);
        assert!(p["proposed_seats"].as_array().unwrap().is_empty());
        assert!(p["plan_note"].as_str().unwrap().contains("other than your host's"), "{p}");
        let p = plan("q?", "normal", &[], Some("claude"), &CarrierEnv::default(), None);
        assert!(p["proposed_seats"].as_array().unwrap().is_empty());
        assert!(p["plan_note"].as_str().unwrap().contains("availability unknown"), "{p}");
    }

    #[test]
    fn families_differ_when_they_can_and_a_shared_family_is_warned_about() {
        let p = plan("q?", "high", &[], Some("claude"), &mixed(), None);
        let fams: Vec<&str> = p["proposed_seats"].as_array().unwrap().iter().map(|s| s["family"].as_str().unwrap()).collect();
        assert_eq!(fams.len(), 2);
        assert_ne!(fams[0], fams[1], "{p}");
        assert_eq!(p["plan_budget"]["homogeneous"], false);
        let same = env(vec![opt("a", "gemini", "agy"), opt("b", "gemini", "api")]);
        let p = plan("q?", "high", &[], Some("gemini"), &same, None);
        assert!(p["proposed_seats"].as_array().unwrap().is_empty(), "the host's own family is never the foreign one: {p}");
        let p = plan("q?", "high", &[], Some("claude"), &same, None);
        assert_eq!(p["proposed_seats"].as_array().unwrap().len(), 2);
        assert!(p["plan_note"].as_str().unwrap().contains("shares a family"), "{p}");
        let p = plan("q?", "high", &[], None, &same, None);
        assert_eq!(p["plan_budget"]["homogeneous"], true, "an unknown host plus one foreign family is one known family: {p}");
        assert!(p["plan_note"].as_str().unwrap().contains("Homogeneous"), "{p}");
    }

    #[test]
    fn the_budget_total_is_summed_and_require_families_is_judged() {
        let p = plan("q?", "high", &[], Some("claude"), &mixed(), Some(3));
        let b = &p["plan_budget"];
        assert_eq!(b["seats"], 2);
        assert_eq!(b["ceiling_tokens_total"], 80_000);
        let lo: u64 = p["proposed_seats"].as_array().unwrap().iter().map(|s| s["estimate_tokens"]["low"].as_u64().unwrap()).sum();
        assert_eq!(b["estimate_tokens"]["low"], lo);
        assert_eq!(b["require_families_met"], true, "claude host + openai + gemini: {p}");
        let p = plan("q?", "normal", &[], Some("claude"), &mixed(), Some(3));
        assert_eq!(p["plan_budget"]["require_families_met"], false, "{p}");
        assert!(p["plan_note"].as_str().unwrap().contains("require_families = 3 is not met"), "{p}");
    }

    fn costed(endpoint: &str, family: &str, model: &str, multiplier: &str, class: &'static str, in_catalog: Option<bool>) -> CarrierOpt {
        let mut o = opt(endpoint, family, "copilot-acp");
        o.cost.insert("workhorse".into(), ModelCost { model: model.into(), multiplier: Some(multiplier.into()), class: Some(class), in_catalog });
        o
    }

    /// specs/132 AC-5: a 14x model shows cost class `premium` in the plan and the note says so before anything runs.
    #[test]
    fn a_premium_copilot_model_is_shown_and_said_in_the_plan() {
        let p = plan("q?", "normal", &[], Some("claude"), &env(vec![costed("copilot-gemini", "gemini", "gemini-3.8-flash", "14x", "premium", Some(true))]), None);
        let s = &p["proposed_seats"][0];
        assert_eq!((s["model"].as_str(), s["cost"]["multiplier"].as_str(), s["cost"]["class"].as_str()), (Some("gemini-3.8-flash"), Some("14x"), Some("premium")), "{p}");
        assert!(p["plan_note"].as_str().unwrap().contains("a premium model (14x premium requests a call)"), "{p}");
        // Not premium: shown, not warned about. Not a Copilot endpoint: no cost at all.
        let p = plan("q?", "normal", &[], Some("claude"), &env(vec![costed("copilot-openai", "openai", "gpt-6-luna", "0.33x", "low", Some(true))]), None);
        assert_eq!(p["proposed_seats"][0]["cost"]["class"], "low");
        assert!(!p["plan_note"].as_str().unwrap().contains("premium"), "{p}");
        assert!(plan("q?", "normal", &[], Some("claude"), &mixed(), None)["proposed_seats"][0]["cost"].is_null());
    }

    /// The Council's rule: the cost class never feeds a choice. The same options with any costs give the same seats.
    #[test]
    fn the_cost_class_never_changes_which_seat_is_chosen() {
        let seats = |a: &'static str, b: &'static str| {
            let e = env(vec![costed("cop-a", "openai", "gpt-6-luna", "1x", a, Some(true)), costed("cop-b", "gemini", "gemini-4-argon", "1x", b, Some(true)), opt("cl", "claude", "claude-cli")]);
            let p = plan("q?", "high", &[], Some("kimi"), &e, None);
            p["proposed_seats"].as_array().unwrap().iter().map(|s| (s["endpoint"].as_str().unwrap().to_string(), s["family"].as_str().unwrap().to_string())).collect::<Vec<_>>()
        };
        let base = seats("standard", "standard");
        assert_eq!(base.len(), 2);
        for (a, b) in [("premium", "low"), ("low", "premium"), ("premium", "premium")] {
            assert_eq!(seats(a, b), base, "{a} {b}");
        }
    }

    /// specs/132 §5.2: a model a fresh catalog lacks makes that endpoint unusable for the seat, said in the note, never swapped.
    #[test]
    fn a_model_missing_from_the_catalog_is_not_proposed() {
        let e = env(vec![costed("copilot-gemini", "gemini", "gemini-4-argon", "1x", "standard", Some(false)), opt("ag", "gemini", "agy")]);
        let p = plan("q?", "normal", &[], Some("claude"), &e, None);
        assert_eq!(p["proposed_seats"][0]["endpoint"], "ag", "{p}");
        assert!(p["plan_note"].as_str().unwrap().contains("`copilot-gemini` is not usable for the red-team seat: its workhorse model `gemini-4-argon` is missing"), "{p}");
    }

    #[test]
    fn kinds_follow_the_harness() {
        assert_eq!([kind_of(false, None), kind_of(true, None), kind_of(true, Some("copilot")), kind_of(true, Some("agy")), kind_of(true, Some("codex"))], ["api", "claude-cli", "copilot-acp", "agy", "codex-cli"]);
    }

    fn metered(endpoint: &str, family: &str, kind: &'static str, used: Option<u32>, reached: bool) -> CarrierOpt {
        CarrierOpt { used_pct: used, reached, ..opt(endpoint, family, kind) }
    }
    fn pick(e: &CarrierEnv) -> String {
        plan("Table or file?", "normal", &[], Some("claude"), e, None)["proposed_seats"][0]["endpoint"].as_str().unwrap_or("").to_string()
    }

    #[test]
    fn routing_off_ignores_the_meter() {
        let e = env(vec![metered("a", "openai", "copilot-acp", Some(99), true), metered("b", "gemini", "copilot-acp", Some(1), false)]);
        assert_eq!(pick(&e), "a");
    }

    #[test]
    fn advise_breaks_a_tie_by_headroom_and_treats_unknown_as_neutral() {
        let mut e = env(vec![metered("a", "openai", "copilot-acp", Some(80), false), metered("b", "gemini", "copilot-acp", Some(10), false)]);
        e.routing = QuotaRouting::Advise;
        assert_eq!(pick(&e), "b");
        e.options = vec![metered("a", "openai", "copilot-acp", Some(80), false), metered("b", "gemini", "copilot-acp", None, false)];
        assert_eq!(pick(&e), "b");
        // Rank still decides first: the meter never moves a seat to a worse-ranked carrier.
        e.options = vec![metered("a", "openai", "copilot-acp", Some(95), false), metered("b", "gemini", "agy", Some(0), false)];
        assert_eq!(pick(&e), "a");
    }

    #[test]
    fn avoid_skips_a_spent_endpoint_only_when_the_same_family_has_another_with_headroom() {
        let mut e = env(vec![metered("a", "openai", "copilot-acp", Some(95), false), metered("a2", "openai", "api", Some(10), false)]);
        e.routing = QuotaRouting::Avoid;
        assert_eq!(pick(&e), "a2");
        e.options = vec![metered("a", "openai", "copilot-acp", Some(95), false)];
        let p = plan("Table or file?", "normal", &[], Some("claude"), &e, None);
        assert_eq!(p["proposed_seats"][0]["endpoint"], "a");
        assert!(p["plan_note"].as_str().unwrap().contains("A meter never stops a seat"), "{p}");
    }
}
