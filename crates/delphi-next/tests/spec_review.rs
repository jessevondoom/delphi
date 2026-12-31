//! Contract tests for `spec review` and the operator dashboard (REV-1 to REV-3, REV-5, REV-6). The pages are clicked through in a real
//! browser by `tests/dashboard/test_browser.py`, which the gate runs too. A number after a rule's id is that rule's check.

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
    lib: PathBuf,
    proj: PathBuf,
    id: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

const RULES: &str = "Opening words.\n\n**A-1 (v0) One.** The first.\n\n- a list\n\n**A-2 (v0) Two.** The second.\n\n**A-3 (v0) Three.** The third.\n";

impl World {
    fn new() -> World {
        let t = tempfile::tempdir().unwrap();
        let base = t.path().canonicalize().unwrap();
        let (home, proj) = (base.join("home"), base.join("harbour"));
        let lib = home.join("library");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&proj).unwrap();
        let mut w = World { _t: t, home, lib, proj, id: String::new() };
        w.id = w.start(&w.proj, "Harbour");
        w
    }

    fn start(&self, dir: &Path, name: &str) -> String {
        std::fs::create_dir_all(dir).unwrap();
        let (out, code) = self.at(dir, &["project", "start", "--name", name, "--json"]);
        assert_eq!(code, 0, "{out}");
        let id: String = serde_json::from_str::<Value>(&out).unwrap()["id"].as_str().unwrap().into();
        ports::own(&self.lib, &id);
        id
    }

    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
        c.current_dir(dir).env("HOME", "/nonexistent-delphi-home").env("DELPHI_NEXT_HOME", &self.home).env_remove("XDG_CONFIG_HOME").args(args).stdin(Stdio::null());
        c
    }

    fn at(&self, dir: &Path, args: &[&str]) -> (String, i32) {
        let o = self.command(dir, args).output().unwrap();
        (String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap(), o.status.code().unwrap())
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        self.at(&self.proj, &[&["spec", "review"], args].concat())
    }

    fn put(&self, name: &str, text: &str) {
        std::fs::write(self.proj.join(name), text).unwrap();
    }

    /// Notes for these items, those in `choices` with a choice.
    fn notes(&self, items: &[&str], choices: &[&str]) {
        let one = |k: &&str| (k.to_string(), if choices.contains(k) { json!({"name": format!("About {k}"), "plain": "It changes. More.", "choice": "Which?"}) } else { json!({"name": format!("About {k}"), "plain": "It changes. More."}) });
        self.put("notes.json", &json!({"title": "Harbour rules", "intro": "Why.", "read_by": "nobody", "items": items.iter().map(one).collect::<serde_json::Map<_, _>>()}).to_string());
    }

    /// Make a page; it must succeed. Its path, and what it holds.
    fn page(&self, args: &[&str]) -> (PathBuf, Value) {
        let (out, code) = self.run(&[args, &["--notes", "notes.json"]].concat());
        assert_eq!(code, 0, "{args:?}: {out}");
        let page = PathBuf::from(out.lines().find_map(|l| l.strip_prefix("page: ")).unwrap());
        assert_eq!(page.parent().unwrap(), self.reviews(), "{out}");
        let data = data(&page);
        (page, data)
    }

    fn reviews(&self) -> PathBuf {
        self.lib.join("projects").join(&self.id).join("reviews")
    }

    fn names(&self) -> Vec<String> {
        let mut n: Vec<String> = std::fs::read_dir(self.reviews()).into_iter().flatten().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        n.sort();
        n
    }

    /// What the dashboard says of each review: its file and the answers given, by item and hash.
    fn listed(&self) -> Vec<(String, Value)> {
        let text = std::fs::read_to_string(self.reviews().join("index.html")).unwrap();
        let pages = after(&text, "const P=");
        pages.as_array().unwrap().iter().map(|p| (p["file"].as_str().unwrap().to_string(), p["given"].clone())).collect()
    }

    fn key(&self) -> (u16, String) {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(self.lib.join(format!(".local/reviews/{}.json", self.id))).unwrap()).unwrap();
        (v["port"].as_u64().unwrap() as u16, v["key"].as_str().unwrap().into())
    }

    /// Start `--wait` and come back once it listens.
    fn wait(&self, minutes: &str) -> Child {
        let child = self.command(&self.proj, &["spec", "review", "--wait", minutes]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let begun = Instant::now();
        while !self.lib.join(format!(".local/reviews/{}.json", self.id)).exists() || TcpStream::connect(("127.0.0.1", self.key().0)).is_err() {
            assert!(begun.elapsed() < Duration::from_secs(20), "it does not listen");
            std::thread::sleep(Duration::from_millis(50));
        }
        child
    }

    fn post(&self, key: &str, body: &str) -> (u16, String) {
        send(self.key().0, key, &format!("Content-Length: {}\r\n\r\n{body}", body.len()))
    }

    fn git(&self, args: &[&str]) -> String {
        let o = Command::new("git").current_dir(&self.proj).args(["-c", "user.name=t", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main", "-c", "core.hooksPath=/dev/null"]).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap().trim().into()
    }
}

fn send(port: u16, key: &str, rest: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let _ = s.write_all(format!("POST /?key={key} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n{rest}").as_bytes());
    let mut bytes = Vec::new();
    let _ = s.read_to_end(&mut bytes);
    let out = String::from_utf8_lossy(&bytes).into_owned();
    (out.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0), out.split("\r\n\r\n").nth(1).unwrap_or_default().into())
}

fn after(text: &str, mark: &str) -> Value {
    let at = text.find(mark).unwrap_or_else(|| panic!("no {mark}")) + mark.len();
    serde_json::Deserializer::from_str(&text[at..]).into_iter::<Value>().next().unwrap().unwrap()
}

fn data(page: &Path) -> Value {
    after(&std::fs::read_to_string(page).unwrap(), "\nconst D=")
}

fn items(d: &Value) -> Vec<(&str, &str)> {
    d["items"].as_array().unwrap().iter().map(|i| (i["id"].as_str().unwrap(), i["state"].as_str().unwrap())).collect()
}

/// The text the page's Copy and Submit give, with this answer to every item.
fn text(d: &Value, answer: &str) -> String {
    let s = |k: &str| d[k].as_str().unwrap().to_string();
    let head = format!("Spec review: {}\nProject: {} ({})\nReview: {}\nDocument: {}, not committed\nSHA-256: {}\n", s("title"), s("project"), s("project_id"), s("review"), s("path"), s("sha256"));
    head + &d["items"].as_array().unwrap().iter().map(|i| format!("\n{} [{}] {answer}", i["id"].as_str().unwrap(), i["hash"].as_str().unwrap())).collect::<String>()
}

fn end(child: Child) -> (String, i32) {
    let o = child.wait_with_output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap())
}

#[test]
fn rev_1_1_a_document_with_no_rule_gives_one_item_for_each_heading_that_changed() {
    let w = World::new();
    w.put("old.md", "Hello.\n\n# Fees\n\nTen.\n\n## Late\n\nTwo more.\n\n# Hours\n\nNine to five.\n\n## Late\n\n```\n# no heading\n```\n");
    w.put("doc.md", "Hello.\n\n# Fees\n\nTen.\n\n## Late\n\nThree more.\n\n# Hours\n\nNine to five.\n\n## Late\n\n```\n# still no heading\n```\n");
    w.notes(&["Fees > Late", "Hours > Late"], &["Hours > Late"]);
    let (page, d) = w.page(&["doc.md", "--from", "old.md"]);
    assert_eq!(items(&d), [("Hours > Late", "changed"), ("Fees > Late", "changed")], "those with a choice first");
    assert_eq!((page.file_name().unwrap().to_str().unwrap(), &d["review"], &d["path"]), ("doc.md.html", &json!("doc.md"), &json!("doc.md")));
    // Two items of one name are told apart, and without --from the whole document is new.
    w.put("same.md", "# A\n\nx\n\n# A\n\ny\n");
    w.notes(&["A", "A (2)"], &[]);
    assert_eq!(items(&w.page(&["same.md"]).1), [("A", "new"), ("A (2)", "new")]);
}

#[test]
fn rev_1_2_a_version_a_place_and_a_removal_each_show_as_changes() {
    let w = World::new();
    w.put("old.md", "**A-1 (later) One.** x.\n\n**A-2 (v0) Two.** y.\n\n**A-3 (v0) Three.** z.\n\n**A-4 (v0) Four.** z.\n\n## Gone\n\nBye.\n");
    w.put("doc.md", "**A-1 (later) One.** xx.\n\n**A-2 (v1) Two.** y.\n\n**A-4 (v0) Four.** z.\n\n**A-3 (v0) Three.** z.\n");
    w.notes(&["A-1", "A-2", "A-3", "Gone"], &[]);
    let (_, d) = w.page(&["doc.md", "--from", "old.md"]);
    assert_eq!(items(&d), [("A-1", "changed"), ("A-2", "changed"), ("A-3", "moved"), ("Gone", "removed")], "of two swapped items the one that stands later moved");
    assert_eq!((&d["items"][1]["ops"][0], &d["items"][2]["after"]), (&json!(["-", "(v0)"]), &json!("A-4")));
}

#[test]
fn rev_1_3_rev_2_a_note_missing_one_too_many_or_no_word_on_who_read_it_makes_no_page() {
    let w = World::new();
    w.put("doc.md", RULES);
    for (items, says) in [(vec!["Opening", "A-1", "A-2"], "no note for: A-3"), (vec!["Opening", "A-1", "A-2", "A-3", "A-9"], "a note, but no change: A-9")] {
        w.notes(&items, &[]);
        let (out, code) = w.run(&["doc.md", "--notes", "notes.json"]);
        assert!(code == 1 && out.contains(says), "{code} {out}");
    }
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    w.put("notes.json", &std::fs::read_to_string(w.proj.join("notes.json")).unwrap().replace("nobody", " "));
    let (out, code) = w.run(&["doc.md", "--notes", "notes.json"]);
    assert!(code == 1 && out.contains("`read_by` is missing"), "{code} {out}");
    assert_eq!(w.names(), ["index.html", "launcher.html"], "only the dashboard and launcher that the start made");
    assert_eq!(w.run(&["doc.md"]).1, 2, "no notes at all");
}

#[test]
fn rev_1_4_rev_1_7_outside_git_the_page_says_there_is_no_commit_and_nothing_else_changes() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.put("old.md", &RULES.replace("The second.", "The other."));
    w.notes(&["A-2"], &[]);
    let before = ["doc.md", "old.md", "notes.json"].map(|f| std::fs::read(w.proj.join(f)).unwrap());
    let (_, d) = w.page(&["doc.md", "--from", "old.md"]);
    assert_eq!((&d["commit"], &d["sha256"]), (&json!(""), &json!(delphi_next::library::sha256_hex(RULES.as_bytes()))));
    assert_eq!(["doc.md", "old.md", "notes.json"].map(|f| std::fs::read(w.proj.join(f)).unwrap()), before);
    let (out, code) = w.run(&["doc.md", "--notes", "notes.json", "--to", "HEAD"]);
    assert!(code == 2 && out.contains("--to needs git"), "{out}");
    let (out, code) = w.run(&["doc.md", "--notes", "notes.json", "--from", "no-such"]);
    assert!(code == 2 && out.contains("neither a commit here nor a file"), "{out}");
}

