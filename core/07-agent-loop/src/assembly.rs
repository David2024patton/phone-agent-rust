//! Context assembly under the budget, per the Context
//! Budget section of docs/HARNESS-PLAN.md: every part has
//! a cap from the brain class's row in the settings, the
//! caps sit under a combined ceiling, overruns are named
//! refusals (never silent truncations), and when the
//! standing load plus the reserves does not fit the
//! window, parts shed in the plan's named order:
//! perception shrinks first, then memory recall, then
//! playbook, then the tool family narrows.

use pa_config::Settings;

use crate::estimate::estimate_tokens;

/// Everything one assembly is asked to load.
#[derive(Debug, Clone, Default)]
pub struct AssemblyInput {
    /// Brain class name: "local", "free", or "cloud".
    pub brain_class: String,
    /// The brain's window, in tokens.
    pub window_tokens: u64,
    /// The identity text (its estimate is what is charged).
    pub identity: String,
    /// The environment line text.
    pub environment: String,
    /// The skills index text.
    pub skills_index: String,
    /// Tool families in load order: (name, schema tokens).
    pub tool_families: Vec<(String, u64)>,
    /// Memory recall tokens on offer.
    pub memory_recall_tokens: u64,
    /// The memory ids on offer for recall. They ride the
    /// report only when some recall actually loads; ids
    /// are logged, never memory text.
    pub memory_ids: Vec<u64>,
    /// Playbook tokens on offer.
    pub playbook_tokens: u64,
    /// The playbook names on offer. They ride the
    /// report only when some playbook actually loads;
    /// names are logged, never playbook text.
    pub playbook_names: Vec<String>,
    /// Perception tokens on offer.
    pub perception_tokens: u64,
    /// Conversation tokens already spent, for the report.
    pub conversation_tokens: u64,
}

/// One part of the assembled context: what was asked, what
/// loaded, and the cap it loaded under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartReport {
    /// Part name: "identity", "environment", "skills_index",
    /// a tool family name, "memory_recall", "playbook", or
    /// "perception".
    pub name: String,
    /// Tokens the part asked for.
    pub requested: u64,
    /// Tokens actually loaded, after caps and shedding.
    pub loaded: u64,
    /// The cap the part loads under.
    pub cap: u64,
}

/// The concrete part type the spec names.
pub type Part = PartReport;

/// The assembly's report: the meter the chat shows and the
/// diagnostics read.
#[derive(Debug, Clone, PartialEq)]
pub struct AssemblyReport {
    /// The brain's window, in tokens.
    pub window_tokens: u64,
    /// Every part, in load order.
    pub parts: Vec<PartReport>,
    /// Sum of the loaded parts.
    pub standing_total: u64,
    /// Conversation tokens at assembly time.
    pub conversation_tokens: u64,
    /// Room left for the conversation: window minus the
    /// standing total minus the answer reserve, floored
    /// at 0.
    pub conversation_budget: u64,
    /// One plain-words line per shed, in shed order.
    pub shed: Vec<String>,
    /// One plain-words line per refusal: over-cap parts and
    /// a floor that does not fit.
    pub refusals: Vec<String>,
    /// False when the assembly refused (unknown brain class
    /// or a floor that does not fit the window).
    pub ok: bool,
    /// The memory ids offered, except emptied when the
    /// memory_recall part ends up loaded at 0 tokens:
    /// shed away or capped out means not loaded, so the
    /// record does not claim those ids rode along.
    pub memory_ids: Vec<u64>,
    /// The playbook names offered, except emptied when
    /// the playbook part ends up loaded at 0 tokens:
    /// shed away or capped out means not loaded, so the
    /// record does not claim those names rode along.
    pub playbook_names: Vec<String>,
}

