//! The app socket (`specs/120` slice K1): pairing tickets, the signed handshake, refusals and what they cost, grants read per
//! call, and revocation. AC-2 (the daemon's half), AC-3, AC-4, AC-6 (first half), AC-10; and `specs/129` AC-8 (`specs/120` §3
//! item 4 as amended by `specs/129` §10.1: no lockout, a flood of refusals does not keep a valid key out).

use delphi_core::app_keys::{test_sign, KeyStore};
use delphi_core::client::{Client, ClientError};
use delphi_core::proto::code;
use delphi_core::server::{Daemon, DaemonConfig, TtyPolicy};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Fixture {
    dir: tempfile::TempDir,
    /// The Delphi home whose key record this daemon reads: `dir` itself, unless the daemon was started in another's home.
    home: PathBuf,
    sock: PathBuf,
    narrator_sock: PathBuf,
    app_sock: PathBuf,
    daemon: Arc<Daemon>,
    /// What the server reported about the app socket, in order: (kind, payload).
    audit: Arc<Mutex<Vec<(String, Value)>>>,
}

/// An in-process daemon with an app socket, on a short path (macOS limits Unix socket paths to ~100 bytes).
async fn start(policy: TtyPolicy, tweak: impl FnOnce(&mut DaemonConfig)) -> Fixture {
    start_in(None, policy, tweak).await
}

/// As [`start`], with the daemon's home at `home` (another daemon of that home, in a workspace of its own) when one is given.
async fn start_in(home: Option<&Path>, policy: TtyPolicy, tweak: impl FnOnce(&mut DaemonConfig)) -> Fixture {
    let dir = tempfile::Builder::new().prefix("da").tempdir_in("/tmp").unwrap();
    let home = home.map(Path::to_path_buf).unwrap_or_else(|| dir.path().to_path_buf());
    let bind = |name: &str| {
        let p = dir.path().join(name);
        (tokio::net::UnixListener::bind(&p).unwrap(), p)
    };
    let (console, sock) = bind("d.sock");
    let (narrator, narrator_sock) = bind("n.sock");
    let (app, app_sock) = bind("a.sock");
    let mut cfg = DaemonConfig::new(home.clone(), dir.path().to_path_buf());
    cfg.tty_policy = policy;
    cfg.auth_timeout = Duration::from_millis(500);
    // Every test's refusals come from this one process: their waits are kept short unless a test is about the wait.
    cfg.app_refusal_delay = Duration::from_millis(5);
    cfg.app_refusal_delay_cap = Duration::from_millis(20);
    tweak(&mut cfg);
    let daemon = Daemon::new(cfg).unwrap();
    let audit = Arc::new(Mutex::new(Vec::new()));
    let sink = audit.clone();
    daemon.set_app_audit(Arc::new(move |kind: &str, payload: Value| sink.lock().unwrap().push((kind.to_string(), payload))));
    tokio::spawn(daemon.clone().serve_with_app(console, Some(narrator), None, None, Some(app)));
    Fixture { dir, home, sock, narrator_sock, app_sock, daemon, audit }
}

impl Fixture {
    fn console(&self) -> Client {
        let mut c = Client::connect(&self.sock).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        c.hello(self.daemon.console_token()).unwrap();
        c
    }

    fn keys(&self) -> Vec<delphi_core::app_keys::AppKey> {
        KeyStore::at(&self.home).load().unwrap()
    }

    fn refusals(&self) -> Vec<Value> {
        self.audit.lock().unwrap().iter().filter(|(k, _)| k == "app.refused").map(|(_, p)| p.clone()).collect()
    }

    fn kinds(&self) -> Vec<String> {
        self.audit.lock().unwrap().iter().map(|(k, _)| k.clone()).collect()
    }

    /// Connect to the app socket and read the challenge. `None` when the daemon closed the connection without one.
    fn knock(&self) -> Option<Knock> {
        let mut c = Client::connect(&self.app_sock).unwrap();
        // On macOS, setting a timeout on a socket the daemon has already closed fails with EINVAL: that is a closed connection too.
        c.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        let ch = c.next_notification().ok()?;
        assert_eq!(ch["method"], "app.challenge");
        let p = &ch["params"];
        assert_eq!((p["instance"].as_str(), p["protocol_version"].as_u64()), (Some(self.daemon.instance()), Some(1)));
        Some(Knock { c, nonce: p["nonce"].as_str().unwrap().to_string(), instance: p["instance"].as_str().unwrap().to_string(), socket: self.app_sock.to_string_lossy().into_owned() })
    }

    /// Pair the key of `seed` with a fresh ticket and return its short name.
    fn pair(&self, seed: &[u8; 32]) -> String {
        let t = self.console().call("auth.pair_ticket", json!({})).unwrap();
        let mut k = self.knock().unwrap();
        let r = k.pair(seed, t["ticket"].as_str().unwrap()).unwrap();
        assert_eq!(r["name"], t["name"]);
        r["name"].as_str().unwrap().to_string()
    }

    /// A proven session for `name`.
    fn session(&self, seed: &[u8; 32], name: &str) -> Client {
        let mut k = self.knock().unwrap();
        k.hello(seed, name).unwrap();
        k.c
    }
}

/// A connection to the app socket that has been sent its challenge.
struct Knock {
    c: Client,
    nonce: String,
    instance: String,
    socket: String,
}

impl Knock {
    fn signature(&self, seed: &[u8; 32]) -> String {
        test_sign(seed, &self.nonce, &self.instance, 1, &self.socket).1
    }

    fn pair(&mut self, seed: &[u8; 32], ticket: &str) -> Result<Value, ClientError> {
        let public_key = test_sign(seed, &self.nonce, &self.instance, 1, &self.socket).0;
        self.c.call("app.pair", json!({"ticket": ticket, "public_key": public_key, "app_version": "0.1.0"}))
    }

    /// `app.pair_request` (`specs/120` §13.1): the request, as an app with no key makes it. The answer is `{code, name, expires_in}`.
    fn pair_request(&mut self, seed: &[u8; 32]) -> Result<Value, ClientError> {
        let public_key = test_sign(seed, &self.nonce, &self.instance, 1, &self.socket).0;
        self.c.call("app.pair_request", json!({"public_key": public_key, "app_version": "0.1.0"}))
    }

    fn hello(&mut self, seed: &[u8; 32], name: &str) -> Result<Value, ClientError> {
        let signature = self.signature(seed);
        self.hello_with(name, &signature)
    }

    fn hello_with(&mut self, name: &str, signature: &str) -> Result<Value, ClientError> {
        self.c.call("app.hello", json!({"name": name, "signature": signature, "protocol_version": 1}))
    }

    /// The daemon answered with a refusal and then closed the connection.
    fn refused_and_closed(mut self, r: Result<Value, ClientError>) {
        assert_eq!(rpc_code(r), Some(code::FORBIDDEN));
        assert!(matches!(self.c.call("session.ping", json!({})), Err(ClientError::Closed) | Err(ClientError::Io(_))), "the connection must be closed");
    }
}

fn rpc_code(r: Result<Value, ClientError>) -> Option<i64> {
    match r {
        Err(ClientError::Rpc { code, .. }) => Some(code),
        _ => None,
    }
}

const A: [u8; 32] = [11u8; 32];
const B: [u8; 32] = [22u8; 32];

/// AC-1 (the daemon's half) and AC-3: a ticket pairs one key, which holds `read` and `request`; the same ticket again is
/// refused, as is one past its time. The paired key then opens a session with a signature and no token.
#[tokio::test(flavor = "multi_thread")]
async fn a_ticket_pairs_one_key_once_and_only_within_its_time() {
    let f = start(TtyPolicy::Disabled, |c| c.ticket_ttl = Duration::from_millis(400)).await;
    let t = f.console().call("auth.pair_ticket", json!({})).unwrap();
    let ticket = t["ticket"].as_str().unwrap().to_string();
    assert_eq!((ticket.len(), t["grants"].clone()), (64, json!(["read", "request"])), "32 random bytes, as hex");
    assert!(f.keys().is_empty(), "a ticket is not a key");
    assert_eq!(f.console().call("app.keys", json!({})).unwrap()["pending"], json!([t["name"]]), "the terminal can watch its ticket");

    let mut k = f.knock().unwrap();
    let paired = k.pair(&A, &ticket).unwrap();
    assert_eq!((paired["name"].clone(), paired["grants"].clone()), (t["name"].clone(), json!(["read", "request"])));
    let keys = f.keys();
    assert_eq!(keys.len(), 1);
    assert_eq!((keys[0].name.as_str(), keys[0].grants.clone(), keys[0].app_version.as_str()), (t["name"].as_str().unwrap(), vec!["read".to_string(), "request".to_string()], "0.1.0"));
    // The same connection goes on to prove the key it just paired: the session is the signature's, not the ticket's.
    let name = keys[0].name.clone();
    let hello = k.hello(&A, &name).unwrap();
    assert_eq!((hello["scope"].as_str(), hello["name"].as_str(), hello["grants"].clone()), (Some("app"), Some(name.as_str()), json!(["read", "request"])));
    assert!(hello.get("token").is_none(), "there is no bearer token");
    assert_eq!(k.c.call("session.ping", json!({})).unwrap(), json!("pong"));

    // The ticket again: refused, by this key or another.
    for seed in [A, B] {
        let mut again = f.knock().unwrap();
        let r = again.pair(&seed, &ticket);
        again.refused_and_closed(r);
    }
    // A ticket past its time: refused, and spent.
    let late = f.console().call("auth.pair_ticket", json!({})).unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    let mut k = f.knock().unwrap();
    let r = k.pair(&B, late["ticket"].as_str().unwrap());
    k.refused_and_closed(r);
    // A ticket nobody issued, and a key that is not 32 bytes of hex.
    let mut k = f.knock().unwrap();
    let r = k.pair(&B, &"0".repeat(64));
    k.refused_and_closed(r);
    let good = f.console().call("auth.pair_ticket", json!({})).unwrap();
    let mut k = f.knock().unwrap();
    let r = k.c.call("app.pair", json!({"ticket": good["ticket"], "public_key": "not a key", "app_version": "0.1.0"}));
    k.refused_and_closed(r);

    assert_eq!(f.keys().len(), 1, "no refused pairing recorded a key");
    // What became of each ticket that was found, for the terminal that asked for it. The secret itself is never listed.
    let listed = f.console().call("app.keys", json!({})).unwrap();
    assert_eq!(listed["pending"], json!([]));
    assert_eq!(listed["spent"], json!([{"ticket": t["name"], "outcome": "paired", "key": t["name"]}, {"ticket": late["name"], "outcome": "expired_ticket", "key": ""}, {"ticket": good["name"], "outcome": "bad_public_key", "key": ""}]));
    assert!(!listed.to_string().contains(&ticket));
    let reasons: Vec<String> = f.refusals().iter().map(|p| p["reason"].as_str().unwrap().to_string()).collect();
    assert_eq!(reasons, ["bad_ticket", "bad_ticket", "expired_ticket", "bad_ticket", "bad_public_key"]);
    assert_eq!(f.kinds()[0], "app.paired");
    // The record is the operator's alone.
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(f.dir.path().join("operator/app-keys.json")).unwrap().permissions().mode() & 0o777, 0o600);
}

/// A key paired again (a second `delphi app`) keeps its record: a ticket never widens a key the operator narrowed.
#[tokio::test(flavor = "multi_thread")]
async fn pairing_a_recorded_key_again_changes_nothing_about_it() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let name = f.pair(&A);
    f.console().call("app.grant", json!({"name": name, "grant": "request", "remove": true})).unwrap();
    let t = f.console().call("auth.pair_ticket", json!({})).unwrap();
    let mut k = f.knock().unwrap();
    let again = k.pair(&A, t["ticket"].as_str().unwrap()).unwrap();
    assert_eq!((again["name"].as_str(), again["grants"].clone(), again["already_paired"].as_bool()), (Some(name.as_str()), json!(["read"]), Some(true)));
    assert_eq!(f.keys().len(), 1);
}

/// AC-2, the daemon's half: no ticket for a client that is not at a terminal, whatever token it holds; and none for any
/// scope but the console's. Revoking and granting are held to the same rule.
#[tokio::test(flavor = "multi_thread")]
async fn a_ticket_is_issued_only_to_a_console_client_at_a_terminal() {
    let f = start(TtyPolicy::Required, |_| {}).await;
    let out = run_child_without_tty(&f.sock, f.daemon.console_token());
    for m in ["auth.pair_ticket", "app.revoke", "app.grant", "app.pair_approve", "app.update_approve"] {
        assert!(out.contains(&format!("PROBE {} rpc {}", m, code::TTY_REQUIRED)), "{m}: expected TTY_REQUIRED, got {out}");
    }
    assert!(out.contains("PROBE app.keys ok") && out.contains("PROBE app.pair_pending ok"), "listing changes nothing and needs no terminal: {out}");
    for g in ["review", "private"] {
        assert!(out.contains(&format!("PROBE grant.{} rpc {}", g, code::TTY_REQUIRED)), "{g}: {out}");
    }
    // The narrator socket does not offer the methods at all.
    let mut n = Client::connect(&f.narrator_sock).unwrap();
    n.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let tok = f.daemon.narrator_token().to_string();
    n.hello(&tok).unwrap();
    for m in ["auth.pair_ticket", "app.keys", "app.revoke", "app.grant", "app.pair", "app.hello", "app.pair_request", "app.pair_pending", "app.pair_approve", "app.update_pending", "app.update_approve"] {
        assert_eq!(rpc_code(n.call(m, json!({"name": "app-000000", "grant": "request"}))), Some(code::FORBIDDEN), "{m}");
    }
    assert!(f.keys().is_empty() && f.kinds().is_empty());

    // With an unsandboxed command running, pairing waits, as a new attachment does.
    let g = start(TtyPolicy::Disabled, |_| {}).await;
    g.daemon.amber_active.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(rpc_code(g.console().call("auth.pair_ticket", json!({}))), Some(code::CONFIRMATION_REQUIRED));
    g.daemon.amber_active.store(false, std::sync::atomic::Ordering::SeqCst);
    // And tickets do not pile up.
    let mut c = g.console();
    for _ in 0..4 {
        c.call("auth.pair_ticket", json!({})).unwrap();
    }
    assert_eq!(rpc_code(c.call("auth.pair_ticket", json!({}))), Some(code::FORBIDDEN));
}

/// Child half of the test above: a console client in a session of its own, with no controlling terminal.
#[test]
fn pair_probe_child() {
    let (Ok(sock), Ok(token)) = (std::env::var("DELPHI_PROBE_SOCK"), std::env::var("DELPHI_PROBE_TOKEN")) else { return };
    let mut c = Client::connect(Path::new(&sock)).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    c.hello(&token).unwrap();
    for m in ["auth.pair_ticket", "app.keys", "app.revoke", "app.grant", "app.pair_pending", "app.pair_approve", "app.update_approve"] {
        match c.call(m, json!({"name": "app-000000", "grant": "request", "request_id": "app-000000", "code": "ABC-DEF"})) {
            Ok(_) => println!("PROBE {} ok", m),
            Err(ClientError::Rpc { code, .. }) => println!("PROBE {} rpc {}", m, code),
            Err(e) => println!("PROBE {} err {}", m, e),
        }
    }
    // `specs/138b` §3 (red-team read of #1068): giving `review` or `private` needs the terminal too.
    for g in ["review", "private"] {
        match c.call("app.grant", json!({"name": "app-000000", "grant": g})) {
            Ok(_) => println!("PROBE grant.{} ok", g),
            Err(ClientError::Rpc { code, .. }) => println!("PROBE grant.{} rpc {}", g, code),
            Err(e) => println!("PROBE grant.{} err {}", g, e),
        }
    }
}

