//! The starter road: how Alpha83's own privileged
//! server gets started. The server is a plain Java entry
//! class in the app's own APK, started with shell
//! identity through app_process, the reference pattern.
//! This file only builds the command line; running it
//! needs a shell road (ADB, wireless debugging, or a
//! terminal the user controls), which is why the start
//! flow lands as its own release (0.36.60). David's
//! rule for that flow (2026-12-26): the start is auto
//! triggered when Alpha83 starts, with a tiny check to
//! verify it is on; there is no tap to start it. The
//! launch seam for that check is launch.rs. The server
//! dies on reboot and must be started again.

use crate::config::PrivilegeConfig;

/// Shell-quotes one argument with single quotes.
fn quote(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', "'\\''"))
}

/// Builds the app_process command that starts the
/// server, given the installed APK path and the start
/// token the starter generated for this start. The
/// token travels to the server as its only argument;
/// the server accepts binder calls only from the app
/// uid, and the token binds one start to one starter
/// run in diag.
pub fn server_command(config: &PrivilegeConfig, apk_path: &str, token: &str) -> String {
    format!(
        "CLASSPATH={} app_process /system/bin --nice-name={} {} {}",
        quote(apk_path),
        config.server_process_name,
        config.server_entry,
        quote(token)
    )
}

/// The same command prefixed for running from a host
/// over ADB, the road the settings surface describes.
pub fn adb_command(config: &PrivilegeConfig, apk_path: &str, token: &str) -> String {
    format!("adb shell \"{}\"", server_command(config, apk_path, token))
}

/// The honest limit line every surface states until the
/// 0.36.60 start flow lands, and after it too: the
/// server does not survive a reboot.
pub const REBOOT_LIMIT_LINE: &str = "The Alpha83 privilege server stops when the phone restarts. \
It has to be started again inside Alpha83 after a restart.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_names_alpha83_entry_and_process() {
        let c = PrivilegeConfig::default();
        let cmd = server_command(&c, "/data/app/net.itak.phoneagent/base.apk", "tok123");
        assert!(cmd.contains("app_process"));
        assert!(cmd.contains("--nice-name=alpha83_privilege_server"));
        assert!(cmd.contains("net.itak.phoneagent.Alpha83PrivilegeServer"));
        assert!(cmd.contains("'tok123'"));
    }

    #[test]
    fn quoting_escapes_single_quotes() {
        assert_eq!(quote("a'b"), "'a'\\''b'");
    }
}
