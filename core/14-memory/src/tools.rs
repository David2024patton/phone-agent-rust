//! The memory tool family contract for the agent loop: the
//! tool names, their schemas, and their approval classes.
//!
//! The class rationale, and it is a fence, not a label:
//! `remember` and `forget` are world-acting. A saved memory
//! is a standing fact that steers every later chat, and a
//! forgotten one is gone from all of them, so both change
//! the world outside the run's own state and ride the
//! approvals ladder like any other world-acting tool.
//! `memory_list` is phone-read: it reads saved facts off the
//! device. The scratchpad and todo tools are read-only class:
//! they are run-local working notes that change nothing
//! outside the run's own state inside the app, the same
//! reasoning that makes `calculate` read-only. Reading the
//! scratchpad is plainly a read; writing it only moves the
//! run's own scratch paper.

use serde_json::{json, Value};

/// The family name every memory tool reports.
const FAMILY: &str = "memory";

/// True when `name` is one of the memory family's tools.
pub fn is_memory_tool(name: &str) -> bool {
    memory_tool_class(name).is_some()
}

/// The (family, class wire word) for a memory tool, or
/// `None` when the name is not a memory tool. Class wire
/// words match the approvals ladder's vocabulary:
/// "world_acting", "phone_read", "read_only".
pub fn memory_tool_class(name: &str) -> Option<(&'static str, &'static str)> {
    let class = match name {
        "remember"
        | "forget"
        | "memory_organise"
        | "consolidate_memories"
        | "restore_originals" => "world_acting",
        "memory_list" | "consolidation_plans" => "phone_read",
        "memory_graph" | "scratchpad_write" | "scratchpad_read" | "todo_set" | "todo_list" => {
            "read_only"
        }
        _ => return None,
    };
    Some((FAMILY, class))
}

/// One tool entry in the OpenAI-style tools array shape.
fn tool(name: &str, description: &str, parameters: Value) -> Value {
    json!({
        "type": "function",
        "function": {
            "name": name,
            "description": description,
            "parameters": parameters,
        }
    })
}

/// An object schema with the given properties and required
/// names.
fn object_schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
    })
}

