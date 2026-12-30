use super::*;
use std::path::Path;

fn vars(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn names(env: &[(String, String)]) -> Vec<&str> {
    env.iter().map(|(k, _)| k.as_str()).collect()
}

fn get<'a>(env: &'a [(String, String)], k: &str) -> Option<&'a str> {
    env.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

/// Ratify `config` in the workspace at `ws` the way `/ratify` does: the copy of its access blocks and their pin in `ratified.lock`.
pub(crate) fn ratify(ws: &Path, config: &str) {
    std::fs::create_dir_all(ws.join("local/ratified")).unwrap();
    std::fs::write(ws.join("config.toml"), config).unwrap();
    let blocks = lock::access_blocks(config);
    std::fs::write(ws.join("local/ratified").join(lock::CONFIG_COPY), &blocks).unwrap();
    let mut l = lock::LockFile::default();
    l.files.insert(lock::CONFIG_KEY.into(), lock::hash(blocks.as_bytes()));
    lock::write(&ws.join("local/ratified.lock"), &l).unwrap();
}

const LAUNCHER: [(&str, &str); 12] = [
    ("PATH", "/opt/homebrew/bin:/usr/bin:/bin"),
    ("HOME", "/var/op"),
    ("LANG", "en_US.UTF-8"),
    ("LC_CTYPE", "UTF-8"),
    ("XDG_CONFIG_HOME", "/var/op/.config"),
    ("DELPHI_RELEASE_VERSION", "9.9.9"),
    ("FOO_TOKEN", "x"),
    ("BAR_TOKEN", "b"),
    ("DYLD_INSERT_LIBRARIES", "y"),
    ("LD_PRELOAD", "z"),
    ("DELPHI_AUTHORIZED_RUN", "1"),
    ("SSH_AUTH_SOCK", "/tmp/agent.sock"),
];

const FOO_ENDPOINT: &str = "[[endpoints]]\nid = \"foo\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:FOO_TOKEN\"\n";

/// specs/137 AC-5: with nothing ratified, a daemon gets the base and the fixed PATH, and neither the launcher's token nor its loader
/// variables nor the authorized-run marker.
#[test]
fn specs_137_ac5_a_daemon_gets_the_base_and_no_token_loader_variable_or_marker() {
    let w = tempfile::tempdir().unwrap();
    let env = for_workspace(w.path(), &vars(&LAUNCHER));
    assert_eq!(names(&env), ["PATH", "HOME", "LANG", "LC_CTYPE", "XDG_CONFIG_HOME", "DELPHI_RELEASE_VERSION"]);
    assert_eq!(get(&env, "PATH"), Some("/opt/homebrew/bin:/usr/bin:/bin"), "with no [daemon] path, the starting process's PATH (137-A1)");
    for gone in ["FOO_TOKEN", "BAR_TOKEN", "DYLD_INSERT_LIBRARIES", "LD_PRELOAD", "DELPHI_AUTHORIZED_RUN", "SSH_AUTH_SOCK"] {
        assert!(get(&env, gone).is_none(), "{gone} must not reach the daemon");
    }
}

/// specs/137 AC-5: a ratified endpoint whose credential is `env:FOO_TOKEN` passes FOO_TOKEN, and only it.
#[test]
fn specs_137_ac5_a_ratified_env_credential_passes_its_variable_and_no_other() {
    let w = tempfile::tempdir().unwrap();
    ratify(w.path(), FOO_ENDPOINT);
    let env = for_workspace(w.path(), &vars(&LAUNCHER));
    assert_eq!(get(&env, "FOO_TOKEN"), Some("x"));
    assert!(get(&env, "BAR_TOKEN").is_none() && get(&env, "DYLD_INSERT_LIBRARIES").is_none() && get(&env, "DELPHI_AUTHORIZED_RUN").is_none());
    let p = plan(&trusted_blocks(w.path()));
    assert_eq!(p.named, vec![("FOO_TOKEN".to_string(), "endpoint foo".to_string())]);
    // The same endpoint, but only in the live file: an unratified edit names nothing.
    let u = tempfile::tempdir().unwrap();
    std::fs::write(u.path().join("config.toml"), FOO_ENDPOINT).unwrap();
    assert!(get(&for_workspace(u.path(), &vars(&LAUNCHER)), "FOO_TOKEN").is_none());
}

