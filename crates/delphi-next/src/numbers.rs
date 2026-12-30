//! The one reading of numbers (CHK-6), for pages, claims, findings and `--answer`, and the notes that come of it: one line on what was
//! rounded for every check, and the closer look of `--strict` (CHK-24).

use crate::check::{Finding, Level};
use crate::markers;
use std::sync::{Arc, OnceLock};

/// Text a statement cites, with the line its first line has in the source. A quote the statement carries stands beside its words.
#[derive(Clone)]
pub struct Text {
    pub label: String,
    pub first: usize,
    pub body: Arc<Body>,
    pub quote: bool,
}

impl Text {
    pub fn new(label: impl Into<String>, first: usize, body: impl Into<Body>) -> Text {
        Text { label: label.into(), first, body: Arc::new(body.into()), quote: false }
    }
    pub(crate) fn held(label: impl Into<String>, body: Arc<Body>) -> Text {
        Text { label: label.into(), first: 1, body, quote: false }
    }
    pub fn quote(words: &str) -> Text {
        Text { label: "the quote".into(), first: 1, body: Arc::new(words.to_string().into()), quote: true }
    }
}

/// A text, and what is worked out from it once however many statements cite it.
#[derive(Debug, Default)]
pub struct Body {
    pub text: String,
    numbers: OnceLock<Numbers>,
    loose: OnceLock<(String, String)>,
}

/// A text in small letters, one for each character; its numbers; and those that plain spaces part, read as one.
#[derive(Debug)]
struct Numbers {
    low: Vec<char>,
    found: Vec<Written>,
    grouped: Vec<Written>,
}

impl From<String> for Body {
    fn from(text: String) -> Body {
        Body { text, ..Body::default() }
    }
}

impl From<&str> for Body {
    fn from(text: &str) -> Body {
        text.to_string().into()
    }
}

impl Body {
    /// The text as quotations are looked for in it (CHK-4), and the hash of that.
    pub fn loose(&self) -> &(String, String) {
        self.loose.get_or_init(|| {
            let text = crate::check::loose(&self.text);
            let hash = crate::library::sha256_hex(text.as_bytes());
            (text, hash)
        })
    }

    fn numbers(&self) -> &Numbers {
        self.numbers.get_or_init(|| {
            let chars: Vec<char> = self.text.chars().collect();
            let mut found = read_with(&chars, Signs::default());
            // What is no number in a statement is none here either, for a rounding.
            let (mut counts, mut at) = (std::collections::HashSet::new(), 0);
            for line in self.text.split('\n') {
                counts.extend(stated(&bare(line)).iter().map(|w| at + w.start));
                at += line.chars().count() + 1;
            }
            found.iter_mut().for_each(|w| w.fixed = !(w.word || counts.contains(&w.start)) || is_version(&chars, w));
            let grouped = grouped(&chars, &found).into_iter().map(|(_, g)| g).collect();
            Numbers { low: chars.into_iter().map(|c| c.to_lowercase().next().unwrap_or(c)).collect(), found, grouped }
        })
    }
}

/// How one number of a statement stands in what it cites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stand {
    /// Near the words. `finer` is a more exact number that stands there too.
    Near { finer: Option<String> },
    /// Only away from the words, first at `at`.
    Far { at: String },
    /// `off` is how far from the exact number, in millionths of that.
    Rounded { exact: String, near: bool, off: u64 },
    /// There or rounded only when the source's `exact` or the statement is read in a way not written at the number, which `why` names.
    Doubtful { exact: String, why: String },
    Missing,
}

/// `c` × 10^`e`; `e` is the place of the last digit written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Value {
    c: u128,
    e: i32,
}

/// A number as it is written.
#[derive(Debug, Clone)]
struct Written {
    start: usize,
    /// After the digits.
    digits_end: usize,
    /// After a percent sign or a word such as "million" that belongs to it.
    end: usize,
    value: Value,
    /// Another way to read it: `3` in "3 to 5 million", `5m` as five metres or five million.
    other: Option<Value>,
    /// The other way comes from a letter that may be a unit.
    unit: bool,
    whole: bool,
    percent: bool,
    /// The scale written at it, as a place in [`SIGNS`].
    scale: Option<usize>,
    word: bool,
    /// After a currency sign, its own or that of the range it ends.
    paid: bool,
    /// A version or no number at all: never rounded, and nothing is rounded from it.
    fixed: bool,
    /// Which of [`SIGNS`] closes its list, or stands before it and belongs to no other number.
    clue: [bool; SIGNS.len()],
    /// A percent sign closes its list, or stands in brackets within [`REACH`]: it counts as if it stood at the number.
    under_percent: bool,
}

impl Written {
    /// With neither a percent sign nor a scale of its own.
    fn plain(&self) -> bool {
        !self.percent && self.scale.is_none()
    }

    /// A decimal from 0 to 1 with a point and no percent sign.
    fn share(&self) -> bool {
        !self.whole && self.plain() && times(1, -self.value.e).is_some_and(|one| self.value.c <= one)
    }
}

/// The signs that may stand apart from their number, as they are named, and the power of ten of each scale.
const SIGNS: [(&str, i32); 5] = [("percent sign", 0), ("\"thousand\"", 3), ("\"million\"", 6), ("\"billion\"", 9), ("\"trillion\"", 12)];
const PERCENT: usize = 0;

/// The place in [`SIGNS`] of a scale's word or letter.
fn scale_of(word: &str) -> Option<usize> {
    match word.to_lowercase().as_str() {
        "k" | "thousand" | "thousands" => Some(1),
        "m" | "mn" | "mln" | "million" | "millions" => Some(2),
        "b" | "bn" | "billion" | "billions" => Some(3),
        "tn" | "trillion" | "trillions" => Some(4),
        _ => None,
    }
}

/// A sign that belongs to no number. In brackets or after a currency sign it counts at any distance.
struct Clue {
    at: usize,
    sign: usize,
    far: bool,
    /// Written as "%", not as a word.
    mark: bool,
}

/// Which [`SIGNS`] have stood before a place, belonging to no number, and where the last of each stood, counted from that text's start.
#[derive(Debug, Clone, Copy, Default)]
pub struct Signs {
    far: [bool; SIGNS.len()],
    last: [Option<isize>; SIGNS.len()],
    /// Where the last "%" in brackets stood.
    bracketed: Option<isize>,
}

impl Signs {
    fn pass(&mut self, clue: &Clue) {
        self.far[clue.sign] |= clue.far;
        self.last[clue.sign] = Some(clue.at as isize);
        if clue.far && clue.mark {
            self.bracketed = Some(clue.at as isize);
        }
    }
    /// Whether that place is within [`REACH`] of a number's.
    fn close(place: Option<isize>, at: usize) -> bool {
        place.is_some_and(|place| at as isize - place <= REACH as isize)
    }
    /// The same, counted from a later start.
    fn from(mut self, start: usize) -> Signs {
        self.last.iter_mut().chain([&mut self.bracketed]).flatten().for_each(|last| *last -= start as isize);
        self
    }
    /// As they are after some more text.
    pub fn after(mut self, text: &str) -> Signs {
        let chars: Vec<char> = text.chars().collect();
        written(&chars).1.iter().for_each(|clue| self.pass(clue));
        self.from(chars.len())
    }
}

/// The signs that stand before each line of a work, read in one pass.
pub fn signs(lines: &[&str]) -> Vec<Signs> {
    let chars: Vec<char> = lines.join("\n").chars().collect();
    let clues = written(&chars).1;
    let (mut clues, mut so_far, mut start) = (clues.iter().peekable(), Signs::default(), 0);
    lines.iter().map(|line| {
        while let Some(clue) = clues.next_if(|c| c.at < start) {
            so_far.pass(clue);
        }
        let here = so_far.from(start);
        start += line.chars().count() + 1;
        here
    }).collect()
}

/// After "version", "release" or "ver.". One with two points is no number to begin with.
fn is_version(chars: &[char], w: &Written) -> bool {
    let back = |at: usize, skip: fn(char) -> bool| at - chars[at.saturating_sub(BACK)..at].iter().rev().take_while(|c| skip(**c)).count();
    let end = back(w.start, char::is_whitespace);
    let word = chars[back(end, |c| c.is_alphabetic() || c == '.')..end].iter().collect::<String>().to_lowercase();
    ["version", "versions", "release", "releases", "ver"].contains(&word.trim_end_matches('.'))
}

/// Whether a number may be rounded from a year: both lie from 1900 to 2099, and the source's is four bare digits.
fn may_be_a_year(ours: Value, theirs: &Written) -> bool {
    let year = |v: Value| (1900.0..=2099.0).contains(&real(v));
    theirs.whole && theirs.plain() && !theirs.paid && theirs.digits_end - theirs.start == 4 && year(theirs.value) && year(ours)
}

/// A percent sign, not one of an address such as `a%20b`.
fn percent_sign(c: char, next: Option<char>) -> bool {
    c == '%' && !next.is_some_and(|c| c.is_ascii_alphanumeric())
}

/// "Per cent" is two words; a percentile is something else.
fn percent_word(word: &str) -> bool {
    ["percent", "percentage", "percentages"].iter().any(|p| word.eq_ignore_ascii_case(p))
}

/// The spaces that part thousands; a plain one does not.
fn thin(c: char) -> bool {
    matches!(c, '\u{2009}' | '\u{202f}' | '\u{a0}')
}

fn currency(c: char) -> bool {
    matches!(c, '$' | '£' | '¥' | '\u{20a0}'..='\u{20cf}')
}

/// Text on one line, with one space between words; the thin space inside "12 345" stays, since a plain one would make it two numbers.
pub(crate) fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut last, mut space) = (None, false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if !space && thin(c) && digit(last.as_ref()) && digit(chars.peek()) {
            out.push(c);
        } else if c.is_whitespace() {
            space = true;
            continue;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            out.push(c);
        }
        (last, space) = (Some(c), false);
    }
    out
}

const WORDS: [&str; 13] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
/// Within this many characters of a number stand its words.
const REACH: usize = 400;
/// No further back than this is a name or the word before a number looked for: a source may hold one endless line.
const BACK: usize = 40;
const DASHES: [char; 5] = ['-', '\u{2010}', '\u{2011}', '–', '\u{2212}'];

fn digit(c: Option<&char>) -> bool {
    c.is_some_and(char::is_ascii_digit)
}

/// Of a script with capital and small letters: Chinese and Japanese set no space between a word and a number.
fn cased(c: char) -> bool {
    c.is_lowercase() || c.is_uppercase()
}

fn letters_at(chars: &[char], at: usize) -> String {
    chars[at.min(chars.len())..].iter().take_while(|c| cased(**c)).collect()
}

