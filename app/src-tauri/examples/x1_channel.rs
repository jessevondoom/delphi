//! `x1_channel --stand-in <dir> &` and then `x1_channel --dir <dir> --out <file> [--idle-secs N] [--rtt-only] [--nap-off]` (both built
//! with `cargo build --example x1_channel`; `<dir>` an empty temporary folder): spike X1 of spec 138a, the event channel with a hidden
//! window. A stand-in daemon on a socket in a temporary folder pushes `approval.requested` events; the app's own `Bridge`
//! attaches to it, pumps them and forwards each batch on `delphi://events` exactly as `lib.rs`'s sink does; a real window
//! (WKWebView on macOS, WebKitGTK on Linux) takes them as `app/src/bridge-app.ts` does and follows `App.tsx`'s path to a
//! drawn card (event, 300 ms timer, a state read through the bridge, the next frame). The window reports the wall-clock time
//! of each step back, and this program writes, per case, how many events arrived, in what order and how late.
//!
//! The cases (spec 138a §6, X1): visible; hidden (`hide`); minimized; occluded by another window (the stand-in for "on another
//! Space": both make WebKit see the window as not visible; no public API moves a window to another Space); a burst of 1,000
//! events, visible and hidden; a reconnect, visible and hidden; the round trip of an `invoke` that reaches the daemon; and
//! events after a long idle with the window hidden (`--idle-secs`, 600 by default; App Nap and WebKit timer throttling).
//! Sleep and wake is not simulated: it needs the machine to sleep.
//!
//! The stand-in daemon is a second run of this program (`--stand-in`), so that the system napping or starving the window's
//! process does not slow the daemon's clock, as it would not slow the real daemon's. This program starts no process itself.
//! It touches no Delphi home: the sockets are in the folder given, the bridge has no key store, and no `delphi` is run.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

use delphi_app_lib::bridge::{Bridge, Conn, Sink};
use delphi_app_lib::client::Method;

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn send_line(s: &mut UnixStream, v: &Value) -> std::io::Result<()> {
    s.write_all(format!("{v}\n").as_bytes())
}

/// The stand-in daemon: answers what the bridge's narrator attach asks, echoes every other call, and pushes events to every
/// connection that subscribed.
#[derive(Default)]
struct Daemon {
    subs: Mutex<Vec<UnixStream>>,
    all: Mutex<Vec<UnixStream>>,
    subscribes: AtomicUsize,
}

