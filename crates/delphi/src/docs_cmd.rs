//! `delphi docs` and `delphi completions`: the command reference, a man page and shell completions, all generated
//! from the one `CMDS` table behind `--help`, so none of them can drift from it. Prints only; touches no workspace.

use crate::{CMDS, Cmd, ENV};

const SHELLS: &[&str] = &["bash", "zsh", "fish"];

pub fn docs(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("cli") => {
            print!("{}", cli_markdown());
            0
        }
        Some("man") => {
            print!("{}", man_page());
            0
        }
        Some("catalog") => {
            let repo = args.iter().position(|a| a == "--repo").and_then(|i| args.get(i + 1)).map(String::as_str).unwrap_or(".");
            match catalog_markdown(std::path::Path::new(repo)) {
                Ok(md) => {
                    print!("{}", md);
                    0
                }
                Err(e) => {
                    eprintln!("delphi docs catalog: {}", e);
                    2
                }
            }
        }
        Some("execute-names") => {
            let repo = args.iter().position(|a| a == "--repo").and_then(|i| args.get(i + 1)).map(String::as_str).unwrap_or(".");
            match execute_names_markdown(std::path::Path::new(repo)) {
                Ok(md) => {
                    print!("{}", md);
                    0
                }
                Err(e) => {
                    eprintln!("delphi docs execute-names: {}", e);
                    2
                }
            }
        }
        Some("ecosystem") => ecosystem(&args[1..]),
        Some("coverage") => {
            print!("{}", delphi_engine::coverage::markdown());
            0
        }
        _ => {
            eprintln!("usage:\n  delphi docs cli                     the command reference, as Markdown\n  delphi docs man                     the same as a man page (roff)\n  delphi docs catalog [--repo <dir>]  the built-in roles and skills, as Markdown\n  delphi docs execute-names [--repo <dir>]  every `execute` name of the built-in roles and what grants it\n  delphi docs ecosystem [--repo <dir>] --check|--write  the plugin and marketplace files (spec 071)\n  delphi docs coverage                what Delphi does with every flag and command of the claude, agy and codex CLIs");
            2
        }
    }
}

/// `delphi docs ecosystem --check|--write`: the generated plugin and marketplace files of a checkout, for the release this binary is.
fn ecosystem(args: &[String]) -> i32 {
    let repo = args.iter().position(|a| a == "--repo").and_then(|i| args.get(i + 1)).map(String::as_str).unwrap_or(".");
    let repo = std::path::Path::new(repo);
    let version = env!("CARGO_PKG_VERSION");
    if args.iter().any(|a| a == "--write") {
        return match delphi_engine::mcp_hosts::write_ecosystem(repo, version) {
            Ok(files) => {
                for f in files {
                    println!("wrote {}", repo.join(f).display());
                }
                0
            }
            Err(e) => {
                eprintln!("delphi docs ecosystem: {e}");
                2
            }
        };
    }
    if args.iter().any(|a| a == "--check") {
        let drift = delphi_engine::mcp_hosts::ecosystem_drift(repo, version);
        for d in &drift {
            eprintln!("drift: {d}");
        }
        if !drift.is_empty() {
            eprintln!("delphi docs ecosystem: run `delphi docs ecosystem --write` and commit the result");
        }
        return i32::from(!drift.is_empty());
    }
    eprintln!("usage: delphi docs ecosystem [--repo <dir>] --check|--write");
    2
}

/// The `locus` a manifest declares as the catalog shows it: an empty value (the field is absent) is `either`.
fn locus_text(declared: &str) -> String {
    if declared.is_empty() { "either".to_string() } else { declared.to_string() }
}

