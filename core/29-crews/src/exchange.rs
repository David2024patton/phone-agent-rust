//! The crew exchange rules (Phase 22 Step 3): who
//! speaks next, when an exchange closes, and what a Pro
//! may recall. Pure rules only; the shell driver
//! (CrewExchangeDriver beside ChatRunner) sequences the
//! turns and this file settles every decision it makes.
//!
//! Addressing: a speaker addresses another Pro by name
//! in its reply, and the addressed Pro speaks next.
//! Addressing resolves only among the crew's own
//! members: crew isolation is absolute, so a name that
//! belongs to an outsider resolves to nobody here, the
//! outsider never speaks, and the exchange moves on by
//! the normal rules. David is not bound by isolation.
//!
//! Turn order: when a turn addresses nobody, the next
//! speaker is the next Pro in the crew's listed order
//! who has not spoken since the last David message, and
//! the table goes round in that order. When every member
//! has spoken since the last David message and the last
//! turn addressed nobody, the exchange reaches its
//! natural close.
//!
//! The one safety bound is a count, never a clock: the
//! caller passes the `crew_exchange_max_turns` setting
//! in, and `Exchange::note_turn` reports when the cap is
//! reached so the driver can stop and write the cap
//! note into the thread.

use crate::crew::Crew;

/// One table seat as the exchange rules see it: a Pro id
/// and the display name addressing matches against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    /// The Pro's id.
    pub pro_id: String,
    /// The Pro's display name.
    pub name: String,
}

/// The member a text addresses, by name, or `None` when
/// the text addresses nobody at the table. Matching is a
/// case-insensitive name mention; the earliest mention
/// in the text wins, and a tie goes to the earlier seat
/// in listed order. Only seats are searched, which is
/// the isolation rule: an outsider's name is never a
/// seat, so it can never resolve.
pub fn addressed_seat(text: &str, seats: &[Seat]) -> Option<String> {
    let folded = text.to_lowercase();
    let mut best: Option<(usize, usize, String)> = None;
    for (order, seat) in seats.iter().enumerate() {
        let name = seat.name.trim().to_lowercase();
        if name.is_empty() {
            continue;
        }
        if let Some(at) = folded.find(&name) {
            let wins = match &best {
                None => true,
                Some((best_at, best_order, _)) => {
                    at < *best_at || (at == *best_at && order < *best_order)
                }
            };
            if wins {
                best = Some((at, order, seat.pro_id.clone()));
            }
        }
    }
    best.map(|(_, _, id)| id)
}

/// Whether a David message addresses one named Pro: the
/// composer pick arrives as an explicit id, and the
/// named form in text resolves through `addressed_seat`.
/// An explicit pick that names no member of this crew
/// is refused (isolation), never widened.
pub fn david_addressed(explicit_pick: Option<&str>, text: &str, seats: &[Seat]) -> Option<String> {
    if let Some(pick) = explicit_pick {
        if seats.iter().any(|s| s.pro_id == pick) {
            return Some(pick.to_owned());
        }
        return None;
    }
    addressed_seat(text, seats)
}

/// The next speaker after a turn, given the seats in
/// listed order, who has spoken since the last David
/// message, the text of the turn just finished, and the
/// Pro who authored that text (`None` when the last
/// text is David's own message). An addressed member
/// speaks next, even when it has already spoken this
/// round (full mesh: any Pro may address any other, at
/// any point). Otherwise the next seat in listed order
/// that has not spoken this round. `None` means the
/// round is complete and nobody was addressed: the
/// natural close.
pub fn next_speaker(
    seats: &[Seat],
    spoken_this_round: &[String],
    last_text: &str,
    last_speaker: Option<&str>,
) -> Option<String> {
    // The author naming itself (a signature, a self
    // reference) is not an address, so the author's own
    // seat is left out of the addressing scan; every
    // other member's name still resolves, earliest
    // first. The author is passed in, never guessed
    // from the spoken list: after a reseat the list's
    // last entry is not the last speaker.
    let others: Vec<Seat> = seats
        .iter()
        .filter(|seat| Some(seat.pro_id.as_str()) != last_speaker)
        .cloned()
        .collect();
    if let Some(addressed) = addressed_seat(last_text, &others) {
        return Some(addressed);
    }
    seats
        .iter()
        .find(|seat| !spoken_this_round.iter().any(|id| id == &seat.pro_id))
        .map(|seat| seat.pro_id.clone())
}

/// One running exchange: the turn count and the round
/// bookkeeping the driver carries between turns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    /// Pro turns taken in this exchange so far.
    pub turns: u32,
    /// Pro ids that have spoken since the last David
    /// message, in first speaking order.
    pub spoken_this_round: Vec<String>,
    /// The Pro who took the most recent turn, tracked
    /// apart from the spoken list because a reseated Pro
    /// speaks twice without moving in that list.
    pub last_speaker: String,
    /// The turn cap for this exchange, from the
    /// `crew_exchange_max_turns` setting.
    pub max_turns: u32,
}

impl Exchange {
    /// A fresh exchange under the given turn cap.
    pub fn new(max_turns: u32) -> Exchange {
        Exchange {
            turns: 0,
            spoken_this_round: Vec::new(),
            last_speaker: String::new(),
            max_turns,
        }
    }

    /// David spoke: a new round begins. His message is
    /// not a Pro turn and never counts against the cap.
    pub fn note_david_message(&mut self) {
        self.spoken_this_round.clear();
        self.last_speaker.clear();
    }

