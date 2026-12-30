//! Contract tests for questions to the operator and the Decisions page (REV-7, LIB-23). A number after the rule's id is its check. The
//! page itself is clicked through by `tests/dashboard/test_browser.py`. Checks 12 and 13 are live: no test shows them.

mod ports;

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct World {
    _t: tempfile::TempDir,
    home: PathBuf,
    proj: PathBuf,
    section: PathBuf,
    id: String,
}

fn quay() -> Value {
    json!({"title": "The first quay", "question": "Which quay do we survey first?", "why": "The boat is ours for one day.",
        "answers": [{"say": "The north quay", "means": "It is open all week."}, {"say": "The south quay", "means": "It needs a permit."}], "we_suggest": 1, "open": "https://example.org/quays"})
}

impl World {
    fn new() -> World {
        let t = tempfile::tempdir().unwrap();
        let base = t.path().canonicalize().unwrap();
        let (home, proj) = (base.join("home"), base.join("harbour"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&proj).unwrap();
        let mut w = World { _t: t, section: PathBuf::new(), home, proj, id: String::new() };
        w.id = w.json(&["project", "start", "--name", "Harbour"])["id"].as_str().unwrap().into();
        w.section = w.home.join("library/projects").join(&w.id);
        ports::own(&w.home.join("library"), &w.id);
        w
    }

    /// With these questions asked.
    fn asking(questions: &[Value]) -> World {
        let w = World::new();
        w.put("ask.json", &json!(questions).to_string());
        w.ok(&["open", "add", "--ask", "ask.json"]);
        w
    }

    fn put(&self, name: &str, text: &str) {
        std::fs::write(self.proj.join(name), text).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
        c.current_dir(&self.proj).env("HOME", "/nonexistent-delphi-home").env("DELPHI_NEXT_HOME", &self.home).env_remove("XDG_CONFIG_HOME").args(args).stdin(Stdio::null());
        c
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = self.command(args).output().unwrap();
        (String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap(), o.status.code().unwrap())
    }

    fn ok(&self, args: &[&str]) -> String {
        let (out, code) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {out}");
        out
    }

    /// Refused, with these words, and the list as it was.
    fn refused(&self, args: &[&str], says: &str) {
        let before = self.open();
        let (out, code) = self.run(args);
        assert!((code == 1 || code == 2) && out.contains(says), "{args:?}: {code} {out}");
        assert_eq!(self.open(), before, "{args:?}");
    }

    fn json(&self, args: &[&str]) -> Value {
        serde_json::from_str(&self.ok(&[args, &["--json"]].concat())).unwrap()
    }

    fn open(&self) -> String {
        std::fs::read_to_string(self.section.join("open.md")).unwrap_or_default()
    }

    /// Change the list by hand.
    fn by_hand(&self, from: &str, to: &str) {
        let text = self.open();
        assert!(text.contains(from), "{from}: {text}");
        std::fs::write(self.section.join("open.md"), text.replace(from, to)).unwrap();
    }

    fn entry(&self, id: &str) -> Value {
        let (open, closed) = (self.json(&["open", "list"]), self.json(&["open", "list", "--closed"]));
        let found: Vec<Value> = ["owed", "waiting"].iter().map(|p| &open[*p]).chain([&closed["closed"]]).flat_map(|l| l.as_array().unwrap()).filter(|e| e["id"] == id).cloned().collect();
        assert_eq!(found.len(), 1, "{id}: {open} {closed}");
        found[0].clone()
    }

    fn hash(&self, id: &str) -> String {
        self.entry(id)["ask"]["hash"].as_str().unwrap().into()
    }

    /// What the Decisions page holds of an entry, as the page was last made.
    fn shown(&self, id: &str) -> Value {
        let text = std::fs::read_to_string(self.section.join("reviews/index.html")).unwrap();
        let at = text.find(",A=").unwrap() + 3;
        let all = serde_json::Deserializer::from_str(&text[at..]).into_iter::<Value>().next().unwrap().unwrap();
        all.as_array().unwrap().iter().find(|e| e["id"] == id).cloned().unwrap_or(Value::Null)
    }

    /// A text as the page gives it: for each answer its entry, hash, minute, what it says, and own words.
    fn text(&self, answers: &[(&str, &str, u32, &str, &str)]) -> String {
        let mut out = format!("Decisions, answered on the operator dashboard\nProject: Harbour ({})\n", self.id);
        for (id, hash, minute, what, words) in answers {
            out.push_str(&format!("\n{id} [{hash}] {} {what}\n", time(*minute)));
            out.extend(words.lines().map(|l| format!("> {l}\n")));
        }
        out
    }

    /// File a pasted text.
    fn paste(&self, text: &str) -> (String, i32) {
        self.put("said.txt", text);
        self.run(&["spec", "review", "--answers", "said.txt"])
    }

    fn wait(&self) -> Child {
        let child = self.command(&["spec", "review", "--wait", "1"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let begun = Instant::now();
        while self.key().is_none_or(|(port, _)| TcpStream::connect(("127.0.0.1", port)).is_err()) {
            assert!(begun.elapsed() < Duration::from_secs(20), "it does not listen");
            std::thread::sleep(Duration::from_millis(50));
        }
        child
    }

    fn key(&self) -> Option<(u16, String)> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(self.home.join(format!("library/.local/reviews/{}.json", self.id))).ok()?).ok()?;
        Some((v["port"].as_u64()? as u16, v["key"].as_str()?.into()))
    }

    fn post(&self, body: &str) -> (u16, String) {
        let (port, key) = self.key().unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        s.write_all(format!("POST /?key={key} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        (out.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0), out.split("\r\n\r\n").nth(1).unwrap_or_default().into())
    }
}

fn time(minute: u32) -> String {
    format!("2026-12-01T10:{minute:02}:00.000Z")
}

fn end(child: Child) -> (String, i32) {
    let o = child.wait_with_output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap())
}

fn holding(dir: &Path, word: &str) -> Vec<String> {
    let mut found: Vec<String> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file() && String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()).contains(word)).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    found.sort();
    found
}

