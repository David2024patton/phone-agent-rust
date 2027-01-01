//! The PowerUps checklist builder: rows from live
//! facts, in the original's order and shape.
//!
//! Row order follows the original's PowerUps page:
//! notifications first, then the privileged shell row,
//! then battery. Our storage and microphone rows sit in
//! the same capability family: storage second (it is
//! the grant the storage step just offered), the Linux
//! environment after Shizuku (the userspace the shell
//! tools run in), microphone after that (both are
//! capability grants the app uses while it works),
//! battery last. Every row's body
//! states only what the fact proves; a done row's body
//! leads with its state word and carries no verb.

use crate::model::{CapabilityFacts, ChecklistRow, LinuxEnvFact, ShizukuFact};

fn row(id: &str, title: &str, body: &str, done: bool, verb: &str) -> ChecklistRow {
    ChecklistRow {
        id: id.to_owned(),
        title: title.to_owned(),
        body: body.to_owned(),
        done,
        verb: if done { String::new() } else { verb.to_owned() },
    }
}

/// Build the checklist from the live facts. Rows for
/// capabilities the facts mark absent are left out
/// entirely; every other row appears exactly once.
pub fn build_checklist(facts: &CapabilityFacts) -> Vec<ChecklistRow> {
    let mut rows = Vec::new();

    rows.push(row(
        "notifications",
        "Notifications",
        if facts.notifications_granted {
            "On: runs report progress and approvals"
        } else {
            "Runs report progress and approvals"
        },
        facts.notifications_granted,
        "Allow",
    ));

    rows.push(row(
        "storage",
        "All files access",
        if facts.all_files_granted {
            "Ready: the file and shell tools can reach your folders"
        } else {
            "Optional: lets the file and shell tools reach your folders directly"
        },
        facts.all_files_granted,
        "Allow",
    ));

    match facts.shizuku {
        ShizukuFact::Absent => {}
        ShizukuFact::NotInstalled => rows.push(row(
            "shizuku",
            "Shizuku",
            "Optional: full shell toolchain and background servers. Shizuku is not installed on this phone",
            false,
            "Refresh",
        )),
        ShizukuFact::NotRunning => rows.push(row(
            "shizuku",
            "Shizuku",
            "Optional: full shell toolchain and background servers. Open the Shizuku app and start it",
            false,
            "Refresh",
        )),
        ShizukuFact::RunningNoPermission => rows.push(row(
            "shizuku",
            "Shizuku",
            "Grant access to unlock ADB level commands",
            false,
            "Grant",
        )),
        ShizukuFact::GrantedWaiting => rows.push(row(
            "shizuku",
            "Shizuku",
            "Granted: waiting for the Shizuku service",
            false,
            "Refresh",
        )),
        ShizukuFact::Ready => rows.push(row(
            "shizuku",
            "Shizuku",
            "Ready: connected, privileged shell ready",
            true,
            "",
        )),
    }

    match facts.linux_env {
        LinuxEnvFact::Absent => {}
        LinuxEnvFact::NotInstalled => rows.push(row(
            "linux_env",
            "Linux environment",
            "Optional: a real Linux userspace on the phone: bash, git, python, node for the shell tools",
            false,
            "Install",
        )),
        LinuxEnvFact::Broken => rows.push(row(
            "linux_env",
            "Linux environment",
            "Some environment files are missing; a repair reinstalls them",
            false,
            "Repair",
        )),
        LinuxEnvFact::Ready => rows.push(row(
            "linux_env",
            "Linux environment",
            "Ready: bash, git, python and node are installed",
            true,
            "",
        )),
    }

    rows.push(row(
        "microphone",
        "Microphone",
        if facts.microphone_granted {
            "On: dictation can hear you"
        } else {
            "Optional: dictation by voice, the way this app is mostly used"
        },
        facts.microphone_granted,
        "Allow",
    ));

    rows.push(row(
        "battery",
        "Battery optimization",
        if facts.battery_exempt {
            "Exempted: long runs survive the screen going off"
        } else {
            "Optional: keeps long runs alive on aggressive phones"
        },
        facts.battery_exempt,
        "Fix",
    ));

    rows
}
