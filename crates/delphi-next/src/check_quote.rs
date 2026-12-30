//! `delphi quote <url> "<words>"` (CHK-14, C7): capture a web address through the existing capture code
//! (CAP-1, CAP-4, CAP-6), then check whether the quotation occurs in its captured text with the existing quote check
//! (CHK-4). Deterministic, calls no model, and never reports a non-citable page as found.

use crate::capture;
use crate::check::{self, Claim, Finding, Level};
use crate::cli::{self, Ctx, Outcome};
use crate::library::Library;
use crate::markers;
use crate::quote_context;
use delphi_fetch::fact_fetch::{Address, FetchPolicy};
use serde_json::{json, Value};

/// The three outcomes of `quote` (CHK-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteStatus {
    Found,
    NotFound,
    CouldNotCheck,
}

impl QuoteStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            QuoteStatus::Found => "found",
            QuoteStatus::NotFound => "not_found",
            QuoteStatus::CouldNotCheck => "could_not_check",
        }
    }

    pub fn display_str(self) -> &'static str {
        match self {
            QuoteStatus::Found => "found",
            QuoteStatus::NotFound => "not found",
            QuoteStatus::CouldNotCheck => "could not check",
        }
    }
}

/// The computed result of checking a quotation against a captured web address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuoteResult {
    pub status: QuoteStatus,
    pub url: String,
    pub quote: String,
    pub id: Option<String>,
    pub record: Option<String>,
    pub sha256: Option<String>,
    pub text_path: Option<String>,
    pub citable: bool,
    pub reason: Option<String>,
    /// Bounded, escaped sentence containing the quote when `Found` (CHK-14).
    pub context: Option<String>,
    /// One-line disclaimer when `Found` (CHK-14).
    pub note: Option<String>,
    /// Bounded, escaped nearest sentence when `NotFound` and at least half of distinct quote words match (CHK-14).
    pub nearest_passage: Option<String>,
    /// Non-network notice when an `arxiv.org` address pins a version by trailing `v<number>` (CHK-14).
    pub version_note: Option<String>,
    pub finding: Option<Finding>,
    pub next: String,
}

impl QuoteResult {
    fn could_not_check_input(url: String, quote: String, reason: String, next: String) -> Self {
        Self {
            status: QuoteStatus::CouldNotCheck,
            url,
            quote,
            id: None,
            record: None,
            sha256: None,
            text_path: None,
            citable: false,
            reason: Some(reason),
            context: None,
            note: None,
            nearest_passage: None,
            version_note: None,
            finding: None,
            next,
        }
    }

