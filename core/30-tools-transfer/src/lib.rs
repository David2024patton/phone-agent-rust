//! Module 30-tools-transfer: the file transfer tool
//! families (parity item KG23).
//!
//! The original's transfer families, one module each:
//! the TransferFiles contract with its local
//! implementation (stat, list, read, mkdir, atomic
//! write; symbolic links and special files never
//! served), the SHA-256 sync engine (preview, then
//! apply; replacements only with the replace flag;
//! nothing ever deleted), the saved FTP and SFTP sync
//! profiles with their validation, a passive FTP
//! client, a passive FTP share server (no anonymous
//! login, no active mode, no shell commands), and the
//! SFTP remote workspace in the original's SshFs shape
//! (pinned host key, path containment, 32 MiB read cap,
//! staged write published by rename).
//!
//! Nine agent tools ride this crate: transfer_sync_preview,
//! transfer_sync_apply, transfer_share_start,
//! transfer_share_status, transfer_share_stop,
//! remote_stat, remote_list, remote_read, and
//! remote_write. The world acting ones carry the world
//! acting class, so they ride the existing approvals
//! ladder and the BLOCKED floor exactly like the other
//! workspace tools; no second gate exists here.
//!
//! Debugging, linting, and telemetry are built in from
//! birth: every outcome carries plain diag lines (event
//! names and proof words only, never a path, a host, a
//! credential, or file content) and the diag module
//! names the Beacon pulse events for this family.
//!
//! Honest limit, stated once here and in
//! DRIFT-0.36.83: FTP sync and the FTP server are real
//! std network code. SFTP rides a transport seam
//! (remote::RemoteBackend); this build bundles no SSH
//! library, so the production backend refuses plainly
//! with the not-provisioned sentence until an SSH
//! backend is provisioned. The seam, containment, and
//! atomic write flow are proven with a fake backend.

pub mod config;
pub mod contract;
pub mod diag;
pub mod files;
pub mod ftp_client;
pub mod ftp_server;
pub mod paths;
pub mod profile;
pub mod remote;
pub mod sync;
pub mod tools;

pub use config::TransferConfig;
pub use contract::{
    class_default_on, is_transfer_tool, spec_for, ToolSpec, TOOL_FAMILY, TOOL_SPECS,
};
pub use files::{LocalTransferFiles, TransferEntry, TransferFiles};
pub use ftp_server::ShareServer;
pub use profile::{SyncProfile, SyncProtocol};
pub use remote::{RemoteBackend, RemoteWorkspace};
pub use sync::{SyncDirection, SyncPlan, SyncResult};
pub use tools::{run_tool, tool_definitions, TransferToolOutcome};
