//! Delphi desktop (spec 111): a window that shows what the daemon knows and changes nothing. This crate is the bridge: it finds
//! the daemon, attaches on the read-only narrator scope, and gives the window a few named reads and the daemon's notifications.
//! When a terminal has paired it (spec 120), it attaches on the app socket instead, proving its key on every connection; the
//! window is given the same reads either way, and a paired window the encyclopedia's reads as well (spec 117 §3; `ency`).
//! A paired window whose key holds `request` may also ask for four things to be started (spec 120 §4.2; `ask`), and one whose key
//! holds `answer` may answer a card from the card view (spec 138a §2.2; `answer`).
//! The operator's own marks on the encyclopedia (spec 117 §5; `marks`) are kept in the app's folder and never sent anywhere.
//! The window shows one project at a time, picked from a list of all of them (spec 151 §14.6; `projects`, `opening`). In a home it holds a
//! paired key for, picking a project whose daemon does not run starts it (spec 138a §2.6; `start`): the one place the app starts a
//! daemon, through `delphi daemon start`.

pub mod answer;
pub mod ask;
pub mod bridge;
pub mod cache;
pub mod client;
pub mod drop;
pub mod ency;
pub mod export;
pub mod key;
pub mod locate;
pub mod marks;
pub mod nap;
pub mod nonce;
pub mod open_gate;
pub mod opening;
pub mod projects;
pub mod ratify;
pub mod review;
pub mod sink;
pub mod start;
pub mod work;

// The daemon's own reading of the registered projects, compiled into this app so that both judge a project alike (spec 151 §14.6 item 1).
// Standard library, serde, serde_json and libc only; the app reads with it and never calls what writes.
#[allow(dead_code)]
#[path = "../../../crates/delphi-core/src/project_marker.rs"]
mod project_marker;
#[allow(dead_code)]
#[path = "../../../crates/delphi-core/src/project_scope.rs"]
mod project_scope;
#[allow(dead_code)]
#[path = "../../../crates/delphi-core/src/tempname.rs"]
mod tempname;

use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tauri::{Emitter, Manager, State};

use bridge::{Bridge, Conn, Sink};
use client::Method;
use locate::NeedsYou;

/// The window, App Nap, and the bridge's copy of the rejected hosts (spec 138b K3, `open_gate`), forgotten on a change of connection,
/// a resync and a source event, so `open_url` reads it again before it judges the next address.
struct Window(tauri::AppHandle, Arc<nap::Nap>, Arc<open_gate::Gate>);

impl Sink for Window {
    fn conn(&self, c: &Conn) {
        // Out of App Nap while attached, back in when not (spec 138a §2.4 item 6; `nap`).
        self.1.attached(c.connected);
        self.2.forget();
        let _ = self.0.emit("delphi://conn", c);
    }
    fn events(&self, from: &str, batch: Vec<Value>) {
        if batch.iter().any(open_gate::source_event) {
            self.2.forget();
        }
        // Tagged with the daemon they came from (spec 136 §3.4 item 7): after a switch the window drops a late batch of the last one.
        let _ = self.0.emit("delphi://events", serde_json::json!({ "daemon": from, "events": batch }));
    }
    fn frame(&self, from: &str, frame: Value) {
        // Tagged with its daemon as a batch of events is (spec 138b P7): after a switch the window drops a late frame of the last one.
        let _ = self.0.emit("delphi://frame", serde_json::json!({ "daemon": from, "frame": frame }));
    }
    fn resync(&self) {
        self.2.forget();
        let _ = self.0.emit("delphi://resync", ());
    }
}

/// Where the sockets are and how roles look: what `delphi daemon where` printed. With it, whether the operator asked for still
/// motion where the window cannot see it (`DELPHI_REDUCE_MOTION=1`, or `NO_COLOR`), so the card's deadline is a time alone (spec
/// 138a §2.2 item 5, AC-9); the system's own setting the window reads itself.
#[tauri::command]
fn info(bridge: State<'_, Arc<Bridge>>) -> Value {
    let mut v = bridge.info();
    if v.is_object() {
        v["reduce_motion"] = json!(reduce_motion(|k| std::env::var(k).ok()));
    }
    v
}

/// `DELPHI_REDUCE_MOTION=1` (or any value but `0` and empty), or `NO_COLOR` set to anything: motion is stilled, as the console stills it.
pub fn reduce_motion(var: impl Fn(&str) -> Option<String>) -> bool {
    var("DELPHI_REDUCE_MOTION").is_some_and(|v| !v.is_empty() && v != "0") || var("NO_COLOR").is_some_and(|v| !v.is_empty())
}

/// `approval.list`: the cards waiting on the operator, each with the daemon-built fields the card view draws (spec 138a §2.2 item 1).
/// A read of the `read` grant, and a narrator method, so a read-only window sees the cards too; only a key with `answer` answers them.
#[tauri::command(async)]
fn approvals(bridge: State<'_, Arc<Bridge>>) -> Result<Value, String> {
    kept(&bridge, "read:approvals".into(), || bridge.call(Method::ApprovalList, json!({})).map(answer::with_fields))
}

/// `app.owed_list` (spec 138b §2.2 P1 item 1): what the operator owes besides the cards, as kinds, ids, fixed labels, ages and counts,
/// for the window's needs-you. A read of the `read` grant, sent only on a paired key; it carries no body.
#[tauri::command(async)]
fn owed(bridge: State<'_, Arc<Bridge>>, mission: Option<String>) -> Result<Value, String> {
    let params = bridge::mission_param(mission.as_deref())?;
    kept_of(&bridge, "read:owed".into(), mission.as_deref(), || bridge.call(Method::OwedList, params))
}

/// One of the `private` grant's reads (spec 138b §2.2 P1 items 4-6): `history` (`history.view`) or `notes` (`app.notes_get`), of the
/// mission the window shows (`mission`, checked for a mission id's form), else the daemon's open one. Sent only when the key holds `private`.
#[tauri::command(async)]
fn private_read(bridge: State<'_, Arc<Bridge>>, read: String, mission: Option<String>) -> Result<Value, String> {
    let method = match read.as_str() {
        "history" => Method::HistoryView,
        "notes" => Method::NotesGet,
        _ => return Err("that is not a private read this app makes".into()),
    };
    let key = cache::view_key("private", &read, &json!({ "mission": mission }));
    kept(&bridge, key, || bridge.private_read(method, mission.as_deref()))
}

/// Answer one card (spec 138a §2.2): the card's id, its workspace, the hash of the action it showed, the answer and, for a denial,
/// the reason the operator typed. `answer::params` builds the daemon's parameters from those fields alone. The `main` window only;
/// sent only when this app proved a paired key that holds `answer`, otherwise the answer is the sentence that says so and the daemon
/// is not asked. The daemon binds the answer to the card (`Broker::resolve_bound`), so a stale, changed or already answered card is
/// refused there, whatever is sent.
///
/// The act carries the card's nonce (spec 138b §2.5 H2, AC-17): it is taken out of the arguments and spent here, and the daemon is
/// asked nothing unless it was issued for this card and hash at least 500 ms before and is not past the card's deadline.
#[tauri::command(async)]
fn answer(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, nonces: State<'_, nonce::Nonces>, arg: Option<Value>) -> Result<Value, String> {
    if !answer::from_main_window(window.label()) {
        return Err("a card is answered from the main window only".into());
    }
    let mut arg = arg.unwrap_or(Value::Null);
    let presented = nonce::strip(&mut arg);
    // Spent first, against the card the arguments name: a malformed answer uses its nonce up too.
    nonces.take(presented.as_deref(), &nonce::answer_bound(&arg), std::time::Instant::now()).map_err(|r| r.words().to_string())?;
    let Some(params) = answer::params(&arg) else {
        return Err("that is not an answer this app sends, or one of its fields is not of the shape it takes".into());
    };
    bridge.request(Method::ApprovalResolve, params)
}

