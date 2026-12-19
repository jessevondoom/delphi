//! The card code: how a terminal allow is proven (`specs/058` §26 / 058-A14, `specs/146` §18).
//!
//! A terminal allow is the 4-character code the daemon sent, through `approval.challenge`, to the console session that is allowed
//! to hold it. This module draws codes and keeps the per-request budget; [`crate::approval_gate`] decides who may be sent one and
//! checks an attempt in the broker's critical section.
//!
//! - **Drawing** (§26.3 item 5): four characters of a 31-character alphabet, from the operating system's random source by rejection
//!   sampling (a byte below 248 = 31 × 8 is taken modulo 31), so every value is equally likely; a code the request already drew is
//!   drawn again, so the n-th code has 923,522 − n equally likely values. A failing random source gives no code (app-only).
//! - **A request** is the card id. At most [`MAX_CODES`] cards of one request get a code; a replacement of a card (the same id
//!   raised again) voids the old code and keeps the strikes.
//! - **Strikes** (item 4): three wrong codes per request spend the budget, whichever client or connection sent them.
//! - The code is held in memory, bound to the card instance, and is never logged, recorded or shown in an error.

use std::collections::HashMap;
use std::sync::Mutex;

/// The 31 characters a code is drawn from: no `0`, `1`, `I`, `L` or `O`.
pub const ALPHABET: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
pub const CODE_LEN: usize = 4;
/// At most this many cards of one request get a code; after that a replacement is app-only at the terminal.
pub const MAX_CODES: usize = 8;
/// Wrong codes one request tolerates.
pub const STRIKES: u8 = 3;

/// A source of random bytes: fills the buffer, or reports that it cannot.
pub type Rng = fn(&mut [u8]) -> bool;

/// The operating system's secure random source.
pub fn os_random(buf: &mut [u8]) -> bool {
    #[cfg(unix)]
    {
        // SAFETY: `buf` is a live, writable buffer; `getentropy` accepts at most 256 bytes and every caller here asks for fewer.
        buf.len() <= 256 && unsafe { libc::getentropy(buf.as_mut_ptr().cast(), buf.len()) } == 0
    }
    #[cfg(not(unix))]
    {
        let _ = buf;
        false
    }
}

/// The text a line is matched on: case and spaces ignored.
pub fn normalize(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_ascii_uppercase()).collect()
}

/// Whether the text is shaped like a code (four alphabet characters, ignoring case and spaces).
pub fn code_shaped(s: &str) -> bool {
    let n = normalize(s);
    n.len() == CODE_LEN && n.bytes().all(|b| ALPHABET.contains(&b))
}

/// Draw one code by rejection sampling, excluding the codes already drawn for the request. `None` when the source fails.
pub fn draw(rng: Rng, excluded: &[String]) -> Option<String> {
    for _ in 0..64 {
        let mut code = String::with_capacity(CODE_LEN);
        let mut rounds = 0;
        while code.len() < CODE_LEN {
            rounds += 1;
            if rounds > 32 {
                return None;
            }
            let mut b = [0u8; 16];
            if !rng(&mut b) {
                return None;
            }
            for x in b {
                // 248 = 31 * 8: bytes 248..=255 would make the first values likelier, so they are thrown away.
                if x < 248 && code.len() < CODE_LEN {
                    code.push(ALPHABET[(x % 31) as usize] as char);
                }
            }
        }
        if !excluded.contains(&code) {
            return Some(code);
        }
    }
    None
}

/// Constant-time equality of two same-purpose texts.
pub fn ct_equal(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[derive(Default)]
struct Request {
    /// Every code drawn for this request, to exclude from the next draw.
    codes: Vec<String>,
    strikes: u8,
}

struct Live {
    /// The console session that received the challenge.
    session: u64,
    code: String,
    /// The card instance the code was drawn for.
    instance: String,
    withdrawn: bool,
}

#[derive(Default)]
struct State {
    reqs: HashMap<String, Request>,
    live: HashMap<String, Live>,
}

/// Why no code is sent, or why an attempt is refused. [`CodeRefusal::reason`] is what the RPC says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeRefusal {
    /// No code is sent: the card is app-only (random source failed, 8 codes drawn, budget spent, another session holds the code, or
    /// the challenge was withdrawn).
    NoTerminalEvidence,
    CardReplaced,
    WrongSession,
    StrikesSpent,
    Mismatch,
}

impl CodeRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            CodeRefusal::NoTerminalEvidence => "no_terminal_evidence",
            CodeRefusal::CardReplaced => "card_replaced",
            CodeRefusal::WrongSession => "wrong_session",
            CodeRefusal::StrikesSpent => "strikes_spent",
            CodeRefusal::Mismatch => "card_code_mismatch",
        }
    }
}

/// The codes and strikes of every pending request.
pub struct Challenges {
    state: Mutex<State>,
    rng: Rng,
}

impl Challenges {
    pub fn new() -> Self {
        Self { state: Mutex::new(State::default()), rng: os_random }
    }

    /// A source of randomness chosen by a test.
    #[cfg(test)]
    pub fn with_rng(rng: Rng) -> Self {
        Self { state: Mutex::new(State::default()), rng }
    }

