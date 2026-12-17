//! `specs/062` §3.3.2 (amendment 062-A4): the client's MCP `roots` as source 6 of §3.3.1 Rule 1.
//!
//! * [`Roots`] is the protocol state of one connection: at most one `roots/list` request tracked, its 2 s deadline, the snapshot, and
//!   the supersede and retire rules of R-3 to R-5. It runs on the reader thread for replies and notifications and never touches the
//!   filesystem; a tool call waits on it from a worker.
//! * [`ScopeState`] is R-7: the first-project latch and the publication of the per-call binding, serialized in one lock.
//! * [`path_of_uri`] and [`parse_reply`] are R-6. Nothing here prints a URI, a root name, a path, an id or a parser error (R-8).

use crate::scope::{self, Admission, Candidate, ProjectId, Refusal};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long a call that needs the project waits for the host's roots (R-2).
pub const WAIT: Duration = Duration::from_secs(2);
/// More roots than this make a reply unusable (R-6).
pub const MAX_ROOTS: usize = 256;
/// A longer URI is refused (R-6).
pub const MAX_URI: usize = 4096;
/// How a server-initiated message is written: whole, under the stdio writer's lock. `false` when the write failed.
pub type Outbound = Arc<dyn Fn(&Value) -> bool + Send + Sync>;

/// R-6: the absolute local path of a `file` URI, or `None`. Empty or `localhost` authority only; no userinfo, port, query or fragment;
/// strict percent-decoding; no `.`, `..`, empty or encoded-separator segment; valid UTF-8 without control characters.
pub fn path_of_uri(uri: &str) -> Option<PathBuf> {
    if uri.len() > MAX_URI {
        return None;
    }
    let (scheme, rest) = uri.split_once(':')?;
    let rest = rest.strip_prefix("//").filter(|_| scheme.eq_ignore_ascii_case("file"))?;
    if rest.contains(['?', '#']) {
        return None;
    }
    let (authority, path) = rest.split_at(rest.find('/')?);
    if !(authority.is_empty() || authority.eq_ignore_ascii_case("localhost")) {
        return None;
    }
    let mut out = PathBuf::from("/");
    let segments: Vec<&str> = path[1..].split('/').collect();
    for (i, raw) in segments.iter().enumerate() {
        let bytes = raw.as_bytes();
        let mut dec = Vec::with_capacity(bytes.len());
        let mut j = 0;
        while j < bytes.len() {
            if bytes[j] == b'%' {
                let h = bytes.get(j + 1..j + 3).filter(|h| h.iter().all(u8::is_ascii_hexdigit))?;
                dec.push(u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()?);
                j += 3;
            } else {
                dec.push(bytes[j]);
                j += 1;
            }
        }
        let seg = String::from_utf8(dec).ok()?;
        if seg.chars().any(|c| c.is_control() || c == '/' || c == '\\') || seg == "." || seg == ".." {
            return None;
        }
        if seg.is_empty() {
            // Only a trailing slash (or the bare root) may leave an empty segment.
            if i + 1 == segments.len() { break } else { return None }
        }
        out.push(seg);
    }
    Some(out)
}

/// What a `roots/list` response is worth.
#[derive(Debug, PartialEq)]
pub enum Reply {
    /// The usable roots as paths, in order, without duplicates. An individual refused URI is left out.
    Usable(Vec<PathBuf>),
    Unusable,
}

/// R-6: the reply's `roots`, never its `name`. An error reply, a missing or non-array `roots` and more than [`MAX_ROOTS`] are unusable.
pub fn parse_reply(v: &Value) -> Reply {
    let Some(roots) = v.get("result").and_then(|r| r.get("roots")).and_then(Value::as_array).filter(|r| r.len() <= MAX_ROOTS) else { return Reply::Unusable };
    let mut out: Vec<PathBuf> = Vec::new();
    for p in roots.iter().filter_map(|r| r.get("uri").and_then(Value::as_str)).filter_map(path_of_uri) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    Reply::Usable(out)
}

/// What the roots decided, as a fixed code only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Project(ProjectId, PathBuf),
    /// The home layer and its reason code (`skipped`, `ambiguous`, or an admission code).
    Home(&'static str),
}