/// A nonce for an item the window drew, or a form it opened (spec 138b §2.5 H2): `{id, hash}` or `{form}`. For a card the daemon is
/// read again and must still hold it with that hash. `rearm`: `guard_rearm`, for an item that already holds one.
fn issue_nonce(window: &tauri::WebviewWindow, bridge: &Bridge, nonces: &nonce::Nonces, previews: &ratify::Previews, item: Option<Value>, rearm: bool) -> Result<String, String> {
    if !answer::from_main_window(window.label()) {
        return Err("an item is acted on from the main window only".into());
    }
    // The slot's nonce is void before the daemon is read, the 500 ms count from after the read, and only the newest request for a
    // card issues (`nonce::issue_for`).
    let mut item = item.unwrap_or(Value::Null);
    // A pin's item (spec 138b P4a) is rebuilt here from its fields: its id names the mission and the reply or the pointer, never the
    // window's own words.
    if item["of"] == "pin" {
        item = export::pin_item(&item).ok_or("that is not an item this app pins")?;
    } else if item["of"] == "save" {
        // A reply to save (spec 138b P4b): `save:<mission>:<task id>`, so a pin's nonce is never a save's.
        item = drop::save_item(&item).ok_or("that is not an item this app saves")?;
    }
    let for_read = item.clone();
    nonce::issue_for(nonces, &item, rearm, |which| read_list(bridge, previews, which, &for_read), &std::time::Instant::now)
}

/// The daemon's list an item is read again from before its nonce is issued: a broker card's, a raised `source` card's (spec 138b K1),
/// or one decision of the generic card (spec 138b P2, `app.decision_get` with the item's id and mission, both checked for their form).
fn read_list(bridge: &Bridge, previews: &ratify::Previews, which: nonce::ListOf, item: &Value) -> Result<Value, String> {
    match which {
        nonce::ListOf::Approvals => bridge.call(Method::ApprovalList, json!({})),
        nonce::ListOf::SourceCards => bridge.call(Method::SourcesCards, json!({})),
        nonce::ListOf::Decision => bridge.decision_read(item["id"].as_str().unwrap_or(""), item["mission"].as_str()),
        // Spec 138b §21.2 item 1: each of these is read for the mission the item was drawn in, never the one the daemon has open.
        nonce::ListOf::Council => bridge.call(Method::ObserveState, bridge::mission_param(item["mission"].as_str())?),
        // Spec 138b P4a: a reply to pin, by its task's `output_blake3`; a document, as `kb.get` serves it (its pointer checked for its form).
        nonce::ListOf::Reply => bridge.call(Method::ObserveState, bridge::mission_param(nonce::mission_of(item))?),
        nonce::ListOf::Doc => {
            let pointer = export::pointer(&item["path"]).ok_or("that is not a document this app pins")?;
            bridge.call(Method::KbGet, json!({ "target": export::doc_target(pointer) }))
        }
        // Spec 138b P3: the handoff by its id (a private read), and the missions list for the session and a mission's row.
        nonce::ListOf::Handoff => bridge.work_read("handoff", &json!({"id": item["id"].as_str().unwrap_or("").strip_prefix("handoff:").unwrap_or(""), "mission": item["mission"]})),
        nonce::ListOf::Missions => bridge.work_read("missions", &json!({"mission": nonce::mission_of(item)})),
        // Spec 138b P6: the restart banner, as `session.snapshot` lists it for the mission it was drawn in.
        nonce::ListOf::Recovery => bridge.call(Method::SessionSnapshot, bridge::mission_param(nonce::mission_of(item))?),
        // Spec 138b R2: a ratification preview, from the bridge's own record of the previews it relayed with Apply offered.
        nonce::ListOf::Ratify => previews.read(item["id"].as_str().unwrap_or(""), std::time::Instant::now()),
        // Spec 138b C2: a proposed rule, as `app.rules_list` lists it (`private`).
        nonce::ListOf::Rule => bridge.work_read("rules", &json!({})),
        // C3: a provisional decision, as the owed list lists it (`read`); a held entry, as `app.pending_list` does (`private`).
        nonce::ListOf::Provisional => bridge.call(Method::OwedList, bridge::mission_param(item["mission"].as_str())?),
        nonce::ListOf::Held => bridge.work_read("held", &json!({"project": item["project"]})),
    }
}

/// Spec 138b §2.2 P3: a read of the host handoffs, the missions or the session, by a fixed word (`handoffs`, `missions` under `read`;
/// `handoff` by its id, `context` with `full` under `private`). The bridge builds the parameters (`work::read_params`).
#[tauri::command(async)]
fn work_read(bridge: State<'_, Arc<Bridge>>, what: String, arg: Option<Value>) -> Result<Value, String> {
    let arg = arg.unwrap_or(Value::Null);
    // Spec 151 §18.2: only the tags reach the window, and nothing of this read is kept in the app cache.
    if what == "connect_status" {
        return work::connect_status(bridge.work_read(&what, &arg));
    }
    // The `private` grant's reads of the session (`handoff`, `context`) are private as a whole; the lists are the `read` grant's.
    let kind = if matches!(what.as_str(), "handoff" | "context" | "rules" | "held") { "private" } else { "read" };
    let key = cache::view_key(kind, &what, &arg);
    kept(&bridge, key, || bridge.work_read(&what, &arg))
}

/// Spec 138b §2.2 P3: resume an opened host handoff, start a new session, or reopen a mission, `{act, handoff_id | mission_id,
/// payload_blake3}` with the drawn item's nonce. The nonce is taken out and spent first, against the item the arguments name, so a
/// malformed act uses it up too; then `work::act_params` builds the daemon's parameters from those fields alone, and the method is sent
/// on the seat's connection. The `main` window only.
#[tauri::command(async)]
fn work_act(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, nonces: State<'_, nonce::Nonces>, arg: Option<Value>) -> Result<Value, String> {
    if !answer::from_main_window(window.label()) {
        return Err("work is started from the main window only".into());
    }
    work::act(&nonces, arg.unwrap_or(Value::Null), std::time::Instant::now(), |method, params| bridge.request(method, params))
}

/// `app.decision_get` (spec 138b §2.2 P2 items 1-2, `private`): one raised decision or digest pick of the mission the window shows, its
/// body drawn by the generic decision card. Sent only when the key holds `private`; the id and the mission are checked for their form.
#[tauri::command(async)]
fn decision(bridge: State<'_, Arc<Bridge>>, id: String, mission: Option<String>) -> Result<Value, String> {
    let key = cache::view_key("private", "decision", &json!({ "id": id, "mission": mission }));
    kept(&bridge, key, || bridge.decision_read(&id, mission.as_deref()))
}

/// Answer a decision from the generic decision card (spec 138b §2.2 P2 items 1-2): `{act, id, mission_id?, choice_id, payload_blake3,
/// conditions?}`, with the decision's nonce. The nonce is taken out and spent first, against the decision the arguments name, so a
/// malformed answer uses it up too; then `answer::decision_params` builds the daemon's parameters from those fields alone, and the
/// method is sent as the key's grant allows (`review`'s with the seat, on the seat's connection). The `main` window only.
#[tauri::command(async)]
fn decide(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, nonces: State<'_, nonce::Nonces>, arg: Option<Value>) -> Result<Value, String> {
    if !answer::from_main_window(window.label()) {
        return Err("a decision is answered from the main window only".into());
    }
    let mut arg = arg.unwrap_or(Value::Null);
    let presented = nonce::strip(&mut arg);
    nonces.take(presented.as_deref(), &nonce::decision_bound(&arg), std::time::Instant::now()).map_err(|r| r.words().to_string())?;
    let Some((method, params)) = answer::decision_params(&arg) else {
        return Err("that is not an answer this app sends, or one of its fields is not of the shape it takes".into());
    };
    bridge.request(method, params)
}

