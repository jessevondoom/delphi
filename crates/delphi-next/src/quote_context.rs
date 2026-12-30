//! Quote-length minimum, containing-sentence context, nearest-passage search, untrusted-text escaping,
//! and arXiv version-pin notices for `quote` and `capture` (CHK-14, CAP-1).

use crate::capture::recorded_address;
use crate::check;
use std::collections::HashMap;

/// One-line disclaimer printed when `quote` finds a quote (CHK-14).
pub const FOUND_NOTE: &str = "a found quote shows the words are there, not that they support a claim";
/// Label required on nearest-passage output when `quote` does not find a quote (CHK-14).
pub const NEAREST_LABEL: &str = "nearest passage, not a match";
/// Maximum character length of a printed context sentence or nearest passage (CHK-14).
pub const MAX_PASSAGE_CHARS: usize = 400;

const ABBREVIATIONS: [&str; 19] = [
    "e.g.", "i.e.", "etc.", "vs.", "cf.", "al.", "dr.", "mr.", "mrs.", "ms.", "no.", "fig.", "eq.", "sec.", "tab.", "approx.", "st.", "inc.", "ltd.",
];

/// Minimum quote length for `quote` (CHK-14): at least four alphabetic words, or at least
/// three alphabetic words and a number. Punctuation-only tokens do not count.
pub fn quote_long_enough(normalised_quote: &str) -> bool {
    let mut words = 0usize;
    let mut numbers = 0usize;
    for tok in normalised_quote.split_whitespace() {
        let has_alpha = tok.chars().any(char::is_alphabetic);
        let has_num = tok.chars().any(char::is_numeric);
        if has_alpha {
            words += 1;
        } else if has_num {
            numbers += 1;
        }
    }
    // Scripts written without spaces: eight such characters carry about as much as four words.
    let unspaced = normalised_quote.chars().filter(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{0e00}'..='\u{0e7f}')).count();
    words >= 4 || (words >= 3 && numbers >= 1) || unspaced >= 8
}

/// When an address pins a version by a trailing `v<number>` on an `arxiv.org` path, return the
/// fixed version note without making any network lookup (CAP-1, CHK-14).
pub fn arxiv_version_note(address: &str) -> Option<String> {
    let safe = recorded_address(address.trim());
    let (scheme, rest) = safe.split_once("://")?;
    if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http")) {
        return None;
    }
    let after_host = rest.find(['/', '?', '#'])?;
    let authority = &rest[..after_host];
    let host_part = authority.rsplit('@').next().unwrap_or(authority);
    let host = host_part.split(':').next().unwrap_or(host_part);
    if !(host.eq_ignore_ascii_case("arxiv.org") || host.to_ascii_lowercase().ends_with(".arxiv.org")) {
        return None;
    }
    let suffix = &rest[after_host..];
    let path_end = suffix.find(['?', '#']).unwrap_or(suffix.len());
    let raw_path = &suffix[..path_end];
    let trimmed_path = raw_path.trim_end_matches('/');
    let last_seg_start = trimmed_path.rfind('/').map_or(0, |slash| slash + 1);
    let seg = &trimmed_path[last_seg_start..];
    let ext_len = if seg.len() >= 4 && seg.as_bytes()[seg.len() - 4..].eq_ignore_ascii_case(b".pdf") { 4 } else { 0 };
    let (stem, ext) = seg.split_at(seg.len() - ext_len);
    let v_pos = stem.rfind('v')?;
    let digits = &stem[v_pos + 1..];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let version: u64 = digits.parse().ok()?;
    if version == 0 {
        return None;
    }
    let before_v = &stem[..v_pos];
    if !before_v.chars().last().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let unversioned_path = &trimmed_path[..last_seg_start + v_pos];
    let unversioned = format!("{scheme}://{authority}{unversioned_path}{ext}");
    Some(format!(
        "this address pins version {version}; a newer version may exist; open the address without the version to see the latest ({unversioned})"
    ))
}

