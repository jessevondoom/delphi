//! `delphi sources trust|reject|untrust|unblock <host>` (`specs/098` §20.3 R5-R7): the operator changes their own trusted-source list
//! at a terminal. This is an operator change in its own right, not a card's answer: it closes no card, and it is refused inside an
//! agent seat and without a terminal. The terminal is not proof of a human (§20.9 P1 3), so the command also asks for the host to be
//! typed back before it writes anything; the write itself is `delphi_engine::operator_sources::apply`, the one path to the file.

use delphi_engine::operator_sources::{apply_to_home, Change, Via};
use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;

const USAGE: &str = "usage: delphi sources trust <host> --kind <kind> | reject <host> | untrust <host> | unblock <host> [--home <dir>]";

fn refused(cmd: &str) -> Option<i32> {
    if crate::xenia_terminal::inside_an_agent_seat() {
        eprintln!("delphi sources {cmd}: refused; which sources are trusted or rejected is the operator's to say, and this process was started by an agent seat");
        return Some(2);
    }
    if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
        eprintln!("delphi sources {cmd}: refused; run it yourself at a terminal (this process has none)");
        return Some(2);
    }
    None
}

/// The flags this command takes, and the positional host.
fn parse(args: &[String]) -> Result<(String, Option<String>), String> {
    let (mut host, mut kind, mut i) = (None, None, 0);
    while i < args.len() {
        match args[i].as_str() {
            "--kind" => {
                kind = Some(args.get(i + 1).cloned().ok_or("--kind needs a value")?);
                i += 2;
            }
            "--home" => i += 2,
            a if a.starts_with('-') => return Err(format!("unknown option {a}")),
            a => {
                if host.replace(a.to_string()).is_some() {
                    return Err("one host at a time".into());
                }
                i += 1;
            }
        }
    }
    let host = host.ok_or("a host is required")?;
    // The exact host as a trust entry names it: lower case, ASCII (an IDN in its xn-- form), no port or trailing dot.
    let ascii = delphi_engine::source_triage::host_of(&format!("https://{}/", host.trim())).ok_or_else(|| format!("`{host}` is not a host name"))?;
    Ok((ascii, kind))
}

pub fn cli(word: &str, args: &[String], home: &Path) -> i32 {
    if let Some(code) = refused(word) {
        return code;
    }
    let (host, kind) = match parse(args) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("delphi sources {word}: {e}\n{USAGE}");
            return 2;
        }
    };
    let change = match (word, kind) {
        ("trust", Some(k)) => Change::Trust { host: host.clone(), kind: k },
        ("trust", None) => {
            eprintln!("delphi sources trust: --kind is required, one of {}", delphi_adapter::research::trusted::KINDS.join(", "));
            return 2;
        }
        (_, Some(_)) => {
            eprintln!("delphi sources {word}: --kind goes with trust only");
            return 2;
        }
        ("reject", None) => Change::Reject { host: host.clone() },
        ("untrust", None) => Change::Untrust { host: host.clone() },
        _ => Change::Unblock { host: host.clone() },
    };
    let what = match &change {
        Change::Trust { kind, .. } => format!("trust {host} (exactly this host, as `{kind}`; fetched only at addresses a search returned)"),
        Change::Reject { .. } => format!("reject {host} and its subdomains: never fetched, and no longer counted as an origin"),
        Change::Untrust { .. } => format!("remove your trust entries for {host}"),
        Change::Unblock { .. } => format!("lift your reject of {host}"),
    };
    if let Some(u) = delphi_engine::source_triage::unicode_of(&host) {
        eprintln!("note: {host} is shown in Unicode as {u}");
    }
    eprint!("This will {what}.\nType the host to confirm: ");
    let _ = std::io::stderr().flush();
    let mut typed = String::new();
    if std::io::stdin().lock().read_line(&mut typed).is_err() || typed.trim().to_ascii_lowercase() != host {
        eprintln!("delphi sources {word}: not confirmed; nothing was written");
        return 1;
    }
    match apply_to_home(home, &change, &Via { by: "terminal", card: None, mission: None }) {
        Ok(a) if a.changed => {
            println!("{word}: {host} (recorded in operator/trusted-sources.log.jsonl{})", if a.claims > 0 { format!("; {} claims looked at again", a.claims) } else { String::new() });
            0
        }
        Ok(_) => {
            println!("{word}: {host} was already so; nothing changed");
            0
        }
        Err(e) => {
            eprintln!("delphi sources {word}: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_is_taken_exact_and_ascii_and_flags_are_checked() {
        let a = |v: &[&str]| parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&["Journal.Example.", "--kind", "journal"]).unwrap(), ("journal.example".into(), Some("journal".into())));
        assert_eq!(a(&["bücher.example"]).unwrap().0, "xn--bcher-kva.example");
        assert!(a(&[]).is_err() && a(&["a.example", "b.example"]).is_err() && a(&["a.example", "--force"]).is_err() && a(&["10.0.0.1"]).is_err());
    }
}
