//! Saying that a command is still at work (HOST-21, HOST-22): whole lines on stderr, never on stdout.
//!
//! `main` turns this on and `cli::run_until` brackets every command with [`begin`] and [`Running::end`]; until then (in the MCP server,
//! in a library call) every function here is silent. A command says what it is at with [`start`], runs programs through [`run`] or
//! [`output`], takes a file lock with [`lock`], reads typed or piped text with [`input`], and asks a person inside [`person`]. All of
//! them have a time limit except a person. One thread per command prints the lines and ends with it.
//!
//! The first Ctrl-C stops the work. Outside a [`hold`] the command ends at once; inside one it is asked to finish tidily ([`stopped`]).
//! A second Ctrl-C quits.

use std::fs::File;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Whether a command can pass one second, and what to say then.
pub enum Speed {
    /// Reads a few small files. Should it still pass one second, it says only that it is working.
    Quick,
    /// What it is doing, and what a stop leaves behind with what to run next.
    Slow(&'static str, &'static str),
}
use Speed::{Quick, Slow};

const AGAIN: &str = "Nothing was changed; run the same command again.";
const PARTS: &str = "Files already written are whole; run the same command again to finish.";

/// Every command of `cli::COMMANDS`, by name; a form that differs from its command is listed before it. A test fails when one is missing.
pub const SPEEDS: &[(&str, Speed)] = &[
    ("update", Slow("updating Delphi", "A working version is in use; run the same command again to finish.")),
    ("summary", Quick),
    ("plan", Quick),
    ("overview", Quick),
    ("audit-report", Quick),
    ("ext", Quick),
    ("handoff", Quick),
    ("setup", Slow("setting up Delphi", "No program is left half set up; run the same command again to finish.")),
    ("role", Slow("reading the role and what your library adds to it", AGAIN)),
    ("settings", Slow("reading what applies here", AGAIN)),
    ("share", Slow("working on the shared team files", "Run `delphi share verify` to see where the team files stand.")),
    ("bundle start", Quick),
    ("bundle make", Slow("checking and signing the bundle", "The folder is as it was; run the same command again.")),
    ("bundle take", Slow("copying the records", "What was copied is in the folder; run the same command again.")),
    ("package take", Slow("copying the findings", "What was copied is in the folder; run the same command again.")),
    ("package", Slow("checking and signing the package", "The folder is as it was; run the same command again.")),
    ("bundle", Slow("checking the bundle", "Run `delphi settings show` to see what is used.")),
    ("skill effect", Slow("running the six model calls", "Nothing was recorded; run the same command again.")),
    ("skill find", Slow("reading the skills", AGAIN)),
    ("skill list", Slow("reading the skills", AGAIN)),
    ("skill show", Slow("reading the skill", AGAIN)),
    ("skill", Quick),
    ("test", Slow("getting ready to run the project's tests", "Run `delphi test` again.")),
    ("quote", Slow("fetching the page", "Run the same command again.")),
    ("check change", Slow("reading what the branch changed", AGAIN)),
    ("check sources", Slow("reading the sources", AGAIN)),
    ("check reply", Slow("checking the reply", "Run the same command again; a reply is filed once.")),
    ("check", Slow("checking against the library", AGAIN)),
    ("lookup", Slow("asking the registries", "What was learned until then is in the records of the library; run the same command again for the rest.")),
    ("library", Slow("reading the library", AGAIN)),
    ("project", Slow("reading the project's files", "Run the same command again.")),
    ("decision", Slow("saving to the library", "Run `delphi decision list` to see whether it was saved.")),
    ("open", Slow("reading the open list", "Run `delphi open list` to see whether it was changed.")),
    ("finding", Slow("saving to the library", "Run `delphi library search` with its words to see whether it was saved.")),
    ("recall", Slow("reading the recorded lessons", "Run the same command again.")),
    ("cache", Slow("reading every library file", "The cache is rebuilt by the next search, or run the same command again.")),
    ("capture", Slow("capturing the source", "Run the same command again; if it says another capture did not finish, wait five minutes first.")),
    ("import", Slow("reading the old library", PARTS)),
    ("status", Slow("reading where this folder stands", AGAIN)),
    ("mcp", Quick),
    ("quota", Slow("asking the hosts for their usage", AGAIN)),
    ("ask", Slow("preparing the read", "Run the same command again.")),
    ("message wait", Slow("waiting for mail", "Nothing was marked read; run `delphi message wait` again.")),
    ("message", Slow("reading the messages", "Run `delphi message inbox` to see what was kept.")),
    ("spec show", Quick),
    ("spec review", Slow("working on the operator dashboard", "Files already written are whole; run the same command again.")),
    ("spec", Slow("reading the spec and the tests", AGAIN)),
    ("lines", Slow("counting lines", AGAIN)),
    ("help", Quick),
];

