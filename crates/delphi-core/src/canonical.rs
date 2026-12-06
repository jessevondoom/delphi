//! The canonical JSON form and its blake3 (`specs/005` §3.1): sorted keys, no whitespace, so the same payload hashes the
//! same wherever and however it was built or reloaded.
//!
//! An approval card's payload is bound by it (`delphi_engine::approval::payload_blake3` re-exports this function) and so
//! is a messenger envelope's content (`specs/001` §6E.2 item 2, [`crate::messenger`]). One implementation, so the two
//! can never drift.

use serde_json::Value;

/// Compact JSON with every object's keys sorted, whatever order the map held them in.
pub fn canonical_json(v: &Value, out: &mut String) {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(k).expect("string serializes"));
                out.push(':');
                canonical_json(&m[k.as_str()], out);
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical_json(x, out);
            }
            out.push(']');
        }
        other => out.push_str(&serde_json::to_string(other).expect("scalar serializes")),
    }
}

/// `blake3` of the canonical JSON of `payload`, as 64 lowercase hex characters.
pub fn payload_blake3(payload: &Value) -> String {
    let mut s = String::new();
    canonical_json(payload, &mut s);
    blake3::hash(s.as_bytes()).to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn key_order_and_whitespace_do_not_change_the_hash() {
        let a: Value = serde_json::from_str(r#"{ "b": [1, {"y": 2, "x": 1}], "a": "s" }"#).unwrap();
        let b = json!({"a": "s", "b": [1, {"x": 1, "y": 2}]});
        assert_eq!(payload_blake3(&a), payload_blake3(&b));
        let mut s = String::new();
        canonical_json(&a, &mut s);
        assert_eq!(s, r#"{"a":"s","b":[1,{"x":1,"y":2}]}"#);
        assert_eq!(payload_blake3(&a).len(), 64);
        assert_ne!(payload_blake3(&a), payload_blake3(&json!({"a": "t", "b": [1, {"x": 1, "y": 2}]})));
    }
}