#[test]
fn rev_1_commits_are_named_and_words_not_committed_are_said_to_be_so() {
    let w = World::new();
    w.git(&["init", "-q"]);
    std::fs::create_dir(w.proj.join("spec")).unwrap();
    w.put("spec/doc.md", RULES);
    w.git(&["add", "spec"]);
    w.git(&["commit", "-qm", "one"]);
    w.git(&["checkout", "-qb", "fees"]);
    w.put("spec/doc.md", &RULES.replace("The second.", "The other."));
    w.git(&["commit", "-qam", "two"]);
    w.notes(&["A-2"], &[]);
    let (page, d) = w.page(&["spec/doc.md", "--from", "main"]);
    assert_eq!((&d["commit"], &d["path"], &d["review"]), (&json!(w.git(&["rev-parse", "HEAD"])), &json!("spec/doc.md"), &json!("spec/doc.md (fees)")));
    assert_eq!(page.file_name().unwrap(), "spec-doc.md-fees.html");
    w.put("spec/doc.md", &RULES.replace("The second.", "Yet another."));
    assert_eq!(w.page(&["spec/doc.md", "--from", "main"]).1["commit"], "");
    let (_, d) = w.page(&["spec/doc.md", "--from", "main", "--to", "fees"]);
    assert!(d["items"][0]["ops"].to_string().contains("other") && d["commit"] != "", "{d}");
    // A value that git could take for an option is only a name.
    let (out, code) = w.run(&["spec/doc.md", "--notes", "notes.json", "--from", "--output=x"]);
    assert!(code == 2 && out.contains("neither a commit") && !w.proj.join("x").exists(), "{out}");
}

#[test]
fn rev_1_5_text_that_looks_like_a_page_stays_text() {
    let w = World::new();
    let bad = "</script><script>alert(1)</script><!-- /*DATA*/null \nconst D={\"items\":[]},I=D.items";
    let id = bad.replace(" \n", " ");
    w.put("doc.md", &format!("## {id}\n\n{bad}\n"));
    w.put("notes.json", &json!({"title": bad, "intro": bad, "read_by": bad, "items": {&id: {"name": bad, "plain": bad, "choice": bad, "code": bad}}}).to_string());
    let (page, d) = w.page(&["doc.md", "--name", "../../<script>x"]);
    assert_eq!(d["items"][0]["plain"], bad);
    assert_eq!(page.file_name().unwrap(), "script-x.html", "a name never leaves reviews/");
    for f in [&page, &w.reviews().join("index.html")] {
        let html = std::fs::read_to_string(f).unwrap();
        assert!(!html.contains("alert(1)</script>") && !html.contains("<!-- /*DATA"), "{}", f.display());
        // Allow only the inline data:image/svg+xml favicon `<link>` (zero network requests); refuse all other `<link`, `@import`, and non-fragment `url(`.
        let allowed_favicon = r#"<link rel="icon" type="image/svg+xml" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 36 36'%3E%3Cdefs%3E%3CclipPath id='t'%3E%3Ccircle cx='18' cy='12' r='9.5'/%3E%3C/clipPath%3E%3CclipPath id='b'%3E%3Ccircle cx='12.5' cy='22' r='9.5'/%3E%3C/clipPath%3E%3C/defs%3E%3Ccircle cx='18' cy='12' r='9.5' fill='%2300AEEF'/%3E%3Ccircle cx='12.5' cy='22' r='9.5' fill='%23EC008C'/%3E%3Ccircle cx='23.5' cy='22' r='9.5' fill='%23FFF200'/%3E%3Cg clip-path='url(%23t)'%3E%3Ccircle cx='12.5' cy='22' r='9.5' fill='%235B3EFF'/%3E%3Ccircle cx='23.5' cy='22' r='9.5' fill='%2300C853'/%3E%3C/g%3E%3Cg clip-path='url(%23b)'%3E%3Ccircle cx='23.5' cy='22' r='9.5' fill='%23FF5C1A'/%3E%3C/g%3E%3Cg clip-path='url(%23t)'%3E%3Cg clip-path='url(%23b)'%3E%3Ccircle cx='23.5' cy='22' r='9.5' fill='%236D28D9'/%3E%3C/g%3E%3C/g%3E%3C/svg%3E">"#;
        let checked_html = html.replace(allowed_favicon, "");
        for loads in ["<link", "@import"] {
            assert!(!checked_html.contains(loads), "{} holds {loads}", f.display());
        }
        // Allow only the dashboard template's validated `data:` <img> URI; refuse any other `src=`.
        let allowed_img_src = r#"<img src="${esc(img.data_uri)}" alt="${alt}">"#;
        let allowed_img_guard = r#"/^data:image\/(png|jpeg|webp|svg\+xml);base64,[A-Za-z0-9+/=]+$/.test(img.data_uri)"#;
        let is_index = f.file_name().and_then(|n| n.to_str()) == Some("index.html");
        let mut src_rest = checked_html.as_str();
        while let Some(i) = src_rest.find("src=") {
            let allowed = is_index
                && src_rest[..i].ends_with("<img ")
                && src_rest[i..].starts_with(&allowed_img_src[5..])
                && checked_html.contains(allowed_img_guard);
            let snippet: String = src_rest[i..].chars().take(60).collect();
            assert!(allowed, "{} holds unexpected src= near {snippet:?}", f.display());
            src_rest = &src_rest[i + 4..];
        }
        let mut rest = checked_html.as_str();
        while let Some(i) = rest.find("url(") {
            rest = &rest[i + 4..];
            let end = rest.find(')').unwrap_or_else(|| panic!("{} has unclosed url(", f.display()));
            let target = &rest[..end];
            assert!(
                target.starts_with('#')
                    && target.len() > 1
                    && !target[1..].contains(|c: char| c.is_whitespace() || c == ':' || c == '/'),
                "{} holds non-fragment url({target})",
                f.display()
            );
            rest = &rest[end + 1..];
        }
    }
    assert_eq!(w.listed()[0].0, "script-x.html");
}

#[test]
fn rev_1_8_rev_5_1_a_review_replaces_its_own_page_and_no_other() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.put("old.md", &RULES.replace("The second.", "The other."));
    w.notes(&["A-2"], &[]);
    let (one, _) = w.page(&["doc.md", "--from", "old.md"]);
    assert_eq!(w.page(&["doc.md", "--from", "old.md"]).0, one);
    let (two, _) = w.page(&["doc.md", "--from", "old.md", "--name", "second"]);
    assert_ne!(one, two);
    assert_eq!(w.listed().iter().map(|l| l.0.as_str()).collect::<std::collections::BTreeSet<_>>(), ["doc.md.html", "second.html"].into());
    // Another document under the same name, or a name that gives the same file, is refused and the page stays.
    w.put("other.md", RULES);
    let before = std::fs::read(&two).unwrap();
    for args in [["other.md", "second"], ["doc.md", "second?"], ["doc.md", "index"]] {
        let (out, code) = w.run(&[args[0], "--notes", "notes.json", "--from", "old.md", "--name", args[1]]);
        assert!(code == 2 && out.contains("--name"), "{args:?}: {out}");
    }
    assert_eq!(std::fs::read(&two).unwrap(), before);
}

#[test]
fn rev_3_1_to_rev_3_4_an_answer_is_to_one_items_words_place_and_note_in_one_project() {
    let w = World::new();
    let make = |w: &World, text: &str, ids: &[&str]| {
        w.put("doc.md", text);
        w.notes(ids, &[]);
        w.page(&["doc.md", "--from", "old.md"]).1
    };
    w.put("old.md", RULES);
    let hash = |d: &Value, id: &str| d["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap()["hash"].clone();
    let swap = "Opening words.\n\n**A-2 (v0) Two.** The second.\n\n**A-1 (v0) One.** The first.\n\n- a list\n\n**A-3 (v0) Three.** The third.\n";
    let both = make(&w, &RULES.replace("The second.", "2.").replace("The third.", "3."), &["A-2", "A-3"]);
    let again = make(&w, &RULES.replace("The second.", "2.").replace("The third.", "33."), &["A-2", "A-3"]);
    assert_eq!(hash(&both, "A-2"), hash(&again, "A-2"));
    assert_ne!(hash(&both, "A-3"), hash(&again, "A-3"));
    let there = make(&w, swap, &["A-1"]);
    let gone = make(&w, &RULES.replace("**A-1 (v0) One.** The first.\n\n- a list\n\n", ""), &["A-1"]);
    w.put("old.md", "");
    let whole = make(&w, RULES, &["Opening", "A-1", "A-2", "A-3"]);
    let hashes = [hash(&there, "A-1"), hash(&gone, "A-1"), hash(&whole, "A-1")];
    assert!(hashes[0] != hashes[1] && hashes[1] != hashes[2] && hashes[0] != hashes[2], "moved, removed and in place are three things: {hashes:?}");
    let other = w.home.join("other");
    w.start(&other, "Other");
    for f in ["doc.md", "old.md", "notes.json"] {
        std::fs::copy(w.proj.join(f), other.join(f)).unwrap();
    }
    let (out, code) = w.at(&other, &["spec", "review", "doc.md", "--notes", "notes.json", "--from", "old.md"]);
    assert_eq!(code, 0, "{out}");
    let theirs = data(Path::new(out.lines().find_map(|l| l.strip_prefix("page: ")).unwrap()));
    assert_ne!(theirs["store"], whole["store"], "a browser keeps the answers of two projects apart");

    // On the dashboard an answer given by itself outlives a new note; "approved with the rest" does not.
    let mut said = text(&whole, "approved");
    let (id, h, note) = ("A-2", hash(&whole, "A-2"), whole["items"][2]["note"].as_str().unwrap());
    said = said.replace(&format!("{id} [{}] approved", h.as_str().unwrap()), &format!("{id} [{}] approved with the rest {{{note}}}: fine", h.as_str().unwrap()));
    w.put("said.txt", &said);
    assert_eq!(w.run(&["--answers", "said.txt"]).1, 0);
    let key = format!("A-2@{}", h.as_str().unwrap());
    assert_eq!(w.listed()[0].1[&key], "rest");
    w.put("notes.json", &std::fs::read_to_string(w.proj.join("notes.json")).unwrap().replace("It changes.", "It takes the lamp away."));
    w.page(&["doc.md", "--from", "old.md"]);
    let given = &w.listed()[0].1;
    assert_eq!((&given[&key], given.as_object().unwrap().values().filter(|v| *v == "approve").count()), (&json!(""), 3), "{given}");
}

#[test]
fn rev_5_2_rev_5_5_rev_5_6_pasted_answers_are_filed_under_their_review_or_refused() {
    let w = World::new();
    let (out, code) = w.run(&["--dashboard"]);
    assert!(code == 0 && w.names() == ["index.html", "launcher.html"], "{out}");
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &["A-1"]);
    let (page, d) = w.page(&["doc.md"]);
    let filed = page.with_extension("answers.txt");
    let good = format!("Here they are:\r\n{}", text(&d, "needs a change: \"A-1 [0000000000] approved\"").replace('\n', "\r\n"));
    let mut others = d.clone();
    others["project_id"] = json!("p-elsewhere");
    let mut gone = d.clone();
    gone["review"] = json!("nothing");
    for bad in ["approved, all of it".to_string(), text(&others, "approved"), text(&gone, "approved"), text(&d, "approved") + "\n" + &text(&gone, "approved")] {
        w.put("said.txt", &bad);
        let (out, code) = w.run(&["--answers", "said.txt"]);
        assert!(code == 1 && out.contains("nothing was filed") && !filed.exists(), "{code} {out}");
    }
    w.put("said.txt", &good);
    let (out, code) = w.run(&["--answers", "said.txt"]);
    assert!(code == 0 && out.contains("4 of its 4 items are answered in their present words: 0 approved, 4 need a change, 0 not sure; no answer: 0\n"), "{out}");
    assert!(w.listed()[0].1.as_object().unwrap().values().all(|v| v == "change"), "{:?}", w.listed());
    // The one filed last holds, a taken-back one too.
    w.put("said.txt", &text(&d, "(no answer)"));
    let (out, code) = w.run(&["--answers", "said.txt"]);
    assert!(code == 0 && out.contains("0 of its 4 items are answered") && out.contains("no answer: 4\n") && out.contains("\n1 spec review\n"), "{out}");
    assert!(w.listed()[0].1.as_object().unwrap().values().all(|v| v == ""), "{:?}", w.listed());
    // Another project's dashboard does not list it.
    let other = w.home.join("other");
    w.start(&other, "Other");
    let (out, code) = w.at(&other, &["spec", "review", "--dashboard"]);
    assert!(code == 0 && out.contains("0 spec reviews"), "{out}");
}

