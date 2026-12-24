//! `delphi bundle validate|manifest` (`specs/023`): check an org bundle directory, and write its file manifest.
//!
//! Both read a directory and need no workspace and no model. `validate` changes nothing. The checks that live in the
//! engine come to `delphi-bundle` through [`Real`], so that crate stays free of the engine.

use crate::{bundle_add, bundle_fetch, bundle_init, bundle_life, bundle_pack, frontmatter, home, seed, skills_cmd, xenia_cmd};
use delphi_bundle::{Host, Options, RoleScope};
use serde_yaml::{Mapping, Value};
use std::path::{Path, PathBuf};

pub(crate) struct Real;

pub(crate) fn flag_values(args: &[String], name: &str) -> Vec<String> {
    args.iter().enumerate().filter(|(_, a)| *a == name).filter_map(|(i, _)| args.get(i + 1).cloned()).collect()
}

fn strings(fm: &Mapping, scope: &str, key: &str) -> Vec<String> {
    fm.get(Value::String(scope.into()))
        .and_then(|s| s.as_mapping())
        .and_then(|s| s.get(Value::String(key.into())))
        .and_then(|v| v.as_sequence())
        .map(|s| s.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

impl Host for Real {
    fn provenance(&self, text: &str) -> Vec<String> {
        delphi_engine::checks::provenance(text)
    }

    fn skill_errors(&self, fm: &Mapping, dir: &str) -> Vec<String> {
        skills_cmd::standard_errors(fm, dir)
    }

    fn chunk_keys(&self, org: &str, name: &str, texts: &std::collections::BTreeMap<String, String>) -> Option<std::collections::HashSet<[u8; 32]>> {
        Some(delphi_engine::bundle_vectors::chunk_keys(org, name, texts))
    }

    fn role_scope(&self, role: &str) -> Option<RoleScope> {
        let fm = frontmatter::parse(seed::builtin_agent(role)?).ok()?.frontmatter?;
        let (read, write, execute) = (strings(&fm, "default_access_scope", "read"), strings(&fm, "default_access_scope", "write"), strings(&fm, "default_access_scope", "execute"));
        // A role's tools follow from its scope: every role reads, a role with a write glob writes, and a role that may run
        // the scoped shell has Bash. The names are Claude Code's, which is what an agent file's `tools` list uses.
        let mut tools: Vec<String> = ["Read", "Grep", "Glob"].map(String::from).to_vec();
        if !write.is_empty() {
            tools.extend(["Write", "Edit"].map(String::from));
        }
        if execute.iter().any(|e| e == "shell-worktree-scoped") {
            tools.push("Bash".into());
        }
        Some(RoleScope { read, write, execute, tools })
    }
}

/// `Real` that also knows the names of one workspace (`specs/027` §6.2): its `[privacy] identifiers` and handles make
/// step 8 warn, so the author finds them before a stranger does.
pub(crate) struct Scoped {
    pub identifiers: Vec<String>,
    pub handles: Vec<String>,
}

impl Host for Scoped {
    fn provenance(&self, text: &str) -> Vec<String> {
        Real.provenance(text)
    }

    fn skill_errors(&self, fm: &Mapping, dir: &str) -> Vec<String> {
        Real.skill_errors(fm, dir)
    }

    fn chunk_keys(&self, org: &str, name: &str, texts: &std::collections::BTreeMap<String, String>) -> Option<std::collections::HashSet<[u8; 32]>> {
        Real.chunk_keys(org, name, texts)
    }

    fn role_scope(&self, role: &str) -> Option<RoleScope> {
        Real.role_scope(role)
    }

    fn identifiers(&self) -> Vec<String> {
        self.identifiers.clone()
    }

    fn roster_handles(&self) -> Vec<String> {
        self.handles.clone()
    }
}

/// The host for a command that reads a bundle directory: `Real`, with a workspace's names when one is named by
/// `--workspace` (or `DELPHI_WORKSPACE`). A name that is not a workspace is an error, never a silent plain scan.
fn host_for(args: &[String]) -> Result<Box<dyn Host>, String> {
    let Some(name) = flag(args, "--workspace").or_else(|| std::env::var("DELPHI_WORKSPACE").ok()) else { return Ok(Box::new(Real)) };
    let h = home::delphi_home(flag(args, "--home").as_deref());
    let ws = h.join("workspaces").join(&name);
    if !ws.join("config.toml").is_file() {
        return Err(format!("no workspace named `{}` in {}", name, h.display()));
    }
    let p = delphi_engine::distill::privacy(&ws);
    Ok(Box::new(Scoped { identifiers: p.identifiers, handles: p.handles }))
}

/// The workspace whose records label a bundle's files (`specs/141` §2.2): the one named (`--workspace`, `DELPHI_WORKSPACE`), else the
/// one this directory resolves to, else the default one. `None` when there is none: a page built from a workspace's records then reads
/// as every mark, and is refused.
pub(crate) fn label_workspace(home: &Path, named: Option<String>) -> Option<PathBuf> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let named = named.or_else(|| std::env::var("DELPHI_WORKSPACE").ok());
    let name = match home::resolve_workspace(home, &cwd, named) {
        home::Resolve::Found(n) => n,
        _ => crate::start::DEFAULT_WORKSPACE.to_string(),
    };
    Some(home.join("workspaces").join(name)).filter(|w| w.is_dir())
}

pub(crate) fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// Flags that take a value, so the word after one is not a positional argument.
const VALUE_FLAGS: [&str; 34] = [
    "--role", "--against", "--order", "--workspace", "--home", "--skill-roles", "--to", "-o", "--as", "--org", "--name", "--report", "--agents", "--agent-role", "--out", "--from-marketplace", "--claude-plugin", "--agents-md", "--marketplace", "--repo", "--sha", "--ref", "--owner", "--subdir", "--marketplace-name", "--bundle", "--from-xenia", "--url", "--pin", "--id", "--tags", "--review-by", "--level", "--trust",
];

/// Value flags of `connectors map` (`bundle_connect.rs`).
const CONNECTOR_FLAGS: [&str; 6] = ["--roles", "--tool", "--first-use", "--login", "--account", "--identity"];

pub(crate) fn positionals(args: &[String]) -> Vec<&String> {
    args.iter().enumerate().filter(|(i, a)| !a.starts_with("--") && a.as_str() != "-o" && (*i == 0 || !VALUE_FLAGS.contains(&args[*i - 1].as_str()) && !CONNECTOR_FLAGS.contains(&args[*i - 1].as_str()))).map(|(_, a)| a).collect()
}

const USAGE: &str = "usage: delphi bundle init <dir> --org <org> --name <name>\n       delphi bundle validate <dir> [--claude] [--against <previous dir>] [--package] [--report <file>] [--workspace <name>]\n       delphi bundle distill [<path|missions/id>...] [--workspace <name>]\n       delphi bundle import <plugin dir> [-o <new dir>] [--as <name>] [--org <org>] [--agents <role,role>] [--agent-role <agent>=<role>]...\n       delphi bundle export <name> --claude-plugin <new dir> [--strip-delphi] | --agents-md [<file>] | (<name>... --marketplace <dir> --repo <owner/repo|https url> --sha <commit> [--ref R] [--owner O] [--subdir D])\n       delphi bundle manifest <dir> [--claude]\n       delphi bundle sign <dir> [--against <previous dir>] [--home <dir>]\n       delphi bundle package <dir> [-o <file.xbundle>] [--vectors] [--no-eval] [--workspace <name>] [--home <dir>]\n       delphi bundle prereg check <file> | digest <file or dir>\n       delphi bundle add <dir or file.xbundle> | --from-marketplace <repo> <name> [--order N] [--skill-roles <skill>=<roles>] [--replace-publisher] [--no-vectors] [--no-extends] [--yes] [--dry-run]\n       delphi bundle report <name>   (counts from the event logs: citations, alignment findings, trims, vectors; never text)\n       delphi bundle connectors map <bundle> <server> --roles <role,role> --tool <name>=read|draft|write [--tool ...] [--first-use ask|allow] [--login <auth block> --account <who> --identity google]\n       delphi bundle add <record id> --from-xenia <org>/<store>   (a bundle published to a xenia store)\n       delphi bundle store <org>/<store> [--auto-update]   (list the store's bundles; update the ones added from it)\n       delphi bundle publish <dir> --to <org>/<store> --url <https git url> --pin <git-tree|git-commit>:<sha> [--subdir D] [--id <record>] [--tags a,b] [--review-by YYYY-MM-DD] [--no-verify-tree]\n       delphi bundle extends <bundle> --role <role> off|on   (turning on needs a terminal and the bundle name typed back)\n       delphi bundle trust <bundle> --level user_ratified|default   (raising needs a terminal and the bundle name typed back)\n       delphi bundle trust-source <bundle|origin> [--level user_ratified|default] [--revoke]   (trust an origin and publisher key for future updates)\n       delphi bundle add ... [--trust ratified] [--trust-source]\n       delphi bundle list | remove <name> | update [name] | rollback <name> [--to <hash>] | gc | serve [--bundle <org/name>]...   (these take --workspace <name> --home <dir>)";

/// `add`, `list` and `remove`: they change one workspace, which the caller has resolved.
pub fn run_in(home: &Path, ws: &Path, args: &[String]) -> i32 {
    let positional = positionals(args);
    // `--trust ratified` and `--trust-source` on an add are checked before anything is added, and confirmed after (`specs/024` §3.7).
    if positional.first().map(|s| s.as_str()) == Some("add") && (args.iter().any(|a| a == "--trust" || a == "--trust-source")) {
        let want = match crate::bundle_trust::at_add(args) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("delphi bundle: {}", e);
                return 2;
            }
        };
        let started = delphi_core::time::now_rfc3339();
        let rc = dispatch(home, ws, args);
        if rc != 0 || args.iter().any(|a| a == "--dry-run") {
            return rc;
        }
        return match crate::bundle_trust::after_add(ws, &started, &want, &crate::bundle_trust::tty_confirm) {
            0 => 0,
            _ => 1,
        };
    }
    dispatch(home, ws, args)
}