/// The declaration for a command line, if its command has one.
pub fn speed(name: &str, sub: Option<&str>) -> Option<&'static Speed> {
    let form = format!("{name} {}", sub.unwrap_or_default());
    SPEEDS.iter().find(|(n, _)| *n == form || *n == name).map(|(_, s)| s)
}

/// How long a pipe may send nothing (HOST-22), in seconds.
const INPUT_LIMIT: u32 = 60;
/// How long a program told to stop has to tidy up before it is killed.
const TIDY: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(20);

static ON: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static SIGNAL: AtomicI32 = AtomicI32::new(0);
/// Some work saw the stop and ended early.
static CUT: AtomicBool = AtomicBool::new(false);
static FILES: AtomicU64 = AtomicU64::new(0);
static STATE: Mutex<Option<State>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();

/// Let the commands of this process speak and handle Ctrl-C. Only `main` calls it.
pub fn enable() {
    ON.store(true, Ordering::Relaxed);
}

/// One second. A debug build's tests shorten it, and every interval with it; a release build has no such setting.
fn second() -> Duration {
    let set = if cfg!(debug_assertions) { std::env::var("DELPHI_NEXT_TEST_SECOND_MS").ok().and_then(|v| v.parse().ok()) } else { None };
    Duration::from_millis(set.filter(|ms| *ms > 0).unwrap_or(1000))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Show {
    /// A person's terminal.
    All,
    /// Captured output: the first line and the last.
    Ends,
    Nothing,
}

#[derive(Debug)]
struct Doing {
    id: u64,
    what: String,
    limit: Option<Duration>,
    kept: String,
    since: Instant,
    /// Done, and of how many.
    count: Option<(u64, u64)>,
    /// Bytes downloaded, and optional total from Content-Length.
    bytes: Option<(u64, Option<u64>)>,
    /// When a program this step waits for was last seen running.
    beat: Option<Instant>,
    said: bool,
}

#[derive(Debug)]
struct State {
    show: Show,
    second: Duration,
    begun: Instant,
    doing: String,
    kept: &'static str,
    steps: Vec<Doing>,
    next_id: u64,
    said_first: bool,
    last_line: Instant,
    /// The count and files read at the last line, to tell a moving count from a stalled one.
    seen: (u64, u64),
    paused: bool,
    /// The lines about limits passed, which are the last line of captured output.
    notes: Vec<String>,
    holds: usize,
    /// When the stop was noticed, and what the step at work then leaves behind.
    stop: Option<(Instant, String)>,
    /// The stop fell in a hold: the command ends by itself, and is waited for this long after it.
    tidying: Option<Instant>,
}

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn write_line(line: &str) {
    let _ = io::stderr().lock().write_all(format!("{line}\n").as_bytes());
}

fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn format_bytes(n: u64) -> String {
    if n >= 1024 * 1024 {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    } else if n >= 1024 {
        format!("{:.0} KB", n as f64 / 1024.0)
    } else {
        format!("{n} B")
    }
}

fn span(d: Duration, second: Duration) -> String {
    let secs = (d.as_secs_f64() / second.as_secs_f64()).round() as u64;
    match (secs / 60, secs % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}

impl State {
    fn new(show: Show, second: Duration, doing: String, kept: &'static str, now: Instant) -> Self {
        Self { show, second, begun: now, doing, kept, steps: Vec::new(), next_id: 0, said_first: false, last_line: now, seen: (0, 0), paused: false, notes: Vec::new(), holds: 0, stop: None, tidying: None }
    }

    fn opening(&self, step: Option<&Doing>) -> String {
        match step {
            Some(Doing { what, limit: Some(limit), .. }) => format!("{what} (up to {})...", span(*limit, self.second)),
            Some(step) => format!("{}...", step.what),
            None => format!("{}...", self.doing),
        }
    }

    /// The line due now, if one is.
    fn due(&mut self, now: Instant, files: u64) -> Option<String> {
        if self.paused || self.show == Show::Nothing {
            return None;
        }
        let age = now - self.begun;
        let step = self.steps.last();
        // Just inside the second, so that a person sees it within one.
        let fresh = self.second.mul_f64(0.9);
        let line = if !self.said_first {
            if age < fresh {
                return None;
            }
            // Captured output gets no second line, so its first names the whole wait and not a part of it.
            let whole = if self.show == Show::Ends { self.steps.iter().find(|s| s.limit.is_some()).or(self.steps.first()) } else { step };
            self.opening(whole)
        } else if self.show == Show::Ends {
            return None;
        } else if step.is_some_and(|s| !s.said && now - s.since >= fresh) {
            self.opening(step)
        } else {
            let every = self.second * if age < self.second * 60 { 10 } else { 30 };
            let quiet = now.saturating_duration_since(self.last_line);
            if quiet < every {
                return None;
            }
            self.progress(now, files, quiet)
        };
        self.said_first = true;
        self.last_line = now;
        self.seen = (self.steps.last().and_then(|s| s.count).map_or(0, |c| c.0), files);
        self.steps.iter_mut().for_each(|s| s.said = true);
        Some(line)
    }

    fn progress(&self, now: Instant, files: u64, quiet: Duration) -> String {
        let step = self.steps.last();
        let what = step.map_or(&self.doing, |s| &s.what);
        let spent = span(now - step.map_or(self.begun, |s| s.since), self.second);
        let spent = step.and_then(|s| s.limit).map_or(spent.clone(), |limit| format!("{spent} of up to {}", span(limit, self.second)));
        let sign = match step {
            Some(s) if s.beat.is_some_and(|b| now.saturating_duration_since(b) < self.second.max(POLL * 10)) => "still running".to_string(),
            Some(Doing { bytes: Some((done, total)), .. }) => match total {
                Some(t) if *t > 0 => format!("{} of {}", format_bytes(*done), format_bytes(*t)),
                _ => format_bytes(*done),
            },
            Some(Doing { count: Some((done, total)), .. }) => {
                let stalled = if *done == self.seen.0 { format!(", stalled for {}", span(quiet, self.second)) } else { String::new() };
                format!("{} of {} files{stalled}", thousands(*done), thousands(*total))
            }
            _ if files > 0 && files == self.seen.1 => format!("stalled at {} files read for {}", thousands(files), span(quiet, self.second)),
            _ if files > 0 => format!("{} files read", thousands(files)),
            _ => "still waiting".to_string(),
        };
        format!("{what}: {sign}, {spent}. Ctrl-C stops it")
    }

    fn kept_now(&self) -> String {
        self.steps.iter().rev().map(|s| s.kept.as_str()).find(|k| !k.is_empty()).unwrap_or(self.kept).to_string()
    }

    fn note_stop(&mut self, now: Instant) {
        if self.stop.is_none() {
            self.stop = Some((now, self.kept_now()));
        }
    }

    /// Whether a stopped command should end now: at once outside a hold; after a hold, when it has had time to end by itself.
    fn overdue(&mut self, now: Instant) -> bool {
        self.note_stop(now);
        let since = self.stop.as_ref().map_or(now, |(at, _)| *at);
        if self.holds > 0 {
            self.tidying = Some(now);
            return now - since > TIDY * 5;
        }
        self.tidying.is_none_or(|t| now.saturating_duration_since(t) > Duration::from_secs(1))
    }

    fn stop_line(&self, now: Instant) -> String {
        format!("stopped after {}. {}", span(now - self.begun, self.second), self.stop.as_ref().map_or(self.kept, |(_, k)| k))
    }
}

/// The thread of one command: a line when one is due, and the end of a command that was stopped.
fn watch() {
    let mut held = state();
    while let Some(s) = held.as_mut() {
        let now = Instant::now();
        let signal = SIGNAL.load(Ordering::Relaxed);
        if signal != 0 {
            if s.overdue(now) {
                if s.show != Show::Nothing {
                    write_line(&s.stop_line(now));
                }
                std::process::exit(128 + signal);
            }
        } else if let Some(line) = s.due(now, FILES.load(Ordering::Relaxed)) {
            write_line(&line);
        }
        held = WAKE.wait_timeout(held, POLL).unwrap_or_else(PoisonError::into_inner).0;
    }
}

extern "C" fn on_signal(signal: i32) {
    if SIGNAL.swap(signal, Ordering::Relaxed) != 0 {
        unsafe extern "C" {
            fn _exit(code: i32) -> !;
        }
        // SAFETY: `_exit` may be called from a signal handler.
        unsafe { _exit(128 + signal) }
    }
}

/// Interrupt, hang-up and terminate, unless the caller had them ignored (`nohup`).
fn catch_signals() {
    unsafe extern "C" {
        fn signal(signal: i32, handler: usize) -> usize;
    }
    const IGNORED: usize = 1;
    for number in [2, 1, 15] {
        // SAFETY: the handler touches one atomic and calls `_exit` only.
        unsafe {
            if signal(number, on_signal as extern "C" fn(i32) as usize) == IGNORED {
                signal(number, IGNORED);
            }
        }
    }
}

/// A command that is running. Nothing when this process, or this kind of call, keeps quiet and leaves signals alone.
pub struct Running(Option<std::thread::JoinHandle<()>>);

/// A command starts. A hook is the host's: no line, and its signals are not ours to answer.
pub fn begin(name: &str, sub: Option<&str>, hook: bool, json: bool) -> Running {
    if hook || !ON.load(Ordering::Relaxed) {
        return Running(None);
    }
    let show = match (io::stderr().is_terminal(), json) {
        (true, _) => Show::All,
        (false, true) => Show::Nothing,
        (false, false) => Show::Ends,
    };
    let (doing, kept) = match speed(name, sub) {
        Some(Slow(doing, kept)) => (doing.to_string(), *kept),
        _ => (format!("working on `{name}`"), AGAIN),
    };
    *state() = Some(State::new(show, second(), doing, kept, Instant::now()));
    ACTIVE.store(true, Ordering::Relaxed);
    catch_signals();
    Running(Some(std::thread::spawn(watch)))
}

impl Running {
    /// The command is over: the last line, no thread left, and the exit code, which a stop makes 130 (128 and the signal's number).
    pub fn end(self, code: i32) -> i32 {
        let Some(thread) = self.0 else { return code };
        let s = state().take();
        ACTIVE.store(false, Ordering::Relaxed);
        WAKE.notify_all();
        let _ = thread.join();
        let Some(mut s) = s else { return code };
        let now = Instant::now();
        let signal = SIGNAL.load(Ordering::Relaxed);
        let spent = span(now - s.begun, s.second);
        let last = if signal != 0 && code == 0 && !CUT.load(Ordering::Relaxed) {
            Some("it had finished before it could stop; the result stands".to_string())
        } else if signal != 0 {
            s.note_stop(now);
            Some(s.stop_line(now))
        } else if !s.notes.is_empty() {
            // A terminal has shown these already.
            (s.show == Show::Ends).then(|| s.notes.join(" "))
        } else {
            s.said_first.then(|| format!("{} {spent}", if code <= 1 { "done in" } else { "ended after" }))
        };
        if let Some(line) = last.filter(|_| s.show != Show::Nothing) {
            write_line(&line);
        }
        if signal != 0 { 128 + signal } else { code }
    }
}

/// Whether the person asked for a stop. Work that sees `true` is cut short, so the command no longer claims to have finished.
pub fn stopped() -> bool {
    let stop = SIGNAL.load(Ordering::Relaxed) != 0;
    if stop {
        CUT.store(true, Ordering::Relaxed);
    }
    stop
}

/// One file was read: the sign of life of a command that reads many.
pub fn file_read() {
    FILES.fetch_add(1, Ordering::Relaxed);
}

/// Something a command waits for. It ends when dropped.
pub struct Step(Option<u64>);

/// Say, should it last, that the command is now at `what`, and how long that may take.
pub fn start(what: impl Into<String>, limit: Option<Duration>) -> Step {
    if !ACTIVE.load(Ordering::Relaxed) {
        return Step(None);
    }
    let what = what.into().chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let mut held = state();
    let Some(s) = held.as_mut() else { return Step(None) };
    s.next_id += 1;
    let id = s.next_id;
    s.steps.push(Doing { id, what, limit, kept: String::new(), since: Instant::now(), count: None, bytes: None, beat: None, said: false });
    Step(Some(id))
}

impl Step {
    fn with(&self, f: impl FnOnce(&mut State, usize)) {
        let Some(id) = self.0 else { return };
        if let Some(s) = state().as_mut() {
            if let Some(at) = s.steps.iter().position(|d| d.id == id) {
                f(s, at);
            }
        }
    }

    /// What a stop or a limit here leaves behind, and what to run next.
    pub fn kept(self, kept: impl Into<String>) -> Self {
        self.with(|s, at| s.steps[at].kept = kept.into());
        self
    }

    pub fn count(&self, done: usize, total: usize) {
        self.with(|s, at| s.steps[at].count = Some((done as u64, total as u64)));
    }

    pub fn bytes(&self, done: u64, total: Option<u64>) {
        self.with(|s, at| s.steps[at].bytes = Some((done, total)));
    }

    /// The limit passed: say what was waited for, what is kept and what to run next.
    pub fn gave_up(&self) {
        self.with(|s, at| {
            let step = &s.steps[at];
            let kept = if step.kept.is_empty() { s.kept } else { &step.kept };
            let line = format!("gave up after {}: {}. {kept}", span(step.limit.unwrap_or(step.since.elapsed()), s.second), step.what);
            match s.show {
                Show::All => {
                    s.last_line = Instant::now();
                    write_line(&line);
                }
                Show::Ends | Show::Nothing => {}
            }
            s.notes.push(line);
        });
    }
}

impl Drop for Step {
    fn drop(&mut self) {
        self.with(|s, at| {
            if SIGNAL.load(Ordering::Relaxed) != 0 {
                s.note_stop(Instant::now());
            }
            s.steps.remove(at);
        });
    }
}

/// While held, a stop does not end the process: the code inside looks at [`stopped`] and leaves things tidy.
pub struct Hold(());

pub fn hold() -> Hold {
    if let Some(s) = state().as_mut() {
        s.holds += 1;
    }
    Hold(())
}

impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(s) = state().as_mut() {
            s.holds = s.holds.saturating_sub(1);
            if SIGNAL.load(Ordering::Relaxed) != 0 {
                s.tidying = Some(Instant::now());
            }
        }
    }
}

