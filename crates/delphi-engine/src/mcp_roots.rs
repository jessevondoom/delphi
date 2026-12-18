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

/// R-6: the usable roots of a reply as paths, in order, without duplicates (an individual refused URI is left out), never its `name`; or
/// `None`: an error reply, a missing or non-array `roots` and more than [`MAX_ROOTS`] are unusable.
pub fn parse_reply(v: &Value) -> Option<Vec<PathBuf>> {
    let roots = v.get("result").and_then(|r| r.get("roots")).and_then(Value::as_array).filter(|r| r.len() <= MAX_ROOTS)?;
    let mut out: Vec<PathBuf> = Vec::new();
    for p in roots.iter().filter_map(|r| r.get("uri").and_then(Value::as_str)).filter_map(path_of_uri) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    Some(out)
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
    /// When the reply was accepted: a call whose own deadline came first cannot use it (R-3).
    pub accepted: Instant,
}

pub(crate) struct Tracked {
    id: String,
    deadline: Instant,
    superseded: bool,
    expired: bool,
}

#[derive(Default)]
pub(crate) struct St {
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

/// A call's own wait: set once from the tracked request's deadline and never extended (R-2). It bounds the whole resolution, through
/// the capture of the binding (R-3), not only the wait for a reply.
#[derive(Default)]
pub struct CallWait {
    deadline: Option<Instant>,
}

impl CallWait {
    /// The call's deadline has passed: whatever it has not captured yet falls back to the home layer (`skipped`).
    pub fn expired(&self) -> bool {
        self.deadline.is_some_and(|d| Instant::now() >= d)
    }
}

/// A fixed line on stderr (R-8): the type admits only text written into the program, never a URI, a path, an id or a payload.
pub fn diag(line: &'static str) {
    #[cfg(test)]
    DIAG.lock().unwrap_or_else(|e| e.into_inner()).push(line);
    eprintln!("{line}");
}

/// Every line [`diag`] wrote, for the tests that assert nothing a host sent reaches stderr.
#[cfg(test)]
pub static DIAG: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

pub struct Roots {
    st: Mutex<St>,
    cv: Condvar,
    wait: Duration,
    #[cfg(test)]
    pub(crate) hooks: Mutex<Hooks>,
}

impl Roots {
    pub fn new(wait: Duration) -> Arc<Roots> {
        Arc::new(Roots {
            st: Mutex::new(St::default()),
            cv: Condvar::new(),
            wait,
            #[cfg(test)]
            hooks: Mutex::new(Hooks::default()),
        })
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
    /// reply can only be matched after the request is tracked. Known limit: the request's stdout write happens under the roots lock
    /// (one bounded line to the host's pipe); there is no filesystem I/O under it.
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
        // The tracked request is retired or superseded whether or not the roots are eligible now: its payload describes roots that
        // changed, so it is never applied. Only the sending is gated on R-1.
        let send = match st.tracked.as_mut() {
            None => true,
            Some(t) if t.expired => {
                st.tracked = None;
                true
            }
            Some(t) => {
                t.superseded = true;
                st.refresh = true;
                false
            }
        };
        if send && st.ready() {
            self.send(&mut st);
        }
        self.cv.notify_all();
    }

    /// A line from the client with an `id` and no `method` (R-4, R-5). Only the exact tracked id completes the request; a well-formed
    /// response to any other id is taken and changes nothing. A line that is not a well-formed JSON-RPC 2.0 response (not `"jsonrpc":
    /// "2.0"`, or not exactly one of `result` and `error`) but carries the tracked id ends the wait as unusable (`skipped`); one that
    /// carries no tracked id is left to the request path, as before. `true` means it was taken.
    pub fn on_response(self: &Arc<Self>, v: &Value) -> bool {
        let mut st = self.lock();
        let accepted = Self::complete(self, &mut st, v);
        self.cv.notify_all();
        accepted
    }

