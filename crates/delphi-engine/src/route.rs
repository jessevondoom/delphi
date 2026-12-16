//! Capability-based route resolution (`specs/002` §4 and §4.1, D-26): which `(endpoint, model)` should
//! serve a request, given what it needs and which pairs are usable now.
//!
//! A pure function. It takes the config, a snapshot of the pool state and `now`, touches nothing, and
//! returns a [`Route`]. Nothing calls it yet: the engine still picks endpoints the old way, and M4
//! switches `model_turn` over.
//!
//! **Hard requirements** (an ineligible pair is never chosen, whatever else is true): the endpoint is
//! allowed (the pool only holds allowed ones), it can run the role if the role mutates, the model fits the
//! context the request needs (an unknown context passes), and a call can be paid for (a price in the
//! catalog, or a subscription that is metered in tokens).
//!
//! **Preferences** (they order the candidates and degrade, never block): the role's target model, its
//! tier, the family it is usually served by, and not sharing a family with the author (`[H-007]`,
//! `[H-008]`).
//!
//! The outcome follows the ratified rule for targets: use the target if it is usable; otherwise a
//! *similar* model (at least the target's tier, context not shorter) without asking; otherwise a *weaker*
//! one, which the caller must put to the operator; otherwise nothing is usable.

use crate::pool::{Entry, State};
use delphi_adapter::config::{Config, CostClass, PoolKey};

/// How the operator has asked the team to be spread over the providers for now (`specs/035` D-21). It decides only which
/// pair serves a request among those at the wanted tier; it never moves a request to a lower tier.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pace {
    /// The usual order: the role's own family first, then the operator's failover order.
    #[default]
    Balanced,
    /// Fastest progress: a provider that is being throttled goes last, so work goes where it will run now.
    Sprint,
    /// Token efficiency: the subscription and local providers go first, so the metered ones are kept for when they are needed.
    Frugal,
}

impl Pace {
    pub fn as_str(self) -> &'static str {
        match self {
            Pace::Balanced => "balanced",
            Pace::Sprint => "sprint",
            Pace::Frugal => "frugal",
        }
    }
    pub fn parse(s: &str) -> Option<Pace> {
        match s.trim().to_lowercase().as_str() {
            "balanced" | "default" | "normal" | "off" => Some(Pace::Balanced),
            "sprint" | "fast" | "speed" => Some(Pace::Sprint),
            "frugal" | "efficient" | "save" => Some(Pace::Frugal),
            _ => None,
        }
    }
}

/// What a dispatch asks for.
#[derive(Debug, Clone, Default)]
pub struct RouteRequest {
    /// The operator's pace for now.
    pub pace: Pace,
    pub role: String,
    /// `fast`, `workhorse` or `frontier`.
    pub tier: String,
    /// The family this role is usually served by (`role_family`): tried first, never required.
    pub prefer_family: Option<String>,
    /// Families to avoid if there is a choice (the author's, for a critic). Using one anyway is reported as `homogeneous`.
    pub avoid_families: Vec<String>,
    /// Writes files or runs commands, so it needs an endpoint with an approval bridge.
    pub mutating: bool,
    /// Harness endpoints that can serve a `mutating` request although `Endpoint::can_mutate` says no: an `agy` seat whose
    /// gate has been seen to hold, for the installed version (`specs/020` §8.7). Decided by the engine, from its record.
    pub mutating_harnesses: Vec<String>,
    /// Context the request needs, in tokens; 0 when it does not matter.
    pub min_context_tokens: u64,
    /// The seat must answer a schema in its text. Under `discovered` a pair needs a JSON-in-text record of every sample valid
    /// (`specs/056` §10.2); `static` does not read it.
    pub needs_json: bool,
    /// The role's target model (`[routing.targets]`).
    pub target: Option<String>,
    /// The caller can only drive one model turn at a time, so a harness (which runs a whole span) is not a candidate.
    pub turn_by_turn: bool,
    /// The caller will send one prompt and read one answer, with no tools (`specs/143` §2.1 item 1). A harness may serve such a
    /// request through the single-turn bridge, when `[routing] single_call_harness` lets it and its CLI can run one prompt with
    /// its tools off. Only the callers of [`SINGLE_CALLERS`] set it.
    pub single_call: bool,
    /// The room left in the rolling window of a harness endpoint's credential, by endpoint id (`specs/143` §2.3 item 6): between
    /// harnesses the existing ranking leaves level, the one with the most room serves a single call. An endpoint not listed has
    /// its whole window.
    pub harness_room: Vec<(String, u64)>,
    /// Present when the engine asks for discovered assignment (`specs/056`); used only with `[routing] assignment = "discovered"`.
    pub assign: Option<crate::assign::Assign>,
}

/// The files whose route request sets `single_call` (`specs/143` §2.1 item 1). The list is closed and tested: a caller added later
/// sets `single_call`, states the tier of its inputs to `Engine::one_shot_raw` and joins `single_call_tests`, or it does not go
/// through the bridge (`route::tests::the_marked_callers_are_the_tested_callers`).
pub const SINGLE_CALLERS: [&str; 9] = ["decision_run.rs", "fact_judge.rs", "library_acquire_run.rs", "library_page_validate.rs", "page_run.rs", "research.rs", "source_summary.rs", "summary.rs", "talk_only.rs"];

/// Whether a harness CLI can be run for one prompt with its tools off **by construction** (`specs/143` §2.1 item 3, slice C), or
/// why not. `copilot` can, and is eligible once its probe has passed (`single_call_unable`); `codex` and `agy` cannot, whatever a
/// probe would show, because their tools cannot be turned off by the launch (`harness_single::recipe_gaps` names each item).
pub fn single_call_cli(harness: &str) -> Result<(), &'static str> {
    match harness {
        "claude" | "copilot" => Ok(()),
        "agy" => Err("its tools cannot be turned off, so it never serves a single call"),
        "codex" => Err(CODEX_NOT_ELIGIBLE),
        _ => Err("the single-turn bridge does not know this CLI"),
    }
}

/// Why `codex` never serves a single call (`specs/143` slice C): the two recipe items it has no equivalent for.
pub const CODEX_NOT_ELIGIBLE: &str = "not eligible by design: `codex exec` has no setting that leaves the model with no tools (only per-tool switches, so a tool a new release adds is on), and no way to sign in by a token in the child's environment alone";

/// Why this harness endpoint cannot serve a single call whatever `[routing] single_call_harness` says, or `None` when it can:
/// its CLI cannot run one prompt with its tools off (§2.1 item 3), no subscription token is named for it (§2.9 item 4: the
/// bridge signs the CLI in by a token of its own and never by the operator's own login, so without one there is nothing to run),
/// or, for a CLI slice C added, its probe has not passed (AC-10). Whether the installed program is still the one probed is the
/// engine's to check at launch, which can read the file; routing reads only the configuration.
pub fn single_call_unable(cfg: &Config, ep: &delphi_adapter::config::Endpoint) -> Option<String> {
    let harness = ep.harness.as_deref().unwrap_or("claude");
    if let Err(why) = single_call_cli(harness) {
        return Some(why.to_string());
    }
    if cfg.bridge.credential_for(harness).is_none() {
        return Some(format!("no subscription token is named for it ({})", delphi_adapter::config::BridgeConfig::credential_key(harness)));
    }
    (harness == "copilot" && cfg.bridge.copilot_probed.is_none()).then(|| format!("its one-prompt mode has not passed its probe ({}; `delphi bridge setup copilot` runs it)", delphi_adapter::config::BridgeConfig::COPILOT_PROBED_KEY))
}

/// True when `[routing] single_call_harness = "off"` is what keeps an allowed harness from serving single calls: a `no_route`
/// notice then names the key (`specs/143` §2.7 item 1).
pub fn single_call_switched_off(cfg: &Config) -> bool {
    use delphi_adapter::config::{AccessPath, SingleCallHarness};
    cfg.routing.single_call_harness == SingleCallHarness::Off && cfg.endpoints.iter().any(|e| e.path == AccessPath::Harness && cfg.is_allowed(&e.id) && single_call_unable(cfg, e).is_none())
}

/// An eligible pair that cannot be used right now, and when it may come back.
#[derive(Debug, Clone, PartialEq)]
pub struct Blocked {
    pub key: PoolKey,
    pub why: String,
    pub back_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    /// The target (or, with none set, the preferred pair) is usable.
    Target { key: PoolKey, homogeneous: bool },
    /// The target is not usable; this one is at least as capable. Use it and say so.
    Similar { key: PoolKey, target: PoolKey, why: String, homogeneous: bool },
    /// Only less capable pairs are usable. The caller asks the operator before using it.
    Weaker { key: PoolKey, target: PoolKey, why: String, back_at: Option<i64>, lost: Vec<String>, homogeneous: bool },
    /// Nothing eligible is usable now. `back_at` is the soonest any blocked pair returns, if known.
    NoModel { target: Option<PoolKey>, blocked: Vec<Blocked>, ineligible: Vec<(PoolKey, String)>, back_at: Option<i64> },
}

impl Route {
    /// The pair to call, if there is one.
    pub fn key(&self) -> Option<&PoolKey> {
        match self {
            Route::Target { key, .. } | Route::Similar { key, .. } | Route::Weaker { key, .. } => Some(key),
            Route::NoModel { .. } => None,
        }
    }

    /// True when the operator must confirm before the pair is used.
    pub fn needs_confirmation(&self) -> bool {
        matches!(self, Route::Weaker { .. })
    }

    /// For an escalation message: who is blocked and when, and what could never serve this request.
    pub fn explain(&self, now: i64) -> String {
        let Route::NoModel { blocked, ineligible, back_at, .. } = self else { return String::new() };
        let mut parts: Vec<String> = blocked.iter().map(|b| format!("{}/{} {}{}", b.key.endpoint_id, b.key.model_id, b.why, b.back_at.map(|t| format!(", back in {}", crate::pool::fmt_secs(t - now))).unwrap_or_default())).collect();
        parts.extend(ineligible.iter().map(|(k, why)| format!("{}/{} cannot serve this: {}", k.endpoint_id, k.model_id, why)));
        let soonest = back_at.map(|t| format!("; the soonest returns in {}", crate::pool::fmt_secs(t - now))).unwrap_or_default();
        if parts.is_empty() {
            return "no configured model can serve this request (check [[endpoints]], [access] and the role's family with `delphi models`)".to_string();
        }
        format!("{}{}", parts.join("; "), soonest)
    }

    pub fn homogeneous(&self) -> bool {
        matches!(self, Route::Target { homogeneous: true, .. } | Route::Similar { homogeneous: true, .. } | Route::Weaker { homogeneous: true, .. })
    }
}

