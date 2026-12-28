//! The family surface: the OpenAI style tool
//! definitions and the one run_tool entry the agent
//! loop calls. The sync plan from a preview is held in
//! the crate's plan slot, like the original's
//! SyncManager pending plan; apply consumes it. The
//! FTP share server is held in the share slot, like
//! the original's FtpShareManager.

use std::sync::Mutex;

use serde_json::{json, Value};

use crate::config::TransferConfig;
use crate::contract::{spec_for, TOOL_SPECS};
use crate::diag;
use crate::files::{LocalTransferFiles, TransferFiles};
use crate::ftp_client::FtpTransferFiles;
use crate::ftp_server::ShareServer;
use crate::profile::{SyncProfile, SyncProtocol};
use crate::remote::{
    NotProvisionedBackend, RemoteSyncFiles, RemoteWorkspace, SFTP_NOT_PROVISIONED,
};
use crate::sync::{self, SyncDirection, SyncPlan};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TransferToolOutcome {
    pub text: String,
    pub is_error: bool,
    pub proof: &'static str,
    pub notices: Vec<String>,
}

impl TransferToolOutcome {
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            proof: "executed",
            notices: Vec::new(),
        }
    }
    pub fn refused(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "refused",
            notices: Vec::new(),
        }
    }
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "error",
            notices: Vec::new(),
        }
    }
}

struct Slots {
    plan: Option<SyncPlan>,
    share: Option<ShareServer>,
}

static SLOTS: Mutex<Slots> = Mutex::new(Slots {
    plan: None,
    share: None,
});

fn parameters_for(name: &str) -> (Value, Vec<&'static str>) {
    let string = |d: &str| json!({"type": "string", "description": d});
    let boolean = |d: &str| json!({"type": "string", "description": d});
    match name {
        "transfer_sync_preview" => (
            json!({
                "direction": string("upload copies workspace files to the remote folder; download copies remote files into the workspace.")
            }),
            vec!["direction"],
        ),
        "transfer_sync_apply" => (
            json!({
                "replace": boolean("Pass \"true\" to replace files that already exist on the other side. Without it, replacements are skipped.")
            }),
            vec![],
        ),
        "transfer_share_start" => (
            json!({
                "writable": boolean("Pass \"true\" for a read and write share. Without it the share is read only."),
                "lan": boolean("Pass \"true\" to accept connections from the local network. Without it only this device can connect."),
                "port": {"type": "integer", "description": "Port to listen on. Defaults to the transfer share port setting."}
            }),
            vec![],
        ),
        "remote_stat" | "remote_list" | "remote_read" => (
            json!({
                "path": string("Path inside the remote workspace folder.")
            }),
            vec!["path"],
        ),
        "remote_write" => (
            json!({
                "path": string("Path inside the remote workspace folder."),
                "content": string("The file content to write.")
            }),
            vec!["path", "content"],
        ),
        _ => (json!({}), vec![]),
    }
}

pub fn tool_definitions(config: &TransferConfig) -> Value {
    if !config.master_enabled {
        return json!([]);
    }
    let tools: Vec<Value> = TOOL_SPECS
        .iter()
        .filter(|spec| config.enabled(spec.name))
        .map(|spec| {
            let (properties, required) = parameters_for(spec.name);
            json!({
                "type": "function",
                "function": {
                    "name": spec.name,
                    "description": spec.description,
                    "parameters": {"type": "object", "properties": properties, "required": required}
                }
            })
        })
        .collect();
    Value::Array(tools)
}

fn arg_string(arguments: &Value, key: &str) -> Option<String> {
    arguments
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::to_owned)
}
fn arg_bool(arguments: &Value, key: &str) -> bool {
    match arguments.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "true",
        _ => false,
    }
}

fn profile(config: &TransferConfig) -> Result<SyncProfile, String> {
    if config.sync_profile_json.trim().is_empty() {
        return Err("No sync connection is saved. Save one in Settings, Connections, FTP / SFTP sync first.".to_owned());
    }
    let profile = SyncProfile::from_json(&config.sync_profile_json)?;
    profile.validate(true)?;
    Ok(profile)
}