#[test]
fn rev_7_1_lib_23_a_question_is_in_the_list_and_on_the_page_and_in_no_other_file() {
    let w = World::asking(&[quay()]);
    assert_eq!(holding(&w.home, "zanz"), Vec::<String>::new());
    assert_eq!(holding(&w.home, "Which quay do we survey first?"), ["index.html", "open.md"]);
    let e = w.entry("O-1");
    assert_eq!((&e["part"], &e["request"], &e["ask"]["question"], &e["ask"]["we_suggest"], &e["ask"]["answers"][1]["means"]), (&json!("waiting"), &json!("The first quay"), &json!("Which quay do we survey first?"), &json!(1), &json!("It needs a permit.")));
    let list = w.ok(&["open", "list"]);
    for says in ["Which quay do we survey first?", "The south quay", "hash: ", "dashboard: ", "reviews/index.html"] {
        assert!(list.contains(says), "{says}: {list}");
    }
    let p = w.shown("O-1");
    assert_eq!((&p["hash"], &p["link"], &p["given"], &p["day"]), (&e["ask"]["hash"], &json!("https://example.org/quays"), &Value::Null, &e["day"]));
    // Status and a session's start count it as waiting on the operator.
    assert!(w.ok(&["status"]).contains("waiting on the operator: 1"));
    // It leaves by no way the list does not leave by.
    w.ok(&["cache", "rebuild"]);
    assert!(w.ok(&["library", "search", "survey"]).contains("0 files match"));
}

#[test]
fn rev_7_2_what_is_missing_or_does_not_fit_is_named_and_adds_nothing() {
    let w = World::new();
    std::fs::write(w.home.join("outside.md"), "x").unwrap();
    w.put("inside file.md", "x");
    std::os::unix::fs::symlink(w.home.join("outside.md"), w.proj.join("link.md")).unwrap();
    let a = |n: usize| json!((1..=n).map(|i| json!({"say": format!("Answer {i}"), "means": "It is done."})).collect::<Vec<_>>());
    for (key, value, says) in [
        ("answers", a(1), "two to four `answers`, not 1"),
        ("answers", a(5), "two to four `answers`, not 5"),
        ("answers", json!([{"say": "a", "means": "b"}, {"say": "c"}]), "`means` for answer 2"),
        ("why", json!(" "), "has no `why`"),
        ("title", Value::Null, "has no `title`"),
        ("we_suggest", json!(0), "answer 0, which is not there"),
        ("we_suggest", json!(3), "answer 3, which is not there"),
        ("we_suggest", json!("1"), "`we_suggest`"),
        ("open", json!("JavaScript:alert(1)"), "`open`"),
        ("open", json!("data:text/html,x"), "`open`"),
        ("open", json!("../home/outside.md"), "`open`"),
        ("open", json!("link.md"), "`open`"),
        ("open", json!("no-such.md"), "`open`"),
        ("asked", json!("2199-01-01"), "`asked`"),
        ("we_sugest", json!(1), "has `we_sugest`"),
    ] {
        let mut bad = quay();
        bad[key] = value;
        w.put("ask.json", &json!([quay(), bad]).to_string());
        w.refused(&["open", "add", "--ask", "ask.json"], says);
        w.refused(&["open", "add", "--ask", "ask.json"], "question 2");
    }
    for bad in ["{", "[]", "{}", "[1]"] {
        w.put("ask.json", bad);
        w.refused(&["open", "add", "--ask", "ask.json"], "nothing was added");
    }
    assert_eq!(w.open(), "");
    let mut good = quay();
    good["open"] = json!("inside file.md");
    good["asked"] = json!("2026-12-01");
    w.put("ask.json", &json!([good]).to_string());
    w.refused(&["open", "add", "words", "--ask", "ask.json"], "--ask");
    w.ok(&["open", "add", "--ask", "ask.json"]);
    let p = w.shown("O-1");
    assert_eq!((p["link"].as_str().unwrap(), &p["day"]), (format!("file://{}/inside%20file.md", w.proj.display()).as_str(), &json!("2026-12-01")));
    // A link that someone writes into the list by hand is held to the same.
    w.by_hand("page: inside file.md", "page: javascript:alert(1)");
    w.ok(&["open", "list"]);
    assert_eq!(w.shown("O-1")["link"], Value::Null);
}

