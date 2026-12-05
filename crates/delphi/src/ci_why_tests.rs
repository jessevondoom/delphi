//! AC-65 and AC-66 (spec 135 §15.7) against recorded `gh` answers: the jobs, annotations and run views under
//! `tests/fixtures/ci_why/` were recorded from real runs of this repository (45201057620 starved, 47162102195 timed out,
//! 47146102213 a test failure, 47262176303 a `cargo deny` failure, 47525641489 GitHub's artifact service timing out; the two
//! first as of their first attempt), the JUnit
//! report is the failing run's own, cut down; the flaky report and the status pages are written in the shapes those
//! services give. Nothing here calls GitHub or the status page.

use super::*;
use std::collections::BTreeMap;

fn fx(name: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ci_why").join(name)).unwrap()
}

/// `gh` answered from recordings, by the start of its arguments; `run download` writes a report into `--dir` (or says the
/// artifacts are gone).
#[derive(Default)]
struct FakeGh {
    answers: Vec<(String, Result<String, String>)>,
    reports: BTreeMap<u64, String>,
    calls: Vec<String>,
}

impl FakeGh {
    fn on(mut self, prefix: &str, answer: &str) -> Self {
        self.answers.push((prefix.to_string(), Ok(answer.to_string())));
        self
    }
    fn report(mut self, run: u64, xml: &str) -> Self {
        self.reports.insert(run, xml.to_string());
        self
    }
    /// A recorded run: its view and the jobs of any attempt.
    fn recorded(self, id: u64, name: &str) -> Self {
        self.on(&format!("run view {id} --json"), &fx(&format!("{name}_run.json"))).on(&format!("api repos/{{owner}}/{{repo}}/actions/runs/{id}/attempts/"), &fx(&format!("{name}_jobs.json")))
    }
    fn downloads(&self) -> usize {
        self.calls.iter().filter(|c| c.starts_with("run download")).count()
    }
}

impl Gh for FakeGh {
    fn gh(&mut self, a: &[String]) -> Result<String, String> {
        let line = a.join(" ");
        self.calls.push(line.clone());
        if line.starts_with("run download ") {
            let id: u64 = a[2].parse().unwrap();
            return match self.reports.get(&id) {
                Some(xml) => {
                    let dir = Path::new(a.last().unwrap()).join("junit-linux-integration");
                    std::fs::create_dir_all(&dir).unwrap();
                    std::fs::write(dir.join("junit.xml"), xml).unwrap();
                    Ok(String::new())
                }
                None => Err("gh run download: no valid artifacts found to download".into()),
            };
        }
        self.answers.iter().find(|(k, _)| line.starts_with(k.as_str())).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("unexpected gh call: {line}"))
    }
}

/// The status page from recordings; every request is kept.
#[derive(Default)]
struct FakePage {
    pages: BTreeMap<&'static str, Result<String, String>>,
    asked: Vec<String>,
}

impl Http for FakePage {
    fn get(&mut self, url: &str) -> Result<String, String> {
        self.asked.push(url.to_string());
        self.pages.get(url).cloned().unwrap_or_else(|| Err("no answer".into()))
    }
}

/// A client that fails the test on any request (AC-66, `--offline`).
struct NoRequest;

impl Http for NoRequest {
    fn get(&mut self, url: &str) -> Result<String, String> {
        panic!("a request was made: {url}")
    }
}

