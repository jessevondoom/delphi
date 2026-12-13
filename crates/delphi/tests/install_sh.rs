//! `install.sh` against a fake `curl`, a stub `gh` and a `PATH` of only the tools it needs: spec 154 §2, which amends the tiers
//! of specs/076 section 3.3. The build record each test serves is GitHub's real answer for one v0.7.3 asset
//! (`fixtures/build-record-v0.7.3-aarch64-apple-darwin.json`, captured unchanged), or a mutation of it. A stub hasher reports
//! that asset's SHA-256 for the test archive, since the real 0.7.3 tarball is not committed.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

const FIXTURE: &str = include_str!("fixtures/build-record-v0.7.3-aarch64-apple-darwin.json");
/// The SHA-256 of `delphi-v0.7.3-aarch64-apple-darwin.tar.gz`, one of the fixture's subjects.
const DIGEST: &str = "8f894139d96602c1517b78e73040bea06494fc2cf3005e49fe79ee440d2ad90c";
const VERSION: &str = "v0.7.3";
const TARGETS: [&str; 4] = ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"];

/// Serves `releases/latest`, the downloads (honouring `-o`) and `attestations/sha256:<hex>` with the status and body the test
/// chose, and logs every URL it is asked for.
const CURL: &str = r#"#!/bin/sh
out=""; fmt=""; url=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out="$2"; shift ;;
    -w) fmt="$2"; shift ;;
    -H|--proto) shift ;;
    http*) url="$1" ;;
  esac
  shift
done
printf '%s\n' "$url" >> "$STUB_LOG"
case "$url" in
  */releases/latest) printf '{"tag_name": "v0.7.3"}\n' ;;
  */attestations/*)
    if [ "$STUB_REC_STATUS" = 000 ]; then [ -z "$fmt" ] || printf 000; exit 7; fi
    cp "$STUB_REC_BODY" "$out"; printf '%s' "$STUB_REC_STATUS" ;;
  *.tar.gz|*.sha256) f="${url##*/}"; [ -f "$STUB_FIXTURE/$f" ] || exit 22; cp "$STUB_FIXTURE/$f" "$out" ;;
  *) exit 22 ;;
esac
"#;