impl AssemblyReport {
    /// Render the report as JSON.
    pub fn to_json(&self) -> String {
        let parts: Vec<serde_json::Value> = self
            .parts
            .iter()
            .map(|p| {
                if p.name == "playbook" {
                    serde_json::json!({
                        "name": p.name,
                        "requested": p.requested,
                        "loaded": p.loaded,
                        "cap": p.cap,
                        "skills": self.playbook_names,
                    })
                } else if p.name == "memory_recall" {
                    serde_json::json!({
                        "name": p.name,
                        "requested": p.requested,
                        "loaded": p.loaded,
                        "cap": p.cap,
                        "memory_ids": self.memory_ids,
                    })
                } else {
                    serde_json::json!({
                        "name": p.name,
                        "requested": p.requested,
                        "loaded": p.loaded,
                        "cap": p.cap,
                    })
                }
            })
            .collect();
        serde_json::json!({
            "window_tokens": self.window_tokens,
            "parts": parts,
            "standing_total": self.standing_total,
            "conversation_tokens": self.conversation_tokens,
            "conversation_budget": self.conversation_budget,
            "shed": self.shed,
            "refusals": self.refusals,
            "ok": self.ok,
        })
        .to_string()
    }
}

/// Load one capped text part: it loads at the smaller of
/// its estimate and its cap, and an over-cap ask is a
/// named refusal, never a silent truncation.
fn capped_text(
    name: &str,
    text: &str,
    cap: u64,
    parts: &mut Vec<PartReport>,
    refusals: &mut Vec<String>,
) -> u64 {
    let requested = estimate_tokens(text);
    let loaded = requested.min(cap);
    if requested > cap {
        refusals.push(format!(
            "{name} asked for {requested} tokens but its cap is {cap}; it loaded at the cap and the overrun of {} tokens was refused, not silently truncated",
            requested - cap
        ));
    }
    parts.push(PartReport {
        name: name.to_owned(),
        requested,
        loaded,
        cap,
    });
    loaded
}

fn part_mut<'a>(parts: &'a mut [PartReport], name: &str) -> Option<&'a mut PartReport> {
    parts.iter_mut().find(|p| p.name == name)
}