fn ok_page() -> FakePage {
    let mut p = FakePage::default();
    p.pages.insert(STATUS_SUMMARY, Ok(fx("status_ok.json")));
    p.pages.insert(STATUS_INCIDENTS, Ok(r#"{"incidents": []}"#.into()));
    p
}

const FAILED: u64 = 47146102213;
/// When the recorded failing run's last job ended.
fn end() -> i64 {
    span(&parse_run(&json_of(&fx("failed_run.json")).unwrap()), &parse_jobs(&json_of(&fx("failed_jobs.json")).unwrap())).1
}
const TEST: &str = "delphi::e2e specs_136_ac_3_and_5_the_plain_console_holds_the_seat_and_a_take_ends_the_old_one";

fn judge(gh: &mut FakeGh, http: &mut dyn Http, offline: bool, home: &Path, now: i64, arg: &str, attempt: Option<u64>) -> Out {
    let mut env = Env { gh, http, offline, home: home.to_path_buf(), runs: DEFAULT_RUNS, now };
    super::run(&mut env, arg, attempt, true)
}

fn verdict(o: &Out) -> Value {
    assert!(o.code == 0 || o.code == 1, "{} {}", o.code, o.err);
    let v: Value = serde_json::from_str(&o.out).unwrap();
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/ci-why.schema.json")).unwrap()).unwrap();
    let errs: Vec<String> = jsonschema::validator_for(&schema).unwrap().iter_errors(&v).map(|e| e.to_string()).collect();
    assert!(errs.is_empty(), "{errs:?}\n{v}");
    v
}

/// The failing run, with `history` as the `gh run list` answer and each listed run's report.
fn failing(history: &str, reports: &[(u64, &str)]) -> FakeGh {
    let mut g = FakeGh::default().recorded(FAILED, "failed").report(FAILED, &fx("junit_failed.xml")).on("run list --workflow ci", history);
    for (id, xml) in reports {
        g = g.report(*id, xml);
    }
    g
}

fn listed(runs: &[(u64, &str)]) -> String {
    serde_json::to_string(&runs.iter().map(|(id, b)| json!({"databaseId": id, "headBranch": b, "status": "completed", "attempt": 1, "createdAt": "2026-12-02T10:00:00Z"})).collect::<Vec<_>>()).unwrap()
}

#[test]
fn ac65_a_job_that_never_got_a_runner_is_starvation_before_anything_else_is_asked() {
    let home = tempfile::tempdir().unwrap();
    // The macOS job of 45201057620's first attempt: cancelled, no steps, no runner, "not acquired". The macos rerun workflow
    // reruns that attempt by itself, so the builder waits; the status page, even one reporting an outage, is not asked.
    let mut gh = FakeGh::default().recorded(45201057620, "starved").on("api repos/{owner}/{repo}/check-runs/137793040915/annotations", &fx("starved_annotations.json"));
    let mut page = FakePage::default();
    page.pages.insert(STATUS_SUMMARY, Ok(fx("status_outage.json")));
    let v = verdict(&judge(&mut gh, &mut page, false, home.path(), end() + 3600, "45201057620", None));
    assert_eq!(v["class"], "starvation", "{v}");
    assert_eq!(v["next"]["who"], "wait");
    assert!(v["evidence"][0].as_str().unwrap().contains("macos (test 2/2) ended cancelled with no steps and no runner, with GitHub's note"), "{v}");
    assert!(page.asked.is_empty(), "starvation is decided before the status page is read");
    assert_eq!(gh.downloads(), 0);
    // A second attempt is not rerun by the workflow: rerun the failed jobs once.
    let second = fx("starved_run.json").replace("\"attempt\": 1", "\"attempt\": 2");
    let mut gh = FakeGh::default().on("run view 45201057620 --json", &second).on("api repos/{owner}/{repo}/actions/runs/45201057620/attempts/2/", &fx("starved_jobs.json")).on("api repos/{owner}/{repo}/check-runs/", &fx("starved_annotations.json"));
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "45201057620", None));
    assert_eq!((v["class"].as_str(), v["next"]["run"].as_str(), v["attempt"].as_u64()), (Some("starvation"), Some("gh run rerun 45201057620 --failed"), Some(2)));
    // Without GitHub's note it is still starvation, and the evidence says the note is missing.
    let mut gh = FakeGh::default().recorded(45201057620, "starved").on("api repos/{owner}/{repo}/check-runs/", "[]");
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "45201057620", None));
    assert_eq!(v["next"]["run"], "gh run rerun 45201057620 --failed");
    assert!(v["evidence"][0].as_str().unwrap().contains("note is missing"));
}