    /// Convert to a standard CLI outcome (ARCH-5, CHK-9): exit 0 found, 1 not found, 2 could not check.
    pub fn into_outcome(self) -> Outcome {
        let code = match self.status {
            QuoteStatus::Found => 0,
            QuoteStatus::NotFound => 1,
            QuoteStatus::CouldNotCheck => 2,
        };
        let word = match self.status {
            QuoteStatus::Found => "ok",
            QuoteStatus::NotFound => "failed",
            QuoteStatus::CouldNotCheck => "error",
        };
        let mut text = format!("status: {}\n", self.status.display_str());
        if let (Some(id), Some(record)) = (&self.id, &self.record) {
            text.push_str(&format!("source: s-{} ({})\n", id, record));
        }
        if let Some(path) = &self.text_path {
            text.push_str(&format!("text: {}\n", path));
        }
        if let Some(ctx) = &self.context {
            text.push_str(&format!("context (external text): {}\n", ctx));
        }
        if let Some(note) = &self.note {
            text.push_str(&format!("note: {}\n", note));
        }
        if let Some(near) = &self.nearest_passage {
            text.push_str(&format!("{} (external text): {}\n", quote_context::NEAREST_LABEL, near));
        }
        if let Some(vnote) = &self.version_note {
            text.push_str(&format!("note: {}\n", vnote));
        }
        if let Some(finding) = &self.finding {
            text.push_str(&finding.line_text());
            text.push('\n');
        } else if let Some(why) = &self.reason {
            text.push_str(&format!("reason: {}\n", why));
        }
        let verdict = match (self.status, &self.id, &self.reason) {
            (QuoteStatus::Found, Some(id), _) => format!("found in s-{}", id),
            (QuoteStatus::Found, None, _) => "found".into(),
            (QuoteStatus::NotFound, Some(id), _) => format!("not found in s-{}", id),
            (QuoteStatus::NotFound, None, _) => "not found".into(),
            (QuoteStatus::CouldNotCheck, Some(id), Some(why)) => format!("could not check s-{}: {}", id, why),
            (QuoteStatus::CouldNotCheck, None, Some(why)) => format!("could not check: {}", why),
            (QuoteStatus::CouldNotCheck, _, None) => "could not check".into(),
        };
        let findings: Vec<Value> = self.finding.iter().map(Finding::to_json).collect();
        let nearest_label = self.nearest_passage.as_ref().map(|_| quote_context::NEAREST_LABEL);
        let data = json!({
            "status": self.status.as_str(),
            "url": self.url,
            "quote": self.quote,
            "source": self.id.as_ref().map(|id| format!("s-{}", id)),
            "id": self.id,
            "record": self.record,
            "sha256": self.sha256,
            "text_path": self.text_path,
            "citable": self.citable,
            "reason": self.reason,
            "context": self.context,
            "note": self.note,
            "nearest_passage": self.nearest_passage,
            "nearest_passage_label": nearest_label,
            "version_note": self.version_note,
            "findings": findings,
        });
        Outcome {
            code,
            text,
            verdict,
            next: self.next,
            data,
            word: Some(word),
            exact: false,
        }
    }
}

/// Normalise words the same way CHK-4 does, so empty or punctuation-only inputs are caught before matching.
fn normalise_quote(words: &str) -> String {
    check::loose(words).trim_end_matches([',', '.', ';']).trim().to_string()
}

fn validate_inputs(url: &str, words: &str) -> Result<String, (String, String)> {
    let url = url.trim();
    let norm = normalise_quote(words);
    if words.trim().is_empty() || norm.is_empty() {
        return Err(("no words given to check".into(), "run `delphi quote <url> \"<words>\"`".into()));
    }
    if !capture::is_web_address(url) {
        return Err(("quote fetches https addresses only".into(), "give an https address and words to find".into()));
    }
    if url.contains(|c: char| c.is_control() || c.is_whitespace() || c == '\\') || Address::parse(url).is_err() {
        return Err(("not a web address".into(), "give an https address and words to find".into()));
    }
    if !quote_context::quote_long_enough(&norm) {
        return Err((
            "too short to mean anything".into(),
            "give a quote of at least four words, or three words and a number".into(),
        ));
    }
    Ok(capture::recorded_address(url))
}