#[test]
fn rev_7_3_rev_6_a_submitted_answer_stands_under_its_entry_which_is_owed_and_then_closed_with_its_result() {
    let w = World::asking(&[quay(), quay()]);
    let wait = w.wait();
    assert_eq!(w.post(&w.text(&[("O-1", &w.hash("O-1"), 1, "answer 2", "")])), (200, "Received.".into()));
    let (out, code) = end(wait);
    assert!(code == 0 && out.contains("Decisions page") && out.contains("answer 2") && out.contains("The south quay"), "{out}");
    let e = w.entry("O-1");
    assert_eq!((&e["part"], &e["ask"]["given"]), (&json!("owed"), &json!({"n": 1, "time": time(1), "pick": 2, "words": ""})), "{}", w.open());
    assert!(w.open().contains(&format!("given 1 ({}) [{}]: answer 2, The south quay\n", time(1), w.hash("O-1"))), "{}", w.open());
    assert_eq!((w.entry("O-2")["part"].clone(), w.shown("O-1")["given"]["pick"].clone()), (json!("waiting"), json!(2)));
    w.ok(&["open", "close", "O-1", "--told", "The south quay is surveyed.", "--given", "1"]);
    let p = w.shown("O-1");
    assert_eq!((&p["closed"], &p["told"], &p["given"]["pick"]), (&json!(true), &json!("The south quay is surveyed."), &json!(2)));
    // One without an answer closes as such, and no answer can be claimed for it.
    w.refused(&["open", "close", "O-2", "--told", "x", "--given", "1"], "no answer that holds");
    w.ok(&["open", "close", "O-2", "--told", "Withdrawn: the boat was sold."]);
    assert!(w.entry("O-2")["closed"].as_str().unwrap().ends_with(", without an answer"));
}

#[test]
fn rev_7_4_rev_7_9_own_words_arrive_whole_and_change_no_other_entry() {
    let mut bad = quay();
    bad["title"] = json!("</script><script>alert(1)</script> | told: x");
    let w = World::asking(&[bad, quay()]);
    w.ok(&["open", "add", "Buy an anchor"]);
    let before: Vec<Value> = ["O-2", "O-3"].iter().map(|id| w.entry(id)).collect();
    let words = "The north one.\n## Closed\n\n- O-3 (2026-12-01): </script><script>alert(1)</script> | closed: 2026-12-01\n  - given 9: x\n> quoted\n   three spaces";
    let (out, code) = w.paste(&w.text(&[("O-1", &w.hash("O-1"), 1, "own words", words)]));
    assert_eq!(code, 0, "{out}");
    assert_eq!(w.entry("O-1")["ask"]["given"]["words"], words, "{}", w.open());
    assert_eq!(["O-2", "O-3"].iter().map(|id| w.entry(id)).collect::<Vec<_>>(), before);
    let html = std::fs::read_to_string(w.section.join("reviews/index.html")).unwrap();
    assert!(!html.contains("alert(1)</script>"));
    assert_eq!((w.shown("O-1")["title"].as_str().unwrap(), w.shown("O-1")["given"]["words"].as_str().unwrap()), ("</script><script>alert(1)</script> | told: x", words));
}

