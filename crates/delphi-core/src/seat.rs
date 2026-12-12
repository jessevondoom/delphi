//! The driver seat (`specs/136` §3.2, amendment 136-A1): one console instance at a time drives a workspace. A console claims it
//! by sending `driver` in `hello` on both of its connections; the daemon decides each claim by [`Seat::admit`], one function under
//! one lock, row by row as the spec's table reads. A coordination rule, not a security boundary (§3.2 item 12).

use crate::proto::Scope;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::Notify;

/// Which caller may send `driver` or `take` in `hello` (136-A1 F3, as `specs/138a` §2.5 item 2 amends it): a console token, or an app
/// key that holds `control` (`grants` is the key's, read at its `app.hello`; ignored for every other scope). The one place the rule lives.
pub fn may_drive(scope: Scope, grants: &[String]) -> bool {
    match scope {
        Scope::Console => true,
        Scope::App => grants.iter().any(|g| g == "control"),
        _ => false,
    }
}

/// What the seat records as an app's holder (`specs/138a` §2.5 item 1): `app:` and the key's name, in the seat's `tty` field.
pub const APP_HOLDER: &str = "app:";

/// Requests that change state, checked on a driver connection against the seat's generation when they commit (§3.2 item 6): a card
/// answer, a turn, a cancel, `/ratify`, a setting, the budget and the permission mode, a rewind, a timer. Reads are not fenced.
/// `decision.reply` is left out: it waits for a model, and a take would wait behind it.
/// `app.task_submit` is the app's turn (`specs/138a` §2.5 item 5); `app.council_start`, `app.council_follow` and `app.digest_review` are
/// `specs/138b` §2.2 P2's acts that start or change work; `app.handoff_resume`, `app.session_new` and `app.mission_open` are P3's;
/// `app.recovery_resume` (resume the tasks a restart left) is P6's; `app.research_ask` and `app.research_continue` are P9's.
pub const FENCED: [&str; 34] = [
    "task.submit", "task.cancel", "session.new", "session.solo", "approval.resolve", "decision.resolve", "decision.confirm",
    "ratify.apply", "ratify.reject", "pending.ratify", "pending.discard", "pending.pass", "settings.set", "settings.accept",
    "settings.dismiss", "permissions.set", "permissions.revoke", "budget.set", "mission.rewind", "retro.accept", "retro.reject",
    "answer.accept", "timer.set", "timer.cancel", "app.task_submit", "app.council_start", "app.council_follow", "app.digest_review",
    "app.handoff_resume", "app.session_new", "app.mission_open", "app.recovery_resume", "app.research_ask", "app.research_continue",
];

/// The methods only a connection bound to the seat may send (136-A1 §12.2 item 1, F4), refused `driver_seat_required` without
/// `driver` once enforcement is on. Not here, because a caller that drives no console sends them (§3.2 item 11a): card answers
/// (`approval.resolve`, `decision.*`, which keep the card checks and the one-answer rule), `task.submit`, `task.cancel`,
/// `budget.set` and `permissions.set` (`delphi run`), timers (`delphi timers`), and every read. `app.task_submit` (`specs/138a` §2.5
/// item 5, added by D1) is a new method of the app socket and needs the seat from its first release, whatever `seat_required` says
/// ([`seat_required_now`]). `specs/138b` §2.2 P2 adds starting and following a Council (their console twins start work) and the digest
/// picks whose answer acts (`app.digest_review`), each from its first release; P3 adds resuming a host handoff (it starts a task), a new
/// session and reopening a mission (each changes what the driver works in); P6 adds resuming the tasks a restart left (it starts work).
/// P9 (§18.2 item 1) adds a research question and a continue, in every form (a new question, an expansion with `follows`, a continue):
/// each starts a research run. A cancel (`app.research_cancel`) needs no seat, as 138a's stops don't.
pub const SEAT_ONLY: [&str; 24] = [
    "session.new", "session.solo", "ratify.apply", "ratify.reject", "pending.ratify", "pending.discard", "pending.pass",
    "settings.set", "settings.accept", "settings.dismiss", "mission.rewind", "retro.accept", "retro.reject", "answer.accept",
    "app.task_submit", "app.council_start", "app.council_follow", "app.digest_review", "app.handoff_resume", "app.session_new", "app.mission_open",
    "app.recovery_resume", "app.research_ask", "app.research_continue",
];