fn dispatch(home: &Path, ws: &Path, args: &[String]) -> i32 {
    let positional = positionals(args);
    let flag_set = |f: &str| args.iter().any(|a| a == f);
    match (positional.first().map(|s| s.as_str()), positional.get(1)) {
        (Some("add"), Some(id)) if flag(args, "--from-xenia").is_some() => crate::bundle_xenia::cli_add(home, ws, id, args),
        (Some("store"), Some(which)) => crate::bundle_xenia::cli_store(home, ws, which, args),
        (Some("add"), Some(name)) if flag(args, "--from-marketplace").is_some() => {
            let repo = flag(args, "--from-marketplace").unwrap();
            let opts = bundle_add::AddOpts { skill_roles: Default::default(), order: flag(args, "--order").and_then(|o| o.parse().ok()), dry_run: flag_set("--dry-run"), yes: flag_set("--yes"), replace_publisher: flag_set("--replace-publisher"), no_vectors: flag_set("--no-vectors"), embed_in_background: true, no_extends: flag_set("--no-extends"), extends_confirm: crate::bundle_trust::tty_confirm };
            bundle_fetch::add_from_marketplace(home, ws, &repo, name, &opts, &bundle_fetch::real_fetcher(home), &Real)
        }
        (Some("connectors"), _) => crate::bundle_connect::run(home, ws, args),
        (Some("extends"), Some(_)) => crate::bundle_extends::run(home, ws, args, &positional, &crate::bundle_trust::tty_confirm),
        (Some("trust"), _) => crate::bundle_trust::trust(ws, args, &positional, &crate::bundle_trust::tty_confirm),
        (Some("trust-source"), _) => crate::bundle_trust::trust_source(ws, args, &positional, &crate::bundle_trust::tty_confirm),
        (Some("export"), Some(_)) => crate::bundle_compat::export(home, ws, &positional[1..].iter().map(|s| s.to_string()).collect::<Vec<_>>(), args),
        (Some("add"), Some(dir)) => {
            let order = match flag(args, "--order").map(|o| o.parse::<i64>()) {
                None => None,
                Some(Ok(n)) => Some(n),
                Some(Err(_)) => {
                    eprintln!("delphi bundle: --order wants a whole number");
                    return 2;
                }
            };
            let mut skill_roles = std::collections::BTreeMap::new();
            for (i, _) in args.iter().enumerate().filter(|(_, a)| *a == "--skill-roles") {
                let Some((skill, roles)) = args.get(i + 1).and_then(|v| v.split_once('=')) else {
                    eprintln!("delphi bundle: --skill-roles wants <skill>=<role,role>");
                    return 2;
                };
                skill_roles.insert(skill.to_string(), roles.split(',').map(|r| r.trim().to_string()).filter(|r| !r.is_empty()).collect());
            }
            bundle_add::add(home, ws, Path::new(dir.as_str()), &bundle_add::AddOpts { skill_roles, order, dry_run: flag_set("--dry-run"), yes: flag_set("--yes"), replace_publisher: flag_set("--replace-publisher"), no_vectors: flag_set("--no-vectors"), embed_in_background: true, no_extends: flag_set("--no-extends"), extends_confirm: crate::bundle_trust::tty_confirm }, &Real)
        }
        (Some("update"), name) => bundle_life::update(home, ws, name.map(|s| s.as_str()), true, &Real),
        (Some("rollback"), Some(name)) => {
            let to = flag(args, "--to");
            if to.as_deref().is_some_and(|t| bundle_life::hash_prefix(t).is_none()) {
                eprintln!("delphi bundle: --to wants a bundle hash: at least 8 hex digits");
                return 2;
            }
            bundle_life::rollback(home, ws, name, to.as_deref(), true, &Real)
        }
        (Some("gc"), _) => bundle_life::gc(home, ws),
        (Some("report"), Some(name)) => crate::bundle_report::report(home, ws, name),
        (Some("serve"), _) => {
            let only: Vec<String> = args.iter().enumerate().filter(|(_, a)| *a == "--bundle").filter_map(|(i, _)| args.get(i + 1).cloned()).collect();
            delphi_engine::bundle_serve::run(home, ws, &only)
        }
        (Some("list"), _) => bundle_add::list(home, ws),
        (Some("remove"), Some(name)) => bundle_add::remove(ws, name),
        _ => {
            eprintln!("{}", USAGE);
            2
        }
    }
}