/// Rule 2 admission for every root; one admitted project wins, several different ones are `ambiguous`. Several roots in one project are
/// not ambiguous: the first one's folder is used. A held launch folder refuses every root.
pub fn admit_roots(ws: &Path, launch: &Path, roots: &[PathBuf]) -> Outcome {
    let mut found: Vec<(ProjectId, PathBuf)> = Vec::new();
    let mut refusal: Option<Refusal> = None;
    for r in roots {
        match scope::admit_checked(ws, launch, Candidate::Folder(r)) {
            (Admission::Project(id), Some(f)) => {
                if !found.iter().any(|(i, _)| *i == id) {
                    found.push((id, f));
                }
            }
            (Admission::Home(Refusal::LaunchHeld), _) => return Outcome::Home(Refusal::LaunchHeld.code()),
            (Admission::Home(r), _) => {
                refusal.get_or_insert(r);
            }
            _ => {}
        }
    }
    match found.len() {
        0 => Outcome::Home(refusal.map_or("skipped", Refusal::code)),
        1 => {
            let (id, f) = found.remove(0);
            Outcome::Project(id, f)
        }
        _ => Outcome::Home(Refusal::Ambiguous.code()),
    }
}

/// One accepted usable reply. `epoch` names it: a resolution computed from another epoch cannot publish (R-7).
#[derive(Debug)]
pub struct Snapshot {
    pub epoch: u64,
    pub roots: Vec<PathBuf>,
}

struct Tracked {
    id: String,
    deadline: Instant,
    superseded: bool,
    expired: bool,
}

#[derive(Default)]
struct St {
    out: Option<Outbound>,
    capable: bool,
    eligible: bool,
    initialized: bool,
    next: u64,
    tracked: Option<Tracked>,
    /// A `list_changed` arrived while a request was tracked: send one refresh when it ends.
    refresh: bool,
    snapshot: Option<Arc<Snapshot>>,
    epoch: u64,
    /// This eligibility period's discovery ended with an unusable answer.
    failed: bool,
}

impl St {
    /// R-1 as the reader and the timer can see it: the client declared roots, the last boundary found them eligible, the handshake is done.
    fn ready(&self) -> bool {
        self.capable && self.eligible && self.initialized
    }
}

/// A call's own wait: set once from the tracked request's deadline and never extended (R-2).
#[derive(Default)]
pub struct CallWait {
    deadline: Option<Instant>,
}

pub struct Roots {
    st: Mutex<St>,
    cv: Condvar,
    wait: Duration,
}

impl Roots {
    pub fn new(wait: Duration) -> Arc<Roots> {
        Arc::new(Roots { st: Mutex::new(St::default()), cv: Condvar::new(), wait })
    }

