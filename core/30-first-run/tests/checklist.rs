//! Checklist honesty tests: rows come from the facts,
//! done rows carry no verb, absent capabilities get no
//! row, and no body claims more than its fact proves.

use pa_first_run::{build_checklist, CapabilityFacts, ShizukuFact};

fn facts() -> CapabilityFacts {
    CapabilityFacts::default()
}

#[test]
fn granted_rows_carry_no_verb() {
    let mut f = facts();
    f.notifications_granted = true;
    f.all_files_granted = true;
    f.microphone_granted = true;
    f.battery_exempt = true;
    f.shizuku = ShizukuFact::Ready;
    let rows = build_checklist(&f);
    assert_eq!(rows.len(), 5);
    for r in &rows {
        assert!(r.done, "row {} should be done", r.id);
        assert!(r.verb.is_empty(), "done row {} carries a verb", r.id);
    }
}

#[test]
fn ungranted_rows_carry_their_own_verb() {
    let f = facts();
    let rows = build_checklist(&f);
    // Shizuku is absent in the default facts: no row.
    assert_eq!(rows.len(), 4);
    let verb_of = |id: &str| rows.iter().find(|r| r.id == id).map(|r| r.verb.as_str());
    assert_eq!(verb_of("notifications"), Some("Allow"));
    assert_eq!(verb_of("storage"), Some("Allow"));
    assert_eq!(verb_of("microphone"), Some("Allow"));
    assert_eq!(verb_of("battery"), Some("Fix"));
    for r in &rows {
        assert!(!r.done);
        assert!(!r.verb.is_empty());
    }
}

#[test]
fn absent_shizuku_gets_no_row() {
    let rows = build_checklist(&facts());
    assert!(rows.iter().all(|r| r.id != "shizuku"));
}

#[test]
fn shizuku_states_follow_the_service() {
    let mut f = facts();
    f.shizuku = ShizukuFact::NotInstalled;
    let rows = build_checklist(&f);
    let r = rows.iter().find(|r| r.id == "shizuku").unwrap();
    assert!(!r.done);
    assert_eq!(r.verb, "Refresh");
    assert!(r.body.contains("not installed"));

    f.shizuku = ShizukuFact::RunningNoPermission;
    let rows = build_checklist(&f);
    let r = rows.iter().find(|r| r.id == "shizuku").unwrap();
    assert!(!r.done);
    assert_eq!(r.verb, "Grant");

    f.shizuku = ShizukuFact::GrantedWaiting;
    let rows = build_checklist(&f);
    let r = rows.iter().find(|r| r.id == "shizuku").unwrap();
    assert!(!r.done, "granted but not ready is not done");

    f.shizuku = ShizukuFact::Ready;
    let rows = build_checklist(&f);
    let r = rows.iter().find(|r| r.id == "shizuku").unwrap();
    assert!(r.done);
    assert!(r.body.starts_with("Ready:"));
}

#[test]
fn done_bodies_lead_with_the_state_word() {
    let mut f = facts();
    f.all_files_granted = true;
    f.battery_exempt = true;
    let rows = build_checklist(&f);
    let storage = rows.iter().find(|r| r.id == "storage").unwrap();
    assert!(storage.body.starts_with("Ready:"));
    let battery = rows.iter().find(|r| r.id == "battery").unwrap();
    assert!(battery.body.starts_with("Exempted:"));
}

#[test]
fn row_order_matches_the_original_shape() {
    let mut f = facts();
    f.shizuku = ShizukuFact::NotRunning;
    let rows = build_checklist(&f);
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "notifications",
            "storage",
            "shizuku",
            "microphone",
            "battery"
        ]
    );
}

#[test]
fn linux_env_rows_follow_the_fact() {
    use pa_first_run::LinuxEnvFact;
    // Absent (the default): no row at all.
    let rows = build_checklist(&facts());
    assert!(rows.iter().all(|r| r.id != "linux_env"));
    // Not installed: an Install row after Shizuku's
    // slot (here, after storage, since Shizuku is
    // absent too).
    let mut f = facts();
    f.linux_env = LinuxEnvFact::NotInstalled;
    let rows = build_checklist(&f);
    let row = rows.iter().find(|r| r.id == "linux_env").unwrap();
    assert!(!row.done);
    assert_eq!(row.verb, "Install");
    assert_eq!(row.title, "Linux environment");
    // Broken: a Repair row.
    f.linux_env = LinuxEnvFact::Broken;
    let rows = build_checklist(&f);
    let row = rows.iter().find(|r| r.id == "linux_env").unwrap();
    assert!(!row.done);
    assert_eq!(row.verb, "Repair");
    // Ready: done, no verb, body leads with Ready.
    f.linux_env = LinuxEnvFact::Ready;
    let rows = build_checklist(&f);
    let row = rows.iter().find(|r| r.id == "linux_env").unwrap();
    assert!(row.done);
    assert!(row.verb.is_empty());
    assert!(row.body.starts_with("Ready:"));
}
