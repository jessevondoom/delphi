//! The record of what happens on the app socket (`specs/120` §3 item 4): each thing the daemon's server reports there
//! (`app.paired`, `app.refused`, `app.revoked`, `app.granted`, `app.expired`, and, since spec 120 §13.1, `app.pair_requested` and `app.pair_approved`) is written as an event of the default
//! mission, where every attached client and `delphi app log` can read it. The server makes the payload from a key's short
//! name, a grant's name and a fixed reason: nothing a peer sent as text reaches the log.
//!
//! The sixth kind, `app.request` (§4.2 item 4), is not the server's to report: the engine writes it itself for each request
//! it counted ([`crate::service::app_requests`]), and the server's sink refuses it, but for one shape: an `answer` or `control` call the
//! server refused before the engine heard of it (`specs/138a` AC-15), rebuilt from fixed fields.

use crate::service::EngineService;
use delphi_core::event::EventEnvelope;
use delphi_core::server::AppAudit;
use serde_json::Value;
use std::sync::Arc;

/// The event kinds the app socket writes.
pub const APP_EVENTS: [&str; 10] = ["app.paired", "app.refused", "app.revoked", "app.granted", "app.expired", REQUEST_EVENT, "app.pair_requested", "app.pair_approved", UPDATED_EVENT, UPDATE_REFUSED_EVENT];
/// A request of the `request` grant and each change of its state (`specs/120` §4.2 item 4).
pub const REQUEST_EVENT: &str = "app.request";
/// An update the daemon applied for a key, with the two versions, and one it refused or that failed, with the reason (`specs/120` §13.2
/// item 9). Like [`REQUEST_EVENT`], written by the engine itself and never by the server's sink.
pub const UPDATED_EVENT: &str = "app.updated";
pub const UPDATE_REFUSED_EVENT: &str = "app.update_refused";
/// `driver.taken {from_tty, by_tty, from_generation, generation}`, reported by the server through the same sink (`specs/136` §3.2 item 5).
pub const SEAT_TAKEN_EVENT: &str = "driver.taken";

impl EngineService {
    /// Write one app-socket record as an event. A kind outside [`APP_EVENTS`] is dropped: the server names the kind, and
    /// this is not a way to write any event.
    pub async fn record_app(&self, kind: &str, payload: Value) {
        // The server's one record that is not the app's: a console took the driver seat over (`specs/136` §3.2 item 5).
        let seat = kind == SEAT_TAKEN_EVENT;
        // `specs/138a` AC-15 (red-team P2 item 4): the one `app.request` the server reports, an `answer` or `control` call it refused before
        // the engine heard of it, is rebuilt here from fixed fields: a key's name, a method of those grants, `refused`, one of two reasons.
        let payload = if kind == REQUEST_EVENT {
            let (name, method, reason) = (payload["name"].as_str().unwrap_or(""), payload["method"].as_str().unwrap_or(""), payload["reason"].as_str().unwrap_or(""));
            if !delphi_core::app_keys::is_name(name) || !delphi_core::app_keys::is_act_method(method) || payload["state"] != "refused" || !matches!(reason, "unpaired" | "lacks_grant" | "not_local") {
                return;
            }
            serde_json::json!({"name": name, "method": method, "state": "refused", "reason": reason})
        } else {
            payload
        };
        if !seat && (!APP_EVENTS.contains(&kind) || matches!(kind, UPDATED_EVENT | UPDATE_REFUSED_EVENT)) {
            return;
        }
        if let Ok(m) = self.mission_at(None, None).await {
            let _ = m.append(EventEnvelope::new(&m.id, kind, payload)).await;
        }
    }