#[test]
fn ac65_a_job_queued_past_fifteen_minutes_is_starvation_and_one_still_running_is_pending() {
    let home = tempfile::tempdir().unwrap();
    let jobs = |status: &str| json!({"jobs": [{"id": 1, "name": "macos build", "status": status, "conclusion": null, "created_at": "2026-12-03T16:00:00Z", "completed_at": null, "runner_name": null, "steps": []}]}).to_string();
    let view = fx("failed_run.json").replace("\"completed\"", "\"in_progress\"");
    let at = |m: i64| delphi_core::time::parse_rfc3339("2026-12-03T16:00:00Z").unwrap() + m * 60;
    let mut gh = FakeGh::default().on("run view", &view).on("api", &jobs("queued"));
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), at(20), "47146102213", None));
    assert_eq!((v["class"].as_str(), v["next"]["who"].as_str()), (Some("starvation"), Some("wait")), "{v}");
    let mut gh = FakeGh::default().on("run view", &view).on("api", &jobs("queued"));
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), at(5), "47146102213", None));
    assert_eq!((v["class"].as_str(), v["next"]["run"].as_str()), (Some("pending"), Some("gh run watch 47146102213")));
}

#[test]
fn ac65_ac66_an_outage_now_or_during_the_run_comes_before_the_code_and_an_unreadable_page_is_unknown() {
    let home = tempfile::tempdir().unwrap();
    // Actions in a major outage now.
    let mut page = FakePage::default();
    page.pages.insert(STATUS_SUMMARY, Ok(fx("status_outage.json")));
    let mut gh = failing("[]", &[]);
    let v = verdict(&judge(&mut gh, &mut page, false, home.path(), end() + 3600, "47146102213", None));
    assert_eq!((v["class"].as_str(), v["next"]["who"].as_str()), (Some("outage"), Some("wait")), "{v}");
    let say = v["next"]["say"].as_str().unwrap();
    assert!(say.contains("Actions: major_outage (Disruption with some GitHub services") && !say.contains('\u{1b}'), "{say}");
    assert!(!say.contains("Copilot"), "only the components CI needs count");
    assert_eq!(page.asked, vec![STATUS_SUMMARY], "an outage now needs no incident list");
    assert_eq!(gh.downloads(), 0, "the code is not looked at during an outage");

    // All operational now, but an Actions incident overlapped the run: the run ended over ten minutes ago, so the incident
    // list is read as well, and only those two addresses are asked.
    let mut page = ok_page();
    page.pages.insert(STATUS_INCIDENTS, Ok(fx("incidents.json")));
    let mut gh = failing("[]", &[]);
    let v = verdict(&judge(&mut gh, &mut page, false, home.path(), end() + 3600, "47146102213", None));
    assert_eq!(v["class"], "outage", "{v}");
    assert!(v["next"]["say"].as_str().unwrap().contains("Actions: an incident during the run (Incident with Actions, resolved)"));
    assert_eq!(page.asked, vec![STATUS_SUMMARY, STATUS_INCIDENTS]);
    assert!(page.asked.iter().all(|u| u.starts_with("https://www.githubstatus.com/")));

    // A run that ended a minute ago: the summary only.
    let mut page = ok_page();
    let mut gh = failing("[]", &[]);
    let v = verdict(&judge(&mut gh, &mut page, false, home.path(), end() + 60, "47146102213", None));
    assert_eq!(page.asked, vec![STATUS_SUMMARY]);
    assert_eq!(v["class"], "failure");

    // The page cannot be read: `outage: unknown`, and the run is judged on.
    let mut page = FakePage::default();
    page.pages.insert(STATUS_SUMMARY, Err("timed out".into()));
    let mut gh = failing("[]", &[]);
    let v = verdict(&judge(&mut gh, &mut page, false, home.path(), end() + 3600, "47146102213", None));
    assert_eq!(v["class"], "failure");
    assert!(v["evidence"].as_array().unwrap().iter().any(|e| e.as_str().unwrap().starts_with("outage: unknown")), "{v}");
}

