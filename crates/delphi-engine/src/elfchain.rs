//! The startup chain of a 6b program (`specs/126` §20.2): the executable, its program interpreter, every library in the transitive
//! `DT_NEEDED` closure as the loader would find it, and the loader's own inputs. Delphi reads the ELF headers itself; it never runs
//! `ldd` or the loader. A chain is accepted only when every file in it, and every directory on every path to it from `/` (the
//! directories searched without a hit included), is root-owned with no group or other write, and the chain uses only the plain
//! loader features (no `RPATH`, `RUNPATH`, audit or filter tags, nothing unrecognised). Anything else is an error: the line asks.
//!
//! `root` is the loader root: `/` in production. Tests point it at a tree they build, so the loader's files can be simulated.

use std::collections::{BTreeSet, VecDeque};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Component, Path, PathBuf};

const EM_X86_64: u16 = 62;
const EM_AARCH64: u16 = 183;
/// The largest file in a chain that is read (a read-and-print tool or a C library is far smaller).
const MAX_ELF: u64 = 256 << 20;

/// What one ELF object says about loading.
#[derive(Debug, Default)]
struct Elf {
    machine: u16,
    interp: Option<String>,
    needed: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Flavor {
    Glibc,
    Musl,
}

/// Check the startup chain of the opened executable `file` (at `path`) against the loader root `root`.
pub fn check(path: &Path, file: &std::fs::File, root: &Path) -> Result<(), String> {
    let m = file.metadata().map_err(|e| format!("`{}` cannot be inspected: {e}", path.display()))?;
    // The executable itself, through the opened file: root-owned, so no other user can change its bytes before launch.
    if !(m.uid() == 0 || test_root_owned(path)) || m.mode() & 0o022 != 0 {
        return Err(format!("`{}` is not root-owned with no group or other write", path.display()));
    }
    path_ok(path)?;
    let exe = parse(&read_all(file, path)?).map_err(|e| format!("`{}`: {e}", path.display()))?;
    let Some(interp) = exe.interp.clone() else {
        // A static binary has no interpreter and needs nothing.
        return if exe.needed.is_empty() { Ok(()) } else { Err(format!("`{}` needs libraries but names no program interpreter", path.display())) };
    };
    let (flavor, arch) = standard_loader(&interp, exe.machine)?;
    let interp_path = rooted(root, &interp);
    path_ok(&interp_path)?;
    let ld = parse(&read_path(&interp_path)?).map_err(|e| format!("`{}`: {e}", interp_path.display()))?;
    if ld.machine != exe.machine {
        return Err(format!("`{}` is for another machine", interp_path.display()));
    }
    // The loader's inputs.
    let (search, cache) = match flavor {
        Flavor::Glibc => {
            let preload = rooted(root, "/etc/ld.so.preload");
            match std::fs::symlink_metadata(&preload) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => dir_ok(preload.parent().unwrap_or(root))?,
                Err(e) => return Err(format!("`{}`: {e}", preload.display())),
                Ok(_) => {
                    path_ok(&preload)?;
                    if std::fs::metadata(&preload).map(|m| m.len()).unwrap_or(1) != 0 {
                        return Err(format!("`{}` is not empty", preload.display()));
                    }
                }
            }
            let conf = rooted(root, "/etc/ld.so.conf");
            conf_files(&conf, root, &mut BTreeSet::new())?;
            let cache_path = rooted(root, "/etc/ld.so.cache");
            let cache = match std::fs::symlink_metadata(&cache_path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    dir_ok(cache_path.parent().unwrap_or(root))?;
                    vec![]
                }
                Err(e) => return Err(format!("`{}`: {e}", cache_path.display())),
                Ok(_) => {
                    path_ok(&cache_path)?;
                    glibc_cache(&read_path(&cache_path)?).map_err(|e| format!("`{}`: {e}", cache_path.display()))?
                }
            };
            (glibc_dirs(root, arch), cache)
        }
        Flavor::Musl => (musl_dirs(root, arch)?, vec![]),
    };
    for d in &search {
        dir_ok(d)?;
    }
    // The transitive closure of `DT_NEEDED`, from the executable and the loader.
    let mut queue: VecDeque<String> = exe.needed.iter().chain(&ld.needed).cloned().collect();
    let mut seen = BTreeSet::new();
    while let Some(name) = queue.pop_front() {
        if !seen.insert(name.clone()) {
            continue;
        }
        if name.contains('/') {
            return Err(format!("`DT_NEEDED` `{name}` is a path"));
        }
        if flavor == Flavor::Musl && musl_reserved(&name) {
            continue; // musl answers these names with itself, the loader already checked.
        }
        // glibc takes a name from the cache when it holds an entry for this machine; only then is the search established. Every
        // entry with the name (whichever the loader picks) and every hit in the default directories must pass.
        if flavor == Flavor::Glibc && !cache.iter().any(|(k, _, f, hwcap)| *k == name && *f == cache_flags(exe.machine) && *hwcap == 0) {
            return Err(format!("`DT_NEEDED` `{name}` is not in the loader cache for this machine, so where the loader finds it is not established"));
        }
        let mut found: Vec<PathBuf> = cache.iter().filter(|(k, _, _, _)| *k == name).map(|(_, v, _, _)| rooted(root, v)).collect();
        for d in &search {
            let c = d.join(&name);
            if std::fs::symlink_metadata(&c).is_ok() {
                found.push(c);
            }
        }
        if found.is_empty() {
            return Err(format!("`DT_NEEDED` `{name}` does not resolve"));
        }
        // Every place the loader could take it from must pass: the cache's entries (whichever the loader picks) and the hits in the
        // search directories.
        for f in found {
            path_ok(&f)?;
            let lib = parse(&read_path(&f)?).map_err(|e| format!("`{}`: {e}", f.display()))?;
            if lib.machine != exe.machine {
                return Err(format!("`{}` is for another machine", f.display()));
            }
            queue.extend(lib.needed);
        }
    }
    Ok(())
}

