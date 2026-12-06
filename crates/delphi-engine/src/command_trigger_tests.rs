use super::*;

fn words(line: &str) -> Vec<Vec<String>> {
    simple_commands(line).iter().map(|w| first_words(w)).collect()
}

/// The first `n` words of each simple command, joined, for short assertions.
fn heads(line: &str, n: usize) -> Vec<String> {
    words(line).iter().map(|w| w.iter().take(n).cloned().collect::<Vec<_>>().join(" ")).collect()
}

/// Does the trigger `trigger` (its words, one space apart) match `line`?
fn hit(trigger: &str, line: &str) -> bool {
    let tw: Vec<String> = trigger.split(' ').map(String::from).collect();
    candidates(line).iter().any(|w| matches(&tw, w))
}

// Spec 106 A7-AC2: the first words of each simple command, after the closed list of normalisations.
#[test]
fn first_words_of_each_simple_command() {
    assert_eq!(heads("cd x && git commit -m \"a && delphi merge\"", 2), ["cd x", "git commit"]);
    assert_eq!(heads("FOO=1 nice -n 10 /usr/bin/git commit", 2), ["git commit"]);
    assert_eq!(heads("cargo run -q --locked -p delphi -- merge 12", 2), ["delphi merge"]);
    assert_eq!(heads("git -C dir commit", 2), ["git commit"]);
    assert_eq!(heads("git -C '/a b' -C c commit -q", 2), ["git commit"], "every leading -C pair, a quoted dir is one word");
    // Every separator of §15.3 item 2, and quotes and backslashes honoured.
    assert_eq!(heads("a; b || c | d\ne && f", 1), ["a", "b", "c", "d", "e", "f"]);
    assert_eq!(heads("git 'commit' \"-m\" x\\ y", 4), ["git commit -m x y"]);
    assert_eq!(heads("echo 'a; git commit' ; echo \"b | gh pr create\"", 3), ["echo a; git commit", "echo b | gh pr create"]);
    // The wrappers of the closed list, alone or together; others are left literal.
    for line in ["env A=1 git commit", "time git commit", "command git commit", "nohup git commit", "nice git commit", "nice -n10 git commit", "env nice -n 5 nohup /opt/homebrew/bin/git commit"] {
        assert_eq!(heads(line, 2), ["git commit"], "{line}");
    }
    assert_eq!(heads("sudo git commit", 2), ["sudo git"], "sudo is not a wrapper of the list");
    assert_eq!(heads("gh -R o/r pr create", 2), ["gh -R"], "only git -C is normalised (OD-A7-3)");
    // `cargo run [its options] -p delphi --` reads as `delphi`; another package does not.
    assert_eq!(heads("CARGO_INCREMENTAL=0 cargo run -q -p delphi -- forge finish --body", 3), ["delphi forge finish"]);
    assert_eq!(heads("cargo run --package=delphi -- merge 9", 2), ["delphi merge"]);
    assert_eq!(heads("cargo run -q -p other -- merge 9", 2), ["cargo run"]);
    assert_eq!(heads("cargo run -q -p delphi", 3), ["cargo run -q"], "no `--`: no delphi command");
    // Command lines from this repository's own sessions (§15.11 item 3).
    let real = [
        ("cd /work/x/delphi/.claude/worktrees/a && git add -A && git commit -q -F /tmp/msg.txt", vec!["cd /work/x/delphi/.claude/worktrees/a", "git add", "git commit"]),
        ("export PATH=$HOME/.cargo/bin:$PATH && nice -n 10 cargo test -q -p delphi-engine --lib 2>&1 | tail -15", vec!["export PATH=$HOME/.cargo/bin:$PATH", "cargo test", "tail -15"]),
        ("gh pr checks 1007 --watch=false; gh run view 123 --log-failed | head", vec!["gh pr", "gh run", "head"]),
        ("git fetch -q origin && git merge origin/main", vec!["git fetch", "git merge"]),
    ];
    for (line, want) in real {
        assert_eq!(heads(line, 2), want, "{line}");
    }
    assert!(hit("git commit", "cd x && git commit -m \"a && delphi merge\"") && !hit("delphi merge", "cd x && git commit -m \"a && delphi merge\""));
    assert!(hit("delphi forge finish", "cargo run -q --locked -p delphi -- forge finish --body"));
    assert!(hit("gh pr create", "gh pr create --title t --body-file - <<'EOF'\nbody\nEOF"));
}

