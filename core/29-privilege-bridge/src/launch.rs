//! The launch seam for release 0.36.60 (David's rule,
//! 2026-12-26): the start is auto triggered when
//! Alpha83 starts, with a tiny check to verify it is
//! on. No tap, no UI. This file pins the check shape
//! the 0.36.60 verification reads; the shell entry is
//! Alpha83PrivilegeAutoStart.onAppLaunch, and the core
//! mirror of its result is LaunchCheck here.
//!
//! The check is cheap by construction: one binder ping,
//! one getUid, one checkPermission, all already-local
//! calls. Down always carries a plain reason word, so
//! the surface never has to guess why.

use crate::level::{LevelReport, PrivilegeLevel};

/// Why a launch check came back down, as a stable word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DownReason {
    /// No server binder is held at all.
    NoBinder,
    /// A binder is held but it does not answer.
    BinderDead,
    /// The server answered but at app level only: it is
    /// up as a process, not as a privilege bridge.
    AppLevelOnly,
    /// The server is privileged but this app does not
    /// hold its permission.
    PermissionDenied,
    /// No start token is stored: the server was never
    /// started from this install, so there is no
    /// persisted pairing to raise it from.
    NeverStarted,
}

impl DownReason {
    /// The stable word other surfaces store and show.
    pub fn word(self) -> &'static str {
        match self {
            DownReason::NoBinder => "NO_BINDER",
            DownReason::BinderDead => "BINDER_DEAD",
            DownReason::AppLevelOnly => "APP_LEVEL_ONLY",
            DownReason::PermissionDenied => "PERMISSION_DENIED",
            DownReason::NeverStarted => "NEVER_STARTED",
        }
    }

    /// A plain line for the user.
    pub fn user_line(self) -> &'static str {
        match self {
            DownReason::NoBinder => {
                "The Alpha83 privilege server is not running. It will be started automatically."
            }
            DownReason::BinderDead => {
                "The Alpha83 privilege server stopped answering. It will be started again automatically."
            }
            DownReason::AppLevelOnly => {
                "The Alpha83 privilege server is running at app level only, so it has no extra privilege yet."
            }
            DownReason::PermissionDenied => {
                "The Alpha83 privilege server is running, but Alpha83 does not have permission for it."
            }
            DownReason::NeverStarted => {
                "The Alpha83 privilege server has not been started on this phone yet."
            }
        }
    }
}

/// One launch check result, in the exact shape the
/// 0.36.60 verification reads (the shell returns the
/// same fields as JSON from
/// Alpha83PrivilegeAutoStart.checkJson):
/// up, level word, server uid, permission, down reason
/// word (empty when up), and the plain user line.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LaunchCheck {
    /// True only at a privileged level with permission.
    pub up: bool,
    /// The measured level.
    pub level: PrivilegeLevel,
    /// The measured server uid, or -1.
    pub server_uid: i32,
    /// Whether permission was granted.
    pub permission_granted: bool,
    /// The down reason word, empty when up.
    pub down_reason: String,
    /// The plain line for the user.
    pub user_line: String,
}

impl LaunchCheck {
    /// Builds a check from measured facts. `binder_held`
    /// and `binder_alive` separate NO_BINDER from
    /// BINDER_DEAD; `ever_started` separates NEVER_STARTED
    /// from a server that ran and stopped.
    pub fn from_facts(
        report: &LevelReport,
        binder_held: bool,
        binder_alive: bool,
        ever_started: bool,
    ) -> Self {
        let up = report.level.is_privileged() && report.permission_granted;
        if up {
            return Self {
                up: true,
                level: report.level,
                server_uid: report.server_uid,
                permission_granted: true,
                down_reason: String::new(),
                user_line: report.level.user_line().to_owned(),
            };
        }
        let reason = if !binder_held && !ever_started {
            DownReason::NeverStarted
        } else if !binder_held {
            DownReason::NoBinder
        } else if !binder_alive {
            DownReason::BinderDead
        } else if report.level == PrivilegeLevel::App {
            DownReason::AppLevelOnly
        } else {
            DownReason::PermissionDenied
        };
        Self {
            up: false,
            level: report.level,
            server_uid: report.server_uid,
            permission_granted: report.permission_granted,
            down_reason: reason.word().to_owned(),
            user_line: reason.user_line().to_owned(),
        }
    }

