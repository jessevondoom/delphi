//! Roles and skills as files (ROLE-1, ROLE-2, ROLE-7, SKILL-1, SKILL-9, SKILL-10). Delphi runs no role: it prints Markdown a host model
//! adopts. The files are read from the release directory: `roles/<id>/AGENT.md`, `skills/<name>/SKILL.md`, `charter/CHARTER.md`.

use crate::frontmatter;
use delphi_layers::headings;
use std::path::PathBuf;

/// ROLE-7: the served roles, as the operator decided on 2026-12-25 (APPROVALS.md at f605927).
pub const SERVED_ROLES: [&str; 12] = ["orchestrator", "architect", "red-team", "strategist", "scout", "validator", "builder", "investigator", "writer", "administrator", "advocate", "assistant"];
/// Display headers that are not roles: the messenger is the relay line only.
pub const HEADERS_NOT_ROLES: [&str; 1] = ["messenger"];
pub const CHARTER: &str = "charter/CHARTER.md";

/// The line that opens the tool-scope part of a pack (ROLE-1, ROLE-4).
pub const SCOPE_HEAD: &str = "## 4. Tool scope (advice: the host's permissions bind every call, ROLE-4)";

/// The section `skill find` reads besides a skill's name and description (SKILL-14, SKILL-16).
pub const WHEN_TO_USE: &str = "When to use";

/// What `skill list` and `skill find` need of a shipped skill.
#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub description: String,
    /// The roles its frontmatter names; the first is the one `skill list` groups it under.
    pub roles: Vec<String>,
    /// Its "When to use" section, or empty.
    pub when: String,
    /// The layer it was added by; `None` for a shipped one. The name is then `<source>:<name>`.
    pub layer: Option<delphi_layers::Layer>,
    /// What it took the place of, by full name, `core:<name>` among them (LAYER-15). Empty for a shipped one.
    pub replaces: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Release {
    pub dir: PathBuf,
}

