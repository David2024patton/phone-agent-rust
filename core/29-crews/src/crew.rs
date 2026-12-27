//! One Crew: the record shape, its JSON form, and
//! validation (Phase 22 Step 2).
//!
//! A Crew is a named group of two or more Pros. The
//! record holds only its name and its member Pro ids in
//! a listed order; that order is the table order the
//! exchange driver uses for unaddressed turns. A Pro can
//! belong to several crews at once, and membership is
//! not editing: a crew record never carries any part of
//! a Pro itself, so adding or removing a Pro touches
//! nothing of the Pro's.
//!
//! The membership structures are built so the two
//! follow-on releases join without rework: pull-ins
//! (0.36.56) change only `member_ids` and append a join
//! record to `joins`, and the Pro creation skill
//! (0.36.57) writes Pro records through the Pal store,
//! never through here. `joins` starts empty and records
//! each seated member's join point, which is where that
//! member's crew memory reach starts (addendum two).
//!
//! Validation never panics. A bad Crew is rejected with
//! a plain words reason the caller logs through the
//! diag channel. The limits arrive as data (`Limits`)
//! from the named settings in core/01-config, so no
//! crew value is hard coded here.

use std::collections::HashSet;

use serde_json::{json, Value};

/// The crew limits, handed in from the named settings in
/// core/01-config (`crew_min_members`,
/// `crew_max_members`, `crew_name_max_chars`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The fewest Pros a crew may hold.
    pub min_members: usize,
    /// The most Pros a crew may hold.
    pub max_members: usize,
    /// Cap on a crew name, in characters.
    pub name_max_chars: usize,
}

impl Default for Limits {
    /// The shipped settings defaults, for tests and for
    /// callers with no settings loaded yet.
    fn default() -> Self {
        Limits {
            min_members: 2,
            max_members: 16,
            name_max_chars: 60,
        }
    }
}

/// Max chars in a Crew id.
pub const MAX_ID_CHARS: usize = 100;

/// How one member joined a crew: David seated them in
/// the editor, or a pull-in seated them (0.36.56).
pub const JOIN_SOURCES: [&str; 2] = ["editor", "pull_in"];

/// One member's join record: who joined, when, and by
/// which road. The join point is where the member's
/// memory reach into this crew starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Join {
    /// The joined Pro's id.
    pub pro_id: String,
    /// When the Pro joined, milliseconds; 0 when the
    /// member was in the crew from its creation.
    pub joined_ms: i64,
    /// The road the member arrived by, from
    /// `JOIN_SOURCES`.
    pub source: String,
}

/// One Crew record.
#[derive(Debug, Clone, PartialEq)]
pub struct Crew {
    /// Stable id, unique across crews.
    pub id: String,
    /// Display name. Never empty on a valid Crew.
    pub name: String,
    /// Member Pro ids, in listed (table) order.
    pub member_ids: Vec<String>,
    /// Join records, one per member ever seated. Members
    /// seated at creation carry a record with
    /// `joined_ms` 0 and source "editor".
    pub joins: Vec<Join>,
    /// Creation time in milliseconds, 0 when unknown.
    pub created_ms: i64,
    /// Last update time in milliseconds, 0 when unknown.
    pub updated_ms: i64,
}

fn char_count(text: &str) -> usize {
    text.chars().count()
}

impl Crew {
    /// Parse one Crew from its JSON object. Missing fields
    /// read as their defaults; `validate` is the gate.
    /// `None` only when the value is not a JSON object.
    pub fn from_json(value: &Value) -> Option<Crew> {
        let obj = value.as_object()?;
        let text = |key: &str| {
            obj.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let member_ids = obj
            .get("memberIds")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let joins = obj
            .get("joins")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| Join {
                        pro_id: item
                            .get("proId")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        joined_ms: item.get("joinedMs").and_then(Value::as_i64).unwrap_or(0),
                        source: item
                            .get("source")
                            .and_then(Value::as_str)
                            .unwrap_or("editor")
                            .to_owned(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Crew {
            id: text("id"),
            name: text("name"),
            member_ids,
            joins,
            created_ms: obj.get("createdMs").and_then(Value::as_i64).unwrap_or(0),
            updated_ms: obj.get("updatedMs").and_then(Value::as_i64).unwrap_or(0),
        })
    }

    /// This Crew as a JSON object in the wire shape.
    /// Every field is always written.
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "memberIds": self.member_ids,
            "joins": self.joins.iter().map(|j| json!({
                "proId": j.pro_id, "joinedMs": j.joined_ms,
                "source": j.source,
            })).collect::<Vec<_>>(),
            "createdMs": self.created_ms,
            "updatedMs": self.updated_ms,
        })
    }

    /// True when `pro_id` sits at this crew's table.
    pub fn is_member(&self, pro_id: &str) -> bool {
        self.member_ids.iter().any(|id| id == pro_id)
    }

    /// The join point for one member: the `joined_ms` of
    /// its join record, or 0 when the member carries no
    /// record (a crew written before join records, whose
    /// members count as seated from the start). `None`
    /// when the Pro is not a member at all.
    pub fn join_point_ms(&self, pro_id: &str) -> Option<i64> {
        if !self.is_member(pro_id) {
            return None;
        }
        Some(
            self.joins
                .iter()
                .find(|j| j.pro_id == pro_id)
                .map(|j| j.joined_ms)
                .unwrap_or(0),
        )
    }

    /// The plain words rejection reason for this Crew, or
    /// `None` when it is valid under `limits`. `seen_ids`
    /// holds the crew ids already taken.
    pub fn validate(&self, limits: Limits, seen_ids: &HashSet<String>) -> Option<String> {
        if self.id.trim().is_empty() {
            return Some(format!(
                "crews: a Crew named {:?} has no id, so it was rejected",
                self.name
            ));
        }
        if char_count(&self.id) > MAX_ID_CHARS {
            return Some(format!(
                "crews: the Crew {:?} has an id longer than 100 characters, so it was rejected",
                self.name
            ));
        }
        if seen_ids.contains(&self.id) {
            return Some(format!(
                "crews: two Crews share the id {:?}, so the later one was rejected",
                self.id
            ));
        }
        if self.name.trim().is_empty() {
            return Some(format!(
                "crews: the Crew with id {:?} has an empty name, so it was rejected",
                self.id
            ));
        }
        if char_count(&self.name) > limits.name_max_chars {
            return Some(format!(
                "crews: the Crew {:?} has a name longer than {} characters, so it was rejected",
                self.name, limits.name_max_chars
            ));
        }
        if self.member_ids.len() < limits.min_members {
            return Some(format!(
                "crews: the Crew {:?} holds {} Pros, fewer than the minimum of {}, so it was rejected",
                self.name,
                self.member_ids.len(),
                limits.min_members
            ));
        }
        if self.member_ids.len() > limits.max_members {
            return Some(format!(
                "crews: the Crew {:?} holds {} Pros, more than the maximum of {}, so it was rejected",
                self.name,
                self.member_ids.len(),
                limits.max_members
            ));
        }
        if self.member_ids.iter().any(|id| id.trim().is_empty()) {
            return Some(format!(
                "crews: the Crew {:?} names a member with no id, so it was rejected",
                self.name
            ));
        }
        let members: HashSet<&str> = self.member_ids.iter().map(String::as_str).collect();
        if members.len() != self.member_ids.len() {
            return Some(format!(
                "crews: the Crew {:?} lists the same Pro twice, so it was rejected",
                self.name
            ));
        }
        if self
            .joins
            .iter()
            .any(|j| !JOIN_SOURCES.contains(&j.source.as_str()))
        {
            return Some(format!(
                "crews: the Crew {:?} carries a join record from an unknown road, so it was rejected",
                self.name
            ));
        }
        None
    }
}

