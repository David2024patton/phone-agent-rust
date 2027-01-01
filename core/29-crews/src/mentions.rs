//! The crew mention rules (0.36.138): who may speak in
//! a crew conversation, settled by @mentions alone.
//! Pure rules only; the shell driver (CrewExchangeDriver)
//! sequences the turns and this file settles every
//! decision it makes.
//!
//! David's rule, in his words: "You should have to @
//! the pro to get them to talk. They should do the same
//! thing when talking to another AI model."
//!
//! - A Pro in a crew speaks only when a message
//!   @mentions it by name. David's message with no
//!   @mention gets no reply from any regular Pro.
//! - A message @mentioning one or more Pros gives
//!   exactly those Pros a turn, in mention order.
//! - A Pro's reply can @mention other Pros, and a
//!   mentioned Pro then takes a turn, the same rule
//!   David follows. The chain continues while replies
//!   keep @mentioning and ends when a reply mentions
//!   nobody new. A Pro mentioning itself does not
//!   retrigger it. How many chain turns one David
//!   message may grow is the caller's count to keep
//!   (the `crew_mention_chain_max_turns` setting); this
//!   policy settles one message at a time.
//! - An @mention of a Pro who is not in the crew is
//!   not a turn: it is a pull-in trigger. The plan
//!   carries it flagged as a non-member so the driver
//!   can route it through the pull-in rule (the
//!   `crew_pull_in_mode` setting in pa-crew-roster);
//!   on a yes the pulled-in Pro takes the turn it was
//!   mentioned for.
//! - The Orchestrator is the one exemption, wired in:
//!   it may speak without being mentioned. When David
//!   posts with no @mention at all and an Orchestrator
//!   sits in the crew, the plan names the Orchestrator
//!   as the one who answers or routes. The exemption
//!   is David-facing only: a Pro reply that mentions
//!   nobody ends the chain, Orchestrator or not.
//!
//! Mention parsing: an @ directly followed by a Pro's
//! name, matched case-insensitively, members first and
//! then the wider Pro library. The @ must not be glued
//! to a word ahead of it (so an email address is not a
//! mention), the name must end at a word boundary (so
//! "@Code" never matches a Pro named Coder, and
//! "@CoderX" matches nobody), and the longest name
//! wins where names share a prefix. A Pro mentioned
//! twice in one message is addressed once, at its
//! first mention.

use crate::exchange::Seat;

/// Who authored the message a plan is settled for:
/// David, or the Pro whose reply it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Author {
    /// David's own message.
    David,
    /// A Pro's reply, carrying that Pro's id.
    Pro(String),
}

/// One Pro a message addresses, in mention order.
/// `member` says whether the Pro sits in this crew:
/// a member takes a turn; a non-member is a pull-in
/// trigger for the driver to route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addressed {
    /// The addressed Pro's id.
    pub pro_id: String,
    /// True when the Pro is a member of this crew.
    pub member: bool,
}

/// The settled plan for one message: who it addresses,
/// and whether the Orchestrator answers it under its
/// exemption.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentionPlan {
    /// Every Pro the message @mentions, in mention
    /// order, deduped. Members and pull-in triggers
    /// ride in one list so mention order survives
    /// across both.
    pub addressed: Vec<Addressed>,
    /// The Orchestrator's id when it answers under its
    /// exemption: David posted, the message @mentions
    /// nobody at all, and an Orchestrator sits in the
    /// crew. Empty otherwise.
    pub orchestrator_id: String,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn folded_chars(text: &str) -> Vec<char> {
    text.chars().flat_map(|c| c.to_lowercase()).collect()
}

fn name_matches_at(chars: &[char], at: usize, name: &[char]) -> bool {
    if at + name.len() > chars.len() {
        return false;
    }
    chars[at..at + name.len()] == *name
}

/// Every @mention in `text`, in mention order,
/// deduped by Pro. `members` are the crew's seats in
/// table order; `library` is every Pro on the phone.
/// A Pro in both resolves as a member. Matching is
/// case-insensitive; the longest name wins at each @.
pub fn parse_mentions(text: &str, members: &[Seat], library: &[Seat]) -> Vec<Addressed> {
    // Candidates: members first (they win the member
    // flag), then library Pros who are not members.
    // Longest name first, so a shared prefix resolves
    // to the longest full name.
    let mut candidates: Vec<(String, bool, Vec<char>)> = Vec::new();
    for seat in members {
        let name = seat.name.trim();
        if !name.is_empty() {
            candidates.push((seat.pro_id.clone(), true, folded_chars(name)));
        }
    }
    for seat in library {
        if members.iter().any(|m| m.pro_id == seat.pro_id) {
            continue;
        }
        let name = seat.name.trim();
        if !name.is_empty() {
            candidates.push((seat.pro_id.clone(), false, folded_chars(name)));
        }
    }
    candidates.sort_by_key(|c| std::cmp::Reverse(c.2.len()));

    let chars: Vec<char> = folded_chars(text);
    let mut out: Vec<Addressed> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '@' || (i > 0 && is_word_char(chars[i - 1])) {
            i += 1;
            continue;
        }
        let start = i + 1;
        let mut matched = false;
        for (pro_id, member, name) in &candidates {
            if !name_matches_at(&chars, start, name) {
                continue;
            }
            let after = start + name.len();
            if after < chars.len() && is_word_char(chars[after]) {
                // The name runs on into a longer word:
                // not this Pro. A shorter candidate may
                // still match at the same @.
                continue;
            }
            if !out.iter().any(|a| &a.pro_id == pro_id) {
                out.push(Addressed {
                    pro_id: pro_id.clone(),
                    member: *member,
                });
            }
            matched = true;
            i = after;
            break;
        }
        if !matched {
            i += 1;
        }
    }
    out
}