/// The built-in roles and skills of a checkout, read from the frontmatter of `agents/*/AGENT.md` and `skills/*/SKILL.md`.
pub fn catalog_markdown(repo: &std::path::Path) -> Result<String, String> {
    use serde_yaml::{Mapping, Value};
    let text = |m: &Mapping, k: &str| m.get(Value::String(k.into())).and_then(Value::as_str).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "/");
    let list = |m: &Mapping, k: &str| -> Vec<String> {
        m.get(Value::String(k.into())).and_then(Value::as_sequence).map(|s| s.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default()
    };
    let load = |dir: &str, file: &str| -> Result<Vec<Mapping>, String> {
        let mut out = Vec::new();
        let rd = std::fs::read_dir(repo.join(dir)).map_err(|e| format!("{}: {} (run it from a checkout or pass --repo)", repo.join(dir).display(), e))?;
        for entry in rd.flatten() {
            let Ok(t) = std::fs::read_to_string(entry.path().join(file)) else { continue };
            if let Some(fm) = crate::lint::frontmatter_of(&t) {
                out.push(fm);
            }
        }
        out.sort_by_key(|m| text(m, if file == "AGENT.md" { "id" } else { "name" }));
        Ok(out)
    };
    let agents = load("agents", "AGENT.md")?;
    let skills = load("skills", "SKILL.md")?;
    let mut out = String::new();
    out.push_str("# Roles and skills\n\n");
    out.push_str("<!-- Generated by `delphi docs catalog` from agents/*/AGENT.md and skills/*/SKILL.md. Do not edit by hand: change the manifest and regenerate. -->\n\n");
    out.push_str("What a bundle can attach to. A bundle names a **host role** by its id (never a theme name); a bundle agent runs on that role with the intersection of its tools. A skill is usable by a role only when the role lists it in `authorized_skills` and the skill lists the role in `authorized_agents`.\n\n");
    out.push_str("`runs` is the manifest's `locus` (`specs/098` §3.2): `host` and `either` run where the host runs; `inside` runs only inside Delphi, where its audit trail is kept. Absent means `either`; a role with `host_servable: false` is `inside`.\n\n");
    out.push_str("`search` is the manifest's `search_use` (`specs/109` §13.1): the default `use` of a host's `search_kb` and `kb_retrieve` while a host session has adopted the role with `get_agent`. `explore` shows everything visible, labelled; `verify` only validated text from ratified or empirical sources. Absent means `explore`; a call's own `use` always wins.\n\n");
    out.push_str("## Roles\n\n| id | job | default tier | runs | search | skills |\n| :-- | :-- | :-- | :-- | :-- | :-- |\n");
    for a in &agents {
        let sk = list(a, "authorized_skills").into_iter().map(|s| format!("`{}`", s)).collect::<Vec<_>>().join(", ");
        let runs = if a.get(Value::String("host_servable".into())) == Some(&Value::Bool(false)) { "inside".to_string() } else { locus_text(&text(a, "locus")) };
        let search = if text(a, "search_use") == "verify" { "verify" } else { "explore" };
        out.push_str(&format!("| `{}` | {} | {} | {} | {} | {} |\n", text(a, "id"), text(a, "role"), text(a, "default_tier"), runs, search, sk));
    }
    out.push_str("\n## Skills\n\n| name | use it when | runs | roles |\n| :-- | :-- | :-- | :-- |\n");
    for s in &skills {
        let ro = list(s, "authorized_agents").into_iter().map(|r| format!("`{}`", r)).collect::<Vec<_>>().join(", ");
        out.push_str(&format!("| `{}` | {} | {} | {} |\n", text(s, "name"), text(s, "description"), locus_text(&text(s, "locus")), ro));
    }
    Ok(out)
}