    /// One Pro turn finished under `pro_id`. True when
    /// the turn cap is now reached and the exchange must
    /// stop, with the cap note written into the thread.
    pub fn note_turn(&mut self, pro_id: &str) -> bool {
        self.turns += 1;
        if !self.spoken_this_round.iter().any(|id| id == pro_id) {
            self.spoken_this_round.push(pro_id.to_owned());
        }
        self.last_speaker = pro_id.to_owned();
        self.turns >= self.max_turns
    }

    /// Who speaks next after the turn whose text is
    /// `last_text`, or `None` at the natural close.
    pub fn next(&self, seats: &[Seat], last_text: &str) -> Option<String> {
        let author = if self.last_speaker.is_empty() {
            None
        } else {
            Some(self.last_speaker.as_str())
        };
        next_speaker(seats, &self.spoken_this_round, last_text, author)
    }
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

    fn seats() -> Vec<Seat> {
        vec![
            Seat {
                pro_id: "ada".to_owned(),
                name: "Ada".to_owned(),
            },
            Seat {
                pro_id: "bob".to_owned(),
                name: "Bob".to_owned(),
            },
            Seat {
                pro_id: "cy".to_owned(),
                name: "Cy".to_owned(),
            },
        ]
    }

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
    fn addressed_member_speaks_next() {
        let s = seats();
        assert_eq!(
            addressed_seat("Bob, what do you think?", &s),
            Some("bob".to_owned())
        );
        assert_eq!(
            next_speaker(&s, &["ada".to_owned()], "Bob, over to you", Some("ada")),
            Some("bob".to_owned())
        );
    }

    #[test]
    fn self_naming_is_not_an_address() {
        // A reply that opens with the speaker's own name
        // (a signature) and then addresses another member
        // hands the turn to that member, never back to
        // the speaker. A reply naming only the speaker
        // falls through to listed order.
        let s = seats();
        assert_eq!(
            next_speaker(
                &s,
                &["ada".to_owned()],
                "Ada here. Bob, what is your word?",
                Some("ada")
            ),
            Some("bob".to_owned())
        );
        assert_eq!(
            next_speaker(&s, &["ada".to_owned()], "Ada rests her case.", Some("ada")),
            Some("bob".to_owned())
        );
    }

    #[test]
    fn reseated_speaker_closing_reply_ends_the_round() {
        // Regression, found on the 0.36.55 emulator
        // drive: Bob picked first, Ada by round order,
        // Bob again because Ada addressed him. Bob's
        // closing reply names only himself, and the
        // round must close. Guessing the author from
        // the spoken list's last entry names Ada (Bob
        // spoke first), reads her name as absent and
        // Bobs name as an address from Ada, and loops
        // Bob to the cap.
        // The proof table seats exactly two Pros.
        let s = vec![
            Seat {
                pro_id: "ada".to_owned(),
                name: "Ada".to_owned(),
            },
            Seat {
                pro_id: "bob".to_owned(),
                name: "Bob".to_owned(),
            },
        ];
        let mut ex = Exchange::new(40);
        ex.note_david_message();
        // The composer pick seats Bob first; the pick
        // itself is the driver's step, so the book
        // starts with his turn already noted.
        assert!(!ex.note_turn("bob"));
        assert_eq!(ex.next(&s, "nothing addressed"), Some("ada".to_owned()));
        assert!(!ex.note_turn("ada"));
        assert_eq!(
            ex.next(&s, "Ada here. Bob, what is your word?"),
            Some("bob".to_owned())
        );
        assert!(!ex.note_turn("bob"));
        assert_eq!(
            ex.next(&s, "Bob here. My word is BELL. Nothing further."),
            None
        );
    }

    #[test]
    fn outsider_name_resolves_to_nobody() {
        // Isolation: Zed exists on the phone but not at
        // this table, so naming Zed opens no road; the
        // exchange moves on by listed order instead.
        let s = seats();
        assert_eq!(addressed_seat("Zed should weigh in", &s), None);
        assert_eq!(
            next_speaker(&s, &[], "Zed should weigh in", None),
            Some("ada".to_owned())
        );
        assert_eq!(
            david_addressed(Some("zed"), "hi", &s),
            None,
            "an explicit pick outside the crew is refused"
        );
    }

    #[test]
    fn unaddressed_turns_go_round_in_listed_order_then_close() {
        let s = seats();
        let mut ex = Exchange::new(40);
        ex.note_david_message();
        assert_eq!(ex.next(&s, "let us start"), Some("ada".to_owned()));
        assert!(!ex.note_turn("ada"));
        assert_eq!(ex.next(&s, "nothing addressed"), Some("bob".to_owned()));
        assert!(!ex.note_turn("bob"));
        assert_eq!(ex.next(&s, "still nothing"), Some("cy".to_owned()));
        assert!(!ex.note_turn("cy"));
        // A full round with no addressing is the natural
        // close.
        assert_eq!(ex.next(&s, "that is all"), None);
    }

    #[test]
    fn addressed_turn_can_reseat_a_pro_who_already_spoke() {
        let s = seats();
        let mut ex = Exchange::new(40);
        ex.note_turn("ada");
        ex.note_turn("bob");
        // Bob addresses Ada, who already spoke this round:
        // full mesh, she speaks next anyway.
        assert_eq!(ex.next(&s, "Ada, one more thing"), Some("ada".to_owned()));
    }

    #[test]
    fn turn_cap_stops_the_exchange_by_count() {
        let mut ex = Exchange::new(2);
        assert!(!ex.note_turn("ada"));
        assert!(ex.note_turn("bob"), "the second turn reaches the cap");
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