    fn lock(&self) -> MutexGuard<'_, St> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn attach(&self, out: Outbound) {
        self.lock().out = Some(out);
    }

    pub fn set_capable(&self, capable: bool) {
        self.lock().capable = capable;
    }

    pub fn capable(&self) -> bool {
        self.lock().capable
    }

    pub fn epoch(&self) -> u64 {
        self.lock().epoch
    }

    /// The boundary's R-1 verdict. A rise from not eligible starts a new period: an earlier silence or failure is forgotten.
    pub fn set_eligible(&self, eligible: bool) {
        let mut st = self.lock();
        if eligible && !st.eligible {
            st.failed = false;
            if st.tracked.as_ref().is_some_and(|t| t.expired) {
                st.tracked = None;
            }
        }
        st.eligible = eligible;
    }

    /// Write one `roots/list` request; its deadline starts when the whole request is written (R-2). Called with the state locked, so a
    /// reply can only be matched after the request is tracked.
    fn send(self: &Arc<Self>, st: &mut St) {
        let Some(out) = st.out.clone() else { return };
        st.next += 1;
        let id = format!("delphi-roots-{}", st.next);
        st.refresh = false;
        if !out(&json!({"jsonrpc": "2.0", "id": id, "method": "roots/list"})) {
            st.failed = true;
            return;
        }
        st.failed = false;
        st.tracked = Some(Tracked { id: id.clone(), deadline: Instant::now() + self.wait, superseded: false, expired: false });
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(me.wait);
            me.on_deadline(&id);
        });
    }

    /// `notifications/initialized` (R-2).
    pub fn on_initialized(self: &Arc<Self>) {
        let mut st = self.lock();
        st.initialized = true;
        if st.ready() && st.tracked.is_none() && st.snapshot.is_none() && !st.failed {
            self.send(&mut st);
        }
    }

    /// `notifications/roots/list_changed` (R-3): the snapshot is stale for new calls at once.
    pub fn on_list_changed(self: &Arc<Self>) {
        let mut st = self.lock();
        st.epoch += 1;
        st.snapshot = None;
        if st.ready() {
            match st.tracked.as_mut() {
                None => self.send(&mut st),
                Some(t) if t.expired => {
                    st.tracked = None;
                    self.send(&mut st);
                }
                Some(t) => {
                    t.superseded = true;
                    st.refresh = true;
                }
            }
        }
        self.cv.notify_all();
    }

    /// A response from the client (R-5): only the exact tracked id completes the request; anything else changes nothing.
    pub fn on_response(self: &Arc<Self>, v: &Value) {
        let mut st = self.lock();
        let tracked = st.tracked.as_ref().is_some_and(|t| v.get("id").and_then(Value::as_str) == Some(t.id.as_str()));
        if !tracked {
            eprintln!("delphi mcp: ignored an unmatched response");
            return;
        }
        let t = st.tracked.take().expect("tracked");
        if t.superseded {
            // The payload is never applied; the slot is free for the one coalesced refresh.
            if st.refresh && st.ready() {
                self.send(&mut st);
            }
            st.refresh = false;
        } else {
            match parse_reply(v) {
                Reply::Usable(roots) => {
                    st.epoch += 1;
                    st.snapshot = Some(Arc::new(Snapshot { epoch: st.epoch, roots }));
                    st.failed = false;
                }
                Reply::Unusable => st.failed = true,
            }
        }
        self.cv.notify_all();
    }

    /// The tracked request's deadline passed: it expires the wait, not the id (R-3), unless a change is already waiting behind it.
    fn on_deadline(self: &Arc<Self>, id: &str) {
        let mut st = self.lock();
        if let Some(t) = st.tracked.as_mut().filter(|t| t.id == id) {
            t.expired = true;
            if t.superseded {
                st.tracked = None;
                if st.refresh && st.ready() {
                    self.send(&mut st);
                }
                st.refresh = false;
            }
        }
        self.cv.notify_all();
    }

    /// A call that needs the project: the current snapshot, waiting at most until this call's own deadline for the first answer. `None`
    /// is "no usable roots" (`skipped`). The epoch is the one the answer belongs to.
    pub fn snapshot_for_call(self: &Arc<Self>, w: &mut CallWait, cancelled: &dyn Fn() -> bool) -> (Option<Arc<Snapshot>>, u64) {
        let mut st = self.lock();
        loop {
            if let Some(s) = &st.snapshot {
                return (Some(s.clone()), st.epoch);
            }
            if !st.ready() || st.failed {
                return (None, st.epoch);
            }
            if w.deadline.is_none() {
                match st.tracked.as_ref() {
                    // Silence already ended this period's discovery: later calls do not restart it (R-2).
                    Some(t) if t.expired => return (None, st.epoch),
                    Some(t) => w.deadline = Some(t.deadline),
                    None => {
                        self.send(&mut st);
                        match st.tracked.as_ref() {
                            Some(t) => w.deadline = Some(t.deadline),
                            None => return (None, st.epoch),
                        }
                    }
                }
            }
            let now = Instant::now();
            let deadline = w.deadline.expect("set above");
            if now >= deadline || cancelled() {
                return (None, st.epoch);
            }
            st = self.cv.wait_timeout(st, (deadline - now).min(Duration::from_millis(50))).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

/// What a call is bound to (Rule 3a). `generation` rises whenever the resolved project, or why there is none, changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub project: Option<ProjectId>,
    pub folder: Option<PathBuf>,
    pub reason: Option<&'static str>,
    pub generation: u64,
}

#[derive(Default)]
struct Ss {
    latched: Option<ProjectId>,
    published: Option<Published>,
    generation: u64,
    ticket: u64,
    last_ticket: u64,
}

/// R-7: the first-project latch and the publication of a binding, in one lock.
#[derive(Default)]
pub struct ScopeState(Mutex<Ss>);

impl ScopeState {
    fn lock(&self) -> MutexGuard<'_, Ss> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Taken before a resolution reads anything: a resolution that began before one already published is superseded.
    pub fn ticket(&self) -> u64 {
        let mut s = self.lock();
        s.ticket += 1;
        s.ticket
    }

    pub fn current(&self) -> Option<Published> {
        self.lock().published.clone()
    }

    pub fn latched(&self) -> Option<ProjectId> {
        self.lock().latched.clone()
    }

    /// Check that the snapshot (`epoch`, against `current_epoch` read inside the lock) and the resolution (`ticket`) are still current,
    /// apply the latch, and publish. `Err` means resolve again from current state. Until part 5, roots may establish the first project or
    /// restore it from home, never select another: a different one is `not_admitted` and the latch is untouched.
    pub fn publish(&self, ticket: u64, epoch: u64, current_epoch: impl Fn() -> u64, outcome: Outcome) -> Option<Published> {
        let mut s = self.lock();
        if ticket < s.last_ticket || epoch != current_epoch() {
            return None;
        }
        let (project, folder, reason) = match outcome {
            Outcome::Project(id, f) => match &s.latched {
                None => {
                    s.latched = Some(id.clone());
                    (Some(id), Some(f), None)
                }
                Some(l) if *l == id => (Some(id), Some(f), None),
                Some(_) => (None, None, Some(Refusal::NotAdmitted.code())),
            },
            Outcome::Home(code) => (None, None, Some(code)),
        };
        if s.published.as_ref().map(|p| (&p.project, p.reason)) != Some((&project, reason)) {
            s.generation += 1;
        }
        s.last_ticket = ticket;
        let p = Published { project, folder, reason, generation: s.generation };
        s.published = Some(p.clone());
        Some(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris_are_strict() {
        let p = |u: &str| path_of_uri(u).map(|p| p.to_string_lossy().to_string());
        assert_eq!(p("file:///a/b%20c/").as_deref(), Some("/a/b c"));
        assert_eq!(p("file://localhost/a").as_deref(), Some("/a"));
        assert_eq!(p("FILE:///").as_deref(), Some("/"));
        for bad in [
            "http://x/a", "file:/a", "file://host/a", "file://u@/a", "file://localhost:80/a", "file:///a?q", "file:///a#f", "rel/path", "file:///a/../b", "file:///a/./b", "file:///a//b",
            "file:///a%2Fb", "file:///a%zz", "file:///a%2", "file:///a%+1", "file:///a%00", "file:///a%FF", "file:///a%5Cb", "file://",
        ] {
            assert_eq!(p(bad), None, "{bad}");
        }
        assert_eq!(p(&format!("file:///{}", "a".repeat(MAX_URI))), None);
    }

    #[test]
    fn replies_are_bounded() {
        let ok = json!({"result": {"roots": [{"uri": "file:///a", "name": "/etc"}, {"uri": "file:///a"}, {"uri": "http://x"}, {"name": "n"}]}});
        assert_eq!(parse_reply(&ok), Reply::Usable(vec![PathBuf::from("/a")]));
        let many: Vec<Value> = (0..=MAX_ROOTS).map(|i| json!({"uri": format!("file:///r{i}")})).collect();
        assert_eq!(parse_reply(&json!({"result": {"roots": many}})), Reply::Unusable);
        assert_eq!(parse_reply(&json!({"error": {"code": -1, "message": "no"}})), Reply::Unusable);
        assert_eq!(parse_reply(&json!({"result": {"roots": "x"}})), Reply::Unusable);
    }

    fn id(c: char) -> ProjectId {
        ProjectId::parse(&c.to_string().repeat(32)).unwrap()
    }

    #[test]
    fn publication_is_serialized_and_the_first_project_latches() {
        let s = ScopeState::default();
        let a = |t, e, ep: u64, o| s.publish(t, e, || ep, o);
        let (t1, t2) = (s.ticket(), s.ticket());
        // A resolution from a superseded snapshot, or one that began before a published one, cannot publish.
        assert!(a(t2, 1, 2, Outcome::Home("skipped")).is_none(), "old snapshot");
        let p = a(t2, 2, 2, Outcome::Project(id('a'), "/a".into())).unwrap();
        assert_eq!((p.project.clone(), p.generation), (Some(id('a')), 1));
        assert!(a(t1, 2, 2, Outcome::Project(id('b'), "/b".into())).is_none(), "older ticket");
        // A -> home -> B stays home; A -> home -> A restores; each change raises the generation, a repeat does not.
        let t = s.ticket();
        let h = a(t, 2, 2, Outcome::Home("stale")).unwrap();
        assert_eq!((h.project.clone(), h.generation), (None, 2));
        let t = s.ticket();
        let b = a(t, 2, 2, Outcome::Project(id('b'), "/b".into())).unwrap();
        assert_eq!((b.project.clone(), b.reason), (None, Some("not_admitted")));
        let t = s.ticket();
        let back = a(t, 2, 2, Outcome::Project(id('a'), "/a".into())).unwrap();
        assert_eq!((back.project.clone(), back.generation), (Some(id('a')), 4));
        let t = s.ticket();
        assert_eq!(a(t, 2, 2, Outcome::Project(id('a'), "/a".into())).unwrap().generation, 4);
        assert_eq!(s.latched(), Some(id('a')));
    }
}