fn skip_spaces(chars: &[char], at: usize) -> usize {
    at + chars[at.min(chars.len())..].iter().take_while(|c| c.is_whitespace()).count()
}

/// What a short bracket holds for a scale: "(B)", "($M)", "(in £m)", "(000)". A small k, m or b needs a currency before it: "(b)" may
/// open an item of a list, and "(m)" is metres.
fn bracketed_scale(inside: &[char]) -> Option<usize> {
    let text: String = inside.iter().collect();
    let text = text.trim();
    let text = text.strip_prefix("in ").or_else(|| text.strip_prefix("In ")).unwrap_or(text).trim_start();
    let coded = CODES.iter().find_map(|c| text.strip_prefix(c)).or_else(|| text.strip_prefix("US").filter(|t| t.starts_with(currency))).unwrap_or(text);
    let unit = coded.trim_start_matches(|c: char| currency(c) || c.is_whitespace());
    let paid = unit.len() < text.len();
    match unit.trim_start_matches(['\'', '’']) {
        "000" | "000s" => Some(1),
        "k" | "m" | "b" if !paid => None,
        unit => scale_of(unit),
    }
}

/// The digits at `at`: the value, and where they end. `None` as a value is a run that is no number, such as `1.2.3`.
fn digits_at(chars: &[char], at: usize) -> (Option<(Value, bool)>, usize) {
    let run = |from: usize| chars[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut end = at + run(at);
    let mut text: String = chars[at..end].iter().collect();
    if (1..=3).contains(&text.len()) {
        let parts = chars.get(end).copied().filter(|c| *c == ',' || thin(*c));
        while parts.is_some() && chars.get(end).copied() == parts && run(end + 1) == 3 {
            text.extend(&chars[end + 1..end + 4]);
            end += 4;
        }
    }
    let mut parts = 0;
    // Some print a raised point: 72·9. In "1.2·10" it is a sign of multiplication.
    let point = chars.get(end).copied().filter(|c| matches!(c, '.' | '·'));
    while point.is_some() && chars.get(end).copied() == point && digit(chars.get(end + 1)) {
        let n = run(end + 1);
        text.push('.');
        text.extend(&chars[end + 1..end + 1 + n]);
        end += 1 + n;
        parts += 1;
    }
    if parts > 1 {
        // A page that prints its numbers twice, with nothing between: 0.770.77.
        let (one, two) = text.split_at(text.len() / 2);
        if one != two || one.matches('.').count() != 1 || one.starts_with('.') || one.ends_with('.') {
            return (None, end);
        }
        text.truncate(text.len() / 2);
    }
    let decimals = text.split_once('.').map_or(0, |(_, d)| d.len());
    let c = text.replace('.', "");
    let value = (c.len() <= 24).then(|| c.parse().ok()).flatten().map(|c| (Value { c, e: -(decimals as i32) }, decimals == 0));
    (value, end)
}

/// Every number in a text, number words too, and the signs that belong to none.
fn written(chars: &[char]) -> (Vec<Written>, Vec<Clue>) {
    let mut out: Vec<Written> = Vec::new();
    let mut clues: Vec<Clue> = Vec::new();
    let (mut depth, mut opened) = (0, 0); // open brackets, and how many clues there were before the first
    let mut taken = 0; // up to where signs belong to the last number
    let mut i = 0;
    while i < chars.len() {
        let before = i.checked_sub(1).map(|b| chars[b]);
        if i >= taken {
            let mut sign = |sign, far| clues.push(Clue { at: i, sign, far, mark: chars[i] == '%' });
            match chars[i] {
                c if percent_sign(c, chars.get(i + 1).copied()) => sign(PERCENT, false),
                c if currency(c) => {
                    let from = skip_spaces(chars, i + 1);
                    let unit = letters_at(chars, from);
                    let next = chars.get(from + unit.chars().count());
                    let zeros = chars[from..].starts_with(&['0'; 3]) && !chars.get(from + 3).is_some_and(|c| c.is_ascii_digit() || matches!(c, ',' | '.'));
                    // `$k$` is mathematics.
                    if let Some(scale) = scale_of(&unit).filter(|_| !digit(next) && next != Some(&'$')).or(zeros.then_some(1)) {
                        sign(scale, true);
                    }
                }
                't' | 'T' | 'm' | 'M' | 'b' | 'B' | 'p' | 'P' if !before.is_some_and(char::is_alphanumeric) => {
                    let word = letters_at(chars, i);
                    if percent_word(&word) || (word.eq_ignore_ascii_case("per") && letters_at(chars, skip_spaces(chars, i + 3)).eq_ignore_ascii_case("cent")) {
                        sign(PERCENT, false);
                    } else if let Some(scale) = scale_of(&word).filter(|_| word.len() > 3) {
                        sign(scale, false);
                    }
                }
                '(' | '[' => {
                    if depth == 0 {
                        opened = clues.len();
                    }
                    depth += 1;
                    if let Some(scale) = (i + 1..chars.len().min(i + 16)).find(|&e| matches!(chars[e], ')' | ']')).and_then(|e| bracketed_scale(&chars[i + 1..e])) {
                        clues.push(Clue { at: i, sign: scale, far: true, mark: false });
                    }
                }
                ')' | ']' if depth > 0 => {
                    depth -= 1;
                    if depth == 0 {
                        clues[opened..].iter_mut().for_each(|c| c.far = true);
                    }
                }
                // A bracket left open ends with its paragraph.
                '\n' if chars.get(i + 1) == Some(&'\n') => depth = 0,
                _ => {}
            }
        }
        let starts = chars[i].is_ascii_digit() || (chars[i] == '.' && digit(chars.get(i + 1)) && !before.is_some_and(|c| c.is_alphanumeric() || c == '.'));
        let word = if !starts && matches!(chars[i].to_ascii_lowercase(), 'z' | 'o' | 't' | 'f' | 's' | 'e' | 'n') && !before.is_some_and(char::is_alphanumeric) { letters_at(chars, i) } else { String::new() };
        let (found, digits_end) = if starts {
            digits_at(chars, i)
        } else if !word.is_empty() {
            let v = WORDS.iter().position(|w| word.eq_ignore_ascii_case(w)).map(|n| (Value { c: n as u128, e: 0 }, true));
            (v, i + word.chars().count())
        } else {
            i += 1;
            continue;
        };
        let start = std::mem::replace(&mut i, digits_end);
        let Some((mut value, whole)) = found else { continue };
        let (mut end, mut other, mut may_be_unit) = (digits_end, None, false);
        let next = skip_spaces(chars, digits_end + usize::from(chars.get(digits_end) == Some(&'\\')));
        let after = letters_at(chars, if chars.get(next) == Some(&'-') { next + 1 } else { next });
        let percent = chars.get(next) == Some(&'%') || percent_word(&after) || (after.eq_ignore_ascii_case("per") && letters_at(chars, skip_spaces(chars, next + 3)).eq_ignore_ascii_case("cent"));
        if percent {
            // Shown with its sign, not with its word.
            end = if chars.get(next) == Some(&'%') { next + 1 } else { digits_end };
            let cent = if after.eq_ignore_ascii_case("per") { skip_spaces(chars, next + 3) + 4 } else { next + 1 + after.chars().count() };
            taken = end.max(if end == digits_end { cent } else { 0 });
        }
        // What stands between this number and the one before it, where the two may be a range: "3-5 million", "3 to 5 million".
        let range = out.last().filter(|w| w.digits_end == w.end && w.other.is_none() && !w.percent).map(|w| chars[w.end..start].iter().collect::<String>());
        let joined = range.as_ref().is_some_and(|b| !b.contains(char::is_whitespace));
        let range = range.as_ref().map(|b| b.trim()).is_some_and(|b| b == "to" || (b.chars().count() == 1 && b.chars().all(|c| DASHES.contains(&c))));
        let paid = chars[..start].iter().rev().take(2).find(|c| !c.is_whitespace()).is_some_and(|c| currency(*c)) || (range && out.last().is_some_and(|w| w.paid));
        let hyphen = chars.get(next) == Some(&'-');
        let unit = after.to_lowercase();
        // "5B2": the letter opens another word.
        let of_a_word = unit.len() <= 3 && (!word.is_empty() || hyphen || digit(chars.get(next + unit.len())));
        let scale = scale_of(&unit).filter(|_| !percent && !of_a_word);
        let by = scale.map(|s| SIGNS[s].1);
        if let Some(by) = by {
            let scaled = Value { c: value.c, e: value.e + by };
            // "5m" may be metres or minutes, "300 K" kelvin and "512 B" bytes.
            if !paid && (after == "m" || (next > digits_end && unit.len() == 1)) {
                other = Some(scaled);
                may_be_unit = true;
            } else {
                value = scaled;
            }
            end = next + usize::from(hyphen) + after.chars().count();
            taken = end;
        }
        // A percent sign or such a word after a range belongs to both its ends.
        if let Some(first) = out.last_mut().filter(|_| range) {
            first.percent |= percent;
            if let Some(by) = by {
                let scaled = Value { c: first.value.c, e: first.value.e + by };
                if joined && other.is_none() { first.value = scaled } else { first.other = Some(scaled) }
                (first.unit, first.scale) = (may_be_unit, scale);
            }
        }
        out.push(Written { start, digits_end, end, value, other, unit: may_be_unit, whole, percent, scale, word: !word.is_empty(), paid, fixed: false, clue: [false; SIGNS.len()], under_percent: false });
    }
    (out, clues)
}

/// Every number in a text with the clues it has; `before` is what stood before the text.
fn read_with(chars: &[char], before: Signs) -> Vec<Written> {
    let (mut found, clues) = written(chars);
    let (mut clues, mut so_far) = (clues.iter().peekable(), before);
    for w in &mut found {
        while let Some(clue) = clues.next_if(|c| c.at < w.start) {
            so_far.pass(clue);
        }
        w.clue = std::array::from_fn(|sign| so_far.far[sign] || Signs::close(so_far.last[sign], w.start));
        w.under_percent = Signs::close(so_far.bracketed, w.start);
    }
    // "0.5, 0.8 and 1.2%": the sign that closes a list, handed back from its last number.
    let mut closing: Option<(usize, usize)> = None; // the sign, and where the number after this one starts
    for w in found.iter_mut().rev() {
        let own = if w.percent { Some(PERCENT) } else { w.scale };
        let sign = if own.is_none() {
            closing.filter(|(_, next)| in_one_list(&chars[w.end..*next])).map(|(sign, _)| sign)
        } else {
            None
        };
        if let Some(sign) = sign {
            w.clue[sign] = true;
            w.under_percent |= sign == PERCENT;
        }
        closing = own.or(sign).map(|sign| (sign, w.start));
    }
    found
}

/// Whether two numbers of one list have this between them.
fn in_one_list(between: &[char]) -> bool {
    if between.len() > BACK {
        return false;
    }
    let text = between.iter().collect::<String>().to_lowercase();
    let text = text.trim_matches(|c: char| c.is_whitespace() || currency(c));
    matches!(text, "," | "and" | "or" | "to") || text.strip_prefix(',').is_some_and(|t| matches!(t.trim_start(), "and" | "or")) || (text.chars().count() == 1 && text.starts_with(DASHES))
}

/// One to three digits and the groups of exactly three after them, parted by a plain space, as one number, with the places in `found` of its parts.
fn grouped(chars: &[char], found: &[Written]) -> Vec<(std::ops::Range<usize>, Written)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < found.len() {
        let digits = |w: &Written| (!w.word && !w.fixed && w.whole).then_some(w.digits_end - w.start);
        let goes_on = |j: usize| found.get(j + 1).is_some_and(|w| found[j].end == found[j].digits_end && w.start == found[j].end + 1 && chars[found[j].end] == ' ' && digits(w) == Some(3));
        let mut last = i;
        while digits(&found[i]).is_some_and(|n| n <= 3) && goes_on(last) {
            last += 1;
        }
        if last > i {
            let (first, end) = (&found[i], &found[last]);
            let c: String = chars[first.start..end.digits_end].iter().filter(|c| c.is_ascii_digit()).collect();
            if let Some(c) = (c.len() <= 24).then(|| c.parse().ok()).flatten() {
                let whole = |v: Value| Value { c, ..v };
                out.push((i..last + 1, Written { start: first.start, paid: first.paid, value: whole(end.value), other: end.other.map(whole), ..end.clone() }));
            }
        }
        i = last + 1;
    }
    out
}

