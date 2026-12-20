//! `ask_family` seats that read (`specs/135` §21, slice A8-S1b, with errata E1 and E2 and the operator's decisions of 2026-12-19).
//!
//! A8-S1a built the inputs: the filtered copy at a pinned commit, `tools` recorded as run, the rubric copies. This module holds what a
//! seat that may read needs while it runs:
//!
//! * [`AskSeat`]: the span's ask context, found by its handoff. It holds the staged copy, which only the seat's first launch may take
//!   (decision 3b: every retry and failover attempt runs tool-less), and the ask's one [`Ledger`].
//! * [`Ledger`] and [`Attempt`]: §21 item 4's budget, a bound reserved before each provider call Delphi can see, never an estimate:
//!   every byte of input the call can carry counted as one token, plus the carrier's output ceiling ([`output_ceiling`], a fixed
//!   number per carrier, decision 3a). One ledger per ask, shared by every seat and attempt, so two attempts cannot both take the
//!   same remainder.
//! * [`served`]: §21 item 6, the family that served an attempt, decided from the reported model through the family table.
//! * [`mcp_problem`]: §21 item 2, Claude: a reading seat whose CLI reports any MCP server but Delphi's bridge is stopped.
//! * [`uncommitted`]: §21 item 3 and E2 item 3, the pointers of a seat that reads must match the pinned commit.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The output ceiling a reading Claude seat is launched with (`CLAUDE_CODE_MAX_OUTPUT_TOKENS`), and the one its reservations count.
pub const CLAUDE_OUTPUT_CEILING: u64 = 8_192;
/// The environment variable the Claude CLI reads its output ceiling from.
pub const CLAUDE_OUTPUT_ENV: &str = "CLAUDE_CODE_MAX_OUTPUT_TOKENS";
/// Bytes added to every tool result's bound for the carrier's own framing around the result.
pub const RESULT_OVERHEAD: u64 = 2_000;

/// The output ceiling a launch of `carrier` reserves (decision 3a: a fixed number per carrier, no family-table field yet). The Claude
/// CLI is given its ceiling at launch ([`CLAUDE_OUTPUT_ENV`]); the others take none, so the number is the largest output their
/// models are known to give, rounded up.
pub fn output_ceiling(carrier: &str) -> u64 {
    match carrier {
        "claude" => CLAUDE_OUTPUT_CEILING,
        "agy" => 65_536,
        _ => 32_768,
    }
}

/// One ask's budget (`specs/135` §21 item 4): `cap` tokens (`[seats] max_foreign_tokens`), taken by reservations that are open
/// until their attempt reports usage. Every operation holds one lock, so a reservation sees every other.
#[derive(Debug)]
pub struct Ledger {
    cap: u64,
    inner: Mutex<LedgerState>,
}

#[derive(Debug, Default)]
struct LedgerState {
    spent: u64,
    open: BTreeMap<u64, u64>,
    next: u64,
}

impl Ledger {
    pub fn new(cap: u64) -> Arc<Ledger> {
        Arc::new(Ledger { cap, inner: Mutex::new(LedgerState::default()) })
    }

    /// Take `bound` tokens, or say why not: the cap less what is spent and every open reservation must cover it.
    pub fn reserve(&self, bound: u64) -> Result<u64, String> {
        let mut s = self.inner.lock().unwrap();
        let open: u64 = s.open.values().sum();
        let left = self.cap.saturating_sub(s.spent).saturating_sub(open);
        if bound > left {
            return Err(format!("budget: this provider call needs a bound of {bound} tokens and {left} of the ask's [seats] max_foreign_tokens = {} are left after what was spent and every open reservation", self.cap));
        }
        s.next += 1;
        let id = s.next;
        s.open.insert(id, bound);
        Ok(id)
    }

    /// Close `ids`: with a usage report, the metered count replaces them; with none, their whole bound is kept as spent. Returns what
    /// was kept unreported, for [`Ledger::late`].
    pub fn settle(&self, ids: &[u64], metered: Option<u64>) -> u64 {
        let mut s = self.inner.lock().unwrap();
        let bound: u64 = ids.iter().filter_map(|i| s.open.remove(i)).sum();
        match metered {
            Some(m) => {
                s.spent += m;
                0
            }
            None => {
                s.spent += bound;
                bound
            }
        }
    }

    /// A usage report that arrived after its attempt was settled with none: the kept bound is replaced by the metered count.
    pub fn late(&self, kept: u64, metered: u64) {
        let mut s = self.inner.lock().unwrap();
        s.spent = s.spent.saturating_sub(kept) + metered;
    }

    /// What is left after what was spent and every open reservation.
    pub fn left(&self) -> u64 {
        let s = self.inner.lock().unwrap();
        self.cap.saturating_sub(s.spent).saturating_sub(s.open.values().sum())
    }

    pub fn spent(&self) -> u64 {
        self.inner.lock().unwrap().spent
    }

    pub fn cap(&self) -> u64 {
        self.cap
    }
}

