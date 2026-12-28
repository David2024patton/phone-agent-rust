//! The encrypted export and its restore: the owner's way
//! to carry memories to a replacement phone.
//!
//! The export is sealed under a password the owner sets for
//! the export, never the device key, so it restores anywhere.
//! The envelope is one JSON file naming its format, version,
//! KDF, salt, nonce, and ciphertext. Every import failure,
//! wrong password, malformed file, or unreadable file, is
//! the same single plain-words error: the password does not
//! open this export file. Nothing about the file's insides
//! leaks through which step failed.

use std::path::Path;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::crypto;
use crate::error::MemoryError;
use crate::model::{ExportInfo, ImportReport};
use crate::store::Store;

/// The envelope format name, checked on import.
const FORMAT: &str = "alphaaide-memory-export";
/// The envelope version this crate writes and reads.
const VERSION: u32 = 1;
/// The KDF name, checked on import.
const KDF: &str = "pbkdf2-sha256";

/// The export envelope, exactly the fields on disk.
#[derive(Serialize, Deserialize)]
struct Envelope {
    format: String,
    version: u32,
    kdf: String,
    iterations: u32,
    salt: String,
    nonce: String,
    ciphertext: String,
}

/// One memory inside the sealed plaintext. The section
/// and owner fields (NG25) carry serde defaults, so an
/// export written before sections existed still imports:
/// its memories land in SHARED with no owner, exactly the
/// flat pool they came from.
#[derive(Serialize, Deserialize)]
struct ExportEntry {
    kind: String,
    text: String,
    source_chat: String,
    source_kind: String,
    created_unix: i64,
    /// Organisation (NG24). Defaulted on read, so an
    /// export written before organisation existed still
    /// opens and its entries land with the defaults.
    #[serde(default)]
    category: String,
    #[serde(default)]
    folder: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default = "default_enabled")]
    enabled: bool,
    #[serde(default)]
    keywords: String,
    #[serde(default)]
    trigger_only: bool,
    #[serde(default = "default_shared_section")]
    section: String,
    #[serde(default)]
    agent_id: Option<String>,
    /// The project scope (KG31). Absent in exports written
    /// before project scopes existed; those entries restore
    /// into the shared pool.
    #[serde(default)]
    project: String,
}

fn default_enabled() -> bool {
    true
}

/// The serde default for [`ExportEntry::section`].
fn default_shared_section() -> String {
    "SHARED".to_owned()
}

impl Store {
    /// Write every memory to `path`, sealed under `password`
    /// with PBKDF2 at `kdf_iterations`, and record the export
    /// in the store (the forget cascade names exports from
    /// that record). Returns the export's info.
    pub fn export_to_file(
        &self,
        path: &Path,
        password: &str,
        kdf_iterations: u32,
        now_unix: i64,
    ) -> Result<ExportInfo, MemoryError> {
        // Chronological order in the file: list() is newest
        // first, so reverse it.
        let mut memories = self.list()?;
        memories.reverse();
        let ids: Vec<u64> = memories.iter().map(|m| m.id).collect();
        let entries: Vec<ExportEntry> = memories
            .iter()
            .map(|m| ExportEntry {
                kind: m.kind.clone(),
                text: m.text.clone(),
                source_chat: m.source_chat.clone(),
                source_kind: m.source_kind.clone(),
                created_unix: m.created_unix,
                category: m.org.category.clone(),
                folder: m.org.folder.clone(),
                pinned: m.org.pinned,
                enabled: m.org.enabled,
                keywords: m.org.keywords.clone(),
                trigger_only: m.org.trigger_only,
                section: m.section.clone(),
                agent_id: m.agent_id.clone(),
                project: m.project.clone(),
            })
            .collect();
        let plain =
            serde_json::to_vec(&entries).map_err(|e| MemoryError::ExportFile(e.to_string()))?;

        let salt = crypto::random_bytes::<{ crypto::SALT_LEN }>();
        let nonce = crypto::random_bytes::<{ crypto::NONCE_LEN }>();
        let key = Zeroizing::new(crypto::derive_export_key(password, &salt, kdf_iterations));
        let ct = crypto::seal_with_nonce(&key, &nonce, &plain)?;

        let envelope = Envelope {
            format: FORMAT.to_owned(),
            version: VERSION,
            kdf: KDF.to_owned(),
            iterations: kdf_iterations,
            salt: crypto::b64_encode(&salt),
            nonce: crypto::b64_encode(&nonce),
            ciphertext: crypto::b64_encode(&ct),
        };
        let text = serde_json::to_string_pretty(&envelope)
            .map_err(|e| MemoryError::ExportFile(e.to_string()))?;
        std::fs::write(path, text).map_err(|e| MemoryError::ExportFile(e.to_string()))?;

        self.record_export(&ids, now_unix)
    }