/// Assemble the context for one run under the caps for
/// the input's brain class.
pub fn assemble(input: &AssemblyInput, settings: &Settings) -> AssemblyReport {
    let mut parts: Vec<PartReport> = Vec::new();
    let mut shed: Vec<String> = Vec::new();
    let mut refusals: Vec<String> = Vec::new();

    let Some(caps) = settings.context_caps_for(&input.brain_class) else {
        refusals.push(format!(
            "no context caps are named for brain class '{}'; the assembly refuses rather than guessing caps",
            input.brain_class
        ));
        return AssemblyReport {
            window_tokens: input.window_tokens,
            parts,
            standing_total: 0,
            conversation_tokens: input.conversation_tokens,
            conversation_budget: 0,
            shed,
            refusals,
            ok: false,
            memory_ids: Vec::new(),
            playbook_names: Vec::new(),
        };
    };

    let identity_loaded = capped_text(
        "identity",
        &input.identity,
        caps.identity,
        &mut parts,
        &mut refusals,
    );
    let environment_loaded = capped_text(
        "environment",
        &input.environment,
        caps.environment,
        &mut parts,
        &mut refusals,
    );
    let skills_loaded = capped_text(
        "skills_index",
        &input.skills_index,
        caps.skills_index,
        &mut parts,
        &mut refusals,
    );

    // Tool families load in order until the family ceiling.
    let mut tool_remaining = caps.tool_family;
    let mut tool_loaded_total: u64 = 0;
    for (name, tokens) in &input.tool_families {
        let loaded = (*tokens).min(tool_remaining);
        tool_remaining -= loaded;
        tool_loaded_total += loaded;
        parts.push(PartReport {
            name: name.clone(),
            requested: *tokens,
            loaded,
            cap: caps.tool_family,
        });
    }

    let memory_loaded = input.memory_recall_tokens.min(caps.memory_recall);
    parts.push(PartReport {
        name: "memory_recall".to_owned(),
        requested: input.memory_recall_tokens,
        loaded: memory_loaded,
        cap: caps.memory_recall,
    });
    let playbook_loaded = input.playbook_tokens.min(caps.playbook);
    parts.push(PartReport {
        name: "playbook".to_owned(),
        requested: input.playbook_tokens,
        loaded: playbook_loaded,
        cap: caps.playbook,
    });
    let perception_loaded = input.perception_tokens.min(caps.perception);
    parts.push(PartReport {
        name: "perception".to_owned(),
        requested: input.perception_tokens,
        loaded: perception_loaded,
        cap: caps.perception,
    });

    let reserves = caps.reserve_conversation + caps.reserve_answer;
    let mut standing_total = identity_loaded
        + environment_loaded
        + skills_loaded
        + tool_loaded_total
        + memory_loaded
        + playbook_loaded
        + perception_loaded;

    // Combined ceiling: standing load plus reserves must
    // fit the window. Shed in the plan's named order.
    let mut over = (standing_total + reserves).saturating_sub(input.window_tokens);
    if over > 0 {
        // 1. Perception shrinks first.
        if let Some(p) = part_mut(&mut parts, "perception") {
            let cut = p.loaded.min(over);
            if cut > 0 {
                let from = p.loaded;
                p.loaded -= cut;
                standing_total -= cut;
                over -= cut;
                shed.push(format!(
                    "perception shed {cut} tokens (from {from} to {}) so the standing load fits the window",
                    p.loaded
                ));
            }
        }
    }
    if over > 0 {
        // 2. Memory recall shrinks next.
        if let Some(p) = part_mut(&mut parts, "memory_recall") {
            let cut = p.loaded.min(over);
            if cut > 0 {
                let from = p.loaded;
                p.loaded -= cut;
                standing_total -= cut;
                over -= cut;
                shed.push(format!(
                    "memory recall shed {cut} tokens (from {from} to {}) so the standing load fits the window",
                    p.loaded
                ));
            }
        }
    }
    if over > 0 {
        // 3. Playbook shrinks next.
        if let Some(p) = part_mut(&mut parts, "playbook") {
            let cut = p.loaded.min(over);
            if cut > 0 {
                let from = p.loaded;
                p.loaded -= cut;
                standing_total -= cut;
                over -= cut;
                shed.push(format!(
                    "playbook shed {cut} tokens (from {from} to {}) so the standing load fits the window",
                    p.loaded
                ));
            }
        }
    }
    if over > 0 {
        // 4. The tool family narrows last, from the last
        // loaded family backwards.
        let mut cut_total: u64 = 0;
        for p in parts.iter_mut().rev() {
            if over == 0 {
                break;
            }
            if p.name == "identity"
                || p.name == "environment"
                || p.name == "skills_index"
                || p.name == "memory_recall"
                || p.name == "playbook"
                || p.name == "perception"
            {
                continue;
            }
            let cut = p.loaded.min(over);
            if cut > 0 {
                p.loaded -= cut;
                standing_total -= cut;
                over -= cut;
                cut_total += cut;
            }
        }
        if cut_total > 0 {
            shed.push(format!(
                "the tool family narrowed by {cut_total} tokens so the standing load fits the window"
            ));
        }
    }

    let floor = identity_loaded + environment_loaded + skills_loaded + reserves;
    let mut ok = true;
    if floor > input.window_tokens {
        ok = false;
        refusals.push(format!(
            "even after shedding, the floor does not fit: identity, environment, and skills index at their loaded sizes ({}) plus the conversation and answer reserves ({reserves}) come to {floor} tokens, over the window of {} tokens",
            identity_loaded + environment_loaded + skills_loaded,
            input.window_tokens
        ));
    }

    let conversation_budget = input
        .window_tokens
        .saturating_sub(standing_total)
        .saturating_sub(caps.reserve_answer);

    // The ids ride the record only when recall actually
    // loaded: a part shed or capped to 0 loaded tokens
    // means those memories were not in the context.
    let memory_loaded_final = parts
        .iter()
        .find(|p| p.name == "memory_recall")
        .map(|p| p.loaded)
        .unwrap_or(0);
    let memory_ids = if memory_loaded_final == 0 {
        Vec::new()
    } else {
        input.memory_ids.clone()
    };

    // The names ride the record only when a playbook
    // actually loaded, on the same rule as memory_ids.
    let playbook_loaded_final = parts
        .iter()
        .find(|p| p.name == "playbook")
        .map(|p| p.loaded)
        .unwrap_or(0);
    let playbook_names = if playbook_loaded_final == 0 {
        Vec::new()
    } else {
        input.playbook_names.clone()
    };

    AssemblyReport {
        window_tokens: input.window_tokens,
        parts,
        standing_total,
        conversation_tokens: input.conversation_tokens,
        conversation_budget,
        shed,
        refusals,
        ok,
        memory_ids,
        playbook_names,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pa_config::ContextCaps;

    fn settings_with_local(caps: ContextCaps) -> Settings {
        Settings {
            context_caps: vec![("local".to_owned(), caps)],
            ..Default::default()
        }
    }

    fn plan_local_caps() -> ContextCaps {
        // The HARNESS-PLAN local row: identity 400,
        // environment 75, skills 150, tool family 1200,
        // memory 250, perception 300.
        ContextCaps {
            identity: 400,
            environment: 75,
            skills_index: 150,
            tool_family: 1200,
            memory_recall: 250,
            playbook: 1000,
            perception: 300,
            reserve_conversation: 512,
            reserve_answer: 256,
        }
    }

    fn text_of_tokens(tokens: u64) -> String {
        // estimate_tokens counts chars / 4 rounding up, so
        // 4 * tokens characters estimate to exactly tokens.
        "x".repeat((tokens * 4) as usize)
    }

    #[test]
    fn chat_mode_standing_total_is_625_on_local_caps() {
        // The plan's gate figure: identity 400 + environment
        // 75 + skills index 150, no tool families in chat
        // mode, totals 625 before the first word.
        let settings = settings_with_local(plan_local_caps());
        let input = AssemblyInput {
            brain_class: "local".to_owned(),
            window_tokens: 2048,
            identity: text_of_tokens(400),
            environment: text_of_tokens(75),
            skills_index: text_of_tokens(150),
            tool_families: vec![],
            memory_recall_tokens: 0,
            memory_ids: vec![],
            playbook_tokens: 0,
            playbook_names: vec![],
            perception_tokens: 0,
            conversation_tokens: 0,
        };
        let report = assemble(&input, &settings);
        assert!(report.ok, "{:?}", report.refusals);
        assert_eq!(report.standing_total, 625);
        assert_eq!(report.conversation_budget, 2048 - 625 - 256);
    }

    #[test]
    fn maxed_agent_load_sheds_in_the_named_order() {
        let mut caps = plan_local_caps();
        caps.reserve_conversation = 200;
        caps.reserve_answer = 200;
        let settings = settings_with_local(caps);
        let input = AssemblyInput {
            brain_class: "local".to_owned(),
            window_tokens: 2048,
            identity: text_of_tokens(400),
            environment: text_of_tokens(75),
            skills_index: text_of_tokens(150),
            tool_families: vec![("files".to_owned(), 5000)],
            memory_recall_tokens: 250,
            memory_ids: vec![7, 9],
            playbook_tokens: 0,
            playbook_names: vec![],
            perception_tokens: 300,
            conversation_tokens: 0,
        };
        let report = assemble(&input, &settings);
        assert!(report.ok, "{:?}", report.refusals);
        // Standing before shedding: 625 + 1200 + 250 + 300
        // = 2375, plus 400 of reserves is 2775, over the
        // 2048 window by 727: perception gives 300, memory
        // gives 250, the tool family narrows by 177.
        assert_eq!(report.shed.len(), 3, "{:?}", report.shed);
        assert!(
            report.shed[0].starts_with("perception shed 300"),
            "{:?}",
            report.shed
        );
        assert!(
            report.shed[1].starts_with("memory recall shed 250"),
            "{:?}",
            report.shed
        );
        assert!(
            report.shed[2].contains("tool family narrowed by 177"),
            "{:?}",
            report.shed
        );
        assert_eq!(report.standing_total, 2048 - 400);
        let files = report.parts.iter().find(|p| p.name == "files").unwrap();
        assert_eq!(files.loaded, 1200 - 177);
        let v: serde_json::Value = serde_json::from_str(&report.to_json()).unwrap();
        assert_eq!(v["standing_total"], 1648);
        assert_eq!(v["ok"], true);
    }

    #[test]
    fn unknown_brain_class_refuses() {
        let settings = settings_with_local(plan_local_caps());
        let input = AssemblyInput {
            brain_class: "mystery".to_owned(),
            window_tokens: 4096,
            ..Default::default()
        };
        let report = assemble(&input, &settings);
        assert!(!report.ok);
        assert_eq!(report.refusals.len(), 1);
        assert!(report.refusals[0].contains("mystery"));
        assert!(report.refusals[0].contains("refuses"));
    }

    #[test]
    fn over_cap_part_is_a_named_refusal_not_a_truncation() {
        let settings = settings_with_local(plan_local_caps());
        let input = AssemblyInput {
            brain_class: "local".to_owned(),
            window_tokens: 8192,
            identity: text_of_tokens(500),
            environment: text_of_tokens(10),
            skills_index: text_of_tokens(10),
            tool_families: vec![],
            memory_recall_tokens: 0,
            memory_ids: vec![],
            playbook_tokens: 0,
            playbook_names: vec![],
            perception_tokens: 0,
            conversation_tokens: 0,
        };
        let report = assemble(&input, &settings);
        assert!(report.ok);
        let identity = &report.parts[0];
        assert_eq!(identity.requested, 500);
        assert_eq!(identity.loaded, 400);
        assert_eq!(report.refusals.len(), 1);
        assert!(report.refusals[0].contains("identity"));
        assert!(report.refusals[0].contains("not silently truncated"));
    }

    #[test]
    fn memory_ids_ride_only_when_recall_loads() {
        let settings = settings_with_local(plan_local_caps());
        // Recall loads: the ids ride the report and the
        // memory_recall part's JSON.
        let input = AssemblyInput {
            brain_class: "local".to_owned(),
            window_tokens: 8192,
            identity: text_of_tokens(10),
            environment: text_of_tokens(10),
            skills_index: text_of_tokens(10),
            tool_families: vec![],
            memory_recall_tokens: 100,
            memory_ids: vec![4, 8],
            playbook_tokens: 0,
            playbook_names: vec![],
            perception_tokens: 0,
            conversation_tokens: 0,
        };
        let report = assemble(&input, &settings);
        assert!(report.ok);
        assert_eq!(report.memory_ids, vec![4, 8]);
        let v: serde_json::Value = serde_json::from_str(&report.to_json()).unwrap();
        let part = v["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "memory_recall")
            .unwrap();
        assert_eq!(part["memory_ids"], serde_json::json!([4, 8]));
        // No recall on offer: the part loads at 0 and the
        // ids are emptied, even when some were offered.
        let input = AssemblyInput {
            memory_recall_tokens: 0,
            ..input.clone()
        };
        let report = assemble(&input, &settings);
        assert!(report.memory_ids.is_empty());
        let v: serde_json::Value = serde_json::from_str(&report.to_json()).unwrap();
        let part = v["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "memory_recall")
            .unwrap();
        assert_eq!(part["memory_ids"], serde_json::json!([]));
    }

    #[test]
    fn memory_ids_empty_when_recall_is_shed_away() {
        // The maxed load sheds memory recall to 0, so its
        // offered ids must not ride the report.
        let mut caps = plan_local_caps();
        caps.reserve_conversation = 200;
        caps.reserve_answer = 200;
        let settings = settings_with_local(caps);
        let input = AssemblyInput {
            brain_class: "local".to_owned(),
            window_tokens: 2048,
            identity: text_of_tokens(400),
            environment: text_of_tokens(75),
            skills_index: text_of_tokens(150),
            tool_families: vec![("files".to_owned(), 5000)],
            memory_recall_tokens: 250,
            memory_ids: vec![7, 9],
            playbook_tokens: 0,
            playbook_names: vec![],
            perception_tokens: 300,
            conversation_tokens: 0,
        };
        let report = assemble(&input, &settings);
        let part = report
            .parts
            .iter()
            .find(|p| p.name == "memory_recall")
            .unwrap();
        assert_eq!(part.loaded, 0);
        assert!(report.memory_ids.is_empty());
    }

    #[test]
    fn playbook_part_caps_at_caps_playbook_and_names_ride() {
        let settings = settings_with_local(plan_local_caps());
        let input = AssemblyInput {
            brain_class: "local".to_owned(),
            window_tokens: 8192,
            identity: text_of_tokens(10),
            environment: text_of_tokens(10),
            skills_index: text_of_tokens(10),
            tool_families: vec![],
            memory_recall_tokens: 0,
            memory_ids: vec![],
            playbook_tokens: 5000,
            playbook_names: vec!["morning routine".to_owned(), "gate check".to_owned()],
            perception_tokens: 0,
            conversation_tokens: 0,
        };
        let report = assemble(&input, &settings);
        assert!(report.ok, "{:?}", report.refusals);
        let part = report.parts.iter().find(|p| p.name == "playbook").unwrap();
        assert_eq!(part.requested, 5000);
        assert_eq!(part.loaded, 1000);
        assert_eq!(part.cap, 1000);
        // The names ride the report and the playbook
        // part's JSON under "skills".
        assert_eq!(
            report.playbook_names,
            vec!["morning routine".to_owned(), "gate check".to_owned()]
        );
        let v: serde_json::Value = serde_json::from_str(&report.to_json()).unwrap();
        let part = v["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "playbook")
            .unwrap();
        assert_eq!(
            part["skills"],
            serde_json::json!(["morning routine", "gate check"])
        );
    }

    #[test]
    fn playbook_names_vanish_when_playbook_is_shed_to_zero() {
        // Reserves are 100 + 100; the floor is the 30
        // tokens of identity, environment, and skills
        // index plus 200 of reserves, exactly the 230
        // window. Standing before shedding is 430, plus
        // 200 of reserves is 630, over the window by
        // 400: perception gives 100, memory recall gives
        // 100, and playbook gives 200, in that order.
        let mut caps = plan_local_caps();
        caps.reserve_conversation = 100;
        caps.reserve_answer = 100;
        let settings = settings_with_local(caps);
        let input = AssemblyInput {
            brain_class: "local".to_owned(),
            window_tokens: 230,
            identity: text_of_tokens(10),
            environment: text_of_tokens(10),
            skills_index: text_of_tokens(10),
            tool_families: vec![],
            memory_recall_tokens: 100,
            memory_ids: vec![],
            playbook_tokens: 200,
            playbook_names: vec!["morning routine".to_owned()],
            perception_tokens: 100,
            conversation_tokens: 0,
        };
        let report = assemble(&input, &settings);
        assert!(report.ok, "{:?}", report.refusals);
        let part = report.parts.iter().find(|p| p.name == "playbook").unwrap();
        assert_eq!(part.loaded, 0);
        assert!(report.playbook_names.is_empty());
        assert!(
            report
                .shed
                .iter()
                .any(|line| line.starts_with("playbook shed 200 tokens (from 200 to 0)")),
            "{:?}",
            report.shed
        );
        let v: serde_json::Value = serde_json::from_str(&report.to_json()).unwrap();
        let part = v["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "playbook")
            .unwrap();
        assert_eq!(part["skills"], serde_json::json!([]));
    }

    #[test]
    fn floor_over_the_window_refuses() {
        let settings = settings_with_local(plan_local_caps());
        let input = AssemblyInput {
            brain_class: "local".to_owned(),
            window_tokens: 1000,
            identity: text_of_tokens(400),
            environment: text_of_tokens(75),
            skills_index: text_of_tokens(150),
            tool_families: vec![],
            memory_recall_tokens: 0,
            memory_ids: vec![],
            playbook_tokens: 0,
            playbook_names: vec![],
            perception_tokens: 0,
            conversation_tokens: 0,
        };
        // Floor is 625 + 512 + 256 = 1393, over a 1000 window.
        let report = assemble(&input, &settings);
        assert!(!report.ok);
        assert!(report
            .refusals
            .iter()
            .any(|r| r.contains("floor does not fit")));
    }
}
