//! The overlap check of `specs/126` §15 rule 7 as amended by A3 (§16, AC-A3-1): a generic write grant that overlaps a governed glob is
//! found here and must be a reviewed row (`gate_tests.rs`), because the guard, not disjointness, keeps a general write tool off a
//! governed path.
//!
//! Overlap is decided from the structure of the two globs, under the runtime matcher's own rules (`pathguard::glob_match`: `*` and
//! `?` inside one segment, `**` for any run of whole segments, case folded), by a search over pairs of positions. The search is
//! exact: two globs overlap if and only if some path matches both, and the search returns such a path. It samples nothing, so an
//! intersection at a depth nobody thought of is found. A grant that cannot be read as a glob is rejected, not passed.

use delphi_core::pathguard::{glob_match, GOVERNED_GLOBS};
use std::collections::HashMap;

/// A role's manifest `write` glob that overlaps a governed glob, and which one, with a path both match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overlap {
    pub grant: String,
    pub governed: String,
    /// The bytes of a path the grant and the governed glob both match (empty for a grant that is not a glob at all).
    pub witness: Vec<u8>,
    /// The witness is UTF-8 and the runtime matcher accepts it for both globs. An overlap that is not confirmed still fails the
    /// check: the search found it, and the code cannot prove the two globs disjoint.
    pub confirmed: bool,
}

/// Two segment patterns matched together: a non-empty string both match, or `None`. `took` says a character is already consumed.
struct Seg<'a> {
    a: &'a [u8],
    b: &'a [u8],
    memo: HashMap<(usize, usize, bool), Option<Vec<u8>>>,
}

impl Seg<'_> {
    fn go(&mut self, i: usize, j: usize, took: bool) -> Option<Vec<u8>> {
        if let Some(r) = self.memo.get(&(i, j, took)) {
            return r.clone();
        }
        let r = self.step(i, j, took);
        self.memo.insert((i, j, took), r.clone());
        r
    }

    /// `c` consumed, then the rest from `(i, j)`.
    fn eat(&mut self, c: u8, i: usize, j: usize) -> Option<Vec<u8>> {
        self.go(i, j, true).map(|mut rest| {
            rest.insert(0, if c == b'?' { b'x' } else { c });
            rest
        })
    }

    fn step(&mut self, i: usize, j: usize, took: bool) -> Option<Vec<u8>> {
        let (x, y) = (self.a.get(i).copied(), self.b.get(j).copied());
        match (x, y) {
            (None, None) => took.then(Vec::new),
            (Some(b'*'), Some(b'*')) => self.go(i + 1, j, took).or_else(|| self.go(i, j + 1, took)).or_else(|| if took { None } else { self.eat(b'x', i, j) }),
            (Some(b'*'), None) => self.go(i + 1, j, took),
            (None, Some(b'*')) => self.go(i, j + 1, took),
            (Some(b'*'), Some(c)) => self.go(i + 1, j, took).or_else(|| self.eat(c, i, j + 1)),
            (Some(c), Some(b'*')) => self.go(i, j + 1, took).or_else(|| self.eat(c, i + 1, j)),
            (Some(p), Some(q)) if p == q || p == b'?' || q == b'?' => self.eat(if p == b'?' { q } else { p }, i + 1, j + 1),
            _ => None,
        }
    }
}

fn seg_witness(a: &str, b: &str) -> Option<Vec<u8>> {
    Seg { a: a.as_bytes(), b: b.as_bytes(), memo: HashMap::new() }.go(0, 0, false)
}

/// The path-level search: `g[i..]` against `p[j..]`, returning the segments of a path both match.
struct Paths<'a> {
    g: &'a [&'a str],
    p: &'a [&'a str],
    memo: HashMap<(usize, usize), Option<Vec<Vec<u8>>>>,
}

impl Paths<'_> {
    fn go(&mut self, i: usize, j: usize) -> Option<Vec<Vec<u8>>> {
        if let Some(r) = self.memo.get(&(i, j)) {
            return r.clone();
        }
        let r = self.step(i, j);
        self.memo.insert((i, j), r.clone());
        r
    }

    /// `seg` is the next segment of the path, then the rest from `(i, j)`.
    fn then(&mut self, seg: Option<Vec<u8>>, i: usize, j: usize) -> Option<Vec<Vec<u8>>> {
        let seg = seg?;
        self.go(i, j).map(|mut rest| {
            rest.insert(0, seg);
            rest
        })
    }

    fn step(&mut self, i: usize, j: usize) -> Option<Vec<Vec<u8>>> {
        match (self.g.get(i).copied(), self.p.get(j).copied()) {
            (None, None) => Some(vec![]),
            (Some("**"), Some("**")) => self.go(i + 1, j).or_else(|| self.go(i, j + 1)),
            (Some("**"), None) => self.go(i + 1, j),
            (None, Some("**")) => self.go(i, j + 1),
            (Some("**"), Some(q)) => self.go(i + 1, j).or_else(|| self.then(seg_witness("*", q), i, j + 1)),
            (Some(h), Some("**")) => self.go(i, j + 1).or_else(|| self.then(seg_witness(h, "*"), i + 1, j)),
            (Some(h), Some(q)) => self.then(seg_witness(h, q), i + 1, j + 1),
            _ => None,
        }
    }
}

/// The bytes of a path that both globs match, or `None` when they are disjoint. Both are case folded, as the guard folds a path
/// before it matches. The search works on bytes (a `?` stands for one byte, a literal multibyte character for its bytes), so a
/// witness is bytes: it is a path only when they are UTF-8, and [`confirmed`] asks the runtime matcher itself.
pub fn overlap_witness(a: &str, b: &str) -> Option<Vec<u8>> {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (g, p): (Vec<&str>, Vec<&str>) = (a.split('/').collect(), b.split('/').collect());
    Paths { g: &g, p: &p, memo: HashMap::new() }.go(0, 0).map(|segs| segs.join(&b'/'))
}

/// Whether `witness` is UTF-8 and `pathguard::glob_match`, the runtime matcher, accepts it for both globs (case folded).
pub fn confirmed(a: &str, b: &str, witness: &[u8]) -> bool {
    std::str::from_utf8(witness).is_ok_and(|w| glob_match(&a.to_lowercase(), w) && glob_match(&b.to_lowercase(), w))
}

/// Whether the two globs can match one path.
pub fn globs_overlap(a: &str, b: &str) -> bool {
    overlap_witness(a, b).is_some()
}

/// Whether `grant` can be read as a glob over logical paths: not empty, no empty segment, no NUL.
fn well_formed(grant: &str) -> bool {
    !grant.is_empty() && !grant.contains('\0') && grant.split('/').all(|s| !s.is_empty())
}

/// Every one of `write_globs` that overlaps a governed glob, or that cannot be read as a glob (it is listed against each governed
/// glob it could not be cleared of). A `@worktree/` or other zone glob is disjoint from the logical `specs/`: its first segment
/// differs, which the search sees.
pub fn grant_overlaps(write_globs: &[String]) -> Vec<Overlap> {
    let mut out = Vec::new();
    for g in write_globs {
        for gov in GOVERNED_GLOBS {
            if !well_formed(g) {
                out.push(Overlap { grant: g.clone(), governed: gov.to_string(), witness: Vec::new(), confirmed: false });
            } else if let Some(w) = overlap_witness(g, gov) {
                let confirmed = confirmed(g, gov, &w);
                out.push(Overlap { grant: g.clone(), governed: gov.to_string(), witness: w, confirmed });
            }
        }
    }
    out
}