/// specs/137 AC-5: a reserved name never passes, from `env_pass` or from a credential, and the plan names it as refused.
#[test]
fn specs_137_ac5_a_reserved_name_never_passes_and_is_named() {
    let w = tempfile::tempdir().unwrap();
    ratify(w.path(), "[daemon]\nenv_pass = [\"DYLD_INSERT_LIBRARIES\", \"DELPHI_BRIDGE_TOKEN\", \"PATH\", \"SSH_AUTH_SOCK\"]\n[[endpoints]]\nid = \"e\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:LD_PRELOAD\"\n");
    let p = plan(&trusted_blocks(w.path()));
    let refused: Vec<&str> = p.refused.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(refused, ["LD_PRELOAD", "DYLD_INSERT_LIBRARIES", "DELPHI_BRIDGE_TOKEN", "PATH"]);
    let env = for_workspace(w.path(), &vars(&LAUNCHER));
    assert!(get(&env, "DYLD_INSERT_LIBRARIES").is_none() && get(&env, "LD_PRELOAD").is_none());
    assert_eq!(get(&env, "PATH"), Some("/opt/homebrew/bin:/usr/bin:/bin"));
    assert_eq!(get(&env, "SSH_AUTH_SOCK"), Some("/tmp/agent.sock"));
    for n in ["DYLD_X", "LD_LIBRARY_PATH", "DELPHI_AUTHORIZED_RUN", "DELPHI_BRIDGE_SOCKET", "DELPHI_HOME", "DELPHI_TEST_FORCE_NO_SANDBOX"] {
        assert!(reserved(n), "{n}");
    }
    assert!(!reserved("DELPHI_LOG") && !reserved("SSH_AUTH_SOCK"));
}

/// specs/137 AC-6: `[daemon] env_pass` passes exactly the listed names, and only once ratified; the last ratified list holds over a
/// later live edit.
#[test]
fn specs_137_ac6_env_pass_passes_exactly_the_listed_names_and_only_once_ratified() {
    let w = tempfile::tempdir().unwrap();
    let cfg = "[daemon]\nenv_pass = [\"SSH_AUTH_SOCK\"]\n";
    std::fs::write(w.path().join("config.toml"), cfg).unwrap();
    assert!(get(&for_workspace(w.path(), &vars(&LAUNCHER)), "SSH_AUTH_SOCK").is_none(), "an unratified env_pass passes nothing");
    ratify(w.path(), cfg);
    let env = for_workspace(w.path(), &vars(&LAUNCHER));
    assert_eq!(get(&env, "SSH_AUTH_SOCK"), Some("/tmp/agent.sock"));
    let extra: Vec<&str> = names(&env).into_iter().filter(|n| *n != "PATH" && !is_base(n)).collect();
    assert_eq!(extra, ["SSH_AUTH_SOCK"], "exactly the listed names");
    // A live edit that adds a name, not ratified: the ratified list stays in force.
    std::fs::write(w.path().join("config.toml"), "[daemon]\nenv_pass = [\"SSH_AUTH_SOCK\", \"BAR_TOKEN\"]\n").unwrap();
    let env = for_workspace(w.path(), &vars(&LAUNCHER));
    assert!(get(&env, "BAR_TOKEN").is_none() && get(&env, "SSH_AUTH_SOCK").is_some());
    // A listed name the launcher lacks is simply absent.
    let env = for_workspace(w.path(), &vars(&[("HOME", "/h")]));
    assert_eq!(names(&env), ["PATH", "HOME"]);
}