fn run_child_without_tty(sock: &Path, token: &str) -> String {
    use std::os::unix::process::CommandExt;
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "pair_probe_child", "--nocapture", "--test-threads=1"]).env("DELPHI_PROBE_SOCK", sock).env("DELPHI_PROBE_TOKEN", token).stdin(std::process::Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    String::from_utf8_lossy(&cmd.output().unwrap().stdout).to_string()
}

/// AC-4: a recorded signature played again, a signature by another key, a signature for another socket or daemon, an
/// unknown name and a revoked key are each closed, and each leaves an `app.refused`. A token is no use on this socket.
#[tokio::test(flavor = "multi_thread")]
async fn a_replay_another_key_or_a_revoked_key_is_closed_and_recorded() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let name = f.pair(&A);
    let pause = || std::thread::sleep(Duration::from_millis(20));

    // A good exchange, recorded by an eavesdropper.
    let mut k = f.knock().unwrap();
    let recorded = k.signature(&A);
    k.hello_with(&name, &recorded).unwrap();
    assert_eq!(k.c.call("session.ping", json!({})).unwrap(), json!("pong"));
    // The path with links resolved names the same socket (`/tmp` is a link on macOS).
    let mut k = f.knock().unwrap();
    k.socket = std::fs::canonicalize(&f.app_sock).unwrap().to_string_lossy().into_owned();
    k.hello(&A, &name).unwrap();

    // 1. The recorded signature again: the nonce is new, so it covers nothing.
    let mut k = f.knock().unwrap();
    let r = k.hello_with(&name, &recorded);
    k.refused_and_closed(r);
    pause();
    // 2. Another key under the paired key's name.
    let mut k = f.knock().unwrap();
    let r = k.hello(&B, &name);
    k.refused_and_closed(r);
    pause();
    // 3. The right key, signing for another socket of the same daemon.
    let mut k = f.knock().unwrap();
    k.socket = f.narrator_sock.to_string_lossy().into_owned();
    let r = k.hello(&A, &name);
    k.refused_and_closed(r);
    pause();
    // 4. The right key, signing for another daemon.
    let mut k = f.knock().unwrap();
    k.instance = "0".repeat(32);
    let r = k.hello(&A, &name);
    k.refused_and_closed(r);
    pause();
    // 5. A name that was never paired, and one that is not a name at all (it is not written down).
    let mut k = f.knock().unwrap();
    let r = k.hello(&A, "app-ffffff");
    k.refused_and_closed(r);
    pause();
    let mut k = f.knock().unwrap();
    let r = k.hello(&A, "../../operator\n{\"x\":1}");
    k.refused_and_closed(r);
    pause();
    // 6. A revoked key, with a signature that would have been good.
    f.console().call("app.revoke", json!({"name": name})).unwrap();
    let mut k = f.knock().unwrap();
    let r = k.hello(&A, &name);
    k.refused_and_closed(r);

    let got: Vec<(String, Value)> = f.refusals().iter().map(|p| (p["reason"].as_str().unwrap().to_string(), p["name"].clone())).collect();
    let n = json!(name);
    assert_eq!(got, [("bad_signature".to_string(), n.clone()), ("bad_signature".into(), n.clone()), ("bad_signature".into(), n.clone()), ("bad_signature".into(), n.clone()), ("unknown_key".into(), json!("app-ffffff")), ("unknown_key".into(), Value::Null), ("unknown_key".into(), n)]);
    assert!(f.refusals().iter().all(|p| p.get("locked_out").is_none()), "there is no lockout to report");

    // A token, of any scope, and a request for one: the connection is closed and nothing but the challenge was sent.
    for first in [json!({"jsonrpc": "2.0", "id": 1, "method": "hello", "params": {"protocol_version": 1, "token": f.daemon.console_token()}}), json!({"jsonrpc": "2.0", "id": 1, "method": "auth.issue", "params": {"scope": "console"}}), json!({"jsonrpc": "2.0", "id": 1, "method": "auth.issue", "params": {"scope": "app"}}), json!({"jsonrpc": "2.0", "id": 1, "method": "session.ping", "params": {}})] {
        let mut s = UnixStream::connect(&f.app_sock).unwrap();
        writeln!(s, "{}", first).unwrap();
        // (macOS refuses to set a timeout on a socket its peer has closed; the session already has one.)
        let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
        let mut all = String::new();
        let _ = s.read_to_string(&mut all);
        let lines: Vec<&str> = all.lines().collect();
        assert!(lines.len() == 1 && lines[0].contains("app.challenge"), "{first}: {all}");
    }
    // A protocol major the daemon does not speak is told so, and is not a refusal of the key.
    let before = f.refusals().len();
    let mut k = f.knock().unwrap();
    assert_eq!(rpc_code(k.c.call("app.hello", json!({"name": "app-ffffff", "signature": "", "protocol_version": 2}))), Some(code::VERSION_SKEW));
    assert_eq!(f.refusals().len(), before);
}

/// `specs/129` AC-8 (`specs/120` §3 item 4, amended): a flood of refused connections that all claim a valid key's name, from one process
/// that opens many at once and from processes that each knock once (a rotating process id), does not keep that key out. Its
/// signature is answered at once, every time, while the name's refusals wait. The flood is bounded so that it never holds the
/// socket's last unproven place (the one process holds at most its own few; the others have ended), which makes this deterministic.
#[tokio::test(flavor = "multi_thread")]
async fn a_flood_of_refusals_under_a_keys_name_does_not_keep_the_key_out() {
    let f = start(TtyPolicy::Disabled, |c| {
        c.app_refusal_delay = Duration::from_secs(1);
        c.app_refusal_delay_cap = Duration::from_secs(5);
        c.auth_timeout = Duration::from_secs(5);
    })
    .await;
    let name = f.pair(&A);
    let mut open = f.session(&A, &name);

    // One process floods from three connections at once and goes on until it is stopped.
    let mut flooder = child(&f, "flood", &name).spawn().unwrap();
    // Eight processes knock once each under the same name, four at a time, and go without waiting for their answers.
    for _ in 0..2 {
        let batch: Vec<std::process::Child> = (0..4).map(|_| child(&f, "fire", &name).spawn().unwrap()).collect();
        for mut c in batch {
            assert!(c.wait().unwrap().success());
        }
    }
    let end = std::time::Instant::now() + Duration::from_secs(20);
    while f.refusals().iter().filter(|p| p["name"] == json!(name)).count() < 9 {
        assert!(std::time::Instant::now() < end, "the flood was refused: {:?}", f.refusals());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // The name now has a run of refusals against it, each waiting longer; the key's own signature does not wait.
    for i in 0..5 {
        let t = std::time::Instant::now();
        let mut s = f.session(&A, &name);
        assert_eq!(s.call("session.ping", json!({})).unwrap(), json!("pong"));
        assert!(t.elapsed() < Duration::from_millis(900), "attempt {i}: the valid key waited {:?}, as long as a refusal would", t.elapsed());
    }
    let _ = flooder.kill();
    let _ = flooder.wait();
    assert_eq!(open.call("session.ping", json!({})).unwrap(), json!("pong"), "a session already open is untouched");
    let refused = f.refusals();
    assert!(refused.iter().all(|p| p["reason"] == "bad_signature" || p["reason"] == "aggregated"), "{refused:?}");
    assert_eq!(f.keys().len(), 1);
}

/// `specs/129` §10.1: the cost is kept per claimed name, so a process id that rotates does not escape it. Three processes refused in
/// turn under one name each wait longer for their answer; a fourth, under a name with no failures, does not wait.
#[tokio::test(flavor = "multi_thread")]
async fn a_name_claimed_by_new_processes_keeps_its_cost_and_another_name_does_not_share_it() {
    let f = start(TtyPolicy::Disabled, |c| {
        c.app_refusal_delay = Duration::from_secs(1);
        c.app_refusal_delay_cap = Duration::from_secs(5);
        c.auth_timeout = Duration::from_secs(10);
    })
    .await;
    let name = f.pair(&A);
    let waited = |n: &str| -> Duration {
        let out = child(&f, "hello-wait", n).output().unwrap();
        let line = String::from_utf8_lossy(&out.stdout).lines().find_map(|l| l.find("FLOOD ANSWER ").map(|i| l[i..].to_string())).unwrap_or_else(|| panic!("no answer: {}", String::from_utf8_lossy(&out.stdout)));
        let parts: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(parts[2], code::FORBIDDEN.to_string(), "{line}");
        Duration::from_millis(parts[3].parse().unwrap())
    };
    let first = waited(&name);
    let second = waited(&name);
    let third = waited(&name);
    assert!(second >= Duration::from_millis(950), "the name's second refusal waits: {second:?} (first {first:?})");
    assert!(third >= Duration::from_millis(1950), "and its third twice as long: {third:?}");
    let other = waited("app-0f0f0f");
    assert!(other < Duration::from_millis(900), "another name, from another process, is not charged: {other:?}");
}

/// `specs/129` §10.1: one peer may hold only a few unproven connections, its connections that wait out a refusal included; another
/// process is not held to that peer's count. Nothing about it is a refusal.
#[tokio::test(flavor = "multi_thread")]
async fn a_peer_holds_few_unproven_places_and_a_refusal_it_waits_out_is_one_of_them() {
    let f = start(TtyPolicy::Disabled, |c| {
        c.max_unauth_per_peer = 2;
        c.app_refusal_delay = Duration::from_secs(2);
        c.app_refusal_delay_cap = Duration::from_secs(2);
        c.auth_timeout = Duration::from_secs(30);
    })
    .await;
    let held: Vec<Knock> = (0..2).map(|_| f.knock().expect("within the peer's limit")).collect();
    assert!(f.knock().is_none(), "a third from the same process is closed without a challenge");
    let out = child(&f, "knock", "app-000000").output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("FLOOD CHALLENGE"), "another process still gets its challenge: {}", String::from_utf8_lossy(&out.stdout));
    assert!(f.refusals().is_empty(), "a closed knock is not a refusal");
    drop(held);
    tokio::time::sleep(Duration::from_millis(200)).await;

    // A first refusal is answered at once. The second waits, and holds one of the peer's places while it does.
    let mut k = f.knock().unwrap();
    let r = k.hello(&B, "app-0a0a0a");
    k.refused_and_closed(r);
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut waiting = f.knock().unwrap();
    let sent = std::time::Instant::now();
    let pending = std::thread::spawn(move || {
        let r = waiting.hello(&B, "app-0a0a0a");
        (rpc_code(r), sent.elapsed())
    });
    let _one = f.knock().expect("the peer's second place");
    assert!(f.knock().is_none(), "the refusal being waited out and the open knock fill the peer's two places");
    let (answer, after) = pending.join().unwrap();
    assert_eq!(answer, Some(code::FORBIDDEN));
    assert!(after >= Duration::from_millis(1900), "the second refusal waited: {after:?}");
}

/// `specs/129` §10.1: the `app.refused` log writes the first twenty refusals in a window and then counts, and the count is written once
/// when the window ends, with no further refusal needed to write it.
#[tokio::test(flavor = "multi_thread")]
async fn the_refusal_log_writes_twenty_a_window_and_then_a_count() {
    let f = start(TtyPolicy::Disabled, |c| {
        c.app_refusal_window = Duration::from_secs(3);
        c.app_refusal_delay = Duration::ZERO;
        c.app_refusal_delay_cap = Duration::ZERO;
    })
    .await;
    for _ in 0..25 {
        let mut k = f.knock().unwrap();
        let r = k.hello(&B, "app-0b0b0b");
        k.refused_and_closed(r);
    }
    let written = f.refusals();
    assert!(written.len() <= 21, "{written:?}");
    assert_eq!(written.iter().filter(|p| p["reason"] == "unknown_key").count(), 20, "{written:?}");
    let end = std::time::Instant::now() + Duration::from_secs(10);
    let counted = loop {
        if let Some(c) = f.refusals().iter().find(|p| p["reason"] == "aggregated").cloned() {
            break c;
        }
        assert!(std::time::Instant::now() < end, "the count was never written: {:?}", f.refusals());
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!((counted["count"].as_u64(), counted["name"].clone(), counted["window_secs"].as_u64()), (Some(5), Value::Null, Some(3)));
    tokio::time::sleep(Duration::from_millis(3500)).await;
    assert_eq!(f.refusals().iter().filter(|p| p["reason"] == "aggregated").count(), 1, "the count is written once");
}

/// `specs/129` work plan, S1's exit: a pairing that waits for its code is not penalised. It holds no place of its peer's, so the app
/// may still connect while it waits; wrong codes typed at the terminal cost the app nothing; and the key, once approved, connects.
#[tokio::test(flavor = "multi_thread")]
async fn a_pairing_that_waits_for_its_code_is_not_penalised() {
    let f = start(TtyPolicy::Disabled, |c| {
        c.max_unauth_per_peer = 1;
        c.app_refusal_delay = Duration::from_secs(2);
        c.app_refusal_delay_cap = Duration::from_secs(2);
        c.auth_timeout = Duration::from_secs(10);
    })
    .await;
    let (mut k, shown, name) = request(&f, &A);
    let other = f.knock().expect("the waiting request holds no place of its process's");
    drop(other);
    let mut con = f.console();
    let wrong = if shown == "AAA-AAA" { "BBB-BBB" } else { "AAA-AAA" };
    for _ in 0..2 {
        assert_eq!(rpc_code(con.call("app.pair_approve", json!({"request_id": name, "code": wrong}))), Some(code::FORBIDDEN));
    }
    con.call("app.pair_approve", json!({"request_id": name, "code": shown})).unwrap();
    assert_eq!(k.c.next_notification().unwrap()["params"]["outcome"], "approved");
    let t = std::time::Instant::now();
    k.hello(&A, &name).unwrap();
    assert_eq!(k.c.call("session.ping", json!({})).unwrap(), json!("pong"));
    assert!(t.elapsed() < Duration::from_millis(1500), "the approved key did not wait: {:?}", t.elapsed());
    assert_eq!(f.refusals().iter().filter(|p| p["reason"] == "wrong_code").count(), 2);
    // The wrong codes were not counted against the name or the process: a first refusal under the name is answered at once.
    let mut bad = f.knock().unwrap();
    let t = std::time::Instant::now();
    let r = bad.hello(&B, &name);
    assert!(t.elapsed() < Duration::from_millis(1500), "a first refusal after the wrong codes waited {:?}", t.elapsed());
    bad.refused_and_closed(r);
}

/// The test binary itself, started as another process for the tests above, so the daemon sees other process ids. Its mode, the
/// socket and the name it claims come in the environment; run as an ordinary test, it does nothing.
#[test]
fn flood_child() {
    let (Ok(mode), Ok(sock), Ok(name)) = (std::env::var("DELPHI_FLOOD_CHILD"), std::env::var("DELPHI_FLOOD_SOCK"), std::env::var("DELPHI_FLOOD_NAME")) else { return };
    let bad = |name: &str| json!({"jsonrpc": "2.0", "id": 1, "method": "app.hello", "params": {"name": name, "signature": "00".repeat(64), "protocol_version": 1}}).to_string();
    match mode.as_str() {
        "knock" => {
            let mut c = Client::connect(Path::new(&sock)).unwrap();
            c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            println!("{}", if c.next_notification().is_ok() { "FLOOD CHALLENGE" } else { "FLOOD CLOSED" });
        }
        // Send a refused hello and go, without waiting for its answer.
        "fire" => {
            let mut s = UnixStream::connect(&sock).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut b = [0u8; 1];
            if s.read(&mut b).unwrap_or(0) == 1 {
                let _ = writeln!(s, "{}", bad(&name));
            }
        }
        "hello-wait" => {
            let mut c = Client::connect(Path::new(&sock)).unwrap();
            c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            c.next_notification().unwrap();
            let t = std::time::Instant::now();
            let r = c.call("app.hello", json!({"name": name, "signature": "00".repeat(64), "protocol_version": 1}));
            println!("FLOOD ANSWER {} {}", rpc_code(r).unwrap_or(0), t.elapsed().as_millis());
        }
        // Three connections at once, each refused again and again, until this process is stopped, the daemon is gone or a minute
        // has passed (so a test that failed leaves nothing running).
        "flood" => {
            let until = std::time::Instant::now() + Duration::from_secs(60);
            let threads: Vec<_> = (0..3)
                .map(|_| {
                    let (sock, line) = (sock.clone(), bad(&name));
                    std::thread::spawn(move || while std::time::Instant::now() < until {
                        let Ok(mut s) = UnixStream::connect(&sock) else { return };
                        let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
                        let mut b = [0u8; 1];
                        if s.read(&mut b).unwrap_or(0) == 1 && writeln!(s, "{}", line).is_ok() {
                            let mut rest = String::new();
                            let _ = s.read_to_string(&mut rest);
                        } else {
                            std::thread::sleep(Duration::from_millis(10));
                        }
                    })
                })
                .collect();
            for t in threads {
                let _ = t.join();
            }
        }
        other => panic!("unknown mode {other}"),
    }
}

/// The test binary as a child in `mode` (see [`flood_child`]), knocking on `f`'s app socket under `name`.
fn child(f: &Fixture, mode: &str, name: &str) -> std::process::Command {
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "flood_child", "--nocapture", "--test-threads=1"]).env("DELPHI_FLOOD_CHILD", mode).env("DELPHI_FLOOD_SOCK", &f.app_sock).env("DELPHI_FLOOD_NAME", name).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    cmd
}

