//! A brand for the pages of spec reviews and the operator dashboard (REV-4): a folder with `brand.toml` and up to two pictures. It is read
//! and checked here; the scripts put it into the pages. It changes looks and names only.

use crate::cli::Ctx;
use crate::status::clean;
use serde_json::{json, Map, Value};
use std::path::Path;

const FILE: &str = "brand.toml";
/// What the file may hold beside the two tables.
const NAMES: [&str; 5] = ["name", "title", "font", "display", "mono"];
const TABLES: [&str; 2] = ["light", "dark"];
/// The colours of the pages, by the names their style gives them.
const COLOURS: [&str; 13] = ["bg", "panel", "inset", "line", "ink", "soft", "go", "goink", "add", "addbg", "del", "delbg", "ask"];
const LOGO: &str = "logo";
/// The most bytes of one picture.
const LARGEST: u64 = 512 * 1024;

/// The brand in the settings file, `review_brand` (ARCH-8), or null; a relative path starts at that file's folder.
pub(crate) fn of_settings(ctx: &Ctx) -> Result<Value, String> {
    let Some(path) = crate::cli::config_path(ctx).filter(|p| p.exists()) else { return Ok(Value::Null) };
    let fault = |e: String| format!("cannot read {}: {e}", path.display());
    let table: toml::Table = std::fs::read_to_string(&path).map_err(|e| fault(e.to_string()))?.parse().map_err(|e: toml::de::Error| fault(e.to_string()))?;
    let Some(brand) = table.get("review_brand") else { return Ok(Value::Null) };
    let folder = brand.as_str().filter(|f| !f.trim().is_empty()).ok_or_else(|| format!("`review_brand` in {} is no folder", path.display()))?;
    read(&path.parent().unwrap_or(Path::new("")).join(folder))
}

/// The brand in a folder, or what is wrong with it.
pub(crate) fn read(folder: &Path) -> Result<Value, String> {
    let file = folder.join(FILE);
    let fault = |e: String| format!("the brand in {} cannot be used: {e}", folder.display());
    let table: toml::Table = std::fs::read_to_string(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?.parse().map_err(|e: toml::de::Error| fault(e.to_string()))?;
    let unknown = |key: &str, there: String| fault(format!("it has no key `{}`; there are {there}", clean(key)));
    let word = |key: &str, v: &toml::Value| {
        let text = v.as_str().map(|t| clean(t).trim().to_string()).filter(|t| !t.is_empty() && t.chars().count() <= 80);
        text.ok_or_else(|| fault(format!("`{key}` is no text of 1 to 80 signs")))
    };
    let mut out = Map::new();
    for (key, v) in &table {
        if TABLES.contains(&key.as_str()) {
            continue;
        }
        if !NAMES.contains(&key.as_str()) {
            return Err(unknown(key, format!("{}, and the tables [light] and [dark]", NAMES.join(", "))));
        }
        let text = word(key, v)?;
        // A typeface's name goes into the page's style.
        if !["name", "title"].contains(&key.as_str()) && !text.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '-') {
            return Err(fault(format!("`{key}` is no typeface name of letters, digits, spaces and hyphens")));
        }
        out.insert(key.clone(), json!(text));
    }
    if !out.contains_key("name") {
        return Err(fault("it has no `name`".into()));
    }
    for side in TABLES {
        let Some(v) = table.get(side) else { continue };
        let Some(colours) = v.as_table() else { return Err(fault(format!("`{side}` is no table"))) };
        let mut held = Map::new();
        for (key, v) in colours {
            let name = format!("{side}.{key}");
            if key == LOGO {
                held.insert(LOGO.into(), picture(folder, &word(&name, v)?).map_err(|e| fault(format!("`{name}`: {e}")))?);
            } else if !COLOURS.contains(&key.as_str()) {
                return Err(unknown(&name, format!("{}, {LOGO}", COLOURS.join(", "))));
            } else {
                let hex = v.as_str().filter(|t| t.strip_prefix('#').is_some_and(|h| [3, 4, 6, 8].contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit())));
                held.insert(key.clone(), json!(hex.ok_or_else(|| fault(format!("`{name}` is no hex colour such as #0077b6")))?));
            }
        }
        out.insert(side.into(), Value::Object(held));
    }
    Ok(Value::Object(out))
}

/// A picture of the brand's folder: SVG or PNG by what is in it, whatever its name says.
fn picture(folder: &Path, name: &str) -> Result<Value, String> {
    let shown = clean(name);
    let (inside, path) = (folder.canonicalize().map_err(|e| e.to_string())?, folder.join(name).canonicalize().map_err(|e| format!("cannot read {shown}: {e}"))?);
    if !path.starts_with(&inside) {
        return Err(format!("{shown} is not in the brand's folder"));
    }
    if path.metadata().map_or(true, |m| !m.is_file() || m.len() > LARGEST) {
        return Err(format!("{shown} is no file of at most {} KB", LARGEST / 1024));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("cannot read {shown}: {e}"))?;
    let kind = match std::str::from_utf8(&bytes).map(|t| t.trim_start_matches('\u{feff}').trim_start()) {
        _ if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => "image/png",
        Ok(t) if t.starts_with("<svg") || (["<?xml", "<!--", "<!DOCTYPE svg"].iter().any(|s| t.starts_with(s)) && t.contains("<svg")) => "image/svg+xml",
        _ => return Err(format!("{shown} is neither SVG nor PNG")),
    };
    Ok(json!({"kind": kind, "file": path.display().to_string()}))
}
