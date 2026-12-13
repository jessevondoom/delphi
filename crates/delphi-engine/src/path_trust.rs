//! Spec 074 §13.2: the one write rule for a component of a path Delphi runs a program from (the host CLI that `delphi connect`
//! runs, and the launch path `~/.local/bin/delphi`). A component nobody else can write passes; on macOS only, a component that
//! only the local `admin` group can write passes too, as a caution the operator is shown. Anything else writable by group or
//! others does not.

use std::path::Path;

/// The local `admin` group's id on macOS. §13.2 item 3 needs the id and the name together.
pub const ADMIN_GID: u32 = 80;

/// The probes the rule reads, injectable so tests can cover groups and ACLs a test machine cannot create.
#[derive(Clone, Copy)]
pub struct Probes {
    /// Whether the `admin` allowance applies at all: macOS only (§13.2: "On Linux and every other system, nothing changes").
    pub allowance: bool,
    /// The name of a group id from the local group database; `None` when the lookup fails.
    pub group_name: fn(u32) -> Option<String>,
    /// Whether `path` carries an extended ACL, or one that cannot be read (fail closed).
    pub has_acl: fn(&Path) -> bool,
}

impl Probes {
    /// The probes of this machine.
    pub fn host() -> Probes {
        Probes { allowance: cfg!(target_os = "macos"), group_name, has_acl: has_extended_acl }
    }
}

/// What the write check says about one component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Write {
    /// Not writable by group or others: judged as before §13.
    Safe,
    /// Writable by its group only, that group is id 80 named `admin`, no extended ACL, on macOS: passes, with the caution.
    Admin,
    /// Writable by others, or by any other group, or the allowance does not hold.
    Unsafe,
}

/// §13.2 items 2-4 for a component with `mode` and `gid` (ownership, item 1, is the caller's check, as before).
pub fn write_check(path: &Path, mode: u32, gid: u32, probes: &Probes) -> Write {
    if mode & 0o022 == 0 {
        return Write::Safe;
    }
    if mode & 0o002 != 0 || !probes.allowance {
        return Write::Unsafe;
    }
    if gid == ADMIN_GID && (probes.group_name)(gid).as_deref() == Some("admin") && !(probes.has_acl)(path) {
        Write::Admin
    } else {
        Write::Unsafe
    }
}

/// The caution for a component passed under §13.2 item 3, without the leading `caution: ` and the closing full stop, so each
/// caller frames it the same way.
pub fn admin_caution(path: &Path) -> String {
    format!("{} is writable by the admin group (Homebrew's default): any administrator account on this Mac can change the program Delphi runs here, without a password", path.display())
}

/// The plain cure §13.2 adds to a refusal of a component writable by group or others.
pub const CURE: &str = "so Delphi will not run the program under it. Fix the folder's permissions, or run the commands below yourself";

/// The group name of `gid` from the local group database, through the reentrant `getgrgid_r`.
fn group_name(gid: u32) -> Option<String> {
    let mut buf = vec![0 as libc::c_char; 16 * 1024];
    // SAFETY: zeroed is a valid bit pattern for `group`; getgrgid_r writes into `grp` and `buf` within the length given, and
    // `out` is either null or points at `grp`, whose string fields point into `buf`, both alive while they are read.
    unsafe {
        let mut grp: libc::group = std::mem::zeroed();
        let mut out: *mut libc::group = std::ptr::null_mut();
        let rc = libc::getgrgid_r(gid as libc::gid_t, &mut grp, buf.as_mut_ptr(), buf.len(), &mut out);
        if rc != 0 || out.is_null() || (*out).gr_name.is_null() {
            return None;
        }
        std::ffi::CStr::from_ptr((*out).gr_name).to_str().ok().map(str::to_string)
    }
}

/// macOS: whether `path` carries an extended ACL (`acl_get_link_np(path, ACL_TYPE_EXTENDED)` returns one). A null result is "no
/// ACL" only when the error is `ENOENT` (the caller has just inspected the component, so it exists); any other failure counts as
/// an ACL (§13.2 item 4 fails closed).
#[cfg(target_os = "macos")]
fn has_extended_acl(path: &Path) -> bool {
    use std::ffi::c_void;
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn acl_get_link_np(path: *const libc::c_char, ty: libc::c_int) -> *mut c_void;
        fn acl_free(obj: *mut c_void) -> libc::c_int;
    }
    const ACL_TYPE_EXTENDED: libc::c_int = 0x100;
    let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return true };
    // SAFETY: `c` is a valid C string; a returned ACL is freed once and not used after.
    unsafe {
        let acl = acl_get_link_np(c.as_ptr(), ACL_TYPE_EXTENDED);
        if acl.is_null() {
            return std::io::Error::last_os_error().raw_os_error() != Some(libc::ENOENT);
        }
        acl_free(acl);
        true
    }
}