/// AC-6, first half: a method under no grant is refused; a method under a grant the key lacks is refused; and the record is
/// read for every call, so a grant given back applies to the next one. `grant` takes only names the table defines.
#[tokio::test(flavor = "multi_thread")]
async fn a_session_calls_only_the_methods_of_the_grants_its_key_holds_now() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let name = f.pair(&A);
    let mut s = f.session(&A, &name);
    assert_eq!(s.call("session.ping", json!({})).unwrap(), json!("pong"));
    assert_eq!(s.call("events.subscribe", json!({})).unwrap()["subscribed"], true);
    assert_eq!(s.call("session.snapshot", json!({})).unwrap()["clients"]["app"], 1);
    for m in ["approval.resolve", "approval.relay_resolve", "budget.set", "permissions.set", "ratify.apply", "mission.rewind", "daemon.shutdown", "task.submit", "settings.set", "auth.pair_ticket", "app.keys", "app.revoke", "app.grant", "app.pair", "app.hello", "host.propose_note", "app.research_stop", "app.page_promote", "nope"] {
        match s.call(m, json!({"name": name, "grant": "request"})) {
            Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("under no grant"), "{m}: {message}"),
            other => panic!("{m} must be refused, got {other:?}"),
        }
    }
    assert_eq!(f.keys()[0].grants, ["read", "request"], "nothing a session called changed its key");

    // `grant` and `--remove`: only names the table defines, only keys that exist.
    let mut con = f.console();
    for bad in ["drive", "settings", "", "*", "read,request"] {
        assert_eq!(rpc_code(con.call("app.grant", json!({"name": name, "grant": bad}))), Some(code::INVALID_PARAMS), "{bad:?}");
    }
    assert_eq!(rpc_code(con.call("app.grant", json!({"name": "app-000000", "grant": "read"}))), Some(code::NOT_FOUND));
    assert_eq!(con.call("app.grant", json!({"name": name, "grant": "read"})).unwrap()["changed"], false, "already held");

    // Take `read` away: the open session ends, and a new one may not read.
    let r = con.call("app.grant", json!({"name": name, "grant": "read", "remove": true})).unwrap();
    assert_eq!((r["grants"].clone(), r["sessions_closed"].as_u64()), (json!(["request"]), Some(1)));
    // (macOS refuses to set a timeout on a socket its peer has closed; the session already has one.)
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    assert!(matches!(s.call("session.ping", json!({})), Err(ClientError::Closed) | Err(ClientError::Io(_))));
    let mut k = f.knock().unwrap();
    assert_eq!(k.hello(&A, &name).unwrap()["grants"], json!(["request"]));
    match k.c.call("observe.state", json!({})) {
        Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("`read` grant"), "{message}"),
        other => panic!("a key without `read` must not read, got {other:?}"),
    }
    // Give it back: the same connection may read on its next call.
    con.call("app.grant", json!({"name": name, "grant": "read"})).unwrap();
    assert_eq!(k.c.call("session.ping", json!({})).unwrap(), json!("pong"));
    let listed = con.call("app.keys", json!({})).unwrap();
    assert_eq!((listed["keys"][0]["name"].as_str(), listed["keys"][0]["sessions"].as_u64(), listed["keys"][0]["grants"].clone()), (Some(name.as_str()), Some(1), json!(["request", "read"])));
    assert!(listed["keys"][0].get("public_key").is_none());
    assert_eq!(f.kinds().iter().filter(|k| *k == "app.granted").count(), 2, "the removal and the giving back; the no-op is not news");
}

/// AC-10: revoking a key closes its open sessions at once, and only its own.
#[tokio::test(flavor = "multi_thread")]
async fn revoking_a_key_closes_its_open_sessions_at_once() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let (a, b) = (f.pair(&A), f.pair(&B));
    let (mut a1, mut a2, mut b1) = (f.session(&A, &a), f.session(&A, &a), f.session(&B, &b));
    a1.call("events.subscribe", json!({})).unwrap();
    let mut con = f.console();
    assert_eq!(rpc_code(con.call("app.revoke", json!({"name": "app-000000"}))), Some(code::NOT_FOUND));
    let r = con.call("app.revoke", json!({"name": a})).unwrap();
    assert_eq!(r["sessions_closed"], 2);
    // Both are closed without their asking anything: the next read finds the end of the stream.
    for s in [&mut a1, &mut a2] {
        // (macOS refuses to set a timeout on a socket its peer has closed; the session already has one.)
        let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
        assert!(matches!(s.next_notification(), Err(ClientError::Closed)), "a revoked key's session must be closed by the daemon");
    }
    assert_eq!(b1.call("session.ping", json!({})).unwrap(), json!("pong"), "another key's session is untouched");
    assert_eq!(f.keys().iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), [b.as_str()]);
    assert!(f.audit.lock().unwrap().iter().any(|(k, p)| k == "app.revoked" && p["name"] == json!(a) && p["sessions_closed"] == 2));
    // A key removed from the record behind the daemon's back ends its session at the next call.
    std::fs::write(f.dir.path().join("operator/app-keys.json"), "{\"version\":1,\"keys\":[]}\n").unwrap();
    assert_eq!(rpc_code(b1.call("session.ping", json!({}))), Some(code::FORBIDDEN));
    // (macOS refuses to set a timeout on a socket its peer has closed; the session already has one.)
    let _ = b1.set_read_timeout(Some(Duration::from_secs(3)));
    assert!(matches!(b1.call("session.ping", json!({})), Err(ClientError::Closed) | Err(ClientError::Io(_))));
}

/// An engine stand-in that records what the server hands it. A research request runs until it is cancelled, as a queued run may.
struct Recorder {
    /// `(key, method, params)` of each request the server handed over.
    asked: Arc<Mutex<Vec<(String, String, Value)>>>,
    /// Requests that ran to their end, and requests that a revoke cancelled.
    finished: Arc<std::sync::atomic::AtomicUsize>,
    cancelled: Arc<std::sync::atomic::AtomicUsize>,
    /// Every method offered to the ordinary entry.
    called: Arc<Mutex<Vec<String>>>,
    /// Each cancel the server asked for: (key, whether the key itself was revoked, whether the key's record still held `request`).
    cancels: Arc<Mutex<Vec<(String, bool, bool)>>>,
    stop: Arc<tokio::sync::Notify>,
    keys: PathBuf,
}

impl delphi_core::server::Extension for Recorder {
    fn call(&self, method: &str, _params: Value, _ctx: delphi_core::server::CallContext) -> delphi_core::server::RpcFuture {
        self.called.lock().unwrap().push(method.to_string());
        Box::pin(async { None })
    }

    fn app_request(&self, key: &str, method: &str, params: Value) -> delphi_core::server::RpcFuture {
        self.asked.lock().unwrap().push((key.to_string(), method.to_string(), params));
        let (finished, cancelled, stop, long) = (self.finished.clone(), self.cancelled.clone(), self.stop.clone(), method == "app.page_dispute");
        Box::pin(async move {
            if long {
                stop.notified().await;
                cancelled.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                return Some(Err(delphi_core::proto::RpcError { code: code::FORBIDDEN, message: "cancelled".into(), data: None }));
            }
            finished.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Some(Ok(json!({"state": "running"})))
        })
    }

    fn app_requests_cancel(&self, key: &str, whole: bool) -> delphi_core::server::RpcFuture {
        let on_record = KeyStore::at(&self.keys).load().unwrap().iter().any(|k| k.name == key && k.grants.iter().any(|g| g == "request"));
        self.cancels.lock().unwrap().push((key.to_string(), whole, on_record));
        let running = self.asked.lock().unwrap().iter().filter(|(_, m, _)| m == "app.page_dispute").count() > self.cancelled.load(std::sync::atomic::Ordering::SeqCst);
        if running {
            self.stop.notify_one();
        }
        let ids: Vec<&str> = if running { vec!["aq-1-2"] } else { vec![] };
        Box::pin(async move { Some(Ok(json!({"cancelled": ids, "left_running": []}))) })
    }
}

