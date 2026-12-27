//! Join-point scoping and crew isolation (Phase 22
//! addendum two).
//!
//! Two rules live here, both small and both load bearing:
//!
//! - The join point. A pulled-in Pro's memory of the crew
//!   reaches from its join onward, never back. Joining
//!   does not backfill: the crew's earlier talk is not the
//!   new member's memory. The join event recorded in the
//!   thread (kind `crew_join`, see `crate::pullin`) is the
//!   join point, and [`recall_floor`] turns it into the
//!   first event sequence the Pro may recall from. A
//!   founding member (on the crew record, no join event)
//!   reaches from the thread's start. A Pro that is not a
//!   member reaches nothing, which is Step 4's memory rule
//!   stated at the thread level. This narrows Step 4's
//!   member wording to the join, as addendum two directs.
//! - Isolation. The mesh stops at the crew door: Pro to
//!   Pro talk resolves only among the crew's members.
//!   [`resolve_addressee`] is that rule as a function: a
//!   named Pro resolves to a next speaker only when it
//!   sits in this crew; naming an outsider resolves to
//!   nobody, the outsider does not speak, and the exchange
//!   moves on by its normal rules. The road to an outsider
//!   is the pull-in, and only that road. Isolation is per
//!   crew, not per Pro, and it never binds David.
//!
//! At landing, the crews core's exchange driver calls
//! `resolve_addressee` where Step 3 resolves a named
//! speaker, and its memory writes carry the floor from
//! `recall_floor` beside the speaking Pro's id (Step 4's
//! one memory addition). Both join points are named in
//! docs/DRIFT-0.36.56.md.
//!
//! Diagnostics: these are pure reads over records the
//! caller already loaded; they cannot fail, so they log
//! nothing. The caller logs the outcome (an outsider
//! named, a floor applied) through its own diag channel.

use crate::crew::{CrewEvent, CrewRecord};
use crate::pullin::KIND_JOIN;

/// The first thread event sequence `pro_id` may recall
/// from in this crew, or `None` when the Pro reaches
/// nothing of this crew.
///
/// A member with a join event reaches from that event
/// (the join event itself is visible: it is the note that
/// says the Pro joined, and why). A member with no join
/// event is a founding member and reaches from sequence
/// 0. A non-member reaches nothing, even if a stale join
/// event names it: membership on the crew record is the
/// standing fact, the event is the point in the thread.
pub fn recall_floor(crew: &CrewRecord, events: &[CrewEvent], pro_id: &str) -> Option<u64> {
    if !crew.is_member(pro_id) {
        return None;
    }
    let join = events
        .iter()
        .filter(|e| e.kind == KIND_JOIN && e.actor_id == pro_id)
        .map(|e| e.seq)
        .min();
    Some(join.unwrap_or(0))
}

/// The events of a crew thread that fall inside the
/// recall scope starting at `floor`, oldest first: every
/// event whose sequence is at or after the floor. This is
/// the exact slice a Pro's memory of the crew may be
/// built from, and the slice a pulled-in Pro's view of
/// the thread starts at.
pub fn visible_from(events: &[CrewEvent], floor: u64) -> Vec<CrewEvent> {
    events.iter().filter(|e| e.seq >= floor).cloned().collect()
}

/// The recall slice for one Pro in one crew thread: the
/// visible events under [`recall_floor`], or `None` when
/// the Pro reaches nothing of this crew. Convenience over
/// the two reads above for the memory seam.
pub fn recall_slice(
    crew: &CrewRecord,
    events: &[CrewEvent],
    pro_id: &str,
) -> Option<Vec<CrewEvent>> {
    recall_floor(crew, events, pro_id).map(|floor| visible_from(events, floor))
}

/// Resolve a Pro named in a crew reply to the next
/// speaker, under the isolation rule: the named id comes
/// back only when it is a member of this crew. An
/// outsider's id, an unknown id, and an empty name all
/// resolve to `None`: nobody is summoned across the crew
/// door, and the exchange driver moves on by its normal
/// rules (the pull-in is the only road in).
pub fn resolve_addressee<'a>(crew: &'a CrewRecord, named_id: &str) -> Option<&'a str> {
    if named_id.is_empty() {
        return None;
    }
    crew.member_ids
        .iter()
        .find(|id| id.as_str() == named_id)
        .map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crew(members: &[&str]) -> CrewRecord {
        CrewRecord {
            id: "c1".to_owned(),
            name: "Code Table".to_owned(),
            member_ids: members.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn event(seq: u64, kind: &str, actor: &str) -> CrewEvent {
        CrewEvent {
            seq,
            kind: kind.to_owned(),
            actor_id: actor.to_owned(),
            target_id: String::new(),
            text: String::new(),
            reason: String::new(),
            at_ms: 0,
        }
    }

    fn thread() -> Vec<CrewEvent> {
        vec![
            event(0, "crew_talk", "rusty"),
            event(1, "crew_talk", "penny"),
            event(2, "pull_in_request", "rusty"),
            event(3, "crew_join", "sarge"),
            event(4, "crew_talk", "sarge"),
            event(5, "crew_talk", "rusty"),
        ]
    }

    #[test]
    fn founding_member_reaches_from_the_start() {
        let c = crew(&["rusty", "penny", "sarge"]);
        assert_eq!(recall_floor(&c, &thread(), "rusty"), Some(0));
        let slice = recall_slice(&c, &thread(), "penny").expect("member slice");
        assert_eq!(slice.len(), 6);
    }

    #[test]
    fn pulled_in_member_reaches_from_its_join_only() {
        let c = crew(&["rusty", "penny", "sarge"]);
        assert_eq!(recall_floor(&c, &thread(), "sarge"), Some(3));
        let slice = recall_slice(&c, &thread(), "sarge").expect("member slice");
        let seqs: Vec<u64> = slice.iter().map(|e| e.seq).collect();
        assert_eq!(seqs, vec![3, 4, 5]);
        // The join event itself is inside the scope; the
        // talk before it is not.
        assert_eq!(slice[0].kind, "crew_join");
    }

    #[test]
    fn non_member_reaches_nothing_even_with_a_stale_join_event() {
        // Sarge was pulled in once and later removed in the
        // crew editor: the record no longer lists him, so
        // the stale join event grants nothing.
        let c = crew(&["rusty", "penny"]);
        assert_eq!(recall_floor(&c, &thread(), "sarge"), None);
        assert!(recall_slice(&c, &thread(), "sarge").is_none());
    }

    #[test]
    fn addressee_resolves_only_inside_the_crew() {
        let c = crew(&["rusty", "penny"]);
        assert_eq!(resolve_addressee(&c, "penny"), Some("penny"));
        // An outsider named in a reply does not speak.
        assert_eq!(resolve_addressee(&c, "sarge"), None);
        assert_eq!(resolve_addressee(&c, "ghost"), None);
        assert_eq!(resolve_addressee(&c, ""), None);
    }
}