    /// A card was raised (or raised again): the request keeps its strikes and its drawn codes, the previous code stops working.
    pub fn raised(&self, card_id: &str) {
        let mut st = self.state.lock().unwrap();
        st.reqs.entry(card_id.to_string()).or_default();
    }

    /// The request ended (answered, denied, timed out): nothing of it is kept.
    pub fn end(&self, card_id: &str) {
        let mut st = self.state.lock().unwrap();
        st.reqs.remove(card_id);
        st.live.remove(card_id);
    }

    /// The code for `session`, drawn now if the request has none for this card instance. The same session asking again gets the same
    /// code; another session, a withdrawn challenge, a spent budget, the 9th card or a failing random source gets none.
    pub fn offer(&self, card_id: &str, instance: &str, session: u64) -> Result<String, CodeRefusal> {
        let mut st = self.state.lock().unwrap();
        let Some(req) = st.reqs.get(card_id) else { return Err(CodeRefusal::NoTerminalEvidence) };
        if req.strikes >= STRIKES {
            return Err(CodeRefusal::NoTerminalEvidence);
        }
        if let Some(l) = st.live.get(card_id).filter(|l| l.instance == instance) {
            return if l.session == session && !l.withdrawn { Ok(l.code.clone()) } else { Err(CodeRefusal::NoTerminalEvidence) };
        }
        // The cap is on codes drawn, counted directly: a 9th draw is never made, whatever the replacements in between.
        if req.codes.len() >= MAX_CODES {
            return Err(CodeRefusal::NoTerminalEvidence);
        }
        let Some(code) = draw(self.rng, &req.codes) else { return Err(CodeRefusal::NoTerminalEvidence) };
        st.reqs.get_mut(card_id).expect("checked above").codes.push(code.clone());
        st.live.insert(card_id.to_string(), Live { session, code: code.clone(), instance: instance.to_string(), withdrawn: false });
        Ok(code)
    }

    /// End the challenge for good, if `session` is the one that received it. Whether it was acknowledged.
    /// With `instance`, only that generation's challenge is ended: a withdraw meant for an earlier card never ends a later one's.
    pub fn withdraw(&self, card_id: &str, session: u64, instance: Option<&str>) -> bool {
        let mut st = self.state.lock().unwrap();
        match st.live.get_mut(card_id) {
            Some(l) if l.session == session && instance.is_none_or(|i| i == l.instance) => {
                l.withdrawn = true;
                true
            }
            _ => false,
        }
    }

    /// The checks of an attempt that come before the code is compared, in the order the spec lists them: the code's instance is the
    /// card's current one, the session received it and did not withdraw it, and the strikes are not spent.
    pub fn precheck(&self, card_id: &str, instance: &str, session: u64) -> Result<(), CodeRefusal> {
        let st = self.state.lock().unwrap();
        let Some(l) = st.live.get(card_id) else { return Err(CodeRefusal::WrongSession) };
        if l.instance != instance {
            return Err(CodeRefusal::CardReplaced);
        }
        if l.session != session {
            return Err(CodeRefusal::WrongSession);
        }
        if l.withdrawn {
            return Err(CodeRefusal::NoTerminalEvidence);
        }
        if st.reqs.get(card_id).is_none_or(|r| r.strikes >= STRIKES) {
            return Err(CodeRefusal::StrikesSpent);
        }
        Ok(())
    }

    /// Compare in constant time. A mismatch spends a strike; a match spends nothing.
    pub fn compare(&self, card_id: &str, typed: &str) -> Result<(), CodeRefusal> {
        let mut st = self.state.lock().unwrap();
        let Some(code) = st.live.get(card_id).map(|l| l.code.clone()) else { return Err(CodeRefusal::WrongSession) };
        if ct_equal(&normalize(typed), &code) {
            return Ok(());
        }
        if let Some(r) = st.reqs.get_mut(card_id) {
            r.strikes = r.strikes.saturating_add(1);
        }
        Err(CodeRefusal::Mismatch)
    }

    /// Strikes spent so far (for the audit record; never the code).
    pub fn strikes(&self, card_id: &str) -> u8 {
        self.state.lock().unwrap().reqs.get(card_id).map_or(0, |r| r.strikes)
    }
}

impl Default for Challenges {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_code_is_four_alphabet_characters_and_matching_ignores_case_and_spaces() {
        let c = draw(os_random, &[]).unwrap();
        assert!(code_shaped(&c) && c.len() == 4, "{c}");
        assert!(code_shaped("4k q7") && code_shaped("4KQ7") && !code_shaped("4KQ") && !code_shaped("4KQ0") && !code_shaped("4KQ7 x"));
        assert_eq!(normalize(" 4k Q7 "), "4KQ7");
    }

    #[test]
    fn a_byte_at_or_above_248_is_thrown_away_and_a_failing_source_gives_no_code() {
        // 255 would bias the first characters; 0 is `2`. Only the low bytes are used.
        fn bytes(b: &mut [u8]) -> bool {
            for (i, x) in b.iter_mut().enumerate() {
                *x = if i % 2 == 0 { 255 } else { 0 };
            }
            true
        }
        assert_eq!(draw(bytes, &[]).unwrap(), "2222");
        assert!(draw(|_| false, &[]).is_none());
        assert!(Challenges::with_rng(|_| false).offer("c", "i", 1).is_err());
    }

