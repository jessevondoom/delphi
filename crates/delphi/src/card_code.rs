//! The console's side of the card code (`specs/146` §18.2, `specs/058` §26.3): how each line typed while a card waits is sorted, and
//! the lines it prints. Pure, so it is tested without a terminal. The daemon draws and checks the code; this only reads what the
//! operator typed and decides where it goes, before anything is sent anywhere.

/// The 31-character alphabet of a card code: digits and capital letters without `0 1 I L O`.
pub const ALPHABET: &str = "23456789ABCDEFGHJKMNPQRSTUVWXYZ";

/// A card code's text without spaces and in capitals, when it is exactly four characters of the alphabet ("code-shaped").
pub fn code_shaped(s: &str) -> Option<String> {
    let c: String = s.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_ascii_uppercase()).collect();
    (c.chars().count() == 4 && c.chars().all(|c| ALPHABET.contains(c))).then_some(c)
}

/// Where one line goes while a card's code is live (`specs/146` §18.2 item 4), in the order of the spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sorted {
    /// Holds the live code and is not an attempt: dropped, never sent, stored or logged, no strike (form 0).
    HoldsCode,
    /// Starts with `y`/`yes` (and may hold the code): not an answer, no strike, a hint (form 5).
    YesHint,
    /// A code attempt, with the action the daemon takes: `once`, `similar` or `session` (forms 2 and 3).
    Attempt { action: &'static str, code: String },
    /// `n`, `no`, an empty line, `/n`: deny (form 4).
    Deny,
    /// `d` or `/d`: show the details (form 4).
    Details,
    /// A slash command that does not hold the code (`/usage`, `/quit`): it is sent as always, since sending it never depends on the code.
    Command(String),
    /// Ordinary chat (after the `\` escape is removed): held while the code is live (forms 1 and 6).
    Chat(String),
}

/// Sort `line` against the live `code`.
pub fn sort(line: &str, code: &str) -> Sorted {
    let t = line.trim();
    let holds = |s: &str| {
        let squash: String = s.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_ascii_uppercase()).collect();
        squash.contains(code)
    };
    let (word, rest) = match t.split_once(char::is_whitespace) {
        Some((w, r)) => (w, r.trim()),
        None => (t, ""),
    };
    // forms 2 and 3 come before form 0: a code-shaped line is an attempt, whatever it holds
    if let Some(c) = code_shaped(t) {
        return Sorted::Attempt { action: "once", code: c };
    }
    if matches!(word.to_ascii_lowercase().as_str(), "a" | "s" | "/a" | "/s") {
        if let Some(c) = code_shaped(rest) {
            let action = if word.to_ascii_lowercase().ends_with('a') { "similar" } else { "session" };
            return Sorted::Attempt { action, code: c };
        }
    }
    let lower = t.to_ascii_lowercase();
    // `y 4KQ7` is the hint, not the "holds the code" line: both drop the line with no strike
    if matches!(word.to_ascii_lowercase().as_str(), "y" | "yes" | "/y") {
        return Sorted::YesHint;
    }
    if holds(t) {
        return Sorted::HoldsCode;
    }
    match lower.as_str() {
        "" | "n" | "no" | "/n" => Sorted::Deny,
        "d" | "/d" => Sorted::Details,
        _ if t.starts_with('\\') => Sorted::Chat(t[1..].to_string()),
        _ if t.starts_with('/') => Sorted::Command(t.to_string()),
        _ => Sorted::Chat(t.to_string()),
    }
}

/// The prompt line under a card that may be allowed from the terminal (§18.2 item 3), and the code spelled out for a screen reader.
pub fn prompt(code: &str, similar: bool, session: bool) -> String {
    let mut offers = Vec::new();
    if similar {
        offers.push(format!("a {code} = similar"));
    }
    if session {
        offers.push(format!("s {code} = this session"));
    }
    offers.extend(["d = details".to_string(), "Enter = deny".to_string(), "\\ sends a line as chat".to_string()]);
    let spaced: Vec<String> = code.chars().map(String::from).collect();
    format!("allow? type {code} to allow  ({})\ncode: {}", offers.join(", "), spaced.join(" "))
}

pub const HOLDS_CODE: &str = "that line holds the card's code: type the code alone to allow";
pub const YES_HINT: &str = "type the card's code to allow it";
pub const HELD: &str = "(held until this card is answered)";
pub const TOO_SOON: &str = "too soon: type the code again";
pub const SPENT: &str = "too many wrong codes: approve this card in the Delphi app";
pub const NO_TERMINAL: &str = "approve in the Delphi app, or run delphi chat directly in a terminal (not inside tmux, screen or ssh)";
pub const DISCARDED: &str = "(the connection ended before this card was answered: the held lines were discarded, not sent)";

pub fn mismatch(left: u64) -> String {
    format!("that code doesn't match this card ({left} strikes left): type the 4 characters shown")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn att(a: &'static str, c: &str) -> Sorted {
        Sorted::Attempt { action: a, code: c.into() }
    }

    #[test]
    fn spec_146_a7_the_sorter_follows_the_order_of_section_18_2() {
        let code = "4KQ7";
        for l in ["4KQ7", "4kq7", " 4 K Q 7 ", "4KQ8", "NEXT"] {
            assert_eq!(sort(l, code), att("once", &l.split_whitespace().collect::<String>().to_ascii_uppercase()), "{l:?}");
        }
        assert_eq!(sort("A BCD", "ABCD"), att("once", "ABCD"), "`A BCD` is a plain attempt, not a scoped one");
        for (l, a) in [("a 4KQ7", "similar"), ("s 4kq7", "session"), ("/a 4KQ7", "similar"), ("/s 4 K Q 7", "session"), ("a 4KQ8", "similar")] {
            assert!(matches!(sort(l, code), Sorted::Attempt { action, .. } if action == a), "{l:?}");
        }
        for l in ["y", "yes", "/y", "y 4KQ7", "YES please"] {
            assert_eq!(sort(l, code), Sorted::YesHint, "{l:?}");
        }
        for l in ["s 4KQ77", "4KQ7.", "ok 4KQ7", "\\4KQ7", "n 4KQ7", "hello 4 k q 7 there"] {
            assert_eq!(sort(l, code), Sorted::HoldsCode, "{l:?}");
        }
        for l in ["", "n", "no", "/n", " NO "] {
            assert_eq!(sort(l, code), Sorted::Deny, "{l:?}");
        }
        assert_eq!((sort("d", code), sort("/d", code)), (Sorted::Details, Sorted::Details));
        assert_eq!(sort("\\NEXT", code), Sorted::Chat("NEXT".into()));
        assert_eq!(sort("a moment", code), Sorted::Chat("a moment".into()));
        assert_eq!(sort("/usage", code), Sorted::Command("/usage".into()));
        assert_eq!(sort("/build fix 4KQ7", code), Sorted::HoldsCode, "a command that holds the code is dropped like any line");
    }

    #[test]
    fn the_prompt_names_the_code_and_spells_it_out() {
        assert_eq!(prompt("4KQ7", true, true), "allow? type 4KQ7 to allow  (a 4KQ7 = similar, s 4KQ7 = this session, d = details, Enter = deny, \\ sends a line as chat)\ncode: 4 K Q 7");
        assert_eq!(prompt("4KQ7", false, false), "allow? type 4KQ7 to allow  (d = details, Enter = deny, \\ sends a line as chat)\ncode: 4 K Q 7");
        assert!(code_shaped("4KQ0").is_none() && code_shaped("4KQ").is_none() && code_shaped("4KQ7 ").is_some());
    }
}
