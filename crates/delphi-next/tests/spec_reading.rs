//! How `spec compile` and `spec show` read the rules: GOV-5, GOV-6, GOV-10 and GOV-19, on a small spec of its own.

use std::process::Command;

struct Spec(tempfile::TempDir);

impl Spec {
    fn new(rules: &str, tests: &str) -> Spec {
        let t = tempfile::tempdir().unwrap();
        for d in ["spec", "crates/a/src"] {
            std::fs::create_dir_all(t.path().join(d)).unwrap();
        }
        std::fs::write(t.path().join("spec/CORE.md"), rules).unwrap();
        let tests: String = tests.split_whitespace().map(|n| format!("#[test]\nfn {n}() {{}}\n")).collect();
        std::fs::write(t.path().join("crates/a/src/lib.rs"), tests).unwrap();
        Spec(t)
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_delphi")).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").arg("spec").args(args).arg("--release-dir").arg(self.0.path()).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned(), o.status.code().unwrap())
    }

    fn source(&self) -> String {
        format!("source: {}\n", self.0.path().join("spec/CORE.md").display())
    }

    fn passes(&self) -> String {
        let (out, code) = self.run(&["compile"]);
        assert_eq!(code, 0, "{out}");
        out
    }

    fn refused(&self, words: &str) {
        let (out, code) = self.run(&["compile"]);
        assert!(code == 1 && out.contains("GOV-5 failed: ") && out.contains(words), "`{words}`, exit {code}: {out}");
    }
}

#[test]
fn gov_5_spec_show_prints_a_rule_whole_and_a_heading_ends_it() {
    let rule = "**PART-1 (v0) One.** A gate.\n\n- first\n- second\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\nA last paragraph. (not built)";
    let s = Spec::new(&format!("# Core\n\n## 1. Parts (PART)\n\n{rule}\n\n### More\n\nNo part of it.\n\n**PART-2 (v0)** Next. Again. (not built)\n"), "");
    assert_eq!(s.run(&["show", "PART-1"]), (format!("{}{rule}\n", s.source()), 0));
    s.passes();
}

#[test]
fn gov_5_a_mark_is_read_in_either_place_refused_in_both_and_is_none_inside_a_sentence() {
    let spec = |one: &str, last: &str| Spec::new(&format!("## 1. Parts (PART)\n\n**PART-1 (v0) One.** A gate.{one}\n- a list{last}\n"), "");
    for mark in [" (not built)", " (in build)", " (guidance)"] {
        spec(mark, "").passes();
        spec("", mark).passes();
        spec(mark, mark).refused("PART-1 has more than one mark");
    }
    spec(" (guidance)", " (not built)").refused("PART-1 has more than one mark");
    spec("", " (in build) (guidance)").refused("PART-1 has more than one mark");
    spec(" It ends \"(not built)\" until then.", "").refused("PART-1 is named by no test");
}

#[test]
fn gov_5_a_fenced_block_neither_ends_a_rule_nor_starts_one() {
    let rule = "**PART-1 (v0) One.** So:\n\n````md\n```\n# No heading\n**PART-9 (v0) No rule.** Words.\n```\n````\n\nAfter it. (not built)";
    let s = Spec::new(&format!("## 1. Parts (PART)\n\n{rule}\n"), "");
    assert_eq!(s.run(&["show", "PART-1"]).0, format!("{}{rule}\n", s.source()));
    assert_eq!(s.run(&["show", "PART-9"]).1, 2);
}

#[test]
fn gov_5_a_rule_that_names_a_retired_rule_is_refused_with_both_ids() {
    let s = |words: &str| Spec::new(&format!("## 1. Parts (PART)\n\n**PART-1 (v0) One.** As {words} says. (not built)\n"), "");
    s("PART-7").refused("PART-1 names PART-7, which the spec does not hold");
    for other in ["PART-1", "UTF-8", "SUBPART-7", "PART-7th"] {
        s(other).passes();
    }
}

