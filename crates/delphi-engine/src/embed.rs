//! Text embeddings for the knowledge base (`specs/004` §3.5).
//!
//! `Embedder` is the seam: the index asks for vectors and records which model made them, so changing the model
//! re-embeds everything. The production implementation runs a BERT-family model with `candle` on the CPU
//! (`local` module); tests use a deterministic embedder that needs no weights.

/// Turns text into unit-length vectors. Queries and documents may be prefixed differently by the model.
pub trait Embedder: Send + Sync {
    /// Names the model, its quantization and any prefixes. Vectors from different ids are never mixed.
    fn model_id(&self) -> &str;
    fn dim(&self) -> usize;
    /// Cosine similarity below which a vector match is not reported on its own (the model's noise floor).
    fn min_similarity(&self) -> f32;
    fn embed_documents(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String>;
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, String>;
}

#[cfg(feature = "local-embeddings")]
pub mod local;
pub mod vectors;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The model package compiled into this binary, if the build asked for one (`--features embedded-model` with
/// `DELPHI_EMBED_MODEL_FILE` naming the package; the release workflow does).
#[cfg(feature = "embedded-model")]
static EMBEDDED: Option<&[u8]> = Some(include_bytes!(env!("DELPHI_EMBED_MODEL_FILE")));
#[cfg(not(feature = "embedded-model"))]
static EMBEDDED: Option<&[u8]> = None;

/// Where the embedding model comes from, in the order it is looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelSource {
    /// `DELPHI_EMBED_MODEL=off`.
    Disabled,
    /// A package named by `DELPHI_EMBED_MODEL`, or `$DELPHI_HOME/models/embed.dlphmdl`.
    File(PathBuf),
    /// Compiled into the binary.
    Embedded,
    /// None of the above; the knowledge base is lexical only.
    Absent,
}

pub const HOME_MODEL: &str = "models/embed.dlphmdl";

pub fn locate(home: Option<&Path>) -> ModelSource {
    if let Ok(v) = std::env::var("DELPHI_EMBED_MODEL") {
        return if v == "off" { ModelSource::Disabled } else { ModelSource::File(PathBuf::from(v)) };
    }
    if let Some(p) = home.map(|h| h.join(HOME_MODEL)).filter(|p| p.is_file()) {
        return ModelSource::File(p);
    }
    if EMBEDDED.is_some() {
        return ModelSource::Embedded;
    }
    ModelSource::Absent
}

/// The id of the installed model, read from the package header without loading its weights.
pub fn installed_model_id(home: Option<&Path>) -> Option<String> {
    #[cfg(feature = "local-embeddings")]
    {
        match locate(home) {
            ModelSource::File(p) => local::peek_file(&p).ok().map(|m| m.id),
            ModelSource::Embedded => EMBEDDED.and_then(|b| local::peek(b).ok()).map(|m| m.id),
            _ => None,
        }
    }
    #[cfg(not(feature = "local-embeddings"))]
    {
        let _ = home;
        None
    }
}

/// The bytes of the model package compiled into this binary, if any.
pub fn embedded_bytes() -> Option<&'static [u8]> {
    EMBEDDED
}

/// The bytes of the reranker package compiled into this binary, if any.
pub fn embedded_reranker_bytes() -> Option<&'static [u8]> {
    EMBEDDED_RERANK
}

/// How many models one process keeps loaded at once; the least recently used is dropped past this.
pub const CACHE_ENTRIES: usize = 4;

/// The loaded models of one kind (embedder or reranker), keyed by [`ModelKey`] so a process that looks under two homes, or a
/// model file replaced in place, never gets another model (2026-12-23: a process-wide single slot served the first model loaded
/// to every later home, which broke `bundle_cmd`'s two-home test in one-process `cargo test`).
///
/// - Only loaded models are kept. "None installed" is not cached (the next call looks again, so a model installed after the
///   daemon started is used without a restart), and neither is an error (the next call loads again).
/// - At most [`CACHE_ENTRIES`] entries, the least recently used dropped first; dropping an entry drops only the cache's `Arc`.
/// - The map's lock is held only to find or add an entry; disk checks run outside it. A load runs under that entry's own lock, so
///   one key has one load in flight and a warm hit on another key never waits for it. An entry in use is never evicted or pruned.
/// - Peak memory when several models load cold at once is not measured; at most [`CACHE_ENTRIES`] stay held.
pub struct ModelCache<T: ?Sized> {
    state: Mutex<CacheState<T>>,
}

