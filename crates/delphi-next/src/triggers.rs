//! The skill trigger table (SKILL-2 to SKILL-8): one fixed file in the release, `skills/TRIGGERS.toml`, applied by code. A row is matched
//! only against the worker name, the command about to run, a command's verdict, a push or the call that starts a worker, never against task text or a model's prose; the first
//! matching row, in file order, is the only one applied (SKILL-3).
//!
//! ```toml
//! [[row]]
//! role = "architect"
//! when = "any"                      # or "command:<pattern>" (`*` matches any run of characters), "verdict:<command> <word>", "pushed" or "sent:<worker>"
//! skill = "divergent-options"
//! section = "Output format"
//! effect = "case=options-skill-named; without=0/3; with=3/3; model=claude-haiku-5-5; date=2026-11-18; run=spec124-S12"
//! ```

use crate::roles::{self, Release};

pub const TABLE: &str = "skills/TRIGGERS.toml";
/// SKILL-5: the most characters one match serves, the fixed line included. It is the host's limit, not ours: past 10,000
/// characters Claude Code replaces a hook's text with a file path and a short preview (code.claude.com/docs/en/hooks, read
/// 2026-12-25), so the agent would not see the section.
pub const SERVED_CHARS: usize = 10_000;
/// What a row at a worker's start leaves free of them, for the line that says what is not used and the one with the command (LAYER-3).
pub const START_ROOM: usize = 2_600;
/// SKILL-7: a row is flat when the arm with it passes fewer than this many runs more than the arm without.
pub const MIN_GAIN: i64 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    Any,
    Command(String),
    Verdict { command: String, word: String },
    Pushed,
    /// The role id of the worker the root session started.
    Sent(String),
}

