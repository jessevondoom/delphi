//! The `writer` a host's write carries into the daemon (`specs/001` §6H.6 item 1, slice H2).
//!
//! The MCP process binds a write tool call to its session when it arrives and sends that binding beside `session`, `tool` and
//! `cwd` (`HostLink::call_with_writer`). The daemon takes it out of the call's parameters here, checks its shape, and holds it for
//! the call in a task-local value; every event the call persists ([`stamp`], from `MissionState::append_batch`) then carries it
//! as `writer`, so the record the write left names who wrote it and how far its reads had counted.
//!
//! **A label, never a gate** (OD-13): nothing reads this to allow, refuse, ask or spend. It raises and lowers no tier: the record's
//! own `source_type` stays what the daemon stamps on everything a host sends. Provenance is derived from it only when it is shown,
//! by `delphi messages --provenance`.

use delphi_core::event::EventEnvelope;
use serde_json::Value;

tokio::task_local! {
    /// The writer of the host call this task serves, or `None` (no bound row, or not a host call).
    pub static WRITER: Option<Value>;
}

fn hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// The writer's shape: exactly `project_key` (16 hex), `store_id` (32 hex), `host` (host-ID charset), `session` (105 A3),
/// `seen_taint_seq` and `arrived_ms` (whole numbers). Anything else is dropped, never repaired.
pub fn valid(w: &Value) -> bool {
    let Some(o) = w.as_object() else { return false };
    let s = |k: &str| o.get(k).and_then(Value::as_str);
    o.len() == 6
        && s("project_key").is_some_and(|v| hex(v, 16))
        && s("store_id").is_some_and(|v| hex(v, 32))
        && s("host").is_some_and(|h| !h.is_empty() && h.len() <= 40 && h.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'))
        && s("session").is_some_and(|v| !v.is_empty() && v.len() <= 64 && v.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'))
        && o.get("seen_taint_seq").is_some_and(Value::is_u64)
        && o.get("arrived_ms").is_some_and(Value::is_u64)
}

/// Take `writer` out of a call's parameters. Kept only for a host call (`allowed`) and only when [`valid`]; always removed, so no
/// handler sees it as an argument.
pub fn take(params: &mut Value, allowed: bool) -> Option<Value> {
    let w = params.as_object_mut().and_then(|o| o.remove("writer"))?;
    (allowed && valid(&w)).then_some(w)
}

/// The writer of the call this task serves.
pub fn current() -> Option<Value> {
    WRITER.try_with(|w| w.clone()).ok().flatten()
}

/// Add the call's writer to an event about to be persisted, unless the event already names one.
pub fn stamp(e: &mut EventEnvelope) {
    if let Some(w) = current() {
        if let Some(o) = e.payload.as_object_mut() {
            o.entry("writer").or_insert(w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn w() -> Value {
        json!({"project_key": "0123456789abcdef", "store_id": "0123456789abcdef0123456789abcdef", "host": "claude-code", "session": "s1", "seen_taint_seq": 2, "arrived_ms": 5})
    }

    #[test]
    fn a_writer_is_taken_out_checked_and_stamped_only_for_a_host_call() {
        let mut p = json!({"x": 1, "writer": w()});
        assert_eq!(take(&mut p, true), Some(w()));
        assert!(p.get("writer").is_none(), "no handler sees it");
        let mut p = json!({"writer": w()});
        assert_eq!(take(&mut p, false), None, "only the host scope sets one");
        assert!(p.get("writer").is_none());
        for bad in [json!({"project_key": "x"}), json!("s"), {
            let mut x = w();
            x["session"] = json!("a b");
            x
        }, {
            let mut x = w();
            x["extra"] = json!(1);
            x
        }] {
            let mut p = json!({"writer": bad});
            assert_eq!(take(&mut p, true), None);
        }
    }

    #[tokio::test]
    async fn events_persisted_during_the_call_carry_the_writer() {
        let mut e = EventEnvelope::new("m1", "finding.recorded", json!({"finding": "f1"}));
        stamp(&mut e);
        assert!(e.payload.get("writer").is_none(), "no call, no writer");
        WRITER
            .scope(Some(w()), async {
                stamp(&mut e);
            })
            .await;
        assert_eq!(e.payload["writer"], w());
    }
}