/// specs/137 AC-7: the PATH is the ratified `[daemon] path`, else the fixed list plus the recorded harness directories.
#[test]
fn specs_137_ac7_the_path_is_the_ratified_one_else_the_fixed_list_plus_harness_directories() {
    let w = tempfile::tempdir().unwrap();
    ratify(w.path(), "[harness.claude]\npath = \"/var/op/.local/bin/claude\"\n[harness.agy]\npath = \"/opt/agy/bin/agy\"\n");
    assert_eq!(get(&for_workspace(w.path(), &vars(&LAUNCHER)), "PATH"), Some("/opt/homebrew/bin:/usr/bin:/bin:/opt/agy/bin:/var/op/.local/bin"), "the starter's PATH plus the harness directories");
    assert_eq!(get(&for_workspace(w.path(), &vars(&[("HOME", "/h")])), "PATH"), Some("/usr/bin:/bin:/usr/sbin:/sbin:/opt/agy/bin:/var/op/.local/bin"), "no PATH at all: the fixed list plus the harness directories");
    ratify(w.path(), "[daemon]\npath = [\"/opt/homebrew/bin\", \"/usr/bin\", \"/bin\"]\n[harness.claude]\npath = \"/var/op/.local/bin/claude\"\n");
    let p = plan(&trusted_blocks(w.path()));
    assert!(p.path_ratified);
    assert_eq!(get(&build(&p, &vars(&LAUNCHER)), "PATH"), Some("/opt/homebrew/bin:/usr/bin:/bin"), "the ratified list alone");
}

/// specs/137 AC-7 (§4.1 item 2): the proposal holds the directories of the programs found on the terminal's PATH, in its order, then the
/// fixed list.
#[test]
fn specs_137_ac7_the_proposed_path_holds_the_tools_directories() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (t.path().join("a"), t.path().join("b"));
    for (dir, prog) in [(&a, "claude"), (&b, "git"), (&b, "node")] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(prog), "#!/bin/sh\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.join(prog), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(a.join("cargo"), "not executable").unwrap();
    let path = format!("{}:{}:/nonexistent", b.display(), a.display());
    let (dirs, found) = propose_path(&path, &["claude", "git", "node", "cargo"]);
    assert_eq!(dirs, [b.display().to_string(), a.display().to_string(), "/usr/bin".into(), "/bin".into(), "/usr/sbin".into(), "/sbin".into()]);
    assert_eq!(found.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["claude", "git", "node"], "a file that is not executable is not a program");
}

/// specs/137 §4.1 item 7: the names the first cleared start dropped are recorded once (names, never values), and the doctor's list
/// shrinks as the configuration names them.
#[test]
fn specs_137_ac5_the_first_cleared_start_records_dropped_names_once_never_values() {
    let w = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(w.path().join("local")).unwrap();
    let launcher = vars(&[("HOME", "/h"), ("SSH_AUTH_SOCK", "/tmp/sekrit-sock"), ("DELPHI_LOG", "debug"), ("CLAUDE_CONFIG_DIR", "/c"), ("RANDOM_THING", "r"), ("AWS_PROFILE", "work")]);
    record_migration(w.path(), &launcher);
    let text = std::fs::read_to_string(w.path().join(MIGRATION_FILE)).unwrap();
    assert!(!text.contains("sekrit") && !text.contains("debug") && !text.contains("work"), "names only: {text}");
    assert_eq!(migration_pending(w.path()), ["AWS_PROFILE", "CLAUDE_CONFIG_DIR", "SSH_AUTH_SOCK"], "DELPHI_LOG passes without being named (137-A1)");
    // Once: a later start with other names does not rewrite it.
    record_migration(w.path(), &vars(&[("HTTPS_PROXY", "p")]));
    assert_eq!(std::fs::read_to_string(w.path().join(MIGRATION_FILE)).unwrap(), text);
    ratify(w.path(), "[daemon]\nenv_pass = [\"SSH_AUTH_SOCK\", \"DELPHI_LOG\"]\n");
    assert_eq!(migration_pending(w.path()), ["AWS_PROFILE", "CLAUDE_CONFIG_DIR"]);
}