/// One attempt's reservations: its launch, then each tool call the gate allows (the result starts another provider call). The
/// transcript grows by each output ceiling and each result bound, so each call's bound covers everything the call can carry.
#[derive(Debug)]
pub struct Attempt {
    ledger: Arc<Ledger>,
    ids: Vec<u64>,
    transcript: u64,
    out: u64,
    first: u64,
}

impl Attempt {
    /// The launch: `input_bytes` (the brief and every slice, one token a byte) plus the output ceiling. Refused when it does not fit,
    /// and then the attempt does not start.
    pub fn launch(ledger: &Arc<Ledger>, input_bytes: u64, out: u64) -> Result<Attempt, String> {
        let bound = input_bytes.saturating_add(out);
        let id = ledger.reserve(bound)?;
        Ok(Attempt { ledger: ledger.clone(), ids: vec![id], transcript: bound, out, first: bound })
    }

    /// A tool call the gate allowed, whose result of at most `result_bound` bytes starts the next provider call.
    /// Returns the bound reserved.
    pub fn call(&mut self, result_bound: u64) -> Result<u64, String> {
        let add = result_bound.saturating_add(RESULT_OVERHEAD).saturating_add(self.out);
        let bound = self.transcript.saturating_add(add);
        let id = self.ledger.reserve(bound)?;
        self.ids.push(id);
        self.transcript = bound;
        Ok(bound)
    }

    /// The bound of the launch.
    pub fn launch_bound(&self) -> u64 {
        self.first
    }

    /// The attempt ended: settled by its usage report, or kept whole without one. Returns the bound kept unreported.
    pub fn finish(mut self, metered: Option<u64>) -> u64 {
        let ids = std::mem::take(&mut self.ids);
        self.ledger.settle(&ids, metered)
    }

    pub fn reservations(&self) -> usize {
        self.ids.len()
    }
}

/// An attempt dropped on a way out that did not finish it (an early return) had no usage report: its reservations stay as spent.
impl Drop for Attempt {
    fn drop(&mut self) {
        if !self.ids.is_empty() {
            let ids = std::mem::take(&mut self.ids);
            self.ledger.settle(&ids, None);
        }
    }
}

/// What a staged copy holds, measured once when it is written: the bound of a listing or a search of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CopyStats {
    pub bytes: u64,
    pub lines: u64,
    pub path_bytes: u64,
    pub max_path: u64,
    pub files: u64,
}

impl CopyStats {
    /// Walks `root` (regular files only; a symbolic link is not followed).
    pub fn of(root: &Path) -> CopyStats {
        let mut s = CopyStats::default();
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let Ok(t) = e.file_type() else { continue };
                let p = e.path();
                let plen = p.as_os_str().len() as u64 + 1;
                s.path_bytes += plen;
                s.max_path = s.max_path.max(plen);
                if t.is_dir() {
                    stack.push(p);
                } else if t.is_file() {
                    s.files += 1;
                    if let Ok(b) = std::fs::read(&p) {
                        s.bytes += b.len() as u64;
                        s.lines += b.iter().filter(|c| **c == b'\n').count() as u64 + 1;
                    }
                }
            }
        }
        s
    }

    /// The most bytes a read tool's result can hold (the tool-result bound, see the tracker's "Needs an erratum"), measured on the part
    /// of the copy at `root` the call names: a `Read` of one file its size with a line number on each line; a listing, a glob or a
    /// search that lists files every path under the call's `path`; a search that shows lines every line under it with its path and a
    /// number; a count every path with a number. A call whose path is missing, relative or outside the copy is bounded by the whole copy
    /// (the gate refuses a path outside it anyway). Still a bound, never an estimate: each term is at least what the result can hold.
    pub fn result_bound(root: &Path, tool: &str, input: &Value) -> u64 {
        let canon_root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let named = |key: &str| -> PathBuf {
            input[key]
                .as_str()
                .map(Path::new)
                .filter(|p| p.is_absolute())
                .and_then(|p| std::fs::canonicalize(p).ok())
                .filter(|p| p.starts_with(&canon_root))
                .unwrap_or_else(|| canon_root.clone())
        };
        let search = |s: &CopyStats| s.bytes + s.lines * (s.max_path + 12);
        match tool {
            "Read" | "NotebookRead" => {
                let at = named(if input["file_path"].is_string() { "file_path" } else { "notebook_path" });
                match std::fs::metadata(&at) {
                    Ok(m) if m.is_file() => match std::fs::read(&at) {
                        Ok(b) => b.len() as u64 + (b.iter().filter(|c| **c == b'\n').count() as u64 + 1) * 12,
                        Err(_) => search(&CopyStats::of(&canon_root)),
                    },
                    _ => search(&CopyStats::of(&canon_root)),
                }
            }
            "Glob" | "LS" => CopyStats::of_path(&named("path")).path_bytes,
            "Grep" => {
                let s = CopyStats::of_path(&named("path"));
                match input["output_mode"].as_str().unwrap_or("files_with_matches") {
                    "files_with_matches" => s.path_bytes,
                    "count" => s.path_bytes + s.files * 12,
                    _ => search(&s),
                }
            }
            _ => search(&CopyStats::of(&canon_root)),
        }
    }

    /// [`CopyStats::of`] for a directory, or the one file at `p`.
    pub fn of_path(p: &Path) -> CopyStats {
        match std::fs::symlink_metadata(p) {
            Ok(m) if m.is_file() => {
                let b = std::fs::read(p).unwrap_or_default();
                let plen = p.as_os_str().len() as u64 + 1;
                CopyStats { bytes: b.len() as u64, lines: b.iter().filter(|c| **c == b'\n').count() as u64 + 1, path_bytes: plen, max_path: plen, files: 1 }
            }
            _ => CopyStats::of(p),
        }
    }
}