impl Daemon {
    fn start(path: &std::path::Path) -> Arc<Daemon> {
        let listener = UnixListener::bind(path).expect("the stand-in daemon's socket");
        let d = Arc::new(Daemon::default());
        let me = d.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                me.all.lock().unwrap().push(stream.try_clone().unwrap());
                let me = me.clone();
                std::thread::spawn(move || me.serve(stream));
            }
        });
        d
    }

    fn serve(&self, stream: UnixStream) {
        let mut out = stream.try_clone().unwrap();
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { return };
            let Ok(req) = serde_json::from_str::<Value>(&line) else { return };
            let id = req["id"].clone();
            let reply = match req["method"].as_str().unwrap_or("") {
                "auth.issue" => json!({"jsonrpc": "2.0", "id": id, "result": {"token": "x1", "scope": req["params"]["scope"]}}),
                "hello" => json!({"jsonrpc": "2.0", "id": id, "result": {"protocol_version": 1, "binary_version": "x1-stand-in", "scope": "narrator", "pid": 1}}),
                m => json!({"jsonrpc": "2.0", "id": id, "result": {"echo": m}}),
            };
            if send_line(&mut out, &reply).is_err() {
                return;
            }
            if req["method"] == "events.subscribe" {
                self.subs.lock().unwrap().push(out.try_clone().unwrap());
                self.subscribes.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    /// One `approval.requested`, as the daemon's hub sends it to a subscriber.
    fn push(&self, seq: u64) -> u64 {
        let sent = now_ms();
        let n = json!({"jsonrpc": "2.0", "method": "event", "params": {"type": "approval.requested", "seq": seq, "sent_ms": sent, "payload": {"approval_id": format!("a-{seq}")}}});
        self.subs.lock().unwrap().retain_mut(|s| send_line(s, &n).is_ok());
        sent
    }

    /// The daemon goes away: every connection is closed.
    fn drop_all(&self) {
        for s in self.all.lock().unwrap().drain(..) {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
        self.subs.lock().unwrap().clear();
    }
}

/// What the window reported.
#[derive(Default)]
struct Rec {
    /// seq -> (case, sent ms)
    sent: BTreeMap<u64, (String, u64)>,
    /// seq -> (got ms, visibility when it arrived); a second arrival counts in `dups`.
    got: BTreeMap<u64, (u64, String)>,
    dups: u64,
    /// The order in which the window saw the seqs.
    arrival: Vec<u64>,
    /// seq -> (state read back ms, drawn ms or 0 before the frame, visibility)
    drawn: BTreeMap<u64, (u64, u64, String)>,
    marks: Vec<(String, u64)>,
    rtt: Vec<f64>,
    ready: bool,
}

type Shared = Arc<Mutex<Rec>>;

/// The window, and, with `--nap-off`, the app's own App Nap opt-out (`delphi_app_lib::nap`, spec 138a L1), held while attached as
/// `lib.rs`'s sink holds it. Without the flag the probe runs as X1 did, with App Nap on.
struct Window(tauri::AppHandle, Option<Arc<delphi_app_lib::nap::Nap>>);

impl Sink for Window {
    fn conn(&self, c: &Conn) {
        if let Some(nap) = &self.1 {
            nap.attached(c.connected);
        }
        let _ = self.0.emit_to("main", "delphi://conn", c);
    }
    fn events(&self, from: &str, batch: Vec<Value>) {
        let _ = self.0.emit_to("main", "delphi://events", json!({ "daemon": from, "events": batch }));
    }
    fn frame(&self, _from: &str, frame: Value) {
        let _ = self.0.emit_to("main", "delphi://frame", frame);
    }
    fn resync(&self) {
        let _ = self.0.emit_to("main", "delphi://resync", ());
    }
}

#[tauri::command]
fn x1_ready(rec: State<'_, Shared>) {
    rec.lock().unwrap().ready = true;
}

#[tauri::command]
fn x1_seen(rec: State<'_, Shared>, seqs: Vec<u64>, got: u64, vis: String) {
    let mut guard = rec.lock().unwrap();
    let r = &mut *guard;
    for s in seqs {
        r.arrival.push(s);
        match r.got.entry(s) {
            std::collections::btree_map::Entry::Occupied(_) => r.dups += 1,
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert((got, vis.clone()));
            }
        }
    }
}

#[tauri::command]
fn x1_drawn(rec: State<'_, Shared>, seqs: Vec<u64>, state: u64, drawn: u64, vis: String) {
    let mut r = rec.lock().unwrap();
    for s in seqs {
        // Called twice per batch: once when the state read returned (`drawn` 0), once at the next frame.
        let e = r.drawn.entry(s).or_insert((state, 0, vis.clone()));
        if drawn != 0 && e.1 == 0 {
            *e = (e.0, drawn, vis.clone());
        }
    }
}

#[tauri::command]
fn x1_mark(rec: State<'_, Shared>, what: String, at: u64) {
    rec.lock().unwrap().marks.push((what, at));
}

#[tauri::command]
fn x1_rtt(rec: State<'_, Shared>, ms: Vec<f64>) {
    rec.lock().unwrap().rtt.extend(ms);
}

/// The state read the window makes after an event (`observe.state` in the app; `session.ping` to the stand-in), through the
/// bridge's call connection.
#[tauri::command(async)]
fn x1_state(bridge: State<'_, Arc<Bridge>>) -> Result<Value, String> {
    bridge.call(Method::Ping, json!({}))
}

fn pct(v: &mut [u64], p: f64) -> Option<u64> {
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    let i = ((p * v.len() as f64).ceil() as usize).clamp(1, v.len()) - 1;
    Some(v[i])
}

fn stats(mut v: Vec<u64>) -> Value {
    json!({ "n": v.len(), "p50": pct(&mut v, 0.5), "p95": pct(&mut v, 0.95), "max": v.iter().max() })
}

/// The stand-in daemon runs in a process of its own (`--stand-in <dir>`), as the real one does: a window process the system
/// naps or starves must not slow the daemon's clock, only its own. This process drives it over a control socket.
struct Ctl {
    read: BufReader<UnixStream>,
    write: UnixStream,
}

impl Ctl {
    fn call(&mut self, v: Value) -> Value {
        send_line(&mut self.write, &v).expect("the stand-in daemon's control socket");
        let mut line = String::new();
        self.read.read_line(&mut line).expect("the stand-in daemon's reply");
        serde_json::from_str(&line).unwrap_or(Value::Null)
    }
}

struct Run {
    app: tauri::AppHandle,
    ctl: Ctl,
    rec: Shared,
}

impl Run {
    fn win(&self) -> tauri::WebviewWindow {
        self.app.get_webview_window("main").expect("the probe's window")
    }

    /// `n` events from the stand-in daemon, `gap` apart, timed by its clock.
    fn send(&mut self, case: &str, n: u64, gap: Duration) {
        let reply = self.ctl.call(json!({"push": n, "gap_ms": gap.as_millis() as u64}));
        let mut r = self.rec.lock().unwrap();
        for pair in reply["sent"].as_array().into_iter().flatten() {
            if let (Some(seq), Some(at)) = (pair[0].as_u64(), pair[1].as_u64()) {
                r.sent.insert(seq, (case.to_string(), at));
            }
        }
    }

    /// Wait until every event of `case` arrived, or `limit` passed.
    fn settle(&self, case: &str, limit: Duration) {
        let until = Instant::now() + limit;
        while Instant::now() < until {
            let r = self.rec.lock().unwrap();
            if r.sent.iter().filter(|(_, (c, _))| c == case).all(|(s, _)| r.got.contains_key(s)) {
                break;
            }
            drop(r);
            std::thread::sleep(Duration::from_millis(50));
        }
        // Progress, so a run that stalls later still says what it saw.
        eprintln!("x1 case {}", self.report(&[case])["cases"]);
    }

    fn reconnect(&mut self) -> Value {
        let t0 = now_ms();
        let resubscribed = self.ctl.call(json!({"drop": true}))["resubscribed_ms"].clone();
        std::thread::sleep(Duration::from_millis(300));
        let r = self.rec.lock().unwrap();
        let up = r.marks.iter().find(|(w, at)| w == "conn-up" && *at >= t0).map(|(_, at)| at - t0);
        let down = r.marks.iter().find(|(w, at)| w == "conn-down" && *at >= t0).map(|(_, at)| at - t0);
        json!({ "resubscribed_ms": resubscribed, "window_told_down_ms": down, "window_told_up_ms": up })
    }

    fn report(&self, cases: &[&str]) -> Value {
        let r = self.rec.lock().unwrap();
        let mut out = serde_json::Map::new();
        for case in cases {
            let seqs: Vec<u64> = r.sent.iter().filter(|(_, (c, _))| c == case).map(|(s, _)| *s).collect();
            let sent = |s: &u64| r.sent[s].1;
            let got: Vec<u64> = seqs.iter().filter_map(|s| r.got.get(s).map(|(g, _)| g.saturating_sub(sent(s)))).collect();
            let state: Vec<u64> = seqs.iter().filter_map(|s| r.drawn.get(s).map(|(st, _, _)| st.saturating_sub(sent(s)))).collect();
            let drawn: Vec<u64> = seqs.iter().filter_map(|s| r.drawn.get(s).filter(|(_, d, _)| *d != 0).map(|(_, d, _)| d.saturating_sub(sent(s)))).collect();
            let missing: Vec<u64> = seqs.iter().filter(|s| !r.got.contains_key(s)).copied().collect();
            let order: Vec<u64> = r.arrival.iter().filter(|s| seqs.contains(s)).copied().collect();
            let inversions = order.windows(2).filter(|w| w[1] < w[0]).count();
            let mut vis: Vec<String> = seqs.iter().filter_map(|s| r.got.get(s).map(|(_, v)| v.clone())).collect();
            vis.sort();
            vis.dedup();
            let mut drawn_vis: Vec<String> = seqs.iter().filter_map(|s| r.drawn.get(s).filter(|(_, d, _)| *d != 0).map(|(_, _, v)| v.clone())).collect();
            drawn_vis.sort();
            drawn_vis.dedup();
            out.insert(
                case.to_string(),
                json!({
                    "sent": seqs.len(), "arrived": seqs.len() - missing.len(), "missing": missing.len(), "missing_seqs": missing.iter().take(10).collect::<Vec<_>>(), "out_of_order": inversions,
                    "event_ms": stats(got), "state_ms": stats(state), "drawn_ms": stats(drawn),
                    "visibility_on_arrival": vis, "visibility_at_draw": drawn_vis,
                }),
            );
        }
        let resyncs = r.marks.iter().filter(|(w, _)| w == "resync").count();
        let timers = r.marks.iter().filter(|(w, _)| w == "timer").count();
        let errors: Vec<&String> = r.marks.iter().filter(|(w, _)| w.starts_with("state-error")).map(|(w, _)| w).take(3).collect();
        let mut rtt: Vec<u64> = r.rtt.iter().map(|m| (m * 1000.0) as u64).collect();
        json!({ "cases": out, "duplicates": r.dups, "resyncs": resyncs, "refetch_timers_fired": timers, "state_errors": errors, "invoke_rtt_us": { "n": rtt.len(), "p50": pct(&mut rtt, 0.5), "p95": pct(&mut rtt, 0.95), "max": rtt.iter().max() } })
    }
}

/// A window operation, timed: it waits for the main thread, so its time is how long that thread took to get to it.
fn timed<T>(what: &str, f: impl FnOnce() -> T) {
    let t = Instant::now();
    let _ = f();
    eprintln!("x1 op {what} {} ms", t.elapsed().as_millis());
}

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// The round trip of an invoke that reaches the daemon, 200 times, each reported as it completes.
fn rtt(run: &Run) {
    let _ = run.app.emit_to("main", "x1://rtt", 200);
    let until = Instant::now() + Duration::from_secs(300);
    while run.rec.lock().unwrap().rtt.len() < 200 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn finish(run: &Run, cases: &[&str], extra: serde_json::Map<String, Value>, idle: u64, out: Option<String>) {
    let mut report = run.report(cases);
    report["extra"] = Value::Object(extra);
    report["idle_secs"] = json!(idle);
    report["os"] = json!(std::env::consts::OS);
    let text = serde_json::to_string_pretty(&report).unwrap();
    println!("{text}");
    if let Some(out) = out {
        let _ = std::fs::write(out, &text);
    }
    run.app.exit(0);
}

fn scenario(mut run: Run, idle: u64, out: Option<String>) {
    let wait = |s: u64| std::thread::sleep(Duration::from_secs(s));
    let until = Instant::now() + Duration::from_secs(30);
    while !run.rec.lock().unwrap().ready && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    // `--rtt-only`: the invoke round trip alone, after the bridge has attached.
    if std::env::args().any(|a| a == "--rtt-only") {
        wait(3);
        rtt(&run);
        return finish(&run, &[], serde_json::Map::new(), 0, out);
    }
    let gap = Duration::from_millis(300);
    let w = run.win();
    wait(2);
    let mut extra = serde_json::Map::new();

    // Visible, focused.
    timed("set_focus", || w.set_focus());
    run.send("visible", 30, gap);
    run.settle("visible", Duration::from_secs(120));
    wait(1);

    // Hidden: `hide` takes the window off screen (the app's close-to-hide would look the same to WebKit).
    timed("hide", || w.hide());
    wait(10);
    run.send("hidden", 30, gap);
    run.settle("hidden", Duration::from_secs(300));
    wait(3);
    timed("show", || w.show());
    wait(3);

    // Minimized to the Dock.
    timed("minimize", || w.minimize());
    wait(10);
    run.send("minimized", 30, gap);
    run.settle("minimized", Duration::from_secs(300));
    wait(3);
    timed("unminimize", || w.unminimize());
    timed("set_focus", || w.set_focus());
    wait(3);

    // Occluded: another window covers it whole (the stand-in for another Space).
    let pos = w.outer_position().ok();
    let size = w.outer_size().ok();
    let cover = WebviewWindowBuilder::new(&run.app, "cover", WebviewUrl::App("cover.html".into())).title("X1 cover").always_on_top(true).build();
    if let (Ok(c), Some(p), Some(s)) = (&cover, pos, size) {
        let _ = c.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(p.x - 40, p.y - 40)));
        let _ = c.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(s.width + 80, s.height + 80)));
    }
    wait(10);
    run.send("occluded", 30, gap);
    run.settle("occluded", Duration::from_secs(300));
    wait(3);
    if let Ok(c) = cover {
        let _ = c.destroy();
    }
    timed("set_focus", || w.set_focus());
    wait(3);

    // A burst of 1,000, visible, then hidden.
    let t = Instant::now();
    run.send("burst_visible", 1000, Duration::ZERO);
    extra.insert("burst_visible_send_ms".into(), json!(t.elapsed().as_millis() as u64));
    run.settle("burst_visible", Duration::from_secs(300));
    wait(2);
    timed("hide", || w.hide());
    wait(10);
    let t = Instant::now();
    run.send("burst_hidden", 1000, Duration::ZERO);
    extra.insert("burst_hidden_send_ms".into(), json!(t.elapsed().as_millis() as u64));
    run.settle("burst_hidden", Duration::from_secs(300));
    wait(2);
    timed("show", || w.show());
    timed("set_focus", || w.set_focus());
    wait(3);

    // A reconnect: the daemon closes every connection and the bridge attaches again.
    extra.insert("reconnect_visible".into(), run.reconnect());
    run.send("after_reconnect_visible", 30, gap);
    run.settle("after_reconnect_visible", Duration::from_secs(120));
    timed("hide", || w.hide());
    wait(10);
    extra.insert("reconnect_hidden".into(), run.reconnect());
    run.send("after_reconnect_hidden", 30, gap);
    run.settle("after_reconnect_hidden", Duration::from_secs(300));
    wait(3);
    timed("show", || w.show());
    timed("set_focus", || w.set_focus());
    wait(3);

    // The round trip of an invoke that reaches the daemon, 200 times, visible.
    rtt(&run);

    // Hidden and idle: nothing for `idle` seconds, then events one second apart.
    timed("hide", || w.hide());
    wait(idle);
    run.send("hidden_after_idle", 30, Duration::from_secs(1));
    run.settle("hidden_after_idle", Duration::from_secs(600));
    wait(3);
    timed("show", || w.show());
    timed("set_focus", || w.set_focus());
    wait(3);

    finish(&run, &["visible", "hidden", "minimized", "occluded", "burst_visible", "burst_hidden", "after_reconnect_visible", "after_reconnect_hidden", "hidden_after_idle"], extra, idle, out);
}

