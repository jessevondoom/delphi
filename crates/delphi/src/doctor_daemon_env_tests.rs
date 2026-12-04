use super::*;
use crate::report::Report;
use delphi_core::lock;

fn ratify(ws: &Path, config: &str) {
    std::fs::create_dir_all(ws.join("local/ratified")).unwrap();
    std::fs::write(ws.join("config.toml"), config).unwrap();
    let blocks = lock::access_blocks(config);
    std::fs::write(ws.join("local/ratified").join(lock::CONFIG_COPY), &blocks).unwrap();
    let mut l = lock::LockFile::default();
    l.files.insert(lock::CONFIG_KEY.into(), lock::hash(blocks.as_bytes()));
    lock::write(&ws.join("local/ratified.lock"), &l).unwrap();
}

fn run(ws: &Path, terminal: &[(&str, &str)]) -> Report {
    let mut r = Report::default();
    let cfg = std::fs::read_to_string(ws.join("config.toml")).unwrap_or_default();
    check(ws, &cfg, &terminal.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>(), &mut r);
    r
}

fn lines(r: &Report) -> Vec<String> {
    r.findings.iter().map(|f| format!("{:?} {} | {}", f.level, f.location, f.message)).collect()
}

/// specs/137 AC-7: a recorded harness path that is missing or not executable is a doctor error naming the key; so is a `[daemon] path`
/// directory that does not exist.
#[test]
fn specs_137_ac7_a_missing_or_non_executable_recorded_path_is_a_doctor_error_naming_the_key() {
    let w = tempfile::tempdir().unwrap();
    let plain = w.path().join("agy");
    std::fs::write(&plain, "not executable").unwrap();
    ratify(w.path(), &format!("[daemon]\npath = [\"/usr/bin\", \"/nonexistent/dir\"]\n[harness.claude]\npath = \"/nonexistent/claude\"\n[harness.agy]\npath = {:?}\n", plain.display().to_string()));
    let r = run(w.path(), &[("PATH", "/usr/bin")]);
    let mut fails: Vec<String> = r.findings.iter().filter(|f| f.level == Level::Fail).map(|f| f.location.clone()).collect();
    fails.sort();
    assert_eq!(fails, ["[daemon] path", "[harness.agy] path", "[harness.claude] path"], "{:#?}", lines(&r));
    // Present and executable: no error.
    let ok = tempfile::tempdir().unwrap();
    let exe = ok.path().join("claude");
    std::fs::write(&exe, "#!/bin/sh\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    ratify(ok.path(), &format!("[daemon]\npath = [\"/usr/bin\"]\n[harness.claude]\npath = {:?}\n", exe.display().to_string()));
    assert!(run(ok.path(), &[]).findings.iter().all(|f| f.level != Level::Fail), "{:#?}", lines(&run(ok.path(), &[])));
}

/// specs/137 AC-7 (§4.1 item 2): with no `[daemon] path` ratified, the doctor proposes one from the terminal's PATH, with the
/// directory of each configured harness CLI and its `[harness.<cli>] path`.
#[test]
fn specs_137_ac7_the_doctor_proposes_daemon_path_and_harness_paths() {
    use std::os::unix::fs::PermissionsExt;
    let w = tempfile::tempdir().unwrap();
    let bin = w.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("claude"), "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(bin.join("claude"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(w.path().join("config.toml"), "[[endpoints]]\nid = \"c\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\ncredential = \"harness-login\"\n").unwrap();
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let r = run(w.path(), &[("PATH", &path)]);
    let f = r.findings.iter().find(|f| f.location == "[daemon] path").expect("a proposal");
    assert_eq!(f.level, Level::Warn);
    assert!(f.message.contains(&format!("path = [{:?}", bin.display().to_string())), "{}", f.message);
    assert!(f.message.contains(&format!("[harness.claude]\n  path = {:?}", bin.join("claude").display().to_string())), "{}", f.message);
    assert!(f.message.contains("/usr/bin:/bin:/usr/sbin:/sbin"), "names today's PATH: {}", f.message);
}

/// specs/137 AC-5: a named credential this terminal lacks is named by the doctor, with what it serves; nothing ever shows a value.
#[test]
fn specs_137_ac5_the_doctor_names_a_missing_credential_variable() {
    let w = tempfile::tempdir().unwrap();
    ratify(w.path(), "[daemon]\npath = [\"/usr/bin\"]\nenv_pass = [\"SSH_AUTH_SOCK\"]\n[[endpoints]]\nid = \"foo\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:FOO_TOKEN\"\n");
    let r = run(w.path(), &[("SSH_AUTH_SOCK", "/secret/sock/value")]);
    let warn = r.findings.iter().find(|f| f.message.contains("FOO_TOKEN") && f.level == Level::Warn).unwrap_or_else(|| panic!("{:#?}", lines(&r)));
    assert_eq!(warn.location, "endpoint foo");
    assert!(!r.findings.iter().any(|f| f.message.contains("SSH_AUTH_SOCK") && f.level == Level::Warn), "a set variable is not missing");
    assert!(!lines(&r).iter().any(|l| l.contains("/secret/sock/value")), "never a value");
}

/// specs/137 AC-5: a reserved name in `env_pass` is named by the doctor as an error.
#[test]
fn specs_137_ac5_a_reserved_env_pass_name_is_a_doctor_error_naming_it() {
    let w = tempfile::tempdir().unwrap();
    ratify(w.path(), "[daemon]\npath = [\"/usr/bin\"]\nenv_pass = [\"DYLD_INSERT_LIBRARIES\"]\n");
    let r = run(w.path(), &[]);
    let f = r.findings.iter().find(|f| f.level == Level::Fail).expect("an error");
    assert!(f.message.contains("DYLD_INSERT_LIBRARIES") && f.location == "[daemon] env_pass", "{:#?}", lines(&r));
}

/// specs/137 §4.1 item 7: the variables the first cleared start dropped are listed by name with the line to add, until named.
#[test]
fn specs_137_ac5_the_doctor_lists_dropped_variables_by_name_with_the_line_to_add() {
    let w = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(w.path().join("local")).unwrap();
    std::fs::write(w.path().join("config.toml"), "").unwrap();
    delphi_core::daemon_env::record_migration(w.path(), &[("DELPHI_LOG".into(), "debug".into()), ("HTTPS_PROXY".into(), "http://user:pw@proxy".into())]);
    let r = run(w.path(), &[]);
    let f = r.findings.iter().find(|f| f.location == "[daemon] env_pass").unwrap_or_else(|| panic!("{:#?}", lines(&r)));
    assert!(f.message.contains("env_pass = [\"HTTPS_PROXY\"]"), "DELPHI_LOG passes unnamed: {}", f.message);
    assert!(!lines(&r).iter().any(|l| l.contains("pw@proxy") || l.contains("debug")), "never a value");
}
