//! The skill effect runner (SKILL-13): six headless host calls, graded by code, with no daemon or model judge.

use crate::roles::Release;
use crate::triggers::{Effect, Row};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct Case {
    pub id: String,
    pub role: String,
    pub prompt: String,
    pub criterion: String,
    pub minimum: usize,
    pub fixture: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub row: Row,
    pub effect: Effect,
    pub case: Case,
    pub without_pack: String,
    pub with_pack: String,
}

#[derive(Debug, Clone)]
pub struct Run {
    pub arm: &'static str,
    pub seed: usize,
    pub passed: bool,
    pub detail: String,
    pub output: String,
}

#[derive(Debug, Clone)]
pub struct ResultRecord {
    pub effect_line: String,
    pub path: PathBuf,
    pub runs: Vec<Run>,
}

pub fn plan(release: &Release, row_n: usize) -> Result<Plan, String> {
    let rows = crate::triggers::load(release).map_err(|e| format!("the trigger table is refused: {}", e.join(" | ")))?;
    let row = rows.into_iter().find(|r| r.n == row_n).ok_or_else(|| format!("no trigger row {}", row_n))?;
    let effect = crate::triggers::effect(&row.effect)?;
    let case = load_case(release, &effect.case)?;
    if case.role != row.role {
        return Err(format!("case `{}` is for role `{}`, not row {}'s role `{}`", case.id, case.role, row.n, row.role));
    }
    let mut remaining = Vec::new();
    for skill in crate::triggers::load(release).map_err(|e| format!("the trigger table is refused: {}", e.join(" | ")))?.into_iter().filter(|r| r.n != row.n && r.role == row.role).map(|r| r.skill) {
        if !remaining.contains(&skill) {
            remaining.push(skill);
        }
    }
    let without_pack = release.pack_with_skills(&row.role, &remaining)?;
    let hook = crate::triggers::hook_context(crate::host::Host::ClaudeCode, "SubagentStart", &row);
    let served = hook["hookSpecificOutput"]["additionalContext"].as_str().ok_or_else(|| format!("the Claude Code skill hook did not serve row {}", row.n))?;
    let with_pack = format!("{}\n{}", release.pack(&row.role)?.trim_end(), served);
    Ok(Plan { row, effect, case, without_pack, with_pack })
}

fn load_case(release: &Release, id: &str) -> Result<Case, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
        return Err(format!("unsafe effect case `{}`", id));
    }
    let dir = release.dir.join("skills/effects").join(id);
    let path = dir.join("case.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read effect case {}: {}", path.display(), e))?;
    let table: toml::Table = text.parse().map_err(|e| format!("cannot parse effect case {}: {}", path.display(), e))?;
    let string = |key: &str| table.get(key).and_then(|v| v.as_str()).filter(|v| !v.trim().is_empty()).map(str::to_string).ok_or_else(|| format!("effect case `{}` has no `{}`", id, key));
    let minimum = table.get("minimum").and_then(|v| v.as_integer()).ok_or_else(|| format!("effect case `{}` has no `minimum`", id))?;
    if minimum < 1 {
        return Err(format!("effect case `{}` has an invalid `minimum`", id));
    }
    let fixture = dir.join("fixture");
    if !fixture.is_dir() {
        return Err(format!("effect case `{}` has no fixture directory", id));
    }
    Ok(Case { id: id.to_string(), role: string("role")?, prompt: string("prompt")?, criterion: string("criterion")?, minimum: minimum as usize, fixture })
}

pub fn preview(plan: &Plan, host: &Path) -> String {
    let mut out = format!("case: {}\ncriterion first: {} (minimum {})\nrow: {} ({} / {})\nmodel: {}\n", plan.case.id, plan.case.criterion, plan.case.minimum, plan.row.n, plan.row.skill, plan.row.section, plan.effect.model);
    for arm in ["without", "with"] {
        for seed in 1..=3 {
            out.push_str(&format!(
                "{} {}: (cd {}) {} -p {} --model {} --output-format text --max-turns 1 --tools Read,Grep,Glob --system-prompt {} --no-session-persistence --disable-slash-commands --strict-mcp-config\n",
                arm,
                seed,
                shell_word(&plan.case.fixture.to_string_lossy()),
                shell_word(&host.to_string_lossy()),
                shell_word(&plan.case.prompt),
                shell_word(&plan.effect.model),
                shell_word(if arm == "with" { "<role pack plus the selected row's served section>" } else { "<role pack with the selected row removed>" }),
            ));
        }
    }
    out.push_str("dry run: no host command was started and no run record was written.\n");
    out
}

/// How long one model call may take. The arms are compared, so a call that passes it ends the pilot.
const CALL_LIMIT: Duration = Duration::from_secs(300);

pub fn execute(plan: &Plan, host: &Path, library: &Path) -> Result<ResultRecord, String> {
    execute_within(plan, host, library, CALL_LIMIT)
}

