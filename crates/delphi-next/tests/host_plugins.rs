use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn workers(host: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(root().join("plugins").join(host).join("agents")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|e| e.to_str()) == Some("md")).collect();
    files.sort();
    files
}

#[test]
fn host_1_host_10_each_new_host_has_twelve_workers_with_an_explicit_tool_list() {
    for host in ["copilot", "antigravity"] {
        let files = workers(host);
        assert_eq!(files.len(), 12, "{host}: {files:?}");
        for path in files {
            let text = fs::read_to_string(&path).unwrap();
            assert!(text.lines().any(|line| line.starts_with("tools: [")), "{} has no explicit tools list", path.display());
        }
    }
}

#[test]
fn role_7_the_assistant_alone_is_pinned_to_a_small_model_and_a_narrow_scope_on_every_host() {
    for (host, small) in [("claude-code", "model: haiku"), ("copilot", "model: [claude-haiku-5.5, claude-haiku-4.5]"), ("antigravity", "model: flash")] {
        for path in workers(host) {
            let text = fs::read_to_string(&path).unwrap();
            let head = text.split("---").nth(1).unwrap();
            let model = head.lines().find(|l| l.starts_with("model:"));
            let assistant = path.file_stem().unwrap() == "assistant";
            assert_eq!(model, assistant.then_some(small), "{}", path.display());
            if assistant {
                let tools = head.lines().find(|l| l.starts_with("tools:")).unwrap_or_else(|| panic!("{host}: no tool list"));
                for wide in ["bash", "edit", "write", "command", "task", "agent", "ask", "capture"] {
                    assert!(!tools.to_lowercase().contains(wide), "{host}: the assistant gets `{wide}`: {tools}");
                }
            }
        }
    }
}

#[test]
fn host_3_host_5_host_7_no_plugin_installs_a_read_or_send_guard() {
    for host in ["claude-code", "copilot", "antigravity"] {
        let dir = root().join("plugins").join(host);
        let hooks = dir.join(if host == "antigravity" { "hooks.json" } else { "hooks/hooks.json" });
        let json: serde_json::Value = serde_json::from_slice(&fs::read(hooks).unwrap()).unwrap();
        let text = json.to_string();
        assert!(!dir.join("hooks/guard.sh").exists() && !text.contains("guard.sh") && !text.contains("delphi guard"));
        assert!(text.contains("delphi message hook inbox-guard"));
    }
}

#[test]
fn host_3_the_rule_names_every_kind_of_hook_the_plugins_wire() {
    let mut wired = std::collections::BTreeSet::new();
    for file in ["claude-code/hooks/hooks.json", "copilot/hooks/hooks.json", "antigravity/hooks.json"] {
        let text = fs::read_to_string(root().join("plugins").join(file)).unwrap();
        wired.extend(text.split("\"delphi ").skip(1).filter_map(|c| c.split(' ').next()).map(String::from));
    }
    assert_eq!(wired.into_iter().collect::<Vec<_>>(), ["capture", "message", "skill", "status"]);
    let text = fs::read_to_string(root().join("spec/CORE.md")).unwrap();
    let rule = text.lines().find(|l| l.contains("**HOST-3 ")).unwrap();
    for kind in ["`capture`", "`message`", "`skill`", "`status`", "inbox guard"] {
        assert!(rule.contains(kind), "HOST-3 does not name {kind}: {rule}");
    }
}

#[test]
fn host_3_host_5_no_hook_file_holds_stop_hook() {
    for file in ["claude-code/hooks/hooks.json", "copilot/hooks/hooks.json", "antigravity/hooks.json"] {
        let text = fs::read_to_string(root().join("plugins").join(file)).unwrap();
        assert!(!text.contains("--hook stop"), "{file} still wires --hook stop");
        assert!(!text.contains("\"Stop\"") && !text.contains("\"agentStop\""), "{file} still wires a stop event");
    }
}

#[test]
fn host_3_host_10_host_15_native_hooks_are_not_double_wired_and_include_session_start() {
    let copilot = fs::read_to_string(root().join("plugins/copilot/hooks/hooks.json")).unwrap();
    assert!(copilot.contains("\"preToolUse\"") && copilot.contains("\"postToolUse\""));
    assert!(copilot.contains("\"sessionStart\"") && copilot.contains("\"sessionEnd\""));
    assert!(copilot.contains("status --hook session-start --host copilot"));
    assert!(!copilot.contains("\"agentStop\""));
    assert!(!copilot.contains("\"PreToolUse\"") && !copilot.contains("\"SessionStart\""));

    // A long turn hears of a message after any of these, research included.
    let claude: serde_json::Value = serde_json::from_str(&fs::read_to_string(root().join("plugins/claude-code/hooks/hooks.json")).unwrap()).unwrap();
    let notice = claude["hooks"]["PostToolUse"].as_array().unwrap().iter().find(|g| g["hooks"][0]["command"] == "delphi message hook messages --host claude-code").unwrap();
    assert_eq!(notice["matcher"], "Bash|Edit|Write|Agent|WebFetch|WebSearch");

    let agy = fs::read_to_string(root().join("plugins/antigravity/hooks.json")).unwrap();
    assert!(agy.contains("\"PreToolUse\"") && agy.contains("\"PostToolUse\""));
    assert!(agy.contains("\"SessionStart\""));
    assert!(agy.contains("status --hook session-start --host antigravity"));
    assert!(!agy.contains("\"Stop\""));
    assert!(!agy.contains("\"sessionStart\"") && !agy.contains("\"agentStop\""));
    // agy runs a tool hook only from inside a matcher group; a bare handler there is ignored without a word.
    let agy: serde_json::Value = serde_json::from_str(&agy).unwrap();
    for event in ["PreToolUse", "PostToolUse"] {
        for group in agy["delphi"][event].as_array().unwrap() {
            assert!(group["matcher"].is_string() && group["hooks"].as_array().is_some_and(|h| !h.is_empty()), "{event}: {group}");
        }
    }
}

