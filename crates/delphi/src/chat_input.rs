//! The line console's one terminal reader (`specs/058` §27.3 item 3, `specs/146` §19.1 item 4).
//!
//! One thread performs every read of the terminal and both discards, in one order, so a discard happens only between reads. Its
//! reads are non-blocking (`poll`, at most 50 ms), so an idle terminal never stalls a discard. Each prompt has a generation: right
//! after its prompt is printed (`arm`) the reader discards its own buffer, partial line included, and the terminal's input
//! (`tcflush`), and again when the 300 ms focus guard ends by a monotonic clock. A line is stamped, when its first byte was read,
//! with the generation whose second discard had completed; only a line stamped with its own card's generation can answer it.

use std::io::Read;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(50);

/// A line the reader read, with when, and the generation whose second discard had completed when its first byte was read.
pub struct Line {
    pub text: String,
    pub at: Instant,
    pub armed: u64,
}

#[derive(Default)]
struct State {
    /// The generation whose second discard completed and whose discards both succeeded. 0 while a new prompt is in its guard.
    armed: u64,
    /// The generation for which a discard failed: that card cannot be allowed from the terminal.
    failed: u64,
}

/// What a line may do to the card of generation `generation`.
#[derive(Debug, PartialEq, Eq)]
pub enum Usable {
    Yes,
    /// Read before the generation's second discard (or for another generation): never an answer.
    TooSoon,
    /// A discard failed: the card can't be allowed from this terminal.
    FlushFailed,
}

enum Cmd {
    Arm(u64),
}

pub struct Reader {
    cmd: Sender<Cmd>,
    state: Arc<Mutex<State>>,
}

impl Reader {
    /// Start the reader on `fd`. `deliver` gets each line and `end` is called once when the input ends. `guard` is the focus guard.
    pub fn spawn(fd: i32, guard: Duration, deliver: impl Fn(Line) + Send + Sync + 'static, end: impl Fn() + Send + 'static) -> Reader {
        let (cmd, rx) = std::sync::mpsc::channel();
        let state = Arc::new(Mutex::new(State::default()));
        let st = state.clone();
        std::thread::spawn(move || run(fd, guard, rx, st, Arc::new(deliver), end));
        Reader { cmd, state }
    }

    /// A prompt of generation `generation` was just printed: discard now, and again when the guard ends.
    pub fn arm(&self, generation: u64) {
        // Anything armed earlier no longer covers a new prompt, whether or not the reader thread has run yet.
        self.state.lock().unwrap().armed = 0;
        let _ = self.cmd.send(Cmd::Arm(generation));
    }

    /// Whether a line stamped `armed` may answer the card of generation `generation`.
    pub fn usable(&self, generation: u64, armed: u64) -> Usable {
        let st = self.state.lock().unwrap();
        if st.failed == generation {
            Usable::FlushFailed
        } else if generation != 0 && armed == generation {
            Usable::Yes
        } else {
            Usable::TooSoon
        }
    }
}

/// `tcflush(TCIFLUSH)` on `fd`. `n` is 1 for the discard at the prompt and 2 for the one at the end of the guard; a debug build
/// reads `DELPHI_CHAT_TEST_TCFLUSH_FAIL` (that number, or `1,2`) to fail one, which can only take an answer away.
fn flush(fd: i32, n: u32) -> bool {
    #[cfg(debug_assertions)]
    if std::env::var("DELPHI_CHAT_TEST_TCFLUSH_FAIL").is_ok_and(|v| v.split(',').any(|x| x.trim() == n.to_string())) {
        return false;
    }
    let _ = n;
    // SAFETY: `tcflush` only drops queued input of a terminal descriptor.
    unsafe { libc::tcflush(fd, libc::TCIFLUSH) == 0 }
}

/// A debug build reads `DELPHI_CHAT_TEST_DELIVER_DELAY_MS` and hands each line over that long after it was read (the read itself is
/// not delayed). It can only make a line later.
fn delivery_delay() -> Option<Duration> {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("DELPHI_CHAT_TEST_DELIVER_DELAY_MS").ok().and_then(|v| v.parse::<u64>().ok()) {
        return Some(Duration::from_millis(ms));
    }
    None
}

fn readable(fd: i32, wait: Duration) -> bool {
    let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
    // SAFETY: one valid pollfd.
    let n = unsafe { libc::poll(&mut p, 1, wait.as_millis() as libc::c_int) };
    n > 0 && p.revents != 0
}