fn rank(tier: &str) -> i32 {
    match tier {
        "fast" => 0,
        "workhorse" => 1,
        "frontier" => 2,
        _ => 1,
    }
}

/// The tier a pair actually served a request for `wanted`: `wanted` when the endpoint maps that tier to this model (a subscription with one
/// model serves every tier), else the pair's own tier. This is what the narrator shows as the model's tier, not what was asked for
/// (`specs/035` D-16): after a failover the two differ.
pub fn served_tier(cfg: &Config, key: &PoolKey, wanted: &str) -> String {
    let serves = cfg.endpoint(&key.endpoint_id).and_then(|ep| cfg.resolve_model(ep, wanted)).as_deref() == Some(key.model_id.as_str());
    if serves { wanted.to_string() } else { key.tier.clone() }
}

fn tier_name(rank: i32) -> &'static str {
    match rank {
        0 => "fast",
        2 => "frontier",
        _ => "workhorse",
    }
}

/// The tier a pair counts as when judged against `want`. An endpoint can map one model to several tiers
/// (a subscription with a single model does), and the pool lists that pair once under its highest tier;
/// it still counts as `want` when it serves it.
fn rank_at(cfg: &Config, key: &PoolKey, want: i32) -> i32 {
    let serves = cfg.endpoint(&key.endpoint_id).and_then(|ep| cfg.resolve_model(ep, tier_name(want))).as_deref() == Some(key.model_id.as_str());
    if serves { want } else { rank(&key.tier) }
}

pub(crate) enum Avail {
    Yes,
    No { why: String, back_at: Option<i64> },
}

pub(crate) fn availability(entry: Option<&Entry>, now: i64) -> Avail {
    let Some(e) = entry else { return Avail::Yes };
    match (e.state, e.until) {
        (State::Available, _) => Avail::Yes,
        (State::CoolingDown, Some(t)) if t > now => Avail::No { why: format!("rate limited ({})", e.reason), back_at: Some(t) },
        (State::CoolingDown, _) => Avail::Yes,
        (State::Exhausted, Some(t)) if t > now => Avail::No { why: format!("exhausted: {}", e.reason), back_at: Some(t) },
        (State::Exhausted, Some(_)) => Avail::Yes, // the reset time has passed
        (State::Exhausted, None) => Avail::No { why: format!("exhausted: {}", e.reason), back_at: e.next_probe_at },
    }
}

fn context_of(cfg: &Config, key: &PoolKey) -> u64 {
    cfg.catalog_entry(&key.model_id).map(|c| c.context_tokens).unwrap_or(0)
}

/// A pair's cost class and multiplier (`specs/056` §10.5): only a Copilot seat labels one, from the shipped seed table (`specs/132`
/// §5.2); every other carrier, and a Copilot model the table does not list, counts as `standard` with no multiplier. A cost input
/// only: it never sets a class or a tier.
pub fn pair_cost(cfg: &Config, endpoint_id: &str, model_id: &str) -> (CostClass, Option<f64>) {
    static SEED: std::sync::OnceLock<crate::model_catalog::Seed> = std::sync::OnceLock::new();
    let copilot = cfg.endpoint(endpoint_id).is_some_and(|e| e.path == delphi_adapter::config::AccessPath::Harness && e.harness.as_deref() == Some("copilot"));
    let multiplier = if copilot { SEED.get_or_init(crate::model_catalog::Seed::shipped).model("copilot", model_id).map(|m| m.multiplier).filter(|m| *m > 0.0) } else { None };
    let class = multiplier.map(crate::model_catalog::cost_class).and_then(CostClass::parse).unwrap_or_default();
    (class, multiplier)
}

/// Why `role` may not be served by this pair under `[routing] max_cost_class`, or `None` when it is within the cap.
pub fn over_cap(cfg: &Config, endpoint_id: &str, model_id: &str, role: &str) -> Option<String> {
    let cap = cfg.routing.max_cost_class.of(role);
    let (class, multiplier) = pair_cost(cfg, endpoint_id, model_id);
    (class > cap).then(|| format!("it costs {} ({}x), over the {role} role's cap of {} ([routing] max_cost_class; only the operator raises it, with /ratify)", class.as_str(), multiplier.unwrap_or(0.0), cap.as_str()))
}

/// Pool pairs the cost cap alone ruled out for this request (eligible in every other way): what `model.cost_capped` lists and the
/// card names. Empty when the cap excluded nothing. A harness pair counts even for a turn-by-turn caller: the engine tries the
/// harness first, so a capped one must not let the turn-by-turn fallback serve a lower tier in its place.
pub fn capped(cfg: &Config, req: &RouteRequest) -> Vec<PoolKey> {
    let any_caller = RouteRequest { turn_by_turn: false, single_call: false, ..req.clone() };
    cfg.pool_entries().into_iter().filter(|k| ineligible_before_cap(cfg, k, &any_caller).is_none() && over_cap(cfg, &k.endpoint_id, &k.model_id, &req.role).is_some()).collect()
}

/// Under `static`, a capped pair that meets the tier asked for: then no lower tier may stand in for it (`specs/056` §10.5).
pub fn capped_at_tier(cfg: &Config, req: &RouteRequest) -> Vec<PoolKey> {
    let want = rank(&req.tier);
    capped(cfg, req).into_iter().filter(|k| rank_at(cfg, k, want) >= want).collect()
}

/// For `model.cost_capped` and the card: the floor (the class floor under `discovered`, the tier asked for under `static`) and the
/// capped pairs that meet it, cheapest first.
pub fn passed_over(cfg: &Config, req: &RouteRequest) -> (String, Vec<PoolKey>) {
    let (floor, mut keys) = match (&req.assign, cfg.routing.assignment) {
        (Some(a), delphi_adapter::config::Assignment::Discovered) => (a.floor.as_str().to_string(), capped(cfg, req).into_iter().filter(|k| a.meets_floor(k)).collect()),
        _ => (req.tier.clone(), capped_at_tier(cfg, req)),
    };
    keys.sort_by(|x, y| pair_cost(cfg, &x.endpoint_id, &x.model_id).1.unwrap_or(0.0).total_cmp(&pair_cost(cfg, &y.endpoint_id, &y.model_id).1.unwrap_or(0.0)));
    (floor, keys)
}

/// `delphi doctor`'s line on the cost cap (`specs/056` §10.5): the cap, the models over it, and which models count as `standard`
/// because their carrier labels no cost class.
pub fn cost_cap_line(cfg: &Config) -> String {
    let cap = &cfg.routing.max_cost_class;
    let raised: Vec<String> = cap.roles.iter().map(|(r, c)| format!("{r} {}", c.as_str())).collect();
    let mut over = Vec::new();
    let mut unlabelled = Vec::new();
    for k in cfg.pool_entries() {
        match pair_cost(cfg, &k.endpoint_id, &k.model_id) {
            (class, Some(m)) if class > cap.default => over.push(format!("{}/{} ({}x)", k.endpoint_id, k.model_id, m)),
            (_, None) => unlabelled.push(format!("{}/{}", k.endpoint_id, k.model_id)),
            _ => {}
        }
    }
    let mut s = format!("cost cap ([routing] max_cost_class, counted only from the ratified copy): {}{}", cap.default.as_str(), if raised.is_empty() { String::new() } else { format!(", per role: {}", raised.join(", ")) });
    if !over.is_empty() {
        s.push_str(&format!("; over the cap, serving only a role raised for it: {}", over.join(", ")));
    }
    if !unlabelled.is_empty() {
        s.push_str(&format!("; counted as standard because their carrier labels no cost class: {}", unlabelled.join(", ")));
    }
    s
}

/// Why a pair can never serve this request, or `None` if it is eligible.
pub(crate) fn ineligible(cfg: &Config, key: &PoolKey, req: &RouteRequest) -> Option<String> {
    // The cost cap goes last, so a pair it names was eligible in every other way (`capped`).
    ineligible_before_cap(cfg, key, req).or_else(|| over_cap(cfg, &key.endpoint_id, &key.model_id, &req.role))
}

fn ineligible_before_cap(cfg: &Config, key: &PoolKey, req: &RouteRequest) -> Option<String> {
    let ep = cfg.endpoint(&key.endpoint_id)?;
    // The emergency model (`specs/056` §3.5) is never eligible, under either assignment, whatever the load.
    if crate::emergency::is_emergency(cfg, &key.endpoint_id, &key.model_id) {
        return Some("it is the emergency model: it only saves state when every seat is out of quota".into());
    }
    if !cfg.is_allowed(&ep.id) {
        return Some("the endpoint is not in allowed_endpoints".into());
    }
    if (req.turn_by_turn || req.single_call) && ep.path == delphi_adapter::config::AccessPath::Harness {
        // `specs/143` §2.1 item 2: a harness never serves a tool loop driven turn by turn. It may serve a single call, when the
        // bridge is on and its CLI can run one prompt with its tools off.
        if !req.single_call {
            return Some("a harness runs whole spans, not single turns".into());
        }
        if cfg.routing.single_call_harness == delphi_adapter::config::SingleCallHarness::Off {
            return Some(format!("a harness serves a single call only through the single-turn bridge, and {} is \"off\"", delphi_adapter::config::SingleCallHarness::KEY));
        }
        if let Some(why) = single_call_unable(cfg, ep) {
            return Some(format!("this harness cannot serve a single call: {why}"));
        }
    }
    if req.mutating && !ep.can_mutate() && !req.mutating_harnesses.contains(&ep.id) {
        return Some("this harness has no approval bridge, so it can only serve read-only roles".into());
    }
    let ctx = context_of(cfg, key);
    if req.min_context_tokens > 0 && ctx > 0 && ctx < req.min_context_tokens {
        return Some(format!("its context window ({} tokens) is smaller than the {} needed", ctx, req.min_context_tokens));
    }
    if !ep.is_metered_by_subscription() && !ep.is_local() && !cfg.catalog_entry(&key.model_id).is_some_and(|c| c.has_prices()) {
        return Some("it has no prices in the catalog, so a call cannot be reserved against the budget".into());
    }
    None
}

