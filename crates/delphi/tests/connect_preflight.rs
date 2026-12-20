//! Spec 074-A1 (b), review of #1290 round 3 (P2 1): the status pre-check `delphi connect` runs first reads Copilot's folder the way
//! the update does: confined below the home folder, with no-follow on every component. A file reached through a linked folder is
//! never read, so the pre-check and the update agree on what is there.

use std::path::Path;
use std::process::{Command, Stdio};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");

fn write(base: &Path, rel: &str, text: &str) {
    let p = base.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn status(home: &Path, dhome: &Path) -> String {
    let o = Command::new(DELPHI)
        .args(["connect", "copilot", "--status"])
        .env("HOME", home)
        .env("DELPHI_HOME", dhome)
        .env_remove("DELPHI_WORKSPACE")
        .env_remove("DELPHI_INSTALL_DIR")
        .stdin(Stdio::null())
        .current_dir(home)
        .output()
        .unwrap();
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

const ENABLED: &str = r#"{"enabledPlugins":{"delphi@delphi":true}}"#;
const OLD_COPY: &str = r#"{"name":"delphi","version":"0.0.1"}"#;
const PLUGIN_JSON: &str = "installed-plugins/delphi/delphi/.claude-plugin/plugin.json";

#[test]
fn the_copilot_pre_check_reads_nothing_through_a_linked_folder() {
    let t = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(t.path()).unwrap();
    let (home, dhome, elsewhere) = (root.join("home"), root.join("dhome"), root.join("elsewhere"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&dhome).unwrap();

    // the real folder: an old installed copy is read and called stale
    write(&home, ".copilot/settings.json", ENABLED);
    write(&home, &format!(".copilot/{PLUGIN_JSON}"), OLD_COPY);
    let out = status(&home, &dhome);
    assert!(out.contains("copilot: stale"), "{out}");

    // the installed copy's folder is a link to another folder: its release is not read, so nothing is compared
    std::fs::remove_dir_all(home.join(".copilot/installed-plugins")).unwrap();
    write(&elsewhere, PLUGIN_JSON, OLD_COPY);
    std::os::unix::fs::symlink(elsewhere.join("installed-plugins"), home.join(".copilot/installed-plugins")).unwrap();
    let out = status(&home, &dhome);
    assert!(!out.contains("copilot: stale") && out.contains("not compared"), "{out}");

    // `~/.copilot` itself is a link: its settings are not read either
    std::fs::remove_dir_all(home.join(".copilot")).unwrap();
    write(&elsewhere, "settings.json", ENABLED);
    std::os::unix::fs::symlink(&elsewhere, home.join(".copilot")).unwrap();
    let out = status(&home, &dhome);
    assert!(out.contains("copilot: unknown") && out.contains("symlink"), "{out}");
}
