//! Named values for the privilege bridge, handed in by
//! the shell from core/01-config. This crate never reads
//! 01-config itself; the defaults here mirror the
//! `privilege_*` settings there, value for value.
//!
//! The struct is the joined shape of the two halves of
//! the bridge: the server half (0.36.59) and the start
//! flow half (0.36.60). Every field is a named setting
//! on one side or the other; the two fields the halves
//! share (`server_process_name`, and the server entry
//! carried as both `server_entry` and
//! `server_main_class`) carry the same values on both
//! sides.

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
    /// Master switch for the whole start flow, mapped
    /// from the 01-config setting
    /// `privilege_bridge_enabled`. When off, every
    /// start is refused with a plain line.
    pub enabled: bool,
    /// How long one wireless debugging connect attempt
    /// may run, in milliseconds, mapped from
    /// `privilege_connect_timeout_ms`.
    pub connect_timeout_ms: u64,
    /// How long one pairing attempt may run, in
    /// milliseconds, mapped from
    /// `privilege_pairing_timeout_ms`.
    pub pairing_timeout_ms: u64,
    /// How long the starter command may run, in
    /// milliseconds, mapped from
    /// `privilege_starter_timeout_ms`.
    pub starter_timeout_ms: u64,
    /// The fallback ADB port, mapped from
    /// `privilege_adb_default_port`. The port the
    /// wireless debugging screen reports always wins.
    pub adb_default_port: u32,
    /// The main class of Alpha83's own privileged
    /// server, the starter entry the flow launches,
    /// mapped from `privilege_server_main_class`. This
    /// is the seam the 0.36.59 server release joins on:
    /// its entry class, Alpha83PrivilegeServer. It
    /// carries the same value as `server_entry` above.
    pub server_main_class: String,
    /// Switch adbd to a fixed TCP port after a
    /// successful start, mapped from
    /// `privilege_fixed_port_enabled` (0.36.127).
    /// Default off; see the setting's own note for
    /// the recorded call.
    pub fixed_port_enabled: bool,
    /// The fixed TCP port for the switch, mapped from
    /// `privilege_fixed_port`.
    pub fixed_port: u32,
    /// The slow recovery re-check interval in
    /// milliseconds, mapped from
    /// `privilege_recheck_interval_ms`.
    pub recheck_interval_ms: u64,
    /// Worker count for the discovery sweep fallback,
    /// mapped from `privilege_sweep_threads`.
    pub sweep_threads: u32,
    /// One socket connect timeout in milliseconds for
    /// the discovery sweep fallback, mapped from
    /// `privilege_sweep_timeout_ms`.
    pub sweep_timeout_ms: u64,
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
            enabled: true,
            connect_timeout_ms: 15_000,
            pairing_timeout_ms: 120_000,
            starter_timeout_ms: 20_000,
            adb_default_port: 5555,
            server_main_class: "net.itak.phoneagent.Alpha83PrivilegeServer".to_owned(),
            fixed_port_enabled: false,
            fixed_port: 5555,
            recheck_interval_ms: 900_000,
            sweep_threads: 32,
            sweep_timeout_ms: 300,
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

    #[test]
    fn defaults_mirror_the_config_settings() {
        let config = PrivilegeConfig::default();
        assert!(config.enabled);
        assert_eq!(config.connect_timeout_ms, 15_000);
        assert_eq!(config.pairing_timeout_ms, 120_000);
        assert_eq!(config.starter_timeout_ms, 20_000);
        assert_eq!(config.adb_default_port, 5555);
        assert!(!config.fixed_port_enabled);
        assert_eq!(config.fixed_port, 5555);
        assert_eq!(config.recheck_interval_ms, 900_000);
        assert_eq!(config.sweep_threads, 32);
        assert_eq!(config.sweep_timeout_ms, 300);
        assert_eq!(
            config.server_main_class,
            "net.itak.phoneagent.Alpha83PrivilegeServer"
        );
        assert_eq!(config.server_process_name, "alpha83_privilege_server");
    }
}