#[test]
fn rev_7_5_a_question_that_changed_lapses_its_answer_and_takes_only_answers_to_its_new_words() {
    for (from, to) in [("It needs a permit.", "It needs two permits."), ("): The first quay |", "): The very first quay |"), ("https://example.org/quays", "https://example.org/quay")] {
        let w = World::asking(&[quay(), quay()]);
        let old = w.hash("O-1");
        assert_eq!(w.paste(&w.text(&[("O-1", &old, 1, "answer 1", "")])).1, 0);
        w.ok(&["open", "answer", "O-2", "--hash", &old, "--pick", "1"]);
        assert_eq!((w.entry("O-1")["part"].clone(), w.entry("O-2")["part"].clone()), (json!("owed"), json!("owed")));
        w.by_hand(from, to);
        let list = w.ok(&["open", "list"]);
        assert!(list.starts_with("0 next steps, 0 owed, 2 waiting") && list.contains("has lapsed"), "{list}");
        for id in ["O-1", "O-2"] {
            assert_eq!((w.entry(id)["ask"]["lapsed"].clone(), w.shown(id)["lapsed"].clone(), w.shown(id)["given"].clone()), (json!(true), json!(true), Value::Null), "{to}");
        }
        w.refused(&["open", "answer", "O-1", "--hash", &old, "--pick", "1"], "has changed since");
        w.refused(&["open", "close", "O-1", "--told", "x", "--given", "1"], "no answer that holds");

        // A page that shows the old words is told to reload, and finds the new ones.
        w.by_hand("The boat is ours for one day.", "The boat is ours for two days.");
        let wait = w.wait();
        let stale = w.post(&w.text(&[("O-1", &old, 2, "answer 1", "")]));
        assert!(stale.0 == 409 && stale.1.contains("O-1 has changed since") && stale.1.contains("Reload"), "{stale:?}");
        assert_eq!(w.shown("O-1")["why"], "The boat is ours for two days.");
        let new = w.shown("O-1")["hash"].as_str().unwrap().to_string();
        assert_eq!(w.post(&w.text(&[("O-1", &new, 3, "answer 1", "")])).0, 200);
        assert_eq!(end(wait).1, 0);
        assert_eq!(w.entry("O-1")["ask"]["given"]["n"], 2);
    }
}

#[test]
fn rev_7_6_the_answer_entered_last_holds_and_a_close_names_the_one_acted_on() {
    let w = World::asking(&[quay()]);
    let h = w.hash("O-1");
    let (first, second) = (w.text(&[("O-1", &h, 1, "answer 1", "")]), w.text(&[("O-1", &h, 5, "answer 2", "the south one")]));
    assert_eq!((w.paste(&first).1, w.paste(&second).1), (0, 0));
    assert_eq!(w.entry("O-1")["ask"]["given"]["n"], 2);
    assert!(w.ok(&["open", "list"]).contains("closing it takes `--given 2`"));
    let filed = w.open();
    let (out, code) = w.paste(&second);
    assert!(code == 0 && out.contains("filed already"), "{out}");
    assert_eq!(w.open(), filed, "one text sent twice is filed once");
    let (out, code) = w.paste(&w.text(&[("O-1", &h, 3, "answer 1", "")]));
    assert!(code == 1 && out.contains("O-1 already has an answer entered later") && w.open() == filed, "{out}");
    w.refused(&["open", "close", "O-1", "--told", "x"], "--given 2");
    w.refused(&["open", "close", "O-1", "--told", "x", "--given", "1"], "--given 2");
    let (out, code) = w.run(&["open", "close", "O-1", "--told", "x", "--answer", "2"]);
    assert!(code != 0 && w.open() == filed, "the option has one name: {out}");
    // One given in the session now is later than both, and an old text no longer goes in.
    w.ok(&["open", "answer", "O-1", "--hash", &h, "Neither.\nWait a week."]);
    assert_eq!((w.entry("O-1")["ask"]["given"]["n"].clone(), w.entry("O-1")["ask"]["given"]["words"].clone()), (json!(3), json!("Neither.\nWait a week.")));
    let filed = w.open();
    assert!(w.paste(&second).1 == 1 && w.open() == filed);
    w.ok(&["open", "close", "O-1", "--told", "We wait a week.", "--given", "3"]);
    assert!(w.entry("O-1")["closed"].as_str().unwrap().ends_with(", on answer 3"));
    w.refused(&["open", "answer", "O-1", "--hash", &h, "--pick", "1"], "closed");
    let (out, code) = w.paste(&w.text(&[("O-1", &h, 59, "answer 1", "")]));
    assert!(code == 1 && out.contains("O-1 is closed"), "{out}");
    w.ok(&["open", "add", "Buy an anchor"]);
    w.refused(&["open", "close", "O-2", "--told", "x", "--given", "1"], "asks no question");
    w.refused(&["open", "answer", "O-2", "--hash", &h, "--pick", "1"], "asks no question");
}

