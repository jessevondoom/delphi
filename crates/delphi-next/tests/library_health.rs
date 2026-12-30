//! Contract tests for `delphi library health` (LIB-16, ARCH-5, GOV-9).
//! Every run uses a scratch directory and asserts that `library health` writes nothing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const ARTICLE_A: &str = "# The estuary tide\n\nThe tide in the estuary turns later than on the open coast. Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.\n\nThe lag grows in spring, when the river runs high and the channel holds more water.\n";
const ARTICLE_B: &str = "# Solar array output\n\nPhotovoltaic panels mounted at thirty degrees south produced steady daytime output across four winter weeks in the field trial.\n\nDust cleaning lifted weekly output by four percent on dry days.\n";

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
    c.env_remove("DELPHI_NEXT_HOME")
        .env("HOME", "/nonexistent-delphi-home")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("DELPHI_BRIDGE_SOCKET")
        .env_remove("DELPHI_BRIDGE_TOKEN")
        .env_remove("DELPHI_SEAT")
        .env_remove("CLAUDECODE");
    c
}

fn run(args: &[&str]) -> (String, String, i32) {
    let o = bin().args(args).output().expect("run delphi");
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn run_json(args: &[&str]) -> (serde_json::Value, i32) {
    let mut full = args.to_vec();
    full.push("--json");
    let (out, err, code) = run(&full);
    let value: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("invalid json ({e}): stdout={out:?} stderr={err:?}"));
    (value, code)
}

fn sha(bytes: &[u8]) -> String {
    delphi_next::library::sha256_hex(bytes)
}

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    if !dir.exists() {
        return BTreeMap::new();
    }
    walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(e.path()).unwrap()))
        .collect()
}

fn lib_arg(lib: &Path) -> String {
    lib.to_string_lossy().into_owned()
}