#[test]
fn gov_5_a_test_that_names_guidance_is_refused_and_guidance_asks_for_none() {
    let rules = "## 1. Parts (PART)\n\n**PART-1 (v0) One.** A gate.\n\n**PART-2 (v0) Two.** Be kind. (guidance)\n\n**PART-3 (v0) Three.** A bell. (not built)\n\n**PART-4 (v0) Four.** A lamp. (in build)\n";
    let out = Spec::new(rules, "part_1_opens").passes();
    for words in ["built (a test names them): 1\n", "not built: 2\n", "in build, counted above too: 1\n", "guidance, which no test can show: 1\n", "no test names: PART-3, PART-4\n"] {
        assert!(out.contains(words), "`{words}`: {out}");
    }
    let s = Spec::new(rules, "part_1_opens part_2_is_kind");
    s.refused("the test `part_2_is_kind` names PART-2, which is marked (guidance)");
    let (out, _) = s.run(&["show", "PART"]);
    assert!(out.contains("PART-2 (v0) Two. [guidance]") && out.contains("PART-1 (v0) One. [built]") && out.contains("PART-4 (v0) Four. [in build]"), "{out}");
}

#[test]
fn gov_10_the_map_holds_each_rule_with_state_mark_and_a_summary_in_its_own_words() {
    let s = Spec::new("## 1. Parts (PART)\n\n**PART-1 (v0) One.** A gate.\n\n**PART-2 (v1)** A lamp burns. It is red. (in build)\n", "part_1_opens");
    s.passes();
    let text = std::fs::read_to_string(s.0.path().join(".cache/spec-map.json")).unwrap();
    let map: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(map["source_sha256"].as_str().map(str::len), Some(64));
    let rules = &map["chapters"][0]["rules"];
    let of = |n: usize, key: &str| rules[n][key].as_str().map(str::to_string);
    assert_eq!((of(0, "id"), of(0, "summary"), of(0, "state"), of(0, "mark")), (Some("PART-1".into()), Some("One.".into()), Some("built".into()), None));
    assert_eq!((of(1, "version"), of(1, "title"), of(1, "summary"), of(1, "state"), of(1, "mark")), (Some("v1".into()), Some("".into()), Some("A lamp burns.".into()), Some("not built".into()), Some("in build".into())));
    assert!(rules[0]["line"] == 3 && rules[0]["tests"][0] == "part_1_opens");
}

#[test]
fn gov_19_a_rule_that_names_a_host_is_noted_with_its_words_and_changes_nothing() {
    let spec = |words: &str| Spec::new(&format!("## 1. Hosts (HOST)\n\n**HOST-1 (v0) Three hosts:** Claude Code, Copilot CLI and Antigravity. (not built)\n\n**HOST-2 (v0) Two.** {words} (not built)\n"), "");
    let plain = spec("Every host does it, claudette and copilots too.").passes();
    assert!(!plain.contains("GOV-19"), "{plain}");
    let last = |out: &str| out.lines().filter(|l| l.starts_with("verdict: ")).map(String::from).collect::<Vec<_>>();
    for (words, around) in [
        ("One two three four five six CLAUDE CODE seven eight nine ten eleven.", "\"three four five six CLAUDE CODE seven eight nine\""),
        ("It stands in `~/.gemini/antigravity-cli/x`.", "`~/.gemini/antigravity-cli/x`"),
        ("It stands in `~/.config/agy/x`.", "`~/.config/agy/x`"),
        ("It asks Copilot first.", "It asks Copilot first."),
    ] {
        let out = spec(words).passes();
        let noted: Vec<&str> = out.lines().filter(|l| l.contains(" GOV-19 noted: ")).collect();
        assert!(noted.len() == 1 && noted[0].contains("HOST-2 holds") && noted[0].contains(around) && noted[0].ends_with("Fine only if this rule is about that host alone."), "{words}: {out}");
        assert_eq!(last(&out), last(&plain));
    }
}