fn local_files(config: &TransferConfig) -> Result<LocalTransferFiles, String> {
    LocalTransferFiles::new(&config.root, config)
}

/// Run one sync side: FTP is real std network code;
/// SFTP rides the remote seam.
fn with_remote<T>(
    config: &TransferConfig,
    profile: &SyncProfile,
    run: impl Fn(&dyn TransferFiles) -> Result<T, String>,
) -> Result<T, String> {
    match profile.protocol {
        SyncProtocol::Ftp => {
            let remote = FtpTransferFiles::connect(
                profile,
                config.connect_timeout_ms,
                config.max_entries,
                config.max_file_bytes,
            )?;
            run(&remote)
        }
        SyncProtocol::Sftp => {
            if !config.sftp_backend_ready {
                return Err(SFTP_NOT_PROVISIONED.to_owned());
            }
            let workspace = RemoteWorkspace::new(profile, &NotProvisionedBackend, config)?;
            let files = RemoteSyncFiles { workspace };
            run(&files)
        }
    }
}

pub fn run_tool(name: &str, arguments: &Value, config: &TransferConfig) -> TransferToolOutcome {
    if spec_for(name).is_none() {
        return TransferToolOutcome::refused("That tool is not a transfer tool.");
    }
    if !config.master_enabled {
        return TransferToolOutcome::refused("The transfer tools are turned off in Settings.");
    }
    if !config.enabled(name) {
        return TransferToolOutcome::refused("That transfer tool is turned off in Settings.");
    }
    let outcome = run_inner(name, arguments, config);
    let mut outcome = outcome;
    outcome
        .notices
        .push(diag::finished_line(name, outcome.proof));
    if outcome.text == SFTP_NOT_PROVISIONED {
        outcome.notices.push(diag::sftp_unavailable_line());
    }
    outcome
}