    fn complete(me: &Arc<Self>, st: &mut St, v: &Value) -> bool {
        // A reply carries no `method` at all: a tracked frame with one (even `null`) ends the wait as unusable and is never applied.
        let shaped = v.get("result").is_some() != v.get("error").is_some() && v.get("jsonrpc").and_then(Value::as_str) == Some("2.0") && v.get("method").is_none();
        let tracked = st.tracked.as_ref().is_some_and(|t| v.get("id").and_then(Value::as_str) == Some(t.id.as_str()));
        if !tracked {
            if v.get("result").is_none() && v.get("error").is_none() {
                return false;
            }
            diag("delphi mcp: ignored an unmatched response");
            return true;
        }
        let t = st.tracked.take().expect("tracked");
        if t.superseded {
            // The payload is never applied; the slot is free for the one coalesced refresh.
            if st.refresh && st.ready() {
                me.send(st);
            }
            st.refresh = false;
        } else {
            match parse_reply(v).filter(|_| shaped) {
                Some(roots) => {
                    st.epoch += 1;
                    st.snapshot = Some(Arc::new(Snapshot { epoch: st.epoch, roots, accepted: Instant::now() }));
                    st.failed = false;
                }
                None => st.failed = true,
            }
        }
        true
    }

    /// A test's stand-in for the reader: lock the state now and complete a reply later, while a call is past its deadline.
    #[cfg(test)]
    pub(crate) fn hold(&self) -> MutexGuard<'_, St> {
        self.lock()
    }

    #[cfg(test)]
    pub(crate) fn has_snapshot(&self) -> bool {
        self.lock().snapshot.is_some()
    }