    /// Restore memories from an export file written by
    /// [`Store::export_to_file`]. Rows whose normalized text
    /// is already in this store are skipped as duplicates;
    /// the rest keep their original kind, source, and
    /// created date, sealed under this store's own key.
    pub fn import_from_file(
        &self,
        path: &Path,
        password: &str,
        now_unix: i64,
    ) -> Result<ImportReport, MemoryError> {
        // One error for every failure below this line.
        let fail = MemoryError::ExportPassword;

        let text = std::fs::read_to_string(path).map_err(|_| MemoryError::ExportPassword)?;
        let envelope: Envelope =
            serde_json::from_str(&text).map_err(|_| MemoryError::ExportPassword)?;
        if envelope.format != FORMAT || envelope.version != VERSION || envelope.kdf != KDF {
            return Err(fail);
        }
        if envelope.iterations == 0 {
            return Err(MemoryError::ExportPassword);
        }
        let salt = crypto::b64_decode(&envelope.salt)?;
        let nonce_bytes = crypto::b64_decode(&envelope.nonce)?;
        let nonce: [u8; crypto::NONCE_LEN] = nonce_bytes
            .try_into()
            .map_err(|_| MemoryError::ExportPassword)?;
        let ct = crypto::b64_decode(&envelope.ciphertext)?;

        let key = Zeroizing::new(crypto::derive_export_key(
            password,
            &salt,
            envelope.iterations,
        ));
        let plain = crypto::open_with_nonce(&key, &nonce, &ct)?;
        let entries: Vec<ExportEntry> =
            serde_json::from_slice(&plain).map_err(|_| MemoryError::ExportPassword)?;

        let mut report = ImportReport {
            added: 0,
            skipped_duplicates: 0,
        };
        for entry in &entries {
            if self.has_hash(&crypto::text_hash(&entry.text))? {
                report.skipped_duplicates += 1;
            } else {
                self.add_preserving_created_full(
                    &entry.kind,
                    &entry.text,
                    &entry.source_chat,
                    &entry.source_kind,
                    crate::org::Organisation {
                        category: if entry.category.is_empty() {
                            "FACT".to_owned()
                        } else {
                            entry.category.clone()
                        },
                        folder: entry.folder.clone(),
                        pinned: entry.pinned,
                        enabled: entry.enabled,
                        keywords: entry.keywords.clone(),
                        trigger_only: entry.trigger_only,
                    }
                    .normalized(),
                    crate::section::MemorySection::from_stored(Some(&entry.section)),
                    entry.agent_id.as_deref(),
                    &entry.project,
                    entry.created_unix,
                    now_unix,
                )?;
                report.added += 1;
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(key: u8) -> Store {
        Store::open_in_memory(&[key; 32]).unwrap()
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pa-memory-export-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn export_restores_into_a_fresh_store_with_a_different_key() {
        // The clean-install restore proof: a new store under
        // a different device key gets the memories back from
        // the password alone.
        let a = store(7);
        a.add(
            "fact",
            "David takes black coffee, no sugar",
            "chat-1",
            "typed",
            100,
        )
        .unwrap();
        a.add(
            "experience",
            "the mower stalled twice",
            "chat-2",
            "typed",
            200,
        )
        .unwrap();
        let path = temp_path("restore.json");
        let info = a
            .export_to_file(&path, "a good password", 1000, 300)
            .unwrap();
        assert_eq!(info.memory_count, 2);
        assert_eq!(info.created_unix, 300);

        // The export file itself never shows the text.
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("black coffee"));
        assert!(raw.contains("alphaaide-memory-export"));

        let b = store(9);
        let report = b.import_from_file(&path, "a good password", 400).unwrap();
        assert_eq!(report.added, 2);
        assert_eq!(report.skipped_duplicates, 0);
        let list = b.list().unwrap();
        assert_eq!(list.len(), 2);
        // Newest first, original created dates preserved.
        assert_eq!(list[0].text, "the mower stalled twice");
        assert_eq!(list[0].created_unix, 200);
        assert_eq!(list[1].text, "David takes black coffee, no sugar");
        assert_eq!(list[1].created_unix, 100);
        assert_eq!(list[1].source_kind, "typed");
    }

    #[test]
    fn export_restores_organisation() {
        use crate::org::{OrgCaps, Organisation};
        let a = store(7);
        a.add_organised(
            "fact",
            "rent is due on the first",
            "c",
            "typed",
            Organisation {
                category: "PREFERENCE".into(),
                folder: Some("Lease 2027".into()),
                pinned: true,
                enabled: true,
                keywords: "rent".into(),
                trigger_only: true,
            },
            OrgCaps::default(),
            100,
        )
        .unwrap();
        let path = temp_path("org.json");
        a.export_to_file(&path, "pw", 1000, 200).unwrap();
        let b = store(9);
        let report = b.import_from_file(&path, "pw", 300).unwrap();
        assert_eq!(report.added, 1);
        let got = b.list().unwrap().remove(0);
        assert_eq!(got.org.category, "PREFERENCE");
        assert_eq!(got.org.folder.as_deref(), Some("Lease 2027"));
        assert!(got.org.pinned);
        assert_eq!(got.org.keywords, "rent");
        assert!(got.org.trigger_only);
    }

    #[test]
    fn wrong_password_fails_with_the_one_plain_error() {
        let a = store(7);
        a.add("fact", "a private fact", "c", "typed", 100).unwrap();
        let path = temp_path("wrongpw.json");
        a.export_to_file(&path, "right password", 1000, 200)
            .unwrap();

        let b = store(7);
        let err = b
            .import_from_file(&path, "wrong password", 300)
            .unwrap_err();
        assert!(matches!(err, MemoryError::ExportPassword));
        assert_eq!(
            err.to_string(),
            "the password does not open this export file"
        );
        assert!(!err.to_string().contains("private"));
        assert!(b.list().unwrap().is_empty());
    }

    #[test]
    fn import_dedupes_by_normalized_text() {
        let a = store(7);
        a.add("fact", "Likes  Black Coffee", "c", "typed", 100)
            .unwrap();
        a.add("fact", "the fence is cedar", "c", "typed", 110)
            .unwrap();
        let path = temp_path("dedupe.json");
        a.export_to_file(&path, "pw", 1000, 200).unwrap();

        let b = store(8);
        // Same text, different case and spacing: a duplicate.
        b.add("fact", "likes black coffee", "other", "typed", 50)
            .unwrap();
        let report = b.import_from_file(&path, "pw", 300).unwrap();
        assert_eq!(report.added, 1);
        assert_eq!(report.skipped_duplicates, 1);
        assert_eq!(b.list().unwrap().len(), 2);

        // Importing the same file twice adds nothing.
        let again = b.import_from_file(&path, "pw", 400).unwrap();
        assert_eq!(again.added, 0);
        assert_eq!(again.skipped_duplicates, 2);
    }

    #[test]
    fn export_records_itself_for_the_forget_report() {
        let a = store(7);
        let id = a.add("fact", "a noted fact", "c", "typed", 100).unwrap();
        let path = temp_path("recorded.json");
        let info = a.export_to_file(&path, "pw", 1000, 200).unwrap();
        let naming = a.exports_naming(id).unwrap();
        assert_eq!(naming, vec![info]);
        assert!(a.exports_naming(9999).unwrap().is_empty());
    }
}
