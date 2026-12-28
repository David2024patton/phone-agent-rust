//! The forget cascade, the heart of Phase 9 step 3:
//! forgetting reaches past the store row into every place a
//! copy of the memory can ride: session checkpoints,
//! scratchpads, and todo lists. Exports made before the
//! forget cannot be reached, so they are named in the
//! report instead, read before the delete.

use rusqlite::params;
use serde_json::Value;

use crate::error::MemoryError;
use crate::model::ForgetReport;
use crate::scrub;
use crate::store::Store;

impl Store {
    /// Forget one memory everywhere the app can reach.
    ///
    /// When the id is not there, the report says so
    /// (`forgotten: false`) and still names any exports
    /// that carry the id. When it is there: the row is
    /// deleted, then every checkpoint payload is walked as
    /// JSON and line-scrubbed, every scratchpad is
    /// line-scrubbed, and every todo item carrying the
    /// memory text is dropped. Scrubbed state is re-sealed
    /// under the store key.
    pub fn forget(&self, memory_id: u64) -> Result<ForgetReport, MemoryError> {
        // Exports are read before the delete: the report
        // names them either way.
        let exports = self.exports_naming(memory_id)?;
        let Some(memory) = self.get(memory_id)? else {
            return Ok(ForgetReport {
                forgotten: false,
                checkpoints_scrubbed: 0,
                scratchpad_scrubbed: 0,
                todos_scrubbed: 0,
                exports,
            });
        };

        // A digest takes its originals with it, as the
        // original's remove does (NG26): the originals
        // only exist as the digest's backing, so leaving
        // them folded into a deleted digest would strand
        // them invisible forever.
        if memory.is_summary {
            self.conn.execute(
                "DELETE FROM memories WHERE consolidated_into = ?1",
                params![memory_id as i64],
            )?;
        }

        self.conn.execute(
            "DELETE FROM memories WHERE id = ?1",
            params![memory_id as i64],
        )?;

        // Full targets (text, first line, marker) for line
        // scrubs; text-only targets for the todo whole-item
        // check, where a bare marker means nothing.
        let targets = scrub::scrub_targets(&memory.text, memory_id);
        let mut text_targets = vec![memory.text.clone()];
        if let Some(first) = memory.text.lines().next() {
            if !first.is_empty() && first != memory.text.as_str() {
                text_targets.push(first.to_owned());
            }
        }

        // Checkpoints: parse the payload as JSON, walk every
        // string, drop carrying lines, re-seal if changed.
        // The checkpoint keeps its own updated stamp.
        let mut checkpoints_scrubbed = 0u32;
        for cp in self.all_checkpoints()? {
            let mut value: Value = serde_json::from_str(&cp.payload_json)
                .map_err(|e| MemoryError::BadPayload(e.to_string()))?;
            if scrub::scrub_json_value(&mut value, &targets) {
                let json = serde_json::to_string(&value)
                    .map_err(|e| MemoryError::BadPayload(e.to_string()))?;
                self.save_checkpoint(&cp.chat_id, &json, &cp.state_word, cp.updated_unix)?;
                checkpoints_scrubbed += 1;
            }
        }

        // Scratchpads: plain text, line-scrubbed.
        let mut scratchpad_scrubbed = 0u32;
        for (chat_id, text) in self.all_scratchpads()? {
            let (next, changed) = scrub::scrub_lines(&text, &targets);
            if changed {
                self.scratchpad_set(&chat_id, &next, memory.updated_unix)?;
                scratchpad_scrubbed += 1;
            }
        }

        // Todos: an item carrying the memory is dropped
        // whole.
        let mut todos_scrubbed = 0u32;
        for chat_id in self.todo_chat_ids()? {
            let items = self.todos_list(&chat_id)?;
            let kept: Vec<(String, bool)> = items
                .iter()
                .filter(|(text, _)| !scrub::text_carries(text, &text_targets))
                .cloned()
                .collect();
            let dropped = (items.len() - kept.len()) as u32;
            if dropped > 0 {
                self.todos_replace(&chat_id, &kept, memory.updated_unix)?;
                todos_scrubbed += dropped;
            }
        }

        Ok(ForgetReport {
            forgotten: true,
            checkpoints_scrubbed,
            scratchpad_scrubbed,
            todos_scrubbed,
            exports,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open_in_memory(&[7u8; 32]).unwrap()
    }

    #[test]
    fn forget_of_a_missing_id_reports_not_forgotten() {
        let s = store();
        let report = s.forget(4242).unwrap();
        assert!(!report.forgotten);
        assert_eq!(report.checkpoints_scrubbed, 0);
        assert_eq!(report.scratchpad_scrubbed, 0);
        assert_eq!(report.todos_scrubbed, 0);
        assert!(report.exports.is_empty());
    }

    #[test]
    fn forget_cascades_through_run_state_and_names_exports() {
        let s = store();
        let id = s
            .add(
                "fact",
                "David takes black coffee, no sugar",
                "chat-1",
                "typed",
                100,
            )
            .unwrap();
        let keep = s
            .add("fact", "the fence is cedar", "chat-1", "typed", 110)
            .unwrap();

        // An export naming the id, made before the forget.
        let dir =
            std::env::temp_dir().join(format!("pa-memory-forget-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let export_path = dir.join("export.json");
        let export = s.export_to_file(&export_path, "pw", 1000, 200).unwrap();

        // A checkpoint whose payload carries the recall
        // bullet and a quoted line, in nested strings.
        let payload = serde_json::json!({
            "summary": format!(
                "Saved facts\n- (#{id}) David takes black coffee, no sugar\nback to work"
            ),
            "notes": ["he said David takes black coffee, no sugar at breakfast", "unrelated"],
            "step": 3
        })
        .to_string();
        s.save_checkpoint("chat-1", &payload, "running", 300)
            .unwrap();

        // A scratchpad with the text on one of three lines.
        s.scratchpad_set(
            "chat-1",
            "first line\nDavid takes black coffee, no sugar\nthird line",
            300,
        )
        .unwrap();

        // Todos with one matching item.
        s.todos_replace(
            "chat-1",
            &[
                (
                    "buy beans for David takes black coffee, no sugar".to_owned(),
                    false,
                ),
                ("sharpen the mower blade".to_owned(), false),
            ],
            300,
        )
        .unwrap();

        let report = s.forget(id).unwrap();
        assert!(report.forgotten);
        assert_eq!(report.checkpoints_scrubbed, 1);
        assert_eq!(report.scratchpad_scrubbed, 1);
        assert_eq!(report.todos_scrubbed, 1);
        assert_eq!(report.exports.len(), 1);
        assert_eq!(report.exports[0].id, export.id);
        assert_eq!(report.exports[0].memory_count, 2);

        // The row is gone; the other memory is untouched.
        assert!(s.get(id).unwrap().is_none());
        assert_eq!(s.get(keep).unwrap().unwrap().text, "the fence is cedar");

        // The text and the marker appear nowhere in the
        // decrypted run state afterwards.
        let cp = s.load_checkpoint("chat-1").unwrap().unwrap();
        assert!(!cp.payload_json.contains("black coffee"));
        assert!(!cp.payload_json.contains(&format!("(#{id})")));
        assert!(cp.payload_json.contains("back to work"));
        assert!(cp.payload_json.contains("unrelated"));

        let pad = s.scratchpad_get("chat-1").unwrap();
        assert_eq!(pad, "first line\nthird line");

        let todos = s.todos_list("chat-1").unwrap();
        assert_eq!(todos, vec![("sharpen the mower blade".to_owned(), false)]);

        // A recall after the forget never surfaces it.
        let r = crate::select_recall(&s, "black coffee sugar", "Heading:", 10_000, 12).unwrap();
        assert!(r.memories.iter().all(|m| m.id != id));
        assert!(!r.block_text.contains("black coffee"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn forget_leaves_clean_run_state_untouched() {
        let s = store();
        let id = s.add("fact", "a quiet fact", "c", "typed", 100).unwrap();
        s.save_checkpoint("c", "{\"step\":1}", "running", 100)
            .unwrap();
        s.scratchpad_set("c", "nothing alike here", 100).unwrap();
        let report = s.forget(id).unwrap();
        assert!(report.forgotten);
        assert_eq!(report.checkpoints_scrubbed, 0);
        assert_eq!(report.scratchpad_scrubbed, 0);
        assert_eq!(report.todos_scrubbed, 0);
    }
}
