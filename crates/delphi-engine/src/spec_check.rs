//! The premise-check warning of `delphi check spec` (specs/124 §20.2).
//!
//! A spec numbered [`PREMISE_CHECK_FROM`] or above whose "Options considered" section has no "Premise check" subsection gets a
//! warning. It stays a warning: this module never returns a failure. A spec with no "Options considered" section at all is left
//! to the rule of §7 item 3 (`delphi lint`, `spec-options`), unchanged here. The check reads headings only: whether the premise
//! check gives reasons is for review, not for a lint (§20.6).

/// The first spec number the warning applies to (specs/124 §20.2): the amendment was approved while 157 was the newest spec.
pub const PREMISE_CHECK_FROM: u32 = 158;

/// The spec's number: from the file name (`158-x.md`, `158a-x.md`), else from a frontmatter `id: spec-158…`. A letter names a
/// sibling, not a different age, so `158a` is 158.
pub fn spec_number(path: &str, text: &str) -> Option<u32> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let from_name = delphi_core::specdoc::spec_number(name);
    let from_id = || {
        let mut lines = text.lines();
        if lines.next()?.trim() != "---" {
            return None;
        }
        lines.take_while(|l| l.trim() != "---").find_map(|l| l.strip_prefix("id:")).and_then(|v| {
            let v = v.trim().trim_matches(['"', '\'']);
            let digits: String = v.strip_prefix("spec-")?.chars().take_while(|c| c.is_ascii_digit()).collect();
            Some(digits)
        })
    };
    let digits = from_name.map(|n| n.trim_end_matches(|c: char| c.is_ascii_lowercase()).to_string()).or_else(from_id)?;
    digits.parse().ok()
}

/// A heading line outside fenced blocks and the frontmatter: its level and its lower-cased text.
fn headings(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut fence: Option<char> = None;
    let mut lines = text.lines().peekable();
    if lines.peek().is_some_and(|l| l.trim() == "---") {
        lines.next();
        for l in lines.by_ref() {
            if l.trim() == "---" {
                break;
            }
        }
    }
    for line in lines {
        let t = line.trim_start();
        if let Some(c) = ['`', '~'].into_iter().find(|c| t.starts_with(&c.to_string().repeat(3))) {
            fence = match fence {
                Some(open) if open == c => None,
                None => Some(c),
                other => other,
            };
            continue;
        }
        if fence.is_some() || !line.starts_with('#') {
            continue;
        }
        let level = line.chars().take_while(|c| *c == '#').count();
        if line[level..].starts_with(' ') {
            out.push((level, line[level..].trim().to_lowercase()));
        }
    }
    out
}

/// The warning for this spec, or `None`. `path` is the spec's path (its file name gives the number); `text` its content.
pub fn premise_check_warning(path: &str, text: &str) -> Option<String> {
    let n = spec_number(path, text)?;
    if n < PREMISE_CHECK_FROM {
        return None;
    }
    let hs = headings(text);
    // No "Options considered" section: that is §7's finding, not this one.
    let start = hs.iter().position(|(_, h)| h.contains("options considered"))?;
    let level = hs[start].0;
    let has = hs[start + 1..].iter().take_while(|(l, _)| *l > level).any(|(_, h)| h.contains("premise check"));
    (!has).then(|| {
        format!(
            "a spec numbered {PREMISE_CHECK_FROM} or above needs a \"Premise check\" subsection under \"Options considered\": its core \
             assumptions, each with a verdict and a reason, and one genuinely different path with what it changes and drops (spec 124 \
             section 20; the `spec-authoring` skill, step 5a). A warning only"
        )
    })
}

#[cfg(test)]
mod tests {
    const FM: &str = "---\nid: spec-158-x\ntitle: X\nstatus: draft\n---\n";

    // Spec 124 AC-A1-3: warns on a spec numbered 158 or above whose "Options considered" lacks "Premise check"; silent for 157 or
    // below and for a spec that has it; the warning never fails the check; §7's missing-section result is unchanged.
    #[test]
    fn premise_check_warning() {
        let warn = super::premise_check_warning;
        let without = format!("{FM}## 1. Scope\n## 7. Options considered\n### 7.1 Option A\n## 8. Verification Plan\n");
        let with = format!("{FM}## 1. Scope\n## 7. Options considered\n### 7.1 Option A\n### 7.4 Premise check\n## 8. Verification Plan\n");
        // 158 and above, by file name or by id, a sibling letter included.
        for path in ["specs/158-x.md", "158a-x.md", "specs/203-y.md", "notes/draft.md"] {
            assert!(warn(path, &without).is_some_and(|w| w.contains("Premise check")), "{path}");
            assert_eq!(warn(path, &with), None, "{path}");
        }
        // 157 and below are silent, even without the subsection.
        let old = without.replace("spec-158-x", "spec-157-x");
        for path in ["specs/157-x.md", "specs/124-x.md", "specs/001-x.md", "draft.md"] {
            assert_eq!(warn(path, &old), None, "{path}");
        }
        // The file name wins over the id.
        assert_eq!(warn("specs/157-x.md", &without), None);
        // No number at all: nothing to judge.
        assert_eq!(warn("draft.md", "## 7. Options considered\n"), None);
        // A "Premise check" outside the Options section does not count; one in a fenced block does not either.
        let outside = format!("{FM}## 6. Premise check\n## 7. Options considered\n### 7.1 A\n## 8. Premise check\n");
        assert!(warn("specs/158-x.md", &outside).is_some());
        let fenced = format!("{FM}## 7. Options considered\n```\n### Premise check\n```\n");
        assert!(warn("specs/158-x.md", &fenced).is_some());
        // Any heading depth below Options considered counts, and any case.
        let deep = format!("{FM}### 7 Options Considered\n##### PREMISE CHECK\n");
        assert_eq!(warn("specs/158-x.md", &deep), None);
        // No "Options considered" section: §7's rule (lint `spec-options`) reports it; this check adds nothing.
        assert_eq!(warn("specs/158-x.md", &format!("{FM}## 1. Scope\n")), None);
        // Through `delphi check spec`'s engine path: a warning, never a failure, and the section failures are unchanged.
        let full = format!("{FM}## 1. Scope\n### 1.1 Simpler Alternative Considered\n## 7. Options considered\n## 9. Verification Plan\n");
        let fm_ok = full.replace(
            "status: draft\n",
            "author: architect\ntimestamp: \"2026-12-20T00:00:00Z\"\nsource_type: internal_generated\nconfidence: medium\nstatus: draft\nsource_mission: m\ntags: [spec]\n",
        );
        let at = |path: &str, text: &str| crate::checks::check_text_at("spec", path, text, &|_| true).unwrap();
        let o = at("specs/158-x.md", &fm_ok);
        assert!(o.passed(), "{o:?}");
        assert_eq!(o.warns.len(), 1, "{o:?}");
        assert!(o.warns[0].contains("Premise check"));
        assert!(at("specs/158-x.md", &fm_ok.replace("## 7. Options considered\n", "## 7. Options considered\n### Premise check\n")).warns.is_empty());
        let broken = format!("{FM}## 7. Options considered\n");
        let plain = crate::checks::check_text("spec", &broken, &|_| true).unwrap();
        let o = at("specs/158-x.md", &broken);
        assert_eq!(o.fails, plain.fails, "the missing-section failures are the same with or without the path");
        assert!(!o.passed());
    }
}
