//! Integration tests for 0.12.0 CLI wiring (ARCH-9, ARCH-10, ARCH-11, GOV-21).

use std::fs;
use std::path::Path;
use std::process::Command;

fn delphi_cmd(home: &Path, lib: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_delphi"));
    cmd.env("HOME", home).env("DELPHI_NEXT_HOME", home).arg("--home").arg(home).arg("--library").arg(lib);
    cmd
}

#[test]
fn arch_9_audit_report_writes_json_compatible_with_handoff() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let lib = tmp.path().join("lib");
    let out = tmp.path().join("audit.json");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&lib).unwrap();

    // Missing Ares receipt is an error.
    let bad = delphi_cmd(&home, &lib)
        .args(["audit-report", "--project", "p1", "--ares-receipt"])
        .arg(tmp.path().join("missing-ares.md"))
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));

    // Empty Ares receipt is an error.
    let empty_ares = tmp.path().join("empty-ares.md");
    fs::write(&empty_ares, "").unwrap();
    let bad_empty = delphi_cmd(&home, &lib)
        .args(["audit-report", "--project", "p1", "--ares-receipt"])
        .arg(&empty_ares)
        .output()
        .unwrap();
    assert_eq!(bad_empty.status.code(), Some(2));

    // Valid run writing JSON consumable by `handoff make`.
    let ares = tmp.path().join("ares.md");
    fs::write(&ares, "Ares review\nverdict: ready abc1234\n").unwrap();
    let res = delphi_cmd(&home, &lib)
        .args(["audit-report", "--project", "p1", "--ares-receipt"])
        .arg(&ares)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(0), "{}", String::from_utf8_lossy(&res.stderr));
    let parsed: serde_json::Value = serde_json::from_str(&fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(parsed["receipts"], 1);
    assert_eq!(parsed["counts"]["ares"], 1);
    assert!(parsed["fingerprint_sha256"].as_str().is_some_and(|s| s.len() == 64));
}

#[test]
fn arch_10_ext_list_stage_and_verify_refuses_unpinned_local_file() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let lib = tmp.path().join("lib");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&lib).unwrap();

    // Initially empty.
    let list0 = delphi_cmd(&home, &lib).args(["ext", "list", "--project", "p1", "--json"]).output().unwrap();
    assert_eq!(list0.status.code(), Some(0));
    let v0: serde_json::Value = serde_json::from_slice(&list0.stdout).unwrap();
    assert_eq!(v0["pending"].as_array().unwrap().len(), 0);

    // Invalid URL (http://) is refused and writes nothing.
    let bad_file = tmp.path().join("bad.json");
    fs::write(
        &bad_file,
        format!(
            r#"[{{"id":"demo","kind":"skill","repo_url":"http://github.com/acme/demo","commit_sha":"{}","manifest_sha256":"{}","capabilities":["read"],"min_delphi_version":"0.11.0","status":"active"}}]"#,
            "a".repeat(40),
            "b".repeat(64)
        ),
    )
    .unwrap();
    let bad = delphi_cmd(&home, &lib).args(["ext", "stage", "--project", "p1", "--file"]).arg(&bad_file).output().unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(!lib.join("projects/p1/ext-pending.json").exists());

    // Valid HTTPS pinned pointer stages inertly.
    let good_file = tmp.path().join("good.json");
    fs::write(
        &good_file,
        format!(
            r#"[{{"id":"demo","kind":"skill","repo_url":"https://github.com/acme/demo","commit_sha":"{}","manifest_sha256":"{}","capabilities":["read"],"min_delphi_version":"0.11.0","status":"active"}}]"#,
            "a".repeat(40),
            "b".repeat(64)
        ),
    )
    .unwrap();
    let ok = delphi_cmd(&home, &lib).args(["ext", "stage", "--project", "p1", "--file"]).arg(&good_file).output().unwrap();
    assert_eq!(ok.status.code(), Some(0), "{}", String::from_utf8_lossy(&ok.stderr));

    let list1 = delphi_cmd(&home, &lib).args(["ext", "list", "--project", "p1", "--json"]).output().unwrap();
    assert_eq!(list1.status.code(), Some(0));
    let v1: serde_json::Value = serde_json::from_slice(&list1.stdout).unwrap();
    assert_eq!(v1["pending"].as_array().unwrap().len(), 1);
    assert_eq!(v1["vetted"].as_object().unwrap().len(), 0);

    // `ext verify` refuses unpinned local files.
    let verify = delphi_cmd(&home, &lib).args(["ext", "verify", "--project", "p1"]).output().unwrap();
    assert_eq!(verify.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&verify.stdout).contains("refuses unpinned local files"));
}

#[test]
fn arch_11_handoff_make_packages_with_manifest_and_refuses_symlink() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let lib = tmp.path().join("lib");
    let demo = tmp.path().join("demo");
    let spec = tmp.path().join("spec.md");
    let review = tmp.path().join("review.html");
    let audit = tmp.path().join("audit.json");
    let out = tmp.path().join("handoff-out");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&lib).unwrap();
    fs::create_dir_all(&demo).unwrap();
    fs::write(demo.join("index.html"), "<h1>Demo</h1>\n").unwrap();
    fs::write(&spec, "# Feature Spec\n").unwrap();
    fs::write(&review, "<html>Review</html>\n").unwrap();

    // Generate audit JSON via `audit-report`.
    let ar = delphi_cmd(&home, &lib).args(["audit-report", "--project", "p1", "--out"]).arg(&audit).output().unwrap();
    assert_eq!(ar.status.code(), Some(0));

    // Package everything with `handoff make`.
    let res = delphi_cmd(&home, &lib)
        .args(["handoff", "make", "--demo"])
        .arg(&demo)
        .arg("--spec")
        .arg(&spec)
        .arg("--review")
        .arg(&review)
        .arg("--audit-report")
        .arg(&audit)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(0), "{}", String::from_utf8_lossy(&res.stdout));
    assert!(out.join("HANDOFF-MANIFEST.json").is_file());
    assert!(out.join("audit-report.json").is_file());
    assert!(out.join("demo/index.html").is_file());
    assert!(out.join("spec/spec.md").is_file());
    assert!(out.join("review/spec-review.html").is_file());

    // Refuse symlink inside demo folder.
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(&spec, demo.join("linked.md")).unwrap();
        let bad_out = tmp.path().join("handoff-bad");
        let bad = delphi_cmd(&home, &lib)
            .args(["handoff", "make", "--demo"])
            .arg(&demo)
            .arg("--spec")
            .arg(&spec)
            .arg("--review")
            .arg(&review)
            .arg("--out")
            .arg(&bad_out)
            .output()
            .unwrap();
        assert_eq!(bad.status.code(), Some(2));
        assert!(!bad_out.exists());
    }
}

#[test]
fn gov_21_release_script_enforces_w10_and_verify_published() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let script = repo_root.join("scripts/release-test.sh");
    assert!(script.is_file(), "expected {} to exist", script.display());
    let out = Command::new("bash").arg(&script).output().unwrap();
    assert!(
        out.status.success(),
        "release-test.sh failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