#[test]
fn rev_5_a_document_that_changed_since_its_page_was_made_is_said_to_have() {
    const CHANGED: &str = "The document has changed since this page was made, or cannot be found: make the page again before you act on these answers.";
    let w = World::new();
    let changed = |w: &World| after(&std::fs::read_to_string(w.reviews().join("index.html")).unwrap(), "const P=")[0]["changed"].clone();
    let file = |w: &World, d: &Value| {
        w.put("said.txt", &text(d, "approved"));
        let (out, code) = w.run(&["--answers", "said.txt"]);
        assert_eq!(code, 0, "{out}");
        out
    };
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let (_, d) = w.page(&["doc.md"]);
    let out = file(&w, &d);
    assert!(!out.contains(CHANGED) && out.contains("in their present words") && changed(&w) == false, "{out}");
    w.put("doc.md", &RULES.replace("The second.", "2."));
    let out = file(&w, &d);
    assert!(out.contains(CHANGED) && !out.contains("present words") && changed(&w) == true, "{out}");
    // Submitted, the session is told so too.
    let wait = w.wait("1");
    assert_eq!(w.post(&w.key().1, &text(&d, "approved")).0, 200);
    let (out, code) = end(wait);
    assert!(code == 0 && out.contains(CHANGED), "{out}");
    std::fs::remove_file(w.proj.join("doc.md")).unwrap();
    assert!(file(&w, &d).contains(CHANGED));
    w.put("doc.md", RULES);
    assert!(!file(&w, &d).contains(CHANGED));
    // The text of a branch is held against the branch and not against the file on disk.
    w.git(&["init", "-q", "-b", "fees"]);
    w.git(&["add", "doc.md"]);
    w.git(&["commit", "-q", "-m", "one"]);
    let (_, d) = w.page(&["doc.md", "--to", "fees"]);
    w.put("doc.md", "Something else.\n");
    assert!(!file(&w, &d).contains(CHANGED));
    w.git(&["commit", "-q", "-am", "two"]);
    assert!(file(&w, &d).contains(CHANGED));
}

#[test]
fn rev_5_rev_6_answers_are_filed_and_said_to_be_when_the_dashboard_cannot_be_made_again() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let (page, d) = w.page(&["doc.md"]);
    let index = w.reviews().join("index.html");
    let wait = w.wait("1");
    std::fs::remove_file(&index).unwrap();
    std::fs::create_dir(&index).unwrap();
    assert_eq!(w.post(&w.key().1, &text(&d, "approved")), (200, "Received.".into()));
    let (out, code) = end(wait);
    assert!(code == 0 && out.contains("the operator dashboard was not made: "), "{out}");
    w.put("said.txt", &text(&d, "not sure"));
    let (out, code) = w.run(&["--answers", "said.txt"]);
    assert!(code == 0 && out.contains("4 not sure") && out.contains("the operator dashboard was not made: "), "{out}");
    assert!(std::fs::read_to_string(page.with_extension("answers.txt")).unwrap().contains("not sure"));
}

#[test]
fn rev_5_lib_2_without_a_project_it_goes_to_unfiled_and_an_unsettled_folder_is_refused() {
    let w = World::new();
    let loose = w.home.join("loose");
    std::fs::create_dir(&loose).unwrap();
    std::fs::write(loose.join("doc.md"), RULES).unwrap();
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    std::fs::copy(w.proj.join("notes.json"), loose.join("notes.json")).unwrap();
    let (out, code) = w.at(&loose, &["spec", "review", "doc.md", "--notes", "notes.json"]);
    assert!(code == 0 && w.lib.join("projects/unfiled/reviews/doc.md.html").is_file(), "{out}");
    let copy = w.home.join("copy");
    std::fs::create_dir(&copy).unwrap();
    std::fs::copy(w.proj.join(".delphi-project"), copy.join(".delphi-project")).unwrap();
    let (out, code) = w.at(&copy, &["spec", "review", "--dashboard"]);
    assert!(code == 2 && out.contains("a copy of"), "{out}");
}

#[test]
fn lib_23_rev_5_share_7_a_word_that_stands_only_in_a_review_leaves_by_no_way() {
    let w = World::new();
    w.put("doc.md", "## Zanzibarite\n\nzanzibarite.\n");
    w.notes(&["Zanzibarite"], &[]);
    let (_, d) = w.page(&["doc.md"]);
    w.put("said.txt", &text(&d, "approved: zanzibarite"));
    assert_eq!(w.run(&["--answers", "said.txt"]).1, 0);
    // One put there by hand, as a note beside the pages.
    std::fs::write(w.reviews().join("my-notes.md"), "# Zanzibarite\n\nzanzibarite\n").unwrap();
    assert_eq!(w.at(&w.proj, &["cache", "rebuild"]).1, 0);
    let (out, _) = w.at(&w.proj, &["library", "search", "zanzibarite"]);
    assert!(out.contains("0 files match") && !out.contains("reviews/"), "{out}");
    assert_eq!(w.at(&w.proj, &["project", "index"]).1, 0);
    assert!(!std::fs::read_to_string(w.proj.join("DELPHI-INDEX.md")).unwrap().to_lowercase().contains("zanzibarite"));
    let bundle = w.home.join("bundle");
    assert_eq!(w.at(&w.proj, &["bundle", "start", bundle.to_str().unwrap(), "--name", "Port"]).1, 0);
    for command in ["bundle", "package"] {
        let folder = w.home.join(command);
        let (listed, _) = w.at(&w.proj, &[command, "take", folder.to_str().unwrap()]);
        assert!(!listed.contains("reviews/"), "{listed}");
        for name in ["doc.md.html", "doc.md.answers.txt", "my-notes", "reviews/my-notes.md"] {
            let path = format!("projects/{}/reviews/{name}", w.id);
            for name in [name, &path] {
                let (out, code) = w.at(&w.proj, &[command, "take", folder.to_str().unwrap(), name]);
                assert!(code != 0, "{command} {name}: {out}");
            }
        }
    }
}

#[test]
fn rev_6_1_arch_1_a_submitted_text_is_filed_and_printed_and_nothing_listens_after() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let (page, d) = w.page(&["doc.md"]);
    let wait = w.wait("1");
    let (port, key) = w.key();
    let html = std::fs::read_to_string(&page).unwrap();
    assert!(html.contains(&format!("http://127.0.0.1:{port}/?key={key}")), "the page knows where to send");
    // A second wait is told so, and ends.
    let (out, code) = w.run(&["--wait", "1"]);
    assert!(code == 2 && out.contains("Another session may be waiting"), "{code} {out}");
    let said = text(&d, "approved: see </script>");
    assert_eq!(w.post(&key, &said), (200, "Received.".into()));
    let (out, code) = end(wait);
    assert!(code == 0 && out.contains(&said) && out.contains("for the spec review doc.md"), "{code} {out}");
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err(), "it still listens");
    assert_eq!(std::fs::read_to_string(page.with_extension("answers.txt")).unwrap().trim(), said);
    assert!(w.listed()[0].1.as_object().unwrap().values().all(|v| v == "approve"));
}

#[test]
fn rev_6_3_a_wrong_key_an_old_page_another_project_nothing_answered_and_a_long_text_file_nothing() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let (page, old) = w.page(&["doc.md"]);
    w.put("doc.md", &RULES.replace("The second.", "2."));
    let (_, d) = w.page(&["doc.md"]);
    let wait = w.wait("1");
    let (port, key) = w.key();
    let mut other = d.clone();
    other["project_id"] = json!("p-elsewhere");
    let half = text(&d, "approved").lines().filter(|l| !l.starts_with("A-3")).collect::<Vec<_>>().join("\n");
    for (key, body, code, says) in [
        ("wrong", text(&d, "approved"), 403, "Not from a page"),
        ("", text(&d, "approved"), 403, "Not from a page"),
        (&key, text(&old, "approved"), 409, "Reload it, then submit again. What you wrote stays with each item that is still in the review; copy the rest first."),
        (&key, half, 409, "Reload"),
        (&key, text(&other, "approved"), 400, "no spec review of this project"),
        (&key, text(&d, "(no answer)"), 409, "not answered anything"),
    ] {
        let got = w.post(key, &body);
        assert!(got.0 == code && got.1.contains(says), "{got:?}");
    }
    let long = send(port, &key, "Content-Length: 1000001\r\n\r\n");
    assert!(long.0 == 400 && long.1.contains("Too long"), "{long:?}");
    assert_eq!(send(port, &key, "Content-Length: -5\r\n\r\n").0, 400);
    assert!(!page.with_extension("answers.txt").exists());
    assert_eq!(w.post(&key, &text(&d, "not sure")).0, 200, "the wait went on");
    assert_eq!(end(wait).1, 0);
}

#[test]
fn rev_6_4_at_its_time_the_wait_ends_with_3() {
    let w = World::new();
    let begun = Instant::now();
    let wait = w.wait("0.05");
    let port = w.key().0;
    let (out, code) = end(wait);
    assert!(code == 3 && out.contains("verdict: noted: the time was up"), "{code} {out}");
    assert!(begun.elapsed() < Duration::from_secs(20) && TcpStream::connect(("127.0.0.1", port)).is_err());
    for bad in ["0", "-1", "2000", "NaN", "inf"] {
        assert_eq!(w.run(&["--wait", bad]).1, 2, "{bad}");
    }
}

#[test]
fn rev_6_5_the_wait_cannot_be_reached_at_the_computers_network_address() {
    // Asking for the route sends nothing.
    let route = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr()));
    let Some(address) = route.ok().map(|a| a.ip()).filter(|a| !a.is_loopback() && !a.is_unspecified()) else {
        eprintln!("skipped: this computer has no network address now");
        return;
    };
    let w = World::new();
    let mut wait = w.wait("1");
    let port = w.key().0;
    assert!(TcpStream::connect(("127.0.0.1", port)).is_ok());
    assert!(TcpStream::connect_timeout(&(address, port).into(), Duration::from_secs(5)).is_err(), "it answers at the network address");
    wait.kill().unwrap();
    wait.wait().unwrap();
}

#[test]
fn rev_6_6_arch_1_two_reviews_are_open_and_a_wait_ends_with_the_command_that_started_it() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let one = w.page(&["doc.md"]).1;
    let two = w.page(&["doc.md", "--name", "two"]).1;
    for d in [&one, &two] {
        let wait = w.wait("1");
        assert_eq!(w.post(&w.key().1, &text(d, "approved")).0, 200);
        assert_eq!(end(wait).1, 0);
    }
    assert!(w.reviews().join("two.answers.txt").exists() && w.reviews().join("doc.md.answers.txt").exists());
    let mut wait = w.wait("1");
    wait.kill().unwrap();
    wait.wait().unwrap();
    let begun = Instant::now();
    while TcpStream::connect(("127.0.0.1", w.key().0)).is_ok() {
        assert!(begun.elapsed() < Duration::from_secs(15), "it outlives the command");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn rev_6_answers_that_cannot_be_filed_are_said_not_to_be() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let (page, d) = w.page(&["doc.md"]);
    let wait = w.wait("1");
    std::fs::create_dir(page.with_extension("answers.txt")).unwrap();
    let got = w.post(&w.key().1, &text(&d, "approved"));
    assert!(got.0 == 500 && got.1.contains("could not be filed"), "{got:?}");
    let (out, code) = end(wait);
    assert!(code == 2 && out.contains("could not be filed"), "{out}");
}