/// Resolve a request. `state` is the pool snapshot ([`crate::pool::Pool::snapshot`]).
pub fn resolve_route(cfg: &Config, state: &[Entry], now: i64, req: &RouteRequest) -> Route {
    if cfg.routing.assignment == delphi_adapter::config::Assignment::Discovered {
        if let Some(a) = &req.assign {
            return crate::assign::pick(cfg, state, now, req, a);
        }
    }
    let find = |k: &PoolKey| state.iter().find(|e| e.endpoint_id == k.endpoint_id && e.model_id == k.model_id);
    let avoided = |k: &PoolKey| req.avoid_families.iter().any(|f| f == &k.family);

    // Every pool pair, split into eligible and not.
    let mut eligible: Vec<(usize, PoolKey)> = Vec::new();
    let mut rejected: Vec<(PoolKey, String)> = Vec::new();
    for (i, k) in cfg.pool_entries().into_iter().enumerate() {
        match ineligible(cfg, &k, req) {
            Some(why) => rejected.push((k, why)),
            None => eligible.push((i, k)),
        }
    }

    // `specs/143` §2.1 item 4: under `auto` a harness serves a single call only when no other allowed endpoint is eligible for it,
    // so an install with an API endpoint behaves as it did.
    let is_harness = |k: &PoolKey| cfg.endpoint(&k.endpoint_id).is_some_and(|e| e.path == delphi_adapter::config::AccessPath::Harness);
    if req.single_call && cfg.routing.single_call_harness == delphi_adapter::config::SingleCallHarness::Auto && eligible.iter().any(|(_, k)| !is_harness(k)) {
        let (keep, bridged): (Vec<_>, Vec<_>) = eligible.into_iter().partition(|(_, k)| !is_harness(k));
        rejected.extend(bridged.into_iter().map(|(_, k)| (k, format!("another allowed endpoint serves single calls, and {} is \"auto\"", delphi_adapter::config::SingleCallHarness::KEY))));
        eligible = keep;
    }

    // Candidate order: pairs outside the avoided families first, then the preferred family, then the
    // operator's `[routing.pool]` order if there is one. Without it, the default pool is tier-major, which
    // says nothing about which endpoint to try first for one tier, so the ratified endpoint order within
    // the family decides (the order the engine walks today), then pool order.
    let explicit = cfg.routing.pool.is_some();
    let policy_index = |k: &PoolKey| if explicit { 0 } else { cfg.endpoints_for(&k.family).iter().position(|e| e.id == k.endpoint_id).unwrap_or(usize::MAX) };
    // After the preferred family the operator's failover order decides (`specs/035` D-2); an explicit pool order is the operator's word on it too.
    let failover = |k: &PoolKey| if explicit { 0 } else { cfg.failover_rank(&k.family) };
    // The pace (`specs/035` D-21) sits after the avoided families and before the preferred one. It only reorders pairs: the tier asked
    // for still decides the ideal, so a pace never lowers a request.
    let pace_rank = |k: &PoolKey| -> u8 {
        match req.pace {
            Pace::Balanced => 0,
            Pace::Sprint => find(k).is_some_and(|e| e.state != State::Available || !e.throttles.is_empty()) as u8,
            Pace::Frugal => !cfg.endpoint(&k.endpoint_id).is_some_and(|e| e.is_metered_by_subscription() || e.is_local()) as u8,
        }
    };
    // `specs/143` §2.1 item 6: between harnesses that may serve a single call, after the existing ranking (the family preference,
    // then the `[routing.pool]` order): the one with the most room left in its rolling window, then the endpoint id, so the same
    // state gives the same answer. For every other request these three are level and the order is what it was.
    let bridged = |k: &PoolKey| req.single_call && is_harness(k);
    let pool_position = |k: &PoolKey| match (&cfg.routing.pool, req.single_call) {
        (Some(order), true) => order.iter().position(|m| m == &k.model_id).unwrap_or(usize::MAX),
        _ => 0,
    };
    let room_used = |k: &PoolKey| if bridged(k) { u64::MAX - req.harness_room.iter().find(|(id, _)| id == &k.endpoint_id).map(|(_, room)| *room).unwrap_or(u64::MAX) } else { 0 };
    let bridged_id = |k: &PoolKey| if bridged(k) { k.endpoint_id.clone() } else { String::new() };
    let order = |k: &PoolKey, i: usize| (avoided(k) as u8, pace_rank(k), (req.prefer_family.as_deref() != Some(k.family.as_str())) as u8, failover(k), policy_index(k), pool_position(k), room_used(k), bridged_id(k), i);
    let mut by_preference = eligible.clone();
    by_preference.sort_by_key(|(i, k)| order(k, *i));

    // The ideal pair: the target model if one is set, otherwise the preferred pair at the wanted tier,
    // or the nearest tier when that tier is not configured.
    // A target is a preference. If nothing serves it, or every pair that does is ineligible for this request (a
    // read-only harness model as a Builder's target, an unpriced model), the role falls back to the ordinary choice
    // instead of being left with no model while other usable ones exist.
    let target = req.target.as_deref().filter(|t| !t.is_empty());
    let from_target = target.and_then(|t| by_preference.iter().map(|(_, k)| k).find(|k| k.model_id == t).cloned());
    let ideal: Option<PoolKey> = from_target.clone().or_else(|| {
        // The first pair, in preference order, at the nearest tier (`min_by_key` keeps the first minimum).
        let want = rank(&req.tier);
        by_preference.iter().map(|(_, k)| k).min_by_key(|k| ((rank_at(cfg, k, want) - want).abs(), (rank_at(cfg, k, want) < want) as i32)).cloned()
    });
    // `specs/056` §10.5: a cap only removes candidates, never lowers a request. When it alone ruled out a pair at the tier asked for
    // and no eligible pair at that tier remains, the nearest-tier fallback does not apply: the task waits, and the card says why.
    let cap_holds = !capped_at_tier(cfg, req).is_empty();
    let want = rank(&req.tier);
    if cap_holds && from_target.is_none() && !eligible.iter().any(|(_, k)| rank_at(cfg, k, want) >= want) {
        return Route::NoModel { target: None, blocked: vec![], ineligible: rejected, back_at: None };
    }
    let Some(ideal) = ideal else {
        return Route::NoModel { target: None, blocked: vec![], ineligible: rejected, back_at: None };
    };
    let homogeneous = |k: &PoolKey| !req.avoid_families.is_empty() && avoided(k);

    if matches!(availability(find(&ideal), now), Avail::Yes) {
        return Route::Target { homogeneous: homogeneous(&ideal), key: ideal };
    }

    // The ideal is not usable. Classify the usable pairs against it.
    let ideal_rank = if from_target.is_some() { rank(&ideal.tier) } else { rank_at(cfg, &ideal, rank(&req.tier)) };
    let ideal_ctx = context_of(cfg, &ideal);
    let mut blocked: Vec<Blocked> = Vec::new();
    let mut usable: Vec<PoolKey> = Vec::new();
    for (_, k) in &by_preference {
        if k == &ideal {
            continue;
        }
        match availability(find(k), now) {
            Avail::Yes => usable.push(k.clone()),
            Avail::No { why, back_at } => blocked.push(Blocked { key: k.clone(), why, back_at }),
        }
    }
    let mut ideal_why = String::new();
    let mut ideal_back_at = None;
    if let Avail::No { why, back_at } = availability(find(&ideal), now) {
        ideal_why = why.clone();
        ideal_back_at = back_at;
        blocked.insert(0, Blocked { key: ideal.clone(), why, back_at });
    }
    // A reduced model (a local one) is never a peer of one that is not, whatever tier it is mapped to (`specs/035` D-3).
    let reduced = |k: &PoolKey| cfg.is_reduced(&k.endpoint_id, &k.model_id);
    let ideal_reduced = reduced(&ideal);
    let similar = |k: &PoolKey| rank_at(cfg, k, ideal_rank) >= ideal_rank && !(ideal_ctx > 0 && context_of(cfg, k) > 0 && context_of(cfg, k) < ideal_ctx) && (ideal_reduced || !reduced(k));
    // The ladder (`specs/035` D-9). A stand-in that is no step down is silent: the closest tier first (equal before higher), and at the
    // same tier the same lineage before another, then the usual order. Only a step down (a lesser tier, a shorter window, a reduced model)
    // needs the save-point and the card, and there too the model's own lineage comes first, the most capable first, a reduced model last.
    let ideal_lineage = cfg.lineage_of(&ideal);
    let same_lineage = |k: &PoolKey| cfg.lineage_of(k) == ideal_lineage;
    let closest_similar = || usable.iter().enumerate().filter(|(_, k)| similar(k)).min_by_key(|(i, k)| (rank_at(cfg, k, ideal_rank) - ideal_rank, !same_lineage(k), *i)).map(|(_, k)| k.clone());
    let weakest_first = |scope: &dyn Fn(&PoolKey) -> bool| usable.iter().enumerate().filter(|(_, k)| scope(k)).min_by_key(|(i, k)| (reduced(k) as i32, -rank_at(cfg, k, ideal_rank), *i)).map(|(_, k)| k.clone());
    let weaker_route = |key: PoolKey| {
        let mut lost = Vec::new();
        if rank_at(cfg, &key, ideal_rank) < ideal_rank {
            lost.push(format!("tier {} instead of {}", tier_name(rank_at(cfg, &key, ideal_rank)), tier_name(ideal_rank)));
        }
        if reduced(&key) && !ideal_reduced {
            lost.push("a reduced local model (smaller, slower, less sure with tools)".to_string());
        }
        let ctx = context_of(cfg, &key);
        if ideal_ctx > 0 && ctx > 0 && ctx < ideal_ctx {
            lost.push(format!("a {}-token context instead of {}", ctx, ideal_ctx));
        }
        Route::Weaker { homogeneous: homogeneous(&key), key, why: ideal_why.clone(), back_at: ideal_back_at, target: ideal.clone(), lost }
    };
    if let Some(key) = closest_similar() {
        return Route::Similar { homogeneous: homogeneous(&key), key, why: ideal_why, target: ideal };
    }
    // Nor is a weaker pair offered in place of one the cap ruled out (§10.5 test 2): the task waits.
    if let Some(key) = weakest_first(&|k: &PoolKey| same_lineage(k)).or_else(|| weakest_first(&|_: &PoolKey| true)).filter(|_| !cap_holds) {
        return weaker_route(key);
    }
    let back_at = blocked.iter().filter_map(|b| b.back_at).min();
    Route::NoModel { target: Some(ideal), blocked, ineligible: rejected, back_at }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pool::{Entry, State};

    const NOW: i64 = 1_790_000_000;

    /// Claude on a direct API and on Bedrock (a different workhorse model), Gemini on the API, and a
    /// read-only `agy` subscription. Every API model is priced; the harness is metered by subscription.
    /// An endpoint serves its family's models unless its own `models` overrides a tier, so Bedrock also
    /// serves `opus-x` and `haiku-x`.
    const CONFIG: &str = r#"
[models.claude]
fast = "haiku-x"
workhorse = "sonnet-x"
frontier = "opus-x"
[models.gemini]
workhorse = "gem-flash"
frontier = "gem-pro"

[models.catalog."haiku-x"]
max_output_tokens = 8000
context_tokens = 200000
input_usd_per_mtok = 1.0
output_usd_per_mtok = 5.0
[models.catalog."sonnet-x"]
max_output_tokens = 64000
context_tokens = 200000
input_usd_per_mtok = 3.0
output_usd_per_mtok = 15.0
[models.catalog."bedrock-sonnet-x"]
max_output_tokens = 64000
context_tokens = 200000
input_usd_per_mtok = 3.0
output_usd_per_mtok = 15.0
[models.catalog."opus-x"]
max_output_tokens = 64000
context_tokens = 200000
input_usd_per_mtok = 15.0
output_usd_per_mtok = 75.0
[models.catalog."gem-flash"]
max_output_tokens = 64000
input_usd_per_mtok = 0.3
output_usd_per_mtok = 2.0
[models.catalog."gem-pro"]
max_output_tokens = 64000
context_tokens = 1000000
input_usd_per_mtok = 2.0
output_usd_per_mtok = 12.0

[[endpoints]]
id = "direct"
family = "claude"
path = "api"
credential = "env:K"

[[endpoints]]
id = "bedrock"
family = "claude"
path = "cloud"
platform = "bedrock"
region = "us-east-1"
credential = "aws:sso"
models = { workhorse = "bedrock-sonnet-x" }

[[endpoints]]
id = "gem"
family = "gemini"
path = "api"
credential = "env:G"

[[endpoints]]
id = "agy-sub"
family = "gemini"
path = "harness"
harness = "agy"
credential = "harness-login"
cost_model = "subscription"
models = { fast = "gem-agy", workhorse = "gem-agy", frontier = "gem-agy" }

[access]
order = { claude = ["direct", "bedrock"] }
"#;

    fn cfg() -> Config {
        Config::parse(CONFIG).unwrap()
    }

    fn req(role: &str, tier: &str) -> RouteRequest {
        RouteRequest { role: role.into(), tier: tier.into(), prefer_family: Some("claude".into()), ..Default::default() }
    }

    fn entry(endpoint_id: &str, model_id: &str, state: State, until: Option<i64>) -> Entry {
        Entry { endpoint_id: endpoint_id.into(), model_id: model_id.into(), state, since: NOW - 10, until, reason: "quota reached".into(), throttles: vec![], probe_interval_secs: 900, next_probe_at: if state == State::Exhausted && until.is_none() { Some(NOW + 600) } else { None } }
    }

    /// Every pool pair serving one of `models` is out of quota for another hour.
    fn down(c: &Config, models: &[&str]) -> Vec<Entry> {
        c.pool_entries().iter().filter(|k| models.contains(&k.model_id.as_str())).map(|k| entry(&k.endpoint_id, &k.model_id, State::Exhausted, Some(NOW + 3600))).collect()
    }

    /// Every pool pair except those serving `model` is out of quota for another hour.
    fn only(c: &Config, model: &str) -> Vec<Entry> {
        c.pool_entries().iter().filter(|k| k.model_id != model).map(|k| entry(&k.endpoint_id, &k.model_id, State::Exhausted, Some(NOW + 3600))).collect()
    }

    fn picked(r: &Route) -> String {
        r.key().map(|k| format!("{}/{}", k.endpoint_id, k.model_id)).unwrap_or_else(|| "none".into())
    }

    #[test]
    fn the_pace_reorders_providers_at_the_wanted_tier_and_never_lowers_it() {
        let c = cfg();
        let throttled = Entry { throttles: vec![NOW - 30], ..entry("direct", "sonnet-x", State::Available, None) };
        let at = |pace: Pace, state: &[Entry], tier: &str| resolve_route(&c, state, NOW, &RouteRequest { pace, ..req("builder", tier) });
        // Balanced is the usual order, throttled or not.
        assert_eq!(picked(&at(Pace::Balanced, std::slice::from_ref(&throttled), "workhorse")), "direct/sonnet-x");
        // Sprint moves off a provider that is being throttled, to the same tier elsewhere.
        assert_eq!(picked(&at(Pace::Sprint, std::slice::from_ref(&throttled), "workhorse")), "bedrock/bedrock-sonnet-x");
        assert_eq!(picked(&at(Pace::Sprint, &[], "workhorse")), "direct/sonnet-x", "nothing strained: the usual order");
        // Frugal puts the subscription provider first; the model it serves is at the wanted tier.
        let r = at(Pace::Frugal, &[], "workhorse");
        assert_eq!(picked(&r), "agy-sub/gem-agy");
        assert!(matches!(r, Route::Target { .. }), "no card, no step down: {:?}", r);
        // Whatever the pace, a model that is out is still replaced the usual way, never by a weaker one while an equal one is up.
        for pace in [Pace::Balanced, Pace::Sprint, Pace::Frugal] {
            let r = at(pace, &down(&c, &["opus-x"]), "frontier");
            assert!(!matches!(r, Route::Weaker { .. } | Route::NoModel { .. }), "{:?} {:?}", pace, r);
        }
    }

    #[test]
    fn a_pace_is_named_by_the_words_an_operator_would_try() {
        for (word, want) in [("sprint", Pace::Sprint), ("FRUGAL", Pace::Frugal), ("balanced", Pace::Balanced), ("default", Pace::Balanced), ("fast", Pace::Sprint)] {
            assert_eq!(Pace::parse(word), Some(want), "{}", word);
            assert_eq!(Pace::parse(want.as_str()), Some(want));
        }
        assert_eq!(Pace::parse("reckless"), None);
        assert_eq!(Pace::default(), Pace::Balanced);
    }

    #[test]
    fn with_nothing_wrong_the_preferred_family_serves_the_wanted_tier_in_policy_order() {
        let c = cfg();
        for (tier, want) in [("workhorse", "direct/sonnet-x"), ("frontier", "direct/opus-x"), ("fast", "direct/haiku-x")] {
            let r = resolve_route(&c, &[], NOW, &req("builder", tier));
            assert!(matches!(r, Route::Target { homogeneous: false, .. }), "{:?}", r);
            assert_eq!(picked(&r), want, "tier {}", tier);
        }
        // A preference for Gemini moves it first without changing the tier.
        let r = resolve_route(&c, &[], NOW, &RouteRequest { prefer_family: Some("gemini".into()), ..req("architect", "frontier") });
        assert_eq!(picked(&r), "gem/gem-pro");
    }

    /// An unchanged config must route as it does today: the first allowed endpoint of the role's family, in
    /// policy order, that has a model for the tier.
    #[test]
    fn it_agrees_with_the_current_endpoint_walk_for_every_family_and_tier() {
        let c = cfg();
        for family in ["claude", "gemini"] {
            for tier in ["fast", "workhorse", "frontier"] {
                let old = c.endpoints_for(family).into_iter().find_map(|ep| c.resolve_model(ep, tier).map(|m| format!("{}/{}", ep.id, m)));
                let Some(old) = old else { continue };
                let r = resolve_route(&c, &[], NOW, &RouteRequest { prefer_family: Some(family.into()), ..req("r", tier) });
                assert_eq!(picked(&r), old, "{} {}", family, tier);
            }
        }
    }

    // specs/132 §5.4 item 3, read for C4: between two endpoints of one family (an API and an agy endpoint here; `agy-sub` and
    // `copilot-gemini` alike) the pool takes the one first in config order, and the other when the first is out. The budget-fit rule
    // waits for spec 131 S2; until then config order is the rule, and this pins it.
    #[test]
    fn two_endpoints_of_one_family_are_taken_in_config_order() {
        let gemini = |c: &Config, state: &[Entry]| picked(&resolve_route(c, state, NOW, &RouteRequest { prefer_family: Some("gemini".into()), ..req("red-team", "workhorse") }));
        assert_eq!(gemini(&cfg(), &[]), "gem/gem-flash");
        let agy = "[[endpoints]]\nid = \"agy-sub\"\nfamily = \"gemini\"\npath = \"harness\"\nharness = \"agy\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\nmodels = { fast = \"gem-agy\", workhorse = \"gem-agy\", frontier = \"gem-agy\" }\n\n";
        let swapped = CONFIG.replace(agy, "").replace("[[endpoints]]\nid = \"gem\"", &format!("{agy}[[endpoints]]\nid = \"gem\""));
        assert_ne!(swapped, CONFIG);
        let c = Config::parse(&swapped).unwrap();
        assert_eq!(gemini(&c, &[]), "agy-sub/gem-agy", "the endpoint listed first serves");
        assert_eq!(gemini(&c, &[entry("agy-sub", "gem-agy", State::Exhausted, Some(NOW + 3600))]), "gem/gem-flash", "and the other when it is out");
    }

    #[test]
    fn an_exhausted_target_is_replaced_by_the_same_tier_on_another_endpoint_without_asking() {
        let c = cfg();
        let r = resolve_route(&c, &[entry("direct", "sonnet-x", State::Exhausted, Some(NOW + 3600))], NOW, &req("builder", "workhorse"));
        match &r {
            Route::Similar { key, target, .. } => assert_eq!((key.endpoint_id.as_str(), key.model_id.as_str(), target.endpoint_id.as_str()), ("bedrock", "bedrock-sonnet-x", "direct")),
            other => panic!("{:?}", other),
        }
        assert!(!r.needs_confirmation());
    }

    #[test]
    fn the_same_tier_on_another_family_beats_a_higher_tier_on_the_preferred_one() {
        let c = cfg();
        let state = down(&c, &["sonnet-x", "bedrock-sonnet-x"]);
        let r = resolve_route(&c, &state, NOW, &req("builder", "workhorse"));
        assert!(matches!(r, Route::Similar { .. }), "{:?}", r);
        assert_eq!(picked(&r), "gem/gem-flash", "equal tier first: the pricier frontier model is not used when an equal one is up");
    }

    // specs/035 D-9 (AC-9): a stand-in that is no step down is silent, any lineage, the closest tier first and the same lineage first at
    // one tier; only a step down needs the save-point and the card, and there the model's own lineage comes first.
    #[test]
    fn an_equal_tier_takes_over_silently_and_only_a_step_down_stays_in_the_family_and_needs_the_card() {
        let c = cfg();
        let r = resolve_route(&c, &down(&c, &["opus-x", "bedrock-opus-x"]), NOW, &req("architect", "frontier"));
        assert!(matches!(r, Route::Similar { .. }) && r.key().unwrap().family == "gemini" && !r.needs_confirmation(), "an equal-tier model on another provider, no question: {:?}", r);
        // The equal-tier peers gone: now it is a step down, and the family comes first: Sonnet (the most capable lesser one), with the card.
        let frontier_gone = ["opus-x", "bedrock-opus-x", "gem-pro", "gem-agy"];
        let r = resolve_route(&c, &down(&c, &frontier_gone), NOW, &req("architect", "frontier"));
        match &r {
            Route::Weaker { key, lost, .. } => assert_eq!((key.model_id.as_str(), key.family.as_str(), lost[0].as_str()), ("sonnet-x", "claude", "tier workhorse instead of frontier")),
            other => panic!("the next model down in the family, with the card: {:?}", other),
        }
        let r = resolve_route(&c, &down(&c, &["opus-x", "bedrock-opus-x", "gem-pro", "gem-agy", "sonnet-x", "bedrock-sonnet-x"]), NOW, &req("architect", "frontier"));
        assert_eq!(picked(&r), "direct/haiku-x", "then the step after that, still in the family");
        let r = resolve_route(&c, &down(&c, &["opus-x", "bedrock-opus-x", "gem-pro", "gem-agy", "sonnet-x", "bedrock-sonnet-x", "haiku-x"]), NOW, &req("architect", "frontier"));
        assert!(r.needs_confirmation() && r.key().unwrap().family == "gemini", "only when the family is gone, a lesser model elsewhere: {:?}", r);
        // At the same tier the model's own lineage is preferred: Sonnet on Bedrock before Gemini Flash when Sonnet on the API is out.
        let r = resolve_route(&c, &down(&c, &["sonnet-x"]), NOW, &req("builder", "workhorse"));
        assert_eq!(picked(&r), "bedrock/bedrock-sonnet-x");
    }

    // specs/035 AC-10 / D-10: Gemini's subscription serves Claude models from a pool of its own; they are the Claude lineage.
    #[test]
    fn a_claude_model_served_from_geminis_own_pool_counts_as_the_same_lineage() {
        let text = CONFIG
            .replace("models = { fast = \"gem-agy\", workhorse = \"gem-agy\", frontier = \"gem-agy\" }", "models = { fast = \"gem-agy\", workhorse = \"claude-via-agy\", frontier = \"gem-agy\" }")
            + "\n[models.catalog.\"claude-via-agy\"]\nmax_output_tokens = 64000\nlineage = \"claude\"\n";
        let c = Config::parse(&text).unwrap();
        assert_eq!(c.lineage_of(&c.pool_entries().into_iter().find(|k| k.model_id == "claude-via-agy").unwrap()), "claude");
        // All of Claude's own endpoints are out of Sonnet, and Opus: Claude through the Gemini pool is the next in the lineage, ahead of Gemini's own.
        let state = down(&c, &["opus-x", "bedrock-opus-x", "sonnet-x", "bedrock-sonnet-x", "haiku-x"]);
        let r = resolve_route(&c, &state, NOW, &RouteRequest { role: "red-team".into(), tier: "workhorse".into(), prefer_family: Some("claude".into()), ..Default::default() });
        assert_eq!(picked(&r), "agy-sub/claude-via-agy", "{:?}", r);
    }

    #[test]
    fn with_no_same_tier_left_a_higher_tier_is_similar_and_the_preferred_family_comes_first() {
        let c = cfg();
        let state = down(&c, &["sonnet-x", "bedrock-sonnet-x", "gem-flash", "gem-agy"]);
        let r = resolve_route(&c, &state, NOW, &req("builder", "workhorse"));
        assert!(matches!(r, Route::Similar { .. }), "{:?}", r);
        assert_eq!(picked(&r), "direct/opus-x");
    }

    #[test]
    fn only_less_capable_pairs_left_is_weaker_and_needs_the_operators_confirmation() {
        let c = cfg();
        let state = down(&c, &["opus-x", "gem-pro", "gem-agy"]);
        let r = resolve_route(&c, &state, NOW, &req("architect", "frontier"));
        match &r {
            Route::Weaker { key, target, lost, .. } => {
                assert_eq!((key.model_id.as_str(), target.model_id.as_str()), ("sonnet-x", "opus-x"), "the most capable of what is left");
                assert_eq!(lost, &vec!["tier workhorse instead of frontier".to_string()]);
            }
            other => panic!("{:?}", other),
        }
        assert!(r.needs_confirmation());
    }

    #[test]
    fn a_shorter_context_alone_makes_a_substitute_weaker() {
        let text = CONFIG.replace("[models.catalog.\"bedrock-sonnet-x\"]\nmax_output_tokens = 64000\ncontext_tokens = 200000", "[models.catalog.\"bedrock-sonnet-x\"]\nmax_output_tokens = 64000\ncontext_tokens = 128000");
        let c = Config::parse(&text).unwrap();
        let r = resolve_route(&c, &only(&c, "bedrock-sonnet-x"), NOW, &req("builder", "workhorse"));
        match &r {
            Route::Weaker { key, lost, .. } => {
                assert_eq!(key.model_id, "bedrock-sonnet-x");
                assert_eq!(lost, &vec!["a 128000-token context instead of 200000".to_string()]);
            }
            other => panic!("{:?}", other),
        }
    }

    #[test]
    fn nothing_usable_reports_who_is_blocked_and_when_the_soonest_returns() {
        let c = cfg();
        let mut state: Vec<Entry> = c.pool_entries().iter().filter(|k| k.endpoint_id != "agy-sub").map(|k| entry(&k.endpoint_id, &k.model_id, State::Exhausted, Some(NOW + 7200))).collect();
        state[2].until = Some(NOW + 600);
        let r = resolve_route(&c, &state, NOW, &RouteRequest { mutating: true, ..req("builder", "workhorse") });
        match r {
            Route::NoModel { target, blocked, ineligible, back_at } => {
                assert!(target.is_some() && blocked.len() >= 4 && back_at == Some(NOW + 600), "{:?} {:?}", blocked.len(), back_at);
                assert!(ineligible.iter().any(|(k, why)| k.endpoint_id == "agy-sub" && why.contains("read-only")), "{:?}", ineligible);
            }
            other => panic!("{:?}", other),
        }
    }

    #[test]
    fn a_read_only_harness_never_serves_a_role_that_writes_but_can_serve_one_that_reads() {
        let c = cfg();
        let state = only(&c, "gem-agy");
        let writer = resolve_route(&c, &state, NOW, &RouteRequest { mutating: true, ..req("builder", "frontier") });
        assert_eq!(picked(&writer), "none", "{:?}", writer);
        let reader = resolve_route(&c, &state, NOW, &req("red-team", "frontier"));
        assert_eq!(picked(&reader), "agy-sub/gem-agy");
    }

    #[test]
    fn a_context_requirement_excludes_small_windows_but_never_unknown_ones() {
        let c = cfg();
        let gemini = |min| RouteRequest { min_context_tokens: min, prefer_family: Some("gemini".into()), ..req("scout", "workhorse") };
        assert_eq!(picked(&resolve_route(&c, &[], NOW, &gemini(150_000))), "gem/gem-flash", "gem-flash has no stated context, so it is not ruled out");
        // Above 500K only gem-pro states a window that fits, but the unknown ones (gem-flash, gem-agy) are still allowed.
        assert_eq!(picked(&resolve_route(&c, &down(&c, &["gem-flash"]), NOW, &RouteRequest { min_context_tokens: 500_000, ..req("scout", "frontier") })), "gem/gem-pro");
        // Once the harness states a small window too, the 200K Claude models and it are all ineligible, not merely weaker.
        let text = format!("{}\n[models.catalog.\"gem-agy\"]\nmax_output_tokens = 64000\ncontext_tokens = 100000\n", CONFIG);
        let small = Config::parse(&text).unwrap();
        match resolve_route(&small, &down(&small, &["gem-pro", "gem-flash"]), NOW, &RouteRequest { min_context_tokens: 500_000, ..req("scout", "workhorse") }) {
            Route::NoModel { ineligible, .. } => {
                assert!(ineligible.iter().any(|(k, why)| k.model_id == "sonnet-x" && why.contains("smaller than")), "{:?}", ineligible);
                assert!(ineligible.iter().any(|(k, why)| k.model_id == "gem-agy" && why.contains("100000")), "{:?}", ineligible);
            }
            other => panic!("{:?}", other),
        }
    }

    #[test]
    fn a_priced_catalog_entry_is_required_except_for_a_subscription() {
        let text = CONFIG.replace("input_usd_per_mtok = 2.0\noutput_usd_per_mtok = 12.0", "");
        let c = Config::parse(&text).unwrap();
        let r = resolve_route(&c, &[], NOW, &RouteRequest { prefer_family: Some("gemini".into()), ..req("red-team", "frontier") });
        assert_eq!(picked(&r), "agy-sub/gem-agy", "gem-pro has no price, so it is never chosen; the subscription needs none");
        match resolve_route(&c, &down(&c, &["gem-agy", "opus-x"]), NOW, &RouteRequest { prefer_family: Some("gemini".into()), ..req("red-team", "frontier") }) {
            Route::NoModel { ineligible, .. } => assert!(ineligible.iter().any(|(k, why)| k.model_id == "gem-pro" && why.contains("no prices")), "{:?}", ineligible),
            Route::Weaker { key, .. } | Route::Similar { key, .. } | Route::Target { key, .. } => assert_ne!(key.model_id, "gem-pro"),
        }
    }

    /// The test config plus a local Ollama endpoint, mapped (as `delphi setup` writes it) to all three tiers, and an `[access]` tail.
    fn with_local(catalog_extra: &str, access: &str) -> Config {
        let local = format!("[models.catalog.\"qwen\"]\nmax_output_tokens = 8192\n{}\n[[endpoints]]\nid=\"ollama\"\nfamily=\"local\"\npath=\"gateway-compat\"\nbase_url=\"http://localhost:11434\"\ncredential=\"none\"\ncost_model=\"local\"\nmodels={{fast=\"qwen\",workhorse=\"qwen\",frontier=\"qwen\"}}\n[access]\norder = {{ claude = [\"direct\", \"bedrock\"] }}\n{}\n", catalog_extra, access);
        Config::parse(&CONFIG.replace("[access]\norder = { claude = [\"direct\", \"bedrock\"] }", &local)).unwrap()
    }

    const ALL_CLOUD: [&str; 8] = ["haiku-x", "sonnet-x", "opus-x", "bedrock-sonnet-x", "gem-flash", "gem-pro", "gem-agy", "bedrock-opus-x"];

    // specs/035 AC-1: a local model mapped to the frontier tier is still not a peer of Opus; it is weaker, and the card is for that.
    #[test]
    fn a_local_model_is_never_a_peer_of_a_cloud_one_whatever_tier_it_is_mapped_to() {
        let c = with_local("", "");
        let r = resolve_route(&c, &down(&c, &ALL_CLOUD), NOW, &req("architect", "frontier"));
        match &r {
            Route::Weaker { key, lost, .. } => {
                assert_eq!(key.endpoint_id, "ollama");
                assert!(lost.iter().any(|l| l.contains("reduced")), "{:?}", lost);
            }
            other => panic!("a local model must not stand in silently for a frontier one: {:?}", other),
        }
        assert!(r.needs_confirmation());
        // AC-5: a peer on another family still takes over without a card, and is preferred to the local model.
        let claude_gone = ["opus-x", "bedrock-opus-x", "sonnet-x", "bedrock-sonnet-x", "haiku-x"];
        let r = resolve_route(&c, &down(&c, &claude_gone), NOW, &req("architect", "frontier"));
        assert!(matches!(r, Route::Similar { .. }), "{:?}", r);
        assert_eq!(r.key().unwrap().family, "gemini", "a Gemini peer, not the local model: {}", picked(&r));
        // Among the weaker ones a smaller cloud model is chosen before a reduced local one.
        let r = resolve_route(&c, &down(&c, &["opus-x", "bedrock-opus-x", "gem-pro", "gem-agy", "sonnet-x", "bedrock-sonnet-x", "haiku-x"]), NOW, &req("architect", "frontier"));
        assert!(r.needs_confirmation() && picked(&r) != "ollama/qwen", "{}", picked(&r));
        // With only the local model configured it is simply the model.
        let only_local = Config::parse("[[endpoints]]\nid=\"ollama\"\nfamily=\"local\"\npath=\"gateway-compat\"\nbase_url=\"http://localhost:11434\"\ncredential=\"none\"\ncost_model=\"local\"\nmodels={fast=\"qwen\",workhorse=\"qwen\",frontier=\"qwen\"}\n[models.catalog.\"qwen\"]\nmax_output_tokens = 8192\n").unwrap();
        assert!(matches!(resolve_route(&only_local, &[], NOW, &req("architect", "frontier")), Route::Target { .. }));
    }

    // specs/035 D-3: the catalog can overrule the default either way.
    #[test]
    fn the_catalog_can_say_a_local_model_is_as_good_or_a_cloud_model_is_not() {
        let good_local = with_local("reduced = false", "");
        let r = resolve_route(&good_local, &down(&good_local, &ALL_CLOUD[..]), NOW, &req("architect", "frontier"));
        assert!(matches!(r, Route::Similar { .. }) && picked(&r) == "ollama/qwen", "{:?}", r);
        let text = CONFIG.replace("[models.catalog.\"gem-pro\"]\n", "[models.catalog.\"gem-pro\"]\nreduced = true\n");
        let weak_gem = Config::parse(&text).unwrap();
        let r = resolve_route(&weak_gem, &down(&weak_gem, &["opus-x", "bedrock-opus-x", "gem-agy", "sonnet-x", "bedrock-sonnet-x", "haiku-x", "gem-flash"]), NOW, &req("architect", "frontier"));
        assert!(r.needs_confirmation() && picked(&r) == "gem/gem-pro", "a model marked reduced is weaker than Opus: {:?}", r);
    }

    // specs/035 AC-3: the order after the primary is the operator's.
    #[test]
    fn the_failover_order_decides_which_peer_stands_in_first() {
        // Both the local model (marked as good as the rest) and Gemini are peers of Opus.
        let default = with_local("reduced = false", "");
        let r = resolve_route(&default, &down(&default, &["opus-x", "bedrock-opus-x", "gem-agy", "sonnet-x", "bedrock-sonnet-x", "haiku-x"]), NOW, &req("architect", "frontier"));
        assert_eq!(picked(&r), "gem/gem-pro", "by default local comes last");
        let local_first = with_local("reduced = false", "failover = [\"local\", \"gemini\"]");
        let r = resolve_route(&local_first, &down(&local_first, &["opus-x", "bedrock-opus-x", "gem-agy", "sonnet-x", "bedrock-sonnet-x", "haiku-x"]), NOW, &req("architect", "frontier"));
        assert_eq!(picked(&r), "ollama/qwen", "the operator put local first");
        assert_eq!(local_first.failover_rank("local"), 0);
        assert!(default.failover_rank("gemini") < default.failover_rank("local"));
    }

    // specs/035 AC-2: Claude is the default where it is configured and nowhere else.
    #[test]
    fn the_primary_family_is_claude_where_there_is_one_and_the_first_family_otherwise() {
        assert_eq!(cfg().primary_family(), "claude");
        assert_eq!(cfg().family_for_role("architect"), "claude");
        let gemini_only = Config::parse(&CONFIG.replace("[access]\norder = { claude = [\"direct\", \"bedrock\"] }", "[access]\nallowed_endpoints = [\"gem\", \"agy-sub\"]")).unwrap();
        assert_eq!(gemini_only.primary_family(), "gemini");
        assert_eq!(gemini_only.family_for_role("builder"), "gemini");
        let chosen = Config::parse(&CONFIG.replace("[access]\norder", "[access]\nprimary = \"gemini\"\nrole_family = { builder = \"claude\" }\norder")).unwrap();
        assert_eq!((chosen.family_for_role("architect"), chosen.family_for_role("builder")), ("gemini", "claude"));
    }

    #[test]
    fn the_failover_keys_are_checked_like_role_family() {
        let bad = |access: &str| Config::parse(&CONFIG.replace("[access]\n", &format!("[access]\n{}\n", access))).unwrap_err().join("\n");
        assert!(bad("primary = \"gpt\"").contains("unknown family `gpt`"));
        assert!(bad("failover = [\"gemini\", \"local\"]").contains("no allowed endpoint serves that family"));
        assert!(bad("on_weaker = \"sometimes\"").contains("on_weaker") || bad("on_weaker = \"sometimes\"").contains("sometimes"));
    }

    // A live run caught this: `delphi setup` writes a `cost_model = "local"` endpoint with no prices, the config check accepts it
    // ("a free local model needs no prices"), and the router refused it, so the Ollama fallback could never serve a call.
    #[test]
    fn a_free_local_model_is_chosen_without_prices_but_a_priceless_remote_one_is_not() {
        let local = "[[endpoints]]\nid=\"ollama\"\nfamily=\"local\"\npath=\"gateway-compat\"\nbase_url=\"http://localhost:11434\"\ncredential=\"none\"\ncost_model=\"local\"\n[endpoints.models]\nworkhorse=\"qwen3:8b\"\n[models.catalog.\"qwen3:8b\"]\nmax_output_tokens = 8192\n[access]\nrole_family = { scribe = \"local\" }\nallowed_endpoints = [\"ollama\"]\n";
        let c = Config::parse(local).unwrap();
        assert_eq!(picked(&resolve_route(&c, &[], NOW, &req("scribe", "workhorse"))), "ollama/qwen3:8b");
        let remote = Config::parse(&local.replace("cost_model=\"local\"\n", "").replace("credential=\"none\"", "credential=\"env:K\"").replace("http://localhost:11434", "https://gw.example.com")).unwrap();
        match resolve_route(&remote, &[], NOW, &req("scribe", "workhorse")) {
            Route::NoModel { ineligible, .. } => assert!(ineligible.iter().any(|(_, why)| why.contains("no prices")), "{:?}", ineligible),
            other => panic!("a remote model with no prices must not be chosen: {:?}", other),
        }
    }

    #[test]
    fn a_critic_avoids_the_authors_family_when_it_can_and_says_so_when_it_cannot() {
        let c = cfg();
        let r = resolve_route(&c, &[], NOW, &RouteRequest { avoid_families: vec!["claude".into()], ..req("red-team", "frontier") });
        assert_eq!((picked(&r), r.homogeneous()), ("gem/gem-pro".to_string(), false), "Gemini is chosen even though Claude is the usual family");
        let state: Vec<Entry> = c.pool_entries().iter().filter(|k| k.family == "gemini").map(|k| entry(&k.endpoint_id, &k.model_id, State::Exhausted, Some(NOW + 3600))).collect();
        let r = resolve_route(&c, &state, NOW, &RouteRequest { avoid_families: vec!["claude".into()], ..req("red-team", "frontier") });
        assert_eq!(picked(&r), "direct/opus-x");
        assert!(r.homogeneous(), "no other family is usable, so the pass is homogeneous rather than blocked");
    }

    #[test]
    fn an_explicit_target_wins_and_a_missing_target_falls_back_in_the_same_way() {
        let c = cfg();
        let r = resolve_route(&c, &[], NOW, &RouteRequest { target: Some("gem-pro".into()), ..req("red-team", "workhorse") });
        assert_eq!(picked(&r), "gem/gem-pro", "the target overrides the role's tier and family");
        // gem-pro has a 1M window; of the replacements only the harness (window unknown) is not known to be shorter.
        let r = resolve_route(&c, &down(&c, &["gem-pro"]), NOW, &RouteRequest { target: Some("gem-pro".into()), ..req("red-team", "workhorse") });
        match &r {
            Route::Similar { key, target, .. } => assert_eq!((target.model_id.as_str(), key.model_id.as_str()), ("gem-pro", "gem-agy")),
            other => panic!("{:?}", other),
        }
        // With the harness down too, the 200K Claude models are the same tier but a shorter window: weaker.
        let r = resolve_route(&c, &down(&c, &["gem-pro", "gem-agy"]), NOW, &RouteRequest { target: Some("gem-pro".into()), ..req("red-team", "workhorse") });
        match &r {
            Route::Weaker { key, lost, .. } => assert!(key.model_id == "gem-flash" && lost[0].contains("tier workhorse instead of frontier"), "the target's own family, one model down: {:?}", r),
            other => panic!("{:?}", other),
        }
        // A target nobody serves is a preference nothing can meet: the role gets its ordinary choice (config validation rejects it earlier).
        let r = resolve_route(&c, &[], NOW, &RouteRequest { target: Some("nope".into()), ..req("red-team", "workhorse") });
        assert_eq!(picked(&r), "direct/sonnet-x", "{:?}", r);
    }

    #[test]
    fn a_route_with_nothing_to_try_is_never_explained_with_an_empty_string() {
        let none = Route::NoModel { target: None, blocked: vec![], ineligible: vec![], back_at: None };
        assert!(none.explain(NOW).contains("no configured model can serve this request"), "{}", none.explain(NOW));
    }

    #[test]
    fn a_target_that_cannot_serve_this_request_falls_back_instead_of_leaving_the_role_with_no_model() {
        let c = cfg();
        // `gem-agy` is the read-only subscription's model: it can never run a Builder.
        let r = resolve_route(&c, &[], NOW, &RouteRequest { target: Some("gem-agy".into()), mutating: true, ..req("builder", "workhorse") });
        assert_eq!(picked(&r), "direct/sonnet-x", "the Builder keeps working on an eligible model: {:?}", r);
        // The same target is used as asked by a role that can use it.
        let r = resolve_route(&c, &[], NOW, &RouteRequest { target: Some("gem-agy".into()), ..req("red-team", "workhorse") });
        assert_eq!(picked(&r), "agy-sub/gem-agy");
        // And an unpriced API model as the target is ignored the same way.
        let unpriced = Config::parse(&CONFIG.replace("input_usd_per_mtok = 2.0\noutput_usd_per_mtok = 12.0", "")).unwrap();
        let r = resolve_route(&unpriced, &[], NOW, &RouteRequest { target: Some("gem-pro".into()), ..req("architect", "frontier") });
        assert!(r.key().is_some_and(|k| k.model_id != "gem-pro"), "{:?}", r);
    }

    #[test]
    fn cooldowns_and_resets_expire_as_the_clock_moves() {
        let c = cfg();
        let state = [entry("direct", "sonnet-x", State::CoolingDown, Some(NOW + 60)), entry("bedrock", "bedrock-sonnet-x", State::Exhausted, Some(NOW + 60))];
        assert_eq!(picked(&resolve_route(&c, &state, NOW, &req("builder", "workhorse"))), "gem/gem-flash", "both Claude workhorse pairs are down: an equal tier elsewhere");
        assert_eq!(picked(&resolve_route(&c, &state, NOW + 61, &req("builder", "workhorse"))), "direct/sonnet-x", "after the wait the target is back");
        let probing = [entry("direct", "sonnet-x", State::Exhausted, None)];
        assert!(matches!(resolve_route(&c, &probing, NOW + 100_000, &req("builder", "workhorse")), Route::Similar { .. }), "no known reset: it stays down until a probe clears it");
    }

    #[test]
    fn an_explicit_pool_order_overrides_the_endpoint_policy_order_within_a_tier() {
        // By policy `direct` comes before `bedrock`; the operator's pool order puts Bedrock's model first.
        let text = format!("{}\n[routing.pool]\norder = [\"bedrock-sonnet-x\", \"sonnet-x\"]\n", CONFIG);
        let c = Config::parse(&text).unwrap();
        assert_eq!(picked(&resolve_route(&c, &[], NOW, &req("builder", "workhorse"))), "bedrock/bedrock-sonnet-x");
        assert_eq!(picked(&resolve_route(&cfg(), &[], NOW, &req("builder", "workhorse"))), "direct/sonnet-x", "without a pool order, policy order decides");
    }

    /// Two Copilot seats (`specs/056` §10.5): the Claude one's frontier model is listed at 15x (premium), the rest at 1x; `routing` is
    /// appended. Only Copilot labels a cost class, so the API endpoint of [`CONFIG`] counts as `standard`.
    fn copilot(gemini: bool, routing: &str) -> Config {
        let claude = "[[endpoints]]\nid = \"cp-claude\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"copilot\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\nmodels = { fast = \"claude-haiku-5.5\", workhorse = \"claude-sonnet-5.5\", frontier = \"claude-opus-5.5\" }\n";
        let gem = "[[endpoints]]\nid = \"cp-gemini\"\nfamily = \"gemini\"\npath = \"harness\"\nharness = \"copilot\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\nmodels = { fast = \"gemini-4-neon\", workhorse = \"gemini-4-neon\", frontier = \"gemini-4-argon\" }\n";
        Config::parse(&format!("{claude}{}{routing}", if gemini { gem } else { "" })).unwrap()
    }

    fn discovered(c: &Config, role: &str, floor: Option<crate::models::Class>) -> crate::assign::Assign {
        let rules = crate::models::ClassRules::shipped();
        let mut list = crate::models::discover(c, None, NOW);
        crate::models::classify(&rules, &mut list);
        let mut a = crate::assign::Assign::build(&rules, role, &list, 8);
        if let Some(f) = floor {
            a.floor = f;
        }
        a
    }

    // specs/056 §10.5 test 1: two members meet the floor, one premium and one standard: the standard one serves under both assignments,
    // and the premium one is what `model.cost_capped` lists as passed over.
    #[test]
    fn a_cost_cap_passes_over_a_premium_member_when_a_standard_one_meets_the_floor() {
        for routing in ["", "[routing]\nmax_cost_class = \"standard\"\n"] {
            let c = copilot(true, routing);
            let r = RouteRequest { role: "architect".into(), tier: "frontier".into(), prefer_family: Some("claude".into()), ..Default::default() };
            assert_eq!(picked(&resolve_route(&c, &[], NOW, &r)), "cp-gemini/gemini-4-argon", "static, cap {routing:?}");
            let (floor, over) = passed_over(&c, &r);
            assert_eq!((floor.as_str(), over.iter().map(|k| k.model_id.as_str()).collect::<Vec<_>>()), ("frontier", vec!["claude-opus-5.5"]));
            let d = copilot(true, &format!("{routing}{}assignment = \"discovered\"\n", if routing.is_empty() { "[routing]\n" } else { "" }));
            let dr = RouteRequest { assign: Some(discovered(&d, "architect", None)), ..r.clone() };
            assert_eq!(picked(&resolve_route(&d, &[], NOW, &dr)), "cp-gemini/gemini-4-argon", "discovered");
            assert!(passed_over(&d, &dr).1.iter().any(|k| k.model_id == "claude-opus-5.5"));
        }
        // Without the cap in the way (no Copilot premium member), nothing is passed over.
        assert!(passed_over(&cfg(), &req("architect", "frontier")).1.is_empty());
    }

    // specs/056 §10.5 test 2: the only floor-meeting member is premium and a standard one sits a tier (or class) below: the route is
    // `NoModel` under both assignments, never the lower member, and the reason names the cap.
    #[test]
    fn a_cost_cap_never_lets_a_lower_tier_or_class_stand_in() {
        let c = copilot(false, "");
        let r = RouteRequest { role: "architect".into(), tier: "frontier".into(), ..Default::default() };
        for turn_by_turn in [false, true] {
            match resolve_route(&c, &[], NOW, &RouteRequest { turn_by_turn, ..r.clone() }) {
                Route::NoModel { ineligible, .. } => assert!(turn_by_turn || ineligible.iter().any(|(k, why)| k.model_id == "claude-opus-5.5" && why.contains("over the architect role's cap of standard")), "{ineligible:?}"),
                other => panic!("the lower tier must not serve: {other:?}"),
            }
        }
        // The same when the frontier model is merely out and the cap rules out nothing else: the usual card for a weaker model stays.
        let blocked = [entry("cp-claude", "claude-opus-5.5", State::Exhausted, Some(NOW + 3600))];
        let open = copilot(false, "[routing]\nmax_cost_class = \"premium\"\n");
        assert!(resolve_route(&open, &blocked, NOW, &r).needs_confirmation());
        let mut d = copilot(false, "[routing]\nassignment = \"discovered\"\n");
        let dr = RouteRequest { assign: Some(discovered(&d, "architect", Some(crate::models::Class::Deep))), ..r.clone() };
        assert!(matches!(resolve_route(&d, &[], NOW, &dr), Route::NoModel { .. }), "discovered waits too");
        d.routing.max_cost_class.default = CostClass::Premium;
        assert_eq!(picked(&resolve_route(&d, &[], NOW, &dr)), "cp-claude/claude-opus-5.5", "once the operator raises the cap");
    }

    // specs/056 §10.5 tests 5, 6 and 8: absent is `standard`; a carrier with no label counts as `standard`; a per-role cap admits a premium
    // model for that role only.
    #[test]
    fn the_cap_is_standard_when_absent_unlabelled_carriers_are_standard_and_a_role_can_be_raised_alone() {
        let c = cfg();
        for k in c.pool_entries() {
            assert_eq!(pair_cost(&c, &k.endpoint_id, &k.model_id), (CostClass::Standard, None), "{k:?}");
        }
        assert_eq!(pair_cost(&copilot(false, ""), "cp-claude", "claude-opus-5.5"), (CostClass::Premium, Some(15.0)));
        // The doctor line says which models were counted as `standard` for want of a label, and which are over the cap.
        let line = cost_cap_line(&c);
        assert!(line.contains(": standard; counted as standard because their carrier labels no cost class: ") && line.contains("direct/haiku-x"), "{line}");
        assert!(cost_cap_line(&copilot(false, "")).contains("over the cap, serving only a role raised for it: cp-claude/claude-opus-5.5 (15x)"));
        let per_role = copilot(false, "[routing]\nmax_cost_class = { default = \"standard\", architect = \"premium\" }\n");
        let at = |role: &str| picked(&resolve_route(&per_role, &[], NOW, &RouteRequest { role: role.into(), tier: "frontier".into(), ..Default::default() }));
        assert_eq!((at("architect").as_str(), at("strategist").as_str()), ("cp-claude/claude-opus-5.5", "none"));
    }

    #[test]
    fn endpoints_outside_the_pin_never_appear() {
        let text = CONFIG.replace("[access]\norder = { claude = [\"direct\", \"bedrock\"] }", "[access]\norder = { claude = [\"bedrock\"] }\nallowed_endpoints = [\"bedrock\", \"gem\"]");
        let c = Config::parse(&text).unwrap();
        for tier in ["fast", "workhorse", "frontier"] {
            for state in [vec![], down(&c, &["bedrock-sonnet-x", "opus-x", "haiku-x"])] {
                let r = resolve_route(&c, &state, NOW, &req("builder", tier));
                assert!(r.key().is_none_or(|k| k.endpoint_id != "direct" && k.endpoint_id != "agy-sub"), "{} {:?}", tier, r);
            }
        }
    }

    // ---- `specs/143` §2.1: a harness may serve a single call ----

    const CLAUDE_SUB: &str = "\n[[endpoints]]\nid = \"claude-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n";

    /// The bridge's token, named (a reference; routing never reads the token).
    const TOKEN: &str = "[bridge.claude]\ncredential = \"keychain:bridge-claude\"\n";

    /// [`CONFIG`] with a `claude` harness added, the endpoints of `allowed` allowed, the bridge's token named, and `extra` at the end.
    fn bridged(allowed: &[&str], extra: &str) -> Config {
        let (head, _) = CONFIG.split_once("[access]").unwrap();
        let allowed = allowed.iter().map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(", ");
        Config::parse(&format!("{head}{CLAUDE_SUB}\n[access]\nallowed_endpoints = [{allowed}]\n{TOKEN}{extra}")).unwrap()
    }

    fn single(role: &str, tier: &str) -> RouteRequest {
        RouteRequest { turn_by_turn: true, single_call: true, ..req(role, tier) }
    }

    fn why_not(r: &Route, endpoint: &str) -> String {
        match r {
            Route::NoModel { ineligible, .. } => ineligible.iter().filter(|(k, _)| k.endpoint_id == endpoint).map(|(_, why)| why.clone()).next().unwrap_or_default(),
            other => panic!("expected no model, got {other:?}"),
        }
    }

    // AC-1: with only a `claude` harness allowed and `auto`, a single call resolves to it; a turn-by-turn request that is not a
    // single call is refused with today's reason; with `off` both are refused; an `agy` harness is never chosen for a single call.
    #[test]
    fn a_single_call_goes_to_an_allowed_claude_harness_under_auto_and_never_to_agy() {
        let c = bridged(&["claude-sub"], "");
        assert_eq!(c.routing.single_call_harness, delphi_adapter::config::SingleCallHarness::Auto);
        match resolve_route(&c, &[], NOW, &single("writer", "workhorse")) {
            Route::Target { key, .. } => assert_eq!(key.endpoint_id, "claude-sub"),
            other => panic!("{other:?}"),
        }
        let looped = resolve_route(&c, &[], NOW, &RouteRequest { turn_by_turn: true, ..req("writer", "workhorse") });
        assert_eq!(why_not(&looped, "claude-sub"), "a harness runs whole spans, not single turns");

        let off = bridged(&["claude-sub"], "[routing]\nsingle_call_harness = \"off\"\n");
        assert!(why_not(&resolve_route(&off, &[], NOW, &single("writer", "workhorse")), "claude-sub").contains("[routing] single_call_harness is \"off\""));
        assert_eq!(why_not(&resolve_route(&off, &[], NOW, &RouteRequest { turn_by_turn: true, ..req("writer", "workhorse") }), "claude-sub"), "a harness runs whole spans, not single turns");
        assert!(single_call_switched_off(&off) && !single_call_switched_off(&c));

        // §2.9 item 4: with no token named, the CLI is not eligible, under `auto` and under `on`, and the key is not the cause.
        for mode in ["auto", "on", "off"] {
            let (head, _) = CONFIG.split_once("[access]").unwrap();
            let bare = Config::parse(&format!("{head}{CLAUDE_SUB}\n[access]\nallowed_endpoints = [\"claude-sub\"]\n[routing]\nsingle_call_harness = \"{mode}\"\n")).unwrap();
            let r = resolve_route(&bare, &[], NOW, &single("writer", "workhorse"));
            assert!(r.key().is_none() && !single_call_switched_off(&bare), "{mode}: {r:?}");
            if mode != "off" {
                assert!(why_not(&r, "claude-sub").contains("no subscription token is named for it ([bridge.claude] credential)"), "{mode}: {r:?}");
            }
        }

        for mode in ["auto", "on"] {
            let agy = bridged(&["agy-sub"], &format!("[routing]\nsingle_call_harness = \"{mode}\"\n"));
            let r = resolve_route(&agy, &[], NOW, &RouteRequest { prefer_family: Some("gemini".into()), ..single("writer", "workhorse") });
            assert!(why_not(&r, "agy-sub").contains("its tools cannot be turned off"), "{mode}: {r:?}");
        }
        assert!(!single_call_switched_off(&bridged(&["agy-sub"], "[routing]\nsingle_call_harness = \"off\"\n")), "no harness could have served, so the key is not the cause");
    }

    // The fitness function "a harness never serves a tool loop": whatever the key says, a turn-by-turn request that is not a single
    // call never resolves to a harness, and the probe table admits `claude` alone.
    #[test]
    fn a_harness_is_refused_turn_by_turn_unless_single_call() {
        for mode in ["auto", "on", "off"] {
            let c = bridged(&["claude-sub", "agy-sub"], &format!("[routing]\nsingle_call_harness = \"{mode}\"\n"));
            for tier in ["fast", "workhorse", "frontier"] {
                let r = resolve_route(&c, &[], NOW, &RouteRequest { turn_by_turn: true, ..req("builder", tier) });
                assert!(r.key().is_none(), "{mode} {tier}: {r:?}");
                let r = resolve_route(&c, &[], NOW, &single("writer", tier));
                assert_eq!(r.key().map(|k| k.endpoint_id.as_str()), (mode != "off").then_some("claude-sub"), "{mode} {tier}");
            }
        }
        assert_eq!((single_call_cli("claude"), single_call_cli("agy").is_err(), single_call_cli("codex").is_err(), single_call_cli("copilot"), single_call_cli("other").is_err()), (Ok(()), true, true, Ok(()), true));
    }

    // AC-10 in routing: a `copilot` harness serves a single call only with its token named **and** its probe passed; a `codex`
    // harness never does, whatever is named for it. Either way the reason is said.
    #[test]
    fn copilot_serves_a_single_call_only_after_its_probe_and_codex_never() {
        let copilot = "\n[[endpoints]]\nid = \"copilot-claude\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"copilot\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n[[endpoints]]\nid = \"codex-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"codex\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n";
        let (head, _) = CONFIG.split_once("[access]").unwrap();
        let with = |bridge: &str| Config::parse(&format!("{head}{copilot}\n[access]\nallowed_endpoints = [\"copilot-claude\", \"codex-sub\"]\n{bridge}")).unwrap();
        let none = with("");
        let r = resolve_route(&none, &[], NOW, &single("writer", "workhorse"));
        assert!(why_not(&r, "copilot-claude").contains("[bridge.copilot] credential"), "{r:?}");
        assert!(why_not(&r, "codex-sub").contains("not eligible by design"), "{r:?}");
        let unprobed = with("[bridge.copilot]\ncredential = \"keychain:bridge-copilot\"\n");
        let r = resolve_route(&unprobed, &[], NOW, &single("writer", "workhorse"));
        assert!(why_not(&r, "copilot-claude").contains("has not passed its probe"), "{r:?}");
        let probed = with("[bridge.copilot]\ncredential = \"keychain:bridge-copilot\"\nprobed = \"0123456789abcdef\"\n");
        let r = resolve_route(&probed, &[], NOW, &single("writer", "workhorse"));
        assert_eq!(r.key().map(|k| k.endpoint_id.as_str()), Some("copilot-claude"), "{r:?}");
        // A tool loop is still never a harness's, probed or not.
        assert!(resolve_route(&probed, &[], NOW, &RouteRequest { turn_by_turn: true, ..req("builder", "workhorse") }).key().is_none());
    }

    // AC-2: with a harness and an API endpoint both allowed and `auto`, a single call goes to the API endpoint, also when that
    // endpoint is cooling down (eligible is not the same as usable now); with `on` the existing ranking chooses.
    #[test]
    fn under_auto_an_api_endpoint_takes_the_single_call_and_under_on_the_ranking_decides() {
        let auto = bridged(&["direct", "claude-sub"], "");
        let r = resolve_route(&auto, &[], NOW, &single("writer", "workhorse"));
        assert_eq!(r.key().map(|k| k.endpoint_id.as_str()), Some("direct"));
        let cooling = down(&auto, &["sonnet-x", "haiku-x", "opus-x"]);
        let r = resolve_route(&auto, &cooling, NOW, &single("writer", "workhorse"));
        assert!(r.key().is_none_or(|k| k.endpoint_id != "claude-sub"), "the harness does not stand in under auto: {r:?}");

        // `on`: the ratified endpoint order within the family is the existing ranking, so it decides either way.
        let api_first = bridged(&["direct", "claude-sub"], "[routing]\nsingle_call_harness = \"on\"\n");
        assert_eq!(resolve_route(&api_first, &[], NOW, &single("writer", "workhorse")).key().map(|k| k.endpoint_id.as_str()), Some("direct"));
        let harness_first = Config::parse(&CONFIG.replace("[access]\norder = { claude = [\"direct\", \"bedrock\"] }", &format!("{CLAUDE_SUB}\n[routing]\nsingle_call_harness = \"on\"\n[access]\norder = {{ claude = [\"claude-sub\", \"direct\"] }}\nallowed_endpoints = [\"direct\", \"claude-sub\"]\n{TOKEN}"))).unwrap();
        assert_eq!(resolve_route(&harness_first, &[], NOW, &single("writer", "workhorse")).key().map(|k| k.endpoint_id.as_str()), Some("claude-sub"));
        // A request that is not a single call is routed as it always was, whatever the key says.
        assert_eq!(resolve_route(&harness_first, &[], NOW, &RouteRequest { turn_by_turn: true, ..req("writer", "workhorse") }).key().map(|k| k.endpoint_id.as_str()), Some("direct"));
    }

    // The bridge uses only allowed endpoints: a harness outside `allowed_endpoints` never serves a single call.
    #[test]
    fn a_harness_that_is_not_allowed_never_serves_a_single_call() {
        for mode in ["auto", "on"] {
            let c = bridged(&["agy-sub"], &format!("[routing]\nsingle_call_harness = \"{mode}\"\n"));
            let r = resolve_route(&c, &[], NOW, &single("writer", "workhorse"));
            // An endpoint outside the pin is not even in the pool, so it is neither chosen nor listed.
            assert!(r.key().is_none() && why_not(&r, "claude-sub").is_empty() && !c.pool_entries().iter().any(|k| k.endpoint_id == "claude-sub"), "{mode}: {r:?}");
        }
    }

    // AC-18 and §2.1 item 6: between harnesses the existing ranking leaves level, the one with more room in its window serves,
    // and the endpoint id breaks a tie; the existing ranking still comes first.
    #[test]
    fn between_level_harnesses_the_one_with_more_room_serves_and_the_id_breaks_a_tie() {
        let two = |extra: &str| {
            let second = CLAUDE_SUB.replace("claude-sub", "claude-alt");
            let (head, _) = CONFIG.split_once("[access]").unwrap();
            Config::parse(&format!("{head}{CLAUDE_SUB}{second}\n[access]\nallowed_endpoints = [\"claude-sub\", \"claude-alt\"]\n{TOKEN}{extra}")).unwrap()
        };
        let pick = |c: &Config, room: &[(&str, u64)]| {
            let r = RouteRequest { harness_room: room.iter().map(|(id, n)| (id.to_string(), *n)).collect(), ..single("writer", "workhorse") };
            resolve_route(c, &[], NOW, &r).key().map(|k| k.endpoint_id.clone()).unwrap()
        };
        // An explicit pool order ranks models, not endpoints, so the two harnesses are level on it.
        let level = two("[routing.pool]\norder = [\"sonnet-x\", \"haiku-x\", \"opus-x\"]\n");
        assert_eq!(pick(&level, &[("claude-sub", 5), ("claude-alt", 20)]), "claude-alt", "more room");
        assert_eq!(pick(&level, &[("claude-sub", 20), ("claude-alt", 5)]), "claude-sub");
        assert_eq!(pick(&level, &[("claude-sub", 7), ("claude-alt", 7)]), "claude-alt", "a tie: the endpoint id");
        assert_eq!(pick(&level, &[]), "claude-alt", "nothing known: both have their whole window");
        // Without a pool order the ratified endpoint order of the family is the existing ranking, and it comes before the room.
        let ordered = two("");
        assert_eq!(pick(&ordered, &[("claude-sub", 1), ("claude-alt", 99)]), "claude-sub");
    }
}
