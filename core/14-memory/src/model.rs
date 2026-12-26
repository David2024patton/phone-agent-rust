//! The plain data shapes the memory store hands out. None of
//! them carries the store key or a sealed blob; text here is
//! always opened (decrypted) text.

/// One remembered fact or experience.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Memory {
    /// Row id, the number recall bullets cite as `(#id)`.
    pub id: u64,
    /// What kind of memory this is: "fact" or "experience".
    pub kind: String,
    /// The remembered text, opened.
    pub text: String,
    /// The chat the memory was saved from.
    pub source_chat: String,
    /// How the memory arrived: typed by David, or the name of
    /// the other source kind the caller recorded.
    pub source_kind: String,
    /// When the memory was first saved, unix seconds.
    pub created_unix: i64,
    /// When the memory text last changed, unix seconds.
    pub updated_unix: i64,
    /// The memory's organisation (NG24): category, folder,
    /// pinned, enabled, keywords, and trigger-only. A
    /// memory saved before organisation existed loads
    /// with the defaults on this value.
    pub org: crate::org::Organisation,
    /// The memory's section (NG25): "CHAT", "CODE", or
    /// "SHARED". A memory saved before sections existed
    /// loads as "SHARED", so it stays available to every
    /// mode exactly as before.
    pub section: String,
    /// The owning agent (Pro) id for a private memory
    /// (NG25), or None for the shared pool. A private
    /// memory is recalled only by the Pro named here.
    pub agent_id: Option<String>,
}

/// One export file's record: when it was made and how many
/// memories it carried. The forget cascade names these for any
/// export that contains the forgotten memory, because the app
/// cannot reach into a file the owner already took away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportInfo {
    /// Export row id.
    pub id: u64,
    /// When the export was made, unix seconds.
    pub created_unix: i64,
    /// How many memories the export carried.
    pub memory_count: u64,
}

/// The outcome of forgetting one memory: whether it was there,
/// how much run state was scrubbed of it, and which exports
/// still name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgetReport {
    /// True when the memory existed and was deleted.
    pub forgotten: bool,
    /// Checkpoints whose payload changed when scrubbed.
    pub checkpoints_scrubbed: u32,
    /// Scratchpads whose text changed when scrubbed (0 or 1
    /// per chat, summed across chats).
    pub scratchpad_scrubbed: u32,
    /// Todo items dropped because they carried the memory.
    pub todos_scrubbed: u32,
    /// Exports that contain this memory, read before the
    /// delete. The app cannot reach into these files.
    pub exports: Vec<ExportInfo>,
}

/// One chat's session checkpoint: where a long job stopped,
/// so it can resume after the app is killed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    /// The chat this checkpoint belongs to.
    pub chat_id: String,
    /// The checkpoint payload, opened JSON text.
    pub payload_json: String,
    /// A short plain word for the run state, such as
    /// "running" or "waiting".
    pub state_word: String,
    /// When the checkpoint was last saved, unix seconds.
    pub updated_unix: i64,
}

/// The outcome of one recall selection: the chosen memories,
/// the ready-to-insert block text, and its token estimate.
/// When nothing is selected, `block_text` is empty and
/// `token_estimate` is 0, so the caller inserts nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recall {
    /// The selected memories, in block order.
    pub memories: Vec<Memory>,
    /// Heading plus one bullet line per memory, or empty.
    pub block_text: String,
    /// Estimated tokens of `block_text`, 0 when empty.
    pub token_estimate: u64,
}

/// The outcome of importing one export file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// Memories newly added by the import.
    pub added: u64,
    /// Memories skipped because their text was already in
    /// the store (matched by normalized text hash).
    pub skipped_duplicates: u64,
}