/// File kinds the Claude CLI's `Read` does not return as text (it sends an image, a PDF's pages or a notebook's outputs as their own
/// blocks), whose cost the byte bound does not cover.
const NON_TEXT_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "ico", "heic", "svgz", "pdf", "ipynb"];

/// P2-5 of the #1351 review: a reading seat's `Read` (or `NotebookRead`) of a file that is not plain text (an image, a PDF, a notebook,
/// or any file with a NUL byte in its first 8 KiB) is refused, with the reason; `None` for a text file, a missing one (the gate and the
/// CLI answer that) and every other tool.
pub fn non_text_read(tool: &str, input: &Value) -> Option<String> {
    if !matches!(tool, "Read" | "NotebookRead") {
        return None;
    }
    let path = input["file_path"].as_str().or_else(|| input["notebook_path"].as_str()).map(Path::new)?;
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    let binary = || {
        use std::io::Read;
        let mut head = [0u8; 8192];
        std::fs::File::open(path).and_then(|mut f| f.read(&mut head)).is_ok_and(|n| head[..n].contains(&0))
    };
    (tool == "NotebookRead" || NON_TEXT_EXTENSIONS.contains(&ext.as_str()) || binary()).then(|| format!("denied by Delphi: {} is not a text file, and an ask_family seat reads text only (its cost could not be bounded)", path.display()))
}

/// The span's ask context (`specs/135` §21), registered under its handoff id while the seat runs.
#[derive(Debug)]
pub struct AskSeat {
    /// The family the seat was asked of.
    pub family: String,
    /// What the host asked for, or the ratified `[forge] ask_family_tools`.
    pub requested: crate::ask_inputs::Tools,
    /// The family's ratified endpoint list (`Config::endpoints_for`: `[access] order`, then the family's other allowed endpoints): a
    /// read-only launch anywhere else runs `none (carrier)`, and the seat is served by no endpoint outside it.
    pub order: Vec<String>,
    /// The staged copy, taken by the first launch only (decision 3b).
    read: Mutex<Option<PathBuf>>,
    /// The staged copy's root, kept for the result bounds after the first launch has taken the copy.
    pub root: Option<PathBuf>,
    /// The pointers' bytes at the pinned commit (redacted), by logical path, taken when the copy was staged: a seat's excerpts are cut
    /// from these, never from the live tree (§21 item 3).
    pointers: Mutex<std::collections::BTreeMap<String, Vec<u8>>>,
    pub ledger: Arc<Ledger>,
    /// The pinned IDs of the ask's inputs (`{project, base, head, diff_hash}`), recorded in each attempt's receipt.
    pub pinned: Value,
    /// The `tools` each launch ran with, in order.
    pub launches: Mutex<Vec<&'static str>>,
}

impl AskSeat {
    pub fn new(family: &str, requested: crate::ask_inputs::Tools, order: Vec<String>, read: Option<PathBuf>, ledger: Arc<Ledger>, pinned: Value) -> Arc<AskSeat> {
        // A seat asked for `none` never reads, whatever copy it is handed.
        let read = read.filter(|_| requested == crate::ask_inputs::Tools::Readonly);
        let root = read.clone();
        Arc::new(AskSeat { family: family.into(), requested, order, read: Mutex::new(read), root, pointers: Mutex::new(Default::default()), ledger, pinned, launches: Mutex::new(Vec::new()) })
    }

    /// The bound of one read tool call's result, on the seat's copy (see [`CopyStats::result_bound`]); `0` with no copy.
    pub fn result_bound(&self, tool: &str, input: &Value) -> u64 {
        self.root.as_deref().map_or(0, |r| CopyStats::result_bound(r, tool, input))
    }

    /// Record the pointers' pinned bytes, by logical path (`@project/<name>/<rel>`).
    pub fn pin_pointers(&self, pinned: std::collections::BTreeMap<String, Vec<u8>>) {
        *self.pointers.lock().unwrap() = pinned;
    }

    /// The pinned bytes of the pointer at `logical` (without its line range), if it was staged.
    pub fn pinned_pointer(&self, logical: &str) -> Option<Vec<u8>> {
        self.pointers.lock().unwrap().get(logical).cloned()
    }

    /// Whether the first launch has not yet taken the copy (the span's plan then lists the read tools it may be given).
    pub fn may_read(&self) -> bool {
        self.read.lock().unwrap().is_some()
    }