/// A folder with a stand-in `python3` that says this version.
fn stand_in(w: &World, version: &str) -> PathBuf {
    let dir = w.home.join(format!("bin-{version}"));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("python3");
    std::fs::write(&file, format!("#!/bin/sh\necho '{version}'\n")).unwrap();
    assert!(Command::new("/bin/chmod").arg("755").arg(&file).status().unwrap().success());
    dir
}

#[test]
fn rev_1_without_python_or_with_an_old_one_it_says_so_and_exits_2() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let args = ["spec", "review", "doc.md", "--notes", "notes.json"];
    for (version, says) in [("none", "this computer has none"), ("3.8", "this computer has 3.8")] {
        let dir = stand_in(&w, version);
        let o = w.command(&w.proj, &args).env("PATH", &dir).env("DELPHI_NEXT_TEST_PATH_ONLY", "1").output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout);
        assert_eq!(o.status.code(), Some(2), "{out}");
        assert!(out.contains("needs Python 3.9 or later") && out.contains(says) && out.contains("Show the changes in the session instead"), "{out}");
    }
    assert_eq!(w.names(), ["index.html", "launcher.html"], "only the dashboard and launcher that the start made");
}

#[test]
fn rev_1_nothing_in_the_folder_or_the_persons_python_settings_is_run() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let mark = w.home.join("ran");
    let trap = format!("open({:?}, 'w').write('x')\n", mark.display().to_string());
    for name in ["json.py", "difflib.py", "http.py", "sitecustomize.py", "usercustomize.py", "review_index.py"] {
        w.put(name, &trap);
    }
    w.put("python3", "#!/bin/sh\necho 3.12\n");
    assert!(Command::new("/bin/chmod").arg("755").arg(w.proj.join("python3")).status().unwrap().success());
    let path = format!(".::{}", std::env::var("PATH").unwrap());
    let o = w.command(&w.proj, &["spec", "review", "doc.md", "--notes", "notes.json"]).env("PATH", path).env("PYTHONPATH", &w.proj).env("PYTHONSTARTUP", w.proj.join("json.py")).env("PYTHONHOME", "/nonexistent").output().unwrap();
    assert_eq!(o.status.code(), Some(0), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert!(!mark.exists());
    assert!(!root().join("dashboard/__pycache__").exists(), "a release folder stays as it is");
}

#[test]
fn rev_1_open_asks_the_computer_and_a_failure_costs_only_the_window() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let (dir, got) = (w.home.join("bin"), w.home.join("opened"));
    std::fs::create_dir(&dir).unwrap();
    for (code, says) in [(0, "\"opened\": true"), (1, "\"opened\": false")] {
        for name in ["open", "xdg-open"] {
            std::fs::write(dir.join(name), format!("#!/bin/sh\nprintf %s \"$1\" > '{}'\nexit {code}\n", got.display())).unwrap();
            assert!(Command::new("/bin/chmod").arg("755").arg(dir.join(name)).status().unwrap().success());
        }
        let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
        let o = w.command(&w.proj, &["spec", "review", "doc.md", "--notes", "notes.json", "--open", "--json"]).env("PATH", path).output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success() && out.contains(says), "{out}");
        assert_eq!(std::fs::read_to_string(&got).unwrap(), w.reviews().join("doc.md.html").display().to_string());
    }
}

#[test]
fn rev_5_arch_5_forms_that_do_not_fit_are_refused() {
    let w = World::new();
    for args in [vec![], vec!["doc.md", "--dashboard"], vec!["--wait", "--answers", "x"], vec!["--dashboard", "--name", "x"], vec!["--wait", "--open"], vec!["doc.md", "--notes", "n", "--text", "--open"], vec!["doc.md", "--notes", "n", "--text", "--out", "x.html"], vec!["--dashboard", "--text"], vec!["--wait", "--out", "x.html"], vec!["a.md", "b.md", "--notes", "n"]] {
        assert_eq!(w.run(&args).1, 2, "{args:?}");
    }
}

#[test]
fn rev_2_1_skill_find_lists_the_skill_in_everyday_words() {
    for words in ["review these changes to the spec", "let me approve this policy", "what is waiting for my decision"] {
        let o = Command::new(env!("CARGO_BIN_EXE_delphi")).args(["skill", "find", words, "--release-dir"]).arg(root()).output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(out.contains("\n  read: delphi skill show operator-dashboard\n"), "{words}: {out}");
    }
}

/// A folder with a brand: this `brand.toml`, and pictures of both kinds.
fn brand(w: &World, toml: &str) -> String {
    let dir = w.proj.join("brand");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("brand.toml"), toml).unwrap();
    std::fs::write(dir.join("a.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>").unwrap();
    std::fs::write(dir.join("b.png"), b"\x89PNG\r\n\x1a\nrest").unwrap();
    std::fs::write(dir.join("c.svg"), "GIF89a").unwrap();
    dir.display().to_string()
}

/// A page without the data of its document.
fn own_words(page: &Path) -> String {
    std::fs::read_to_string(page).unwrap().lines().filter(|l| !l.starts_with("const D=")).collect::<Vec<_>>().join("\n")
}

#[test]
fn rev_4_1_rev_4_4_a_page_with_a_brand_carries_it_and_shows_and_asks_the_same() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nDelphi's orchestrator pays.\n");
    w.notes(&["Fees"], &["Fees"]);
    let (_, plain) = w.page(&["doc.md", "--name", "plain"]);
    let dir = brand(&w, "name = \"Harbour & Trust\"\ntitle = \"What waits <here>\"\nfont = \"Quay Sans\"\n[light]\ngo = \"#0a6e5c\"\nlogo = \"a.svg\"\n[dark]\ngo = \"#38c9a8\"\nlogo = \"b.png\"\n");
    let (page, mut d) = w.page(&["doc.md", "--name", "own", "--brand", &dir]);
    let text = own_words(&page);
    assert!(text.contains("--go:light-dark(#0a6e5c,#38c9a8)") && text.contains("--font:\"Quay Sans\",") && text.contains("alt=\"Harbour &amp; Trust\"") && text.contains("aria-label=\"What waits &lt;here&gt;\""), "{text}");
    // Both pictures are in the page as pictures, so nothing in them runs, and it needs no other file.
    assert!(text.contains("src=\"data:image/svg+xml;base64,") && text.contains("srcset=\"data:image/png;base64,") && !text.contains("alert(1)"), "{text}");
    let low = text.to_lowercase();
    for name in ["delphi", "orchestrator", "architect", "red-team", "red team", "validator", "strategist"] {
        assert!(!low.contains(name), "the page's own words hold {name}");
    }
    assert!(d["items"][0]["ops"].to_string().contains("Delphi's orchestrator pays."), "the document keeps its words");
    // What it shows, asks and copies is what it does without a brand.
    d.as_object_mut().unwrap().remove("brand");
    for key in ["review", "store", "made"] {
        d[key] = plain[key].clone();
    }
    assert_eq!(d, plain);
    // The dashboard has none of it, and making that again leaves the page its brand.
    assert_eq!(w.run(&["--dashboard"]).1, 0);
    assert!(own_words(&page).contains("#0a6e5c") && own_words(&w.reviews().join("index.html")).contains("DELPHI") && own_words(&w.reviews().join("plain.html")).contains("DELPHI"));
    // In the settings it holds for every page and the dashboard, by a path from the settings file.
    std::fs::write(w.home.join("config.toml"), format!("library = \"{}\"\nreview_brand = \"{dir}\"\n", w.lib.display())).unwrap();
    assert_eq!(w.run(&["--dashboard"]).1, 0);
    for name in ["index.html", "plain.html"] {
        let text = own_words(&w.reviews().join(name));
        assert!(text.contains("#0a6e5c") && text.contains("What waits &lt;here&gt;") && !text.replace("CK='delphi.dashboard.cursor.'", "").to_lowercase().contains("delphi"), "{name}");
    }
}

#[test]
fn rev_4_2_a_brand_with_a_name_only_shows_the_name() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.notes(&["Fees"], &[]);
    let (page, _) = w.page(&["doc.md", "--brand", &brand(&w, "name = \"Harbour\"\n")]);
    let text = own_words(&page);
    assert!(text.contains("<b>Harbour</b></a>") && text.contains("--go:light-dark(#0077B6,#0099FF)") && !text.contains("DELPHI"), "{text}");
}

#[test]
fn rev_4_3_each_fault_of_a_brand_is_refused_by_name_and_no_page_is_made() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.notes(&["Fees"], &[]);
    for (toml, says) in [
        ("title = \"x\"\n", "it has no `name`"),
        ("name = \"x\"\ncolour = \"#fff\"\n", "it has no key `colour`; there are name, title, font, display, mono, and the tables [light] and [dark]"),
        ("name = \"x\"\n[dark]\nback = \"#fff\"\n", "it has no key `dark.back`; there are bg, panel, inset, line, ink, soft, go, goink, add, addbg, del, delbg, ask, logo"),
        ("name = \"x\"\n[light]\ngo = \"red\"\n", "`light.go` is no hex colour"),
        ("name = \"x\"\n[light]\ngo = \"#12345\"\n", "`light.go` is no hex colour"),
        ("name = \"x\"\n[light]\nlogo = \"c.svg\"\n", "`light.logo`: c.svg is neither SVG nor PNG"),
        ("name = \"x\"\n[light]\nlogo = \"../doc.md\"\n", "`light.logo`: ../doc.md is not in the brand's folder"),
        ("name = \"x\"\nmono = \"a\\\";}\"\n", "`mono` is no typeface name"),
    ] {
        let dir = brand(&w, toml);
        let (out, code) = w.run(&["doc.md", "--notes", "notes.json", "--brand", &dir]);
        assert!(code == 2 && out.contains(says), "{toml}: {out}");
    }
    assert!(!w.reviews().join("doc.md.html").exists());
    // One in the settings that cannot be used stops the pages too, and no answer from being filed.
    let (page, d) = w.page(&["doc.md"]);
    std::fs::write(w.home.join("config.toml"), format!("library = \"{}\"\nreview_brand = \"gone\"\n", w.lib.display())).unwrap();
    let (out, code) = w.run(&["doc.md", "--notes", "notes.json"]);
    assert!(code == 2 && out.contains("brand.toml"), "{out}");
    w.put("said.txt", &text(&d, "approved"));
    let (out, code) = w.run(&["--answers", "said.txt"]);
    assert!(code == 0 && out.contains("the operator dashboard was not made: ") && page.with_extension("answers.txt").exists(), "{out}");
}

