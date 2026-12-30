//! SHARE-7, the one check itself: what it refuses, what it shows, and that a refusal comes before anyone is asked.

use delphi_guard::share_check::{read_tree, Approval, Files, Review, TerminalApproval};
use std::path::Path;

fn files(rows: &[(&str, &str)]) -> Files {
    rows.iter().map(|(path, text)| (path.to_string(), text.as_bytes().to_vec())).collect()
}

/// Run the check on a settings file that restricts `harbour`. The preview is `Some` when someone was asked.
fn check(action: &str, destination: &str, files: &Files) -> (Result<(), String>, Option<String>) {
    let t = tempfile::tempdir().unwrap();
    let config = t.path().join("config.toml");
    std::fs::write(&config, "[projects.harbour]\nshare = false\n").unwrap();
    let mut shown = None;
    let mut yes = |preview: &str| {
        shown = Some(preview.to_string());
        Ok(())
    };
    let out = Review { config: &config, projects: &["open"], approval: &mut yes }.check(action, destination, files);
    (out, shown)
}

#[test]
fn share_7_local_only_folders_are_refused_in_any_case_and_with_either_separator() {
    for path in [
        "lessons/a.md",
        "Lessons/a.md",
        "x/.LOCAL/layers.toml",
        ".Captures/a.txt",
        ".cache/i.json",
        "x\\lessons\\a.md",
        "decisions.md",
        "DECISIONS.md",
        "projects/a/decisions.md",
        "x\\decisions.md",
    ] {
        let (out, shown) = check("Publish", "/out", &files(&[(path, "text")]));
        assert!(out.unwrap_err().contains("local-only") && shown.is_none(), "{path}");
    }
    assert!(check("Publish", "/out", &files(&[("pages/lessons.md", "text")])).0.is_ok());
}

#[test]
fn share_7_a_record_that_names_a_restricted_project_is_refused_however_it_is_written() {
    for front in [
        "---\nproject: harbour\n---\n",
        "---\nproject: harbour # internal\n---\n",
        "---\nproject: \"harbour\" # internal\n---\n",
        "---\nproject: 'harbour'\t# internal\n---\n",
        "\u{feff}---\nproject: harbour\n---\n",
        "--- \r\n\"project\": harbour \r\n--- \r\n",
        "---\nproject: [open, \"harbour\"]\n---\n",
    ] {
        let (out, shown) = check("Publish", "/out", &files(&[("a.md", front)]));
        assert!(out.unwrap_err().contains("does not allow sharing") && shown.is_none(), "{front:?}");
    }
    for fine in ["---\nproject: open # not harbour\n---\n", "---\nproject: harbour#2\n---\n", "project: harbour\n", "---\ntitle: x\n---\nproject: harbour\n"] {
        assert!(check("Publish", "/out", &files(&[("a.md", fine)])).0.is_ok(), "{fine:?}");
    }
}

#[test]
fn share_7_a_block_list_of_projects_is_read_and_a_project_field_that_names_nothing_readable_is_refused() {
    for front in [
        "---\nproject:\n- harbour\n---\n",
        "---\nproject:\n  - open\n  - \"harbour\" # internal\n---\n",
        "---\nproject: # who\n\n  # a comment\n  - 'harbour'\ntitle: x\n---\n",
        "---\r\nproject:\r\n- harbour\r\n---\r\n",
    ] {
        let (out, shown) = check("Publish", "/out", &files(&[("a.md", front)]));
        assert!(out.as_ref().is_err_and(|e| e.contains("does not allow sharing")) && shown.is_none(), "{front:?}: {out:?}");
    }
    for front in [
        "---\nproject:\n---\n",
        "---\nproject: \"\"\n---\n",
        "---\nproject: []\n---\n",
        "---\nproject: ~\n---\n",
        "---\nproject:\n  harbour\n---\n",
        "---\nproject:\n  name: harbour\n---\n",
        "---\nproject:\n- open\n-\n---\n",
        "---\nproject: [open,\n  harbour]\n---\n",
        "---\nproject: |\n  harbour\n---\n",
        "---\nproject: &p harbour\n---\n",
        "---\nproject: \"har\\x62our\"\n---\n",
        "---\nproject: \"harbour\n---\n",
    ] {
        let (out, shown) = check("Publish", "/out", &files(&[("a.md", front)]));
        assert!(out.as_ref().is_err_and(|e| e.contains("a.md") && e.contains("`project`")) && shown.is_none(), "{front:?}: {out:?}");
    }
    for fine in ["---\nproject:\n- open\n- other # harbour\n---\n- harbour\n", "---\nproject: [open, other]\n---\n", "---\ntitle: x\ntopics:\n- harbour\n---\n", "---\nproject: 'it''s open'\n---\n"] {
        let (out, _) = check("Publish", "/out", &files(&[("a.md", fine)]));
        assert!(out.is_ok(), "{fine:?}: {out:?}");
    }
}