struct CacheState<T: ?Sized> {
    entries: Vec<CacheEntry<T>>,
    tick: u64,
}

struct CacheEntry<T: ?Sized> {
    key: ModelKey,
    slot: Arc<Mutex<Option<Arc<T>>>>,
    used: u64,
}

/// What looking for a model found: the model, none installed, or why an installed one could not be used.
pub type Loaded<T> = Result<Option<Arc<T>>, String>;

/// Which model a cache entry holds: the one compiled into the binary, or one file as it was on disk (canonical path, device,
/// inode, size and modification time in nanoseconds). A file replaced by a new file, even one of the same length, has another key,
/// and so does one rewritten in place at a later modification time.
///
/// Known limit: a rewrite in place, of the same size, that also sets the modification time back to the old value to the
/// nanosecond keeps the old key, so the old model is served until the file next changes. Delphi's own model installs and updates
/// always write a new file, which gets a new inode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelKey {
    Embedded,
    File { path: PathBuf, dev: u64, ino: u64, len: u64, mtime_ns: i128 },
}

impl ModelKey {
    fn of_meta(path: PathBuf, m: &std::fs::Metadata) -> ModelKey {
        #[cfg(unix)]
        let (dev, ino) = {
            use std::os::unix::fs::MetadataExt;
            (m.dev(), m.ino())
        };
        #[cfg(not(unix))]
        let (dev, ino) = (0, 0);
        let mtime_ns = match m.modified().ok().map(|t| t.duration_since(std::time::UNIX_EPOCH)) {
            Some(Ok(d)) => d.as_nanos() as i128,
            Some(Err(e)) => -(e.duration().as_nanos() as i128),
            None => 0,
        };
        ModelKey::File { path, dev, ino, len: m.len(), mtime_ns }
    }

    /// The key of the file at `path` as it is now.
    pub fn of_file(path: &Path) -> Result<ModelKey, String> {
        let canon = std::fs::canonicalize(path).map_err(|e| format!("{}: {}", path.display(), e))?;
        let m = std::fs::metadata(&canon).map_err(|e| format!("{}: {}", path.display(), e))?;
        Ok(ModelKey::of_meta(canon, &m))
    }
}

/// Why a load gave no model: the file is no longer the one the key named (look again), or a real error.
pub enum LoadError {
    Changed,
    Failed(String),
}

/// Read the whole file the key names through one open handle, checking that the handle is that file before and after the read
/// and that the path still names it after; `Changed` when any of the three differs, so bytes are never published under a key
/// they do not belong to.
pub fn read_snapshot(key: &ModelKey) -> Result<Vec<u8>, LoadError> {
    use std::io::Read;
    let ModelKey::File { path, .. } = key else { return Err(LoadError::Failed("not a model file".into())) };
    let fail = |e: std::io::Error| LoadError::Failed(format!("{}: {}", path.display(), e));
    // Gone between keying and opening: look the path up again (once, in `open_cached`).
    let mut f = std::fs::File::open(path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { LoadError::Changed } else { fail(e) })?;
    let same = |m: std::io::Result<std::fs::Metadata>| m.map(|m| ModelKey::of_meta(path.clone(), &m) == *key).unwrap_or(false);
    if !same(f.metadata()) {
        return Err(LoadError::Changed);
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).map_err(fail)?;
    if !same(f.metadata()) || !same(std::fs::metadata(path)) {
        return Err(LoadError::Changed);
    }
    Ok(bytes)
}

/// Whether an entry is in use: someone besides the map holds its slot (a load in flight, a caller waiting for one, a warm hit
/// being read), or its lock is taken. Such an entry is never evicted or pruned.
fn busy<T: ?Sized>(e: &CacheEntry<T>) -> bool {
    Arc::strong_count(&e.slot) > 1 || e.slot.try_lock().is_err()
}