fn run_inner(name: &str, arguments: &Value, config: &TransferConfig) -> TransferToolOutcome {
    match name {
        "transfer_sync_preview" => {
            let direction = match arg_string(arguments, "direction").as_deref() {
                Some("upload") => SyncDirection::Upload,
                Some("download") => SyncDirection::Download,
                _ => return TransferToolOutcome::refused("Name a direction: upload or download."),
            };
            let prof = match profile(config) {
                Ok(p) => p,
                Err(e) => return TransferToolOutcome::error(e),
            };
            let local = match local_files(config) {
                Ok(f) => f,
                Err(e) => return TransferToolOutcome::error(e),
            };
            match with_remote(config, &prof, |remote| {
                sync::preview(&local, remote, direction, config)
            }) {
                Ok(plan) => {
                    let summary = plan.summary();
                    if let Ok(mut slots) = SLOTS.lock() {
                        slots.plan = Some(plan);
                    }
                    TransferToolOutcome::ok(format!(
                        "Sync preview: {summary} Run transfer_sync_apply to copy."
                    ))
                }
                Err(e) => TransferToolOutcome::error(e),
            }
        }
        "transfer_sync_apply" => {
            let plan = match SLOTS.lock() {
                Ok(mut slots) => slots.plan.take(),
                Err(_) => None,
            };
            let plan = match plan {
                Some(p) => p,
                None => {
                    return TransferToolOutcome::refused(
                        "Preview the sync first with transfer_sync_preview.",
                    )
                }
            };
            let prof = match profile(config) {
                Ok(p) => p,
                Err(e) => return TransferToolOutcome::error(e),
            };
            let local = match local_files(config) {
                Ok(f) => f,
                Err(e) => return TransferToolOutcome::error(e),
            };
            let replace = arg_bool(arguments, "replace");
            match with_remote(config, &prof, |remote| {
                sync::apply(&local, remote, &plan, replace, config)
            }) {
                Ok(result) => TransferToolOutcome::ok(format!(
                    "Copied {} file(s); skipped {} replacement(s). No files were deleted.",
                    result.copied, result.skipped
                )),
                Err(e) => TransferToolOutcome::error(e),
            }
        }
        "transfer_share_start" => {
            let local = match local_files(config) {
                Ok(f) => f,
                Err(e) => return TransferToolOutcome::error(e),
            };
            if config.share_username.is_empty() || config.share_password.is_empty() {
                return TransferToolOutcome::refused("Set the FTP share username and password in Settings, Connections, FTP server first.");
            }
            let port = arguments
                .get("port")
                .and_then(|v| v.as_u64())
                .map(|v| v as u16)
                .unwrap_or(config.share_port);
            let read_only = if arguments.get("writable").is_some() {
                !arg_bool(arguments, "writable")
            } else {
                config.share_read_only
            };
            let lan = arg_bool(arguments, "lan") || config.share_lan;
            match ShareServer::start(
                local,
                crate::ftp_server::ShareOptions {
                    username: config.share_username.clone(),
                    password: config.share_password.clone(),
                    read_only,
                    port,
                    lan,
                    max_clients: config.share_max_clients,
                    max_file_bytes: config.max_file_bytes,
                },
            ) {
                Ok(server) => {
                    let actual = server.port();
                    if let Ok(mut slots) = SLOTS.lock() {
                        if let Some(old) = slots.share.take() {
                            old.stop();
                        }
                        slots.share = Some(server);
                    }
                    let mut outcome = TransferToolOutcome::ok(format!(
                        "FTP sharing is running on port {actual}, {}, {}. Stop it with transfer_share_stop.",
                        if lan { "local network" } else { "this device only" },
                        if read_only { "read only" } else { "read and write" }));
                    outcome.notices.push(diag::PULSE_SHARE_STARTED.to_owned());
                    outcome
                }
                Err(e) => TransferToolOutcome::error(e),
            }
        }
        "transfer_share_status" => {
            match SLOTS.lock() {
                Ok(slots) => {
                    match &slots.share {
                        Some(server) => {
                            let state = server.state();
                            TransferToolOutcome::ok(format!(
                            "FTP sharing is running on port {}, {}, {}, {} client(s) connected.",
                            state.port,
                            if state.lan { "local network" } else { "this device only" },
                            if state.read_only { "read only" } else { "read and write" },
                            state.clients))
                        }
                        None => TransferToolOutcome::ok("FTP sharing is not running."),
                    }
                }
                Err(_) => TransferToolOutcome::error("The share state is unavailable."),
            }
        }
        "transfer_share_stop" => match SLOTS.lock() {
            Ok(mut slots) => match slots.share.take() {
                Some(server) => {
                    server.stop();
                    let mut outcome = TransferToolOutcome::ok("FTP sharing stopped.");
                    outcome.notices.push(diag::PULSE_SHARE_STOPPED.to_owned());
                    outcome
                }
                None => TransferToolOutcome::ok("FTP sharing was not running."),
            },
            Err(_) => TransferToolOutcome::error("The share state is unavailable."),
        },
        "remote_stat" | "remote_list" | "remote_read" | "remote_write" => {
            let path = match arg_string(arguments, "path") {
                Some(p) => p,
                None => {
                    return TransferToolOutcome::refused("Name a path inside the remote workspace.")
                }
            };
            let prof = match profile(config) {
                Ok(p) => p,
                Err(e) => return TransferToolOutcome::error(e),
            };
            if prof.protocol != SyncProtocol::Sftp {
                return TransferToolOutcome::refused("The saved connection is an FTP connection. Remote workspaces use an SFTP connection.");
            }
            if !config.sftp_backend_ready {
                return TransferToolOutcome::error(SFTP_NOT_PROVISIONED);
            }
            let workspace = match RemoteWorkspace::new(&prof, &NotProvisionedBackend, config) {
                Ok(w) => w,
                Err(e) => return TransferToolOutcome::error(e),
            };
            match name {
                "remote_stat" => match workspace.stat(&path) {
                    Ok(Some(e)) => TransferToolOutcome::ok(format!(
                        "{}: {}, {} byte(s).",
                        e.path,
                        if e.directory { "folder" } else { "file" },
                        e.size
                    )),
                    Ok(None) => TransferToolOutcome::ok("Nothing is saved at that remote path."),
                    Err(e) => TransferToolOutcome::error(e),
                },
                "remote_list" => match workspace.list(&path) {
                    Ok(entries) => {
                        if entries.is_empty() {
                            return TransferToolOutcome::ok("That remote folder is empty.");
                        }
                        let lines: Vec<String> = entries
                            .iter()
                            .map(|e| format!("{}{}", e.path, if e.directory { "/" } else { "" }))
                            .collect();
                        TransferToolOutcome::ok(lines.join("\n"))
                    }
                    Err(e) => TransferToolOutcome::error(e),
                },
                "remote_read" => match workspace.read(&path) {
                    Ok(bytes) => {
                        TransferToolOutcome::ok(String::from_utf8_lossy(&bytes).into_owned())
                    }
                    Err(e) => TransferToolOutcome::error(e),
                },
                _ => {
                    let content = arg_string(arguments, "content").unwrap_or_default();
                    match workspace.write(&path, content.as_bytes()) {
                        Ok(()) => TransferToolOutcome::ok("Remote file written."),
                        Err(e) => TransferToolOutcome::error(e),
                    }
                }
            }
        }
        _ => TransferToolOutcome::refused("That tool is not a transfer tool."),
    }
}