/// While held, the command waits for a person who has been told so: no lines, no limit, and the time is not counted.
pub struct Person(Instant);

pub fn person() -> Person {
    if let Some(s) = state().as_mut() {
        s.paused = true;
    }
    Person(Instant::now())
}

impl Drop for Person {
    fn drop(&mut self) {
        if let Some(s) = state().as_mut() {
            let away = self.0.elapsed();
            s.paused = false;
            s.begun += away;
            s.last_line += away;
            s.steps.iter_mut().for_each(|d| d.since += away);
        }
    }
}

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}
#[cfg(target_os = "macos")]
type PollCount = u32;
#[cfg(not(target_os = "macos"))]
type PollCount = std::ffi::c_ulong;

/// Wait up to `POLL` for something to read, or an end, on any of `fds`; which ones are ready.
fn ready(fds: &[i32]) -> Vec<bool> {
    unsafe extern "C" {
        fn poll(fds: *mut PollFd, count: PollCount, timeout: i32) -> i32;
    }
    let mut set: Vec<PollFd> = fds.iter().map(|fd| PollFd { fd: *fd, events: 1, revents: 0 }).collect();
    // SAFETY: `set` is a valid array of that length for the whole call.
    let n = unsafe { poll(set.as_mut_ptr(), set.len() as PollCount, POLL.as_millis() as i32) };
    set.iter().map(|p| n > 0 && p.revents != 0).collect()
}