#[test]
fn ac66_offline_makes_no_request_at_all() {
    let home = tempfile::tempdir().unwrap();
    let mut gh = failing("[]", &[]);
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "47146102213", None));
    assert_eq!(v["class"], "failure");
    assert!(v["evidence"].as_array().unwrap().iter().any(|e| e == "outage: not checked (--offline)"));
}

#[test]
fn ac65_a_test_flaky_in_earlier_runs_is_a_flake_and_twice_needs_an_owner() {
    let home = tempfile::tempdir().unwrap();
    let flaky = fx("junit_flaky.xml");
    // Flaky in one earlier run on main: rerun once.
    let mut gh = failing(&listed(&[(900, "main"), (FAILED, "build/136-s2"), (901, "other-branch")]), &[(900, &flaky), (901, &flaky)]);
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "47146102213", None));
    assert_eq!((v["class"].as_str(), v["next"]["run"].as_str()), (Some("flake"), Some("gh run rerun 47146102213 --failed")), "{v}");
    assert!(!v["next"]["say"].as_str().unwrap().contains("owner"));
    assert_eq!(v["first_failure"]["test"], TEST);
    assert!(!gh.calls.iter().any(|c| c.starts_with("run download 901")), "a run of another branch is not read");
    // Flaky in two: also an owner, naming the runs.
    let mut gh = failing(&listed(&[(900, "main"), (902, "build/136-s2")]), &[(900, &flaky), (902, &flaky)]);
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "47146102213", None));
    assert!(v["next"]["say"].as_str().unwrap().contains("needs an owner (spec 125-A1 rule 3): open an issue naming runs 900, 902"), "{v}");
    // The cache: the same question again downloads nothing.
    let mut gh = failing(&listed(&[(900, "main"), (902, "build/136-s2")]), &[]);
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "47146102213", None));
    assert_eq!((v["class"].as_str(), gh.downloads()), (Some("flake"), 0));
}

#[test]
fn ac65_a_plain_failure_names_the_test_its_assertion_and_how_to_reproduce_it() {
    let home = tempfile::tempdir().unwrap();
    // Earlier runs: one passed everything, one's artifacts are gone (not seen).
    let passing = fx("junit_flaky.xml").replace("<flakyFailure", "<system-out").replace("</flakyFailure>", "</system-out>");
    let mut gh = failing(&listed(&[(903, "main"), (904, "main")]), &[(903, &passing)]);
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "47146102213", None));
    assert_eq!(v["class"], "failure", "{v}");
    let ff = &v["first_failure"];
    assert_eq!((ff["job"].as_str(), ff["test"].as_str()), (Some("test linux (integration, bins, doc)"), Some(TEST)));
    let a = ff["assertion"].as_str().unwrap();
    assert!(a.contains("panicked at crates/delphi/tests/e2e.rs:825:5") && a.contains("A console is already open for \"e2e\""), "{a}");
    assert_eq!(v["next"]["run"], "cargo test -p delphi --test e2e specs_136_ac_3_and_5_the_plain_console_holds_the_seat_and_a_take_ends_the_old_one -- --exact");
    assert!(v["evidence"].as_array().unwrap().iter().any(|e| e.as_str().unwrap().contains("2 earlier ci run(s) on main or build/136-s2 read (1 with no JUnit report)")), "{v}");
    assert!(v["related_to_diff"].is_null(), "a run alone has no diff");

    // The same test failing in the newest run on main: not this pull request's, for the operator.
    let failed_xml = fx("junit_failed.xml");
    let mut gh = failing(&listed(&[(905, "main")]), &[(905, &failed_xml)]);
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "47146102213", None));
    assert_eq!((v["class"].as_str(), v["next"]["who"].as_str()), (Some("failure"), Some("operator")), "{v}");
    assert!(v["next"]["say"].as_str().unwrap().contains("also fails in the newest ci run on main (905)"));
}