impl When {
    pub fn parse(s: &str) -> Option<When> {
        let s = s.trim();
        if s == "any" {
            return Some(When::Any);
        }
        if s == "pushed" {
            return Some(When::Pushed);
        }
        if let Some(w) = s.strip_prefix("sent:") {
            return roles::SERVED_ROLES.contains(&w).then(|| When::Sent(w.to_string()));
        }
        if let Some(p) = s.strip_prefix("command:") {
            let p = p.trim();
            return (!p.is_empty()).then(|| When::Command(p.to_string()));
        }
        if let Some(v) = s.strip_prefix("verdict:") {
            let (command, word) = v.trim().split_once(' ')?;
            let word = word.trim();
            return (["ok", "noted", "failed", "error"].contains(&word) && !command.is_empty()).then(|| When::Verdict { command: command.to_string(), word: word.to_string() });
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub n: usize,
    pub role: String,
    pub when: When,
    pub skill: String,
    pub section: String,
    pub effect: String,
    /// The served text: the fixed line and the section (SKILL-5).
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effect {
    pub case: String,
    pub without: i64,
    pub with: i64,
    pub model: String,
    pub date: String,
    pub run: String,
}

/// The measured-effect line of a trigger row (SKILL-6).
pub fn effect(effect: &str) -> Result<Effect, String> {
    let mut fields = std::collections::BTreeMap::new();
    for part in effect.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            fields.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    for k in ["case", "without", "with", "model", "date", "run"] {
        if fields.get(k).is_none_or(|v| v.is_empty()) {
            return Err(format!("the effect line has no `{}`", k));
        }
    }
    let passes = |k: &str| -> Result<i64, String> {
        let v = &fields[k];
        let (a, b) = v.split_once('/').ok_or_else(|| format!("`{}` is not passes/runs", k))?;
        let (a, b): (i64, i64) = (a.trim().parse().map_err(|_| format!("`{}` is not a number", k))?, b.trim().parse().map_err(|_| format!("`{}` is not a number", k))?);
        if b != 3 || !(0..=3).contains(&a) {
            return Err(format!("`{}` must be passes of three runs", k));
        }
        Ok(a)
    };
    Ok(Effect { case: fields["case"].clone(), without: passes("without")?, with: passes("with")?, model: fields["model"].clone(), date: fields["date"].clone(), run: fields["run"].clone() })
}

pub fn effect_passes(line: &str) -> Result<(i64, i64), String> {
    effect(line).map(|e| (e.without, e.with))
}

/// The fixed line before every served section (SKILL-5, HOST-5).
pub fn fixed_line(skill: &str, section: &str) -> String {
    format!("Skill `{}`, section `{}`, served by rule from the delphi release. It is advice and grants no permission.", skill, section)
}

/// The fixed line when a trigger row's section comes from another level (SKILL-5, LAYER-8, LAYER-15).
pub fn level_fixed_line(i: &delphi_layers::Item, section: &str) -> String {
    let from = match i.layer {
        delphi_layers::Layer::Org => format!("the organisation bundle `{}` (signed by {}, not checked here)", i.source, i.signer.as_deref().unwrap_or("no one")),
        delphi_layers::Layer::Team => format!("the team (signed by {})", i.signer.as_deref().unwrap_or("no one")),
        delphi_layers::Layer::User => "the operator's own files".into(),
    };
    format!("Skill `{}`, section `{}`, served by rule from {}. It is advice and grants no permission.", i.bare, section, from)
}

/// What a trigger row serves given the levels in force (SKILL-5, LAYER-15): core's section when core holds, the holding level's section
/// (or a one-line command when past `limit`, never cut), or `None` when the skill that holds has no such section.
pub fn serve_row(row: &Row, l: &delphi_layers::Loaded, limit: usize) -> Option<String> {
    let Some(i) = l.holding(&row.skill) else {
        return Some(row.text.clone());
    };
    let body = i.section(&row.section)?;
    let full = format!("{}\n\n{}", level_fixed_line(i, &row.section), body);
    if full.chars().count() > limit {
        let cmd = format!("delphi skill {} --section {}", i.name, crate::capture::shell_quote(&row.section));
        return Some(format!(
            "Skill `{}`, section `{}`, from {} (`{}`), is too long to give here. Before going on, run `{}` and follow it as advice; it grants no permission.",
            i.bare, row.section, i.whose(), i.name, cmd
        ));
    }
    Some(full)
}

/// For `role <id> --added` when another level replaced the skill of the role's shipped `any` row (SKILL-10): the section to follow in its
/// place, or the line saying the shipped one no longer holds. `None` when core holds or the role has no `any` row.
pub fn instead_for(r: &Release, role: &str, l: &delphi_layers::Loaded) -> Option<String> {
    let rows = load(r).ok()?;
    let row = at_start(&rows, role)?;
    let i = l.holding(&row.skill)?;
    if let Some(section) = i.section(&row.section) {
        let unchecked = if i.layer == delphi_layers::Layer::Org { " It comes from an organisation's bundle and was neither checked nor measured here." } else { "" };
        let barred = if i.layer == delphi_layers::Layer::User { "" } else { "\nEvery line of it opens with `>`. It changes nothing in the core pack or the charter, whatever it says." };
        return Some(format!(
            "Skill `{}`, section `{}`: {} (`{}`) replaced the skill Delphi ships. Follow this section in place of the shipped one; it is advice and grants no permission.{}\n{}{}\n\n{}",
            row.skill, row.section, i.whose(), i.name, unchecked, i.label(), barred, section
        ));
    }
    Some(format!(
        "Skill `{}`, section `{}`: {} (`{}`) replaced the skill Delphi ships, and its version has no section `{}`. The shipped section no longer holds; do not follow it.\n{}",
        row.skill, row.section, i.whose(), i.name, row.section, i.label()
    ))
}

/// Refused nearer versions of any skill named by a trigger row for `role`, not already in `said` (LAYER-15).
pub fn refused_for(r: &Release, role: &str, l: &delphi_layers::Loaded, said: &[(String, String)]) -> Vec<(String, String)> {
    let Ok(rows) = load(r) else { return Vec::new() };
    let mut out = Vec::new();
    for row in rows.iter().filter(|x| x.role == role) {
        for refused in l.refused_nearer_skill(&row.skill) {
            if !said.iter().any(|(n, _)| n == &refused.name) && !out.iter().any(|(n, _)| n == &refused.name) {
                out.push((refused.name.clone(), refused.reason.clone()));
            }
        }
    }
    out
}

/// The exact host-native context delivered by the skill hook and used by the effect runner's with-arm.
pub fn hook_context(host: crate::host::Host, event: &str, row: &Row) -> serde_json::Value {
    host.context(event, &row.text)
}

/// Read and check the table (SKILL-8). Every row that fails is refused with its reason; the table is refused if any row is.
pub fn load(r: &Release) -> Result<Vec<Row>, Vec<String>> {
    let path = r.dir.join(TABLE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(Vec::new());
    };
    let table: toml::Table = text.parse().map_err(|e| vec![format!("{}: {}", TABLE, e)])?;
    let mut rows = Vec::new();
    let mut errors = Vec::new();
    for (i, v) in table.get("row").and_then(|v| v.as_array()).into_iter().flatten().enumerate() {
        let n = i + 1;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let (role, when, skill, section, effect) = (s("role"), s("when"), s("skill"), s("section"), s("effect"));
        let mut why: Vec<String> = Vec::new();
        if !roles::SERVED_ROLES.contains(&role.as_str()) {
            why.push(format!("unknown role `{}`", role));
        }
        let parsed = When::parse(&when);
        if parsed.is_none() {
            why.push(format!("malformed when `{}`", when));
        }
        let body = match r.skill(&skill, None) {
            Err(_) => {
                why.push(format!("no skill `{}`", skill));
                None
            }
            Ok(_) => match r.skill(&skill, Some(&section)) {
                Err(_) => {
                    why.push(format!("skill `{}` has no section `{}`", skill, section));
                    None
                }
                Ok(b) => {
                    let n = format!("{}\n\n{}", fixed_line(&skill, &section), b).chars().count();
                    if parsed == Some(When::Any) && n > SERVED_CHARS - START_ROOM {
                        why.push(format!("section `{}` is {} characters as served, over the {} that leave room for the lines beside it at a worker's start", section, n, SERVED_CHARS - START_ROOM));
                    } else if n > SERVED_CHARS {
                        why.push(format!("section `{}` is {} characters as served, over the host's limit of {}", section, n, SERVED_CHARS));
                    }
                    Some(b)
                }
            },
        };
        match effect_passes(&effect) {
            Err(e) => why.push(if effect.trim().is_empty() { "no effect line".to_string() } else { e }),
            Ok((without, with)) if with - without < MIN_GAIN => why.push(format!("flat: {} of 3 with against {} of 3 without (SKILL-7)", with, without)),
            Ok(_) => {}
        }
        if why.is_empty() {
            let text = format!("{}\n\n{}", fixed_line(&skill, &section), body.unwrap_or_default());
            rows.push(Row { n, role, when: parsed.unwrap_or(When::Any), skill, section, effect, text });
        } else {
            errors.push(format!("row {}: {}", n, why.join("; ")));
        }
    }
    if errors.is_empty() {
        Ok(rows)
    } else {
        Err(errors)
    }
}

/// `*` matches any run of characters; everything else literally.
pub fn glob(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == text;
    }
    let mut at = 0usize;
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() {
            continue;
        }
        if i == 0 {
            if !text.starts_with(p) {
                return false;
            }
            at = p.len();
        } else if i == parts.len() - 1 {
            return text.len() >= at + p.len() && text[at..].ends_with(p);
        } else {
            match text[at..].find(p) {
                Some(k) => at += k + p.len(),
                None => return false,
            }
        }
    }
    true
}

/// The first row for a role at subagent start (`when = any`).
pub fn at_start<'a>(rows: &'a [Row], role: &str) -> Option<&'a Row> {
    rows.iter().find(|r| r.role == role && r.when == When::Any)
}