/// Every name in the `default_access_scope.execute` of a checkout's `agents/*/AGENT.md`, with the roles that list it and what
/// grants it (spec 124 §3 item 1). The grants come from the one list beside the host capability map
/// (`delphi_engine::mcp_packs::EXECUTE_NAMES`); a name that list does not know is printed as granted by `nothing`, and
/// `delphi lint` fails it.
pub fn execute_names_markdown(repo: &std::path::Path) -> Result<String, String> {
    use delphi_engine::mcp_packs::{EXECUTE_NAMES, execute_name, skill_granted_tools};
    use serde_yaml::Value;
    let mut roles: std::collections::BTreeMap<String, Vec<String>> = EXECUTE_NAMES.iter().map(|n| (n.name.to_string(), Vec::new())).collect();
    let mut by_skill: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    let rd = std::fs::read_dir(repo.join("agents")).map_err(|e| format!("{}: {} (run it from a checkout or pass --repo)", repo.join("agents").display(), e))?;
    for entry in rd.flatten() {
        let Ok(t) = std::fs::read_to_string(entry.path().join("AGENT.md")) else { continue };
        let Some(fm) = crate::lint::frontmatter_of(&t) else { continue };
        let id = fm.get(Value::String("id".into())).and_then(Value::as_str).unwrap_or("").to_string();
        let execute = fm.get(Value::String("default_access_scope".into())).and_then(|s| s.get("execute")).and_then(Value::as_sequence).cloned().unwrap_or_default();
        for name in execute.iter().filter_map(Value::as_str) {
            roles.entry(name.to_string()).or_default().push(id.clone());
        }
        let skills = fm.get(Value::String("authorized_skills".into())).and_then(Value::as_sequence).cloned().unwrap_or_default();
        for skill in skills.iter().filter_map(Value::as_str) {
            by_skill.entry(skill.to_string()).or_default().push(id.clone());
        }
    }
    let mut out = String::new();
    out.push_str("# Execute names\n\n");
    out.push_str("<!-- Generated by `delphi docs execute-names` from agents/*/AGENT.md and the list beside the host capability map (crates/delphi-engine/src/mcp_packs.rs). Do not edit by hand: change the manifest or the list and regenerate. -->\n\n");
    out.push_str("Every name a built-in role lists in `default_access_scope.execute`, and what grants it (`specs/124` §3). A name is a label, not a permission: listing one gives a role nothing unless the daemon reads it.\n\n");
    out.push_str("- **daemon**: Delphi's daemon offers the tool or context named in the next column. Where the column says the daemon reads the name, removing the name from a manifest removes the tool; where it says the tool is offered by role id or to every role, the name only labels it.\n");
    out.push_str("- **host-only**: nothing in the daemon reads the name. It tells a host which of its own capabilities (`specs/098` §4) the role expects there; the host's permissions decide whether the role gets them.\n");
    out.push_str("- **nothing**: no code grants it. `delphi lint` fails a manifest that lists such a name.\n\n");
    out.push_str("The last column is the host capability a role's pack lists because of the name: advice to the host, never a grant.\n\n");
    out.push_str("| name | roles | granted by | what it stands for | host capability |\n| :-- | :-- | :-- | :-- | :-- |\n");
    for (name, mut ids) in roles {
        ids.sort();
        let ro = if ids.is_empty() { "(no role)".to_string() } else { ids.iter().map(|r| format!("`{}`", r)).collect::<Vec<_>>().join(", ") };
        let (by, grants, caps) = match execute_name(&name) {
            Some(n) => (n.granted_by, n.grants, n.capabilities.iter().map(|c| format!("`{}`", c)).collect::<Vec<_>>().join(", ")),
            None => ("nothing", "no tool, daemon capability or host pack", String::new()),
        };
        out.push_str(&format!("| `{}` | {} | {} | {} | {} |\n", name.replace('|', "/"), ro, by, grants, if caps.is_empty() { "none".to_string() } else { caps }));
    }
    out.push_str("\n## Tools a skill grants\n\nA daemon tool offered to a role because its manifest authorizes one of the skills below, not because of an `execute` name. None of these is an `execute` name, and `delphi lint` refuses one listed as such.\n\n");
    out.push_str("| tool | granted by any of the skills | roles |\n| :-- | :-- | :-- |\n");
    for (tool, skills) in skill_granted_tools() {
        let mut ids: Vec<String> = skills.iter().flat_map(|s| by_skill.get(*s).cloned().unwrap_or_default()).collect();
        ids.sort();
        ids.dedup();
        let ro = if ids.is_empty() { "(no role)".to_string() } else { ids.iter().map(|r| format!("`{}`", r)).collect::<Vec<_>>().join(", ") };
        out.push_str(&format!("| `{}` | {} | {} |\n", tool, skills.iter().map(|s| format!("`{}`", s)).collect::<Vec<_>>().join(", "), ro));
    }
    Ok(out)
}

pub fn completions(args: &[String]) -> i32 {
    let out = match args.first().map(String::as_str) {
        Some("bash") => bash(),
        Some("zsh") => zsh(),
        Some("fish") => fish(),
        _ => {
            eprintln!("usage: delphi completions {}", SHELLS.join("|"));
            return 2;
        }
    };
    print!("{}", out);
    0
}