/// `specs/120` §4.2 at the socket (K4): the four request methods reach the engine only from an app session whose key holds
/// `request` at that moment, with the key's own name (never a name the peer sent); from every other socket they do not
/// exist. AC-10 as amended by `specs/129` §10.2: a request being answered when its key is revoked is cancelled. The session
/// ends at once; the server then asks the engine to cancel the key's requests, after the record no longer holds the key, and the
/// revoke's answer and its `app.revoked` event count and name what was cancelled. Taking `request` away asks the same.
/// (This test asserted the opposite before spec 129: that such a request "runs to its own end".)
#[tokio::test(flavor = "multi_thread")]
async fn a_request_reaches_the_engine_only_from_a_key_that_holds_the_grant_and_is_cancelled_by_a_revocation() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let (asked, finished, cancelled, called, cancels) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let rec = Recorder { asked: asked.clone(), finished: finished.clone(), cancelled: cancelled.clone(), called: called.clone(), cancels: cancels.clone(), stop: Arc::new(tokio::sync::Notify::new()), keys: f.dir.path().to_path_buf() };
    f.daemon.set_extension(Arc::new(rec));
    let name = f.pair(&A);
    let mut s = f.session(&A, &name);
    // The key's name is the session's, whatever the parameters say.
    let r = s.call("app.page_rebuild", json!({"slug": "tides", "name": "app-ffffff", "key": "console"})).unwrap();
    assert_eq!(r["state"], "running");
    assert_eq!(asked.lock().unwrap()[0], (name.clone(), "app.page_rebuild".to_string(), json!({"slug": "tides", "name": "app-ffffff", "key": "console"})));

    // No other socket has the methods: the console and the narrator are told there is no such method, and the engine is not asked.
    let mut con = f.console();
    let mut nar = Client::connect(&f.narrator_sock).unwrap();
    nar.hello(f.daemon.narrator_token()).unwrap();
    for m in delphi_core::app_keys::REQUEST_METHODS {
        assert_eq!(rpc_code(con.call(m, json!({"slug": "tides"}))), Some(code::METHOD_NOT_FOUND), "{m} on the console socket");
        assert!(matches!(rpc_code(nar.call(m, json!({"slug": "tides"}))), Some(code::METHOD_NOT_FOUND | code::FORBIDDEN)), "{m} on the narrator socket");
    }
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert!(called.lock().unwrap().iter().all(|m| !m.starts_with("app.")), "the ordinary entry is never offered a request: {:?}", called.lock().unwrap());

    // Without the grant: refused by the table, before the engine hears of it. Reading is not asking. Taking the grant away asked
    // the engine to cancel the key's requests (none ran), after the record had lost it; the event says what was cancelled.
    let lost = con.call("app.grant", json!({"name": name, "grant": "request", "remove": true})).unwrap();
    assert_eq!((lost["requests_cancelled"].clone(), lost["left_running"].clone()), (json!({"count": 0, "ids": []}), json!([])));
    assert_eq!(cancels.lock().unwrap().clone(), [(name.clone(), false, false)]);
    let granted = f.audit.lock().unwrap().iter().rev().find(|(k, _)| k == "app.granted").unwrap().1.clone();
    assert_eq!(granted["requests_cancelled"], json!({"count": 0, "ids": []}));
    // Giving a grant, or taking one that is not `request`, cancels nothing.
    con.call("app.grant", json!({"name": name, "grant": "update"})).unwrap();
    con.call("app.grant", json!({"name": name, "grant": "update", "remove": true})).unwrap();
    assert_eq!(cancels.lock().unwrap().len(), 1);
    let mut s = f.session(&A, &name);
    for m in delphi_core::app_keys::REQUEST_METHODS {
        match s.call(m, json!({"slug": "tides"})) {
            Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("`request` grant"), "{m}: {message}"),
            other => panic!("{m} must be refused, got {other:?}"),
        }
    }
    assert_eq!(s.call("session.ping", json!({})).unwrap(), json!("pong"), "it still reads");
    assert_eq!(asked.lock().unwrap().len(), 1);

    // Given back, and revoked while a request is being answered: the session is closed at once, and the request is cancelled.
    con.call("app.grant", json!({"name": name, "grant": "request"})).unwrap();
    let before = finished.load(Ordering::SeqCst);
    // A dispute (the stub's long request): a research question needs the seat since `specs/138b` §18.2 P9, and this session holds none.
    let in_flight = std::thread::spawn(move || s.call("app.page_dispute", json!({"claim": "c-1", "note": "wrong"})));
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while asked.lock().unwrap().len() < 2 {
        assert!(std::time::Instant::now() < deadline, "the request never reached the engine");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let revoked = con.call("app.revoke", json!({"name": name})).unwrap();
    assert_eq!(revoked["sessions_closed"], 1);
    assert_eq!((revoked["requests_cancelled"].clone(), revoked["left_running"].clone()), (json!({"count": 1, "ids": ["aq-1-2"]}), json!([])));
    assert_eq!(cancels.lock().unwrap().last().unwrap(), &(name.clone(), true, false), "the cancel comes after the record lost the key");
    let answer = tokio::task::spawn_blocking(move || in_flight.join().unwrap()).await.unwrap();
    assert!(matches!(answer, Err(ClientError::Closed) | Err(ClientError::Io(_))), "the revoked session gets no answer: {answer:?}");
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while cancelled.load(Ordering::SeqCst) == 0 {
        assert!(std::time::Instant::now() < deadline, "the request was not cancelled");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(finished.load(Ordering::SeqCst), before, "the cancelled request did not run to its end");
    let event = f.audit.lock().unwrap().iter().find(|(k, _)| k == "app.revoked").unwrap().1.clone();
    assert_eq!(event, json!({"name": name, "sessions_closed": 1, "requests_cancelled": {"count": 1, "ids": ["aq-1-2"]}, "left_running": []}));
    // And the revoked key asks for nothing more.
    assert!(f.knock().unwrap().hello(&A, &name).is_err());
    assert_eq!(asked.lock().unwrap().len(), 2);
}

/// A request filed on a fresh connection: the connection, and the code and the name the daemon gave.
fn request(f: &Fixture, seed: &[u8; 32]) -> (Knock, String, String) {
    let mut k = f.knock().unwrap();
    let r = k.pair_request(seed).unwrap();
    let (code, name) = (r["code"].as_str().unwrap().to_string(), r["name"].as_str().unwrap().to_string());
    (k, code, name)
}

/// AC-12, AC-15 and §13.1 items 1, 3, 5, 6, 7: a request waits for the code; the pending list never holds it; a wrong code or no code
/// approves nothing; the right one records the key with `read` only, the waiting connection is told and goes on to prove the key.
#[tokio::test(flavor = "multi_thread")]
async fn a_request_is_approved_only_by_the_code_typed_and_the_key_holds_read() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let (mut k, shown, name) = request(&f, &A);
    assert!(shown.len() == 7 && shown.as_bytes()[3] == b'-' && shown.bytes().filter(|b| *b != b'-').all(|b| delphi_core::app_keys::CODE_ALPHABET.contains(&b)), "{shown}");
    assert!(delphi_core::app_keys::is_name(&name));
    let mut con = f.console();
    let listed = con.call("app.pair_pending", json!({})).unwrap();
    let rows = listed["pending"].as_array().unwrap();
    assert_eq!((rows.len(), rows[0]["request_id"].as_str(), rows[0]["app_version"].as_str()), (1, Some(name.as_str()), Some("0.1.0")));
    assert_eq!(rows[0]["fingerprint"].as_str().map(str::len), Some(12));
    assert!(!listed.to_string().contains(&shown) && !listed.to_string().contains(&shown.replace('-', "")), "the code is never listed: {listed}");

    // No code at all (an Enter alone), and a wrong one, approve nothing.
    for typed in ["", "AAA-AAA"] {
        assert_eq!(rpc_code(con.call("app.pair_approve", json!({"request_id": name, "code": typed}))), Some(code::FORBIDDEN), "{typed:?}");
    }
    assert!(f.keys().is_empty());
    // A grant beyond `request` is not offered at this prompt, and an id that is not pending is not found.
    assert_eq!(rpc_code(con.call("app.pair_approve", json!({"request_id": name, "code": shown, "grants": ["update"]}))), Some(code::INVALID_PARAMS));
    assert_eq!(rpc_code(con.call("app.pair_approve", json!({"request_id": "app-ffffff", "code": shown}))), Some(code::NOT_FOUND));
    assert!(f.keys().is_empty());

    // The code as it was shown, typed lower case and without the dash, is the code (two wrong ones have been spent; a third
    // would have cancelled the request).
    let typed = shown.replace('-', "").to_lowercase();
    let done = con.call("app.pair_approve", json!({"request_id": name, "code": typed})).unwrap();
    assert_eq!((done["name"].as_str(), done["grants"].clone()), (Some(name.as_str()), json!(["read"])));
    let keys = f.keys();
    assert_eq!((keys.len(), keys[0].name.as_str(), keys[0].grants.clone()), (1, name.as_str(), vec!["read".to_string()]));
    let told = k.c.next_notification().unwrap();
    assert_eq!((told["method"].as_str(), told["params"]["outcome"].as_str(), told["params"]["name"].as_str()), (Some("app.pair_result"), Some("approved"), Some(name.as_str())));
    // The same connection proves the key as any other does, and holds `read` and not `request`.
    let hello = k.hello(&A, &name).unwrap();
    assert_eq!(hello["grants"], json!(["read"]));
    assert_eq!(rpc_code(k.c.call("app.page_rebuild", json!({}))), Some(code::FORBIDDEN));
    assert!(k.c.call("session.ping", json!({})).is_ok());
    // The code is spent with the request.
    assert_eq!(rpc_code(con.call("app.pair_approve", json!({"request_id": name, "code": shown}))), Some(code::NOT_FOUND));
    let kinds = f.kinds();
    assert!(kinds.contains(&"app.pair_requested".to_string()) && kinds.contains(&"app.pair_approved".to_string()), "{kinds:?}");
    let approved = f.audit.lock().unwrap().iter().find(|(k, _)| k == "app.pair_approved").unwrap().1.clone();
    assert_eq!((approved["name"].as_str(), approved["grants"].clone()), (Some(name.as_str()), json!(["read"])));
    assert!(!f.audit.lock().unwrap().iter().any(|(_, p)| p.to_string().contains(&shown)), "no event carries the code");

    // `--grant request` at the prompt gives `request` too; `delphi app grant` gives it later to the first.
    let (mut k2, shown2, name2) = request(&f, &B);
    let done = con.call("app.pair_approve", json!({"request_id": name2, "code": shown2, "grants": ["request"]})).unwrap();
    assert_eq!(done["grants"], json!(["read", "request"]));
    assert_eq!(k2.c.next_notification().unwrap()["params"]["outcome"], "approved");
    con.call("app.grant", json!({"name": name, "grant": "request"})).unwrap();
    assert_eq!(f.keys().iter().find(|k| k.name == name).unwrap().grants, ["read", "request"]);
}

/// AC-14: a fourth pending request, a seventh in an hour, a third wrong code and an expired request are each refused with the
/// limit named and an `app.refused` event.
#[tokio::test(flavor = "multi_thread")]
async fn the_limits_on_requests_are_held_and_each_refusal_names_its_limit() {
    // Three pending; a fourth from another key is refused; the same key's second request replaces its first.
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let seeds: [[u8; 32]; 4] = [[1; 32], [2; 32], [3; 32], [4; 32]];
    let mut held: Vec<_> = seeds[..3].iter().map(|s| request(&f, s)).collect();
    let mut k = f.knock().unwrap();
    match k.pair_request(&seeds[3]) {
        Err(ClientError::Rpc { code: c, message, .. }) => assert_eq!((c, message.contains("3 pairing requests")), (code::FORBIDDEN, true), "{message}"),
        other => panic!("a fourth pending request must be refused: {other:?}"),
    }
    assert!(f.refusals().iter().any(|r| r["reason"] == "too_many_pending"));
    // The first key asks again: its first is replaced, and there are still three.
    let (_again, again_code, _) = request(&f, &seeds[0]);
    assert_ne!(again_code, held[0].1);
    let mut con = f.console();
    assert_eq!(con.call("app.pair_pending", json!({})).unwrap()["pending"].as_array().unwrap().len(), 3);
    assert_eq!(rpc_code(con.call("app.pair_approve", json!({"request_id": held[0].2, "code": held[0].1}))), Some(code::NOT_FOUND), "a replaced request is gone");

    // Three wrong codes cancel the request, and the right one is then no use.
    let mut victim = held.remove(1);
    let wrong = if victim.1 == "AAA-AAA" { "BBB-BBB" } else { "AAA-AAA" };
    for i in 1..=3 {
        let r = con.call("app.pair_approve", json!({"request_id": victim.2, "code": wrong}));
        assert_eq!(rpc_code(r), Some(code::FORBIDDEN), "wrong code {i}");
    }
    assert_eq!(rpc_code(con.call("app.pair_approve", json!({"request_id": victim.2, "code": victim.1}))), Some(code::NOT_FOUND));
    assert_eq!(victim.0.c.next_notification().unwrap()["params"]["outcome"], "cancelled");
    assert!(f.refusals().iter().any(|r| r["reason"] == "wrong_code_limit") && f.keys().is_empty());

    // Seven in an hour: the same key asks again and again (each replaces the last), and the seventh is refused.
    let g = start(TtyPolicy::Disabled, |_| {}).await;
    for _ in 0..6 {
        let _ = request(&g, &A);
    }
    let mut k = g.knock().unwrap();
    match k.pair_request(&A) {
        Err(ClientError::Rpc { code: c, message, .. }) => assert_eq!((c, message.contains("6 pairing requests")), (code::FORBIDDEN, true), "{message}"),
        other => panic!("a seventh request in an hour must be refused: {other:?}"),
    }
    assert!(g.refusals().iter().any(|r| r["reason"] == "too_many_requests_this_hour"));

    // A request left for its time is refused with that named, and the key is not recorded.
    let h = start(TtyPolicy::Disabled, |c| c.pair_request_ttl = Duration::from_millis(400)).await;
    let (mut kx, codex, namex) = request(&h, &A);
    assert_eq!(kx.c.next_notification().unwrap()["params"]["outcome"], "expired");
    assert_eq!(rpc_code(h.console().call("app.pair_approve", json!({"request_id": namex, "code": codex}))), Some(code::NOT_FOUND));
    assert!(h.refusals().iter().any(|r| r["reason"] == "expired_request") && h.keys().is_empty());
}

/// An extension that holds nothing but a record of what the server handed it for the update grant.
struct UpdateRecorder {
    asked: Arc<Mutex<Vec<(String, String, Value)>>>,
    admin: Arc<Mutex<Vec<(String, Value)>>>,
}

impl delphi_core::server::Extension for UpdateRecorder {
    fn call(&self, _method: &str, _params: Value, _ctx: delphi_core::server::CallContext) -> delphi_core::server::RpcFuture {
        Box::pin(async { None })
    }

    fn app_request(&self, key: &str, method: &str, params: Value) -> delphi_core::server::RpcFuture {
        self.asked.lock().unwrap().push((key.to_string(), method.to_string(), params));
        Box::pin(async { Some(Ok(json!({"state": "waiting"}))) })
    }

    fn app_update_admin(&self, method: &str, params: Value) -> delphi_core::server::RpcFuture {
        self.admin.lock().unwrap().push((method.to_string(), params));
        Box::pin(async { Some(Ok(json!({"pending": []}))) })
    }
}

/// `specs/120` §13.2 at the socket (U1): `app.update_apply` is reachable only by an app session whose key holds `update` now, and
/// `grant` gives it, `--auto` records the standing authorization, `--remove` ends both. Pairing, by ticket or by code, never gives it,
/// and a table that grows gives it to no existing key (AC-11). The console's two methods need the console scope; the approval also a terminal.
#[tokio::test(flavor = "multi_thread")]
async fn the_update_grant_is_given_by_the_operator_only_and_its_method_reaches_the_engine_from_a_key_that_holds_it() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let (asked, admin) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    f.daemon.set_extension(Arc::new(UpdateRecorder { asked: asked.clone(), admin: admin.clone() }));
    let name = f.pair(&A);
    assert_eq!(f.keys()[0].grants, ["read", "request"], "a ticket never gives `update`");
    let mut s = f.session(&A, &name);
    match s.call("app.update_apply", json!({})) {
        Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("`update` grant"), "{message}"),
        other => panic!("a key without `update` must be refused, got {other:?}"),
    }
    assert!(asked.lock().unwrap().is_empty());

    // The operator gives it, then the standing authorization; each is an event, and the key's own record holds them.
    let mut con = f.console();
    let r = con.call("app.grant", json!({"name": name, "grant": "update"})).unwrap();
    assert_eq!((r["changed"].clone(), r["update_auto"].clone()), (json!(true), json!(false)));
    assert!(!f.keys()[0].update_auto);
    let r = con.call("app.grant", json!({"name": name, "grant": "update", "auto": true})).unwrap();
    assert_eq!((r["changed"].clone(), r["update_auto"].clone(), r["grants"].clone()), (json!(true), json!(true), json!(["read", "request", "update"])));
    assert!(f.keys()[0].update_auto);
    assert_eq!(con.call("app.keys", json!({})).unwrap()["keys"][0]["update_auto"], true);
    assert_eq!(con.call("app.grant", json!({"name": name, "grant": "update"})).unwrap()["changed"], false, "asking again without `auto` changes nothing and does not end it");
    assert!(f.keys()[0].update_auto);
    // `auto` is for giving `update` and for nothing else.
    for (g, remove) in [("request", false), ("read", false), ("update", true)] {
        assert_eq!(rpc_code(con.call("app.grant", json!({"name": name, "grant": g, "remove": remove, "auto": true}))), Some(code::INVALID_PARAMS), "{g} {remove}");
    }
    assert!(f.keys()[0].update_auto && f.keys()[0].grants.contains(&"update".to_string()));
    let granted: Vec<Value> = f.audit.lock().unwrap().iter().filter(|(k, _)| k == "app.granted").map(|(_, p)| p.clone()).collect();
    assert_eq!(granted.iter().map(|p| (p["grant"].as_str().unwrap(), p["auto"].as_bool().unwrap())).collect::<Vec<_>>(), [("update", false), ("update", true)]);

    // With the grant, the call reaches the engine under the key's own name, whatever the parameters say (the engine refuses any).
    let mut s = f.session(&A, &name);
    assert_eq!(s.call("app.update_apply", json!({"name": "app-ffffff"})).unwrap()["state"], "waiting");
    assert_eq!(asked.lock().unwrap()[0], (name.clone(), "app.update_apply".to_string(), json!({"name": "app-ffffff"})));
    // No other socket has the method.
    let mut nar = Client::connect(&f.narrator_sock).unwrap();
    nar.hello(f.daemon.narrator_token()).unwrap();
    assert_eq!(rpc_code(con.call("app.update_apply", json!({}))), Some(code::METHOD_NOT_FOUND));
    assert!(matches!(rpc_code(nar.call("app.update_apply", json!({}))), Some(code::METHOD_NOT_FOUND | code::FORBIDDEN)));
    assert_eq!(asked.lock().unwrap().len(), 1);

    // The console's two methods: the app's own session cannot call them, and the console reaches the engine's.
    for m in ["app.update_pending", "app.update_approve"] {
        match s.call(m, json!({"code": "K7Q-4M2"})) {
            Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("under no grant"), "{m}: {message}"),
            other => panic!("{m} must be refused to the app, got {other:?}"),
        }
    }
    assert!(admin.lock().unwrap().is_empty());
    assert_eq!(con.call("app.update_pending", json!({})).unwrap()["pending"], json!([]));
    assert_eq!(con.call("app.update_approve", json!({"code": "K7Q-4M2"})).unwrap()["pending"], json!([]));
    assert_eq!(admin.lock().unwrap().iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(), ["app.update_pending", "app.update_approve"]);

    // `--remove` ends the grant and the authorization with it, and closes the open session; the key then asks for nothing.
    let r = con.call("app.grant", json!({"name": name, "grant": "update", "remove": true})).unwrap();
    assert_eq!((r["update_auto"].clone(), r["sessions_closed"].as_u64()), (json!(false), Some(2))); // both sessions the key opened
    assert!(!f.keys()[0].update_auto && !f.keys()[0].grants.contains(&"update".to_string()));
    let mut k = f.knock().unwrap();
    k.hello(&A, &name).unwrap();
    assert_eq!(rpc_code(k.c.call("app.update_apply", json!({}))), Some(code::FORBIDDEN));
    // Given again later without `--auto`, the standing authorization does not come back with it.
    con.call("app.grant", json!({"name": name, "grant": "update"})).unwrap();
    assert!(!f.keys()[0].update_auto);
    // Revoking the key ends everything it held.
    con.call("app.grant", json!({"name": name, "grant": "update", "auto": true})).unwrap();
    con.call("app.revoke", json!({"name": name})).unwrap();
    assert!(f.keys().is_empty());
    assert_eq!(asked.lock().unwrap().len(), 1);
}