pub fn run(args: &[String]) -> i32 {
    // `args` is what follows `delphi bundle`, as for `delphi skills`.
    let positional = positionals(args);
    let usage = || {
        eprintln!("{}", USAGE);
        2
    };
    if positional.first().map(|s| s.as_str()) == Some("prereg") {
        return prereg(&positional[1..]);
    }
    let (Some(sub), Some(dir)) = (positional.first(), positional.get(1)) else { return usage() };
    let dir = dir.to_string();
    let dir = PathBuf::from(dir.as_str());
    if sub.as_str() == "init" {
        return init(&dir, args);
    }
    if !dir.is_dir() {
        eprintln!("delphi bundle: {} is not a directory", dir.display());
        return 2;
    }
    let claude = args.iter().any(|a| a == "--claude");
    let host = match host_for(args) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("delphi bundle: {}", e);
            return 2;
        }
    };
    match sub.as_str() {
        "validate" => validate(&dir, claude, args, &*host),
        "import" => crate::bundle_compat::import(&dir, args),
        "publish" => crate::bundle_xenia::cli_publish(&dir, args, &*host),
        "sign" => {
            let h = home::delphi_home(flag(args, "--home").as_deref());
            bundle_pack::sign(&dir, &xenia_cmd::key_path(&h), flag(args, "--against").map(PathBuf::from), &*host, &bundle_pack::tty_confirm)
        }
        "package" => {
            // The bundle's label (`specs/141` §2.4, the bundle row; §2.4 item 9) and held text (`specs/142` §2.5 item 4 (e)): the
            // bundle's files, `sources/` and knowledge alike, read as one output before the bundle crate is called. A labelled bundle
            // is refused, or asked for at this terminal; one that carries more of a held source than may leave is not packaged.
            let h = home::delphi_home(flag(args, "--home").as_deref());
            let ws = label_workspace(&h, flag(args, "--workspace"));
            if let Err(e) = delphi_engine::egress::check_path(&h, ws.as_deref(), &dir, delphi_engine::egress::Sink::Bundle, delphi_engine::egress::Confirm::Terminal(&mut delphi_engine::egress::terminal_yes)) {
                eprintln!("delphi bundle: the bundle {}; nothing was packaged", e);
                return 1;
            }
            if args.iter().any(|a| a == "--vectors") {
                let h = home::delphi_home(flag(args, "--home").as_deref());
                let model = match delphi_engine::embed::open_default(Some(&h)) {
                    Ok(Some(m)) => m,
                    Ok(None) => {
                        eprintln!("delphi bundle: --vectors needs an embedding model and none is installed (install one with `delphi kb model pack`, or package without --vectors: adopters then embed locally)");
                        return 1;
                    }
                    Err(e) => {
                        eprintln!("delphi bundle: the embedding model could not be opened: {}", e);
                        return 1;
                    }
                };
                match bundle_pack::add_vectors(&dir, &*host, &*model, &mut |done, total| eprint!("\rembedding {}/{} chunks", done, total)) {
                    Ok(msg) => eprintln!("\n{}", msg),
                    Err(e) => {
                        eprintln!("\ndelphi bundle: {}", e);
                        return 1;
                    }
                }
            }
            if !args.iter().any(|a| a == "--no-eval") {
                let h = home::delphi_home(flag(args, "--home").as_deref());
                if let Some(lines) = bundle_pack::record_eval(&dir, &h) {
                    eprintln!("{}", lines);
                }
            }
            bundle_pack::package(&dir, flag(args, "-o").as_deref().map(Path::new), &*host)
        }
        "manifest" => match delphi_bundle::write_manifest(&dir, claude, &Real) {
            Ok(hash) => {
                println!("wrote .delphi-bundle/files.json{}\nbundle hash {}", if claude { " and .claude-plugin/plugin.json" } else { "" }, hash);
                0
            }
            Err(e) => {
                eprintln!("delphi bundle manifest: {}", e);
                1
            }
        },
        _ => usage(),
    }
}

/// `delphi bundle prereg check <file>` prints the file's pin (`specs/027` §7.2) when it has all nine headings;
/// `delphi bundle prereg digest <file or dir>` prints a blake3 digest for the `## Task set` and `## Rubric` sections. The
/// bench runner (`dev/bench/bench.py`) calls both, so the hash it checks is the one this build computes.
fn prereg(rest: &[&String]) -> i32 {
    match (rest.first().map(|s| s.as_str()), rest.get(1)) {
        (Some("check"), Some(file)) => {
            let text = match std::fs::read_to_string(file.as_str()) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("delphi bundle: {}: {}", file, e);
                    return 2;
                }
            };
            let missing = delphi_bundle::prereg_missing(&text);
            if !missing.is_empty() {
                eprintln!("delphi bundle: {} lacks the required heading(s): {} (specs/027 §7.2)", file, missing.join(", "));
                return 1;
            }
            println!("{}", delphi_bundle::prereg_pin(&text));
            0
        }
        (Some("digest"), Some(path)) => match delphi_bundle::prereg_digest(Path::new(path.as_str())) {
            Ok(d) => {
                println!("{}", d);
                0
            }
            Err(e) => {
                eprintln!("delphi bundle: {}", e);
                2
            }
        },
        _ => {
            eprintln!("usage: delphi bundle prereg check <file> | digest <file or dir>");
            2
        }
    }
}