/// The commands that have a word after `delphi`, plus the aliases `main` also accepts.
fn named() -> Vec<&'static Cmd> {
    CMDS.iter().filter(|c| !c.name.is_empty()).collect()
}

/// Every `--flag` that appears in a command's synopsis, in order of first appearance.
fn flags_of(c: &Cmd) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in c.synopsis.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-')) {
        if word.len() > 2 && word.starts_with("--") && !out.iter().any(|f| f == word) {
            out.push(word.to_string());
        }
    }
    out
}

/// The sub-words of a command (`bundle validate`, `kb search`): the first word of each synopsis line after the command name.
fn subcommands_of(c: &Cmd) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let prefix = format!("delphi {}", c.name);
    for line in c.synopsis.lines() {
        let Some(rest) = line.trim().strip_prefix(prefix.as_str()) else { continue };
        for part in rest.split('|') {
            let w = part.trim().trim_start_matches('[').trim_start_matches('(').split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-')).next().unwrap_or("");
            if !w.is_empty() && !w.starts_with('-') && w.chars().all(|ch| ch.is_ascii_lowercase() || ch == '-') && !out.iter().any(|s| s == w) {
                out.push(w.to_string());
            }
        }
    }
    out
}

pub fn cli_markdown() -> String {
    let mut out = String::new();
    out.push_str("# Command reference\n\n");
    out.push_str("<!-- Generated by `delphi docs cli` from the command table in crates/delphi/src/main.rs. Do not edit by hand: change the table and regenerate. -->\n\n");
    out.push_str("`delphi` with no command sets up whatever is missing, then opens the desktop app when it is installed, a display is there and this is a terminal; otherwise it runs `delphi chat`, the line-mode terminal interface. Options that name a place work on every command that touches a workspace: `--home <dir>` (default `$DELPHI_HOME`, else `~/.delphi`) and `--workspace <name>`. `delphi help <command>` and `delphi <command> --help` print the same text as this page and never create a workspace.\n\n");
    let mut group = "";
    for c in CMDS {
        if c.group != group {
            group = c.group;
            out.push_str(&format!("## {}\n\n", group));
        }
        let title = if c.name.is_empty() { "delphi".to_string() } else { format!("delphi {}", c.name) };
        let about = c.about[..1].to_uppercase() + &c.about[1..];
        out.push_str(&format!("### `{}`\n\n{}.\n\n```\n{}\n```\n\n", title, about, c.synopsis.trim_end().trim_start_matches('\n')));
        if !c.detail.is_empty() {
            out.push_str(&format!("{}\n\n", c.detail));
        }
    }
    out.push_str("## Environment\n\n| Variable | Meaning |\n| :-- | :-- |\n");
    for (k, v) in ENV {
        out.push_str(&format!("| `{}` | {} |\n", k, v));
    }
    out.push_str("\n`delphi --version` prints the release of this program.\n");
    out
}

fn roff(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('-', "\\-");
    escaped.lines().map(|l| if l.starts_with('.') || l.starts_with('\'') { format!("\\&{}", l) } else { l.to_string() }).collect::<Vec<_>>().join("\n")
}

pub fn man_page() -> String {
    let mut out = String::new();
    out.push_str(&format!(".TH DELPHI 1 \"\" \"delphi {}\" \"User Commands\"\n", env!("CARGO_PKG_VERSION")));
    out.push_str(".SH NAME\ndelphi \\- a terminal-first multi-agent working environment\n");
    out.push_str(".SH SYNOPSIS\n.B delphi\n[\\fIcommand\\fR] [\\fIoptions\\fR]\n");
    out.push_str(".SH DESCRIPTION\nWith no command, delphi sets up whatever is missing, then opens the desktop app when it is installed, a display is there and this is a terminal; otherwise it runs \\fBdelphi chat\\fR, the line-mode terminal interface. The options \\fB\\-\\-home\\fR \\fIdir\\fR and \\fB\\-\\-workspace\\fR \\fIname\\fR apply to every command that touches a workspace.\n");
    let mut group = "";
    for c in CMDS {
        if c.group != group {
            group = c.group;
            out.push_str(&format!(".SH {}\n", roff(&group.to_uppercase())));
        }
        let title = if c.name.is_empty() { "delphi".to_string() } else { format!("delphi {}", c.name) };
        out.push_str(&format!(".SS {}\n{}.\n.PP\n.nf\n{}\n.fi\n", roff(&title), roff(c.about), roff(c.synopsis.trim_end())));
        if !c.detail.is_empty() {
            out.push_str(&format!(".PP\n{}\n", roff(c.detail)));
        }
    }
    out.push_str(".SH ENVIRONMENT\n");
    for (k, v) in ENV {
        out.push_str(&format!(".TP\n.B {}\n{}\n", roff(k), roff(v)));
    }
    out
}

