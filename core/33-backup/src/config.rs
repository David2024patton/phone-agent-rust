//! The backup module's own config shape.
//!
//! The module never reads 01-config itself; app-core maps
//! the landed settings into this struct, the one place the
//! two meet (the house pattern, as in the settings tools).
//! Every value here is a named setting there: nothing in
//! this module is a buried literal.

/// Everything the backup and restore paths need, mapped
/// from pa-config by app-core.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupConfig {
    /// Master switch (`backup_enabled`). When off, no
    /// package is written or read.
    pub enabled: bool,
    /// The format word a package must carry
    /// (`backup_package_format`).
    pub format: String,
    /// The package shape version written, and the newest
    /// readable (`backup_package_version`).
    pub version: u32,
    /// Largest package in bytes, either direction
    /// (`backup_max_package_bytes`).
    pub max_package_bytes: u64,
    /// Most chats in one package (`backup_max_chats`).
    pub max_chats: u32,
    /// Most messages in one chat (`backup_max_messages_per_chat`).
    pub max_messages_per_chat: u32,
}

impl Default for BackupConfig {
    fn default() -> Self {
        // Mirrors the pa-config defaults value for value;
        // app-core overwrites every field from the live
        // settings before any real call.
        BackupConfig {
            enabled: true,
            format: "alpha83-backup".to_owned(),
            version: 1,
            max_package_bytes: 268_435_456,
            max_chats: 10_000,
            max_messages_per_chat: 100_000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_pa_config() {
        let c = BackupConfig::default();
        assert!(c.enabled);
        assert_eq!(c.format, "alpha83-backup");
        assert_eq!(c.version, 1);
        assert_eq!(c.max_package_bytes, 268_435_456);
        assert_eq!(c.max_chats, 10_000);
        assert_eq!(c.max_messages_per_chat, 100_000);
    }
}
