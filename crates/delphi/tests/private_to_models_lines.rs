//! specs/141 AC-18 (§2.4 item 2): `delphi init`, `delphi research setup` and `delphi handling status` each print, on stdout, the plain
//! line that says what `[library] private_to_models` is and names `deny`; `handling status` shows the value in effect, and a setting
//! that cannot be verified is reported as such, never as a mode.
use std::process::{Command, Stdio};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");

fn run(t: &std::path::Path, home: &std::path::Path, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(DELPHI).args(args).arg("--home").arg(home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_BRIDGE_SOCKET").env_remove("DELPHI_BRIDGE_TOKEN").stdin(Stdio::null()).current_dir(t).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn setup(t: &std::path::Path, home: &std::path::Path) -> (i32, String, String) {
    run(t, home, &["research", "setup", "--workspace", "w", "--engine", "parallel", "--no-test"])
}

#[test]
fn setup_and_status_print_what_private_to_models_is_on_stdout() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    // a fresh install: no [library] table, so `all`; every line names `deny`
    let (code, out, err) = run(t.path(), &home, &["init", "--non-interactive", "--workspace", "w"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("models: private_to_models = all: ") && out.contains("\"deny\""), "init: {out}");
    let (code, out, err) = run(t.path(), &home, &["handling", "status", "--workspace", "w"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("private_to_models = all: ") && out.contains("\"deny\""), "status: {out}");
    let (code, out, err) = setup(t.path(), &home);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("models: private_to_models = all: ") && out.contains("\"deny\""), "research setup: {out}");
    let (code, out, _) = run(t.path(), &home, &["handling", "status", "--json", "--workspace", "w"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    assert_eq!(v["private_to_models"], serde_json::json!({"state": "effective", "mode": "all"}), "{out}");

    // an explicit `deny` is the value in effect
    let cfg = home.join("workspaces/w/config.toml");
    let base = std::fs::read_to_string(&cfg).unwrap();
    std::fs::write(&cfg, format!("{base}\n[library]\nprivate_to_models = \"deny\"\n")).unwrap();
    let (code, out, err) = run(t.path(), &home, &["handling", "status", "--workspace", "w"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("private_to_models = deny: ") && !out.contains("private_to_models = all"), "status under deny: {out}");
    let (code, out, err) = setup(t.path(), &home);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("models: private_to_models = deny: "), "research setup under deny: {out}");
    let (_, out, _) = run(t.path(), &home, &["handling", "status", "--json", "--workspace", "w"]);
    let v: serde_json::Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    assert_eq!(v["private_to_models"], serde_json::json!({"state": "effective", "mode": "deny"}), "{out}");

    // a value that cannot be verified is reported as that, never as a mode
    std::fs::write(&cfg, format!("{base}\n[library]\nprivate_to_models = \"maybe\"\n")).unwrap();
    let (code, out, _) = run(t.path(), &home, &["handling", "status", "--workspace", "w"]);
    assert_eq!(code, 0);
    assert!(out.contains("private_to_models: not verified") && !out.contains("private_to_models = all"), "status with a bad value: {out}");
    let (_, out, _) = run(t.path(), &home, &["handling", "status", "--json", "--workspace", "w"]);
    let v: serde_json::Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    assert_eq!(v["private_to_models"]["state"], "unverified", "{out}");
    assert!(v["private_to_models"]["mode"].is_null(), "{out}");
}
