//! `specs/147` §2.7 (AC-16): `delphi connect agy --statusline [--dry-run | --remove] [--light | --dark]`.
//!
//! Reads `~/.gemini/antigravity-cli/settings.json` with `O_NOFOLLOW | O_NONBLOCK`, uid and size checks; performs surgical top-level
//! JSON editing of `"statusLine"` only after terminal `[Y/n]` consent; refuses to overwrite an existing non-Delphi `statusLine`; and
//! `--remove` restores the prior settings byte-for-byte.

use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::connect_cmd::sanitize;

const MAX_FILE: u64 = 1024 * 1024;

pub fn agy_cli_dir(home: &Path) -> PathBuf {
    std::env::var("AGY_CLI_HOME")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".gemini/antigravity-cli"))
}

fn read_checked(path: &Path) -> Result<Option<String>, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let f = match std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{name}: {e}")),
    };
    let m = f.metadata().map_err(|e| format!("{name}: {e}"))?;
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    if !m.is_file() || m.uid() != me || m.len() > MAX_FILE {
        return Err(format!("{name} is not a regular file owned by you of a sane size, so Delphi does not edit it"));
    }
    let mut buf = Vec::new();
    f.take(MAX_FILE + 1).read_to_end(&mut buf).map_err(|e| format!("{name}: {e}"))?;
    String::from_utf8(buf).map(Some).map_err(|_| format!("{name} is not UTF-8"))
}