#[test]
fn lib_16_missing_and_empty_library_are_ok_and_write_nothing() {
    let t = tempfile::tempdir().unwrap();
    let missing = t.path().join("no-such-library");
    let missing_arg = lib_arg(&missing);

    let (out, _, code) = run(&["library", "health", "--library", &missing_arg]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("cannot tell:"), "{out}");
    assert!(out.contains("verdict: ok:"), "{out}");
    assert!(out.contains("next: "), "{out}");
    assert!(!missing.exists(), "library health must not create a missing library");

    let (j, code) = run_json(&["library", "health", "--library", &missing_arg]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["verdict"], "ok");
    assert_eq!(j["exit"], 0);
    assert_eq!(j["library_present"], false);
    assert_eq!(j["counts"]["issues"], 0);
    assert!(!j["cannot_tell"].as_array().unwrap().is_empty());
    assert!(!missing.exists());

    let home = t.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let (out, _, code) = run(&["library", "health", "--home", &lib_arg(&home)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("verdict: ok:"), "{out}");
    assert!(!home.join("library").exists(), "library health must not create the default library");

    let empty = t.path().join("empty-library");
    std::fs::create_dir(&empty).unwrap();
    let before = snapshot(&empty);
    let (j, code) = run_json(&["library", "health", "--library", &lib_arg(&empty)]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["verdict"], "ok");
    assert_eq!(j["library_present"], true);
    assert_eq!(j["counts"]["issues"], 0);
    assert_eq!(snapshot(&empty), before);
    assert!(!empty.join(".cache").exists());
}

#[test]
fn lib_16_healthy_library_is_ok_deterministic_and_reuses_fresh_index_without_writing() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let ha = sha(ARTICLE_A.as_bytes());
    let hb = sha(ARTICLE_B.as_bytes());
    write_file(&lib, &format!(".captures/{ha}.txt"), ARTICLE_A);
    write_file(&lib, &format!(".captures/{hb}.txt"), ARTICLE_B);
    write_file(&lib, "projects/unfiled/sources/tide-1.md", &format!("---\naddress: https://example.org/tide\ntitle: The estuary tide\nsha256: {ha}\nhttp_status: 200\n---\n"));
    write_file(&lib, "projects/unfiled/sources/solar-1.md", &format!("---\naddress: https://example.org/solar\ntitle: Solar array output\nsha256: {hb}\nhttp_status: 200\n---\n"));
    write_file(&lib, "projects/unfiled/claims/lag.md", "---\nstatement: The estuary tide lags by about 62 minutes.\nsources: [tide-1]\nquote: \"found a lag of about 62 minutes\"\n---\n");
    write_file(&lib, "projects/unfiled/claims/solar.md", "---\nstatement: Cleaning dust lifted weekly solar output by four percent.\nsources: [solar-1]\nquote: \"Dust cleaning lifted weekly output by four percent\"\n---\n");
    write_file(&lib, "projects/unfiled/pages/overview.md", "---\ntitle: Overview\n---\n# Overview\n\nTides lag upriver [c-lag].\n");

    let arg = lib_arg(&lib);
    let before = snapshot(&lib);

    // Without .cache/index.json: reads files in memory and writes nothing.
    let (j, code) = run_json(&["library", "health", "--library", &arg]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["verdict"], "ok");
    assert_eq!(j["used_index"], false);
    assert_eq!(j["counts"]["sources"], 2);
    assert_eq!(j["counts"]["claims"], 2);
    assert_eq!(j["counts"]["pages"], 1);
    assert_eq!(j["counts"]["issues"], 0);
    assert_eq!(snapshot(&lib), before, "missing index must not be written by library health");

    // Build the index, then verify library health reuses it and writes nothing.
    let (_, _, code) = run(&["cache", "rebuild", "--library", &arg]);
    assert_eq!(code, 0);
    let indexed_before = snapshot(&lib);
    let (j, code) = run_json(&["library", "health", "--library", &arg]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["verdict"], "ok");
    assert_eq!(j["used_index"], true);
    assert_eq!(snapshot(&lib), indexed_before);

    // Deterministic output across repeated runs.
    let (first, _, code1) = run(&["library", "health", "--library", &arg]);
    let (second, _, code2) = run(&["library", "health", "--library", &arg]);
    assert_eq!((code1, first), (code2, second));

    // Adding a new file makes .cache/index.json stale: library health reads fresh files without modifying .cache/index.json.
    write_file(&lib, "projects/unfiled/sources/uncaptured.md", "---\naddress: https://example.org/new\ntitle: New page\n---\n");
    let stale_before = snapshot(&lib);
    let (j, code) = run_json(&["library", "health", "--library", &arg]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["verdict"], "noted");
    assert_eq!(j["used_index"], false);
    assert_eq!(j["sources_without_text"].as_array().unwrap().len(), 1);
    assert_eq!(j["sources_without_text"][0]["path"], "projects/unfiled/sources/uncaptured.md");
    assert_eq!(snapshot(&lib), stale_before, "stale index must not be overwritten by library health");
}

