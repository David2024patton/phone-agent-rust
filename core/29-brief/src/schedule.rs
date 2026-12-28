//! The standing jobs interface the brief reads through,
//! and the playbook source that filled it before Step 3
//! landed.
//!
//! The brief needs two facts about standing jobs: which
//! jobs are due today, and which jobs ran since the last
//! brief, with their outcomes. Step 3 of Phase 21 added
//! the schedule store that answers both: app-core's
//! jobs_jni `StoreSchedule` implements this same
//! interface over the store, and the brief reads through
//! it whenever the store can be loaded. The playbook
//! reading below stays as the fallback for before setup
//! has run, behind the same interface, so the brief's
//! shape never changed.

/// What the brief asks a standing jobs source. Both
/// answers are finished lines for the card, built by the
/// source, because only the source knows its own store's
/// shape. `since_ms` is the last brief's watermark.
pub trait StandingJobs {
    /// The brief's standing jobs line for today.
    fn brief_line(&self, today: &str, since_ms: i64) -> String;
}

/// The pre Step 3 source: the playbook list, honestly.
/// Playbooks exist; none of them carries a schedule yet,
/// so the line says exactly that, with the count of
/// playbooks read so the line is checkable against the
/// Playbooks screen.
pub struct PlaybookSchedule {
    /// Playbook names from the existing catalog.
    pub playbook_names: Vec<String>,
}

impl StandingJobs for PlaybookSchedule {
    fn brief_line(&self, _today: &str, _since_ms: i64) -> String {
        match self.playbook_names.len() {
            0 => "Standing jobs: none scheduled. No playbooks are saved yet.".to_owned(),
            1 => "Standing jobs: none scheduled. 1 playbook is saved, and playbooks carry no schedule yet.".to_owned(),
            n => format!(
                "Standing jobs: none scheduled. {n} playbooks are saved, and playbooks carry no schedule yet."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playbook_source_reports_none_scheduled() {
        let none = PlaybookSchedule {
            playbook_names: Vec::new(),
        };
        assert_eq!(
            none.brief_line("2026-12-26", 0),
            "Standing jobs: none scheduled. No playbooks are saved yet."
        );
        let some = PlaybookSchedule {
            playbook_names: vec!["Week check".to_owned(), "Inbox pass".to_owned()],
        };
        let line = some.brief_line("2026-12-26", 123);
        assert!(line.contains("none scheduled"), "{line}");
        assert!(line.contains('2'), "{line}");
    }
}
