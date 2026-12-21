//! The store itself: opening the database, the schema, and
//! the memory CRUD. The store key lives only here, in a
//! zeroizing buffer, and is wiped when the store drops.

use std::path::Path;

use rusqlite::{params, Connection};
use zeroize::Zeroizing;

use crate::crypto;
use crate::error::MemoryError;
use crate::model::{ExportInfo, Memory};

/// The schema, one table per kind of state the module holds.
/// Every text-bearing column is a sealed blob; the only plain
/// text columns are ids, kinds, sources, the dedupe hash, and
/// timestamps.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS memories (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    text_cipher BLOB NOT NULL,
    source_chat TEXT NOT NULL,
    source_kind TEXT NOT NULL,
    text_hash TEXT NOT NULL,
    created_unix INTEGER NOT NULL,
    updated_unix INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS exports (
    id INTEGER PRIMARY KEY,
    created_unix INTEGER NOT NULL,
    memory_ids TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS checkpoints (
    chat_id TEXT PRIMARY KEY,
    payload_cipher BLOB NOT NULL,
    state_word TEXT NOT NULL,
    updated_unix INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS scratchpad (
    chat_id TEXT PRIMARY KEY,
    text_cipher BLOB NOT NULL,
    updated_unix INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS todos (
    id INTEGER PRIMARY KEY,
    chat_id TEXT NOT NULL,
    text_cipher BLOB NOT NULL,
    done INTEGER NOT NULL,
    position INTEGER NOT NULL,
    updated_unix INTEGER NOT NULL
);
";

/// An opened memory store. See the crate docs for the
/// wrong-key rule: [`Store::list`] is the proving call.
pub struct Store {
    pub(crate) conn: Connection,
    pub(crate) key: Zeroizing<[u8; 32]>,
}

impl Store {
    /// Open (creating if needed) the store at `path`, sealed
    /// under `key`.
    pub fn open(path: &Path, key: &[u8; 32]) -> Result<Store, MemoryError> {
        let conn = Connection::open(path).map_err(|e| MemoryError::OpenFailed(e.to_string()))?;
        Self::with_conn(conn, key)
    }

    /// Open a throwaway in-memory store, for tests and for
    /// callers that only need recall over a scratch copy.
    pub fn open_in_memory(key: &[u8; 32]) -> Result<Store, MemoryError> {
        let conn =
            Connection::open_in_memory().map_err(|e| MemoryError::OpenFailed(e.to_string()))?;
        Self::with_conn(conn, key)
    }

    fn with_conn(conn: Connection, key: &[u8; 32]) -> Result<Store, MemoryError> {
        conn.execute_batch(SCHEMA)
            .map_err(|e| MemoryError::OpenFailed(e.to_string()))?;
        Ok(Store {
            conn,
            key: Zeroizing::new(*key),
        })
    }

    /// Seal text under the store key.
    pub(crate) fn seal(&self, text: &str) -> Result<Vec<u8>, MemoryError> {
        crypto::seal(&self.key, text)
    }

    /// Open a sealed blob under the store key.
    pub(crate) fn open_sealed(&self, blob: &[u8]) -> Result<String, MemoryError> {
        crypto::open(&self.key, blob)
    }

    /// Save a memory and return its id.
    pub fn add(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        now_unix: i64,
    ) -> Result<u64, MemoryError> {
        let blob = self.seal(text)?;
        let hash = crypto::text_hash(text);
        self.conn.execute(
            "INSERT INTO memories (kind, text_cipher, source_chat, source_kind, \
             text_hash, created_unix, updated_unix) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![kind, blob, source_chat, source_kind, hash, now_unix],
        )?;
        Ok(self.conn.last_insert_rowid() as u64)
    }

    /// Read one memory by id, or `None` when it is not there.
    pub fn get(&self, id: u64) -> Result<Option<Memory>, MemoryError> {
        let row = self.conn.query_row(
            "SELECT id, kind, text_cipher, source_chat, source_kind, created_unix, \
             updated_unix FROM memories WHERE id = ?1",
            params![id as i64],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                ))
            },
        );
        match row {
            Ok((rid, kind, blob, source_chat, source_kind, created, updated)) => Ok(Some(Memory {
                id: rid as u64,
                kind,
                text: self.open_sealed(&blob)?,
                source_chat,
                source_kind,
                created_unix: created,
                updated_unix: updated,
            })),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Every memory, newest first. This is the proving call
    /// for the store key: with a wrong key, the first sealed
    /// text fails to open and this returns the wrong-key
    /// error rather than garbage.
    pub fn list(&self) -> Result<Vec<Memory>, MemoryError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, kind, text_cipher, source_chat, source_kind, created_unix, \
             updated_unix FROM memories ORDER BY created_unix DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Vec<u8>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (rid, kind, blob, source_chat, source_kind, created, updated) = row?;
            out.push(Memory {
                id: rid as u64,
                kind,
                text: self.open_sealed(&blob)?,
                source_chat,
                source_kind,
                created_unix: created,
                updated_unix: updated,
            });
        }
        Ok(out)
    }

    /// Replace one memory's text. Returns false when the id
    /// is not there. The dedupe hash follows the new text.
    pub fn update_text(&self, id: u64, text: &str, now_unix: i64) -> Result<bool, MemoryError> {
        let blob = self.seal(text)?;
        let hash = crypto::text_hash(text);
        let n = self.conn.execute(
            "UPDATE memories SET text_cipher = ?1, text_hash = ?2, updated_unix = ?3 \
             WHERE id = ?4",
            params![blob, hash, now_unix, id as i64],
        )?;
        Ok(n > 0)
    }

    /// Delete every memory. Returns how many were deleted.
    /// Checkpoints, scratchpad, and todos are run state, not
    /// memories, and are not touched here.
    pub fn clear(&self) -> Result<u64, MemoryError> {
        let n = self.conn.execute("DELETE FROM memories", [])?;
        Ok(n as u64)
    }

    /// The exports that contain `memory_id`, oldest first.
    /// Read from the exports table's stored id lists; nothing
    /// is decrypted, so this works even in a forget report for
    /// a memory that is already gone.
    pub fn exports_naming(&self, memory_id: u64) -> Result<Vec<ExportInfo>, MemoryError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, created_unix, memory_ids FROM exports ORDER BY id ASC")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (eid, created, ids_json) = row?;
            let ids: Vec<u64> = serde_json::from_str(&ids_json).unwrap_or_default();
            if ids.contains(&memory_id) {
                out.push(ExportInfo {
                    id: eid as u64,
                    created_unix: created,
                    memory_count: ids.len() as u64,
                });
            }
        }
        Ok(out)
    }

    /// Insert an exports row naming `ids`; returns its info.
    pub(crate) fn record_export(
        &self,
        ids: &[u64],
        now_unix: i64,
    ) -> Result<ExportInfo, MemoryError> {
        let ids_json =
            serde_json::to_string(ids).map_err(|e| MemoryError::StoreFailed(e.to_string()))?;
        self.conn.execute(
            "INSERT INTO exports (created_unix, memory_ids) VALUES (?1, ?2)",
            params![now_unix, ids_json],
        )?;
        Ok(ExportInfo {
            id: self.conn.last_insert_rowid() as u64,
            created_unix: now_unix,
            memory_count: ids.len() as u64,
        })
    }

    /// True when a memory with this normalized text hash is
    /// already stored. Import dedupe uses this.
    pub(crate) fn has_hash(&self, hash: &str) -> Result<bool, MemoryError> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM memories WHERE text_hash = ?1",
            params![hash],
            |r| r.get(0),
        )?;
        Ok(n > 0)
    }

    /// Insert a memory with an explicit created time, for
    /// import, which preserves the original save date.
    pub(crate) fn add_preserving_created(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        created_unix: i64,
        now_unix: i64,
    ) -> Result<u64, MemoryError> {
        let blob = self.seal(text)?;
        let hash = crypto::text_hash(text);
        self.conn.execute(
            "INSERT INTO memories (kind, text_cipher, source_chat, source_kind, \
             text_hash, created_unix, updated_unix) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                kind,
                blob,
                source_chat,
                source_kind,
                hash,
                created_unix,
                now_unix
            ],
        )?;
        Ok(self.conn.last_insert_rowid() as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open_in_memory(&[7u8; 32]).unwrap()
    }

    #[test]
    fn add_get_list_update_clear() {
        let s = store();
        let a = s
            .add("fact", "likes black coffee", "chat-1", "typed", 100)
            .unwrap();
        let b = s
            .add(
                "experience",
                "the mower stalled twice",
                "chat-2",
                "typed",
                200,
            )
            .unwrap();
        assert!(b > a);

        let got = s.get(a).unwrap().unwrap();
        assert_eq!(got.text, "likes black coffee");
        assert_eq!(got.kind, "fact");
        assert_eq!(got.source_chat, "chat-1");
        assert_eq!(got.created_unix, 100);
        assert_eq!(got.updated_unix, 100);
        assert!(s.get(9999).unwrap().is_none());

        // Newest first.
        let list = s.list().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, b);
        assert_eq!(list[1].id, a);

        assert!(s.update_text(a, "likes tea now", 300).unwrap());
        let got = s.get(a).unwrap().unwrap();
        assert_eq!(got.text, "likes tea now");
        assert_eq!(got.updated_unix, 300);
        assert_eq!(got.created_unix, 100);
        assert!(!s.update_text(9999, "nope", 300).unwrap());

        assert_eq!(s.clear().unwrap(), 2);
        assert!(s.list().unwrap().is_empty());
    }

    #[test]
    fn file_store_survives_reopen_and_wrong_key_fails_on_list() {
        let dir = std::env::temp_dir().join(format!("pa-memory-store-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("memory.db");
        let key = [5u8; 32];
        {
            let s = Store::open(&path, &key).unwrap();
            s.add("fact", "the gate code is on the fridge", "c", "typed", 10)
                .unwrap();
        }
        let s = Store::open(&path, &key).unwrap();
        assert_eq!(s.list().unwrap().len(), 1);

        // Open with the wrong key succeeds lazily; list, the
        // proving call, fails in plain words.
        let wrong = Store::open(&path, &[6u8; 32]).unwrap();
        let err = wrong.list().unwrap_err();
        assert!(matches!(err, MemoryError::WrongKey));
        assert!(!err.to_string().contains("fridge"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