#[test]
fn lib_16_reports_duplicate_sources_by_address_hash_and_title() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let ha = sha(ARTICLE_A.as_bytes());
    let hb = sha(ARTICLE_B.as_bytes());
    write_file(&lib, &format!(".captures/{ha}.txt"), ARTICLE_A);
    write_file(&lib, &format!(".captures/{hb}.txt"), ARTICLE_B);

    // Same normalised address (different casing, trailing slash, fragment).
    write_file(&lib, "projects/unfiled/sources/addr-1.md", &format!("---\naddress: HTTPS://Example.org/tide/#top\ntitle: Tide copy one\nsha256: {ha}\n---\n"));
    write_file(&lib, "projects/unfiled/sources/addr-2.md", &format!("---\naddress: https://example.org/tide/\ntitle: Tide copy two\nsha256: {hb}\n---\n"));

    // Same captured text hash across different URLs and titles.
    write_file(&lib, "projects/unfiled/sources/hash-1.md", &format!("---\naddress: https://mirror-a.example/article\ntitle: Mirror alpha\nsha256: {ha}\n---\n"));
    write_file(&lib, "projects/unfiled/sources/hash-2.md", &format!("---\naddress: https://mirror-b.example/article\ntitle: Mirror beta\nsha256: {ha}\n---\n"));

    // Same normalised explicit title (>= 3 words).
    write_file(&lib, "projects/unfiled/sources/title-1.md", "---\naddress: https://site-a.example/post\ntitle: \"Harbour Wall Tidal Measurements\"\n---\n");
    write_file(&lib, "projects/unfiled/sources/title-2.md", "---\naddress: https://site-b.example/post\ntitle: \"harbour wall tidal measurements.\"\n---\n");

    // Generic 2-word title should NOT be flagged as duplicate.
    write_file(&lib, "projects/unfiled/sources/short-1.md", &format!("---\naddress: https://a.example/report\ntitle: Annual Report\nsha256: {hb}\n---\n"));
    write_file(&lib, "projects/unfiled/sources/short-2.md", "---\naddress: https://b.example/report\ntitle: Annual Report\n---\n");

    let before = snapshot(&lib);
    let (j, code) = run_json(&["library", "health", "--library", &lib_arg(&lib)]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["verdict"], "noted");
    let groups = j["duplicate_sources"].as_array().unwrap();

    let has_group = |expected_paths: &[&str], reason_substr: &str| {
        groups.iter().any(|g| {
            let paths: Vec<&str> = g["paths"].as_array().unwrap().iter().filter_map(|p| p.as_str()).collect();
            let reasons: Vec<&str> = g["reasons"].as_array().unwrap().iter().filter_map(|r| r.as_str()).collect();
            expected_paths.iter().all(|p| paths.contains(p)) && reasons.iter().any(|r| r.contains(reason_substr))
        })
    };
    assert!(has_group(&["projects/unfiled/sources/addr-1.md", "projects/unfiled/sources/addr-2.md"], "same normalised address"), "{groups:?}");
    assert!(has_group(&["projects/unfiled/sources/addr-1.md", "projects/unfiled/sources/hash-1.md", "projects/unfiled/sources/hash-2.md"], "same captured text hash"), "{groups:?}");
    assert!(has_group(&["projects/unfiled/sources/title-1.md", "projects/unfiled/sources/title-2.md"], "same normalised title"), "{groups:?}");
    assert!(!has_group(&["projects/unfiled/sources/short-1.md", "projects/unfiled/sources/short-2.md"], "same normalised title"), "{groups:?}");
    assert_eq!(snapshot(&lib), before);
}