    /// The copy, for this launch only when it is the seat's first: a later launch (a retry, a failover) gets none and runs tool-less.
    pub fn take_read(&self) -> Option<PathBuf> {
        self.read.lock().unwrap().take()
    }

    /// The `tools` a launch ran with: `readonly` when its read tools were given, else `none` when asked, else `none (carrier)`.
    pub fn label(&self, reading: bool) -> &'static str {
        match (reading, self.requested) {
            (true, _) => "readonly",
            (false, crate::ask_inputs::Tools::None) => "none",
            (false, crate::ask_inputs::Tools::Readonly) => "none (carrier)",
        }
    }

    pub fn endpoint_ok(&self, endpoint: &str) -> bool {
        self.order.iter().any(|e| e == endpoint)
    }

    pub fn note_launch(&self, tools: &'static str) {
        self.launches.lock().unwrap().push(tools);
    }
}

/// Registers an [`AskSeat`] under a handoff id while the seat runs, and removes it when dropped.
pub(crate) struct AskMark<'a>(&'a Mutex<std::collections::HashMap<String, Arc<AskSeat>>>, String);

impl<'a> AskMark<'a> {
    pub(crate) fn new(map: &'a Mutex<std::collections::HashMap<String, Arc<AskSeat>>>, handoff_id: String, seat: Arc<AskSeat>) -> Self {
        map.lock().unwrap().insert(handoff_id.clone(), seat);
        AskMark(map, handoff_id)
    }
}

impl Drop for AskMark<'_> {
    fn drop(&mut self) {
        if let Ok(mut m) = self.0.lock() {
            m.remove(&self.1);
        }
    }
}

/// Why the MCP servers a reading Claude seat's CLI reported at init are not acceptable, or `None`: the launch keeps
/// `--strict-mcp-config`, so only Delphi's bridge (or no server at all, when no bridge was given) may be there. `clean` is the caller's
/// text cleaner (control, bidirectional, zero-width and tag characters out; cut to a length).
pub fn mcp_problem(servers: Option<&[(String, String)]>, bridge_name: &str, clean: &dyn Fn(&str, usize) -> String) -> Option<String> {
    let list = servers.unwrap_or(&[]);
    let others: Vec<String> = list.iter().filter(|(n, _)| n != bridge_name).map(|(n, _)| clean(n, 40)).collect();
    let bridges = list.len() - others.len();
    if !others.is_empty() {
        return Some(format!("the CLI started MCP server(s) other than Delphi's bridge ({}); a seat that reads a copy runs with no other server (spec 135 section 21 item 2)", others.join(", ")));
    }
    (bridges > 1).then(|| format!("the CLI reported Delphi's bridge `{bridge_name}` more than once"))
}

/// The family that served one attempt (`specs/135` §21 item 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served {
    /// The family counted, or `unverified`.
    pub family: String,
    /// `verified`, `unverified` or `model_mismatch`.
    pub status: &'static str,
    /// `reported` or `unreported`.
    pub served: &'static str,
    pub why: Option<String>,
}

pub const UNVERIFIED: &str = "unverified";

impl Served {
    pub fn to_value(&self) -> Value {
        json!({"family": self.family, "status": self.status, "served": self.served, "why": self.why})
    }

    /// Whether this attempt can earn cross-family credit.
    pub fn credited(&self) -> bool {
        self.status == "verified"
    }
}

/// Decide the served family of an attempt: by the reported model through the family table, never by the CLI. A reported model of
/// another family than asked, or of the caller's own, is `model_mismatch`; a reported model the table cannot map is `unverified`.
/// With none reported: bound to the endpoint's family where single-family serving is established (the Claude CLI), else `unverified`.
/// `clean` is the caller's text cleaner for the reported model id.
#[allow(clippy::too_many_arguments)]
pub fn served(table: &crate::seat::FamilyTable, served_model: Option<&str>, carrier: &str, asked: &str, endpoint_family: Option<&str>, host_family: Option<&str>, clean: &dyn Fn(&str, usize) -> String) -> Served {
    match served_model.filter(|m| !m.trim().is_empty()) {
        Some(m) => {
            let f = crate::seat::resolve(table, Some(m)).family;
            if f == crate::seat::UNKNOWN {
                return Served { family: UNVERIFIED.into(), status: "unverified", served: "reported", why: Some(format!("the family table cannot map the reported model `{}`", clean(m, 60))) };
            }
            if host_family == Some(f.as_str()) {
                return Served { family: f.clone(), status: "model_mismatch", served: "reported", why: Some(format!("the carrier served `{f}`, the caller's own family")) };
            }
            if f != asked {
                return Served { family: f.clone(), status: "model_mismatch", served: "reported", why: Some(format!("the carrier served `{f}`, not `{asked}` as asked")) };
            }
            Served { family: f, status: "verified", served: "reported", why: None }
        }
        None => match (carrier, endpoint_family) {
            ("claude", Some(f)) if host_family != Some(f) => Served { family: f.to_string(), status: "verified", served: "unreported", why: Some("bound by the endpoint: the Claude CLI serves one family".into()) },
            _ => Served { family: UNVERIFIED.into(), status: "unverified", served: "unreported", why: Some(format!("the {carrier} carrier reported no model and can serve several families")) },
        },
    }
}