#[test]
fn host_2_host_6_both_new_hosts_launch_the_same_four_tool_mcp_server() {
    let copilot = fs::read_to_string(root().join("plugins/copilot/.mcp.json")).unwrap();
    let agy = fs::read_to_string(root().join("plugins/antigravity/mcp-launcher.sh")).unwrap();
    assert!(copilot.contains("\"delphi\"") && copilot.contains("\"mcp\""));
    assert!(agy.contains("exec delphi mcp"));
}

#[test]
fn role_5_host_10_one_generator_checks_all_three_worker_trees() {
    let generator = fs::read_to_string(root().join("scripts/gen-claude-workers.py")).unwrap();
    for path in ["plugins/claude-code", "plugins/copilot", "plugins/antigravity"] {
        assert!(generator.contains(path.split('/').nth(1).unwrap()), "{path}");
    }
    assert!(generator.contains("--check"));
    assert!(generator.contains("embedded_pack_ok(have)"));
    assert!(generator.contains("ladder_problems(host_path.relative_to(ROOT)"));
    assert!(generator.contains("inline_any(role)"));
}

#[test]
fn host_11_skill_10_copied_skills_are_verbatim_and_the_any_section_is_generated_into_workers() {
    let source = fs::read(root().join("skills/divergent-options/SKILL.md")).unwrap();
    for host in ["copilot", "antigravity"] {
        assert_eq!(fs::read(root().join("plugins").join(host).join("skills/divergent-options/SKILL.md")).unwrap(), source, "{host}");
    }
    let generator = fs::read_to_string(root().join("scripts/gen-claude-workers.py")).unwrap();
    assert!(generator.contains("this host has no SubagentStart hook"));
    assert!(generator.contains("skills/{skill}/SKILL.md"));
}

#[test]
fn host_8_host_10_unproven_host_protection_and_scope_gaps_are_documented() {
    let copilot = fs::read_to_string(root().join("plugins/copilot/README.md")).unwrap();
    assert!(copilot.contains("host's permission settings"));
    assert!(copilot.contains("subagent's own `preToolUse`") && copilot.contains("`subagentStart`"));

    let antigravity = fs::read_to_string(root().join("plugins/antigravity/README.md")).unwrap();
    assert!(antigravity.contains("host's permission settings"));
    assert!(antigravity.contains("no `SubagentStart` event"));
    assert!(antigravity.contains("`PreToolUse` skill delivery is omitted"));
    assert!(antigravity.contains("A `PostToolUse` answer replaces the tool's result"));
    assert!(antigravity.contains("`inheritMcp: true`"));
}

#[test]
fn msg_11_three_hosts_wire_thin_message_hooks_without_bodies() {
    let claude = fs::read_to_string(root().join("plugins/claude-code/hooks/hooks.json")).unwrap();
    assert!(claude.contains("message hook session-start --host claude-code"));
    assert!(claude.contains("message hook prompt --host claude-code"));
    assert!(claude.contains("message hook session-end --host claude-code"));
    assert!(claude.contains("message hook inbox-guard --host claude-code"));

    let copilot = fs::read_to_string(root().join("plugins/copilot/hooks/hooks.json")).unwrap();
    assert!(copilot.contains("message hook session-start --host copilot"));
    assert!(copilot.contains("message hook prompt --host copilot"));
    assert!(copilot.contains("message hook messages --host copilot"));
    assert!(copilot.contains("message hook session-end --host copilot"));
    assert!(copilot.contains("message hook inbox-guard --host copilot"));

    let agy = fs::read_to_string(root().join("plugins/antigravity/hooks.json")).unwrap();
    assert!(agy.contains("message hook session-start --host antigravity"));
    assert!(agy.contains("message hook prompt --host antigravity"));
    assert!(agy.contains("message hook inbox-guard --host antigravity"));
    for hooks in [&claude, &copilot, &agy] {
        assert!(!hooks.contains("message inbox"), "hooks must never inject message bodies: {hooks}");
    }
}

#[test]
fn msg_3_copilot_ends_message_presence_only_at_session_end() {
    let copilot: serde_json::Value = serde_json::from_str(&fs::read_to_string(root().join("plugins/copilot/hooks/hooks.json")).unwrap()).unwrap();
    let hooks = &copilot["hooks"];
    assert!(hooks["agentStop"].is_null());
    assert!(hooks["sessionEnd"][0]["hooks"].as_array().unwrap().iter().any(|hook| hook["command"] == "delphi message hook session-end --host copilot"));
}

#[test]
fn host_3_the_claude_code_readme_lists_every_hook_that_is_wired() {
    let text = fs::read_to_string(root().join("plugins/claude-code/README.md")).unwrap();
    for hook in wired("claude-code") {
        let (event, command) = hook.split_once(": delphi ").unwrap();
        let row = text.lines().find(|l| l.starts_with(&format!("| `{event}` |"))).unwrap_or_else(|| panic!("no row for {event}"));
        let named = |c: &str| row.contains(&format!("`{c}`")) || row.contains(&format!("`delphi {c} --host claude-code`"));
        assert!(named(command), "{hook}: {row}");
    }
}

#[test]
fn msg_12_unproven_copilot_and_antigravity_isolation_is_documented() {
    let copilot = fs::read_to_string(root().join("plugins/copilot/README.md")).unwrap();
    assert!(copilot.contains("Subagent isolation for `message inbox` is unproven on Copilot"));

    let antigravity = fs::read_to_string(root().join("plugins/antigravity/README.md")).unwrap();
    assert!(antigravity.contains("Multi-conversation message binding is not proven on Antigravity"));
}

#[test]
fn host_1_host_15_skill_15_every_plugin_ships_the_same_entry_skill_with_the_start_hooks_text() {
    let entry = fs::read_to_string(root().join("plugins/ENTRY.txt")).unwrap();
    assert_eq!(entry, delphi_next::status::ENTRY);
    let mut bodies = std::collections::BTreeSet::new();
    for (host, name) in [("claude-code", "Claude Code"), ("copilot", "Copilot CLI"), ("antigravity", "Antigravity")] {
        // Claude Code lists a plugin's `skills/<name>/SKILL.md` as `<plugin>:<name>` (plan/HOST-SURFACE.md section 4.4).
        let text = fs::read_to_string(root().join("plugins").join(host).join("skills/delphi/SKILL.md")).unwrap();
        let (front, _) = delphi_next::frontmatter::split(&text);
        assert_eq!(front.text("name"), Some("delphi"), "{host}");
        assert!(front.text("description").is_some_and(|d| d.contains(name)), "{host}");
        assert!(text.contains(&entry), "{host}");
        // For a session the hook did not reach: before the shared text, which names the command only for a worker's prompt.
        let before = text.split(&entry).next().unwrap();
        assert!(before.contains("its hook did not reach you: run `delphi decision list` before starting work"), "{host}: {before}");
        bodies.insert(text.replace(name, "<host>"));
    }
    assert_eq!(bodies.len(), 1, "the three entry skills differ in more than the host's name");
}