/// The project a command runs in comes before the release its settings name; `--release-dir` names another, and the output says which.
#[test]
fn gov_5_gov_10_the_spec_read_is_the_one_of_the_project_and_its_file_is_named() {
    let rule = |words: &str| format!("## 1. Parts (PART)\n\n**PART-1 (v0) One.** {words} (not built)\n");
    let (project, release) = (Spec::new(&rule("New words.\n\nMore."), ""), Spec::new(&rule("Old words."), ""));
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("config.toml"), format!("release-dir = {:?}\n", release.0.path())).unwrap();
    let deep = project.0.path().join("crates/a");
    let run = |dir: &std::path::Path, args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_delphi")).current_dir(dir).env("HOME", t.path()).env("DELPHI_NEXT_HOME", t.path()).arg("spec").args(args).output().unwrap();
        assert!(o.status.success(), "{args:?}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let real = |s: &Spec| format!("source: {}\n", s.0.path().canonicalize().unwrap().join("spec/CORE.md").display());
    let out = run(&deep, &["show", "PART-1"]);
    assert!(out.starts_with(&real(&project)) && out.contains("New words.\n\nMore. (not built)\n") && !out.contains("Old"), "{out}");
    assert!(run(&deep, &["show", "PART"]).starts_with(&real(&project)));
    assert!(run(&deep, &["compile"]).starts_with(&real(&project)));
    assert!(project.0.path().join(".cache/spec-map.json").is_file() && !release.0.path().join(".cache").exists(), "the map belongs to the spec that was read");
    let other = release.0.path().to_str().unwrap();
    assert!(run(&deep, &["show", "PART-1", "--release-dir", other]).contains("Old words."));
    let out = run(t.path(), &["show", "PART-1"]);
    assert!(out.lines().next().unwrap().ends_with("/spec/CORE.md (the release's: this project has no spec of its own)") && out.contains("Old words."), "{out}");
}

/// The walk upward ends at the top of the repository and at the folder of a project; a rule that is not there is said with the file.
#[test]
fn gov_10_a_missing_rule_names_the_spec_and_a_project_without_one_does_not_take_its_parents() {
    let rule = |words: &str| format!("## 1. Parts (PART)\n\n**PART-1 (v0) One.** {words} (not built)\n");
    let (outer, release) = (Spec::new(&rule("The parent's."), ""), Spec::new(&rule("The release's."), ""));
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("config.toml"), format!("release-dir = {:?}\n", release.0.path())).unwrap();
    let run = |dir: &std::path::Path, args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_delphi")).current_dir(dir).env("HOME", t.path()).env("DELPHI_NEXT_HOME", t.path()).arg("spec").args(args).output().unwrap();
        (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap())
    };
    for (inner, edge) in [("repository", ".git"), ("project", ".delphi-project")] {
        let dir = outer.0.path().join(inner).join("deep");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(run(&dir, &["show", "PART-1"]).0.contains("The parent's."), "with no edge the walk goes on");
        std::fs::write(dir.parent().unwrap().join(edge), "").unwrap();
        let (out, _) = run(&dir, &["show", "PART-1"]);
        assert!(out.contains("The release's.") && out.contains("(the release's: this project has no spec of its own)"), "{edge}: {out}");
    }
    let file = outer.0.path().canonicalize().unwrap().join("spec/CORE.md");
    for (want, what) in [("GOV-6", "no rule GOV-6 in "), ("GOV", "no chapter or prefix GOV in ")] {
        let (out, code) = run(outer.0.path(), &["show", want]);
        assert!(code == 2 && out.contains(&format!("{what}{}", file.display())) && out.contains("--release-dir"), "{out}");
    }
}

#[test]
fn gov_10_a_prefix_that_no_chapter_bears_lists_its_rules_from_every_chapter() {
    let s = Spec::new("## 1. One\n\n**PART-1 (v0) One.** A. (not built)\n\n**ROAD-1 (v0) Way.** B. (not built)\n\n## 2. Two\n\n**PART-2 (v0) Two.** C. (not built)\n", "");
    let (out, code) = s.run(&["show", "part"]);
    assert!(code == 0 && out.contains("1. One\n  PART-1 (v0) One. [not built]\n2. Two\n  PART-2 (v0) Two. [not built]\n") && !out.contains("ROAD"), "{out}");
    assert_eq!(s.run(&["show", "GATE"]).1, 2);
}