/// The memory family's tool schemas, as an OpenAI-style
/// tools array ready to hand to a brain.
pub fn memory_tool_schemas() -> Value {
    json!([
        tool(
            "remember",
            "Save a fact or experience to long-term memory so later chats can recall it. \
             Saving is a standing fact and needs approval under the ladder in force. \
             To correct a saved fact, pass its memory_id and exact previous_text instead of creating a duplicate.",
            object_schema(
                json!({
                    "text": { "type": "string", "description": "The fact or experience to save." },
                    "kind": {
                        "type": "string",
                        "enum": ["fact", "experience"],
                        "description": "What kind of memory this is. Defaults to fact."
                    },
                    "category": {
                        "type": "string",
                        "enum": ["PROFILE", "PREFERENCE", "PROJECT", "DECISION", "FACT"],
                        "description": "The memory's category, which is also its built-in folder. Defaults to FACT."
                    },
                    "folder": {
                        "type": "string",
                        "description": "A custom folder name, or a built-in folder name. Omit for the category's folder."
                    },
                    "keywords": {
                        "type": "string",
                        "description": "Comma-separated trigger words, at most 12, each within 40 characters."
                    },
                    "trigger_only": {
                        "type": "boolean",
                        "description": "True means the memory is recalled only when one of its keywords comes up. Needs at least one keyword."
                    },
                    "pinned": {
                        "type": "boolean",
                        "description": "True pins the memory so it ranks first in recall."
                    },
                    "section": {
                        "type": "string",
                        "enum": ["CHAT", "CODE", "SHARED"],
                        "description": "Which section the memory belongs to (NG25). CHAT is recalled in Assistant mode, CODE in Code mode, SHARED in both. Defaults to SHARED."
                    },
                    "agent_id": {
                        "type": "string",
                        "description": "The id of the Pro this memory is private to (NG25). Only that Pro recalls it. Omit for the shared pool."
                    },
                    "memory_id": {
                        "type": "integer",
                        "description": "Existing memory id to update. Omit only for a new fact."
                    },
                    "previous_text": {
                        "type": "string",
                        "description": "Required when updating: the exact text most recently supplied or recalled for this id."
                    },
                    "allow_similar": {
                        "type": "boolean",
                        "description": "Set true only after checking the similar memory and confirming these are distinct facts."
                    },
                    "project": {
                        "type": "string",
                        "description": "Optional project scope (KG31): the memory is saved for that project only, and later chats recall it only in that project's context. Omit for the shared pool every chat may recall."
                    }
                }),
                &["text"],
            ),
        ),
        tool(
            "memory_organise",
            "Change one saved memory's organisation by id: category, folder, pinned, enabled, \
             keywords, and trigger-only. Fields left out keep their current values.",
            object_schema(
                json!({
                    "memory_id": { "type": "integer", "description": "The id of the memory to organise." },
                    "category": {
                        "type": "string",
                        "enum": ["PROFILE", "PREFERENCE", "PROJECT", "DECISION", "FACT"]
                    },
                    "folder": { "type": "string", "description": "A custom folder name, or a built-in folder name." },
                    "pinned": { "type": "boolean" },
                    "enabled": { "type": "boolean" },
                    "keywords": { "type": "string", "description": "Comma-separated trigger words." },
                    "trigger_only": { "type": "boolean" }
                }),
                &["memory_id"],
            ),
        ),
        tool(
            "forget",
            "Forget one saved memory by its id, everywhere the app can reach: the store, \
             checkpoints, scratchpad, and todos. Exports already taken are named, not reached.",
            object_schema(
                json!({
                    "memory_id": { "type": "integer", "description": "The id of the memory to forget." }
                }),
                &["memory_id"],
            ),
        ),
        tool(
            "memory_list",
            "List saved memories, newest first, with ids and their project scope. Pass project to list one scope only: a project name for that project, or an empty string for the shared pool.",
            object_schema(
                json!({
                    "project": {
                        "type": "string",
                        "description": "Optional project filter (KG31). Omit to list every scope."
                    }
                }),
                &[],
            ),
        ),
        tool(
            "memory_graph",
            "Read the memory graph: one hub per kind, every live memory as a node in its \
             hub, and links between memories that talk about the same things, with \
             strengths. Read-only view data; nothing is changed.",
            object_schema(json!({}), &[]),
        ),
        tool(
            "consolidation_plans",
            "List the consolidation plans ready for review: clusters of related memories \
             and the digest text built from each. Planning changes nothing; a digest only \
             replaces its originals when the owner reviews and approves it through \
             consolidate_memories.",
            object_schema(json!({}), &[]),
        ),
        tool(
            "consolidate_memories",
            "Approve one reviewed consolidation plan: save its digest with the reviewed \
             text and fold the originals into it. The plan fingerprint must match the \
             plan the owner reviewed; if any original changed since, the call is refused \
             and nothing is folded. Needs approval under the ladder in force.",
            object_schema(
                json!({
                    "original_ids": {
                        "type": "array",
                        "items": { "type": "integer" },
                        "description": "The plan's original memory ids, from consolidation_plans."
                    },
                    "fingerprint": {
                        "type": "string",
                        "description": "The plan's fingerprint, from consolidation_plans."
                    },
                    "text": {
                        "type": "string",
                        "description": "The digest text as reviewed and approved by the owner."
                    }
                }),
                &["original_ids", "fingerprint", "text"],
            ),
        ),
        tool(
            "restore_originals",
            "Restore one digest's original memories so they stand on their own again. \
             An unedited digest is removed; an edited digest stays as its own memory. \
             Needs approval under the ladder in force.",
            object_schema(
                json!({
                    "summary_id": { "type": "integer", "description": "The id of the digest memory to restore from." }
                }),
                &["summary_id"],
            ),
        ),
        tool(
            "scratchpad_write",
            "Write this run's scratchpad: working notes for this chat only, never a standing fact.",
            object_schema(
                json!({
                    "text": { "type": "string", "description": "The note text." },
                    "append": {
                        "type": "boolean",
                        "description": "True to add to the current scratchpad instead of replacing it."
                    }
                }),
                &["text"],
            ),
        ),
        tool(
            "scratchpad_read",
            "Read this run's scratchpad.",
            object_schema(json!({}), &[]),
        ),
        tool(
            "todo_set",
            "Replace this chat's todo list with the given items.",
            object_schema(
                json!({
                    "items": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "text": { "type": "string" },
                                "done": { "type": "boolean" }
                            },
                            "required": ["text"]
                        }
                    }
                }),
                &["items"],
            ),
        ),
        tool(
            "todo_list",
            "List this chat's todo items, in order, with their done state.",
            object_schema(json!({}), &[]),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_recognized_and_classed() {
        let expected = [
            ("remember", "world_acting"),
            ("forget", "world_acting"),
            ("memory_organise", "world_acting"),
            ("memory_list", "phone_read"),
            ("memory_graph", "read_only"),
            ("consolidation_plans", "phone_read"),
            ("consolidate_memories", "world_acting"),
            ("restore_originals", "world_acting"),
            ("scratchpad_write", "read_only"),
            ("scratchpad_read", "read_only"),
            ("todo_set", "read_only"),
            ("todo_list", "read_only"),
        ];
        for (name, class) in expected {
            assert!(is_memory_tool(name), "{name} should be a memory tool");
            assert_eq!(memory_tool_class(name), Some(("memory", class)));
        }
        assert!(!is_memory_tool("calculate"));
        assert_eq!(memory_tool_class("calculate"), None);
    }

    #[test]
    fn schemas_cover_every_tool_with_required_fields() {
        let schemas = memory_tool_schemas();
        let arr = schemas.as_array().unwrap();
        assert_eq!(arr.len(), 12);
        let names: Vec<&str> = arr
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap())
            .collect();
        for (name, _) in [
            ("remember", ()),
            ("forget", ()),
            ("memory_organise", ()),
            ("memory_list", ()),
            ("memory_graph", ()),
            ("consolidation_plans", ()),
            ("consolidate_memories", ()),
            ("restore_originals", ()),
            ("scratchpad_write", ()),
            ("scratchpad_read", ()),
            ("todo_set", ()),
            ("todo_list", ()),
        ] {
            assert!(names.contains(&name), "schema missing for {name}");
        }
        let remember = &arr[0]["function"]["parameters"];
        assert_eq!(remember["required"], json!(["text"]));
        assert_eq!(
            remember["properties"]["kind"]["enum"],
            json!(["fact", "experience"])
        );
        assert_eq!(
            remember["properties"]["section"]["enum"],
            json!(["CHAT", "CODE", "SHARED"])
        );
        assert_eq!(remember["properties"]["agent_id"]["type"], json!("string"));
        let forget = &arr[1]["function"]["parameters"];
        assert_eq!(forget["required"], json!(["memory_id"]));
        assert_eq!(forget["properties"]["memory_id"]["type"], json!("integer"));
        let consolidate = &arr[6]["function"]["parameters"];
        assert_eq!(
            consolidate["required"],
            json!(["original_ids", "fingerprint", "text"])
        );
        let restore = &arr[7]["function"]["parameters"];
        assert_eq!(restore["required"], json!(["summary_id"]));
        let todo_set = &arr[10]["function"]["parameters"];
        assert_eq!(todo_set["required"], json!(["items"]));
        assert_eq!(todo_set["properties"]["items"]["type"], json!("array"));
    }
}
