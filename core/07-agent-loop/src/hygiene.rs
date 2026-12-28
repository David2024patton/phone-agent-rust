//! Pre-request history hygiene (NG17, Phase 18 step 6):
//! a one-for-one port of the original's ContextHygiene.
//!
//! Every model round, the sent copy of the history is
//! shrunk before the request is built: the newest few
//! tool results stay verbatim, older tool results over
//! the named char cap are truncated head and tail with a
//! marker that names the `read_tool_output` recovery
//! tool, and images past the named budget are evicted
//! newest to oldest with the original's two exemptions
//! (the newest user message, and the freshest tool
//! batch) kept whole and counted against the budget.
//!
//! The transform is pure and runs on a clone: stored
//! messages, and everything the UI renders from them,
//! keep the full text and every image. Saved image
//! files are never deleted; eviction only changes what
//! this one request carries.
//!
//! Ordering with compaction: hygiene runs per round on
//! the sent copy inside `call_model_payload`, after any
//! compaction has already folded the stored history, and
//! the token estimate for the step is taken from the
//! shrunk copy, so the two shrinkers never double-count.
//! The compaction fold set itself is built from stored
//! messages, exactly as before this module existed.

use pa_config::Settings;
use serde_json::{json, Value};

/// The recovery tool's name, exactly as the original's.
pub const READ_TOOL_OUTPUT_NAME: &str = "read_tool_output";

/// The partial-keep note, verbatim from the original.
pub const PARTIAL_IMAGE_NOTE: &str = "Some attachments are omitted from this request's older-image budget. Saved image files were not deleted; request the image_id again if needed.";

/// The exhausted-quota note, verbatim from the original.
pub const EXHAUSTED_IMAGE_NOTE: &str = "This older attachment is omitted from the current request only. Its saved image file was not deleted; request image_id again before making visual claims.";

/// The no-bytes note, verbatim from the original.
pub const NO_IMAGE_BYTES_NOTE: &str = "No image bytes are included in this request. Saved metadata is listed separately and is not visual evidence.";

/// What one shrink did, for the trail and the pulse:
/// how many tool results were truncated and how many
/// images were evicted from the sent copy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HygieneReport {
    /// Tool results whose text was truncated.
    pub truncated_tools: usize,
    /// Images removed from the sent copy.
    pub evicted_images: usize,
}

// -- UTF-16 helpers --------------------------------------
// The original works on Kotlin strings, whose length
// and take are UTF-16 code units. These helpers keep
// the arithmetic identical, astral characters included.

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn utf16_take(text: &str, units: usize) -> String {
    let all: Vec<u16> = text.encode_utf16().collect();
    let end = units.min(all.len());
    String::from_utf16_lossy(&all[..end])
}

fn utf16_take_last(text: &str, units: usize) -> String {
    let all: Vec<u16> = text.encode_utf16().collect();
    let start = all.len().saturating_sub(units);
    String::from_utf16_lossy(&all[start..])
}

fn is_high(unit: u16) -> bool {
    (0xD800..0xDC00).contains(&unit)
}

fn is_low(unit: u16) -> bool {
    (0xDC00..0xE000).contains(&unit)
}

// -- Message shape helpers -------------------------------

fn role_of(message: &Value) -> &str {
    message.get("role").and_then(|r| r.as_str()).unwrap_or("")
}

/// The message's text: our stored shape carries it in
/// `content` as a plain string; a `text` field is read
/// as a fallback so older shapes still shrink.
fn text_of(message: &Value) -> Option<String> {
    if let Some(text) = message.get("content").and_then(|c| c.as_str()) {
        return Some(text.to_owned());
    }
    message
        .get("text")
        .and_then(|c| c.as_str())
        .map(str::to_owned)
}

fn set_text(message: &mut Value, text: String) {
    if message.get("content").and_then(|c| c.as_str()).is_some() {
        message["content"] = Value::String(text);
    } else if message.get("text").is_some() {
        message["text"] = Value::String(text);
    } else {
        message["content"] = Value::String(text);
    }
}