/// Without a terminal, the approval of an update is refused whatever the token (the child has no controlling terminal).
#[tokio::test(flavor = "multi_thread")]
async fn an_update_is_approved_only_by_a_client_at_a_terminal() {
    let f = start(TtyPolicy::Required, |_| {}).await;
    let (asked, admin) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    f.daemon.set_extension(Arc::new(UpdateRecorder { asked, admin: admin.clone() }));
    let out = run_child_without_tty(&f.sock, f.daemon.console_token());
    assert!(out.contains(&format!("PROBE app.update_approve rpc {}", code::TTY_REQUIRED)), "{out}");
    assert!(admin.lock().unwrap().is_empty(), "the engine was not asked");
}

/// P1 follow-up (a): a request that was approved but not yet collected by its app is not dropped when the same key files another request.
#[tokio::test(flavor = "multi_thread")]
async fn an_approved_request_is_kept_until_its_app_has_collected_it() {
    let f = start(TtyPolicy::Disabled, |c| c.pair_poll = Duration::from_secs(2)).await;
    let (mut k, shown, name) = request(&f, &A);
    let mut con = f.console();
    con.call("app.pair_approve", json!({"request_id": name, "code": shown})).unwrap();
    // Before the first connection has looked, the same key asks again on another one.
    let mut second = f.knock().unwrap();
    assert_eq!(rpc_code(second.pair_request(&A)), Some(code::FORBIDDEN), "the key is recorded now, so a second request is refused");
    let told = k.c.next_notification().unwrap();
    assert_eq!((told["method"].as_str(), told["params"]["outcome"].as_str()), (Some("app.pair_result"), Some("approved")), "{told}");
    assert_eq!(f.keys().len(), 1);
}

/// P1 follow-up (b): connections that have not proved a key are few. The one over the limit is closed without a word, and a place is given
/// back when a connection ends.
#[tokio::test(flavor = "multi_thread")]
async fn only_a_few_connections_may_wait_unproven_on_the_app_socket() {
    let f = start(TtyPolicy::Disabled, |c| {
        c.max_unauth = 3;
        c.auth_timeout = Duration::from_secs(30);
    })
    .await;
    let held: Vec<Knock> = (0..3).map(|_| f.knock().expect("within the limit")).collect();
    assert!(f.knock().is_none(), "the fourth is closed without a challenge");
    assert!(f.refusals().is_empty(), "and it is not a refusal");
    drop(held);
    let end = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        if f.knock().is_some() {
            break;
        }
        assert!(std::time::Instant::now() < end, "a place is given back when connections end");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // A proven key is not held to the limit: it holds no place once its handshake is done.
    let name = f.pair(&A);
    let _quiet: Vec<Knock> = (0..3).filter_map(|_| f.knock()).collect();
    let _ = name;
}

/// specs/136 AC-6 (first and second items; §3.5 item 1): one app key per home. A key paired at daemon A opens a signed session at
/// daemon B, which serves another workspace of the same home, with the same grants: both read the home's one key record. The
/// signature still names the daemon and socket it was made for, so an exchange recorded at A is no use at B. A daemon of
/// another home does not know the key.
#[tokio::test(flavor = "multi_thread")]
async fn spec_136_ac6_a_key_paired_at_one_daemon_opens_a_session_at_every_daemon_of_its_home_and_no_other() {
    let a = start(TtyPolicy::Disabled, |_| {}).await;
    let b = start_in(Some(&a.home), TtyPolicy::Disabled, |_| {}).await;
    let other = start(TtyPolicy::Disabled, |_| {}).await;
    assert_ne!(a.daemon.instance(), b.daemon.instance());
    assert_ne!(a.app_sock, b.app_sock);

    let name = a.pair(&A);
    let at_a = a.knock().unwrap().hello(&A, &name).unwrap();
    let mut kb = b.knock().unwrap();
    let at_b = kb.hello(&A, &name).unwrap();
    assert_eq!((at_b["name"].as_str(), at_b["scope"].as_str()), (Some(name.as_str()), Some("app")));
    assert_eq!(at_b["grants"], at_a["grants"], "the same grants at every daemon of the home");
    assert_eq!(at_b["grants"], json!(["read", "request"]));
    assert_eq!(kb.c.call("session.ping", json!({})).unwrap(), json!("pong"));
    assert_eq!(kb.c.call("events.subscribe", json!({})).unwrap()["subscribed"], true);

    // A grant changed at A's terminal applies at B's next call: one record.
    a.console().call("app.grant", json!({"name": name, "grant": "read", "remove": true})).unwrap();
    match kb.c.call("session.snapshot", json!({})) {
        Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("`read` grant"), "{message}"),
        other => panic!("a grant taken at A must hold at B's next call, got {other:?}"),
    }
    a.console().call("app.grant", json!({"name": name, "grant": "read"})).unwrap();
    assert_eq!(b.knock().unwrap().hello(&A, &name).unwrap()["grants"], json!(["request", "read"]));

    // The signature binds the daemon: one made for A's challenge is refused at B.
    let ka = a.knock().unwrap();
    let for_a = ka.signature(&A);
    let mut kb2 = b.knock().unwrap();
    let r = kb2.hello_with(&name, &for_a);
    kb2.refused_and_closed(r);

    // Another home's daemon does not know the key: refused and closed, and recorded there as unknown.
    let mut k = other.knock().unwrap();
    let r = k.hello(&A, &name);
    k.refused_and_closed(r);
    assert!(other.refusals().iter().any(|p| p["reason"] == "unknown_key"), "{:?}", other.refusals());
    assert!(other.keys().is_empty());
}

/// specs/136 AC-6 (third item; §3.5 item 2): `delphi app revoke` at daemon A ends the key at daemon B of the same home. B refuses
/// the key's next call, because it reads the record on each call, and closes the key's open event stream at its next event
/// delivery, sending that event nothing: the stream is not left open until the app happens to call.
#[tokio::test(flavor = "multi_thread")]
async fn spec_136_ac6_a_revoke_at_one_daemon_ends_the_key_at_the_next_call_and_the_open_stream_of_another() {
    let a = start(TtyPolicy::Disabled, |_| {}).await;
    let b = start_in(Some(&a.home), TtyPolicy::Disabled, |_| {}).await;
    let (name, kept) = (a.pair(&A), a.pair(&B));
    let mut stream = b.session(&A, &name);
    assert_eq!(stream.call("events.subscribe", json!({})).unwrap()["subscribed"], true);
    let mut caller = b.session(&A, &name);
    let mut other_key = b.session(&B, &kept);
    assert_eq!(other_key.call("events.subscribe", json!({})).unwrap()["subscribed"], true);

    // Before the revoke the stream carries B's events.
    b.daemon.hub.publish_event(&json!({"type": "test.before", "n": 1}));
    assert_eq!(stream.next_notification().unwrap()["params"]["type"], "test.before");
    assert_eq!(other_key.next_notification().unwrap()["params"]["type"], "test.before");

    let r = a.console().call("app.revoke", json!({"name": name})).unwrap();
    assert_eq!(r["sessions_closed"], 0, "A held no session of the key; B's are B's to close");

    // B's next event: the revoked key's stream is closed without it; another key's stream gets it.
    b.daemon.hub.publish_event(&json!({"type": "test.after", "n": 2}));
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    assert!(matches!(stream.next_notification(), Err(ClientError::Closed)), "the revoked key's open stream at B must be closed at the next event");
    assert_eq!(other_key.next_notification().unwrap()["params"]["type"], "test.after");
    assert_eq!(other_key.call("session.ping", json!({})).unwrap(), json!("pong"), "another key's session is untouched");

    // The key's next call at B is refused, and the session then ends.
    assert_eq!(rpc_code(caller.call("session.ping", json!({}))), Some(code::FORBIDDEN));
    let _ = caller.set_read_timeout(Some(Duration::from_secs(3)));
    assert!(matches!(caller.call("session.ping", json!({})), Err(ClientError::Closed) | Err(ClientError::Io(_))));
    // And no new session opens at B.
    let mut k = b.knock().unwrap();
    let r = k.hello(&A, &name);
    k.refused_and_closed(r);
    assert!(b.refusals().iter().any(|p| p["reason"] == "unknown_key"));
}

/// An engine stand-in for `specs/138a`'s `answer` and `control` methods: it records each call the server hands to `app_act` and
/// answers it. Every other entry is the default.
struct Actor {
    acted: Arc<Mutex<Vec<(String, String)>>>,
}

impl delphi_core::server::Extension for Actor {
    fn call(&self, _method: &str, _params: Value, _ctx: delphi_core::server::CallContext) -> delphi_core::server::RpcFuture {
        Box::pin(async { None })
    }

    fn app_act(&self, key: &str, method: &str, _params: Value) -> delphi_core::server::RpcFuture {
        self.acted.lock().unwrap().push((key.to_string(), method.to_string()));
        Box::pin(async { Some(Ok(json!({"resolution": "approved"}))) })
    }
}

fn actor(f: &Fixture) -> Arc<Mutex<Vec<(String, String)>>> {
    let acted = Arc::new(Mutex::new(Vec::new()));
    f.daemon.set_extension(Arc::new(Actor { acted: acted.clone() }));
    acted
}

fn card() -> Value {
    json!({"approval_id": "ap_0001", "workspace": "ws_0000000000000000", "payload_blake3": "00", "decision": "allow"})
}

/// `specs/138a` AC-2: `app.approval_resolve` reaches the engine only from a key holding `answer` at that call. A key without it is
/// refused by the table; given it with `delphi app grant`, the same connection may call it at its next call. A key revoked between two
/// answers on one open connection is refused at the second, before the engine hears of it: at another daemon of the home by the
/// per-call read of the record (the connection stays open, the dispatch skips only the rate tally), and at the daemon that revoked it
/// by the closed session. No other socket has the method.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_2_a_revoke_between_two_answers_on_one_connection_refuses_the_second() {
    let a = start(TtyPolicy::Disabled, |_| {}).await;
    let b = start_in(Some(&a.home), TtyPolicy::Disabled, |_| {}).await;
    let (acted_a, acted_b) = (actor(&a), actor(&b));
    let name = a.pair(&A);
    let mut at_b = b.session(&A, &name);
    match at_b.call("app.approval_resolve", card()) {
        Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("`answer` grant"), "{message}"),
        other => panic!("a key without `answer` must be refused, got {other:?}"),
    }
    a.console().call("app.grant", json!({"name": name, "grant": "answer"})).unwrap();
    assert_eq!(at_b.call("app.approval_resolve", card()).unwrap()["resolution"], "approved", "the grant applies at the next call, at every daemon of the home");
    let mut at_a = a.session(&A, &name);
    assert_eq!(at_a.call("app.approval_resolve", card()).unwrap()["resolution"], "approved");
    assert_eq!((acted_a.lock().unwrap().clone(), acted_b.lock().unwrap().clone()), (vec![(name.clone(), "app.approval_resolve".to_string())], vec![(name.clone(), "app.approval_resolve".to_string())]));

    // No other socket has it: the console and the narrator are told there is no such method, and the engine is not asked.
    let mut nar = Client::connect(&a.narrator_sock).unwrap();
    nar.hello(a.daemon.narrator_token()).unwrap();
    assert_eq!(rpc_code(a.console().call("app.approval_resolve", card())), Some(code::METHOD_NOT_FOUND));
    assert!(matches!(rpc_code(nar.call("app.approval_resolve", card())), Some(code::METHOD_NOT_FOUND | code::FORBIDDEN)));

    // Revoked at A between two answers: B's open connection is refused at its next call; A's session is closed.
    a.console().call("app.revoke", json!({"name": name})).unwrap();
    match at_b.call("app.approval_resolve", card()) {
        Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("no longer paired"), "{message}"),
        other => panic!("the second answer after a revoke must be refused, got {other:?}"),
    }
    let _ = at_a.set_read_timeout(Some(Duration::from_secs(3)));
    assert!(matches!(at_a.call("app.approval_resolve", card()), Err(ClientError::Closed) | Err(ClientError::Io(_))));
    assert_eq!((acted_a.lock().unwrap().len(), acted_b.lock().unwrap().len()), (1, 1), "neither refused answer reached the engine");
    // AC-15 (red-team P2 item 4): each call refused here has its `app.request` too: the name, the method, a fixed reason, no ids.
    let recorded: Vec<Value> = b.audit.lock().unwrap().iter().filter(|(k, _)| k == "app.request").map(|(_, p)| p.clone()).collect();
    assert_eq!(recorded, [json!({"name": name, "method": "app.approval_resolve", "state": "refused", "reason": "lacks_grant"}), json!({"name": name, "method": "app.approval_resolve", "state": "refused", "reason": "unpaired"})]);
}

/// `specs/138a` AC-2: a key granted `answer` at one daemon answers at a second daemon of the same home; one record, one grant.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_2_a_granted_key_answers_at_a_second_daemon_of_the_home() {
    let a = start(TtyPolicy::Disabled, |_| {}).await;
    let b = start_in(Some(&a.home), TtyPolicy::Disabled, |_| {}).await;
    let acted = actor(&b);
    let name = a.pair(&A);
    a.console().call("app.grant", json!({"name": name, "grant": "answer"})).unwrap();
    let mut k = b.knock().unwrap();
    assert_eq!(k.hello(&A, &name).unwrap()["grants"], json!(["read", "request", "answer"]));
    assert_eq!(k.c.call("app.approval_resolve", card()).unwrap()["resolution"], "approved");
    assert_eq!(acted.lock().unwrap().clone(), [(name, "app.approval_resolve".to_string())]);
}

