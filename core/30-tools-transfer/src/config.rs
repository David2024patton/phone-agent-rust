//! Plain values the shell passes in for the transfer
//! tools. This crate never reads 01-config itself; the
//! shell reads the named settings there and hands this
//! struct in, so the defaults here mirror the 01-config
//! defaults for the same values.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::contract::{class_default_on, spec_for};

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct TransferConfig {
    pub master_enabled: bool,
    pub enabled: HashMap<String, bool>,
    pub root: PathBuf,
    pub max_file_bytes: u64,
    pub max_total_bytes: u64,
    pub max_entries: usize,
    pub max_depth: usize,
    pub share_port: u16,
    pub share_username: String,
    pub share_password: String,
    pub share_read_only: bool,
    pub share_lan: bool,
    pub share_max_clients: usize,
    pub connect_timeout_ms: u64,
    pub remote_read_max_bytes: u64,
    pub sync_profile_json: String,
    pub sftp_backend_ready: bool,
}

impl TransferConfig {
    pub fn enabled(&self, name: &str) -> bool {
        if let Some(v) = self.enabled.get(name) {
            return *v;
        }
        match spec_for(name) {
            Some(s) => class_default_on(s.class),
            None => false,
        }
    }
}

impl Default for TransferConfig {
    fn default() -> Self {
        Self {
            master_enabled: true,
            enabled: HashMap::new(),
            root: PathBuf::from("workspace"),
            max_file_bytes: 512 * 1024 * 1024,
            max_total_bytes: 1024 * 1024 * 1024,
            max_entries: 10_000,
            max_depth: 32,
            share_port: 2121,
            share_username: String::new(),
            share_password: String::new(),
            share_read_only: true,
            share_lan: false,
            share_max_clients: 4,
            connect_timeout_ms: 15_000,
            remote_read_max_bytes: 32 * 1024 * 1024,
            sync_profile_json: String::new(),
            sftp_backend_ready: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_mirror_the_original() {
        let c = TransferConfig::default();
        assert_eq!(c.max_file_bytes, 512 * 1024 * 1024);
        assert_eq!(c.max_total_bytes, 1024 * 1024 * 1024);
        assert_eq!(c.max_entries, 10_000);
        assert_eq!(c.share_port, 2121);
        assert_eq!(c.remote_read_max_bytes, 32 * 1024 * 1024);
        assert!(c.enabled("transfer_sync_preview"));
        assert!(!c.enabled("transfer_sync_apply"));
    }
}