/// How a program ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Exited(ExitStatus),
    /// It passed its time limit and was stopped.
    Limit,
    /// The person, or the caller's flag, asked for a stop.
    Stopped,
    /// It printed more than allowed and was stopped.
    TooMuch,
}

#[derive(Debug)]
pub struct Ran {
    pub end: End,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// The bounds of one program.
pub struct Bounds<'a> {
    /// Written to its stdin, which is then closed. Written beside the wait, so that a program that does not read it is stopped at its limit.
    pub input: &'a [u8],
    pub limit: Duration,
    pub max_bytes: u64,
    pub stop: Option<&'a AtomicBool>,
    /// The program writes both outputs straight into this file, in the order it wrote them, and none is kept in memory.
    pub into: Option<&'a File>,
}

pub(crate) fn signal_group(pid: u32, signal: i32) {
    unsafe extern "C" {
        fn killpg(group: i32, signal: i32) -> i32;
    }
    // SAFETY: a plain system call; the group is the child's own session.
    unsafe { killpg(pid as i32, signal) };
}

/// Give a program its own session, so that it and what it starts stop together and nothing it runs can ask a question at the terminal.
/// Only while this command answers Ctrl-C itself: a host that stops its hook or server reaches the program as before.
/// A program that runs `alone` has its own in every case.
pub(crate) fn own_session(cmd: &mut Command, alone: bool) -> bool {
    let own = alone || ACTIVE.load(Ordering::Relaxed);
    if own {
        unsafe extern "C" {
            fn setsid() -> i32;
        }
        // SAFETY: `setsid` may be called between fork and exec.
        unsafe {
            cmd.pre_exec(|| {
                setsid();
                Ok(())
            });
        }
    }
    own
}