/// The stand-in daemon's process: the narrator socket, and a control socket the window process drives it by. It ends when the
/// window process closes the control connection.
fn stand_in(dir: &std::path::Path) {
    let daemon = Daemon::start(&dir.join("a1b2c3d4e5f6.narrator.sock"));
    let ctl = UnixListener::bind(dir.join("ctl.sock")).expect("the control socket");
    let Some(Ok(stream)) = ctl.incoming().next() else { return };
    let mut out = stream.try_clone().unwrap();
    let mut seq = 0u64;
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        let Ok(req) = serde_json::from_str::<Value>(&line) else { break };
        let reply = if let Some(n) = req["push"].as_u64() {
            let gap = Duration::from_millis(req["gap_ms"].as_u64().unwrap_or(0));
            let mut sent = Vec::new();
            for _ in 0..n {
                seq += 1;
                sent.push(json!([seq, daemon.push(seq)]));
                if !gap.is_zero() {
                    std::thread::sleep(gap);
                }
            }
            json!({ "sent": sent })
        } else {
            let before = daemon.subscribes.load(Ordering::SeqCst);
            let t0 = Instant::now();
            daemon.drop_all();
            while daemon.subscribes.load(Ordering::SeqCst) == before && t0.elapsed() < Duration::from_secs(600) {
                std::thread::sleep(Duration::from_millis(20));
            }
            json!({ "resubscribed_ms": t0.elapsed().as_millis() as u64 })
        };
        if send_line(&mut out, &reply).is_err() {
            break;
        }
    }
}