/// A system notice for a Red item (spec 138b §19.5 item 6): the window names its kind and role only; [`answer::notice_words`] checks
/// both forms and writes the sentence. The app has no notification plugin (spec 111 §2: `capabilities/default.json` grants none), so the
/// notice asks for the operator's attention through core Tauri (the Dock icon) while the main window is out of sight, and returns the
/// words it would show. The `main` window only.
#[tauri::command]
fn notify(window: tauri::WebviewWindow, kind: String, role: String) -> Result<String, String> {
    if !answer::from_main_window(window.label()) {
        return Err("a notice is raised from the main window only".into());
    }
    let words = answer::notice_words(&kind, &role).ok_or("that is not a notice this app raises")?;
    if out_of_sight(window.app_handle()) {
        let _ = window.request_user_attention(Some(tauri::UserAttentionType::Critical));
    }
    Ok(words)
}

/// Export the latest session or the whole mission (spec 138b §2.2 P4a item 1): `{scope, mission?, session?}` with the export form's
/// nonce, spent first. The daemon builds the Markdown (`app.export`, `private`: asked only when the key holds it); the bridge writes the
/// reply, unchanged, into the operator's Downloads folder (`export::write`: mode `0600`, never over a file or through a link), named from
/// the mission id the daemon answered for and the time, and shows it in the Finder. Returns where it went. No Markdown, label or file
/// name comes from the window. The `main` window only.
#[tauri::command(async)]
fn export_mission(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, nonces: State<'_, nonce::Nonces>, arg: Option<Value>) -> Result<String, String> {
    if !answer::from_main_window(window.label()) {
        return Err("an export is made from the main window only".into());
    }
    let mut arg = arg.unwrap_or(Value::Null);
    let presented = nonce::strip(&mut arg);
    nonces.take(presented.as_deref(), &nonce::Bound::Form("export"), std::time::Instant::now()).map_err(|r| r.words().to_string())?;
    let scope = arg["scope"].as_str().filter(|s| matches!(*s, "session" | "mission")).ok_or("that is not an export this app asks for")?;
    let reply = bridge.export_read(scope, arg["mission"].as_str(), arg["session"].as_str())?;
    let (text, mission) = export::reply_parts(&reply)?;
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let stem = export::stem(mission, scope, secs).ok_or("not a file name this app writes")?;
    let file = export::write(&export::downloads(std::env::var_os("HOME").as_deref())?, &stem, text)?;
    show_written(&file);
    Ok(file.to_string_lossy().into_owned())
}

/// Pin to the mission notebook (spec 138b §2.2 P4a item 2; `app.notes_pin`, `control`, no seat): a finished reply or a document with the
/// daemon's hash of what was drawn, or typed text, with the item's nonce (or the typed pin's form), spent first against what the
/// arguments name; then `export::pin_params` builds the daemon's parameters from those fields' forms alone. The `main` window only.
#[tauri::command(async)]
fn pin(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, nonces: State<'_, nonce::Nonces>, arg: Option<Value>) -> Result<Value, String> {
    if !answer::from_main_window(window.label()) {
        return Err("a pin is made from the main window only".into());
    }
    let mut arg = arg.unwrap_or(Value::Null);
    let presented = nonce::strip(&mut arg);
    nonces.take(presented.as_deref(), &export::pin_bound(&arg), std::time::Instant::now()).map_err(|r| r.words().to_string())?;
    let params = export::pin_params(&arg).ok_or("that is not a pin this app sends, or one of its fields is not of the shape it takes")?;
    bridge.request(Method::NotesPin, params)
}

/// Save to the knowledge base (spec 138b §2.2 P4b; `app.kb_save`, `control`, no seat). Either a finished reply, by its task id and the
/// daemon's hash of what was drawn, with the item's nonce spent first against the one parse that is sent (`drop::save_request`); or a file dropped on the window, by the token
/// the bridge gave for it (`drop::drop_params`: the path is this bridge's, taken once; a window that names a path is refused). The `main`
/// window only.
#[tauri::command(async)]
fn kb_save(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, nonces: State<'_, nonce::Nonces>, drops: State<'_, drop::Drops>, arg: Option<Value>) -> Result<Value, String> {
    if !answer::from_main_window(window.label()) {
        return Err("a save is made from the main window only".into());
    }
    let params = drop::save_request(&drops, &nonces, arg, std::time::Instant::now())?;
    bridge.request(Method::KbSave, params)
}

/// `sources.cards` (spec 138b §2.4 K1): the open `source` cards, each with its host, its counts, its mission and the hash an answer is
/// bound to. A read of the `read` grant, sent only on a connection that proved a paired key; it writes nothing.
#[tauri::command(async)]
fn source_cards(bridge: State<'_, Arc<Bridge>>) -> Result<Value, String> {
    bridge.call(Method::SourcesCards, json!({}))
}

/// `sources.claims {host, cursor?}` (spec 098 §20.11 F1, spec 138b K1b): the claims that cite an open source card's exact host, a page at
/// a time, marked untrusted; the window draws them inert in a view of their own. A read of the `read` grant, sent only on a connection
/// that proved a paired key, with the host and the cursor checked for shape first (`bridge::claims_params`). No bound act, no nonce; it
/// writes nothing, and no `source_url` is fetched.
#[tauri::command(async)]
fn source_claims(bridge: State<'_, Arc<Bridge>>, host: String, cursor: Option<String>) -> Result<Value, String> {
    let params = bridge::claims_params(&host, cursor.as_deref())?;
    bridge.call(Method::SourcesClaims, params)
}

/// `sources.blocked` (spec 098-A1 S3, spec 138b K3): the hosts the operator rejected, ASCII, each covering its subdomains. The window
/// marks links to them and asks once before opening one (`app/src/blocked.ts`); `open_url` itself stays a plain http(s) opener. A read
/// of the `read` grant, sent only on a connection that proved a paired key; it writes nothing.
#[tauri::command(async)]
fn sources_blocked(bridge: State<'_, Arc<Bridge>>, gate: State<'_, Arc<open_gate::Gate>>) -> Result<Value, String> {
    let read = bridge.call(Method::SourcesBlocked, json!({}));
    // The bridge keeps its own copy: `open_url` judges by it, never by what the window says.
    gate.keep(&read);
    read
}

/// The nonce for an item when the window draws it (spec 138b §2.5 H2 item 1). The main window only.
#[tauri::command(async)]
fn nonce(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, nonces: State<'_, nonce::Nonces>, previews: State<'_, ratify::Previews>, item: Option<Value>) -> Result<String, String> {
    issue_nonce(&window, &bridge, &nonces, &previews, item, false)
}

/// `guard_rearm {item}` (spec 138b §2.5 H2 item 2): after a layout change, the item's nonce is void and a new one waits its 500 ms.
#[tauri::command(async)]
fn guard_rearm(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, nonces: State<'_, nonce::Nonces>, previews: State<'_, ratify::Previews>, item: Option<Value>) -> Result<String, String> {
    issue_nonce(&window, &bridge, &nonces, &previews, item, true)
}

/// `app.ratify_preview {kind, target, proposed}` (spec 138b §19.9 item 1, slice R2; `ratify`): the bridge builds the parameters from
/// those three strings alone (`ratify::preview_params`: a secret-named setting, a `specs/` file and a rewind are refused before a byte is
/// sent), and keeps the preview's id, hash and deadline when the daemon offers Apply, so its nonce can be issued. The main window only.
#[tauri::command(async)]
fn ratify_preview(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, previews: State<'_, ratify::Previews>, arg: Option<Value>) -> Result<Value, String> {
    if !answer::from_main_window(window.label()) {
        return Err("a setting is changed from the main window only".into());
    }
    let params = ratify::preview_params(&arg.unwrap_or(Value::Null))?;
    let reply = bridge.ratify_call(Method::RatifyPreview, params)?;
    previews.record(&reply, std::time::Instant::now());
    Ok(reply)
}