fn bash() -> String {
    let cmds = named();
    let names: Vec<&str> = cmds.iter().map(|c| c.name).chain(["version"]).collect();
    let mut s = String::from("# bash completion for delphi: generated by `delphi completions bash`\n_delphi() {\n    local cur=\"${COMP_WORDS[COMP_CWORD]}\" cmd=\"${COMP_WORDS[1]}\"\n    if [ \"$COMP_CWORD\" -le 1 ]; then\n");
    s.push_str(&format!("        COMPREPLY=($(compgen -W \"{} --help --version\" -- \"$cur\"))\n        return\n    fi\n    case \"$cmd\" in\n", names.join(" ")));
    for c in &cmds {
        let mut words = subcommands_of(c);
        words.extend(flags_of(c));
        words.push("--help".into());
        s.push_str(&format!("        {}) COMPREPLY=($(compgen -W \"{}\" -- \"$cur\")) ;;\n", c.name, words.join(" ")));
    }
    s.push_str("    esac\n}\ncomplete -F _delphi delphi\n");
    s
}

fn zsh() -> String {
    let cmds = named();
    let mut s = String::from("#compdef delphi\n# zsh completion for delphi: generated by `delphi completions zsh`\n_delphi() {\n    local -a commands\n    commands=(\n");
    for c in &cmds {
        s.push_str(&format!("        '{}:{}'\n", c.name, c.about.replace('\'', "'\\''").replace(':', "\\:")));
    }
    s.push_str("    )\n    if (( CURRENT == 2 )); then\n        _describe 'command' commands\n        return\n    fi\n    case \"$words[2]\" in\n");
    for c in &cmds {
        let mut words = subcommands_of(c);
        words.extend(flags_of(c));
        words.push("--help".into());
        s.push_str(&format!("        {}) compadd -- {} ;;\n", c.name, words.join(" ")));
    }
    s.push_str("    esac\n}\n_delphi \"$@\"\n");
    s
}

fn fish() -> String {
    let cmds = named();
    let mut s = String::from("# fish completion for delphi: generated by `delphi completions fish`\ncomplete -c delphi -f\n");
    for c in &cmds {
        s.push_str(&format!("complete -c delphi -n '__fish_use_subcommand' -a '{}' -d '{}'\n", c.name, c.about.replace('\'', "\\'")));
    }
    for c in &cmds {
        for sub in subcommands_of(c) {
            s.push_str(&format!("complete -c delphi -n '__fish_seen_subcommand_from {}' -a '{}'\n", c.name, sub));
        }
        for f in flags_of(c) {
            s.push_str(&format!("complete -c delphi -n '__fish_seen_subcommand_from {}' -l '{}'\n", c.name, f.trim_start_matches("--")));
        }
    }
    s
}

#[cfg(test)]
mod spec_154_intro_tests {
    /// Spec 154 AC-H1b: the reference intro and the man page no longer say bare `delphi` "opens the console"; both name the desktop
    /// app and `delphi chat`.
    #[test]
    fn spec_154_ac_h1b_reference_and_man_page_describe_bare_delphi() {
        for (what, text) in [("cli_markdown", super::cli_markdown()), ("man_page", super::man_page())] {
            assert!(!text.contains("opens the console"), "{what} still says opens the console");
            assert!(text.contains("desktop app") && text.contains("delphi chat"), "{what} names the desktop app and delphi chat");
        }
    }
}