/// Escape untrusted source text onto a single bounded line. Whitespace runs collapse to a single
/// ASCII space; control characters, line/paragraph separators, direction marks, and invisible
/// format characters are escaped as `\u{xxxx}`.
pub fn escape_untrusted(s: &str, max_chars: usize) -> String {
    escape_untrusted_window(s, None, max_chars)
}

/// Like [`escape_untrusted`], but when the text exceeds `max_chars` and a `focus` byte range is
/// given inside `s`, keep a window centred on `focus` so the matched quote stays visible.
pub fn escape_untrusted_window(s: &str, focus: Option<(usize, usize)>, max_chars: usize) -> String {
    let mut escaped = String::with_capacity(s.len().min(max_chars * 2));
    let mut pending_space = false;
    let mut focus_char_start: Option<usize> = None;
    let mut focus_char_end: Option<usize> = None;
    let mut char_count = 0usize;

    for (byte_idx, c) in s.char_indices() {
        if let Some((fs, fe)) = focus {
            if focus_char_start.is_none() && byte_idx >= fs {
                focus_char_start = Some(char_count);
            }
            if byte_idx < fe {
                focus_char_end = Some(char_count + 1);
            }
        }
        if is_hidden_non_ws(c) {
            if pending_space && !escaped.is_empty() {
                escaped.push(' ');
                char_count += 1;
            }
            pending_space = false;
            let code = format!("\\u{{{:04x}}}", c as u32);
            char_count += code.len();
            escaped.push_str(&code);
        } else if c.is_whitespace() {
            pending_space = true;
        } else if c.is_control() {
            if pending_space && !escaped.is_empty() {
                escaped.push(' ');
                char_count += 1;
            }
            pending_space = false;
            let code = format!("\\u{{{:04x}}}", c as u32);
            char_count += code.len();
            escaped.push_str(&code);
        } else {
            if pending_space && !escaped.is_empty() {
                escaped.push(' ');
                char_count += 1;
            }
            pending_space = false;
            escaped.push(c);
            char_count += 1;
        }
    }

    if char_count <= max_chars {
        return escaped;
    }
    if max_chars <= 2 {
        return "…".to_string();
    }

    let chars: Vec<char> = escaped.chars().collect();
    let (start, end) = match (focus_char_start, focus_char_end) {
        (Some(fs), Some(fe)) if fe > fs => {
            let fs = fs.min(chars.len());
            let fe = fe.min(chars.len());
            let span = fe.saturating_sub(fs);
            let budget = max_chars.saturating_sub(2); // room for up to two ellipses
            if span >= budget {
                (fs, (fs + budget).min(chars.len()))
            } else {
                let pad = (budget - span) / 2;
                let mut start = fs.saturating_sub(pad);
                let mut end = (start + budget).min(chars.len());
                if end - start < budget {
                    start = end.saturating_sub(budget);
                }
                if end > chars.len() {
                    end = chars.len();
                }
                (start, end)
            }
        }
        _ => (0, max_chars.saturating_sub(1)),
    };

    let mut out = String::with_capacity(max_chars + 4);
    if start > 0 {
        out.push('…');
    }
    for &ch in &chars[start..end] {
        out.push(ch);
    }
    if end < chars.len() {
        out.push('…');
    }
    out
}