/// specs/137 AC-7 (137-A1): a ratified `[harness.<cli>] env_allow` name and a non-reserved `DELPHI_*` setting pass without `env_pass`;
/// a reserved `DELPHI_*` name does not, and an `env_allow` name that is only in the live file does not either.
#[test]
fn specs_137_ac7_env_allow_names_and_delphi_settings_pass_without_env_pass() {
    let launcher = vars(&[("PATH", "/usr/bin"), ("AWS_PROFILE", "work"), ("DELPHI_LOG", "debug"), ("DELPHI_EMBED_MODEL", "off"), ("DELPHI_REQUIRE_SANDBOX", "1"), ("DELPHI_HOME", "/elsewhere"), ("DELPHI_BRIDGE_TOKEN", "t"), ("OTHER", "o")]);
    let w = tempfile::tempdir().unwrap();
    std::fs::write(w.path().join("config.toml"), "[harness.claude]\nenv_allow = [\"AWS_PROFILE\"]\n").unwrap();
    let live_only = for_workspace(w.path(), &launcher);
    assert!(get(&live_only, "AWS_PROFILE").is_none(), "an unratified env_allow names nothing");
    ratify(w.path(), "[harness.claude]\nenv_allow = [\"AWS_PROFILE\"]\n");
    let env = for_workspace(w.path(), &launcher);
    assert_eq!(get(&env, "AWS_PROFILE"), Some("work"));
    for set in ["DELPHI_LOG", "DELPHI_EMBED_MODEL", "DELPHI_REQUIRE_SANDBOX"] {
        assert!(get(&env, set).is_some() && get(&live_only, set).is_some(), "{set} passes unnamed");
    }
    for gone in ["DELPHI_HOME", "DELPHI_BRIDGE_TOKEN", "OTHER"] {
        assert!(get(&env, gone).is_none(), "{gone}");
    }
    assert_eq!(plan(&trusted_blocks(w.path())).named, vec![("AWS_PROFILE".to_string(), "[harness.claude] env_allow".to_string())]);
}

/// specs/137 §4.1 item 3 (137-A1): a handed-over value is held in memory for `var`, and a reserved or malformed name is refused.
#[test]
fn specs_137_ac7_a_handed_over_value_is_held_and_a_reserved_name_refused() {
    assert!(hand_over("S137_CORE_HANDED", "v1"));
    assert_eq!(var("S137_CORE_HANDED").as_deref(), Some("v1"));
    assert!(!hand_over("DYLD_INSERT_LIBRARIES", "y") && !hand_over("DELPHI_BRIDGE_TOKEN", "t") && !hand_over("BAD=NAME", "v"));
    assert!(handed().iter().all(|(k, _)| !reserved(k)));
}

/// The env: names of every credential reference in the trusted blocks, with where each is named.
#[test]
fn credential_names_are_found_in_every_ratified_table() {
    let v: toml::Value =
        toml::from_str("[[endpoints]]\nid = \"a\"\ncredential = \"env:A_KEY\"\n[[endpoints]]\nid = \"b\"\ncredential = \"keychain:b\"\n[search.brave]\ncredential = \"env:BRAVE_API_KEY\"\n[auth.corp]\nclient_secret = \"env:CORP\"\n")
            .unwrap();
    assert_eq!(credential_names(&v), vec![("CORP".into(), "[auth.corp]".into()), ("A_KEY".into(), "endpoint a".into()), ("BRAVE_API_KEY".into(), "[search.brave]".into())]);
}

