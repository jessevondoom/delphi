//! What the session hooks do for the messenger (`specs/001` §6H.2, §6H.6 item 6, slice H2): write the presence row at
//! `session-start` and `prompt`, end it at `session-end`, and refuse a subagent's `inbox` before the call runs.
//!
//! The hook's own process is the host's child, so [`binding::this_host`] gives the process every row is keyed by. The session id comes
//! from the hook's input, never from the environment. Every function here is silent on failure: a hook never fails a session.

use super::binding::{self, HostProc};
use super::presence::{Source, Start};
use super::store::{Access, Body, Store};
use super::{Messaging, ProjectKey, Roots, HOOK_WAIT};
use std::path::Path;

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// The proof the switches are on, the Delphi home and the project key, for a hook run from `cwd` in the workspace `ws`.
fn context(ws: &Path, cwd: &Path) -> Option<(Messaging, std::path::PathBuf, ProjectKey)> {
    let text = std::fs::read_to_string(ws.join("config.toml")).unwrap_or_default();
    let on = Messaging::from_config(&text).ok()?;
    let home = crate::held_text::home_of_ws(ws)?.to_path_buf();
    let key = ProjectKey::of(cwd, &home, &Roots::from_env()).ok()?;
    Some((on, home, key))
}

/// Write or refresh the row of this host session (`session-start`, `prompt`). `subagent` is the host's own mark of a subagent's
/// hook call: nothing is written for it. A held folder writes nothing.
pub fn register(ws: &Path, cwd: &Path, host: &str, session: &str, source: Option<&str>, prompt: bool, subagent: bool) {
    if subagent || crate::scope::held_here(ws, cwd).is_some() {
        return;
    }
    let (Some((on, home, key)), Some(proc)) = (context(ws, cwd), binding::this_host()) else { return };
    let Ok(store) = Store::open(&on, &home, &key, true) else { return };
    let workspace = crate::approval::workspace_id(ws);
    let now = now_ms();
    let src = if prompt { Source::Prompt } else { Source::from_hook(source) };
    let _ = store.transact(Access::Write, HOOK_WAIT, now, |tx| {
        let s = Start { host, session, proc, workspace: &workspace, source: src, subagent: false, now_ms: now };
        tx.presence_mut()?.register(&s, &binding::process_running);
        tx.presence_mut()?.expire(now, &binding::process_running);
        Ok(())
    });
}

/// End this session's row (`session-end`).
pub fn end(ws: &Path, cwd: &Path, host: &str, session: &str) {
    let Some((on, home, key)) = context(ws, cwd) else { return };
    let Ok(store) = Store::open(&on, &home, &key, false) else { return };
    let now = now_ms();
    let _ = store.transact(Access::Write, HOOK_WAIT, now, |tx| {
        tx.presence_mut()?.end(host, session, now);
        Ok(())
    });
}

/// Whether `tool` is Delphi's `inbox`: an MCP tool name of one of the shapes the hosts give it, ending in `inbox` after a
/// `delphi` server name (Claude Code `mcp__<server>__inbox`, Copilot `delphi-inbox`, agy `mcp_<server>_inbox`).
pub fn is_inbox_tool(tool: &str) -> bool {
    let lower = tool.to_ascii_lowercase();
    (lower.starts_with("mcp__") && lower.contains("delphi") && lower.ends_with("__inbox")) || lower == "delphi-inbox" || (lower.starts_with("mcp_") && lower.contains("delphi") && lower.ends_with("_inbox"))
}

/// The refusal a subagent gets for `inbox` (§6H.6 item 6).
pub const SUBAGENT_REFUSAL: &str = "messenger: a subagent may not read this session's inbox; the session that started you reads it";

