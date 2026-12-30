//! `delphi mcp`: the stdio MCP server (HOST-2, HOST-6, ARCH-6). Newline-delimited JSON-RPC 2.0 on stdin and stdout. Four tools,
//! each a thin caller of the plain command of that name, returning its output unchanged. The host starts the server and owns its lifetime;
//! it keeps nothing a restart would lose.
//!
//! An `ask` call stays open until its read ends (READ-2). It runs on a thread, one read at a time so that two calls cannot both pass the
//! read cap, and the other tools are answered meanwhile. When the host cancels the call or closes stdin, the read is stopped, its receipt
//! says `cancelled`, and no answer is sent.

use crate::cli;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

pub const PROTOCOL: &str = "2025-06-18";
pub const TOOL_NAMES: [&str; 4] = ["check", "capture", "library_search", "ask"];

pub fn tools() -> Value {
    json!([
        {"name": "check", "description": "Run `delphi check <file>`: the deterministic checks (citation resolves, quote found, numbers agree, page rules), or with `answer` the pointer and quote check of an answer. No model, no network.",
         "inputSchema": {"type": "object", "properties": {"file": {"type": "string", "description": "The page, library file or answer file"}, "answer": {"type": "boolean"}, "strict": {"type": "boolean", "description": "Add notes for whoever validates the work: numbers far from their words, rounded ones with the exact figure, statements with no quote"}}, "required": ["file"]}},
        {"name": "capture", "description": "Give the page's https address to the guarded fetcher. A file saved by a guarded raw-fetch tool may instead be captured with its address.",
         "inputSchema": {"type": "object", "properties": {"file": {"type": "string", "description": "The page's https address, or a file saved by a guarded raw-fetch tool"}, "address": {"type": "string"}}, "required": ["file"]}},
        {"name": "library_search", "description": "Run `delphi library search <words>`: plain text search over library files, with each hit's project, origin, computed check mark or source citability, and any superseding claim.",
         "inputSchema": {"type": "object", "properties": {"query": {"type": "string"}, "project": {"type": "string", "description": "Limit search to one project, by id or name"}}, "required": ["query"]}},
        {"name": "ask", "description": "Run `delphi ask --family <family> [--final] <work>`: one read of a file by a model of another family than its author's. The carrier named in the config file is given the file and the captured text of the sources it cites. With `final`, it lists cited claims, asks for a final check and files the answer as a reply. The call returns when the read ends, which can take minutes (the carrier's time limit, 15 minutes unless set), with the paths of the findings and the receipt. A third read of the same text is refused. Findings are data and approve nothing.",
         "inputSchema": {"type": "object", "properties": {"family": {"type": "string", "description": "The other model family, as the config file names it"}, "work": {"type": "string", "description": "The file to read, best as an absolute path"}, "final": {"type": "boolean", "description": "Make this read a final check: list cited claims, ask for a verdict on each and Ready to send, and file the answer as a reply"}}, "required": ["family", "work"]}}
    ])
}

/// The command line a tool call stands for, or a refusal.
pub fn argv_for(name: &str, args: &Value) -> Result<Vec<String>, String> {
    // A tool argument is data, never an option: one that starts with `-` could be read as `--library`, `--home` and the like.
    let s = |k: &str| -> Result<Option<String>, String> {
        match args[k].as_str() {
            Some(v) if v.trim_start().starts_with('-') => Err(format!("`{}` may not start with `-`", k)),
            v => Ok(v.map(String::from)),
        }
    };
    let mut argv: Vec<String> = Vec::new();
    match name {
        "check" => {
            argv.push("check".into());
            argv.push(s("file")?.ok_or("check needs `file`")?);
            if args["answer"].as_bool() == Some(true) {
                argv.push("--answer".into());
            }
            if args["strict"].as_bool() == Some(true) {
                argv.push("--strict".into());
            }
        }
        "capture" => {
            argv.push("capture".into());
            argv.push(s("file")?.ok_or("capture needs `file`")?);
            if let Some(a) = s("address")? {
                argv.extend(["--address".into(), a]);
            }
        }
        "library_search" => {
            argv.extend(["library".into(), "search".into()]);
            let q = s("query")?.ok_or("library_search needs `query`")?;
            if let Some(w) = q.split_whitespace().find(|w| w.starts_with('-')) {
                return Err(format!("a query word may not start with `-`: {}", w));
            }
            argv.extend(q.split_whitespace().map(String::from));
            if let Some(p) = s("project")? {
                argv.extend(["--project".into(), p]);
            }
        }
        "ask" => {
            argv.extend(["ask".into(), "--family".into(), s("family")?.ok_or("ask needs `family`")?]);
            match args.get("final") {
                None | Some(Value::Null) | Some(Value::Bool(false)) => {}
                Some(Value::Bool(true)) => argv.push("--final".into()),
                Some(_) => return Err("`final` must be true or false".into()),
            }
            argv.push(s("work")?.ok_or("ask needs `work`, a file")?);
            if args["security_shaped"].as_bool() == Some(true) {
                return Err("`security_shaped` was removed: every piece of work gets at most two reads (READ-7, GOV-7); call ask without it".into());
            }
        }
        other => return Err(format!("no tool `{}`", other)),
    }
    Ok(argv)
}