/// Capture `url` through `capture::capture_url`, refuse non-citable pages (CAP-6), and run CHK-4 on `words`.
pub fn check_quote(lib: &Library, url: &str, words: &str, policy: FetchPolicy) -> QuoteResult {
    let url = url.trim();
    let safe_url = match validate_inputs(url, words) {
        Ok(safe) => safe,
        Err((reason, next)) => {
            return QuoteResult::could_not_check_input(capture::recorded_address(url), words.to_string(), reason, next);
        }
    };
    let captured = match capture::capture_url(lib, url, policy) {
        Ok(captured) => captured,
        Err(why) => {
            return QuoteResult::could_not_check_input(safe_url, words.to_string(), why, "give a readable https address and words to find".into());
        }
    };
    match captured.citable {
        Err(why) if captured.sha256.is_none() => {
            let reason = format!("capture failed: {}", why);
            let next = format!("use a guarded raw-fetch tool to save the page, then run `delphi capture <file> --address {}`", capture::shell_quote(&safe_url));
            let finding = Finding { path: captured.record.clone(), line: 1, rule: "CAP-4", level: Level::Failed, reason: reason.clone() };
            QuoteResult {
                status: QuoteStatus::CouldNotCheck,
                url: safe_url,
                quote: words.to_string(),
                id: Some(captured.id),
                record: Some(captured.record),
                sha256: None,
                text_path: None,
                citable: false,
                reason: Some(reason),
                context: None,
                note: None,
                nearest_passage: None,
                version_note: captured.version_note,
                finding: Some(finding),
                next,
            }
        }
        Err(why) => {
            let reason = format!("source is not citable: {}", why);
            let finding = Finding { path: captured.record.clone(), line: 1, rule: "CAP-6", level: Level::Failed, reason: reason.clone() };
            QuoteResult {
                status: QuoteStatus::CouldNotCheck,
                url: safe_url,
                quote: words.to_string(),
                id: Some(captured.id),
                record: Some(captured.record),
                sha256: captured.sha256,
                text_path: captured.text_path,
                citable: false,
                reason: Some(reason),
                context: None,
                note: None,
                nearest_passage: None,
                version_note: captured.version_note,
                finding: Some(finding),
                next: "find a copy of the page with its text and capture that".into(),
            }
        }
        Ok(()) => {
            let claim = Claim { statement: "", signs: Default::default(), quotes: vec![words.to_string()], sources: vec![captured.id.clone()], claims: Vec::new(), files: Vec::new(), elsewhere: &[] };
            let mark = check::mark(lib, Some(&lib.current), &claim);
            let captured_text = lib.source_for(Some(&lib.current), &captured.id).and_then(|rec| lib.citable(&rec).ok());
            match mark.level {
                Level::Checked => {
                    lib.store_mark(words, &mark.material, mark.level.as_str());
                    let context = captured_text.as_deref().and_then(|text| quote_context::containing_sentence(text, words));
                    let reason = format!("quotation found in the captured text of `s-{}`: {}", captured.id, markers::short(words));
                    let finding = Finding { path: captured.record.clone(), line: 1, rule: "CHK-4", level: Level::Checked, reason };
                    let next = format!("cite it as [s-{}], then run `delphi check <page>`", captured.id);
                    QuoteResult {
                        status: QuoteStatus::Found,
                        url: safe_url,
                        quote: words.to_string(),
                        id: Some(captured.id),
                        record: Some(captured.record),
                        sha256: captured.sha256,
                        text_path: captured.text_path,
                        citable: true,
                        reason: None,
                        context,
                        note: Some(quote_context::FOUND_NOTE.to_string()),
                        nearest_passage: None,
                        version_note: captured.version_note,
                        finding: Some(finding),
                        next,
                    }
                }
                Level::Failed if mark.rule == "CHK-4" => {
                    let nearest_passage = captured_text.as_deref().and_then(|text| quote_context::nearest_passage(text, words));
                    let finding = Finding { path: captured.record.clone(), line: 1, rule: "CHK-4", level: Level::Failed, reason: mark.reason.clone() };
                    let next = match &captured.sha256 {
                        Some(sha) => format!("inspect `.captures/{}.txt` or verify the wording against `s-{}`", sha, captured.id),
                        None => format!("verify the wording against `s-{}`", captured.id),
                    };
                    QuoteResult {
                        status: QuoteStatus::NotFound,
                        url: safe_url,
                        quote: words.to_string(),
                        id: Some(captured.id),
                        record: Some(captured.record),
                        sha256: captured.sha256,
                        text_path: captured.text_path,
                        citable: true,
                        reason: Some(mark.reason),
                        context: None,
                        note: None,
                        nearest_passage,
                        version_note: captured.version_note,
                        finding: Some(finding),
                        next,
                    }
                }
                _ => {
                    let finding = Finding { path: captured.record.clone(), line: 1, rule: mark.rule, level: Level::Failed, reason: mark.reason.clone() };
                    let next = format!("run `delphi capture {}` to capture the source again", capture::shell_quote(&safe_url));
                    QuoteResult {
                        status: QuoteStatus::CouldNotCheck,
                        url: safe_url,
                        quote: words.to_string(),
                        id: Some(captured.id),
                        record: Some(captured.record),
                        sha256: captured.sha256,
                        text_path: captured.text_path,
                        citable: false,
                        reason: Some(mark.reason),
                        context: None,
                        note: None,
                        nearest_passage: None,
                        version_note: captured.version_note,
                        finding: Some(finding),
                        next,
                    }
                }
            }
        }
    }
}