fn rooted(root: &Path, abs: &str) -> PathBuf {
    root.join(abs.trim_start_matches('/'))
}

/// The interpreter must be the platform's standard loader at its standard path (`/lib` or `/lib64`).
fn standard_loader(interp: &str, machine: u16) -> Result<(Flavor, &'static str), String> {
    let arch = match machine {
        EM_X86_64 => "x86_64",
        EM_AARCH64 => "aarch64",
        m => return Err(format!("machine {m} is not one whose loader Delphi models")),
    };
    let p = Path::new(interp);
    let dir_ok = matches!(p.parent().and_then(Path::to_str), Some("/lib" | "/lib64"));
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let glibc = match machine {
        EM_X86_64 => "ld-linux-x86-64.so.2",
        _ => "ld-linux-aarch64.so.1",
    };
    if dir_ok && name == glibc {
        return Ok((Flavor::Glibc, arch));
    }
    if dir_ok && name == format!("ld-musl-{arch}.so.1") {
        return Ok((Flavor::Musl, arch));
    }
    Err(format!("the program interpreter `{interp}` is not the standard glibc or musl loader"))
}

/// glibc's built-in search, in its order, with the hardware-capability subdirectories it may also search; all are checked.
fn glibc_dirs(root: &Path, arch: &str) -> Vec<PathBuf> {
    let triplet = format!("{arch}-linux-gnu");
    let base = [format!("/lib/{triplet}"), format!("/usr/lib/{triplet}"), "/lib64".into(), "/usr/lib64".into(), "/lib".into(), "/usr/lib".into()];
    let mut out = vec![];
    for b in base {
        let d = rooted(root, &b);
        // Searched or not, each is checked: a miss is checked through its nearest existing parent, so it stays a miss.
        for sub in ["tls", "haswell", "x86_64", "avx512_1", "glibc-hwcaps", "glibc-hwcaps/x86-64-v2", "glibc-hwcaps/x86-64-v3", "glibc-hwcaps/x86-64-v4"] {
            out.push(d.join(sub));
        }
        if let Ok(rd) = std::fs::read_dir(d.join("glibc-hwcaps")) {
            out.extend(rd.flatten().map(|e| e.path()));
        }
        out.push(d);
    }
    out
}

/// musl's search: `/etc/ld-musl-<arch>.path` when present, else its default.
fn musl_dirs(root: &Path, arch: &str) -> Result<Vec<PathBuf>, String> {
    let file = rooted(root, &format!("/etc/ld-musl-{arch}.path"));
    match std::fs::symlink_metadata(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            dir_ok(file.parent().unwrap_or(root))?;
            Ok(["/lib", "/usr/local/lib", "/usr/lib"].iter().map(|d| rooted(root, d)).collect())
        }
        Err(e) => Err(format!("`{}`: {e}", file.display())),
        Ok(_) => {
            path_ok(&file)?;
            let text = std::fs::read_to_string(&file).map_err(|e| format!("`{}`: {e}", file.display()))?;
            // musl splits on `:` and newlines and keeps every other byte, spaces included.
            let entries: Vec<&str> = text.split(['\n', ':']).filter(|s| !s.is_empty()).collect();
            // A relative entry is read from the process's working directory, and white space is part of the name: neither is modelled.
            if let Some(odd) = entries.iter().find(|e| !e.starts_with('/') || e.chars().any(char::is_whitespace)) {
                return Err(format!("`{}` has an entry `{odd}` Delphi does not model (relative, or with white space)", file.display()));
            }
            Ok(entries.iter().map(|d| rooted(root, d)).collect())
        }
    }
}

fn musl_reserved(name: &str) -> bool {
    ["c", "pthread", "rt", "m", "dl", "util", "xnet"].iter().any(|r| {
        let stem = format!("lib{r}.so");
        name == stem || name.strip_prefix(&stem).is_some_and(|rest| rest.starts_with('.'))
    })
}