#[test]
fn gov_5_chk_17_tests_in_finds_commented_multiline_and_qualified_tests() {
    let attr = "#[test]";
    let code = format!(
        "{attr}\n// comment between attribute and fn\nfn part_1_commented() {{}}\n\n\
         {attr}\n\nfn part_2_blank_line() {{}}\n\n\
         {attr}\n#[should_panic(\n    expected = \"boom [x]\"\n)]\nfn part_3_multiline_attr() {{}}\n\n\
         {attr}\npub fn part_4_pub_fn() {{}}\n\n\
         {attr}\nasync fn part_5_async_fn() {{}}\n\n\
         {attr}\npub(crate) unsafe fn part_6_pub_crate_unsafe() {{}}\n\n\
         #[ignore]\n// skipped on purpose\n{attr}\nfn part_7_ignored() {{}}\n\n\
         fn not_a_test_helper() {{}}\n"
    );
    let found = delphi_next::spec::tests_in(&code);
    let names: Vec<(&str, bool)> = found.iter().map(|t| (t.name.as_str(), t.ignored)).collect();
    assert_eq!(
        names,
        vec![
            ("part_1_commented", false),
            ("part_2_blank_line", false),
            ("part_3_multiline_attr", false),
            ("part_4_pub_fn", false),
            ("part_5_async_fn", false),
            ("part_6_pub_crate_unsafe", false),
            ("part_7_ignored", true),
        ]
    );

    // End-to-end via `spec compile`: all 5 non-ignored tests satisfy their rules.
    let s = Spec::new(
        "## 1. Parts (PART)\n\n**PART-1 (v0) One.** A.\n\n**PART-2 (v0) Two.** B.\n\n**PART-3 (v0) Three.** C.\n\n**PART-4 (v0) Four.** D.\n\n**PART-5 (v0) Five.** E.\n\n**PART-6 (v0) Six.** F.\n\n**PART-7 (v0) Seven.** G. (not built)\n",
        "",
    );
    std::fs::write(s.0.path().join("crates/a/src/lib.rs"), &code).unwrap();
    s.passes();
}

#[test]
fn gov_5_chk_17_one_odd_attribute_does_not_hide_tests_below_it() {
    let t = concat!("#[", "test]");
    for odd in [
        format!("{t}\n#[ignore = \"needs a network \\\n  and time\"]\nfn one() {{}}\n"),
        "#[case('[')]\nfn one() {}\n".into(),
        "const T: &str = r#\"\n#[link\n\"#;\n".into(),
    ] {
        let found: Vec<String> = delphi_next::spec::tests_in(&format!("{odd}{t}\nfn two() {{}}\n{t}\nfn three() {{}}\n"))
            .into_iter()
            .filter(|t| !t.ignored)
            .map(|t| t.name)
            .collect();
        assert_eq!(found, ["two", "three"], "{odd}");
    }
}

#[test]
fn gov_5_chk_17_tests_in_matches_main_table() {
    let t = concat!("#[", "test]");
    let cases: [(&str, String, Vec<&str>); 9] = [
        ("plain test", format!("{t}\nfn a() {{}}\n"), vec!["a"]),
        ("ignored after test", format!("{t}\n#[ignore]\nfn a() {{}}\n"), vec![]),
        ("ignored before test", format!("#[ignore = \"slow\"]\n{t}\nfn a() {{}}\n"), vec![]),
        ("cfg unix", format!("{t}\n#[cfg(unix)]\nfn a() {{}}\n"), vec!["a"]),
        ("cfg_attr ignore", format!("{t}\n#[cfg_attr(unix, ignore)]\nfn a() {{}}\n"), vec![]),
        ("ignored helper before test", format!("#[ignore]\nfn helper() {{}}\n{t}\nfn a() {{}}\n"), vec!["a"]),
        ("multiline string ignore", format!("{t}\n#[ignore = \"needs a network \\\n  and time\"]\nfn one() {{}}\n{t}\nfn two() {{}}\n"), vec!["two"]),
        ("char bracket attr", format!("#[case('[')]\nfn one() {{}}\n{t}\nfn two() {{}}\n"), vec!["two"]),
        ("raw string attr-like line", format!("const T: &str = r#\"\n#[link\n\"#;\n{t}\nfn two() {{}}\n"), vec!["two"]),
    ];
    for (label, code, want) in cases {
        let found: Vec<String> = delphi_next::spec::tests_in(&code).into_iter().filter(|x| !x.ignored).map(|x| x.name).collect();
        assert_eq!(found, want, "{label}");
    }
}