impl<T: ?Sized> ModelCache<T> {
    pub const fn new() -> ModelCache<T> {
        ModelCache { state: Mutex::new(CacheState { entries: Vec::new(), tick: 0 }) }
    }

    /// The model cached for `key`, or `load`'s, which is kept only when it succeeds.
    pub fn get(&self, key: &ModelKey, load: impl FnOnce() -> Result<Arc<T>, LoadError>) -> Result<Arc<T>, LoadError> {
        let slot = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.tick += 1;
            let tick = st.tick;
            match st.entries.iter_mut().find(|e| e.key == *key) {
                Some(e) => {
                    e.used = tick;
                    e.slot.clone()
                }
                None => {
                    // Make room by dropping the least recently used entry that nobody is using; when every entry is in use the
                    // cache holds one more for a while, and the next insert brings it back to the bound.
                    while st.entries.len() >= CACHE_ENTRIES {
                        match st.entries.iter().enumerate().filter(|(_, e)| !busy(e)).min_by_key(|(_, e)| e.used).map(|(i, _)| i) {
                            Some(i) => drop(st.entries.remove(i)),
                            None => break,
                        }
                    }
                    let slot = Arc::new(Mutex::new(None));
                    st.entries.push(CacheEntry { key: key.clone(), slot: slot.clone(), used: tick });
                    slot
                }
            }
        };
        let mut held = slot.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = &*held {
            return Ok(m.clone());
        }
        match load() {
            Ok(m) => {
                *held = Some(m.clone());
                Ok(m)
            }
            Err(e) => {
                // Nothing is stored for a failed load: its empty entry goes, unless someone else holds it (they will load it).
                // While an entry is in the map its address is unique, so the pointer names it.
                let ptr = Arc::as_ptr(&slot);
                drop(held);
                drop(slot);
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                st.entries.retain(|e| Arc::as_ptr(&e.slot) != ptr || busy(e) || e.slot.try_lock().map(|s| s.is_some()).unwrap_or(true));
                Err(e)
            }
        }
    }

    /// Drop entries `stale` picks: their keys are read under the map's lock, `stale` runs without it (it may touch the disk), and
    /// an entry is removed only if it is still the same entry and nobody is using it.
    fn prune(&self, stale: impl Fn(&ModelKey) -> bool) {
        let seen: Vec<(ModelKey, *const Mutex<Option<Arc<T>>>)> = {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.entries.iter().map(|e| (e.key.clone(), Arc::as_ptr(&e.slot))).collect()
        };
        let drop_these: Vec<_> = seen.into_iter().filter(|(k, _)| stale(k)).collect();
        if drop_these.is_empty() {
            return;
        }
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.entries.retain(|e| busy(e) || !drop_these.iter().any(|(k, p)| *p == Arc::as_ptr(&e.slot) && *k == e.key));
    }

    /// Drop the entries whose files are gone, and those for older states of `key`'s file (a lookup that holds an older key never
    /// drops a newer one).
    pub fn prune_for(&self, key: Option<&ModelKey>) {
        self.prune(|k| match (k, key) {
            (ModelKey::File { path, mtime_ns, .. }, Some(ModelKey::File { path: want, mtime_ns: now, .. })) if path == want => mtime_ns < now,
            (ModelKey::File { path, .. }, _) => !path.is_file(),
            _ => false,
        });
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.state.lock().unwrap().entries.len()
    }

    #[cfg(test)]
    fn holds(&self, key: &ModelKey) -> bool {
        self.state.lock().unwrap().entries.iter().any(|e| e.key == *key)
    }
}

impl<T: ?Sized> Default for ModelCache<T> {
    fn default() -> Self {
        ModelCache::new()
    }
}