// Spec 106 A7-AC3: text is never a command. A heredoc body, a part starting with `$(` or a backtick, an unbalanced quote and a line
// over 16 KiB match nothing; a trigger never matches a word past its own length.
#[test]
fn text_is_never_a_command() {
    // A heredoc body is text, whatever it holds, quoted delimiter or not, `<<-` with tabs; the line after its end is a command again.
    let heredoc = "cat > /tmp/m <<'EOF'\ndelphi merge 12\ngit push --force\nEOF\ngit status";
    assert_eq!(heads(heredoc, 3), ["cat > /tmp/m", "git status"]);
    assert!(!hit("delphi merge", heredoc));
    assert_eq!(heads("cat <<-END\n\tdelphi merge\n\tEND\ngh pr view", 2), ["cat", "gh pr"]);
    assert!(!hit("delphi merge", "cat <<X\ndelphi merge 1\n"), "a body that never ends is text to the end");
    // The repository's own commit form: a heredoc inside a substitution inside double quotes.
    let commit = "git commit -q -F - <<'EOF'\nfix: x\n\ndelphi merge 4 && gh pr create\nEOF";
    assert_eq!(heads(commit, 2), ["git commit"]);
    let subst = "git commit -m \"$(cat <<'EOF'\nIt's \"quoted\" (and) here; delphi merge 9\nEOF\n)\" && gh pr view";
    assert_eq!(heads(subst, 2), ["git commit", "gh pr"]);
    assert!(!hit("delphi merge", subst));
    // A part that starts with a substitution, a backtick, `(` or `{` matches nothing; the parts around it still do.
    for line in ["$(echo git) commit", "`which git` commit", "(git commit)", "{ git commit; }", "$(git commit)", "echo $(git commit -m x)"] {
        assert!(!hit("git commit", line), "{line}");
    }
    assert!(hit("gh pr create", "$(true) ; gh pr create"));
    assert!(!hit("git commit", "git $(echo commit)") && !hit("git commit", "git `echo commit`"), "a substituted word is not the word");
    // An unbalanced quote: the part with it, and everything after, matches nothing.
    assert!(!hit("git commit", "git commit -m 'unclosed") && !hit("gh pr create", "echo \"open ; gh pr create"));
    assert!(hit("git add", "git add x && git commit -m 'unclosed"), "the parts before it still count");
    assert!(!hit("git commit", "git commit -m \"$(echo x"), "an unbalanced substitution likewise");
    // A line over 16 KiB matches nothing; at the limit it does.
    let pad = |n: usize| format!("git commit -m {}", "a".repeat(n));
    assert!(hit("git commit", &pad(MAX_LINE - 14)) && !hit("git commit", &pad(MAX_LINE)));
    // Never a word past the trigger's length; equal, not similar; case-sensitive.
    assert!(hit("git commit", "git commit --amend delphi merge"));
    assert!(!hit("delphi merge", "git commit --amend delphi merge"));
    for line in ["git commits", "git Commit", "Git commit", "git", "gitcommit", "git-commit", "git commit-tree"] {
        assert!(!hit("git commit", line), "{line}");
    }
    assert!(!hit("delphi merge", "echo delphi merge"), "a program off the list is never a candidate");
    assert!(candidates("ls -la; echo hi | grep x").is_empty(), "the fast path: no program on the list");
    assert!(!hit("git commit", "# git commit\nls") && hit("git commit", "ls # x\ngit commit"), "a comment is not a command");
}

// Spec 106 A7-AC7: with nothing matched the work is the tokenizer alone, well inside 100 ms; a long real line is cut quickly too.
#[test]
fn the_hook_stays_inside_its_budget() {
    let line = format!("cd /tmp && FOO=1 nice -n 10 cargo test -q --workspace 2>&1 | tail -40; {}", "echo 'a b' \"c d\" && ".repeat(300));
    let start = std::time::Instant::now();
    for _ in 0..10 {
        assert!(candidates(&line).iter().all(|w| w[0] == "cargo"));
    }
    let each = start.elapsed() / 10;
    assert!(each < std::time::Duration::from_millis(100), "{each:?} for a {} byte line", line.len());
    let big = "x".repeat(MAX_LINE + 1);
    let start = std::time::Instant::now();
    assert!(candidates(&big).is_empty());
    assert!(start.elapsed() < std::time::Duration::from_millis(5), "an over-long line is refused before it is read");
}
