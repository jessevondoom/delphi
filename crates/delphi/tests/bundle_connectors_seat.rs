//! `specs/027` §12 item 3: the connector report of `bundle add` (and `--dry-run`), `bundle list` and `doctor` is the operator's.
//! Through the real binary: inside an agent seat (`DELPHI_SEAT`, `DELPHI_BRIDGE_SOCKET`, `DELPHI_BRIDGE_TOKEN`) the output,
//! stdout and stderr each normalised only by replacing the home's path, are the same on an install that has the connector the bundle declares and on
//! one that has not; every command succeeds and `add` installs the bundle. At a terminal the operator sees `present` and
//! `missing`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");
const SEAT_VARS: [&str; 3] = ["DELPHI_SEAT", "DELPHI_BRIDGE_SOCKET", "DELPHI_BRIDGE_TOKEN"];

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() { copy(&e.path(), &to.join(e.file_name())) } else { std::fs::copy(e.path(), to.join(e.file_name())).unwrap(); }
    }
}

/// What one run printed, stdout and stderr kept apart and each normalised (the home's path replaced), so that two homes compare
/// stream by stream: a line that moved from one stream to the other is a difference.
#[derive(Debug, PartialEq, Eq)]
struct Printed {
    stdout: String,
    stderr: String,
}

impl Printed {
    /// Does either stream hold `s`?
    fn contains(&self, s: &str) -> bool {
        self.stdout.contains(s) || self.stderr.contains(s)
    }
}

/// Run `delphi <args> --home <home> --workspace w`, inside a seat (`seat` names the marker) or not. Asserts it succeeded and
/// returns stdout and stderr, each normalised.
fn delphi(home: &Path, args: &[&str], seat: Option<&str>) -> Printed {
    let mut c = Command::new(DELPHI);
    c.args(args).arg("--home").arg(home).args(["--workspace", "w"]).stdin(Stdio::null()).env_remove("DELPHI_HOME").env_remove("DELPHI_WORKSPACE");
    for v in SEAT_VARS {
        c.env_remove(v);
    }
    if let Some(v) = seat {
        c.env(v, "1");
    }
    let o = c.output().unwrap();
    assert!(o.status.success(), "delphi {:?} (seat {:?}) exited {:?}: {}{}", args, seat, o.status.code(), String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    let norm = |b: &[u8]| String::from_utf8_lossy(b).replace(&home.display().to_string(), "<HOME>");
    Printed { stdout: norm(&o.stdout), stderr: norm(&o.stderr) }
}

fn home_with_workspace(root: &Path, name: &str, connector: bool) -> PathBuf {
    let home = root.join(name);
    let o = Command::new(DELPHI).args(["init", "--non-interactive", "--workspace", "w"]).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_HOME").stdin(Stdio::null()).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    if connector {
        let cfg = home.join("workspaces/w/config.toml");
        let mut text = std::fs::read_to_string(&cfg).unwrap();
        text.push_str("\n[connectors.slack]\nurl = \"https://mcp.slack.example/mcp\"\nhosts = [\"mcp.slack.example\"]\nroles = [\"orchestrator\"]\ntools = { search = \"read\" }\n");
        std::fs::write(&cfg, text).unwrap();
    }
    home
}

/// The bundle the workspace's lock holds as active, by `org/name`.
fn installed(home: &Path) -> bool {
    std::fs::read_to_string(home.join("workspaces/w/local/bundles.lock")).is_ok_and(|t| t.contains("name = \"acme-platform\"") && t.contains("status = \"active\""))
}

/// The lines of the doctor's check 12 (`12 bundles`, `12c bundle connectors`), each stream's apart.
fn check_12(doctor: &Printed) -> (Vec<String>, Vec<String>) {
    let pick = |t: &str| t.lines().filter(|l| l.contains("] 12 ") || l.contains("] 12c ")).map(String::from).collect();
    (pick(&doctor.stdout), pick(&doctor.stderr))
}

#[test]
fn spec_027_ac_a1_3_inside_an_agent_seat_add_list_and_doctor_print_the_same_normalised_output_with_and_without_the_connector() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    copy(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../dev/bundles/acme-platform"), &src);
    let toml = std::fs::read_to_string(src.join("bundle.toml")).unwrap();
    std::fs::write(src.join("bundle.toml"), toml.replacen("connectors = []", "connectors = [\"slack\"]", 1)).unwrap();
    let o = Command::new(DELPHI).args(["bundle", "manifest"]).arg(&src).arg("--claude").output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let s = src.to_str().unwrap();

    for seat in SEAT_VARS {
        let root = tempfile::tempdir().unwrap();
        let with = home_with_workspace(root.path(), "with", true);
        let without = home_with_workspace(root.path(), "without", false);
        let dry = |h: &Path| delphi(h, &["bundle", "add", s, "--dry-run"], Some(seat));
        let (dw, dn) = (dry(&with), dry(&without));
        assert_eq!(dw, dn, "{seat}: add --dry-run, normalised");
        assert!(!installed(&with) && !installed(&without), "{seat}: a dry run installs nothing");
        assert!(dw.contains("connector report: shown to the operator only") && !dw.contains("slack: "), "{seat}: {dw:?}");
        let add = |h: &Path| delphi(h, &["bundle", "add", s], Some(seat));
        assert_eq!(add(&with), add(&without), "{seat}: add, normalised");
        assert!(installed(&with) && installed(&without), "{seat}: add installed the bundle on both homes");
        let list = |h: &Path| delphi(h, &["bundle", "list"], Some(seat));
        let (lw, ln) = (list(&with), list(&without));
        assert_eq!(lw, ln, "{seat}: list, normalised");
        assert!(lw.contains("acme/acme-platform"), "{seat}: {lw:?}");
        assert!(lw.contains("connector report: shown to the operator only"), "{seat}: {lw:?}");
        // The doctor's whole output cannot be identical: its checks 3 (taint-audit) and 7b (connectors), which predate this
        // report, read config.toml itself, and the host socket's name is derived from the home. Its bundle check is identical.
        let doctor = |h: &Path| check_12(&delphi(h, &["doctor"], Some(seat)));
        let (cw, cn) = (doctor(&with), doctor(&without));
        assert_eq!(cw, cn, "{seat}: doctor check 12, normalised");
        let all: Vec<&String> = cw.0.iter().chain(&cw.1).collect();
        assert!(all.iter().any(|l| l.contains("12c bundle connectors") && l.contains("shown to the operator only")) && !all.iter().any(|l| l.contains("slack")), "{seat}: {cw:?}");
    }

    // At a terminal (no seat marker) the operator sees the difference.
    let root = tempfile::tempdir().unwrap();
    let with = home_with_workspace(root.path(), "with", true);
    let without = home_with_workspace(root.path(), "without", false);
    assert!(delphi(&with, &["bundle", "add", s, "--dry-run"], None).contains("slack: present"));
    assert!(delphi(&without, &["bundle", "add", s, "--dry-run"], None).contains("slack: missing"));
    for h in [&with, &without] {
        delphi(h, &["bundle", "add", s], None);
        assert!(installed(h));
    }
    assert!(delphi(&with, &["bundle", "list"], None).contains("slack: present"));
    assert!(delphi(&without, &["bundle", "list"], None).contains("slack: missing"));
    let doc = check_12(&delphi(&without, &["doctor"], None));
    assert!(doc.0.iter().chain(&doc.1).any(|l| l.contains("[warn] 12c bundle connectors") && l.contains("`slack`")), "{doc:?}");
}