/// A pointer as the `uncommitted` check sees it: its URI, its live bytes (none when unreadable or outside the copy), and its bytes at
/// the pinned commit (`Ok(None)` when the commit has no such file).
pub type PointerBytes = (String, Option<Vec<u8>>, Result<Option<Vec<u8>>, String>);

/// `uncommitted` (§21 item 3, E2 item 3): each pointer of a seat that reads, with its live bytes and its bytes at the pinned commit
/// (`Ok(None)`: the commit lacks it). The first that differs, or that the commit lacks, refuses the ask, naming it. A pinned read that
/// failed refuses too: a failed read is never taken as a match.
pub fn uncommitted(entries: &[PointerBytes]) -> Result<(), String> {
    for (uri, live, pinned) in entries {
        let name = uri.chars().take(120).collect::<String>();
        match pinned {
            Err(e) => return Err(format!("uncommitted: `{name}` could not be read at the pinned commit ({}). Nothing was spent", e.chars().take(120).collect::<String>())),
            Ok(None) => return Err(format!("uncommitted: `{name}` is not in the pinned commit. A seat that reads sees only committed work: commit it (a work-in-progress commit on your branch) and ask again. Nothing was spent")),
            Ok(Some(b)) if live.as_deref() != Some(b.as_slice()) => return Err(format!("uncommitted: `{name}` has changes the pinned commit does not hold. Commit them (a work-in-progress commit on your branch) and ask again. Nothing was spent")),
            Ok(Some(_)) => {}
        }
    }
    Ok(())
}

/// Where a `context_pointers` entry of a seat that reads points (§21 item 3): a file of the project whose copy is staged (its path
/// in that project), somewhere the pinned commit cannot hold (another project, another zone), or nothing (a pointer no project holds,
/// which reads nothing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PointerAt {
    Copy(String),
    Elsewhere,
    Nothing,
}

/// Where each pointer of `pointers` (the host's `context_pointers`) points, as the seats would read it (`host_rpc::resolve_pointer`),
/// for the project `project` whose copy is staged.
pub fn pointer_targets(pointers: &Value, projects: &[(String, PathBuf)], project: &str) -> Vec<(String, PointerAt)> {
    let zone = format!("@project/{}/", crate::host_rpc::plain_name(project));
    pointers
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p["uri"].as_str())
        .map(|uri| {
            let resolved = crate::host_rpc::resolve_pointer(uri, projects);
            let at = match resolved.strip_prefix(&zone) {
                Some(rest) => PointerAt::Copy(rest.split('#').next().unwrap_or("").to_string()),
                None if resolved.contains(" (not found in a registered project)") => PointerAt::Nothing,
                None => PointerAt::Elsewhere,
            };
            (uri.to_string(), at)
        })
        .collect()
}

/// Stage the copy a seat reads (§21 item 3): first the `uncommitted` check of every pointer against commit `rev` (nothing is spent
/// before it passes), then the tracked files of `rev` without the secret list, each through `clean` (the redactor), into `dest`.
/// Returns the files copied and each pointer's bytes at `rev` (through `clean`, by its path in the project): the excerpts a seat is
/// given are cut from these, so the live tree is never read again after the check.
#[allow(clippy::too_many_arguments)]
pub fn stage(w: &crate::worktree::Worktrees, inv: &crate::worktree::Investigation, rev: &str, dest: &Path, pointers: &[(String, PointerAt)], live_root: &Path, clean: &dyn Fn(Vec<u8>) -> Vec<u8>) -> Result<Staged, String> {
    let entries: Vec<PointerBytes> = pointers
        .iter()
        .filter_map(|(uri, at)| match at {
            PointerAt::Copy(rel) => Some((uri.clone(), std::fs::read(live_root.join(rel)).ok(), w.investigation_blob(inv, rev, rel).map_err(|e| e.to_string()))),
            PointerAt::Elsewhere => Some((uri.clone(), None, Ok(None))),
            PointerAt::Nothing => None,
        })
        .collect();
    uncommitted(&entries)?;
    let mut by_path: Vec<(String, Vec<u8>)> = Vec::new();
    for (_, at) in pointers {
        if let PointerAt::Copy(rel) = at {
            if crate::ask_inputs::secret_listed(rel) || by_path.iter().any(|(r, _)| r == rel) {
                continue;
            }
            if let Ok(Some(bytes)) = w.investigation_blob(inv, rev, rel) {
                by_path.push((rel.clone(), clean(bytes)));
            }
        }
    }
    std::fs::create_dir_all(dest).map_err(|e| format!("the copy could not be made: {e}. Nothing was spent"))?;
    let files = w.investigation_filtered_copy(inv, rev, dest, &|p| !crate::ask_inputs::secret_listed(p), clean).map_err(|e| format!("the copy could not be made: {e}. Nothing was spent"))?;
    Ok(Staged { files, pointers: by_path })
}