    #[cfg(test)]
    pub(crate) fn complete_held(self: &Arc<Self>, st: &mut MutexGuard<'_, St>, v: &Value) -> bool {
        Self::complete(self, st, v)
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
    /// is "no usable roots" (`skipped`). The epoch is the one the answer belongs to. The deadline is checked first: a reply accepted after
    /// it, or found only after it, does not serve this call (R-3); it serves calls that begin after it.
    /// A cancelled call is told apart from one with no usable roots: it ends without a binding and publishes nothing (R-5).
    pub fn snapshot_for_call(self: &Arc<Self>, w: &mut CallWait, cancelled: &dyn Fn() -> bool) -> Result<(Option<Arc<Snapshot>>, u64), Cancelled> {
        let mut st = self.lock();
        loop {
            if cancelled() {
                return Err(Cancelled);
            }
            if w.expired() {
                return Ok((None, st.epoch));
            }
            if let Some(s) = st.snapshot.as_ref().filter(|s| w.deadline.is_none_or(|d| s.accepted < d)) {
                return Ok((Some(s.clone()), st.epoch));
            }
            if !st.ready() || st.failed || st.snapshot.is_some() {
                return Ok((None, st.epoch));
            }
            if w.deadline.is_none() {
                match st.tracked.as_ref() {
                    // Silence already ended this period's discovery: later calls do not restart it (R-2).
                    Some(t) if t.expired => return Ok((None, st.epoch)),
                    Some(t) => w.deadline = Some(t.deadline),
                    None => {
                        self.send(&mut st);
                        match st.tracked.as_ref() {
                            Some(t) => w.deadline = Some(t.deadline),
                            None => return Ok((None, st.epoch)),
                        }
                    }
                }
            }
            let deadline = w.deadline.expect("set above");
            let left = deadline.saturating_duration_since(Instant::now());
            st = self.cv.wait_timeout(st, left.min(Duration::from_millis(50))).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// R-7: the check that the snapshot a resolution used (`epoch`) is still current, and `capture` (the first-project latch, the
    /// publication and the capture of the binding, which takes the scope lock inside this one: the lock order is roots, then scope), as
    /// one step under this connection's roots lock, so no `list_changed` and no reply lands in between. `None`: the snapshot was
    /// superseded, resolve again. `capture` is told whether the call's own deadline has passed, which makes it `skipped` (R-3).
    pub fn serialized<T>(&self, epoch: u64, w: &CallWait, capture: impl FnOnce(bool) -> T) -> Option<T> {
        #[cfg(test)]
        self.run_hook(|h| &h.before);
        let st = self.lock();
        if st.epoch != epoch {
            return None;
        }
        #[cfg(test)]
        self.run_hook(|h| &h.inside);
        let out = locked(|| capture(w.expired()));
        drop(st);
        Some(out)
    }

    /// The current roots epoch read under the same lock as `f`, for a publication that does not come from a snapshot.
    pub fn at_epoch<T>(&self, f: impl FnOnce(u64) -> T) -> T {
        let st = self.lock();
        let out = locked(|| f(st.epoch));
        drop(st);
        out
    }

    #[cfg(test)]
    pub(crate) fn run_hook(&self, pick: impl Fn(&Hooks) -> &Option<Arc<dyn Fn() + Send + Sync>>) {
        let h = pick(&self.hooks.lock().unwrap()).clone();
        if let Some(h) = h {
            h();
        }
    }
}

/// A call ended by its host's cancellation while it resolved: it gets no binding and publishes nothing (R-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled;

#[cfg(test)]
thread_local! {
    static LOCKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `f` as the step under the roots lock. In tests it is marked, and [`assert_unlocked`] fails any folder resolution made inside it:
/// the step publishes and picks a prepared candidate, and runs no filesystem I/O (R-7).
fn locked<T>(f: impl FnOnce() -> T) -> T {
    #[cfg(test)]
    let was = LOCKED.with(|l| l.replace(true));
    let out = f();
    #[cfg(test)]
    LOCKED.with(|l| l.set(was));
    out
}

/// Fails a test that resolves a folder while it holds the roots lock.
#[cfg(test)]
pub fn assert_unlocked() {
    assert!(!LOCKED.with(|l| l.get()), "a folder was resolved under the roots lock");
}

/// Test hooks into [`Roots::serialized`]: `before` runs before the roots lock is taken, `inside` after the epoch check, under it.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Hooks {
    pub before: Option<Arc<dyn Fn() + Send + Sync>>,
    pub inside: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Runs once a capture has admitted a folder, before it builds the view of that project (outside the roots lock).
    pub admitted: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Runs under the roots lock just before a capture's final cancellation check and publication.
    pub publish: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Runs at the top of each pass of a capture, before the launch folder is admitted (outside the roots lock).
    pub pass: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// Which source a publication comes from: the launch folder (source 5, which outranks the roots) or the roots (source 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Launch,
    Roots,
}

/// What a call is bound to (Rule 3a). `generation` rises whenever the resolved project, or why there is none, changes. `epoch` is the
/// roots epoch it was published under, `roots` whether the roots chose its project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub project: Option<ProjectId>,
    pub folder: Option<PathBuf>,
    pub reason: Option<&'static str>,
    pub generation: u64,
    pub epoch: u64,
    pub roots: bool,
}

#[derive(Default)]
struct Ss {
    latched: Option<ProjectId>,
    published: Option<Published>,
    generation: u64,
    ticket: u64,
    last_ticket: u64,
}

/// R-7: the first-project latch and the publication of a binding, in one lock. It is only written inside [`Roots::serialized`] (or
/// before the session serves anything), so the latch, the publication and the roots epoch move together.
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

    /// The session's first project, from the source detection used at start (R-7): recorded for the life of the session.
    pub fn latch_first(&self, id: &ProjectId) {
        let mut s = self.lock();
        s.latched.get_or_insert_with(|| id.clone());
    }

    /// Apply the latch and publish, for a resolution that took `ticket` and computed `outcome` from `from` under roots `epoch`. `None`
    /// means a later resolution already published: resolve again from current state. Until part 5 no source moves the session to a
    /// project other than its first: a different one is `not_admitted` and the latch is untouched. The launch folder, which outranks the
    /// roots, records the first project like any source does.
    pub fn publish(&self, ticket: u64, epoch: u64, from: From, outcome: Outcome) -> Option<Published> {
        let mut s = self.lock();
        if ticket < s.last_ticket {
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
        let roots = from == From::Roots && project.is_some();
        if s.published.as_ref().map(|p| (&p.project, p.reason, p.roots)) != Some((&project, reason, roots)) {
            s.generation += 1;
        }
        s.last_ticket = ticket;
        let p = Published { project, folder, reason, generation: s.generation, epoch, roots };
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
        assert_eq!(parse_reply(&ok), Some(vec![PathBuf::from("/a")]));
        let many: Vec<Value> = (0..=MAX_ROOTS).map(|i| json!({"uri": format!("file:///r{i}")})).collect();
        assert_eq!(parse_reply(&json!({"result": {"roots": many}})), None);
        assert_eq!(parse_reply(&json!({"error": {"code": -1, "message": "no"}})), None);
        assert_eq!(parse_reply(&json!({"result": {"roots": "x"}})), None);
    }

    fn id(c: char) -> ProjectId {
        ProjectId::parse(&c.to_string().repeat(32)).unwrap()
    }

    #[test]
    fn publication_is_ordered_and_the_first_project_latches() {
        let s = ScopeState::default();
        let a = |t, o| s.publish(t, 2, From::Roots, o);
        let (t1, t2) = (s.ticket(), s.ticket());
        let p = a(t2, Outcome::Project(id('a'), "/a".into())).unwrap();
        assert_eq!((p.project.clone(), p.generation, p.epoch, p.roots), (Some(id('a')), 1, 2, true));
        assert!(a(t1, Outcome::Project(id('b'), "/b".into())).is_none(), "older ticket");
        // A -> home -> B stays home; A -> home -> A restores; each change raises the generation, a repeat does not.
        let t = s.ticket();
        let h = a(t, Outcome::Home("stale")).unwrap();
        assert_eq!((h.project.clone(), h.generation), (None, 2));
        let t = s.ticket();
        let b = a(t, Outcome::Project(id('b'), "/b".into())).unwrap();
        assert_eq!((b.project.clone(), b.reason), (None, Some("not_admitted")));
        let t = s.ticket();
        let back = a(t, Outcome::Project(id('a'), "/a".into())).unwrap();
        assert_eq!((back.project.clone(), back.generation), (Some(id('a')), 4));
        let t = s.ticket();
        assert_eq!(a(t, Outcome::Project(id('a'), "/a".into())).unwrap().generation, 4);
        assert_eq!(s.latched(), Some(id('a')));
    }

    /// R-7 (P1-4): the launch folder records the first project like any source; a later launch project other than it is not admitted.
    #[test]
    fn the_launch_folder_latches_through_the_same_path() {
        let s = ScopeState::default();
        let t = s.ticket();
        assert!(!s.publish(t, 0, From::Launch, Outcome::Project(id('a'), "/a".into())).unwrap().roots);
        let t = s.ticket();
        let b = s.publish(t, 0, From::Launch, Outcome::Project(id('b'), "/l".into())).unwrap();
        assert_eq!((b.project, b.reason), (None, Some("not_admitted")));
        let t = s.ticket();
        assert_eq!(s.publish(t, 0, From::Roots, Outcome::Project(id('b'), "/b".into())).unwrap().project, None);
        assert_eq!(s.latched(), Some(id('a')));
    }

    fn ready(wait: Duration) -> (Arc<Roots>, Arc<Mutex<Vec<Value>>>) {
        let r = Roots::new(wait);
        let sent = Arc::new(Mutex::new(Vec::new()));
        let s2 = sent.clone();
        r.attach(Arc::new(move |v: &Value| {
            s2.lock().unwrap().push(v.clone());
            true
        }));
        r.set_capable(true);
        r.set_eligible(true);
        r.on_initialized();
        (r, sent)
    }

    fn tracked_id(sent: &Mutex<Vec<Value>>) -> Value {
        sent.lock().unwrap().last().unwrap()["id"].clone()
    }

    /// R-7 (P1-3): a `list_changed` that comes while a resolution is about to publish lands either before the check (the resolution
    /// is superseded) or after the capture, never between them.
    #[test]
    fn a_change_cannot_land_between_the_epoch_check_and_the_capture() {
        let (r, sent) = ready(Duration::from_secs(5));
        r.on_response(&json!({"jsonrpc": "2.0", "id": tracked_id(&sent), "result": {"roots": [{"uri": "file:///a"}]}}));
        let mut w = CallWait::default();
        let (snap, epoch) = r.snapshot_for_call(&mut w, &|| false).unwrap();
        assert!(snap.is_some());
        // Before the check: the resolution is superseded.
        let r2 = r.clone();
        r.hooks.lock().unwrap().before = Some(Arc::new(move || r2.on_list_changed()));
        assert!(r.serialized(epoch, &w, |_| ()).is_none(), "a change before the check supersedes the resolution");
        r.hooks.lock().unwrap().before = None;
        // During the capture: the change waits until the capture is done.
        let (snap, epoch) = r.snapshot_for_call(&mut CallWait::default(), &|| false).unwrap();
        assert!(snap.is_none(), "the change dropped the snapshot");
        let changed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (r2, c2) = (r.clone(), changed.clone());
        let th: Arc<Mutex<Option<std::thread::JoinHandle<()>>>> = Arc::default();
        let th2 = th.clone();
        r.hooks.lock().unwrap().inside = Some(Arc::new(move || {
            let (r3, c3) = (r2.clone(), c2.clone());
            *th2.lock().unwrap() = Some(std::thread::spawn(move || {
                r3.on_list_changed();
                c3.store(true, std::sync::atomic::Ordering::SeqCst);
            }));
            std::thread::sleep(Duration::from_millis(200));
        }));
        let seen = r.serialized(epoch, &CallWait::default(), |_| changed.load(std::sync::atomic::Ordering::SeqCst)).expect("current");
        assert!(!seen, "a list_changed completed between the epoch check and the capture");
        th.lock().unwrap().take().unwrap().join().unwrap();
        assert!(changed.load(std::sync::atomic::Ordering::SeqCst));
        assert!(r.serialized(epoch, &CallWait::default(), |_| ()).is_none(), "the capture's epoch is now superseded");
    }

    /// R-3 (P2-1): a reply accepted after a call's own deadline does not serve that call, even when the call finds it at once; a call
    /// that begins after it is served.
    #[test]
    fn a_reply_after_the_deadline_does_not_serve_the_call_that_timed_out() {
        let (r, sent) = ready(Duration::from_millis(150));
        let id = tracked_id(&sent);
        let r2 = r.clone();
        let waiter = std::thread::spawn(move || {
            let mut w = CallWait::default();
            let (snap, _) = r2.snapshot_for_call(&mut w, &|| false).unwrap();
            (snap.is_some(), w.expired())
        });
        // The reader is busy (holds the state) past the call's deadline, then completes the reply.
        std::thread::sleep(Duration::from_millis(30));
        let mut st = r.hold();
        std::thread::sleep(Duration::from_millis(250));
        assert!(r.complete_held(&mut st, &json!({"jsonrpc": "2.0", "id": id, "result": {"roots": [{"uri": "file:///a"}]}})));
        drop(st);
        let (served, expired) = waiter.join().unwrap();
        assert!(!served && expired, "the late reply served the call that timed out");
        assert!(r.snapshot_for_call(&mut CallWait::default(), &|| false).unwrap().0.is_some(), "a later call is served");
        // A capture past the deadline is told so.
        let mut w = CallWait { deadline: Some(Instant::now()) };
        let (_, epoch) = r.snapshot_for_call(&mut w, &|| false).unwrap();
        assert_eq!(r.serialized(epoch, &w, |late| late), Some(true));
    }

    /// R-4 (P2-3): a reply to the tracked id that is not a well-formed JSON-RPC 2.0 response ends the wait as unusable at once.
    #[test]
    fn a_malformed_reply_to_the_tracked_request_is_unusable() {
        for bad in [
            json!({"jsonrpc": "2.0", "result": {"roots": [{"uri": "file:///a"}]}, "error": {"code": 1, "message": "x"}}),
            json!({"jsonrpc": "1.0", "result": {"roots": [{"uri": "file:///a"}]}}),
            json!({"result": {"roots": [{"uri": "file:///a"}]}}),
            json!({"jsonrpc": "2.0"}),
        ] {
            let (r, sent) = ready(Duration::from_secs(5));
            let mut bad = bad;
            bad["id"] = tracked_id(&sent);
            assert!(r.on_response(&bad), "{bad}");
            let t = Instant::now();
            let (snap, _) = r.snapshot_for_call(&mut CallWait::default(), &|| false).unwrap();
            assert!(snap.is_none() && t.elapsed() < Duration::from_millis(500), "{bad}");
        }
        // A line with an id that answers nothing tracked and is not a response is left to the request path.
        let (r, _) = ready(Duration::from_secs(5));
        assert!(!r.on_response(&json!({"jsonrpc": "2.0", "id": 7})));
    }
}
