//! `delphi forge ...` (spec 135): slice claims (F0), the finisher (F1) and the heavy-work register (A5-H1, `forge_heavy.rs`) and
//! `forge status` (A5-V1, `forge_status.rs`), the build slots (A9-L1, `forge_slots.rs`) and `forge clean` (A10-C1,
//! `forge_clean.rs`). No
//! daemon; a process only with `finish --gates` (F1b, `finisher_gates.rs`).

use crate::slice_claims::{self, Out};
use std::path::PathBuf;

/// Flags that take a value, so a value is never read as a positional word.
const VALUE_FLAGS: [&str; 13] = ["--project", "--repo", "--home", "--by", "--ttl", "--spec", "--slice", "--wait", "--section", "--expect", "--pid", "--tier", "--slot-wait"];

fn positionals(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
        } else if VALUE_FLAGS.contains(&a.as_str()) {
            skip = true;
        } else if !a.starts_with("--") {
            out.push(a.clone());
        }
    }
    out
}

fn has(args: &[String], f: &str) -> bool {
    args.iter().any(|a| a == f)
}

pub fn usage() -> &'static str {
    "usage: delphi forge claim <spec> <slice> [--by <holder>] [--ttl <dur>] [--take] [--local] [--repo <dir>] [--home <dir>]\n       delphi forge claim --spec-number [--by <holder>] [--ttl <dur>] [--local] [--repo <dir>] [--home <dir>]\n       delphi forge release <spec> <slice> [--by <holder>] [--local] [--repo <dir>] [--home <dir>]\n       delphi forge release --spec-number <NNN> [--by <holder>] [--repo <dir>]\n       delphi forge list [--all] [--json] [--sweep] [--local] [--repo <dir>] [--home <dir>]\n       delphi forge finish [--check] [--gates [--fast-only] [--slot-wait <dur> | --no-slot]] [--spec <spec> --slice <slice>] [--body] [--repo <dir>] [--home <dir>]\n       delphi forge tracker [--spec <spec>] [--repo <dir>]\n       delphi forge tracker migrate [--spec <spec> | --section <heading>] [--dry-run] [--repo <dir>]\n       delphi forge ready <PR> [--wait <dur>] [--repo <dir>]\n       delphi forge preflight <PR> [--json] [--repo <dir>] [--home <dir>]\n       delphi forge sync [<PR>] [--continue | --abort] [--push] [--json] [--repo <dir>] [--home <dir>]\n       delphi forge stops [--all] [--json] [--repo <dir>] [--home <dir>]\n       delphi forge heavy start <what> [--expect <dur>] [--pid <pid>] [--tier <1-5>] [--by <holder>] [--force] [--json] [--repo <dir>] [--home <dir>]\n       delphi forge heavy done [<id>] [--by <holder>] [--json] [--repo <dir>]\n       delphi forge slot take <what> [--expect <dur>] [--wait <dur>] [--tier <1-5>] [--by <label>] [--force] [--json] [--repo <dir>] [--home <dir>]\n       delphi forge slot renew [<id>] [--expect <dur>] [--json] [--repo <dir>] [--home <dir>]\n       delphi forge slot release [<id>] [--json] [--home <dir>]\n       delphi forge slot status [--json] [--repo <dir>] [--home <dir>]\n       delphi forge status [--json] [--repo <dir>] [--home <dir>]\n       delphi forge clean [--project <path>] [--json] [--home <dir>]\n       delphi forge clean --check <path> <tip> <branch>\n       delphi forge clean --check-cache <path>"
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Runs a subcommand (the arguments start with it) and returns what it prints.
pub fn exec(args: &[String]) -> Out {
    let rest = &args[1.min(args.len())..];
    let repo = crate::flag(rest, "--repo").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let home = crate::home::delphi_home(crate::flag(rest, "--home").as_deref());
    let by = crate::flag(rest, "--by");
    let pos = positionals(rest);
    let usage_err = |why: &str| Out { code: 2, out: String::new(), err: format!("delphi forge: {}\n{}", why, usage()) };
    match args.first().map(String::as_str) {
        Some("claim") => {
            let numbered = has(rest, "--spec-number");
            let ttl = match crate::flag(rest, "--ttl").map(|t| crate::run::parse_duration(&t)) {
                None if numbered => crate::claim_refs::SPEC_NUMBER_TTL_SECS,
                None => slice_claims::DEFAULT_TTL_SECS,
                Some(Ok(d)) => d.as_secs() as i64,
                Some(Err(e)) => return usage_err(&e),
            };
            if numbered {
                if !pos.is_empty() {
                    return usage_err("claim --spec-number takes no spec or slice");
                }
                return crate::claim_refs::reserve_spec_number(&repo, &home, by.as_deref(), ttl, has(rest, "--local"), now());
            }
            let [spec, slice] = &pos[..] else { return usage_err("claim takes a spec and a slice") };
            crate::claim_refs::claim(&slice_claims::ClaimReq { repo: &repo, home: &home, spec, slice, by: by.as_deref(), ttl_secs: ttl, take: has(rest, "--take"), now: now() }, has(rest, "--local"))
        }
        Some("release") if has(rest, "--spec-number") => {
            let [number] = &pos[..] else { return usage_err("release --spec-number takes the number") };
            crate::claim_refs::release_spec_number(&repo, number, by.as_deref(), now())
        }
        Some("release") => {
            let [spec, slice] = &pos[..] else { return usage_err("release takes a spec and a slice") };
            crate::claim_refs::release(&repo, &home, spec, slice, by.as_deref(), has(rest, "--local"), now())
        }
        Some("list") if pos.is_empty() => crate::claim_refs::list(&repo, &home, has(rest, "--all"), has(rest, "--json"), has(rest, "--sweep"), has(rest, "--local"), now()),
        Some("finish") if pos.is_empty() => {
            let (spec, slice) = (crate::flag(rest, "--spec"), crate::flag(rest, "--slice"));
            let slot_wait_secs = match minutes(rest, "--slot-wait") {
                Ok(x) => x.unwrap_or(crate::finisher_slot::DEFAULT_SLOT_WAIT_SECS),
                Err(e) => return usage_err(&e),
            };
            crate::finisher::finish(&crate::finisher::FinishReq { repo: &repo, home: &home, check: has(rest, "--check"), spec: spec.as_deref(), slice: slice.as_deref(), body: has(rest, "--body"), gates: has(rest, "--gates") || has(rest, "--fast-only"), fast_only: has(rest, "--fast-only"), slot_wait_secs, no_slot: has(rest, "--no-slot"), now: now() })
        }
        Some("tracker") if pos == ["migrate"] => {
            let f = crate::tracker_migrate::Filter { spec: crate::flag(rest, "--spec"), section: crate::flag(rest, "--section") };
            if f.spec.is_some() && f.section.is_some() {
                return usage_err("tracker migrate takes --spec or --section, not both");
            }
            match crate::tracker_migrate::run(&repo, &f, has(rest, "--dry-run"), &delphi_core::bundles::today()) {
                Ok(out) => Out { code: 0, out, err: String::new() },
                Err(e) => Out { code: 1, out: String::new(), err: format!("delphi forge tracker migrate: {}", e) },
            }
        }
        Some("tracker") if pos.is_empty() => tracker_view(&repo, crate::flag(rest, "--spec").as_deref()),
        Some("ready") => {
            let [pr] = &pos[..] else { return usage_err("ready takes a pull request number") };
            let wait = match crate::flag(rest, "--wait").map(|t| crate::run::parse_duration(&t)) {
                None => crate::forge_ready::DEFAULT_WAIT,
                Some(Ok(d)) => d,
                Some(Err(e)) => return usage_err(&e),
            };
            crate::forge_ready::ready(&repo, pr, wait, &mut crate::finisher_gates::SystemRunner, &mut std::thread::sleep)
        }
        Some("preflight") => {
            let [pr] = &pos[..] else { return usage_err("preflight takes a pull request number") };
            crate::forge_preflight::cli(&repo, &home, pr, has(rest, "--json"), now())
        }
        Some("sync") => {
            let mode = match (has(rest, "--continue"), has(rest, "--abort")) {
                (true, true) => return usage_err("sync takes --continue or --abort, not both"),
                (true, false) => crate::forge_sync::Mode::Continue,
                (false, true) => crate::forge_sync::Mode::Abort,
                _ => crate::forge_sync::Mode::Start,
            };
            let pr = match &pos[..] {
                [] => None,
                [p] if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => Some(p.as_str()),
                _ => return usage_err("sync takes at most one pull request number"),
            };
            crate::forge_sync::cli(&crate::forge_sync::Req { repo: &repo, home: &home, pr, mode, push: has(rest, "--push"), now: now() }, has(rest, "--json"))
        }
        Some("stops") if pos.is_empty() => crate::stop_check::list(&repo, &home, has(rest, "--all"), has(rest, "--json")),
        Some("status") if pos.is_empty() => crate::forge_status::status(
            &crate::forge_status::Req { repo: &repo, home: &home, machine_dir: &crate::machine::machine_dir(), cores: crate::machine::cores(), json: has(rest, "--json"), now: now() },
            &crate::forge_heavy::HostMachine { home: home.clone() },
        ),
        Some("heavy") => heavy(rest, &pos, &repo, &home, by.as_deref(), &usage_err),
        Some("slot") => slot(rest, &pos, &repo, &home, by.as_deref(), &usage_err),
        Some("clean") => clean(rest, &pos, &home, &usage_err),
        _ => usage_err("name a subcommand"),
    }
}

