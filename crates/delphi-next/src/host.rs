//! Host hook adapters (HOST-4, HOST-10). The command logic consumes one small
//! Claude-shaped value; this module translates host-native inputs and outputs.

use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    ClaudeCode,
    Copilot,
    Antigravity,
}

impl Host {
    pub fn parse(name: Option<&str>) -> Result<Self, String> {
        match name {
            Some("claude-code") => Ok(Self::ClaudeCode),
            Some("copilot") => Ok(Self::Copilot),
            Some("antigravity" | "agy") => Ok(Self::Antigravity),
            Some(other) => Err(format!("no hook adapter for host `{other}`")),
            None => Err("a hook needs --host claude-code, copilot or antigravity".into()),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Copilot => "copilot",
            Self::Antigravity => "antigravity",
        }
    }

    /// Text added to the model's context at `event`. After a tool, use `after_tool`: Antigravity has no such answer there.
    /// Whether the host was seen to pass on a second start hook's text (HOST-15; `plan/compare/round6`).
    pub fn second_start_text(self) -> bool {
        self == Self::ClaudeCode
    }

    /// Whether the plugin for this host tells Delphi that a session has ended: read from its own hooks, so that it is true of a new host too.
    pub fn tells_of_an_end(self) -> bool {
        match self {
            Self::ClaudeCode => include_str!("../../../plugins/claude-code/hooks/hooks.json"),
            Self::Copilot => include_str!("../../../plugins/copilot/hooks/hooks.json"),
            Self::Antigravity => include_str!("../../../plugins/antigravity/hooks.json"),
        }
        .contains("message hook session-end")
    }

    pub fn context(self, event: &str, text: &str) -> Value {
        match self {
            Self::ClaudeCode => json!({"hookSpecificOutput": {
                "hookEventName": event,
                "additionalContext": text
            }}),
            Self::Copilot => json!({"additionalContext": text}),
            Self::Antigravity => json!({"injectSteps": [{
                "systemMessage": {"systemMessage": text}
            }]}),
        }
    }

    /// Whether a hook can add text before a command runs. Antigravity drops it (`probes/antigravity/records/q6.md`).
    pub fn speaks_before_a_command(self) -> bool {
        self != Self::Antigravity
    }

    /// The role of the worker this call started, by the exact name the host gives it (ROLE-8), from the normalised input after the
    /// tool. `None` when the call failed, and on a host whose record does not show that the input names the worker (HOST-10).
    pub fn started(self, input: &Value) -> Option<&str> {
        let (name, begun): (_, &[&str]) = match self {
            Self::ClaudeCode => ("subagent_type", &["completed", "async_launched"]),
            Self::Copilot => ("agent_type", &["success"]),
            Self::Antigravity => return None,
        };
        let ok = input["tool_name"] == "Agent" && input["tool_response"]["status"].as_str().is_some_and(|s| begun.contains(&s));
        input["tool_input"][name].as_str().filter(|_| ok)?.strip_prefix("delphi:")
    }

    /// Text added after a tool ran, given the normalised input. Antigravity takes only a replacement for the tool's whole result
    /// (`probes/antigravity/records/q6.md`), so its answer is the result as received with the text after it, and nothing at all when
    /// there is no result to keep: none sent, not text, or an error in its place.
    pub fn after_tool(self, input: &Value, text: &str) -> Option<Value> {
        if self != Self::Antigravity {
            return Some(self.context("PostToolUse", text));
        }
        let result = input["tool_response"]["stdout"].as_str()?;
        if !matches!(&input["tool_response"]["error"], Value::Null) && input["tool_response"]["error"].as_str() != Some("") {
            return None;
        }
        Some(json!({"overwriteResult": format!("{result}\n\n{text}\n")}))
    }

    pub fn denial(self, reason: &str) -> (String, String, i32) {
        match self {
            Self::ClaudeCode => (String::new(), reason.to_string(), 2),
            Self::Copilot => (
                json!({
                    "permissionDecision": "deny",
                    "permissionDecisionReason": reason.trim_end()
                })
                .to_string()
                    + "\n",
                String::new(),
                0,
            ),
            Self::Antigravity => (json!({"decision": "deny", "reason": reason.trim_end()}).to_string() + "\n", String::new(), 0),
        }
    }
}

