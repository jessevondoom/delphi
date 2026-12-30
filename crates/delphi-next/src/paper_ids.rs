//! The papers a text names by id (CHK-11): arXiv, PubMed, PubMed Central and DOI, in an address or written out, each held to its
//! registry's form before anything is sent.

use crate::sources::host_and_path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Id {
    /// The paper without its version.
    Arxiv(String),
    Pubmed(String),
    Pmc(String),
    Doi(String),
}

impl Id {
    pub fn text(&self) -> String {
        match self {
            Id::Arxiv(s) | Id::Pubmed(s) | Id::Doi(s) => s.clone(),
            Id::Pmc(n) => format!("PMC{n}"),
        }
    }

    pub fn same(&self, other: &Id) -> bool {
        match (self, other) {
            (Id::Doi(a), Id::Doi(b)) => a.eq_ignore_ascii_case(b),
            _ => self == other,
        }
    }
}

/// What stands where an id was expected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    /// An id, with the version when it is arXiv's and names one.
    Paper(Id, Option<u32>),
    /// Not in its registry's form: the words, and the form they lack.
    Malformed(String, &'static str),
    /// A web address with no id in it.
    Address(String),
}

/// One place that names a paper or an address.
#[derive(Debug, Clone)]
pub struct Mention {
    pub line: usize,
    pub named: Named,
    /// Quoted words that are the words of the link.
    pub link_title: Option<String>,
    /// Quoted words directly before the link: a title, or a quotation.
    pub words_before: Option<String>,
}

const ARXIV: &str = "an arXiv id";
const PUBMED: &str = "a PubMed id";
const PMC: &str = "a PubMed Central id";
const DOI: &str = "a DOI";

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `2101.00001v2` or `hep-th/9901001v1`. arXiv reads `math.GT/0309136` as `math/0309136`.
fn arxiv(s: &str) -> Option<Named> {
    let (paper, version) = match s.rsplit_once('v') {
        Some((paper, n)) if digits(n) => (paper, Some(n.parse::<u32>().ok().filter(|n| (1..1000).contains(n))?)),
        _ => (s, None),
    };
    let month = |m: &str| digits(m) && m.len() == 4 && (1..=12).contains(&m[2..].parse().unwrap_or(0));
    if let Some((archive, number)) = paper.split_once('/') {
        let archive = archive.split_once('.').map_or(archive, |(a, _)| a);
        let named = !archive.is_empty() && archive.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
        return (named && number.len() == 7 && digits(number) && month(&number[..4])).then(|| Named::Paper(Id::Arxiv(format!("{archive}/{number}")), version));
    }
    let (m, serial) = paper.split_once('.')?;
    (month(m) && digits(serial) && (4..=5).contains(&serial.len())).then(|| Named::Paper(Id::Arxiv(paper.into()), version))
}

fn arxiv_or_not(s: &str) -> Named {
    arxiv(s).unwrap_or_else(|| Named::Malformed(s.into(), ARXIV))
}

fn pubmed(s: &str) -> Named {
    if digits(s) && s.len() <= 8 { Named::Paper(Id::Pubmed(s.into()), None) } else { Named::Malformed(s.into(), PUBMED) }
}

fn pmc(s: &str) -> Named {
    match s.get(..3).filter(|p| p.eq_ignore_ascii_case("pmc")).map(|_| &s[3..]) {
        Some(n) if digits(n) && n.len() <= 9 => Named::Paper(Id::Pmc(n.into()), None),
        _ => Named::Malformed(s.into(), PMC),
    }
}

/// `10.`, digits, a slash and then no space or control character. The DOIs arXiv gives its papers name an arXiv id.
fn doi(s: &str) -> Named {
    let s = s.to_ascii_lowercase().find(";jsessionid=").map_or(s, |i| &s[..i]);
    let good = s.strip_prefix("10.").and_then(|r| r.split_once('/')).is_some_and(|(prefix, rest)| digits(prefix) && !rest.is_empty() && !rest.chars().any(|c| c.is_whitespace() || c.is_control()));
    if !good {
        return Named::Malformed(s.into(), DOI);
    }
    after(s, "10.48550/arxiv.").map_or_else(|| Named::Paper(Id::Doi(s.into()), None), arxiv_or_not)
}

/// The id that a registry gives as a paper's DOI, when it has the form of one: for a DOI that arXiv gave, arXiv's own.
pub fn doi_alone(s: &str) -> Option<Id> {
    if let Named::Paper(id, _) = doi(s.trim()) { Some(id) } else { None }
}