/// `forge heavy start|done` (spec 135 §19.4): the machine-wide heavy-work register, in the machine directory (never the home).
fn heavy(rest: &[String], pos: &[String], repo: &std::path::Path, home: &std::path::Path, by: Option<&str>, usage_err: &dyn Fn(&str) -> Out) -> Out {
    use crate::forge_heavy as h;
    let m = h::HostMachine { home: home.to_path_buf() };
    let facts = slice_claims::git_facts(repo).ok();
    let holder = match h::holder(by, facts.as_ref().and_then(|f| f.branch.as_deref()), &m) {
        Ok(b) => b,
        Err(e) => return usage_err(&e),
    };
    let dir = crate::machine::machine_dir();
    let json = has(rest, "--json");
    match pos.first().map(String::as_str) {
        Some("start") => {
            let [_, what] = pos else { return usage_err("heavy start takes one <what> (quote it)") };
            let expect_min = match crate::flag(rest, "--expect").map(|t| crate::run::parse_duration(&t)) {
                None => h::DEFAULT_EXPECT_MIN,
                Some(Ok(d)) => d.as_secs().div_ceil(60).min(u32::MAX as u64) as u32,
                Some(Err(e)) => return usage_err(&e),
            };
            let pid = match crate::flag(rest, "--pid").map(|p| p.parse::<i32>()) {
                None => None,
                Some(Ok(p)) if p > 0 => Some(p),
                Some(_) => return usage_err("--pid takes a process id"),
            };
            let tier = match crate::flag(rest, "--tier").map(|t| t.parse::<u8>()) {
                None => None,
                Some(Ok(t)) if h::TIERS.contains(&t) => Some(t),
                Some(_) => return usage_err("--tier is 1 to 5 (spec 135 §20.2)"),
            };
            let thresholds = h::thresholds(home, repo);
            let setup = match crate::forge_slots::setup(home, repo, crate::machine::cores()) {
                Ok(s) => s,
                Err(e) => return usage_err(&e),
            };
            h::start(&h::StartReq { dir: &dir, what, expect_min, pid, by: holder, repo: facts.map(|f| f.common.display().to_string()), force: has(rest, "--force"), json, thresholds, now: now(), tier, setup: &setup }, &m)
        }
        Some("done") => {
            let id = match pos {
                [_] => None,
                [_, id] => Some(id.as_str()),
                _ => return usage_err("heavy done takes at most one id"),
            };
            h::done(&dir, id, &holder, json, now(), &m)
        }
        _ => usage_err("heavy takes start or done"),
    }
}

