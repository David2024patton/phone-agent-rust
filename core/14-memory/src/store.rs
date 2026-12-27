//! The store itself: opening the database, the schema, and
//! the memory CRUD. The store key lives only here, in a
//! zeroizing buffer, and is wiped when the store drops.

use std::path::Path;

use rusqlite::{params, Connection};
use zeroize::Zeroizing;

use crate::crypto;
use crate::error::MemoryError;
use crate::model::{ExportInfo, Memory};
use crate::org::{checked_folder_name, same_folder, OrgCaps, Organisation};
use crate::section::MemorySection;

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
    project TEXT NOT NULL DEFAULT '',
    speaker_pro_id TEXT NOT NULL DEFAULT '',
    text_hash TEXT NOT NULL,
    created_unix INTEGER NOT NULL,
    updated_unix INTEGER NOT NULL,
    last_used_unix INTEGER NOT NULL DEFAULT 0,
    use_count INTEGER NOT NULL DEFAULT 0,
    is_summary INTEGER NOT NULL DEFAULT 0,
    consolidated_into INTEGER
);
CREATE TABLE IF NOT EXISTS memory_folders (
    name TEXT PRIMARY KEY,
    created_unix INTEGER NOT NULL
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

/// Add the consolidation columns (NG26) to a store
/// written before they existed, one column at a time,
/// skipping any already present. Additive only: a store
/// that gains the columns reads exactly as before, with
/// every memory standing on its own and none a digest.
/// The same pragma-checked shape the organisation work
/// uses for its columns, so the two migrations combine.
fn add_consolidation_columns(conn: &Connection) -> Result<(), MemoryError> {
    let mut stmt = conn
        .prepare("SELECT name FROM pragma_table_info('memories')")
        .map_err(|e| MemoryError::OpenFailed(e.to_string()))?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| MemoryError::OpenFailed(e.to_string()))?;
    let mut present: Vec<String> = Vec::new();
    for name in names {
        present.push(name.map_err(|e| MemoryError::OpenFailed(e.to_string()))?);
    }
    for (column, ddl) in [
        (
            "is_summary",
            "ALTER TABLE memories ADD COLUMN is_summary INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "consolidated_into",
            "ALTER TABLE memories ADD COLUMN consolidated_into INTEGER",
        ),
    ] {
        if !present.iter().any(|name| name == column) {
            conn.execute_batch(ddl)
                .map_err(|e| MemoryError::OpenFailed(e.to_string()))?;
        }
    }
    Ok(())
}

/// Add the hygiene columns (NG27) to a store written
/// before write hygiene existed, one column at a time,
/// skipping any already present. Additive only: a store
/// that gains the columns reads exactly as before, with
/// every memory never used. The enabled column the decay
/// trim flips is the organisation migration's (NG24), so
/// this migration carries only the two use columns and
/// the two migrations combine in either order.
fn add_hygiene_columns(conn: &Connection) -> Result<(), MemoryError> {
    let mut stmt = conn
        .prepare("SELECT name FROM pragma_table_info('memories')")
        .map_err(|e| MemoryError::OpenFailed(e.to_string()))?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| MemoryError::OpenFailed(e.to_string()))?;
    let mut present: Vec<String> = Vec::new();
    for name in names {
        present.push(name.map_err(|e| MemoryError::OpenFailed(e.to_string()))?);
    }
    for (column, ddl) in [
        (
            "last_used_unix",
            "ALTER TABLE memories ADD COLUMN last_used_unix INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "use_count",
            "ALTER TABLE memories ADD COLUMN use_count INTEGER NOT NULL DEFAULT 0",
        ),
    ] {
        if !present.iter().any(|name| name == column) {
            conn.execute_batch(ddl)
                .map_err(|e| MemoryError::OpenFailed(e.to_string()))?;
        }
    }
    Ok(())
}

/// One memory row's plain columns, in the shared column
/// list order: id, kind, text_cipher, source_chat,
/// source_kind, created_unix, updated_unix, is_summary,
/// consolidated_into, category, folder, pinned, enabled,
/// keywords, trigger_only, section, agent_id,
/// last_used_unix, use_count. The one row shape every
/// memory read uses, carrying the KG31 project scope,
/// the NG24 organisation,
/// the NG25 section and owner, the NG26 consolidation
/// fields, and the NG27 use fields together.
#[allow(clippy::type_complexity)]
pub(crate) type MemoryRow = (
    i64,
    String,
    Vec<u8>,
    String,
    String,
    i64,
    i64,
    i64,
    Option<i64>,
    String,
    Option<String>,
    i64,
    i64,
    String,
    i64,
    String,
    Option<String>,
    i64,
    i64,
    String,
    String,
);

