//! Level honesty: the bridge reports the privilege level
//! it actually measured, never the level it hoped for.
//! The shape mirrors the reference design's getUid and
//! checkPermission pair: read the server uid, then map
//! that uid to a level word. A uid is evidence; a wish
//! is not.

/// Android uid of root.
pub const UID_ROOT: i32 = 0;
/// Android uid of the system server.
pub const UID_SYSTEM: i32 = 1000;
/// Android uid of the shell (ADB) user.
pub const UID_SHELL: i32 = 2000;
/// First uid handed to ordinary apps.
pub const UID_APP_FIRST: i32 = 10_000;

/// The measured privilege level of the server process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PrivilegeLevel {
    /// No server answered at all.
    None,
    /// The server runs as an ordinary app uid. It can do
    /// no more than the app itself can.
    App,
    /// The server runs as the shell uid (2000): ADB level.
    /// Real but limited, and version dependent.
    AdbShell,
    /// The server runs as system (1000).
    System,
    /// The server runs as root (0).
    Root,
    /// A uid outside every known band.
    Unknown,
}

impl PrivilegeLevel {
    /// Maps a measured server uid to its level. This is
    /// the only road to a level: no caller names a level
    /// directly.
    pub fn from_uid(uid: i32) -> Self {
        match uid {
            UID_ROOT => PrivilegeLevel::Root,
            UID_SYSTEM => PrivilegeLevel::System,
            UID_SHELL => PrivilegeLevel::AdbShell,
            u if u >= UID_APP_FIRST => PrivilegeLevel::App,
            _ => PrivilegeLevel::Unknown,
        }
    }

    /// The stable word other surfaces store and show.
    pub fn word(self) -> &'static str {
        match self {
            PrivilegeLevel::None => "NONE",
            PrivilegeLevel::App => "APP",
            PrivilegeLevel::AdbShell => "ADB_SHELL",
            PrivilegeLevel::System => "SYSTEM",
            PrivilegeLevel::Root => "ROOT",
            PrivilegeLevel::Unknown => "UNKNOWN",
        }
    }

    /// A plain line for the settings surface.
    pub fn user_line(self) -> &'static str {
        match self {
            PrivilegeLevel::None => "Alpha83 privilege server is not running.",
            PrivilegeLevel::App => {
                "Alpha83 privilege server is running at app level only. It has no extra privilege."
            }
            PrivilegeLevel::AdbShell => {
                "Alpha83 privilege server is running at ADB level. That level is limited and can change with Android versions."
            }
            PrivilegeLevel::System => "Alpha83 privilege server is running at system level.",
            PrivilegeLevel::Root => "Alpha83 privilege server is running at root level.",
            PrivilegeLevel::Unknown => {
                "Alpha83 privilege server answered with a uid that matches no known level."
            }
        }
    }

    /// True when the level can run system API calls the
    /// app itself cannot: shell, system, or root.
    pub fn is_privileged(self) -> bool {
        matches!(
            self,
            PrivilegeLevel::AdbShell | PrivilegeLevel::System | PrivilegeLevel::Root
        )
    }
}

/// One measured level report: the getUid answer, the
/// checkPermission answer, and the level they imply.
/// `permission_granted` is true only when the server
/// confirmed this app holds Alpha83's own privilege
/// permission for that server.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LevelReport {
    /// The server uid as measured, or -1 when no server
    /// answered.
    pub server_uid: i32,
    /// Whether the server granted this app access.
    pub permission_granted: bool,
    /// The level implied by the measured uid.
    pub level: PrivilegeLevel,
}

impl LevelReport {
    /// Builds a report from measured facts only.
    pub fn measured(server_uid: i32, permission_granted: bool) -> Self {
        let level = if server_uid < 0 {
            PrivilegeLevel::None
        } else {
            PrivilegeLevel::from_uid(server_uid)
        };
        Self {
            server_uid,
            permission_granted,
            level,
        }
    }

    /// The report when nothing answered.
    pub fn not_running() -> Self {
        Self::measured(-1, false)
    }

    /// One diag line, values only, no chat content.
    pub fn diag_line(&self) -> String {
        format!(
            "privilege bridge: level {} uid {} permission {}",
            self.level.word(),
            self.server_uid,
            self.permission_granted
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uid_bands_map_to_levels() {
        assert_eq!(PrivilegeLevel::from_uid(0), PrivilegeLevel::Root);
        assert_eq!(PrivilegeLevel::from_uid(1000), PrivilegeLevel::System);
        assert_eq!(PrivilegeLevel::from_uid(2000), PrivilegeLevel::AdbShell);
        assert_eq!(PrivilegeLevel::from_uid(10234), PrivilegeLevel::App);
        assert_eq!(PrivilegeLevel::from_uid(999), PrivilegeLevel::Unknown);
    }

    #[test]
    fn no_answer_is_none_not_assumed_privilege() {
        let r = LevelReport::not_running();
        assert_eq!(r.level, PrivilegeLevel::None);
        assert!(!r.level.is_privileged());
        assert!(!r.permission_granted);
    }

    #[test]
    fn app_level_is_not_privileged() {
        let r = LevelReport::measured(10300, true);
        assert_eq!(r.level, PrivilegeLevel::App);
        assert!(!r.level.is_privileged());
    }
}