#[test]
fn rev_7_7_an_entry_that_waits_for_a_terminal_has_no_button_and_no_answer_lets_a_bundle_go() {
    let w = World::asking(&[json!({"title": "Send the bundle?", "question": "Send it unchecked?", "why": "No reader has seen it.", "answers": [{"say": "Yes", "means": "It goes."}, {"say": "No", "means": "It stays."}]})]);
    w.ok(&["open", "add", "An override for the harbour bundle", "--waiting"]);
    w.ok(&["open", "state", "O-2", "Type the reason at a terminal: `delphi bundle make`"]);
    let p = w.shown("O-2");
    assert_eq!((&p["hash"], &p["stands"], &p["closed"]), (&Value::Null, &json!("Type the reason at a terminal: `delphi bundle make`"), &json!(false)));
    let bundle = w.home.join("bundle");
    let bundle = bundle.to_str().unwrap();
    w.ok(&["bundle", "start", bundle, "--name", "Port"]);
    std::fs::write(w.home.join("bundle/pages/quay.md"), "# Quay\n\nThe north quay is open.\n").or_else(|_| std::fs::create_dir_all(w.home.join("bundle/pages")).and_then(|_| std::fs::write(w.home.join("bundle/pages/quay.md"), "# Quay\n\nThe north quay is open.\n"))).unwrap();
    let before = w.run(&["bundle", "make", bundle]);
    assert_ne!(before.1, 0, "{}", before.0);
    assert_eq!(w.paste(&w.text(&[("O-1", &w.hash("O-1"), 1, "answer 1", "Yes, override it.")])).1, 0);
    assert_eq!(w.run(&["bundle", "make", bundle]), before, "an answer on the page is no override");
}

#[test]
fn rev_7_8_when_the_list_cannot_be_written_the_page_is_told_so() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::asking(&[quay()]);
    let h = w.hash("O-1");
    let wait = w.wait();
    let (list, mode) = (w.section.join("open.md"), std::fs::Permissions::from_mode);
    std::fs::set_permissions(&list, mode(0o444)).unwrap();
    let before = w.open();
    let got = w.post(&w.text(&[("O-1", &h, 1, "answer 1", "")]));
    assert!(got.0 == 500 && got.1.contains("could not be filed"), "{got:?}");
    let (out, code) = end(wait);
    assert!(code == 2 && out.contains("read-only"), "{out}");
    assert_eq!(w.paste(&w.text(&[("O-1", &h, 1, "answer 1", "")])).1, 2);
    std::fs::set_permissions(&list, mode(0o644)).unwrap();
    assert_eq!(w.open(), before);
}

#[test]
fn rev_7_10_a_text_with_one_answer_to_a_changed_question_files_none_and_a_new_question_hinders_nothing() {
    let w = World::asking(&[quay(), quay()]);
    let h = w.hash("O-1");
    let both = w.text(&[("O-1", &h, 1, "answer 1", ""), ("O-2", &h, 1, "answer 2", "")]);
    w.by_hand("- O-2 (", "- O-2  (");
    let text = w.open();
    let at = text.rfind("It is open all week.").unwrap();
    std::fs::write(w.section.join("open.md"), format!("{}It is shut.{}", &text[..at], &text[at + "It is open all week.".len()..])).unwrap();
    let changed = w.open();
    let (out, code) = w.paste(&both);
    assert!(code == 1 && out.contains("O-2 has changed since") && !out.contains("O-1 has") && w.open() == changed, "{out}");
    w.ok(&["open", "add", "--ask", "ask.json"]);
    let (out, code) = w.paste(&format!("Here:\r\n\r\n{}", w.text(&[("O-1", &h, 1, "answer 1", ""), ("O-2", &w.hash("O-2"), 1, "answer 2", "")]).replace('\n', "\r\n")));
    assert_eq!(code, 0, "{out}");
    assert_eq!(w.entry("O-3")["part"], "waiting");
    // Refused as a whole: another project's text, one that names no entry, one twice, one with a line that cannot be read.
    let filed = w.open();
    let one = w.text(&[("O-3", &w.hash("O-3"), 1, "answer 1", "")]);
    for (bad, says) in [(one.replace(&w.id, "elsewhere"), "another project"), (w.text(&[("O-9", &h, 1, "answer 1", "")]), "O-9"), (one.clone() + "and so on\n", "cannot be read"), (one.replace("answer 1", "answer 3"), "O-3"), (one.replace("answer 1", "own words"), "neither a pick nor words"), (one.clone() + one.split("\n\n").nth(1).unwrap(), "twice")] {
        let (out, code) = w.paste(&bad);
        assert!(code == 1 && out.contains(says) && w.open() == filed, "{says}: {out}");
    }
}