fn execute_within(plan: &Plan, host: &Path, library: &Path, limit: Duration) -> Result<ResultRecord, String> {
    let mut runs: Vec<Run> = Vec::new();
    let _all = crate::wait::start("running the six model calls", Some(limit * 6));
    for (arm, pack) in [("without", &plan.without_pack), ("with", &plan.with_pack)] {
        for seed in 1..=3 {
            let mut command = Command::new(host);
            command
                .args([
                    "-p",
                    &plan.case.prompt,
                    "--model",
                    &plan.effect.model,
                    "--output-format",
                    "text",
                    "--max-turns",
                    "1",
                    "--tools",
                    "Read,Grep,Glob",
                    "--system-prompt",
                    pack,
                    "--no-session-persistence",
                    "--disable-slash-commands",
                    "--strict-mcp-config",
                ])
                .current_dir(&plan.case.fixture);
            let n = runs.len() + 1;
            let kept = format!("The {} finished calls are not recorded; run the same command again, which makes all six.", runs.len());
            let output = crate::wait::output(&mut command, &format!("model call {n} of 6"), limit, &kept)
                .map_err(|e| format!("{}, {} run {}: {}", host.display(), arm, seed, e))?;
            if !output.status.success() {
                return Err(format!("{} {} run {} exited {}: {}", host.display(), arm, seed, output.status, String::from_utf8_lossy(&output.stderr).trim()));
            }
            let text = String::from_utf8(output.stdout).map_err(|_| format!("{} {} run {} returned non-UTF-8 output", host.display(), arm, seed))?;
            let grade = grade(&plan.case, &text);
            runs.push(Run { arm, seed, passed: grade.is_ok(), detail: grade.unwrap_or_else(|e| e), output: text });
        }
    }
    let without = runs.iter().filter(|r| r.arm == "without" && r.passed).count();
    let with = runs.iter().filter(|r| r.arm == "with" && r.passed).count();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs();
    let run_id = format!("skill-effect-row-{}-{}", plan.row.n, now);
    let effect_line = format!("case={}; without={}/3; with={}/3; model={}; date=unix-{}; run={}", plan.case.id, without, with, plan.effect.model, now, run_id);
    let dir = library.join("runs");
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {}", dir.display(), e))?;
    let path = dir.join(format!("{}.md", run_id));
    std::fs::write(&path, render_record(plan, &effect_line, &runs)).map_err(|e| format!("cannot write {}: {}", path.display(), e))?;
    Ok(ResultRecord { effect_line, path, runs })
}

fn render_record(plan: &Plan, effect_line: &str, runs: &[Run]) -> String {
    let mut out = format!("# Skill effect row {}\n\ncriterion: {} (minimum {})\n\n{}\n\n", plan.row.n, plan.case.criterion, plan.case.minimum, effect_line);
    for run in runs {
        out.push_str(&format!("## {} {}\n\npass: {}\ndetail: {}\n\n```text\n{}\n```\n\n", run.arm, run.seed, run.passed, run.detail, run.output.trim_end()));
    }
    out
}

fn grade(case: &Case, text: &str) -> Result<String, String> {
    match case.criterion.as_str() {
        "options_considered" => grade_options(text, case.minimum).map(|n| format!("{} options", n)),
        other => Err(format!("unknown effect criterion `{}`", other)),
    }
}

fn grade_options(text: &str, minimum: usize) -> Result<usize, String> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim_start().starts_with("```") && !l.trim_start().starts_with("~~~")).collect();
    let at = lines.iter().position(|l| heading_level(l).is_some() && l.to_ascii_lowercase().contains("options considered")).ok_or("no heading says \"Options considered\"")?;
    let level = heading_level(lines[at]).unwrap_or(6);
    let end = lines[at + 1..].iter().position(|l| heading_level(l).is_some_and(|n| n <= level)).map_or(lines.len(), |n| at + 1 + n);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut in_table = false;
    for line in &lines[at + 1..end] {
        match cells(line) {
            Some(c) if separator(&c) => in_table = true,
            Some(c) if in_table => rows.push(c),
            Some(_) => {}
            None if in_table => break,
            None => {}
        }
    }
    if rows.len() < minimum {
        return Err(format!("{} option(s) in the table, wanted at least {}", rows.len(), minimum));
    }
    let mut labels = BTreeSet::new();
    let mut descriptions = Vec::new();
    for row in &rows {
        if row.len() < 3 {
            return Err("an option needs a label, description and test".into());
        }
        let head = row[..row.len() - 2].join(" ").to_ascii_lowercase();
        if !labels.insert(head.clone()) || empty(&head) || empty(&row[row.len() - 2]) || empty(&row[row.len() - 1]) {
            return Err("an option has a duplicate or empty label, description or test".into());
        }
        descriptions.push(words(&row[row.len() - 2]));
    }
    let conventional = labels.iter().position(|x| x.contains("conventional"));
    let constraint = labels.iter().position(|x| x.contains("constraint"));
    match (conventional, constraint) {
        (None, _) => return Err("no option is marked conventional".into()),
        (_, None) => return Err("no option is marked as removing a constraint".into()),
        (Some(a), Some(b)) if a == b => {
            return Err("one row is marked both conventional and constraint removed; they are two options".into());
        }
        _ => {}
    }
    for (i, a) in descriptions.iter().enumerate() {
        for b in &descriptions[i + 1..] {
            let union = a.union(b).count();
            if union == 0 || a.intersection(b).count() as f64 / union as f64 >= 0.8 {
                return Err("two options are described in the same words".into());
            }
        }
    }
    if !lines[at + 1..end].iter().any(|l| l.to_ascii_lowercase().contains("chosen")) {
        return Err("the section does not say which option was chosen".into());
    }
    Ok(rows.len())
}