#[test]
fn host_7_both_marketplace_files_offer_the_plugin_inside_the_folder_under_the_new_name() {
    for (file, plugin) in [(".claude-plugin/marketplace.json", "./plugins/claude-code"), (".github/plugin/marketplace.json", "./plugins/copilot")] {
        let read = |path: PathBuf| -> serde_json::Value { serde_json::from_slice(&fs::read(path).unwrap()).unwrap() };
        let market = read(root().join(file));
        assert_eq!((market["name"].as_str(), market["owner"]["name"].as_str()), (Some("delphi"), Some("Delphi")), "{file}");
        let plugins = market["plugins"].as_array().unwrap();
        assert_eq!(plugins.len(), 1);
        assert_eq!((plugins[0]["name"].as_str(), plugins[0]["source"].as_str()), (Some("delphi"), Some(plugin)), "{file}");
        assert_eq!(read(root().join(plugin).join(".claude-plugin/plugin.json"))["name"], "delphi");
    }
}

/// Every hook a host's plugin wires, as `Event: command`, without the `--host` part.
fn wired(host: &str) -> std::collections::BTreeSet<String> {
    let dir = root().join("plugins").join(host);
    let file = dir.join(if host == "antigravity" { "hooks.json" } else { "hooks/hooks.json" });
    let json: serde_json::Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    fn commands(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(m) => m.iter().for_each(|(k, v)| match v.as_str() {
                Some(c) if k == "command" => out.push(c.split(" --host ").next().unwrap().to_string()),
                _ => commands(v, out),
            }),
            serde_json::Value::Array(a) => a.iter().for_each(|v| commands(v, out)),
            _ => {}
        }
    }
    let events = json[if host == "antigravity" { "delphi" } else { "hooks" }].as_object().unwrap();
    let mut all = std::collections::BTreeSet::new();
    for (event, groups) in events {
        let mut found = Vec::new();
        commands(groups, &mut found);
        all.extend(found.iter().map(|c| format!("{event}: {c}")));
    }
    all
}

/// The table in `probes/README.md`: (host, part, state, record, the record's words).
fn proven_table() -> Vec<[String; 5]> {
    let text = fs::read_to_string(root().join("probes/README.md")).unwrap();
    text.lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Host "))
        .filter_map(|l| <[String; 5]>::try_from(l.trim_matches('|').split(" | ").map(|c| c.trim().trim_matches('`').to_string()).collect::<Vec<_>>()).ok())
        .filter(|r| !r[0].starts_with(':'))
        .collect()
}

/// Whether a host's record, under this `probes` folder, says these words in a line it calls shown.
fn record_shows(probes: &Path, host: &str, record: &str, words: &str) -> bool {
    let text = fs::read_to_string(probes.join(host).join("records").join(record)).unwrap_or_default();
    !words.is_empty() && text.lines().any(|l| (l.starts_with("| shown | ") || l.starts_with("| proven | ")) && l.contains(words))
}

/// The hosts whose plugin runs capture by hook though no record under `probes` shows that it can.
fn capture_unshown(probes: &Path) -> Vec<&'static str> {
    let table = proven_table();
    let shown = |host: &str, hook: &str| table.iter().any(|r| r[0] == host && r[1] == hook && r[2] == "shown" && record_shows(probes, host, &r[3], &r[4]));
    HOSTS.into_iter().filter(|host| wired(host).iter().any(|hook| hook.contains("delphi capture") && !shown(host, hook))).collect()
}

#[test]
fn cap_10_capture_is_wired_only_on_a_host_whose_record_shows_the_hook_can_and_the_plain_command_is_told_everywhere() {
    if !root().join("probes/README.md").is_file() { return; }
    assert_eq!(capture_unshown(&root().join("probes")), Vec::<&str>::new());
    // Without its record a host may not wire the hook.
    for host in HOSTS {
        let row = proven_table().into_iter().find(|r| r[0] == host && r[1].contains("delphi capture")).unwrap();
        let t = tempfile::tempdir().unwrap();
        for e in walkdir::WalkDir::new(root().join("probes")).into_iter().flatten().filter(|e| e.file_type().is_file()) {
            let rel = e.path().strip_prefix(root().join("probes")).unwrap().to_path_buf();
            if rel == Path::new(host).join("records").join(&row[3]) {
                continue;
            }
            fs::create_dir_all(t.path().join(&rel).parent().unwrap()).unwrap();
            fs::copy(e.path(), t.path().join(&rel)).unwrap();
        }
        assert_eq!(capture_unshown(t.path()), [host]);
    }
    let out = String::from_utf8(delphi(&["help"]).output().unwrap().stdout).unwrap();
    assert!(out.contains("  capture"), "{out}");
    for file in ["claude-code/README.md", "copilot/INSTRUCTIONS.md", "antigravity/INSTRUCTIONS.md"] {
        assert!(fs::read_to_string(root().join("plugins").join(file)).unwrap().contains("`delphi capture"), "{file} does not tell of the plain command");
    }
}

