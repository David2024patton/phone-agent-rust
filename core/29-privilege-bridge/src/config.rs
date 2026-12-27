//! Named values for the privilege bridge, handed in by
//! the shell from core/01-config. This crate never reads
//! 01-config itself; the defaults here mirror the
//! `privilege_*` settings there, value for value.

/// The settings the privilege bridge runs under.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PrivilegeConfig {
    /// app_process nice name of the server process.
    pub server_process_name: String,
    /// Entry class the starter runs through app_process.
    pub server_entry: String,
    /// Provider authority that hands the app the binder.
    pub provider_authority: String,
    /// Alpha83's own permission name for the provider.
    pub permission_name: String,
    /// Binder interface descriptor.
    pub binder_descriptor: String,
    /// The app package the server serves.
    pub package_name: String,
    /// Transport pick word: AUTO, OWN_SERVER, or
    /// SHIZUKU_FALLBACK.
    pub transport: String,
    /// Longest one privileged command may run, in ms.
    pub command_timeout_ms: u64,
    /// Longest a binder ping may wait, in ms.
    pub ping_timeout_ms: u64,
    /// Cap on output from one privileged command, chars.
    pub max_output_chars: u32,
}

impl Default for PrivilegeConfig {
    fn default() -> Self {
        Self {
            server_process_name: "alpha83_privilege_server".to_owned(),
            server_entry: "net.itak.phoneagent.Alpha83PrivilegeServer".to_owned(),
            provider_authority: "net.itak.phoneagent.alpha83_privilege".to_owned(),
            permission_name: "net.itak.phoneagent.permission.ALPHA83_PRIVILEGE".to_owned(),
            binder_descriptor: "net.itak.phoneagent.IAlpha83Privilege".to_owned(),
            package_name: "net.itak.phoneagent".to_owned(),
            transport: "AUTO".to_owned(),
            command_timeout_ms: 30_000,
            ping_timeout_ms: 2_000,
            max_output_chars: 4_000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_alpha83_named() {
        let c = PrivilegeConfig::default();
        assert!(c.server_process_name.contains("alpha83"));
        assert!(c.provider_authority.starts_with("net.itak.phoneagent."));
        assert!(c.permission_name.starts_with("net.itak.phoneagent."));
        assert!(c.binder_descriptor.starts_with("net.itak.phoneagent."));
        assert_eq!(c.transport, "AUTO");
    }
}