/// A paper's own number: `2608.25553`, with or without `arXiv:` and a version, or a DOI. Its first four digits are a year and a month.
pub(crate) fn is_paper_id(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    let id = word.trim_start_matches("https://").trim_start_matches("doi.org/").trim_start_matches("doi:").trim_start_matches("arxiv.org/abs/").trim_start_matches("arxiv:");
    if let Some((prefix, rest)) = id.strip_prefix("10.").and_then(|r| r.split_once('/')) {
        return (4..=9).contains(&prefix.len()) && prefix.bytes().all(|b| b.is_ascii_digit()) && !rest.is_empty();
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let Some((month, rest)) = id.split_once('.') else { return false };
    let (serial, version) = rest.split_once('v').unwrap_or((rest, "1"));
    month.len() == 4 && digits(month) && (1..=12).contains(&month[2..].parse().unwrap_or(0)) && (4..=5).contains(&serial.len()) && digits(serial) && digits(version)
}

pub(crate) fn is_iso_date(word: &str) -> bool {
    word.len() == 10 && word.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

/// A statement with its pointers, web addresses, references, paper ids and full days blanked out; every other character keeps its place.
fn bare(statement: &str) -> Vec<char> {
    let mut text = statement.to_string();
    let blank = |text: &mut String, s: usize, e: usize| {
        let spaces = " ".repeat(text[s..e].chars().count());
        text.replace_range(s..e, &spaces);
        s + spaces.len()
    };
    let mut from = 0;
    while let Some((s, e, _)) = crate::answer::source_span(&text[from..]) {
        from = blank(&mut text, from + s, from + e);
    }
    for (s, e) in markers::marker_spans(&text).into_iter().rev() {
        blank(&mut text, s, e);
    }
    let mut chars: Vec<char> = text.chars().collect();
    // [9], [9, 12], [9-11] and [^9].
    let mut i = 0;
    while let Some(open) = (i..chars.len()).find(|&i| chars[i] == '[') {
        let Some(close) = (open + 1..chars.len()).find(|&i| matches!(chars[i], '[' | ']')) else { break };
        if chars[close] == '[' {
            i = close;
            continue;
        }
        let inside = &chars[open + 1..close];
        let reference = inside.first() == Some(&'^') || inside.iter().any(char::is_ascii_digit) && inside.iter().all(|c| c.is_ascii_digit() || c.is_whitespace() || matches!(c, ',' | ';') || DASHES.contains(c));
        if reference {
            chars[open..=close].fill(' ');
        }
        i = open + 1;
    }
    // Emphasis in Markdown: `_45%_`. Inside a name, as in `gpt_5`, the sign stays.
    let mut i = 0;
    while i < chars.len() {
        let n = chars[i..].iter().take_while(|c| **c == '_').count();
        let inside = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
        if n > 0 && !(i > 0 && inside(chars.get(i - 1)) && inside(chars.get(i + n))) {
            chars[i..i + n].fill(' ');
        }
        i += n + 1;
    }
    let (mut at, mut of_a_list) = (0, usize::MAX);
    while at < chars.len() {
        let end = at + chars[at..].iter().take_while(|c| !c.is_whitespace()).count();
        let word: Vec<char> = chars[at..end].to_vec();
        let edge = |c: &char| !c.is_alphanumeric();
        let (lead, trail) = (word.iter().take_while(|c| edge(c)).count(), word.iter().rev().take_while(|c| edge(c)).count());
        let core: String = word.get(lead..word.len() - trail.min(word.len() - lead)).unwrap_or_default().iter().collect();
        let address = (0..word.len()).find(|&i| ["http://", "https://", "www."].iter().any(|p| word[i..].iter().take(p.len()).copied().eq(p.chars())));
        if let Some(from) = address {
            let till = word[from..].iter().position(|c| matches!(c, ')' | '>' | ']' | '"' | '|')).map_or(word.len(), |n| from + n);
            chars[at + from..at + till].fill(' ');
        } else if is_paper_id(&core) || is_iso_date(&core) || (core.chars().all(|c| c.is_ascii_digit()) && core.len() >= of_a_list) {
            chars[at..end].fill(' ');
        }
        // The number a paper has in PubMed.
        if !core.is_empty() {
            of_a_list = match core.to_lowercase().as_str() {
                "pmid" | "pmcid" => 1,
                // "In PubMed 312 trials" is a count; its own numbers have grown to eight digits.
                "pubmed" => 6,
                _ if of_a_list <= 6 && core.len() >= 6 && core.chars().all(|c| c.is_ascii_digit()) => 6,
                _ => usize::MAX,
            };
        }
        at = end + chars[end..].iter().take_while(|c| c.is_whitespace()).count();
    }
    chars
}

/// Units of length whose square or cube is often written with a digit: m2, cm3.
const LENGTHS: [&str; 11] = ["m", "km", "cm", "mm", "dm", "nm", "µm", "μm", "ft", "in", "yd"];
/// Codes of currencies set straight before a number. PHP, COP and TRY are left out: PHP8 and COP28 are names.
const CODES: [&str; 32] = [
    "USD", "EUR", "GBP", "JPY", "CNY", "RMB", "CHF", "AUD", "CAD", "NZD", "HKD", "SGD", "TWD", "KRW", "INR", "IDR", "MYR", "THB", "VND", "SEK", "NOK", "DKK", "PLN", "CZK", "HUF", "RUB", "BRL", "MXN", "ZAR", "NGN", "ILS", "AED",
];

/// Whether the number is part of a name (GPT-5.4, A3, LIB-14, sha256, answer.rs:12) or of a code such as 7f3a9b.
fn in_a_name(chars: &[char], w: &Written) -> bool {
    if w.percent {
        return false;
    }
    let coded = w.start >= 3 && CODES.contains(&chars[w.start - 3..w.start].iter().collect::<String>().as_str()) && !(w.start > 3 && (chars[w.start - 4].is_alphanumeric() || matches!(chars[w.start - 4], '-' | '_')));
    if !coded && w.start > 0 && (cased(chars[w.start - 1]) || chars[w.start - 1] == '_') {
        return true;
    }
    let tail = letters_at(chars, w.digits_end);
    let n = tail.chars().count();
    let after = w.digits_end + n;
    let squared = LENGTHS.contains(&tail.as_str()) && matches!(chars.get(after), Some('2' | '3')) && !chars.get(after + 1).is_some_and(|c| c.is_alphanumeric());
    if (n > 3 && tail.chars().all(|c| c.is_ascii_hexdigit())) || (n > 0 && digit(chars.get(after)) && !squared) {
        return true;
    }
    if coded {
        return false;
    }
    let mut first = w.start;
    let stop = first.saturating_sub(BACK);
    while first > stop {
        let c = chars[first - 1];
        let dash = |c: &char| matches!(c, '-' | '\u{2010}' | '\u{2011}');
        let twice = dash(&c) && ((first > 1 && dash(&chars[first - 2])) || (first < w.start && dash(&chars[first])));
        let joins = c.is_ascii_digit() || cased(c) || matches!(c, '-' | '\u{2010}' | '\u{2011}' | '_' | '.' | '/' | '#' | '+' | '@') || (c == ':' && chars[..first - 1].iter().rev().take(BACK).take_while(|c| !c.is_whitespace()).any(|c| matches!(c, '.' | '/')));
        if !joins || twice {
            break;
        }
        first -= 1;
    }
    chars[first..w.start].iter().find(|c| c.is_alphanumeric()).is_some_and(|c| cased(*c))
}

const COUNTED: [&str; 19] = ["page", "pages", "p", "pp", "table", "tables", "figure", "figures", "fig", "figs", "section", "sections", "sec", "secs", "chapter", "chapters", "appendix", "appendices", "§"];

/// The numbers of a statement: those written in digits that do not only say which paper, point, table or name is meant.
fn stated(chars: &[char]) -> Vec<Written> {
    stated_of(chars, written(chars).0)
}

fn stated_of(chars: &[char], all: Vec<Written>) -> Vec<Written> {
    let listed = chars.windows(3).any(|w| w == ['(', '1', ')']);
    let opens = chars.iter().take_while(|c| c.is_whitespace() || matches!(c, '#' | '-' | '*' | '>' | '|' | '+' | '_' | '(')).count();
    let heading = chars[..opens].contains(&'#');
    let mut out = Vec::new();
    let mut counted: Option<(usize, bool)> = None; // where the last number of "Tables 2 and 3" ended, and whether more may follow
    for w in all {
        if w.word || in_a_name(chars, &w) {
            continue;
        }
        let plain = w.end == w.digits_end && !w.percent;
        let gap: String = chars[..w.start].iter().rev().take_while(|c| c.is_whitespace()).collect();
        let word: String = chars[..w.start - gap.chars().count()].iter().rev().take(BACK).take_while(|c| !c.is_whitespace() && **c != '(').collect::<Vec<_>>().into_iter().rev().collect();
        // "p. 12" is a page, "p 12" and "p. 0.05" are not.
        let of_a_page = word.ends_with('.') && w.whole;
        let word = word.trim_end_matches('.').trim_start_matches(|c: char| c != '§' && !c.is_alphabetic()).to_lowercase();
        let link = counted.filter(|(end, _)| w.start - end <= BACK).map(|(end, more)| (chars[end..w.start].iter().collect::<String>(), more));
        let link = link.as_ref().map(|(between, more)| (between.split_whitespace().collect::<Vec<_>>().join(" "), *more));
        // "Table 2-3" is a range. Only after a plural is there a list, and it ends with the number after "and".
        let goes_on = match link.as_ref().map(|(between, more)| (between.trim_start_matches(','), *more)) {
            Some(("-" | "–" | "to", more)) => Some(more),
            Some(("", true)) => Some(true),
            Some((" and" | "and" | " or" | "or" | " &" | "&", true)) => Some(false),
            _ => None,
        };
        let of_its_kind = match word.as_str() {
            "p" | "pp" => of_a_page,
            "page" | "pages" => w.whole,
            _ => true,
        };
        if plain && of_its_kind && COUNTED.contains(&word.as_str()) {
            counted = Some((w.end, word.ends_with('s') || word == "pp"));
            continue;
        }
        if let Some(more) = goes_on.filter(|_| plain) {
            counted = Some((w.end, more));
            continue;
        }
        let next = chars.get(w.digits_end);
        let ends_item = w.whole && w.digits_end - w.start <= 2 && matches!(next, Some('.' | ')')) && chars.get(w.digits_end + 1).is_none_or(|c| c.is_whitespace() || matches!(c, '*' | '_'));
        let titled = heading && chars[w.digits_end..].iter().find(|c| !c.is_whitespace()).is_some_and(|c| c.is_uppercase());
        if plain && w.start == opens && (ends_item || titled) {
            continue;
        }
        if plain && w.whole && listed && w.start > 0 && chars[w.start - 1] == '(' && next == Some(&')') {
            continue;
        }
        out.push(w);
    }
    out
}

/// Whether a line states a number.
pub(crate) fn states_one(line: &str) -> bool {
    !stated(&bare(line)).is_empty()
}

fn times(c: u128, by: i32) -> Option<u128> {
    c.checked_mul(10u128.checked_pow(u32::try_from(by).ok()?)?)
}

/// The value with the zeros that end a whole number not counted, so that its `e` is the place of the last digit it states.
fn counted(v: Value, whole: bool) -> Value {
    let mut v = v;
    while whole && v.c != 0 && v.c % 10 == 0 {
        v = Value { c: v.c / 10, e: v.e + 1 };
    }
    v
}

#[derive(Clone, Copy, PartialEq)]
enum Fit {
    Same,
    Rounded,
    /// Rounded from what may be a year.
    Year,
    No,
}

/// How the statement's number fits one of the source.
fn fit(ours: Value, whole: bool, theirs: Value) -> Fit {
    let short = counted(ours, whole);
    // Zeros added after the point make no other number: 62.0 for 62.
    if ours.e < theirs.e && times(theirs.c, theirs.e - ours.e) == Some(ours.c) {
        return Fit::Same;
    }
    // A number more exact than its source is not found by it.
    if theirs.e > short.e {
        return Fit::No;
    }
    let Some(step) = times(1, short.e - theirs.e) else { return Fit::No };
    let Some(ours_there) = short.c.checked_mul(step) else { return Fit::No };
    if ours_there == theirs.c {
        return Fit::Same;
    }
    let (down, rest) = (theirs.c / step, theirs.c % step);
    if rest == 0 {
        return Fit::No;
    }
    let ends_in_zeros = whole && ours.c != 0 && ours.c % 10 == 0;
    let up_or_down = short.c == down || short.c == down + 1;
    let nearest = (short.c == down && rest * 2 <= step) || (short.c == down + 1 && rest * 2 >= step);
    if up_or_down && (nearest || !ends_in_zeros) { Fit::Rounded } else { Fit::No }
}

/// A way to read a number: whether as a percentage, its value, and whether it is rounded that way.
type Reading = (bool, Value, bool);

/// The ways to read a number as it is written there. The 3 of "3 to 5 million" is rounded in millions only; `5m` either way.
fn readings(w: &Written) -> [Option<Reading>; 2] {
    match w.other {
        _ if w.percent => [Some((true, w.value, true)), None],
        Some(other) => [Some((false, w.value, w.unit)), Some((false, other, true))],
        None => [Some((false, w.value, true)), (w.under_percent && w.plain() && !w.share() && !w.fixed).then_some((true, w.value, true))],
    }
}

/// How far apart two numbers are, for the closest of several, and the same in millionths of the source's.
type Gap = (f64, u64);

/// How two readings fit; a share is the same as its percentage.
fn fits(ours: &Written, a: Reading, theirs: &Written, b: Reading) -> Option<(Fit, Gap)> {
    let there = match (a.0, b.0) {
        (true, false) if theirs.share() => Value { e: b.1.e + 2, ..b.1 },
        (false, true) if ours.share() => Value { e: b.1.e - 2, ..b.1 },
        (x, y) if x == y => b.1,
        _ => return None,
    };
    let gap = || {
        let (x, y) = (real(a.1), real(there));
        ((x - y).abs(), ((x - y).abs() / y * 1e6).round() as u64)
    };
    match fit(a.1, ours.whole, there) {
        Fit::Same => Some((Fit::Same, (0.0, 0))),
        Fit::Rounded if a.2 && b.2 && !(ours.fixed || theirs.fixed || theirs.word) => Some((if may_be_a_year(a.1, theirs) { Fit::Year } else { Fit::Rounded }, gap())),
        _ => None,
    }
}

fn closest(all: impl Iterator<Item = (Fit, Gap)>) -> Option<(Fit, Gap)> {
    all.min_by(|x, y| x.1.0.total_cmp(&y.1.0))
}

/// How the two fit as they are written.
fn as_written(ours: &Written, theirs: &Written) -> Option<(Fit, Gap)> {
    closest(readings(ours).into_iter().flatten().flat_map(|a| readings(theirs).into_iter().flatten().filter_map(move |b| fits(ours, a, theirs, b))))
}

/// The ways to read a number with a sign it lacks. A percent sign on what is no share needs no clue where the other number has it.
fn supplied<'a>(w: &'a Written, other: &'a Written) -> impl Iterator<Item = (usize, Reading)> + 'a {
    let percent = w.clue[PERCENT] || (other.percent && !w.share());
    let scales = (1..SIGNS.len()).filter(|&s| w.clue[s]).map(|s| (s, (false, Value { e: w.value.e + SIGNS[s].1, ..w.value }, true)));
    percent.then_some((PERCENT, (true, w.value, true))).into_iter().chain(scales).filter(|_| w.plain() && !w.fixed)
}

/// How the two fit when one of them is read in one way that is not written at it, and why that is to be asked.
fn doubted(ours: &Written, theirs: &Written) -> Option<(Gap, String)> {
    let mut best: Option<(Gap, String)> = None;
    let mut take = |fit: Option<(Fit, Gap)>, why: &dyn Fn() -> String| {
        if let Some((_, gap)) = fit.filter(|(f, gap)| *f != Fit::Year && best.as_ref().is_none_or(|(b, _)| gap.0 < b.0)) {
            best = Some((gap, why()));
        }
    };
    for (sign, b) in supplied(theirs, ours) {
        for a in readings(ours).into_iter().flatten().filter(|a| sign == PERCENT || !a.0) {
            take(fits(ours, a, theirs, b), &|| if theirs.clue[sign] { format!("its {} stands apart", SIGNS[sign].0) } else { "it has no percent sign".into() });
        }
    }
    for (sign, a) in supplied(ours, theirs) {
        for b in readings(theirs).into_iter().flatten().filter(|b| sign == PERCENT || !b.0) {
            take(fits(ours, a, theirs, b), &|| format!("the {} of this statement {}", SIGNS[sign].0, if ours.clue[sign] { "stands apart" } else { "is missing" }));
        }
    }
    if let Some((Fit::Year, gap)) = as_written(ours, theirs) {
        take(Some((Fit::Rounded, gap)), &|| "it may be a year".into());
    }
    best
}

fn real(v: Value) -> f64 {
    v.c as f64 * 10f64.powi(v.e)
}

fn show(chars: &[char], w: &Written) -> String {
    markers::norm(&chars[w.start..w.end].iter().collect::<String>())
}

/// A number of a source: how far off it is, in which text, and itself.
type Found<'a> = (Gap, usize, &'a Written);

/// Each number of a statement, once, with how it stands in what the statement cites. `before` is what [`signs`] says of its line.
pub fn read(statement: &str, before: Signs, texts: &[Text]) -> Vec<(String, Stand)> {
    let ours = bare(statement);
    let mut numbers = stated_of(&ours, read_with(&ours, before));
    let as_stated: Vec<char> = statement.chars().collect();
    for w in &mut numbers {
        w.fixed = is_version(&as_stated, w);
    }
    if numbers.is_empty() {
        return Vec::new();
    }
    // Two words are different when their first six letters are.
    let mut stems: Vec<String> = Vec::new();
    for word in ours.split(|c| !c.is_alphabetic()).filter(|w| w.len() >= 5) {
        let stem: String = word.iter().take(6).collect::<String>().to_lowercase();
        // "million" and "percent" belong to their number.
        let of_a_number = scale_of(&word.iter().collect::<String>()).is_some() || stem == "percen";
        if !of_a_number && !stems.contains(&stem) {
            stems.push(stem);
        }
    }
    let need = stems.len().min(2);
    let sources: Vec<(&Text, &Numbers)> = texts.iter().map(|t| (t, t.body.numbers())).collect();
    let near = |s: usize, w: &Written| {
        let (text, Numbers { low, .. }) = sources[s];
        text.quote || need == 0 || {
            let window: String = low[w.start.saturating_sub(REACH)..(w.end + REACH).min(low.len())].iter().collect();
            stems.iter().filter(|stem| window.contains(stem.as_str())).take(need).count() >= need
        }
    };
    let shown = |s: usize, w: &Written| {
        let text: String = sources[s].0.body.text.chars().skip(w.start).take(w.end - w.start).collect();
        let digits = w.digits_end - w.start;
        // One of the two that a page printed with nothing between.
        markers::norm(if text.chars().take(digits).filter(|c| *c == '.').count() > 1 { &text[digits / 2..] } else { &text })
    };
    let place = |s: usize, w: &Written| {
        let line = sources[s].0.first + sources[s].1.low[..w.start].iter().filter(|c| **c == '\n').count();
        format!("{}, line {line}", sources[s].0.label)
    };
    // As it is written, if it stands there so or is rounded from what does.
    let clean = |w: &Written| {
        let (mut stands_near, mut far): (bool, Option<(usize, &Written)>) = (false, None);
        let (mut finer_near, mut finer_far): (Option<Found>, Option<Found>) = (None, None);
        for (s, (_, numbers)) in sources.iter().enumerate() {
            for t in &numbers.found {
                match as_written(w, t) {
                    Some((Fit::Same, _)) if !stands_near => {
                        if near(s, t) { stands_near = true } else if far.is_none() { far = Some((s, t)) }
                    }
                    Some((Fit::Rounded, gap)) => {
                        let closer = |best: &Option<Found>| best.is_none_or(|(b, ..)| gap.0 < b.0);
                        if closer(&finer_near) && near(s, t) {
                            finer_near = Some((gap, s, t));
                        } else if closer(&finer_far) {
                            finer_far = Some((gap, s, t));
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(match (stands_near, finer_near, far, finer_far) {
            (true, finer, ..) => Stand::Near { finer: finer.map(|(_, s, t)| shown(s, t)) },
            (_, Some(((_, off), s, t)), ..) => Stand::Rounded { exact: shown(s, t), near: true, off },
            (_, _, Some((s, t)), _) => Stand::Far { at: place(s, t) },
            (.., Some(((_, off), s, t))) => Stand::Rounded { exact: shown(s, t), near: false, off },
            _ => return None,
        })
    };
    // The closest of what is read in a way not written at the number, and of equals the first.
    let doubtful = |of_one: &dyn Fn(&Written) -> Option<(Gap, String)>, of_a_group: &dyn Fn(&Written) -> Option<(Gap, String)>| {
        let mut best: Option<(Found, String)> = None;
        for (s, (_, numbers)) in sources.iter().enumerate() {
            let all = numbers.found.iter().map(|t| (t, of_one(t))).chain(numbers.grouped.iter().map(|t| (t, of_a_group(t))));
            for (t, (gap, why)) in all.filter_map(|(t, found)| Some((t, found?))) {
                if best.as_ref().is_none_or(|((b, ..), _)| gap.0 < b.0) {
                    best = Some(((gap, s, t), why));
                }
            }
        }
        best.map(|((_, s, t), why)| Stand::Doubtful { exact: shown(s, t), why })
    };
    let grouped_fits = |w: &Written, t: &Written, why: &str| as_written(w, t).filter(|(f, _)| *f != Fit::Year).map(|(_, gap)| (gap, why.to_string()));
    let mut stands: Vec<(String, Option<Stand>)> = numbers.iter().map(|w| (show(&ours, w), clean(w))).collect();
    // "12 345" in the statement: one number only where its parts are not all there.
    for (parts, whole) in grouped(&ours, &numbers).into_iter().rev() {
        if stands[parts.clone()].iter().any(|(_, s)| s.is_none()) {
            let Some(stand) = doubtful(&|t| grouped_fits(&whole, t, "the statement's groups of digits stand apart"), &|_| None) else { continue };
            let one = (show(&ours, &whole), Some(stand));
            numbers.splice(parts.clone(), [whole]);
            stands.splice(parts, [one]);
        }
    }
    let mut out: Vec<(String, Stand)> = Vec::new();
    for (w, (name, stand)) in numbers.iter().zip(stands) {
        let one = (name, stand.or_else(|| doubtful(&|t| doubted(w, t), &|t| grouped_fits(w, t, "its groups of digits stand apart"))).unwrap_or(Stand::Missing));
        if !out.contains(&one) {
            out.push(one);
        }
    }
    out
}

const ASK: &str = "is that what the source means?";

/// What a mark says of the numbers that are neither in the source nor rounded from it, and whether any is missing altogether.
/// `None` when each is there.
pub(crate) fn said(read: &[(String, Stand)], place: &str) -> Option<(bool, String)> {
    let gone: Vec<&str> = read.iter().filter(|(_, s)| *s == Stand::Missing).map(|(n, _)| n.as_str()).collect();
    let doubtful: Vec<String> = read.iter().filter_map(|(n, s)| match s {
        Stand::Doubtful { exact, why } => Some(format!("{n} (the source has {exact}; {why})")),
        _ => None,
    }).collect();
    let mut all = Vec::new();
    if !gone.is_empty() {
        all.push(format!("{} {} not in {place}: read the source again, or cite the file that holds the sum", gone.join(", "), if gone.len() == 1 { "is" } else { "are" }));
    }
    if !doubtful.is_empty() {
        all.push(format!("{}: {ASK}", doubtful.join(", ")));
    }
    (!all.is_empty()).then(|| (!gone.is_empty(), all.join("; ")))
}

/// How many notes are named at once, in the daily line and where work is saved or sent.
const NAMED: usize = 5;

/// What the marks of one file leave to say: its rounded numbers, and what the strict look names.
#[derive(Default)]
pub struct Notes {
    /// Each with how far off it is.
    rounded: Vec<(u64, String)>,
    look: Vec<(usize, String)>,
    unquoted: Vec<usize>,
}

const FAR: &str = "in the source, but nowhere near the words of this statement";
pub(crate) const NO_QUOTE: &str = "the statement cites something and carries no quote";

impl Notes {
    pub fn add(&mut self, line: usize, read: &[(String, Stand)]) {
        let (mut far, mut exact) = (Vec::new(), Vec::new());
        for (n, stand) in read {
            match stand {
                Stand::Far { at } => far.push(format!("{n} ({at})")),
                Stand::Near { finer: Some(e) } => exact.push(format!("{n} ({e})")),
                Stand::Rounded { exact: e, near, off } => {
                    let one = format!("{n} ({e}{})", if *near { "" } else { ", elsewhere in the source" });
                    if !self.rounded.iter().any(|(_, r)| *r == one) {
                        self.rounded.push((*off, one.clone()));
                    }
                    exact.push(one);
                }
                _ => {}
            }
        }
        if !far.is_empty() {
            self.look.push((line, format!("{FAR}: {}", far.join("; "))));
        }
        if !exact.is_empty() {
            self.look.push((line, format!("the source has a more exact figure: {}. Does the exact figure change the conclusion? Look at limits, comparisons and sums.", exact.join(", "))));
        }
    }

    pub fn no_quote(&mut self, line: usize) {
        self.unquoted.push(line);
    }

    /// One note of CHK-6 for the whole file, and those of the strict look, which [`shown`] takes out again unless they were asked for.
    pub fn findings(mut self, path: &str) -> Vec<Finding> {
        let note = |line, rule, reason| Finding { path: path.into(), line, rule, level: Level::Note, reason };
        let mut out = Vec::new();
        if !self.rounded.is_empty() {
            self.rounded.sort_by_key(|(off, _)| std::cmp::Reverse(*off));
            let more = self.rounded.len().saturating_sub(NAMED);
            let tail = if more > 0 { format!(", and {more} more; `--strict` names them all") } else { String::new() };
            out.push(note(1, "CHK-6", format!("rounded, with the source's number in brackets: {}{tail}", self.rounded[..self.rounded.len() - more].iter().map(|(_, r)| r.as_str()).collect::<Vec<_>>().join(", "))));
        }
        out.extend(self.look.into_iter().map(|(line, reason)| note(line, STRICT, reason)));
        out.extend(self.unquoted.into_iter().map(|line| note(line, STRICT, NO_QUOTE.into())));
        out
    }
}

pub(crate) const STRICT: &str = "CHK-24";

/// What a check prints: the notes of the strict look only when it was asked for, then in place of the short one on rounded numbers, and
/// none that a mark on the same line already says.
pub fn shown(findings: Vec<Finding>, strict: bool) -> Vec<Finding> {
    let said: Vec<usize> = findings.iter().filter(|f| f.level == Level::Noted && f.reason.contains("carries no quote")).map(|f| f.line).collect();
    findings.into_iter().filter(|f| match f.rule {
        STRICT => strict && !(f.reason == NO_QUOTE && said.contains(&f.line)),
        "CHK-6" => !strict || f.level != Level::Note,
        _ => true,
    }).collect()
}

/// A file looked at where it is saved or sent: how to name it, whether it was checked as an answer, and what was found.
pub struct Looked {
    pub file: String,
    pub answer: bool,
    pub findings: Vec<Finding>,
}

/// The strict look where work is saved or sent (CHK-24): five notes in all, doubtful numbers first, then rounded ones, those far from
/// their words and statements with no quote; then how many more, and for each file with notes not shown the command that shows them.
pub fn look(files: &[Looked]) -> String {
    let mut notes: Vec<(&Looked, &Finding)> = files.iter().flat_map(|l| l.findings.iter().filter(|f| f.rule == STRICT || f.reason.contains(ASK)).map(move |f| (l, f))).collect();
    notes.sort_by_key(|(_, f)| if f.reason.contains(ASK) { 0 } else if f.reason == NO_QUOTE { 3 } else { 1 + u8::from(f.reason.starts_with(FAR)) });
    let (first, rest) = notes.split_at(notes.len().min(NAMED));
    let mut out: String = first.iter().map(|(l, f)| format!("{}:{}: {} {}: {}\n", l.file, f.line, f.rule, f.level.as_str(), f.reason)).collect();
    if !rest.is_empty() {
        out.push_str(&format!("{} more. To see them all:\n", rest.len()));
        for l in files.iter().filter(|l| rest.iter().any(|(r, _)| std::ptr::eq(*r, *l))) {
            out.push_str(&format!("  delphi check {} --strict{}\n", crate::capture::shell_quote(&l.file), if l.answer { " --answer" } else { "" }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(text: &str) -> Vec<Text> {
        vec![Text::new("s-x", 1, text)]
    }
    fn stand(statement: &str, text: &str) -> Vec<(String, String)> {
        read(statement, Signs::default(), &source(text)).into_iter().map(|(n, s)| (n, match s {
            Stand::Near { finer: None } => "near".into(),
            Stand::Near { finer: Some(e) } => format!("near, finer {e}"),
            Stand::Far { at } => format!("far {at}"),
            Stand::Rounded { exact, near, .. } => format!("{} {exact}", if near { "rounded" } else { "rounded far" }),
            Stand::Doubtful { exact, .. } => format!("doubtful {exact}"),
            Stand::Missing => "missing".into(),
        })).collect()
    }
    fn one(statement: &str, text: &str) -> String {
        let all = stand(statement, text);
        assert_eq!(all.len(), 1, "{statement}: {all:?}");
        all[0].1.clone()
    }
    fn far(text: &str) -> String {
        format!("{text}{}", "\nnothing here".repeat(60))
    }

    #[test]
    fn chk_6_a_number_is_matched_as_a_whole_figure() {
        for (n, text) in [("10%", "grew 2010% in total"), ("5", "there were 15 of them"), ("5", "a share of 1.5.2"), ("1,200", "the 11,200 total")] {
            assert_eq!(one(n, text), "missing", "{n} in {text}");
        }
        for (n, text) in [("10%", "grew 10% in total"), ("5", "there were 5. then more"), ("1,200", "about 1200 people"), ("2004", "in 2004, the lag"), ("5", "MAX = five"), ("30s", "waits 30"), (".05", "p < 0.05")] {
            assert_eq!(one(n, text), "near", "{n} in {text}");
        }
    }

    #[test]
    fn chk_6_rounding_up_or_down_never_fails_near_or_far() {
        for n in ["73", "72", "70"] {
            assert_eq!(one(&format!("The accuracy of readers was {n}."), "The accuracy of readers was 72.9."), "rounded 72.9");
            assert_eq!(one(&format!("The accuracy of readers was {n}."), &(far("The accuracy of readers.") + " 72.9")), "rounded far 72.9");
        }
        assert_eq!(one("73%", "it was 72.9%"), "rounded 72.9%");
        assert_eq!(one("0.225", "0.2250"), "near", "the same number is not called rounded");
    }

    #[test]
    fn chk_6_a_round_number_is_the_nearest_not_the_next() {
        assert_eq!(one("80", "72.9"), "missing");
        assert_eq!(one("100", "140"), "rounded 140");
        assert_eq!(one("200", "140"), "missing");
        assert_eq!((one("70", "75"), one("80", "75")), ("rounded 75".into(), "rounded 75".into()));
    }

    #[test]
    fn chk_6_a_figure_more_exact_than_its_source_does_not_count() {
        assert_eq!(one("72.9", "73"), "missing");
        assert_eq!(one("1,234,567", "1.2 million"), "missing");
    }

    #[test]
    fn chk_6_a_share_counts_as_its_percentage() {
        assert_eq!(one("23.5%", "0.235"), "near");
        assert_eq!(one("23.5 percent", "0.235"), "near");
        assert_eq!((one("24%", "0.235"), one("20%", "0.235")), ("rounded 0.235".into(), "rounded 0.235".into()));
        assert_eq!(one("30%", "0.235"), "missing");
        assert_eq!(one("5 trials", "0.05"), "missing");
        assert_eq!(one("23.5%", "0.235%"), "missing", "a percentage is no share");
    }

    #[test]
    fn chk_6_millions_belong_to_their_number() {
        for n in ["1.2 million", "1.3 million"] {
            assert_eq!(one(n, "1,234,567"), "rounded 1,234,567");
        }
        assert_eq!(one("1.4 million", "1,234,567"), "missing");
        assert_eq!(one("1.2 million", "it took 1.2 seconds"), "missing");
        assert_eq!(one("20 million", "21,400,000"), "rounded 21,400,000");
        assert_eq!(one("30 million", "21,400,000"), "missing");
        assert_eq!((one("100K", "97,900"), one("100K", "100"), one("100K", "97.9")), ("rounded 97,900".into(), "missing".into(), "missing".into()));
        assert_eq!((one("1,200,000", "1.2 million"), one("2 million", "two million")), ("near".into(), "near".into()));
        assert_eq!(stand("3-5 million", "3,000,000 to 5,000,000"), [("3".into(), "near".into()), ("5 million".into(), "near".into())]);
    }

    #[test]
    fn chk_6_a_more_exact_figure_near_comes_before_an_exact_one_far_away() {
        let text = far("Judges needed 4.96 minutes per answer.") + "\n5 rooms";
        assert_eq!(one("Judges needed 5 minutes.", &text), "rounded 4.96");
        assert_eq!(one("Judges needed 5 minutes.", &(far("Judges needed minutes.") + "\n5 rooms, 4.96 rows")), "far s-x, line 62");
        assert_eq!(one("Judges needed 5 minutes.", "Judges needed 4.96 minutes, where 5 minutes are allowed."), "near, finer 4.96");
        assert_eq!(one("Judges needed 5 minutes.", &(far("Judges needed minutes.") + "\n4.7 and 4.96 and 5.4")), "rounded far 4.96", "the closest");
    }

    #[test]
    fn chk_6_both_ends_of_a_range_are_looked_for() {
        for dash in ["-", "–", " to "] {
            let read = stand(&format!("It was 72{dash}99%."), "from 0.72 to 0.99");
            assert!(read.len() == 2 && read.iter().all(|(_, s)| s == "near"), "{dash}: {read:?}");
        }
        assert_eq!(stand("It was 72-98%.", "from 72% to 99%")[1], ("98%".into(), "missing".into()));
    }

    #[test]
    fn chk_6_a_decimal_printed_twice_counts_once() {
        assert_eq!(one("0.77", "rose to 0.770.77 in all"), "near");
        assert_eq!(one("0.78", "rose to 0.770.77 in all"), "missing");
        assert_eq!(one("0.8", "rose to 0.770.77 in all"), "rounded 0.77");
        assert_eq!(one("12", "over 1212 runs"), "missing");
    }

    #[test]
    fn chk_6_ids_labels_names_and_days_are_no_numbers() {
        for none in [
            "It holds (arXiv:2608.25553v2, 2608.25553).", "See doi 10.1038/s41562-025-02194-6.", "See PMID: 38123456 and PubMed 38123456.",
            "At https://example.org/2024/5?p=7 and [here](https://example.org/9).", "At src/a.rs#L10-L12, src/a.rs:12 [source: a.md#L3-L9] [s-p-1].",
            "It holds [9], [9, 12], [9-11] and [^9].", "On 2026-12-03 it held.", "GPT-5.4, A3, LIB-14, F1, sha256 and COVID-19.",
            "Table 3, Figures 2 and 4, Fig. 5, section 4.2, §7, chapters 2-4 and Appendix 1.", "3. It holds.", "- 3) It holds.", "## 3.1 Results", "**3.** It holds.",
            "Two reasons: (1) cost, (2) time.", "Commit 7f3a9b2 holds.",
        ] {
            assert_eq!(stand(none, "nothing"), [], "{none}");
        }
        // Beside them, what is one.
        for (some, n) in [("16 questions in Table 3", "16"), ("## 3.5 million users", "3.5 million"), ("in 2026", "2026"), ("a figure of 40", "40"), ("n=100", "100"), ("caught—72%", "72%"), ("a 7-point scale", "7"), ("(72%)", "72%"), ("$5", "5")] {
            assert_eq!(stand(some, "nothing"), [(n.into(), "missing".into())], "{some}");
        }
    }

    #[test]
    fn chk_6_a_number_after_a_table_or_a_paper_is_still_read() {
        for (statement, n) in [("In Table 2, 45 readers agreed", "45"), ("In section 4, 312 people agreed", "312"), ("In Table 2 and 45 readers", "45"), ("Tables 2 and 3, 45 readers", "45"), ("From PubMed, 312 trials were screened", "312"), ("In PubMed 312 trials", "312")] {
            let all = stand(statement, "there were 12");
            assert_eq!(all, [(n.to_string(), "missing".to_string())], "{statement}");
        }
        for statement in ["Tables 2, 3 and 4 agree", "Sections 2-3 and 4-5 agree", "Figures 2, 3, and 4", "Table 2-3 and", "Fig. 2 to 4", "see PMID: 312", "PubMed 31234567, 31234568", "Table 2, section 3"] {
            assert_eq!(stand(statement, "nothing"), [], "{statement}");
        }
    }

    #[test]
    fn chk_6_emphasis_units_and_other_scripts_make_no_name() {
        for (statement, n) in [("_45%_ agreed", "45%"), ("__45__ agreed", "45"), ("准确率为45%", "45%"), ("45人参加了调查", "45"), ("it holds 250kcal", "250"), ("at 120mmHg", "120"), ("a sub-45% share", "45%"), ("readers--45%", "45%"), ("readers--45 of them", "45")] {
            assert_eq!(stand(statement, "there were 12"), [(n.to_string(), "missing".to_string())], "{statement}");
        }
        for statement in ["GPT-5.4 and A3", "LIB-14", "sha256", "answer.rs:12", "commit 7f3a9b", "commit 1234abcd", "gpt_5 and GPT_5_4", "COVID-19", "_GPT-5_"] {
            assert_eq!(stand(statement, "nothing"), [], "{statement}");
        }
    }

    #[test]
    fn chk_6_a_dash_with_spaces_does_not_make_a_year_of_millions() {
        assert_eq!(stand("In 2019 – 5 million readers", "in 2019 there were 5 million readers"), [("2019".to_string(), "near".to_string()), ("5 million".to_string(), "near".to_string())]);
        assert_eq!(one("2019", "in 2019 – 5 million readers"), "near");
        // Some print a range that way.
        assert_eq!(stand("3 – 5 million", "3-5 million").iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), ["near", "near"]);
    }

    /// Check (12).
    #[test]
    fn chk_6_a_percent_sign_that_stands_apart_is_doubtful() {
        let table = "Error rate (%)\n\nReaders | 0.5\nJudges | 0.83";
        for (n, text, want) in [
            ("0.5%", "0.5, 0.8 and 1.2%", "doubtful 0.5"), ("0.5%", table, "doubtful 0.5"), ("0.8%", table, "doubtful 0.83"), ("0.5%", "0.5", "missing"), ("0.5%", "0.5 there and 23% of readers", "missing"),
            ("0.5%", "23% of readers and then 0.5", "missing"), ("23%", "23 patients", "doubtful 23"), ("23", "23% of patients", "doubtful 23%"), ("72%", "Accuracy (%): 72", "near"), ("73%", "Accuracy (%): 72.9", "rounded 72.9"),
            ("72%", "70, 72 and 75%", "near"), ("50", "0.5", "missing"), ("0.5", "50", "missing"), ("100%", "1 patient", "missing"), ("0.5", "0.5%", "missing"),
            ("0.235", "23.5%", "near"), ("50%", "0.5", "near"), ("50%", table, "near"), ("0.5%", "0.005", "near"), ("100%", "1.0", "near"), ("0.24", "23.5%", "rounded 23.5%"), ("0.30", "23.5%", "missing"),
            ("7%", "GPT-7", "missing"), ("5%", "version 5", "missing"),
            ("0.5%", "Percentage | 0.5", "doubtful 0.5"), ("0.5%", "in percentages: 0.5", "doubtful 0.5"), ("0.5%", "in per cent: 0.5", "doubtful 0.5"), ("0.5%", "Percentile | 0.5", "missing"), ("0.5%", "0.5, 0.8 to 1.2%", "doubtful 0.5"), ("0.8%", "0.5, 0.8 to 1.2%", "near"), ("95%", "the 95 percentile", "doubtful 95"), ("0.5%", "0.5 percentile", "missing"), ("5%", "5 percentage points", "near"), ("0.5%", "7 percentage points, 0.5", "missing"),
        ] {
            assert_eq!(one(n, text), want, "{n} for {text}");
        }
        let gap = |sign: &str, n: usize| format!("{sign}{}0.5", " ".repeat(n));
        assert_eq!([one("0.5%", &gap("%", REACH - 1)), one("0.5%", &gap("%", REACH)), one("0.5%", &gap("(%)", 2000)), one("0.5%", "0.5 of all (%)")], ["doubtful 0.5", "missing", "doubtful 0.5", "missing"]);
    }

    /// Check (13).
    #[test]
    fn chk_6_a_scale_that_stands_apart_is_doubtful() {
        for (n, heading, there) in [("$5.2M", "Revenue ($M)", "5.2"), ("7B", "Params (B)", "7"), ("5.2 million", "Sales (in millions of dollars)", "5.2"), ("5.2 million", "Sales (000)", "5,200"), ("7,000", "Counts (000)", "7"), ("£5m", "in £m", "5"), ("100K", "(£000)", "100")] {
            for far in [0, 2000] {
                assert_eq!(one(n, &format!("{heading}{}\n{there}", "\n".repeat(far))), format!("doubtful {there}"), "{n} under {heading}, {far}");
            }
        }
        let after = |n: usize| format!("in millions{}7", " ".repeat(n));
        assert_eq!([one("7 million", "5 million and a bare 7"), one("7 million", &after(300)), one("7 million", &after(400)), one("7 million", "$k$ and 7")], ["missing", "doubtful 7", "missing", "missing"]);
        assert_eq!(one("5 million", "5, 6 and 7 million"), "doubtful 5");
        // In brackets a small letter needs a currency before it, and any letter fills them.
        for (n, clue) in [("7 million", "(£m)"), ("7 million", "(USD m)"), ("7 million", "(US$ m)"), ("7 million", "(in M)"), ("7 million", "(M)"), ("7 billion", "(bn)"), ("7 thousand", "(K)"), ("7 thousand", "(in 000)"), ("7 million", "(In Millions)")] {
            assert_eq!(one(n, &format!("{clue}{}7", " ".repeat(500))), "doubtful 7", "{n} after {clue}");
        }
        for (n, none) in [("7 billion", "(a) cost, (b) time:"), ("7 million", "(m)"), ("7 million", "(in m)"), ("7 thousand", "(k)"), ("7 million", "(M = 4.2)"), ("7 million", "(us m)")] {
            assert_eq!(one(n, &format!("{none} 7")), "missing", "{n} after {none}");
        }
        // In the work, for the statement.
        let work = ["| Year | Revenue ($M) |", "", "| 2025 | 5.2 |"];
        let read = |n: &str| read(n, signs(&work)[2], &source("It made $5.2 million."));
        assert!(matches!(&read("5.2")[0].1, Stand::Doubtful { exact, .. } if exact == "5.2 million"), "{:?}", read("5.2"));
        assert_eq!((&read("5.3")[0].1, one("5.2", "It made $5.2 million.").as_str()), (&Stand::Missing, "missing"));
    }

    /// Check (14).
    #[test]
    fn chk_6_a_number_rounded_from_what_may_be_a_year_is_doubtful() {
        for (n, text, want) in [
            ("2,000 readers", "N = 1987", "doubtful 1987"), ("2,000 readers", "| 1987 |", "doubtful 1987"), ("2,000 readers", "1987 readers", "doubtful 1987"), ("2020", "in 2021", "doubtful 2021"), ("2,000", "2,021", "rounded 2,021"),
            ("2019", "in 2021", "missing"), ("2021", "in 2021", "near"), ("2000", "$2021", "rounded 2021"), ("2000", "2101", "rounded 2101"),
        ] {
            assert_eq!(one(n, text), want, "{n} for {text}");
        }
    }

    /// Check (15).
    #[test]
    fn chk_6_nothing_is_rounded_to_or_from_a_version_or_a_label() {
        for (n, text) in [("5", "GPT-5.4"), ("5", "version 5.4"), ("5", "release 5.4"), ("5", "ver. 5.4"), ("5", "v5.4"), ("5", "5.4.1"), ("version 5", "5.4 was there"), ("release 5", "5.4 was there"), ("4", "Table 4.2"), ("2000", "on 2026-12-03"), ("2600", "see 2608.25553"), ("5", "§ 5.4")] {
            assert_eq!(one(n, text), "missing", "{n} from {text}");
        }
        for (n, text) in [("5.4", "GPT-5.4"), ("5.4", "version 5.4"), ("4.2", "Table 4.2")] {
            assert_eq!(one(n, text), "near", "{n} in {text}");
        }
        for (n, text, exact) in [("63%", "72.9% v 63.1%", "63.1%"), ("63", "72.9 v 63.1", "63.1"), ("5", "conversion 5.4", "5.4")] {
            assert_eq!(one(n, text), format!("rounded {exact}"), "{n} from {text}");
        }
    }

    /// Check (15) again, with a percent sign above: it is supplied to no label, table number or part of a day.
    #[test]
    fn chk_6_no_sign_is_supplied_to_what_is_no_number() {
        for (n, text) in [("7%", "Accuracy (%)\nGPT-7 was tried"), ("7%", "Accuracy (%)\nTable 7 shows it"), ("12%", "Accuracy (%)\non 2026-12-03"), ("5%", "Accuracy (%)\nversion 5"), ("7B", "Params (B)\nGPT-7 was tried")] {
            assert_eq!(one(n, text), "missing", "{n} for {text}");
        }
    }

    #[test]
    fn chk_6_a_loose_percent_sign_is_asked_about_and_one_in_brackets_counts() {
        for (n, text, want) in [
            ("72%", "Accuracy in %\n72", "doubtful 72"), ("73%", "Accuracy in percent\n72.9", "doubtful 72.9"), ("0.72", "Accuracy in %\n72", "doubtful 72"), ("0.72", "Accuracy\n72", "missing"), ("23%", "twenty percent of readers, then 23 patients", "doubtful 23"),
            ("72%", "Accuracy (percent)\n72", "doubtful 72"), ("72%", "Accuracy (in %)\n72", "near"), ("73%", "Accuracy [%]\n72.9", "rounded 72.9"), ("0.72", "Accuracy (%)\n72", "near"), ("72%", "between 70, 72 and 75%", "near"),
            ("72%", &format!("(%){}72", " ".repeat(500)), "doubtful 72"), ("72%", "72 (%)", "doubtful 72"),
        ] {
            assert_eq!(one(n, text), want, "{n} for {text}");
        }
    }

    #[test]
    fn chk_6_a_raised_point_between_digits_is_a_decimal_point() {
        for (n, text, want) in [("72.9", "it was 72·9", "near"), ("72·9", "it was 72.9", "near"), ("73%", "it was 72·9%", "rounded 72·9%"), ("9", "it was 72·9", "missing"), ("1.2", "1.2·10 of them", "near"), ("5", "5 · 6", "near")] {
            assert_eq!(one(n, text), want, "{n} for {text}");
        }
    }

    #[test]
    fn chk_6_trillions_and_the_short_forms_of_millions_are_scales() {
        for (n, text) in [("2 trillion", "$2 tn"), ("£2tn", "2 trillion"), ("$5mn", "5 million"), ("€5mln", "5,000,000"), ("5 million", "5 MLN"), ("2,000 billion", "2 trillion")] {
            assert_eq!(one(n, text), "near", "{n} for {text}");
        }
        for (n, text) in [("5 mn", "5"), ("2 trillion", "2"), ("5", "$5tn"), ("5 million", "the mln of 5"), ("5 million", "5mn2")] {
            assert_eq!(one(n, text), "missing", "{n} for {text}");
        }
        for (n, text) in [("2 trillion", "GDP (tn) 2"), ("2 trillion", "GDP in trillions 2"), ("5 million", "Sales (€ Mln) 5"), ("5 million", "in £mn 5")] {
            assert!(one(n, text).starts_with("doubtful"), "{n} for {text}: {}", one(n, text));
        }
    }

    #[test]
    fn chk_6_the_number_of_a_page_is_none() {
        for none in ["on page 12", "see p. 12", "see p.12", "(pp. 12, 14 and 20)", "pp. 12-14", "Pages 12 and 14"] {
            assert_eq!(stand(none, "nothing"), [], "{none}");
        }
        for (some, n) in [("12 pages", "12"), ("p = 0.05", "0.05"), ("p. 0.05", "0.05"), ("p 12", "12"), ("page 3, 45 readers", "45")] {
            assert_eq!(stand(some, "nothing"), [(n.into(), "missing".into())], "{some}");
        }
        assert_eq!(one("12%", "see p. 12"), "missing");
    }

    /// Check (9), and what is asked of a doubtful number.
    #[test]
    fn chk_6_a_missing_number_is_said_beside_a_doubtful_one() {
        let told = |statement: &str| said(&read(statement, Signs::default(), &source("23 patients")), "it");
        for statement in ["23% and 99", "99 and 23%"] {
            let (missing, why) = told(statement).unwrap();
            assert!(missing && why == "99 is not in it: read the source again, or cite the file that holds the sum; 23% (the source has 23; it has no percent sign): is that what the source means?", "{why}");
        }
        assert!(matches!(told("23%"), Some((false, _))) && told("23").is_none());
    }

    #[test]
    fn chk_6_zeros_after_the_point_are_not_more_exact() {
        for (n, text) in [("62.0", "62"), ("62", "62.0"), ("0.80", "0.8"), ("0.8", "0.80"), ("72.0%", "72%"), ("60", "60.0"), ("62.0", "62.00")] {
            assert_eq!(one(n, text), "near", "{n} in {text}");
        }
        assert_eq!((one("62.1", "62"), one("73.0", "72.96")), ("missing".into(), "rounded 72.96".into()));
    }

    #[test]
    fn chk_6_a_letter_for_thousands_or_millions_belongs_to_its_number() {
        for (n, text) in [("$5 bn", "$5 billion"), ("5 billion", "it was $5 bn"), ("5 million", "for £5m"), ("£5m", "5 million"), ("7B", "7b"), ("7B", "the Qwen-7B model"), ("5M", "5 million"), ("$5 M", "5 million")] {
            assert_eq!(one(n, text), "near", "{n} in {text}");
        }
        for (n, text) in [("100K", "100"), ("£5m", "5"), ("£ 5m", "5"), ("$5 bn", "5"), ("5 bn", "5"), ("$5 M", "5"), ("5M", "5"), ("5", "5 bn"), ("5MB", "5 million"), ("100 km", "100,000"), ("5 million", "5MB"), ("5ms", "5 million")] {
            assert_eq!(one(n, text), "missing", "{n} in {text}");
        }
        assert_eq!((one("$1.2M", "1,234,567"), one("$1.4M", "1,234,567")), ("rounded 1,234,567".into(), "missing".into()));
        // A range hands its sign, letter or currency to both ends.
        for (statement, text) in [("100-200K", "100,000 and 200,000"), ("$3-5m", "$3 million to $5 million"), ("3–5B", "3 billion, 5 billion"), ("3 to 5K", "3,000 and 5,000")] {
            assert!(stand(statement, text).iter().all(|(_, s)| s == "near"), "{statement}: {:?}", stand(statement, text));
        }
        for (statement, text) in [("$3-5m", "3 and 5"), ("100-200K", "100 and 200")] {
            assert!(stand(statement, text).iter().all(|(_, s)| s == "missing"), "{statement}: {:?}", stand(statement, text));
        }
    }

    #[test]
    fn chk_6_a_letter_that_may_be_a_unit_is_read_both_ways() {
        for (n, text) in [("5m", "5"), ("5m", "5 million"), ("5 m", "5"), ("300 K", "300 kelvin"), ("300 K", "300,000"), ("100 k", "100,000"), ("512 B", "512"), ("5", "5 m"), ("5 million", "5 M")] {
            assert_eq!(one(n, text), "near", "{n} in {text}");
        }
        // It is rounded either way too.
        for (n, text, exact) in [("5m", "4.96 million", "4.96 million"), ("5m", "4.96", "4.96"), ("73 metres", "72.9 m", "72.9 m"), ("73 m", "72.9 metres", "72.9"), ("73 m", "72.9 m", "72.9 m"), ("73 metres", "72.9 to 81.2 m", "72.9"), ("73 metres", "72.9-81.2 m", "72.9"), ("81 metres", "72.9 to 81.2 m", "81.2 m"), ("73 million", "72.9 to 81.2 m", "72.9")] {
            assert_eq!(one(n, text).replace(" far", ""), format!("rounded {exact}"), "{n} from {text}");
        }
        for (n, text) in [("5M", "4.96"), ("5", "4.96M"), ("5", "$4.96m"), ("3", "2.9 to 5 million")] {
            assert_eq!(one(n, text), "missing", "{n} from {text}");
        }
    }

    #[test]
    fn chk_6_a_decimal_that_opens_a_wrapped_line_is_no_list_number() {
        for text in ["an accuracy of\n72.9. Judges", "(mean\n72.9) and", "an accuracy of\n72.9."] {
            assert_eq!(one("73", text), "rounded 72.9", "{text}");
        }
        assert_eq!(one("1,200", "a total of\n1234. Judges"), "rounded 1234");
        assert_eq!((one("10", "\n12. Judges"), one("10", "\n12) Judges")), ("missing".into(), "missing".into()));
    }

    #[test]
    fn chk_6_square_units_and_currency_codes_make_no_name() {
        for (n, text, exact) in [("1,200 m2", "1,234m2", "1,234"), ("1,200m2", "1,234 m2", "1,234"), ("1,200 km2", "1,234km2", "1,234"), ("1,200", "1,234cm3", "1,234"), ("1.2 million", "USD1,234,567", "1,234,567"), ("EUR1,200", "1,234", "1,234")] {
            assert_eq!(one(n, text), format!("rounded {exact}"), "{n} from {text}");
        }
        for none in ["GPT5 and PHP8", "COP28", "7m2a", "AUSD5", "commit 7f3"] {
            assert_eq!(stand(none, "nothing"), [], "{none}");
        }
    }

    #[test]
    fn chk_6_letters_that_change_length_in_small_letters_do_no_harm() {
        for odd in ["\u{130}\u{130}\u{130}", "\u{212a}\u{212a}\u{212a}"] {
            assert_eq!(one("73", &format!("{odd} [source: x] 72.9")), "rounded 72.9");
            assert_eq!(crate::answer::source_span(&format!("{odd} [source: {odd}]")).map(|s| s.2), Some(odd.to_string()));
        }
    }

    #[test]
    fn chk_6_one_long_line_is_read_in_a_few_seconds() {
        let n = 100_000;
        let lines = [
            format!("Table 1 {}", "7 ".repeat(n)), "0.12,0.53,".repeat(n / 2), "7-7-7-".repeat(n / 3), "a.b:7:7:".repeat(n / 2), "Tables 1, ".to_string() + &"7, ".repeat(n), "7 v ".repeat(n), "7 % (".repeat(n), "123 ".repeat(n), "0.5, ".repeat(n) + "0.6%",
            "[source: x] 7 ".repeat(n / 10), "[s-x] 7 ".repeat(n / 10), "[source: 7 ".repeat(n / 10), "[".repeat(n) + "]", "[".repeat(1_000_000), "[s-".repeat(n),
        ];
        for line in lines {
            let from = std::time::Instant::now();
            stand("It was 73.", &line);
            let took = from.elapsed().as_secs_f32();
            assert!(took < 5.0, "{}: {took}", &line[..12]);
        }
    }

    #[test]
    fn chk_6_thin_and_no_break_spaces_part_thousands() {
        for space in ['\u{2009}', '\u{202f}', '\u{a0}'] {
            assert_eq!(one("12,345", &format!("some 12{space}345 were")), "near");
            assert_eq!(one(&format!("12{space}345"), "some 12,345 were"), "near");
            assert_eq!(one("345", &format!("some 12{space}345 were")), "missing");
            assert_eq!(one_line(&format!(" a{space} 12{space}345  b{space}6\n7 ")), format!("a 12{space}345 b 6 7"));
        }
        for (n, text) in [("12,345", "some 12 345 were"), ("12 345", "some 12,345 were"), ("12 345", "some 12\u{202f}345 were"), ("1 234 567", "some 1,234,567")] {
            assert!(one(n, text).starts_with("doubtful 1"), "{n} for {text}: {}", one(n, text));
        }
        assert_eq!(one("12 345", "some 12,345 were"), "doubtful 12,345");
        for text in ["some 12,345 were", "some 12 345 were"] {
            assert!(stand("12 346", text).iter().any(|(_, s)| s == "missing"), "{text}");
        }
        // Its parts are looked for first.
        assert!(stand("in 12 345 of them", "12 rooms, 345 readers and 12,345 more").iter().all(|(_, s)| s == "near"));
    }

    #[test]
    fn chk_6_near_is_two_words_or_those_there_are() {
        let text = far("Readers answered well.") + "\n16 answers";
        assert_eq!(one("Readers answered 16 times.", &text), "far s-x, line 62", "one of two words");
        assert_eq!(one("It answers 16.", &text), "near", "the one it has");
        assert_eq!(one("It is 16.", &text), "near", "it has none");
        assert_eq!(read("Readers answered 16 times.", Signs::default(), &[Text::quote("all 16")])[0].1, Stand::Near { finer: None });
    }

    #[test]
    fn chk_24_strict_names_each_rounded_number_once() {
        let mut notes = Notes::default();
        notes.add(3, &read("73 of them, and 6", Signs::default(), &source("72.9 and 5.7")));
        let all = notes.findings("a.md");
        let said = |strict| shown(all.clone(), strict).iter().map(|f| f.line_text()).collect::<Vec<_>>().join("\n");
        for (strict, rule) in [(false, "CHK-6"), (true, "CHK-24")] {
            let said = said(strict);
            assert!(said.matches("73 (72.9)").count() == 1 && said.matches("6 (5.7)").count() == 1 && said.contains(rule), "{said}");
        }
    }

    #[test]
    fn chk_24_the_command_is_given_for_each_file_with_more_notes() {
        let look_of = |file: &str, statements: &[&str], quoted: bool| {
            let mut notes = Notes::default();
            for (i, s) in statements.iter().enumerate() {
                notes.add(i + 1, &read(s, Signs::default(), &source(&(far("The readers agreed.") + " 41 and 72.9"))));
                if !quoted {
                    notes.no_quote(i + 1);
                }
            }
            Looked { file: file.into(), answer: false, findings: notes.findings(file) }
        };
        let far_away = "The readers agreed on 41";
        let files = [look_of("a.md", &["The readers", "The readers", "The readers"], false), look_of("b.md", &[far_away, "It was 73", far_away], true), look_of("c.md", &["The readers", "It was 73", "The readers"], false)];
        let said = look(&files);
        let kinds: Vec<u8> = said.lines().take(5).map(|l| if l.contains("more exact") { 0 } else if l.contains(FAR) { 1 } else { 2 }).collect();
        assert_eq!(kinds, [0, 0, 1, 1, 2], "{said}");
        assert!(said.contains("5 more."), "{said}");
        // All of b.md was shown.
        let named: Vec<&str> = said.lines().filter(|l| l.contains("delphi check")).collect();
        assert!(named.len() == 2 && named[0].contains("a.md") && named[1].contains("c.md"), "{said}");
    }

    #[test]
    fn chk_6_rounded_figures_stand_by_how_far_off_they_are_for_the_sources_number() {
        let mut notes = Notes::default();
        notes.add(1, &read("10 and 20", Signs::default(), &source("10.4 and 19.22")));
        let said = shown(notes.findings("a.md"), false);
        assert!(said[0].reason.ends_with(": 20 (19.22), 10 (10.4)"), "{said:?}");
    }

    #[test]
    fn chk_6_rounded_figures_give_one_note_of_at_most_five() {
        let mut notes = Notes::default();
        let text = source("1.2 2.2 3.2 4.2 5.2 6.2 7.2 8.2");
        // Named as they come, 8 first; said by how far each is off for its size.
        (1..=8).rev().for_each(|n| notes.add(9 - n, &read(&n.to_string(), Signs::default(), &text)));
        let said = shown(notes.findings("a.md"), false);
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0].line_text(), "a.md:1: CHK-6 note: rounded, with the source's number in brackets: 1 (1.2), 2 (2.2), 3 (3.2), 4 (4.2), 5 (5.2), and 3 more; `--strict` names them all");
    }
}