fn tool_call_id_of(message: &Value) -> Option<String> {
    message
        .get("tool_call_id")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
}

/// How many images one message carries, and where: a
/// content parts array counts its image parts; otherwise
/// an `images` or `image_data` array counts its entries.
fn image_count(message: &Value) -> usize {
    if let Some(parts) = message.get("content").and_then(|c| c.as_array()) {
        return parts.iter().filter(|p| is_image_part(p)).count();
    }
    for key in ["images", "image_data"] {
        if let Some(rows) = message.get(key).and_then(|v| v.as_array()) {
            return rows.len();
        }
    }
    0
}

fn is_image_part(part: &Value) -> bool {
    let kind = part.get("type").and_then(|t| t.as_str()).unwrap_or("");
    kind == "image" || kind == "image_url" || kind == "input_image"
}

/// Keep only the last `keep` images on one message,
/// dropping the rest from whichever carrier holds them.
fn keep_last_images(message: &mut Value, keep: usize) {
    if let Some(parts) = message.get_mut("content").and_then(|c| c.as_array_mut()) {
        let total = parts.iter().filter(|p| is_image_part(p)).count();
        let mut to_drop = total.saturating_sub(keep);
        parts.retain(|p| {
            if is_image_part(p) && to_drop > 0 {
                to_drop -= 1;
                false
            } else {
                true
            }
        });
        return;
    }
    for key in ["images", "image_data"] {
        if let Some(rows) = message.get_mut(key).and_then(|v| v.as_array_mut()) {
            let drop = rows.len().saturating_sub(keep);
            rows.drain(..drop);
            return;
        }
    }
}

/// The image-inspection envelope in a tool result's
/// text, when the text is a JSON object carrying an
/// `image_attached` claim (the original's
/// ImageInspectionDelivery shape).
fn envelope_of(text: &str) -> Option<serde_json::Map<String, Value>> {
    let value: Value = serde_json::from_str(text).ok()?;
    let object = value.as_object()?;
    if object.contains_key("image_attached") {
        Some(object.clone())
    } else {
        None
    }
}

/// Rewrite an evicted message the way the original's
/// ImageInspectionDelivery.update does: an envelope text
/// has its claim flipped to not attached, with the
/// context error and the note as its message; any other
/// text gains the note so the model can read why the
/// image is gone. A kept message is never rewritten.
fn mark_evicted(message: &mut Value, error: &str, note: &str) {
    let Some(text) = text_of(message) else {
        return;
    };
    if let Some(mut body) = envelope_of(&text) {
        let was_included = body
            .get("image_attached")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let metadata = body
            .get("attached_image")
            .filter(|v| !v.is_null())
            .cloned()
            .or_else(|| body.get("available_image").cloned())
            .unwrap_or(Value::Null);
        body.insert("ok".to_owned(), json!(false));
        body.insert("image_attached".to_owned(), json!(false));
        body.insert("delivered".to_owned(), json!(false));
        body.insert("error".to_owned(), json!(error));
        body.insert("attached_image".to_owned(), Value::Null);
        body.insert("available_image".to_owned(), metadata);
        body.insert("attached_bytes".to_owned(), json!(0));
        body.insert("context_status".to_owned(), json!("omitted"));
        if was_included {
            body.insert("message".to_owned(), json!(note));
        }
        set_text(message, Value::Object(body).to_string());
    } else if !note.is_empty() {
        let next = if text.is_empty() {
            note.to_owned()
        } else {
            format!("{text}\n\n{note}")
        };
        set_text(message, next);
    }
}

// -- The shrink ------------------------------------------