fn validate(dir: &Path, claude: bool, args: &[String], host: &dyn Host) -> i32 {
    let opts = Options { packaging: args.iter().any(|a| a == "--package"), claude, against: flag(args, "--against").map(PathBuf::from) };
    // The redaction report goes outside the bundle: a report inside it would be packaged with the bundle (`specs/027` §2.4).
    if let Some(path) = flag(args, "--report") {
        let path = PathBuf::from(path);
        match report_outside(dir, &path) {
            Ok(()) => {}
            Err(e) => {
                eprintln!("delphi bundle: {}", e);
                return 2;
            }
        }
        if let Err(e) = std::fs::write(&path, delphi_bundle::redaction::render(dir, host)) {
            eprintln!("delphi bundle: {}: {}", path.display(), e);
            return 2;
        }
        eprintln!("wrote the redaction report to {}; work every finding, then a person approves it before `package`", path.display());
    }
    let report = delphi_bundle::validate(dir, &opts, host);
    print!("{}", report.render(&dir.display().to_string()));
    if report.passed() { 0 } else { 1 }
}

/// `path` must not be inside `dir` (it would ship), including through a symlinked parent.
fn report_outside(dir: &Path, path: &Path) -> Result<(), String> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let (Ok(d), Ok(p)) = (dir.canonicalize(), parent.canonicalize()) else { return Err(format!("{}: the directory for the report does not exist", path.display())) };
    if p.starts_with(&d) {
        return Err(format!("{} is inside the bundle; a report there would be packaged with it. Write it beside the bundle", path.display()));
    }
    Ok(())
}