/// `app.ratify_apply {preview_id, hash}` (spec 138b §19.9 item 1, slice R2; `ratify`) with the drawn preview's nonce (H2): taken out and
/// spent first, on `ratify:<preview_id>` and the hash, at least 500 ms after the preview was drawn; then the id and the hash alone are
/// sent. The main window only. No dialog of any kind (§19.9 item 3).
#[tauri::command(async)]
fn ratify_apply(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, nonces: State<'_, nonce::Nonces>, previews: State<'_, ratify::Previews>, arg: Option<Value>) -> Result<Value, String> {
    if !answer::from_main_window(window.label()) {
        return Err("a setting is changed from the main window only".into());
    }
    ratify::apply(&nonces, &previews, arg.unwrap_or(Value::Null), std::time::Instant::now(), |params| bridge.ratify_call(Method::RatifyApply, params))
}

#[tauri::command]
fn conn(bridge: State<'_, Arc<Bridge>>) -> Conn {
    bridge.conn()
}

/// A view the window read, kept in the app cache (spec 138a §14.2, slice K2), or, with the daemon not connected, the view the cache
/// holds (an object marked `from_cache`), so each screen draws at once. A private read the cache holds only as a placeholder is said as [`cache::PRIVATE_WORDS`]. Only
/// the window's reads come through here: no act reads the cache (the acts read the daemon again, `read_list`), so an act on a stale row
/// is refused there (§14.2 item 5).
///
/// A read that was answered after the window went to another Delphi is given back and kept nowhere, and its failure draws nothing from the
/// new one's cache.
fn kept(bridge: &Bridge, key: String, read: impl FnOnce() -> Result<Value, String>) -> Result<Value, String> {
    let (live, from) = bridge.read_at(read);
    let Some(cache) = bridge.cache() else { return live };
    let _turn = cache.turn();
    bridge.select_cache();
    // With no Delphi found at all, the cache is the one the window showed last (`select_cache`).
    if from.map_or_else(|| bridge.pointed().is_some(), |ws| !bridge.shows(&ws)) {
        return live;
    }
    match live {
        Ok(v) => {
            cache.put(&key, &v);
            Ok(v)
        }
        Err(e) if !bridge.conn().connected => {
            match cache.get(&key) {
                Some(v) if cache::policy(&key) == cache::Policy::Private && v.get("private_ref").is_some() => Err(cache::PRIVATE_WORDS.into()),
                // An object says it is the cache's, so the window keeps saying "Updating…" (§14.2 item 4).
                Some(Value::Object(mut m)) => {
                    m.insert("from_cache".into(), Value::Bool(true));
                    Ok(Value::Object(m))
                }
                Some(v) => Ok(v),
                None => Err(e),
            }
        }
        Err(e) => Err(e),
    }
}

/// [`kept`] for a read of the mission the window names: with the daemon not connected, a view the cache holds of another mission is not
/// drawn as this one's (spec 138b §21.2 item 1).
fn kept_of(bridge: &Bridge, key: String, mission: Option<&str>, read: impl FnOnce() -> Result<Value, String>) -> Result<Value, String> {
    let mut failed = None;
    let v = kept(bridge, key, || read().inspect_err(|e| failed = Some(e.clone())))?;
    match (failed, mission, v["mission_id"].as_str()) {
        (Some(e), Some(asked), Some(held)) if asked != held => Err(e),
        _ => Ok(v),
    }
}

/// What the window draws first (spec 138a §14.2 item 4): once the bridge's first try to attach has an outcome (at most `wait`), the
/// daemon's `observe.state` with its forget epoch checked against the cache's first (a moved or `null` epoch wipes the workspace's cache
/// before anything is drawn, AC-23), or, with no daemon to ask, the cache as it is (AC-22). `null`: nothing to draw, or the start
/// screen is showing.
///
/// `mission`: the one `app.project_open` named for the project that was picked; only that one is drawn. Without one (a workspace with no
/// project) it is the daemon's own.
pub fn first_draw(bridge: &Bridge, wait: Duration, mission: Option<&str>) -> Value {
    let Some(cache) = bridge.cache() else { return Value::Null };
    let until = std::time::Instant::now() + wait;
    while bridge.conn().detail == bridge::LOOKING && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(25));
    }
    if bridge.held() {
        return Value::Null;
    }
    if !bridge.conn().connected {
        let _turn = cache.turn();
        bridge.select_cache();
        let kept = cache.first_draw(None);
        return if mission.is_none_or(|m| kept["state"]["mission_id"] == m) { kept } else { Value::Null };
    }
    // Connected: nothing is drawn from the cache before its epoch is checked; a failed read draws nothing here (the window reads again).
    let (live, from) = bridge.read_at(|| bridge.state(mission));
    let _turn = cache.turn();
    bridge.select_cache();
    match live {
        Ok(v) if from.is_some_and(|ws| bridge.shows(&ws)) => cache.first_draw(Some(v)),
        _ => Value::Null,
    }
}

/// The app cache's first draw (`first_draw`): `{state, snapshot, approvals, cached}` or `null`.
#[tauri::command(async)]
fn cached(bridge: State<'_, Arc<Bridge>>, mission: Option<String>) -> Value {
    first_draw(&bridge, Duration::from_secs(3), mission.as_deref())
}

/// `observe.state`: the daemon's folded picture of the mission the window shows (`mission`; none before it has drawn one); its `app_seq` seeds the bridge's turn order (spec 138a §13.5).
#[tauri::command(async)]
fn state(bridge: State<'_, Arc<Bridge>>, mission: Option<String>) -> Result<Value, String> {
    kept_of(&bridge, "read:state".into(), mission.as_deref(), || bridge.state(mission.as_deref()))
}

/// `observe.snapshot`: the newest persisted events of the kinds the daemon folds.
#[tauri::command(async)]
fn snapshot(bridge: State<'_, Arc<Bridge>>, mission: Option<String>) -> Result<Value, String> {
    let params = bridge::mission_param(mission.as_deref())?;
    kept_of(&bridge, "read:snapshot".into(), mission.as_deref(), || bridge.call(Method::ObserveSnapshot, params))
}

/// `session.snapshot`: the daemon's mode, budget and which agents are on.
#[tauri::command(async)]
fn session(bridge: State<'_, Arc<Bridge>>, mission: Option<String>) -> Result<Value, String> {
    let params = bridge::mission_param(mission.as_deref())?;
    kept_of(&bridge, "read:session".into(), mission.as_deref(), || bridge.call(Method::SessionSnapshot, params))
}

/// `usage.get` (a narrator read): the current mission's token use, grouped by mission. Settings draws its tokens and calls, never
/// its money (specs/151 §11.7 OD-7).
#[tauri::command(async)]
fn usage(bridge: State<'_, Arc<Bridge>>, mission: Option<String>) -> Result<Value, String> {
    let mut params = bridge::mission_param(mission.as_deref())?;
    params["group"] = json!("mission");
    kept_of(&bridge, "read:usage".into(), mission.as_deref(), || bridge.call(Method::UsageGet, params))
}

/// One knowledge base read (`kb.get`): search, a listing, a document or a picture beside one, and nothing else under
/// `/v1/`. A picture's size is clamped here as well as by the daemon (`bridge::kb_target`).
#[tauri::command(async)]
fn kb(bridge: State<'_, Arc<Bridge>>, target: String) -> Result<Value, String> {
    let Some(target) = bridge::kb_target(&target) else {
        return Err("that is not a knowledge base read this app makes".into());
    };
    let key = cache::view_key("kb", &target, &Value::Null);
    kept(&bridge, key, || bridge.call(Method::KbGet, json!({ "target": target })))
}

/// One of the encyclopedia's eleven reads (spec 117 §3 item 1): topic pages, their versions and links, research topics,
/// one source, one claim, agent memory, what changed. The window names the read and its arguments; `ency::read` picks the
/// method and builds the parameters. Sent only when this app proved a paired key (spec 120): otherwise the answer is the
/// sentence that says so, and the daemon is not asked.
#[tauri::command(async)]
fn encyclopedia(bridge: State<'_, Arc<Bridge>>, read: String, arg: Option<Value>) -> Result<Value, String> {
    let arg = arg.unwrap_or(Value::Null);
    let Some((method, params)) = ency::read(&read, &arg) else {
        return Err("that is not an encyclopedia read this app makes".into());
    };
    let key = cache::view_key("ency", &read, &arg);
    kept(&bridge, key, || bridge.call(method, params).map(|reply| ency::shown(method, &arg, reply)))
}