#[test]
fn ac65_through_a_pull_request_the_worst_run_is_reported_and_the_diff_is_compared() {
    let home = tempfile::tempdir().unwrap();
    let pr = |files: &[&str]| json!({"headRefOid": "0cac21db9a26525c474e02abda3b6f417b458e70", "mergeStateStatus": "CLEAN", "files": files.iter().map(|f| json!({"path": f})).collect::<Vec<_>>()}).to_string();
    let runs = json!([
        {"databaseId": FAILED, "workflowName": "ci", "createdAt": "2026-12-03T16:03:56Z"},
        {"databaseId": 47146100000_u64, "workflowName": "ci", "createdAt": "2026-12-03T15:00:00Z"},
        {"databaseId": 47146102300_u64, "workflowName": "macos rerun", "createdAt": "2026-12-03T16:10:00Z"}
    ])
    .to_string();
    let green = json!({"jobs": [{"id": 5, "name": "rerun", "status": "completed", "conclusion": "skipped", "steps": []}]}).to_string();
    let view = fx("failed_run.json").replace("47146102213", "47146102300").replace("\"ci\"", "\"macos rerun\"");
    let mut gh = failing("[]", &[]).on("pr view 966", &pr(&["crates/delphi/tests/e2e.rs"])).on("run list --commit", &runs).on("run view 47146102300", &view).on("api repos/{owner}/{repo}/actions/runs/47146102300/", &green);
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "966", None));
    assert_eq!((v["class"].as_str(), v["run"].as_u64(), v["related_to_diff"].as_bool()), (Some("failure"), Some(FAILED), Some(true)), "{v}");
    assert!(v["next"]["say"].as_str().unwrap().contains("crates/delphi/tests/e2e.rs is in this pull request's diff"));
    assert!(v["evidence"][0].as_str().unwrap().contains("macos rerun run 47146102300: green"), "{v}");
    assert!(!gh.calls.iter().any(|c| c.contains("47146100000")), "an older run of the same workflow is not judged");

    let mut gh = failing("[]", &[]).on("pr view 966", &pr(&["README.md"])).on("run list --commit", &runs).on("run view 47146102300", &view).on("api repos/{owner}/{repo}/actions/runs/47146102300/", &green);
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "#966", None));
    assert_eq!(v["related_to_diff"], false);

    // A green pull request points back at preflight.
    let mut gh = FakeGh::default().on("pr view 966", &pr(&[])).on("run list --commit", &json!([{"databaseId": 47146102300_u64, "workflowName": "macos rerun", "createdAt": "x"}]).to_string()).on("run view 47146102300", &view).on("api", &green);
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "966", None));
    assert_eq!((v["class"].as_str(), v["next"]["run"].as_str()), (Some("green"), Some("delphi forge preflight 966")));
}

#[test]
fn ac65_a_conflicting_pull_request_with_no_run_is_no_run_and_otherwise_no_class_fits() {
    let home = tempfile::tempdir().unwrap();
    let pr = |state: &str| json!({"headRefOid": "abc123", "mergeStateStatus": state, "files": []}).to_string();
    let mut gh = FakeGh::default().on("pr view 7", &pr("DIRTY")).on("run list --commit abc123", "[]");
    let o = judge(&mut gh, &mut NoRequest, false, home.path(), end() + 3600, "7", None);
    let v = verdict(&o);
    assert_eq!((o.code, v["class"].as_str(), v["next"]["run"].as_str()), (0, Some("no-run"), Some("delphi forge sync 7")));
    let mut gh = FakeGh::default().on("pr view 7", &pr("CLEAN")).on("run list --commit abc123", "[]");
    let o = judge(&mut gh, &mut NoRequest, false, home.path(), end() + 3600, "7", None);
    let v = verdict(&o);
    assert_eq!((o.code, v["class"].is_null(), v["next"]["who"].as_str()), (1, true, Some("operator")));
}