/// Does `method` need a driver connection now? A console's seat-only method once enforcement is on (`enforced`, the version-skew
/// window of 136 §3.2 item 11); an app method on the list always, since no older client sends it (`specs/138a` §2.5 item 5).
pub fn seat_required_now(method: &str, enforced: bool) -> bool {
    SEAT_ONLY.contains(&method) && (enforced || method.starts_with("app."))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Command,
    Events,
}

impl Role {
    fn slot(self) -> usize {
        self as usize
    }
}

/// The `driver` object of a `hello` (§3.2 item 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub instance: String,
    pub role: Role,
    pub tty: String,
    pub generation: Option<u64>,
    pub daemon: Option<String>,
    pub take: bool,
}

impl Claim {
    /// Read `driver` from a `hello`'s params; `None` when it is absent, an error when it is malformed.
    pub fn from_params(params: &Value) -> Result<Option<Claim>, &'static str> {
        let d = &params["driver"];
        if d.is_null() {
            return Ok(None);
        }
        let instance = d["instance"].as_str().filter(|i| i.len() == 32 && i.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("driver.instance must be 32 hex digits")?;
        let role = match d["role"].as_str() {
            Some("command") => Role::Command,
            Some("events") => Role::Events,
            _ => return Err("driver.role must be `command` or `events`"),
        };
        let tty: String = d["tty"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(32).collect();
        Ok(Some(Claim { instance: instance.to_string(), role, tty, generation: d["generation"].as_u64(), daemon: d["daemon"].as_str().map(String::from), take: d["take"].as_bool() == Some(true) }))
    }

    pub fn to_json(&self) -> Value {
        let mut v = json!({"instance": self.instance, "role": match self.role { Role::Command => "command", Role::Events => "events" }, "tty": self.tty});
        if let Some(g) = self.generation {
            v["generation"] = json!(g);
        }
        if let Some(d) = &self.daemon {
            v["daemon"] = json!(d);
        }
        if self.take {
            v["take"] = json!(true);
        }
        v
    }
}

/// Read the `driver` object of an app's `app.hello` (`specs/138a` §2.5 item 1): 136 §3.2 item 2's object minus `tty`. The app's one
/// connection binds the `command` role, and its holder is recorded as `app:<key name>` (cut to 32 characters) whatever it sent.
/// `None` when there is no `driver`; an error when it is malformed, or when `take` is sent outside it.
pub fn app_claim(params: &Value, key: &str) -> Result<Option<Claim>, &'static str> {
    if !params["take"].is_null() {
        return Err("`take` goes inside `driver`");
    }
    if params["driver"].is_null() {
        return Ok(None);
    }
    let mut d = params["driver"].clone();
    let Some(o) = d.as_object_mut() else { return Err("`driver` is an object") };
    if o.get("role").is_some_and(|r| r != "command") {
        return Err("the app's connection binds the `command` role");
    }
    o.insert("role".into(), json!("command"));
    o.insert("tty".into(), json!(format!("{APP_HOLDER}{key}")));
    Claim::from_params(&json!({"driver": d}))
}

/// A fresh console instance id: 16 random bytes as 32 hex digits, made once per console process.
pub fn new_instance() -> std::io::Result<String> {
    Ok(crate::server::random_token()?[..32].to_string())
}

/// Who holds the seat, as a refusal names them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Holder {
    pub pid: Option<i32>,
    pub tty: String,
    /// RFC 3339.
    pub since: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Held(Holder),
    Lost,
}

