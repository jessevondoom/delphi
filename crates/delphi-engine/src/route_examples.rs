//! The operator's routing examples (`specs/041` §14 item 4): task texts the operator typed for an agent, so the ranking finds that
//! agent for similar tasks.
//!
//! - **Only the operator writes them.** The one writer is `delphi route examples` at the operator's terminal, which reads the text
//!   at a prompt and refuses inside any agent seat. The daemon has no method that lists, adds or removes an example, no MCP tool
//!   or hook reaches this module, and nothing is ever captured from events: `route.decided` stays text-free (§13 item 2).
//! - **Local only.** One workspace file, `local/route-examples.json`, with the operator's file permissions (0600). It is not
//!   part of a bundle and is not shared by Xenia. A text is embedded only by the local embedder ([`crate::embed::open_default`]
//!   has no hosted model), and no example text is ever written to a log or an error message.
//! - **Ranking only.** The example part of a score moves a candidate up the list; it never reaches dispatch eligibility,
//!   scope, trust or taint (I-1, §4.2). `[routing] examples = false` turns the scoring off and keeps the file.

use crate::agent_registry::{self as ar, Candidate, RegEntry};
use crate::embed::Embedder;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Examples kept per target; adding one more drops the oldest.
pub const PER_TARGET: usize = 20;
/// The longest example text kept, in characters.
pub const MAX_TEXT: usize = 1000;
/// An example part below this counts as none: a word or two in common is not a near duplicate.
pub const FLOOR: f32 = 0.3;
/// How far a full example match moves a score toward 1 (`score + (1 - score) * WEIGHT * part`). Provisional: it only has to
/// lift a near duplicate's target over the agents that merely share its words; the matched comparison of §14 item 6 measures it.
pub const WEIGHT: f32 = 0.6;

/// The one staging name of a write, inside the lock.
const STAGING: &str = ".route-examples.staging.tmp";

/// Whether `id` has the form [`add`] gives an id (`ex_` and ten lowercase hex digits).
pub fn is_id(id: &str) -> bool {
    id.strip_prefix("ex_").is_some_and(|h| h.len() == 10 && h.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)))
}

/// The examples file of a workspace.
pub fn path(ws_dir: &Path) -> PathBuf {
    ws_dir.join("local/route-examples.json")
}

/// A vector made from an example's text by the local embedder named by `model`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredVector {
    pub model: String,
    pub v: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Example {
    pub id: String,
    /// `role:<id>` or `bundle:<bundle>/<agent>`.
    pub target: String,
    pub text: String,
    pub added_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector: Option<StoredVector>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Examples {
    #[serde(default)]
    pub examples: Vec<Example>,
}

/// The workspace's `local/` folder, refused when it is a symbolic link or not a folder: the examples never leave the workspace
/// through a redirected path (`specs/041` §14 item 4). `create` makes it (0700) when it is missing.
fn local_dir(ws_dir: &Path, create: bool) -> Result<Option<PathBuf>, String> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = ws_dir.join("local");
    match std::fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_symlink() => Err("the workspace's local folder is a symbolic link; the examples are not read or written through it".into()),
        Ok(m) if !m.is_dir() => Err("the workspace's local folder is not a folder".into()),
        Ok(_) => Ok(Some(dir)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && create => {
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(|e| format!("cannot create the workspace's local folder ({})", e.kind()))?;
            Ok(Some(dir))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("the workspace's local folder cannot be read ({})", e.kind())),
    }
}

/// Read the examples. The file must be a regular file (not a link), owned by this user, with no permission for group or others;
/// anything else is refused rather than read. Errors name the file and the step, never an example's text.
pub fn load(ws_dir: &Path) -> Result<Examples, String> {
    use std::io::Read;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let Some(dir) = local_dir(ws_dir, false)? else { return Ok(Examples::default()) };
    let p = dir.join("route-examples.json");
    // Non-blocking, so a FIFO in the file's place cannot stall a search; the type is checked on the descriptor before any read.
    let mut f = match std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(&p) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Examples::default()),
        Err(e) => return Err(format!("the examples file cannot be opened (a link is refused) ({})", e.kind())),
    };
    let m = f.metadata().map_err(|e| format!("the examples file cannot be read ({})", e.kind()))?;
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    if !m.is_file() || m.uid() != me || m.mode() & 0o777 != 0o600 {
        return Err("the examples file is not a private regular file of this user (expected mode 0600); it is not read".into());
    }
    let mut b = Vec::new();
    f.read_to_end(&mut b).map_err(|e| format!("the examples file cannot be read ({})", e.kind()))?;
    serde_json::from_slice(&b).map_err(|_| "the examples file is not readable JSON; nothing was changed".to_string())
}