/// Truncate one stale tool text exactly as the
/// original: head and tail each keep
/// `max((max_chars - marker length) / 2, 64)` UTF-16
/// units, joined by the marker, whose truncated count
/// is the loose `length - max_chars` and whose recovery
/// sentence names the tool call id as a JSON string,
/// or is absent when there is no id.
pub fn truncate_tool_text(text: &str, max_chars: usize, tool_call_id: Option<&str>) -> String {
    let recovery = match tool_call_id {
        Some(id) => format!(
            " Use read_tool_output with tool_call_id={} and offset/limit to retrieve omitted text.",
            serde_json::to_string(id).unwrap_or_else(|_| format!("\"{id}\""))
        ),
        None => String::new(),
    };
    let length = utf16_len(text);
    let marker = format!(
        "\n[truncated {} chars of tool output.{}]\n",
        length.saturating_sub(max_chars),
        recovery
    );
    let keep = ((max_chars as i64 - utf16_len(&marker) as i64) / 2).max(64) as usize;
    format!(
        "{}{}{}",
        utf16_take(text, keep),
        marker,
        utf16_take_last(text, keep)
    )
}

/// Shrink one sent copy of the history under the named
/// settings. When the hygiene switch is off the copy
/// rides unchanged and the report is empty.
pub fn shrink_tool_results(messages: &[Value], settings: &Settings) -> (Vec<Value>, HygieneReport) {
    let mut report = HygieneReport::default();
    if !settings.context_hygiene_enabled {
        return (messages.to_vec(), report);
    }
    let recent_full = settings.hygiene_recent_full_tool_results as usize;
    let max_chars = settings.hygiene_stale_tool_max_chars as usize;
    let max_images = settings.hygiene_max_context_images as usize;

    let tool_indices: Vec<usize> = messages
        .iter()
        .enumerate()
        .filter(|(_, m)| role_of(m) == "tool")
        .map(|(i, _)| i)
        .collect();
    let keep_full: std::collections::HashSet<usize> = tool_indices
        .iter()
        .rev()
        .take(recent_full)
        .copied()
        .collect();

    // The freshest tool batch: the tool results whose
    // ids belong to the newest assistant message that
    // carries tool calls.
    // The newest assistant message, whatever it carries:
    // only when it carries tool calls is there a fresh
    // batch at all (the original reads the same message).
    let fresh_ids: std::collections::HashSet<String> = messages
        .iter()
        .rev()
        .find(|m| role_of(m) == "assistant")
        .and_then(|m| m.get("tool_calls"))
        .and_then(|v| v.as_array())
        .map(|calls| {
            calls
                .iter()
                .filter_map(|c| {
                    c.get("id")
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                        .or_else(|| {
                            c.get("function")
                                .and_then(|f| f.get("id"))
                                .and_then(|v| v.as_str())
                                .map(str::to_owned)
                        })
                })
                .collect()
        })
        .unwrap_or_default();

    let latest_user = messages.iter().rposition(|m| role_of(m) == "user");

    let mut out: Vec<Value> = messages.to_vec();
    let mut kept_images: usize = 0;
    for index in (0..out.len()).rev() {
        let count = image_count(&out[index]);
        if count == 0 {
            // A text claim of an attached image with no
            // bytes in this request is marked omitted,
            // never left standing as visual evidence.
            if let Some(text) = text_of(&out[index]) {
                if let Some(body) = envelope_of(&text) {
                    if body
                        .get("image_attached")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        mark_evicted(
                            &mut out[index],
                            "attachment_unavailable",
                            NO_IMAGE_BYTES_NOTE,
                        );
                    }
                }
            }
            continue;
        }
        let is_latest_user = Some(index) == latest_user;
        let is_fresh_tool = role_of(&out[index]) == "tool"
            && tool_call_id_of(&out[index])
                .map(|id| fresh_ids.contains(&id))
                .unwrap_or(false);
        if is_latest_user || is_fresh_tool {
            kept_images += count;
            continue;
        }
        let quota = max_images.saturating_sub(kept_images);
        if quota >= count {
            kept_images += count;
        } else if quota > 0 {
            keep_last_images(&mut out[index], quota);
            kept_images += quota;
            report.evicted_images += count - quota;
            mark_evicted(
                &mut out[index],
                "not_in_current_context",
                PARTIAL_IMAGE_NOTE,
            );
        } else {
            keep_last_images(&mut out[index], 0);
            report.evicted_images += count;
            mark_evicted(
                &mut out[index],
                "not_in_current_context",
                EXHAUSTED_IMAGE_NOTE,
            );
        }
    }

    for (index, message) in out.iter_mut().enumerate() {
        if role_of(message) != "tool" || keep_full.contains(&index) {
            continue;
        }
        let Some(text) = text_of(message) else {
            continue;
        };
        if utf16_len(&text) <= max_chars {
            continue;
        }
        let id = tool_call_id_of(message);
        let shrunk = truncate_tool_text(&text, max_chars, id.as_deref());
        set_text(message, shrunk);
        report.truncated_tools += 1;
    }
    (out, report)
}

