//! One Pal: the record shape, its JSON form, and validation.
//!
//! A Pal is a brain choice (`provider_id` + `model_id`, the same
//! identity the per-chat override uses; both empty means the
//! global default brain), a system prompt, a tool set name, an
//! approval strictness rung, and the agent profile fields:
//! avatar, description, persona, thinking, capabilities,
//! memory mode, starters, knowledge files, and skill
//! snapshots. The tool set name is live data: `resolve` turns
//! it into the tool families a run offers. The JSON field
//! names are the wire contract with the shell: `id`, `name`,
//! `providerId`, `modelId`, `systemPrompt`, `toolSet`,
//! `strictness`, `avatar`, `description`, `persona`,
//! `examples`, `thinkingHabits`, `thinking`,
//! `thinkingCustom`, `capabilities`, `memoryMode`,
//! `sharedHistory`, `starters`, `knowledge`, `skills`,
//! `skillAccess`, and `updatedAt`.
//!
//! Validation never panics. A bad Pal is rejected with a plain
//! words reason the caller logs through the diag channel.

use std::collections::{BTreeMap, HashSet};

use serde_json::{json, Value};

use crate::knowledge::{
    KnowledgeFile, SkillSnapshot, MAX_KNOWLEDGE_FILES, MAX_KNOWLEDGE_FILE_CHARS,
    MAX_KNOWLEDGE_TOTAL_CHARS, MAX_SKILLS, MAX_SKILLS_TOTAL_CHARS, MAX_SKILL_CONTENT_CHARS,
};
use crate::skill_access::{
    SkillRef, MAX_SKILL_ACCESS_CHOSEN, MAX_SKILL_ACCESS_NAME_CHARS, SKILL_ACCESS_DEFAULT_MODE,
    SKILL_ACCESS_MODES, SKILL_SOURCES,
};
use crate::strictness::{effective_strictness, valid_rung};

/// Avatar values a Pal may carry.
pub const AVATARS: [&str; 6] = ["spark", "study", "write", "research", "idea", "travel"];
/// Thinking values a Pal may carry: the full NG10 ladder
/// words, plus "custom" for a Pal whose chats carry
/// per-model custom level names in `thinkingCustom`.
pub const THINKING_LEVELS: [&str; 9] = [
    "off", "minimal", "low", "medium", "high", "xhigh", "max", "ultra", "custom",
];
/// Capability values a Pal may carry.
pub const CAPABILITIES: [&str; 3] = ["web", "images", "github"];
/// Memory mode values a Pal may carry.
pub const MEMORY_MODES: [&str; 3] = ["private", "shared", "off"];
/// Max chars in a Pal id.
pub const MAX_ID_CHARS: usize = 100;
/// Max chars in a Pal name.
pub const MAX_NAME_CHARS: usize = 60;
/// Max chars in a Pal description.
pub const MAX_DESCRIPTION_CHARS: usize = 240;
/// Max chars in a Pal persona.
pub const MAX_PERSONA_CHARS: usize = 2_000;
/// Max chars in a Pal system prompt (the instructions field).
pub const MAX_SYSTEM_PROMPT_CHARS: usize = 8_000;
/// Max chars in a Pal examples section (Phase 22 addendum
/// three): worked examples that show the Pal what good work
/// in its specialty looks like. Examples are plural by
/// design, several complete worked pieces, so the section
/// gets twice the room of the instructions that only
/// describe the work.
pub const MAX_EXAMPLES_CHARS: usize = 16_000;
/// Max chars in a Pal thinking habits section (Phase 22
/// addendum three): how the Pal reasons, a compact
/// discipline statement the same kind of text as the
/// persona, so it carries the persona's cap.
pub const MAX_THINKING_HABITS_CHARS: usize = 2_000;
/// Max entries in the custom thinking map.
pub const MAX_THINKING_CUSTOM_ENTRIES: usize = 64;
/// Max chars in one custom thinking key.
pub const MAX_THINKING_CUSTOM_KEY_CHARS: usize = 200;
/// Highest value allowed in the custom thinking map.
/// Max chars in one custom thinking value: a chosen
/// custom level NAME (NG10 re-shaped the map from the
/// NG2-era unitless integers to the original's
/// name-to-name form).
pub const MAX_THINKING_CUSTOM_VALUE_CHARS: usize = 200;
/// Max conversation starters on one Pal.
pub const MAX_STARTERS: usize = 4;
/// Max chars in one conversation starter.
pub const MAX_STARTER_CHARS: usize = 200;
/// Max chars in one knowledge file id.
pub const MAX_KNOWLEDGE_ID_CHARS: usize = 100;
/// Max chars in one knowledge file name.
pub const MAX_KNOWLEDGE_NAME_CHARS: usize = 180;
/// Max chars in one skill snapshot name.
pub const MAX_SKILL_NAME_CHARS: usize = 100;