/// Keep the valid Crews from `values`, in order, and
/// collect one plain words rejection reason per dropped
/// Crew.
pub fn keep_valid(
    values: &[Value],
    limits: Limits,
    seen_ids: &mut HashSet<String>,
) -> (Vec<Crew>, Vec<String>) {
    let mut kept = Vec::new();
    let mut reasons = Vec::new();
    for value in values {
        match Crew::from_json(value) {
            Some(crew) => match crew.validate(limits, seen_ids) {
                Some(reason) => reasons.push(reason),
                None => {
                    seen_ids.insert(crew.id.clone());
                    kept.push(crew);
                }
            },
            None => reasons.push(
                "crews: one stored Crew was not a JSON object, so it was rejected".to_owned(),
            ),
        }
    }
    (kept, reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crew(id: &str, name: &str, members: &[&str]) -> Crew {
        Crew {
            id: id.to_owned(),
            name: name.to_owned(),
            member_ids: members.iter().map(|s| s.to_string()).collect(),
            joins: members
                .iter()
                .map(|s| Join {
                    pro_id: s.to_string(),
                    joined_ms: 0,
                    source: "editor".to_owned(),
                })
                .collect(),
            created_ms: 1000,
            updated_ms: 2000,
        }
    }

    #[test]
    fn json_round_trip_keeps_every_field() {
        let c = crew("c1", "Table", &["a", "b", "c"]);
        let parsed = Crew::from_json(&c.to_json()).expect("object parses");
        assert_eq!(parsed, c);
    }

    #[test]
    fn two_or_more_members_is_the_floor() {
        let limits = Limits::default();
        assert!(crew("c1", "Solo", &["a"])
            .validate(limits, &HashSet::new())
            .is_some());
        assert!(crew("c1", "Empty", &[])
            .validate(limits, &HashSet::new())
            .is_some());
        assert!(crew("c1", "Pair", &["a", "b"])
            .validate(limits, &HashSet::new())
            .is_none());
    }

    #[test]
    fn caps_and_dupes_reject_in_plain_words() {
        let limits = Limits::default();
        let many: Vec<String> = (0..17).map(|i| format!("p{i}")).collect();
        let refs: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(crew("c1", "Big", &refs)
            .validate(limits, &HashSet::new())
            .is_some());
        assert!(crew("c1", "Dupe", &["a", "a"])
            .validate(limits, &HashSet::new())
            .is_some());
        let long = "n".repeat(61);
        assert!(crew("c1", &long, &["a", "b"])
            .validate(limits, &HashSet::new())
            .is_some());
        let mut seen = HashSet::new();
        seen.insert("c1".to_owned());
        assert!(crew("c1", "Again", &["a", "b"])
            .validate(limits, &seen)
            .is_some());
    }

    #[test]
    fn one_pro_sits_in_two_crews_at_once() {
        let a = crew("c1", "One", &["shared", "b"]);
        let b = crew("c2", "Two", &["shared", "c"]);
        assert!(a.is_member("shared") && b.is_member("shared"));
        assert_eq!(a.join_point_ms("shared"), Some(0));
        assert_eq!(a.join_point_ms("ghost"), None);
    }

    #[test]
    fn keep_valid_drops_bad_crews_with_reasons() {
        let values = vec![
            crew("c1", "Good", &["a", "b"]).to_json(),
            crew("c2", "Thin", &["a"]).to_json(),
            json!("junk"),
        ];
        let (kept, reasons) = keep_valid(&values, Limits::default(), &mut HashSet::new());
        assert_eq!(kept.len(), 1);
        assert_eq!(reasons.len(), 2);
    }
}