/// `ld.so.conf` and every file it includes (they shape the cache): each must pass the ownership check.
fn conf_files(conf: &Path, root: &Path, seen: &mut BTreeSet<PathBuf>) -> Result<(), String> {
    if !seen.insert(conf.to_path_buf()) {
        return Ok(());
    }
    match std::fs::symlink_metadata(conf) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return dir_ok(conf.parent().unwrap_or(root)),
        Err(e) => return Err(format!("`{}`: {e}", conf.display())),
        Ok(_) => path_ok(conf)?,
    }
    let text = std::fs::read_to_string(conf).map_err(|e| format!("`{}`: {e}", conf.display()))?;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some(pat) = line.strip_prefix("include").map(str::trim) else { continue };
        let pat = if pat.starts_with('/') { rooted(root, pat) } else { conf.parent().unwrap_or(root).join(pat) };
        let (dir, file_pat) = (pat.parent().unwrap_or(root).to_path_buf(), pat.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string());
        dir_ok(&dir)?;
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if delphi_core::pathguard::glob_match(&file_pat, &e.file_name().to_string_lossy()) {
                    conf_files(&e.path(), root, seen)?;
                }
            }
        }
    }
    Ok(())
}

/// The cache flags of a 64-bit glibc library for `machine` (`FLAG_ELF_LIBC6` with `FLAG_X8664_LIB64` or `FLAG_AARCH64_LIB64`).
fn cache_flags(machine: u16) -> i32 {
    match machine {
        EM_X86_64 => 0x0303,
        _ => 0x0a03,
    }
}

/// The `(name, path, flags, hwcap)` entries of a glibc cache in the current format (`glibc-ld.so.cache1.1`, alone or after the old
/// format). An entry with this machine's flags and no hardware-capability bits is always eligible, so the loader takes the name from
/// the cache and never falls back to its built-in directories.
fn glibc_cache(b: &[u8]) -> Result<Vec<(String, String, i32, u64)>, String> {
    const MAGIC: &[u8] = b"glibc-ld.so.cache1.1";
    let start = b.windows(MAGIC.len()).position(|w| w == MAGIC).ok_or("not a cache in a format Delphi reads")?;
    let h = &b[start..];
    let u32_at = |o: usize| -> Result<u32, String> { h.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())).ok_or_else(|| "truncated".to_string()) };
    let nlibs = u32_at(20)? as usize;
    const HEADER: usize = 48;
    const ENTRY: usize = 24;
    let cstr = |o: u32| -> Result<String, String> {
        let s = h.get(o as usize..).ok_or("an offset past the end")?;
        let end = s.iter().position(|&c| c == 0).ok_or("an unterminated name")?;
        String::from_utf8(s[..end].to_vec()).map_err(|_| "a name that is not UTF-8".to_string())
    };
    let mut out = Vec::with_capacity(nlibs);
    for i in 0..nlibs {
        let e = HEADER + i * ENTRY;
        let hwcap = h.get(e + 16..e + 24).map(|s| u64::from_le_bytes(s.try_into().unwrap())).ok_or("truncated")?;
        out.push((cstr(u32_at(e + 4)?)?, cstr(u32_at(e + 8)?)?, u32_at(e)? as i32, hwcap));
    }
    Ok(out)
}

fn read_all(file: &std::fs::File, path: &Path) -> Result<Vec<u8>, String> {
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    if len > MAX_ELF {
        return Err(format!("`{}` is too large to inspect", path.display()));
    }
    let mut buf = vec![0u8; len as usize];
    file.read_exact_at(&mut buf, 0).map_err(|e| format!("`{}` cannot be read: {e}", path.display()))?;
    Ok(buf)
}

fn read_path(p: &Path) -> Result<Vec<u8>, String> {
    let f = std::fs::File::open(p).map_err(|e| format!("`{}` cannot be opened: {e}", p.display()))?;
    read_all(&f, p)
}