#[test]
fn rev_1_6_the_text_holds_every_item_the_page_holds_and_writes_no_file() {
    let w = World::new();
    w.put("old.md", RULES);
    w.put("doc.md", &format!("{}\n# New\n\nA part \u{1b}[31mred\u{202e}.\n", RULES.replace("The second.", "The second one.").replace("**A-1 (v0) One.** The first.\n\n- a list\n\n", "")));
    let items = ["A-1", "A-2", "New"];
    w.notes(&items, &["A-2"]);
    let all = |dir: &Path| {
        let mut files: Vec<_> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| (e.path().to_path_buf(), std::fs::read(e.path()).unwrap())).collect();
        files.sort();
        files
    };
    let before = (all(&w.home), all(&w.proj));
    let (out, code) = w.run(&["doc.md", "--from", "old.md", "--notes", "notes.json", "--text"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!((all(&w.home), all(&w.proj)), before, "it wrote something");
    assert_eq!(w.names(), ["index.html", "launcher.html"], "no page, only the dashboard and launcher that the start made");
    let (_, d) = w.page(&["doc.md", "--from", "old.md"]);
    assert_eq!(d["items"].as_array().unwrap().len(), 3);
    for i in d["items"].as_array().unwrap() {
        for key in ["id", "name", "plain", "choice", "state"] {
            assert!(out.contains(i[key].as_str().unwrap()), "{key} of {i}: {out}");
        }
    }
    assert!(out.contains("Read by, besides the writer: nobody") && out.contains(d["sha256"].as_str().unwrap()) && out.contains("[- second. -] {+ second one. +}") && out.contains("- a list"), "{out}");
    assert!(out.find("YOUR CHOICES").unwrap() < out.find("A-2 (v0), changed").unwrap() && out.find("THE REST").unwrap() < out.find("New, new: About New").unwrap(), "{out}");
    // Nothing in the document steers the terminal.
    assert!(out.contains("[31mred.") && !out.contains('\u{1b}') && !out.contains('\u{202e}'), "{out}");
    // A missing note is told as for a page.
    w.notes(&["A-1"], &[]);
    let (out, code) = w.run(&["doc.md", "--from", "old.md", "--notes", "notes.json", "--text"]);
    assert!(code == 1 && out.contains("no note for: A-2"), "{out}");
}

#[test]
fn rev_1_rev_5_a_page_put_elsewhere_is_listed_and_answered_from_the_projects_folder_and_missing_when_gone() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.put("other.md", "# Hours\n\nNine.\n");
    w.notes(&["Fees"], &[]);
    let (inside, _) = w.page(&["doc.md"]);
    let away = w.proj.join("my page.html");
    let make = |doc: &str, out: &Path, more: &[&str]| w.run(&[&[doc, "--notes", "notes.json", "--out", out.to_str().unwrap()], more].concat());
    let (out, code) = make("doc.md", &away, &[]);
    assert!(code == 0 && out.contains(&format!("page: {}\n", away.display())), "{out}");
    // Of one review there is one page; the dashboard links to it, and it links back.
    assert!(!inside.exists() && w.names() == ["index.html", "launcher.html"], "{:?}", w.names());
    assert!(w.listed()[0].0.starts_with("file:///") && w.listed()[0].0.ends_with("/my%20page.html"), "{:?}", w.listed());
    let text_of = |p: &Path| std::fs::read_to_string(p).unwrap();
    assert_eq!(text_of(&away).matches(&format!("href=\"file://{}/index.html", w.reviews().display())).count(), 4);
    // Answers are filed in the project's folder.
    w.put("said.txt", &text(&data(&away), "approved"));
    let (out, code) = w.run(&["--answers", "said.txt"]);
    assert!(code == 0 && w.reviews().join("doc.md.answers.txt").exists() && !w.proj.join("my page.answers.txt").exists(), "{out}");
    assert_eq!(w.listed()[0].1.as_object().unwrap().len(), 1);
    // The same review made again replaces its page. Another review's page, another file and the project's own folder are refused.
    assert_eq!(make("doc.md", &away, &[]).1, 0);
    w.put("mine.html", "mine");
    let before = text_of(&away);
    let (out, code) = make("doc.md", &away, &["--name", "second"]);
    assert!(code == 2 && out.contains("holds another review, doc.md of doc.md"), "{out}");
    let (out, code) = make("doc.md", &w.proj.join("mine.html"), &[]);
    assert!(code == 2 && out.contains("holds something else") && text_of(&w.proj.join("mine.html")) == "mine", "{out}");
    let (out, code) = make("doc.md", &w.reviews().join("x.html"), &[]);
    assert!(code == 2 && out.contains("without --out"), "{out}");
    assert_eq!(make("doc.md", &w.proj.join("nowhere/x.html"), &[]).1, 2);
    assert_eq!(text_of(&away), before);
    // Its name is taken, though no page of that name lies in the folder.
    w.notes(&["Hours"], &[]);
    let (out, code) = w.run(&["other.md", "--notes", "notes.json", "--name", "doc.md"]);
    assert!(code == 2 && out.contains("doc.md.html holds another review, of doc.md"), "{out}");
    // Gone, it is listed as missing; made again without --out it is back in the folder, with its answers.
    std::fs::remove_file(&away).unwrap();
    let (out, code) = w.run(&["--dashboard"]);
    assert!(code == 0 && out.contains("1 spec review\n"), "{out}");
    let pages = after(&text_of(&w.reviews().join("index.html")), "const P=");
    assert_eq!((&pages[0]["gone"], &pages[0]["title"]), (&json!(away.display().to_string()), &json!("Harbour rules")));
    w.notes(&["Fees"], &[]);
    let (page, _) = w.page(&["doc.md"]);
    assert!(page == inside && w.listed().len() == 1 && w.listed()[0].1.as_object().unwrap().len() == 1);
}

/// The text the Decisions page gives for one pick, a site refused.
fn refuse(w: &World, site: &str) -> String {
    format!("Sites to rely on, answered on the Decisions page of the operator dashboard\nProject: Harbour ({})\n\n{site}: do not offer again", w.id)
}

#[test]
fn chk_26_8_submit_reaches_the_waiting_session_and_a_second_one_changes_nothing() {
    let w = World::new();
    for says in ["Received. 1 site is filed.", "No changes. a.example: left as it is, it stands under `Not offered again` in relied-on.md; take that line out to have it offered again."] {
        let wait = w.wait("1");
        assert_eq!(w.post(&w.key().1, &refuse(&w, "a.example")), (200, says.into()));
        let (out, code) = end(wait);
        assert!(code == 0 && out.contains("for the sites on the Decisions page"), "{out}");
    }
    assert_eq!(std::fs::read_to_string(w.lib.join("relied-on.md")).unwrap().matches("- a.example").count(), 1);
}

#[test]
fn rev_4_rev_6_a_brand_that_cannot_be_used_keeps_no_submit_from_arriving() {
    let w = World::new();
    std::fs::write(w.home.join("config.toml"), format!("library = \"{}\"\nreview_brand = \"gone\"\n", w.lib.display())).unwrap();
    let wait = w.wait("1");
    assert_eq!(w.post(&w.key().1, &refuse(&w, "a.example")).0, 200);
    let (out, code) = end(wait);
    assert!(code == 0 && out.contains("a.example: not offered again") && out.contains("the operator dashboard was not made: ") && out.contains("brand.toml"), "{out}");
}

#[cfg(unix)]
#[test]
fn rev_1_a_page_is_never_made_and_lost_by_another_way_to_the_reviews_folder() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.notes(&["Fees"], &[]);
    let (page, _) = w.page(&["doc.md"]);
    // Other capitals, where the disk takes them for the same; and a link to the page itself.
    let other = page.parent().unwrap().with_file_name("REVIEWS");
    let link = w.proj.join("link.html");
    std::os::unix::fs::symlink(&page, &link).unwrap();
    for out in [other.join("doc.md.html"), link.clone()] {
        if !out.exists() {
            continue;
        }
        let (said, code) = w.run(&["doc.md", "--notes", "notes.json", "--out", out.to_str().unwrap()]);
        assert!(code == 2 && said.contains("without --out") && page.exists(), "{}: {said}", out.display());
    }
    assert!(link.symlink_metadata().unwrap().is_symlink());
}

#[test]
fn rev_1_an_earlier_page_elsewhere_is_named_and_a_damaged_one_is_missing() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.notes(&["Fees"], &[]);
    let (first, second) = (w.proj.join("a.html"), w.proj.join("b.html"));
    let make = |out: &Path| w.run(&["doc.md", "--notes", "notes.json", "--out", out.to_str().unwrap()]);
    assert_eq!(make(&first).1, 0);
    let (out, code) = make(&second);
    assert!(code == 0 && out.contains(&format!("an earlier page of this review is still at {}", first.display())), "{out}");
    // A page whose data is no longer that of a review is one that is gone.
    std::fs::write(&second, "x\nconst D=[1]").unwrap();
    let (out, code) = w.run(&["--dashboard"]);
    assert!(code == 0 && out.contains("1 spec review\n"), "{out}");
}

#[test]
fn rev_1_6_the_text_holds_the_whole_of_each_note() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.put("notes.json", &json!({"title": "T", "read_by": "nobody", "items": {"Fees": {"name": "A fee", "plain": "It costs.", "code": "No fee today.", "kind": "a new duty", "group": "Money"}}}).to_string());
    let (out, code) = w.run(&["doc.md", "--notes", "notes.json", "--text"]);
    assert!(code == 0 && ["Today: No fee today.", "a new duty", "Money", "It costs."].iter().all(|t| out.contains(t)), "{out}");
}

#[test]
fn hunt_sites_out_works_with_a_library_given_by_a_relative_path() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.notes(&["Fees"], &[]);
    let (out, code) = w.run(&["doc.md", "--notes", "notes.json", "--out", "away.html", "--library", "../home/library"]);
    assert!(code == 0, "{out}; the page is there: {}", w.proj.join("away.html").exists());
}

#[test]
fn hunt_sites_two_reviews_whose_names_differ_in_capitals_share_no_answers() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.notes(&["Fees"], &[]);
    let make = |name: &str, out: &str| w.run(&["doc.md", "--notes", "notes.json", "--name", name, "--out", out]);
    assert_eq!(make("Board", "one.html").1, 0);
    // In the project's folder the second is refused.
    if make("board", "two.html").1 == 0 {
        w.put("said.txt", &text(&data(&w.proj.join("one.html")), "approved"));
        assert_eq!(w.run(&["--answers", "said.txt"]).1, 0);
        let given: Vec<usize> = w.listed().iter().map(|l| l.1.as_object().unwrap().len()).collect();
        assert_eq!(given.iter().sum::<usize>(), 1, "one review was answered: {:?}", w.listed());
    }
}

#[test]
fn hunt_sites_answers_to_a_page_that_was_moved_say_so() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.notes(&["Fees"], &[]);
    assert_eq!(w.run(&["doc.md", "--notes", "notes.json", "--out", "away.html"]).1, 0);
    std::fs::rename(w.proj.join("away.html"), w.proj.join("moved.html")).unwrap();
    w.put("said.txt", &text(&data(&w.proj.join("moved.html")), "approved"));
    let (out, code) = w.run(&["--answers", "said.txt"]);
    assert!(code == 1 && out.contains("was moved or removed") && out.contains("make the page again"), "{out}");
}

#[test]
fn hunt_sites_a_broken_brand_in_the_settings_stops_neither_the_text_nor_a_page_with_a_brand_of_its_own() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.notes(&["Fees"], &[]);
    std::fs::write(w.home.join("config.toml"), format!("library = \"{}\"\nreview_brand = \"gone\"\n", w.lib.display())).unwrap();
    let (out, code) = w.run(&["doc.md", "--notes", "notes.json", "--text"]);
    assert!(code == 0 && out.contains("Fees"), "{out}");
    let own = w.proj.join("own");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("brand.toml"), "name = \"Own\"\n").unwrap();
    let (out, code) = w.run(&["doc.md", "--notes", "notes.json", "--brand", own.to_str().unwrap()]);
    assert!(code == 0 && out.contains("the operator dashboard was not made: ") && out.contains("brand.toml"), "{out}");
    let page = w.reviews().join("doc.md.html");
    assert!(page.exists() && data(&page)["brand"]["name"] == "Own", "the page is made with its own brand");
    // Without a brand of its own it is stopped, as before.
    assert_eq!(w.run(&["doc.md", "--notes", "notes.json", "--name", "other"]).1, 2);
    // An empty setting names no folder.
    std::fs::write(w.home.join("config.toml"), format!("library = \"{}\"\nreview_brand = \"\"\n", w.lib.display())).unwrap();
    let (out, code) = w.run(&["doc.md", "--notes", "notes.json", "--name", "third"]);
    assert!(code == 2 && out.contains("`review_brand`") && out.contains("no folder"), "{out}");
}