/// Run a program to its end, its limit or a stop. The caller names the wait with [`start`].
pub fn run(cmd: &mut Command, bounds: &Bounds) -> io::Result<Ran> {
    run_in(cmd, bounds, false)
}

/// [`run`], with nothing it started left running, however it ended and whoever started this command (READ-2).
pub fn run_alone(cmd: &mut Command, bounds: &Bounds) -> io::Result<Ran> {
    run_in(cmd, bounds, true)
}

fn run_in(cmd: &mut Command, bounds: &Bounds, alone: bool) -> io::Result<Ran> {
    let _hold = hold();
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let stop = || stopped() || bounds.stop.is_some_and(|s| s.load(Ordering::Relaxed));
    if stop() {
        return Ok(Ran { end: End::Stopped, stdout, stderr });
    }
    let own = own_session(cmd, alone);
    let output = || bounds.into.map_or(Ok(Stdio::piped()), |file| file.try_clone().map(Stdio::from));
    let mut child = cmd.stdin(if bounds.input.is_empty() { Stdio::null() } else { Stdio::piped() }).stdout(output()?).stderr(output()?).spawn()?;
    if let Some(mut input) = child.stdin.take() {
        // Written beside the loop: a program that never reads must not hold this up past its limit. The write ends when the pipe does.
        let bytes = bounds.input.to_vec();
        std::thread::spawn(move || {
            let _ = input.write_all(&bytes);
        });
    }
    let mut pipes: Vec<(Box<dyn Read>, i32, bool)> = Vec::new();
    if let Some(p) = child.stdout.take() {
        let fd = p.as_raw_fd();
        pipes.push((Box::new(p), fd, true));
    }
    if let Some(p) = child.stderr.take() {
        let fd = p.as_raw_fd();
        pipes.push((Box::new(p), fd, false));
    }
    let begun = Instant::now();
    let mut beaten = begun;
    let mut buf = vec![0u8; 64 * 1024];
    let mut ending: Option<(End, Instant)> = None;
    let mut heard = begun;
    let mut exited = None;
    loop {
        if pipes.is_empty() {
            std::thread::sleep(Duration::from_millis(if bounds.into.is_some() { 20 } else { 1 }));
        } else {
            let fds: Vec<i32> = pipes.iter().map(|p| p.1).collect();
            for (at, _) in ready(&fds).into_iter().enumerate().filter(|(_, r)| *r).rev() {
                match pipes[at].0.read(&mut buf) {
                    Ok(0) | Err(_) => drop(pipes.remove(at)),
                    Ok(n) => {
                        heard = Instant::now();
                        if pipes[at].2 { &mut stdout } else { &mut stderr }.extend_from_slice(&buf[..n]);
                    }
                }
            }
        }
        let now = Instant::now();
        if exited.is_none() {
            exited = child.try_wait()?;
            if exited.is_some() {
                heard = now;
            }
        }
        if let Some(status) = exited {
            // Something it left running may hold the pipes open for ever; what it already said is taken, and no more is waited for.
            if pipes.is_empty() || now - heard > Duration::from_millis(500) || now - begun >= bounds.limit {
                if own && (alone || ending.is_some()) {
                    signal_group(child.id(), 9);
                }
                return Ok(Ran { end: ending.map_or(End::Exited(status), |(end, _)| end), stdout, stderr });
            }
            continue;
        }
        if now - beaten > Duration::from_millis(100) {
            beaten = now;
            if let Some(step) = state().as_mut().and_then(|s| s.steps.last_mut()) {
                step.beat = Some(now);
            }
        }
        match ending {
            Some((_, at)) if own && now - at > TIDY => signal_group(child.id(), 9),
            Some(_) => {}
            None => {
                ending = if stop() {
                    Some(End::Stopped)
                } else if now - begun >= bounds.limit {
                    Some(End::Limit)
                } else if (stdout.len() + stderr.len()) as u64 > bounds.max_bytes {
                    Some(End::TooMuch)
                } else {
                    None
                }
                .map(|end| (end, now));
                if ending.is_some() {
                    // Terminate first: git then removes its own lock files.
                    if own { signal_group(child.id(), 15) } else { child.kill()? }
                }
            }
        }
    }
}