/// The model `source` names, through `cache`: compiled-in bytes, or a file read once through one handle ([`read_snapshot`]). A
/// file that changes while it is read is looked at again once; if it changes again the call fails and nothing is cached.
pub fn open_cached<T: ?Sized>(cache: &ModelCache<T>, source: ModelSource, embedded: Option<&'static [u8]>, parse: impl Fn(&[u8]) -> Result<Arc<T>, String>) -> Loaded<T> {
    match source {
        ModelSource::Disabled | ModelSource::Absent => Ok(None),
        ModelSource::Embedded => match cache.get(&ModelKey::Embedded, || parse(embedded.unwrap_or_default()).map_err(LoadError::Failed)) {
            Ok(m) => Ok(Some(m)),
            Err(LoadError::Failed(e)) => Err(e),
            Err(LoadError::Changed) => Err("the compiled-in model changed".into()),
        },
        ModelSource::File(path) => {
            for _ in 0..2 {
                let key = match ModelKey::of_file(&path) {
                    Ok(k) => k,
                    Err(e) => {
                        cache.prune_for(None);
                        return Err(e);
                    }
                };
                cache.prune_for(Some(&key));
                match cache.get(&key, || parse(&read_snapshot(&key)?).map_err(LoadError::Failed)) {
                    Ok(m) => return Ok(Some(m)),
                    Err(LoadError::Failed(e)) => return Err(e),
                    Err(LoadError::Changed) => continue,
                }
            }
            Err(format!("{}: the model file changed while it was being read; try again", path.display()))
        }
    }
}

/// The installed model, loaded once per process for each model file ([`ModelCache`]); none installed is looked for again on every
/// call. `Err` says why a model that is installed could not be used.
pub fn open_default(home: Option<&Path>) -> Result<Option<Arc<dyn Embedder>>, String> {
    static LOADED: ModelCache<dyn Embedder> = ModelCache::new();
    #[cfg(feature = "local-embeddings")]
    {
        open_cached(&LOADED, locate(home), EMBEDDED, local::open_bytes)
    }
    #[cfg(not(feature = "local-embeddings"))]
    {
        // As before the cache was keyed: no runtime is an error before any file is read.
        let _ = &LOADED;
        match locate(home) {
            ModelSource::Disabled | ModelSource::Absent => Ok(None),
            _ => Err("this build has no embedding runtime".to_string()),
        }
    }
}

/// Scores how well passages answer a question, reading both together. Slower than an embedder, so it is applied to
/// the few best results of a search, not to the corpus.
pub trait Reranker: Send + Sync {
    /// Names the model and its quantization.
    fn model_id(&self) -> &str;
    /// A relevance score for each passage, in the order of `docs`. Higher is better; scores are comparable only
    /// within one call.
    fn score(&self, query: &str, docs: &[String]) -> Result<Vec<f32>, String>;
    /// The score below which the best passage no more answers a question than an unrelated one does, measured with
    /// `delphi kb eval`. `None` when the model has not been calibrated.
    fn min_score(&self) -> Option<f32> {
        None
    }
}

/// The reranker package compiled into this binary, if the build asked for one (`DELPHI_RERANK_MODEL_FILE`).
#[cfg(feature = "embedded-model")]
static EMBEDDED_RERANK: Option<&[u8]> = Some(include_bytes!(env!("DELPHI_RERANK_MODEL_FILE")));
#[cfg(not(feature = "embedded-model"))]
static EMBEDDED_RERANK: Option<&[u8]> = None;

pub const HOME_RERANK_MODEL: &str = "models/rerank.dlphmdl";

/// Where the reranker comes from, in order: `DELPHI_RERANK_MODEL` (`off` switches it off), then
/// `$DELPHI_HOME/models/rerank.dlphmdl`, then the one in the binary.
pub fn locate_reranker(home: Option<&Path>) -> ModelSource {
    if let Ok(v) = std::env::var("DELPHI_RERANK_MODEL") {
        return if v == "off" { ModelSource::Disabled } else { ModelSource::File(PathBuf::from(v)) };
    }
    if let Some(p) = home.map(|h| h.join(HOME_RERANK_MODEL)).filter(|p| p.is_file()) {
        return ModelSource::File(p);
    }
    if EMBEDDED_RERANK.is_some() {
        return ModelSource::Embedded;
    }
    ModelSource::Absent
}

