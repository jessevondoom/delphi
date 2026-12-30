//! A small blocking client for the daemon protocol (used by the CLI and the tests).

use crate::proto::{Response, Scope, PROTOCOL_MAJOR};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

pub struct Client {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next_id: u64,
    /// Notifications that arrived while waiting for a response.
    pending: VecDeque<Value>,
    /// Set once the connection is found closed (a read of nothing, or a failed read or write).
    closed: bool,
}

#[derive(Debug)]
pub enum ClientError {
    Io(io::Error),
    /// The daemon answered with a JSON-RPC error.
    Rpc {
        code: i64,
        message: String,
        data: Option<Value>,
    },
    /// The daemon closed the connection (no token, wrong token, or refused).
    Closed,
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::Io(e) => write!(f, "{}", e),
            ClientError::Rpc { code, message, .. } => {
                write!(f, "daemon error {}: {}", code, message)
            }
            ClientError::Closed => write!(f, "the daemon closed the connection"),
        }
    }
}

impl std::error::Error for ClientError {}

impl From<io::Error> for ClientError {
    fn from(e: io::Error) -> Self {
        ClientError::Io(e)
    }
}

impl Client {
    pub fn from_stream(stream: UnixStream) -> io::Result<Client> {
        Ok(Client { reader: BufReader::new(stream.try_clone()?), writer: stream, next_id: 1, pending: VecDeque::new(), closed: false })
    }

    pub fn connect(path: &std::path::Path) -> io::Result<Client> {
        Client::from_stream(UnixStream::connect(path)?)
    }

    /// Has this connection been found closed? A console reconnects then, and never resends what it sent before (`specs/136` 136-A1 F5).
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn set_read_timeout(&self, t: Option<Duration>) -> io::Result<()> {
        self.writer.set_read_timeout(t)
    }

    fn send(&mut self, method: &str, params: Value) -> io::Result<u64> {
        let id = self.next_id;
        self.next_id += 1;
        let mut line = serde_json::to_string(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).map_err(io::Error::other)?;
        line.push('\n');
        self.writer.write_all(line.as_bytes()).inspect_err(|_| self.closed = true)?;
        Ok(id)
    }

    fn read_value(&mut self) -> Result<Value, ClientError> {
        let mut line = String::new();
        let n = self.reader.read_line(&mut line);
        if !matches!(n, Ok(1..)) && !matches!(&n, Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)) {
            self.closed = true;
        }
        if n? == 0 {
            return Err(ClientError::Closed);
        }
        serde_json::from_str(&line).map_err(|e| ClientError::Io(io::Error::new(io::ErrorKind::InvalidData, e)))
    }

    /// Call a method and wait for its response; notifications that arrive meanwhile are kept.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, ClientError> {
        let id = self.send(method, params)?;
        self.read_response(id)
    }

    /// The write step of [`Client::call`] on its own (`specs/154` §3.1): the request line for `method`. A write that fails may still have
    /// delivered part or all of the line. Its id is what [`Client::read_response`] waits for. A caller that must know whether a request
    /// may have reached the daemon treats every failure from here on as "maybe sent".
    pub fn send_request(&mut self, method: &str, params: Value) -> Result<u64, ClientError> {
        Ok(self.send(method, params)?)
    }

    /// The read step of [`Client::call`] on its own: wait for the response to the request `id`; notifications that arrive meanwhile are kept.
    pub fn read_response(&mut self, id: u64) -> Result<Value, ClientError> {
        loop {
            let v = self.read_value()?;
            if v.get("id").is_none() {
                self.pending.push_back(v);
                continue;
            }
            let resp: Response = serde_json::from_value(v).map_err(|e| ClientError::Io(io::Error::new(io::ErrorKind::InvalidData, e)))?;
            if resp.id != json!(id) {
                continue;
            }
            return match resp.error {
                Some(e) => Err(ClientError::Rpc { code: e.code, message: e.message, data: e.data }),
                None => Ok(resp.result.unwrap_or(Value::Null)),
            };
        }
    }

    /// The next server-pushed notification (`event`, `delta.frame`, `resync_required`).
    pub fn next_notification(&mut self) -> Result<Value, ClientError> {
        if let Some(n) = self.pending.pop_front() {
            return Ok(n);
        }
        loop {
            let v = self.read_value()?;
            if v.get("id").is_none() {
                return Ok(v);
            }
        }
    }

    /// Authenticate with a token. A protocol-major mismatch comes back as an `Rpc` error whose
    /// `data.hint` says how to recover.
    pub fn hello(&mut self, token: &str) -> Result<Value, ClientError> {
        self.hello_as(token, PROTOCOL_MAJOR)
    }

    /// `hello` with a claim on the driver seat (`specs/136` §3.2 item 2) when `driver` is given, a plain `hello` otherwise.
    pub fn hello_driving(&mut self, token: &str, driver: Option<&Value>) -> Result<Value, ClientError> {
        match driver {
            Some(d) => self.call("hello", json!({"protocol_version": PROTOCOL_MAJOR, "binary_version": env!("CARGO_PKG_VERSION"), "token": token, "driver": d})),
            None => self.hello(token),
        }
    }

    pub fn hello_as(&mut self, token: &str, protocol_major: u32) -> Result<Value, ClientError> {
        self.call("hello", json!({"protocol_version": protocol_major, "binary_version": env!("CARGO_PKG_VERSION"), "token": token}))
    }

    /// The starter's hello (`specs/137` §4.2 item 4): the attempt secret instead of a token. The answer carries the console token.
    pub fn hello_attempt(&mut self, secret: &str) -> Result<Value, ClientError> {
        self.hello_attempt_driving(secret, None)
    }

    /// [`Client::hello_attempt`] carrying the console's claim on the driver seat (`specs/136` §3.2 item 1), as [`Client::hello_driving`]
    /// does for a token.
    pub fn hello_attempt_driving(&mut self, secret: &str, driver: Option<&Value>) -> Result<Value, ClientError> {
        let mut p = json!({"protocol_version": PROTOCOL_MAJOR, "binary_version": env!("CARGO_PKG_VERSION"), "attempt_secret": secret});
        if let Some(d) = driver {
            p["driver"] = d.clone();
        }
        self.call("hello", p)
    }

    /// The scope-less readiness check: the daemon's start attempt id and pid, and no authority.
    pub fn ping(&mut self) -> Result<Value, ClientError> {
        self.call("ping", json!({}))
    }

    /// Ask for a token as an interactive client (`specs/005` §2.1 TTY challenge).
    pub fn issue_token(&mut self, scope: Scope) -> Result<String, ClientError> {
        let r = self.call("auth.issue", json!({"scope": scope.as_str()}))?;
        r["token"].as_str().map(String::from).ok_or(ClientError::Closed)
    }
}