/// specs/137 AC-5: the starter's first launched process (here a stand-in that writes its own environment and exits) gets the cleared
/// environment: no token, no loader variable, no marker; with an endpoint naming `env:FOO_TOKEN` ratified, FOO_TOKEN and nothing else.
#[test]
fn specs_137_ac5_the_starter_launches_its_first_process_with_the_cleared_environment() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::Builder::new().prefix("de").tempdir_in("/tmp").unwrap();
    let root = std::fs::canonicalize(t.path()).unwrap();
    let (home, ws, dump) = (root.join("h"), root.join("w"), root.join("env.txt"));
    std::fs::create_dir_all(ws.join("local")).unwrap();
    std::fs::write(ws.join("config.toml"), "").unwrap();
    let exe = root.join("standin");
    // The last argument is the dump file (extra_args come after the starter's own).
    std::fs::write(&exe, "#!/bin/sh\nfor a; do last=$a; done\n/usr/bin/env > \"$last\"\nexit 3\n").unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    let start = |launcher: &[(String, String)]| {
        let _ = std::fs::remove_file(&dump);
        let opts = crate::spawn::SpawnOptions { home: &home, workspace: &ws, daemon_exe: &exe, extra_args: vec![dump.display().to_string()], prefix_args: vec![], own_version: None };
        assert!(crate::spawn::connect_or_spawn_from(&opts, launcher).is_err(), "the stand-in never becomes ready");
        std::fs::read_to_string(&dump).expect("the stand-in ran")
    };
    let launcher = vars(&LAUNCHER);
    let seen = start(&launcher);
    for gone in ["FOO_TOKEN=", "BAR_TOKEN=", "DYLD_INSERT_LIBRARIES=", "LD_PRELOAD=", "DELPHI_AUTHORIZED_RUN=", "SSH_AUTH_SOCK="] {
        assert!(!seen.lines().any(|l| l.starts_with(gone)), "{gone} reached the first process:\n{seen}");
    }
    assert!(seen.lines().any(|l| l == "PATH=/opt/homebrew/bin:/usr/bin:/bin") && seen.lines().any(|l| l == "HOME=/var/op"), "{seen}");
    ratify(&ws, FOO_ENDPOINT);
    let seen = start(&launcher);
    assert!(seen.lines().any(|l| l == "FOO_TOKEN=x"), "{seen}");
    assert!(!seen.lines().any(|l| l.starts_with("BAR_TOKEN=") || l.starts_with("DYLD_") || l.starts_with("DELPHI_AUTHORIZED_RUN=")), "{seen}");
}

/// specs/138b AC-57 (§20.17.5; #1297 round 4 item 7): the launcher selects the daemon's environment and records its migration only from a
/// committed snapshot, under the writer's registry locks. While an app change is unsettled (a journal another writer left, a binding not
/// closed, a decided receipt) it starts no daemon at all, rather than one without the credentials its configuration names: it returns the
/// recovery diagnostic, within its wait, and writes no migration record. Settled, it selects both.
#[test]
fn spec_138b_ac_57_the_launcher_selects_the_environment_only_from_a_committed_snapshot() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path().join("workspaces/w");
    ratify(&ws, FOO_ENDPOINT);
    let launcher = vars(&[("FOO_TOKEN", "secret"), ("PATH", "/usr/bin")]);
    for (blocker, body) in [
        (crate::registry_lock::COMMIT_JOURNAL, "{}"),
        (crate::registry_lock::BINDINGS, "[{\"state\": \"forward\"}]"),
        (crate::registry_lock::BINDINGS, "[{\"state\": \"kept\"}]"),
        (crate::registry_lock::RECEIPTS, "[{\"state\": \"decided\"}]"),
    ] {
        let p = ws.join(blocker);
        std::fs::write(&p, body).unwrap();
        let why = for_workspace_committed(t.path(), &ws, &launcher).err().unwrap_or_else(|| panic!("{blocker} {body}: a daemon was started"));
        assert!(why.contains("doctor --fix"), "{blocker}: {why}");
        assert!(!ws.join(MIGRATION_FILE).exists(), "{blocker}: no migration record");
        std::fs::remove_file(&p).unwrap();
    }
    // The writer's locks held by another process: no daemon, within the selection's wait.
    let held = crate::registry_lock::lock_registries(&ws).unwrap();
    let began = std::time::Instant::now();
    let out = std::thread::scope(|s| s.spawn(|| for_workspace_committed(t.path(), &ws, &launcher)).join().unwrap());
    assert!(out.is_err());
    assert!(began.elapsed() < SELECT_WAIT + std::time::Duration::from_secs(2));
    drop(held);
    let env = for_workspace_committed(t.path(), &ws, &launcher).unwrap();
    assert_eq!(get(&env, "FOO_TOKEN"), Some("secret"));
    assert!(ws.join(MIGRATION_FILE).exists());
}