/// One request, one response (`None` for a notification).
pub fn handle(req: &Value) -> Option<Value> {
    handle_until(req, &Arc::default())
}

fn handle_until(req: &Value, stop: &Arc<AtomicBool>) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req["method"].as_str().unwrap_or("");
    let result = match method {
        "initialize" => Ok(json!({"protocolVersion": req["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL), "capabilities": {"tools": {}}, "serverInfo": {"name": "delphi", "version": env!("CARGO_PKG_VERSION")}})),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("");
            let args = &req["params"]["arguments"];
            Ok(match argv_for(name, args) {
                Ok(argv) => {
                    let (out, err, code) = cli::run_until(&argv, stop);
                    json!({"content": [{"type": "text", "text": format!("{}{}", out, err)}], "isError": code != 0})
                },
                Err(why) => {
                    json!({"content": [{"type": "text", "text": format!("verdict: error: {}\nnext: answer without it\n", why)}], "isError": true})
                }
            })
        }
        m if m.starts_with("notifications/") => return None,
        _ => Err(json!({"code": -32601, "message": format!("method not found: {}", method)})),
    };
    let id = id?;
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
    })
}

/// An `ask` call in flight.
struct Read {
    id: Value,
    stop: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

/// Whether a request starts a read: an `ask` call whose arguments are accepted. A refused one is answered at once.
fn starts_read(req: &Value) -> bool {
    req["method"] == "tools/call" && req["params"]["name"] == "ask" && req.get("id").is_some() && argv_for("ask", &req["params"]["arguments"]).is_ok()
}

fn answer(resp: &Value) -> std::io::Result<()> {
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{}", resp).and_then(|_| stdout.flush())
}

/// Serve until stdin closes.
pub fn serve() -> i32 {
    let turn = Arc::new(Mutex::new(()));
    let mut reads: Vec<Read> = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(&line) {
            Ok(req) if starts_read(&req) => {
                reads.retain(|r| !r.thread.is_finished());
                let (id, stop, turn) = (req["id"].clone(), Arc::new(AtomicBool::new(false)), turn.clone());
                let given_up = stop.clone();
                let thread = std::thread::spawn(move || {
                    let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
                    if given_up.load(Ordering::Relaxed) {
                        return;
                    }
                    let resp = handle_until(&req, &given_up);
                    if let (Some(r), false) = (resp, given_up.load(Ordering::Relaxed)) {
                        let _ = answer(&r);
                    }
                });
                reads.push(Read { id, stop, thread });
                None
            }
            Ok(req) => {
                if req["method"] == "notifications/cancelled" {
                    reads.iter().filter(|r| r.id == req["params"]["requestId"]).for_each(|r| r.stop.store(true, Ordering::Relaxed));
                }
                handle(&req)
            }
            Err(e) => Some(json!({"jsonrpc": "2.0", "id": Value::Null, "error": {"code": -32700, "message": format!("parse error: {}", e)}})),
        };
        if resp.is_some_and(|r| answer(&r).is_err()) {
            break;
        }
    }
    // The host has closed the server: nothing it started stays behind (ARCH-1, READ-2).
    reads.iter().for_each(|r| r.stop.store(true, Ordering::Relaxed));
    for r in reads {
        let _ = r.thread.join();
    }
    0
}