/// `forge clean` (spec 135 §24, erratum E1): a report, or the read-only recheck of one worktree or cache. Deletes nothing.
fn clean(rest: &[String], pos: &[String], home: &std::path::Path, usage_err: &dyn Fn(&str) -> Out) -> Out {
    use crate::forge_clean as c;
    let (check, check_cache) = (has(rest, "--check"), has(rest, "--check-cache"));
    let project = match (check, check_cache, pos) {
        (false, false, []) => crate::flag(rest, "--project").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")),
        (true, false, [path, _, _]) | (false, true, [path]) => PathBuf::from(path),
        (true, true, _) => return usage_err("clean takes --check or --check-cache, not both"),
        (true, false, _) => return usage_err("clean --check takes <path> <tip> <branch>"),
        (false, true, _) => return usage_err("clean --check-cache takes one <path>"),
        _ => return usage_err("clean takes no words; name the project with --project"),
    };
    let cfg_repo = if check_cache { PathBuf::from(".") } else { project.clone() };
    let cfg = match c::config(home, &cfg_repo) {
        Ok(cfg) => cfg,
        Err(e) => return Out { code: 4, out: String::new(), err: format!("delphi forge clean: {}", e) },
    };
    let user_home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"));
    let machine_dir = crate::machine::machine_dir();
    let req = c::Req { project: &project, home, machine_dir: &machine_dir, user_home: &user_home, cfg: &cfg, json: has(rest, "--json"), now: now() };
    let mut runner = c::SystemRunner::default();
    match pos {
        [_, tip, branch] if check => c::check(&req, &project, tip, branch, &mut runner, &c::RealSys),
        [_] if check_cache => c::check_cache(&req, &project, &c::RealSys),
        _ => c::report(&req, &mut runner, &c::RealSys),
    }
}