fn run(fd: i32, guard: Duration, rx: Receiver<Cmd>, st: Arc<Mutex<State>>, deliver: Arc<dyn Fn(Line) + Send + Sync>, end: impl Fn()) {
    let mut buf: Vec<u8> = Vec::new();
    // The generation stamp of the line being read, taken when its first byte came in.
    let mut stamp: Option<u64> = None;
    let mut pending: Option<(u64, Instant)> = None;
    let mut ok = true;
    let mut file = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(libc::dup(fd)) };
    let armed_now = |st: &Arc<Mutex<State>>| st.lock().unwrap().armed;
    loop {
        while let Ok(Cmd::Arm(g)) = rx.try_recv() {
            buf.clear();
            stamp = None;
            ok = flush(fd, 1);
            let mut s = st.lock().unwrap();
            s.armed = 0;
            s.failed = if ok { 0 } else { g };
            pending = Some((g, Instant::now() + guard));
        }
        if let Some((g, deadline)) = pending {
            if Instant::now() >= deadline {
                buf.clear();
                stamp = None;
                ok = flush(fd, 2) && ok;
                let mut s = st.lock().unwrap();
                if ok {
                    s.armed = g;
                } else {
                    s.failed = g;
                }
                pending = None;
                continue;
            }
        }
        let wait = pending.map_or(POLL, |(_, d)| d.saturating_duration_since(Instant::now()).min(POLL));
        if !readable(fd, wait) {
            continue;
        }
        let mut chunk = [0u8; 1024];
        match file.read(&mut chunk) {
            Ok(0) | Err(_) => {
                end();
                return;
            }
            Ok(n) => {
                if buf.is_empty() {
                    stamp = Some(armed_now(&st));
                }
                buf.extend_from_slice(&chunk[..n]);
            }
        }
        while let Some(i) = buf.iter().position(|b| *b == b'\n') {
            let rest = buf.split_off(i + 1);
            let line = Line { text: String::from_utf8_lossy(&buf).into_owned(), at: Instant::now(), armed: stamp.unwrap_or(0) };
            buf = rest;
            stamp = if buf.is_empty() { None } else { Some(armed_now(&st)) };
            match delivery_delay() {
                Some(d) => {
                    let deliver = deliver.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(d);
                        deliver(line);
                    });
                }
                None => deliver(line),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::mpsc::channel;

    /// A pseudo-terminal pair: (master, slave).
    fn pty() -> (std::fs::File, i32) {
        let (mut m, mut s) = (0, 0);
        // SAFETY: openpty fills two descriptors.
        assert_eq!(unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) }, 0);
        (unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(m) }, s)
    }

    #[test]
    fn spec_146_a8_the_second_discard_makes_only_later_lines_answers_and_an_idle_terminal_does_not_delay_it() {
        let (mut master, slave) = pty();
        let (tx, rx) = channel::<Line>();
        let tx = Mutex::new(tx);
        let guard = Duration::from_millis(200);
        let r = Reader::spawn(slave, guard, move |l| tx.lock().unwrap().send(l).unwrap(), || {});
        // typed before the prompt, and a partial line finished after it
        master.write_all(b"y\nye").unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let armed_at = Instant::now();
        r.arm(1);
        std::thread::sleep(Duration::from_millis(60));
        master.write_all(b"s\n").unwrap();
        let queued = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!((queued.text.as_str(), r.usable(1, queued.armed)), ("y\n", Usable::TooSoon), "read before the prompt");
        let early = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(early.text, "s\n", "the partial typed before the prompt was discarded, so it cannot be finished: {:?}", early.text);
        assert_eq!(r.usable(1, early.armed), Usable::TooSoon, "read inside the guard");
        // idle: the second discard lands within the poll interval of the guard's end
        std::thread::sleep(guard.saturating_sub(armed_at.elapsed()) + Duration::from_millis(80));
        master.write_all(b"y\n").unwrap();
        let late = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!((late.text.as_str(), r.usable(1, late.armed)), ("y\n", Usable::Yes), "typed after the guard's discard");
        // A replacement card. Its first discard may run after this write and drop the line, which is right, so none is waited for.
        r.arm(2);
        master.write_all(b"y\n").unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        while r.state.lock().unwrap().armed != 2 {
            assert!(Instant::now() < end, "the second discard never came");
            std::thread::sleep(Duration::from_millis(5));
        }
        // One thread reads, hands over and discards, so a line read before the second discard is here by now: it answers neither card.
        for stale in rx.try_iter() {
            assert_eq!((r.usable(1, stale.armed), r.usable(2, stale.armed)), (Usable::TooSoon, Usable::TooSoon));
        }
        master.write_all(b"n\n").unwrap();
        let late = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!((late.text.as_str(), r.usable(1, late.armed), r.usable(2, late.armed)), ("n\n", Usable::TooSoon, Usable::Yes));
    }

    #[test]
    fn spec_146_a8_a_failing_discard_leaves_the_card_without_a_terminal_yes() {
        // a pipe has no terminal queue: tcflush fails, which is how a failing discard looks
        let mut fds = [0i32; 2];
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let (tx, rx) = channel::<Line>();
        let tx = Mutex::new(tx);
        let r = Reader::spawn(fds[0], Duration::from_millis(50), move |l| tx.lock().unwrap().send(l).unwrap(), || {});
        r.arm(1);
        std::thread::sleep(Duration::from_millis(200));
        let mut w = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(fds[1]) };
        w.write_all(b"y\n").unwrap();
        let l = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(r.usable(1, l.armed), Usable::FlushFailed);
    }
}