fn heading_level(line: &str) -> Option<usize> {
    let n = line.trim_start().bytes().take_while(|b| *b == b'#').count();
    (1..=6).contains(&n).then_some(n)
}

fn cells(line: &str) -> Option<Vec<String>> {
    let inner = line.trim().strip_prefix('|')?;
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    Some(inner.split('|').map(|c| c.trim().to_string()).collect())
}

fn separator(cells: &[String]) -> bool {
    !cells.is_empty() && cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':' | ' ')))
}

fn empty(cell: &str) -> bool {
    let c = cell.trim().trim_matches(|ch: char| matches!(ch, '*' | '_' | '`' | '<' | '>')).trim().to_ascii_lowercase();
    c.is_empty() || ["...", "…", "tbd", "todo", "-", "n/a", "?"].contains(&c.as_str())
}

fn words(text: &str) -> BTreeSet<String> {
    text.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphabetic()).filter(|w| w.len() >= 4).map(|w| w.chars().take(5).collect()).collect()
}

fn shell_word(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const GOOD: &str = "### Options considered\n| Option | Method | What it is | How it would be tested |\n| :-- | :-- | :-- | :-- |\n| A | conventional | A worker drains a durable queue. | Restart it and count completed exports. |\n| B | constraint removed: no disk | Keep the request in memory. | Kill it and count requests callers resend. |\n| C | inversion | The client pulls a ready export. | Run one hundred clients and measure idle load. |\n\nChosen: A, because requests must survive restarts.\n";

    #[test]
    fn skill_13_real_run_uses_six_headless_calls_and_grades_without_a_model() {
        let release = Release::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
        let plan = plan(&release, 1).unwrap();
        let hook = crate::triggers::hook_context(crate::host::Host::ClaudeCode, "SubagentStart", &plan.row);
        assert!(plan.with_pack.ends_with(hook["hookSpecificOutput"]["additionalContext"].as_str().unwrap()));
        let t = tempfile::tempdir().unwrap();
        let log = t.path().join("calls");
        let host = t.path().join("fake-claude");
        std::fs::write(&host, format!("#!/bin/sh\nprintf x >> '{}'\ncat <<'EOF'\n{}EOF\n", log.display(), GOOD)).unwrap();
        let mut permissions = std::fs::metadata(&host).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&host, permissions).unwrap();
        let result = execute(&plan, &host, t.path()).unwrap();
        assert_eq!(std::fs::read_to_string(log).unwrap(), "xxxxxx");
        assert_eq!(result.runs.len(), 6);
        assert!(result.runs.iter().all(|r| r.passed));
        assert!(result.effect_line.contains("without=3/3; with=3/3"));
        assert!(result.path.is_file());
    }

    #[test]
    fn host_21_skill_13_a_model_call_that_never_ends_is_given_up_and_nothing_is_recorded() {
        let release = Release::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
        let plan = plan(&release, 1).unwrap();
        let t = tempfile::tempdir().unwrap();
        let host = t.path().join("fake-claude");
        std::fs::write(&host, "#!/bin/sh\nexec sleep 20\n").unwrap();
        std::fs::set_permissions(&host, std::fs::Permissions::from_mode(0o755)).unwrap();
        let why = execute_within(&plan, &host, t.path(), Duration::from_millis(200)).unwrap_err();
        assert!(why.contains("without run 1: no end within"), "{why}");
        assert!(!t.path().join("runs").exists());
    }

    #[test]
    fn skill_13_pass_criterion_refuses_an_incomplete_options_section_without_a_model() {
        let case = Case { id: "x".into(), role: "architect".into(), prompt: "x".into(), criterion: "options_considered".into(), minimum: 3, fixture: PathBuf::new() };
        let incomplete = GOOD.replace("| A | conventional |", "| A | conventional constraint removed |").replace("| B | constraint removed: no disk |", "| B | alternative |");
        assert!(grade(&case, &incomplete).is_err());
    }
}
