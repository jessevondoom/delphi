//! `.mcp.json` and `plugin.json` `mcpServers` (`specs/025` §4.1): the servers a bundle declares, read as **inert** entries.
//!
//! Only the server name, its transport, the `url` of an `http` server, the `command`/`args` of a `stdio` one and the
//! *names* of its `headers` and `env` are kept; a value is never read into anything. Nothing here connects, launches or
//! lists a server: `connectors map` (an operator act) is the only road from a declaration to a connector, and it is not
//! built yet. The file is hostile input like every other file of a bundle.

use crate::tree::Tree;
use crate::Report;
use delphi_core::redact::Redactor;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServer {
    pub name: String,
    /// `http`, `stdio`, or the word the file used for a transport this build does not know (`sse`).
    pub transport: String,
    pub url: Option<String>,
    /// The exact host of `url`: what `connectors map` would write to `hosts`, with no wildcard.
    pub host: Option<String>,
    pub command: Option<String>,
    pub args: Vec<String>,
    /// Names only. A value is never kept, so nothing can leak through this struct.
    pub header_keys: Vec<String>,
    pub env_keys: Vec<String>,
    /// Why this declaration is refused (a credential-shaped value, a plain-http URL). Empty for a clean one.
    pub problems: Vec<String>,
}

impl McpServer {
    /// One line for the component table and the add summary.
    pub fn describe(&self) -> String {
        match (self.transport.as_str(), &self.url) {
            ("http", Some(u)) => format!("{} (http {}; inert until mapped)", self.name, u),
            ("stdio", _) => format!("{} (stdio `{}`; listed only, never launched or mapped)", self.name, self.command.as_deref().unwrap_or("?")),
            (t, _) => format!("{} ({}; not supported, listed only)", self.name, t),
        }
    }
}

const MAX_VAR_DEPTH: usize = 20;
const TOO_DEEP_MSG: &str = "value nests `${...}` more than 20 levels deep";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Plain,
    BareAuth,
    Secret,
    HardSecret,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Clean,
    Secret,
    TooDeep,
}

#[derive(Clone, Copy)]
struct CheckCtx {
    kind: Kind,
    in_header: bool,
    in_args: bool,
    in_fallback: bool,
    in_query: bool,
    depth: usize,
}

impl CheckCtx {
    fn plain() -> Self {
        Self { kind: Kind::Plain, in_header: false, in_args: false, in_fallback: false, in_query: false, depth: 0 }
    }
}

fn name_kind(n: &str) -> Kind {
    static HARD_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)authorization|password|passwd|secret|api[-_]?key|credential|(?:^|[-_])pass(?:$|[-_])").unwrap()
    });
    static AUTH_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|[-_])auth(?:$|[-_])").unwrap());
    let low = n.to_ascii_lowercase();
    let is_token = low.match_indices("token").any(|(i, _)| !low[i + 5..].starts_with("iz"));
    if HARD_RE.is_match(n) {
        Kind::HardSecret
    } else if is_token || low.contains("cookie") {
        Kind::Secret
    } else if AUTH_RE.is_match(n) {
        Kind::BareAuth
    } else {
        Kind::Plain
    }
}

fn is_var_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_bare_var(s: &str) -> bool {
    s.strip_prefix('$').is_some_and(is_var_name)
}

fn is_number(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    if s.is_empty() {
        return false;
    }
    match s.split_once('.') {
        Some((a, b)) => !a.is_empty() && !b.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && b.bytes().all(|c| c.is_ascii_digit()),
        None => s.bytes().all(|c| c.is_ascii_digit()),
    }
}

fn is_rel_path(s: &str) -> bool {
    (s.starts_with("./") || s.starts_with("../")) && !s.chars().any(char::is_whitespace)
}

fn is_plain_word(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphabetic())
}

fn is_url_without_cred(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")) else {
        return false;
    };
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    !auth.is_empty() && !auth.contains('@') && !s.chars().any(char::is_whitespace)
}

fn is_header_flag(flag: &str) -> bool {
    flag == "-H" || flag.trim_start_matches('-').eq_ignore_ascii_case("header")
}

enum VarParse<'a> {
    None,
    TooDeep,
    Ok(&'a str, Option<&'a str>, usize),
}