fn char_count(text: &str) -> usize {
    text.chars().count()
}

/// One Pal preset.
#[derive(Debug, Clone, PartialEq)]
pub struct Pal {
    /// Stable id, unique across built-in and user Pals.
    pub id: String,
    /// Display name. Never empty on a valid Pal.
    pub name: String,
    /// Provider half of the brain identity; empty with an empty
    /// `model_id` means the global default brain.
    pub provider_id: String,
    /// Model half of the brain identity.
    pub model_id: String,
    /// The system prompt this Pal runs chats with. This is
    /// the instructions field of the agent profile.
    pub system_prompt: String,
    /// Tool set name, resolved live by `crate::resolve` into
    /// the tool families a run offers.
    pub tool_set: String,
    /// Approval strictness rung on the ladder scale, 0..3.
    pub strictness: i64,
    /// Avatar name from `AVATARS`.
    pub avatar: String,
    /// Short plain words description of this Pal.
    pub description: String,
    /// Voice and personality text for this Pal.
    pub persona: String,
    /// Worked examples that show this Pal what good work
    /// in its specialty looks like: an example exchange, an
    /// example output, an example decision, in the
    /// specialty's real shape (Phase 22 addendum three).
    /// Empty when the Pal carries none.
    pub examples: String,
    /// How this Pal reasons, in plain words: what it
    /// checks first, how it shows its work, when it asks
    /// instead of guessing, what it distrusts (Phase 22
    /// addendum three). Not the NG10 ladder: the ladder
    /// sets how much the Pal thinks, this sets how.
    pub thinking_habits: String,
    /// Thinking level name from `THINKING_LEVELS`.
    pub thinking: String,
    /// Chosen custom level names, keyed by model or mode
    /// name (the original's name-to-name map).
    pub thinking_custom: BTreeMap<String, String>,
    /// Capability names from `CAPABILITIES`.
    pub capabilities: Vec<String>,
    /// Memory mode name from `MEMORY_MODES`.
    pub memory_mode: String,
    /// Whether history access reaches ordinary conversations
    /// as well as this Pal's own.
    pub shared_history: bool,
    /// Conversation starter prompts, at most four.
    pub starters: Vec<String>,
    /// Knowledge files this Pal can search.
    pub knowledge: Vec<KnowledgeFile>,
    /// Skill snapshots this Pal can load.
    pub skills: Vec<SkillSnapshot>,
    /// Skill access mode, from `SKILL_ACCESS_MODES`
    /// (Phase 22 addendum one): "chosen" (the default)
    /// reaches only the library skills named in
    /// `skill_access_chosen`; "library" reaches the whole
    /// live library.
    pub skill_access_mode: String,
    /// The library skills named for chosen mode, keyed by
    /// name plus source. Empty by default, which means
    /// snapshots only.
    pub skill_access_chosen: Vec<SkillRef>,
    /// Last update time in milliseconds, 0 when unknown.
    pub updated_at: i64,
}

impl Default for Pal {
    fn default() -> Self {
        Pal {
            id: String::new(),
            name: String::new(),
            provider_id: String::new(),
            model_id: String::new(),
            system_prompt: String::new(),
            tool_set: "none".to_owned(),
            strictness: 0,
            avatar: "spark".to_owned(),
            description: String::new(),
            persona: String::new(),
            examples: String::new(),
            thinking_habits: String::new(),
            thinking: "off".to_owned(),
            thinking_custom: BTreeMap::new(),
            capabilities: vec!["web".to_owned(), "images".to_owned()],
            memory_mode: "private".to_owned(),
            shared_history: false,
            starters: Vec::new(),
            knowledge: Vec::new(),
            skills: Vec::new(),
            skill_access_mode: SKILL_ACCESS_DEFAULT_MODE.to_owned(),
            skill_access_chosen: Vec::new(),
            updated_at: 0,
        }
    }
}

impl Pal {
    /// True when a stored Pal JSON carries a NG2-era
    /// integer in its `thinkingCustom` map: those values
    /// are dropped by `from_json` (the NG10 name-to-name
    /// re-shape), and the store's load note reports the
    /// drop so it is a recorded migration, not a silent
    /// one.
    pub fn has_legacy_thinking_custom(value: &Value) -> bool {
        value
            .get("thinkingCustom")
            .and_then(Value::as_object)
            .map(|map| map.values().any(|v| !v.is_string()))
            .unwrap_or(false)
    }