/// Elsewhere the allowance never applies, so the probe is never asked; a POSIX ACL's mask shows in the group bits anyway.
#[cfg(not(target_os = "macos"))]
fn has_extended_acl(_path: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probes(group_name: fn(u32) -> Option<String>, has_acl: fn(&Path) -> bool) -> Probes {
        Probes { allowance: true, group_name, has_acl }
    }
    fn local(gid: u32) -> Option<String> {
        match gid {
            80 => Some("admin".into()),
            81 => Some("admin".into()), // a second group of that name: refused, the id must be 80 too
            20 => Some("staff".into()),
            _ => None,
        }
    }
    fn no_acl(_: &Path) -> bool {
        false
    }

    /// AC-U3e-3: group identity is the id and the name together, through an injected lookup.
    #[test]
    fn ac_u3e_3_admin_is_id_80_and_the_name_admin_together() {
        let p = Path::new("/usr/local/Caskroom");
        assert_eq!(write_check(p, 0o40775, 80, &probes(local, no_acl)), Write::Admin, "(80, admin) passes");
        assert_eq!(write_check(p, 0o40775, 81, &probes(local, no_acl)), Write::Unsafe, "(81, admin) is refused");
        assert_eq!(write_check(p, 0o40775, 80, &probes(|_| Some("wheel".into()), no_acl)), Write::Unsafe, "(80, wheel) is refused");
        assert_eq!(write_check(p, 0o40775, 80, &probes(|_| None, no_acl)), Write::Unsafe, "a failed lookup is refused");
        assert_eq!(write_check(p, 0o40775, 20, &probes(local, no_acl)), Write::Unsafe, "staff (every local user) is refused");
    }

    /// AC-U3e-1 (rule level): world-writable is refused whatever the group; not group-writable is judged as before.
    #[test]
    fn ac_u3e_1_world_writable_is_refused_and_a_closed_folder_is_unchanged() {
        let p = Path::new("/x");
        assert_eq!(write_check(p, 0o40777, 80, &probes(local, no_acl)), Write::Unsafe);
        assert_eq!(write_check(p, 0o40757, 80, &probes(local, no_acl)), Write::Unsafe, "others-writable without group write");
        assert_eq!(write_check(p, 0o40755, 81, &probes(|_| None, |_| true)), Write::Safe, "item 4: a closed folder is judged as today");
        assert_eq!(write_check(p, 0o40775, 80, &Probes { allowance: false, ..probes(local, no_acl) }), Write::Unsafe, "no allowance off macOS");
    }

    /// AC-U3e-4 (injected): a component relying on item 3 with an extended ACL, or one that cannot be read, is refused.
    #[test]
    fn ac_u3e_4_an_acl_on_an_admin_folder_is_refused() {
        let p = Path::new("/usr/local/Caskroom");
        assert_eq!(write_check(p, 0o40775, 80, &probes(local, |_| true)), Write::Unsafe);
    }

    /// The caution is §13.2's text, word for word.
    #[test]
    fn the_caution_is_the_spec_line() {
        assert_eq!(
            format!("caution: {}.", admin_caution(Path::new("/usr/local/Caskroom"))),
            "caution: /usr/local/Caskroom is writable by the admin group (Homebrew's default): any administrator account on this Mac can change the program Delphi runs here, without a password."
        );
    }

    /// The real probes: the group database names gid 80 `admin` on macOS, and a fresh file has no ACL.
    #[test]
    fn the_host_probes_read_this_machine() {
        if cfg!(target_os = "macos") {
            assert_eq!(group_name(ADMIN_GID).as_deref(), Some("admin"));
            let t = tempfile::tempdir().unwrap();
            assert!(!has_extended_acl(t.path()), "a fresh folder has no extended ACL");
        }
        assert!(Probes::host().allowance == cfg!(target_os = "macos"));
    }
}