/// The endings of common documents.
pub(crate) const DOCUMENTS: [&str; 8] = ["pdf", "md", "docx", "xlsx", "pptx", "txt", "csv", "html"];
/// Those of other common files. Some are also a country's, so they do not tell a file from a site.
const FILES: [&str; 47] = [
    "jpg", "jpeg", "png", "gif", "svg", "webp", "tif", "tiff", "zip", "tar", "gz", "tgz", "7z", "json", "jsonl", "xml", "yaml", "yml", "toml", "doc", "xls", "ppt", "odt", "ods", "odp", "rtf", "epub", "htm", "tsv", "tex", "bib", "py",
    "js", "ts", "rs", "sh", "sql", "css", "log", "ipynb", "mp3", "mp4", "mov", "wav", "bak", "ics", "eml",
];

/// Whether a word ends like one of these files, whatever stands after a `#` or `?`.
pub(crate) fn ends_like(word: &str, endings: &[&str]) -> bool {
    let name = word.split(['#', '?']).next().unwrap_or(word).trim_end_matches(|c: char| !c.is_alphanumeric());
    name.rsplit_once('.').is_some_and(|(_, end)| endings.iter().any(|e| end.eq_ignore_ascii_case(e)))
}

/// Whether `t`, the form of a DOI, and what follows it are the name of a file: `10.2023/plan.pdf`, or `10.2023/layoffs plan.pdf`, for which
/// the part before the space has no digit, as nearly every DOI has, and the ending comes within three words.
fn is_a_file(t: &str, rest: &str) -> bool {
    let file = |w: &str| ends_like(w, &DOCUMENTS) || ends_like(w, &FILES);
    if file(t) {
        return true;
    }
    let plain = t.split_once('/').is_some_and(|(_, name)| !name.contains(|c: char| c.is_ascii_digit()));
    let words = rest.lines().next().unwrap_or_default().strip_prefix(' ').unwrap_or_default().split(' ').take(3);
    let named = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    plain && words.scan(true, |on, w| on.then(|| { *on = named(w); w })).any(|w| !w.contains('/') && file(w))
}

/// Sites whose addresses hold a paper's DOI with no part named "doi" before it.
const DOI_SITES: [&str; 8] = ["biorxiv.org", "medrxiv.org", "plos.org", "springer.com", "springeropen.com", "biomedcentral.com", "frontiersin.org", "iopscience.iop.org"];

/// The DOI in an address, without what the site puts after it. On most sites it must follow a part named "doi": in
/// `/reports/10.2023/plan.pdf` stand a folder and a file.
fn doi_in_path(host: &str, path: &str) -> Option<Named> {
    let known = DOI_SITES.iter().any(|d| host.strip_suffix(d).is_some_and(|h| h.is_empty() || h.ends_with('.')));
    let at = path.match_indices("10.").map(|(i, _)| i).find(|&i| {
        let prefix = path[i + 3..].split('/').next().unwrap_or_default();
        path[..i].ends_with(['/', '=']) && digits(prefix) && prefix.len() >= 4 && path.len() > i + 4 + prefix.len() && (known || path[..i].split(['/', '=', '&']).any(|part| part.eq_ignore_ascii_case("doi")))
    })?;
    let mut id = path[at..].split('&').next().unwrap_or_default();
    // A part of the paper: its name stands after the DOI's own prefix and first part.
    for part in ["/figures", "/figure", "/tables", "/table", "/references", "/suppl_file", "/suppl", "/supplementary-material", "/metrics", "/citedby"] {
        let first = id.split('/').take(2).map(|p| p.len() + 1).sum::<usize>().min(id.len() + 1) - 1;
        if let Some(i) = id[first..].match_indices(part).map(|(i, _)| first + i).find(|&i| id[i + part.len()..].is_empty() || id[i + part.len()..].starts_with('/')) {
            id = &id[..i];
        }
    }
    id = id.trim_end_matches('/');
    const AFTER: [&str; 16] = [".full.pdf", ".full-text", ".abstract", ".full", ".short", ".pdf", ".html", "/full/html", "/fulltext", "/abstract", "/summary", "/full", "/epdf", "/meta", "/html", "/pdf"];
    while let Some(shorter) = AFTER.iter().find_map(|e| id.strip_suffix(e)) {
        id = shorter;
    }
    if host.ends_with("biorxiv.org") || host.ends_with("medrxiv.org") {
        id = id.rsplit_once('v').filter(|(_, n)| digits(n)).map_or(id, |(paper, _)| paper);
    }
    Some(doi(id))
}

