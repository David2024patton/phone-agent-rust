//! Session checkpoints, the per-chat scratchpad, and the
//! per-chat todo list: the run state that lets a long job
//! survive the app being killed and resume where it stopped.
//! All text here is sealed like memory text.

use rusqlite::params;

use crate::error::MemoryError;
use crate::model::Checkpoint;
use crate::store::Store;

impl Store {
    /// Save (or replace) the checkpoint for a chat.
    pub fn save_checkpoint(
        &self,
        chat_id: &str,
        payload_json: &str,
        state_word: &str,
        now_unix: i64,
    ) -> Result<(), MemoryError> {
        let blob = self.seal(payload_json)?;
        self.conn.execute(
            "INSERT INTO checkpoints (chat_id, payload_cipher, state_word, updated_unix) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(chat_id) DO UPDATE SET payload_cipher = excluded.payload_cipher, \
             state_word = excluded.state_word, updated_unix = excluded.updated_unix",
            params![chat_id, blob, state_word, now_unix],
        )?;
        Ok(())
    }

    /// Load the checkpoint for a chat, or `None`.
    pub fn load_checkpoint(&self, chat_id: &str) -> Result<Option<Checkpoint>, MemoryError> {
        let row = self.conn.query_row(
            "SELECT payload_cipher, state_word, updated_unix FROM checkpoints \
             WHERE chat_id = ?1",
            params![chat_id],
            |r| {
                Ok((
                    r.get::<_, Vec<u8>>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            },
        );
        match row {
            Ok((blob, state_word, updated)) => Ok(Some(Checkpoint {
                chat_id: chat_id.to_owned(),
                payload_json: self.open_sealed(&blob)?,
                state_word,
                updated_unix: updated,
            })),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Drop the checkpoint for a chat, if any.
    pub fn clear_checkpoint(&self, chat_id: &str) -> Result<(), MemoryError> {
        self.conn.execute(
            "DELETE FROM checkpoints WHERE chat_id = ?1",
            params![chat_id],
        )?;
        Ok(())
    }

    /// Every checkpoint row, opened. The forget cascade walks
    /// these; callers outside the crate use load_checkpoint.
    pub(crate) fn all_checkpoints(&self) -> Result<Vec<Checkpoint>, MemoryError> {
        let mut stmt = self
            .conn
            .prepare("SELECT chat_id, payload_cipher, state_word, updated_unix FROM checkpoints")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Vec<u8>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (chat_id, blob, state_word, updated) = row?;
            out.push(Checkpoint {
                chat_id,
                payload_json: self.open_sealed(&blob)?,
                state_word,
                updated_unix: updated,
            });
        }
        Ok(out)
    }

    /// The scratchpad text for a chat, or empty when the chat
    /// has no scratchpad yet.
    pub fn scratchpad_get(&self, chat_id: &str) -> Result<String, MemoryError> {
        let row = self.conn.query_row(
            "SELECT text_cipher FROM scratchpad WHERE chat_id = ?1",
            params![chat_id],
            |r| r.get::<_, Vec<u8>>(0),
        );
        match row {
            Ok(blob) => self.open_sealed(&blob),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(String::new()),
            Err(e) => Err(e.into()),
        }
    }

    /// Replace the scratchpad text for a chat.
    pub fn scratchpad_set(
        &self,
        chat_id: &str,
        text: &str,
        now_unix: i64,
    ) -> Result<(), MemoryError> {
        let blob = self.seal(text)?;
        self.conn.execute(
            "INSERT INTO scratchpad (chat_id, text_cipher, updated_unix) \
             VALUES (?1, ?2, ?3) \
             ON CONFLICT(chat_id) DO UPDATE SET text_cipher = excluded.text_cipher, \
             updated_unix = excluded.updated_unix",
            params![chat_id, blob, now_unix],
        )?;
        Ok(())
    }

    /// Every scratchpad row, opened, as (chat_id, text). The
    /// forget cascade walks these.
    pub(crate) fn all_scratchpads(&self) -> Result<Vec<(String, String)>, MemoryError> {
        let mut stmt = self
            .conn
            .prepare("SELECT chat_id, text_cipher FROM scratchpad")?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (chat_id, blob) = row?;
            out.push((chat_id, self.open_sealed(&blob)?));
        }
        Ok(out)
    }

    /// The todo list for a chat, in saved order, as
    /// (text, done) pairs.
    pub fn todos_list(&self, chat_id: &str) -> Result<Vec<(String, bool)>, MemoryError> {
        let mut stmt = self.conn.prepare(
            "SELECT text_cipher, done FROM todos WHERE chat_id = ?1 ORDER BY position ASC",
        )?;
        let rows = stmt.query_map(params![chat_id], |r| {
            Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, i64>(1)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (blob, done) = row?;
            out.push((self.open_sealed(&blob)?, done != 0));
        }
        Ok(out)
    }

    /// Replace the whole todo list for a chat.
    pub fn todos_replace(
        &self,
        chat_id: &str,
        items: &[(String, bool)],
        now_unix: i64,
    ) -> Result<(), MemoryError> {
        self.conn
            .execute("DELETE FROM todos WHERE chat_id = ?1", params![chat_id])?;
        for (pos, (text, done)) in items.iter().enumerate() {
            let blob = self.seal(text)?;
            self.conn.execute(
                "INSERT INTO todos (chat_id, text_cipher, done, position, updated_unix) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![chat_id, blob, *done as i64, pos as i64, now_unix],
            )?;
        }
        Ok(())
    }

    /// Every chat id that has todos. The forget cascade walks
    /// these.
    pub(crate) fn todo_chat_ids(&self) -> Result<Vec<String>, MemoryError> {
        let mut stmt = self.conn.prepare("SELECT DISTINCT chat_id FROM todos")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open_in_memory(&[7u8; 32]).unwrap()
    }

    #[test]
    fn checkpoint_round_trip_replace_and_clear() {
        let s = store();
        assert!(s.load_checkpoint("chat-1").unwrap().is_none());
        s.save_checkpoint("chat-1", "{\"step\":2}", "running", 10)
            .unwrap();
        let cp = s.load_checkpoint("chat-1").unwrap().unwrap();
        assert_eq!(cp.payload_json, "{\"step\":2}");
        assert_eq!(cp.state_word, "running");
        assert_eq!(cp.updated_unix, 10);

        s.save_checkpoint("chat-1", "{\"step\":5}", "waiting", 20)
            .unwrap();
        let cp = s.load_checkpoint("chat-1").unwrap().unwrap();
        assert_eq!(cp.payload_json, "{\"step\":5}");
        assert_eq!(cp.state_word, "waiting");

        s.clear_checkpoint("chat-1").unwrap();
        assert!(s.load_checkpoint("chat-1").unwrap().is_none());
    }

    #[test]
    fn scratchpad_defaults_empty_and_round_trips() {
        let s = store();
        assert_eq!(s.scratchpad_get("chat-1").unwrap(), "");
        s.scratchpad_set("chat-1", "halfway through the fence job", 10)
            .unwrap();
        assert_eq!(
            s.scratchpad_get("chat-1").unwrap(),
            "halfway through the fence job"
        );
        // Chats are separate.
        assert_eq!(s.scratchpad_get("chat-2").unwrap(), "");
    }

    #[test]
    fn todos_replace_and_list_in_order() {
        let s = store();
        assert!(s.todos_list("chat-1").unwrap().is_empty());
        let items = vec![
            ("buy posts".to_owned(), true),
            ("dig holes".to_owned(), false),
        ];
        s.todos_replace("chat-1", &items, 10).unwrap();
        assert_eq!(s.todos_list("chat-1").unwrap(), items);

        let next = vec![("set posts".to_owned(), false)];
        s.todos_replace("chat-1", &next, 20).unwrap();
        assert_eq!(s.todos_list("chat-1").unwrap(), next);
        assert!(s.todos_list("chat-2").unwrap().is_empty());
    }
}
