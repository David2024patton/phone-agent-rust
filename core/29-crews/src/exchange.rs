//! The crew exchange's shared seat shape and the crew
//! memory rule (Phase 22 Steps 3 and 4). The turn
//! rules themselves, who speaks and when, live in
//! `crate::mentions` since 0.36.138 (@mentions alone
//! settle speaking); this file keeps what the mention
//! policy and the memory rule both stand on.
//!
//! The one safety bound on an exchange is a count,
//! never a clock: the shell driver passes the
//! `crew_exchange_max_turns` setting in and stops the
//! exchange at that many Pro turns, writing the cap
//! note into the thread.

use crate::crew::Crew;

/// One table seat as the crew rules see it: a Pro id
/// and the display name addressing matches against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    /// The Pro's id.
    pub pro_id: String,
    /// The Pro's display name.
    pub name: String,
}

/// The crew memory rule (Phase 22 Step 4), as one pure
/// check: a memory saved from a crew exchange is visible
/// to a Pro only when that Pro is the recorded speaker,
/// or a listed member of that crew whose join point is
/// at or before the moment the memory was saved. A Pro
/// outside the crew recalls nothing of it, and a member
/// who joined later recalls nothing from before the
/// join. Solo memories (no crew) are not this rule's
/// business and are answered by the caller's solo path.
pub fn memory_visible_to(
    pro_id: &str,
    recorded_speaker_id: &str,
    crew: &Crew,
    saved_ms: i64,
) -> bool {
    if pro_id == recorded_speaker_id {
        return true;
    }
    match crew.join_point_ms(pro_id) {
        Some(joined_ms) => joined_ms <= saved_ms,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::Join;

    fn crew_with(members: &[&str]) -> Crew {
        Crew {
            id: "c1".to_owned(),
            name: "Table".to_owned(),
            member_ids: members.iter().map(|s| s.to_string()).collect(),
            joins: members
                .iter()
                .map(|s| Join {
                    pro_id: s.to_string(),
                    joined_ms: 0,
                    source: "editor".to_owned(),
                })
                .collect(),
            created_ms: 0,
            updated_ms: 0,
        }
    }

    #[test]
    fn memory_rule_scopes_by_speaker_membership_and_join() {
        let mut crew = crew_with(&["ada", "bob"]);
        // The speaker always recalls its own words.
        assert!(memory_visible_to("ada", "ada", &crew, 5000));
        // A fellow member seated from the start recalls.
        assert!(memory_visible_to("bob", "ada", &crew, 5000));
        // An outsider recalls nothing.
        assert!(!memory_visible_to("zed", "ada", &crew, 5000));
        // A member who joined after the words were saved
        // recalls nothing from before the join.
        crew.member_ids.push("late".to_owned());
        crew.joins.push(Join {
            pro_id: "late".to_owned(),
            joined_ms: 9000,
            source: "pull_in".to_owned(),
        });
        assert!(!memory_visible_to("late", "ada", &crew, 5000));
        assert!(memory_visible_to("late", "ada", &crew, 9500));
    }

    #[test]
    fn overlapping_pro_carries_nothing_across_crews() {
        // Ada sits in two crews. Words from crew one are
        // checked against crew one's record only; crew
        // two's members gain nothing from them.
        let one = crew_with(&["ada", "bob"]);
        let two = crew_with(&["ada", "cy"]);
        assert!(memory_visible_to("bob", "ada", &one, 100));
        assert!(!memory_visible_to("cy", "ada", &one, 100));
        assert!(memory_visible_to("cy", "ada", &two, 100));
    }
}