/// The installed reranker, cached as [`open_default`]'s model is. `Err` says why one that is installed could not be used.
pub fn open_default_reranker(home: Option<&Path>) -> Result<Option<Arc<dyn Reranker>>, String> {
    static LOADED: ModelCache<dyn Reranker> = ModelCache::new();
    #[cfg(feature = "local-embeddings")]
    {
        open_cached(&LOADED, locate_reranker(home), EMBEDDED_RERANK, local::open_reranker_bytes)
    }
    #[cfg(not(feature = "local-embeddings"))]
    {
        // As before the cache was keyed: no runtime is an error before any file is read.
        let _ = &LOADED;
        match locate_reranker(home) {
            ModelSource::Disabled | ModelSource::Absent => Ok(None),
            _ => Err("this build has no embedding runtime".to_string()),
        }
    }
}

/// The id of the installed reranker, read from the package header without loading its weights.
pub fn installed_reranker_id(home: Option<&Path>) -> Option<String> {
    #[cfg(feature = "local-embeddings")]
    {
        match locate_reranker(home) {
            ModelSource::File(p) => local::peek_file(&p).ok().map(|m| m.id),
            ModelSource::Embedded => EMBEDDED_RERANK.and_then(|b| local::peek(b).ok()).map(|m| m.id),
            _ => None,
        }
    }
    #[cfg(not(feature = "local-embeddings"))]
    {
        let _ = home;
        None
    }
}