fn safe_name(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl Release {
    pub fn new(dir: impl Into<PathBuf>) -> Release {
        Release { dir: dir.into() }
    }

    fn read(&self, rel: &str) -> Result<String, String> {
        std::fs::read_to_string(self.dir.join(rel)).map_err(|e| format!("cannot read {}: {}", self.dir.join(rel).display(), e))
    }

    /// The served roles with their titles (ROLE-7).
    pub fn roles(&self) -> Result<Vec<(String, String)>, String> {
        let dir = self.dir.join("roles");
        std::fs::read_dir(&dir).map_err(|e| format!("cannot read {}: {}", dir.display(), e))?;
        Ok(SERVED_ROLES
            .iter()
            .filter_map(|id| {
                let text = self.read(&format!("roles/{}/AGENT.md", id)).ok()?;
                let (f, _) = frontmatter::split(&text);
                Some((id.to_string(), f.text("role").or(f.text("title")).unwrap_or(id).to_string()))
            })
            .collect())
    }

    /// The pack of a served role (ROLE-1, ROLE-2): its instructions, the one charter text verbatim, the skills its trigger rows name,
    /// and its tool scope. The same files and trigger table produce the same bytes.
    pub fn pack(&self, id: &str) -> Result<String, String> {
        let skills: Vec<String> = match crate::triggers::load(self) {
            Ok(rows) => {
                let mut v: Vec<String> = Vec::new();
                for r in rows.iter().filter(|r| r.role == id) {
                    if !v.contains(&r.skill) {
                        v.push(r.skill.clone());
                    }
                }
                v
            }
            Err(_) => Vec::new(),
        };
        self.pack_with_skills(id, &skills)
    }

    pub fn pack_with_skills(&self, id: &str, skills: &[String]) -> Result<String, String> {
        if HEADERS_NOT_ROLES.contains(&id) {
            return Err(format!("`{}` is a relay header, not a role; it has no pack", id));
        }
        if !safe_name(id) || !SERVED_ROLES.contains(&id) {
            let copied = safe_name(id) && self.dir.join(format!("roles/{}/AGENT.md", id)).is_file();
            return Err(if copied { format!("`{}` is copied but not served (ROLE-7); served roles: {}", id, SERVED_ROLES.join(", ")) } else { format!("no role `{}`; served roles: {}", id, SERVED_ROLES.join(", ")) });
        }
        let agent = with_newline(self.insert_ladder(&self.read(&format!("roles/{}/AGENT.md", id))?)?);
        let charter = with_newline(self.read(CHARTER)?);
        let scope = scope_lines(&agent);
        let mut out = format!("# Delphi pack: {}\n\n## 1. Instructions\n\n{}\n## 2. Charter\n\n{}\n", id, agent, charter);
        if skills.is_empty() {
            out.push_str("## 3. Skills\n\nNone: no trigger row names this role (SKILL-2).\n\n");
        } else {
            out.push_str("## 3. Skills\n\nServed by rule from the trigger table (SKILL-2): ");
            out.push_str(&skills.join(", "));
            out.push_str("\n\n");
        }
        out.push_str(SCOPE_HEAD);
        out.push_str("\n\n");
        if scope.is_empty() {
            out.push_str("(none stated)\n");
        }
        for l in scope {
            out.push_str("- ");
            out.push_str(&l);
            out.push('\n');
        }
        Ok(out)
    }

    /// ROLE-5: the source ladder has one text, `roles/SOURCE-LADDER.md`. A role that carries it holds only the marker pair in its
    /// AGENT.md; the pack puts the file's text there, markers included, so no role keeps a hand copy that can drift.
    pub fn insert_ladder(&self, agent: &str) -> Result<String, String> {
        let Some(b) = agent.find(LADDER_BEGIN) else {
            return Ok(agent.to_string());
        };
        let begin_line_end = agent[b..].find('\n').map_or(agent.len(), |k| b + k + 1);
        let Some(e) = agent[begin_line_end..].find(LADDER_END).map(|k| begin_line_end + k) else {
            return Err("a source-ladder begin marker has no end marker".into());
        };
        let end_line_end = agent[e..].find('\n').map_or(agent.len(), |k| e + k + 1);
        let ladder = with_newline(self.read(LADDER)?);
        if !ladder.starts_with(LADDER_BEGIN) || !ladder.trim_end().ends_with(LADDER_END) {
            return Err(format!("{} must open and close with the source-ladder markers", LADDER));
        }
        Ok(format!("{}{}{}", &agent[..b], ladder, &agent[end_line_end..]))
    }

    /// The shipped skills, in name order (SKILL-9). Folders with no `SKILL.md` are skipped.
    pub fn skills(&self) -> Result<Vec<Skill>, String> {
        let dir = self.dir.join("skills");
        let mut out: Vec<Skill> = std::fs::read_dir(&dir)
            .map_err(|e| format!("cannot read {}: {}", dir.display(), e))?
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let text = std::fs::read_to_string(e.path().join("SKILL.md")).ok()?;
                let (f, body) = frontmatter::split(&text);
                Some(Skill { name, description: f.text("description").unwrap_or("").to_string(), roles: f.list("authorized_agents"), when: section_of(body, WHEN_TO_USE).unwrap_or_default(), layer: None, replaces: Vec::new() })
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    /// A skill, or one section of it by heading (SKILL-10).
    pub fn skill(&self, name: &str, section: Option<&str>) -> Result<String, String> {
        if !safe_name(name) || !self.dir.join(format!("skills/{}/SKILL.md", name)).is_file() {
            return Err(format!("no skill `{}`", name));
        }
        let text = self.read(&format!("skills/{}/SKILL.md", name))?;
        match section {
            None => Ok(text),
            Some(h) => skill_section(name, frontmatter::split(&text).1, h),
        }
    }
}

/// One section of a skill's text, whoever the skill belongs to; an unknown one names the sections there are (SKILL-10).
pub fn skill_section(name: &str, body: &str, heading: &str) -> Result<String, String> {
    section_of(body, heading).ok_or_else(|| {
        let there: Vec<String> = headings(body).iter().map(|h| format!("`{}`", h.2)).collect();
        let there = if there.is_empty() { "it has none".to_string() } else { format!("it has {}", there.join(", ")) };
        format!("skill `{}` has no section `{}`; {}", name, heading, there)
    })
}

fn with_newline(s: String) -> String {
    if s.ends_with('\n') {
        s
    } else {
        s + "\n"
    }
}

/// The tool scope a role's frontmatter states (`default_access_scope`), one `kind: list` line each.
fn scope_lines(agent: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for l in agent.lines().skip(1) {
        if l.trim_end() == "---" {
            break;
        }
        if l.starts_with("default_access_scope:") {
            inside = true;
            continue;
        }
        if inside {
            if !l.starts_with([' ', '\t']) {
                break;
            }
            let t = l.trim();
            let t = t.split("  #").next().unwrap_or(t).trim();
            if !t.is_empty() {
                out.push(t.to_string());
            }
        }
    }
    out
}

/// The one text of the source ladder and its markers (ROLE-5).
pub const LADDER: &str = "roles/SOURCE-LADDER.md";
pub const LADDER_BEGIN: &str = "<!-- source-ladder begins";
pub const LADDER_END: &str = "<!-- source-ladder ends -->";

/// One section of a Markdown text: from the heading whose text is `heading` (case ignored) to the next heading of the same or a higher
/// level.
pub fn section_of(text: &str, heading: &str) -> Option<String> {
    delphi_layers::section_of(text, heading)
}

/// The installed release directory, found beside or above the real file of the running executable, whatever links it was started through.
pub fn default_dir() -> Result<PathBuf, String> {
    let from = crate::release::program_dir()?;
    for dir in from.ancestors() {
        if dir.join("roles").is_dir() && dir.join("skills").is_dir() {
            return Ok(dir.to_path_buf());
        }
    }
    Err(format!("no release directory with roles/ and skills/ was found from {}", from.display()))
}
