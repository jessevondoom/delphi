//! A fake daemon peer on a Unix socket, for the tests of the host link's failure stages (`specs/154` D1, A1). Test-only.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{Arc, Mutex};

/// What a fake daemon saw: one entry per connection, holding the bytes of the method request it read (empty when none came).
#[derive(Clone, Default)]
pub(crate) struct Seen(pub(crate) Arc<Mutex<Vec<Vec<u8>>>>);

impl Seen {
    pub(crate) fn connections(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    /// Connections on which any byte of the method request arrived.
    pub(crate) fn requests(&self) -> usize {
        self.0.lock().unwrap().iter().filter(|b| !b.is_empty()).count()
    }
}

/// A fake daemon peer on a socket of its own: it accepts connections one after another, records each, and hands the stream to
/// `behave` with the connection's index (0 first).
pub(crate) fn fake_peer(behave: impl Fn(usize, BufReader<UnixStream>, UnixStream, &mut Vec<u8>) + Send + 'static) -> (tempfile::TempDir, PathBuf, Seen) {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("h.sock");
    let l = UnixListener::bind(&sock).unwrap();
    let seen = Seen::default();
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for (i, conn) in l.incoming().enumerate() {
            let Ok(w) = conn else { return };
            let r = BufReader::new(w.try_clone().unwrap());
            let mut got = Vec::new();
            behave(i, r, w, &mut got);
            s2.0.lock().unwrap().push(got);
        }
    });
    (dir, sock, seen)
}

/// Read one request line and answer it with `result`.
pub(crate) fn answer(r: &mut BufReader<UnixStream>, w: &mut UnixStream, result: Value) -> bool {
    let mut line = String::new();
    if r.read_line(&mut line).unwrap_or(0) == 0 {
        return false;
    }
    let id = serde_json::from_str::<Value>(&line).map(|v| v["id"].clone()).unwrap_or(Value::Null);
    writeln!(w, "{}", json!({"jsonrpc": "2.0", "id": id, "result": result})).is_ok()
}

/// Answer `auth.issue` and `hello` as the daemon does.
pub(crate) fn handshake(r: &mut BufReader<UnixStream>, w: &mut UnixStream) -> bool {
    answer(r, w, json!({"token": "t"})) && answer(r, w, json!({"ok": true}))
}

/// The JSON line of an answer, checked for the fields every failure carries (`specs/154` §3.2).
pub(crate) fn json_line(e: &str, word: &str, sent: &str) -> Value {
    let (line1, rest) = e.split_once('\n').unwrap_or_else(|| panic!("two lines: {e}"));
    assert!(line1.starts_with(word), "{e}");
    assert!(!rest.contains('\n'), "exactly two lines: {e}");
    let v: Value = serde_json::from_str(rest).unwrap_or_else(|_| panic!("line 2 is JSON: {e}"));
    assert_eq!((v["error"].as_str(), v["sent"].as_str(), v["run_by"].as_str(), v["starts_daemon"].as_bool()), (Some(word), Some(sent), Some("operator"), Some(false)), "{e}");
    assert!(v["text"].as_str().is_some_and(|t| !t.is_empty()) && v["next"].as_str().is_some_and(|t| !t.is_empty()), "{e}");
    assert!(!e.contains("os error"), "the raw error never reaches the host: {e}");
    v
}