#[test]
fn lib_16_reports_duplicate_claims_and_skips_contradictions_and_superseded() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");

    // Same normalised statement.
    write_file(&lib, "projects/unfiled/claims/exact-1.md", "---\nstatement: \"The estuary tide lags by about 62 minutes.\"\nsources: [tide-1]\nquote: \"lag of about 62 minutes\"\n---\n");
    write_file(&lib, "projects/unfiled/claims/exact-2.md", "---\nstatement: \"the estuary tide lags by about 62 minutes\"\nsources: [tide-2]\nquote: \"sixty-two minute lag\"\n---\n");

    // Same source and normalised quote, different statements.
    write_file(&lib, "projects/unfiled/claims/quote-1.md", "---\nstatement: Spring rivers widen tidal delay.\nsources: [s-tide-1]\nquote: \"The lag grows in spring.\"\n---\n");
    write_file(&lib, "projects/unfiled/claims/quote-2.md", "---\nstatement: Seasonal runoff increases high-water offset.\nsources: [tide-1]\nquote: \"the lag grows in spring\"\n---\n");

    // High plain-word overlap (>= 75% Jaccard, no conflicting numbers).
    write_file(&lib, "projects/unfiled/claims/near-1.md", "---\nstatement: Photovoltaic panels mounted south produced steady daytime output across four winter weeks.\nsources: [solar-1]\nquote: \"steady daytime output\"\n---\n");
    write_file(&lib, "projects/unfiled/claims/near-2.md", "---\nstatement: Photovoltaic panels mounted south produced steady daytime output across four winter weeks overall.\nsources: [solar-2]\nquote: \"winter field output\"\n---\n");

    // Conflicting numbers with otherwise identical wording -> NOT flagged as a duplicate.
    write_file(&lib, "projects/unfiled/claims/conflict-1.md", "---\nstatement: Engineers measured battery cycle life during alpine testing at 450 cycles.\nsources: [lab-1]\nquote: \"450 cycles\"\n---\n");
    write_file(&lib, "projects/unfiled/claims/conflict-2.md", "---\nstatement: Engineers measured battery cycle life during alpine testing at 820 cycles.\nsources: [lab-2]\nquote: \"820 cycles\"\n---\n");

    // Superseded claim and its replacement -> NOT flagged as duplicates.
    write_file(&lib, "projects/unfiled/claims/old-metric.md", "---\nstatement: Coastal buoys recorded average wave height of two metres.\nsources: [buoy-1]\nquote: \"average wave height of two metres\"\n---\n");
    write_file(&lib, "projects/unfiled/claims/new-metric.md", "---\nstatement: Coastal buoys recorded average wave height of two metres.\nsources: [buoy-1]\nquote: \"average wave height of two metres\"\nsupersedes: [old-metric]\n---\n");

    let (j, code) = run_json(&["library", "health", "--library", &lib_arg(&lib)]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["verdict"], "noted");
    assert_eq!(j["counts"]["superseded_claims"], 1);
    let groups = j["duplicate_claims"].as_array().unwrap();

    let has_pair = |a: &str, b: &str, reason_substr: &str| {
        groups.iter().any(|g| {
            let paths: Vec<&str> = g["paths"].as_array().unwrap().iter().filter_map(|p| p.as_str()).collect();
            let reasons: Vec<&str> = g["reasons"].as_array().unwrap().iter().filter_map(|r| r.as_str()).collect();
            paths.contains(&a) && paths.contains(&b) && reasons.iter().any(|r| r.contains(reason_substr))
        })
    };
    assert!(has_pair("projects/unfiled/claims/exact-1.md", "projects/unfiled/claims/exact-2.md", "same normalised statement"), "{groups:?}");
    assert!(has_pair("projects/unfiled/claims/quote-1.md", "projects/unfiled/claims/quote-2.md", "same source and normalised quote"), "{groups:?}");
    assert!(has_pair("projects/unfiled/claims/near-1.md", "projects/unfiled/claims/near-2.md", "high statement word overlap"), "{groups:?}");
    assert!(!has_pair("projects/unfiled/claims/conflict-1.md", "projects/unfiled/claims/conflict-2.md", ""), "conflicting numbers must not be reported as duplicates: {groups:?}");
    assert!(!has_pair("projects/unfiled/claims/old-metric.md", "projects/unfiled/claims/new-metric.md", ""), "superseded claim must not be reported as duplicate of replacement: {groups:?}");
}