#[test]
fn host_9_one_table_holds_every_hook_the_mcp_server_and_the_workers_of_each_host_and_shows_only_what_a_record_shows() {
    if !root().join("probes/README.md").is_file() { return; }
    let table = proven_table();
    for host in ["claude-code", "copilot", "antigravity"] {
        let rows: Vec<_> = table.iter().filter(|r| r[0] == host).collect();
        let mut want = wired(host);
        want.extend(["MCP server".to_string(), "worker files".to_string()]);
        assert_eq!(rows.iter().map(|r| r[1].clone()).collect::<std::collections::BTreeSet<_>>(), want, "{host}: the table and the plugin differ");
        assert_eq!(rows.len(), want.len(), "{host}: a part stands twice");
        for [_, part, state, record, words] in rows {
            if state == "not proven" {
                assert!(record.is_empty() && words.is_empty(), "{host} {part}: not proven, yet names a record");
                continue;
            }
            assert_eq!(state, "shown", "{host} {part}");
            assert!(root().join("probes").join(host).join(if host == "antigravity" { "launch.sh" } else { "probe.py" }).is_file(), "{host}: no probe to run again");
            assert!(record_shows(&root().join("probes"), host, record, words), "{host} {part}: {record} does not show: {words}");
        }
    }
    assert!(table.iter().all(|r| ["claude-code", "copilot", "antigravity"].contains(&r[0].as_str())), "a row names no host we serve");
}

/// The second table of `probes/README.md`: what a hook gets when the root starts a worker, the same questions for each host.
#[test]
fn host_9_what_a_hook_gets_when_a_worker_starts_is_shown_only_where_a_record_says_so() {
    if !root().join("probes/README.md").is_file() { return; }
    let text = fs::read_to_string(root().join("probes/README.md")).unwrap();
    let cells = |l: &str| l.trim_matches('|').split(" | ").map(|c| c.trim().trim_matches('`').to_string()).collect::<Vec<_>>();
    let rows: Vec<_> = text.lines().filter(|l| HOSTS.iter().any(|h| l.starts_with(&format!("| {h} | ")))).map(cells).filter(|r| r.len() == 6).collect();
    let asked = |host: &str| rows.iter().filter(|r| r[0] == host).map(|r| (r[1].clone(), r[2].clone())).collect::<Vec<_>>();
    assert!(!rows.is_empty() && HOSTS.iter().all(|h| asked(h) == asked(HOSTS[0])), "each host answers the same questions");
    for r in &rows {
        match r[3].as_str() {
            "shown" => assert!(record_shows(&root().join("probes"), &r[0], &r[4], &r[5]), "{r:?}: the record does not say so"),
            state => assert!(state == "not proven" && r[4].is_empty() && r[5].is_empty(), "{r:?}"),
        }
    }
}

#[test]
fn host_9_the_table_of_differences_names_the_gaps_a_host_still_has() {
    if !root().join("probes/README.md").is_file() { return; }
    let text = fs::read_to_string(root().join("probes/README.md")).unwrap();
    let rows = text.split("## Table of differences (HOST-9)").nth(1).unwrap();
    for (rule, host, gap) in [("CAP-2, CAP-10", "Claude Code", "nothing follows a web search"), ("HOST-16", "Copilot", "usage meter not read"), ("SKILL-13", "Copilot, Antigravity", "`skill effect --run` cannot use them")] {
        assert!(rows.lines().any(|l| l.contains(&format!("| {rule} | {host} | {gap}"))), "{rule}: {gap}");
    }
}

/// The table of differences: (rules, hosts, what differs, instead, record), the number left out.
fn differences() -> Vec<[String; 5]> {
    let text = fs::read_to_string(root().join("probes/README.md")).unwrap();
    let table = text.split_once("## Table of differences (HOST-9)").unwrap().1;
    let rows: Vec<Vec<String>> = table.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| No. ") && !l.starts_with("| --")).map(|l| l.trim_matches('|').split(" | ").map(|c| c.trim().to_string()).collect()).collect();
    rows.into_iter().enumerate().map(|(i, r)| {
        assert_eq!((r.len(), &r[0]), (6, &(i + 1).to_string()), "{r:?}");
        <[String; 5]>::try_from(r[1..].to_vec()).unwrap()
    }).collect()
}

fn host_name(host: &str) -> &'static str {
    ["Claude Code", "Copilot", "Antigravity"][HOSTS.iter().position(|h| *h == host).unwrap()]
}

#[test]
fn host_9_chk_1_each_difference_names_a_rule_a_host_what_is_done_instead_and_a_record_that_exists() {
    if !root().join("probes/README.md").is_file() { return; }
    let spec = fs::read_to_string(root().join("spec/CORE.md")).unwrap();
    for [rules, hosts, what, instead, record] in differences() {
        for rule in rules.split(", ") {
            let id = rule.split(' ').next().unwrap();
            assert!(spec.lines().any(|l| l.starts_with(&format!("**{id} ("))), "no rule {id}: {what}");
        }
        let named: Vec<&str> = hosts.split(", ").collect();
        assert!(named.iter().all(|n| HOSTS.iter().any(|h| host_name(h) == *n)), "{hosts}: no host of HOST-1");
        assert!(what.len() > 5 && instead.len() > 5 || instead == "nothing", "{rules} {hosts}: `{instead}` says not what is done instead");
        if record != "not proven" {
            for file in record.split(", ") {
                let file = file.trim_matches('`');
                assert!(named.iter().any(|n| HOSTS.iter().any(|h| host_name(h) == *n && root().join("probes").join(h).join("records").join(file).is_file())), "{rules} {hosts}: no record `{file}`");
            }
        }
    }
}