/// One of the four requests of the daemon's `request` grant (spec 120 §4.2, §6 item 1): continue a research topic, ask a
/// follow-up question, rebuild a topic page, dispute a claim. The window names the request and hands over ids and what
/// the operator typed; `ask::request` picks the method and builds the parameters from those fields alone. Sent only when
/// this app proved a paired key that holds `request`: otherwise the answer is the sentence that says so, and the daemon
/// is not asked.
#[tauri::command(async)]
fn request(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, nonces: State<'_, nonce::Nonces>, what: String, arg: Option<Value>) -> Result<Value, String> {
    let mut arg = arg.unwrap_or(Value::Null);
    // Following a Council is a bound act (spec 138b P2, red-team read of #1068): its nonce, issued for the Council and the hash of the
    // verdict drawn, is taken out and spent first, before the parameters are checked.
    if what == "council.follow" {
        if !answer::from_main_window(window.label()) {
            return Err("work is stopped from the main window only".into());
        }
        let presented = nonce::strip(&mut arg);
        nonces.take(presented.as_deref(), &nonce::council_bound(&arg), std::time::Instant::now()).map_err(|r| r.words().to_string())?;
    } else if arg.get("nonce").is_some() {
        return Err("that is not a request this app makes, or one of its fields is not of the shape it takes".into());
    }
    let Some((method, params)) = ask::request(&what, &arg) else {
        return Err("that is not a request this app makes, or one of its fields is not of the shape it takes".into());
    };
    // Spec 138a §2.2 item 7: stopping work, like answering a card, is the `main` window's only; so are the Councils (spec 138b P2).
    if Method::CONTROLS.contains(&method) && !answer::from_main_window(window.label()) {
        return Err("work is stopped from the main window only".into());
    }
    bridge.request(method, params)
}


/// What the start screen is drawn from (spec 130 §4): the daemons found in the run folder of the Delphi home, whether the
/// bridge is waiting for one to be chosen, and which one it is attached to.
#[derive(serde::Serialize)]
struct Daemons {
    held: bool,
    current: Option<String>,
    /// The app's own version (`0.0.0` in a build that was not made for a release), for a card that says the daemon's differs.
    app_version: String,
    daemons: Vec<locate::Found>,
    /// Whether an installed `delphi` exists, and this app's bundled one (spec 122 §10.1 item 3), for the empty state.
    program: locate::Program,
}

/// The daemons on this machine (spec 130 §3.1), each with a summary read through `observe.state` when `summaries` is asked
/// for (the start screen and the switcher ask while they are showing, and no daemon is read more than every five seconds).
/// It reads files and sockets of the Delphi home and starts nothing.
#[tauri::command(async)]
fn daemons(app: tauri::AppHandle, bridge: State<'_, Arc<Bridge>>, summaries: Option<bool>) -> Result<Daemons, String> {
    let daemons = bridge.daemons(&home()?, summaries.unwrap_or(false));
    Ok(Daemons { held: bridge.held(), current: bridge.current(), app_version: app.package_info().version.to_string(), daemons, program: locate::program() })
}

/// The list of projects (spec 151 §14.6) and what the start screen needs with it.
#[derive(serde::Serialize)]
struct Projects {
    #[serde(flatten)]
    list: projects::Lines,
    /// The last pick, which the app opens again when its Delphi runs (item 7).
    last: Option<projects::Last>,
    /// Whether the bridge shows nothing: no project is open.
    held: bool,
    /// The workspace whose daemon the window is attached to, by its hash.
    current: Option<String>,
    program: locate::Program,
}

/// Every registered project of the home (spec 151 §14.6 items 1, 3 and 4). `summaries`: with what waits in each, read as `daemons` reads it.
/// `open`: the line the window shows, kept in the list whatever its limit. It reads the home's files and starts nothing.
#[tauri::command(async)]
fn projects(bridge: State<'_, Arc<Bridge>>, summaries: Option<bool>, open: Option<String>) -> Result<Projects, String> {
    projects_of(&bridge, summaries.unwrap_or(false), open)
}

fn projects_of(bridge: &Bridge, summaries: bool, open: Option<String>) -> Result<Projects, String> {
    let home = home()?;
    let current = bridge.current().filter(|_| !bridge.held());
    let last = projects::last(&home);
    let keep: Vec<String> = open.into_iter().chain(last.iter().map(|l| l.key.clone())).collect();
    let found = bridge.daemons(&home, summaries);
    let with = projects::With { found: &found, paired: bridge.has_key(), keep: &keep, max: projects::LINES_MAX };
    let list = locate::operator_uid(&home).map(|uid| projects::lines(&home, uid, &with)).unwrap_or_default();
    Ok(Projects { list, last, held: bridge.held(), current, program: locate::program() })
}

/// What the app does as it starts (spec 151 §14.6 items 2 and 7, §18.1). Nothing is shown until a project is opened: the window reads the
/// list and opens the last pick when its Delphi runs, or shows the start screen. A terminal that started the app with `delphi app` left a
/// pairing ticket on the standard input (a pipe); a window started any other way has none. It is used at once, at the daemon that gave it,
/// since a ticket does not wait for a pick; that neither picks a project nor changes the one shown.
/// One that could not be used there (its daemon is gone) is dropped: another daemon would only refuse it. Reading it may take two seconds,
/// so a project may be open by now: the caller holds the bridge before the window can ask for one, and nothing here does.
fn launch(bridge: &Bridge, ticket: Option<String>) {
    bridge.offer_ticket(ticket);
    if bridge.has_ticket() {
        if let Some(app) = locate::locate().and_then(|l| locate::app_socket_in(&l.info)) {
            bridge.pair_while_held(&app);
        }
        bridge.drop_ticket();
    }
}

/// Start the workspace `name` (spec 138a §2.6): `delphi daemon start --workspace=<name> [--home=<home>]`, which returns once the daemon is
/// ready or the attempt was rolled back. `name` is a folder of the home's workspaces ([`projects::target`]), never the window's word.
fn start_named(home: &std::path::Path, name: &str) -> Result<String, String> {
    let exe = start::program().ok_or("no installed delphi was found; install it, then try again")?;
    start::run(start::command(&exe, &start::argv(name, home, locate::default_home().as_deref())), start::WAIT)
}

/// Open the project a line of the list names, up to showing it (`opening::open`): `{hash, project, mission, …}`, or `{refused, detail}`. With
/// `start`, which only a pick, Try again and Open send, its Delphi is started when it does not run. The window still shows the project it
/// was on; `show_project` moves it. The main window only: `app.project_open` is a control.
#[tauri::command(async)]
fn open_project(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, key: String, start: bool) -> Result<Value, String> {
    if !answer::from_main_window(window.label()) {
        return Err("a project is opened from the main window only".into());
    }
    let home = home()?;
    let uid = locate::operator_uid(&home).ok_or("the Delphi home could not be read")?;
    let at = opening::Place { home: &home, uid };
    let done = match opening::open(&bridge, &at, &key, start, &|name| start_named(&home, name)) {
        Ok(o) => serde_json::to_value(o),
        Err(r) => serde_json::to_value(r),
    };
    done.map_err(|e| e.to_string())
}

/// Show the project that was just opened: attach to its workspace's daemon when that is another one, and keep the pick (spec 151 §14.6 items
/// 2 and 7). `pick`: the window's number for it; an earlier one that comes late changes nothing and answers `false`. `name`: what the line
/// said, kept for the sentence said when the project is gone.
#[tauri::command(async)]
fn show_project(bridge: State<'_, Arc<Bridge>>, gate: State<'_, Arc<open_gate::Gate>>, key: String, name: String, pick: u64) -> Result<bool, String> {
    let home = home()?;
    let uid = locate::operator_uid(&home).ok_or("the Delphi home could not be read")?;
    let target = projects::target(&home, uid, &key).map_err(String::from)?;
    let found = locate::look(&home, uid, &target.hash).filter(|f| f.answers || f.state == locate::State::Unchecked).ok_or("not_running")?;
    if !bridge.adopt(pick, &found, locate::info_for) {
        return Ok(false);
    }
    gate.forget();
    // A pick that cannot be kept is still shown; the start screen then has no line to come back to.
    let _ = projects::remember(&home, &target, &name);
    Ok(true)
}

