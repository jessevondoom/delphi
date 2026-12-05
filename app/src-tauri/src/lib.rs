//! Delphi desktop (spec 111): a window that shows what the daemon knows and changes nothing. This crate is the bridge: it finds
//! the daemon, attaches on the read-only narrator scope, and gives the window a few named reads and the daemon's notifications.
//! When a terminal has paired it (spec 120), it attaches on the app socket instead, proving its key on every connection; the
//! window is given the same reads either way, and a paired window the encyclopedia's reads as well (spec 117 §3; `ency`).
//! A paired window whose key holds `request` may also ask for four things to be started (spec 120 §4.2; `ask`), and one whose key
//! holds `answer` may answer a card from the card view (spec 138a §2.2; `answer`).
//! The operator's own marks on the encyclopedia (spec 117 §5; `marks`) are kept in the app's folder and never sent anywhere.
//! In a home it holds a paired key for, a workspace with no running daemon has Start (spec 138a §2.6; `start`): the one place the
//! app starts a daemon, through `delphi daemon start`.

pub mod answer;
pub mod ask;
pub mod bridge;
pub mod client;
pub mod ency;
pub mod key;
pub mod locate;
pub mod marks;
pub mod sink;
pub mod start;

use std::sync::Arc;

use serde_json::{json, Value};
use tauri::{Emitter, Manager, State};

use bridge::{Bridge, Conn, Sink};
use client::Method;

struct Window(tauri::AppHandle);

