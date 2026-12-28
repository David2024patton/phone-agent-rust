//! The transfer tools contract table: one entry per
//! tool, naming the tool, its plain title, its class,
//! its model facing description, and its one line plain
//! description for the toggle sheet. This table is the
//! single place the family is listed.

/// The tool family name the registry loads this crate under.
pub const TOOL_FAMILY: &str = "transfer_tools";

/// One tool in the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    pub name: &'static str,
    pub title: &'static str,
    pub class: &'static str,
    pub description: &'static str,
    pub line: &'static str,
}

/// Every tool in the family.
pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec { name: "transfer_sync_preview", title: "Preview a file sync", class: "read_only",
        description: "Preview an FTP or SFTP sync between the workspace and a saved remote folder: lists new files, replacements, and unchanged entries by SHA-256 hash, without moving anything. Nothing is ever deleted by a sync.",
        line: "Preview what a sync would copy, without moving files." },
    ToolSpec { name: "transfer_sync_apply", title: "Apply a file sync", class: "world_acting",
        description: "Apply the last previewed sync plan: copies new files, and replaces existing files only when replace is true. The destination hash is rechecked before every publish, and nothing is deleted. Runs as a modifying operation, so the user approves it first.",
        line: "Copy the previewed sync files to the other side." },
    ToolSpec { name: "transfer_share_start", title: "Start FTP sharing", class: "world_acting",
        description: "Start the passive FTP server sharing the workspace folder, read only unless writable is true. Loopback only unless lan is true. Runs as a modifying operation, so the user approves it first.",
        line: "Share the workspace over passive FTP." },
    ToolSpec { name: "transfer_share_status", title: "FTP sharing status", class: "read_only",
        description: "Report whether the FTP share server is running, its port, bind scope, read only state, and connected client count.",
        line: "Say whether FTP sharing is running." },
    ToolSpec { name: "transfer_share_stop", title: "Stop FTP sharing", class: "world_acting",
        description: "Stop the FTP share server. Runs as a modifying operation, so the user approves it first.",
        line: "Stop sharing the workspace over FTP." },
    ToolSpec { name: "remote_stat", title: "Remote file info", class: "read_only",
        description: "Stat one path in the saved SFTP remote workspace: whether it exists, whether it is a folder, and its size.",
        line: "Check one file in the remote workspace." },
    ToolSpec { name: "remote_list", title: "Remote folder list", class: "read_only",
        description: "List one folder in the saved SFTP remote workspace, sorted by path. Symbolic links and special files are never listed.",
        line: "List a folder in the remote workspace." },
    ToolSpec { name: "remote_read", title: "Remote file read", class: "read_only",
        description: "Read one file from the saved SFTP remote workspace as text, capped at the remote read cap (32 MiB in the original).",
        line: "Read one file from the remote workspace." },
    ToolSpec { name: "remote_write", title: "Remote file write", class: "world_acting",
        description: "Write one file into the saved SFTP remote workspace through a temporary file published by rename, so a failed write never replaces the old file. Runs as a modifying operation, so the user approves it first.",
        line: "Write one file into the remote workspace." },
];

pub fn is_transfer_tool(name: &str) -> bool {
    spec_for(name).is_some()
}
pub fn spec_for(name: &str) -> Option<&'static ToolSpec> {
    TOOL_SPECS.iter().find(|s| s.name == name)
}
pub fn class_default_on(class: &str) -> bool {
    matches!(class, "read_only")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn family_has_nine_unique_tools() {
        assert_eq!(TOOL_SPECS.len(), 9);
        let mut names: Vec<&str> = TOOL_SPECS.iter().map(|s| s.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 9);
        assert!(is_transfer_tool("transfer_sync_preview"));
        assert!(!is_transfer_tool("read_file"));
    }
    #[test]
    fn world_acting_starts_off_read_only_on() {
        assert!(class_default_on("read_only"));
        assert!(!class_default_on("world_acting"));
    }
}