/// Stop everything a Delphi older than this app is running (spec 138b §22.1 item 4), after the window said so and was told yes. The main
/// window only.
#[tauri::command(async)]
fn stop_everything(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, key: String) -> Result<Value, String> {
    if !answer::from_main_window(window.label()) {
        return Err("work is stopped from the main window only".into());
    }
    let home = home()?;
    let uid = locate::operator_uid(&home).ok_or("the Delphi home could not be read")?;
    opening::stop_everything(&bridge, &opening::Place { home: &home, uid }, &key)
}

/// How often the bridge reads the needs-you total of every workspace, and, while the window is not visible, the attached daemon's
/// waiting cards (spec 138a §2.4 items 3 and 6). Spec 130's summary limits apply to each read.
pub const REFRESH: Duration = Duration::from_secs(30);
/// The window's title with no card waiting (`tauri.conf.json`).
pub const TITLE: &str = "Delphi";

/// The window's title for a needs-you total (spec 138a §2.4 item 4, AC-16): `Delphi (3)`, or `Delphi` with no card waiting. A
/// number only: it is built from counts and nothing else, since a title is visible in screen sharing and Mission Control.
pub fn title_for(n: NeedsYou) -> String {
    if n.cards == 0 {
        TITLE.to_string()
    } else {
        format!("{TITLE} ({})", n.cards)
    }
}

/// The Dock badge for a needs-you total: the count, or none (the badge is cleared) with no card waiting.
pub fn badge_for(n: NeedsYou) -> Option<i64> {
    (n.cards > 0).then_some(i64::from(n.cards))
}

/// The needs-you total of every workspace of the home (spec 138a §2.4 item 3): the daemons with their summaries, within spec
/// 130's limits (`locate::SUMMARIES_MAX`, `SUMMARY_TIMEOUT`, `SUMMARY_EVERY`), and the list made of them.
fn needs_now(bridge: &Bridge) -> Result<NeedsYou, String> {
    let home = home()?;
    let found = bridge.daemons(&home, true);
    let uid = locate::operator_uid(&home).ok_or("the Delphi home could not be read")?;
    let list = bridge.workspaces_of(&home, uid, &found);
    Ok(locate::needs_you_total(&found, &list))
}

/// Put a total on the Dock badge and in the main window's title, through core Tauri (no plugin, no notification).
fn show_needs(app: &tauri::AppHandle, n: NeedsYou) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_title(&title_for(n));
        let _ = w.set_badge_count(badge_for(n));
    }
}

/// Whether the main window cannot be seen: hidden, minimized, or not the window in front (on another Space or behind another).
fn out_of_sight(app: &tauri::AppHandle) -> bool {
    app.get_webview_window("main").is_none_or(|w| !w.is_visible().unwrap_or(true) || w.is_minimized().unwrap_or(false) || !w.is_focused().unwrap_or(true))
}

/// Every [`REFRESH`]: the needs-you total onto the badge, the title and the window's title row; and while the window is out of
/// sight, the attached daemon's waiting cards (`approval.list`, a read) into the window's state, so a card whose event was not
/// handled while hidden is there when the window is shown (spec 138a §2.4 item 6).
fn refresh_loop(app: tauri::AppHandle, bridge: Arc<Bridge>) {
    loop {
        std::thread::sleep(REFRESH);
        if let Ok(n) = needs_now(&bridge) {
            show_needs(&app, n);
            let _ = app.emit("delphi://needs", n);
        }
        if out_of_sight(&app) && bridge.conn().connected {
            // The same read, with the same fields, as the `approvals` command the window makes itself.
            // Tagged with the Delphi it was read from, as a batch of events is; one the window left meanwhile is not sent at all.
            if let (Ok(cards), Some(daemon)) = bridge.read_at(|| bridge.call(Method::ApprovalList, json!({})).map(answer::with_fields)) {
                let _ = app.emit("delphi://approvals", json!({ "daemon": daemon, "cards": cards }));
            }
        }
    }
}

/// The needs-you total now, for the title row; it also sets the badge and the title. The window asks on opening and on focus.
#[tauri::command(async)]
fn needs(app: tauri::AppHandle, bridge: State<'_, Arc<Bridge>>) -> Result<NeedsYou, String> {
    let n = needs_now(&bridge)?;
    show_needs(&app, n);
    Ok(n)
}

fn home() -> Result<std::path::PathBuf, String> {
    locate::delphi_home().ok_or_else(|| "Delphi is not set up on this computer".to_string())
}

/// The operator's own marks (spec 117 §5): read pages, notes on passages, pins. Kept in `<home>/app/marks.json` and never
/// sent to the daemon; reading them creates nothing.
#[tauri::command(async)]
fn marks_load() -> Result<Value, String> {
    marks::load(&home()?)
}

#[tauri::command(async)]
fn marks_save(marks: Value) -> Result<(), String> {
    marks::save(&home()?, &marks)
}

/// The daemon's decision for the page the window would export or print (spec 141 §2.4, the page-export row; `sink`): the page
/// is read again, and its reply decides. `Ok(None)`: send; `Ok(Some(line))`: send labelled, once the operator confirmed.
fn page_gate(bridge: &Bridge, slug: &str, version: Option<&str>, confirmed: bool) -> Result<(Value, Option<String>), String> {
    let (method, params) = sink::page_read(slug, version).ok_or("that is not a page this app exports or prints")?;
    let reply = bridge.call(method, params)?;
    let line = sink::decide(&reply, confirmed)?;
    Ok((reply, line))
}

/// Export a page as Markdown (spec 117 §5 item 4): written to `<home>/app/exports/<name>.md` with its banner, and shown
/// in the Finder. Returns where it was written. Only what the page's label allows (spec 141 §2.4): a refused page is not
/// written, and a labelled one only after the operator confirmed in the window, beginning with its visible line.
#[tauri::command(async)]
fn export_page(bridge: State<'_, Arc<Bridge>>, name: String, text: String, slug: String, version: Option<String>, confirmed: Option<bool>) -> Result<String, String> {
    let (reply, line) = page_gate(&bridge, &slug, version.as_deref(), confirmed.unwrap_or(false))?;
    let text = sink::exported(&reply, &text, line.as_deref())?;
    let file = marks::export(&home()?, &name, &text)?;
    show_written(&file);
    Ok(file.to_string_lossy().into_owned())
}

/// The system's print dialog for the page in the window (spec 117 §5 item 4): the operator prints it or saves it as PDF. Only
/// what the page's label allows (spec 141 §2.4): a refused page is not printed, and a labelled one only after the operator
/// confirmed in the window (the window shows the visible line at the top of the page it prints).
#[tauri::command(async)]
fn print_page(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, slug: String, version: Option<String>, confirmed: Option<bool>) -> Result<(), String> {
    page_gate(&bridge, &slug, version.as_deref(), confirmed.unwrap_or(false))?;
    window.print().map_err(|e| format!("the print dialog could not be opened: {e}"))
}

/// Show a file the app just wrote (a page's export, spec 117 §5 item 4; a mission's, spec 138b P4a) in the Finder: shown, never opened or
/// run. A system that cannot show it still has the file, and the window says where. One process-start site for both.
fn show_written(file: &std::path::Path) {
    if cfg!(target_os = "macos") {
        let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(file).status();
    }
}

fn handed_over(done: std::io::Result<std::process::ExitStatus>, what: &str) -> Result<(), String> {
    match done {
        Ok(s) if s.success() => Ok(()),
        _ => Err(format!("{what} could not be opened")),
    }
}

fn system_open(target: &std::ffi::OsStr) -> std::io::Result<std::process::ExitStatus> {
    std::process::Command::new(if cfg!(target_os = "macos") { "/usr/bin/open" } else { "xdg-open" }).arg(target).status()
}