/// Write the whole set: a new 0600 file (opened without following links, its mode set on the open descriptor) renamed over the
/// old one, then the folder synced, so a removed text is not left in the file Delphi reads. A temporary file is removed on failure.
pub fn save(ws_dir: &Path, set: &Examples) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let dir = local_dir(ws_dir, true)?.ok_or("the workspace's local folder is missing")?;
    let p = dir.join("route-examples.json");
    let tmp = dir.join(STAGING);
    let bytes = serde_json::to_vec_pretty(set).map_err(|_| "cannot encode the examples".to_string())?;
    // A staging copy an interrupted write left behind (this name, or the per-process names of earlier builds) holds old text:
    // it goes before the new one is written.
    for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().to_string();
        if n.starts_with(".route-examples.") && n.ends_with(".tmp") {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let write = || -> Result<(), String> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&tmp).map_err(|e| format!("cannot write the examples file ({})", e.kind()))?;
        f.set_permissions(std::fs::Permissions::from_mode(0o600)).map_err(|e| format!("cannot set the examples file's permissions ({})", e.kind()))?;
        f.write_all(&bytes).and_then(|_| f.sync_all()).map_err(|e| format!("cannot write the examples file ({})", e.kind()))?;
        drop(f);
        std::fs::rename(&tmp, &p).map_err(|e| format!("cannot replace the examples file ({})", e.kind()))?;
        // The change is in place once renamed; syncing the folder only makes it survive a crash, so a failure there is not an
        // error the caller could retry (a retried add would duplicate, a retried remove would find nothing).
        let _ = std::fs::File::open(&dir).and_then(|d| d.sync_all());
        Ok(())
    };
    let r = write();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// Load, change and save the examples under one lock (`flock` on `local/.route-examples.lock`), so an add that waited at its
/// prompt cannot restore an example another terminal removed meanwhile. Read the text and embed it before calling this.
pub fn update<T>(ws_dir: &Path, change: impl FnOnce(&mut Examples) -> Result<T, String>) -> Result<T, String> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    let dir = local_dir(ws_dir, true)?.ok_or("the workspace's local folder is missing")?;
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(dir.join(".route-examples.lock")).map_err(|e| format!("cannot lock the examples file ({})", e.kind()))?;
    if !lock.metadata().is_ok_and(|m| m.is_file()) {
        return Err("the examples lock is not a regular file".into());
    }
    // SAFETY: flock on an open descriptor has no other preconditions; the lock is released when `lock` is closed on drop.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err("cannot lock the examples file".into());
    }
    let mut set = load(ws_dir)?;
    let out = change(&mut set)?;
    save(ws_dir, &set)?;
    Ok(out)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn new_id(target: &str, text: &str, at: u64, taken: &[Example]) -> String {
    use sha2::{Digest, Sha256};
    for salt in 0u32.. {
        let h = Sha256::digest(format!("{target}\n{at}\n{salt}\n{}\n{text}", std::process::id()).as_bytes());
        let id = format!("ex_{}", h.iter().take(5).map(|b| format!("{b:02x}")).collect::<String>());
        if !taken.iter().any(|e| e.id == id) {
            return id;
        }
    }
    unreachable!()
}

/// The text as it is kept: one plain line, at most [`MAX_TEXT`] characters. `Err` when nothing is left.
pub fn clean(text: &str) -> Result<String, String> {
    let t: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if ar::tokens(&t).is_empty() {
        return Err("the example has no words the ranking reads; nothing was added".into());
    }
    Ok(t.chars().take(MAX_TEXT).collect())
}

/// Add an example for `target`, embedded by the local embedder when one is given; the oldest of the target's examples past
/// [`PER_TARGET`] is dropped. Returns the new id and how many were dropped.
pub fn add(set: &mut Examples, target: &str, text: &str, emb: Option<&dyn Embedder>) -> Result<(String, usize), String> {
    let text = clean(text)?;
    let vector = embed(&text, emb);
    add_embedded(set, target, &text, vector)
}

/// The local embedder's vector of a cleaned example text, or `None` (no model, an error, a panic or an unusable vector).
pub fn embed(text: &str, emb: Option<&dyn Embedder>) -> Option<StoredVector> {
    emb.and_then(|m| {
        let t = text.to_string();
        let v = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.embed_documents(std::slice::from_ref(&t)))).ok()?.ok()?.into_iter().next()?;
        (v.len() == m.dim() && v.iter().all(|x| x.is_finite())).then(|| StoredVector { model: m.model_id().to_string(), v })
    })
}

/// [`add`] with the text already cleaned ([`clean`]) and embedded ([`embed`]), for use inside [`update`].
pub fn add_embedded(set: &mut Examples, target: &str, text: &str, vector: Option<StoredVector>) -> Result<(String, usize), String> {
    let text = clean(text)?;
    let at = now_ms().max(set.examples.iter().map(|e| e.added_ms + 1).max().unwrap_or(0));
    let id = new_id(target, &text, at, &set.examples);
    set.examples.push(Example { id: id.clone(), target: target.to_string(), text, added_ms: at, vector });
    let mut mine: Vec<(u64, String)> = set.examples.iter().filter(|e| e.target == target).map(|e| (e.added_ms, e.id.clone())).collect();
    mine.sort();
    let over = mine.len().saturating_sub(PER_TARGET);
    let drop: Vec<String> = mine.into_iter().take(over).map(|(_, id)| id).collect();
    set.examples.retain(|e| !drop.contains(&e.id));
    Ok((id, over))
}

