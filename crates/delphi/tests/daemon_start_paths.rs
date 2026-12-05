//! specs/137 AC-12: every start path goes through the one starter (`delphi_core::spawn::start`, reached directly or through
//! `connect_or_spawn`); the direct spawn (inherited lock, readiness pipe) is spec 092's authorized path only, and `delphi mcp`
//! never holds a console token.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every non-test Rust file under `crates/*/src`, with its text up to a `#[cfg(test)] mod`.
fn sources() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![root().join("crates")];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                if !rel.ends_with("/tests") && !rel.ends_with("/target") {
                    stack.push(p);
                }
            } else if rel.contains("/src/") && rel.ends_with(".rs") && !rel.ends_with("_tests.rs") && !rel.ends_with("/tests.rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                let code = text.split("#[cfg(test)]\nmod ").next().unwrap_or("").to_string();
                out.push((rel, code));
            }
        }
    }
    out
}

fn files_naming(needle: &str) -> Vec<String> {
    let mut v: Vec<String> = sources().into_iter().filter(|(_, code)| code.lines().any(|l| !l.trim_start().starts_with("//") && l.contains(needle))).map(|(f, _)| f).collect();
    v.sort();
    v
}

#[test]
fn specs_137_ac12_the_direct_spawn_is_spec_092s_path_only() {
    assert_eq!(files_naming("connect_or_spawn_granted("), ["crates/delphi-core/src/spawn.rs", "crates/delphi/src/run.rs"], "a new caller of the authorized direct spawn");
    assert_eq!(files_naming("spawn_granted("), ["crates/delphi-core/src/spawn.rs", "crates/delphi/src/run.rs"]);
    // The inherited descriptors exist only between the authorized launcher and the daemon.
    assert_eq!(files_naming("\"--ready-fd\""), ["crates/delphi-core/src/spawn.rs", "crates/delphi-engine/src/core_main.rs"]);
    assert_eq!(files_naming("\"--lock-fd\""), ["crates/delphi-core/src/spawn.rs", "crates/delphi-engine/src/core_main.rs"]);
    // Every daemon program the starter runs goes through its one command builder.
    let spawn = sources().into_iter().find(|(f, _)| f == "crates/delphi-core/src/spawn.rs").unwrap().1;
    assert_eq!(spawn.matches("Command::new(").count(), 1);
}

#[test]
fn specs_137_ac12_ac18_delphi_mcp_starts_nothing_and_holds_no_console_token() {
    for (f, code) in sources().into_iter().filter(|(f, _)| f.contains("/src/mcp")) {
        // It connects on the host socket with a host token (`mcp_daemon.rs`), never a console one.
        for needle in ["connect_or_spawn", "spawn::start", "Want::Console", "Scope::Console", "hello_attempt(", "l.sock"] {
            assert!(!code.contains(needle), "{f} uses {needle}");
        }
    }
}

#[test]
fn specs_137_ac12_update_restart_and_daemon_commands_use_the_starter() {
    let main = std::fs::read_to_string(root().join("crates/delphi/src/main.rs")).unwrap();
    assert!(main.contains("[\"daemon\", \"restart\", \"--workspace\""), "update's restart runs `delphi daemon restart`");
    let chat = std::fs::read_to_string(root().join("crates/delphi/src/chat.rs")).unwrap();
    let daemon_fn = chat.split("pub fn daemon(").nth(1).unwrap().split("\nfn untokened_daemon").next().unwrap();
    assert!(daemon_fn.contains("delphi_core::spawn::start(") && !daemon_fn.contains("connect_or_spawn("), "daemon start|restart use the starter, waiting for readiness only");
}
