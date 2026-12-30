//! What a stand-in carrier prints. For Claude Code and Copilot it is a recording of the real program (beside this file: one run of each on
//! an invented text, ids and paths left out) with the model, the answer and the token counts put in place. Antigravity has no recording
//! yet: its line is a guess, and proves nothing about the real one.

use serde_json::{json, Value};
use std::path::Path;

/// Shell lines that print a finished read, for the end of a stand-in's script. `None` leaves out what the carrier would report.
pub fn prints(dir: &Path, carrier: &str, model: Option<&str>, answer: &str, tokens: Option<(u64, u64)>) -> String {
    let said = match carrier {
        "claude" => claude(model, answer, tokens),
        "copilot" => copilot(model, answer, tokens),
        _ => {
            let mut line = json!({"response": answer});
            if let Some(model) = model {
                line["model"] = json!(model);
            }
            if let Some((into, out)) = tokens {
                line["usage"] = json!({"input_tokens": into, "output_tokens": out});
            }
            line.to_string()
        }
    };
    let file = dir.join(format!("{carrier}-says-{}", delphi_next::library::sha256_hex(said.as_bytes())));
    std::fs::write(&file, said).unwrap();
    let mut lines = format!("cat '{}'\n", file.display());
    if let (true, Some((into, out))) = (carrier == "copilot", tokens) {
        // The real one writes its counts to the file it is told.
        let mut usage: Value = serde_json::from_str(include_str!("copilot-usage.json")).unwrap();
        usage["modelMetrics"] = json!({model.unwrap_or("m"): {"usage": {"inputTokens": into, "outputTokens": out, "cacheReadTokens": 0, "cacheWriteTokens": 0, "reasoningTokens": 0}}});
        let counts = file.with_extension("usage");
        std::fs::write(&counts, usage.to_string()).unwrap();
        lines.push_str(&format!("while [ $# -gt 0 ]; do\n[ \"$1\" = --usage-output-file ] && cp '{}' \"$2\"\nshift\ndone\n", counts.display()));
    }
    lines
}

fn claude(model: Option<&str>, answer: &str, tokens: Option<(u64, u64)>) -> String {
    let mut said: Vec<Value> = serde_json::from_str(include_str!("claude-answer.json")).unwrap();
    if model.is_none() {
        said.retain(|v| v["type"] != "assistant");
    }
    for v in &mut said {
        if v["type"] == "assistant" {
            v["message"]["model"] = json!(model);
        }
        if v["type"] == "result" {
            v["result"] = json!(answer);
            v["modelUsage"] = model.map_or(json!({}), |m| json!({m: {}}));
            match tokens {
                Some((into, out)) => v["usage"] = json!({"input_tokens": into, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0, "output_tokens": out}),
                None => drop(v.as_object_mut().unwrap().remove("usage")),
            }
        }
    }
    Value::from(said).to_string()
}

fn copilot(model: Option<&str>, answer: &str, tokens: Option<(u64, u64)>) -> String {
    let mut said: Vec<Value> = include_str!("copilot-answer.jsonl").lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let last = said.iter().rposition(|v| v["type"] == "assistant.message").unwrap();
    said[last]["data"]["content"] = json!(answer);
    for (i, v) in said.iter_mut().enumerate().filter(|(_, v)| v["type"] == "assistant.message") {
        let data = v["data"].as_object_mut().unwrap();
        match model {
            Some(m) => data.insert("model".into(), json!(m)),
            None => data.remove("model"),
        };
        match tokens {
            Some((_, out)) => data.insert("outputTokens".into(), json!(if i == last { out } else { 0 })),
            None => data.remove("outputTokens"),
        };
    }
    said.iter().map(|v| format!("{v}\n")).collect()
}