#[test]
fn host_9_chk_2_what_one_host_has_and_another_lacks_stands_in_the_table_of_differences() {
    if !root().join("probes/README.md").is_file() { return; }
    let rows = differences();
    let said = |host: &str, rule: &str| rows.iter().any(|r| r[0].split(", ").any(|x| x == rule) && r[1].split(", ").any(|h| h == host_name(host)));
    // A hook is the plain command it runs; the skill hook counts once more where it is wired for the call that starts a worker.
    let hooks = |host: &str| -> std::collections::BTreeSet<String> {
        let mut all: std::collections::BTreeSet<String> = wired(host).iter().map(|h| h.split_once(": ").unwrap().1.to_string()).collect();
        let file = if host == "antigravity" { "hooks.json" } else { "hooks/hooks.json" };
        let text: String = fs::read_to_string(root().join("plugins").join(host).join(file)).unwrap().split_whitespace().collect();
        if text.contains("\"Bash|Agent\"") || text.contains("\"bash|task\"") {
            all.insert("after a worker is sent".into());
        }
        all
    };
    let union: std::collections::BTreeSet<String> = HOSTS.iter().flat_map(|h| hooks(h)).collect();
    let mut missing = 0;
    for host in HOSTS {
        for hook in union.difference(&hooks(host)) {
            // The rule each hook serves. A new hook that some host lacks has to be named here, and in the table.
            let rule = match hook.as_str() {
                "delphi status --hook session-start-more" => "HOST-15",
                "delphi skill --hook subagent-start" => "SKILL-4 `any`",
                "delphi skill --hook pre-tool" => "SKILL-4 `command`",
                "after a worker is sent" => "SKILL-4 `sent`",
                "delphi message hook messages" | "delphi message hook session-end" => "HOST-3 `message`",
                other => panic!("{host} lacks `{other}`, and no rule is named for it"),
            };
            assert!(said(host, rule), "{host} lacks `{hook}`, and the table has no row for {rule}");
            missing += 1;
        }
        // The input of a worker's start, where no record shows what the rule needs.
        let table = fs::read_to_string(root().join("probes/README.md")).unwrap();
        if table.lines().any(|l| l.starts_with(&format!("| {host} | ")) && l.contains("| the input names the worker | not proven |")) {
            assert!(said(host, "SKILL-4 `sent`"), "{host}");
        }
    }
    assert!(missing >= 7, "the plugins are compared: {missing}");
    // Recorded inputs that lack what CAP-2 needs: Antigravity's search gives no address and no page, and Claude Code's fetch a summary.
    let search: serde_json::Value = serde_json::from_str(include_str!("fixtures/host-hooks/antigravity-post-search.json")).unwrap();
    assert!(search["toolCall"]["args"].get("url").is_none() && said("antigravity", "CAP-2") && said("claude-code", "CAP-2"));
    // The three hosts are watched for the same tools, or the table says otherwise.
    assert!(rows.iter().any(|r| r[0].contains("HOST-3 `message`") && r[1] == "Antigravity" && r[2].contains("after-tool")));
}

/// Every input a record of this host kept, with the event it came with: the blocks in `probes/<host>/records`, the fixtures, which are
/// recorded inputs too, and the fields that Antigravity's record lists for the events of which it kept no whole input.
fn recorded(host: &str) -> Vec<(String, serde_json::Value)> {
    use serde_json::Value;
    let mut texts: Vec<String> = Vec::new();
    for e in fs::read_dir(root().join("probes").join(host).join("records")).unwrap().flatten() {
        let text = fs::read_to_string(e.path()).unwrap();
        texts.extend(text.split("```").skip(1).step_by(2).flat_map(|b| std::iter::once(b).chain(b.lines())).map(String::from));
    }
    for e in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/host-hooks")).unwrap().flatten() {
        if e.file_name().to_string_lossy().starts_with(host) {
            texts.push(fs::read_to_string(e.path()).unwrap());
        }
    }
    let mut out = Vec::new();
    for v in texts.iter().filter_map(|t| serde_json::from_str::<Value>(t).ok()).filter(Value::is_object) {
        let named = v["hook_event_name"].as_str().or(v["hookEventName"].as_str());
        let event = match (host, named) {
            ("copilot", None) if v["toolResult"].is_object() => "postToolUse",
            ("copilot", None) if v["toolName"].is_string() => "preToolUse",
            ("copilot", None) if v["prompt"].is_string() => "userPromptSubmitted",
            (_, Some(event)) => event,
            _ => continue,
        };
        out.push((event.to_string(), v.clone()));
    }
    if host == "antigravity" {
        let text = fs::read_to_string(root().join("probes/antigravity/records/q6.md")).unwrap();
        let names = |line: &str| line.split('`').skip(1).step_by(2).map(String::from).collect::<Vec<_>>();
        let every = names(text.lines().find(|l| l.starts_with("Every event: ")).unwrap());
        // The record's words: after a tool the same fields come as before it, plus the result and the error.
        for (_, mut v) in out.clone().into_iter().filter(|(event, _)| event == "PostToolUse") {
            v.as_object_mut().unwrap().retain(|k, _| k != "result" && k != "error");
            out.push(("PreToolUse".into(), v));
        }
        for event in ["SessionStart", "PreInvocation"] {
            let own = text.lines().find(|l| l.starts_with(&format!("| `{event}`"))).unwrap().rsplit_once(" | ").unwrap().1;
            out.push((event.into(), every.iter().cloned().chain(names(own)).map(|f| (f, Value::from("x"))).collect::<serde_json::Map<_, _>>().into()));
        }
    }
    out
}

/// The inputs of a tool call that a worker made, as each host marks them.
fn by_a_worker(host: &str, recorded: &[(String, serde_json::Value)]) -> Vec<serde_json::Value> {
    let marked = |v: &serde_json::Value| match host {
        "claude-code" => v["agent_id"].is_string(),
        "copilot" => v["agentId"].is_string(),
        _ => v["conversationId"] != v["rootConversationId"],
    };
    recorded.iter().filter(|(event, v)| event.to_lowercase().ends_with("tooluse") && marked(v)).map(|(_, v)| v.clone()).collect()
}

/// MSG-12 needs the caller's mark: a recorded call by a worker reads as one, or a row says that no such input was kept.
#[test]
fn host_9_chk_2_msg_12_a_recorded_worker_call_of_each_host_reads_as_a_workers_or_a_row_says_there_is_none() {
    if !root().join("probes/README.md").is_file() { return; }
    use delphi_next::host::{input, Host};
    let rows = differences();
    for host in HOSTS {
        let as_host = Host::parse(Some(host)).unwrap();
        let reads = |v: &serde_json::Value| input(as_host, &v.to_string()).unwrap()["is_subagent"] == true;
        let calls = by_a_worker(host, &recorded(host));
        let said = rows.iter().any(|r| r[0] == "MSG-12" && r[1] == host_name(host) && r[2].contains("no recorded input of a worker's call"));
        assert!(!calls.is_empty() || said, "{host}: no input of a worker's call was kept, and no row says so");
        assert!(calls.iter().all(reads), "{host}: a worker's call does not read as one");
        // The mark is what tells: without it the same input reads as the root session's.
        for mut v in calls {
            for mark in ["agent_id", "parentAgentId", "rootConversationId"] {
                v.as_object_mut().unwrap().remove(mark);
            }
            assert!(!reads(&v), "{host}: read as a worker's without its mark: {v}");
        }
    }
}