/// `Command::output` with a name, a limit and a stop.
pub fn output(cmd: &mut Command, what: &str, limit: Duration, kept: &str) -> io::Result<Output> {
    let step = start(what, Some(limit)).kept(kept);
    let ran = run(cmd, &Bounds { input: &[], limit, max_bytes: u64::MAX, stop: None, into: None })?;
    match ran.end {
        End::Exited(status) => Ok(Output { status, stdout: ran.stdout, stderr: ran.stderr }),
        End::Limit => {
            step.gave_up();
            Err(io::Error::other(format!("no end within {}", span(limit, Duration::from_secs(1)))))
        }
        _ => Err(io::Error::other("stopped")),
    }
}

/// Take an exclusive lock on `file`; `false` when it is still held at the limit, or at a stop.
pub fn lock(file: &File, what: &str, limit: Duration) -> bool {
    unsafe extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
    }
    let until = Instant::now() + limit;
    let mut step = None;
    loop {
        // SAFETY: the descriptor stays open in `file`; LOCK_EX | LOCK_NB is a bounded try.
        if unsafe { flock(file.as_raw_fd(), 2 | 4) } == 0 {
            return true;
        }
        let step = step.get_or_insert_with(|| start(what, Some(limit)).kept(AGAIN));
        if stopped() {
            return false;
        }
        if Instant::now() >= until {
            step.gave_up();
            return false;
        }
        std::thread::sleep(POLL);
    }
}