/// What [`stage`] made: the files copied, and each pointer's bytes at the pinned commit by its path in the project.
#[derive(Debug, Default)]
pub struct Staged {
    pub files: Vec<String>,
    pub pointers: Vec<(String, Vec<u8>)>,
}

/// A review's rubric in the staged copy (E1.1 items 1 and 3, E2 item 4): at `REVIEW.md` and `GOVERNANCE.md` the ratified copy, or no
/// file at all where the rubric is `none` (the tree's own bytes never sit at the rubric's path). A plain ask's copy is left as the tree.
pub fn place_rubric(root: &Path, rubric: &crate::ask_inputs::Rubric) -> std::io::Result<()> {
    let crate::ask_inputs::Rubric::Sent(files) = rubric else { return Ok(()) };
    for f in files {
        let at = root.join(f.name);
        match &f.ratified {
            Some(bytes) => std::fs::write(&at, bytes)?,
            None if at.exists() => std::fs::remove_file(&at)?,
            None => {}
        }
    }
    Ok(())
}

/// The batch receipt (§21 item 4): the attempts of one batch's seat, by receipt id, in order.
pub fn batch_receipt(batch: usize, task_id: &str, attempts: &[Value]) -> Value {
    json!({"batch": batch, "task_id": task_id, "attempts": attempts.iter().map(|a| a["seat_id"].clone()).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// specs/135 AC-A8-11 (the ledger): each provider call reserves its bound; a call whose bound does not fit is refused; two
    /// reservations cannot both take the last remainder; an attempt with no usage report keeps its reservation; a late report
    /// reconciles it; with too little left no launch starts.
    #[test]
    fn the_ledger_reserves_bounds_and_settles_them() {
        let l = Ledger::new(100);
        let mut a = Attempt::launch(&l, 10, 20).unwrap();
        assert_eq!(l.left(), 70);
        // The next call's bound carries the transcript (30), the result with its overhead and the output ceiling: too much here.
        assert!(a.call(5).unwrap_err().starts_with("budget:"));
        assert_eq!(a.reservations(), 1, "a refused call reserves nothing");
        let kept = a.finish(None);
        assert_eq!((kept, l.spent(), l.left()), (30, 30, 70), "no usage report: the whole bound is spent");
        l.late(kept, 12);
        assert_eq!(l.spent(), 12, "a late report replaces the kept bound");
        let b = Attempt::launch(&l, 40, 20).unwrap();
        assert!(Attempt::launch(&l, 10, 20).is_err(), "the remainder (28) is held by the open reservation");
        b.finish(Some(25));
        assert_eq!(l.left(), 100 - 12 - 25);
        assert!(Attempt::launch(&l, 100, 0).is_err(), "no launch without its bound");
    }

    /// specs/135 AC-A8-11: concurrent reservations of the last remainder: exactly one wins.
    #[test]
    fn two_concurrent_attempts_cannot_both_reserve_the_last_remainder() {
        for _ in 0..50 {
            let l = Ledger::new(1_000);
            let wins = std::sync::atomic::AtomicUsize::new(0);
            std::thread::scope(|s| {
                for _ in 0..8 {
                    s.spawn(|| {
                        if l.reserve(600).is_ok() {
                            wins.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        }
                    });
                }
            });
            assert_eq!(wins.load(std::sync::atomic::Ordering::SeqCst), 1);
        }
    }

    /// specs/135 AC-A8-11: a tool loop's bounds grow with the transcript, so a loop is stopped once the next bound does not fit.
    #[test]
    fn a_tool_loop_is_stopped_when_its_next_bound_does_not_fit() {
        let l = Ledger::new(200_000);
        let mut a = Attempt::launch(&l, 10_000, CLAUDE_OUTPUT_CEILING).unwrap();
        let mut calls = 0;
        while a.call(4_000).is_ok() {
            calls += 1;
            assert!(calls < 100);
        }
        assert!(calls >= 2, "{calls}");
        assert_eq!(a.reservations(), calls + 1);
    }

    fn table() -> crate::seat::FamilyTable {
        crate::seat::FamilyTable::shipped()
    }

    /// specs/135 AC-A8-12 (the decision): a model of the caller's family or of another family than asked is `model_mismatch`; an
    /// unmappable model is `unverified` on Copilot and on the Claude CLI alike; none reported is `unreported`, bound by the endpoint
    /// on the Claude CLI only.
    #[test]
    fn ask_family_served_family_is_checked_on_a_multi_family_carrier() {
        let t = table();
        let gpt = ("gpt-6-luna".to_string(), "openai".to_string());
        let claude_model = "claude-haiku-4.5".to_string();
        let cl = |x: &str, n: usize| x.chars().filter(|c| !c.is_control()).take(n).collect::<String>();
        let s = served(&t, Some(&claude_model), "copilot", &gpt.1, None, Some("claude"), &cl);
        assert_eq!(s.status, "model_mismatch", "the caller's own family: {s:?}");
        let s = served(&t, Some(&gpt.0), "copilot", "gemini", None, Some("claude"), &cl);
        assert_eq!(s.status, "model_mismatch", "another family than asked: {s:?}");
        let s = served(&t, Some(&gpt.0), "copilot", &gpt.1, None, Some("claude"), &cl);
        assert!(s.credited() && s.served == "reported", "{s:?}");
        for carrier in ["copilot", "claude"] {
            let s = served(&t, Some("brand-new-model-9"), carrier, &gpt.1, Some(&gpt.1), Some("gemini"), &cl);
            assert_eq!((s.status, s.family.as_str()), ("unverified", UNVERIFIED), "{carrier}: {s:?}");
            assert!(!s.credited());
        }
        let s = served(&t, None, "copilot", &gpt.1, Some(&gpt.1), Some("claude"), &cl);
        assert_eq!((s.status, s.served), ("unverified", "unreported"), "{s:?}");
        let s = served(&t, None, "claude", "claude", Some("claude"), Some("openai"), &cl);
        assert_eq!((s.status, s.served, s.family.as_str()), ("verified", "unreported", "claude"), "bound by the endpoint: {s:?}");
    }

    /// specs/135 AC-A8-10 (Claude, the init check): only Delphi's bridge, or no server, is accepted.
    #[test]
    fn a_reading_claude_seat_accepts_only_the_bridge_at_init() {
        let b = crate::bridge::SERVER_NAME;
        let cl = |x: &str, n: usize| x.chars().take(n).collect::<String>();
        assert_eq!(mcp_problem(Some(&[]), b, &cl), None);
        assert_eq!(mcp_problem(None, b, &cl), None);
        assert_eq!(mcp_problem(Some(&[(b.into(), "connected".into())]), b, &cl), None);
        assert!(mcp_problem(Some(&[(b.into(), "connected".into()), ("fixture".into(), "connected".into())]), b, &cl).unwrap().contains("fixture"));
        assert!(mcp_problem(Some(&[(b.into(), "c".into()), (b.into(), "c".into())]), b, &cl).is_some());
    }

    /// specs/135 AC-A8-16 (`uncommitted`): changed, missing and unreadable pointers refuse, naming the pointer; a match passes.
    #[test]
    fn uncommitted_pointers_are_refused_by_name() {
        let same = vec![("@project/app/a.rs".to_string(), Some(b"x".to_vec()), Ok(Some(b"x".to_vec())))];
        assert_eq!(uncommitted(&same), Ok(()));
        let changed = vec![("@project/app/a.rs".to_string(), Some(b"y".to_vec()), Ok(Some(b"x".to_vec())))];
        assert!(uncommitted(&changed).unwrap_err().starts_with("uncommitted: `@project/app/a.rs`"));
        let missing = vec![("@project/app/new.rs".to_string(), Some(b"y".to_vec()), Ok(None))];
        assert!(uncommitted(&missing).unwrap_err().contains("not in the pinned commit"));
        let broken = vec![("@project/app/a.rs".to_string(), Some(b"y".to_vec()), Err("object missing".to_string()))];
        assert!(uncommitted(&broken).is_err());
    }

    /// specs/135 AC-A8-9 (read cases): in the staged copy of a review, `REVIEW.md` is the ratified copy while the branch changed it,
    /// and a file whose rubric is `none` is not at the rubric's path at all; a plain ask's copy is left as the tree.
    #[test]
    fn ask_family_staged_copy_carries_the_ratified_rubric() {
        use crate::ask_inputs::{Rubric, RubricFile};
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("REVIEW.md"), "the branch's own rubric, with an exemption\n").unwrap();
        std::fs::write(d.path().join("GOVERNANCE.md"), "the branch's governance\n").unwrap();
        place_rubric(d.path(), &Rubric::NotSent).unwrap();
        assert!(std::fs::read_to_string(d.path().join("REVIEW.md")).unwrap().contains("exemption"), "a plain ask's copy is the tree");
        let r = Rubric::Sent(vec![RubricFile { name: "REVIEW.md", ratified: Some(b"ratified review\n".to_vec()), base: Some(b"base review\n".to_vec()) }, RubricFile { name: "GOVERNANCE.md", ratified: None, base: None }]);
        place_rubric(d.path(), &r).unwrap();
        assert_eq!(std::fs::read_to_string(d.path().join("REVIEW.md")).unwrap(), "ratified review\n");
        assert!(!d.path().join("GOVERNANCE.md").exists(), "rubric none: the tree's bytes are not at the rubric's path");
    }

    /// specs/135 AC-A8-16 (`uncommitted`, staged): with a real repository, a pointer to a file with uncommitted changes is refused by
    /// name before any file is copied; a committed one passes and the copy holds the pinned bytes, not the live ones.
    #[test]
    fn staging_checks_pointers_against_the_pinned_commit_first() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        let p = root.join("proj");
        std::fs::create_dir_all(p.join("src")).unwrap();
        std::fs::write(p.join("src/a.rs"), "committed\n").unwrap();
        std::fs::write(p.join("src/b.rs"), "committed b\n").unwrap();
        crate::worktree::tests::init_repo(&p, &root.join("gh"));
        let w = crate::worktree::Worktrees::new(&root.join("ws/worktrees"));
        let inv = w.create_investigation(&p, "i_0002").unwrap();
        let pinned = inv.base_sha.clone();
        std::fs::write(p.join("src/a.rs"), "edited after the pin\n").unwrap();
        let projects = vec![("proj".to_string(), p.clone())];
        let clean = |b: Vec<u8>| b;
        let dest = root.join("copy");
        let dirty = pointer_targets(&json!([{"uri": "src/a.rs"}]), &projects, "proj");
        assert_eq!(dirty[0].1, PointerAt::Copy("src/a.rs".into()));
        let why = stage(&w, &inv, &pinned, &dest, &dirty, &p, &clean).unwrap_err();
        assert!(why.starts_with("uncommitted: `src/a.rs`"), "{why}");
        assert!(!dest.exists(), "nothing was copied before the check passed");
        let clean_ptr = pointer_targets(&json!([{"uri": "src/b.rs"}, {"uri": "nowhere/x.rs"}]), &projects, "proj");
        assert_eq!(clean_ptr[1].1, PointerAt::Nothing);
        std::fs::write(p.join("src/b.rs"), "committed b\n").unwrap();
        let written = stage(&w, &inv, &pinned, &dest, &clean_ptr, &p, &clean).unwrap();
        assert!(written.files.contains(&"src/a.rs".to_string()));
        assert_eq!(std::fs::read_to_string(dest.join("src/a.rs")).unwrap(), "committed\n", "the pinned bytes");
        assert_eq!(written.pointers, vec![("src/b.rs".to_string(), b"committed b\n".to_vec())], "each pointer's bytes at the pin, taken once");
        inv.remove();
    }

    /// specs/135 AC-A8-11 (P1 of the review of #1351): a read's bound is measured on the part of the copy the call names: a `Read` by
    /// its file, a glob, a listing or a file search by the paths under its `path`, a search showing lines by those lines; a call naming
    /// no path inside the copy is bounded by the whole copy. A narrow call in a large copy is not bounded by the whole copy.
    #[test]
    fn a_result_bound_comes_from_the_part_of_the_copy_the_call_names() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("big")).unwrap();
        std::fs::write(root.join("src/a.rs"), "one\ntwo\n").unwrap();
        for i in 0..50 {
            std::fs::write(root.join(format!("big/f{i}.txt")), "x".repeat(10_000)).unwrap();
        }
        let whole = CopyStats::of(&root);
        let src = CopyStats::of(&root.join("src"));
        let f = root.join("src/a.rs").display().to_string();
        let sp = root.join("src").display().to_string();
        let rb = |tool: &str, input: Value| CopyStats::result_bound(&root, tool, &input);
        assert_eq!(rb("Read", json!({"file_path": f})), 8 + 3 * 12);
        assert_eq!(rb("Glob", json!({"pattern": "**", "path": sp})), src.path_bytes);
        assert_eq!(rb("Grep", json!({"pattern": "o", "path": sp})), src.path_bytes, "files_with_matches, the default, lists paths");
        assert_eq!(rb("Grep", json!({"pattern": "o", "path": sp, "output_mode": "count"})), src.path_bytes + src.files * 12);
        let content = rb("Grep", json!({"pattern": "o", "path": sp, "output_mode": "content"}));
        assert!(content >= src.bytes && content < whole.bytes / 10, "a content search of src/ is bounded by src/: {content}");
        assert_eq!(rb("Grep", json!({"pattern": "o", "path": f})), CopyStats::of_path(Path::new(&f)).path_bytes, "a path naming one file");
        assert_eq!(rb("Glob", json!({"pattern": "**"})), whole.path_bytes, "no path: the whole copy");
        assert_eq!(rb("Glob", json!({"pattern": "**", "path": "/etc"})), whole.path_bytes, "outside the copy: the whole copy");
        assert!(rb("Grep", json!({"pattern": "o", "output_mode": "content"})) >= whole.bytes);
    }


    /// P2-5 of the #1351 review: a `Read` of an image, a PDF, a notebook or a binary file is refused; a text file is not.
    #[test]
    fn a_read_of_a_file_that_is_not_text_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let (txt, png, bin) = (d.path().join("a.rs"), d.path().join("pic.PNG"), d.path().join("blob"));
        std::fs::write(&txt, "fn main() {}\n").unwrap();
        std::fs::write(&png, "not really").unwrap();
        std::fs::write(&bin, [1u8, 0, 2]).unwrap();
        let read = |p: &Path| non_text_read("Read", &serde_json::json!({"file_path": p.display().to_string()}));
        assert_eq!(read(&txt), None);
        assert!(read(&png).is_some_and(|w| w.contains("not a text file")));
        assert!(read(&d.path().join("x.pdf")).is_some(), "by its name, even before it exists");
        assert!(read(&bin).is_some(), "a NUL byte");
        assert!(non_text_read("NotebookRead", &serde_json::json!({"notebook_path": txt.display().to_string()})).is_some());
        assert_eq!(non_text_read("Grep", &serde_json::json!({"path": png.display().to_string()})), None);
    }
}