    /// Parse one Pal from its JSON object. Missing fields read
    /// as their defaults (see the struct fields); the shape is
    /// lenient here and `validate` is the gate that rejects.
    /// `None` only when the value is not a JSON object at all.
    pub fn from_json(value: &Value) -> Option<Pal> {
        let obj = value.as_object()?;
        let text = |key: &str| {
            obj.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let text_or = |key: &str, fallback: &str| {
            obj.get(key)
                .and_then(Value::as_str)
                .unwrap_or(fallback)
                .to_owned()
        };
        let string_list = |key: &str| -> Vec<String> {
            obj.get(key)
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut thinking_custom = BTreeMap::new();
        if let Some(map) = obj.get("thinkingCustom").and_then(Value::as_object) {
            for (key, val) in map {
                // Name-to-name only. A stored NG2-era
                // integer value is dropped here on load
                // (the store's load note reports the drop;
                // the integers were never consumed by any
                // runner, so nothing observable is lost).
                if let Some(name) = val.as_str() {
                    thinking_custom.insert(key.clone(), name.to_owned());
                }
            }
        }
        let capabilities = match obj.get("capabilities") {
            Some(_) => string_list("capabilities"),
            None => vec!["web".to_owned(), "images".to_owned()],
        };
        let knowledge = obj
            .get("knowledge")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| KnowledgeFile {
                        id: item
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        name: item
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        text: item
                            .get("text")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let skills = obj
            .get("skills")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| SkillSnapshot {
                        name: item
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        content: item
                            .get("content")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let skill_access = obj.get("skillAccess");
        Some(Pal {
            id: text("id"),
            name: text("name"),
            provider_id: text("providerId"),
            model_id: text("modelId"),
            system_prompt: text("systemPrompt"),
            tool_set: text("toolSet"),
            strictness: obj.get("strictness").and_then(Value::as_i64).unwrap_or(0),
            avatar: text_or("avatar", "spark"),
            description: text("description"),
            persona: text("persona"),
            examples: text("examples"),
            thinking_habits: text("thinkingHabits"),
            thinking: text_or("thinking", "off"),
            thinking_custom,
            capabilities,
            memory_mode: text_or("memoryMode", "private"),
            shared_history: obj
                .get("sharedHistory")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            starters: string_list("starters"),
            knowledge,
            skills,
            skill_access_mode: skill_access
                .and_then(|v| v.get("mode"))
                .and_then(Value::as_str)
                .unwrap_or(SKILL_ACCESS_DEFAULT_MODE)
                .to_owned(),
            skill_access_chosen: SkillRef::list_from_json(skill_access),
            updated_at: obj.get("updatedAt").and_then(Value::as_i64).unwrap_or(0),
        })
    }

    /// This Pal as a JSON object in the wire shape. Every
    /// field is always written. When `ladder` is given, the
    /// object also carries `effectiveStrictness`, the rung in
    /// force for this Pal under that ladder (see
    /// `crate::strictness`).
    pub fn to_json(&self, ladder: Option<i64>) -> Value {
        let mut obj = json!({
            "id": self.id,
            "name": self.name,
            "providerId": self.provider_id,
            "modelId": self.model_id,
            "systemPrompt": self.system_prompt,
            "toolSet": self.tool_set,
            "strictness": self.strictness,
            "avatar": self.avatar,
            "description": self.description,
            "persona": self.persona,
            "examples": self.examples,
            "thinkingHabits": self.thinking_habits,
            "thinking": self.thinking,
            "thinkingCustom": self.thinking_custom,
            "capabilities": self.capabilities,
            "memoryMode": self.memory_mode,
            "sharedHistory": self.shared_history,
            "starters": self.starters,
            "knowledge": self.knowledge.iter().map(|f| json!({
                "id": f.id, "name": f.name, "text": f.text,
            })).collect::<Vec<_>>(),
            "skills": self.skills.iter().map(|s| json!({
                "name": s.name, "content": s.content,
            })).collect::<Vec<_>>(),
            "skillAccess": crate::skill_access::access_json(self),
            "updatedAt": self.updated_at,
        });
        if let Some(ladder) = ladder {
            obj["effectiveStrictness"] = json!(effective_strictness(ladder, self.strictness));
        }
        obj
    }

    /// A full copy of this Pal under a new id, named after
    /// the original with a copy marker, the whole name cut
    /// at 60 chars so the copy still validates.
    pub fn duplicate(&self, new_id: &str) -> Pal {
        let mut copy = self.clone();
        copy.id = new_id.to_owned();
        let named = format!("{} (copy)", self.name);
        copy.name = named.chars().take(MAX_NAME_CHARS).collect();
        copy
    }

    /// The plain words rejection reason for this Pal, or `None`
    /// when it is valid. `seen_ids` holds the ids already taken
    /// (built-ins first, then earlier user Pals); a Pal whose id
    /// is already there is a duplicate and is rejected.
    pub fn validate(&self, seen_ids: &HashSet<String>) -> Option<String> {
        if self.id.trim().is_empty() {
            return Some(format!(
                "pals: a Pal named {:?} has no id, so it was rejected",
                self.name
            ));
        }
        if char_count(&self.id) > MAX_ID_CHARS {
            return Some(format!(
                "pals: the Pal {:?} has an id longer than 100 characters, so it was rejected",
                self.name
            ));
        }
        if seen_ids.contains(&self.id) {
            return Some(format!(
                "pals: two Pals share the id {:?}, so the later one was rejected",
                self.id
            ));
        }
        if self.name.trim().is_empty() {
            return Some(format!(
                "pals: the Pal with id {:?} has an empty name, so it was rejected",
                self.id
            ));
        }
        if char_count(&self.name) > MAX_NAME_CHARS {
            return Some(format!(
                "pals: the Pal {:?} has a name longer than 60 characters, so it was rejected",
                self.id
            ));
        }
        if !valid_rung(self.strictness) {
            return Some(format!(
                "pals: the Pal {:?} has strictness {}, which is not a rung on the ladder (0 to 3), so it was rejected",
                self.name, self.strictness
            ));
        }
        if !AVATARS.contains(&self.avatar.as_str()) {
            return Some(format!(
                "pals: the Pal {:?} has avatar {:?}, which is not one of the known avatars, so it was rejected",
                self.name, self.avatar
            ));
        }
        if char_count(&self.description) > MAX_DESCRIPTION_CHARS {
            return Some(format!(
                "pals: the Pal {:?} has a description longer than 240 characters, so it was rejected",
                self.name
            ));
        }
        if char_count(&self.persona) > MAX_PERSONA_CHARS {
            return Some(format!(
                "pals: the Pal {:?} has a persona longer than 2000 characters, so it was rejected",
                self.name
            ));
        }
        if char_count(&self.system_prompt) > MAX_SYSTEM_PROMPT_CHARS {
            return Some(format!(
                "pals: the Pal {:?} has a system prompt longer than 8000 characters, so it was rejected",
                self.name
            ));
        }
        if char_count(&self.examples) > MAX_EXAMPLES_CHARS {
            return Some(format!(
                "pals: the Pal {:?} has examples longer than 16000 characters, so it was rejected",
                self.name
            ));
        }
        if char_count(&self.thinking_habits) > MAX_THINKING_HABITS_CHARS {
            return Some(format!(
                "pals: the Pal {:?} has thinking habits longer than 2000 characters, so it was rejected",
                self.name
            ));
        }
        if !THINKING_LEVELS.contains(&self.thinking.as_str()) {
            return Some(format!(
                "pals: the Pal {:?} has thinking {:?}, which is not a known thinking level, so it was rejected",
                self.name, self.thinking
            ));
        }
        if self.thinking_custom.len() > MAX_THINKING_CUSTOM_ENTRIES
            || self.thinking_custom.iter().any(|(key, val)| {
                !(1..=MAX_THINKING_CUSTOM_KEY_CHARS).contains(&char_count(key))
                    || !(1..=MAX_THINKING_CUSTOM_VALUE_CHARS).contains(&char_count(val))
            })
        {
            return Some(format!(
                "pals: the Pal {:?} has a custom thinking map that is too large or holds a key or value outside its limits, so it was rejected",
                self.name
            ));
        }
        if self
            .capabilities
            .iter()
            .any(|cap| !CAPABILITIES.contains(&cap.as_str()))
        {
            return Some(format!(
                "pals: the Pal {:?} names a capability outside web, images, and github, so it was rejected",
                self.name
            ));
        }
        if !MEMORY_MODES.contains(&self.memory_mode.as_str()) {
            return Some(format!(
                "pals: the Pal {:?} has memory mode {:?}, which is not private, shared, or off, so it was rejected",
                self.name, self.memory_mode
            ));
        }
        if self.starters.len() > MAX_STARTERS
            || self
                .starters
                .iter()
                .any(|s| s.trim().is_empty() || char_count(s) > MAX_STARTER_CHARS)
        {
            return Some(format!(
                "pals: the Pal {:?} has starters outside the limit of four starters of at most 200 characters each, so it was rejected",
                self.name
            ));
        }
        if self.knowledge.len() > MAX_KNOWLEDGE_FILES {
            return Some(format!(
                "pals: the Pal {:?} carries more than eight knowledge files, so it was rejected",
                self.name
            ));
        }
        let knowledge_ids: HashSet<&str> = self.knowledge.iter().map(|f| f.id.as_str()).collect();
        if knowledge_ids.len() != self.knowledge.len() {
            return Some(format!(
                "pals: the Pal {:?} carries two knowledge files with the same id, so it was rejected",
                self.name
            ));
        }
        let knowledge_total: usize = self.knowledge.iter().map(|f| char_count(&f.text)).sum();
        if self.knowledge.iter().any(|f| {
            !(1..=MAX_KNOWLEDGE_ID_CHARS).contains(&char_count(&f.id))
                || !(1..=MAX_KNOWLEDGE_NAME_CHARS).contains(&char_count(&f.name))
                || f.text.trim().is_empty()
                || char_count(&f.text) > MAX_KNOWLEDGE_FILE_CHARS
        }) {
            return Some(format!(
                "pals: the Pal {:?} carries a knowledge file with an id, name, or text outside its limits, so it was rejected",
                self.name
            ));
        }
        if knowledge_total > MAX_KNOWLEDGE_TOTAL_CHARS {
            return Some(format!(
                "pals: the Pal {:?} carries knowledge text longer than 96000 characters in total, so it was rejected",
                self.name
            ));
        }
        if self.skills.len() > MAX_SKILLS {
            return Some(format!(
                "pals: the Pal {:?} carries more than six skills, so it was rejected",
                self.name
            ));
        }
        let skill_names: HashSet<&str> = self.skills.iter().map(|s| s.name.as_str()).collect();
        if skill_names.len() != self.skills.len() {
            return Some(format!(
                "pals: the Pal {:?} carries two skills with the same name, so it was rejected",
                self.name
            ));
        }
        let skills_total: usize = self.skills.iter().map(|s| char_count(&s.content)).sum();
        if self.skills.iter().any(|s| {
            !(1..=MAX_SKILL_NAME_CHARS).contains(&char_count(&s.name))
                || !(1..=MAX_SKILL_CONTENT_CHARS).contains(&char_count(&s.content))
        }) {
            return Some(format!(
                "pals: the Pal {:?} carries a skill with a name or content outside its limits, so it was rejected",
                self.name
            ));
        }
        if !SKILL_ACCESS_MODES.contains(&self.skill_access_mode.as_str()) {
            return Some(format!(
                "pals: the Pal {:?} has skill access mode {:?}, which is not chosen or library, so it was rejected",
                self.name, self.skill_access_mode
            ));
        }
        if self.skill_access_chosen.len() > MAX_SKILL_ACCESS_CHOSEN
            || self.skill_access_chosen.iter().any(|r| {
                !(1..=MAX_SKILL_ACCESS_NAME_CHARS).contains(&char_count(&r.name))
                    || !SKILL_SOURCES.contains(&r.source.as_str())
            })
        {
            return Some(format!(
                "pals: the Pal {:?} names library skills outside the limit of 32 chosen skills with a name of at most 100 characters and a known source, so it was rejected",
                self.name
            ));
        }
        let chosen_keys: HashSet<(&str, &str)> = self
            .skill_access_chosen
            .iter()
            .map(|r| (r.name.as_str(), r.source.as_str()))
            .collect();
        if chosen_keys.len() != self.skill_access_chosen.len() {
            return Some(format!(
                "pals: the Pal {:?} names the same library skill twice in its chosen set, so it was rejected",
                self.name
            ));
        }
        if skills_total > MAX_SKILLS_TOTAL_CHARS {
            return Some(format!(
                "pals: the Pal {:?} carries skill content longer than 24000 characters in total, so it was rejected",
                self.name
            ));
        }
        None
    }
}

/// Keep the valid Pals from `values`, in order, and collect one
/// plain words rejection reason per dropped Pal. `seen_ids`
/// starts with the ids already taken and gains each kept Pal's
/// id, so duplicates inside the list are caught too.
pub fn keep_valid(values: &[Value], seen_ids: &mut HashSet<String>) -> (Vec<Pal>, Vec<String>) {
    let mut kept = Vec::new();
    let mut reasons = Vec::new();
    for value in values {
        match Pal::from_json(value) {
            Some(pal) => {
                if Pal::has_legacy_thinking_custom(value) {
                    reasons.push(format!(
                        "pals: the Pal {:?} carried NG2-era integer custom thinking values, dropped on load by the NG10 name-to-name re-shape (the integers were never read by any runner)",
                        pal.name
                    ));
                }
                match pal.validate(seen_ids) {
                    Some(reason) => reasons.push(reason),
                    None => {
                        seen_ids.insert(pal.id.clone());
                        kept.push(pal);
                    }
                }
            }
            None => reasons
                .push("pals: one stored Pal was not a JSON object, so it was rejected".to_owned()),
        }
    }
    (kept, reasons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::{KnowledgeFile, SkillSnapshot};

    fn pal(id: &str, name: &str, strictness: i64) -> Pal {
        Pal {
            id: id.to_owned(),
            name: name.to_owned(),
            strictness,
            ..Pal::default()
        }
    }

    fn full_pal() -> Pal {
        let mut p = pal("mine", "Mine", 2);
        p.provider_id = "local".to_owned();
        p.model_id = "model.gguf".to_owned();
        p.system_prompt = "Be brief.".to_owned();
        p.avatar = "study".to_owned();
        p.description = "A study helper.".to_owned();
        p.persona = "Calm and direct.".to_owned();
        p.examples = "Question: 2 + 2? Answer: 4, with the working shown.".to_owned();
        p.thinking_habits = "Checks the units first, then the arithmetic.".to_owned();
        p.thinking = "custom".to_owned();
        p.thinking_custom
            .insert("model.gguf".to_owned(), "high".to_owned());
        p.capabilities = vec!["web".to_owned(), "github".to_owned()];
        p.memory_mode = "shared".to_owned();
        p.shared_history = true;
        p.starters = vec!["Start here".to_owned()];
        p.knowledge.push(KnowledgeFile {
            id: "notes1".to_owned(),
            name: "Notes".to_owned(),
            text: "Some text.".to_owned(),
        });
        p.skills.push(SkillSnapshot {
            name: "Summarize".to_owned(),
            content: "Keep it short.".to_owned(),
        });
        p.skill_access_mode = "chosen".to_owned();
        p.skill_access_chosen = vec![SkillRef {
            name: "Beta".to_owned(),
            source: "user".to_owned(),
        }];
        p.updated_at = 1_700_000_000_000;
        p
    }

    #[test]
    fn json_round_trip_keeps_every_field() {
        let p = full_pal();
        let parsed = Pal::from_json(&p.to_json(None)).expect("object parses");
        assert_eq!(parsed, p);
    }

    #[test]
    fn from_json_defaults_the_new_fields() {
        let parsed = Pal::from_json(&json!({"id": "x", "name": "X"})).expect("object parses");
        assert_eq!(parsed.avatar, "spark");
        assert_eq!(parsed.description, "");
        assert_eq!(parsed.persona, "");
        assert_eq!(parsed.examples, "");
        assert_eq!(parsed.thinking_habits, "");
        assert_eq!(parsed.thinking, "off");
        assert!(parsed.thinking_custom.is_empty());
        assert_eq!(parsed.capabilities, vec!["web", "images"]);
        assert_eq!(parsed.memory_mode, "private");
        assert!(!parsed.shared_history);
        assert!(parsed.starters.is_empty());
        assert!(parsed.knowledge.is_empty());
        assert!(parsed.skills.is_empty());
        assert_eq!(parsed.skill_access_mode, "chosen");
        assert!(parsed.skill_access_chosen.is_empty());
        assert_eq!(parsed.updated_at, 0);
        assert!(parsed.validate(&HashSet::new()).is_none());
        let written = parsed.to_json(None);
        for key in [
            "avatar",
            "description",
            "persona",
            "examples",
            "thinkingHabits",
            "thinking",
            "thinkingCustom",
            "capabilities",
            "memoryMode",
            "sharedHistory",
            "starters",
            "knowledge",
            "skills",
            "skillAccess",
            "updatedAt",
        ] {
            assert!(written.get(key).is_some(), "missing {key}");
        }
    }

    #[test]
    fn to_json_carries_effective_strictness_when_ladder_given() {
        let p = pal("mine", "Mine", 2);
        let obj = p.to_json(Some(0));
        assert_eq!(obj["effectiveStrictness"], json!(2));
        let bare = p.to_json(None);
        assert!(bare.get("effectiveStrictness").is_none());
    }

    #[test]
    fn empty_name_is_rejected_in_plain_words() {
        let p = pal("mine", "  ", 1);
        let reason = p.validate(&HashSet::new()).expect("empty name must reject");
        assert!(reason.contains("empty name"), "{reason}");
    }

    #[test]
    fn strictness_off_the_ladder_is_rejected() {
        for bad in [-1, 4, 99] {
            let p = pal("mine", "Mine", bad);
            assert!(p.validate(&HashSet::new()).is_some(), "rung {bad}");
        }
        for good in 0..=3 {
            let p = pal("mine", "Mine", good);
            assert!(p.validate(&HashSet::new()).is_none(), "rung {good}");
        }
    }

    #[test]
    fn duplicate_id_is_rejected() {
        let values = vec![
            pal("same", "First", 1).to_json(None),
            pal("same", "Second", 1).to_json(None),
            pal("other", "Other", 1).to_json(None),
        ];
        let (kept, reasons) = keep_valid(&values, &mut HashSet::new());
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].name, "First");
        assert_eq!(reasons.len(), 1);
        assert!(reasons[0].contains("share the id"), "{}", reasons[0]);
    }

    #[test]
    fn non_object_entry_is_rejected_not_panicked() {
        let values = vec![json!("junk"), json!(7)];
        let (kept, reasons) = keep_valid(&values, &mut HashSet::new());
        assert!(kept.is_empty());
        assert_eq!(reasons.len(), 2);
    }

    #[test]
    fn each_validation_cap_rejects() {
        let mut cases: Vec<(&str, Pal)> = Vec::new();
        let mut p = full_pal();
        p.id = "x".repeat(101);
        cases.push(("id too long", p));
        let mut p = full_pal();
        p.id = " ".to_owned();
        cases.push(("id blank", p));
        let mut p = full_pal();
        p.name = "n".repeat(61);
        cases.push(("name too long", p));
        let mut p = full_pal();
        p.avatar = "rocket".to_owned();
        cases.push(("avatar unknown", p));
        let mut p = full_pal();
        p.description = "d".repeat(241);
        cases.push(("description too long", p));
        let mut p = full_pal();
        p.persona = "p".repeat(2001);
        cases.push(("persona too long", p));
        let mut p = full_pal();
        p.system_prompt = "s".repeat(8001);
        cases.push(("system prompt too long", p));
        let mut p = full_pal();
        p.examples = "e".repeat(16_001);
        cases.push(("examples too long", p));
        let mut p = full_pal();
        p.thinking_habits = "h".repeat(2001);
        cases.push(("thinking habits too long", p));
        let mut p = full_pal();
        p.thinking = "extreme".to_owned();
        cases.push(("thinking unknown", p));
        let mut p = full_pal();
        p.thinking_custom = (0..65)
            .map(|i| (format!("k{i}"), "low".to_owned()))
            .collect();
        cases.push(("thinking custom too many", p));
        let mut p = full_pal();
        p.thinking_custom.insert("k".repeat(201), "low".to_owned());
        cases.push(("thinking custom key too long", p));
        let mut p = full_pal();
        p.thinking_custom.insert("ok".to_owned(), String::new());
        cases.push(("thinking custom value blank", p));
        let mut p = full_pal();
        p.thinking_custom.insert("ok".to_owned(), "v".repeat(201));
        cases.push(("thinking custom value too long", p));
        let mut p = full_pal();
        p.capabilities = vec!["files".to_owned()];
        cases.push(("capability unknown", p));
        let mut p = full_pal();
        p.memory_mode = "open".to_owned();
        cases.push(("memory mode unknown", p));
        let mut p = full_pal();
        p.starters = vec!["a".to_owned(); 5];
        cases.push(("too many starters", p));
        let mut p = full_pal();
        p.starters = vec![" ".to_owned()];
        cases.push(("blank starter", p));
        let mut p = full_pal();
        p.starters = vec!["s".repeat(201)];
        cases.push(("starter too long", p));
        let mut p = full_pal();
        p.knowledge = (0..9)
            .map(|i| KnowledgeFile {
                id: format!("f{i}"),
                name: "N".to_owned(),
                text: "T".to_owned(),
            })
            .collect();
        cases.push(("too many knowledge files", p));
        let mut p = full_pal();
        p.knowledge[0].text = "t".repeat(32_001);
        cases.push(("knowledge file too large", p));
        let mut p = full_pal();
        p.knowledge = (0..4)
            .map(|i| KnowledgeFile {
                id: format!("f{i}"),
                name: "N".to_owned(),
                text: "t".repeat(25_000),
            })
            .collect();
        cases.push(("knowledge total too large", p));
        let mut p = full_pal();
        p.knowledge[0].name = "n".repeat(181);
        cases.push(("knowledge name too long", p));
        let mut p = full_pal();
        p.skills = (0..7)
            .map(|i| SkillSnapshot {
                name: format!("s{i}"),
                content: "c".to_owned(),
            })
            .collect();
        cases.push(("too many skills", p));
        let mut p = full_pal();
        p.skills.push(SkillSnapshot {
            name: "Summarize".to_owned(),
            content: "Again.".to_owned(),
        });
        cases.push(("duplicate skill name", p));
        let mut p = full_pal();
        p.skills[0].content = "c".repeat(8001);
        cases.push(("skill content too large", p));
        let mut p = full_pal();
        p.skills = (0..4)
            .map(|i| SkillSnapshot {
                name: format!("s{i}"),
                content: "c".repeat(7_000),
            })
            .collect();
        cases.push(("skills total too large", p));
        for (label, case) in cases {
            assert!(
                case.validate(&HashSet::new()).is_some(),
                "case must reject: {label}"
            );
        }
        assert!(full_pal().validate(&HashSet::new()).is_none());
    }

    #[test]
    fn new_sections_at_their_caps_pass_and_old_records_load_empty() {
        // At the cap passes for both new sections.
        let mut p = full_pal();
        p.examples = "e".repeat(MAX_EXAMPLES_CHARS);
        p.thinking_habits = "h".repeat(MAX_THINKING_HABITS_CHARS);
        assert!(p.validate(&HashSet::new()).is_none());
        // A record written before the sections existed has
        // neither key and loads with both sections empty.
        let mut stored = full_pal().to_json(None);
        let obj = stored.as_object_mut().expect("object");
        obj.remove("examples");
        obj.remove("thinkingHabits");
        let parsed = Pal::from_json(&stored).expect("object parses");
        assert_eq!(parsed.examples, "");
        assert_eq!(parsed.thinking_habits, "");
        assert!(parsed.validate(&HashSet::new()).is_none());
    }

    #[test]
    fn skill_access_validation_rejects_bad_shapes() {
        let mut p = full_pal();
        p.skill_access_mode = "everything".to_owned();
        assert!(p.validate(&HashSet::new()).is_some());
        let mut p = full_pal();
        p.skill_access_chosen = vec![SkillRef {
            name: "Beta".to_owned(),
            source: "mars".to_owned(),
        }];
        assert!(p.validate(&HashSet::new()).is_some());
        let mut p = full_pal();
        p.skill_access_chosen = vec![
            SkillRef {
                name: "Beta".to_owned(),
                source: "user".to_owned(),
            },
            SkillRef {
                name: "Beta".to_owned(),
                source: "user".to_owned(),
            },
        ];
        assert!(p.validate(&HashSet::new()).is_some());
        // The same name from another source is a different
        // skill and passes.
        let mut p = full_pal();
        p.skill_access_chosen.push(SkillRef {
            name: "Beta".to_owned(),
            source: "project".to_owned(),
        });
        assert!(p.validate(&HashSet::new()).is_none());
        // A record written before the field existed loads
        // with the default: chosen mode, empty set.
        let mut stored = full_pal().to_json(None);
        stored
            .as_object_mut()
            .expect("object")
            .remove("skillAccess");
        let parsed = Pal::from_json(&stored).expect("object parses");
        assert_eq!(parsed.skill_access_mode, "chosen");
        assert!(parsed.skill_access_chosen.is_empty());
    }

    #[test]
    fn duplicate_names_the_copy_and_truncates_at_sixty() {
        let p = full_pal();
        let copy = p.duplicate("copy1");
        assert_eq!(copy.id, "copy1");
        assert_eq!(copy.name, "Mine (copy)");
        assert_eq!(copy.knowledge, p.knowledge);
        assert_eq!(copy.skills, p.skills);
        let mut long = full_pal();
        long.name = "n".repeat(60);
        let copy = long.duplicate("copy2");
        assert_eq!(copy.name.chars().count(), 60);
        assert!(copy.name.starts_with(&"n".repeat(53)));
        assert!(copy.validate(&HashSet::new()).is_none());
    }
}