/// The plan for one message: parse its @mentions,
/// drop the author's own (a Pro mentioning itself
/// does not retrigger it), and apply the Orchestrator
/// exemption for David's unaddressed posts.
pub fn mention_plan(
    text: &str,
    author: &Author,
    members: &[Seat],
    library: &[Seat],
    orchestrator_id: &str,
) -> MentionPlan {
    let mut addressed = parse_mentions(text, members, library);
    if let Author::Pro(me) = author {
        addressed.retain(|a| a.pro_id != *me);
    }
    let mut orchestrator = String::new();
    if matches!(author, Author::David)
        && addressed.is_empty()
        && members.iter().any(|s| s.pro_id == orchestrator_id)
    {
        orchestrator = orchestrator_id.to_owned();
    }
    MentionPlan {
        addressed,
        orchestrator_id: orchestrator,
    }
}

/// The crew table rules as a prompt block, riding the
/// speaking Pro's turn so the model knows the road it
/// is on: who sits at the table, that a Pro speaks
/// when @named, how a reply hands the conversation on,
/// and that @naming an outsider asks for a pull-in.
/// The Orchestrator reads its own exemption instead.
pub fn rules_block(members: &[Seat], orchestrator_id: &str, speaker_id: &str) -> String {
    if members.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    out.push_str("\n\n# Crew table rules\n");
    out.push_str("You are talking in a crew conversation with David and these Pros: ");
    let names: Vec<String> = members
        .iter()
        .map(|s| format!("@{}", s.name.trim()))
        .collect();
    out.push_str(&names.join(", "));
    out.push_str(".\n");
    if speaker_id == orchestrator_id {
        out.push_str(
            "You are the Orchestrator at this table: you may speak without being \
             named. Every other Pro speaks only when it is named with an @mention. \
             To hand the conversation to a Pro, write @Name in your reply and that \
             Pro answers next. When a reply names nobody, the conversation rests \
             until David speaks again.\n",
        );
    } else {
        out.push_str(
            "In this crew a Pro speaks only when it is named with an @mention. \
             To hand the conversation to another Pro, write @Name in your reply \
             and that Pro answers next. If your reply names nobody, the \
             conversation rests until David speaks again. You may also @name a \
             Pro who is not at this table to ask for them to be pulled into the \
             crew.\n",
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORCH: &str = "orchestrator";

    fn seat(id: &str, name: &str) -> Seat {
        Seat {
            pro_id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    fn members() -> Vec<Seat> {
        vec![
            seat("aide", "Aide"),
            seat("coder", "Coder"),
            seat("orchestrator", "Orchestrator"),
        ]
    }

    fn library() -> Vec<Seat> {
        vec![
            seat("aide", "Aide"),
            seat("coder", "Coder"),
            seat("orchestrator", "Orchestrator"),
            seat("researcher", "Researcher"),
            seat("sarge", "Sarge"),
        ]
    }

    fn ids(plan: &MentionPlan) -> Vec<(&str, bool)> {
        plan.addressed
            .iter()
            .map(|a| (a.pro_id.as_str(), a.member))
            .collect()
    }

    #[test]
    fn no_mention_and_no_orchestrator_means_nobody_speaks() {
        let members = vec![seat("aide", "Aide"), seat("coder", "Coder")];
        let plan = mention_plan(
            "What does everyone think?",
            &Author::David,
            &members,
            &library(),
            ORCH,
        );
        assert!(plan.addressed.is_empty());
        assert!(plan.orchestrator_id.is_empty());
    }

    #[test]
    fn no_mention_with_orchestrator_seated_gives_it_the_floor() {
        let plan = mention_plan(
            "What does everyone think?",
            &Author::David,
            &members(),
            &library(),
            ORCH,
        );
        assert!(plan.addressed.is_empty());
        assert_eq!(plan.orchestrator_id, ORCH);
    }

    #[test]
    fn one_mention_gives_that_pro_the_turn() {
        let plan = mention_plan(
            "@Coder, how would you build this?",
            &Author::David,
            &members(),
            &library(),
            ORCH,
        );
        assert_eq!(ids(&plan), vec![("coder", true)]);
        // An addressed post never falls back to the
        // Orchestrator.
        assert!(plan.orchestrator_id.is_empty());
    }

    #[test]
    fn several_mentions_keep_mention_order_not_table_order() {
        // Coder sits after Aide at the table; the
        // message names Coder first, and mention order
        // is the speaking order.
        let plan = mention_plan(
            "@Coder first, then @Aide please",
            &Author::David,
            &members(),
            &library(),
            ORCH,
        );
        assert_eq!(ids(&plan), vec![("coder", true), ("aide", true)]);
    }

    #[test]
    fn mentions_match_case_insensitively_and_dedupe() {
        let plan = mention_plan(
            "@coder? Yes, @CODER, I mean you",
            &Author::David,
            &members(),
            &library(),
            ORCH,
        );
        assert_eq!(ids(&plan), vec![("coder", true)]);
    }

    #[test]
    fn pro_reply_mention_hands_the_turn_over() {
        // The chain link: Aide's reply @mentions Coder,
        // so Coder takes the next turn.
        let plan = mention_plan(
            "That is a build question. @Coder, over to you.",
            &Author::Pro("aide".to_owned()),
            &members(),
            &library(),
            ORCH,
        );
        assert_eq!(ids(&plan), vec![("coder", true)]);
        assert!(plan.orchestrator_id.is_empty());
    }

    #[test]
    fn pro_reply_with_no_mention_ends_the_chain() {
        // Even with an Orchestrator at the table: the
        // exemption answers David's posts, never a
        // Pro's unaddressed reply.
        let plan = mention_plan(
            "That is all I have.",
            &Author::Pro("aide".to_owned()),
            &members(),
            &library(),
            ORCH,
        );
        assert!(plan.addressed.is_empty());
        assert!(plan.orchestrator_id.is_empty());
    }

    #[test]
    fn self_mention_does_not_retrigger_the_author() {
        let plan = mention_plan(
            "@Aide here, still thinking it through",
            &Author::Pro("aide".to_owned()),
            &members(),
            &library(),
            ORCH,
        );
        assert!(plan.addressed.is_empty());
    }

    #[test]
    fn mentioning_an_outsider_is_a_pull_in_trigger_not_a_turn() {
        // Researcher exists on the phone but not at
        // this table: the mention routes to the pull-in
        // road, flagged as a non-member, and nobody at
        // the table is addressed by it.
        let plan = mention_plan(
            "@Researcher, what do the numbers say?",
            &Author::David,
            &members(),
            &library(),
            ORCH,
        );
        assert_eq!(ids(&plan), vec![("researcher", false)]);
        assert!(plan.orchestrator_id.is_empty());
    }

    #[test]
    fn a_pro_mentioning_an_outsider_triggers_the_same_pull_in() {
        let plan = mention_plan(
            "We need eyes on this. @Sarge, join us?",
            &Author::Pro("coder".to_owned()),
            &members(),
            &library(),
            ORCH,
        );
        assert_eq!(ids(&plan), vec![("sarge", false)]);
    }

    #[test]
    fn member_and_outsider_mentions_keep_one_order() {
        let plan = mention_plan(
            "@Sarge and @Coder, look at this",
            &Author::David,
            &members(),
            &library(),
            ORCH,
        );
        assert_eq!(ids(&plan), vec![("sarge", false), ("coder", true)]);
    }

    #[test]
    fn bare_names_and_at_words_are_not_mentions() {
        // A name without the @ is talk, not an address;
        // an @ glued to a word ahead of it is not a
        // mention either; and a name that runs on into
        // a longer word matches nobody.
        let plan = mention_plan(
            "Coder said to write david@coder.example about @CoderX",
            &Author::David,
            &members(),
            &library(),
            ORCH,
        );
        assert!(plan.addressed.is_empty());
        // Nothing resolved, so the Orchestrator
        // exemption still applies to the post.
        assert_eq!(plan.orchestrator_id, ORCH);
    }

    #[test]
    fn longest_name_wins_where_names_share_a_prefix() {
        let members = vec![seat("code", "Code"), seat("coder", "Coder")];
        let plan = mention_plan(
            "@Coder, not @Code, this time",
            &Author::David,
            &members,
            &library(),
            ORCH,
        );
        assert_eq!(ids(&plan), vec![("coder", true), ("code", true)]);
    }

    #[test]
    fn rules_block_names_the_table_and_the_road() {
        let block = rules_block(&members(), ORCH, "aide");
        assert!(block.contains("@Aide"));
        assert!(block.contains("@Coder"));
        assert!(block.contains("@Orchestrator"));
        assert!(block.contains("speaks only when it is named"));
        let orch_block = rules_block(&members(), ORCH, ORCH);
        assert!(orch_block.contains("may speak without being"));
        assert!(rules_block(&[], ORCH, "aide").is_empty());
    }
}
