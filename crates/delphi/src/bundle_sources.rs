//! `delphi bundle sources add <dir> <source-id>...` (`specs/027` §2.3a, `specs/023` §2.1, `specs/055` §7; slice SK7).
//!
//! Copies library sources into a bundle's `sources/` with their licence record. Licence is information: nothing is refused
//! for it, and the confirmation happens where the bundle leaves the org (`package` for a `public` bundle, `publish`; see
//! `bundle_licence.rs`). The one refusal is a source flagged `private`. Inside an agent seat the command is refused: an
//! agent cannot export a source (`specs/055` §10).

use crate::bundle_cmd::Real;
use delphi_bundle::{Options, Report};
use delphi_engine::library::Library;
use std::path::Path;

const USAGE: &str = "usage: delphi bundle sources add <dir> <source-id>... [--replace] [--home <dir>]\n       delphi bundle sources hosts add <dir> <host> [--home <dir>]";

/// What `hosts add` writes for `host`, from the operator's own list (`specs/098` §20.10 D2): `Ok(None)` for a block, `Ok(Some(kind))`
/// for a trust entry, `Err` when the operator's list says neither. A host the operator rejected is published only as a block.
fn from_own_list(home: &Path, host: &str) -> Result<Option<String>, String> {
    let text = std::fs::read_to_string(delphi_engine::operator_sources::file(home)).unwrap_or_default();
    let own = delphi_adapter::research::trusted::TrustedList::parse("", Some(&text)).map_err(|e| format!("your own list does not parse: {e}"))?;
    if own.blocks(host) {
        return Ok(None);
    }
    match own.sources().find(|s| s.host.trim().trim_end_matches('.').eq_ignore_ascii_case(host)) {
        Some(s) if !s.kind.is_empty() => Ok(Some(s.kind.clone())),
        Some(_) => Err(format!("`{host}` is on your own list with no kind; trust it again with `delphi sources trust {host} --kind <kind>` first")),
        None => Err(format!("`{host}` is not on your own list: trust or reject it first with `delphi sources`")),
    }
}

/// `delphi bundle sources hosts add <dir> <host>`: copy one entry of the operator's own list into the bundle's
/// `sources/trusted-hosts.toml`. Choosing what to publish is the operator's act (`specs/023` §2.1), so it is refused at an agent seat.
pub fn hosts_add(home: &Path, dir: &Path, host: &str) -> i32 {
    let fail = |m: String| {
        eprintln!("delphi bundle sources hosts add: {m}");
        2
    };
    if !dir.join("bundle.toml").is_file() {
        return fail(format!("{} has no bundle.toml (start one with `delphi bundle init`)", dir.display()));
    }
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let kind = match from_own_list(home, &host) {
        Ok(k) => k,
        Err(m) => return fail(m),
    };
    if let Some(why) = delphi_core::source_hosts::entry_refusal(&host, kind.is_some()) {
        return fail(format!("`{host}` is {why}"));
    }
    let path = dir.join(delphi_core::source_hosts::ORG_HOSTS_FILE);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    match delphi_core::source_hosts::parse_org_hosts(&old) {
        Ok(v) if v.iter().any(|h| h.host == host) => return fail(format!("`{host}` is already in {}", delphi_core::source_hosts::ORG_HOSTS_FILE)),
        Ok(_) => {}
        Err(e) => return fail(format!("{} does not parse; fix it first: {}", delphi_core::source_hosts::ORG_HOSTS_FILE, e.join("; "))),
    }
    let entry = match &kind {
        Some(k) => format!("[[host]]\nhost = \"{host}\"\nkind = \"{k}\"\n"),
        None => format!("[[host]]\nhost = \"{host}\"\nblock = true\n"),
    };
    let sep = if old.is_empty() || old.ends_with("\n\n") { "" } else if old.ends_with('\n') { "\n" } else { "\n\n" };
    let new = format!("{old}{sep}{entry}");
    if let Err(e) = delphi_core::source_hosts::parse_org_hosts(&new) {
        return fail(e.join("; "));
    }
    if let Some(p) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(p) {
            return fail(e.to_string());
        }
    }
    if let Err(e) = std::fs::write(&path, new) {
        return fail(format!("{}: {e}", path.display()));
    }
    if let Err(e) = declare_section(dir) {
        return fail(e);
    }
    match &kind {
        Some(k) => println!("{host}: added as trusted ({k}), observed-only; installs of this bundle show it as `trusted · vouched by <org>`"),
        None => println!("{host}: added as blocked (you rejected it); installs of this bundle block it unless their operator trusts it"),
    }
    if dir.join(".delphi-bundle/files.json").is_file() {
        match delphi_bundle::write_manifest(dir, dir.join(".claude-plugin").is_dir(), &Real) {
            Ok(h) => println!("files.json refreshed ({}); sign the bundle again if it was signed", h),
            Err(e) => eprintln!("delphi bundle sources hosts add: files.json is stale and could not be refreshed: {}", e),
        }
    }
    let report = delphi_bundle::validate(dir, &Options::default(), &Real);
    for f in report.fails.iter().filter(|f| f.at.starts_with("sources/")) {
        eprintln!("validate: {} {}", f.at, f.msg);
    }
    0
}