/// The model-facing slice, the original's `forModel`:
/// from the last compaction summary onward, shrunk.
/// Both summary prefixes are recognized: the original's
/// and ours, since our stored summaries carry ours.
pub fn for_model(messages: &[Value], settings: &Settings) -> (Vec<Value>, HygieneReport) {
    let last_summary = messages.iter().rposition(|m| {
        role_of(m) == "system"
            && text_of(m)
                .map(|t| {
                    t.starts_with("[Auto-compacted context: summary of the earlier conversation]")
                        || t.starts_with("[Summary of earlier conversation]")
                })
                .unwrap_or(false)
    });
    let sliced: &[Value] = match last_summary {
        Some(index) => &messages[index..],
        None => messages,
    };
    shrink_tool_results(sliced, settings)
}

// -- read_tool_output ------------------------------------

/// The recovery tool's schema, in the OpenAI function
/// shape every other family offers, with the original's
/// description and parameter words.
pub fn read_tool_output_schema(settings: &Settings) -> Value {
    json!({
        "type": "function",
        "function": {
            "name": READ_TOOL_OUTPUT_NAME,
            "description": "Read an earlier tool result from this chat, including text omitted from model context. Page by character offset/limit.",
            "parameters": {
                "type": "object",
                "properties": {
                    "tool_call_id": {
                        "type": "string",
                        "description": "Tool call ID shown in the truncated-output notice."
                    },
                    "offset": {
                        "type": "integer",
                        "description": "1-based character offset. Default 1."
                    },
                    "limit": {
                        "type": "integer",
                        "description": format!("Characters per page (1..{}). Default {}.", settings.read_tool_output_max_limit, settings.read_tool_output_default_limit)
                    }
                },
                "required": ["tool_call_id"]
            }
        }
    })
}

/// True when a tool name is the recovery tool's.
pub fn is_read_tool_output(name: &str) -> bool {
    name == READ_TOOL_OUTPUT_NAME
}