/// §6H.6 item 6, before any lock: a call marked as a subagent's is refused at once and the `subagent` row is written with
/// [`HOOK_WAIT`] (a timeout skips the row, never the refusal). `marked` is the host's own mark. Returns the refusal, or `None` to let
/// the call go on to the tool's own checks. Nothing is written for an unmarked call.
pub fn refuse_subagent(ws: &Path, cwd: &Path, host: &str, marked: bool) -> Option<&'static str> {
    if !marked {
        return None;
    }
    let text = std::fs::read_to_string(ws.join("config.toml")).unwrap_or_default();
    let on = Messaging::from_config(&text).ok()?;
    if let (Some(home), Ok(key)) = (crate::held_text::home_of_ws(ws), ProjectKey::of(cwd, crate::held_text::home_of_ws(ws)?, &Roots::from_env())) {
        if let Ok(store) = Store::open(&on, home, &key, false) {
            let _ = store.transact(Access::Write, HOOK_WAIT, now_ms(), |tx| tx.append(Body::Subagent { host: host.to_string(), refusal: SUBAGENT_REFUSAL.to_string() }).map(|_| ()));
        }
    }
    Some(SUBAGENT_REFUSAL)
}

#[allow(dead_code)]
fn _unused(_: HostProc) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_tool_names_of_every_host() {
        for t in ["mcp__delphi__inbox", "mcp__plugin_delphi_delphi__inbox", "delphi-inbox", "mcp_delphi_inbox", "mcp_delphi_delphi_inbox"] {
            assert!(is_inbox_tool(t), "{t}");
        }
        for t in ["Bash", "mcp__other__inbox", "mcp__delphi__sessions", "inbox", "mcp__delphi__inbox_x", "delphi-sessions"] {
            assert!(!is_inbox_tool(t), "{t}");
        }
    }

    /// AC-H18: a marked call is refused at once and the `subagent` row is written; an unmarked one is left alone and writes nothing;
    /// with the switch off a marked call is left to the host and nothing is written.
    #[test]
    fn subagent_inbox_refused_parent_passes() {
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w1");
        std::fs::create_dir_all(&ws).unwrap();
        let project = tempfile::tempdir().unwrap();
        let cwd = project.path().canonicalize().unwrap();
        std::fs::create_dir_all(cwd.join(".git")).unwrap();
        let (on, h, key) = context(&ws, &cwd).unwrap();
        Store::open(&on, &h, &key, true).unwrap();
        assert_eq!(refuse_subagent(&ws, &cwd, "claude-code", true), Some(SUBAGENT_REFUSAL));
        assert_eq!(refuse_subagent(&ws, &cwd, "claude-code", false), None);
        let rows = Store::open(&on, &h, &key, false).unwrap().transact(Access::Read, HOOK_WAIT, now_ms(), |tx| Ok(tx.rows().to_vec())).unwrap();
        assert_eq!(rows.iter().filter(|r| matches!(r.body, Body::Subagent { .. })).count(), 1, "one row, for the marked call only");
        std::fs::write(ws.join("config.toml"), "[mcp]\nsession_messages = false\n").unwrap();
        assert_eq!(refuse_subagent(&ws, &cwd, "claude-code", true), None);
    }

    /// A lock another process holds does not stop the refusal (§6H.6 item 6): the row is skipped, the refusal stands.
    #[test]
    fn subagent_refusal_fails_closed_on_lock() {
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w1");
        std::fs::create_dir_all(&ws).unwrap();
        let project = tempfile::tempdir().unwrap();
        let cwd = project.path().canonicalize().unwrap();
        std::fs::create_dir_all(cwd.join(".git")).unwrap();
        let (on, h, key) = context(&ws, &cwd).unwrap();
        let store = Store::open(&on, &h, &key, true).unwrap();
        store
            .transact(Access::Write, std::time::Duration::from_secs(1), now_ms(), |_tx| {
                // While this transaction holds the lock, the hook is asked.
                assert_eq!(refuse_subagent(&ws, &cwd, "claude-code", true), Some(SUBAGENT_REFUSAL));
                Ok(())
            })
            .unwrap();
    }
}