/// Execute `quote <url> "<words>"` with a caller-supplied fetch policy (tests supply a local fixture policy;
/// the binary always uses the default policy through [`run`]).
pub fn run_with_policy(ctx: &Ctx, policy: FetchPolicy) -> Outcome {
    if ctx.answer {
        return QuoteResult::could_not_check_input(String::new(), String::new(), "--answer applies to an answer file, not `quote`".into(), "run `delphi quote <url> \"<words>\"`".into()).into_outcome();
    }
    let rest = ctx.args.as_slice();
    let Some(url) = rest.first() else {
        return QuoteResult::could_not_check_input(String::new(), String::new(), "quote needs a web address and words to find".into(), "run `delphi quote <url> \"<words>\"`".into()).into_outcome();
    };
    if rest.len() < 2 {
        return QuoteResult::could_not_check_input(capture::recorded_address(url.trim()), String::new(), "quote needs words to find after the address".into(), "run `delphi quote <url> \"<words>\"`".into()).into_outcome();
    }
    let words = rest[1..].join(" ");
    if let Err((reason, next)) = validate_inputs(url, &words) {
        return QuoteResult::could_not_check_input(capture::recorded_address(url.trim()), words, reason, next).into_outcome();
    }
    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| std::path::PathBuf::from("."));
    let (lib, place) = match cli::library_and_place(ctx, &folder) {
        Ok(pair) => pair,
        Err(e) => return QuoteResult::could_not_check_input(capture::recorded_address(url.trim()), words, e, "configure the library, then run quote again".into()).into_outcome(),
    };
    if place.is_unsettled() {
        return cli::fail(2, place.status_line(), place.next());
    }
    if let Err(e) = crate::project::settle(&lib.root, &place) {
        return cli::fail(2, e, "fix or restore `.local/projects.toml` in the library");
    }
    if let Err(e) = crate::library_ignore::ensure(&lib.root) {
        return QuoteResult::could_not_check_input(capture::recorded_address(url.trim()), words, format!("cannot prepare the library {}: {}", lib.root.display(), e), "pass --library <dir>".into()).into_outcome();
    }
    check_quote(&lib, url, &words, policy).into_outcome()
}