#[test]
fn lib_16_reports_claims_without_quote_and_sources_without_captured_text() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let good_hash = sha(ARTICLE_A.as_bytes());
    let altered_hash = sha(b"original content");
    write_file(&lib, &format!(".captures/{good_hash}.txt"), ARTICLE_A);
    write_file(&lib, &format!(".captures/{altered_hash}.txt"), "tampered content");

    write_file(&lib, "projects/unfiled/sources/good.md", &format!("---\naddress: https://example.org/good\ntitle: Good source\nsha256: {good_hash}\nhttp_status: 200\n---\n"));
    write_file(&lib, "projects/unfiled/sources/no-hash.md", "---\naddress: https://example.org/no-hash\ntitle: Never captured\n---\n");
    write_file(&lib, "projects/unfiled/sources/missing.md", &format!("---\naddress: https://example.org/missing\ntitle: Captured elsewhere\nsha256: {}\n---\n", "b".repeat(64)));
    write_file(&lib, "projects/unfiled/sources/altered.md", &format!("---\naddress: https://example.org/altered\ntitle: Altered capture\nsha256: {altered_hash}\n---\n"));
    write_file(&lib, "projects/unfiled/sources/failed.md", "---\naddress: https://example.org/failed\ntitle: Failed fetch\ncapture: failed\nreason: HTTP 404\n---\n");
    write_file(&lib, "projects/unfiled/sources/paywall.md", &format!("---\naddress: https://example.org/paywall\ntitle: Paywalled\nsha256: {good_hash}\ncitable: no\nreason: paywalled\n---\n"));

    write_file(&lib, "projects/unfiled/claims/quoted.md", "---\nstatement: Quoted claim.\nsources: [good]\nquote: \"found a lag\"\n---\n");
    write_file(&lib, "projects/unfiled/claims/no-quote.md", "---\nstatement: Missing quote claim.\nsources: [good]\n---\n");
    write_file(&lib, "projects/unfiled/claims/blank-quote.md", "---\nstatement: Blank quote claim.\nsources: [good]\nquote: \"   \"\n---\n");
    write_file(&lib, "projects/unfiled/claims/old-unquoted.md", "---\nstatement: Retired claim without quote.\nsources: [good]\n---\n");
    write_file(&lib, "projects/unfiled/claims/replacement.md", "---\nstatement: Active replacement.\nsources: [good]\nquote: \"estuary turns later\"\nsupersedes: [old-unquoted]\n---\n");

    let (j, code) = run_json(&["library", "health", "--library", &lib_arg(&lib)]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["verdict"], "noted");

    let no_quote: Vec<&str> = j["claims_without_quote"].as_array().unwrap().iter().map(|c| c["path"].as_str().unwrap()).collect();
    assert_eq!(no_quote, vec!["projects/unfiled/claims/blank-quote.md", "projects/unfiled/claims/no-quote.md"]);

    let no_text: BTreeMap<&str, &str> = j["sources_without_text"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["path"].as_str().unwrap(), s["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(no_text.get("projects/unfiled/sources/good.md"), None);
    assert_eq!(no_text.get("projects/unfiled/sources/no-hash.md"), Some(&"no_hash"));
    assert_eq!(no_text.get("projects/unfiled/sources/missing.md"), Some(&"missing_capture"));
    assert_eq!(no_text.get("projects/unfiled/sources/altered.md"), Some(&"altered_capture"));
    assert_eq!(no_text.get("projects/unfiled/sources/failed.md"), Some(&"capture_failed"));
    assert_eq!(no_text.get("projects/unfiled/sources/paywall.md"), Some(&"not_citable"));
}

#[test]
fn lib_16_reports_pages_citing_superseded_claims_and_skips_code_fences() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    write_file(&lib, "projects/unfiled/claims/v1.md", "---\nstatement: Early lag estimate.\nsources: [tide-1]\nquote: \"lag\"\n---\n");
    write_file(&lib, "projects/unfiled/claims/v2.md", "---\nstatement: Revised lag estimate.\nsources: [tide-1]\nquote: \"lag of about 62 minutes\"\nsupersedes: [c-v1]\n---\n");
    write_file(&lib, "projects/unfiled/claims/v3.md", "---\nstatement: Final lag estimate.\nsources: [tide-1]\nquote: \"found a lag of about 62 minutes\"\nsupersedes:\n  - claims/v2.md\n---\n");
    write_file(
        &lib,
        "projects/unfiled/pages/tides.md",
        "---\ntitle: Tides\n---\n# Tides\n\nOld prose cites the first claim [c-v1].\nAnother line cites the second [c-v2] and current [c-v3].\n```\nExample marker inside code fence [c-v1].\n```\n",
    );

    let (out, _, code) = run(&["library", "health", "--library", &lib_arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("pages citing a superseded claim (2):"), "{out}");
    assert!(out.contains("projects/unfiled/pages/tides.md:6  cites [c-v1] (projects/unfiled/claims/v1.md), superseded by projects/unfiled/claims/v3.md"), "{out}");
    assert!(out.contains("projects/unfiled/pages/tides.md:7  cites [c-v2] (projects/unfiled/claims/v2.md), superseded by projects/unfiled/claims/v3.md"), "{out}");
    assert!(out.contains("verdict: noted:"), "{out}");
    assert!(out.contains("next: update the listed page markers to the superseding claim"), "{out}");

    let (j, code) = run_json(&["library", "health", "--library", &lib_arg(&lib)]);
    assert_eq!(code, 0, "{j}");
    let cited = j["pages_citing_superseded"].as_array().unwrap();
    assert_eq!(cited.len(), 2, "{cited:?}");
    assert_eq!(cited[0]["page"], "projects/unfiled/pages/tides.md");
    assert_eq!(cited[0]["line"], 6);
    assert_eq!(cited[0]["claim"], "c-v1");
    assert_eq!(cited[0]["claim_path"], "projects/unfiled/claims/v1.md");
    assert_eq!(cited[0]["superseded_by"][0], "projects/unfiled/claims/v3.md");
    assert_eq!(cited[1]["line"], 7);
    assert_eq!(cited[1]["claim"], "c-v2");
    assert_eq!(cited[1]["superseded_by"][0], "projects/unfiled/claims/v3.md");
}

#[test]
fn lib_16_project_filter_errors_and_help_follow_command_contract() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    write_file(
        &lib,
        ".local/projects.toml",
        "library = \"a1b2c3\"\n\n[projects.alpha]\nname = \"Alpha\"\nseparate = false\nfolders = []\n\n[projects.beta]\nname = \"Beta\"\nseparate = false\nfolders = []\n",
    );
    write_file(&lib, "projects/alpha/sources/a.md", "---\nproject: alpha\naddress: https://example.org/a\ntitle: Alpha source\n---\n");
    write_file(&lib, "projects/beta/sources/b.md", "---\nproject: beta\naddress: https://example.org/b\ntitle: Beta source\n---\n");
    write_file(&lib, "projects/alpha/claims/old.md", "---\nproject: alpha\nstatement: Old alpha claim.\nsources: [a]\nquote: \"q\"\n---\n");
    write_file(&lib, "projects/beta/claims/new.md", "---\nproject: beta\nstatement: Cross-project replacement.\nsources: [b]\nquote: \"q\"\nsupersedes: [old]\n---\n");
    write_file(&lib, "projects/alpha/pages/alpha.md", "---\nproject: alpha\ntitle: Alpha\n---\nCites [c-old].\n");

    let (j, code) = run_json(&["library", "health", "--project", "alpha", "--library", &lib_arg(&lib)]);
    let left_out = j["cannot_tell"].to_string();
    assert!(left_out.contains("records outside the folder of project `alpha` were skipped") && !left_out.contains("without a `project` field"), "{left_out}");
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["counts"]["sources"], 1);
    assert_eq!(j["sources_without_text"].as_array().unwrap().len(), 1);
    assert_eq!(j["sources_without_text"][0]["path"], "projects/alpha/sources/a.md");
    assert_eq!(j["pages_citing_superseded"].as_array().unwrap().len(), 1);
    assert!(j["cannot_tell"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().contains("project `alpha`")));

    // Positional arguments are refused with exit 2.
    let (out, _, code) = run(&["library", "health", "unexpected", "--library", &lib_arg(&lib)]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("verdict: error:") && out.contains("next: "), "{out}");

    // A regular file as --library is refused with exit 2.
    let not_a_dir = t.path().join("file.txt");
    std::fs::write(&not_a_dir, "not a directory").unwrap();
    let (out, _, code) = run(&["library", "health", "--library", &lib_arg(&not_a_dir)]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("verdict: error:") && out.contains("not a directory"), "{out}");

    // Help works for `library health --help`.
    let (out, _, code) = run(&["library", "health", "--help"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Usage: delphi library health"), "{out}");
}