#[test]
fn rev_7_11_with_words_and_a_pick_both_are_filed() {
    let w = World::asking(&[quay()]);
    let (out, code) = w.paste(&w.text(&[("O-1", &w.hash("O-1"), 1, "answer 2", "The north one after all")]));
    assert!(code == 0 && out.contains("The north one after all"), "{out}");
    let given = json!({"n": 1, "time": time(1), "pick": 2, "words": "The north one after all"});
    assert_eq!((&w.entry("O-1")["ask"]["given"], &w.shown("O-1")["given"]), (&given, &given));
    assert!(w.open().contains("answer 2, The south quay\n      > The north one after all\n"), "{}", w.open());
}

#[test]
fn rev_7_every_other_byte_of_the_list_stays_and_the_page_follows_each_change() {
    let w = World::new();
    std::fs::create_dir_all(&w.section).unwrap();
    std::fs::write(w.section.join("open.md"), "# My list\n\nA note of mine.\n\n## Owed to the operator\n- O-1 (2026-12-01): mine | odd: kept\n\tmy own line\n\n## Waiting on the operator\n\nMore of mine.  \n\n## Closed\n* O-2: old\n").unwrap();
    w.put("ask.json", &json!([quay()]).to_string());
    w.ok(&["open", "add", "--ask", "ask.json"]);
    w.ok(&["open", "answer", "O-3", "--hash", &w.hash("O-3"), "--pick", "1"]);
    let text = w.open();
    for kept in ["# My list\n\nA note of mine.\n\n## Owed to the operator\n- O-1 (2026-12-01): mine | odd: kept\n\tmy own line\n", "\n\nMore of mine.  \n\n## Closed\n* O-2: old\n"] {
        assert!(text.contains(kept), "{text}");
    }
    // A list changed by hand is on the page after the next look at it.
    w.by_hand("mine | odd", "ours | odd");
    w.ok(&["open", "state", "O-1", "with the clerk", "--waiting"]);
    assert_eq!(w.shown("O-1")["title"], "ours | odd: kept");
    w.by_hand("ours | odd", "theirs | odd");
    w.ok(&["open", "list"]);
    assert_eq!(w.shown("O-1")["title"], "theirs | odd: kept");
    w.ok(&["decision", "save", "We start at the north quay."]);
    let page = std::fs::read(w.section.join("reviews/index.html")).unwrap();
    w.ok(&["open", "list"]);
    assert_eq!(std::fs::read(w.section.join("reviews/index.html")).unwrap(), page, "a save made the page again already");
}