/// Parse the parts of a 64-bit little-endian ELF object that decide what loads. Anything outside what Delphi models is an error.
fn parse(b: &[u8]) -> Result<Elf, String> {
    if b.len() < 64 || &b[..4] != b"\x7fELF" {
        return Err("not a native ELF binary".into());
    }
    if b[4] != 2 || b[5] != 1 {
        return Err("not a 64-bit little-endian ELF object".into());
    }
    let u16_at = |o: usize| b.get(o..o + 2).map(|s| u16::from_le_bytes(s.try_into().unwrap())).ok_or("truncated");
    let u32_at = |o: usize| b.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())).ok_or("truncated");
    let u64_at = |o: usize| b.get(o..o + 8).map(|s| u64::from_le_bytes(s.try_into().unwrap())).ok_or("truncated");
    let e_type = u16_at(16)?;
    if e_type != 2 && e_type != 3 {
        return Err(format!("ELF type {e_type} is not an executable or shared object"));
    }
    let machine = u16_at(18)?;
    let (phoff, phentsize, phnum) = (u64_at(32)? as usize, u16_at(54)? as usize, u16_at(56)? as usize);
    if phentsize != 56 {
        return Err("an unexpected program header size".into());
    }
    let mut loads = vec![];
    let (mut interp, mut dynamic) = (None, None);
    for i in 0..phnum {
        let o = phoff.checked_add(i * 56).ok_or("truncated")?;
        let p_type = u32_at(o)?;
        let (off, vaddr, filesz) = (u64_at(o + 8)?, u64_at(o + 16)?, u64_at(o + 32)?);
        match p_type {
            1 => loads.push((off, vaddr, filesz)),
            2 => dynamic = Some((off, filesz)),
            3 => interp = Some((off, filesz)),
            // PT_NULL, NOTE, PHDR, TLS, and the GNU and processor headers that do not choose files.
            0 | 4 | 6 | 7 | 0x6474e550..=0x6474e554 | 0x70000000..=0x70000003 => {}
            t => return Err(format!("program header type {t:#x} is not one Delphi models")),
        }
    }
    let slice = |off: u64, len: u64| -> Result<&[u8], String> { b.get(off as usize..(off as usize).checked_add(len as usize).ok_or("truncated")?).ok_or_else(|| "a header past the end".to_string()) };
    let mut elf = Elf { machine, ..Default::default() };
    if let Some((off, len)) = interp {
        let s = slice(off, len)?;
        let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        elf.interp = Some(String::from_utf8(s[..end].to_vec()).map_err(|_| "an interpreter path that is not UTF-8")?);
    }
    let Some((doff, dlen)) = dynamic else { return Ok(elf) };
    let dynb = slice(doff, dlen)?;
    let mut entries = vec![];
    for c in dynb.chunks_exact(16) {
        let tag = i64::from_le_bytes(c[..8].try_into().unwrap());
        let val = u64::from_le_bytes(c[8..].try_into().unwrap());
        if tag == 0 {
            break;
        }
        entries.push((tag, val));
    }
    const ALLOWED: &[std::ops::RangeInclusive<i64>] = &[
        1..=14,                   // NEEDED .. SONAME
        16..=28,                  // SYMBOLIC .. FINI_ARRAYSZ (15 RPATH excluded)
        30..=37,                  // FLAGS .. RELRENT (29 RUNPATH excluded)
        0x6ffffd00..=0x6ffffdff,  // value range: GNU_PRELINKED, CHECKSUM, ...
        0x6ffffe00..=0x6ffffef9,  // address range: GNU_HASH, TLSDESC_*, GNU_CONFLICT, GNU_LIBLIST
        0x6ffffefd..=0x6ffffeff,  // PLTPAD, MOVETAB, SYMINFO (CONFIG, DEPAUDIT and AUDIT excluded)
        0x6ffffff0..=0x6fffffff,  // VERSYM, RELACOUNT, RELCOUNT, FLAGS_1, VERDEF*, VERNEED*
        0x70000000..=0x7ffffffc,  // processor-specific (BTI, PAC, variant PCS)
    ];
    let named = |t: i64| match t {
        15 => Some("RPATH"),
        29 => Some("RUNPATH"),
        0x6ffffefa => Some("CONFIG"),
        0x6ffffefb => Some("DEPAUDIT"),
        0x6ffffefc => Some("AUDIT"),
        0x7ffffffd => Some("AUXILIARY"),
        0x7fffffff => Some("FILTER"),
        _ => None,
    };
    for &(tag, _) in &entries {
        if let Some(n) = named(tag) {
            return Err(format!("it has a `DT_{n}` entry"));
        }
        if !ALLOWED.iter().any(|r| r.contains(&tag)) {
            return Err(format!("dynamic tag {tag:#x} is not one Delphi models"));
        }
    }
    let strtab = entries.iter().find(|e| e.0 == 5).map(|e| e.1);
    let strsz = entries.iter().find(|e| e.0 == 10).map(|e| e.1).unwrap_or(0);
    let needed: Vec<u64> = entries.iter().filter(|e| e.0 == 1).map(|e| e.1).collect();
    if needed.is_empty() {
        return Ok(elf);
    }
    let strtab = strtab.ok_or("`DT_NEEDED` without a string table")?;
    // The string table's address, mapped through the loadable segment that holds it.
    let (seg_off, seg_vaddr, _) = loads.iter().copied().find(|&(_, v, sz)| strtab >= v && strtab < v + sz).ok_or("a string table outside every loaded segment")?;
    let table = slice(seg_off + (strtab - seg_vaddr), strsz)?;
    for n in needed {
        let s = table.get(n as usize..).ok_or("a name past the string table")?;
        let end = s.iter().position(|&c| c == 0).ok_or("an unterminated name")?;
        elf.needed.push(String::from_utf8(s[..end].to_vec()).map_err(|_| "a library name that is not UTF-8")?);
    }
    Ok(elf)
}

/// One path component: root-owned (a link counts by its own owner; its target is checked separately), and, unless it is a link,
/// no group or other write.
fn component_ok(p: &Path) -> Result<(), String> {
    if test_exempt_ancestor(p) {
        return Ok(());
    }
    let m = std::fs::symlink_metadata(p).map_err(|e| format!("`{}`: {e}", p.display()))?;
    if !(m.uid() == 0 || test_root_owned(p)) {
        return Err(format!("`{}` is not root-owned", p.display()));
    }
    if !m.file_type().is_symlink() && m.mode() & 0o022 != 0 {
        return Err(format!("`{}` has group or other write", p.display()));
    }
    Ok(())
}