fn minutes(rest: &[String], flag: &str) -> Result<Option<u64>, String> {
    match crate::flag(rest, flag).map(|t| crate::run::parse_duration(&t)) {
        None => Ok(None),
        Some(Ok(d)) => Ok(Some(d.as_secs())),
        Some(Err(e)) => Err(e),
    }
}

/// `forge slot take|renew|release|status` (spec 135 §23.2.3): build slots in the machine directory. No verb starts cargo or
/// prints anything for cargo to carry: the agent runs literal bare `cargo …` itself (§23.2.4).
fn slot(rest: &[String], pos: &[String], repo: &std::path::Path, home: &std::path::Path, by: Option<&str>, usage_err: &dyn Fn(&str) -> Out) -> Out {
    use crate::forge_slots as s;
    if crate::flag(rest, "--pid").is_some() || has(rest, "--pid") || has(rest, "--export") {
        return Out { code: 2, out: String::new(), err: "delphi forge slot: no --pid and no --export (spec 135 §23.2.4): take a slot, then run literal bare `cargo …` as its own command in the foreground, renew by the printed time, and release when it has ended".into() };
    }
    let m = crate::forge_heavy::HostMachine { home: home.to_path_buf() };
    let dir = crate::machine::machine_dir();
    let json = has(rest, "--json");
    // The configuration is loaded only by the verbs that need it: take and status refuse a bad key (exit 2); renew falls
    // back to the defaults with a note, since a renewal must not fail on a later config edit; release reads none.
    let load_setup = || s::setup(home, repo, crate::machine::cores());
    let expect = match minutes(rest, "--expect") {
        Ok(x) => x.map(|v| v.div_ceil(60).min(u32::MAX as u64) as u32),
        Err(e) => return usage_err(&e),
    };
    let id = |i: usize| pos.get(i).map(String::as_str);
    match pos.first().map(String::as_str) {
        Some("take") => {
            let [_, what] = pos else { return usage_err("slot take takes one <what> (quote it)") };
            let wait = match minutes(rest, "--wait") {
                Ok(x) => x.unwrap_or(0),
                Err(e) => return usage_err(&e),
            };
            let tier = match crate::flag(rest, "--tier").map(|t| t.parse::<u8>()) {
                None => None,
                Some(Ok(t)) if crate::forge_heavy::TIERS.contains(&t) => Some(t),
                Some(_) => return usage_err("--tier is 1 to 5 (spec 135 §20.2)"),
            };
            let facts = slice_claims::git_facts(repo).ok();
            let label = by.map(str::to_string).or_else(|| facts.as_ref().and_then(|f| f.branch.clone())).filter(|b| crate::forge_heavy::valid_holder(b)).unwrap_or_else(|| "session".into());
            let setup = match load_setup() {
                Ok(x) => x,
                Err(e) => return usage_err(&e),
            };
            let r = s::TakeReq { dir: &dir, what, expect_min: expect, wait_secs: wait, tier, by: label, repo: facts.map(|f| f.common.display().to_string()), force: has(rest, "--force"), json, setup: &setup, now: now() };
            s::take(&r, &m, &mut |_, secs| std::thread::sleep(std::time::Duration::from_secs(secs)))
        }
        Some("renew") if pos.len() <= 2 => match load_setup() {
            Ok(setup) => s::renew(&dir, id(1), expect, json, &setup, now(), &m),
            Err(e) => {
                let mut o = s::renew(&dir, id(1), expect, json, &s::Setup::auto(crate::machine::cores()), now(), &m);
                o.err = format!("note: {}; the band was read with the default [forge] values\n{}", e, o.err);
                o
            }
        },
        Some("release") if pos.len() <= 2 => s::release(&dir, id(1), json, now(), &m),
        Some("status") if pos.len() == 1 => {
            let cargo_home = std::env::var_os("CARGO_HOME").map(PathBuf::from).unwrap_or_else(|| std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".cargo"));
            let repo_abs = std::fs::canonicalize(repo).unwrap_or_else(|_| repo.to_path_buf());
            let setup = match load_setup() {
                Ok(x) => x,
                Err(e) => return usage_err(&e),
            };
            let at = now();
            let legacy = || crate::forge_slots_legacy::report(&setup.cfg, at);
            s::status(&s::StatusReq { dir: &dir, repo: &repo_abs, cargo_home, env_jobs: std::env::var("CARGO_BUILD_JOBS").ok(), setup: &setup, json, now: at, legacy: &legacy }, &m)
        }
        _ => usage_err("slot takes take <what>, renew [<id>], release [<id>] or status"),
    }
}