    /// Whether this down check warrants the launch
    /// failure notice (David's correction, 2026-12-29:
    /// "No I don't want a user to have to tap
    /// anything"). The notice is a failure notice: it
    /// belongs to a setup that worked before and now
    /// fails (NO_BINDER on an install that has started
    /// before, BINDER_DEAD, APP_LEVEL_ONLY,
    /// PERMISSION_DENIED). NEVER_STARTED is a
    /// never-set-up state, not a failure: no notice at
    /// launch, and no tap-to-begin gate anywhere; the
    /// bridge is raised automatically when it is
    /// needed, and setup is the walk-through on the
    /// bridge screen, whose only taps are Android's
    /// own consent steps. The shell mirrors this rule
    /// by the down reason word in PrivilegeNoticePolicy.
    pub fn launch_notice_warranted(&self) -> bool {
        !self.up && self.down_reason != DownReason::NeverStarted.word()
    }
}

/// Pulse event: a launch auto start check ran.
pub const EVENT_LAUNCH_CHECK: &str = "privilege_launch_check";
/// Pulse event: the launch auto start raised the
/// local carriage or asked the start road to raise
/// the server.
pub const EVENT_LAUNCH_RAISE: &str = "privilege_launch_raise";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_needs_privilege_and_permission() {
        let check = LaunchCheck::from_facts(&LevelReport::measured(2000, true), true, true, true);
        assert!(check.up);
        assert_eq!(check.level, PrivilegeLevel::AdbShell);
        assert!(check.down_reason.is_empty());
    }

    #[test]
    fn never_started_warrants_no_launch_notice() {
        // The never-set-up state: no popup at launch.
        let never = LaunchCheck::from_facts(&LevelReport::not_running(), false, false, false);
        assert!(!never.launch_notice_warranted());
        // An up check never warrants a notice either.
        let up = LaunchCheck::from_facts(&LevelReport::measured(2000, true), true, true, true);
        assert!(!up.launch_notice_warranted());
    }

    #[test]
    fn previously_working_failures_warrant_the_launch_notice() {
        // A setup that worked before and now fails
        // keeps the plain failure box: the server ran
        // and stopped (NO_BINDER with ever_started),
        // a dead binder, an app-level server, and a
        // refused permission.
        let gone = LaunchCheck::from_facts(&LevelReport::not_running(), false, false, true);
        assert!(gone.launch_notice_warranted());
        let dead = LaunchCheck::from_facts(&LevelReport::not_running(), true, false, true);
        assert!(dead.launch_notice_warranted());
        let app = LaunchCheck::from_facts(&LevelReport::measured(10300, true), true, true, true);
        assert!(app.launch_notice_warranted());
        let denied = LaunchCheck::from_facts(&LevelReport::measured(2000, false), true, true, true);
        assert!(denied.launch_notice_warranted());
    }

    #[test]
    fn down_reasons_are_named() {
        let never = LaunchCheck::from_facts(&LevelReport::not_running(), false, false, false);
        assert_eq!(never.down_reason, "NEVER_STARTED");
        let gone = LaunchCheck::from_facts(&LevelReport::not_running(), false, false, true);
        assert_eq!(gone.down_reason, "NO_BINDER");
        let dead = LaunchCheck::from_facts(&LevelReport::not_running(), true, false, true);
        assert_eq!(dead.down_reason, "BINDER_DEAD");
        let app = LaunchCheck::from_facts(&LevelReport::measured(10300, true), true, true, true);
        assert_eq!(app.down_reason, "APP_LEVEL_ONLY");
        let denied = LaunchCheck::from_facts(&LevelReport::measured(2000, false), true, true, true);
        assert_eq!(denied.down_reason, "PERMISSION_DENIED");
    }
}