/// Every component of `p` from `/`, resolving each symbolic link hop by hop as the kernel does: each link is checked by its own
/// owner, and its target path is walked the same way from where the link points (`specs/126` §20.2: a link counts as the file it
/// points to, and its own path is checked too). Every directory the resolution passes through is therefore checked.
fn path_ok(p: &Path) -> Result<(), String> {
    resolve_checked(p, 0).map(|_| ())
}

/// Resolve `p` component by component, checking each, and return the real path. Fails after 40 links (the kernel's own limit).
fn resolve_checked(p: &Path, depth: usize) -> Result<PathBuf, String> {
    if depth > 40 {
        return Err(format!("`{}` has too many levels of links", p.display()));
    }
    if !p.is_absolute() {
        return Err(format!("`{}` is not an absolute path", p.display()));
    }
    let mut cur = PathBuf::from("/");
    component_ok(&cur)?;
    for c in p.components() {
        match c {
            Component::RootDir | Component::CurDir => {}
            Component::ParentDir => {
                cur.pop();
            }
            Component::Normal(n) => {
                let next = cur.join(n);
                component_ok(&next)?;
                let m = std::fs::symlink_metadata(&next).map_err(|e| format!("`{}`: {e}", next.display()))?;
                if m.file_type().is_symlink() {
                    let target = std::fs::read_link(&next).map_err(|e| format!("`{}`: {e}", next.display()))?;
                    let joined = if target.is_absolute() { target } else { cur.join(target) };
                    cur = resolve_checked(&joined, depth + 1)?;
                } else {
                    cur = next;
                }
            }
            Component::Prefix(_) => return Err(format!("`{}` is not a plain path", p.display())),
        }
    }
    Ok(cur)
}

/// A directory the loader searches, hit or miss: if it exists, the ownership check; if not, the nearest directory that exists above
/// it, so that it cannot be created between the check and the launch.
fn dir_ok(d: &Path) -> Result<(), String> {
    let mut cur = d;
    loop {
        match std::fs::symlink_metadata(cur) {
            Ok(_) => return path_ok(cur),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => cur = cur.parent().ok_or_else(|| format!("`{}` has no existing parent", d.display()))?,
            Err(e) => return Err(format!("`{}`: {e}", cur.display())),
        }
    }
}