    #[test]
    fn every_value_of_the_alphabet_is_reachable_and_equally_likely_over_a_whole_byte_range() {
        let mut seen = [0usize; 31];
        for x in 0u8..248 {
            seen[(x % 31) as usize] += 1;
        }
        assert!(seen.iter().all(|n| *n == 8), "31 x 8 = 248, so no value is likelier");
    }

    static N: AtomicUsize = AtomicUsize::new(0);
    /// A source that returns the same bytes `n` times and then fresh ones: a replacement draw that equals an earlier code.
    fn collide(b: &mut [u8]) -> bool {
        let n = N.fetch_add(1, Ordering::SeqCst);
        // 8 calls of "all zeros" (= 2222), then calls of increasing bytes
        for x in b.iter_mut() {
            *x = if n < 8 { 0 } else { (n % 200) as u8 };
        }
        true
    }

    #[test]
    fn a_replacement_draw_that_equals_an_earlier_code_of_the_request_is_drawn_again() {
        N.store(0, Ordering::SeqCst);
        let ch = Challenges::with_rng(collide);
        ch.raised("c");
        let first = ch.offer("c", "i1", 1).unwrap();
        assert_eq!(first, "2222");
        let mut seen = vec![first];
        for n in 2..=MAX_CODES {
            ch.raised("c");
            let code = ch.offer("c", &format!("i{n}"), 1).unwrap();
            assert!(!seen.contains(&code), "{code} repeats an earlier code of the request");
            seen.push(code);
        }
        // the 9th card of the request is app-only
        ch.raised("c");
        assert_eq!(ch.offer("c", "i9", 1), Err(CodeRefusal::NoTerminalEvidence));
    }

    #[test]
    fn three_wrong_codes_spend_the_budget_across_sessions_and_a_replacement_keeps_it() {
        let ch = Challenges::new();
        ch.raised("c");
        let code = ch.offer("c", "i1", 1).unwrap();
        let wrong = if code == "2222" { "3333" } else { "2222" };
        assert_eq!(ch.compare("c", wrong), Err(CodeRefusal::Mismatch));
        assert_eq!(ch.compare("c", wrong), Err(CodeRefusal::Mismatch));
        ch.raised("c");
        let again = ch.offer("c", "i2", 2).unwrap();
        let wrong = if again == "2222" { "3333" } else { "2222" };
        assert_eq!(ch.compare("c", wrong), Err(CodeRefusal::Mismatch));
        assert_eq!(ch.strikes("c"), 3);
        assert_eq!(ch.precheck("c", "i2", 2), Err(CodeRefusal::StrikesSpent));
        assert_eq!(ch.offer("c", "i3", 2), Err(CodeRefusal::NoTerminalEvidence));
    }

    #[test]
    fn another_session_a_withdrawn_challenge_and_an_old_instance_are_refused() {
        let ch = Challenges::new();
        ch.raised("c");
        let code = ch.offer("c", "i1", 1).unwrap();
        assert_eq!(ch.offer("c", "i1", 1).unwrap(), code, "the same session asking again gets the same code");
        assert_eq!(ch.offer("c", "i1", 2), Err(CodeRefusal::NoTerminalEvidence));
        assert_eq!(ch.precheck("c", "i1", 2), Err(CodeRefusal::WrongSession));
        assert_eq!(ch.precheck("c", "i2", 1), Err(CodeRefusal::CardReplaced));
        assert!(!ch.withdraw("c", 2, None), "only the session that received it can withdraw");
        assert!(ch.withdraw("c", 1, None));
        assert_eq!(ch.precheck("c", "i1", 1), Err(CodeRefusal::NoTerminalEvidence));
        assert_eq!(ch.offer("c", "i1", 1), Err(CodeRefusal::NoTerminalEvidence));
    }
    #[test]
    fn the_cap_counts_codes_drawn_and_a_withdraw_names_its_generation() {
        let ch = Challenges::new();
        // replacements nobody asked a code for do not use up the cap: eight draws are made, the ninth is not
        for n in 1..=20 {
            ch.raised("c");
            if n % 2 == 0 && n <= 16 {
                assert!(ch.offer("c", &format!("i{n}"), 1).is_ok(), "draw {}", n / 2);
            }
        }
        assert_eq!(ch.offer("c", "i18", 1), Err(CodeRefusal::NoTerminalEvidence), "the 9th draw is refused");
        let ch = Challenges::new();
        ch.raised("w");
        ch.offer("w", "old", 1).unwrap();
        ch.raised("w");
        let code = ch.offer("w", "new", 1).unwrap();
        assert!(!ch.withdraw("w", 1, Some("old")), "a withdraw for the earlier card does not end the later one");
        assert_eq!(ch.offer("w", "new", 1).unwrap(), code);
        assert!(ch.withdraw("w", 1, Some("new")));
    }
}