#[test]
fn a_job_past_its_timeout_is_a_failure_to_rerun_and_not_starvation() {
    // 47162102195's first attempt: `lint` ran 20 minutes into Clippy and was cancelled by its timeout-minutes.
    let home = tempfile::tempdir().unwrap();
    let mut gh = FakeGh::default().recorded(47162102195, "timeout").on("api repos/{owner}/{repo}/check-runs/144452260130/annotations", &fx("timeout_annotations.json"));
    let o = judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "47162102195", Some(1));
    let v = verdict(&o);
    assert_eq!(v["class"], "failure", "{v}");
    assert_eq!((v["first_failure"]["job"].as_str(), v["first_failure"]["step"].as_str()), (Some("lint (ubuntu-latest)"), Some("Clippy")));
    assert_eq!(v["first_failure"]["assertion"], "The job has exceeded the maximum execution time of 20m0s");
    assert_eq!(v["next"]["run"], "gh run rerun 47162102195 --failed");
    assert!(!gh.calls.iter().any(|c| c.contains("--log-failed")));
    assert_eq!(o.code, 0);
    // Judged as an earlier attempt (the run was rerun green since): the artifacts are the latest attempt's, so none is read.
    let later = fx("timeout_run.json").replace("\"attempt\": 1", "\"attempt\": 2");
    let mut gh = FakeGh::default().on("run view 47162102195 --json", &later).on("api repos/{owner}/{repo}/actions/runs/47162102195/attempts/1/", &fx("timeout_jobs.json")).on("api repos/{owner}/{repo}/check-runs/", &fx("timeout_annotations.json"));
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "47162102195", Some(1)));
    assert_eq!((v["class"].as_str(), v["attempt"].as_u64(), gh.downloads()), (Some("failure"), Some(1), 0), "{v}");
    assert!(v["evidence"].as_array().unwrap().iter().any(|e| e.as_str().unwrap().contains("artifacts are attempt 2's")));
    assert_eq!(v["next"]["run"], "delphi ci why 47162102195", "attempt 1 was already rerun: the latest is what to judge");
}

#[test]
fn a_failure_with_no_test_names_its_step_and_first_error_line() {
    // 47262176303: `cargo deny` refused a yanked crate; the run has no JUnit report.
    let home = tempfile::tempdir().unwrap();
    let mut gh = FakeGh::default().recorded(47262176303, "deny").on("api repos/{owner}/{repo}/check-runs/", "[]").on("run view 47262176303 --log-failed", &fx("deny_log.txt"));
    let v = verdict(&judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "47262176303", None));
    assert_eq!(v["class"], "failure", "{v}");
    let ff = &v["first_failure"];
    assert_eq!((ff["job"].as_str(), ff["step"].as_str(), ff["test"].as_str()), (Some("dependency policy (cargo deny)"), Some("Check"), None));
    assert_eq!(ff["assertion"], "error[yanked]: detected yanked crate (try `cargo update -p pin-project-lite`)");
    assert_eq!(v["next"]["run"], "gh run view 47262176303 --log-failed");
    assert_eq!(first_error(&fx("deny_log.txt"), "ci-gate").as_deref(), Some("##[error]Process completed with exit code 1."));
}

#[test]
fn githubs_artifact_service_timing_out_is_a_failure_to_rerun_not_to_read_against_the_diff() {
    // 47525641489 (spec 135 P7, the live run on a red `main`): `macos build` failed at "Hand the archive to the test jobs"
    // because `CreateArtifact` timed out five times; the first live `next` said to read the log against the diff.
    let home = tempfile::tempdir().unwrap();
    let mut gh = FakeGh::default()
        .recorded(47525641489, "artifact")
        .on("api repos/{owner}/{repo}/check-runs/145691517616/annotations", &fx("artifact_annotations.json"))
        .on("run view 47525641489 --log-failed", &fx("artifact_log.txt"));
    let o = judge(&mut gh, &mut NoRequest, true, home.path(), end() + 3600, "47525641489", None);
    let v = verdict(&o);
    assert_eq!((o.code, v["class"].as_str()), (0, Some("failure")), "{v}");
    let ff = &v["first_failure"];
    assert_eq!((ff["job"].as_str(), ff["step"].as_str(), ff["test"].as_str()), (Some("macos build"), Some("Hand the archive to the test jobs"), None));
    assert!(ff["assertion"].as_str().unwrap().starts_with("##[error]Failed to CreateArtifact"), "{ff}");
    assert_eq!(v["next"]["run"], "gh run rerun 47525641489 --failed");
    assert!(v["next"]["say"].as_str().unwrap().contains("GitHub's artifact service did not answer"));
    assert!(v["evidence"].as_array().unwrap().iter().any(|e| e.as_str().unwrap().contains("not the code")));
    // A plain step failure is still read against the diff (the rule is GitHub's service lines only).
    assert!(service_error("Failed to FinalizeArtifact: Request timeout: /twirp/github.actions.results.api.v1.ArtifactService/FinalizeArtifact"));
    assert!(!service_error("error[yanked]: detected yanked crate (try `cargo update -p pin-project-lite`)"));
    assert!(!service_error("##[error]Process completed with exit code 1."));
}