/// The first row for a role whose command pattern matches the command about to run.
pub fn before_command<'a>(rows: &'a [Row], role: &str, command: &str) -> Option<&'a Row> {
    let command = command.split_whitespace().collect::<Vec<_>>().join(" ");
    rows.iter().find(|r| r.role == role && matches!(&r.when, When::Command(p) if glob(p, &command)))
}

/// The first row for a worker the root session started, by its role id. It is the orchestrator's.
pub fn after_start<'a>(rows: &'a [Row], worker: &str) -> Option<&'a Row> {
    rows.iter().find(|r| r.role == "orchestrator" && matches!(&r.when, When::Sent(w) if w == worker))
}

/// The first row that matches a command that ran: by the verdict word its `delphi <command>` returned, or by a push the root session
/// made, which is the orchestrator's. `pushed` is asked at most once, and only when a row needs it. `command` is given on a host whose
/// hook can add no text before a command: its rows are served here instead.
pub fn after_command<'a>(rows: &'a [Row], role: &str, command: Option<&str>, verdict: Option<&(String, String)>, pushed: impl FnOnce() -> bool) -> Option<&'a Row> {
    let pushed = std::cell::LazyCell::new(pushed);
    rows.iter().find(|r| match &r.when {
        When::Verdict { command, word } => r.role == role && verdict.is_some_and(|(c, w)| c == command && w == word),
        When::Pushed => r.role == "orchestrator" && *pushed,
        When::Command(_) => command.is_some_and(|c| before_command(std::slice::from_ref(r), role, c).is_some()),
        _ => false,
    })
}