/// specs/136 AC-20 (a), 136-A1 F3, as `specs/138a` §2.5 item 2 amends it: on the app socket, `driver` or `take` in `app.hello` from a key
/// without `control` is refused `driver_not_allowed` and the connection ends; the same key without them attaches as a reader, as today.
/// A key holding `control` is admitted with the seat.
#[tokio::test(flavor = "multi_thread")]
async fn driver_refused_on_app_socket() {
    let (f, _, name) = driving(Duration::ZERO, &[]).await;
    let d = app_driver(f.daemon.instance(), 'a', None, false);
    for extra in [json!({"driver": d}), json!({"take": true})] {
        let mut k = f.knock().unwrap();
        let mut params = json!({"name": name, "signature": k.signature(&A), "protocol_version": 1});
        params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        match k.c.call("app.hello", params) {
            Err(ClientError::Rpc { code: c, data, .. }) => assert_eq!((c, data.unwrap()["reason"].as_str()), (code::DRIVER_NOT_ALLOWED, Some("driver_not_allowed"))),
            other => panic!("a key without `control` may not claim the seat: {other:?}"),
        }
        assert!(closed(&mut k.c), "the connection is closed");
    }
    assert!(!f.daemon.seat_held().await);
    let mut s = f.session(&A, &name);
    assert_eq!(s.call("session.ping", json!({})).unwrap(), json!("pong"));
    f.console().call("app.grant", json!({"name": name, "grant": "control"})).unwrap();
    let (mut app, generation) = app_claim(&f, &A, &name, &d).unwrap();
    assert_eq!(generation, 1);
    assert!(f.daemon.seat_held().await);
    assert_eq!(app.call("session.ping", json!({})).unwrap(), json!("pong"));
}

/// An engine stand-in whose answer to "is the carrier sandbox on?" the test switches; nothing else.
struct Carrier(Arc<std::sync::atomic::AtomicBool>);

impl delphi_core::server::Extension for Carrier {
    fn call(&self, _method: &str, _params: Value, _ctx: delphi_core::server::CallContext) -> delphi_core::server::RpcFuture {
        Box::pin(async { None })
    }

    fn carrier_sandbox_on(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// `specs/138a` AC-2, the daemon's half of §2.1 item 1: where the carrier sandbox is off (with no engine, or one that says no) a key
/// paired from a terminal holds `read` and `request`; where it is on, `answer` and `control` too, and the ticket says so. The engine is
/// asked at each ticket and pairing, not once (red-team P2 item 3). A key paired earlier gains nothing by pairing again, and a key paired
/// by code holds `read` only either way.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_2_terminal_pairing_gives_answer_and_control_only_where_the_carrier_sandbox_is_on() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let earlier = f.pair(&A);
    assert_eq!(f.keys()[0].grants, ["read", "request"], "no engine: read and request only");
    let on = Arc::new(std::sync::atomic::AtomicBool::new(false));
    f.daemon.set_extension(Arc::new(Carrier(on.clone())));
    assert_eq!(f.console().call("auth.pair_ticket", json!({})).unwrap()["grants"], json!(["read", "request"]), "the engine says off");

    on.store(true, std::sync::atomic::Ordering::SeqCst);
    let ticket = f.console().call("auth.pair_ticket", json!({})).unwrap();
    assert_eq!(ticket["grants"], json!(["read", "request", "answer", "control", "review"]), "the terminal is told what the key will hold (`review`: 138b §3)");
    let mut k = f.knock().unwrap();
    let new = k.pair(&B, ticket["ticket"].as_str().unwrap()).unwrap();
    assert_eq!(new["grants"], json!(["read", "request", "answer", "control", "review"]));
    // The same key paired again keeps its record: an earlier key gains nothing without `delphi app grant`.
    let again = f.console().call("auth.pair_ticket", json!({})).unwrap();
    let mut k = f.knock().unwrap();
    assert_eq!(k.pair(&A, again["ticket"].as_str().unwrap()).unwrap()["grants"], json!(["read", "request"]));
    let keys = f.keys();
    assert_eq!(keys.iter().find(|x| x.name == earlier).unwrap().grants, ["read", "request"]);
    // By code: `read` only, the carrier sandbox notwithstanding.
    let (_k, shown, name) = request(&f, &[33u8; 32]);
    let done = f.console().call("app.pair_approve", json!({"request_id": name, "code": shown})).unwrap();
    assert_eq!(done["grants"], json!(["read"]));
}

/// `specs/138b` AC-18 (§7): `app.hello`'s reply names the `app.*` methods the key may call on this daemon, read from the key's grants
/// at that hello: a key holding `read` and `request` is not told of `app.approval_resolve`; given `answer`, its next hello names it.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_18_hello_lists_the_methods_the_key_may_call_here() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let name = f.pair(&A);
    let mut k = f.knock().unwrap();
    let hello = k.hello(&A, &name).unwrap();
    assert_eq!(hello["methods"], json!(["app.owed_list", "app.handoff_list", "app.missions_list", "app.connect_status", "app.connect_plan", "app.settings_get", "app.research_running", "app.research_continue", "app.research_ask", "app.page_rebuild", "app.page_dispute", "app.research_cancel", "research_ask.topic"]), "`read`'s lists (138b P1, P3, P8, P9; 152), `request`'s five and the feature of the new question (P9 item 3)");
    f.console().call("app.grant", json!({"name": name, "grant": "answer"})).unwrap();
    let mut k = f.knock().unwrap();
    let hello = k.hello(&A, &name).unwrap();
    let methods: Vec<&str> = hello["methods"].as_array().unwrap().iter().filter_map(|m| m.as_str()).collect();
    assert!(methods.contains(&"app.approval_resolve"), "{methods:?}");
    assert!(!methods.contains(&"app.task_submit"), "no method of a grant the key lacks");
}

/// Has the daemon of `f` stopped serving? Its console socket refuses connections once its accept loop has ended.
fn stopped(f: &Fixture) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let refused = match Client::connect(&f.sock) {
            Err(_) => true,
            Ok(mut c) => {
                let _ = c.set_read_timeout(Some(Duration::from_millis(500)));
                c.hello(f.daemon.console_token()).is_err()
            }
        };
        if refused || std::time::Instant::now() > deadline {
            return refused;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// An engine stand-in that refuses every `answer` and `control` call, as the engine does for a key whose record lost the grant.
struct Refuser;

impl delphi_core::server::Extension for Refuser {
    fn call(&self, _method: &str, _params: Value, _ctx: delphi_core::server::CallContext) -> delphi_core::server::RpcFuture {
        Box::pin(async { None })
    }

    fn app_act(&self, _key: &str, _method: &str, _params: Value) -> delphi_core::server::RpcFuture {
        Box::pin(async { Some(Err(delphi_core::proto::RpcError { code: code::FORBIDDEN, message: "this key no longer holds `control`".into(), data: None })) })
    }
}

/// `specs/138a` AC-2 for a `control` method, through `server.rs`: a key revoked between two control calls on one open connection is
/// refused at the second, and `app.daemon_stop` from `dispatch_builtin` is never reached: the daemon keeps running. Without `control` it is
/// refused by the table; with it the first call reaches the engine.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_2_a_revoke_between_two_control_calls_refuses_the_second_in_server_rs() {
    let a = start(TtyPolicy::Disabled, |_| {}).await;
    let b = start_in(Some(&a.home), TtyPolicy::Disabled, |_| {}).await;
    let acted = actor(&b);
    let name = a.pair(&A);
    let mut s = b.session(&A, &name);
    match s.call("app.daemon_stop", json!({})) {
        Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("`control` grant"), "{message}"),
        other => panic!("a key without `control` must be refused, got {other:?}"),
    }
    a.console().call("app.grant", json!({"name": name, "grant": "control"})).unwrap();
    assert_eq!(s.call("app.task_cancel", json!({"all": true})).unwrap()["resolution"], "approved", "the stand-in's answer: the call reached the engine");
    a.console().call("app.revoke", json!({"name": name})).unwrap();
    match s.call("app.daemon_stop", json!({})) {
        Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("no longer paired"), "{message}"),
        other => panic!("the second control call after a revoke must be refused, got {other:?}"),
    }
    assert_eq!(acted.lock().unwrap().clone(), [(name, "app.task_cancel".to_string())], "the refused stop never reached the engine");
    assert!(!stopped(&b), "the daemon keeps running");
    assert_eq!(b.console().call("session.ping", json!({})).unwrap(), json!("pong"));
}

/// `specs/138a` AC-7: `app.daemon_stop` stops the daemon as `delphi daemon stop` (`daemon.shutdown`) does, and needs no seat; no other
/// socket has it. AC-15: the engine is asked first (where it reads the key's grants again and writes `app.request`), and a refusal there
/// means no shutdown.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_7_app_daemon_stop_stops_like_the_cli() {
    // The engine refuses (the key's record lost `control` after the server's look): no shutdown.
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    f.daemon.set_extension(Arc::new(Refuser));
    let name = f.pair(&A);
    f.console().call("app.grant", json!({"name": name, "grant": "control"})).unwrap();
    let mut s = f.session(&A, &name);
    assert_eq!(rpc_code(s.call("app.daemon_stop", json!({}))), Some(code::FORBIDDEN));
    assert!(!stopped(&f), "no shutdown before the engine's own read of the key and its record");
    assert_eq!(rpc_code(f.console().call("app.daemon_stop", json!({}))), Some(code::METHOD_NOT_FOUND), "the console has `daemon.shutdown`, not this");

    // The engine answers: the daemon shuts down, exactly as for `daemon.shutdown`.
    let g = start(TtyPolicy::Disabled, |_| {}).await;
    let acted = actor(&g);
    let name = g.pair(&A);
    g.console().call("app.grant", json!({"name": name, "grant": "control"})).unwrap();
    let mut s = g.session(&A, &name);
    assert_eq!(s.call("app.daemon_stop", json!({})).unwrap(), json!({"shutting_down": true}));
    assert_eq!(acted.lock().unwrap().clone(), [(name, "app.daemon_stop".to_string())], "the engine was asked, and so recorded the stop, before the shutdown");
    assert!(stopped(&g), "the daemon stopped");
}

// ── `specs/138a` D1: the app holds the driver seat (§2.5). In-process daemons; a stand-in engine records each act with the seat's
// generation at its commit, as `tests/daemon.rs`'s `Committer` does for the console.

/// A stand-in engine: answers every method it is offered (so a refusal on the app socket is the server's) and records it, and records
/// each `answer` or `control` act with the seat generation it saw at its write. `app.task_submit` stalls between the fence's check and
/// that write, and says when it got there.
#[derive(Clone)]
struct Driver {
    daemon: Arc<Daemon>,
    calls: Arc<Mutex<Vec<String>>>,
    acts: Arc<Mutex<Vec<(String, u64)>>>,
    entered: Arc<Mutex<Option<std::sync::mpsc::Sender<()>>>>,
    stall: Duration,
}

impl delphi_core::server::Extension for Driver {
    fn call(&self, method: &str, _params: Value, _ctx: delphi_core::server::CallContext) -> delphi_core::server::RpcFuture {
        self.calls.lock().unwrap().push(method.to_string());
        let m = method.to_string();
        Box::pin(async move { Some(Ok(json!({"committed": m}))) })
    }

    fn app_act(&self, _key: &str, method: &str, _params: Value) -> delphi_core::server::RpcFuture {
        let (me, method) = (self.clone(), method.to_string());
        Box::pin(async move {
            if delphi_core::seat::SEAT_ONLY.contains(&method.as_str()) {
                if let Some(tx) = me.entered.lock().unwrap().as_ref() {
                    let _ = tx.send(());
                }
                tokio::time::sleep(me.stall).await;
            }
            me.acts.lock().unwrap().push((method.clone(), me.daemon.seat_generation()));
            Some(Ok(json!({"committed": method})))
        })
    }

    /// The `request` grant's methods, recorded as the acts are (`specs/138b` §18.2 P9: a research question and a continue are fenced).
    fn app_request(&self, key: &str, method: &str, params: Value) -> delphi_core::server::RpcFuture {
        self.app_act(key, method, params)
    }
}

/// A daemon with the stand-in engine, and the key of `A` paired and given `grants` besides what pairing gave it.
async fn driving(stall: Duration, grants: &[&str]) -> (Fixture, Driver, String) {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let ext = Driver { daemon: f.daemon.clone(), calls: Default::default(), acts: Default::default(), entered: Default::default(), stall };
    f.daemon.set_extension(Arc::new(ext.clone()));
    let name = f.pair(&A);
    for g in grants {
        f.console().call("app.grant", json!({"name": name, "grant": g})).unwrap();
    }
    (f, ext, name)
}

/// The `driver` object the app sends (`specs/138a` §2.5 item 1): its per-process instance (`inst` repeated), and the generation it last
/// held with the daemon it last saw. No `tty`: the daemon names the holder `app:<key name>`.
fn app_driver(daemon: &str, inst: char, generation: Option<u64>, take: bool) -> Value {
    let mut d = json!({"instance": inst.to_string().repeat(32)});
    if let Some(g) = generation {
        d["generation"] = json!(g);
        d["daemon"] = json!(daemon);
    }
    if take {
        d["take"] = json!(true);
    }
    d
}

/// An app connection that claims the seat with `d`: the connection and the generation granted.
fn app_claim(f: &Fixture, seed: &[u8; 32], name: &str, d: &Value) -> Result<(Client, u64), ClientError> {
    let mut k = f.knock().expect("a challenge");
    let signature = k.signature(seed);
    let r = k.c.call("app.hello", json!({"name": name, "signature": signature, "protocol_version": 1, "driver": d}))?;
    assert_eq!((r["seat"]["instance"].as_str(), r["instance"].as_str()), (d["instance"].as_str(), Some(f.daemon.instance())), "{r}");
    Ok((k.c, r["seat"]["generation"].as_u64().expect("a granted claim names its generation")))
}

/// The same claim on a raw connection, so a test can queue requests without waiting for their answers.
fn raw_app_claim(f: &Fixture, name: &str, d: &Value) -> (UnixStream, std::io::Lines<BufReader<UnixStream>>, u64) {
    let mut s = UnixStream::connect(&f.app_sock).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut lines = BufReader::new(s.try_clone().unwrap()).lines();
    let ch: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    let (_, signature) = test_sign(&A, ch["params"]["nonce"].as_str().unwrap(), ch["params"]["instance"].as_str().unwrap(), 1, &f.app_sock.to_string_lossy());
    writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": "app.hello", "params": {"name": name, "signature": signature, "protocol_version": 1, "driver": d}})).unwrap();
    let r: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    let generation = r["result"]["seat"]["generation"].as_u64().unwrap_or_else(|| panic!("the claim was not granted: {r}"));
    (s, lines, generation)
}

/// A console's claim (the `command` role) on the console socket at `sock`.
fn console_claim_at(sock: &Path, token: &str, inst: char, take: bool) -> Result<(Client, u64), ClientError> {
    let mut c = Client::connect(sock).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut d = json!({"instance": inst.to_string().repeat(32), "role": "command", "tty": format!("ttys00{inst}")});
    if take {
        d["take"] = json!(true);
    }
    let r = c.hello_driving(token, Some(&d))?;
    Ok((c, r["seat"]["generation"].as_u64().expect("a granted claim names its generation")))
}

fn console_claim(f: &Fixture, inst: char, take: bool) -> Result<(Client, u64), ClientError> {
    console_claim_at(&f.sock, f.daemon.console_token(), inst, take)
}