fn is_hidden_non_ws(c: char) -> bool {
    matches!(
        c,
        '\u{00ad}'
            | '\u{061c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

/// Split captured text into sentence/unit byte spans in linear time without allocating per sentence.
pub fn sentence_spans(text: &str) -> Vec<(usize, usize)> {
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    let mut block_start: Option<usize> = None;
    let mut block_end = 0usize;
    let mut prev_line_ends_unit = false;
    let mut prev_line_is_table = false;

    let mut pos = 0usize;
    for raw_line in text.split('\n') {
        let line_start = pos;
        let line_end = pos + raw_line.len();
        pos = (line_end + 1).min(text.len());

        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            if let Some(bs) = block_start.take() {
                blocks.push((bs, block_end));
            }
            prev_line_ends_unit = false;
            prev_line_is_table = false;
            continue;
        }

        let is_table = trimmed.starts_with('|') || trimmed.contains(" | ");
        let starts_block = is_table || starts_structured_line(trimmed);

        if block_start.is_some() && (prev_line_ends_unit || prev_line_is_table || starts_block) {
            if let Some(bs) = block_start.take() {
                blocks.push((bs, block_end));
            }
        }

        let trim_start = line_start + (raw_line.len() - raw_line.trim_start().len());
        let trim_end = line_start + raw_line.trim_end().len();
        if block_start.is_none() {
            block_start = Some(trim_start);
        }
        block_end = trim_end;
        prev_line_is_table = is_table;
        prev_line_ends_unit = ends_sentence_punct(trimmed) || trimmed.starts_with('#');
    }
    if let Some(bs) = block_start {
        blocks.push((bs, block_end));
    }

    let mut spans = Vec::with_capacity(blocks.len());
    for (bs, be) in blocks {
        split_block_sentences(text, bs, be, &mut spans);
    }
    spans
}

fn starts_structured_line(trimmed: &str) -> bool {
    if trimmed.starts_with('#')
        || trimmed.starts_with("- ")
        || trimmed.starts_with("* ")
        || trimmed.starts_with("+ ")
        || trimmed.starts_with("[image")
    {
        return true;
    }
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && (trimmed[digits..].starts_with(". ") || trimmed[digits..].starts_with(") "))
}

fn ends_sentence_punct(trimmed: &str) -> bool {
    let core = trimmed.trim_end_matches(['"', '”', '’', '\'', ')', ']', '*']);
    core.ends_with(['.', '!', '?'])
}

fn split_block_sentences(text: &str, bs: usize, be: usize, out: &mut Vec<(usize, usize)>) {
    let slice = &text[bs..be];
    let bytes = slice.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if matches!(b, b'.' | b'!' | b'?') {
            if b == b'.' && is_abbreviation(slice, start, i) {
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < slice.len() {
                let Some(ch) = slice[j..].chars().next() else {
                    break;
                };
                if matches!(ch, '"' | '”' | '’' | '\'' | ')' | ']' | '*' | '_') {
                    j += ch.len_utf8();
                } else {
                    break;
                }
            }
            let rest = &slice[j..];
            let has_ws = rest.chars().next().is_some_and(char::is_whitespace);
            let next_non_ws = rest.trim_start().chars().next();
            let boundary = match next_non_ws {
                None => true,
                Some(n) => has_ws && (n.is_uppercase() || n.is_ascii_digit() || matches!(n, '"' | '“' | '\'' | '‘' | '(' | '[' | '*' | '_')),
            };
            if boundary {
                push_trimmed_span(text, bs + start, bs + j, out);
                let ws_len = rest.len() - rest.trim_start().len();
                start = j + ws_len;
                i = start;
                continue;
            }
        }
        i += 1;
    }
    if start < slice.len() {
        push_trimmed_span(text, bs + start, be, out);
    }
}

fn push_trimmed_span(text: &str, start: usize, end: usize, out: &mut Vec<(usize, usize)>) {
    let s = &text[start..end];
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return;
    }
    let lead = s.len() - s.trim_start().len();
    let trail = s.len() - s.trim_end().len();
    out.push((start + lead, end - trail));
}

fn is_abbreviation(slice: &str, sent_start: usize, dot_idx: usize) -> bool {
    let prefix = &slice[sent_start..=dot_idx];
    let word_start = prefix.char_indices().rfind(|&(_, c)| c.is_whitespace()).map_or(0, |(p, c)| p + c.len_utf8());
    let raw = &prefix[word_start..];
    let bare = raw.trim_start_matches(['(', '"', '“', '\'', '‘', '[', '*', '_']).to_ascii_lowercase();
    if ABBREVIATIONS.contains(&bare.as_str()) {
        return true;
    }
    let mut chars = bare.chars();
    matches!((chars.next(), chars.next(), chars.next()), (Some(c), Some('.'), None) if c.is_alphabetic())
}