fn source_lines(r: &Report) -> Vec<String> {
    r.warns.iter().filter(|w| w.msg.starts_with("source-")).map(|w| w.msg.clone()).collect()
}

/// Turn `[sections] sources` on in `bundle.toml` (a bundle with a `sources/` directory that does not declare it fails validation).
fn declare_section(dir: &Path) -> Result<(), String> {
    let path = dir.join("bundle.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("bundle.toml: {}", e))?;
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("bundle.toml: {}", e))?;
    if doc.get("sections").is_none() {
        doc["sections"] = toml_edit::table();
    }
    let sections = doc["sections"].as_table_like_mut().ok_or("bundle.toml: [sections] is not a table")?;
    if sections.get("sources").and_then(|v| v.as_bool()) == Some(true) {
        return Ok(());
    }
    sections.insert("sources", toml_edit::value(true));
    std::fs::write(&path, doc.to_string()).map_err(|e| format!("bundle.toml: {}", e))
}

pub fn add(lib: &Library, dir: &Path, ids: &[String], replace: bool) -> i32 {
    if !dir.join("bundle.toml").is_file() {
        eprintln!("delphi bundle sources add: {} has no bundle.toml (start one with `delphi bundle init`)", dir.display());
        return 2;
    }
    let mut failed = 0;
    let mut copied = 0;
    // the bundle row (`specs/141` §2.4): an internal source is copied only when you confirm at this terminal
    for (id, r) in lib.export_to_bundle_with(dir, ids, replace, delphi_engine::egress::Confirm::Terminal(&mut delphi_engine::egress::terminal_yes)) {
        match r {
            Ok(e) => {
                copied += 1;
                println!("{}: copied ({}, licence {}, {} bytes of text, {} asset(s))", id, e.level.as_str(), e.licence, e.text_bytes, e.assets);
            }
            Err(why) => {
                failed += 1;
                eprintln!("{}: not copied: {}", id, why);
            }
        }
    }
    if copied > 0 {
        if let Err(e) = declare_section(dir) {
            eprintln!("delphi bundle sources add: {}", e);
            return 1;
        }
        if dir.join(".delphi-bundle/files.json").is_file() {
            match delphi_bundle::write_manifest(dir, dir.join(".claude-plugin").is_dir(), &Real) {
                Ok(h) => println!("files.json refreshed ({}); sign the bundle again if it was signed", h),
                Err(e) => eprintln!("delphi bundle sources add: files.json is stale and could not be refreshed: {}", e),
            }
        }
        let report = delphi_bundle::validate(dir, &Options::default(), &Real);
        for w in source_lines(&report) {
            println!("warning: {}", w);
        }
        match report.manifest.as_ref().map(|m| m.distribution.as_str()) {
            Some("public") => println!("this bundle is public: `package` and `publish` will list the sources that carry a licence note and ask you to confirm"),
            _ => println!("this bundle is internal: publishing it outside the org (`publish`, a mirror) asks you to confirm; `package` does not"),
        }
    }
    if failed > 0 { 1 } else { 0 }
}