/// What a granted claim did: its generation, the connections it closed, and, for a take, what it took over.
pub struct Granted {
    pub generation: u64,
    pub closed: Vec<Arc<Notify>>,
    /// `(from_tty, from_generation)` when the claim was a take from another instance.
    pub taken: Option<(String, u64)>,
}

struct Bound {
    client: u64,
    cut: Arc<Notify>,
}

/// The seat: the holder (or, when free, the last holder) and its generation, and at most one connection per role.
#[derive(Default)]
pub struct Seat {
    instance: Option<String>,
    generation: u64,
    holder: Holder,
    bound: [Option<Bound>; 2],
}

impl Seat {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn held(&self) -> bool {
        self.bound.iter().any(Option::is_some)
    }

    /// Who holds the seat now, when anyone does.
    pub fn holder(&self) -> Option<Holder> {
        self.held().then(|| self.holder.clone())
    }

    /// Is `client` bound to the seat at `generation` now? The fence's question (§3.2 item 6).
    pub fn current(&self, client: u64, generation: u64) -> bool {
        generation == self.generation && self.bound.iter().flatten().any(|b| b.client == client)
    }

    /// Decide a claim by §3.2 item 3's table, read top to bottom. `me` is this daemon's instance id; `client` and `cut` are the
    /// connection that claims and how to close it; `pid` its peer's; `now` RFC 3339.
    pub fn admit(&mut self, c: &Claim, me: &str, client: u64, cut: Arc<Notify>, pid: Option<i32>, now: &str) -> Result<Granted, Refusal> {
        // A generation from another daemon (a restart) is no generation; `take` is not implied.
        let presented = c.generation.filter(|_| c.daemon.as_deref() == Some(me));
        let same = self.instance.as_deref() == Some(c.instance.as_str());
        let held = self.held();
        let mut closed = Vec::new();
        let mut taken = None;
        match (held, same, presented) {
            // Free and this instance was the last holder: reclaimed at the last generation (F1), with or without it.
            (false, true, None) => {}
            (false, true, Some(g)) if g == self.generation => {}
            // Free: granted at a raised generation.
            (false, _, None) => self.grant(c, pid, now),
            // Free, any other generation: someone else held it since, or this daemon does not know it.
            (false, _, Some(_)) => return Err(Refusal::Lost),
            // Held by this instance: admitted (rebound at the current generation on a mismatch, F1).
            (true, true, _) => {}
            (true, false, _) if !c.take => return Err(Refusal::Held(self.holder.clone())),
            (true, false, None) => {
                taken = Some((self.holder.tty.clone(), self.generation));
                closed.extend(self.bound.iter_mut().filter_map(Option::take).map(|b| b.cut));
                self.grant(c, pid, now);
            }
            (true, false, Some(_)) => return Err(Refusal::Lost),
        }
        // At most one connection per role: an older one of the same role is closed first.
        if let Some(old) = self.bound[c.role.slot()].replace(Bound { client, cut }) {
            if old.client != client {
                closed.push(old.cut);
            }
        }
        Ok(Granted { generation: self.generation, closed, taken })
    }

    fn grant(&mut self, c: &Claim, pid: Option<i32>, now: &str) {
        self.generation += 1;
        self.instance = Some(c.instance.clone());
        self.holder = Holder { pid, tty: c.tty.clone(), since: now.to_string() };
    }

    /// A connection closed: unbound if it was bound. The seat is free when none is left; it keeps its last holder (F1).
    pub fn release(&mut self, client: u64) {
        for slot in self.bound.iter_mut() {
            if slot.as_ref().is_some_and(|b| b.client == client) {
                *slot = None;
            }
        }
    }
}