/// [`lock`] for a look that will be tried again: a lock still held at the limit is no giving up, so nothing is said.
pub fn lock_quietly(file: &File, limit: Duration) -> bool {
    unsafe extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
    }
    let until = Instant::now() + limit;
    loop {
        // SAFETY: the descriptor stays open in `file`; LOCK_EX | LOCK_NB is a bounded try.
        if unsafe { flock(file.as_raw_fd(), 2 | 4) } == 0 {
            return true;
        }
        if stopped() || Instant::now() >= until {
            return false;
        }
        std::thread::sleep(POLL);
    }
}

/// Up to `max` bytes of standard input. A person is told what is wanted and how to end it; a pipe that sends nothing is given up (HOST-22).
pub fn input(max: u64) -> io::Result<Vec<u8>> {
    let mut stdin = io::stdin().lock();
    let mut bytes = Vec::new();
    if stdin.is_terminal() {
        let _step = start("waiting for your text", None).kept("Nothing was saved; run the same command again.");
        let _person = person();
        if let Some(s) = state().as_mut().filter(|s| s.show != Show::Nothing) {
            s.said_first |= s.show == Show::Ends;
            write_line("Waiting for your text. Type it, then press Ctrl-D.");
        }
        stdin.take(max).read_to_end(&mut bytes)?;
        return Ok(bytes);
    }
    let limit = second() * INPUT_LIMIT;
    let step = start("waiting for text on standard input", Some(limit)).kept("Nothing was saved. Send the text through the pipe, or give it as an argument.");
    let mut heard = Instant::now();
    while (bytes.len() as u64) < max {
        if ready(&[0])[0] {
            let got = stdin.fill_buf()?;
            let n = got.len().min((max - bytes.len() as u64) as usize);
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&got[..n]);
            stdin.consume(n);
            heard = Instant::now();
        } else if heard.elapsed() >= limit {
            step.gave_up();
            return Err(io::Error::other(format!("nothing arrived for {INPUT_LIMIT} s")));
        }
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEC: Duration = Duration::from_secs(1);

    fn at(show: Show) -> (State, Instant) {
        let t = Instant::now();
        (State::new(show, SEC, "reading the library".into(), AGAIN, t), t)
    }

    fn step(s: &mut State, what: &str, limit: Option<u64>, since: Instant) {
        s.next_id += 1;
        s.steps.push(Doing { id: s.next_id, what: what.into(), limit: limit.map(Duration::from_secs), kept: String::new(), since, count: None, bytes: None, beat: None, said: false });
    }

    /// Every line of the first `secs` seconds, ticking ten times a second.
    fn lines(s: &mut State, t: Instant, secs: u32, mut each: impl FnMut(&mut State, Instant, u32) -> u64) -> Vec<(u32, String)> {
        (0..secs * 10)
            .filter_map(|i| {
                let now = t + SEC / 10 * i;
                let files = each(s, now, i);
                s.due(now, files).map(|l| (i / 10, l))
            })
            .collect()
    }

    #[test]
    fn host_21_a_line_within_a_second_then_every_ten_then_every_thirty() {
        let (mut s, t) = at(Show::All);
        step(&mut s, "another model is reading", Some(300), t);
        let got = lines(&mut s, t, 125, |s, now, _| {
            s.steps[0].beat = Some(now);
            0
        });
        assert_eq!(got[0], (0, "another model is reading (up to 5 min)...".to_string()));
        assert_eq!(got[1].1, "another model is reading: still running, 11 s of up to 5 min. Ctrl-C stops it");
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), [0, 10, 20, 30, 40, 50, 80, 110]);
        assert!(got.iter().all(|g| !g.1.contains(['\n', '\r', '\u{1b}'])), "whole plain lines: {got:?}");
    }

    #[test]
    fn host_21_a_count_moves_or_is_called_stalled() {
        let (mut s, t) = at(Show::All);
        step(&mut s, "writing the library files", None, t);
        let got = lines(&mut s, t, 32, |s, _, i| {
            s.steps[0].count = Some((u64::from(i.min(150)) * 10, 12_100));
            0
        });
        assert!(got[1].1.starts_with("writing the library files: 1,090 of 12,100 files, 11 s"), "{got:?}");
        assert!(got[2].1.contains("1,500 of 12,100 files, 21 s"), "{got:?}");
        assert!(got[3].1.contains("1,500 of 12,100 files, stalled for 10 s, 31 s"), "{got:?}");
        let (mut s, t) = at(Show::All);
        let got = lines(&mut s, t, 22, |_, _, i| u64::from(i.min(110)));
        assert_eq!(got[0].1, "reading the library...");
        assert!(got[1].1.starts_with("reading the library: 109 files read"), "{got:?}");
    }

    #[test]
    fn host_21_captured_output_gets_the_whole_wait_once_and_json_gets_nothing() {
        let (mut s, t) = at(Show::Ends);
        step(&mut s, "asking three hosts", Some(50), t);
        step(&mut s, "asking Antigravity", Some(10), t);
        assert_eq!(lines(&mut s, t, 100, |_, _, _| 0), [(0, "asking three hosts (up to 50 s)...".to_string())]);
        let (mut s, t) = at(Show::Nothing);
        assert!(lines(&mut s, t, 100, |_, _, _| 0).is_empty());
    }

    #[test]
    fn host_21_a_short_step_is_not_named_and_a_person_is_not_interrupted() {
        let (mut s, t) = at(Show::All);
        assert!(s.due(t + SEC, 0).is_some());
        step(&mut s, "quick", None, t + SEC);
        assert_eq!(s.due(t + SEC + SEC / 2, 0), None);
        assert_eq!(s.due(t + SEC * 2, 0).as_deref(), Some("quick..."));
        s.paused = true;
        assert_eq!(s.due(t + SEC * 90, 0), None);
    }

    #[test]
    fn host_21_every_command_declares_whether_it_can_be_slow() {
        for c in crate::cli::COMMANDS {
            assert!(SPEEDS.iter().any(|(n, _)| *n == c.name), "`{}` is not in wait::SPEEDS: say whether it can pass one second", c.name);
        }
        for (n, speed) in SPEEDS {
            let name = n.split(' ').next().unwrap();
            assert!(crate::cli::COMMANDS.iter().any(|c| c.name == name), "`{n}` is no command");
            if let Slow(doing, kept) = speed {
                assert!(!doing.is_empty() && kept.ends_with('.'), "`{n}` says what it does, what a stop leaves and what to run");
            }
        }
        assert!(matches!(self::speed("spec", Some("show")), Some(Quick)) && matches!(self::speed("spec", Some("compile")), Some(Slow(..))));
    }

    #[test]
    fn host_21_a_program_past_its_limit_is_ended_with_what_it_said() {
        let t = Instant::now();
        let bounds = Bounds { input: b"", limit: Duration::from_millis(200), max_bytes: u64::MAX, stop: None, into: None };
        let ran = run(Command::new("sh").args(["-c", "echo said; exec sleep 20"]), &bounds).unwrap();
        assert_eq!((ran.end, ran.stdout.as_slice()), (End::Limit, b"said\n".as_slice()));
        // A program that ends but leaves another holding its output is not waited for.
        let bounds = Bounds { limit: Duration::from_secs(10), ..bounds };
        let ran = run(Command::new("sh").args(["-c", "echo said; sleep 3 & exit 0"]), &bounds).unwrap();
        assert!(matches!(ran.end, End::Exited(s) if s.success()) && ran.stdout == b"said\n");
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
    }

    /// The child of the next test: a command that is told to stop and does not.
    #[test]
    fn stubborn_command() {
        if std::env::var_os("DELPHI_NEXT_TEST_STUBBORN").is_some() {
            enable();
            let _running = begin("import", None, false, false);
            let _hold = hold();
            println!("ready");
            std::thread::sleep(Duration::from_secs(20));
        }
    }

    #[test]
    fn host_21_a_second_ctrl_c_quits_at_once() {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "wait::tests::stubborn_command", "--nocapture"])
            .env("DELPHI_NEXT_TEST_STUBBORN", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut out = io::BufReader::new(child.stdout.take().unwrap()).lines();
        assert!(out.any(|l| l.unwrap().contains("ready")));
        let interrupt = |pid: u32| assert!(Command::new("kill").args(["-INT", &pid.to_string()]).status().unwrap().success());
        interrupt(child.id());
        std::thread::sleep(Duration::from_millis(150));
        assert!(child.try_wait().unwrap().is_none(), "the first asks it to finish");
        let t = Instant::now();
        interrupt(child.id());
        assert_eq!(child.wait().unwrap().code(), Some(130));
        assert!(t.elapsed() < Duration::from_secs(2));
    }
}
