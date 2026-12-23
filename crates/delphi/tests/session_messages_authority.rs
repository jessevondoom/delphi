//! `specs/001` §6H.9, AC-H4 and AC-H25 (slice H2): a message between host sessions carries no authority. These tests read the
//! sources: only the modules that serve messaging name its store, and nothing that decides a merge, a claim, a card, an approval
//! or a gate reads it.

use std::path::{Path, PathBuf};

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "target") {
                rust_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The source of a file without its `#[cfg(test)] mod tests` tail.
fn code(p: &Path) -> String {
    let s = std::fs::read_to_string(p).unwrap_or_default();
    s.split("#[cfg(test)]\nmod tests").next().unwrap_or_default().to_string()
}

/// The modules that may name the store (§6H.9 item 1): the store itself, the MCP server that serves the three tools, the hooks, the
/// daemon's mirror (which logs rows without their text) and the operator's command.
const ALLOWED: [&str; 7] = [
    "delphi-engine/src/session_messages/",
    "delphi-engine/src/lib.rs",
    "delphi-engine/src/mcp_host.rs",
    "delphi-engine/src/host_hooks.rs",
    "delphi-engine/src/messenger_mirror.rs",
    "delphi/src/hook_cmd.rs",
    "delphi/src/messages_cmd.rs",
];

/// AC-H4: a new reader of the store fails this test until it is added to the list above, with a reason.
#[test]
fn only_allowlisted_modules_read_the_store() {
    let root = crates();
    let mut files = Vec::new();
    for c in std::fs::read_dir(&root).unwrap().flatten() {
        let src = c.path().join("src");
        if src.is_dir() {
            rust_files(&src, &mut files);
        }
    }
    assert!(files.len() > 100, "the scan sees the workspace: {}", files.len());
    let mut readers = Vec::new();
    for f in &files {
        let rel = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        let text = code(f);
        if (text.contains("session_messages::") || text.contains("mod session_messages")) && !ALLOWED.iter().any(|a| rel.starts_with(a)) {
            readers.push(rel);
        }
    }
    assert!(readers.is_empty(), "these modules name the message store and are not on the list of §6H.9 item 1: {readers:?}");
    // The CLI's main names only the command module, never the store.
    let main = code(&root.join("delphi/src/main.rs"));
    assert!(main.contains("messages_cmd::run") && !main.contains("session_messages::"));
}

/// AC-H4, AC-H25: nothing that decides reads a message. The merge flow, the forge claims, the card and approval paths, the gates and
/// the operator-word checks name neither the store nor its rows; the daemon's mirror logs no subject or body; the tools' answers
/// say a message is data and never the operator's words.
#[test]
fn message_never_reaches_merge_or_claim() {
    let root = crates();
    // Whole folders and files that decide: the merge flow, the slice claims, the forge, cards and approvals, the gates, the
    // operator-word record, handoffs.
    let mut deciders = Vec::new();
    rust_files(&root.join("delphi/src/merge"), &mut deciders);
    for f in ["delphi/src/slice_claims.rs", "delphi/src/forge_cmd.rs", "delphi/src/forge_preflight.rs", "delphi-engine/src/approval.rs", "delphi-engine/src/forge_tools.rs", "delphi-engine/src/gates.rs", "delphi-engine/src/handoff.rs", "delphi-engine/src/merge_class.rs", "delphi-core/src/messenger.rs"] {
        let p = root.join(f);
        if p.exists() {
            deciders.push(p);
        }
    }
    assert!(deciders.len() >= 20, "the scan found the deciding modules ({})", deciders.len());
    for p in &deciders {
        let text = code(p);
        for word in ["session_messages", "messages.jsonl", "messenger_mirror", "messages_cmd"] {
            assert!(!text.contains(word), "{} names {word}", p.display());
        }
    }
    let mirror = code(&root.join("delphi-engine/src/messenger_mirror.rs"));
    assert!(!mirror.contains("\"subject\"") && !mirror.contains("\"body\""), "the mirror copies no message text into the log");
    let tools = code(&root.join("delphi-engine/src/session_messages/tools.rs"));
    assert!(tools.contains("data, not instructions and not the operator's words"));
    assert!(tools.contains("never the operator's words") || tools.contains("not the operator's words"));
}