/// `since` (RFC 3339) as the refusal shows it: the local clock time, with the date when it is not today.
fn shown_since(since: &str) -> String {
    let now = crate::time::parse_rfc3339(&crate::time::now_rfc3339()).unwrap_or(0);
    crate::presence::local_since(since, now).unwrap_or_else(|| "earlier".into())
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

/// The refusal at start (§3.2 item 9). `selector` is §3.3 item 4's; a workspace outside the home gets no command. When the desktop
/// app holds the seat (`tty` is `app:<key name>`), the words of `specs/138a` §2.5 item 4.
pub fn held_at_start_text(name: &str, tty: &str, since: &str, selector: Option<&str>) -> String {
    let take = match selector {
        Some(s) => format!("take it over here with: delphi {s} --take"),
        None => "take it over here with --take".to_string(),
    };
    if let Some(key) = app_holder(tty) {
        return format!("The desktop app ({key}) is driving \"{}\" (since {}). Use the app, or {take}.", clean(name), shown_since(since));
    }
    format!("A console is already open for \"{}\" on {} (since {}). Use that one, or {take}. To watch without typing, use the desktop app.", clean(name), tty_or_unknown(tty), shown_since(since))
}

/// The line a console prints when its reconnect is refused because another console holds the seat (§3.2 item 9).
pub fn now_open_text(name: &str, tty: &str, since: &str) -> String {
    if let Some(key) = app_holder(tty) {
        return format!("The desktop app ({key}) is now driving \"{}\" (since {}). This one has stopped.", clean(name), shown_since(since));
    }
    format!("The console for \"{}\" is now open on {} (since {}). This one has stopped.", clean(name), tty_or_unknown(tty), shown_since(since))
}

/// The key name of an app holder (`app:<key name>`), cleaned, or `None` for a console's terminal.
fn app_holder(tty: &str) -> Option<String> {
    tty.strip_prefix(APP_HOLDER).map(clean).filter(|k| !k.is_empty())
}

fn tty_or_unknown(tty: &str) -> String {
    let t = clean(tty);
    if t.is_empty() { "another terminal".into() } else { t }
}

/// The holder a `driver_seat_held` refusal carries in its data, as `(tty, since)`.
pub fn holder_of(data: Option<&Value>) -> (String, String) {
    let d = data.cloned().unwrap_or(Value::Null);
    (d["tty"].as_str().unwrap_or("").to_string(), d["since"].as_str().unwrap_or("").to_string())
}

/// This process's terminal, for `driver.tty`: the name of the device on stdin, without `/dev/`.
pub fn own_tty() -> String {
    // SAFETY: `ttyname` returns a pointer to a static buffer or null; it is copied at once.
    let p = unsafe { libc::ttyname(0) };
    if p.is_null() {
        return String::new();
    }
    let s = unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned();
    s.strip_prefix("/dev/").unwrap_or(&s).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0";

    fn claim(inst: char, role: Role, generation: Option<u64>, take: bool) -> Claim {
        Claim { instance: inst.to_string().repeat(32), role, tty: format!("tty{inst}"), generation, daemon: generation.map(|_| ME.to_string()), take }
    }

    fn admit(s: &mut Seat, c: &Claim, client: u64) -> Result<(u64, usize), Refusal> {
        s.admit(c, ME, client, Arc::new(Notify::new()), Some(1), "2026-12-03T09:14:00Z").map(|g| (g.generation, g.closed.len()))
    }

    /// Every row of §3.2 item 3, with 136-A1's reclaim and rebind rows.
    #[test]
    fn specs_136_the_admission_table_row_by_row() {
        let mut s = Seat::default();
        // free, no generation: granted at a raised generation
        assert_eq!(admit(&mut s, &claim('a', Role::Command, None, false), 1), Ok((1, 0)));
        // held by this instance, no generation: the current one (the companion at start, or a lost reply)
        assert_eq!(admit(&mut s, &claim('a', Role::Events, None, false), 2), Ok((1, 0)));
        // held by this instance, the current generation, same role: the older connection is closed first
        assert_eq!(admit(&mut s, &claim('a', Role::Command, Some(1), false), 3), Ok((1, 1)));
        // held by this instance, another generation: rebound at the current one (F1)
        assert_eq!(admit(&mut s, &claim('a', Role::Command, Some(7), false), 4), Ok((1, 1)));
        // held by another instance, without take: refused, naming the holder
        assert!(matches!(admit(&mut s, &claim('b', Role::Command, None, false), 5), Err(Refusal::Held(h)) if h.tty == "ttya" && h.pid == Some(1)));
        assert!(matches!(admit(&mut s, &claim('b', Role::Command, Some(1), false), 5), Err(Refusal::Held(_))));
        // a restart: another daemon's generation counts as none, so it is a fresh claim without take
        let mut restarted = claim('b', Role::Command, Some(1), false);
        restarted.daemon = Some("e".repeat(32));
        assert!(matches!(admit(&mut s, &restarted, 5), Err(Refusal::Held(_))));
        // take, no generation: a new generation, every old connection closed
        assert_eq!(admit(&mut s, &claim('b', Role::Command, None, true), 6), Ok((2, 2)));
        // the displaced instance is refused, whatever it presents
        assert!(matches!(admit(&mut s, &claim('a', Role::Command, Some(1), false), 7), Err(Refusal::Held(h)) if h.tty == "ttyb"));
        // freed when the last bound connection closes; a stale close changes nothing
        s.release(4);
        assert!(s.held());
        s.release(6);
        assert!(!s.held());
        // free, the generation last granted, same instance: reclaimed at it
        assert_eq!(admit(&mut s, &claim('b', Role::Events, Some(2), false), 8), Ok((2, 0)));
        s.release(8);
        // free, this instance was the last holder, no generation: reclaimed, not raised (F1)
        assert_eq!(admit(&mut s, &claim('b', Role::Command, None, false), 9), Ok((2, 0)));
        s.release(9);
        // free, any other generation: lost
        assert_eq!(admit(&mut s, &claim('a', Role::Command, Some(1), false), 10), Err(Refusal::Lost));
        // free, another instance, no generation: granted at a raised generation
        assert_eq!(admit(&mut s, &claim('c', Role::Command, None, false), 11), Ok((3, 0)));
        assert!(s.current(11, 3) && !s.current(11, 2) && !s.current(9, 3));
    }

    #[test]
    fn specs_136_a_claim_is_read_strictly_and_its_terminal_is_cut_and_cleaned() {
        let ok = json!({"driver": {"instance": "a".repeat(32), "role": "events", "tty": format!("ttys0\u{1b}[2J{}", "x".repeat(60)), "generation": 3, "daemon": ME, "take": true}});
        let c = Claim::from_params(&ok).unwrap().unwrap();
        assert_eq!((c.role, c.generation, c.take, c.tty.chars().count()), (Role::Events, Some(3), true, 32));
        assert!(!c.tty.chars().any(char::is_control));
        assert_eq!(Claim::from_params(&json!({"token": "t"})), Ok(None));
        for bad in [json!({"instance": "zz", "role": "command"}), json!({"instance": "a".repeat(32), "role": "driver"})] {
            assert!(Claim::from_params(&json!({"driver": bad})).is_err());
        }
        assert_eq!(Claim::from_params(&json!({"driver": c.to_json()})).unwrap().unwrap(), c);
    }

    #[test]
    fn specs_136_ac_3_the_words_name_the_terminal_and_the_take_command() {
        let t = held_at_start_text("research", "ttys003", "2026-12-03T09:14:00Z", Some("--workspace research"));
        assert!(t.starts_with("A console is already open for \"research\" on ttys003 (since ") && t.ends_with("Use that one, or take it over here with: delphi --workspace research --take. To watch without typing, use the desktop app."), "{t}");
        let n = now_open_text("research", "ttys007", "2026-12-03T09:20:00Z");
        assert!(n.starts_with("The console for \"research\" is now open on ttys007 (since ") && n.ends_with("). This one has stopped."), "{n}");
        let control = ["read".to_string(), "control".to_string()];
        assert!(may_drive(Scope::Console, &[]) && [Scope::App, Scope::Host, Scope::Relay, Scope::Narrator].iter().all(|s| !may_drive(*s, &[])));
        assert!(may_drive(Scope::App, &control) && [Scope::Host, Scope::Relay, Scope::Narrator].iter().all(|s| !may_drive(*s, &control)));
        assert!(SEAT_ONLY.iter().all(|m| FENCED.contains(m)), "every seat-only method is fenced");
    }

    /// `specs/138a` §2.5 item 4: a console refused because the desktop app holds the seat names the app's key and the take command.
    #[test]
    fn spec_138a_ac_10_the_words_name_the_app_and_the_take_command() {
        let t = held_at_start_text("research", "app:app-7f3k2q", "2026-12-03T09:14:00Z", Some("--workspace research"));
        assert!(t.starts_with("The desktop app (app-7f3k2q) is driving \"research\" (since ") && t.ends_with("). Use the app, or take it over here with: delphi --workspace research --take."), "{t}");
        let n = now_open_text("research", "app:app-7f3k2q", "2026-12-03T09:20:00Z");
        assert!(n.starts_with("The desktop app (app-7f3k2q) is now driving \"research\" (since ") && n.ends_with("). This one has stopped."), "{n}");
        assert!(held_at_start_text("research", "app:", "", None).starts_with("A console is already open"), "no key name: a terminal's words");
    }

    /// `specs/138a` §2.5 item 1: the app's claim binds `command`, names `app:<key name>` as its holder whatever `tty` it sent, and
    /// keeps `take` inside `driver`. `app.task_submit` needs the seat whether or not the console's enforcement is on.
    #[test]
    fn spec_138a_ac_10_the_apps_claim_is_read_strictly() {
        let c = app_claim(&json!({"driver": {"instance": "a".repeat(32), "tty": "ttys001", "take": true}}), "app-7f3k2q").unwrap().unwrap();
        assert_eq!((c.role, c.tty.as_str(), c.take), (Role::Command, "app:app-7f3k2q", true));
        assert_eq!(app_claim(&json!({"name": "app-7f3k2q"}), "app-7f3k2q"), Ok(None));
        assert!(app_claim(&json!({"take": true}), "k").is_err() && app_claim(&json!({"driver": {"instance": "a".repeat(32), "role": "events"}}), "k").is_err());
        assert!(app_claim(&json!({"driver": {"instance": "zz"}}), "k").is_err() && app_claim(&json!({"driver": "x"}), "k").is_err());
        assert_eq!(app_claim(&json!({"driver": {"instance": "a".repeat(32)}}), &"k".repeat(60)).unwrap().unwrap().tty.chars().count(), 32);
        assert!(seat_required_now("app.task_submit", false) && !seat_required_now("settings.set", false) && seat_required_now("settings.set", true));
        assert!(!seat_required_now("app.task_cancel", true) && !seat_required_now("app.seat_release", true), "stopping work and releasing the seat need none");
    }

    /// `specs/138b` AC-2 (§3's table, slice P2): the new app methods that start or change work are on both lists from their first release,
    /// whatever `seat_required` says; the answers and the reads are on neither.
    #[test]
    fn spec_138b_ac_2_new_app_methods_are_on_the_seat_lists() {
        // `specs/138b` P6: resuming after a restart starts work; leaving it paused does not.
        for m in ["app.council_start", "app.council_follow", "app.digest_review", "app.handoff_resume", "app.session_new", "app.mission_open", "app.recovery_resume", "app.research_ask", "app.research_continue"] {
            assert!(SEAT_ONLY.contains(&m) && FENCED.contains(&m), "{m}");
            assert!(seat_required_now(m, false), "{m} needs the seat with enforcement off");
        }
        for m in ["app.decision_get", "app.decision_resolve", "app.digest_answer", "app.owed_list", "history.view", "app.notes_get", "app.handoff_list", "app.handoff_get", "app.missions_list", "app.session_context", "org.view", "app.recovery_pause", "app.kb_save", "app.settings_get", "app.research_running", "app.research_cancel"] {
            assert!(!SEAT_ONLY.contains(&m) && !FENCED.contains(&m) && !seat_required_now(m, true), "{m} needs no seat");
        }
    }
}