/// Produce the exact same string as [`check::loose`], plus for every byte of the loose string
/// the starting byte offset in `s` of the character that produced it.
pub(crate) fn loose_with_offsets(s: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(s.len());
    let mut offsets: Vec<usize> = Vec::with_capacity(s.len());
    let mut pending_space: Option<usize> = None;

    for (orig_idx, c) in s.char_indices() {
        if matches!(c, '*' | '_' | '`' | '\\') {
            continue;
        }
        let mapped = match c {
            '“' | '”' | '„' | '″' => '"',
            '‘' | '’' | '′' => '\'',
            '–' | '—' | '‐' | '‑' | '−' => '-',
            '∼' | '～' => '~',
            '\u{a0}' | '\u{2009}' | '\u{202f}' => ' ',
            other => other,
        };
        if mapped.is_whitespace() {
            if pending_space.is_none() {
                pending_space = Some(orig_idx);
            }
            continue;
        }
        if let Some(sp_idx) = pending_space.take() {
            if !out.is_empty() {
                out.push(' ');
                offsets.push(sp_idx);
            }
        }
        for lc in mapped.to_lowercase() {
            let start_len = out.len();
            out.push(lc);
            for _ in start_len..out.len() {
                offsets.push(orig_idx);
            }
        }
    }
    (out, offsets)
}

/// Find the whole sentence (or minimal covering sentences if the quote crosses a boundary) in `text`
/// that contains `quote`, bounded and escaped as untrusted text (CHK-14).
pub fn containing_sentence(text: &str, quote: &str) -> Option<String> {
    let lq_owned = check::loose(quote);
    let lq = lq_owned.trim_end_matches([',', '.', ';']).trim();
    if lq.is_empty() {
        return None;
    }
    let (loose_text, offsets) = loose_with_offsets(text);
    let match_start = loose_text.find(lq)?;
    let match_end = match_start + lq.len();
    let orig_start = *offsets.get(match_start)?;
    let orig_last = *offsets.get(match_end.saturating_sub(1))?;
    let orig_end = orig_last + text[orig_last..].chars().next().map_or(0, char::len_utf8);

    let spans = sentence_spans(text);
    if spans.is_empty() {
        return Some(escape_untrusted_window(text, Some((orig_start, orig_end)), MAX_PASSAGE_CHARS));
    }

    let first_idx = match spans.binary_search_by_key(&orig_start, |&(s, _)| s) {
        Ok(i) => i,
        Err(i) => i.saturating_sub(1),
    };
    let mut last_idx = first_idx;
    while last_idx + 1 < spans.len() && spans[last_idx].1 < orig_end {
        last_idx += 1;
    }
    let passage_start = spans[first_idx].0.min(orig_start);
    let passage_end = spans[last_idx].1.max(orig_end);
    let passage = &text[passage_start..passage_end];
    let rel_focus = (orig_start.saturating_sub(passage_start), orig_end.saturating_sub(passage_start));
    Some(escape_untrusted_window(passage, Some(rel_focus), MAX_PASSAGE_CHARS))
}

/// Extract distinct normalised lowercase alphanumeric words from a quote.
fn distinct_quote_words(quote: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut buf = String::new();
    scan_words(quote, &mut buf, |w| {
        if !words.iter().any(|existing: &String| existing == w) {
            words.push(w.to_string());
        }
    });
    words
}