fn write_atomic(path: &Path, text: &str, mode: u32) -> Result<(), String> {
    let dir = path.parent().ok_or("no parent folder")?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.delphi-{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let done = (|| {
        let mut f = std::fs::OpenOptions::new().create_new(true).write(true).mode(mode).custom_flags(libc::O_NOFOLLOW).open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done.map_err(|e| format!("{name}: {e}"))
}

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while matches!(b.get(i), Some(b' ' | b'\n' | b'\r' | b'\t')) {
        i += 1;
    }
    i
}

fn string_end(b: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    loop {
        match b.get(j)? {
            b'\\' => j += 2,
            b'"' => return Some(j + 1),
            _ => j += 1,
        }
    }
}

fn value_end(b: &[u8], i: usize) -> Option<usize> {
    match b.get(i)? {
        b'"' => string_end(b, i),
        b'{' | b'[' => {
            let (mut depth, mut j) = (0usize, i);
            loop {
                match b.get(j)? {
                    b'"' => {
                        j = string_end(b, j)?;
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
        }
        _ => {
            let mut j = i;
            while j < b.len() && !matches!(b[j], b',' | b'}' | b' ' | b'\n' | b'\r' | b'\t') {
                j += 1;
            }
            (j > i).then_some(j)
        }
    }
}

fn top_level_value(text: &str, key: &str) -> Result<Option<std::ops::Range<usize>>, String> {
    let bad = || "it is not a JSON object this command can read".to_string();
    let b = text.as_bytes();
    let mut i = skip_ws(b, 0);
    if b.get(i) != Some(&b'{') {
        return Err(bad());
    }
    i += 1;
    loop {
        i = skip_ws(b, i);
        match b.get(i) {
            Some(b'}') => return Ok(None),
            Some(b'"') => {}
            _ => return Err(bad()),
        }
        let key_end = string_end(b, i).ok_or_else(bad)?;
        let name: String = serde_json::from_str(&text[i..key_end]).map_err(|_| bad())?;
        i = skip_ws(b, key_end);
        if b.get(i) != Some(&b':') {
            return Err(bad());
        }
        i = skip_ws(b, i + 1);
        let end = value_end(b, i).ok_or_else(bad)?;
        if name == key {
            return Ok(Some(i..end));
        }
        i = skip_ws(b, end);
        match b.get(i) {
            Some(b',') => i += 1,
            Some(b'}') => return Ok(None),
            _ => return Err(bad()),
        }
    }
}

pub fn set_statusline(text: &str, command: &str) -> Result<String, String> {
    let before: Value = serde_json::from_str(text).map_err(|_| "it is not valid JSON".to_string())?;
    if !before.is_object() {
        return Err("it is not a JSON object".into());
    }
    let val = serde_json::json!({ "type": "command", "command": command });
    let val_str = format!("{{\"type\": \"command\", \"command\": {}}}", Value::String(command.to_string()));
    let out = match top_level_value(text, "statusLine")? {
        Some(r) => format!("{}{val_str}{}", &text[..r.start], &text[r.end..]),
        None => {
            let open = text.find('{').ok_or("it is not a JSON object")?;
            let next = skip_ws(text.as_bytes(), open + 1);
            if text.as_bytes().get(next) == Some(&b'}') {
                format!("{}{{\n  \"statusLine\": {val_str}\n}}{}", &text[..open], &text[next + 1..])
            } else {
                format!("{}{{\n  \"statusLine\": {val_str},{}", &text[..open], &text[open + 1..])
            }
        }
    };
    let mut want = before;
    want["statusLine"] = val;
    match serde_json::from_str::<Value>(&out) {
        Ok(after) if after == want => Ok(out),
        _ => Err("the edit would change more than `statusLine`".into()),
    }
}

fn is_delphi_statusline(v: &Value) -> bool {
    v.get("command").and_then(Value::as_str).is_some_and(|c| c.contains("mcp --statusline --host agy"))
}

#[derive(Debug, PartialEq)]
pub enum Plan {
    Apply { settings: String, command: String, prior_settings: Option<String> },
    AlreadySet,
}

pub fn plan(settings: Option<&str>, command: &str) -> Result<Plan, String> {
    let text = settings.unwrap_or("{}\n");
    let doc: Value = serde_json::from_str(text).map_err(|_| "settings.json is not valid JSON; it was left alone".to_string())?;
    if !doc.is_object() {
        return Err("settings.json is not a JSON object; it was left alone".into());
    }
    if let Some(existing) = doc.get("statusLine") {
        if !is_delphi_statusline(existing) {
            return Err("settings.json already has a custom `statusLine`; Delphi will not overwrite it".into());
        }
        if existing.get("command").and_then(Value::as_str) == Some(command) {
            return Ok(Plan::AlreadySet);
        }
    }
    let next = set_statusline(text, command).map_err(|e| format!("settings.json: {e}; it was left alone"))?;
    Ok(Plan::Apply { settings: next, command: command.to_string(), prior_settings: settings.map(str::to_string) })
}

fn record_path(delphi_home: &Path) -> PathBuf {
    delphi_home.join("operator/agy-statusline.json")
}

pub fn apply(p: &Plan, dir: &Path, delphi_home: &Path) -> Result<String, String> {
    let Plan::Apply { settings, prior_settings, .. } = p else { return Ok(String::new()) };
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let rec = record_path(delphi_home);
    if !rec.exists() {
        if let Some(parent) = rec.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        write_atomic(&rec, &serde_json::json!({ "prior": prior_settings }).to_string(), 0o600)?;
    }
    let sp = dir.join("settings.json");
    let mode = std::fs::metadata(&sp).map(|m| m.permissions().mode() & 0o777).unwrap_or(0o600);
    write_atomic(&sp, settings, mode)?;
    Ok("Delphi's 24-bit True Color status line is set in ~/.gemini/antigravity-cli/settings.json.".into())
}

pub fn remove(dir: &Path, delphi_home: &Path) -> Result<bool, String> {
    let sp = dir.join("settings.json");
    let Some(cur) = read_checked(&sp)? else { return Ok(false) };
    let doc: Value = serde_json::from_str(&cur).map_err(|_| "settings.json is not valid JSON".to_string())?;
    let Some(sl) = doc.get("statusLine") else { return Ok(false) };
    if !is_delphi_statusline(sl) {
        return Err("settings.json holds a non-Delphi `statusLine`; left alone".into());
    }
    let rec = record_path(delphi_home);
    let prior = read_checked(&rec)?
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("prior").and_then(Value::as_str).map(str::to_string));
    match prior {
        Some(orig) => {
            let mode = std::fs::metadata(&sp).map(|m| m.permissions().mode() & 0o777).unwrap_or(0o600);
            write_atomic(&sp, &orig, mode)?;
        }
        None => {
            let _ = std::fs::remove_file(&sp);
        }
    }
    let _ = std::fs::remove_file(&rec);
    Ok(true)
}

fn at_terminal() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal() && !crate::xenia_terminal::inside_an_agent_seat()
}

fn confirm_yn(q: &str) -> bool {
    print!("{q} [Y/n] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).is_ok() && matches!(line.trim().to_ascii_lowercase().as_str(), "" | "y" | "yes")
}

use std::io::BufRead;

pub fn cmd(flags: &[&str], home: &Path, delphi_home: &Path) -> i32 {
    let (mut dry, mut remove_flag, mut light, mut dark) = (false, false, false, false);
    for f in flags {
        match *f {
            "--statusline" => {}
            "--dry-run" => dry = true,
            "--remove" => remove_flag = true,
            "--light" => light = true,
            "--dark" => dark = true,
            _ => {
                eprintln!("usage: delphi connect agy --statusline [--dry-run | --remove] [--light | --dark]");
                return 2;
            }
        }
    }
    if (light && dark) || (dry && remove_flag) {
        eprintln!("delphi connect agy --statusline: conflicting flags");
        return 2;
    }
    if !dry && crate::xenia_terminal::inside_an_agent_seat() {
        eprintln!("delphi connect: connecting is a human act and is refused inside an agent seat");
        return 2;
    }
    let dir = agy_cli_dir(home);
    if remove_flag {
        if !at_terminal() {
            eprintln!("delphi connect agy --statusline --remove: needs a terminal for [Y/n] consent");
            return 2;
        }
        if !confirm_yn(&format!("Restore {} statusLine?", sanitize(&dir.join("settings.json").display().to_string()))) {
            println!("No changes made.");
            return 0;
        }
        return match remove(&dir, delphi_home) {
            Ok(true) => {
                println!("Restored previous settings.");
                0
            }
            Ok(false) => {
                println!("Nothing to remove.");
                0
            }
            Err(e) => {
                eprintln!("delphi connect agy --statusline: {e}");
                2
            }
        };
    }
    let launch = match std::env::current_exe().map_err(|e| e.to_string()).and_then(|e| delphi_engine::mcp_hosts::absolute_command(&e, home.to_str())) {
        Ok(l) => l,
        Err(e) if dry => {
            let _ = e;
            "delphi".to_string()
        }
        Err(e) => {
            eprintln!("delphi connect agy --statusline: {e}");
            return 2;
        }
    };
    let mode_flag = if light { " --light" } else if dark { " --dark" } else { "" };
    let command = format!("{launch} mcp --statusline --host agy{mode_flag}");
    let existing = match read_checked(&dir.join("settings.json")) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("delphi connect agy --statusline: {e}");
            return 2;
        }
    };
    let p = match plan(existing.as_deref(), &command) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("delphi connect agy --statusline: {e}");
            return 2;
        }
    };
    match &p {
        Plan::AlreadySet => {
            println!("Antigravity statusLine is already set.");
            return 0;
        }
        Plan::Apply { .. } => {
            println!("Delphi status line for Antigravity:");
            println!("  change {}: \"statusLine\": {{\"type\": \"command\", \"command\": \"{}\"}}", sanitize(&dir.join("settings.json").display().to_string()), sanitize(&command));
            println!("  undo   delphi connect agy --statusline --remove");
        }
    }
    if dry {
        println!("Dry run: nothing was written.");
        return 0;
    }
    if !at_terminal() {
        eprintln!("delphi connect agy --statusline: needs a terminal for [Y/n] consent");
        return 2;
    }
    if !confirm_yn("Write this statusLine?") {
        println!("No changes made.");
        return 0;
    }
    match apply(&p, &dir, delphi_home) {
        Ok(msg) => {
            println!("{msg}");
            0
        }
        Err(e) => {
            eprintln!("delphi connect agy --statusline: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statusline_plan_refuses_custom_and_remove_restores_byte_for_byte() {
        let t = tempfile::tempdir().unwrap();
        let (dir, dh) = (t.path().join(".gemini/antigravity-cli"), t.path().join("delphi-home"));
        std::fs::create_dir_all(&dir).unwrap();
        let original = "{\n  \"model\": \"pro\",\n  \"telemetry\": false\n}\n";
        std::fs::write(dir.join("settings.json"), original).unwrap();
        std::fs::set_permissions(dir.join("settings.json"), std::fs::Permissions::from_mode(0o640)).unwrap();

        let p = plan(Some(original), "/usr/local/bin/delphi mcp --statusline --host agy").unwrap();
        apply(&p, &dir, &dh).unwrap();
        let edited = std::fs::read_to_string(dir.join("settings.json")).unwrap();
        let v: Value = serde_json::from_str(&edited).unwrap();
        assert_eq!(v["statusLine"]["command"].as_str(), Some("/usr/local/bin/delphi mcp --statusline --host agy"));
        assert_eq!(v["model"].as_str(), Some("pro"));
        assert_eq!(std::fs::metadata(dir.join("settings.json")).unwrap().permissions().mode() & 0o777, 0o640);

        // Already set is idempotent.
        assert_eq!(plan(Some(&edited), "/usr/local/bin/delphi mcp --statusline --host agy").unwrap(), Plan::AlreadySet);

        // Remove restores byte-for-byte.
        assert!(remove(&dir, &dh).unwrap());
        assert_eq!(std::fs::read_to_string(dir.join("settings.json")).unwrap(), original);

        // Custom statusLine is refused.
        let custom = r#"{"statusLine":{"type":"command","command":"my-custom-status"}}"#;
        assert!(plan(Some(custom), "/usr/local/bin/delphi mcp --statusline --host agy").unwrap_err().contains("custom `statusLine`"));

        // Symlinked settings.json is refused.
        let sym_dir = t.path().join("sym");
        std::fs::create_dir_all(&sym_dir).unwrap();
        std::fs::write(t.path().join("real.json"), "{}").unwrap();
        std::os::unix::fs::symlink(t.path().join("real.json"), sym_dir.join("settings.json")).unwrap();
        assert!(read_checked(&sym_dir.join("settings.json")).is_err());
    }
}