/// Translate a real host payload to the fields used by the command modules.
pub fn input(host: Host, stdin: &str) -> Result<Value, String> {
    let raw: Value = serde_json::from_str(stdin).map_err(|e| format!("the hook input could not be read ({e})"))?;
    let common = match host {
        Host::ClaudeCode => raw,
        Host::Copilot => {
            let tool = match raw["toolName"].as_str().unwrap_or("") {
                "bash" => "Bash",
                "view" => "Read",
                "web_fetch" => "WebFetch",
                // `create` refuses a file that is there already (`probes/copilot/records/files.md`).
                "create" => "Write",
                "edit" => "Edit",
                "task" => "Agent",
                other => other,
            };
            let mut tool_input = raw["toolArgs"].clone();
            if let Some(args) = tool_input.as_object_mut() {
                if !args.contains_key("file_path") {
                    if let Some(path) = args.get("path").cloned() {
                        args.insert("file_path".into(), path);
                    }
                }
            }
            json!({
                "cwd": raw["cwd"],
                "tool_name": tool,
                "tool_input": tool_input,
                "tool_response": {"stdout": raw["toolResult"]["textResultForLlm"], "type": (raw["toolName"] == "create" && raw["toolResult"]["resultType"] == "success").then_some("create"), "status": raw["toolResult"]["resultType"]},
                "agent_type": raw["agentType"],
                "session_id": raw["sessionId"],
                "prompt": raw["prompt"],
                "is_subagent": raw["parentAgentId"].as_str().is_some_and(|id| !id.is_empty())
            })
        }
        Host::Antigravity => {
            let tool = match raw["toolCall"]["name"].as_str().unwrap_or("") {
                "run_command" => "Bash",
                "read_file" => "Read",
                other => other,
            };
            let mut tool_input = raw["toolCall"]["args"].clone();
            if let Some(args) = tool_input.as_object_mut() {
                if !args.contains_key("file_path") {
                    if let Some(path) = args.get("Path").cloned() {
                        args.insert("file_path".into(), path);
                    }
                }
                if !args.contains_key("command") {
                    if let Some(command) = args.get("CommandLine").cloned() {
                        args.insert("command".into(), command);
                    }
                }
            }
            json!({
                "cwd": raw["cwd"],
                "tool_name": tool,
                "tool_input": tool_input,
                "tool_response": {"stdout": raw["result"], "error": raw["error"]},
                "model": raw["modelName"],
                "conversation_id": raw["conversationId"],
                "root_conversation_id": raw["rootConversationId"],
                "session_id": raw["conversationId"],
                "model_call": raw["invocationNum"],
                "is_subagent": raw["conversationId"].as_str().zip(raw["rootConversationId"].as_str()).is_some_and(|(id, root)| id != root)
            })
        }
    };
    let mut common = common;
    common["host"] = json!(host.name());
    if host == Host::ClaudeCode {
        common["is_subagent"] = json!(common["agent_id"].as_str().is_some_and(|id| !id.is_empty()));
    }
    Ok(common)
}

/// Whether this normalised input comes from the root session. Antigravity fires its start hook for each subagent too, so there the two
/// conversation ids must be given and equal; the other hosts mark a subagent with its parent's or its own agent id.
pub fn is_root(host: Host, input: &Value) -> bool {
    let proven = host != Host::Antigravity || input["conversation_id"].as_str().is_some_and(|id| Some(id) == input["root_conversation_id"].as_str());
    proven && input["is_subagent"].as_bool() != Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_10_real_copilot_fixture_is_normalised() {
        let raw = include_str!("../tests/fixtures/host-hooks/copilot-pre-mcp.json");
        let v = input(Host::Copilot, raw).unwrap();
        assert_eq!(v["tool_name"], "delphi-search_kb");
        assert_eq!(v["tool_input"]["query"], "probe");
    }

    #[test]
    fn host_10_copilot_path_arguments_are_normalised_for_capture() {
        let raw = include_str!("../tests/fixtures/host-hooks/copilot-pre-tool.json");
        let v = input(Host::Copilot, raw).unwrap();
        assert_eq!(v["tool_name"], "Read");
        assert_eq!(v["tool_input"]["file_path"], "/tmp/private/.env");
    }

    #[test]
    fn host_10_real_antigravity_fixture_is_normalised() {
        let raw = include_str!("../tests/fixtures/host-hooks/antigravity-pre-mcp.json");
        let v = input(Host::Antigravity, raw).unwrap();
        assert_eq!(v["tool_name"], "call_mcp_tool");
        assert_eq!(v["tool_input"]["ToolName"], "list_roles");
    }

    #[test]
    fn host_8_host_10_antigravity_pascal_case_arguments_and_response_are_normalised() {
        let raw = include_str!("../tests/fixtures/host-hooks/antigravity-pre-tool.json");
        let v = input(Host::Antigravity, raw).unwrap();
        assert_eq!(v["tool_name"], "Read");
        assert_eq!(v["tool_input"]["Path"], "/private/tmp/scratch/outside/estuary.md");
        assert_eq!(v["tool_input"]["file_path"], "/private/tmp/scratch/outside/estuary.md");
        assert!(v["tool_response"]["stdout"].is_null(), "nothing has run yet");

        let failed = input(Host::Antigravity, include_str!("../tests/fixtures/host-hooks/antigravity-post-mcp-error.json")).unwrap();
        assert_eq!(failed["tool_response"]["stdout"], "");
        assert!(failed["tool_response"]["error"].as_str().unwrap().contains("verdict: failed:"));
        assert_eq!(Host::Antigravity.after_tool(&failed, "text"), None, "an answer would hide the error");

        let command = input(Host::Antigravity, r#"{"toolCall":{"name":"run_command","args":{"CommandLine":"printf hi"}}}"#).unwrap();
        assert_eq!(command["tool_input"]["command"], "printf hi");

        let search = input(Host::Antigravity, r#"{"toolCall":{"name":"search_web","args":{"query":"probe"}}}"#).unwrap();
        assert_eq!(search["tool_name"], "search_web");
    }

    #[test]
    fn host_15_session_fields_are_normalised() {
        let copilot = input(Host::Copilot, r#"{"sessionId":"copilot-1","cwd":"/repo"}"#).unwrap();
        assert_eq!(copilot["session_id"], "copilot-1");
        assert_eq!(copilot["cwd"], "/repo");
        assert_eq!(copilot["is_subagent"], false);

        let antigravity = input(Host::Antigravity, r#"{"conversationId":"agy-1","rootConversationId":"agy-1","cwd":"/repo"}"#).unwrap();
        assert_eq!(antigravity["session_id"], "agy-1");
        assert_eq!(antigravity["cwd"], "/repo");
        assert_eq!(antigravity["is_subagent"], false);
    }
}