/// What a web address names.
pub fn of_address(address: &str) -> Named {
    let none = || Named::Address(crate::capture::normalise_address(address));
    let Some((host, raw)) = host_and_path(address) else { return none() };
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let path = percent_encoding::percent_decode_str(raw.trim_matches('/')).decode_utf8_lossy().into_owned();
    if host == "arxiv.org" || host.ends_with(".arxiv.org") {
        return match path.split_once('/') {
            Some(("abs" | "pdf" | "html" | "ps" | "format" | "src" | "e-print", id)) => arxiv_or_not(id.strip_suffix(".pdf").unwrap_or(id)),
            _ => none(),
        };
    }
    let first = |rest: &str| rest.split('/').next().unwrap_or_default().to_string();
    let numbered = |id: &str| id.bytes().any(|b| b.is_ascii_digit());
    match host {
        "pubmed.ncbi.nlm.nih.gov" if numbered(&first(&path)) => return pubmed(&first(&path)),
        "ncbi.nlm.nih.gov" | "pmc.ncbi.nlm.nih.gov" => {
            if let Some(id) = path.strip_prefix("pubmed/").map(first).filter(|id| numbered(id)) {
                return pubmed(&id);
            }
            return path.strip_prefix("pmc/").unwrap_or(&path).strip_prefix("articles/").map(first).filter(|id| numbered(id)).map_or_else(none, |id| pmc(&id));
        }
        "doi.org" | "dx.doi.org" => return if path.starts_with("10.") { doi(&path) } else { none() },
        _ => {}
    }
    let query = address.split('#').next().and_then(|a| a.split_once('?')).map(|(_, q)| percent_encoding::percent_decode_str(q).decode_utf8_lossy().into_owned());
    doi_in_path(host, &format!("/{path}")).or_else(|| doi_in_path(host, &query?)).unwrap_or_else(none)
}

/// The address or id at the start of `s`: up to a space, a quotation mark, a closing bracket that nothing opened, or a tag.
fn token(s: &str) -> &str {
    let mut open = Vec::new();
    let mut end = s.len();
    for (i, c) in s.char_indices() {
        let closes = match c {
            '(' => { open.push(')'); continue }
            '[' => { open.push(']'); continue }
            '{' => { open.push('}'); continue }
            '<' if s[i + 1..].starts_with(|c: char| c.is_ascii_digit()) => { open.push('>'); continue }
            ')' | ']' | '}' | '>' => open.pop() != Some(c),
            '<' | '"' | '“' | '”' | '«' | '»' | '`' | '|' => true,
            c => c.is_whitespace() || c.is_control(),
        };
        if closes {
            end = i;
            break;
        }
    }
    s[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '’', '*', '_'])
}

fn after<'a>(s: &'a str, word: &str) -> Option<&'a str> {
    s.get(..word.len()).filter(|p| p.eq_ignore_ascii_case(word)).map(|_| &s[word.len()..])
}

/// The next id of a list like `PMID: 111, 222 and 333`, and how many bytes it and what joins it take. A number of fewer than five digits
/// after a single "PMID" is a year or a count, unless the first id is as short.
fn next_in_list(s: &str, of: &Id, plural: bool) -> Option<(Named, usize)> {
    let rest = [", and ", ", ", "; ", " and ", " & ", ",", ";"].iter().find_map(|j| s.strip_prefix(j))?;
    let id = rest.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).next().unwrap_or_default().trim_end_matches('.');
    if rest[id.len()..].starts_with(['/', '-', ':', '%']) {
        return None;
    }
    let named = match of {
        Id::Pubmed(first) if digits(id) && id.len() <= 8 && (plural || id.len() >= 5 || first.len() < 5) => pubmed(id),
        Id::Arxiv(_) => arxiv(id)?,
        _ => return None,
    };
    Some((named, s.len() - rest.len() + id.len()))
}