/// Show a file in the Finder (spec 111 §2.6). The path is one the daemon listed or an agent named; it is shown only when it
/// is a file inside the workspace or a registered project once links are followed, and it is revealed, never opened or run.
#[tauri::command(async)]
fn reveal(bridge: State<'_, Arc<Bridge>>, path: String) -> Result<(), String> {
    let file = locate::find(&locate::roots(&bridge.info()), &path).ok_or("that is not a file in the workspace or a registered project")?;
    if cfg!(target_os = "macos") {
        handed_over(std::process::Command::new("/usr/bin/open").arg("-R").arg(&file).status(), "the file")
    } else {
        // Elsewhere: the folder that holds it.
        handed_over(system_open(file.parent().unwrap_or(&file).as_os_str()), "the folder")
    }
}

/// Open a deck, a page, a document, a picture or a recording in the system's browser or viewer (spec 111 §2.6). The same
/// confinement as `reveal`, and only for the kinds in `locate::OPENABLE`: never a program, a script or an archive.
#[tauri::command(async)]
fn open_file(bridge: State<'_, Arc<Bridge>>, path: String) -> Result<(), String> {
    let file = locate::find(&locate::roots(&bridge.info()), &path).ok_or("that is not a file in the workspace or a registered project")?;
    if !locate::openable(&file) {
        return Err("the app does not open that kind of file; show it in the Finder instead".into());
    }
    handed_over(system_open(file.as_os_str()), "the file")
}

/// Open a web address in the system's browser. Only `http` and `https`, and nothing that could be read as an option or a path.
/// Spec 138b K3: an address on a host the operator rejected, or a subdomain of one, or any address while the bridge's copy of the
/// list could not be read, opens only with the `token` `open_ask` issued for that exact address when the window drew its question,
/// spent at least 500 ms later (`open_gate`); without it the refusal starts `ask before opening: `, and the window asks.
#[tauri::command(async)]
fn open_url(bridge: State<'_, Arc<Bridge>>, gate: State<'_, Arc<open_gate::Gate>>, url: String, token: Option<String>) -> Result<(), String> {
    if !web_address(&url) {
        return Err("only http and https addresses are opened".into());
    }
    gate.allow(&url, token.as_deref(), || bridge.call(Method::SourcesBlocked, json!({})), std::time::Instant::now())?;
    handed_over(system_open(std::ffi::OsStr::new(&url)), "the address")
}

/// The confirmation token for the question the window draws before it opens `url` (spec 138b K3): one-time, for that exact address,
/// spendable by `open_url` from 500 ms after it was issued. The main window only.
#[tauri::command(async)]
fn open_ask(window: tauri::WebviewWindow, gate: State<'_, Arc<open_gate::Gate>>, url: String) -> Result<String, String> {
    if !answer::from_main_window(window.label()) {
        return Err("an address is opened from the main window only".into());
    }
    if !web_address(&url) {
        return Err("only http and https addresses are opened".into());
    }
    gate.issue(&url, std::time::Instant::now())
}

/// `http://` or `https://` followed by a host, with no space, control character or quote anywhere. The authority is a host alone,
/// starting with a letter or digit, with a port of at most 65535 and no userinfo (red-team read of #1069, P1: `https://trusted.gov@evil.example`
/// must not pass for `trusted.gov`, and an address with no host is not opened).
pub fn web_address(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    let plain = url.len() <= 2048 && !url.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '`' | '\\' | '<' | '>'));
    plain && rest.is_some_and(|r| host_alone(r.split(['/', '?', '#']).next().unwrap_or("")))
}

/// An authority that is a host and at most a port: no `@`, a host that starts with an ASCII letter or digit and holds only letters,
/// digits, `.` and `-`, and a port of one to five digits, at most 65535.
fn host_alone(authority: &str) -> bool {
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    let port_ok = port.is_none_or(|p| (1..=5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u32>().is_ok_and(|n| n <= 65535));
    port_ok && host.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) && host.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-')
}

/// Spec 138b H1 (AC-16): whether the window may go to `url`. Only the app's own origin: `tauri://localhost`, on Windows and
/// Android the `http(s)://tauri.localhost` form Tauri serves it from there, and in a development run the dev server the
/// configuration names. Anything else, a web page or a `javascript:`, `file:`, `data:` or `about:` address included, is refused;
/// an outside page opens only through `open_url`, in the system's browser.
pub fn own_origin(url: &tauri::Url, dev: Option<&tauri::Url>) -> bool {
    origin_allowed(url, dev, cfg!(any(windows, target_os = "android")))
}

/// [`own_origin`], with whether this platform serves the app from `http(s)://tauri.localhost` (`localhost_form`) named.
fn origin_allowed(url: &tauri::Url, dev: Option<&tauri::Url>, localhost_form: bool) -> bool {
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let host = url.host_str();
    let same = |d: &tauri::Url| d.scheme() == url.scheme() && d.host_str() == host && d.port_or_known_default() == url.port_or_known_default();
    (url.scheme() == "tauri" && host == Some("localhost") && url.port().is_none())
        || (localhost_form && matches!(url.scheme(), "http" | "https") && host == Some("tauri.localhost") && url.port().is_none())
        || dev.is_some_and(same)
}

/// The `main` window, built here rather than by the configuration (`"create": false`) so that it carries the navigation guard: it
/// stays on the app's own origin ([`own_origin`]) and opens no other window (spec 138b H1 item 2).
fn main_window(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let conf = app.config().app.windows.iter().find(|w| w.label == answer::MAIN_WINDOW).cloned().ok_or("the main window is not configured")?;
    let dev = if tauri::is_dev() { app.config().build.dev_url.clone() } else { None };
    tauri::WebviewWindowBuilder::from_config(app.handle(), &conf)?
        .on_navigation(move |url| own_origin(url, dev.as_ref()))
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .build()?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // The guarded window first, so the bridge's first notification has a window to reach.
            main_window(app)?;
            // Only a pick names a daemon to attach to (`Bridge::adopt`): there is none to find before one.
            let locator: bridge::Locator = Box::new(|| None);
            // The key is kept per Delphi home (spec 120 §2 item 4): the keychain on macOS, a file only the operator reads elsewhere.
            let bridge = match locate::delphi_home() {
                Some(home) => Bridge::with_keys(env!("CARGO_PKG_VERSION"), locator, key::default_store(&home)),
                None => Bridge::new(env!("CARGO_PKG_VERSION"), locator),
            };
            // Before the window can reach the bridge at all: a pick made while the ticket is read is never undone (spec 151 §14.6 item 7).
            bridge.hold();
            // The app cache (spec 138a §14.2, slice K2): in the app's own data folder, one folder per workspace.
            bridge.set_cache(Arc::new(cache::AppCache::new(app.path().app_data_dir().ok().map(|d| d.join("cache")))));
            app.manage(bridge.clone());
            // The nonces of drawn items: in this process's memory only (spec 138b §2.5 H2).
            app.manage(nonce::Nonces::new());
            app.manage(ratify::Previews::default());
            // The paths of files dropped on the window, by token (spec 138b P4b): in this process's memory only.
            app.manage(drop::Drops::new());
            // The bridge's copy of the rejected hosts and the one confirmation token (spec 138b K3).
            let gate = Arc::new(open_gate::Gate::new());
            app.manage(gate.clone());
            let sink: Arc<dyn Sink> = Arc::new(Window(app.handle().clone(), Arc::new(nap::Nap::new()), gate));
            let (handle, refreshed) = (app.handle().clone(), bridge.clone());
            std::thread::spawn(move || refresh_loop(handle, refreshed));
            std::thread::spawn(move || {
                launch(&bridge, key::ticket_from_stdin());
                bridge.run(sink)
            });
            Ok(())
        })
        // Focus rebuilds the window's view (spec 138a §2.4 item 2): the window is told, and reads again.
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::Focused(true) => {
                let _ = window.emit("delphi://focus", ());
            }
            // A file dropped on the main window (spec 138b P4b): the bridge keeps the paths and the window is sent tokens, names and sizes.
            tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) if answer::from_main_window(window.label()) => {
                let got = window.state::<drop::Drops>().receive(paths, std::time::Instant::now());
                let _ = window.emit("delphi://drop", got);
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![info, conn, cached, state, snapshot, session, usage, daemons, projects, open_project, show_project, stop_everything, kb, encyclopedia, request, needs, approvals, source_cards, source_claims, sources_blocked, owed, private_read, decision, answer, decide, notify, export_mission, pin, kb_save, work_read, work_act, ratify_preview, ratify_apply, nonce, guard_rearm, marks_load, marks_save, export_page, print_page, reveal, open_file, open_ask, open_url])
        .run(tauri::generate_context!())
        .expect("the Delphi window could not start");
}