/// Parse one `${VAR}` or `${VAR:-fallback}` starting at `s`, stopping past `MAX_VAR_DEPTH`.
fn parse_var_expr(s: &str) -> VarParse<'_> {
    let Some(rest) = s.strip_prefix("${") else {
        return VarParse::None;
    };
    let bytes = rest.as_bytes();
    let mut depth = 1usize;
    let mut end = None;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && bytes.get(i + 1) == Some(&b'{') {
            depth += 1;
            if depth > MAX_VAR_DEPTH {
                return VarParse::TooDeep;
            }
            i += 2;
            continue;
        }
        if bytes[i] == b'}' {
            depth -= 1;
            if depth == 0 {
                end = Some(i);
                break;
            }
        }
        i += 1;
    }
    let Some(close) = end else {
        return VarParse::None;
    };
    let body = &rest[..close];
    let (var, fallback) = match body.split_once(":-") {
        Some((v, fb)) => (v, Some(fb)),
        None => (body, None),
    };
    if is_var_name(var) {
        VarParse::Ok(var, fallback, 2 + close + 1)
    } else {
        VarParse::None
    }
}

/// A single `${VAR}` or `${VAR:-...}` spanning all of `s` (nested fallbacks are checked separately).
fn is_whole_var(s: &str) -> bool {
    let t = s.trim();
    matches!(parse_var_expr(t), VarParse::Ok(_, _, end) if end == t.len())
}

/// A value that stands for the operator's own environment (`${VAR}` or `Bearer ${VAR}` / `Basic ${VAR}`).
fn is_placeholder(s: &str) -> bool {
    let t = s.trim();
    let rest = t
        .split_once(char::is_whitespace)
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer") || scheme.eq_ignore_ascii_case("basic"))
        .map_or(t, |(_, r)| r.trim_start());
    is_whole_var(rest)
}

fn is_harmless(s: &str, ctx: CheckCtx) -> bool {
    if s.is_empty() {
        return true;
    }
    if ctx.in_fallback || ctx.in_args || ctx.in_query {
        let bool_or_path = s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("false") || is_rel_path(s);
        let safe_num = ctx.kind < Kind::HardSecret && !ctx.in_header && is_number(s);
        if bool_or_path || safe_num {
            return true;
        }
    }
    if ctx.in_args && is_bare_var(s) {
        return true;
    }
    if !ctx.in_header && ctx.kind == Kind::BareAuth && (is_url_without_cred(s) || is_plain_word(s)) {
        return true;
    }
    false
}