/// `delphi bundle init <dir> --org <org> --name <name>`.
fn init(dir: &Path, args: &[String]) -> i32 {
    let (Some(org), Some(name)) = (flag(args, "--org"), flag(args, "--name")) else {
        eprintln!("delphi bundle init: --org and --name are required\n{}", USAGE);
        return 2;
    };
    let h = home::delphi_home(flag(args, "--home").as_deref());
    let now = format!("{}Z", &delphi_core::time::now_rfc3339()[..19]);
    match bundle_init::init(&h, dir, &org, &name, &now) {
        Ok(files) => {
            println!("created {} ({} files); it validates as it stands", dir.display(), files.len());
            println!("{}", bundle_init::NEXT);
            0
        }
        Err(e) => {
            eprintln!("delphi bundle init: {}", e);
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn golden() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../dev/bundles/acme-platform")
    }

    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for e in fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_dir() { copy(&e.path(), &to.join(e.file_name())) } else { fs::copy(e.path(), to.join(e.file_name())).unwrap(); }
        }
    }

    #[test]
    fn the_golden_bundle_passes_with_the_real_checks_and_its_committed_hash_is_current() {
        let r = delphi_bundle::validate(&golden(), &Options { claude: true, ..Options::default() }, &Real);
        assert!(r.passed(), "{}", r.render("dev/bundles/acme-platform"));
        // Editing the fixture and forgetting `delphi bundle manifest` fails step 5 above; here the hash must be known.
        assert!(r.bundle_hash.as_deref().is_some_and(|h| h.starts_with("blake3:")), "files.json is committed and current");
        assert!(r.warns.is_empty(), "{}", r.render("x"));
    }

    #[test]
    fn the_real_provenance_check_and_the_real_role_scopes_apply() {
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        let _ = fs::remove_dir_all(t.path().join(".delphi-bundle"));
        // a knowledge file whose frontmatter breaks the real schema (author is not a role, timestamp not ISO)
        let p = t.path().join("knowledge/glossary.md");
        let text = fs::read_to_string(&p).unwrap().replacen("author: operator", "author: wizard", 1).replacen("2026-09-12T10:00:00Z", "yesterday", 1);
        fs::write(&p, text).unwrap();
        // a skill that asks for the shell on a role that has none
        let s = t.path().join("skills/migration-plan/SKILL.md");
        fs::write(&s, fs::read_to_string(&s).unwrap().replacen("[\"read:all\"]", "[\"read:all\",\"shell:scoped_scripts\"]", 1)).unwrap();
        let r = delphi_bundle::validate(t.path(), &Options::default(), &Real);
        let all: Vec<String> = r.fails.iter().map(|f| format!("{} {}", f.at, f.msg)).collect();
        assert!(all.iter().any(|f| f.contains("knowledge/glossary.md") && f.contains("author `wizard`")), "{:#?}", all);
        assert!(all.iter().any(|f| f.contains("knowledge/glossary.md") && f.contains("ISO-8601")), "{:#?}", all);
        assert!(all.iter().any(|f| f.contains("skills/migration-plan") && f.contains("architect role's scope")), "{:#?}", all);
    }

    #[test]
    fn built_in_roles_have_scopes_and_tools_an_agent_list_is_intersected_with() {
        let b = Real.role_scope("builder").unwrap();
        assert!(b.tools.contains(&"Bash".to_string()) && b.tools.contains(&"Write".to_string()) && b.write.contains(&"@worktree/**".to_string()));
        let rt = Real.role_scope("red-team").unwrap();
        assert!(!rt.tools.contains(&"Bash".to_string()), "red-team has no shell");
        assert!(Real.role_scope("librarian").is_none(), "an unbuilt role is unknown, not guessed");
    }

    /// The golden bundle with a vector cache of its real chunk keys (all of them, or half), plus `foreign` keys that no text makes.
    fn with_cache(own_all: bool, foreign: usize) -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        let texts = delphi_bundle::Tree::open(t.path()).texts("knowledge/", ".md");
        let mut keys: Vec<[u8; 32]> = delphi_engine::bundle_vectors::chunk_keys("acme", "acme-platform", &texts).into_iter().collect();
        keys.sort();
        if !own_all {
            keys.truncate(keys.len() / 2);
        }
        keys.extend((0..foreign).map(|i| *blake3::hash(&[i as u8, 7]).as_bytes()));
        let entries: Vec<_> = keys.iter().map(|k| (*k, vec![vec![0.5f32, 0.5]])).collect();
        let file = "m-2-1-2.dlphvec";
        fs::create_dir_all(t.path().join("vectors")).unwrap();
        fs::write(t.path().join("vectors").join(file), delphi_engine::embed::vectors::VecCache::serialize("m", 2, "1", &entries)).unwrap();
        let index = format!("{{\"vectors\":1,\"caches\":[{{\"file\":\"{}\",\"model_id\":\"m\",\"dim\":2,\"embedding_format\":\"1\",\"chunker_version\":\"2\",\"chunks\":{},\"windows\":{},\"dtype\":\"f32\"}}]}}\n", file, entries.len(), entries.len());
        fs::write(t.path().join("vectors/index.json"), index).unwrap();
        let toml = fs::read_to_string(t.path().join("bundle.toml")).unwrap();
        fs::write(t.path().join("bundle.toml"), toml.replacen("knowledge = true", "knowledge = true\nvectors = true", 1)).unwrap();
        delphi_bundle::write_manifest(t.path(), true, &Real).unwrap();
        t
    }

    #[test]
    fn the_real_chunker_lets_step_12_check_that_a_caches_keys_come_from_the_bundles_own_text() {
        let own = with_cache(true, 0);
        let r = delphi_bundle::validate(own.path(), &Options { claude: true, ..Options::default() }, &Real);
        assert!(r.passed() && r.warns.is_empty(), "{}", r.render("x"));
        assert!(r.notes.iter().all(|n| !n.msg.contains("cannot chunk")), "the check really ran");
        // keys no chunk of the text makes: more than 1% fails, as built from other text
        let foreign = with_cache(true, 5);
        let r = delphi_bundle::validate(foreign.path(), &Options { claude: true, ..Options::default() }, &Real);
        assert!(r.fails.iter().any(|f| f.step == 12 && f.msg.contains("built from other text")), "{}", r.render("x"));
        // half the chunks and none foreign is a cache that covers less, which is fine
        let half = with_cache(false, 0);
        assert!(delphi_bundle::validate(half.path(), &Options { claude: true, ..Options::default() }, &Real).passed());
    }

    #[test]
    fn the_command_line_validates_writes_the_manifest_and_refuses_a_bad_directory() {
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let d = t.path().to_str().unwrap();
        assert_eq!(run(&args(&["validate", d, "--claude"])), 0);
        assert_eq!(run(&args(&["manifest", d, "--claude"])), 0);
        assert_eq!(run(&args(&["validate", d, "--claude", "--package"])), 0);
        fs::write(t.path().join("README.md"), "changed\n").unwrap();
        assert_eq!(run(&args(&["validate", d])), 1, "a changed file no longer matches files.json");
        assert_eq!(run(&args(&["validate"])), 2);
        assert_eq!(run(&args(&["frobnicate", d])), 2);
        assert_eq!(run(&args(&["validate", "/nonexistent-bundle-dir"])), 2);
    }

    /// A model that puts each text at a point set by its bytes; enough for a cache to be built, written and read back.
    struct Words;
    impl delphi_engine::embed::Embedder for Words {
        fn model_id(&self) -> &str {
            "words-test"
        }
        fn dim(&self) -> usize {
            4
        }
        fn min_similarity(&self) -> f32 {
            0.0
        }
        fn embed_documents(&self, t: &[String]) -> Result<Vec<Vec<f32>>, String> {
            Ok(t.iter().map(|s| (0..4).map(|i| s.bytes().filter(|b| *b as usize % 4 == i).count() as f32 + 1.0).collect()).collect())
        }
        fn embed_query(&self, t: &str) -> Result<Vec<f32>, String> {
            Ok(self.embed_documents(&[t.to_string()])?.remove(0))
        }
    }

    #[test]
    fn package_vectors_writes_a_cache_that_passes_step_12_and_declares_the_section() {
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        let toml = fs::read_to_string(t.path().join("bundle.toml")).unwrap();
        assert!(!toml.contains("vectors"), "the golden bundle ships none");
        let msg = bundle_pack::add_vectors(t.path(), &Real, &Words, &mut |_, _| {}).unwrap();
        assert!(msg.contains("words-test") && msg.contains("not Delphi's default embedder"), "{}", msg);
        assert!(fs::read_to_string(t.path().join("bundle.toml")).unwrap().contains("[sections]\nvectors = true\n"));
        let index: serde_json::Value = serde_json::from_str(&fs::read_to_string(t.path().join("vectors/index.json")).unwrap()).unwrap();
        let file = index["caches"][0]["file"].as_str().unwrap().to_string();
        assert!(t.path().join("vectors").join(&file).is_file());
        // the manifest is regenerated as `package` does, then the real checks (the real chunker) accept the keys
        delphi_bundle::write_manifest(t.path(), true, &Real).unwrap();
        let r = delphi_bundle::validate(t.path(), &Options { claude: true, packaging: true, ..Options::default() }, &Real);
        assert!(r.passed(), "{}", r.render("x"));
        assert!(r.notes.iter().all(|n| !n.msg.contains("cannot chunk")), "step 12 really checked the keys");
        // running it again replaces the same cache and keeps the index single
        bundle_pack::add_vectors(t.path(), &Real, &Words, &mut |_, _| {}).unwrap();
        let again: serde_json::Value = serde_json::from_str(&fs::read_to_string(t.path().join("vectors/index.json")).unwrap()).unwrap();
        assert_eq!(again["caches"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn prereg_check_prints_the_pin_and_refuses_a_file_without_all_nine_headings() {
        let t = tempfile::tempdir().unwrap();
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let f = t.path().join("prereg.md");
        fs::write(&f, "## Hypotheses\nx\n").unwrap();
        assert_eq!(run(&args(&["prereg", "check", f.to_str().unwrap()])), 1);
        let full: String = delphi_bundle::PREREG_HEADINGS.iter().map(|h| format!("## {}\nx\n", h)).collect();
        fs::write(&f, &full).unwrap();
        assert_eq!(run(&args(&["prereg", "check", f.to_str().unwrap()])), 0);
        assert_eq!(run(&args(&["prereg", "check", "/nonexistent-prereg.md"])), 2);
        assert_eq!(run(&args(&["prereg", "digest", t.path().to_str().unwrap()])), 0);
        assert_eq!(run(&args(&["prereg"])), 2);
    }

    /// `specs/142` AC-9 and AC-27, a bundle: a knowledge file that quotes 400 characters of a held source no record names, or ten files
    /// that each quote 290 characters of it, stop `package` before the bundle crate is called, and no archive is written; the same
    /// bundle without them packages.
    #[test]
    fn a_bundle_whose_files_quote_a_held_source_is_not_packaged() {
        let home = tempfile::tempdir().unwrap();
        let text: String = (0..300).map(|i| format!("Held sentence {i:03} runs on and on. ")).collect();
        let held = home.path().join("library/sources/held-a");
        fs::create_dir_all(&held).unwrap();
        fs::write(held.join("meta.json"), serde_json::json!({"type": "webpage", "title": "Held", "licence": "unknown", "capture_level": "full", "text_held": true}).to_string()).unwrap();
        fs::write(held.join("source.md"), &text).unwrap();
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let out_dir = tempfile::tempdir().unwrap();
        let out = out_dir.path().join("held.xbundle");
        let package = |dir: &Path| run(&args(&["package", dir.to_str().unwrap(), "--home", home.path().to_str().unwrap(), "--no-eval", "-o", out.to_str().unwrap()]));
        let one = tempfile::tempdir().unwrap();
        copy(&golden(), one.path());
        fs::write(one.path().join("knowledge/copied.md"), format!("# Copied\n\n{}\n", text.chars().skip(10).take(400).collect::<String>())).unwrap();
        assert_eq!(package(one.path()), 1);
        assert!(!out.exists(), "nothing was packaged");
        let ten = tempfile::tempdir().unwrap();
        copy(&golden(), ten.path());
        for k in 0..10 {
            fs::write(ten.path().join(format!("knowledge/q{k}.md")), format!("# Q{k}\n\n{}\n", text.chars().skip(k * 600).take(290).collect::<String>())).unwrap();
        }
        assert_eq!(package(ten.path()), 1, "ten quotations under the run bound pass the aggregate cap together");
        assert!(!out.exists());
        let clean = tempfile::tempdir().unwrap();
        copy(&golden(), clean.path());
        assert_eq!(package(clean.path()), 0);
        assert!(out.is_file());
    }

    /// `specs/141` AC-5 and AC-17 (the package half): a bundle that holds a copy of a labelled library page, renamed and with its line
    /// removed, is refused by the label check before any `delphi-bundle` function runs: no archive, and not even `files.json` is written.
    #[test]
    fn a_bundle_with_a_labelled_page_is_refused_before_the_bundle_crate_runs() {
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w");
        fs::create_dir_all(&ws).unwrap();
        let src = home.path().join("library/sources/mine-a");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("meta.json"), serde_json::json!({"id": "mine-a", "type": "document", "title": "Mine", "private": true, "capture_level": "full"}).to_string()).unwrap();
        fs::write(src.join("source.md"), "# Mine\n\nA private note.\n").unwrap();
        let pages = home.path().join("library/pages");
        fs::create_dir_all(&pages).unwrap();
        let body: String = (0..20).map(|i| format!("Line {i:02} of a page built from a private note. ")).collect();
        fs::write(pages.join("mine.json"), serde_json::json!({"kind": "topic_page", "material": [{"id": "s-mine-a"}]}).to_string()).unwrap();
        fs::write(pages.join("mine.md"), format!("---\ntitle: Mine\n---\n\n{body}\n")).unwrap();
        delphi_engine::label::relabel(home.path(), &ws, None).unwrap();
        assert!(fs::read_to_string(pages.join("mine.md")).unwrap().contains("> Handling: PRIVATE (LIBRARY)"));
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        let _ = fs::remove_dir_all(t.path().join(".delphi-bundle"));
        fs::write(t.path().join("knowledge/renamed.md"), format!("# Renamed\n\n{body}\n")).unwrap();
        let out_dir = tempfile::tempdir().unwrap();
        let out = out_dir.path().join("b.xbundle");
        let a: Vec<String> = ["package", t.path().to_str().unwrap(), "--home", home.path().to_str().unwrap(), "--no-eval", "-o", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        assert_eq!(run(&a), 1);
        assert!(!out.exists(), "nothing was packaged");
        assert!(!t.path().join(".delphi-bundle/files.json").exists(), "no bundle-crate function ran");
        // without the copy, the same bundle packages
        fs::remove_file(t.path().join("knowledge/renamed.md")).unwrap();
        assert_eq!(run(&a), 0);
        assert!(out.is_file());
    }

    #[test]
    fn package_records_the_retrieval_numbers_without_changing_the_bundle_hash_and_never_blocks() {
        let home = tempfile::tempdir().unwrap();
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        delphi_bundle::write_manifest(t.path(), true, &Real).unwrap();
        let hash_before = delphi_bundle::validate(t.path(), &Options { claude: true, packaging: true, ..Options::default() }, &Real).bundle_hash;
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let out_dir = tempfile::tempdir().unwrap();
        let out = out_dir.path().join("evalpack.xbundle");
        let code = run(&args(&["package", t.path().to_str().unwrap(), "--home", home.path().to_str().unwrap(), "-o", out.to_str().unwrap()]));
        assert_eq!(code, 0, "advisory: numbers below the thresholds would not block either");
        let rec = fs::read_to_string(t.path().join(".delphi-bundle/eval.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&rec).unwrap();
        assert!(v["recall_at_10"].is_number() && v["mrr"].is_number() && v["mode"] == "lexical" && v["embedder"].is_null(), "{}", rec);
        let hash_after = delphi_bundle::validate(t.path(), &Options { claude: true, packaging: true, ..Options::default() }, &Real).bundle_hash;
        assert_eq!(hash_before, hash_after, "eval.json is not listed in files.json");
        assert!(delphi_engine::bundle_eval::summary_line(&rec).unwrap().contains("publisher-reported"));
        let inspected = delphi_bundle::inspect(t.path(), &Options { claude: true, ..Options::default() }, &Real);
        assert_eq!(inspected.summary.eval_record.as_deref(), Some(rec.as_str()), "the add summary can show it");
        // --no-eval leaves no record
        fs::remove_file(t.path().join(".delphi-bundle/eval.json")).unwrap();
        assert_eq!(run(&args(&["package", t.path().to_str().unwrap(), "--no-eval", "--home", home.path().to_str().unwrap(), "-o", out.to_str().unwrap()])), 0);
        assert!(!t.path().join(".delphi-bundle/eval.json").exists());
    }

    #[test]
    fn packaging_a_public_bundle_asks_once_about_its_sources_and_records_the_acknowledgement() {
        use crate::bundle_licence::Notice;
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        let toml = fs::read_to_string(t.path().join("bundle.toml")).unwrap();
        fs::write(t.path().join("bundle.toml"), toml.replacen("[bundle]\n", "[bundle]\ndistribution = \"public\"\n", 1)).unwrap();
        delphi_bundle::write_manifest(t.path(), true, &Real).unwrap();
        let out_dir = tempfile::tempdir().unwrap();
        let out = out_dir.path().join("pub-licence.xbundle");
        // no terminal (or a no): no archive, no report, a non-zero exit
        let no_tty = |_: &Notice| -> Result<bool, String> { Err("a human act".into()) };
        assert_ne!(bundle_pack::package_confirmed(t.path(), Some(&out), &Real, &no_tty), 0);
        let declined = |_: &Notice| -> Result<bool, String> { Ok(false) };
        assert_ne!(bundle_pack::package_confirmed(t.path(), Some(&out), &Real, &declined), 0);
        assert!(!out.exists() && !t.path().join(".delphi-bundle/report.json").exists());
        // the confirmation shows the ids and classes, then the archive is written and the ids are recorded
        let seen = std::cell::RefCell::new(String::new());
        let yes = |n: &Notice| -> Result<bool, String> {
            *seen.borrow_mut() = n.text.clone();
            Ok(true)
        };
        assert_eq!(bundle_pack::package_confirmed(t.path(), Some(&out), &Real, &yes), 0);
        assert!(out.is_file() && seen.borrow().contains("acme-runbook-notes  (internal)"), "{}", seen.borrow());
        let rep: serde_json::Value = serde_json::from_str(&fs::read_to_string(t.path().join(".delphi-bundle/report.json")).unwrap()).unwrap();
        let ids: Vec<&str> = rep["licence_acknowledged"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
        assert!(ids.contains(&"acme-runbook-notes") && rep["licence_acknowledged_at"].is_string(), "{}", rep);
        assert!(rep["licence_acknowledged"].as_array().unwrap().iter().all(|a| a["class"].is_string()));
        // the report is not part of the bundle's identity
        assert!(delphi_bundle::validate(t.path(), &Options { claude: true, packaging: true, ..Options::default() }, &Real).passed());
        // an internal bundle is not asked on `package`
        let t2 = tempfile::tempdir().unwrap();
        copy(&golden(), t2.path());
        let out2 = out_dir.path().join("int-licence.xbundle");
        assert_eq!(bundle_pack::package_confirmed(t2.path(), Some(&out2), &Real, &no_tty), 0);
    }

    #[test]
    fn package_vectors_refuses_without_a_model_and_a_bundle_that_is_not_well_formed() {
        let home = tempfile::tempdir().unwrap();
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // no model is installed under a fresh home (and none is embedded in a test build)
        let out_dir = tempfile::tempdir().unwrap();
        let code = run(&args(&["package", t.path().to_str().unwrap(), "--vectors", "--home", home.path().to_str().unwrap(), "-o", out_dir.path().join("x.xbundle").to_str().unwrap()]));
        assert_eq!(code, 1);
        assert!(!t.path().join("vectors").exists(), "nothing was written");
        fs::write(t.path().join("bundle.toml"), "not toml [").unwrap();
        assert!(bundle_pack::add_vectors(t.path(), &Real, &Words, &mut |_, _| {}).unwrap_err().contains("not well-formed"));
    }

    #[test]
    fn validate_report_writes_the_report_outside_the_bundle_and_refuses_a_path_inside_it() {
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        let out = tempfile::tempdir().unwrap();
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let d = t.path().to_str().unwrap();
        let report = out.path().join("redaction.md");
        assert_eq!(run(&args(&["validate", d, "--claude", "--report", report.to_str().unwrap()])), 0);
        let md = fs::read_to_string(&report).unwrap();
        assert!(md.starts_with("# Redaction report: acme/acme-platform 1.4.0") && md.contains("| – | none |"), "{}", md);
        // inside the bundle, directly or through a subdirectory, it would be packaged
        for inside in [t.path().join("report.md"), t.path().join("knowledge/report.md")] {
            assert_eq!(run(&args(&["validate", d, "--report", inside.to_str().unwrap()])), 2);
            assert!(!inside.exists());
        }
        // a symlinked parent that leads back into the bundle is the same place
        let link = out.path().join("back");
        std::os::unix::fs::symlink(t.path().join("knowledge"), &link).unwrap();
        assert_eq!(run(&args(&["validate", d, "--report", link.join("r.md").to_str().unwrap()])), 2);
        assert!(!t.path().join("knowledge/r.md").exists());
    }

    #[test]
    fn a_named_workspaces_identifiers_and_handles_become_warnings_and_an_unknown_workspace_is_an_error() {
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w");
        fs::create_dir_all(&ws).unwrap();
        fs::write(ws.join("config.toml"), "[privacy]\nidentifiers = [\"project-heron\"]\nhandles = [\"jessevondoom\"]\n").unwrap();
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        let p = t.path().join("knowledge/glossary.md");
        fs::write(&p, fs::read_to_string(&p).unwrap() + "\nHeron is project-heron, kept by jessevondoom.\n").unwrap();
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let a = args(&["validate", t.path().to_str().unwrap(), "--workspace", "w", "--home", home.path().to_str().unwrap()]);
        let host = host_for(&a).unwrap();
        let r = delphi_bundle::validate(t.path(), &Options::default(), &*host);
        assert!(r.warns.iter().any(|w| w.step == 8 && w.msg.contains("project-heron")) && r.warns.iter().any(|w| w.step == 8 && w.msg.contains("jessevondoom")), "{}", r.render("x"));
        let none = args(&["validate", t.path().to_str().unwrap(), "--workspace", "nope", "--home", home.path().to_str().unwrap()]);
        assert_eq!(run(&none), 2);
    }

    #[test]
    fn init_through_the_command_line_makes_a_bundle_that_validates_and_never_overwrites() {
        let t = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let dir = t.path().join("kit");
        let d = dir.to_str().unwrap();
        let h = home.path().to_str().unwrap();
        assert_eq!(run(&args(&["init", d, "--org", "acme", "--name", "kit", "--home", h])), 0);
        assert_eq!(run(&args(&["validate", d])), 0);
        assert_eq!(run(&args(&["init", d, "--org", "acme", "--name", "kit", "--home", h])), 2, "a second init refuses");
        assert_eq!(run(&args(&["init", d, "--home", h])), 2, "--org and --name are required");
    }


    /// specs/027 §12 AC-A1-1 (`package_vectors_round_trip`), through the commands: with a small real model installed (the packed
    /// BERT of `embed::local::test_model`, one file copied into each home, since every build draws new weights),
    /// `delphi bundle package --vectors` writes a cache into a real `.xbundle`, and `add` of that archive on another home accepts
    /// it after the spot check. A cache with one vector altered inside the deterministic sample is rejected whole, on every
    /// fresh home it is added to.
    #[test]
    fn spec_027_ac_a1_1_package_vectors_then_add_on_another_home_with_a_small_real_model() {
        use crate::bundle_add::{add, AddOpts};
        use delphi_core::bundles;
        use delphi_engine::embed::vectors::VecCache;
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let models = tempfile::tempdir().unwrap();
        let model = models.path().join("embed.dlphmdl");
        delphi_engine::embed::local::test_model::write_packed(&model);
        let install = |home: &Path| {
            fs::create_dir_all(home.join("models")).unwrap();
            fs::copy(&model, home.join(delphi_engine::embed::HOME_MODEL)).unwrap();
        };
        let opts = || AddOpts { skill_roles: Default::default(), order: None, dry_run: false, yes: false, replace_publisher: false, no_vectors: false, embed_in_background: false, no_extends: false, extends_confirm: crate::bundle_trust::tty_confirm };
        // A fresh adopter: a home with the same model installed and one empty workspace.
        let fresh = || {
            let home = tempfile::tempdir().unwrap();
            install(home.path());
            let ws = home.path().join("workspaces/w");
            fs::create_dir_all(ws.join("local")).unwrap();
            (home, ws)
        };
        let status_of = |home: &Path, ws: &Path| {
            let entries = bundles::read(ws).unwrap().bundle;
            assert_eq!(entries.len(), 1);
            delphi_engine::bundle_vectors::statuses(home, ws, &entries).remove(&entries[0].id()).unwrap()
        };

        // The publisher packages with --vectors.
        let publisher = tempfile::tempdir().unwrap();
        install(publisher.path());
        let t = tempfile::tempdir().unwrap();
        copy(&golden(), t.path());
        let out_dir = tempfile::tempdir().unwrap();
        let archive = out_dir.path().join("acme-platform.xbundle");
        let d = t.path().to_str().unwrap();
        assert_eq!(run(&args(&["package", d, "--vectors", "--no-eval", "--home", publisher.path().to_str().unwrap(), "-o", archive.to_str().unwrap()])), 0);
        let index: serde_json::Value = serde_json::from_str(&fs::read_to_string(t.path().join("vectors/index.json")).unwrap()).unwrap();
        let cache = &index["caches"][0];
        assert_eq!((cache["model_id"].as_str(), cache["dtype"].as_str()), (Some("tiny-q8"), Some("f32")), "{}", index);
        let file = cache["file"].as_str().unwrap().to_string();
        assert!(archive.is_file());

        // `add` of the archive on another home: verified by the spot check and applied, nothing left to embed.
        let (home, ws) = fresh();
        assert_eq!(add(home.path(), &ws, &archive, &opts(), &Real), 0);
        let s = status_of(home.path(), &ws);
        assert!(s.shipped && s.rejected.is_empty() && s.total > 0 && s.complete(), "{:?}", s);
        // The victim below is chosen from a sample computed over the cache's keys; production draws it from the keys the adopter
        // can reach. Checked, not assumed: on the adopter, every key of the cache is reachable, so the two are the same set.
        let entry = bundles::read(&ws).unwrap().bundle.remove(0);
        let adopted = bundles::cache_dir(home.path(), &entry.org, &entry.name, &entry.hash);
        let all: Vec<[u8; 32]> = VecCache::parse(&fs::read(t.path().join("vectors").join(&file)).unwrap()).unwrap().entries().map(|(k, _)| *k).collect();
        let mut reachable = delphi_engine::bundle_vectors::reachable_keys(&adopted, &entry.org, &entry.name, &fs::read(t.path().join("vectors").join(&file)).unwrap());
        reachable.sort();
        let mut sorted = all.clone();
        sorted.sort();
        assert!(!reachable.is_empty() && reachable == sorted, "every key of the shipped cache is reachable on the adopter ({} of {})", reachable.len(), all.len());

        // The rejection leg, through an archive. One vector is turned around and the bundle packaged again (without --vectors,
        // so the altered cache ships). The spot check's sample is seeded by the bundle hash, which the altered bytes change,
        // so the victim is chosen by computing that sample with the production function (`spot_check_sample`) for each
        // candidate's packaged hash, never by watching which one is rejected.
        let original = fs::read(t.path().join("vectors").join(&file)).unwrap();
        let entries: Vec<_> = VecCache::parse(&original).unwrap().entries().map(|(k, v)| (*k, v.clone())).collect();
        let keys: Vec<[u8; 32]> = entries.iter().map(|(k, _)| *k).collect();
        let hex = |k: &[u8; 32]| k.iter().map(|b| format!("{:02x}", b)).collect::<String>();
        let tampered = out_dir.path().join("tampered.xbundle");
        let mut victim = None;
        for (i, (key, _)) in entries.iter().enumerate() {
            let mut altered = entries.clone();
            altered[i].1.iter_mut().for_each(|w| w.iter_mut().for_each(|x| *x = -*x));
            fs::write(t.path().join("vectors").join(&file), VecCache::serialize("tiny-q8", 64, delphi_engine::kb::EMBED_FORMAT, &altered)).unwrap();
            assert_eq!(run(&args(&["package", d, "--no-eval", "--home", publisher.path().to_str().unwrap(), "-o", tampered.to_str().unwrap()])), 0);
            let hash = delphi_bundle::bundle_hash(&fs::read(t.path().join(".delphi-bundle/files.json")).unwrap());
            if delphi_engine::bundle_vectors::spot_check_sample(&keys, &hash).contains(key) {
                victim = Some((*key, hash));
                break;
            }
        }
        let (victim, hash) = victim.expect("some chunk falls in the sample (at least 20 do, or all of them)");
        // The tampered archive has the same text, so the adopter reaches the same keys: the sample was computed over them.
        let mut reachable_after = delphi_engine::bundle_vectors::reachable_keys(&adopted, &entry.org, &entry.name, &fs::read(t.path().join("vectors").join(&file)).unwrap());
        reachable_after.sort();
        assert_eq!(reachable_after, sorted, "the altered cache's keys are all reachable too");
        for _ in 0..3 {
            let (home, ws) = fresh();
            assert_eq!(add(home.path(), &ws, &tampered, &opts(), &Real), 0, "a rejected cache never refuses the bundle");
            assert_eq!(bundles::read(&ws).unwrap().bundle[0].hash, hash, "the archive added is the one whose sample was computed");
            let s = status_of(home.path(), &ws);
            assert!(!s.shipped && s.rejected.len() == 1, "the whole cache is rejected: {:?}", s);
            assert_eq!(s.rejected[0].failing, vec![hex(&victim)]);
            assert_eq!(s.done, 0, "not one vector of the rejected cache was applied: {:?}", s);
        }
    }
}