/// What starts at `s`, and how many bytes it takes. `in_path`: it stands inside a file's path or a relative link, where a DOI's form alone
/// says nothing.
fn named_at(s: &str, in_path: bool) -> Option<(Named, usize)> {
    if after(s, "https://").or_else(|| after(s, "http://")).is_some() {
        let t = token(s);
        return Some((of_address(t), t.len()));
    }
    for host in ["arxiv.org/", "www.arxiv.org/", "doi.org/", "dx.doi.org/", "pubmed.ncbi.nlm.nih.gov/", "pmc.ncbi.nlm.nih.gov/", "www.ncbi.nlm.nih.gov/", "ncbi.nlm.nih.gov/"] {
        if after(s, host).is_some() {
            let t = token(s);
            return Some((of_address(&format!("https://{t}")), t.len()));
        }
    }
    let between = |rest: &'_ str| rest.len() - rest.trim_start_matches([':', '=', ' ', '\t', '{']).len();
    if let Some(rest) = after(s, "arxiv") {
        let gap = between(rest);
        let id = rest[gap..].split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '/'))).next().unwrap_or_default().trim_end_matches(['.', '-', '/']);
        let labelled = rest.starts_with(':') && id.starts_with(|c: char| c.is_ascii_digit());
        let found = if labelled { Some(arxiv_or_not(id)) } else { arxiv(id).filter(|_| gap > 0) };
        return found.map(|n| (n, s.len() - rest.len() + gap + id.len()));
    }
    let number = |rest: &str| rest.bytes().take_while(u8::is_ascii_digit).count();
    if let Some(rest) = after(s, "pmid") {
        let gap = rest.len() - after(rest, "s").unwrap_or(rest).len();
        let gap = gap + between(&rest[gap..]);
        let n = number(&rest[gap..]);
        return (n > 0).then(|| (pubmed(&rest[gap..gap + n]), 4 + gap + n));
    }
    if let Some(rest) = after(s, "pmc") {
        let n = number(rest);
        return (n > 0 && !rest[n..].starts_with(|c: char| c.is_alphanumeric())).then(|| (pmc(&s[..3 + n]), 3 + n));
    }
    let (label, rest) = after(s, "doi").map_or((0, s), |rest| (3 + between(rest), &rest[between(rest)..]));
    let prefix = number(rest.strip_prefix("10.")?);
    if label == 0 && (in_path || prefix < 4 || !rest[3 + prefix..].starts_with('/')) {
        return None;
    }
    let t = token(rest);
    // A file in a folder, `10.2023/plan.pdf`, or a pointer into one, `10.2023/plan#L1-L3`.
    if label == 0 && (t.contains("#L") || is_a_file(t, &rest[t.len()..])) {
        return None;
    }
    Some((doi(t), label + t.len()))
}