#[test]
fn rev_1_11_rev_1_6_choices_validation_and_text_form() {
    let w = World::new();
    w.put("doc.md", RULES);
    let ok_q = json!({"question": "Which fee?", "suggest": 1, "options": [{"say": "Ten", "means": "Low.", "draft": true}, {"say": "Twenty", "means": "High."}]});
    let with = |c: Value| json!({"title": "Fees", "read_by": "nobody", "items": {"Opening": {"name": "Open", "plain": "Opening."}, "A-1": {"name": "One", "plain": "First.", "choices": c}, "A-2": {"name": "Two", "plain": "Second.", "choice": "Keep plain?"}, "A-3": {"name": "Three", "plain": "Third."}}}).to_string();
    // REV-1 (11): each bad choice gives exit 1, names the item, and makes no page.
    for (label, bad) in [
        ("one option", json!([{"question": "Q?", "options": [{"say": "Only", "means": "One.", "draft": true}]}])),
        ("five options", json!([{"question": "Q?", "options": [{"say": "1", "means": "m", "draft": true}, {"say": "2", "means": "m"}, {"say": "3", "means": "m"}, {"say": "4", "means": "m"}, {"say": "5", "means": "m"}]}])),
        ("missing means", json!([{"question": "Q?", "options": [{"say": "One", "draft": true}, {"say": "Two", "means": "m"}]}])),
        ("suggest out of range", json!([{"question": "Q?", "suggest": 3, "options": [{"say": "One", "means": "m", "draft": true}, {"say": "Two", "means": "m"}]}])),
        ("suggest zero", json!([{"question": "Q?", "suggest": 0, "options": [{"say": "One", "means": "m", "draft": true}, {"say": "Two", "means": "m"}]}])),
        ("no draft", json!([{"question": "Q?", "options": [{"say": "One", "means": "m"}, {"say": "Two", "means": "m"}]}])),
        ("missing question", json!([{"options": [{"say": "One", "means": "m", "draft": true}, {"say": "Two", "means": "m"}]}])),
        ("empty choices", json!([])),
    ] {
        w.put("notes.json", &with(bad));
        let (out, code) = w.run(&["doc.md", "--notes", "notes.json"]);
        assert!(code == 1 && out.contains("A-1"), "{label}: {code} {out}");
    }
    assert_eq!(w.names(), ["index.html", "launcher.html"], "only the dashboard and launcher that the start made");

    // Valid choices: mix of option-choice item (A-1), plain choice text item (A-2), and rest items (Opening, A-3).
    w.put("notes.json", &with(json!([ok_q])));
    let (txt, code) = w.run(&["doc.md", "--notes", "notes.json", "--text"]);
    assert_eq!(code, 0, "{txt}");
    for needle in ["YOUR CHOICES", "THE REST", "Question: Which fee?", "1. Ten (suggested; the new words below already say this) — Low.", "2. Twenty — High.", "Or in your own words.", "Your choice: Keep plain?"] {
        assert!(txt.contains(needle), "missing {needle:?} in:\n{txt}");
    }
    let (out, code) = w.run(&["doc.md", "--notes", "notes.json"]);
    assert!(code == 0 && out.contains("4 items, 2 with a choice"), "{out}");
    let page = PathBuf::from(out.lines().find_map(|l| l.strip_prefix("page: ")).unwrap());
    let d = data(&page);
    assert_eq!(items(&d).into_iter().map(|(id, _)| id).collect::<Vec<_>>(), vec!["A-1", "A-2", "Opening", "A-3"]);
    assert_eq!(d["items"][0]["choices"][0]["options"][0]["draft"], true);
    assert_eq!(d["items"][1]["choice"], "Keep plain?");
}

#[test]
fn rev_3_9_choices_old_page_submit_refused_and_answers_counted_in_part() {
    let w = World::new();
    w.put("doc.md", RULES);
    let make_notes = |q: &str, say: &str, draft0: bool, draft1: bool, plain: &str| {
        let mut o0 = json!({"say": say, "means": "First."});
        let mut o1 = json!({"say": "Other", "means": "Second."});
        if draft0 { o0["draft"] = json!(true); }
        if draft1 { o1["draft"] = json!(true); }
        w.put("notes.json", &json!({"title": "T", "read_by": "nobody", "items": {"Opening": {"name": "Open", "plain": "O."}, "A-1": {"name": "One", "plain": plain, "choices": [{"question": q, "options": [o0, o1]}]}, "A-2": {"name": "Two", "plain": "T."}, "A-3": {"name": "Three", "plain": "Th."}}}).to_string());
    };
    let line = |d: &Value, id: &str, body: &str| {
        let i = d["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap();
        format!("{id} [{}] {body}", i["hash"].as_str().unwrap())
    };
    let full_text = |d: &Value, a1_body: &str, a2_body: &str| {
        let s = |k: &str| d[k].as_str().unwrap().to_string();
        let head = format!("Spec review: {}\nProject: {} ({})\nReview: {}\nDocument: {}, not committed\nSHA-256: {}\n", s("title"), s("project"), s("project_id"), s("review"), s("path"), s("sha256"));
        let rest = d["items"].as_array().unwrap().iter().map(|i| {
            let id = i["id"].as_str().unwrap();
            let body = match id { "A-1" => a1_body.to_string(), "A-2" => a2_body.to_string(), _ => "(no answer)".to_string() };
            format!("\n{}", line(d, id, &body))
        }).collect::<String>();
        head + &rest
    };

    make_notes("Which?", "Yes", true, false, "Plain.");
    let (_, old_d) = w.page(&["doc.md"]);
    let old_note = old_d["items"][0]["note"].as_str().unwrap().to_string();

    // Answered in part: A-1 approved with {note}, A-2 approved, Opening & A-3 unanswered.
    let partial = full_text(&old_d, &format!("approved {{{old_note}}}: picked 1 of 2, \"Yes\""), "approved");
    w.put("said.txt", &partial);
    let (out, code) = w.run(&["--answers", "said.txt"]);
    assert!(code == 0 && out.contains("2 of its 4 items are answered in their present words: 2 approved, 0 need a change, 0 not sure; no answer: 2"), "{out}");

    // Each of the 4 changes (question, option, mark, explanation) produces a new note hash and refuses Submit from old page.
    let mut prev = old_note.clone();
    for (label, q, say, d0, d1, plain) in [
        ("question", "Which one?", "Yes", true, false, "Plain."),
        ("option", "Which one?", "Yep", true, false, "Plain."),
        ("mark", "Which one?", "Yep", true, true, "Plain."),
        ("explanation", "Which one?", "Yep", true, true, "New plain."),
    ] {
        make_notes(q, say, d0, d1, plain);
        let (_, new_d) = w.page(&["doc.md"]);
        let new_note = new_d["items"][0]["note"].as_str().unwrap().to_string();
        assert_ne!(new_note, prev, "{label} must change note hash");
        let wait = w.wait("1");
        let got = w.post(&w.key().1, &full_text(&old_d, &format!("approved {{{prev}}}: picked 1 of 2, \"Yes\""), "approved"));
        assert!(got.0 == 409 && got.1.contains("Reload"), "{label}: {got:?}");
        // Also an old pasted text empties A-1 on the dashboard while keeping A-2.
        w.put("stale.txt", &full_text(&old_d, &format!("approved {{{prev}}}: picked 1 of 2, \"Yes\""), "approved"));
        let (out, code) = w.run(&["--answers", "stale.txt"]);
        assert!(code == 0 && out.contains("1 of its 4 items are answered") && out.contains("no answer: 3"), "{label}: {out}");
        let key1 = format!("A-1@{}", new_d["items"][0]["hash"].as_str().unwrap());
        let key2 = format!("A-2@{}", new_d["items"][2]["hash"].as_str().unwrap());
        assert_eq!((&w.listed()[0].1[&key1], &w.listed()[0].1[&key2]), (&json!(""), &json!("approve")), "{label}: {:?}", w.listed());
        // Valid Submit with new_note succeeds and ends the wait.
        assert_eq!(w.post(&w.key().1, &full_text(&new_d, &format!("approved {{{new_note}}}: picked 1 of 2, \"Yep\""), "approved")).0, 200);
        assert_eq!(end(wait).1, 0);
        prev = new_note;
    }
    // The questions are taken away: a page that still asks them submits nothing, and its text approves nothing.
    let old = w.page(&["doc.md"]).1;
    w.put("notes.json", &json!({"title": "T", "read_by": "nobody", "items": {"Opening": {"name": "Open", "plain": "O."}, "A-1": {"name": "One", "plain": "New plain."}, "A-2": {"name": "Two", "plain": "T."}, "A-3": {"name": "Three", "plain": "Th."}}}).to_string());
    w.page(&["doc.md"]);
    let text = full_text(&old, &format!("approved {{{prev}}}: picked 1 of 2, \"Yep\""), "approved");
    let mut wait = w.wait("1");
    let got = w.post(&w.key().1, &text);
    assert!(got.0 == 409 && got.1.contains("Reload"), "{got:?}");
    w.put("stale.txt", &text);
    let (out, code) = w.run(&["--answers", "stale.txt"]);
    assert!(code == 0 && out.contains("1 of its 4 items are answered"), "{out}");
    wait.kill().unwrap();
    wait.wait().unwrap();
}

#[test]
fn rev_3_9_old_page_approved_with_the_rest_refused_when_item_gains_choices() {
    let w = World::new();
    w.put("doc.md", RULES);

    // Page made before A-1 gained questions (Opening already has choices so item order stays unchanged).
    let open = json!({"name": "Open", "plain": "O.", "choices": [{"question": "Keep?", "options": [{"say": "Yes", "means": "Keep.", "draft": true}, {"say": "No", "means": "Drop."}]}]});
    w.put("notes.json", &json!({"title": "T", "read_by": "nobody", "items": {"Opening": open, "A-1": {"name": "One", "plain": "Plain."}, "A-2": {"name": "Two", "plain": "T."}, "A-3": {"name": "Three", "plain": "Th."}}}).to_string());
    let (_, plain_d) = w.page(&["doc.md"]);
    let open_note = plain_d["items"].as_array().unwrap().iter().find(|i| i["id"] == "Opening").unwrap()["note"].as_str().unwrap().to_string();
    let plain_note = plain_d["items"].as_array().unwrap().iter().find(|i| i["id"] == "A-1").unwrap()["note"].as_str().unwrap().to_string();
    let full_text = |d: &Value, a1_body: &str, a2_body: &str| {
        let s = |k: &str| d[k].as_str().unwrap().to_string();
        let head = format!("Spec review: {}\nProject: {} ({})\nReview: {}\nDocument: {}, not committed\nSHA-256: {}\n", s("title"), s("project"), s("project_id"), s("review"), s("path"), s("sha256"));
        let rest = d["items"].as_array().unwrap().iter().map(|i| {
            let id = i["id"].as_str().unwrap();
            let body = match id {
                "Opening" => format!("approved {{{open_note}}}: picked 1 of 2, \"Yes\""),
                "A-1" => a1_body.to_string(),
                "A-2" => a2_body.to_string(),
                _ => "(no answer)".to_string(),
            };
            format!("\n{id} [{}] {body}", i["hash"].as_str().unwrap())
        }).collect::<String>();
        head + &rest
    };

    // A-1 gains questions.
    w.put("notes.json", &json!({"title": "T", "read_by": "nobody", "items": {"Opening": open, "A-1": {"name": "One", "plain": "Plain.", "choices": [{"question": "Which one?", "options": [{"say": "Yes", "means": "First.", "draft": true}, {"say": "Other", "means": "Second."}]}]}, "A-2": {"name": "Two", "plain": "T."}, "A-3": {"name": "Three", "plain": "Th."}}}).to_string());
    w.page(&["doc.md"]);

    let mut wait = w.wait("1");
    let rest_text = full_text(&plain_d, &format!("approved with the rest {{{plain_note}}}: fine"), "approved");
    let got = w.post(&w.key().1, &rest_text);
    assert!(got.0 == 409 && got.1.contains("The questions or explanation changed since you opened this page. Reload it, then submit again."), "{got:?}");
    let rest_no_hash = full_text(&plain_d, "approved with the rest", "approved");
    let got2 = w.post(&w.key().1, &rest_no_hash);
    assert!(got2.0 == 409 && got2.1.contains("The questions or explanation changed since you opened this page. Reload it, then submit again."), "{got2:?}");
    wait.kill().unwrap();
    wait.wait().unwrap();
}

#[test]
fn hunt_sites_a_text_of_another_project_with_the_name_of_a_moved_review_says_the_project_differs() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.notes(&["Fees"], &[]);
    assert_eq!(w.run(&["doc.md", "--notes", "notes.json", "--out", "away.html"]).1, 0);
    let d = data(&w.proj.join("away.html"));
    std::fs::remove_file(w.proj.join("away.html")).unwrap();
    w.put("said.txt", &text(&d, "approved").replace(&format!("({})", w.id), "(other)"));
    let (out, code) = w.run(&["--answers", "said.txt"]);
    assert!(code == 1 && out.contains("project does not match") && !out.contains("was moved"), "{out}");
}