#[test]
fn lib_23_rev_7_a_worker_files_no_answers() {
    let w = World::asking(&[quay()]);
    for command in ["delphi spec review --answers said.txt", "delphi spec review --wait 5", "delphi open answer O-1 --hash x --pick 1"] {
        let input = json!({"session_id": "s", "cwd": w.proj, "tool_name": "Bash", "agent_id": "a1", "agent_type": "delphi:builder", "tool_input": {"command": command}});
        let mut child = w.command(&["message", "hook", "inbox-guard", "--host", "claude-code"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
        let (out, code) = end(child);
        assert!(code == 2 && out.contains("only the root session"), "{command}: {code} {out}");
    }
}

#[test]
fn lib_23_a_worker_may_open_a_page_with_a_setting_that_names_delphis_folder() {
    let w = World::asking(&[quay()]);
    for (command, denied) in [("REPO=/Users/x/work/delphi open report.html", false), ("REPO=/Users/x/work/delphi delphi open add Quay", true)] {
        let input = json!({"session_id": "s", "cwd": w.proj, "tool_name": "Bash", "agent_id": "a1", "agent_type": "delphi:builder", "tool_input": {"command": command}});
        let mut child = w.command(&["message", "hook", "inbox-guard", "--host", "claude-code"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
        let (out, code) = end(child);
        assert_eq!(code == 2, denied, "{command}: {code} {out}");
    }
}

#[test]
fn lib_24_8_rev_5_old_words_on_the_dashboard_do_not_keep_an_entry_open() {
    // A library inside the project's folder, so that the search for old words comes past it.
    let mut w = World::new();
    w.proj = w.home.parent().unwrap().join("pier");
    std::fs::create_dir_all(w.proj.join("library")).unwrap();
    std::fs::write(w.home.join("config.toml"), format!("library = {:?}\n", w.proj.join("library").display().to_string())).unwrap();
    w.ok(&["project", "start", "--name", "Pier"]);
    w.ok(&["open", "add", "Call it a spec review, not a review page", "--gone", "review page"]);
    w.put("doc.md", "## A\n\nWords.\n");
    w.put("notes.json", &json!({"read_by": "nobody", "items": {"A": {"name": "A", "plain": "It was the review page."}}}).to_string());
    w.ok(&["spec", "review", "doc.md", "--notes", "notes.json"]);
    std::fs::remove_file(w.proj.join("notes.json")).unwrap();
    let reviews = walkdir::WalkDir::new(w.proj.join("library/projects")).into_iter().flatten().find(|e| e.file_name() == "reviews").unwrap().into_path();
    std::fs::write(reviews.join("doc.md.answers.txt"), "A [0123456789] approved: the review page, then\n").unwrap();
    // A folder of that name elsewhere is still searched.
    std::fs::create_dir(w.proj.join("reviews")).unwrap();
    w.put("reviews/mine.md", "The review page.\n");
    let (out, code) = w.run(&["open", "close", "O-1", "--told", "Renamed."]);
    assert!(code == 1 && out.contains("reviews/mine.md") && out.contains("in 1 place") && !out.contains("library/"), "{out}");
    std::fs::remove_file(w.proj.join("reviews/mine.md")).unwrap();
    w.ok(&["open", "close", "O-1", "--told", "Renamed."]);
}

#[test]
fn rev_7_rev_5_answers_are_filed_and_said_to_be_when_the_dashboard_cannot_be_made_again() {
    let w = World::asking(&[quay()]);
    let index = w.section.join("reviews/index.html");
    let text = w.text(&[("O-1", &w.hash("O-1"), 1, "answer 1", "")]);
    std::fs::remove_file(&index).unwrap();
    std::fs::create_dir(&index).unwrap();
    let (out, code) = w.paste(&text);
    assert!(code == 0 && out.contains("answer 1") && out.contains("the operator dashboard was not made: "), "{code} {out}");
    assert_eq!(w.entry("O-1")["ask"]["given"]["pick"], 1);
}

#[test]
fn rev_7_without_python_the_list_still_works_and_says_the_page_was_not_made() {
    let w = World::new();
    w.put("ask.json", &json!([quay()]).to_string());
    let run = |args: &[&str]| {
        let o = w.command(args).env("PATH", "/nonexistent").env("DELPHI_NEXT_TEST_PATH_ONLY", "1").output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned(), o.status.code())
    };
    let (out, code) = run(&["open", "add", "--ask", "ask.json"]);
    assert!(code == Some(0) && out.contains("needs Python"), "{out}");
    let (out, code) = run(&["open", "list"]);
    assert!(code == Some(0) && out.contains("Which quay do we survey first?") && out.contains("needs Python"), "{out}");
}

fn ready_batch() -> Value {
    json!({
        "title": "Land dashboard slice B",
        "kind": "ready",
        "question": "Approve these targets once checks pass?",
        "why": "Wait for the gate before landing.",
        "targets": [
            {"label": "build/dashboard-b", "hash": "1c9f3b91"},
            {"label": "build/docs", "hash": "deadbeef"}
        ]
    })
}

#[test]
fn rev_7_ready_kind_validation_and_defaults() {
    let w = World::new();
    // Invalid forms are refused and write nothing.
    for (bad, expects) in [
        (json!({"title": "No targets", "kind": "ready", "question": "Q?", "why": "W."}), "target"),
        (json!({"title": "Empty targets", "kind": "ready", "question": "Q?", "why": "W.", "targets": []}), "target"),
        (json!({"title": "Missing hash", "kind": "ready", "question": "Q?", "why": "W.", "targets": [{"label": "a", "hash": ""}]}), "hash"),
        (json!({"title": "Duplicate target", "kind": "ready", "question": "Q?", "why": "W.", "targets": [{"label": "a", "hash": "1234"}, {"label": "a", "hash": "5678"}]}), "duplicate target label"),
        (json!({"title": "Custom answers", "kind": "ready", "question": "Q?", "why": "W.", "targets": [{"label": "a", "hash": "1234"}], "answers": [{"say": "Later", "means": "Wait."}, {"say": "Approve once checks pass", "means": "Go."}]}), "custom `answers`"),
        (json!({"title": "Bad kind", "kind": "instant", "question": "Q?", "why": "W.", "targets": [{"label": "a", "hash": "1234"}]}), "kind"),
        (json!({"title": "Targets without ready", "question": "Q?", "why": "W.", "targets": [{"label": "a", "hash": "1234"}], "answers": [{"say": "Yes", "means": "Y."}, {"say": "No", "means": "N."}]}), "targets"),
    ] {
        w.put("bad.json", &json!([bad]).to_string());
        w.refused(&["open", "add", "--ask", "bad.json"], expects);
    }

    // Valid kind: "ready" defaults to Approve once checks pass / Later.
    w.put("ready.json", &json!([ready_batch()]).to_string());
    w.ok(&["open", "add", "--ask", "ready.json"]);
    let e = w.entry("O-1");
    assert_eq!(e["part"], "waiting");
    assert_eq!(e["ask"]["kind"], "ready");
    assert_eq!(e["ask"]["targets"].as_array().unwrap().len(), 2);
    assert_eq!(e["ask"]["answers"][0]["say"], "Approve once checks pass");
    assert!(e["ask"]["answers"][0]["means"].as_str().unwrap().contains("lands nothing"));
    assert_eq!(e["ask"]["answers"][1]["say"], "Later");
    assert_eq!(w.shown("O-1")["kind"], "ready");
}

#[test]
fn rev_7_ready_target_hash_invalidates_answer_and_reopens_in_waiting() {
    let w = World::asking(&[ready_batch()]);
    let old_hash = w.hash("O-1");
    // Approve once checks pass (pick 1) moves entry to owed.
    w.ok(&["open", "answer", "O-1", "--hash", &old_hash, "--pick", "1"]);
    assert_eq!(w.entry("O-1")["part"], "owed");
    assert_eq!(w.entry("O-1")["ask"]["given"]["pick"], 1);

    // Changing one target hash changes the question hash and re-opens the entry in waiting.
    w.by_hand("build/dashboard-b [1c9f3b91]", "build/dashboard-b [2222aaaa]");
    let new_hash = w.hash("O-1");
    assert_ne!(old_hash, new_hash);
    let e = w.entry("O-1");
    assert_eq!(e["part"], "waiting");
    assert_eq!(e["ask"]["lapsed"], true);
    assert!(e["ask"]["given"].is_null());
    w.refused(&["open", "answer", "O-1", "--hash", &old_hash, "--pick", "1"], "changed since");
}

#[test]
fn rev_7_ready_later_pick_keeps_item_in_waiting() {
    let w = World::asking(&[ready_batch()]);
    let hash = w.hash("O-1");
    // Later (pick 2) keeps the entry in waiting rather than moving it to owed.
    w.ok(&["open", "answer", "O-1", "--hash", &hash, "--pick", "2"]);
    let e = w.entry("O-1");
    assert_eq!(e["part"], "waiting");
    assert_eq!(e["stands"], "later");
    assert_eq!(e["ask"]["given"]["pick"], 2);
}

#[test]
fn rev_7_optional_receipt_fields_round_trip_without_breaking_old_entries() {
    let w = World::asking(&[quay()]);
    let hash = w.hash("O-1");
    // Old entry without receipt fields parses cleanly with nulls.
    let before = w.entry("O-1");
    assert!(before["received_at"].is_null());
    assert!(before["received_by"].is_null());
    assert!(before["acted_on"].is_null());
    assert!(before["outcome"].is_null());

    // Answer and add receipt fields both on entry line and under given N.
    w.ok(&["open", "answer", "O-1", "--hash", &hash, "--pick", "1"]);
    let md = w.open();
    let updated = md.replace(
        "stands: answered",
        "received_at: 2026-12-29T16:00:00.000Z | received_by: claude-code session | acted_on: yes | outcome: queued | stands: answered",
    );
    let mut lines: Vec<String> = updated.lines().map(String::from).collect();
    let pos = lines.iter().position(|l| l.trim_start().starts_with("- given 1 (")).unwrap() + 1;
    lines.splice(
        pos..pos,
        [
            "    received_at: 2026-12-29T16:00:00.000Z".into(),
            "    received_by: claude-code session".into(),
            "    acted_on: yes".into(),
            "    outcome: queued".into(),
            "    proof: commit 1c9f3b91".into(),
        ],
    );
    std::fs::write(w.section.join("open.md"), lines.join("\n") + "\n").unwrap();

    let after = w.entry("O-1");
    assert_eq!(after["received_at"], "2026-12-29T16:00:00.000Z");
    assert_eq!(after["received_by"], "claude-code session");
    assert_eq!(after["acted_on"], "yes");
    assert_eq!(after["outcome"], "queued");
    assert_eq!(after["ask"]["given"]["received_at"], "2026-12-29T16:00:00.000Z");
    assert_eq!(after["ask"]["given"]["received_by"], "claude-code session");
    assert_eq!(after["ask"]["given"]["acted_on"], "yes");
    assert_eq!(after["ask"]["given"]["outcome"], "queued");
    assert_eq!(after["ask"]["given"]["proof"], "commit 1c9f3b91");
    // Dashboard page data exposes receipt fields too.
    w.ok(&["open", "list"]);
    let page = w.shown("O-1");
    assert_eq!(page["received_by"], "claude-code session");
    assert!(page["ask"].is_null()); // page JSON flattens ask onto the item
    assert_eq!(page["given"]["proof"], "commit 1c9f3b91");
}