/// A seat refusal's code, `data.reason` and `data.tty`.
fn seat_refusal<T>(r: Result<T, ClientError>) -> (i64, String, String) {
    match r {
        Err(ClientError::Rpc { code: c, data, .. }) => {
            let d = data.unwrap_or(Value::Null);
            (c, d["reason"].as_str().unwrap_or("").to_string(), d["tty"].as_str().unwrap_or("").to_string())
        }
        Err(other) => panic!("a seat refusal was expected: {other:?}"),
        Ok(_) => panic!("a seat refusal was expected; it was granted"),
    }
}

fn closed(c: &mut Client) -> bool {
    let _ = c.set_read_timeout(Some(Duration::from_secs(3)));
    matches!(c.call("session.ping", json!({})), Err(ClientError::Closed) | Err(ClientError::Io(_)))
}

/// Wait until the daemon has seen the seat's last connection close.
async fn until_free(f: &Fixture) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while f.daemon.seat_held().await {
        assert!(std::time::Instant::now() < deadline, "the seat was never freed");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn turn() -> Value {
    json!({"target": "orchestrator", "prompt": "Draft a spec"})
}

/// `specs/138a` AC-10: the app claims the seat through the console's admission, a console started while it holds it is refused
/// `driver_seat_held` naming `app:<key name>`, which the console prints as §2.5 item 4's words; a console without `driver` attaches beside
/// it; the app's turn commits under its generation.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_10_the_app_holds_the_seat_and_a_console_is_refused() {
    let (f, ext, name) = driving(Duration::ZERO, &["control"]).await;
    let (mut app, generation) = app_claim(&f, &A, &name, &app_driver(f.daemon.instance(), 'a', None, false)).unwrap();
    assert_eq!(generation, 1);
    let refused = console_claim(&f, 'c', false);
    let data = match &refused {
        Err(ClientError::Rpc { data, .. }) => data.clone(),
        _ => None,
    };
    assert_eq!(seat_refusal(refused), (code::DRIVER_SEAT_HELD, "driver_seat_held".to_string(), format!("app:{name}")));
    let (tty, since) = delphi_core::seat::holder_of(data.as_ref());
    let words = delphi_core::seat::held_at_start_text("research", &tty, &since, Some("--workspace research"));
    assert!(words.starts_with(&format!("The desktop app ({name}) is driving \"research\" (since ")) && words.ends_with("Use the app, or take it over here with: delphi --workspace research --take."), "{words}");
    assert_eq!(f.console().call("session.ping", json!({})).unwrap(), json!("pong"), "a console without `driver` attaches beside the seat");
    assert_eq!(app.call("app.task_submit", turn()).unwrap()["committed"], "app.task_submit");
    assert_eq!(*ext.acts.lock().unwrap(), [("app.task_submit".to_string(), 1)]);
    assert!(!closed(&mut app));
}

/// `specs/138a` AC-10: a console's `--take` takes the seat from the app. A turn already committing finishes first under the app's
/// generation (the take waits for it); the turn the app queued behind it is refused `driver_seat_lost` and never reaches the engine;
/// the app's connection is closed, and the new driver's generation is the next one.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_10_a_console_take_fences_the_apps_queued_submit() {
    let (f, ext, name) = driving(Duration::from_millis(300), &["control"]).await;
    let (tx, rx) = std::sync::mpsc::channel();
    *ext.entered.lock().unwrap() = Some(tx);
    let (mut s, lines, generation) = raw_app_claim(&f, &name, &app_driver(f.daemon.instance(), 'a', None, false));
    assert_eq!(generation, 1);
    writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 2, "method": "app.task_submit", "params": turn()})).unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let (sock, token) = (f.sock.clone(), f.daemon.console_token().to_string());
    let take = std::thread::spawn(move || console_claim_at(&sock, &token, 'c', true));
    std::thread::sleep(Duration::from_millis(50));
    writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 3, "method": "app.task_submit", "params": turn()})).unwrap();
    let answers: Vec<Value> = lines.map_while(Result::ok).map(|l| serde_json::from_str(&l).unwrap()).collect();
    assert_eq!((answers[0]["id"].as_u64(), answers[0]["result"]["committed"].as_str()), (Some(2), Some("app.task_submit")), "the turn in flight committed before the take: {answers:?}");
    assert_eq!((answers[1]["id"].as_u64(), answers[1]["error"]["code"].as_i64(), answers[1]["error"]["data"]["reason"].as_str()), (Some(3), Some(code::DRIVER_SEAT_LOST), Some("driver_seat_lost")), "{answers:?}");
    let (_console, g) = take.join().unwrap().unwrap();
    assert_eq!(g, 2);
    assert_eq!(*ext.acts.lock().unwrap(), [("app.task_submit".to_string(), 1)], "the queued turn never reached the engine");
    // The app reconnecting with its old generation is refused while the console holds the seat, naming the console's terminal.
    assert_eq!(seat_refusal(app_claim(&f, &A, &name, &app_driver(f.daemon.instance(), 'a', Some(1), false))), (code::DRIVER_SEAT_HELD, "driver_seat_held".to_string(), "ttys00c".to_string()));
}

/// `specs/138a` AC-10 (OD-3): there is no separate `drive` grant. A key without `control` is refused `driver_not_allowed` for `driver`
/// or a take inside it, and `app.task_submit` and `app.seat_release` for want of the grant; with `control` and no seat, `app.task_submit`
/// is refused `driver_seat_required`, or `driver_seat_held` naming the holder. Each refusal is recorded, and none reaches the engine.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_10_a_key_without_control_does_not_drive() {
    let (f, ext, name) = driving(Duration::ZERO, &["answer"]).await;
    for d in [app_driver(f.daemon.instance(), 'a', None, false), app_driver(f.daemon.instance(), 'a', None, true)] {
        let r = app_claim(&f, &A, &name, &d);
        assert_eq!(seat_refusal(r).0, code::DRIVER_NOT_ALLOWED);
    }
    assert!(!f.daemon.seat_held().await);
    let mut s = f.session(&A, &name);
    for m in ["app.task_submit", "app.seat_release"] {
        match s.call(m, if m == "app.task_submit" { turn() } else { json!({}) }) {
            Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("`control` grant"), "{m}: {message}"),
            other => panic!("{m} without `control`: {other:?}"),
        }
    }
    f.console().call("app.grant", json!({"name": name, "grant": "control"})).unwrap();
    assert_eq!(seat_refusal(s.call("app.task_submit", turn())), (code::DRIVER_SEAT_REQUIRED, "driver_seat_required".to_string(), String::new()));
    let (_console, _) = console_claim(&f, 'c', false).unwrap();
    assert_eq!(seat_refusal(s.call("app.task_submit", turn())), (code::DRIVER_SEAT_HELD, "driver_seat_held".to_string(), "ttys00c".to_string()));
    assert!(ext.acts.lock().unwrap().is_empty(), "nothing refused reached the engine");
    let reasons: Vec<String> = f.audit.lock().unwrap().iter().filter(|(k, _)| k == "app.request").map(|(_, p)| format!("{} {}", p["method"].as_str().unwrap(), p["reason"].as_str().unwrap())).collect();
    assert_eq!(reasons, ["app.task_submit lacks_grant", "app.seat_release lacks_grant", "app.task_submit no_seat", "app.task_submit no_seat"]);
}

/// `specs/138a` AC-10, §2.5 item 6: `app.seat_release` frees the seat and keeps the connection, which goes on as a reader; its turns
/// then need the seat again; a console attaches without `--take`. Releasing a seat it no longer holds changes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_10_seat_release_frees_the_seat() {
    let (f, ext, name) = driving(Duration::ZERO, &["control"]).await;
    let (mut app, _) = app_claim(&f, &A, &name, &app_driver(f.daemon.instance(), 'a', None, false)).unwrap();
    assert!(f.daemon.seat_held().await);
    assert_eq!(app.call("app.seat_release", json!({})).unwrap()["released"], true);
    assert!(!f.daemon.seat_held().await, "freed at once");
    assert_eq!(app.call("session.ping", json!({})).unwrap(), json!("pong"), "the connection stays open");
    assert_eq!(seat_refusal(app.call("app.task_submit", turn())).1, "driver_seat_required");
    assert_eq!(app.call("app.seat_release", json!({})).unwrap()["released"], false);
    let (_console, g) = console_claim(&f, 'c', false).expect("a console attaches without --take");
    assert_eq!(g, 2);
    assert!(!closed(&mut app), "the app's reader connection is not closed by the console's claim");
    let acts: Vec<String> = ext.acts.lock().unwrap().iter().map(|(m, _)| m.clone()).collect();
    assert_eq!(acts, ["app.seat_release", "app.seat_release"]);
}

/// `specs/138a` AC-10: two processes holding the same key are two holders, since each makes its own instance id: the second is
/// refused `driver_seat_held` naming `app:<key name>`, or takes the seat with `take` (the app's "Take over"), which closes the first.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_10_a_second_process_with_the_same_key_is_another_holder() {
    let (f, _, name) = driving(Duration::ZERO, &["control"]).await;
    let (mut first, g1) = app_claim(&f, &A, &name, &app_driver(f.daemon.instance(), 'a', None, false)).unwrap();
    assert_eq!(seat_refusal(app_claim(&f, &A, &name, &app_driver(f.daemon.instance(), 'b', None, false))), (code::DRIVER_SEAT_HELD, "driver_seat_held".to_string(), format!("app:{name}")));
    assert!(!closed(&mut first), "a refused claim changes nothing for the holder");
    let (mut second, g2) = app_claim(&f, &A, &name, &app_driver(f.daemon.instance(), 'b', None, true)).unwrap();
    assert_eq!((g1, g2), (1, 2));
    assert!(closed(&mut first), "a take closes the old holder's connection");
    assert_eq!(second.call("session.ping", json!({})).unwrap(), json!("pong"));
}

/// `specs/138a` AC-10, the daemon's half of §2.5 item 3 (the app's half, sending no `driver` after a sleep or a restart until the
/// operator sends a turn, is D2's): a reconnect of the same instance reclaims the seat at its generation while no one else held it
/// (136-A1 F1); once a console held it since, the app's old generation is refused `driver_seat_lost`; a restarted app (a new instance,
/// no generation) is a fresh claim, and a generation from another daemon is no generation and implies no take.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_10_no_reclaim_after_sleep_or_restart() {
    let (f, _, name) = driving(Duration::ZERO, &["control"]).await;
    let me = f.daemon.instance().to_string();
    let (app, g1) = app_claim(&f, &A, &name, &app_driver(&me, 'a', None, false)).unwrap();
    drop(app);
    until_free(&f).await;
    let (app, g) = app_claim(&f, &A, &name, &app_driver(&me, 'a', Some(g1), false)).expect("a reconnect reclaims while no one else held it");
    assert_eq!(g, g1);
    drop(app);
    until_free(&f).await;
    let (console, g2) = console_claim(&f, 'c', false).unwrap();
    assert_eq!(g2, g1 + 1);
    drop(console);
    until_free(&f).await;
    assert_eq!(seat_refusal(app_claim(&f, &A, &name, &app_driver(&me, 'a', Some(g1), false))).1, "driver_seat_lost");
    let (holder, _) = console_claim(&f, 'c', false).unwrap();
    let mut elsewhere = app_driver(&me, 'b', Some(g2), false);
    elsewhere["daemon"] = json!("e".repeat(32));
    assert_eq!(seat_refusal(app_claim(&f, &A, &name, &elsewhere)).1, "driver_seat_held", "another daemon's generation does not take");
    drop(holder);
    until_free(&f).await;
    let (_app, g3) = app_claim(&f, &A, &name, &app_driver(&me, 'b', None, false)).expect("a restarted app is a fresh claim");
    assert_eq!(g3, g2 + 1);
}

/// `specs/138a` AC-10, §2.1 item 4: `delphi app revoke` closes a connection holding the seat and the seat is free afterwards; taking
/// `control` away does the same.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_10_revoke_frees_the_seat() {
    let (f, _, name) = driving(Duration::ZERO, &["control"]).await;
    let (mut app, _) = app_claim(&f, &A, &name, &app_driver(f.daemon.instance(), 'a', None, false)).unwrap();
    f.console().call("app.revoke", json!({"name": name})).unwrap();
    assert!(closed(&mut app));
    until_free(&f).await;
    let other = f.pair(&B);
    f.console().call("app.grant", json!({"name": other, "grant": "control"})).unwrap();
    let (mut app, _) = app_claim(&f, &B, &other, &app_driver(f.daemon.instance(), 'b', None, false)).unwrap();
    f.console().call("app.grant", json!({"name": other, "grant": "control", "remove": true})).unwrap();
    assert!(closed(&mut app));
    until_free(&f).await;
    console_claim(&f, 'c', false).expect("the seat is free for a console");
}

/// `specs/138a` AC-10, 136-A1 F2 for the app: a turn stalled between its generation check and its write while a console takes the seat
/// either commits before the take (which waits for it) or is refused after it; it never commits under the console's generation. 100 runs.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_10_app_submit_fenced_across_take() {
    let (f, ext, name) = driving(Duration::from_millis(20), &["control"]).await;
    for run in 0..100u64 {
        ext.acts.lock().unwrap().clear();
        let (tx, rx) = std::sync::mpsc::channel();
        *ext.entered.lock().unwrap() = Some(tx);
        let (mut a, g1) = app_claim(&f, &A, &name, &app_driver(f.daemon.instance(), 'a', None, false)).unwrap();
        let commit = std::thread::spawn(move || a.call("app.task_submit", turn()));
        let stalled = run % 2 == 0;
        if stalled {
            rx.recv_timeout(Duration::from_secs(5)).expect("the turn reached its stall");
        } else {
            std::thread::sleep(Duration::from_micros(run * 37 % 3000));
        }
        let (sock, token) = (f.sock.clone(), f.daemon.console_token().to_string());
        let (console, g2) = std::thread::spawn(move || console_claim_at(&sock, &token, 'c', true)).join().unwrap().unwrap();
        let r = commit.join().unwrap();
        let acts = ext.acts.lock().unwrap().clone();
        assert!(acts.iter().all(|(_, g)| *g == g1), "run {run}: a turn committed under the console's generation {g2}: {acts:?}");
        match r {
            Ok(_) => assert_eq!(acts, vec![("app.task_submit".to_string(), g1)], "run {run}"),
            Err(ClientError::Rpc { code: c, .. }) => assert_eq!((c, acts.len()), (code::DRIVER_SEAT_LOST, 0), "run {run}"),
            Err(_) => assert!(acts.is_empty(), "run {run}: closed before it was read, and never committed"),
        }
        if stalled {
            assert_eq!(acts.len(), 1, "run {run}: a turn already past its check finishes first, and the take waits for it");
        }
        assert_eq!(f.daemon.seat_generation(), g2);
        drop(console);
        until_free(&f).await;
    }
}