/// Build a [`Memory`] from one row of the shared column
/// list. The text is opened here, so a wrong store key
/// fails on this call, as the crate docs say.
pub(crate) fn memory_from_row(store: &Store, row: MemoryRow) -> Result<Memory, MemoryError> {
    let (
        rid,
        kind,
        blob,
        source_chat,
        source_kind,
        created,
        updated,
        is_summary,
        into,
        category,
        folder,
        pinned,
        enabled,
        keywords,
        trigger_only,
        section,
        agent_id,
        last_used,
        uses,
        project,
        speaker_pro_id,
    ) = row;
    Ok(Memory {
        id: rid as u64,
        kind,
        text: store.open_sealed(&blob)?,
        source_chat,
        source_kind,
        created_unix: created,
        updated_unix: updated,
        org: Organisation {
            category: crate::org::category_from_stored(&category),
            folder,
            pinned: pinned != 0,
            enabled: enabled != 0,
            keywords,
            trigger_only: trigger_only != 0,
        },
        section: MemorySection::from_stored(Some(&section)).wire().to_owned(),
        agent_id,
        is_summary: is_summary != 0,
        consolidated_into: into.map(|v| v as u64),
        last_used_unix: last_used,
        use_count: uses as u64,
        project,
        speaker_pro_id,
    })
}

/// The shared column list every memory row read uses, in
/// the order [`memory_from_row`] expects.
pub(crate) const MEMORY_COLUMNS: &str = "id, kind, text_cipher, source_chat, source_kind, \
    created_unix, updated_unix, is_summary, consolidated_into, category, folder, pinned, \
    enabled, keywords, trigger_only, section, agent_id, last_used_unix, use_count, project, \
    speaker_pro_id";