/// Run one `read_tool_output` call against the stored
/// messages of its own chat. `in_chat` is false when the
/// run carries no chat, the original's first refusal.
/// Failures come back as `Err` carrying the original's
/// exact failure strings; the caller feeds the string
/// back as the call's error result, the way the
/// original's ToolFailure lands.
pub fn read_tool_output(
    stored: &[Value],
    in_chat: bool,
    arguments: &Value,
    settings: &Settings,
) -> Result<String, String> {
    if !in_chat {
        return Err("Tool output is only available inside its chat.".to_owned());
    }
    let id = arguments
        .get("tool_call_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Missing required argument: tool_call_id".to_owned())?;
    let offset = arguments
        .get("offset")
        .and_then(|v| v.as_i64())
        .unwrap_or(1);
    let limit = arguments
        .get("limit")
        .and_then(|v| v.as_i64())
        .unwrap_or(settings.read_tool_output_default_limit as i64);
    if offset < 1 {
        return Err("offset must be greater than 0.".to_owned());
    }
    let max_limit = settings.read_tool_output_max_limit as i64;
    if limit < 1 || limit > max_limit {
        return Err(format!("limit must be between 1 and {max_limit}."));
    }
    let output = stored
        .iter()
        .filter(|m| role_of(m) == "tool")
        .find(|m| tool_call_id_of(m).as_deref() == Some(id))
        .and_then(|m| text_of(m))
        .ok_or_else(|| "No tool output with that ID exists in this chat.".to_owned())?;
    let units: Vec<u16> = output.encode_utf16().collect();
    let total = units.len() as i64;
    if offset > total {
        return Ok(format!(
            "[offset {offset} is beyond end of output: {total} chars]"
        ));
    }
    let mut start = (offset - 1) as usize;
    if start > 0 && is_low(units[start]) && is_high(units[start - 1]) {
        start -= 1;
    }
    let mut end = ((start as i64 + limit).min(total)) as usize;
    if end < units.len() && is_high(units[end - 1]) && is_low(units[end]) {
        end += 1;
    }
    let page = String::from_utf16_lossy(&units[start..end]);
    let footer = format!(
        "\n[showing chars {}..{} of {}{}]",
        start + 1,
        end,
        total,
        if end < units.len() {
            format!("; next offset={}", end + 1)
        } else {
            String::new()
        }
    );
    Ok(format!("{page}{footer}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    fn tool(id: &str, text: String) -> Value {
        json!({"role": "tool", "tool_call_id": id, "content": text})
    }

    #[test]
    fn recent_tool_results_stay_intact() {
        let history: Vec<Value> = (1..=3)
            .map(|i| tool(&format!("c{i}"), format!("full-{i}-{}", "x".repeat(2000))))
            .collect();
        let (out, report) = shrink_tool_results(&history, &settings());
        assert_eq!(report.truncated_tools, 0);
        for (a, b) in history.iter().zip(out.iter()) {
            assert_eq!(a, b);
        }
    }

    #[test]
    fn stale_tool_dumps_are_truncated_with_recovery_marker() {
        let stale = tool("old", format!("START-{}-END", "y".repeat(20_000)));
        let mut history = vec![json!({"role": "user", "content": "go"}), stale];
        for i in 1..=6 {
            history.push(tool(&format!("n{i}"), format!("keep-{i}")));
        }
        let (out, report) = shrink_tool_results(&history, &settings());
        assert_eq!(report.truncated_tools, 1);
        let text = out[1]["content"].as_str().unwrap();
        assert!(text.contains("truncated 16010 chars of tool output."));
        assert!(text.contains("read_tool_output"));
        assert!(text.contains("tool_call_id=\"old\""));
        assert!(text.starts_with("START-"));
        assert!(text.ends_with("-END"));
        assert!(text.len() < 20_010);
        assert_eq!(out[2]["content"], "keep-1");
        // Stored copy untouched.
        assert_eq!(history[1]["content"].as_str().unwrap().len(), 20_010);
    }

    #[test]
    fn truncation_without_id_has_no_recovery_sentence() {
        let mut message = tool("x", "z".repeat(9_000));
        message.as_object_mut().unwrap().remove("tool_call_id");
        let text = truncate_tool_text(message["content"].as_str().unwrap(), 4_000, None);
        assert!(text.contains("[truncated 5000 chars of tool output.]"));
        assert!(!text.contains("read_tool_output"));
    }

    #[test]
    fn non_tool_messages_are_never_truncated() {
        let history = vec![json!({"role": "assistant", "content": "a".repeat(50_000)})];
        let (out, _) = shrink_tool_results(&history, &settings());
        assert_eq!(out[0], history[0]);
    }

    #[test]
    fn switch_off_leaves_the_copy_whole() {
        let mut s = settings();
        s.context_hygiene_enabled = false;
        let mut history = vec![tool("old", "y".repeat(20_000))];
        for i in 1..=6 {
            history.push(tool(&format!("n{i}"), "keep".to_owned()));
        }
        let (out, report) = shrink_tool_results(&history, &s);
        assert_eq!(report, HygieneReport::default());
        assert_eq!(out, history);
    }

    #[test]
    fn evicts_older_images_past_the_budget() {
        let img = json!({"type": "image_url", "image_url": {"url": "data:x"}});
        let history: Vec<Value> = (1..=6)
            .map(|i| {
                json!({"role": "tool", "tool_call_id": format!("c{i}"),
                        "content": [{"type": "text", "text": format!("result {i}")}, img]})
            })
            .collect();
        // Text rides in a part here, so count eviction by parts.
        let (out, report) = shrink_tool_results(&history, &settings());
        assert_eq!(report.evicted_images, 4);
        for (i, m) in out.iter().enumerate() {
            let parts = m["content"].as_array().unwrap();
            let images = parts.iter().filter(|p| is_image_part(p)).count();
            assert_eq!(images, if i >= 4 { 1 } else { 0 }, "message {i}");
        }
    }

    #[test]
    fn newest_user_images_and_fresh_batch_are_exempt_and_counted() {
        let img = |tag: &str| json!({"name": tag});
        let older = json!({"role": "user", "content": "earlier",
                           "images": [img("o1"), img("o2"), img("o3")]});
        let reply = json!({"role": "assistant", "content": "seen"});
        let newest = json!({"role": "user", "content": "describe these",
                            "images": [img("n1"), img("n2"), img("n3"), img("n4"), img("n5")]});
        let (out, report) = shrink_tool_results(&[older, reply, newest], &settings());
        assert_eq!(out[2]["images"].as_array().unwrap().len(), 5);
        assert_eq!(out[0]["images"].as_array().unwrap().len(), 0);
        assert_eq!(report.evicted_images, 3);
        assert!(out[0]["content"]
            .as_str()
            .unwrap()
            .contains(EXHAUSTED_IMAGE_NOTE));
    }

    #[test]
    fn fresh_tool_batch_images_all_reach_the_next_request() {
        let calls: Vec<Value> = (1..=4)
            .map(|i| json!({"id": format!("image-{i}"), "name": "view_chat_image"}))
            .collect();
        let mut history = vec![json!({"role": "assistant", "content": "",
                                      "tool_calls": calls})];
        for i in 1..=4 {
            history.push(json!({"role": "tool", "tool_call_id": format!("image-{i}"),
                                "content": "ok", "images": [json!({"name": format!("i{i}")})]}));
        }
        let (out, report) = shrink_tool_results(&history, &settings());
        assert_eq!(report.evicted_images, 0);
        let kept: usize = out.iter().map(|m| image_count(m)).sum();
        assert_eq!(kept, 4);
        // Once a plain assistant reply lands, the batch is
        // no longer fresh and the budget applies.
        let mut later = history.clone();
        later.push(json!({"role": "assistant", "content": "Finished inspecting"}));
        let (out2, _) = shrink_tool_results(&later, &settings());
        let kept2: usize = out2.iter().map(|m| image_count(m)).sum();
        assert_eq!(kept2, 2);
    }

    #[test]
    fn partial_keep_takes_the_last_images_with_the_partial_note() {
        let history = vec![
            json!({"role": "tool", "tool_call_id": "a", "content": "one",
                   "images": [json!({"name": "first"}), json!({"name": "second"})]}),
            json!({"role": "tool", "tool_call_id": "b", "content": "two",
                   "images": [json!({"name": "third"})]}),
        ];
        let (out, report) = shrink_tool_results(&history, &settings());
        // Newest tool keeps its 1 (quota 2 to 1), older
        // keeps its last 1 of 2 with the partial note.
        assert_eq!(report.evicted_images, 1);
        let kept = out[0]["images"].as_array().unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0]["name"], "second");
        assert!(out[0]["content"]
            .as_str()
            .unwrap()
            .contains(PARTIAL_IMAGE_NOTE));
    }

    #[test]
    fn evicted_envelope_flips_the_attachment_claim() {
        let envelope = json!({"ok": true, "image_attached": true,
                              "attached_image": {"image_id": "img_one"}})
        .to_string();
        let history = vec![
            json!({"role": "tool", "tool_call_id": "t0", "content": envelope,
                   "images": [json!({"name": "x"})]}),
            json!({"role": "tool", "tool_call_id": "t1", "content": "a",
                   "images": [json!({"name": "y"})]}),
            json!({"role": "tool", "tool_call_id": "t2", "content": "b",
                   "images": [json!({"name": "z"})]}),
        ];
        let (out, _) = shrink_tool_results(&history, &settings());
        let body: Value = serde_json::from_str(out[0]["content"].as_str().unwrap()).unwrap();
        assert_eq!(body["image_attached"], false);
        assert_eq!(body["error"], "not_in_current_context");
        assert_eq!(body["context_status"], "omitted");
        assert!(body["message"].as_str().unwrap().contains("omitted"));
        // Stored copy still claims the attachment.
        assert!(
            history[0]["content"]
                .as_str()
                .unwrap()
                .contains("\"image_attached\":true")
                || history[0]["content"]
                    .as_str()
                    .unwrap()
                    .contains("\"image_attached\": true")
        );
    }

    #[test]
    fn for_model_starts_at_the_last_summary() {
        let history = vec![
            json!({"role": "user", "content": "old goal"}),
            json!({"role": "system", "content": "[Summary of earlier conversation]\nkept goal"}),
            json!({"role": "user", "content": "continue"}),
        ];
        let (out, _) = for_model(&history, &settings());
        assert_eq!(out.len(), 2);
        assert!(out[0]["content"].as_str().unwrap().contains("kept goal"));
        assert_eq!(out[1]["content"], "continue");
    }

    #[test]
    fn read_tool_output_pages_with_footer() {
        let stored = vec![tool(
            "old",
            format!("{}MIDDLE{}", "a".repeat(4_000), "b".repeat(4_000)),
        )];
        let s = settings();
        let first = read_tool_output(
            &stored,
            true,
            &json!({"tool_call_id": "old", "offset": 1, "limit": 4000}),
            &s,
        )
        .unwrap();
        assert!(
            first.ends_with("[showing chars 1..4000 of 8006; next offset=4001]"),
            "{first}"
        );
        let second = read_tool_output(
            &stored,
            true,
            &json!({"tool_call_id": "old", "offset": 4001, "limit": 4000}),
            &s,
        )
        .unwrap();
        assert!(second.starts_with("aMIDDLE") || second.contains("MIDDLE"));
        assert!(
            second.ends_with("[showing chars 4001..8000 of 8006; next offset=8001]"),
            "{second}"
        );
        let tail = read_tool_output(
            &stored,
            true,
            &json!({"tool_call_id": "old", "offset": 8001}),
            &s,
        )
        .unwrap();
        assert!(
            tail.ends_with("[showing chars 8001..8006 of 8006]"),
            "{tail}"
        );
    }

    #[test]
    fn read_tool_output_error_strings_are_the_originals() {
        let stored = vec![tool("old", "hello".to_owned())];
        let s = settings();
        assert_eq!(
            read_tool_output(&stored, false, &json!({"tool_call_id": "old"}), &s),
            Err("Tool output is only available inside its chat.".to_owned())
        );
        assert_eq!(
            read_tool_output(&stored, true, &json!({}), &s),
            Err("Missing required argument: tool_call_id".to_owned())
        );
        assert_eq!(
            read_tool_output(&stored, true, &json!({"tool_call_id": "nope"}), &s),
            Err("No tool output with that ID exists in this chat.".to_owned())
        );
        assert_eq!(
            read_tool_output(
                &stored,
                true,
                &json!({"tool_call_id": "old", "offset": 0}),
                &s
            ),
            Err("offset must be greater than 0.".to_owned())
        );
        assert_eq!(
            read_tool_output(
                &stored,
                true,
                &json!({"tool_call_id": "old", "limit": 12001}),
                &s
            ),
            Err("limit must be between 1 and 12000.".to_owned())
        );
        assert_eq!(
            read_tool_output(
                &stored,
                true,
                &json!({"tool_call_id": "old", "offset": 99}),
                &s
            ),
            Ok("[offset 99 is beyond end of output: 5 chars]".to_owned())
        );
    }

    #[test]
    fn read_tool_output_schema_carries_the_original_words() {
        let schema = read_tool_output_schema(&settings());
        assert_eq!(schema["function"]["name"], "read_tool_output");
        assert_eq!(
            schema["function"]["description"],
            "Read an earlier tool result from this chat, including text omitted from model context. Page by character offset/limit."
        );
        assert_eq!(
            schema["function"]["parameters"]["required"],
            json!(["tool_call_id"])
        );
    }
}
