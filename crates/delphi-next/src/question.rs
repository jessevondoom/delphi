//! A question to the operator (REV-7): lines under an entry of `open.md` that say what is asked, why, and two to four answers, and
//! below them the answers the operator gave. The entry's request is the question's title.
//!
//! ```text
//! - O-4 (2026-12-27): The first quay | stands: asked (since 2026-12-27)
//!   - question: Which quay do we survey first?
//!   - why: The boat is ours for one day.
//!   - answer 1: The north quay
//!     means: It is open all week.
//!   - answer 2: The south quay
//!     means: It needs a permit.
//!   - recommended: 1
//!   - page: https://example.org/quays
//!   - given 1 (2026-12-27T14:03:22.123Z) [0123456789]: answer 2, The south quay
//!       > the operator's own words, each line with its sign
//! ```
//!
//! A value is one line, so nothing in it can be taken for another line of the list; own words may be many and carry a `>` each.

use crate::images::{ImageRef, ResolvedImage};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) label: String,
    pub(crate) hash: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Receipt {
    pub(crate) received_at: Option<String>,
    pub(crate) received_by: Option<String>,
    pub(crate) acted_on: Option<String>,
    pub(crate) outcome: Option<String>,
    pub(crate) proof: Option<String>,
}

impl Receipt {
    pub(crate) fn is_empty(&self) -> bool {
        self.received_at.is_none()
            && self.received_by.is_none()
            && self.acted_on.is_none()
            && self.outcome.is_none()
            && self.proof.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Given {
    pub(crate) n: u64,
    pub(crate) time: String,
    pub(crate) hash: String,
    pub(crate) pick: Option<usize>,
    pub(crate) words: String,
    pub(crate) receipt: Receipt,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Question {
    pub(crate) title: String,
    pub(crate) question: String,
    pub(crate) why: String,
    /// Optional structured kind, e.g. `"ready"` for `Ready for you` entries (REV-7).
    pub(crate) kind: Option<String>,
    /// Targets bound by label and commit/version hash for `kind: "ready"` entries (REV-7).
    pub(crate) targets: Vec<Target>,
    /// What each answer says and what it means.
    pub(crate) answers: Vec<(String, String)>,
    pub(crate) suggest: Option<usize>,
    pub(crate) page: Option<String>,
    /// Optional top-level visual choices (REV-7), stored as metadata with `sha256` (never raw base64).
    pub(crate) images: Vec<ImageRef>,
    pub(crate) given: Vec<Given>,
}

/// The two canonical answers for `kind: "ready"` entries (REV-7).
pub(crate) const READY_ANSWERS: [(&str, &str); 2] = [
    ("Approve once checks pass", "Records your preference — lands nothing; the agent still needs a yes under GOV-2 or GOV-3."),
    ("Later", "Keep this waiting without recording an approval preference."),
];

/// An answer the operator gave to one question, on its way into the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reply {
    pub(crate) id: String,
    pub(crate) hash: String,
    pub(crate) time: String,
    pub(crate) pick: Option<usize>,
    pub(crate) words: String,
}

/// `2026-12-27T14:03:22.123Z`, the form a browser gives, so that times compare as text.
pub(crate) fn is_time(s: &str) -> bool {
    s.len() == 24 && s.is_ascii() && crate::decisions::is_real_date(&s[..10]) && s[10..].bytes().zip(b"T00:00:00.000Z").all(|(b, form)| if *form == b'0' { b.is_ascii_digit() } else { b == *form })
}

pub(crate) fn now() -> String {
    let at = std::time::SystemTime::now();
    let ms = at.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) % 86_400_000;
    format!("{}T{:02}:{:02}:{:02}.{:03}Z", crate::status::format_date(at), ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

fn given(line: &str) -> Option<Given> {
    let (n, rest) = line.strip_prefix("given ")?.split_once(" (")?;
    let (time, rest) = rest.split_once(") [")?;
    let (hash, what) = rest.split_once("]: ")?;
    let pick = match what.strip_prefix("answer ") {
        Some(p) => Some(p.split(',').next()?.trim().parse().ok()?),
        None => (what == "own words").then_some(None)?,
    };
    Some(Given { n: n.parse().ok()?, time: Some(time).filter(|t| is_time(t))?.into(), hash: hash.into(), pick, words: String::new(), receipt: Receipt::default() })
}

fn target(value: &str) -> Option<Target> {
    let (label, rest) = value.rsplit_once(" [")?;
    let hash = rest.strip_suffix(']')?.trim();
    let label = label.trim();
    if label.is_empty() || hash.is_empty() {
        return None;
    }
    Some(Target { label: label.into(), hash: hash.into() })
}

impl Question {
    /// Whether this answer is a `Later` pick on a `kind: "ready"` entry, which keeps it in `waiting` (REV-7).
    pub(crate) fn is_later_pick(&self, pick: Option<usize>) -> bool {
        self.kind.as_deref() == Some("ready")
            && pick
                .and_then(|p| self.answers.get(p.checked_sub(1)?))
                .is_some_and(|(say, _)| say.eq_ignore_ascii_case("later"))
    }

    /// The question under an entry, or `None` when it holds none that can be answered.
    pub(crate) fn of(title: &str, more: &[String]) -> Option<Question> {
        let mut q = Question { title: title.into(), ..Default::default() };
        let mut in_given = false;
        let mut in_image = false;
        for raw in more {
            let line = raw.trim();
            if let (Some(words), Some(last)) = (raw.trim_start().strip_prefix('>'), q.given.last_mut()) {
                last.words.push_str(words.strip_prefix(' ').unwrap_or(words));
                last.words.push('\n');
                continue;
            }
            let line = line.strip_prefix("- ").unwrap_or(line).trim_start();
            if let Some(g) = given(line) {
                q.given.push(g);
                in_given = true;
                in_image = false;
                continue;
            }
            let Some((key, value)) = line.split_once(':').map(|(k, v)| (k.trim(), v.trim())) else { continue };
            if in_given {
                if let Some(last) = q.given.last_mut() {
                    let opt = (!value.is_empty()).then(|| value.into());
                    match key {
                        "received_at" => { last.receipt.received_at = opt; continue; }
                        "received_by" => { last.receipt.received_by = opt; continue; }
                        "acted_on" => { last.receipt.acted_on = opt; continue; }
                        "outcome" => { last.receipt.outcome = opt; continue; }
                        "proof" => { last.receipt.proof = opt; continue; }
                        _ => {}
                    }
                }
            }
            if in_image {
                if let Some(last) = q.images.last_mut() {
                    match key {
                        "alt" => { last.alt = value.into(); continue; }
                        "variant" => { last.variant = (!value.is_empty()).then(|| value.into()); continue; }
                        "sha256" => { last.sha256 = value.into(); continue; }
                        _ => {}
                    }
                }
            }
            in_given = false;
            in_image = false;
            match key {
                "kind" => q.kind = Some(value.into()).filter(|v: &String| !v.is_empty()),
                "question" => q.question = value.into(),
                "why" => q.why = value.into(),
                "recommended" => q.suggest = value.parse().ok(),
                "page" => q.page = Some(value.into()).filter(|v: &String| !v.is_empty()),
                "means" => q.answers.last_mut()?.1 = value.into(),
                _ if key.strip_prefix("image ").and_then(|n| n.parse().ok()) == Some(q.images.len() + 1) => {
                    q.images.push(ImageRef {
                        path: value.into(),
                        alt: String::new(),
                        variant: None,
                        sha256: crate::images::MISSING_SHA256.into(),
                    });
                    in_image = true;
                }
                _ if key.strip_prefix("target ").and_then(|n| n.parse().ok()) == Some(q.targets.len() + 1) => {
                    q.targets.push(target(value)?);
                }
                _ if key.strip_prefix("answer ").and_then(|n| n.parse().ok()) == Some(q.answers.len() + 1) => q.answers.push((value.into(), String::new())),
                _ => {}
            }
        }
        for g in &mut q.given {
            g.words.pop();
        }
        q.fault().is_none().then_some(q)
    }

    /// What is missing or does not fit.
    fn fault(&self) -> Option<String> {
        for (name, value) in [("title", &self.title), ("question", &self.question), ("why", &self.why)] {
            if value.is_empty() {
                return Some(format!("has no `{name}`"));
            }
        }
        match self.kind.as_deref() {
            Some("ready") => {
                if self.targets.is_empty() {
                    return Some("needs at least one `target` with `label` and `hash`".into());
                }
                if let Some(n) = self.targets.iter().position(|t| t.label.is_empty() || t.hash.is_empty()) {
                    return Some(format!("needs `label` and `hash` for target {}", n + 1));
                }
                for (i, t) in self.targets.iter().enumerate() {
                    if self.targets[..i].iter().any(|prev| prev.label == t.label) {
                        return Some(format!("has duplicate target label `{}`", t.label));
                    }
                }
                let expected: Vec<(String, String)> = READY_ANSWERS.iter().map(|(s, m)| ((*s).into(), (*m).into())).collect();
                if self.answers != expected {
                    return Some("must use the standard `Approve once checks pass` and `Later` answers (custom `answers` are not allowed for `kind: \"ready\"`)".into());
                }
            }
            Some(other) => return Some(format!("has unknown `kind` `{other}`")),
            None => {
                if !self.targets.is_empty() {
                    return Some("has `targets` without `kind: \"ready\"`".into());
                }
            }
        }
        if !(2..=4).contains(&self.answers.len()) {
            return Some(format!("needs two to four `answers`, not {}", self.answers.len()));
        }
        if let Some(n) = self.answers.iter().position(|(say, means)| say.is_empty() || means.is_empty()) {
            return Some(format!("needs `say` and `means` for answer {}", n + 1));
        }
        for (i, img) in self.images.iter().enumerate() {
            if img.path.trim().is_empty() {
                return Some(format!("needs non-empty `path` for image {}", i + 1));
            }
            if img.alt.trim().is_empty() {
                return Some(format!("needs non-empty `alt` for image {}", i + 1));
            }
            if let Some(v) = img.variant.as_deref() {
                if v != "light" && v != "dark" {
                    return Some(format!("has invalid `variant` `{v}` for image {} (must be \"light\" or \"dark\")", i + 1));
                }
            }
        }
        self.suggest.filter(|n| !(1..=self.answers.len()).contains(n)).map(|n| format!("recommends answer {n}, which is not there"))
    }

    fn hash_with_img_tuples(&self, img_tuples: Option<Vec<Value>>) -> String {
        let data = match (self.kind.is_none() && self.targets.is_empty(), img_tuples) {
            (true, None) => json!([self.title, self.question, self.why, self.answers, self.suggest, self.page]),
            (false, None) => {
                let targets: Vec<[&str; 2]> = self.targets.iter().map(|t| [t.label.as_str(), t.hash.as_str()]).collect();
                json!([self.title, self.question, self.why, self.answers, self.suggest, self.page, self.kind, targets])
            }
            (_, Some(imgs)) => {
                let targets: Vec<[&str; 2]> = self.targets.iter().map(|t| [t.label.as_str(), t.hash.as_str()]).collect();
                json!([self.title, self.question, self.why, self.answers, self.suggest, self.page, self.kind, targets, imgs])
            }
        };
        crate::library::sha256_hex(data.to_string().as_bytes())[..10].into()
    }

    /// Of everything the question says: an answer holds for these words (and images) only.
    pub(crate) fn hash(&self) -> String {
        if self.images.is_empty() {
            return self.hash_with_img_tuples(None);
        }
        let imgs = self
            .images
            .iter()
            .map(|i| json!({"path": i.path, "alt": i.alt, "variant": i.variant, "sha256": i.sha256}))
            .collect();
        self.hash_with_img_tuples(Some(imgs))
    }

    /// Effective hash using live-resolved image digests (`"missing"` when missing/invalid at render, REV-7).
    pub(crate) fn hash_with_resolved(&self, resolved: &[ResolvedImage]) -> String {
        if self.images.is_empty() && resolved.is_empty() {
            return self.hash_with_img_tuples(None);
        }
        let imgs = resolved
            .iter()
            .map(|i| json!({"path": i.path, "alt": i.alt, "variant": i.variant, "sha256": i.sha256}))
            .collect();
        self.hash_with_img_tuples(Some(imgs))
    }

    /// The answer entered last.
    pub(crate) fn last(&self) -> Option<&Given> {
        self.given.iter().max_by(|a, b| (&a.time, a.n).cmp(&(&b.time, b.n)))
    }

    /// The answer that holds for a specific effective hash.
    pub(crate) fn holds_for(&self, current_hash: &str) -> Option<&Given> {
        self.last().filter(|g| g.hash == current_hash)
    }

    pub(crate) fn lapsed_for(&self, current_hash: &str) -> bool {
        !self.given.is_empty() && self.holds_for(current_hash).is_none()
    }

    /// The answer that holds: the last one, while the question says what it said.
    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn holds(&self) -> Option<&Given> {
        self.holds_for(&self.hash())
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn lapsed(&self) -> bool {
        self.lapsed_for(&self.hash())
    }

    /// Its lines in the list, without the answers given.
    pub(crate) fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        out.extend(self.kind.as_ref().map(|k| format!("  - kind: {k}")));
        out.push(format!("  - question: {}", self.question));
        out.push(format!("  - why: {}", self.why));
        for (n, t) in self.targets.iter().enumerate() {
            out.push(format!("  - target {}: {} [{}]", n + 1, t.label, t.hash));
        }
        for (n, (say, means)) in self.answers.iter().enumerate() {
            out.extend([format!("  - answer {}: {say}", n + 1), format!("    means: {means}")]);
        }
        for (n, img) in self.images.iter().enumerate() {
            out.push(format!("  - image {}: {}", n + 1, img.path));
            out.push(format!("    alt: {}", img.alt));
            if let Some(v) = &img.variant {
                out.push(format!("    variant: {v}"));
            }
            out.push(format!("    sha256: {}", img.sha256));
        }
        out.extend(self.suggest.map(|n| format!("  - recommended: {n}")));
        out.extend(self.page.as_ref().map(|p| format!("  - page: {p}")));
        out
    }

    /// Whether this answer can be filed against `current_hash`; `Ok(false)` when it is there already.
    pub(crate) fn takes_for(&self, r: &Reply, current_hash: &str) -> Result<bool, String> {
        if r.hash != current_hash {
            return Err("has changed since".into());
        }
        if r.pick.is_some_and(|n| !(1..=self.answers.len()).contains(&n)) {
            return Err(format!("has {} answers and no other", self.answers.len()));
        }
        if r.pick.is_none() && r.words.trim().is_empty() {
            return Err("gets neither a pick nor words".into());
        }
        match self.last() {
            Some(g) if g.time > r.time => Err("already has an answer entered later".into()),
            Some(g) if (&g.time, &g.hash, g.pick, &g.words) == (&r.time, &r.hash, r.pick, &r.words) => Ok(false),
            _ => Ok(true),
        }
    }

    /// The lines an answer adds under the entry.
    pub(crate) fn given_lines(&self, r: &Reply) -> Vec<String> {
        let n = self.given.iter().map(|g| g.n).max().unwrap_or(0) + 1;
        let what = r.pick.map_or("own words".into(), |p| format!("answer {p}, {}", self.answers[p - 1].0));
        let head = format!("  - given {n} ({}) [{}]: {what}", r.time, r.hash);
        std::iter::once(head).chain(r.words.lines_or_none().map(|l| format!("      > {l}"))).collect()
    }

    pub(crate) fn json(&self) -> Value {
        self.json_with_hash_and_images(&self.hash(), None)
    }

    pub(crate) fn json_with_hash_and_images(&self, current_hash: &str, resolved_images: Option<&[ResolvedImage]>) -> Value {
        let mut obj = json!({
            "title": self.title, "question": self.question, "why": self.why,
            "answers": self.answers.iter().map(|(say, means)| json!({"say": say, "means": means})).collect::<Vec<_>>(),
            "we_suggest": self.suggest, "page": self.page,
            "hash": current_hash, "lapsed": self.lapsed_for(current_hash),
            "given": self.holds_for(current_hash).map(given_json),
        });
        if let Some(k) = &self.kind {
            obj.as_object_mut().unwrap().insert("kind".into(), json!(k));
        }
        if !self.targets.is_empty() {
            obj.as_object_mut().unwrap().insert(
                "targets".into(),
                json!(self.targets.iter().map(|t| json!({"label": t.label, "hash": t.hash})).collect::<Vec<_>>()),
            );
        }
        if let Some(resolved) = resolved_images {
            if !resolved.is_empty() {
                obj.as_object_mut().unwrap().insert(
                    "images".into(),
                    json!(resolved.iter().map(ResolvedImage::json).collect::<Vec<_>>()),
                );
            }
        } else if !self.images.is_empty() {
            obj.as_object_mut().unwrap().insert(
                "images".into(),
                json!(self.images.iter().map(|i| json!({"path": i.path, "alt": i.alt, "variant": i.variant, "sha256": i.sha256})).collect::<Vec<_>>()),
            );
        }
        obj
    }
}

pub(crate) fn given_json(g: &Given) -> Value {
    let mut gobj = json!({"n": g.n, "time": g.time, "pick": g.pick, "words": g.words});
    if !g.receipt.is_empty() {
        let m = gobj.as_object_mut().unwrap();
        if let Some(v) = &g.receipt.received_at { m.insert("received_at".into(), json!(v)); }
        if let Some(v) = &g.receipt.received_by { m.insert("received_by".into(), json!(v)); }
        if let Some(v) = &g.receipt.acted_on { m.insert("acted_on".into(), json!(v)); }
        if let Some(v) = &g.receipt.outcome { m.insert("outcome".into(), json!(v)); }
        if let Some(v) = &g.receipt.proof { m.insert("proof".into(), json!(v)); }
    }
    gobj
}

/// Where the given answers stand among the lines under an entry: the number of each, and its first and last line, the operator's words with it.
pub(crate) fn answered(more: &[String]) -> Vec<(u64, usize, usize)> {
    const RECEIPT_KEYS: [&str; 5] = ["received_at:", "received_by:", "acted_on:", "outcome:", "proof:"];
    let (mut out, mut inside): (Vec<(u64, usize, usize)>, bool) = (Vec::new(), false);
    for (i, line) in more.iter().enumerate() {
        let line = line.trim();
        if line.starts_with('>') {
            out.last_mut().filter(|_| inside).into_iter().for_each(|g| g.2 = i);
            continue;
        }
        if inside && RECEIPT_KEYS.iter().any(|k| line.starts_with(k)) {
            out.last_mut().into_iter().for_each(|g| g.2 = i);
            continue;
        }
        let g = given(line.strip_prefix("- ").unwrap_or(line).trim_start());
        inside = g.is_some();
        out.extend(g.map(|g| (g.n, i, i)));
    }
    out
}

trait Lines {
    fn lines_or_none(&self) -> impl Iterator<Item = &str>;
}

impl Lines for String {
    /// Every line, empty ones too; none for a text without words.
    fn lines_or_none(&self) -> impl Iterator<Item = &str> {
        self.split('\n').take(if self.is_empty() { 0 } else { usize::MAX })
    }
}

/// Where a question's page is opened: a web address as it stands, or a file inside the project's folder as an address.
/// Refuses `data:`/`javascript:` and `.svg` targets (REV-7).
pub(crate) fn link(page: &str, project: &Path) -> Option<String> {
    let page = page.trim();
    if page.is_empty() || crate::images::is_svg_path(page) {
        return None;
    }
    let lower = page.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return (!page.chars().any(|c| c.is_whitespace() || c.is_control())).then(|| page.into());
    }
    let (project, file) = (project.canonicalize().ok()?, project.join(page).canonicalize().ok()?);
    if !file.is_file() || !file.starts_with(&project) || crate::images::is_svg_path(&file.to_string_lossy()) {
        return None;
    }
    crate::images::file_uri(&file)
}

/// The questions of an `--ask` file and the day each was asked, or everything that is missing or does not fit.
pub(crate) fn asked(text: &str, project: &Path, reviews_root: Option<&Path>, existing_image_bytes: usize, today: &str) -> Result<Vec<(Question, String)>, String> {
    const KEYS: [&str; 10] = ["title", "question", "why", "answers", "we_suggest", "open", "asked", "kind", "targets", "images"];
    const IMAGE_KEYS: [&str; 3] = ["path", "alt", "variant"];
    let list: Value = serde_json::from_str(text).map_err(|e| format!("it is no JSON that can be read: {e}"))?;
    let list = list.as_array().filter(|l| !l.is_empty()).ok_or("it holds no list of questions")?;
    let (mut out, mut faults) = (Vec::new(), Vec::new());
    let mut total_image_bytes = existing_image_bytes;
    for (n, v) in list.iter().enumerate() {
        let one = |v: &Value| v.as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ").replace(char::is_control, "");
        let kind = v["kind"].as_str().map(|k| one(&Value::String(k.to_string())));
        let targets: Vec<Target> = v["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| Target { label: one(&t["label"]), hash: one(&t["hash"]) })
            .collect();
        let answers: Vec<(String, String)> = if kind.as_deref() == Some("ready") && v["answers"].is_null() {
            READY_ANSWERS.iter().map(|(s, m)| ((*s).into(), (*m).into())).collect()
        } else {
            v["answers"].as_array().into_iter().flatten().map(|a| (one(&a["say"]), one(&a["means"]))).collect()
        };
        let mut images = Vec::new();
        let mut image_fault: Option<String> = None;
        if !v["images"].is_null() {
            match v["images"].as_array() {
                None => image_fault = Some(format!("has {} as `images`, which must be a list of `{{path, alt, variant?}}` objects", v["images"])),
                Some(arr) => {
                    for (i, iv) in arr.iter().enumerate() {
                        let Some(obj) = iv.as_object() else {
                            image_fault = Some(format!("has non-object entry at `images[{i}]`"));
                            break;
                        };
                        if let Some(k) = obj.keys().find(|k| !IMAGE_KEYS.contains(&k.as_str())) {
                            image_fault = Some(format!("has unknown key `{k}` in `images[{i}]` (allowed: path, alt, variant)"));
                            break;
                        }
                        let Some(raw_path) = obj.get("path").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
                            image_fault = Some(format!("needs non-empty string `path` in `images[{i}]`"));
                            break;
                        };
                        let alt = obj.get("alt").and_then(Value::as_str).map(|s| one(&Value::String(s.to_string()))).unwrap_or_default();
                        if alt.is_empty() {
                            image_fault = Some(format!("needs non-empty string `alt` in `images[{i}]`"));
                            break;
                        }
                        let variant = match obj.get("variant") {
                            None | Some(Value::Null) => None,
                            Some(Value::String(s)) => {
                                let trimmed = s.trim();
                                if trimmed == "light" || trimmed == "dark" {
                                    Some(trimmed.to_string())
                                } else {
                                    image_fault = Some(format!("has invalid `variant` `{trimmed}` in `images[{i}]` (must be \"light\" or \"dark\")"));
                                    break;
                                }
                            }
                            Some(other) => {
                                image_fault = Some(format!("has invalid `variant` {other} in `images[{i}]` (must be \"light\" or \"dark\")"));
                                break;
                            }
                        };
                        let candidate = ImageRef {
                            path: raw_path.to_string(),
                            alt,
                            variant,
                            sha256: crate::images::MISSING_SHA256.into(),
                        };
                        match crate::images::validate_and_read(&candidate, project, reviews_root, total_image_bytes, false) {
                            Ok(resolved) => {
                                total_image_bytes = total_image_bytes.saturating_add(resolved.byte_len);
                                images.push(ImageRef {
                                    path: candidate.path,
                                    alt: candidate.alt,
                                    variant: candidate.variant,
                                    sha256: resolved.sha256,
                                });
                            }
                            Err(why) => {
                                image_fault = Some(format!("has invalid image `images[{i}]` ({raw_path}): {why}"));
                                break;
                            }
                        }
                    }
                }
            }
        }
        let q = Question {
            title: one(&v["title"]),
            question: one(&v["question"]),
            why: one(&v["why"]),
            kind,
            targets,
            answers,
            suggest: v["we_suggest"].as_u64().map(|n| usize::try_from(n).unwrap_or(usize::MAX)),
            page: v["open"].as_str().map(|p| p.trim().to_string()),
            images,
            given: Vec::new(),
        };
        let day = v["asked"].as_str().unwrap_or(today);
        let unknown = v.as_object().into_iter().flatten().map(|(k, _)| k.as_str()).find(|k| !KEYS.contains(k));
        let fault = unknown.map(|k| format!("has `{k}`, which is none of {}", KEYS.join(", "))).or_else(|| {
            if !v["kind"].is_null() && !v["kind"].is_string() {
                return Some(format!("has {} as `kind`, which must be text", v["kind"]));
            }
            if !v["targets"].is_null() && !v["targets"].is_array() {
                return Some(format!("has {} as `targets`, which must be a list of `{{label, hash}}` objects", v["targets"]));
            }
            None
        }).or(image_fault).or_else(|| q.fault()).or_else(|| {
            let odd = |key: &str, why: &str| Some(format!("has {} as `{key}`, {why}", v[key]));
            if !v["we_suggest"].is_null() && q.suggest.is_none() {
                return odd("we_suggest", "which is not the number of an answer");
            }
            if !v["asked"].is_null() && !(v["asked"].is_string() && crate::decisions::is_real_date(day) && day <= today) {
                return odd("asked", "which is no day up to today, as YYYY-MM-DD");
            }
            if !v["open"].is_null() && q.page.as_deref().is_none_or(|p| p.chars().any(char::is_control) || link(p, project).is_none()) {
                return odd("open", "which is neither an http or https address nor a non-SVG file inside the project's folder");
            }
            None
        });
        match fault {
            Some(f) => faults.push(format!("question {} ({}) {f}", n + 1, if q.title.is_empty() { "no title" } else { &q.title })),
            None => out.push((q, day.to_string())),
        }
    }
    if faults.is_empty() { Ok(out) } else { Err(faults.join("; ")) }
}

/// The line a text from the Decisions page opens with.
pub(crate) const OPENING: &str = "Decisions, answered on the operator dashboard";

/// The answers in a text the Decisions page gave, copied or submitted; the project it names must be this one.
pub(crate) fn replies(text: &str, project: &str) -> Result<Vec<Reply>, String> {
    let text = text.replace("\r\n", "\n");
    let mut lines = text.split('\n').skip_while(|l| l.trim_end() != OPENING).skip(1);
    if !lines.next().is_some_and(|l| l.trim_end().starts_with("Project: ") && l.trim_end().ends_with(&format!(" ({project})"))) {
        return Err("the text is from the Decisions page of another project".into());
    }
    let mut out: Vec<Reply> = Vec::new();
    for line in lines.filter(|l| !l.trim().is_empty()) {
        if let (Some(words), Some(r)) = (line.strip_prefix('>'), out.last_mut()) {
            r.words.push_str(words.strip_prefix(' ').unwrap_or(words));
            r.words.push('\n');
            continue;
        }
        let read = || {
            let (id, rest) = line.trim_end().split_once(" [")?;
            let (hash, rest) = rest.split_once("] ")?;
            let (time, what) = rest.split_once(' ')?;
            let pick = if what == "own words" { None } else { Some(what.strip_prefix("answer ")?.parse().ok()?) };
            is_time(time).then(|| Reply { id: id.into(), hash: hash.into(), time: time.into(), pick, words: String::new() })
        };
        let r = read().ok_or_else(|| format!("a line of the text cannot be read: {:?}", crate::status::cut(line, 80)))?;
        if out.iter().any(|o| o.id == r.id) {
            return Err(format!("{} is answered twice in the text", r.id));
        }
        out.push(r);
    }
    for r in &mut out {
        r.words = r.words.trim_matches('\n').to_string();
    }
    if out.is_empty() { Err("the text holds no answer".into()) } else { Ok(out) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rev_7_answered_keeps_inside_across_receipt_lines_before_quote() {
        let more = vec![
            "  - given 1 (2026-12-29T16:00:00.000Z) [0123456789]: answer 1, Approve once checks pass".into(),
            "    received_at: 2026-12-29T16:00:00.000Z".into(),
            "    received_by: claude-code session".into(),
            "    acted_on: yes".into(),
            "    outcome: queued".into(),
            "    proof: commit 1c9f3b91".into(),
            "      > operator note after receipt".into(),
        ];
        assert_eq!(answered(&more), vec![(1, 0, 6)]);
    }
}
