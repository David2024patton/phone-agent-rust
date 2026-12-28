//! The JSON-RPC 2.0 wire helpers: building requests and
//! notifications, reading a tools/list result into tool
//! records, and flattening a tools/call result's content
//! into text. Pure functions, so the protocol shape is
//! testable without any transport.

use serde_json::{json, Value};

use crate::models::McpToolInfo;

/// Build one request line: jsonrpc, id, method, params.
pub fn build_request(id: i64, method: &str, params: &Value) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params,
    })
    .to_string()
}

/// Build one notification line: jsonrpc, method, empty
/// params object, no id.
pub fn build_notification(method: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "method": method,
        "params": {},
    })
    .to_string()
}

/// The plain message of a response's error object, when
/// the response carries one.
pub fn error_message(response: &Value) -> Option<String> {
    let err = response.get("error")?;
    let message = err
        .get("message")
        .and_then(|m| m.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| err.to_string());
    Some(message)
}

/// Read a tools/list result into tool records. Entries
/// without a name are dropped; a missing description
/// reads as empty and a missing schema as an empty
/// object, exactly the original's tolerance.
pub fn parse_tools(result: Option<&Value>) -> Vec<McpToolInfo> {
    let Some(arr) = result
        .and_then(|r| r.get("tools"))
        .and_then(|t| t.as_array())
    else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|el| {
            let name = el.get("name")?.as_str()?.to_string();
            Some(McpToolInfo {
                name,
                description: el
                    .get("description")
                    .and_then(|d| d.as_str())
                    .unwrap_or("")
                    .to_string(),
                input_schema: el.get("inputSchema").cloned().unwrap_or_else(|| json!({})),
            })
        })
        .collect()
}

/// Flatten a tools/call result's content into text: the
/// text of each text block, one per line; a block with no
/// text rides as its JSON. An absent content reads as the
/// original's "(empty response)".
pub fn content_to_text(content: Option<&Value>) -> String {
    match content {
        None => "(empty response)".to_string(),
        Some(Value::Array(blocks)) => {
            let lines: Vec<String> = blocks
                .iter()
                .filter_map(|el| {
                    el.get("text")
                        .and_then(|t| t.as_str())
                        .map(str::to_string)
                        .or_else(|| Some(el.to_string()))
                })
                .collect();
            if lines.is_empty() {
                content.map(|c| c.to_string()).unwrap_or_default()
            } else {
                lines.join("\n")
            }
        }
        Some(Value::Object(_)) => content
            .and_then(|c| c.get("text"))
            .and_then(|t| t.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| content.map(|c| c.to_string()).unwrap_or_default()),
        Some(other) => other.to_string(),
    }
}

/// Guarantee the schema shape providers require: an
/// object type at the root. The original's
/// normalizeMcpSchema, rule for rule.
pub fn normalize_schema(raw: &Value) -> Value {
    match raw.as_object() {
        Some(obj) if obj.is_empty() => json!({"type": "object", "properties": {}}),
        Some(obj) if obj.contains_key("type") => raw.clone(),
        Some(obj) => {
            let mut out = serde_json::Map::new();
            out.insert("type".to_string(), json!("object"));
            for (k, v) in obj {
                out.insert(k.clone(), v.clone());
            }
            Value::Object(out)
        }
        None => json!({"type": "object", "properties": {}}),
    }
}

/// Extract `resource_metadata="..."` from a
/// WWW-Authenticate challenge value, when present.
pub fn resource_metadata_from_challenge(www_authenticate: Option<&str>) -> Option<String> {
    let value = www_authenticate?;
    let marker = "resource_metadata=\"";
    let start = value.find(marker)? + marker.len();
    let end = value[start..].find('"')? + start;
    Some(value[start..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_and_notification_shapes() {
        let req: Value = serde_json::from_str(&build_request(3, "tools/list", &json!({}))).unwrap();
        assert_eq!(req["jsonrpc"], "2.0");
        assert_eq!(req["id"], 3);
        assert_eq!(req["method"], "tools/list");
        let note: Value =
            serde_json::from_str(&build_notification("notifications/initialized")).unwrap();
        assert!(note.get("id").is_none());
        assert_eq!(note["method"], "notifications/initialized");
    }

    #[test]
    fn parse_tools_tolerates_missing_fields() {
        let result = json!({"tools": [
            {"name": "read", "description": "Reads", "inputSchema": {"type": "object"}},
            {"name": "bare"},
            {"description": "no name"}
        ]});
        let tools = parse_tools(Some(&result));
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[1].description, "");
        assert_eq!(tools[1].input_schema, json!({}));
        assert!(parse_tools(None).is_empty());
    }

    #[test]
    fn content_flattens_text_blocks() {
        let content = json!([
            {"type": "text", "text": "one"},
            {"type": "text", "text": "two"},
            {"type": "image", "data": "x"}
        ]);
        assert_eq!(
            content_to_text(Some(&content)),
            "one\ntwo\n{\"data\":\"x\",\"type\":\"image\"}"
        );
        assert_eq!(content_to_text(None), "(empty response)");
    }

    #[test]
    fn schema_normalization_adds_object_type() {
        assert_eq!(
            normalize_schema(&json!({})),
            json!({"type": "object", "properties": {}})
        );
        assert_eq!(
            normalize_schema(&json!({"properties": {}})),
            json!({"type": "object", "properties": {}})
        );
        let typed = json!({"type": "object", "properties": {}});
        assert_eq!(normalize_schema(&typed), typed);
    }

    #[test]
    fn challenge_metadata_extracts() {
        assert_eq!(
            resource_metadata_from_challenge(Some(
                "Bearer resource_metadata=\"https://e.invalid/meta\", scope=\"x\""
            )),
            Some("https://e.invalid/meta".to_string())
        );
        assert_eq!(resource_metadata_from_challenge(Some("Bearer")), None);
        assert_eq!(resource_metadata_from_challenge(None), None);
    }

    #[test]
    fn error_message_reads_the_error_object() {
        let resp = json!({"error": {"code": -1, "message": "nope"}});
        assert_eq!(error_message(&resp), Some("nope".to_string()));
        assert_eq!(error_message(&json!({"result": {}})), None);
    }
}