impl Sink for Window {
    fn conn(&self, c: &Conn) {
        let _ = self.0.emit("delphi://conn", c);
    }
    fn events(&self, from: &str, batch: Vec<Value>) {
        // Tagged with the daemon they came from (spec 136 §3.4 item 7): after a switch the window drops a late batch of the last one.
        let _ = self.0.emit("delphi://events", serde_json::json!({ "daemon": from, "events": batch }));
    }
    fn frame(&self, frame: Value) {
        let _ = self.0.emit("delphi://frame", frame);
    }
    fn resync(&self) {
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
    bridge.call(Method::ApprovalList, json!({})).map(answer::with_fields)
}

/// Answer one card (spec 138a §2.2): the card's id, its workspace, the hash of the action it showed, the answer and, for a denial,
/// the reason the operator typed. `answer::params` builds the daemon's parameters from those fields alone. The `main` window only;
/// sent only when this app proved a paired key that holds `answer`, otherwise the answer is the sentence that says so and the daemon
/// is not asked. The daemon binds the answer to the card (`Broker::resolve_bound`), so a stale, changed or already answered card is
/// refused there, whatever is sent.
#[tauri::command(async)]
fn answer(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, arg: Option<Value>) -> Result<Value, String> {
    if !answer::from_main_window(window.label()) {
        return Err("a card is answered from the main window only".into());
    }
    let Some(params) = answer::params(&arg.unwrap_or(Value::Null)) else {
        return Err("that is not an answer this app sends, or one of its fields is not of the shape it takes".into());
    };
    bridge.request(Method::ApprovalResolve, params)
}

#[tauri::command]
fn conn(bridge: State<'_, Arc<Bridge>>) -> Conn {
    bridge.conn()
}

/// `observe.state`: the daemon's folded picture of the current mission.
#[tauri::command(async)]
fn state(bridge: State<'_, Arc<Bridge>>) -> Result<Value, String> {
    bridge.call(Method::ObserveState, json!({}))
}

/// `observe.snapshot`: the newest persisted events of the kinds the daemon folds.
#[tauri::command(async)]
fn snapshot(bridge: State<'_, Arc<Bridge>>) -> Result<Value, String> {
    bridge.call(Method::ObserveSnapshot, json!({}))
}

/// `session.snapshot`: the daemon's mode, budget and which agents are on.
#[tauri::command(async)]
fn session(bridge: State<'_, Arc<Bridge>>) -> Result<Value, String> {
    bridge.call(Method::SessionSnapshot, json!({}))
}

/// One knowledge base read (`kb.get`): search, a listing, a document or a picture beside one, and nothing else under
/// `/v1/`. A picture's size is clamped here as well as by the daemon (`bridge::kb_target`).
#[tauri::command(async)]
fn kb(bridge: State<'_, Arc<Bridge>>, target: String) -> Result<Value, String> {
    let Some(target) = bridge::kb_target(&target) else {
        return Err("that is not a knowledge base read this app makes".into());
    };
    bridge.call(Method::KbGet, json!({ "target": target }))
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
    bridge.call(method, params).map(|reply| ency::shown(method, &arg, reply))
}

/// One of the four requests of the daemon's `request` grant (spec 120 §4.2, §6 item 1): continue a research topic, ask a
/// follow-up question, rebuild a topic page, dispute a claim. The window names the request and hands over ids and what
/// the operator typed; `ask::request` picks the method and builds the parameters from those fields alone. Sent only when
/// this app proved a paired key that holds `request`: otherwise the answer is the sentence that says so, and the daemon
/// is not asked.
#[tauri::command(async)]
fn request(window: tauri::WebviewWindow, bridge: State<'_, Arc<Bridge>>, what: String, arg: Option<Value>) -> Result<Value, String> {
    let Some((method, params)) = ask::request(&what, &arg.unwrap_or(Value::Null)) else {
        return Err("that is not a request this app makes, or one of its fields is not of the shape it takes".into());
    };
    // Spec 138a §2.2 item 7: stopping work, like answering a card, is the `main` window's only.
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

/// Every workspace of the home, running or not (spec 136 §3.4): the daemons `daemons` finds, merged with the folders of
/// `<home>/workspaces/` (at most 64, names and file types only). The same list `delphi workspaces` prints. A running daemon past the
/// summary limit, or one that did not answer in time, is `not checked`; a list a limit cut says so in `overflow`. It reads files and
/// sockets of the Delphi home and starts nothing.
#[tauri::command(async)]
fn workspaces(bridge: State<'_, Arc<Bridge>>, summaries: Option<bool>) -> Result<Workspaces, String> {
    let home = home()?;
    Ok(Workspaces { list: bridge.workspaces(&home, summaries.unwrap_or(false)), paired_key: start::paired(&home) })
}

/// The list, and whether this app holds a paired key for the home: what shows Start on a row with no daemon (spec 138a §2.6 item 5).
#[derive(serde::Serialize)]
struct Workspaces {
    #[serde(flatten)]
    list: locate::WorkspaceList,
    paired_key: bool,
}

/// Start, on a row of the list with no running daemon (spec 138a §2.6): the window names the row by its hash; the name, the home
/// and the program are looked up here, and `start` runs `delphi daemon start --workspace=<name> [--home=<home>]`, which returns
/// once the daemon is ready or the attempt was rolled back. The list is read again afterwards, so the window can attach to the new
/// daemon as a pick in the list does. Refused for a home this app holds no paired key for.
#[tauri::command(async)]
fn start_workspace(bridge: State<'_, Arc<Bridge>>, hash: String) -> Result<String, String> {
    let home = home()?;
    if !start::paired(&home) {
        return Err("this app holds no paired key for this home; start the workspace in a terminal".into());
    }
    let list = bridge.workspaces(&home, false);
    let w = start::startable(&list, &hash)?;
    let exe = start::program().ok_or("no installed delphi was found; install it, or start the workspace in a terminal")?;
    let said = start::run(start::command(&exe, &start::argv(&w.name, &home, locate::default_home().as_deref())), start::WAIT);
    // The daemon just started is in the list `attach` is held to only once the list is read again.
    bridge.workspaces(&home, false);
    said
}

/// Point the window at one daemon of the list `daemons` last gave (spec 130 §3.2): the bridge attaches to it again. Any other
/// hash is refused and nothing changes.
#[tauri::command(async)]
fn attach(bridge: State<'_, Arc<Bridge>>, hash: String) -> Result<(), String> {
    bridge.attach_to(&hash, locate::info_for)
}

fn home() -> Result<std::path::PathBuf, String> {
    locate::delphi_home().ok_or_else(|| "no Delphi home was found on this machine".to_string())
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
    // Shown, never opened or run; a system that cannot show it still has the file, and the window says where.
    if cfg!(target_os = "macos") {
        let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(&file).status();
    }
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
#[tauri::command(async)]
fn open_url(url: String) -> Result<(), String> {
    if !web_address(&url) {
        return Err("only http and https addresses are opened".into());
    }
    handed_over(system_open(std::ffi::OsStr::new(&url)), "the address")
}

/// `http://` or `https://` followed by a host, with no space, control character or quote anywhere.
pub fn web_address(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    url.len() <= 2048 && rest.is_some_and(|r| r.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())) && !url.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '`' | '\\' | '<' | '>'))
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let locator: bridge::Locator = Box::new(|| locate::locate().map(|l| (l.info, l.narrator)));
            // The key is kept per Delphi home (spec 120 §2 item 4): the keychain on macOS, a file only the operator reads elsewhere.
            let bridge = match locate::delphi_home() {
                Some(home) => Bridge::with_keys(env!("CARGO_PKG_VERSION"), locator, key::default_store(&home)),
                None => Bridge::new(env!("CARGO_PKG_VERSION"), locator),
            };
            app.manage(bridge.clone());
            let sink: Arc<dyn Sink> = Arc::new(Window(app.handle().clone()));
            std::thread::spawn(move || {
                // Which daemon to show (spec 130 §3.2): the one that runs, or the one `DELPHI_WORKSPACE` names, as before; with
                // several and no name, none until the start screen's choice.
                if let Some(home) = locate::delphi_home() {
                    let found = bridge.daemons(&home, false);
                    let named = std::env::var("DELPHI_WORKSPACE").ok();
                    match locate::start_choice(&found, named.as_deref()) {
                        locate::Start::Ask => bridge.hold(),
                        locate::Start::Attach(hash) => {
                            let _ = bridge.attach_to(&hash, locate::info_for);
                        }
                        locate::Start::Locate => {}
                    }
                }
                // A terminal that started the app with `delphi app` left a pairing ticket on the standard input (a pipe); a
                // window started any other way has none.
                bridge.offer_ticket(key::ticket_from_stdin());
                bridge.run(sink)
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![info, conn, state, snapshot, session, daemons, workspaces, start_workspace, attach, kb, encyclopedia, request, approvals, answer, marks_load, marks_save, export_page, print_page, reveal, open_file, open_url])
        .run(tauri::generate_context!())
        .expect("the Delphi window could not start");
}

#[cfg(test)]
mod tests {
    use super::{reduce_motion, web_address};

    #[test]
    fn spec_138a_ac_9_delphi_reduce_motion_or_no_color_stills_the_window() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        assert!(reduce_motion(env(&[("DELPHI_REDUCE_MOTION", "1")])));
        assert!(reduce_motion(env(&[("NO_COLOR", "1")])));
        assert!(!reduce_motion(env(&[])));
        assert!(!reduce_motion(env(&[("DELPHI_REDUCE_MOTION", "0")])));
        assert!(!reduce_motion(env(&[("DELPHI_REDUCE_MOTION", ""), ("NO_COLOR", "")])));
    }

    #[test]
    fn only_a_plain_web_address_is_handed_to_the_browser() {
        for ok in ["https://example.com", "http://example.com/a/b?c=d#e", "https://127.0.0.1:8080/x"] {
            assert!(web_address(ok), "{ok}");
        }
        for bad in ["file:///etc/hosts", "javascript:alert(1)", "https://", "https:// example.com", "-a https://example.com", "https://-flag", "ftp://example.com", "https://example.com/\n", "https://exa\"mple.com", "/Applications/Calculator.app", ""] {
            assert!(!web_address(bad), "{bad}");
        }
    }
}