#[test]
fn share_7_a_destination_with_user_information_or_a_credential_key_is_refused_without_printing_it() {
    for url in [
        "https://glpat-abc123def456@git.example.com/team/repo.git refs/heads/main",
        "https://user:hunter2@git.example.com/r.git",
        "ssh://someone:hunter2@git.example.com/r.git",
        "ssh://a%3Ahunter2@git.example.com/r.git",
        "ssh://git@one.example/r https://glpat-abc123def456@git.example.com/r",
        "https://git.example.com/r?X-Amz-Signature=hunter2",
        "https://git.example.com/r?apikey=hunter2",
        "https://git.example.com/r?a=1&auth=hunter2",
        "https://git.example.com/r?AWSAccessKeyId=hunter2",
        "https://git.example.com/r?%61uth=hunter2",
        "https://git.example.com/r#access_token=hunter2",
    ] {
        let (out, shown) = check("Publish", url, &files(&[("a.md", "x")]));
        let e = out.unwrap_err();
        assert!(e.contains("likely credentials in destination") && !e.contains("hunter2") && !e.contains("glpat") && shown.is_none(), "{url}: {e}");
    }
    for fine in ["ssh://git@git.example.com/team/repo.git refs/heads/main", "git@git.example.com:team/repo.git refs/heads/main", "https://git.example.com/@team/r?design=1 refs/heads/main", "/tmp/out"] {
        assert!(check("Publish", fine, &files(&[("a.md", "x")])).0.is_ok(), "{fine}");
    }
}

#[test]
fn share_7_likely_credentials_are_flagged_and_never_printed() {
    for text in ["passphrase: hunter2", "pwd=hunter2", "credentials = hunter2", "private_key: hunter2", "Authorization: hunter2", "client_secret=hunter2"] {
        let (out, shown) = check("Publish", "/out", &files(&[("a.md", text)]));
        let shown = shown.unwrap();
        assert!(out.is_ok() && shown.contains("WARNING: likely credentials") && !shown.contains("hunter2"), "{text}: {shown}");
    }
    let (_, shown) = check("Publish", "/out", &files(&[(".delphi-bundle/sig.json", "{\"signature\": \"abc\"}")]));
    assert!(!shown.unwrap().contains("WARNING"), "a signature file is in every signed bundle");
    let (out, shown) = check("Publish", "/out", &files(&[("app/.ENV", "x")]));
    assert!(out.unwrap_err().contains("secret list") && shown.is_none());
}

#[test]
fn share_7_the_preview_shows_control_and_bidirectional_characters_as_escapes() {
    let (out, shown) = check("Publish\nrow \u{202e}txt.exe \u{2066}\u{61c}\u{1b}[2J", "/out/\u{202e}x", &files(&[("a\u{202e}.md", "x")]));
    let shown = shown.unwrap();
    assert!(out.is_ok() && shown.contains("Publish\nrow \\u{202e}txt.exe"), "{shown}");
    assert!(!shown.contains(['\u{202e}', '\u{2066}', '\u{61c}', '\u{1b}']), "{shown:?}");
}

#[test]
fn share_7_settings_that_do_not_parse_or_change_after_the_preview_stop_the_share() {
    let t = tempfile::tempdir().unwrap();
    let config = t.path().join("config.toml");
    let tree = files(&[("a.md", "x")]);
    let mut change = |_: &str| std::fs::write(&config, "[projects.open]\nshare = false\n").map_err(|e| e.to_string());
    assert!(Review { config: &config, projects: &["open"], approval: &mut change }.check("Publish", "/out", &tree).unwrap_err().contains("changed after the preview"));
    std::fs::write(&config, "[projects\n").unwrap();
    let mut never = |_: &str| -> Result<(), String> { panic!("asked before the settings were read") };
    assert!(Review { config: &config, projects: &["open"], approval: &mut never }.check("Publish", "/out", &tree).is_err());
}

#[test]
fn share_7_with_no_terminal_the_answer_is_no() {
    use std::io::IsTerminal;
    // Under `cargo test` run by hand both streams can be a terminal, and the check would wait for a person.
    if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
        assert!(TerminalApproval.approve("preview").unwrap_err().contains("terminal"));
    }
}

#[cfg(unix)]
#[test]
fn share_7_a_tree_with_a_symbolic_link_is_not_read() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("a.md"), "x").unwrap();
    assert_eq!(read_tree(t.path()).unwrap().len(), 1);
    std::os::unix::fs::symlink(Path::new("/etc/hosts"), t.path().join("link")).unwrap();
    assert!(read_tree(t.path()).unwrap_err().contains("not a regular file"));
}

#[test]
fn share_7_chk_23_only_the_word_itself_is_an_override() {
    use delphi_guard::share_check::overriding;
    for (typed, reason) in [("override: due today, really: yes\n", "due today, really: yes"), ("Override:x", "x"), ("  override \n", ""), ("override:   ", "")] {
        assert_eq!(overriding(typed).as_deref(), Some(reason), "{typed:?}");
    }
    for typed in ["", "yes", "yes 1a2b3c4d", "override due today", "overriding: x", "why: override"] {
        assert_eq!(overriding(typed), None, "{typed:?}");
    }
    // What can only take a yes takes no override.
    struct Yes;
    impl Approval for Yes {
        fn approve(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }
    assert!(Yes.override_as("?").is_err());
}