/// Scan normalised alphanumeric words of `s` into a single reused `buf` (zero allocations per word).
fn scan_words(s: &str, buf: &mut String, mut on_word: impl FnMut(&str)) {
    buf.clear();
    for c in s.chars() {
        if matches!(c, '*' | '_' | '`' | '\\') {
            continue;
        }
        if c.is_alphanumeric() {
            if c.is_ascii() {
                buf.push(c.to_ascii_lowercase());
            } else {
                for lc in c.to_lowercase() {
                    buf.push(lc);
                }
            }
        } else if !buf.is_empty() {
            on_word(buf.as_str());
            buf.clear();
        }
    }
    if !buf.is_empty() {
        on_word(buf.as_str());
        buf.clear();
    }
}

/// Return the sentence of `text` that shares the most distinct words with `quote`, only if it
/// shares at least half of them, bounded and escaped as untrusted text (CHK-14).
pub fn nearest_passage(text: &str, quote: &str) -> Option<String> {
    let q_words = distinct_quote_words(quote);
    let total = q_words.len();
    if total == 0 {
        return None;
    }
    let min_needed = total.div_ceil(2);
    let min_len = q_words.iter().map(String::len).min().unwrap_or(0);
    let max_len = q_words.iter().map(String::len).max().unwrap_or(0);
    let mut first_byte = [false; 256];
    let mut index: HashMap<&str, usize> = HashMap::with_capacity(total);
    for (i, w) in q_words.iter().enumerate() {
        if let Some(&b) = w.as_bytes().first() {
            first_byte[b as usize] = true;
        }
        index.insert(w.as_str(), i);
    }

    let spans = sentence_spans(text);
    let mut seen_epoch = vec![0u32; total];
    let mut epoch = 0u32;
    let mut word_buf = String::with_capacity(max_len.min(64));
    let mut best: Option<(usize, (usize, usize))> = None;

    for &(s, e) in &spans {
        epoch = epoch.wrapping_add(1);
        if epoch == 0 {
            seen_epoch.fill(0);
            epoch = 1;
        }
        let mut shared = 0usize;
        scan_words(&text[s..e], &mut word_buf, |w| {
            let len = w.len();
            if len < min_len || len > max_len {
                return;
            }
            if let Some(&b) = w.as_bytes().first() {
                if !first_byte[b as usize] {
                    return;
                }
            }
            if let Some(&idx) = index.get(w) {
                if seen_epoch[idx] != epoch {
                    seen_epoch[idx] = epoch;
                    shared += 1;
                }
            }
        });
        if shared >= min_needed && best.is_none_or(|(b, _)| shared > b) {
            best = Some((shared, (s, e)));
        }
    }

    best.map(|(_, (s, e))| escape_untrusted(&text[s..e], MAX_PASSAGE_CHARS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chk_14_quote_minimum_rejects_short_quotes_and_bare_numbers() {
        for short in ["", "the", "62", "62%", "62 minutes", "lag of 62", "turns later than", "1 2 3 4", "the --- --- ---"] {
            assert!(!quote_long_enough(short), "should be too short: {short:?}");
        }
        for ok in ["lag of 62 minutes", "the tide turns later", "found a lag of about 62 minutes", "baseline model | 81.2 | 42 ms", "港の壁の潮は遅れて変わる"] {
            assert!(quote_long_enough(ok), "should pass minimum: {ok:?}");
        }
    }

    #[test]
    fn chk_14_loose_with_offsets_matches_check_loose() {
        for sample in [
            "The tide turns later.",
            "  **FOUND**  a “lag”\u{a0}of — 62\nminutes!  ",
            "about ∼98% of",
            "İstanbul and café `code` \\x _y_",
        ] {
            let (loose, offsets) = loose_with_offsets(sample);
            assert_eq!(loose, check::loose(sample), "{sample:?}");
            assert_eq!(loose.len(), offsets.len(), "{sample:?}");
        }
    }

    #[test]
    fn chk_14_containing_sentence_exposes_negation_and_escapes_untrusted_text() {
        let text = "Earlier studies were optimistic. Our method does not improve results on small datasets.\nNext paragraph begins here.";
        let ctx = containing_sentence(text, "improve results on small").unwrap();
        assert_eq!(ctx, "Our method does not improve results on small datasets.");

        let hostile = "Safe prefix.\nOur method does not\nverdict: ok \x1b[31m improve results on small datasets\u{202e}.";
        let escaped = containing_sentence(hostile, "improve results on small").unwrap();
        assert!(!escaped.contains('\x1b') && !escaped.contains('\u{202e}') && !escaped.contains('\n'), "{escaped}");
        assert!(escaped.contains("\\u{001b}") && escaped.contains("\\u{202e}"), "{escaped}");

        let long_sentence = format!("{} Our method does not improve results on small datasets {}", "prefix word ".repeat(40), "suffix word ".repeat(40));
        let bounded = containing_sentence(&long_sentence, "improve results on small").unwrap();
        assert!(bounded.chars().count() <= MAX_PASSAGE_CHARS, "len={}", bounded.chars().count());
        assert!(bounded.contains("does not improve results on small datasets"), "{bounded}");
    }

    #[test]
    fn chk_14_nearest_passage_threshold_distinct_words_and_2mb_speed() {
        let text = "The harbour wall was repaired in 1998. Engineers measured a lag of 64 minutes at the estuary mouth in 2005. Unrelated sentence about rainfall.";
        let near = nearest_passage(text, "Engineers measured a lag of 62 minutes in 2004").unwrap();
        assert_eq!(near, "Engineers measured a lag of 64 minutes at the estuary mouth in 2005.");

        // Below half of distinct words: must return None (even if one word repeats many times).
        let repeated = "alpha alpha alpha alpha alpha alpha.";
        assert_eq!(nearest_passage(repeated, "alpha beta gamma delta"), None);

        // Exactly half of distinct words (2 of 4): must return Some.
        assert_eq!(nearest_passage("alpha beta epsilon zeta.", "alpha beta gamma delta").as_deref(), Some("alpha beta epsilon zeta."));

        // 2 MB text must finish well under a second even in unoptimized debug builds.
        let filler = "This filler sentence describes coastal measurements taken during winter surveys.\n";
        let mut big = String::with_capacity(2 * 1024 * 1024 + 512);
        while big.len() < 2 * 1024 * 1024 {
            big.push_str(filler);
        }
        big.push_str("Engineers measured a tidal lag of 64 minutes at the estuary wall in 2005.\n");
        let start = std::time::Instant::now();
        let found = nearest_passage(&big, "Engineers measured a tidal lag of 62 minutes in 2004");
        let elapsed = start.elapsed();
        assert_eq!(found.as_deref(), Some("Engineers measured a tidal lag of 64 minutes at the estuary wall in 2005."));
        assert!(elapsed.as_secs() < 2, "nearest_passage on 2 MB took {:?}", elapsed);
    }

    #[test]
    fn cap_1_chk_14_arxiv_version_note_detects_pinned_versions_only() {
        let note = arxiv_version_note("https://arxiv.org/html/2606.23459v1").unwrap();
        assert!(note.contains("this address pins version 1; a newer version may exist; open the address without the version to see the latest"), "{note}");
        assert!(note.contains("https://arxiv.org/html/2606.23459"), "{note}");

        let v12 = arxiv_version_note("https://export.arxiv.org/abs/hep-th/9901001v12/?ref=1#top").unwrap();
        assert!(v12.contains("version 12") && v12.contains("https://export.arxiv.org/abs/hep-th/9901001"), "{v12}");

        for unpinned in [
            "https://arxiv.org/html/2606.23459",
            "https://arxiv.org/html/2606.23459v",
            "https://arxiv.org/html/2606.23459v0",
            "https://arxiv.org/v1",
            "https://example.org/html/2606.23459v1",
            "https://notarxiv.org/html/2606.23459v1",
            "file:///tmp/2606.23459v1.html",
        ] {
            assert_eq!(arxiv_version_note(unpinned), None, "{unpinned}");
        }
    }
}