#[test]
fn junit_reports_are_read_by_the_rules_of_the_flaky_record() {
    let cases = junit_cases(&fx("junit_flaky.xml"));
    let outcome: Vec<(&str, Outcome)> = cases.iter().map(|c| (c.test.as_str(), c.outcome)).collect();
    assert_eq!(outcome, vec![(TEST, Outcome::Flaky), ("delphi::app_cli help_is_one_short_page_and_touches_nothing", Outcome::Passed), ("delphi::bin/delphi finisher_gates::tests::a_slow_one", Outcome::Flaky)]);
    let failed = junit_cases(&fx("junit_failed.xml"));
    let f = failed.iter().find(|c| c.outcome == Outcome::Failed).unwrap();
    assert_eq!(f.file.as_deref(), Some("crates/delphi/tests/e2e.rs"));
    let case = |class: &str, name: &str| Case { test: String::new(), class: class.into(), name: name.into(), outcome: Outcome::Failed, assertion: String::new(), file: None };
    assert_eq!(reproduce(&case("delphi::bin/delphi", "a::b")), "cargo test -p delphi --bin delphi a::b -- --exact");
    assert_eq!(reproduce(&case("delphi-core", "x::y")), "cargo test -p delphi-core --lib x::y -- --exact");
}

#[test]
fn the_argument_is_a_run_or_a_pull_request_and_anything_else_is_usage() {
    assert_eq!(target("47162102195"), Some((true, 47162102195)));
    assert_eq!(target("968"), Some((false, 968)));
    assert_eq!(target("#968"), Some((false, 968)));
    assert_eq!(target("https://github.com/o/r/actions/runs/123/job/9"), Some((true, 123)));
    assert_eq!(target("https://github.com/o/r/pull/968/checks"), Some((false, 968)));
    for bad in ["", "x", "-1", "0", "12a", "--upload-pack=x"] {
        assert_eq!(target(bad), None, "{bad:?}");
    }
    let home = tempfile::tempdir().unwrap();
    let mut gh = FakeGh::default();
    assert_eq!(judge(&mut gh, &mut NoRequest, true, home.path(), 0, "nope", None).code, 2);
    assert_eq!(judge(&mut gh, &mut NoRequest, true, home.path(), 0, "968", Some(1)).code, 2);
    assert!(gh.calls.is_empty());
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(exec(&v(&[])).code, 2);
    assert_eq!(exec(&v(&["why"])).code, 2);
    assert_eq!(exec(&v(&["why", "1", "2"])).code, 2);
    assert_eq!(exec(&v(&["why", "1", "--runs", "0"])).code, 2);
    assert_eq!(exec(&v(&["how", "1"])).code, 2);
}

#[test]
fn a_gh_failure_judges_nothing_and_is_exit_4_in_the_schema() {
    let home = tempfile::tempdir().unwrap();
    let mut gh = FakeGh { answers: vec![("run view".into(), Err("gh: HTTP 502".into()))], ..Default::default() };
    let o = judge(&mut gh, &mut NoRequest, true, home.path(), 0, "47162102195", None);
    assert_eq!(o.code, 4);
    assert!(o.err.contains("nothing was judged") && o.err.contains("HTTP 502"));
    let v: Value = serde_json::from_str(&o.out).unwrap();
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/ci-why.schema.json")).unwrap()).unwrap();
    assert!(jsonschema::validator_for(&schema).unwrap().iter_errors(&v).next().is_none(), "{v}");
}