/// `specs/138a` AC-12: with both grants, with and without the seat, the app socket refuses every console method that changes the
/// workspace or the keys: none reaches the engine, which would answer any of them.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_12_the_seat_and_both_grants_reach_no_console_method() {
    let (f, ext, name) = driving(Duration::ZERO, &["answer", "control"]).await;
    let mut methods = vec!["ratify.apply", "settings.set", "budget.set", "permissions.set", "mission.rewind", "approval.resolve", "task.submit", "auth.issue", "daemon.shutdown"];
    methods.extend(delphi_core::server::APP_ADMIN_METHODS);
    let mut reader = f.session(&A, &name);
    let (mut driver, _) = app_claim(&f, &A, &name, &app_driver(f.daemon.instance(), 'a', None, false)).unwrap();
    for (who, c) in [("without the seat", &mut reader), ("with the seat", &mut driver)] {
        for m in &methods {
            let r = c.call(m, json!({"name": name, "grant": "control", "target": "orchestrator", "prompt": "x"}));
            assert!(matches!(rpc_code(r), Some(code::FORBIDDEN | code::METHOD_NOT_FOUND)), "{m} {who}");
        }
        assert_eq!(c.call("session.ping", json!({})).unwrap(), json!("pong"), "{who}");
    }
    assert!(ext.calls.lock().unwrap().is_empty() && ext.acts.lock().unwrap().is_empty(), "no console method reached the engine");
    assert!(f.daemon.seat_held().await);
    assert_eq!(f.keys()[0].grants, ["read", "request", "answer", "control"], "no grant changed");
}

/// `specs/138a` AC-10, red-team P2 on D1: a revoke, or `control` taken away, while an `app.task_submit` is committing ends the session,
/// but the turn's fence goes with the work: the seat is freed, and a console's take gets the next generation, only once the turn has
/// committed, so the turn never commits under that generation or later.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_10_a_revoke_during_a_submit_keeps_the_fence() {
    for revoke in [true, false] {
        let (f, ext, name) = driving(Duration::from_millis(300), &["control"]).await;
        let (tx, rx) = std::sync::mpsc::channel();
        *ext.entered.lock().unwrap() = Some(tx);
        let (mut s, _lines, generation) = raw_app_claim(&f, &name, &app_driver(f.daemon.instance(), 'a', None, false));
        writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 2, "method": "app.task_submit", "params": turn()})).unwrap();
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        if revoke {
            f.console().call("app.revoke", json!({"name": name})).unwrap();
        } else {
            f.console().call("app.grant", json!({"name": name, "grant": "control", "remove": true})).unwrap();
        }
        let (sock, token) = (f.sock.clone(), f.daemon.console_token().to_string());
        let (_console, g) = tokio::task::spawn_blocking(move || console_claim_at(&sock, &token, 'c', true)).await.unwrap().unwrap();
        assert_eq!(g, generation + 1, "revoke {revoke}");
        assert_eq!(*ext.acts.lock().unwrap(), [("app.task_submit".to_string(), generation)], "revoke {revoke}: the turn committed under its own generation, before the take");
    }
}

/// An engine stand-in that answers every ordinary call with the method's name and records it.
struct Reads {
    called: Arc<Mutex<Vec<String>>>,
}

impl delphi_core::server::Extension for Reads {
    fn call(&self, method: &str, _params: Value, _ctx: delphi_core::server::CallContext) -> delphi_core::server::RpcFuture {
        self.called.lock().unwrap().push(method.to_string());
        let m = method.to_string();
        Box::pin(async move { Some(Ok(json!({"read": m}))) })
    }
}

/// `specs/138b` AC-6 and AC-1 (P1's rows): every method under `private` is refused to a key without it, even one holding `read`, `answer`
/// and `control`, before the engine hears of it; given `private` with `delphi app grant`, the same connection reads at its next call, and
/// with the grant taken away it is refused again. `app.owed_list` is `read`'s. No other socket reaches the app's own reads.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_6_every_private_method_needs_private() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let called = Arc::new(Mutex::new(Vec::new()));
    f.daemon.set_extension(Arc::new(Reads { called: called.clone() }));
    let name = f.pair(&A);
    let mut con = f.console();
    for g in ["answer", "control"] {
        con.call("app.grant", json!({"name": name, "grant": g})).unwrap();
    }
    let mut s = f.session(&A, &name);
    assert_eq!(s.call("app.owed_list", json!({})).unwrap()["read"], "app.owed_list", "`read` lists what is owed");
    for m in delphi_core::app_keys::PRIVATE_METHODS {
        match s.call(m, json!({})) {
            Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("`private` grant"), "{m}: {message}"),
            other => panic!("{m} needs `private`, got {other:?}"),
        }
    }
    assert_eq!(called.lock().unwrap().clone(), ["app.owed_list"], "no refused read reached the engine");
    // `specs/138b` P2 (red-team read of #1068): a decision's body by name, refused FORBIDDEN to a key without `private`.
    assert_eq!(rpc_code(s.call("app.decision_get", json!({"id": "raised:rd_001"}))), Some(code::FORBIDDEN));
    // Given at a terminal: the same connection reads at its next call.
    assert_eq!(con.call("app.grant", json!({"name": name, "grant": "private"})).unwrap()["changed"], true);
    for m in delphi_core::app_keys::PRIVATE_METHODS {
        assert_eq!(s.call(m, json!({})).unwrap()["read"], m);
    }
    // Taken away between two calls on one open connection: the open session ends with it, and a new one is refused.
    con.call("app.grant", json!({"name": name, "grant": "private", "remove": true})).unwrap();
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    assert!(s.call("app.notes_get", json!({})).is_err(), "the second call after the grant was taken away is refused");
    let mut again = f.session(&A, &name);
    assert_eq!(rpc_code(again.call("history.view", json!({}))), Some(code::FORBIDDEN));
    assert_eq!(called.lock().unwrap().len(), 1 + delphi_core::app_keys::PRIVATE_METHODS.len(), "the refused calls did not reach the engine");
    // The key never held `private` by pairing: carrier off here, and no ticket was asked with a yes.
    assert!(!f.keys()[0].grants.contains(&"private".to_string()));
    // A ticket asked with `private: true` where the carrier does not guard the key gives a key without it.
    let t = con.call("auth.pair_ticket", json!({"private": true})).unwrap();
    assert_eq!(t["grants"], json!(["read", "request"]));
    assert_eq!(con.call("app.keys", json!({})).unwrap()["offers"], json!([]), "nothing is offered where the carrier is off");
}

/// `specs/138b` AC-9 (P4a): `app.export` holds the operator's prompts and the replies, so it is `private`'s: a key with `read`, `answer`
/// and `control` and no `private` is refused it before the engine hears of it; with `private` given it reads.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_9_export_is_refused_to_control_without_private() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let called = Arc::new(Mutex::new(Vec::new()));
    f.daemon.set_extension(Arc::new(Reads { called: called.clone() }));
    let name = f.pair(&A);
    let mut con = f.console();
    for g in ["answer", "control"] {
        con.call("app.grant", json!({"name": name, "grant": g})).unwrap();
    }
    let mut s = f.session(&A, &name);
    assert_eq!(rpc_code(s.call("app.export", json!({"scope": "mission"}))), Some(code::FORBIDDEN));
    assert!(called.lock().unwrap().is_empty(), "the refused export did not reach the engine");
    con.call("app.grant", json!({"name": name, "grant": "private"})).unwrap();
    assert_eq!(s.call("app.export", json!({"scope": "mission"})).unwrap()["read"], "app.export");
}

/// `specs/138b` OD-4 (second red-team read of #1049): a ticket asked with `private: true` gives `private` only when the carrier guards the
/// key both when the ticket is made and when it is redeemed. Made while off and redeemed after it turned on: no `private`. Made while on
/// and redeemed after it turned off: no `private`. On at both: `private`.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_private_needs_the_carrier_at_mint_and_at_redeem() {
    let f = start(TtyPolicy::Disabled, |_| {}).await;
    let on = Arc::new(std::sync::atomic::AtomicBool::new(false));
    f.daemon.set_extension(Arc::new(Carrier(on.clone())));
    let redeem = |seed: &[u8; 32], mint_on: bool, redeem_on: bool| {
        on.store(mint_on, std::sync::atomic::Ordering::SeqCst);
        let t = f.console().call("auth.pair_ticket", json!({"private": true})).unwrap();
        on.store(redeem_on, std::sync::atomic::Ordering::SeqCst);
        let mut k = f.knock().unwrap();
        let r = k.pair(seed, t["ticket"].as_str().unwrap()).unwrap();
        r["grants"].as_array().unwrap().iter().any(|g| g == "private")
    };
    assert!(!redeem(&[41u8; 32], false, true), "minted while the carrier was off");
    assert!(!redeem(&[42u8; 32], true, false), "redeemed after the carrier turned off");
    assert!(redeem(&[43u8; 32], true, true), "on at both");
}

/// `specs/138b` AC-2 (P2's seat methods): for each, an act in flight when a console takes the seat commits before the take (which waits
/// for it), and the next one on the same connection is refused `driver_seat_lost` and never reaches the engine. For `app.digest_review`
/// accepting an acquisition, the engine's capture starts inside the act, so a refused act starts none.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_2_a_take_between_call_and_commit_fails_each_seat_method() {
    let calls = [
        ("app.council_start", "control", json!({"proposition": "Ship the table?"})),
        ("app.council_follow", "control", json!({"option": 1})),
        ("app.digest_review", "review", json!({"id": "digest:acq-1", "choice_id": "accept", "payload_blake3": "0".repeat(64)})),
        // `specs/138b` P3: resuming a host handoff, a new session and reopening a mission.
        ("app.handoff_resume", "control", json!({"handoff_id": "ho_host_abcdef0123456789", "payload_blake3": "0".repeat(64)})),
        ("app.session_new", "control", json!({"payload_blake3": "0".repeat(64)})),
        ("app.mission_open", "control", json!({"mission_id": "m-earlier", "payload_blake3": "0".repeat(64)})),
        // `specs/138b` P6: resuming the tasks a restart left. Seat routing only (the server's fence, against a stub engine); what the
        // engine does with a resume, the hash, the ids and the refusals, is tested in `delphi-engine/src/app_restart.rs`.
        ("app.recovery_resume", "control", json!({"payload_blake3": "0".repeat(64), "task_ids": ["t_0001"]})),
        // `specs/138b` §18.2 P9: every form of a research question and a continue (the engine's own checks are in `app_requests.rs`).
        ("app.research_ask", "request", json!({"question": "why do tides lag?"})),
        ("app.research_ask", "request", json!({"question": "and in winter?", "follows": "tides-0123abcd"})),
        ("app.research_continue", "request", json!({"topic_id": "tides-0123abcd", "section": "why", "note": "more"})),
    ];
    for (method, grant, params) in calls {
        let (f, ext, name) = driving(Duration::from_millis(300), &["control", grant]).await;
        let (tx, rx) = std::sync::mpsc::channel();
        *ext.entered.lock().unwrap() = Some(tx);
        let (mut s, lines, generation) = raw_app_claim(&f, &name, &app_driver(f.daemon.instance(), 'a', None, false));
        writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 2, "method": method, "params": params})).unwrap();
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let (sock, token) = (f.sock.clone(), f.daemon.console_token().to_string());
        let take = std::thread::spawn(move || console_claim_at(&sock, &token, 'c', true));
        std::thread::sleep(Duration::from_millis(50));
        writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 3, "method": method, "params": params})).unwrap();
        let answers: Vec<Value> = lines.map_while(Result::ok).map(|l| serde_json::from_str(&l).unwrap()).collect();
        assert_eq!((answers[0]["id"].as_u64(), answers[0]["result"]["committed"].as_str()), (Some(2), Some(method)), "{method}: the act in flight committed before the take: {answers:?}");
        assert_eq!((answers[1]["id"].as_u64(), answers[1]["error"]["data"]["reason"].as_str()), (Some(3), Some("driver_seat_lost")), "{method}: {answers:?}");
        let (_console, g) = take.join().unwrap().unwrap();
        assert_eq!(g, generation + 1);
        assert_eq!(*ext.acts.lock().unwrap(), [(method.to_string(), generation)], "{method}: the queued act never reached the engine");
    }
}

/// `specs/138b` AC-7 and AC-2 (the server's half): `app.digest_review` needs `review` and the seat; `app.digest_answer` and
/// `app.decision_resolve` need `answer` and no seat; the Councils need `control` and the seat. Each refusal is the server's, before the
/// engine hears of it.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_7_digest_review_needs_review_and_the_seat() {
    let (f, ext, name) = driving(Duration::ZERO, &["answer", "control"]).await;
    let review = json!({"id": "digest:acq-1", "choice_id": "accept", "payload_blake3": "0".repeat(64)});
    let mut s = f.session(&A, &name);
    match s.call("app.digest_review", review.clone()) {
        Err(ClientError::Rpc { code: c, message, .. }) => assert!(c == code::FORBIDDEN && message.contains("`review` grant"), "{message}"),
        other => panic!("`review` is needed: {other:?}"),
    }
    f.console().call("app.grant", json!({"name": name, "grant": "review"})).unwrap();
    assert_eq!(seat_refusal(s.call("app.digest_review", review.clone())).1, "driver_seat_required");
    // `specs/138b` P3's acts need the seat too.
    // `specs/138b` P6, seat routing only (which methods the server refuses without the seat; the stub engine records what reached it):
    // Resume after a restart starts work, so it needs the seat too. The acts themselves are tested in `delphi-engine/src/app_restart.rs`.
    for m in ["app.council_start", "app.council_follow", "app.handoff_resume", "app.session_new", "app.mission_open", "app.recovery_resume"] {
        assert_eq!(seat_refusal(s.call(m, json!({}))).1, "driver_seat_required", "{m}");
    }
    // Seat routing: the answers need no seat; nor does "Leave paused", which starts nothing (`specs/138b` §3). The stub commits any
    // parameters; the engine's own check of the pause's mission is in `app_restart.rs`.
    for m in ["app.digest_answer", "app.decision_resolve", "app.recovery_pause"] {
        assert_eq!(s.call(m, json!({})).unwrap()["committed"], m);
    }
    // `specs/138b` §18.2 P9: a research question in every form, and a continue, start a run: each needs the seat. A cancel needs none.
    for (m, p) in [("app.research_ask", json!({"question": "why?"})), ("app.research_ask", json!({"question": "why?", "follows": "tides-0123abcd"})), ("app.research_continue", json!({"topic_id": "tides-0123abcd"}))] {
        assert_eq!(seat_refusal(s.call(m, p.clone())).1, "driver_seat_required", "{m} {p}");
    }
    assert_eq!(s.call("app.research_cancel", json!({"run_id": "r-c1a2b-0"})).unwrap()["committed"], "app.research_cancel", "a stop needs no seat");
    assert_eq!(ext.acts.lock().unwrap().iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(), ["app.digest_answer", "app.decision_resolve", "app.recovery_pause", "app.research_cancel"], "nothing refused reached the engine");
    let (mut app, _) = app_claim(&f, &A, &name, &app_driver(f.daemon.instance(), 'a', None, false)).unwrap();
    assert_eq!(app.call("app.digest_review", review).unwrap()["committed"], "app.digest_review");
    // Taken away between two calls on the seat's connection: the session ends and the second is refused.
    f.console().call("app.grant", json!({"name": name, "grant": "review", "remove": true})).unwrap();
    assert!(app.call("app.digest_review", json!({})).is_err());
    assert_eq!(ext.acts.lock().unwrap().len(), 5);
}