/// `project start` in a new folder under this PATH (a stand-in folder alone, when one is given), with its text and exit code.
fn started(w: &World, dir: &Path, args: &[&str], stand_in: Option<&Path>) -> (String, i32) {
    std::fs::create_dir_all(dir).unwrap();
    let mut c = w.command(dir, &[&["project", "start"], args].concat());
    if let Some(bin) = stand_in {
        c.env("PATH", bin).env("DELPHI_NEXT_TEST_PATH_ONLY", "1").env("DELPHI_NEXT_TEST_DASHBOARD_SECS", "2");
    }
    let o = c.output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap())
}

/// The path a start printed for the dashboard, and the id of the project it started.
fn dashboard_of(out: &str) -> PathBuf {
    PathBuf::from(out.lines().find_map(|l| l.strip_prefix("dashboard: ")).unwrap_or_else(|| panic!("no dashboard line: {out}")))
}

#[test]
fn rev_5_a_new_project_gets_its_dashboard_and_the_start_prints_its_path() {
    let w = World::new();
    let dir = w.home.join("quay");
    let (out, code) = started(&w, &dir, &["--name", "Quay"], None);
    assert_eq!(code, 0, "{out}");
    let id = out.lines().find_map(|l| l.strip_prefix("project: Quay (")).unwrap().trim_end_matches(')').to_string();
    let path = dashboard_of(&out);
    assert_eq!(path, w.lib.join("projects").join(&id).join("reviews/index.html"), "{out}");
    assert!(path.is_file() && std::fs::read_to_string(&path).unwrap().contains("Quay"));
    assert_eq!(out.lines().filter(|l| l.starts_with("dashboard: ") || l.starts_with("no dashboard yet")).count(), 1, "one line: {out}");
    assert!(out.contains("verdict: ok: project started"), "{out}");
    let json = started(&w, &w.home.join("jetty"), &["--name", "Jetty", "--json"], None).0;
    let v: Value = serde_json::from_str(&json).unwrap();
    assert!(Path::new(v["dashboard"].as_str().unwrap()).is_file() && v["dashboard_why"].is_null(), "{json}");
}

#[test]
fn rev_5_a_joined_project_gets_its_dashboard_made_again_and_nothing_given_is_lost() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let (page, d) = w.page(&["doc.md"]);
    w.put("said.txt", &text(&d, "approved"));
    let (out, code) = w.run(&["--answers", "said.txt"]);
    assert_eq!(code, 0, "{out}");
    let filed = page.with_extension("answers.txt");
    let (answers, before) = (std::fs::read(&filed).unwrap(), w.listed());
    assert!(before[0].1.as_object().unwrap().values().all(|v| v == "approve"), "{before:?}");
    std::fs::remove_file(w.reviews().join("index.html")).unwrap();
    // Another folder joins the project: the dashboard stands again, with the answers that were given.
    let (out, code) = started(&w, &w.home.join("second"), &["--as", &w.id], None);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("project joined"), "{out}");
    assert_eq!(dashboard_of(&out), w.reviews().join("index.html"), "{out}");
    assert_eq!(w.listed(), before);
    assert_eq!(std::fs::read(&filed).unwrap(), answers);
}

#[test]
fn rev_5_starting_again_or_refused_changes_nothing_and_makes_no_dashboard() {
    let w = World::new();
    w.put("doc.md", RULES);
    w.notes(&["Opening", "A-1", "A-2", "A-3"], &[]);
    let (page, d) = w.page(&["doc.md"]);
    w.put("said.txt", &text(&d, "approved"));
    assert_eq!(w.run(&["--answers", "said.txt"]).1, 0);
    let kept = std::fs::read(page.with_extension("answers.txt")).unwrap();
    let index = std::fs::read(w.reviews().join("index.html")).unwrap();
    let (out, code) = started(&w, &w.proj, &[], None);
    assert!(code == 0 && out.contains("already a project") && !out.contains("dashboard"), "{out}");
    assert_eq!(std::fs::read(w.reviews().join("index.html")).unwrap(), index);
    assert_eq!(std::fs::read(page.with_extension("answers.txt")).unwrap(), kept);
    // A refused start: `--new` in a folder with no project file.
    let (out, code) = started(&w, &w.home.join("plain"), &["--new"], None);
    assert!(code == 2 && !out.contains("dashboard"), "{out}");
    assert!(!w.lib.join("projects").read_dir().unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("plain")));
}

#[test]
fn rev_5_a_separate_project_has_its_own_dashboard() {
    let w = World::new();
    let (out, code) = started(&w, &w.home.join("secret"), &["--name", "Secret", "--separate"], None);
    assert_eq!(code, 0, "{out}");
    let path = dashboard_of(&out);
    let id = out.lines().find_map(|l| l.strip_prefix("project: Secret (")).unwrap().trim_end_matches(')').to_string();
    assert_eq!(path, w.lib.join("projects").join(&id).join("reviews/index.html"));
    let page = std::fs::read_to_string(&path).unwrap();
    assert!(page.contains("Secret") && !page.contains("Harbour"), "it names no other project");
}

#[test]
fn rev_5_without_python_the_project_starts_all_the_same_and_the_start_says_so() {
    let w = World::new();
    for (version, says) in [("none", "this computer has none"), ("3.8", "this computer has 3.8")] {
        let dir = w.home.join(format!("shore-{version}"));
        let (out, code) = started(&w, &dir, &["--name", "Shore"], Some(&stand_in(&w, version)));
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("project: Shore (") && dir.join(".delphi-project").is_file(), "{out}");
        let line = out.lines().find(|l| l.starts_with("no dashboard yet")).unwrap_or_else(|| panic!("{out}"));
        assert!(line.contains(says) && line.contains("delphi spec review --dashboard"), "{line}");
        assert_eq!(out.lines().filter(|l| l.starts_with("dashboard: ") || l.starts_with("no dashboard yet")).count(), 1, "one line: {out}");
        let id = out.lines().find_map(|l| l.strip_prefix("project: Shore (")).unwrap().trim_end_matches(')').to_string();
        assert!(!w.lib.join("projects").join(id).join("reviews/index.html").exists());
    }
    let (out, code) = started(&w, &w.home.join("shore-json"), &["--json"], Some(&stand_in(&w, "none")));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert!(code == 0 && v["dashboard"].is_null() && v["dashboard_why"].as_str().unwrap().contains("Python"), "{out}");
}

#[test]
fn rev_5_a_python_that_fails_or_hangs_cannot_fail_or_undo_the_start() {
    let w = World::new();
    let fake = |name: &str, run: &str| {
        let dir = w.home.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("python3"), format!("#!/bin/sh\nif [ \"$6\" = -c ]; then echo 3.12; exit 0; fi\n{run}\n")).unwrap();
        assert!(Command::new("/bin/chmod").arg("755").arg(dir.join("python3")).status().unwrap().success());
        dir
    };
    for (name, run, says) in [("fails", "echo 'the pages could not be made: disk on fire' >&2\nexit 3", "disk on fire"), ("hangs", "exec /bin/sleep 60", "did not end in time")] {
        let dir = w.home.join(format!("cove-{name}"));
        let begun = Instant::now();
        let (out, code) = started(&w, &dir, &["--name", "Cove"], Some(&fake(name, run)));
        assert!(begun.elapsed() < Duration::from_secs(30), "{name}: bounded");
        assert_eq!(code, 0, "{out}");
        assert!(dir.join(".delphi-project").is_file() && out.contains("project started"), "{out}");
        let line = out.lines().find(|l| l.starts_with("no dashboard yet")).unwrap_or_else(|| panic!("{out}"));
        assert!(line.contains(says) && line.contains("delphi spec review --dashboard"), "{line}");
    }
}

#[test]
fn rev_5_one_limit_covers_the_look_for_python_and_the_page_and_names_what_happened() {
    let w = World::new();
    let hang = |name: &str, body: &str| {
        let dir = w.home.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("python3"), format!("#!/bin/sh\n{body}\n")).unwrap();
        assert!(Command::new("/bin/chmod").arg("755").arg(dir.join("python3")).status().unwrap().success());
        dir
    };
    // Three Pythons that never answer: one limit, not twenty seconds for each, and the line does not say there is none.
    let path = std::env::join_paths(["a", "b", "c"].map(|n| hang(&format!("mute-{n}"), "exec /bin/sleep 60"))).unwrap();
    let begun = Instant::now();
    let (out, code) = started(&w, &w.home.join("mute"), &["--name", "Mute"], Some(Path::new(&path)));
    assert_eq!(code, 0, "{out}");
    assert!(begun.elapsed() < Duration::from_secs(12), "one limit: {:?}", begun.elapsed());
    let line = out.lines().find(|l| l.starts_with("no dashboard yet")).unwrap_or_else(|| panic!("{out}"));
    assert!(line.contains("did not answer") && !line.contains("has none"), "{line}");
    assert!(!out.to_lowercase().contains("same command again"), "a start is not run again for this: {out}");
    // A page that never ends says the same of its own time, and also not to run the start again.
    let slow = hang("slow", "if [ \"$6\" = -c ]; then echo 3.12; exit 0; fi\nexec /bin/sleep 60");
    let (out, code) = started(&w, &w.home.join("slow"), &["--name", "Slow"], Some(&slow));
    assert!(code == 0 && out.contains("did not end in time") && !out.to_lowercase().contains("same command again"), "{out}");
}

#[test]
fn rev_5_a_join_that_cannot_make_the_page_again_says_so_and_names_the_one_there() {
    let w = World::new();
    let before = std::fs::read(w.reviews().join("index.html")).unwrap();
    let (out, code) = started(&w, &w.home.join("again"), &["--as", &w.id, "--json"], Some(&stand_in(&w, "none")));
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["dashboard"], w.reviews().join("index.html").display().to_string(), "{out}");
    assert!(v["dashboard_why"].as_str().unwrap().contains("Python"), "{out}");
    let (text, _) = started(&w, &w.home.join("again-two"), &["--as", &w.id], Some(&stand_in(&w, "none")));
    let line = text.lines().find(|l| l.contains("not made again")).unwrap_or_else(|| panic!("{text}"));
    assert!(line.contains(&w.reviews().join("index.html").display().to_string()) && !text.contains("no dashboard yet"), "{text}");
    assert_eq!(std::fs::read(w.reviews().join("index.html")).unwrap(), before);
}