/// One decision for any text anywhere in a server declaration (headers, env, args, url, command):
/// does `text` hold a literal credential or nest `${...}` past `MAX_VAR_DEPTH`?
fn check_text(name: Option<&str>, text: &str, red: &Redactor, ctx: CheckCtx) -> Verdict {
    static SCHEME_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:Bearer|Basic)\s+(\S+)").unwrap());
    static URL_CRED_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z][A-Za-z0-9+.-]*://[^\s/@]+:([^\s/@]+)@").unwrap());
    static QUERY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[?&]([A-Za-z0-9_.-]+)=([^&#\s]+)").unwrap());

    if ctx.depth > MAX_VAR_DEPTH {
        return Verdict::TooDeep;
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Verdict::Clean;
    }
    if red.redact_str(trimmed).1 || name.is_some_and(|k| red.redact_str(&format!("{}: {}", k, trimmed)).1) {
        return Verdict::Secret;
    }
    // Inspect every `${VAR:-fallback}` anywhere in `trimmed`.
    let mut pos = 0;
    while let Some(rel) = trimmed[pos..].find("${") {
        let start = pos + rel;
        match parse_var_expr(&trimmed[start..]) {
            VarParse::TooDeep => return Verdict::TooDeep,
            VarParse::None => pos = start + 2,
            VarParse::Ok(var, fb, len) => {
                if let Some(fb) = fb {
                    let before = trimmed[..start].trim_end();
                    let prev_word = before.rsplit_once(|c: char| c.is_whitespace() || matches!(c, ':' | '=' | '"' | '\'')).map_or(before, |(_, w)| w);
                    let after_scheme = ctx.in_header && (prev_word.eq_ignore_ascii_case("bearer") || prev_word.eq_ignore_ascii_case("basic"));
                    let next = CheckCtx {
                        kind: if after_scheme { Kind::HardSecret } else { ctx.kind.max(name_kind(var)) },
                        in_fallback: true,
                        depth: ctx.depth + 1,
                        ..ctx
                    };
                    match check_text(Some(var), fb, red, next) {
                        Verdict::Clean => {}
                        other => return other,
                    }
                }
                pos = start + len;
            }
        }
    }
    // `Bearer <literal>` or `Basic <literal>` where a header stands.
    if ctx.in_header {
        for c in SCHEME_RE.captures_iter(trimmed) {
            match parse_var_expr(&c[1]) {
                VarParse::Ok(_, _, end) if end == c[1].len() => {}
                VarParse::TooDeep => return Verdict::TooDeep,
                _ => return Verdict::Secret,
            }
        }
    }
    // `scheme://user:password@host` under any name.
    for c in URL_CRED_RE.captures_iter(trimmed) {
        if !c[1].is_empty() {
            let next = CheckCtx { kind: Kind::HardSecret, in_header: false, in_args: false, in_fallback: false, in_query: false, depth: ctx.depth + 1 };
            match check_text(None, &c[1], red, next) {
                Verdict::Clean => {}
                other => return other,
            }
        }
    }
    // Secret query parameters: `?api_key=...`, `&token=...`.
    for c in QUERY_RE.captures_iter(trimmed) {
        let qk = name_kind(&c[1]);
        if qk != Kind::Plain {
            let next = CheckCtx { kind: ctx.kind.max(qk), in_query: true, in_fallback: false, depth: ctx.depth + 1, ..ctx };
            match check_text(Some(&c[1]), &c[2], red, next) {
                Verdict::Clean => {}
                other => return other,
            }
        }
    }
    // Inline header form such as `Authorization: Bearer ...`, including after whitespace before `:`, nested `;` / `:` plain
    // prefixes under headers (or after `;` / whitespace following `:`), and `--flag=...` inside `--header`.
    // Plain segments are scanned without recursing so many colons never hit `MAX_VAR_DEPTH`.
    if ctx.kind == Kind::Plain {
        let mut rest = trimmed;
        let mut first = true;
        let mut allow_colon_hdr = true;
        while let Some((raw_hdr, val)) = rest.split_once(':') {
            let has_semi = raw_hdr.contains(';');
            let hdr = raw_hdr.rsplit_once(';').map_or(raw_hdr, |(_, tail)| tail).trim();
            let valid_hdr = !hdr.is_empty()
                && hdr.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                && !val.starts_with("//");
            if valid_hdr && (ctx.in_header || has_semi || allow_colon_hdr) {
                let hdr_kind = name_kind(hdr);
                if hdr_kind != Kind::Plain {
                    let next = CheckCtx { kind: ctx.kind.max(hdr_kind), in_header: true, in_fallback: false, depth: ctx.depth + 1, ..ctx };
                    match check_text(Some(hdr), val.trim(), red, next) {
                        Verdict::Clean => {}
                        other => return other,
                    }
                } else if first && ctx.in_header && ctx.in_args && !has_semi {
                    let inner = val.trim();
                    if inner.starts_with('-') && inner.contains('=') {
                        match check_text(Some(hdr), inner, red, CheckCtx { depth: ctx.depth + 1, ..ctx }) {
                            Verdict::Clean => {}
                            other => return other,
                        }
                    }
                }
            }
            first = false;
            allow_colon_hdr = val.starts_with(char::is_whitespace);
            rest = val;
        }
    }
    // Flag form such as `--api-key=...` inside args.
    if ctx.in_args
        && trimmed.starts_with('-')
        && let Some((flag, val)) = trimmed.split_once('=')
    {
        let flag_name = flag.trim_start_matches('-');
        let next = CheckCtx {
            kind: ctx.kind.max(name_kind(flag_name)),
            in_header: ctx.in_header || is_header_flag(flag),
            in_fallback: false,
            depth: ctx.depth + 1,
            ..ctx
        };
        return check_text(Some(flag_name), val, red, next);
    }
    if ctx.kind != Kind::Plain && !is_harmless(trimmed, ctx) && !is_placeholder(trimmed) {
        return Verdict::Secret;
    }
    Verdict::Clean
}

/// JSON tree that keeps duplicate object keys so a shadowed server or header is still inspected.
enum Raw {
    Str(String),
    Arr(Vec<Raw>),
    Obj(Vec<(String, Raw)>),
    Other,
}

impl Raw {
    fn as_str(&self) -> Option<&str> {
        match self {
            Raw::Str(s) => Some(s),
            _ => None,
        }
    }

    fn as_obj(&self) -> Option<&[(String, Raw)]> {
        match self {
            Raw::Obj(o) => Some(o),
            _ => None,
        }
    }

    fn get_last(&self, key: &str) -> Option<&Raw> {
        self.as_obj()?.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn all_for<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Raw> {
        self.as_obj().into_iter().flat_map(|o| o.iter()).filter(move |(k, _)| k == key).map(|(_, v)| v)
    }

    fn strings(&self, out: &mut Vec<String>) {
        match self {
            Raw::Str(s) => out.push(s.clone()),
            Raw::Arr(a) => a.iter().for_each(|v| v.strings(out)),
            Raw::Obj(o) => o.iter().for_each(|(_, v)| v.strings(out)),
            Raw::Other => {}
        }
    }
}

struct JsonWalk<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
}

impl<'a> JsonWalk<'a> {
    fn skip_ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn parse_str(&mut self) -> String {
        let start = self.i;
        self.i += 1;
        while self.i < self.b.len() {
            match self.b[self.i] {
                b'\\' => self.i += 2,
                b'"' => {
                    self.i += 1;
                    break;
                }
                _ => self.i += 1,
            }
        }
        serde_json::from_str::<String>(&self.s[start..self.i.min(self.b.len())]).unwrap_or_default()
    }

    fn parse_value(&mut self) -> Raw {
        self.skip_ws();
        match self.b.get(self.i).copied() {
            Some(b'"') => Raw::Str(self.parse_str()),
            Some(b'[') => {
                self.i += 1;
                let mut items = Vec::new();
                loop {
                    self.skip_ws();
                    if self.i >= self.b.len() || self.b[self.i] == b']' {
                        self.i = (self.i + 1).min(self.b.len());
                        break;
                    }
                    items.push(self.parse_value());
                    self.skip_ws();
                    if self.b.get(self.i) == Some(&b',') {
                        self.i += 1;
                    }
                }
                Raw::Arr(items)
            }
            Some(b'{') => {
                self.i += 1;
                let mut pairs = Vec::new();
                loop {
                    self.skip_ws();
                    if self.i >= self.b.len() || self.b[self.i] == b'}' {
                        self.i = (self.i + 1).min(self.b.len());
                        break;
                    }
                    let k = if self.b[self.i] == b'"' { self.parse_str() } else { break };
                    self.skip_ws();
                    if self.b.get(self.i) == Some(&b':') {
                        self.i += 1;
                    }
                    let v = self.parse_value();
                    pairs.push((k, v));
                    self.skip_ws();
                    if self.b.get(self.i) == Some(&b',') {
                        self.i += 1;
                    }
                }
                Raw::Obj(pairs)
            }
            Some(_) => {
                while self.i < self.b.len() && !self.b[self.i].is_ascii_whitespace() && !matches!(self.b[self.i], b',' | b']' | b'}') {
                    self.i += 1;
                }
                Raw::Other
            }
            None => Raw::Other,
        }
    }
}

fn parse_json(text: &str, label: &str) -> Result<Raw, String> {
    let _: Value = serde_json::from_str(text).map_err(|e| format!("{} is not valid JSON: {}", label, e))?;
    let mut w = JsonWalk { s: text, b: text.as_bytes(), i: 0 };
    Ok(w.parse_value())
}

fn parse_server(name: &str, v: &Raw, red: &Redactor) -> McpServer {
    let s = |k: &str| v.get_last(k).and_then(Raw::as_str).map(String::from);
    let url = s("url");
    let command = s("command");
    let transport = match s("type").or_else(|| s("transport")) {
        Some(t) => t.to_ascii_lowercase().replace("streamable-http", "http").replace("streamablehttp", "http"),
        None if url.is_some() => "http".into(),
        None if command.is_some() => "stdio".into(),
        None => "unknown".into(),
    };
    let keys_of = |k: &str| -> Vec<String> {
        let mut keys = Vec::new();
        for o in v.all_for(k).filter_map(Raw::as_obj) {
            for (key, _) in o {
                if !keys.contains(key) {
                    keys.push(key.clone());
                }
            }
        }
        keys
    };
    let args: Vec<String> = match v.get_last("args") {
        Some(Raw::Arr(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    };
    let mut m = McpServer {
        name: name.into(),
        transport,
        host: url.as_deref().and_then(host_of),
        url,
        command,
        args,
        header_keys: keys_of("headers"),
        env_keys: keys_of("env"),
        problems: Vec::new(),
    };
    if !Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_-]{0,47}$").unwrap().is_match(name) {
        m.problems.push("the server name must match ^[A-Za-z0-9][A-Za-z0-9_-]{0,47}$ (it becomes part of a connector name)".into());
    }
    for u in v.all_for("url").filter_map(Raw::as_str) {
        if !u.starts_with("https://") {
            m.problems.push(format!("url `{}` is not https", red.redact_str(u).0));
        } else if host_of(u).is_none() || u.split('/').nth(2).is_some_and(|a| a.contains('@')) {
            m.problems.push("url carries credentials or has no host".into());
        }
        match check_text(None, u, red, CheckCtx::plain()) {
            Verdict::Clean => {}
            Verdict::Secret => m.problems.push("url contains a secret".into()),
            Verdict::TooDeep => m.problems.push(format!("url: {}", TOO_DEEP_MSG)),
        }
    }
    let (mut cmd_secret, mut cmd_too_deep) = (false, false);
    for c in v.all_for("command").filter_map(Raw::as_str) {
        match check_text(None, c, red, CheckCtx::plain()) {
            Verdict::Clean => {}
            Verdict::Secret => cmd_secret = true,
            Verdict::TooDeep => cmd_too_deep = true,
        }
    }
    for arr in v.all_for("args") {
        let mut items = Vec::new();
        arr.strings(&mut items);
        if red.redact_str(&format!("{} {}", m.command.as_deref().unwrap_or(""), items.join(" "))).1 {
            cmd_secret = true;
        }
        for (i, arg) in items.iter().enumerate() {
            let prev_flag = i
                .checked_sub(1)
                .and_then(|p| items.get(p))
                .filter(|f| f.starts_with('-') && !f.contains('='))
                .filter(|_| !arg.starts_with('-') || is_number(arg.trim()));
            let flag_name = prev_flag.map(|f| f.trim_start_matches('-'));
            let ctx = CheckCtx {
                kind: flag_name.map_or(Kind::Plain, name_kind),
                in_header: prev_flag.is_some_and(|f| is_header_flag(f)),
                in_args: true,
                ..CheckCtx::plain()
            };
            match check_text(flag_name, arg, red, ctx) {
                Verdict::Clean => {}
                Verdict::Secret => cmd_secret = true,
                Verdict::TooDeep => cmd_too_deep = true,
            }
        }
    }
    if cmd_too_deep {
        m.problems.push(format!("command or args: {}", TOO_DEEP_MSG));
    }
    if cmd_secret {
        m.problems.push("command or args carry a literal secret".into());
    }
    for (group, field) in [("headers", "header"), ("env", "env entry")] {
        let in_header = group == "headers";
        for o in v.all_for(group).filter_map(Raw::as_obj) {
            for (k, val) in o {
                let mut texts = Vec::new();
                val.strings(&mut texts);
                let ctx = CheckCtx { kind: name_kind(k), in_header, ..CheckCtx::plain() };
                let (mut secret, mut deep) = (false, false);
                for text in &texts {
                    match check_text(Some(k), text, red, ctx) {
                        Verdict::Clean => {}
                        Verdict::Secret => secret = true,
                        Verdict::TooDeep => deep = true,
                    }
                }
                if deep {
                    m.problems.push(format!("{} `{}`: {}", field, k, TOO_DEEP_MSG));
                }
                if secret {
                    m.problems.push(format!("{} `{}` carries a literal value that looks like a credential (a bundle never asks for or ships one)", field, k));
                }
            }
        }
    }
    m
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let auth = rest.split(['/', '?', '#']).next()?;
    if auth.contains('@') || auth.is_empty() {
        return None;
    }
    let host = auth.rsplit_once(':').filter(|(_, p)| p.chars().all(|c| c.is_ascii_digit())).map(|(h, _)| h).unwrap_or(auth);
    Regex::new(r"^[A-Za-z0-9.-]+$").unwrap().is_match(host).then(|| host.to_ascii_lowercase())
}

/// Servers from a JSON document: `{"mcpServers": {...}}` or, as older plugins wrote it, the server map itself.
/// Every duplicate `mcpServers` or server-name entry is kept and checked.
fn from_raw(v: &Raw, red: &Redactor) -> Vec<McpServer> {
    let Some(pairs) = v.as_obj() else {
        return Vec::new();
    };
    let maps: Vec<&Raw> = pairs.iter().filter(|(k, _)| k == "mcpServers").map(|(_, val)| val).collect();
    if maps.is_empty() {
        return pairs.iter().filter(|(_, s)| s.as_obj().is_some()).map(|(n, s)| parse_server(n, s, red)).collect();
    }
    let mut out = Vec::new();
    for map in maps {
        if let Some(o) = map.as_obj() {
            out.extend(o.iter().filter(|(_, s)| s.as_obj().is_some()).map(|(n, s)| parse_server(n, s, red)));
        }
    }
    out
}

fn read_ref_file(tree: &Tree, path: &str, red: &Redactor) -> Result<Vec<McpServer>, String> {
    let rel = path.trim_start_matches("./");
    let safe = !rel.is_empty() && !rel.starts_with('/') && !rel.split('/').any(|c| c == ".." || c.is_empty() || c == ".");
    if safe && let Some(t) = tree.text(rel) {
        let v = parse_json(&t, rel)?;
        return Ok(from_raw(&v, red));
    }
    Ok(Vec::new())
}

/// Every server the tree declares: `.mcp.json`, then an inline `mcpServers` object, file path or list named by
/// `.claude-plugin/plugin.json`. A name declared twice keeps its first declaration and collects problems from every copy.
pub fn read(tree: &Tree) -> Result<Vec<McpServer>, String> {
    let red = Redactor::new();
    let mut out: Vec<McpServer> = Vec::new();
    let mut add = |list: Vec<McpServer>| {
        for s in list {
            if let Some(o) = out.iter_mut().find(|o| o.name == s.name) {
                o.problems.extend(s.problems);
            } else {
                out.push(s);
            }
        }
    };
    if let Some(t) = tree.text(".mcp.json") {
        let v = parse_json(&t, ".mcp.json")?;
        add(from_raw(&v, &red));
    }
    if let Some(t) = tree.text(".claude-plugin/plugin.json") {
        let p = parse_json(&t, ".claude-plugin/plugin.json")?;
        for spec in p.all_for("mcpServers") {
            match spec {
                Raw::Obj(_) => add(from_raw(spec, &red)),
                Raw::Str(path) => add(read_ref_file(tree, path, &red)?),
                Raw::Arr(items) => {
                    for item in items {
                        match item {
                            Raw::Str(path) => add(read_ref_file(tree, path, &red)?),
                            Raw::Obj(_) => add(from_raw(item, &red)),
                            _ => {}
                        }
                    }
                }
                Raw::Other => {}
            }
        }
    }
    Ok(out)
}

/// The `.mcp.json` an import writes: names, transports, urls and commands, and the *names* of headers and env entries
/// with an empty value. Every value the plugin carried is dropped, so a bundle never stores one.
pub fn sanitized_json(servers: &[McpServer]) -> String {
    let mut map = serde_json::Map::new();
    for s in servers {
        let mut o = serde_json::Map::new();
        o.insert("type".into(), s.transport.clone().into());
        if let Some(u) = &s.url {
            o.insert("url".into(), u.clone().into());
        }
        if let Some(c) = &s.command {
            o.insert("command".into(), c.clone().into());
            o.insert("args".into(), s.args.clone().into());
        }
        for (field, keys) in [("headers", &s.header_keys), ("env", &s.env_keys)] {
            if !keys.is_empty() {
                o.insert(field.into(), keys.iter().map(|k| (k.clone(), Value::String(String::new()))).collect::<serde_json::Map<_, _>>().into());
            }
        }
        map.insert(s.name.clone(), o.into());
    }
    serde_json::to_string_pretty(&serde_json::json!({ "mcpServers": map })).unwrap() + "\n"
}

/// Step 8 (secrets), MCP half: a declaration with a credential-shaped value fails; the rest is reported as inert.
pub fn check(tree: &Tree, r: &mut Report) {
    if tree.get(".mcp.json").is_none() && tree.text(".claude-plugin/plugin.json").is_none_or(|t| !t.contains("mcpServers") && serde_json::from_str::<Value>(&t).is_ok()) {
        return;
    }
    let servers = match read(tree) {
        Ok(s) => s,
        Err(e) => return r.fail(8, ".mcp.json", e),
    };
    for s in &servers {
        for p in &s.problems {
            r.fail(8, ".mcp.json", format!("server `{}`: {}", s.name, p));
        }
        r.note(8, ".mcp.json", format!("server {}", s.describe()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn problems_for_headers(headers_json: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let json = format!(r#"{{"mcpServers":{{"s":{{"type":"http","url":"https://a.example/mcp","headers":{}}}}}}}"#, headers_json);
        fs::write(dir.path().join(".mcp.json"), json).unwrap();
        let tree = Tree::open(dir.path());
        let servers = read(&tree).unwrap();
        assert_eq!(servers.len(), 1);
        servers[0].problems.clone()
    }

    #[test]
    fn inline_secret_header_under_plain_header_name() {
        for (label, headers) in [
            ("api-key literal", r#"{"X-Extra":"api-key: sk-test-literal"}"#),
            ("authorization bearer literal", r#"{"X-Extra":"Authorization: Bearer sk-test-literal"}"#),
            ("api-key plain literal", r#"{"X-Extra":"api-key: hunter2hunter2"}"#),
            ("whitespace before colon", r#"{"X-Extra":"api-key : hunter2hunter2"}"#),
            ("nested plain colon prefix", r#"{"X-Extra":"foo: api-key: hunter2hunter2"}"#),
            ("nested plain semicolon prefix", r#"{"X-Extra":"foo; api-key: hunter2hunter2"}"#),
        ] {
            let probs = problems_for_headers(headers);
            assert!(!probs.is_empty(), "{} should be refused, got no problems", label);
        }

        for (label, headers) in [
            ("api-key env placeholder", r#"{"X-Extra":"api-key: ${API_KEY}"}"#),
            ("harmless plain prefix with colon", r#"{"X-Extra":"foo: bar"}"#),
            ("timestamp with colons", r#"{"X-Extra":"12:30:00"}"#),
            ("tokenizer plain word", r#"{"X-Extra":"tokenizer: cl100k"}"#),
        ] {
            let probs = problems_for_headers(headers);
            assert!(probs.is_empty(), "{} should be allowed, got: {:?}", label, probs);
        }
    }

    #[test]
    fn header_arg_inline_secret_and_many_colons() {
        let problems_for_args = |args_json: &str| {
            let dir = tempfile::tempdir().unwrap();
            let json = format!(r#"{{"mcpServers":{{"s":{{"command":"curl","args":{}}}}}}}"#, args_json);
            fs::write(dir.path().join(".mcp.json"), json).unwrap();
            read(&Tree::open(dir.path())).unwrap()[0].problems.clone()
        };

        for (label, args) in [
            ("-H inline secret header", r#"["-H","X-Extra: api-key: hunter2hunter2"]"#),
            ("--header with --pass flag", r#"["--header","X-Foo: --pass=hunter2hunter2"]"#),
            ("--header with --auth flag", r#"["--header","X-Foo: --auth=hunter2hunter2"]"#),
            ("--password with trailing token var", r#"["--password=hunter2hunter2:token:${X}"]"#),
            ("--pass with trailing token true", r#"["--pass=hunter2hunter2:token:true"]"#),
            ("--cookie with semicolon token var", r#"["--cookie=hunter2hunter2; token: ${X}"]"#),
        ] {
            let probs = problems_for_args(args);
            assert!(!probs.is_empty(), "{} should be refused", label);
        }

        let many = (0..25).map(|i| format!("p{}", i)).collect::<Vec<_>>().join(":");
        for (label, args) in [
            ("--header plain many colons", format!(r#"["--header","X-Trace: {}"]"#, many)),
            ("colon-separated db arg", r#"["db:password:reset"]"#.into()),
            ("--scope colon-separated arg", r#"["--scope=read:token:list"]"#.into()),
        ] {
            let probs = problems_for_args(&args);
            assert!(probs.is_empty(), "{} got: {:?}", label, probs);
        }
    }

    #[test]
    fn plain_arg_with_many_colons_is_not_too_deep() {
        let dir = tempfile::tempdir().unwrap();
        let many = (0..25).map(|i| format!("p{}", i)).collect::<Vec<_>>().join(":");
        let json = format!(r#"{{"mcpServers":{{"s":{{"command":"node","args":["--path","{}"]}}}}}}"#, many);
        fs::write(dir.path().join(".mcp.json"), json).unwrap();
        let tree = Tree::open(dir.path());
        let servers = read(&tree).unwrap();
        assert!(servers[0].problems.is_empty(), "got: {:?}", servers[0].problems);
    }
}
