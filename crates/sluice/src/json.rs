//! sluice's JSON documents as it prints them: each object's keys in order,
//! at every depth.
//!
//! LiveStore's Rust client, which the drive's store takes, turns on
//! serde_json's `preserve_order` in sluice's build, so a document built as a
//! `serde_json::Value` keeps its keys in the order it was built. sluice
//! prints each with its keys sorted, as it did before, so its outputs are
//! byte for byte as they were (design D8 of the change
//! `sluice-keeps-a-store-for-each-drive-its-host-serves`).

use serde_json::Value;

/// `value` with each object's keys sorted, at every depth.
pub fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|a, b| a.0.cmp(b.0));
            Value::Object(
                entries
                    .into_iter()
                    .map(|(key, value)| (key.clone(), sorted(value)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

/// `value` printed over several lines, its keys sorted.
pub fn pretty(value: &Value) -> serde_json::Result<String> {
    serde_json::to_string_pretty(&sorted(value))
}

/// `value` printed on one line, its keys sorted.
pub fn line(value: &Value) -> String {
    sorted(value).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_objects_keys_are_printed_in_order() {
        let mut built = serde_json::Map::new();
        built.insert("zebra".into(), json!(1));
        built.insert("apple".into(), json!([{ "y": 1, "b": 2 }]));
        let value = Value::Object(built);
        assert_eq!(line(&value), r#"{"apple":[{"b":2,"y":1}],"zebra":1}"#);
        assert_eq!(
            pretty(&value).unwrap(),
            "{\n  \"apple\": [\n    {\n      \"b\": 2,\n      \"y\": 1\n    }\n  ],\n  \"zebra\": 1\n}"
        );
    }
}