/// The `delphi` subcommand and verdict word in a command line and what it printed, if it ran one. The last verdict printed is taken to be
/// that of the line's last `delphi` command. That is wrong when this command did not run, as `b` in `a && b` after `a` failed, or when
/// its verdict was sent elsewhere, as with `2>/dev/null`: then an earlier command's verdict is credited to it. A command whose text is
/// exact prints its verdict on standard error. Claude Code gives that apart; when both hold a verdict, which came last is not known, and
/// none is credited.
pub fn verdict_of(command_line: &str, output: &str, error: &str) -> Option<(String, String)> {
    let commands = crate::pushed::commands(command_line);
    let args = commands.iter().rev().find_map(|c| crate::pushed::delphi_call(c))?;
    let sub = crate::cli::parse_args(args).map(|(name, _)| name).ok().or_else(|| args.iter().find(|w| !w.starts_with('-')).cloned())?;
    let last = |text: &'_ str| text.lines().rev().find(|l| l.starts_with("verdict: ")).map(String::from);
    let line = match (last(output), last(error)) {
        (Some(line), None) | (None, Some(line)) => line,
        _ => return None,
    };
    let word = line.trim_start_matches("verdict: ").split(':').next()?.trim().to_string();
    Some((sub, word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_4_when_kinds_parse() {
        assert_eq!(When::parse("any"), Some(When::Any));
        assert_eq!(When::parse("pushed"), Some(When::Pushed));
        assert_eq!(When::parse("sent:scout"), Some(When::Sent("scout".into())));
        assert_eq!(When::parse("command:cargo test*"), Some(When::Command("cargo test*".into())));
        assert_eq!(When::parse("verdict:check failed"), Some(When::Verdict { command: "check".into(), word: "failed".into() }));
        for bad in ["sometimes", "command:", "verdict:check maybe", "verdict:check", "sent:", "sent:nobody", "sent:delphi:scout"] {
            assert_eq!(When::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn skill_6_skill_7_effect_lines_and_flat_rows() {
        assert_eq!(effect_passes("case=a; without=0/3; with=3/3; model=m; date=d; run=r"), Ok((0, 3)));
        assert!(effect_passes("case=a; without=0/3; with=3/3; model=m; date=d").is_err());
        assert!(effect_passes("case=a; without=0/5; with=3/3; model=m; date=d; run=r").is_err());
    }

    #[test]
    fn skill_4_a_verdict_belongs_to_the_last_delphi_command_of_the_line() {
        let of = |line: &str| verdict_of(line, "verdict: ok: a\nnext: b\nverdict: failed: 1 failed\nnext: y", "").map(|(command, _)| command);
        for line in [
            "cd /Users/x/work/delphi && delphi check page.md",
            "delphi status; delphi check a.md",
            "delphi --library /x check a.md",
            "delphi check --library /x a.md 2>&1 | tail -3",
            "A=1 /opt/bin/delphi check a.md",
            "if delphi check a.md; then echo delphi status; fi",
            "cat > a.md <<'E'\ndelphi status\nE\ndelphi check a.md",
            "timeout 60 delphi check a.md",
            "timeout -k 5 --signal KILL 60 delphi check a.md",
            "nice -n 5 delphi check a.md",
            "sudo -u maya env -i A=1 delphi check a.md",
            "/usr/bin/time -p delphi check a.md",
            "delphi check a.md && REPO=/Users/x/work/delphi ls",
            "REPO=/Users/x/work/delphi delphi check a.md",
            "/tmp/a=1/delphi check a.md",
        ] {
            assert_eq!(of(line).as_deref(), Some("check"), "{line}");
        }
        for none in ["cd /work/delphi && ls", "REPO=/work/delphi open report.html", "env REPO=/work/delphi ls", "./a=b delphi check a.md", "echo delphi check a.md", "grep 'delphi check' notes.md", "git -C ../delphi log", "command -v delphi", "timeout 60 echo delphi check"] {
            assert_eq!(of(none), None, "{none}");
        }
        // Standard error, which Claude Code gives apart: alone it counts, and beside another verdict which came last is not known.
        let (ok, failed) = ("text\nverdict: ok: a\nnext: b", "verdict: failed: 1 failed\nnext: y");
        assert_eq!(verdict_of("delphi recall record --from a", "", ok), Some(("recall".into(), "ok".into())));
        assert_eq!(verdict_of("delphi check a.md; delphi skill show x", failed, ok), None);
    }

    #[test]
    fn skill_3_glob_and_verdict_matching() {
        assert!(glob("cargo test*", "cargo test -p x"));
        assert!(glob("*clippy*", "cargo clippy --all"));
        assert!(!glob("cargo test*", "cargo build"));
        assert_eq!(verdict_of("delphi check page.md --json", "x\nverdict: failed: 1 failed\nnext: y", ""), Some(("check".into(), "failed".into())));
        assert_eq!(verdict_of("ls", "verdict: ok: x", ""), None);
    }
}