/// Read one memory row's plain columns into the tuple
/// [`memory_from_row`] consumes.
pub(crate) fn row_tuple(r: &rusqlite::Row<'_>) -> Result<MemoryRow, rusqlite::Error> {
    Ok((
        r.get::<_, i64>(0)?,
        r.get::<_, String>(1)?,
        r.get::<_, Vec<u8>>(2)?,
        r.get::<_, String>(3)?,
        r.get::<_, String>(4)?,
        r.get::<_, i64>(5)?,
        r.get::<_, i64>(6)?,
        r.get::<_, i64>(7)?,
        r.get::<_, Option<i64>>(8)?,
        r.get::<_, String>(9)?,
        r.get::<_, Option<String>>(10)?,
        r.get::<_, i64>(11)?,
        r.get::<_, i64>(12)?,
        r.get::<_, String>(13)?,
        r.get::<_, i64>(14)?,
        r.get::<_, String>(15)?,
        r.get::<_, Option<String>>(16)?,
        r.get::<_, i64>(17)?,
        r.get::<_, i64>(18)?,
        r.get::<_, String>(19)?,
        r.get::<_, String>(20)?,
    ))
}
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
        add_consolidation_columns(&conn)?;
        add_hygiene_columns(&conn)?;
        let store = Store {
            conn,
            key: Zeroizing::new(*key),
        };
        store.migrate_organisation()?;
        store.migrate_sections()?;
        store.migrate_project_scope()?;
        store.migrate_speaker()?;
        Ok(store)
    }

    /// Add the project column to a store written before
    /// KG31, when it is not already there. Existing rows
    /// gain the column default, the empty string, which is
    /// exactly the shared scope: a memory saved before
    /// project scopes existed reads back as a shared
    /// memory. Nothing is rewritten or deleted. The check
    /// is by column name, so this combines cleanly with the
    /// organisation and section migrations, which add
    /// their own columns the same way.
    fn migrate_project_scope(&self) -> Result<(), MemoryError> {
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM pragma_table_info('memories')")?;
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        if !cols.iter().any(|c| c == "project") {
            self.conn.execute_batch(
                "ALTER TABLE memories ADD COLUMN project TEXT NOT NULL DEFAULT ''",
            )?;
        }
        Ok(())
    }

    /// Add the speaker column to a store written before
    /// Phase 22 Step 4, when it is not already there.
    /// Existing rows gain the column default, the empty
    /// string, which is exactly a solo memory: a memory
    /// saved before crews existed reads back with no
    /// speaker. Nothing is rewritten or deleted. The
    /// check is by column name, so this combines cleanly
    /// with the other migrations.
    fn migrate_speaker(&self) -> Result<(), MemoryError> {
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM pragma_table_info('memories')")?;
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        if !cols.iter().any(|c| c == "speaker_pro_id") {
            self.conn.execute_batch(
                "ALTER TABLE memories ADD COLUMN speaker_pro_id TEXT NOT NULL DEFAULT ''",
            )?;
        }
        Ok(())
    }

    /// Add the organisation columns to a store written
    /// before NG24, one column at a time, skipping any
    /// that already exist. Existing rows keep their text
    /// and gain the column defaults, which are exactly
    /// the organisation defaults: FACT, no custom folder,
    /// unpinned, enabled, no keywords, not trigger-only.
    /// Nothing is rewritten or deleted, so a flat memory
    /// from a shipped build loads intact.
    fn migrate_organisation(&self) -> Result<(), MemoryError> {
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM pragma_table_info('memories')")?;
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        for (name, ddl) in [
            (
                "category",
                "ALTER TABLE memories ADD COLUMN category TEXT NOT NULL DEFAULT 'FACT'",
            ),
            ("folder", "ALTER TABLE memories ADD COLUMN folder TEXT"),
            (
                "pinned",
                "ALTER TABLE memories ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "enabled",
                "ALTER TABLE memories ADD COLUMN enabled INTEGER NOT NULL DEFAULT 1",
            ),
            (
                "keywords",
                "ALTER TABLE memories ADD COLUMN keywords TEXT NOT NULL DEFAULT ''",
            ),
            (
                "trigger_only",
                "ALTER TABLE memories ADD COLUMN trigger_only INTEGER NOT NULL DEFAULT 0",
            ),
        ] {
            if !cols.iter().any(|c| c == name) {
                self.conn.execute_batch(ddl)?;
            }
        }
        Ok(())
    }

    /// Add the section columns (NG25) to a store written
    /// before sections existed, one column at a time,
    /// skipping any that already exist. Existing rows keep
    /// their text and gain the defaults: section SHARED
    /// and no owner, which is exactly the old flat pool
    /// behavior. The column names are this lane's alone;
    /// the NG24 organisation migration adds different
    /// columns, so the two combine in either order.
    fn migrate_sections(&self) -> Result<(), MemoryError> {
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM pragma_table_info('memories')")?;
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        for (name, ddl) in [
            (
                "section",
                "ALTER TABLE memories ADD COLUMN section TEXT NOT NULL DEFAULT 'SHARED'",
            ),
            ("agent_id", "ALTER TABLE memories ADD COLUMN agent_id TEXT"),
        ] {
            if !cols.iter().any(|c| c == name) {
                self.conn.execute_batch(ddl)?;
            }
        }
        Ok(())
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
        self.add_with_speaker(kind, text, source_chat, source_kind, "", now_unix)
    }

    /// Save a memory that records the Pro who spoke it,
    /// for a memory saved from a crew exchange (Phase 22
    /// Step 4). `source_chat` carries the crew thread id,
    /// so the row names both the thread and the speaker.
    pub fn add_with_speaker(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        speaker_pro_id: &str,
        now_unix: i64,
    ) -> Result<u64, MemoryError> {
        let blob = self.seal(text)?;
        let hash = crypto::text_hash(text);
        self.conn.execute(
            "INSERT INTO memories (kind, text_cipher, source_chat, source_kind, \
             speaker_pro_id, text_hash, created_unix, updated_unix) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                kind,
                blob,
                source_chat,
                source_kind,
                speaker_pro_id,
                hash,
                now_unix
            ],
        )?;
        Ok(self.conn.last_insert_rowid() as u64)
    }

    /// Save a memory under `project` (KG31) and return its
    /// id. The project value is stored as given; callers
    /// normalize it through `crate::scope::normalize_project`
    /// first. The empty string is the shared pool.
    pub fn add_scoped(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        project: &str,
        now_unix: i64,
    ) -> Result<u64, MemoryError> {
        let blob = self.seal(text)?;
        let hash = crypto::text_hash(text);
        self.conn.execute(
            "INSERT INTO memories (kind, text_cipher, source_chat, source_kind, \
             project, text_hash, created_unix, updated_unix) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                kind,
                blob,
                source_chat,
                source_kind,
                project,
                hash,
                now_unix
            ],
        )?;
        Ok(self.conn.last_insert_rowid() as u64)
    }

    /// Save a memory in one section (NG25), optionally as
    /// one Pro's private memory. `agent_id` must already
    /// be cleaned by
    /// [`crate::section::checked_agent_id`].
    pub fn add_sectioned(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        now_unix: i64,
        section: MemorySection,
        agent_id: Option<&str>,
    ) -> Result<u64, MemoryError> {
        let blob = self.seal(text)?;
        let hash = crypto::text_hash(text);
        self.conn.execute(
            "INSERT INTO memories (kind, text_cipher, source_chat, source_kind, \
             text_hash, created_unix, updated_unix, section, agent_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8)",
            params![
                kind,
                blob,
                source_chat,
                source_kind,
                hash,
                now_unix,
                section.wire(),
                agent_id
            ],
        )?;
        Ok(self.conn.last_insert_rowid() as u64)
    }

    /// Move one memory to a section and set or clear its
    /// owner (NG25). Returns false when the id is not
    /// there.
    pub fn set_section(
        &self,
        id: u64,
        section: MemorySection,
        agent_id: Option<&str>,
        now_unix: i64,
    ) -> Result<bool, MemoryError> {
        let n = self.conn.execute(
            "UPDATE memories SET section = ?1, agent_id = ?2, updated_unix = ?3 \
             WHERE id = ?4",
            params![section.wire(), agent_id, now_unix, id as i64],
        )?;
        Ok(n > 0)
    }

    /// Move one memory to `project` (KG31; the empty string
    /// moves it back to the shared pool). Returns false when
    /// the id is not there.
    pub fn set_project(&self, id: u64, project: &str, now_unix: i64) -> Result<bool, MemoryError> {
        let n = self.conn.execute(
            "UPDATE memories SET project = ?1, updated_unix = ?2 WHERE id = ?3",
            params![project, now_unix, id as i64],
        )?;
        Ok(n > 0)
    }

    /// Read one memory by id, or `None` when it is not there.
    /// Folded originals are readable here: the digest and
    /// restore paths need them even though lists hide them.
    pub fn get(&self, id: u64) -> Result<Option<Memory>, MemoryError> {
        let sql = format!("SELECT {MEMORY_COLUMNS} FROM memories WHERE id = ?1");
        let row = self.conn.query_row(&sql, params![id as i64], row_tuple);
        match row {
            Ok(tuple) => Ok(Some(memory_from_row(self, tuple)?)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Every live memory, newest first: digests and the
    /// memories that stand on their own. Originals folded
    /// into a digest are not listed; they ride inside
    /// their digest until restored (the original's shape).
    /// This is the proving call for the store key: with a
    /// wrong key, the first sealed text fails to open and
    /// this returns the wrong-key error rather than
    /// garbage.
    pub fn list(&self) -> Result<Vec<Memory>, MemoryError> {
        let sql = format!(
            "SELECT {MEMORY_COLUMNS} FROM memories \
             WHERE consolidated_into IS NULL \
             ORDER BY pinned DESC, created_unix DESC, id DESC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], row_tuple)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(memory_from_row(self, row?)?);
        }
        Ok(out)
    }

    /// The memories visible in the context running under
    /// `context_project` (KG31), newest first: the shared
    /// pool plus that project's memories, never another
    /// project's.
    pub fn list_visible(&self, context_project: &str) -> Result<Vec<Memory>, MemoryError> {
        let all = self.list()?;
        Ok(
            crate::scope::visible_only(&all, context_project, |m| &m.project)
                .into_iter()
                .cloned()
                .collect(),
        )
    }

    /// The memories stored under exactly `project`, newest
    /// first: the memory surface's project filter. The
    /// empty string lists the shared pool only.
    pub fn list_for_project(&self, project: &str) -> Result<Vec<Memory>, MemoryError> {
        let all = self.list()?;
        Ok(all.into_iter().filter(|m| m.project == project).collect())
    }

    /// The distinct named projects that hold at least one
    /// memory, sorted, shared pool not included.
    pub fn projects(&self) -> Result<Vec<String>, MemoryError> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT project FROM memories WHERE project <> '' ORDER BY project ASC",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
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

    /// Save a memory with organisation, validated under
    /// the caps. A custom folder named here is created
    /// when it is new, under the folder count cap. This
    /// is the one organised insert; `add` rides it with
    /// the defaults.
    pub fn add_organised(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        org: Organisation,
        caps: OrgCaps,
        now_unix: i64,
    ) -> Result<u64, MemoryError> {
        self.add_full(
            kind,
            text,
            source_chat,
            source_kind,
            org,
            caps,
            MemorySection::Shared,
            None,
            now_unix,
        )
    }

    /// Save a memory with organisation (NG24) and a
    /// section and owner (NG25) in one insert, validated
    /// under the caps. `add_organised` rides this with the
    /// SHARED section and no owner; the run remember tool
    /// names all of it.
    #[allow(clippy::too_many_arguments)]
    pub fn add_full(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        org: Organisation,
        caps: OrgCaps,
        section: MemorySection,
        agent_id: Option<&str>,
        now_unix: i64,
    ) -> Result<u64, MemoryError> {
        let org = org.checked(caps)?;
        if let Some(folder) = &org.folder {
            self.ensure_folder(folder, caps, now_unix)?;
        }
        let blob = self.seal(text)?;
        let hash = crypto::text_hash(text);
        self.conn.execute(
            "INSERT INTO memories (kind, text_cipher, source_chat, source_kind, \
             text_hash, created_unix, updated_unix, category, folder, pinned, \
             enabled, keywords, trigger_only, section, agent_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                kind,
                blob,
                source_chat,
                source_kind,
                hash,
                now_unix,
                org.category,
                org.folder,
                org.pinned as i64,
                org.enabled as i64,
                org.keywords,
                org.trigger_only as i64,
                section.wire(),
                agent_id
            ],
        )?;
        Ok(self.conn.last_insert_rowid() as u64)
    }

    /// Replace one memory's organisation, validated under
    /// the caps. Returns false when the id is not there.
    /// A custom folder named here is created when new.
    pub fn set_organisation(
        &self,
        id: u64,
        org: Organisation,
        caps: OrgCaps,
        now_unix: i64,
    ) -> Result<bool, MemoryError> {
        let org = org.checked(caps)?;
        if let Some(folder) = &org.folder {
            self.ensure_folder(folder, caps, now_unix)?;
        }
        let n = self.conn.execute(
            "UPDATE memories SET category = ?1, folder = ?2, pinned = ?3, \
             enabled = ?4, keywords = ?5, trigger_only = ?6, updated_unix = ?7 \
             WHERE id = ?8",
            params![
                org.category,
                org.folder,
                org.pinned as i64,
                org.enabled as i64,
                org.keywords,
                org.trigger_only as i64,
                now_unix,
                id as i64
            ],
        )?;
        Ok(n > 0)
    }

    /// Pin or unpin one memory. Pinned memories rank
    /// first in recall. False when the id is not there.
    pub fn set_pinned(&self, id: u64, pinned: bool, now_unix: i64) -> Result<bool, MemoryError> {
        let n = self.conn.execute(
            "UPDATE memories SET pinned = ?1, updated_unix = ?2 WHERE id = ?3",
            params![pinned as i64, now_unix, id as i64],
        )?;
        Ok(n > 0)
    }

    /// Enable or disable one memory. A disabled memory is
    /// never recalled; it stays listed so it can be
    /// enabled again. False when the id is not there.
    pub fn set_enabled(&self, id: u64, enabled: bool, now_unix: i64) -> Result<bool, MemoryError> {
        let n = self.conn.execute(
            "UPDATE memories SET enabled = ?1, updated_unix = ?2 WHERE id = ?3",
            params![enabled as i64, now_unix, id as i64],
        )?;
        Ok(n > 0)
    }

    /// Every custom folder name, in creation order. A
    /// folder also counts when a memory names it but its
    /// row is gone (an import names folders first), so
    /// names are the union of the folder rows and the
    /// folders memories carry, deduplicated by match key.
    pub fn folders(&self) -> Result<Vec<String>, MemoryError> {
        let mut out: Vec<String> = Vec::new();
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM memory_folders ORDER BY created_unix ASC, name ASC")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for row in rows {
            let name = row?;
            if !out.iter().any(|n| same_folder(Some(n), Some(&name))) {
                out.push(name);
            }
        }
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT folder FROM memories WHERE folder IS NOT NULL")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for row in rows {
            let name = row?;
            if !out.iter().any(|n| same_folder(Some(n), Some(&name))) {
                out.push(name);
            }
        }
        Ok(out)
    }

    /// Create a custom folder, or return the existing one
    /// with the same name in any case. Refuses past the
    /// folder count cap with the original's words.
    pub fn create_folder(
        &self,
        raw: &str,
        caps: OrgCaps,
        now_unix: i64,
    ) -> Result<String, MemoryError> {
        let name = checked_folder_name(raw, caps)?;
        self.ensure_folder(&name, caps, now_unix)
    }

    fn ensure_folder(
        &self,
        name: &str,
        caps: OrgCaps,
        now_unix: i64,
    ) -> Result<String, MemoryError> {
        let existing = self.folders()?;
        if let Some(found) = existing.iter().find(|n| same_folder(Some(n), Some(name))) {
            return Ok(found.clone());
        }
        if existing.len() >= caps.folder_max_count {
            return Err(MemoryError::BadOrganisation(format!(
                "You can have up to {} folders.",
                caps.folder_max_count
            )));
        }
        self.conn.execute(
            "INSERT INTO memory_folders (name, created_unix) VALUES (?1, ?2)",
            params![name, now_unix],
        )?;
        Ok(name.to_owned())
    }

    /// Rename a custom folder and every memory in it.
    /// Returns the new name. Refuses when the old folder
    /// is not there or the new name is already taken.
    pub fn rename_folder(
        &self,
        old: &str,
        raw: &str,
        caps: OrgCaps,
        now_unix: i64,
    ) -> Result<String, MemoryError> {
        let name = checked_folder_name(raw, caps)?;
        let existing = self.folders()?;
        let stored = existing
            .iter()
            .find(|n| same_folder(Some(n), Some(old)))
            .cloned()
            .ok_or_else(|| MemoryError::BadOrganisation("This folder was deleted.".to_owned()))?;
        if existing
            .iter()
            .any(|n| same_folder(Some(n), Some(&name)) && !same_folder(Some(n), Some(&stored)))
        {
            return Err(MemoryError::BadOrganisation(format!(
                "A folder named \"{name}\" already exists."
            )));
        }
        self.conn.execute(
            "UPDATE memory_folders SET name = ?1 WHERE name = ?2",
            params![name, stored],
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO memory_folders (name, created_unix) VALUES (?1, ?2)",
            params![name, now_unix],
        )?;
        self.conn.execute(
            "UPDATE memories SET folder = ?1, updated_unix = ?2 WHERE folder = ?3",
            params![name, now_unix, stored],
        )?;
        Ok(name)
    }

    /// Delete a custom folder. With `move_to` (a category
    /// and optional custom folder, already resolved),
    /// its memories move there; without it they move to
    /// their own category's built-in folder, never
    /// deleted. NG26 owns folder deletion with digests;
    /// this is the plain organisation move. Returns how
    /// many memories moved.
    pub fn delete_folder(
        &self,
        name: &str,
        move_to: Option<&Organisation>,
        caps: OrgCaps,
        now_unix: i64,
    ) -> Result<u64, MemoryError> {
        if let Some(org) = move_to {
            if let Some(folder) = &org.folder {
                self.ensure_folder(folder, caps, now_unix)?;
            }
        }
        let existing = self.folders()?;
        let stored = existing
            .iter()
            .find(|n| same_folder(Some(n), Some(name)))
            .cloned()
            .ok_or_else(|| MemoryError::BadOrganisation("This folder was deleted.".to_owned()))?;
        let (category, folder): (Option<String>, Option<String>) = match move_to {
            Some(org) => (Some(org.category.clone()), org.folder.clone()),
            None => (None, None),
        };
        let n = match (category, folder) {
            (Some(cat), folder) => self.conn.execute(
                "UPDATE memories SET folder = ?1, category = ?2, updated_unix = ?3 \
                 WHERE folder = ?4",
                params![folder, cat, now_unix, stored],
            )?,
            (None, _) => self.conn.execute(
                "UPDATE memories SET folder = NULL, updated_unix = ?1 WHERE folder = ?2",
                params![now_unix, stored],
            )?,
        };
        self.conn.execute(
            "DELETE FROM memory_folders WHERE name = ?1",
            params![stored],
        )?;
        Ok(n as u64)
    }

    /// Move memories into a target folder or category,
    /// creating a custom folder when it is new. A memory
    /// moved into a custom folder keeps its category, so
    /// moving it back out lands it where it came from
    /// (the original's moveMemories rule). Returns how
    /// many moved.
    pub fn move_memories(
        &self,
        ids: &[u64],
        target_category: &str,
        target_folder: Option<&str>,
        caps: OrgCaps,
        now_unix: i64,
    ) -> Result<u64, MemoryError> {
        let (category, folder) = crate::org::folder_target(target_folder, target_category, caps)?;
        if let Some(name) = &folder {
            self.ensure_folder(name, caps, now_unix)?;
        }
        let mut moved = 0u64;
        for id in ids {
            let Some(current) = self.get(*id)? else {
                continue;
            };
            let next_category = if folder.is_some() {
                current.org.category.clone()
            } else {
                category.clone()
            };
            if current.org.folder == folder && current.org.category == next_category {
                continue;
            }
            let mut org = current.org.clone();
            org.category = next_category;
            org.folder = folder.clone();
            if self.set_organisation(*id, org, caps, now_unix)? {
                moved += 1;
            }
        }
        Ok(moved)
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

    /// Insert with organisation, section, and owner and an
    /// explicit created time, for import, which preserves
    /// the original save date, the entry's organisation,
    /// and its section and owner (NG24 and NG25 together).
    pub(crate) fn add_preserving_created_full(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        org: Organisation,
        section: MemorySection,
        agent_id: Option<&str>,
        project: &str,
        created_unix: i64,
        now_unix: i64,
    ) -> Result<u64, MemoryError> {
        let blob = self.seal(text)?;
        let hash = crypto::text_hash(text);
        self.conn.execute(
            "INSERT INTO memories (kind, text_cipher, source_chat, source_kind, \
             text_hash, created_unix, updated_unix, category, folder, pinned, \
             enabled, keywords, trigger_only, section, agent_id, project) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                kind,
                blob,
                source_chat,
                source_kind,
                hash,
                created_unix,
                now_unix,
                org.category,
                org.folder,
                org.pinned as i64,
                org.enabled as i64,
                org.keywords,
                org.trigger_only as i64,
                section.wire(),
                agent_id,
                project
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
    fn organisation_round_trips_and_migration_keeps_flat_memories() {
        let s = store();
        let org = Organisation {
            category: "preference".into(),
            folder: Some("Lease 2027".into()),
            pinned: true,
            enabled: false,
            keywords: "Rent, lease".into(),
            trigger_only: true,
        };
        let id = s
            .add_organised(
                "fact",
                "rent is due on the first",
                "c",
                "typed",
                org,
                OrgCaps::default(),
                100,
            )
            .unwrap();
        let got = s.get(id).unwrap().unwrap();
        assert_eq!(got.org.category, "PREFERENCE");
        assert_eq!(got.org.folder.as_deref(), Some("Lease 2027"));
        assert!(got.org.pinned);
        assert!(!got.org.enabled);
        assert_eq!(got.org.keywords, "rent, lease");
        assert!(got.org.trigger_only);
        assert_eq!(s.folders().unwrap(), vec!["Lease 2027".to_string()]);

        assert!(s.set_pinned(id, false, 110).unwrap());
        assert!(s.set_enabled(id, true, 110).unwrap());
        let got = s.get(id).unwrap().unwrap();
        assert!(!got.org.pinned);
        assert!(got.org.enabled);

        // A trigger-only memory with no keywords is refused
        // in the original's words.
        let bad = Organisation {
            trigger_only: true,
            ..Default::default()
        };
        let err = s
            .add_organised("fact", "lore", "c", "typed", bad, OrgCaps::default(), 120)
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "Add at least one trigger word, or turn off \"Only when triggered\"."
        );

        // Folder moves keep the category into a custom
        // folder and restore it on the way back out.
        let moved = s
            .move_memories(&[id], "FACT", Some("Trips"), OrgCaps::default(), 130)
            .unwrap();
        assert_eq!(moved, 1);
        let got = s.get(id).unwrap().unwrap();
        assert_eq!(got.org.folder.as_deref(), Some("Trips"));
        assert_eq!(got.org.category, "PREFERENCE");
        let moved = s
            .delete_folder("Trips", None, OrgCaps::default(), 140)
            .unwrap();
        assert_eq!(moved, 1);
        let got = s.get(id).unwrap().unwrap();
        assert_eq!(got.org.folder, None);
        assert_eq!(got.org.category, "PREFERENCE");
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

    #[test]
    fn pre_organisation_file_loads_with_defaults_intact() {
        // Build a file with the pre-NG24 schema only, one
        // sealed memory inside, then open it through the
        // store: the migration adds the columns and the
        // memory reads back with organisation defaults.
        let dir =
            std::env::temp_dir().join(format!("pa-memory-migrate-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.db");
        let key = [5u8; 32];
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE memories (id INTEGER PRIMARY KEY, kind TEXT NOT NULL, \
                 text_cipher BLOB NOT NULL, source_chat TEXT NOT NULL, \
                 source_kind TEXT NOT NULL, text_hash TEXT NOT NULL, \
                 created_unix INTEGER NOT NULL, updated_unix INTEGER NOT NULL);",
            )
            .unwrap();
            let blob = crypto::seal(&key, "a flat memory from the shipped build").unwrap();
            conn.execute(
                "INSERT INTO memories (kind, text_cipher, source_chat, source_kind, \
                 text_hash, created_unix, updated_unix) VALUES ('fact', ?1, 'c', 'typed', 'h', 42, 42)",
                params![blob],
            )
            .unwrap();
        }
        let s = Store::open(&path, &key).unwrap();
        let list = s.list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].text, "a flat memory from the shipped build");
        assert_eq!(list[0].created_unix, 42);
        assert_eq!(list[0].org, Organisation::default());
        // Reopening is stable: migration is idempotent.
        let s = Store::open(&path, &key).unwrap();
        assert_eq!(s.list().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn sectioned_add_and_set_section_round_trip() {
        let s = store();
        let plain = s.add("fact", "flat pool note", "c", "typed", 100).unwrap();
        let got = s.get(plain).unwrap().unwrap();
        assert_eq!(got.section, "SHARED");
        assert_eq!(got.agent_id, None);

        let priv_id = s
            .add_sectioned(
                "fact",
                "nova only note",
                "c",
                "typed",
                200,
                MemorySection::Chat,
                Some("nova"),
            )
            .unwrap();
        let got = s.get(priv_id).unwrap().unwrap();
        assert_eq!(got.section, "CHAT");
        assert_eq!(got.agent_id.as_deref(), Some("nova"));

        assert!(s
            .set_section(plain, MemorySection::Code, None, 300)
            .unwrap());
        let got = s.get(plain).unwrap().unwrap();
        assert_eq!(got.section, "CODE");
        assert_eq!(got.updated_unix, 300);
        assert!(!s.set_section(9999, MemorySection::Code, None, 300).unwrap());
    }

    #[test]
    fn pre_section_store_migrates_with_shared_defaults() {
        // Build a database with the pre-NG25 schema by hand,
        // with one memory in it, then open it through the
        // store: the row must load as SHARED with no owner
        // and its text intact. The directory name is this
        // test's alone: the NG24 migration test runs in the
        // same binary and the two must not share a file.
        let dir = std::env::temp_dir().join(format!(
            "pa-memory-section-migrate-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("memory.db");
        let key = [9u8; 32];
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE memories (
                    id INTEGER PRIMARY KEY,
                    kind TEXT NOT NULL,
                    text_cipher BLOB NOT NULL,
                    source_chat TEXT NOT NULL,
                    source_kind TEXT NOT NULL,
                    text_hash TEXT NOT NULL,
                    created_unix INTEGER NOT NULL,
                    updated_unix INTEGER NOT NULL
                );",
            )
            .unwrap();
            let blob = crypto::seal(&key, "an old flat memory").unwrap();
            conn.execute(
                "INSERT INTO memories (kind, text_cipher, source_chat, source_kind, \
                 text_hash, created_unix, updated_unix) \
                 VALUES ('fact', ?1, 'c', 'typed', 'h', 10, 10)",
                params![blob],
            )
            .unwrap();
        }
        let s = Store::open(&path, &key).unwrap();
        let list = s.list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].text, "an old flat memory");
        assert_eq!(list[0].section, "SHARED");
        assert_eq!(list[0].agent_id, None);
        // Reopening runs the migration again without harm.
        let s = Store::open(&path, &key).unwrap();
        assert_eq!(s.list().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