#[test]
fn rev_5_rev_7_slice_a_header_badges_identity_separation_and_yellow_diff() {
    let w = World::new();
    let idx_path = w.reviews().join("index.html");
    let dash = own_words(&idx_path);

    // 1. Empty state: project name in <title> and prominent header, badges hidden at 0, no summary line.
    assert!(dash.contains("<title>Harbour — Operator dashboard</title>"), "{dash}");
    assert!(dash.contains("<b class=\"proj\">Harbour</b>"), "{dash}");
    assert!(dash.contains("<span class=\"badge\" data-badge=\"decisions\" aria-hidden=\"true\" hidden></span>"), "{dash}");
    assert!(dash.contains("<span class=\"badge\" data-badge=\"reviews\" aria-hidden=\"true\" hidden></span>"), "{dash}");
    assert!(!dash.contains("id=\"count\""), "duplicate summary line must be removed");
    assert!(!dash.contains("Nothing is waiting on you"), "old summary text must be removed");
    assert!(dash.contains("Nothing waits on you here."), "empty-state text must remain");

    // 2. Hard visual separation styles + stable ID styling + change-your-answer preserved.
    assert!(dash.contains("queue actionable") && dash.contains("queue tracking"), "{dash}");
    assert!(dash.contains("class=\"qid\"") && dash.contains("Change your answer"), "{dash}");

    // 3. Add one actionable question and one non-actionable tracking entry.
    w.put(
        "ask.json",
        &json!([{
            "title": "Pick landing mode",
            "question": "Which mode should run?",
            "why": "It sets the default.",
            "answers": [
                {"say": "Fast", "means": "Run fast checks."},
                {"say": "Full", "means": "Run all checks."}
            ]
        }])
        .to_string(),
    );
    let (out, code) = w.at(&w.proj, &["open", "add", "--ask", "ask.json"]);
    assert_eq!(code, 0, "{out}");
    let (out, code) = w.at(&w.proj, &["open", "add", "Terminal override owed", "--waiting"]);
    assert_eq!(code, 0, "{out}");

    // Actionable-only badge counts 1 (the clickable question), NOT the non-actionable plain row.
    let dash = own_words(&idx_path);
    assert!(dash.contains("aria-label=\"Decisions, 1 waiting\"") && dash.contains("<span class=\"badge\" data-badge=\"decisions\" aria-hidden=\"true\">1</span>"), "{dash}");
    assert!(dash.contains("<span class=\"badge\" data-badge=\"reviews\" aria-hidden=\"true\" hidden></span>"), "{dash}");
    let asks = after(&dash, "A=");
    assert!(asks.as_array().unwrap().iter().any(|q| q["id"].as_str().is_some_and(|s| s.starts_with("O-"))));

    // 4. Create a re-reviewed spec page with a changed item -> reviews badge becomes 1 and yellow diff highlight is present.
    w.put("old.md", "**R-1 (v0) One.** Old wording stays here.\n");
    w.put("new.md", "**R-1 (v1) One.** New wording stands here.\n");
    w.notes(&["R-1"], &[]);
    let (page, _) = w.page(&["new.md", "--from", "old.md", "--name", "slice-a"]);
    let page_html = own_words(&page);
    assert!(page_html.contains("<title>Harbour — Spec review</title>") || page_html.contains("<title>Spec review: Harbour</title>"), "{page_html}");
    assert!(page_html.contains("aria-label=\"Decisions, 1 waiting\"") && page_html.contains("<span class=\"badge\" data-badge=\"decisions\" aria-hidden=\"true\">1</span>"), "{page_html}");
    assert!(page_html.contains("aria-label=\"Spec reviews, 1 waiting\"") && page_html.contains("<span class=\"badge\" data-badge=\"reviews\" aria-hidden=\"true\">1</span>"), "{page_html}");
    assert!(page_html.contains("--chgbg:light-dark(#fef08a,#4a3b00)"), "{page_html}");
    assert!(page_html.contains("mark.chg") && page_html.contains(".rule p.changed"), "{page_html}");

    // Dashboard picks up the reviews badge as well.
    let dash = own_words(&idx_path);
    assert!(dash.contains("<span class=\"badge\" data-badge=\"reviews\" aria-hidden=\"true\">1</span>"), "{dash}");

    // 5. With a brand that sets a title via review_brand settings, BOTH project name and brand title appear in <title> and BT for JS.
    let dir = brand(&w, "name = \"Quay\"\ntitle = \"Review desk\"\n");
    std::fs::write(w.home.join("config.toml"), format!("library = \"{}\"\nreview_brand = \"{dir}\"\n", w.lib.display())).unwrap();
    assert_eq!(w.run(&["--dashboard"]).1, 0);
    let branded_dash = own_words(&idx_path);
    let branded_page = own_words(&page);
    let branded_page_raw = std::fs::read_to_string(&page).unwrap();
    assert!(branded_dash.contains("<title>Harbour — Review desk</title>"), "{branded_dash}");
    assert!(branded_page.contains("<title>Harbour — Review desk</title>"), "{branded_page}");
    assert!(branded_page_raw.contains("BT=\"Review desk\""), "settings brand title must survive into page.html JS");
}

#[test]
fn rev_5_12_launcher_emitted_with_dashboard_and_unfiled_and_branded() {
    let w = World::new();
    let launcher = w.reviews().join("launcher.html");
    assert!(launcher.is_file(), "project start must emit launcher.html beside index.html");
    let raw = std::fs::read_to_string(&launcher).unwrap();
    let canonical = w.reviews().join("index.html").canonicalize().unwrap();
    let expected_suffix = canonical.file_name().unwrap().to_str().unwrap();
    assert!(raw.contains("const DASHBOARD_URL=\"file:///") && raw.contains(expected_suffix), "{raw}");
    assert!(!raw.contains("127.0.0.1"), "launcher must never reference localhost server: {raw}");
    assert!(raw.contains("const TARGET='delphi-'+PROJECT_ID;"), "{raw}");
    assert!(raw.contains("window.open(DASHBOARD_URL,TARGET)"), "{raw}");
    assert!(raw.contains("Keeping this launcher tab open"), "{raw}");
    assert!(raw.contains("may open another browser tab"), "{raw}");
    assert!(!raw.to_ascii_lowercase().contains("dedup"), "{raw}");

    // Outside a project -> projects/unfiled/reviews/launcher.html with projectId = "unfiled".
    let outside = tempfile::tempdir().unwrap();
    let (out, code) = w.at(outside.path(), &["spec", "review", "--dashboard"]);
    assert_eq!(code, 0, "{out}");
    let unfiled_launcher = w.lib.join("projects/unfiled/reviews/launcher.html");
    assert!(unfiled_launcher.is_file(), "unfiled launcher.html missing");
    let unfiled_raw = std::fs::read_to_string(&unfiled_launcher).unwrap();
    assert!(unfiled_raw.contains("const PROJECT_ID=\"unfiled\";"), "{unfiled_raw}");
    assert!(!unfiled_raw.contains("127.0.0.1"), "{unfiled_raw}");

    // REV-4 branding: name, title, logo, colour; no Delphi or role name in visible markup.
    let dir = brand(&w, "name = \"Quay\"\ntitle = \"Review desk\"\n\n[light]\nlogo = \"mark.svg\"\nbg = \"#fefefe\"\n");
    std::fs::write(Path::new(&dir).join("mark.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><circle cx=\"5\" cy=\"5\" r=\"4\"/></svg>").unwrap();
    std::fs::write(w.home.join("config.toml"), format!("library = \"{}\"\nreview_brand = \"{dir}\"\n", w.lib.display())).unwrap();
    let (out, code) = w.run(&["--dashboard"]);
    assert_eq!(code, 0, "{out}");
    let branded = std::fs::read_to_string(&launcher).unwrap();
    assert!(branded.contains("<title>Harbour — Review desk</title>"), "{branded}");
    assert!(branded.contains("alt=\"Quay\"") && branded.contains("data:image/svg+xml;base64,"), "{branded}");
    assert!(branded.contains("#fefefe"), "{branded}");
    assert!(!branded.contains("127.0.0.1"), "{branded}");
    // Strip the mandated `TARGET='delphi-'+PROJECT_ID` and URL path data before checking visible labels.
    let without_script = branded.split("<script>").next().unwrap();
    let visible = without_script.split("<p class=\"url\">").next().unwrap();
    for forbidden in ["delphi", "builder", "architect", "validator", "red-team", "investigator", "orchestrator"] {
        assert!(!visible.to_ascii_lowercase().contains(forbidden), "forbidden label {forbidden:?} in branded launcher: {visible}");
    }
}

#[test]
fn rev_5_12_launcher_percent_encodes_escapes_and_validates_project_id() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("a b#c?d%e").join("café").join("reviews");
    std::fs::create_dir_all(&folder).unwrap();
    let keys = tmp.path().join("keys.json");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard/review_index.py");
    let run_py = |pid: &str, pname: &str, f: &Path| {
        let mut child = Command::new("python3")
            .args(["-I", "-S", "-B", "-X", "utf8", script.to_str().unwrap()])
            .arg(format!("--folder={}", f.display()))
            .arg(format!("--keys={}", keys.display()))
            .arg(format!("--project={pid}"))
            .arg(format!("--project-name={pname}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let payload = json!({"list": [], "sites": [], "brand": null, "mark": "0000000000000000"});
        child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
        child.wait_with_output().unwrap()
    };

    // Valid run with special characters in path + < > & in project name / script JSON.
    let out = run_py("my_proj-1", "A <B> & C", &folder);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let launcher = std::fs::read_to_string(folder.join("launcher.html")).unwrap();
    assert!(launcher.contains("a%20b%23c%3Fd%25e/caf%C3%A9/reviews/index.html"), "{launcher}");
    assert!(!launcher.contains("127.0.0.1"), "{launcher}");
    assert!(launcher.contains("const PROJECT_ID=\"my_proj-1\";"), "{launcher}");

    // Ensure safe() escapes <, >, & inside <script> even when present in index.html data.
    let index = std::fs::read_to_string(folder.join("index.html")).unwrap();
    assert!(index.contains("\\u003cB\\u003e \\u0026 C"), "{index}");

    // Invalid projectIds must be refused with exit 1 and write nothing.
    let bad_dir = tmp.path().join("bad");
    std::fs::create_dir_all(&bad_dir).unwrap();
    let too_long = "a".repeat(65);
    for bad in ["", "a b", "a/b", "a.b", "a\"b", "a<b", "ok\n", too_long.as_str()] {
        let out = run_py(bad, "Bad", &bad_dir);
        assert_eq!(out.status.code(), Some(1), "projectId={bad:?} stderr={}", String::from_utf8_lossy(&out.stderr));
        assert!(!bad_dir.join("launcher.html").exists(), "launcher.html must not be written for projectId={bad:?}");
    }
}

#[test]
fn rev_5_review_named_launcher_or_index_is_refused() {
    let w = World::new();
    w.put("doc.md", "# Fees\n\nTen.\n");
    w.notes(&["Fees"], &[]);
    let before = std::fs::read(w.reviews().join("launcher.html")).unwrap();
    for reserved in ["launcher", "Launcher", "index", "INDEX"] {
        let (out, code) = w.run(&["doc.md", "--notes", "notes.json", "--name", reserved]);
        assert_eq!(code, 2, "name={reserved:?} should be refused: {out}");
        assert!(out.contains("cannot name a page"), "name={reserved:?}: {out}");
    }
    assert_eq!(std::fs::read(w.reviews().join("launcher.html")).unwrap(), before, "launcher.html must not be overwritten");
}
