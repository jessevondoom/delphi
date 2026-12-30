//! The verdict in a reader's answer (CHK-18, LIB-28): one reading of it for `check reply`, the final check and the map.

/// The verdict words of the skill `fresh-read`; "holds, but" opens with the first.
pub const VERDICTS: [&str; 3] = ["holds", "stretched", "wrong"];

/// What takes a plain `holds` back when it stands right after it. A word missing here lets a condition pass; one too many only makes
/// `check reply` ask for a plain verdict word.
const CONDITIONS: &str = " in for if when where while only just merely partly partially mostly mainly largely generally usually often sometimes somewhat loosely roughly weakly barely nearly almost under within among with without except excepting save unless until provided assuming although though however yet not no never hardly ";
/// What takes it back after a full stop, where a new sentence begins: "holds. In line 3 the text says so" is a plain verdict.
const AFTER_A_STOP: &str = " only partly partially mostly except unless not never hardly though however if provided assuming ";
/// The same after a full stop, of two words.
const AFTER_A_STOP_2: [&str; 5] = ["in part", "at best", "at least", "at most", "to some"];
/// What takes it back after any other mark, of two words.
const CONDITIONS_2: [&str; 6] = ["at least", "at most", "at best", "as long", "as far", "to some"];

/// Whether what follows `holds` and its marks opens with a condition, in the reader's own words: what stands in quotation marks is the
/// source's.
fn is_taken_back(after: &str) -> bool {
    let own = after.trim_start_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '"' | '“' | '«' | '„' | '\'' | '‘' | '\n'));
    let mut words = own.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase);
    let first = words.next().unwrap_or_default();
    let two = format!("{first} {}", words.next().unwrap_or_default());
    if after.starts_with('.') {
        // "No." is an answer; "No condition is left out" is not.
        let alone = first == "no" && !own[2..].trim_start().starts_with(char::is_alphanumeric);
        return alone || (!first.is_empty() && AFTER_A_STOP.contains(&format!(" {first} "))) || AFTER_A_STOP_2.contains(&two.as_str());
    }
    !first.is_empty() && (CONDITIONS.contains(&format!(" {first} ")) || CONDITIONS_2.contains(&two.as_str()))
}

/// The verdict an answer gives: the word it opens with, after marks such as `**` or a dash. The word further on settles nothing, but what
/// directly follows `holds` may take it back: "holds in part", "holds: only for adults" and "Holds? No." give none.
pub fn verdict(answer: &str) -> Option<&'static str> {
    let opens = answer.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '_' | '`' | '|' | ':' | '>' | '-' | '–' | '—'));
    let mut words = opens.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty());
    let first = words.next().filter(|w| opens.starts_with(w))?.to_lowercase();
    let word = VERDICTS.iter().find(|v| **v == first).copied()?;
    if word != "holds" {
        return Some(word);
    }
    if words.next().is_some_and(|w| w.eq_ignore_ascii_case("but")) {
        return Some("holds, but");
    }
    let after = opens[first.len()..].trim_start_matches(['*', '_', '`', ' ', '\t']);
    let marks = after.split(|c: char| c.is_alphanumeric() || c.is_whitespace()).next().unwrap_or_default();
    (after.is_empty() || after.starts_with(['\n', '\r']) || (!marks.is_empty() && !marks.contains('?') && !is_taken_back(after))).then_some(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chk_18_chk_23_lib_28_a_verdict_is_the_word_an_answer_opens_with() {
        for (answer, want) in [("**holds**, but \"wrong\" is", Some("holds, but")), (" holds; nothing wrong", Some("holds")), ("wrong, it never holds", Some("wrong")), ("the tide: stretched", None), (" — **Stretched**", Some("stretched")), ("holds,\nbut once", Some("holds, but")), ("It no longer holds", None), ("Nothing wrong here", None), ("\"x\" holds", None), ("it holds, or is wrong", None), ("I looked", None), ("holds in part", None), ("holds only for 2019", None), ("Holds? No.", None), ("holds 3 of 4", None), ("**holds** in part", None), ("holds  \nin 2019", Some("holds")), ("holds (p. 4)", Some("holds")), ("**holds** — see p. 4", Some("holds")), ("**Holds**, but once", Some("holds, but")), ("holds but once", Some("holds, but")), ("holds", Some("holds")), ("wrong in part", Some("wrong"))] {
            assert_eq!(verdict(answer), want, "{answer}");
        }
    }

    #[test]
    fn chk_18_lib_28_a_condition_after_a_mark_takes_holds_back() {
        for answer in ["holds, in part: the first half", "holds: only for adults", "Holds - partly", "**holds** (in part)", "holds — if the gauge was right", "holds, except in spring", "holds; not for 2019", "holds, though weakly", "holds: No.", "holds, at least in spring", "holds, as long as it rains", "| holds | only in spring |", "holds. Only for adults."] {
            assert_eq!(verdict(answer), None, "{answer}");
        }
        for answer in ["holds. In line 3 the text says so", "holds. No condition is left out.", "**holds.** Under Methods the page says so", "holds. For adults the page says it too", "holds. When it was measured is on line 4"] {
            assert_eq!(verdict(answer), Some("holds"), "{answer}");
        }
        for answer in ["holds. Partly, that is", "holds. Except in spring.", "**holds.** However, the page is about 2019", "holds. No.", "holds. No, it is the other way", "holds. No", "holds. Not for 2019", "holds, in line 3 alone", "holds (in spring)"] {
            assert_eq!(verdict(answer), None, "{answer}");
        }
        for answer in ["holds. In part.", "**holds.** In part: the first half", "holds. At best in spring", "holds. At least in spring", "holds. At most", "holds. To some extent", "holds. If the gauge was right", "holds. Provided it rains", "holds. Assuming that it rains"] {
            assert_eq!(verdict(answer), None, "{answer}");
        }
        for answer in ["holds. In the table on line 4", "holds. At line 4 the text says so", "holds. To be read on line 4", "holds. \"In part\" is in the claim", "holds.\nIf you want the line, it is 4"] {
            assert_eq!(verdict(answer), Some("holds"), "{answer}");
        }
        for answer in ["holds: \"only for adults\", and the claim says so", "holds, “in part of the harbour” is in the claim", "holds: as line 3 says", "holds: the page says only adults", "holds. [s-tide]", "| holds | \"in spring\" | line 4 |"] {
            assert_eq!(verdict(answer), Some("holds"), "{answer}");
        }
    }
}