/// Pieces of `text` of roughly `max_chars`, split at blank lines outside code fences, so that a section longer
/// than the model's window is embedded in several vectors instead of being cut off. A single piece is the
/// common case. At most `max_pieces` are returned (the rest of an enormous section is not embedded).
pub fn windows(text: &str, max_chars: usize, max_pieces: usize) -> Vec<String> {
    if text.len() <= max_chars {
        return vec![text.to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut fence = false;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
        }
        // A line longer than the window is cut on a character boundary rather than carried whole.
        let mut rest = line;
        while rest.len() > max_chars {
            let mut cut = max_chars;
            while !rest.is_char_boundary(cut) {
                cut -= 1;
            }
            if !cur.trim().is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            out.push(rest[..cut].to_string());
            rest = &rest[cut..];
        }
        cur.push_str(rest);
        cur.push('\n');
        // Split at a blank line once the piece is most of a window, or anywhere outside a fence once it is far past one.
        if !fence && ((rest.trim().is_empty() && cur.len() >= max_chars * 2 / 3) || cur.len() >= max_chars * 3 / 2) {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out.retain(|p| !p.trim().is_empty());
    out.truncate(max_pieces);
    out
}

/// L2-normalize in place; a zero vector is left as it is.
pub fn normalize(v: &mut [f32]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
}

pub fn blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

#[cfg(test)]
pub mod testing {
    //! A deterministic embedder for tests: words that belong to one concept share a dimension, so "pipe buffer
    //! deadlock" and "subprocess hang" are close although they share no word.
    use super::*;

    pub struct ConceptEmbedder {
        concepts: Vec<Vec<&'static str>>,
    }

    impl ConceptEmbedder {
        pub fn new(concepts: &[&[&'static str]]) -> ConceptEmbedder {
            ConceptEmbedder { concepts: concepts.iter().map(|c| c.to_vec()).collect() }
        }
        fn vector(&self, text: &str) -> Vec<f32> {
            let dim = self.concepts.len() + 1;
            let mut v = vec![0.0f32; dim];
            for w in text.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
                match self.concepts.iter().position(|c| c.contains(&w)) {
                    Some(i) => v[i] += 1.0,
                    None if !w.is_empty() => v[dim - 1] += 0.005,
                    None => {}
                }
            }
            normalize(&mut v);
            v
        }
    }

    impl Embedder for ConceptEmbedder {
        fn model_id(&self) -> &str {
            "test-concepts-v1"
        }
        fn dim(&self) -> usize {
            self.concepts.len() + 1
        }
        fn min_similarity(&self) -> f32 {
            0.5
        }
        fn embed_documents(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
            Ok(texts.iter().map(|t| self.vector(t)).collect())
        }
        fn embed_query(&self, text: &str) -> Result<Vec<f32>, String> {
            Ok(self.vector(text))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_short_text_is_one_window_and_a_long_one_splits_outside_fences() {
        assert_eq!(windows("short", 100, 4), vec!["short".to_string()]);
        let long = format!("intro\n\n{}\n```\n{}\n```\n\n{}", "para line\n\n".repeat(60), "code line\n\n".repeat(60), "tail\n\n".repeat(30));
        let w = windows(&long, 400, 64);
        assert!(w.len() > 3);
        assert!(w.iter().all(|p| p.matches("```").count() % 2 == 0), "no fence is split across windows");
        assert_eq!(windows(&long, 400, 2).len(), 2, "the number of windows is capped");
        // One enormous line is cut, never carried whole, and never in the middle of a character.
        let wide = "é".repeat(1000);
        assert!(windows(&wide, 300, 16).iter().all(|p| p.len() <= 301));
    }

    fn concept() -> Arc<dyn Embedder> {
        Arc::new(testing::ConceptEmbedder::new(&[&["tide"]]))
    }

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// A model installed after the process started is used at once ("none installed" is never cached), a loaded model is kept,
    /// and a failed load stores nothing: the next call loads again.
    #[test]
    fn a_model_that_appears_after_start_is_used_and_an_error_is_never_cached() {
        let home = tempfile::tempdir().unwrap();
        let model = home.path().join(HOME_MODEL);
        let loads = std::cell::Cell::new(0);
        let parse = |b: &[u8]| {
            loads.set(loads.get() + 1);
            if b == b"broken" { Err("bad package".to_string()) } else { Ok(concept()) }
        };
        let cache: ModelCache<dyn Embedder> = ModelCache::new();
        assert!(open_cached(&cache, ModelSource::Absent, None, parse).unwrap().is_none(), "no model yet");
        assert_eq!((cache.len(), loads.get()), (0, 0), "and nothing is cached or loaded");
        write(&model, b"weights");
        let found = open_cached(&cache, ModelSource::File(model.clone()), None, parse).unwrap().expect("found on the next call");
        assert!(Arc::ptr_eq(&found, &open_cached(&cache, ModelSource::File(model.clone()), None, parse).unwrap().unwrap()));
        assert_eq!(loads.get(), 1, "loaded once, then kept");
        // A broken package is an error on every call: loaded again each time, never stored.
        let broken = home.path().join("models/broken.dlphmdl");
        write(&broken, b"broken");
        for n in 0..2 {
            assert_eq!(open_cached(&cache, ModelSource::File(broken.clone()), None, parse).err().as_deref(), Some("bad package"));
            assert_eq!(loads.get(), 2 + n);
        }
        assert_eq!(cache.len(), 1, "only the loaded model is held");
    }

    /// Two homes with different models in one process each get their own model, never the one loaded first (the 2026-12-23
    /// one-process `cargo test` failure); at most [`CACHE_ENTRIES`] stay loaded, the least recently used dropped first; a deleted
    /// file's entry goes on the next lookup.
    #[test]
    fn each_model_file_gets_its_own_model_the_cache_is_bounded_and_a_deleted_file_is_dropped() {
        let d = tempfile::tempdir().unwrap();
        let files: Vec<PathBuf> = (0..=CACHE_ENTRIES).map(|i| d.path().join(format!("h{}/{}", i, HOME_MODEL))).collect();
        for (i, f) in files.iter().enumerate() {
            write(f, format!("model {}", i).as_bytes());
        }
        let loads = std::cell::Cell::new(0);
        let parse = |_: &[u8]| {
            loads.set(loads.get() + 1);
            Ok(concept())
        };
        let open = |cache: &ModelCache<dyn Embedder>, f: &Path| open_cached(cache, ModelSource::File(f.to_path_buf()), None, parse).unwrap().unwrap();
        let cache: ModelCache<dyn Embedder> = ModelCache::new();
        let first = open(&cache, &files[0]);
        let second = open(&cache, &files[1]);
        assert!(!Arc::ptr_eq(&first, &second), "home 1 is not served home 0's model");
        for f in &files[2..CACHE_ENTRIES] {
            open(&cache, f);
        }
        assert!(Arc::ptr_eq(&first, &open(&cache, &files[0])), "file 0 is used again, so file 1 is now the least recent");
        assert_eq!((cache.len(), loads.get()), (CACHE_ENTRIES, CACHE_ENTRIES));
        open(&cache, &files[CACHE_ENTRIES]);
        assert_eq!(cache.len(), CACHE_ENTRIES, "bounded");
        assert!(Arc::ptr_eq(&first, &open(&cache, &files[0])), "the recently used one stays");
        assert!(!Arc::ptr_eq(&second, &open(&cache, &files[1])), "the least recently used one was dropped and is loaded again");
        assert_eq!(loads.get(), CACHE_ENTRIES + 2);
        // `second` is still usable: eviction dropped only the cache's Arc.
        assert_eq!(second.model_id(), "test-concepts-v1");
        std::fs::remove_file(&files[0]).unwrap();
        assert!(open_cached(&cache, ModelSource::File(files[0].clone()), None, parse).is_err(), "a deleted file is an error");
        assert_eq!(cache.len(), CACHE_ENTRIES - 1, "and its entry is gone");
    }

    /// A replacement of the same length is a new key: written to a new file and renamed over the old one with the old mtime set
    /// on it, only the inode differs; rewritten in place, the nanosecond mtime differs (set explicitly here, since two writes in
    /// one nanosecond tick cannot be told apart by any file stamp). Either way the model is loaded again.
    /// Unix only (Delphi ships on macOS and Linux): the rename case needs inode numbers.
    #[cfg(unix)]
    #[test]
    fn a_same_length_replacement_is_loaded_again() {
        let d = tempfile::tempdir().unwrap();
        let model = d.path().join("m.dlphmdl");
        write(&model, b"aaaa");
        let t0 = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        std::fs::File::options().write(true).open(&model).unwrap().set_modified(t0).unwrap();
        let loads = std::cell::Cell::new(Vec::new());
        let parse = |b: &[u8]| {
            let mut l = loads.take();
            l.push(b.to_vec());
            loads.set(l);
            Ok(concept())
        };
        let cache: ModelCache<dyn Embedder> = ModelCache::new();
        let k0 = ModelKey::of_file(&model).unwrap();
        let first = open_cached(&cache, ModelSource::File(model.clone()), None, parse).unwrap().unwrap();
        // Renamed over, same length, same mtime: another inode.
        let next = d.path().join("m.new");
        write(&next, b"bbbb");
        std::fs::File::options().write(true).open(&next).unwrap().set_modified(t0).unwrap();
        std::fs::rename(&next, &model).unwrap();
        let k1 = ModelKey::of_file(&model).unwrap();
        assert!(matches!((&k0, &k1), (ModelKey::File { ino: a, len: 4, mtime_ns: m, .. }, ModelKey::File { ino: b, len: 4, mtime_ns: n, .. }) if a != b && m == n));
        assert_ne!(k0, k1);
        let renamed = open_cached(&cache, ModelSource::File(model.clone()), None, parse).unwrap().unwrap();
        assert!(!Arc::ptr_eq(&first, &renamed));
        // Rewritten in place, same length, one nanosecond later: same inode, another mtime.
        let f = std::fs::File::options().write(true).open(&model).unwrap();
        std::io::Write::write_all(&mut &f, b"cccc").unwrap();
        f.set_modified(t0 + Duration::from_nanos(1)).unwrap();
        drop(f);
        assert_ne!(k1, ModelKey::of_file(&model).unwrap());
        let rewritten = open_cached(&cache, ModelSource::File(model.clone()), None, parse).unwrap().unwrap();
        assert!(!Arc::ptr_eq(&renamed, &rewritten));
        assert_eq!(loads.take(), vec![b"aaaa".to_vec(), b"bbbb".to_vec(), b"cccc".to_vec()], "each load read the file its key named");
        assert_eq!(cache.len(), 1, "older states of the same file (earlier mtimes) are dropped");
        // A key taken before a change never gets the changed bytes.
        write(&model, b"dddd");
        assert!(matches!(read_snapshot(&k1), Err(LoadError::Changed)));
    }

    /// A load that stalls holds up only its own key: a warm hit on another key returns at once.
    #[test]
    fn a_stalled_load_never_holds_up_a_warm_hit_on_another_key() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a.dlphmdl"), d.path().join("b.dlphmdl"));
        write(&a, b"model a");
        write(&b, b"model b");
        let (ka, kb) = (ModelKey::of_file(&a).unwrap(), ModelKey::of_file(&b).unwrap());
        let cache: ModelCache<dyn Embedder> = ModelCache::new();
        let warm = cache.get(&kb, || Ok(concept())).ok().unwrap();
        let (started_tx, started) = std::sync::mpsc::channel();
        let (release, release_rx) = std::sync::mpsc::channel::<()>();
        // `release` moves into the scope, so a failed assertion drops it and the stalled thread wakes instead of hanging the run.
        std::thread::scope(|s| {
            let release = release;
            let cache = &cache;
            let ka = &ka;
            let stalled = s.spawn(move || {
                cache.get(ka, || {
                    started_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                    Ok(concept())
                })
            });
            started.recv().unwrap();
            let at = Instant::now();
            let hit = cache.get(&kb, || panic!("b is warm")).ok().unwrap();
            assert!(Arc::ptr_eq(&warm, &hit) && at.elapsed() < Duration::from_secs(1), "the warm hit did not wait for a's load");
            release.send(()).unwrap();
            assert!(stalled.join().unwrap().is_ok());
        });
        assert_eq!(cache.len(), 2);
    }

    /// An entry in use is never evicted: while A's load stalls, four other keys are loaded (A, least recently used, would be the
    /// one evicted if it were idle), and a second request for A waits for the first load instead of starting its own.
    #[test]
    fn an_entry_whose_load_is_in_flight_is_never_evicted() {
        let d = tempfile::tempdir().unwrap();
        let keys: Vec<ModelKey> = (0..=CACHE_ENTRIES)
            .map(|i| {
                let f = d.path().join(format!("m{}.dlphmdl", i));
                write(&f, format!("model {}", i).as_bytes());
                ModelKey::of_file(&f).unwrap()
            })
            .collect();
        let cache: ModelCache<dyn Embedder> = ModelCache::new();
        let loads_of_a = std::sync::atomic::AtomicUsize::new(0);
        let (started_tx, started) = std::sync::mpsc::channel();
        let (release, release_rx) = std::sync::mpsc::channel::<()>();
        // `release` moves into the scope, so a failed assertion drops it and the stalled thread wakes instead of hanging the run.
        std::thread::scope(|s| {
            let release = release;
            let (cache, a, loads_of_a, keys) = (&cache, &keys[0], &loads_of_a, &keys);
            let first = s.spawn(move || {
                cache.get(a, || {
                    loads_of_a.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                    Ok(concept())
                })
            });
            started.recv().unwrap();
            for k in &keys[1..] {
                assert!(cache.get(k, || Ok(concept())).is_ok());
            }
            // A was the least recently used, so without the in-use rule the fourth insert would have evicted it.
            assert!(cache.len() == CACHE_ENTRIES && cache.holds(a) && !cache.holds(&keys[1]), "an idle entry went instead of A");
            let second = s.spawn(move || {
                cache.get(a, || {
                    loads_of_a.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Ok(concept())
                })
            });
            release.send(()).unwrap();
            let (x, y) = (first.join().unwrap().ok().unwrap(), second.join().unwrap().ok().unwrap());
            assert!(Arc::ptr_eq(&x, &y), "the second request got the first load's model");
        });
        assert_eq!(loads_of_a.load(std::sync::atomic::Ordering::SeqCst), 1, "only one load of A ran");
        // Idle again, the next insert brings the cache back to its bound.
        let extra = d.path().join("extra.dlphmdl");
        write(&extra, b"extra");
        assert!(cache.get(&ModelKey::of_file(&extra).unwrap(), || Ok(concept())).is_ok());
        assert_eq!(cache.len(), CACHE_ENTRIES);
    }

    #[test]
    fn vectors_are_normalized_and_serialized_little_endian() {
        let mut v = vec![3.0, 4.0];
        normalize(&mut v);
        assert!((v[0] - 0.6).abs() < 1e-6 && (v[1] - 0.8).abs() < 1e-6);
        assert_eq!(blob(&[1.0]), 1.0f32.to_le_bytes().to_vec());
    }
}