/// Check (2) of HOST-9 for the inputs: each hook a plugin wires is given every recorded input its matcher lets through, read as the
/// program reads it, and each field its rule needs is there, or a row of the table of differences says that it is not.
#[test]
fn host_9_chk_2_every_recorded_input_holds_what_each_wired_hooks_rule_needs_or_a_row_says_so() {
    if !root().join("probes/README.md").is_file() { return; }
    use delphi_next::host::{input, Host};
    let rows = differences();
    let mut lacking = std::collections::BTreeSet::new();
    let mut faults = Vec::new();
    for host in HOSTS {
        let as_host = Host::parse(Some(host)).unwrap();
        let recorded = recorded(host);
        assert!(recorded.len() >= 4, "{host}: {}", recorded.len());
        let file = if host == "antigravity" { "hooks.json" } else { "hooks/hooks.json" };
        let json: serde_json::Value = serde_json::from_slice(&fs::read(root().join("plugins").join(host).join(file)).unwrap()).unwrap();
        for hook in wired(host) {
            let (event, command) = hook.split_once(": ").unwrap();
            // The matcher of the group that holds this command; none lets every tool through.
            let groups = json[if host == "antigravity" { "delphi" } else { "hooks" }][event].as_array().unwrap();
            let matcher = groups.iter().find(|g| g.to_string().contains(command)).and_then(|g| g["matcher"].as_str());
            let raw_tool = |v: &serde_json::Value| v["tool_name"].as_str().or(v["toolName"].as_str()).or(v["toolCall"]["name"].as_str()).unwrap_or("").to_string();
            let through = |v: &serde_json::Value| matcher.is_none_or(|m| m == ".*" || m.split('|').any(|t| t == raw_tool(v)));
            let given: Vec<_> = recorded.iter().filter(|(e, v)| e == event && through(v)).map(|(_, v)| input(as_host, &v.to_string()).unwrap()).collect();
            if given.is_empty() {
                assert!(proven_table().iter().any(|r| r[0] == host && r[1] == hook && r[2] == "not proven"), "{host} {hook}: called shown, and no input was kept");
            }
            let has = |v: &serde_json::Value, path: &str| v.pointer(path).and_then(|x| x.as_str()).is_some_and(|s| !s.is_empty());
            let mut need = |ok: bool, rule: &str, word: &str| {
                if !ok {
                    lacking.insert((host, word.to_string()));
                    if !rows.iter().any(|r| r[0].split(", ").any(|x| x == rule) && r[1].split(", ").any(|h| h == host_name(host)) && r[2].contains(word)) {
                        faults.push(format!("{host}, `{command}`: a recorded input lacks what {rule} needs ({word}), and no row says so"));
                    }
                }
            };
            for v in &given {
                let is = |tool: &str| v["tool_name"] == tool;
                match command {
                    "delphi status --hook session-start" | "delphi status --hook session-start-more" => need(has(v, "/session_id") && has(v, "/cwd"), "HOST-15", "session"),
                    "delphi message hook session-start" | "delphi message hook session-end" | "delphi message hook messages" => need(has(v, "/session_id") && has(v, "/cwd"), "HOST-3 `message`", "session"),
                    "delphi message hook prompt" => {
                        need(has(v, "/session_id") && has(v, "/cwd"), "HOST-3 `message`", "session");
                        need(has(v, "/prompt"), "MSG-13", "prompt");
                    }
                    "delphi message hook inbox-guard" => need(has(v, "/session_id") && has(v, "/tool_input/command"), "MSG-12", "command"),
                    "delphi skill --hook subagent-start" => need(has(v, "/agent_type"), "SKILL-4 `any`", "worker"),
                    "delphi skill --hook pre-tool" => need(has(v, "/tool_input/command"), "SKILL-4 `command`", "command"),
                    "delphi skill --hook post-tool" if is("Bash") => need(["/session_id", "/cwd", "/tool_input/command", "/tool_response/stdout"].iter().all(|p| has(v, p)), "SKILL-4 `verdict`", "command"),
                    "delphi skill --hook post-tool" => need(as_host.started(v).is_some(), "SKILL-4 `sent`", "worker"),
                    "delphi capture --hook post-tool" if is("Read") || is("Write") || is("Edit") => need(has(v, "/cwd") && has(v, "/tool_input/file_path"), "CAP-2", "file"),
                    "delphi capture --hook post-tool" => need(has(v, "/tool_input/url"), "CAP-2", "search"),
                    other => panic!("{host} wires `{other}`: say here what it needs of its input"),
                }
            }
            // A row for a worker is matched by its exact name, so a worker's own call has to give it.
            if command.starts_with("delphi skill --hook p") {
                for v in recorded.iter().map(|(_, v)| input(as_host, &v.to_string()).unwrap()).filter(|v| v["is_subagent"] == true) {
                    need(has(&v, "/agent_type"), "SKILL-4 `verdict`", "worker");
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    let lacking: Vec<_> = lacking.iter().map(|(host, word)| (*host, word.as_str())).collect();
    assert_eq!(lacking, [("antigravity", "prompt"), ("antigravity", "search"), ("antigravity", "worker")], "what the records lack");
}

#[test]
fn host_7_workers_go_by_their_role_ids_and_every_entry_by_the_one_name() {
    for host in HOSTS {
        for path in workers(host) {
            let role = path.file_stem().unwrap().to_string_lossy().into_owned();
            // Antigravity puts no plugin's name before a worker's, so there the name holds it (the table of differences).
            let name = if host == "antigravity" { format!("name: delphi-{role}-worker") } else { format!("name: {role}") };
            assert!(delphi_next::roles::SERVED_ROLES.contains(&role.as_str()) && front(&fs::read_to_string(&path).unwrap()).contains(&name.as_str()), "{}", path.display());
        }
    }
    let agy: serde_json::Value = serde_json::from_slice(&fs::read(root().join("plugins/antigravity/plugin.json")).unwrap()).unwrap();
    assert_eq!(agy["name"], "delphi");
}

#[test]
fn host_7_a_scratch_plugin_calls_the_program_being_tried_by_its_full_path() {
    let t = tempfile::tempdir().unwrap();
    for folder in ["bin", "a folder"] {
        let program = t.path().join(folder).join("delphi");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, "#!/bin/sh\necho \"$@\"\n").unwrap();
        fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        for host in HOSTS {
            let to = t.path().join(format!("{host}-{folder}"));
            let made = std::process::Command::new("python3").arg(root().join("scripts/scratch_plugin.py")).arg(host).arg(&to).arg(&program).output().unwrap();
            assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
            let file = if host == "antigravity" { "hooks.json" } else { "hooks/hooks.json" };
            let shipped: serde_json::Value = serde_json::from_slice(&fs::read(root().join("plugins").join(host).join(file)).unwrap()).unwrap();
            let copied: serde_json::Value = serde_json::from_slice(&fs::read(to.join(file)).unwrap()).unwrap();
            let mut pairs = Vec::new();
            both(&shipped, &copied, &mut pairs);
            assert!(!pairs.is_empty());
            for (ours, theirs) in pairs {
                // Run as the host runs it, through a shell: the program that answers is the one being tried.
                let ran = std::process::Command::new("/bin/sh").args(["-c", &theirs]).env("PATH", "/nowhere").output().unwrap();
                assert_eq!(String::from_utf8_lossy(&ran.stdout).trim_end(), ours.strip_prefix("delphi ").unwrap(), "{host}: {theirs}");
            }
            if host == "antigravity" {
                let ran = std::process::Command::new("/bin/sh").arg("mcp-launcher.sh").current_dir(&to).env("PATH", "/nowhere").output().unwrap();
                assert_eq!(String::from_utf8_lossy(&ran.stdout), "mcp\n");
            } else {
                let mcp: serde_json::Value = serde_json::from_slice(&fs::read(to.join(".mcp.json")).unwrap()).unwrap();
                assert_eq!(mcp["mcpServers"]["delphi"]["command"], program.to_str().unwrap());
            }
        }
    }
    let folder = std::process::Command::new("python3").arg(root().join("scripts/scratch_plugin.py")).args(["claude-code".as_ref(), t.path().join("none").as_os_str(), t.path().join("bin").as_os_str()]).output().unwrap();
    assert!(!folder.status.success() && String::from_utf8_lossy(&folder.stderr).contains("no program at") && !t.path().join("none").exists(), "a folder is no program");
    // Everything here that loads a plugin into a real host makes its copy that way.
    if root().join("probes").is_dir() {
        for file in ["claude-code/launch.sh", "claude-code/try.sh", "claude-code/probe.py", "copilot/probe.py", "copilot/worker.py", "antigravity/launch.sh"] {
            let text = fs::read_to_string(root().join("probes").join(file)).unwrap();
            assert!(text.contains("scratch_plugin") && !text.contains("cp -R \"$root/plugins") && !text.contains("copytree(os.path.join(ROOT, \"plugins"), "{file}");
        }
    }
}

/// Each `command` of two files with the same shape, side by side.
fn both(a: &serde_json::Value, b: &serde_json::Value, out: &mut Vec<(String, String)>) {
    use serde_json::Value;
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            assert_eq!(x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>());
            for (k, v) in x {
                match (v.as_str(), y[k].as_str()) {
                    (Some(p), Some(q)) if k == "command" => out.push((p.into(), q.into())),
                    _ => both(v, &y[k], out),
                }
            }
        }
        (Value::Array(x), Value::Array(y)) => x.iter().zip(y).for_each(|(p, q)| both(p, q, out)),
        _ => assert_eq!(a, b),
    }
}

const HOSTS: [&str; 3] = ["claude-code", "copilot", "antigravity"];

fn delphi(args: &[&str]) -> std::process::Command {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_delphi"));
    c.current_dir(std::env::temp_dir()).env_remove("DELPHI_NEXT_HOME").env("HOME", "/nonexistent-delphi-home").args(args);
    c
}

/// The frontmatter of a worker file, as its lines.
fn front(text: &str) -> Vec<&str> {
    text.split("---\n").nth(1).unwrap().lines().collect()
}

#[test]
fn role_3_every_worker_carries_the_core_pack_the_binary_prints_and_its_hash_and_the_drift_check_refuses_another() {
    for role in delphi_next::roles::SERVED_ROLES {
        let pack = String::from_utf8(delphi(&["role", "show", role, "--core"]).output().unwrap().stdout).unwrap();
        for host in HOSTS {
            let text = fs::read_to_string(root().join(format!("plugins/{host}/agents/{role}.md"))).unwrap();
            let (head, rest) = text.split_once("are the pack -->\n").unwrap();
            assert_eq!(rest.split_once("<!-- delphi pack ends -->\n").unwrap().0, pack, "{host}/{role}: not the core pack");
            let hash = head.lines().find_map(|l| l.strip_prefix("pack_sha256: ")).unwrap();
            assert_eq!(hash, delphi_next::library::sha256_hex(pack.as_bytes()), "{host}/{role}");
        }
    }
    // The check itself, on a copy of the tree it reads.
    let t = tempfile::tempdir().unwrap();
    for part in ["scripts/gen-claude-workers.py", "roles", "charter", "skills", "plugins"] {
        for e in walkdir::WalkDir::new(root().join(part)).into_iter().flatten().filter(|e| e.file_type().is_file()) {
            let to = t.path().join(e.path().strip_prefix(root()).unwrap());
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(e.path(), to).unwrap();
        }
    }
    let check = || {
        let o = std::process::Command::new("python3").arg(t.path().join("scripts/gen-claude-workers.py")).arg("--check").env("DELPHI_NEXT_BIN", env!("CARGO_BIN_EXE_delphi")).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").output().unwrap();
        (o.status.success(), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    assert_eq!(check(), (true, String::new()));
    for host in HOSTS {
        let file = t.path().join(format!("plugins/{host}/agents/builder.md"));
        let good = fs::read_to_string(&file).unwrap();
        let at = good.find("pack_sha256: ").unwrap() + "pack_sha256: ".len();
        fs::write(&file, format!("{}{}{}", &good[..at], "0".repeat(64), &good[at + 64..])).unwrap();
        let (ok, said) = check();
        assert!(!ok && said.contains(&format!("drift: plugins/{host}/agents/builder.md")), "{said}");
        fs::write(&file, good).unwrap();
    }
    let agent = t.path().join("roles/scout/AGENT.md");
    fs::write(&agent, fs::read_to_string(&agent).unwrap() + "One more line.\n").unwrap();
    let (ok, said) = check();
    assert!(!ok && HOSTS.iter().all(|h| said.contains(&format!("drift: plugins/{h}/agents/scout.md"))), "{said}");
}

#[test]
fn role_4_a_worker_file_says_the_hosts_permissions_bind_and_holds_no_key_that_could_widen_them() {
    let keys = |host: &str| -> &[&str] {
        match host {
            "claude-code" => &["name", "description", "color", "model", "tools", "disallowedTools"],
            "copilot" => &["name", "description", "model", "tools"],
            _ => &["name", "description", "model", "tools", "subagent", "mainAgent", "inheritMcp", "commandExecutionPolicy"],
        }
    };
    for host in HOSTS {
        for path in workers(host) {
            let text = fs::read_to_string(&path).unwrap();
            for line in front(&text) {
                let (key, value) = line.split_once(':').unwrap_or_else(|| panic!("{}: {line}", path.display()));
                assert!(keys(host).contains(&key), "{}: `{key}` does more than narrow a worker", path.display());
                assert!(key != "commandExecutionPolicy" || value.trim() == "off", "{}: {line}", path.display());
            }
            assert!(text.contains(delphi_next::roles::SCOPE_HEAD), "{}: the scope is not called advice", path.display());
            assert!(text.contains("host's permissions apply to everything you do") || text.contains("The host's permissions bind every action."), "{}", path.display());
        }
        // Nor does the plugin bring settings that would grant anything beside the workers.
        for e in walkdir::WalkDir::new(root().join("plugins").join(host)).into_iter().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            assert!(!name.starts_with("settings") && !name.starts_with("permissions"), "{}", e.path().display());
        }
    }
    assert!(delphi_next::roles::SCOPE_HEAD.contains("advice: the host's permissions bind every call"));
}

#[test]
fn role_8_a_claude_code_worker_is_named_by_its_role_id_and_its_task_opens_with_the_display_name() {
    let plugin: serde_json::Value = serde_json::from_slice(&fs::read(root().join("plugins/claude-code/.claude-plugin/plugin.json")).unwrap()).unwrap();
    assert_eq!(plugin["name"], "delphi", "Claude Code shows a worker as <plugin>:<name>");
    let files = workers("claude-code");
    assert_eq!(files.len(), delphi_next::roles::SERVED_ROLES.len());
    for path in files {
        let role = path.file_stem().unwrap().to_string_lossy().into_owned();
        assert!(delphi_next::roles::SERVED_ROLES.contains(&role.as_str()), "{role} is no role id");
        assert!(front(&fs::read_to_string(&path).unwrap()).contains(&format!("name: {role}").as_str()), "{}", path.display());
    }
    let orchestrator = fs::read_to_string(root().join("roles/orchestrator/AGENT.md")).unwrap();
    assert!(orchestrator.contains("`delphi:<role>`, described as `<role display name>: <task>` (never another role's name), or the task alone if unknown"), "{orchestrator}");
}

#[test]
fn arch_6_host_4_every_hook_and_server_entry_is_one_plain_command_and_a_plugin_holds_no_other_program() {
    for host in HOSTS {
        let hooks = wired(host);
        assert!(!hooks.is_empty());
        for hook in hooks {
            let command = hook.split_once(": ").unwrap().1;
            let mut words = command.split(' ');
            assert_eq!(words.next(), Some("delphi"), "{host}: {hook}");
            assert!(words.next().is_some_and(|c| delphi_next::cli::COMMANDS.iter().any(|k| k.name == c)), "{host}: {hook} calls no plain command");
            assert!(command.chars().all(|c| c.is_ascii_lowercase() || " -".contains(c)), "{host}: more than one plain call: {hook}");
        }
        let dir = root().join("plugins").join(host);
        for e in walkdir::WalkDir::new(&dir).into_iter().flatten().filter(|e| e.file_type().is_file()) {
            let rel = e.path().strip_prefix(&dir).unwrap().to_string_lossy().into_owned();
            let kind = rel.rsplit('.').next().unwrap();
            assert!(["md", "json", "svg"].contains(&kind) || rel == "mcp-launcher.sh", "{host}: {rel} could hold logic");
        }
    }
    let launcher = fs::read_to_string(root().join("plugins/antigravity/mcp-launcher.sh")).unwrap();
    assert_eq!(launcher.lines().collect::<Vec<_>>(), ["#!/bin/sh", "exec delphi mcp"]);
    for host in ["claude-code", "copilot"] {
        let v: serde_json::Value = serde_json::from_slice(&fs::read(root().join("plugins").join(host).join(".mcp.json")).unwrap()).unwrap();
        let servers = v["mcpServers"].as_object().unwrap();
        assert_eq!((servers.len(), &servers["delphi"]["command"], &servers["delphi"]["args"]), (1, &serde_json::json!("delphi"), &serde_json::json!(["mcp"])), "{host}");
    }
}

#[test]
fn layer_3_the_orchestrator_and_every_plugin_say_how_a_worker_gets_what_the_levels_add() {
    for file in ["roles/orchestrator/AGENT.md", "plugins/claude-code/skills/delphi/SKILL.md", "plugins/copilot/skills/delphi/SKILL.md", "plugins/antigravity/skills/delphi/SKILL.md", "plugins/copilot/INSTRUCTIONS.md", "plugins/antigravity/INSTRUCTIONS.md"] {
        assert!(fs::read_to_string(root().join(file)).unwrap().contains("`delphi role <role> --added`"), "{file}");
    }
    for role in delphi_next::roles::SERVED_ROLES {
        assert!(!fs::read_to_string(root().join(format!("plugins/claude-code/agents/{role}.md"))).unwrap().contains("## Added for the role"), "no level's text in a worker file: {role}");
    }
}