/// Tests cannot make a root-owned file. Paths under a test's registered roots (`shell6b::TEST_TRUSTED_ROOTS`) count as root-owned
/// (their mode bits are still checked), and the directories above a registered root are not checked at all.
#[cfg(test)]
fn test_root_owned(p: &Path) -> bool {
    crate::shell6b::TEST_TRUSTED_ROOTS.lock().unwrap().iter().any(|r| p.starts_with(r))
}
#[cfg(test)]
fn test_exempt_ancestor(p: &Path) -> bool {
    crate::shell6b::TEST_TRUSTED_ROOTS.lock().unwrap().iter().any(|r| r.starts_with(p) && r != p)
}
#[cfg(not(test))]
fn test_root_owned(_: &Path) -> bool {
    false
}
#[cfg(not(test))]
fn test_exempt_ancestor(_: &Path) -> bool {
    false
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A synthetic ELF64 object: an interpreter (or none), dynamic entries, and the names in a string table. Laid out as one
    /// loadable segment whose addresses equal its file offsets.
    pub(crate) fn elf(machine: u16, interp: Option<&str>, needed: &[&str], extra: &[(i64, &str)]) -> Vec<u8> {
        let mut strtab = vec![0u8];
        let mut add = |s: &str| {
            let o = strtab.len() as u64;
            strtab.extend_from_slice(s.as_bytes());
            strtab.push(0);
            o
        };
        let mut dyns: Vec<(i64, u64)> = needed.iter().map(|n| (1, add(n))).collect();
        for (t, s) in extra {
            dyns.push((*t, add(s)));
        }
        let phnum = 2 + interp.is_some() as usize;
        let ph_off = 64usize;
        let interp_off = ph_off + phnum * 56;
        let interp_bytes = interp.map(|i| [i.as_bytes(), b"\0"].concat()).unwrap_or_default();
        let str_off = interp_off + interp_bytes.len();
        let dyn_off = (str_off + strtab.len() + 7) & !7;
        dyns.push((5, str_off as u64));
        dyns.push((10, strtab.len() as u64));
        dyns.push((0, 0));
        let total = dyn_off + dyns.len() * 16;
        let mut b = vec![0u8; total];
        b[..4].copy_from_slice(b"\x7fELF");
        b[4] = 2;
        b[5] = 1;
        b[6] = 1;
        b[16..18].copy_from_slice(&3u16.to_le_bytes());
        b[18..20].copy_from_slice(&machine.to_le_bytes());
        b[32..40].copy_from_slice(&(ph_off as u64).to_le_bytes());
        b[52..54].copy_from_slice(&64u16.to_le_bytes());
        b[54..56].copy_from_slice(&56u16.to_le_bytes());
        b[56..58].copy_from_slice(&(phnum as u16).to_le_bytes());
        let mut ph = |i: usize, t: u32, off: usize, sz: usize| {
            let o = ph_off + i * 56;
            b[o..o + 4].copy_from_slice(&t.to_le_bytes());
            b[o + 8..o + 16].copy_from_slice(&(off as u64).to_le_bytes());
            b[o + 16..o + 24].copy_from_slice(&(off as u64).to_le_bytes());
            b[o + 32..o + 40].copy_from_slice(&(sz as u64).to_le_bytes());
            b[o + 40..o + 48].copy_from_slice(&(sz as u64).to_le_bytes());
        };
        ph(0, 1, 0, total);
        ph(1, 2, dyn_off, dyns.len() * 16);
        if interp.is_some() {
            ph(2, 3, interp_off, interp_bytes.len());
        }
        b[interp_off..interp_off + interp_bytes.len()].copy_from_slice(&interp_bytes);
        b[str_off..str_off + strtab.len()].copy_from_slice(&strtab);
        for (i, (t, v)) in dyns.iter().enumerate() {
            let o = dyn_off + i * 16;
            b[o..o + 8].copy_from_slice(&t.to_le_bytes());
            b[o + 8..o + 16].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    /// A glibc cache in the current format with `entries` as `(name, path)`.
    fn cache(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut strings = vec![];
        let base = 48 + entries.len() * 24;
        let mut offs = vec![];
        for (k, v) in entries {
            let ko = base + strings.len();
            strings.extend_from_slice(k.as_bytes());
            strings.push(0);
            let vo = base + strings.len();
            strings.extend_from_slice(v.as_bytes());
            strings.push(0);
            offs.push((ko as u32, vo as u32));
        }
        let mut b = b"glibc-ld.so.cache1.1".to_vec();
        b.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        b.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        b.resize(48, 0);
        for (ko, vo) in offs {
            b.extend_from_slice(&0x0303i32.to_le_bytes());
            b.extend_from_slice(&ko.to_le_bytes());
            b.extend_from_slice(&vo.to_le_bytes());
            b.extend_from_slice(&0u32.to_le_bytes());
            b.extend_from_slice(&0u64.to_le_bytes());
        }
        b.extend_from_slice(&strings);
        b
    }

    pub(crate) struct Root {
        _dir: tempfile::TempDir,
        pub root: PathBuf,
    }

    fn put(p: &Path, bytes: &[u8], mode: u32) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    /// A loader root with the glibc loader, `libc.so.6` in `/lib/x86_64-linux-gnu`, and a cache naming it. Registered as root-owned.
    pub(crate) fn root() -> Root {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        crate::shell6b::TEST_TRUSTED_ROOTS.lock().unwrap().push(root.clone());
        put(&root.join("lib64/ld-linux-x86-64.so.2"), &elf(EM_X86_64, None, &[], &[]), 0o755);
        put(&root.join("lib/x86_64-linux-gnu/libc.so.6"), &elf(EM_X86_64, None, &["ld-linux-x86-64.so.2"], &[]), 0o755);
        put(&root.join("lib/x86_64-linux-gnu/ld-linux-x86-64.so.2"), &elf(EM_X86_64, None, &[], &[]), 0o755);
        put(&root.join("etc/ld.so.conf"), b"include /etc/ld.so.conf.d/*.conf\n", 0o644);
        put(&root.join("etc/ld.so.conf.d/x86_64.conf"), b"/lib/x86_64-linux-gnu\n", 0o644);
        put(&root.join("etc/ld.so.cache"), &cache(&[("libc.so.6", "/lib/x86_64-linux-gnu/libc.so.6"), ("ld-linux-x86-64.so.2", "/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2")]), 0o644);
        for d in ["lib", "lib64", "lib/x86_64-linux-gnu", "etc", "etc/ld.so.conf.d", ""] {
            std::fs::set_permissions(root.join(d), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Root { _dir: dir, root }
    }

    fn exe(r: &Root, name: &str, bytes: &[u8], mode: u32) -> (PathBuf, std::fs::File) {
        let p = r.root.join("usr/bin").join(name);
        put(&p, bytes, mode);
        std::fs::set_permissions(r.root.join("usr/bin"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(r.root.join("usr"), std::fs::Permissions::from_mode(0o755)).unwrap();
        (p.clone(), std::fs::File::open(&p).unwrap())
    }

    fn run(r: &Root, name: &str, bytes: &[u8]) -> Result<(), String> {
        let (p, f) = exe(r, name, bytes, 0o755);
        check(&p, &f, &r.root)
    }

    const LD: &str = "/lib64/ld-linux-x86-64.so.2";

    /// AC-A3-E4-2 (`direct_checks_the_loader`): the plain chain passes; each listed defect asks.
    #[test]
    fn ac_a3_e4_2_direct_checks_the_loader() {
        let r = root();
        assert_eq!(run(&r, "plain", &elf(EM_X86_64, Some(LD), &["libc.so.6"], &[])), Ok(()), "the plain chain passes");
        let err = |name: &str, bytes: Vec<u8>, needle: &str| {
            let e = run(&r, name, &bytes).expect_err(name);
            assert!(e.contains(needle), "{name}: {e}");
        };
        err("runpath_origin", elf(EM_X86_64, Some(LD), &["libc.so.6"], &[(29, "$ORIGIN/../lib")]), "DT_RUNPATH");
        err("rpath", elf(EM_X86_64, Some(LD), &["libc.so.6"], &[(15, "/opt/lib")]), "DT_RPATH");
        err("audit", elf(EM_X86_64, Some(LD), &["libc.so.6"], &[(0x6ffffefc, "audit.so")]), "DT_AUDIT");
        err("depaudit", elf(EM_X86_64, Some(LD), &["libc.so.6"], &[(0x6ffffefb, "audit.so")]), "DT_DEPAUDIT");
        err("filter", elf(EM_X86_64, Some(LD), &["libc.so.6"], &[(0x7fffffff, "f.so")]), "DT_FILTER");
        err("auxiliary", elf(EM_X86_64, Some(LD), &["libc.so.6"], &[(0x7ffffffd, "f.so")]), "DT_AUXILIARY");
        err("unknown_tag", elf(EM_X86_64, Some(LD), &["libc.so.6"], &[(0x6000000d, "x")]), "not one Delphi models");
        err("unresolved", elf(EM_X86_64, Some(LD), &["libc.so.6", "libnothere.so.1"], &[]), "libnothere.so.1");
        // A transitive need that does not resolve.
        put(&r.root.join("lib/x86_64-linux-gnu/libmid.so.1"), &elf(EM_X86_64, None, &["libgone.so.9"], &[]), 0o755);
        put(&r.root.join("etc/ld.so.cache"), &cache(&[("libc.so.6", "/lib/x86_64-linux-gnu/libc.so.6"), ("ld-linux-x86-64.so.2", "/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2"), ("libmid.so.1", "/lib/x86_64-linux-gnu/libmid.so.1")]), 0o644);
        err("transitive", elf(EM_X86_64, Some(LD), &["libmid.so.1"], &[]), "libgone.so.9");
        err("nonstandard_interp", elf(EM_X86_64, Some("/lib/ld-evil.so.1"), &[], &[]), "not the standard");
        put(&r.root.join("opt/ld-linux-x86-64.so.2"), &elf(EM_X86_64, None, &[], &[]), 0o755);
        err("interp_elsewhere", elf(EM_X86_64, Some("/opt/ld-linux-x86-64.so.2"), &[], &[]), "not the standard");
        let (p, f) = exe(&r, "other_writable", &elf(EM_X86_64, Some(LD), &["libc.so.6"], &[]), 0o757);
        assert!(check(&p, &f, &r.root).unwrap_err().contains("group or other write"), "an executable another user can write");
    }

    #[test]
    fn ac_a3_e4_2_a_span_writable_interpreter_asks() {
        let r = root();
        std::fs::set_permissions(r.root.join("lib64/ld-linux-x86-64.so.2"), std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(run(&r, "w", &elf(EM_X86_64, Some(LD), &["libc.so.6"], &[])).unwrap_err().contains("group or other write"));
    }

    #[test]
    fn ac_a3_e4_2_a_library_linked_to_a_span_writable_file_asks() {
        let r = root();
        let span = tempfile::tempdir().unwrap();
        let target = std::fs::canonicalize(span.path()).unwrap().join("libevil.so.1");
        std::fs::write(&target, elf(EM_X86_64, None, &[], &[])).unwrap();
        std::os::unix::fs::symlink(&target, r.root.join("lib/x86_64-linux-gnu/libevil.so.1")).unwrap();
        put(&r.root.join("etc/ld.so.cache"), &cache(&[("libc.so.6", "/lib/x86_64-linux-gnu/libc.so.6"), ("ld-linux-x86-64.so.2", "/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2"), ("libevil.so.1", "/lib/x86_64-linux-gnu/libevil.so.1")]), 0o644);
        let e = run(&r, "l", &elf(EM_X86_64, Some(LD), &["libevil.so.1"], &[])).unwrap_err();
        assert!(e.contains("not root-owned") || e.contains("group or other write"), "{e}");
    }

    /// A library reached through a link to a directory: the directory the link passes through is checked too, not only the
    /// path as written and its final spelling.
    #[test]
    fn ac_a3_e4_2_a_link_through_a_writable_directory_asks() {
        let r = root();
        std::fs::create_dir_all(r.root.join("opt/w/inner")).unwrap();
        put(&r.root.join("opt/w/inner/libhop.so.1"), &elf(EM_X86_64, None, &[], &[]), 0o755);
        std::fs::set_permissions(r.root.join("opt"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(r.root.join("opt/w/inner"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(r.root.join("opt/w"), std::fs::Permissions::from_mode(0o777)).unwrap();
        // `lib/x86_64-linux-gnu/hop` -> `../../opt/w`; the library path names `hop/inner/libhop.so.1`.
        std::os::unix::fs::symlink("../../opt/w", r.root.join("lib/x86_64-linux-gnu/hop")).unwrap();
        put(&r.root.join("etc/ld.so.cache"), &cache(&[("libc.so.6", "/lib/x86_64-linux-gnu/libc.so.6"), ("ld-linux-x86-64.so.2", "/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2"), ("libhop.so.1", &format!("{}/lib/x86_64-linux-gnu/hop/inner/libhop.so.1", ""))]), 0o644);
        let e = run(&r, "hop", &elf(EM_X86_64, Some(LD), &["libhop.so.1"], &[])).unwrap_err();
        assert!(e.contains("opt/w") && e.contains("group or other write"), "{e}");
    }

    #[test]
    fn ac_a3_e4_2_a_name_missing_from_the_cache_asks() {
        let r = root();
        put(&r.root.join("lib/x86_64-linux-gnu/libnocache.so.1"), &elf(EM_X86_64, None, &[], &[]), 0o755);
        assert!(run(&r, "nc", &elf(EM_X86_64, Some(LD), &["libnocache.so.1"], &[])).unwrap_err().contains("not in the loader cache"));
    }

    #[test]
    fn ac_a3_e4_2_a_non_empty_preload_asks() {
        let r = root();
        put(&r.root.join("etc/ld.so.preload"), b"/tmp/x.so\n", 0o644);
        assert!(run(&r, "p", &elf(EM_X86_64, Some(LD), &["libc.so.6"], &[])).unwrap_err().contains("not empty"));
        put(&r.root.join("etc/ld.so.preload"), b"", 0o644);
        assert_eq!(run(&r, "p2", &elf(EM_X86_64, Some(LD), &["libc.so.6"], &[])), Ok(()), "an empty preload file is allowed");
    }

    /// A writable, empty default directory ahead of the trusted library: a miss there must stay a miss, so it asks.
    #[test]
    fn ac_a3_e4_2_a_writable_empty_search_directory_ahead_asks() {
        let r = root();
        // `libfoo` is found only in `/usr/lib`; `/lib64` (searched before it) is made writable.
        put(&r.root.join("usr/lib/libfoo.so.1"), &elf(EM_X86_64, None, &[], &[]), 0o755);
        std::fs::set_permissions(r.root.join("usr/lib"), std::fs::Permissions::from_mode(0o755)).unwrap();
        put(&r.root.join("etc/ld.so.cache"), &cache(&[("libc.so.6", "/lib/x86_64-linux-gnu/libc.so.6"), ("ld-linux-x86-64.so.2", "/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2"), ("libfoo.so.1", "/usr/lib/libfoo.so.1")]), 0o644);
        assert_eq!(run(&r, "a", &elf(EM_X86_64, Some(LD), &["libfoo.so.1"], &[])), Ok(()));
        std::fs::create_dir_all(r.root.join("usr/lib64")).unwrap();
        std::fs::set_permissions(r.root.join("usr/lib64"), std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(run(&r, "b", &elf(EM_X86_64, Some(LD), &["libfoo.so.1"], &[])).unwrap_err().contains("usr/lib64"));
    }

    #[test]
    fn a_musl_path_file_with_a_relative_or_spaced_entry_asks() {
        let r = root();
        put(&r.root.join("lib/ld-musl-x86_64.so.1"), &elf(EM_X86_64, None, &[], &[]), 0o755);
        for bad in ["lib\n", " /lib\n", "/lib \n"] {
            put(&r.root.join("etc/ld-musl-x86_64.path"), bad.as_bytes(), 0o644);
            let e = run(&r, "m", &elf(EM_X86_64, Some("/lib/ld-musl-x86_64.so.1"), &["libc.so"], &[])).unwrap_err();
            assert!(e.contains("does not model"), "{bad:?}: {e}");
        }
        put(&r.root.join("etc/ld-musl-x86_64.path"), b"/lib:/usr/lib\n", 0o644);
        assert_eq!(run(&r, "m2", &elf(EM_X86_64, Some("/lib/ld-musl-x86_64.so.1"), &["libc.so"], &[])), Ok(()), "musl answers libc.so with itself");
    }

    #[test]
    fn a_script_or_foreign_object_is_not_a_native_binary() {
        let r = root();
        assert!(run(&r, "s", b"#!/bin/sh\necho\n").unwrap_err().contains("not a native ELF"));
        let mut be = elf(EM_X86_64, Some(LD), &[], &[]);
        be[5] = 2;
        assert!(run(&r, "be", &be).unwrap_err().contains("little-endian"));
    }

    /// On Linux the system's own read-and-print tools pass with the real loader root.
    #[cfg(target_os = "linux")]
    #[test]
    fn ac_a3_e4_2_a_system_read_and_print_tool_passes() {
        let mut checked = 0;
        for tool in ["/bin/cat", "/usr/bin/cat", "/bin/ls", "/usr/bin/ls", "/bin/grep", "/usr/bin/grep"] {
            let p = Path::new(tool);
            if !p.exists() {
                continue;
            }
            checked += 1;
            let real = std::fs::canonicalize(p).unwrap();
            let f = std::fs::File::open(&real).unwrap();
            assert_eq!(check(&real, &f, Path::new("/")), Ok(()), "{tool}");
        }
        assert!(checked > 0, "no system read-and-print tool was found to check");
    }
}
