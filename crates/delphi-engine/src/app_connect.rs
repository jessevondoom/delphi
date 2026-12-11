//! Host connect controls for the desktop app (`specs/152`): read-only `--status` and `--dry-run` plans,
//! plus `control`-gated execution bound to the latest plan's `blake3` hash and operator confirmation phrase.

use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::Mutex;

pub const CONNECT_HOSTS: [&str; 5] = ["claude-code", "agy", "copilot", "codex", "gemini"];
pub const CONNECT_ACTIONS: [&str; 3] = ["connect", "update", "remove"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredPlan {
    pub plan_blake3: String,
    pub phrase: String,
    pub command: String,
}

#[derive(Default)]
pub struct ConnectPlans {
    inner: Mutex<HashMap<(String, String), StoredPlan>>,
}

impl ConnectPlans {
    pub fn record(&self, host: &str, action: &str, plan_text: &str) -> StoredPlan {
        let plan_blake3 = plan_hash(host, action, plan_text);
        let phrase = expected_phrase(action, host);
        let command = cli_command(host, action);
        let stored = StoredPlan { plan_blake3, phrase, command };
        self.inner.lock().unwrap().insert((host.to_string(), action.to_string()), stored.clone());
        stored
    }

    pub fn take_verified(&self, host: &str, action: &str, plan_blake3: &str, phrase: &str) -> Result<StoredPlan, String> {
        let mut guard = self.inner.lock().unwrap();
        let key = (host.to_string(), action.to_string());
        let Some(stored) = guard.get(&key) else {
            return Err("no dry-run plan recorded for this host and action; run dry-run first".into());
        };
        if stored.plan_blake3 != plan_blake3 {
            return Err("plan_blake3 does not match the latest dry-run plan; refresh dry-run first".into());
        }
        if stored.phrase != phrase.trim() {
            return Err(format!("confirmation phrase mismatch; type `{}` to confirm", stored.phrase));
        }
        Ok(guard.remove(&key).unwrap())
    }
}

pub fn validate_host(host: &str) -> Result<&'static str, String> {
    CONNECT_HOSTS
        .iter()
        .copied()
        .find(|h| *h == host)
        .ok_or_else(|| format!("unknown host `{host}`; expected one of {}", CONNECT_HOSTS.join(", ")))
}

pub fn validate_action(action: &str) -> Result<&'static str, String> {
    CONNECT_ACTIONS
        .iter()
        .copied()
        .find(|a| *a == action)
        .ok_or_else(|| format!("unknown action `{action}`; expected one of {}", CONNECT_ACTIONS.join(", ")))
}

pub fn plan_hash(host: &str, action: &str, plan_text: &str) -> String {
    let mut h = blake3::Hasher::new();
    h.update(host.as_bytes());
    h.update(b"\0");
    h.update(action.as_bytes());
    h.update(b"\0");
    h.update(plan_text.as_bytes());
    h.finalize().to_hex().to_string()
}

pub fn expected_phrase(action: &str, host: &str) -> String {
    format!("{action} {host}")
}

pub fn cli_command(host: &str, action: &str) -> String {
    match action {
        "connect" => format!("delphi connect {host}"),
        "update" => format!("delphi connect {host} --update"),
        "remove" => format!("delphi connect {host} --remove"),
        _ => format!("delphi connect {host}"),
    }
}

/// Run `delphi connect ...` via the current executable with stdin closed (registered in `spawn_sites.toml`, class `self`).
pub fn run_self_connect(args: &[&str]) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot locate delphi executable: {e}"))?;
    let out = Command::new(exe)
        .arg("connect")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("failed to run delphi connect: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let combined = match (stdout.is_empty(), stderr.is_empty()) {
        (false, false) => format!("{stdout}\n{stderr}"),
        (false, true) => stdout,
        (true, false) => stderr,
        (true, true) => String::new(),
    };
    if out.status.success() {
        Ok(combined)
    } else {
        Err(if combined.is_empty() { format!("delphi connect exited with {}", out.status) } else { combined })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_152_ac1_validates_host_and_action_allowlist() {
        for h in CONNECT_HOSTS {
            assert_eq!(validate_host(h).unwrap(), h);
        }
        assert!(validate_host("unknown-cli").is_err());
        for a in CONNECT_ACTIONS {
            assert_eq!(validate_action(a).unwrap(), a);
        }
        assert!(validate_action("force").is_err());
    }

    #[test]
    fn specs_152_ac2_plan_store_verifies_hash_and_phrase_and_consumes_once() {
        let store = ConnectPlans::default();
        let p = store.record("codex", "connect", "plan body");
        assert_eq!(p.phrase, "connect codex");
        assert_eq!(p.command, "delphi connect codex");
        assert!(store.take_verified("codex", "connect", "wrong", &p.phrase).is_err());
        assert!(store.take_verified("codex", "connect", &p.plan_blake3, "wrong phrase").is_err());
        let ok = store.take_verified("codex", "connect", &p.plan_blake3, "connect codex").unwrap();
        assert_eq!(ok.plan_blake3, p.plan_blake3);
        assert!(store.take_verified("codex", "connect", &p.plan_blake3, "connect codex").is_err());
    }
}