/// The words of the link whose address starts at `at`, and where the link starts.
fn link(text: &str, at: usize) -> Option<(&str, usize)> {
    let head = text[..at].trim_end_matches('<').strip_suffix("](")?;
    let mut depth = 0;
    for (i, c) in head.char_indices().rev().take(600) {
        match c {
            ']' => depth += 1,
            '[' if depth == 0 => return Some((&head[i + 1..], i)),
            '[' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The words in quotation marks that `s` ends with, whatever commas, brackets or emphasis stand after them. A new paragraph or a new item
/// of a list between them and the end is not "directly before".
fn quoted_end(s: &str) -> Option<(&str, usize)> {
    let whole = s;
    let s = s.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | ';' | ':' | '(' | '[' | '<' | '-' | '–' | '—' | '*' | '_'));
    if whole[s.len()..].split('\n').skip(1).enumerate().any(|(i, l)| l.trim_start().starts_with(['-', '*']) || (l.trim().is_empty() && whole[s.len()..].matches('\n').count() > i + 1)) {
        return None;
    }
    let paragraph = s.rfind("\n\n").map_or(0, |i| i + 2);
    let (inner, open) = if let Some(inner) = s.strip_suffix('”') { (inner, '“') } else { (s.strip_suffix('"')?, '"') };
    let from = inner[paragraph.min(inner.len())..].rfind(open)? + paragraph;
    let words = inner[from + open.len_utf8()..].trim();
    (!words.is_empty() && words.len() <= 600).then_some((words, from))
}

/// Whether what follows `s` stands inside a file's path, or opens a link to a file: no DOI is ever read there.
fn in_path(s: &str) -> bool {
    let quoted = s.strip_suffix(['"', '\'']).is_some_and(|s| s.ends_with("href=") || s.ends_with("src="));
    let word = s.rsplit(char::is_whitespace).next().unwrap_or_default();
    quoted || s.ends_with(['/', '\\']) || s.trim_end_matches('<').ends_with("](") || (s.ends_with('=') && word.contains(['/', '\\', '?']))
}

/// Every id and web address in `text`, in order.
pub fn mentions(text: &str) -> Vec<Mention> {
    let mut out: Vec<Mention> = Vec::new();
    let (mut at, mut line, mut counted, mut last) = (0, 1, 0, 0);
    let mut before = ' ';
    while let Some(c) = text[at..].chars().next() {
        let found = if before.is_alphanumeric() { None } else { named_at(&text[at..], in_path(&text[..at])).filter(|(_, len)| *len > 0) };
        let Some((named, len)) = found else {
            before = c;
            at += c.len_utf8();
            continue;
        };
        line += text[counted..at].matches('\n').count();
        counted = at;
        let link = link(text, at);
        let start = link.map_or(at, |(_, start)| start);
        if !text[..start].ends_with('!') || link.is_none() {
            let link_title = link.and_then(|(words, _)| {
                let words = words.trim_start_matches(['*', '_', ' ']);
                quoted_end(words).filter(|(_, from)| *from == 0).map(|(t, _)| t.to_string())
            });
            // Quoted words that directly follow another address or id are that one's title, not this one's, when a line's end or a
            // semicolon parts them from this one or nothing parts them from that one.
            let own = |from: usize| {
                if last == 0 || last > from || text[last..from].contains('\n') {
                    return true;
                }
                let (gap, since) = (&text[last..from], text[from..start].trim_end_matches([' ', '\t']));
                !since.contains('\n') && !since.ends_with(';') && gap.contains(|c: char| c.is_alphanumeric() || matches!(c, ';' | ',' | '.' | '|'))
            };
            out.push(Mention { line, named, link_title, words_before: quoted_end(&text[..start]).filter(|(_, from)| own(*from)).map(|(t, _)| t.to_string()) });
        }
        let plural = after(&text[at..], "pmids").is_some();
        let listed = after(&text[at..], "pmid").is_some() || (after(&text[at..], "arxiv").is_some() && !text[at..at + len].contains(".org/"));
        at += len;
        while let Some(Named::Paper(of, _)) = out.last().map(|m| m.named.clone()).filter(|_| listed) {
            let Some((named, len)) = next_in_list(&text[at..], &of, plural) else { break };
            at += len;
            out.push(Mention { line, named, link_title: None, words_before: None });
        }
        last = at;
        before = text[..at].chars().next_back().unwrap_or(' ');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(text: &str) -> Vec<String> {
        mentions(text)
            .into_iter()
            .map(|m| match m.named {
                Named::Paper(id, v) => format!("{}{}", id.text(), v.map(|v| format!(" v{v}")).unwrap_or_default()),
                Named::Malformed(s, _) => format!("?{s}"),
                Named::Address(a) => format!("-{a}"),
            })
            .collect()
    }

    #[test]
    fn chk_11_5_ids_in_addresses_and_in_words() {
        for (text, expected) in [
            ("https://arxiv.org/abs/hep-th/9901001v2", "hep-th/9901001 v2"),
            ("arXiv:math.GT/0309136", "math/0309136"),
            ("arXiv preprint arXiv:2601.00001v3 [cs.CL].", "2601.00001 v3"),
            ("https://www.biorxiv.org/content/10.1101/2026.01.02.123456v2.full.pdf", "10.1101/2026.01.02.123456"),
            ("https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0000001", "10.1371/journal.pone.0000001"),
            ("https://link.springer.com/content/pdf/10.1007/s1-2_3.pdf", "10.1007/s1-2_3"),
            ("https://doi.org/10.1016/S0140-6736%2897%2911096-0", "10.1016/S0140-6736(97)11096-0"),
            ("https://notplos.org/article?id=10.1371/journal.pone.0000001", "-https://notplos.org/article?id=10.1371/journal.pone.0000001"),
            ("https://dl.example.org/doi/10.1000/tables-of-tides", "10.1000/tables-of-tides"),
            ("`PMID: 111, 2-3 days` PMID: 31452104 and 12345.6", "111 31452104"),
            ("[x](https://doi.org/10.1016/S0140-6736(97)11096-0)", "10.1016/S0140-6736(97)11096-0"),
            ("(DOI: 10.1000/a.b).", "10.1000/a.b"),
            ("doi:10.1000/x<br>", "10.1000/x"),
            ("https://europe.example/a?b=10.5", "-https://europe.example/a?b=10.5"),
            ("PMCID: PMC123, PMID:45", "PMC123 45"),
            ("https://pubmed.ncbi.nlm.nih.gov/?term=tides", "-https://pubmed.ncbi.nlm.nih.gov?term=tides"),
            ("![a picture](https://example.com/a.png)", ""),
            ("see doi for more, arXiv is a site, and v10.1000/x", ""),
            ("é10.1000/x “é” é", ""),
        ] {
            assert_eq!(ids(text).join(" "), expected, "{text}");
        }
    }
}