/// `forge tracker` (§14.10): the table's rows and the per-slice files as one table, optionally of one spec (`135` or a stem).
fn tracker_view(repo: &std::path::Path, spec: Option<&str>) -> Out {
    let t = crate::tracker::load(repo);
    let num = spec.map(|s| crate::tracker::spec_number(s).unwrap_or_else(|| s.trim().to_string()));
    let rows: Vec<&crate::tracker::Row> = match &num {
        None => t.rows.iter().collect(),
        Some(n) => crate::tracker::rows_for(&t.rows, n),
    };
    let bad: Vec<(String, Vec<String>)> = t.bad.into_iter().filter(|(p, _)| num.as_ref().is_none_or(|n| p.contains(&format!("/{}/", n)))).collect();
    Out { code: 0, out: crate::tracker::render(&rows, &bad), err: String::new() }
}

/// The entry point from `main`: prints and returns the exit code.
pub fn cli(args: &[String]) -> i32 {
    let o = exec(args);
    if !o.out.is_empty() {
        print!("{}", o.out);
    }
    if !o.err.is_empty() {
        eprintln!("{}", o.err.trim_end());
    }
    o.code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn values_of_flags_are_not_positional() {
        assert_eq!(positionals(&v(&["135", "--by", "me", "F0", "--take", "--ttl", "2h"])), v(&["135", "F0"]));
    }

    #[test]
    fn misuse_is_exit_2() {
        assert_eq!(exec(&v(&["claim", "135"])).code, 2);
        assert_eq!(exec(&v(&["nope"])).code, 2);
        assert_eq!(exec(&v(&[])).code, 2);
        assert_eq!(exec(&v(&["claim", "135", "F0", "--ttl", "soon"])).code, 2);
        assert_eq!(exec(&v(&["claim", "135", "--spec-number"])).code, 2);
        assert_eq!(exec(&v(&["release", "--spec-number"])).code, 2);
        assert_eq!(exec(&v(&["ready"])).code, 2);
        assert_eq!(exec(&v(&["ready", "7", "--wait", "soon"])).code, 2);
        assert_eq!(exec(&v(&["ready", "x7"])).code, 2);
        assert_eq!(exec(&v(&["preflight"])).code, 2);
        assert_eq!(exec(&v(&["preflight", "x7", "--json"])).code, 2);
        assert_eq!(exec(&v(&["sync", "--continue", "--abort"])).code, 2);
        assert_eq!(exec(&v(&["sync", "x7"])).code, 2);
        assert_eq!(exec(&v(&["sync", "7", "8"])).code, 2);
        assert_eq!(exec(&v(&["heavy"])).code, 2);
        assert_eq!(exec(&v(&["heavy", "start"])).code, 2);
        assert_eq!(exec(&v(&["heavy", "start", "a", "b"])).code, 2);
        assert_eq!(exec(&v(&["heavy", "start", "x", "--expect", "soon"])).code, 2);
        assert_eq!(exec(&v(&["heavy", "start", "x", "--pid", "-3"])).code, 2);
        for bad in ["0", "6", "two"] {
            assert_eq!(exec(&v(&["heavy", "start", "x", "--tier", bad])).code, 2, "--tier {bad}");
        }
        assert_eq!(exec(&v(&["heavy", "done", "a", "b"])).code, 2);
        assert_eq!(exec(&v(&["status", "x"])).code, 2);
        assert_eq!(exec(&v(&["slot"])).code, 2);
        assert_eq!(exec(&v(&["slot", "take"])).code, 2);
        assert_eq!(exec(&v(&["slot", "renew", "a", "b"])).code, 2);
        assert_eq!(exec(&v(&["clean", "x"])).code, 2);
        assert_eq!(exec(&v(&["clean", "--check", "/p", "t"])).code, 2);
        assert_eq!(exec(&v(&["clean", "--check-cache"])).code, 2);
        assert_eq!(exec(&v(&["clean", "--check", "--check-cache", "/p"])).code, 2);
    }

    #[test]
    fn slot_take_has_no_pid_or_export() {
        // specs/135 AC-A9-19: --pid and --export are usage errors that name the recipe and record nothing.
        let t = tempfile::tempdir().unwrap();
        for extra in [&["--pid", "123"][..], &["--export"][..]] {
            let mut a = v(&["slot", "take", "x", "--home"]);
            a.push(t.path().display().to_string());
            a.extend(extra.iter().map(|s| s.to_string()));
            let o = exec(&a);
            assert_eq!(o.code, 2, "{:?}", extra);
            assert!(o.err.contains("literal bare `cargo …`"), "{}", o.err);
        }
    }
}