pub fn cli(args: &[String], home: &Path) -> i32 {
    if args.first().map(String::as_str) == Some("hosts") {
        let pos: Vec<&String> = {
            let mut skip = false;
            args.iter().skip(1).filter(|a| {
                if skip {
                    skip = false;
                    return false;
                }
                if matches!(a.as_str(), "--home" | "--workspace") {
                    skip = true;
                    return false;
                }
                !a.starts_with("--")
            }).collect()
        };
        let [add, dir, host] = pos.as_slice() else {
            eprintln!("{}", USAGE);
            return 2;
        };
        if add.as_str() != "add" {
            eprintln!("{}", USAGE);
            return 2;
        }
        if crate::xenia_terminal::inside_an_agent_seat() {
            eprintln!("delphi bundle sources hosts add: refused; choosing which hosts an org vouches for is the operator's act and this process was started by an agent seat");
            return 2;
        }
        return hosts_add(home, Path::new(dir.as_str()), host);
    }
    let ids: Vec<String> = {
        let mut skip = false;
        args.iter()
            .skip(1)
            .filter(|a| {
                if skip {
                    skip = false;
                    return false;
                }
                if matches!(a.as_str(), "--home" | "--workspace") {
                    skip = true;
                    return false;
                }
                !a.starts_with("--")
            })
            .cloned()
            .collect()
    };
    let (Some("add"), Some((dir, ids))) = (args.first().map(String::as_str), ids.split_first()) else {
        eprintln!("{}", USAGE);
        return 2;
    };
    if ids.is_empty() {
        eprintln!("{}", USAGE);
        return 2;
    }
    if crate::xenia_terminal::inside_an_agent_seat() {
        eprintln!("delphi bundle sources add: refused; exporting a source is the operator's act and this process was started by an agent seat");
        return 2;
    }
    let lib = match crate::bundle_cmd::label_workspace(home, None) {
        Some(ws) => Library::in_home(home).with_workspace(&ws),
        None => Library::in_home(home),
    };
    add(&lib, Path::new(dir), ids, args.iter().any(|a| a == "--replace"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use delphi_engine::library::{AddOpts, Budgets};
    use std::fs;

    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for e in fs::read_dir(from).unwrap().flatten() {
            if e.file_type().unwrap().is_dir() { copy(&e.path(), &to.join(e.file_name())) } else { fs::copy(e.path(), to.join(e.file_name())).unwrap(); }
        }
    }

    fn put(l: &Library, d: &Path, name: &str, licence: &str, private: bool) -> String {
        let f = d.join(name);
        fs::write(&f, format!("# {}\n\nA short body about {}.\n", name, name)).unwrap();
        l.add_file(&f, &AddOpts { licence: Some(licence.into()), private, ..Default::default() }, &Budgets::default()).unwrap().id
    }

    #[test]
    fn copies_with_the_licence_record_refuses_only_private_and_the_warning_follows_distribution() {
        let home = tempfile::tempdir().unwrap();
        let l = Library::in_home(home.path());
        let work = tempfile::tempdir().unwrap();
        let restricted = put(&l, work.path(), "closed.md", "all-rights-reserved", false);
        let open = put(&l, work.path(), "open.md", "CC0-1.0", false);
        let secret = put(&l, work.path(), "secret.md", "own", true);
        let b = tempfile::tempdir().unwrap();
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dev/bundles/acme-platform"), b.path());
        let ids = [restricted.clone(), open.clone(), secret.clone()];
        // private is refused; the restricted source is copied (licence is information) and the exit says one failed
        assert_eq!(add(&l, b.path(), &ids, false), 1);
        assert!(!b.path().join("sources").join(&secret).exists());
        let meta: serde_json::Value = serde_json::from_slice(&fs::read(b.path().join("sources").join(&restricted).join("meta.json")).unwrap()).unwrap();
        assert_eq!(meta["licence"], "all-rights-reserved");
        assert!(meta.get("fetch_mode").is_none() && meta.get("private").is_none() && meta.get("cited_by").is_none());
        assert!(b.path().join("sources").join(&open).join("source.md").is_file());
        // an internal bundle validates clean of licence warnings; a public one warns once per restricted source, never fails
        let internal = delphi_bundle::validate(b.path(), &Options::default(), &Real);
        assert!(internal.fails.is_empty() && source_lines(&internal).iter().all(|w| !w.starts_with("source-licence")), "{:?}", internal.fails);
        let t = fs::read_to_string(b.path().join("bundle.toml")).unwrap();
        fs::write(b.path().join("bundle.toml"), t.replacen("[bundle]\n", "[bundle]\ndistribution = \"public\"\n", 1)).unwrap();
        delphi_bundle::write_manifest(b.path(), true, &Real).unwrap();
        let public = delphi_bundle::validate(b.path(), &Options::default(), &Real);
        assert!(public.fails.is_empty());
        assert_eq!(source_lines(&public).iter().filter(|w| w.starts_with("source-licence") && w.contains(&restricted)).count(), 1);
        // a second add leaves an existing source alone unless asked
        assert_eq!(add(&l, b.path(), std::slice::from_ref(&open), false), 1);
        assert_eq!(add(&l, b.path(), &[open], true), 0);
    }

    // `specs/098` §20.10 D2: `hosts add` copies from the operator's own list: a trusted host with its kind, a rejected one only as a block.
    #[test]
    fn hosts_add_copies_an_entry_of_the_operators_own_list_and_nothing_else() {
        let (home, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::create_dir_all(home.path().join("operator")).unwrap();
        fs::write(
            delphi_engine::operator_sources::file(home.path()),
            "[[source]]\nhost = \"journal.example.org\"\nkind = \"journal\"\nreuse = \"summary-only\"\nfetch = \"observed\"\nexact = true\n[[source]]\nhost = \"spam.example\"\nreuse = \"full\"\nblock = true\n",
        )
        .unwrap();
        assert_eq!(hosts_add(home.path(), b.path(), "journal.example.org"), 2, "no bundle.toml");
        fs::write(b.path().join("bundle.toml"), "name = \"hosts\"\n").unwrap();
        assert_eq!(hosts_add(home.path(), b.path(), "Journal.Example.Org."), 0);
        assert_eq!(hosts_add(home.path(), b.path(), "spam.example"), 0);
        let text = fs::read_to_string(b.path().join(delphi_core::source_hosts::ORG_HOSTS_FILE)).unwrap();
        assert_eq!(
            delphi_core::source_hosts::parse_org_hosts(&text).unwrap(),
            vec![
                delphi_core::source_hosts::OrgHost { host: "journal.example.org".into(), kind: Some("journal".into()), block: false },
                delphi_core::source_hosts::OrgHost { host: "spam.example".into(), kind: None, block: true },
            ]
        );
        assert!(fs::read_to_string(b.path().join("bundle.toml")).unwrap().contains("sources = true"));
        assert_eq!(hosts_add(home.path(), b.path(), "journal.example.org"), 2, "already listed");
        assert_eq!(hosts_add(home.path(), b.path(), "other.example"), 2, "not on the operator's own list");
        assert_eq!(fs::read_to_string(b.path().join(delphi_core::source_hosts::ORG_HOSTS_FILE)).unwrap(), text, "a refusal writes nothing");
    }
}