fn main() {
    if let Some(dir) = arg("--stand-in") {
        return stand_in(std::path::Path::new(&dir));
    }
    let idle: u64 = arg("--idle-secs").and_then(|s| s.parse().ok()).unwrap_or(600);
    let out = arg("--out");
    // The stand-in daemon is started beside this one, by whoever runs the probe: this program starts no process.
    let Some(dir) = arg("--dir").map(std::path::PathBuf::from) else {
        eprintln!("usage: x1_channel --stand-in <dir> &  then  x1_channel --dir <dir> --out <file> [--idle-secs N] [--rtt-only]");
        std::process::exit(2);
    };
    let sock = dir.join("a1b2c3d4e5f6.narrator.sock");
    let ctl_path = dir.join("ctl.sock");
    let started = Instant::now();
    let ctl = loop {
        match UnixStream::connect(&ctl_path) {
            Ok(s) => break s,
            Err(_) if started.elapsed() < Duration::from_secs(30) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => panic!("the stand-in daemon did not start: {e}"),
        }
    };
    let ctl = Ctl { read: BufReader::new(ctl.try_clone().unwrap()), write: ctl };
    let locator_sock = sock.clone();
    let bridge = Bridge::new("x1", Box::new(move || Some((json!({"roles": {}, "version": "x1"}), locator_sock.clone()))));
    let rec: Shared = Arc::default();
    let (b, r) = (bridge.clone(), rec.clone());
    let ctl_slot = Mutex::new(Some(ctl));
    tauri::Builder::default()
        .setup(move |app| {
            app.manage(b.clone());
            app.manage(r.clone());
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into())).title("Delphi X1 probe").inner_size(800.0, 500.0).build()?;
            let nap = std::env::args().any(|a| a == "--nap-off").then(|| Arc::new(delphi_app_lib::nap::Nap::new()));
            let sink: Arc<dyn Sink> = Arc::new(Window(app.handle().clone(), nap));
            let pump = b.clone();
            std::thread::spawn(move || pump.run(sink));
            let ctl = ctl_slot.lock().unwrap().take().expect("one setup");
            let run = Run { app: app.handle().clone(), ctl, rec: r.clone() };
            std::thread::spawn(move || scenario(run, idle, out));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![x1_ready, x1_seen, x1_drawn, x1_mark, x1_rtt, x1_state])
        .run(tauri::generate_context!("examples/x1/tauri.conf.json"))
        .expect("the probe's window could not start");
    bridge.stop();
}