const GH: &str = r#"#!/bin/sh
case "$1" in
  auth) exit "$STUB_AUTH_RC" ;;
  api)
    case "$2" in
      */releases/latest) echo v0.7.3 ;;
      */attestations/*) [ -z "$STUB_API_ERR" ] || echo "$STUB_API_ERR" >&2; [ -z "$STUB_API_OUT" ] || echo "$STUB_API_OUT"; exit "$STUB_API_RC" ;;
    esac
    exit 0 ;;
  attestation) exit "$STUB_VERIFY_RC" ;;
  release)
    pattern=""; dir=""
    while [ $# -gt 0 ]; do
      case "$1" in --pattern) pattern="$2"; shift ;; --dir) dir="$2"; shift ;; esac
      shift
    done
    cp "$STUB_FIXTURE/$pattern" "$dir/$pattern" ;;
esac
"#;

/// Reports the fixture's digest for whatever it is asked to hash.
const HASHER: &str = "#!/bin/sh\nfor a; do f=\"$a\"; done\nprintf '%s  %s\\n' \"$STUB_DIGEST\" \"$f\"\n";

/// The program in the archive: run with any argument, it writes a marker holding what install.sh had printed by then.
const PROGRAM: &str = "#!/bin/sh\n{ printf 'ran: %s\\n' \"$*\"; cat \"$STUB_OUT\"; } >> \"$STUB_MARKER\"\necho unsigned\n";

/// What install.sh (and the fakes) need, linked into the test's own `PATH`.
const TOOLS: &[&str] = &["sh", "tar", "gzip", "mktemp", "rm", "cut", "tr", "sed", "grep", "head", "mkdir", "cp", "chmod", "mv", "uname", "awk", "base64", "cat", "find"];

const FOUND: &str = "Build record found: GitHub holds a record that this repository's release workflow built this exact file for v0.7.3. (Looked up without the gh CLI: the record's own signature was not checked on this machine.)";
const MISMATCH: &str = "GitHub holds a build record for this file, but it does not say this repository's release workflow built it for v0.7.3. Nothing was installed.";
const SKIP_TEXT: &str = "Or run it again with DELPHI_SKIP_ATTESTATION=1 to install on the checksum alone. Nothing was installed.";

fn write_exec(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn tool(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap()).map(|d| d.join(name)).find(|p| p.is_file())
}

#[derive(Clone, Copy, PartialEq)]
enum Gh {
    Missing,
    SignedOut,
    SignedIn,
}

struct Case {
    gh: Gh,
    rec_status: &'static str,
    rec_body: String,
    api_out: &'static str,
    api_err: &'static str,
    api_rc: &'static str,
    verify_rc: &'static str,
    env: Vec<(&'static str, String)>,
    drop: Vec<&'static str>,
    app: bool,
}

impl Case {
    fn new(gh: Gh) -> Self {
        Case { gh, rec_status: "200", rec_body: FIXTURE.to_string(), api_out: "1", api_err: "", api_rc: "0", verify_rc: "0", env: vec![], drop: vec![], app: false }
    }
    fn record(mut self, status: &'static str, body: impl Into<String>) -> Self {
        self.rec_status = status;
        self.rec_body = body.into();
        self
    }
    fn env(mut self, k: &'static str, v: &str) -> Self {
        self.env.push((k, v.to_string()));
        self
    }
}

struct Run {
    ok: bool,
    out: String,
    installed: bool,
    /// What install.sh had printed when the program first ran; `None` when it never ran.
    marker: Option<String>,
    log: String,
    home: tempfile::TempDir,
}

fn run(c: Case) -> Run {
    let d = tempfile::tempdir().unwrap();
    let (fx, bin, dest, home) = (d.path().join("fx"), d.path().join("bin"), d.path().join("dest"), d.path().join("home"));
    for p in [&fx, &bin, &home] {
        std::fs::create_dir_all(p).unwrap();
    }
    for target in TARGETS {
        let top = format!("delphi-{VERSION}-{target}");
        std::fs::create_dir_all(fx.join(&top)).unwrap();
        write_exec(&fx.join(&top).join("delphi"), PROGRAM);
        if c.app && target == "aarch64-apple-darwin" {
            std::fs::create_dir_all(fx.join(&top).join("Delphi.app/Contents/MacOS")).unwrap();
            write_exec(&fx.join(&top).join("Delphi.app/Contents/MacOS/delphi-app"), "#!/bin/sh\nexit 0\n");
        }
        let name = format!("{top}.tar.gz");
        let st = Command::new("tar").args(["-czf", &name, &top]).current_dir(&fx).status().unwrap();
        assert!(st.success());
        std::fs::write(fx.join(format!("{name}.sha256")), format!("{DIGEST}  {name}\n")).unwrap();
    }
    // With the app case a stub `uname` says macOS, so the real one is not linked (writing through the link would hit the real file).
    for t in TOOLS.iter().filter(|t| !c.drop.contains(t) && !(c.app && **t == "uname")) {
        if let Some(p) = tool(t) {
            std::os::unix::fs::symlink(p, bin.join(t)).unwrap();
        }
    }
    write_exec(&bin.join("curl"), CURL);
    write_exec(&bin.join("sha256sum"), HASHER);
    write_exec(&bin.join("shasum"), HASHER);
    if c.gh != Gh::Missing {
        write_exec(&bin.join("gh"), GH);
    }
    if c.app {
        write_exec(&bin.join("uname"), "#!/bin/sh\ncase \"$1\" in -s) echo Darwin ;; -m) echo arm64 ;; *) echo Darwin ;; esac\n");
    }
    let (body, log, out_f, err_f, marker) = (d.path().join("record.json"), d.path().join("curl.log"), d.path().join("out.txt"), d.path().join("err.txt"), d.path().join("marker"));
    std::fs::write(&body, &c.rec_body).unwrap();
    std::fs::write(&log, "").unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh");
    let mut cmd = Command::new(tool("sh").unwrap());
    cmd.arg(script)
        .args(["--no-setup", "--dir"])
        .arg(&dest)
        .env_clear()
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("DELPHI_HOME", d.path().join("dh"))
        .env("STUB_FIXTURE", &fx)
        .env("STUB_LOG", &log)
        .env("STUB_OUT", &out_f)
        .env("STUB_MARKER", &marker)
        .env("STUB_DIGEST", DIGEST)
        .env("STUB_REC_STATUS", c.rec_status)
        .env("STUB_REC_BODY", &body)
        .env("STUB_AUTH_RC", if c.gh == Gh::SignedIn { "0" } else { "1" })
        .env("STUB_API_OUT", c.api_out)
        .env("STUB_API_ERR", c.api_err)
        .env("STUB_API_RC", c.api_rc)
        .env("STUB_VERIFY_RC", c.verify_rc)
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(&out_f).unwrap())
        .stderr(std::fs::File::create(&err_f).unwrap());
    // env_clear drops GH_TOKEN, GITHUB_TOKEN and every DELPHI_* the machine running the tests may have set.
    for (k, v) in &c.env {
        cmd.env(k, v);
    }
    let ok = cmd.status().unwrap().success();
    let out = format!("{}{}", std::fs::read_to_string(&out_f).unwrap(), std::fs::read_to_string(&err_f).unwrap());
    Run { ok, out, installed: dest.join("delphi").exists(), marker: std::fs::read_to_string(&marker).ok(), log: std::fs::read_to_string(&log).unwrap(), home: d }
}

/// AC-I1b: a refusal installs nothing and never ran the program.
fn assert_refused(r: &Run, what: &str) {
    assert!(!r.ok && !r.installed, "{what}: refused: {}", r.out);
    assert!(r.marker.is_none(), "{what}: the program ran before a pass: {:?}", r.marker);
}

/// AC-I1b: a pass installs, and the program first ran after `pass` was printed.
fn assert_installed(r: &Run, pass: &str) {
    assert!(r.ok && r.installed, "installed: {}", r.out);
    let m = r.marker.as_deref().expect("the program ran once installed");
    assert!(m.contains(pass), "the program ran only after {pass:?}; it saw: {m}");
}

/// §2.2's refusal, with its reason and cure.
fn assert_why(r: &Run, what: &str, reason: &str, cure: &str) {
    assert_refused(r, what);
    let line = format!("Who built this download cannot be checked: {reason}. {cure} {SKIP_TEXT}");
    assert!(r.out.contains(&line), "{what}: wanted {line:?} in {}", r.out);
    assert_plain(r, what);
}

const NO_RECORD: (&str, &str) = ("GitHub has no build record for this file, so this release cannot be checked", "Install a release that has one (the latest usually does), or, for a private copy of Delphi whose plan cannot make build records, use the option below.");
const UNREADABLE: (&str, &str) = ("GitHub's answer could not be read on this machine", "Install gh and run gh auth login, then run this again.");
const RATE_LIMIT: (&str, &str) = ("GitHub allows 60 lookups an hour from one address without signing in, and that limit was reached", "Wait an hour, or install gh and run gh auth login, then run this again.");
const UNAVAILABLE: (&str, &str) = ("GitHub could not be asked", "Check the connection and run this again, or install gh and run gh auth login.");

/// AC-all: what the tester reads on these paths names no spec, seat, family, carrier, attestation or Sigstore (the variable
/// `DELPHI_SKIP_ATTESTATION` aside).
fn assert_plain(r: &Run, what: &str) {
    let text = r.out.replace("DELPHI_SKIP_ATTESTATION", "").to_lowercase();
    for word in ["attestation", "sigstore", "seat", "family", "carrier", "spec "] {
        assert!(!text.contains(word), "{what}: {word:?} in {}", r.out);
    }
}

// ---- the fixture and its mutations ----

fn b64_decode(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64"),
    };
    let bytes: Vec<u8> = s.bytes().filter(|c| *c != b'=').map(val).collect();
    let mut out = Vec::new();
    for chunk in bytes.chunks(4) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, v)| n | (u32::from(*v) << (18 - 6 * i)));
        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    out
}

fn b64_encode(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in b.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, v)| n | (u32::from(*v) << (16 - 8 * i)));
        for i in 0..4 {
            out.push(if i <= chunk.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn outer() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn statement_text(o: &Value, i: usize) -> String {
    String::from_utf8(b64_decode(o["attestations"][i]["bundle"]["dsseEnvelope"]["payload"].as_str().unwrap())).unwrap()
}

fn with_statement_text(mut o: Value, i: usize, text: &str) -> Value {
    o["attestations"][i]["bundle"]["dsseEnvelope"]["payload"] = Value::String(b64_encode(text.as_bytes()));
    o
}

/// The fixture with its one record's statement changed by `f`.
fn statement(f: impl Fn(&mut Value)) -> String {
    let o = outer();
    let mut st: Value = serde_json::from_str(&statement_text(&o, 0)).unwrap();
    f(&mut st);
    with_statement_text(o, 0, &st.to_string()).to_string()
}

fn workflow(st: &mut Value) -> &mut Value {
    &mut st["predicate"]["buildDefinition"]["externalParameters"]["workflow"]
}

fn anon(body: impl Into<String>) -> Run {
    run(Case::new(Gh::Missing).record("200", body))
}

#[test]
fn spec_154_fixture_is_the_real_answer_and_names_this_release() {
    let o = outer();
    assert_eq!(o["attestations"].as_array().unwrap().len(), 1);
    assert_eq!(o["attestations"][0]["bundle"]["dsseEnvelope"]["payloadType"], "application/vnd.in-toto+json");
    let st: Value = serde_json::from_str(&statement_text(&o, 0)).unwrap();
    assert_eq!(st["predicateType"], "https://slsa.dev/provenance/v1");
    assert!(st["subject"].as_array().unwrap().iter().any(|s| s["digest"]["sha256"] == DIGEST));
    let mut st = st;
    let w = workflow(&mut st).clone();
    assert_eq!((w["path"].as_str(), w["repository"].as_str(), w["ref"].as_str()), (Some(".github/workflows/release.yml"), Some("https://github.com/jessevondoom/delphi"), Some("refs/tags/v0.7.3")));
    // The mutation helpers round-trip the real payload.
    assert_eq!(b64_encode(&b64_decode(o["attestations"][0]["bundle"]["dsseEnvelope"]["payload"].as_str().unwrap())), o["attestations"][0]["bundle"]["dsseEnvelope"]["payload"].as_str().unwrap());
}

/// AC-I1a, AC-I1c: with gh missing, and with gh signed out, the real answer for this file's digest installs and prints the
/// "Build record found" line; the lookup went to api.github.com for that digest.
#[test]
fn spec_154_ac_i1c_the_real_record_installs_without_gh_and_signed_out() {
    for gh in [Gh::Missing, Gh::SignedOut] {
        let r = run(Case::new(gh));
        assert_installed(&r, FOUND);
        assert!(r.out.contains(FOUND), "{}", r.out);
        assert!(r.log.lines().any(|l| l == format!("https://api.github.com/repos/jessevondoom/delphi/attestations/sha256:{DIGEST}")), "{}", r.log);
        assert!(r.log.contains("/releases/latest") && r.log.contains(&format!("/releases/download/{VERSION}/delphi-{VERSION}-")), "{}", r.log);
        assert_plain(&r, "found");
    }
}

/// AC-I1d: a record for this file that names another workflow, repository or tag stops the install with the "from elsewhere"
/// message, and never falls through.
#[test]
fn spec_154_ac_i1d_a_record_from_elsewhere_stops() {
    for (what, body) in [
        ("workflow", statement(|st| workflow(st)["path"] = ".github/workflows/ci.yml".into())),
        ("repository", statement(|st| workflow(st)["repository"] = "https://github.com/someone/else".into())),
        ("tag", statement(|st| workflow(st)["ref"] = "refs/tags/v0.7.2".into())),
    ] {
        let r = anon(body);
        assert_refused(&r, what);
        assert!(r.out.contains(MISMATCH), "{what}: {}", r.out);
        assert_plain(&r, what);
    }
    // The repository is compared in lower case.
    assert_installed(&anon(statement(|st| workflow(st)["repository"] = "https://github.com/JesseVonDoom/Delphi".into())), FOUND);
}

/// AC-I1d: a shape the reader does not fully accept refuses as unreadable, and a record of another file is `absent`.
#[test]
fn spec_154_ac_i1d_a_shape_it_does_not_accept_refuses() {
    let mut payload_type = outer();
    payload_type["attestations"][0]["bundle"]["dsseEnvelope"]["payloadType"] = "application/json".into();
    let truncated = &FIXTURE[..FIXTURE.len() / 2];
    let outside = statement(|st| {
        let w = workflow(st).clone();
        st["predicate"]["buildDefinition"]["externalParameters"].as_object_mut().unwrap().remove("workflow");
        st["predicate"]["buildDefinition"]["externalParameters"]["other"] = w;
    });
    let dotted = statement(|st| {
        let w = workflow(st).clone();
        st["predicate"]["buildDefinition"]["externalParameters"].as_object_mut().unwrap().remove("workflow");
        st["predicate"]["buildDefinition.externalParameters.workflow"] = w;
    });
    for (what, body) in [
        ("payloadType", payload_type.to_string()),
        ("predicateType", statement(|st| st["predicateType"] = "https://slsa.dev/provenance/v0.2".into())),
        ("no workflow", statement(|st| {
            st["predicate"]["buildDefinition"]["externalParameters"].as_object_mut().unwrap().remove("workflow");
        })),
        ("truncated", truncated.to_string()),
        ("outside its nesting", outside),
        ("a dotted key posing as nesting", dotted),
        ("ref is a number", statement(|st| workflow(st)["ref"] = 7.into())),
        ("path is an array", statement(|st| workflow(st)["path"] = serde_json::json!([".github/workflows/release.yml"]))),
    ] {
        assert_why(&anon(body), what, UNREADABLE.0, UNREADABLE.1);
    }
    // A duplicate key on a pinned path (serde cannot write one, so the text is edited).
    let o = outer();
    let text = statement_text(&o, 0);
    let dup = text.replacen("\"ref\":\"refs/tags/v0.7.3\"", "\"ref\":\"refs/tags/v0.7.3\",\"ref\":\"refs/tags/v0.7.3\"", 1);
    assert_ne!(dup, text, "the statement holds the ref as compact JSON");
    assert_why(&anon(with_statement_text(o, 0, &dup).to_string()), "duplicate ref", UNREADABLE.0, UNREADABLE.1);
    // A record whose only subject is another digest: absent.
    let other = statement(|st| st["subject"] = serde_json::json!([{"name": "x", "digest": {"sha256": "0".repeat(64)}}]));
    assert_why(&anon(other), "another file's record", NO_RECORD.0, NO_RECORD.1);
}

/// §2.1 mixed records: a record matching every pinned field passes and the others are ignored; with none matching, a record
/// for this file with other fields gives the "from elsewhere" stop.
#[test]
fn spec_154_ac_i1d_mixed_records() {
    let good = outer()["attestations"][0].clone();
    let bad: Value = serde_json::from_str::<Value>(&statement(|st| workflow(st)["path"] = ".github/workflows/ci.yml".into())).unwrap()["attestations"][0].clone();
    let other: Value = serde_json::from_str::<Value>(&statement(|st| st["subject"] = serde_json::json!([{"digest": {"sha256": "1".repeat(64)}}]))).unwrap()["attestations"][0].clone();
    let mut unreadable = good.clone();
    unreadable["bundle"]["dsseEnvelope"]["payloadType"] = "text/plain".into();
    let list = |v: Vec<&Value>| serde_json::json!({ "attestations": v }).to_string();
    assert_installed(&anon(list(vec![&bad, &unreadable, &good])), FOUND);
    let r = anon(list(vec![&other, &bad]));
    assert_refused(&r, "mixed, none matching");
    assert!(r.out.contains(MISMATCH), "{}", r.out);
    assert_why(&anon(list(vec![&other, &unreadable])), "mixed, none readable for this file", UNREADABLE.0, UNREADABLE.1);
}

/// AC-I1e: each outcome that cannot vouch for the file refuses with its reason and cure, and names the skip option.
#[test]
fn spec_154_ac_i1e_each_unavailable_outcome() {
    let cases: Vec<(&str, Run, (&str, &str))> = vec![
        ("404", run(Case::new(Gh::Missing).record("404", r#"{"message": "Not Found", "status": "404"}"#)), NO_RECORD),
        ("empty list", anon(r#"{"attestations": []}"#), NO_RECORD),
        ("403 rate limit", run(Case::new(Gh::Missing).record("403", r#"{"message": "API rate limit exceeded for 192.0.2.1."}"#)), RATE_LIMIT),
        ("429 rate limit", run(Case::new(Gh::Missing).record("429", "secondary rate limit")), RATE_LIMIT),
        ("403 other", run(Case::new(Gh::Missing).record("403", "forbidden")), UNAVAILABLE),
        ("500", run(Case::new(Gh::Missing).record("500", "oops")), UNAVAILABLE),
        ("curl failed", run(Case::new(Gh::Missing).record("000", "")), UNAVAILABLE),
        ("no base64", run(Case { drop: vec!["base64"], ..Case::new(Gh::Missing) }), UNREADABLE),
        ("no awk", run(Case { drop: vec!["awk"], ..Case::new(Gh::Missing) }), UNREADABLE),
        ("not JSON", anon("<html>"), UNREADABLE),
        ("no attestations key", anon(r#"{"records": []}"#), UNREADABLE),
    ];
    for (what, r, (reason, cure)) in cases {
        assert_why(&r, what, reason, cure);
        if reason == NO_RECORD.0 {
            assert!(!r.out.contains("gh auth login"), "{what}: no-record does not suggest gh auth login: {}", r.out);
        }
    }
}

/// AC-I1f: with gh signed in, a verified record installs; a record that does not verify stops even with the skip variable;
/// no record, and any other gh failure, refuse (both changed from running the program to read its release signature).
#[test]
fn spec_154_ac_i1f_signed_in_regressions() {
    let signed = |out: &'static str, err: &'static str, rc: &'static str, verify: &'static str| Case { api_out: out, api_err: err, api_rc: rc, verify_rc: verify, ..Case::new(Gh::SignedIn) };
    let r = run(signed("1", "", "0", "0"));
    assert_installed(&r, "Attestation OK");
    assert!(r.log.is_empty(), "gh downloads; curl is not asked: {}", r.log);
    for skip in [false, true] {
        let mut c = signed("1", "", "0", "1");
        if skip {
            c = c.env("DELPHI_SKIP_ATTESTATION", "1");
        }
        let r = run(c);
        assert_refused(&r, "verify failed");
        assert!(r.out.contains("did not verify") && !r.out.contains("DELPHI_SKIP_ATTESTATION=1"), "the skip option is not offered where it has no effect: {}", r.out);
    }
    assert_why(&run(signed("0", "", "0", "0")), "gh: empty list", NO_RECORD.0, NO_RECORD.1);
    assert_why(&run(signed("", "gh: Not Found (HTTP 404)", "1", "0")), "gh: 404", NO_RECORD.0, NO_RECORD.1);
    assert_why(&run(signed("", "gh: Server Error (HTTP 502)", "1", "0")), "gh: other failure", UNAVAILABLE.0, UNAVAILABLE.1);
    assert_why(&run(signed("", "error connecting to api.github.com", "1", "0")), "gh: no connection", UNAVAILABLE.0, UNAVAILABLE.1);
    // The skip option the refusal names does work there: no record, skipped, installed on the checksum.
    assert_installed(&run(signed("0", "", "0", "0").env("DELPHI_SKIP_ATTESTATION", "1")), "WARNING: DELPHI_SKIP_ATTESTATION=1");
}

/// AC-I1g: the skip variable with gh missing installs on the checksum with today's warning and asks GitHub nothing about the
/// file; DELPHI_INSECURE_TEST behaves as today.
#[test]
fn spec_154_ac_i1g_bypasses() {
    let r = run(Case::new(Gh::Missing).env("DELPHI_SKIP_ATTESTATION", "1"));
    assert_installed(&r, "WARNING: DELPHI_SKIP_ATTESTATION=1, so only the checksum was verified. It cannot tell you who built this file.");
    assert!(!r.log.contains("/attestations/"), "{}", r.log);
    let r = run(Case::new(Gh::Missing).env("DELPHI_INSECURE_TEST", "1"));
    assert_installed(&r, "WARNING: DELPHI_INSECURE_TEST=1");
    assert!(!r.log.contains("/attestations/"), "{}", r.log);
}

/// AC-I1h: with a mirror for the releases API and the downloads, the lookup still goes to api.github.com, never the mirror.
#[test]
fn spec_154_ac_i1h_the_lookup_never_goes_to_a_mirror() {
    let r = run(Case::new(Gh::Missing).env("DELPHI_API", "https://mirror.example/api").env("DELPHI_DOWNLOAD", "https://mirror.example/dl"));
    assert_installed(&r, FOUND);
    let lookups: Vec<&str> = r.log.lines().filter(|l| l.contains("/attestations/")).collect();
    assert_eq!(lookups, vec![format!("https://api.github.com/repos/jessevondoom/delphi/attestations/sha256:{DIGEST}").as_str()]);
    assert!(r.log.contains("https://mirror.example/dl/"), "the download came from the mirror: {}", r.log);
}

/// AC-I1i: `-h` prints the whole header and nothing below it; the closing hint names `delphi connect`; no `release status`.
#[test]
fn spec_154_ac_i1i_header_hint_and_no_release_status() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh");
    let text = std::fs::read_to_string(&script).unwrap();
    let header: String = text.lines().skip(1).take_while(|l| l.starts_with('#')).map(|l| format!("{l}\n")).collect();
    let out = Command::new("sh").arg(&script).arg("-h").output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), header);
    assert!(header.contains("DELPHI_SKIP_ATTESTATION=1 accepts the checksum alone"), "{header}");
    assert!(header.contains("(without gh, when GitHub holds the release's build record: curl -fsSL"), "{header}");
    assert!(!text.contains("release status"));
    let r = run(Case::new(Gh::Missing));
    assert!(r.out.contains("To use Delphi from another coding tool: delphi connect claude-code (or copilot, codex, agy, gemini)."), "{}", r.out);
}

/// Spec 122 §10.3 (AC-9): on macOS (a stub `uname` says so on any machine), `<home>/app/opt-out` makes the installer leave the
/// desktop app alone and say why; without it the app goes in.
#[test]
fn the_opt_out_file_keeps_the_app_off_and_says_so() {
    let r = run(Case { app: true, ..Case::new(Gh::SignedIn) });
    assert!(r.ok && r.installed, "{}", r.out);
    assert!(r.home.path().join("home/Applications/Delphi.app/Contents/MacOS/delphi-app").is_file(), "without the file the app is installed: {}", r.out);
    let d = tempfile::tempdir().unwrap();
    let dh = d.path().join("dh");
    std::fs::create_dir_all(dh.join("app")).unwrap();
    std::fs::write(dh.join("app/opt-out"), b"").unwrap();
    let r = run(Case { app: true, ..Case::new(Gh::SignedIn) }.env("DELPHI_HOME", dh.to_str().unwrap()));
    assert!(r.ok && r.installed, "the program is still installed: {}", r.out);
    assert!(!r.home.path().join("home/Applications/Delphi.app").exists());
    assert!(r.out.contains("Leaving the desktop app alone") && r.out.contains("app/opt-out"), "{}", r.out);
}
