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
    /// The project this memory is scoped to (KG31). The
    /// empty string is the shared pool, visible in every
    /// context; a named project is visible only in that
    /// project's context. See `crate::scope`.
    pub project: String,
    /// The chat the memory was saved from.
    pub source_chat: String,
    /// The Pro that spoke the words this memory was saved
    /// from, when the memory came from a crew exchange
    /// (Phase 22 Step 4). Empty for solo memories. The
    /// crew memory rule scopes recall by this id together
    /// with the crew record for `source_chat`'s thread.
    pub speaker_pro_id: String,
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
    /// True when this memory is a reviewed consolidation
    /// digest (NG26): its text replaced a cluster of
    /// originals the owner reviewed and approved.
    pub is_summary: bool,
    /// The digest this memory was folded into (NG26), or
    /// `None` when it stands on its own. A folded original
    /// stays in the store, hidden from lists and recall,
    /// until the digest's originals are restored.
    pub consolidated_into: Option<u64>,
    /// When recall last marked this memory as used, unix
    /// seconds; 0 when it was never used (NG27 decay).
    pub last_used_unix: i64,
    /// How many times recall marked this memory as used
    /// (NG27 decay). The enabled flag the decay trim
    /// flips is the organisation's, on `org.enabled`
    /// (NG24), so hygiene composes with organisation
    /// instead of carrying a second enabled value.
    pub use_count: u64,
}

/// The plain-value caps the consolidation planner and
/// the graph builder run under. Every value comes from a
/// named setting in core/01-config; the caller reads the
/// settings and passes the values in, so this crate keeps
/// depending on no other pa-* crate.
#[derive(Debug, Clone, PartialEq)]
pub struct ConsolidationCaps {
    /// Smallest cluster of related memories a plan may
    /// fold into one digest.
    pub min_cluster: u32,
    /// Longest digest text a plan may build, in
    /// characters.
    pub max_digest_chars: u32,
    /// Heading over the fact bullets in a built digest.
    pub fact_heading: String,
    /// Heading over the experience bullets in a built
    /// digest.
    pub experience_heading: String,
    /// How many links each memory may start in the
    /// graph the planner clusters over.
    pub graph_max_links_per_node: u32,
    /// The weakest link strength the graph keeps.
    pub graph_min_strength: f64,
    /// A word used by more than this fraction of all
    /// memories is skipped when links are scored.
    pub graph_common_word_fraction: f64,
    /// The floor under the common-word cap.
    pub graph_common_word_floor: u32,
}

/// One proposed consolidation, built for review: the
/// originals it would fold, the digest text built from
/// them, and a fingerprint of the originals as they
/// stood when the plan was built. Nothing is stored
/// until the owner approves; approval re-checks the
/// fingerprint, so a memory that changed since the
/// review refuses the consolidation in plain words,
/// the original's review shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsolidationPlan {
    /// The originals the digest would replace, oldest
    /// first.
    pub original_ids: Vec<u64>,
    /// The built digest text, ready for the owner to
    /// read and edit in the review.
    pub text: String,
    /// A hash over the originals' ids and text hashes
    /// at plan time. Approval compares it against the
    /// store as it stands then.
    pub fingerprint: String,
}

/// The outcome of restoring one digest's originals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreReport {
    /// How many originals stand on their own again.
    pub restored: u64,
    /// True when the digest row was deleted because its
    /// text was never edited after the review. An edited
    /// digest stays as a memory, disabled for later
    /// review, so the owner's edited words are not
    /// thrown away.
    pub digest_deleted: bool,
}

/// One live digest and the originals folded into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestInfo {
    /// The digest memory itself.
    pub summary: Memory,
    /// The originals folded into it, oldest first.
    pub originals: Vec<Memory>,
}

/// Why two memories are linked in the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkWhy {
    /// They share trigger words (NG24's keywords).
    /// A shared keyword earns the original's 0.45
    /// strength bonus over the pair's topic strength.
    Keyword,
    /// They talk about the same things: shared words
    /// scored over both texts.
    Topic,
}

impl LinkWhy {
    /// The wire word for this reason.
    pub fn wire_word(&self) -> &'static str {
        match self {
            LinkWhy::Keyword => "keyword",
            LinkWhy::Topic => "topic",
        }
    }
}

/// One hub of the memory graph: one folder, keyed the
/// original's way, "c:CATEGORY" for a built-in folder
/// and "f:Name" for a custom folder. The branch that
/// first built the graph keyed hubs "c:KIND" because
/// its store had no folders; the folder keys took over
/// when NG24 landed ahead of this release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphHub {
    /// The hub key, for example "c:FACT" or "f:Apiary".
    pub key: String,
    /// How many live memories sit in this hub.
    pub size: u64,
}

/// One node of the memory graph: a live memory and the
/// hub it sits in, by index into the graph's hub list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphNode {
    /// The memory this node stands for.
    pub memory_id: u64,
    /// Index into the graph's hub list.
    pub hub: usize,
}

/// One link between two graph nodes, by index into the
/// graph's node list.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphLink {
    /// First node index; always the smaller one.
    pub a: usize,
    /// Second node index.
    pub b: usize,
    /// Link strength, from 0 to 1.
    pub strength: f64,
    /// Why the two memories are linked.
    pub why: LinkWhy,
}

/// The folder-hub memory graph view data (NG26): hubs,
/// nodes, and links over the live memories, ready for
/// the memory surface to draw or list.
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryGraph {
    /// One hub per folder present among live memories.
    pub hubs: Vec<GraphHub>,
    /// One node per live memory, newest first, matching
    /// the store list order the surface already shows.
    pub nodes: Vec<GraphNode>,
    /// The links, sorted by node index pair.
    pub links: Vec<GraphLink>,
}

impl MemoryGraph {
    /// The node indexes linked to `node`, in link order.
    pub fn neighbours(&self, node: usize) -> Vec<usize> {
        self.links
            .iter()
            .filter_map(|link| {
                if link.a == node {
                    Some(link.b)
                } else if link.b == node {
                    Some(link.a)
                } else {
                    None
                }
            })
            .collect()
    }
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