/// Remove the example `id`: its text and its vector leave the set. `false` when there is none.
pub fn remove(set: &mut Examples, id: &str) -> bool {
    let before = set.examples.len();
    set.examples.retain(|e| e.id != id);
    set.examples.len() != before
}

/// How alike two texts are by their words: the Dice coefficient of their [`ar::tokens`].
pub fn lexical_similarity(a: &str, b: &str) -> f32 {
    let (x, y) = (ar::tokens(a), ar::tokens(b));
    if x.is_empty() || y.is_empty() {
        return 0.0;
    }
    let common = x.iter().filter(|t| y.contains(t)).count();
    2.0 * common as f32 / (x.len() + y.len()) as f32
}

/// Scores a query against the examples. Built once per query; holds no text beyond the call.
pub struct Scorer<'a> {
    set: &'a Examples,
    query: String,
    emb: Option<&'a dyn Embedder>,
    qvec: Option<Vec<f32>>,
}

impl<'a> Scorer<'a> {
    pub fn new(set: &'a Examples, query: &str, emb: Option<&'a dyn Embedder>) -> Scorer<'a> {
        let wanted = emb.filter(|m| set.examples.iter().any(|e| e.vector.as_ref().is_some_and(|v| v.model == m.model_id())));
        let qvec = wanted.and_then(|m| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.embed_query(query))).ok()?.ok().filter(|v| v.len() == m.dim() && v.iter().all(|x| x.is_finite())));
        Scorer { set, query: query.to_string(), emb, qvec }
    }

    /// The example part of `target`'s score, 0 to 1: the best match among its examples, by words, and by the local embedder's
    /// vectors as well when the example was embedded by the same model. Below [`FLOOR`] it is 0.
    pub fn part(&self, target: &str) -> f32 {
        let best = self
            .set
            .examples
            .iter()
            .filter(|e| e.target == target)
            .map(|e| {
                let lex = lexical_similarity(&self.query, &e.text);
                match (self.emb, &self.qvec, &e.vector) {
                    (Some(m), Some(q), Some(v)) if v.model == m.model_id() && v.v.len() == q.len() => {
                        let cos: f32 = q.iter().zip(&v.v).map(|(a, b)| a * b).sum();
                        let floor = m.min_similarity();
                        let vec = if cos.is_finite() { ((cos - floor) / (1.0 - floor)).clamp(0.0, 1.0) } else { 0.0 };
                        0.5 * lex + 0.5 * vec
                    }
                    _ => lex,
                }
            })
            .fold(0.0_f32, f32::max);
        if best < FLOOR {
            0.0
        } else {
            best.min(1.0)
        }
    }

    pub fn is_empty(&self) -> bool {
        self.set.examples.is_empty()
    }
}

/// A score raised by an example part: toward 1, never past it, and unchanged by a part of 0.
pub fn lift(score: f32, part: f32) -> f32 {
    (score + (1.0 - score) * WEIGHT * part).clamp(0.0, 1.0)
}

/// Apply the example parts to an untruncated ranking of `pool` (as [`ar::rank_upto`] returns with no cap): every ranked
/// candidate's score is lifted by its part, and an entry the words did not rank at all but an example matches joins with a
/// lexical part of 0 (its `not_for` penalty still applies). Re-sorted with the same tie-break, then cut to `cap`. Returns each
/// candidate with its example part.
pub fn apply(ranked: Vec<Candidate>, pool: &[RegEntry], query: &str, scorer: &Scorer, tie: &dyn Fn(&RegEntry) -> usize, cap: usize) -> Vec<(Candidate, f32)> {
    let mut out: Vec<(Candidate, f32)> = ranked
        .into_iter()
        .map(|mut c| {
            let p = scorer.part(&c.entry.target);
            // A ranked candidate scores above 0, so its score before the penalty is `score + penalty`; the lift applies to that.
            c.score = (lift(c.score + c.penalty, p) - c.penalty).max(0.0);
            (c, p)
        })
        .collect();
    for e in pool {
        if out.iter().any(|(c, _)| c.entry.target == e.target) {
            continue;
        }
        let p = scorer.part(&e.target);
        if p <= 0.0 {
            continue;
        }
        let penalty = ar::not_for_penalty(e, query);
        let score = (lift(0.0, p) - penalty).max(0.0);
        if score > 0.0 {
            out.push((Candidate { entry: e.clone(), lexical: 0.0, vector: None, penalty, score }, p));
        }
    }
    out.sort_by(|(a, _), (b, _)| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal).then_with(|| tie(&a.entry).cmp(&tie(&b.entry))).then_with(|| a.entry.target.cmp(&b.entry.target)));
    out.truncate(cap.max(1));
    out
}

#[cfg(test)]
#[path = "route_examples_tests.rs"]
mod tests;