    /// What the daemon's server calls ([`delphi_core::server::Daemon::set_app_audit`]). It is called from the server's tasks
    /// and must not block them, so the write is its own task.
    pub fn app_audit(self: &Arc<Self>) -> AppAudit {
        let svc = self.clone();
        Arc::new(move |kind: &str, payload: Value| {
            let (svc, kind) = (svc.clone(), kind.to_string());
            tokio::spawn(async move { svc.record_app(&kind, payload).await });
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::service::EngineService;
    use crate::testkit::{events_of, setup};
    use serde_json::json;

    /// AC-4's second half, at the engine: a refusal the server reports is an `app.refused` event in the log.
    #[tokio::test]
    async fn a_refusal_on_the_app_socket_is_written_as_an_event_and_no_other_kind_can_be() {
        let f = setup(vec![], 5.0, |_| {});
        let svc = EngineService::new(f.engine.clone(), "m1");
        svc.adopt(f.m.clone());
        svc.record_app("app.refused", json!({"reason": "bad_signature", "name": "app-0a1b2c"})).await;
        svc.record_app("approval.resolved", json!({"approval_id": "ap_1", "resolution": "allow"})).await;
        // A request's record is the engine's own to write, for a request it counted: the server cannot report one.
        svc.record_app("app.request", json!({"name": "app-0a1b2c", "method": "app.page_rebuild", "ids": {"slug": "tides"}, "state": "done"})).await;
        // `specs/138a` AC-15: but an `answer` or `control` call the server refused is, rebuilt from fixed fields; any other shape is dropped.
        for bad in [json!({"name": "app-0a1b2c", "method": "app.approval_resolve", "state": "done", "reason": "lacks_grant"}), json!({"name": "app-0a1b2c", "method": "app.page_rebuild", "state": "refused", "reason": "lacks_grant"}), json!({"name": "../x", "method": "app.approval_resolve", "state": "refused", "reason": "unpaired"}), json!({"name": "app-0a1b2c", "method": "app.approval_resolve", "state": "refused", "reason": "<script>"})] {
            svc.record_app("app.request", bad).await;
        }
        assert!(events_of(&f, "app.request").is_empty());
        svc.record_app("app.request", json!({"name": "app-0a1b2c", "method": "app.approval_resolve", "state": "refused", "reason": "lacks_grant", "ids": {"approval_id": "ap_1"}, "text": "typed"})).await;
        assert_eq!(events_of(&f, "app.request")[0].payload, json!({"name": "app-0a1b2c", "method": "app.approval_resolve", "state": "refused", "reason": "lacks_grant"}));
        assert_eq!(super::APP_EVENTS.len(), 10);
        // The update outcomes are the engine's own to write, as a request's state is.
        svc.record_app("app.updated", json!({"name": "app-0a1b2c", "from": "0.6.5", "to": "0.6.6"})).await;
        svc.record_app("app.update_refused", json!({"name": "app-0a1b2c", "reason": "none_available"})).await;
        assert!(events_of(&f, "app.updated").is_empty() && events_of(&f, "app.update_refused").is_empty());
        let refused = events_of(&f, "app.refused");
        assert_eq!(refused.len(), 1);
        assert_eq!((refused[0].payload["reason"].as_str(), refused[0].payload["name"].as_str()), (Some("bad_signature"), Some("app-0a1b2c")));
        assert!(events_of(&f, "approval.resolved").is_empty(), "the app record writes its own kinds only");
    }

    /// `specs/136` AC-5: a take the server reports is a `driver.taken` event in the log.
    #[tokio::test]
    async fn specs_136_ac_5_a_take_is_written_as_driver_taken() {
        let f = setup(vec![], 5.0, |_| {});
        let svc = EngineService::new(f.engine.clone(), "m1");
        svc.adopt(f.m.clone());
        svc.record_app("driver.taken", json!({"from_tty": "ttys003", "by_tty": "ttys007", "from_generation": 1, "generation": 2})).await;
        let taken = events_of(&f, "driver.taken");
        assert_eq!(taken.len(), 1);
        assert_eq!((taken[0].payload["by_tty"].as_str(), taken[0].payload["generation"].as_u64()), (Some("ttys007"), Some(2)));
    }
}