/// Test and shell seam: stop any running share and
/// drop any held plan.
pub fn reset_slots() {
    if let Ok(mut slots) = SLOTS.lock() {
        if let Some(server) = slots.share.take() {
            server.stop();
        }
        slots.plan = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn config(root: &std::path::Path) -> TransferConfig {
        let mut cfg = TransferConfig {
            root: root.to_path_buf(),
            ..TransferConfig::default()
        };
        for spec in TOOL_SPECS {
            cfg.enabled.insert(spec.name.to_owned(), true);
        }
        cfg
    }
    #[test]
    fn definitions_follow_toggles() {
        let dir = crate::files::tempfile_dir::Dir::new();
        let cfg = config(dir.path());
        assert_eq!(tool_definitions(&cfg).as_array().unwrap().len(), 9);
        let off = TransferConfig {
            master_enabled: false,
            ..cfg.clone()
        };
        assert_eq!(tool_definitions(&off).as_array().unwrap().len(), 0);
    }
    #[test]
    fn share_lifecycle_over_tools() {
        reset_slots();
        let dir = crate::files::tempfile_dir::Dir::new();
        let mut cfg = config(dir.path());
        cfg.share_username = "user".into();
        cfg.share_password = "password9".into();
        cfg.share_port = 0;
        let started = run_tool("transfer_share_start", &json!({}), &cfg);
        assert!(!started.is_error, "{}", started.text);
        let status = run_tool("transfer_share_status", &json!({}), &cfg);
        assert!(status.text.contains("running"), "{}", status.text);
        let stopped = run_tool("transfer_share_stop", &json!({}), &cfg);
        assert!(!stopped.is_error);
        let status = run_tool("transfer_share_status", &json!({}), &cfg);
        assert!(status.text.contains("not running"));
        reset_slots();
    }
    #[test]
    fn sync_preview_without_profile_is_plain() {
        let dir = crate::files::tempfile_dir::Dir::new();
        let cfg = config(dir.path());
        let out = run_tool(
            "transfer_sync_preview",
            &json!({"direction": "upload"}),
            &cfg,
        );
        assert!(out.is_error);
        assert!(out.text.contains("No sync connection is saved"));
    }
    #[test]
    fn remote_tools_report_sftp_not_provisioned() {
        let dir = crate::files::tempfile_dir::Dir::new();
        let mut cfg = config(dir.path());
        cfg.sync_profile_json = json!({
            "id": "s1", "name": "srv", "protocol": "Sftp", "host": "192.0.2.20", "port": 22,
            "username": "u", "password": "p", "remote_folder": "/home/u/work",
            "fingerprint": "SHA256:abc123abc123abc123", "private_key": "", "passphrase": ""
        })
        .to_string();
        let out = run_tool("remote_list", &json!({"path": ""}), &cfg);
        assert!(out.is_error);
        assert_eq!(out.text, SFTP_NOT_PROVISIONED);
    }
}