#[cfg(test)]
mod tests {
    use super::{badge_for, origin_allowed, own_origin, reduce_motion, title_for, web_address};
    use crate::locate::{self, Found, NeedsYou, State, WorkspaceList};
    use serde_json::json;

    // Spec 138a AC-16: a waiting card whose role, task and summary hold marker text puts a number on the badge and in the title,
    // and nothing else; with no card waiting the badge is cleared and the title has no count.
    #[test]
    fn spec_138a_ac_16_badge_and_title_show_a_number_only() {
        let marker = "MARKER-ROLE-TASK-SUMMARY";
        let state = json!({
            "agents": {marker: {"state": "waiting on you", "task_id": marker}},
            "tasks": {marker: {"id": marker, "flow": marker, "prompt": marker}},
            "approvals": {"ap_1": {"role": marker, "summary": marker, "since_ms": 1, "task_id": marker}, "ap_2": {"role": marker, "summary": "<b>x</b>", "since_ms": 2, "task_id": marker}},
            "waiting": {"projects": {marker: 1}, "no_project": 1},
            "mission_id": marker,
        });
        let found = |hash: &str, summary: Option<locate::Summary>| Found {
            hash: hash.into(), state: State::Running, answers: true, workspace_name: marker.into(), workspace: marker.into(), home: String::new(), version: String::new(),
            pid: 1, started: String::new(), narrator_socket: Default::default(), app_socket: Default::default(), summary, update_available: None, restart_pending: false, started_from: "launchd".into(),
        };
        let all = [found("a", Some(locate::summarize_state(&state))), found("b", Some(locate::summarize_state(&state))), found("c", None)];
        let list = WorkspaceList { home: String::new(), workspaces: Vec::new(), not_shown: 0, overflow: None };
        let n = locate::needs_you_total(&all, &list);
        assert_eq!(n.cards, 4);
        let (title, badge) = (title_for(n), badge_for(n));
        assert_eq!((title.as_str(), badge), ("Delphi (4)", Some(4)));
        assert!(!title.contains("MARKER") && !title.contains('<'));
        assert!(title.trim_start_matches("Delphi").chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '(' | ')')), "{title}");
        // What the window is sent is counts and nothing else.
        let sent = serde_json::to_value(n).unwrap();
        assert_eq!(sent.as_object().unwrap().keys().cloned().collect::<Vec<_>>(), vec!["cards", "not_checked"]);
        assert!(sent.as_object().unwrap().values().all(|v| v.is_u64()));
        // No waiting card: no count in the title, and the badge is cleared. A workspace not checked adds nothing.
        let none = NeedsYou { cards: 0, not_checked: 3 };
        assert_eq!((title_for(none).as_str(), badge_for(none)), ("Delphi", None));
    }

    #[test]
    fn spec_138a_ac_9_delphi_reduce_motion_or_no_color_stills_the_window() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        assert!(reduce_motion(env(&[("DELPHI_REDUCE_MOTION", "1")])));
        assert!(reduce_motion(env(&[("NO_COLOR", "1")])));
        assert!(!reduce_motion(env(&[])));
        assert!(!reduce_motion(env(&[("DELPHI_REDUCE_MOTION", "0")])));
        assert!(!reduce_motion(env(&[("DELPHI_REDUCE_MOTION", ""), ("NO_COLOR", "")])));
    }

    /// Spec 138b AC-16: the window stays on the app's own origin and opens no other window; an outside page goes to the browser.
    #[test]
    fn spec_138b_ac_16_navigation_away_and_new_windows_are_refused() {
        let url = |s: &str| tauri::Url::parse(s).unwrap();
        let dev = url("http://localhost:5199");
        for ok in ["tauri://localhost", "tauri://localhost/index.html#/work"] {
            assert!(own_origin(&url(ok), None), "{ok}");
        }
        // `http(s)://tauri.localhost` is the app's own origin only where Tauri serves it from there (red-team P2 #4).
        for form in ["http://tauri.localhost/", "https://tauri.localhost/assets/x.js"] {
            assert!(origin_allowed(&url(form), None, true), "{form}");
            assert!(!origin_allowed(&url(form), None, false), "{form}");
            assert_eq!(own_origin(&url(form), None), cfg!(any(windows, target_os = "android")), "{form}");
        }
        assert!(own_origin(&url("http://localhost:5199/src/main.tsx"), Some(&dev)), "the dev server, in a development run");
        for bad in [
            "https://example.com", "http://localhost:5199/", "http://localhost:5200/", "https://tauri.localhost.example.com/", "http://tauri.localhost:8080/",
            "tauri://example.com", "tauri://localhost:1/", "https://user@tauri.localhost/", "javascript:alert(1)", "file:///etc/hosts", "data:text/html,<b>x</b>",
            "about:blank", "blob:tauri://localhost/1", "ipc://localhost/answer",
        ] {
            assert!(!origin_allowed(&url(bad), None, true), "{bad}");
        }
        assert!(!own_origin(&url("http://localhost:5200/"), Some(&dev)) && !own_origin(&url("https://localhost:5199/"), Some(&dev)));
        // The window is built with the guard and a refusal of every new window, first; the configuration does not build it unguarded.
        let lib = include_str!("lib.rs");
        let body = lib.split("fn main_window(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap_or_default();
        assert!(body.contains(".on_navigation(move |url| own_origin(url, dev.as_ref()))"), "{body}");
        assert!(body.contains(".on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)"), "{body}");
        let setup = lib.split(".setup(|app| {").nth(1).unwrap_or_default();
        assert!(setup.find("main_window(app)?;").is_some_and(|at| at < setup.find("let locator").unwrap_or(0)), "the guarded window is built first");
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["app"]["windows"][0]["create"], json!(false));
        // The way out stays: `open_url` hands a plain web address to the system's browser.
        assert!(lib.contains("handed_over(system_open(std::ffi::OsStr::new(&url)), \"the address\")"));
    }

    #[test]
    fn only_a_plain_web_address_is_handed_to_the_browser() {
        for ok in ["https://example.com", "http://example.com/a/b?c=d#e", "https://127.0.0.1:8080/x"] {
            assert!(web_address(ok), "{ok}");
        }
        // Red-team read of #1069 (P1): userinfo, a bad port and an empty host are refused; an `@` in the path is not userinfo.
        for ok in ["https://medium.com/@someone", "https://example.com:443/", "https://münchen.example/x"] {
            assert!(web_address(ok), "{ok}");
        }
        for bad in ["https://trusted.gov@evil.example/x", "https://user:pw@example.com", "https://@example.com", "https://example.com:99999/", "https://example.com:x/", "https://example.com:/", "https://:80/", "https://example.com:80:80/", "https://exa_mple.com/", "https://[::1]/"] {
            assert!(!web_address(bad), "{bad}");
        }
        for bad in ["file:///etc/hosts", "javascript:alert(1)", "https://", "https:// example.com", "-a https://example.com", "https://-flag", "ftp://example.com", "https://example.com/\n", "https://exa\"mple.com", "/Applications/Calculator.app", ""] {
            assert!(!web_address(bad), "{bad}");
        }
    }
}

#[cfg(test)]
mod projects_tests;