/// CLI entrypoint for `delphi quote <url> "<words>"`: always uses the default fetch policy.
pub fn run(ctx: &Ctx) -> Outcome {
    run_with_policy(ctx, FetchPolicy::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chk_14_empty_and_punctuation_only_quotes_are_refused() {
        assert!(validate_inputs("https://example.org/a", "").is_err());
        assert!(validate_inputs("https://example.org/a", "   ").is_err());
        assert!(validate_inputs("https://example.org/a", "***").is_err());
        assert!(validate_inputs("https://example.org/a", ".,;").is_err());
        assert!(validate_inputs("file:///etc/hosts", "localhost").is_err());
        assert_eq!(validate_inputs("https://example.org/a", "the").unwrap_err().0, "too short to mean anything");
        assert_eq!(validate_inputs("https://example.org/a", "62").unwrap_err().0, "too short to mean anything");
        assert!(validate_inputs("https://example.org/a", "lag of 62 minutes.").is_ok());
    }

    #[test]
    fn chk_14_outcome_maps_three_statuses_to_exit_codes_and_json() {
        let sha = "a".repeat(64);
        let found = QuoteResult {
            status: QuoteStatus::Found,
            url: "https://arxiv.org/html/2606.23459v1".into(),
            quote: "lag of 62 minutes".into(),
            id: Some("example-org-tides-12345678".into()),
            record: Some("sources/example-org-tides-12345678.md".into()),
            sha256: Some(sha.clone()),
            text_path: Some(format!(".captures/{sha}.txt")),
            citable: true,
            reason: None,
            context: Some("Engineers measured a lag of 62 minutes in 2004.".into()),
            note: Some(quote_context::FOUND_NOTE.into()),
            nearest_passage: None,
            version_note: quote_context::arxiv_version_note("https://arxiv.org/html/2606.23459v1"),
            finding: Some(Finding { path: "sources/example-org-tides-12345678.md".into(), line: 1, rule: "CHK-4", level: Level::Checked, reason: "found".into() }),
            next: "cite it as [s-example-org-tides-12345678], then run `delphi check <page>`".into(),
        };
        let (txt, _, txt_code) = cli::render(&found.clone().into_outcome(), false);
        assert_eq!(txt_code, 0, "{txt}");
        assert!(txt.contains("context (external text): Engineers measured a lag of 62 minutes in 2004."), "{txt}");
        assert!(txt.contains(quote_context::FOUND_NOTE), "{txt}");
        assert!(txt.contains("this address pins version 1; a newer version may exist; open the address without the version to see the latest"), "{txt}");

        let (out, err, code) = cli::render(&found.into_outcome(), true);
        assert_eq!((code, err.as_str()), (0, ""));
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((v["verdict"].as_str(), v["status"].as_str(), v["exit"].as_i64(), v["citable"].as_bool()), (Some("ok"), Some("found"), Some(0), Some(true)));
        assert_eq!(v["context"].as_str(), Some("Engineers measured a lag of 62 minutes in 2004."));
        assert_eq!(v["note"].as_str(), Some(quote_context::FOUND_NOTE));
        assert!(v["version_note"].as_str().unwrap().contains("pins version 1"));

        let missing = QuoteResult {
            status: QuoteStatus::NotFound,
            url: "https://example.org/tides".into(),
            quote: "no such words here".into(),
            id: Some("example-org-tides-12345678".into()),
            record: Some("sources/example-org-tides-12345678.md".into()),
            sha256: Some(sha.clone()),
            text_path: Some(format!(".captures/{sha}.txt")),
            citable: true,
            reason: Some("quotation not found".into()),
            context: None,
            note: None,
            nearest_passage: Some("Such words appear elsewhere.".into()),
            version_note: None,
            finding: Some(Finding { path: "sources/example-org-tides-12345678.md".into(), line: 1, rule: "CHK-4", level: Level::Failed, reason: "quotation not found".into() }),
            next: "verify the wording".into(),
        };
        let (mtxt, _, mcode) = cli::render(&missing.clone().into_outcome(), false);
        assert_eq!(mcode, 1, "{mtxt}");
        assert!(mtxt.contains("nearest passage, not a match (external text): Such words appear elsewhere."), "{mtxt}");
        let (out, _, code) = cli::render(&missing.into_outcome(), true);
        assert_eq!(code, 1);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((v["verdict"].as_str(), v["status"].as_str(), v["exit"].as_i64()), (Some("failed"), Some("not_found"), Some(1)));
        assert_eq!(v["nearest_passage"].as_str(), Some("Such words appear elsewhere."));
        assert_eq!(v["nearest_passage_label"].as_str(), Some(quote_context::NEAREST_LABEL));

        let uncitable = QuoteResult::could_not_check_input("https://example.org/paid".into(), "lag of 62 minutes".into(), "source is not citable: paywall".into(), "find a copy".into());
        let (out, _, code) = cli::render(&uncitable.into_outcome(), true);
        assert_eq!(code, 2);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((v["verdict"].as_str(), v["status"].as_str(), v["exit"].as_i64(), v["citable"].as_bool()), (Some("error"), Some("could_not_check"), Some(2), Some(false)));
    }
}
