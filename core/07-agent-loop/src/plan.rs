//! Plan steps with proof states, the OpenGhost pattern
//! from HARNESS-PLAN Phase 5 step 5: a step is Proven only
//! when a named check passes; a step the model merely says
//! is done is Claimed, the hollow state, and the record
//! shows which is which.

/// The proof state of one plan step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proof {
    /// Not yet claimed or proven: the open tick.
    Open,
    /// The model says this step is done, but no check has
    /// passed: the hollow tick.
    Claimed,
    /// A named check passed: the filled tick.
    Proven,
}

impl Proof {
    /// The wire word: "open", "claimed", "proven".
    pub fn as_str(&self) -> &'static str {
        match self {
            Proof::Open => "open",
            Proof::Claimed => "claimed",
            Proof::Proven => "proven",
        }
    }

    /// The proof state a wire word names, or `None` when
    /// the word names none. The inverse of `as_str`; the
    /// checkpoint resume path reads proof words back with
    /// it.
    pub fn from_word(word: &str) -> Option<Proof> {
        match word {
            "open" => Some(Proof::Open),
            "claimed" => Some(Proof::Claimed),
            "proven" => Some(Proof::Proven),
            _ => None,
        }
    }
}

/// One step of a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanStep {
    /// What the step says it will do.
    pub title: String,
    /// How much proof stands behind it.
    pub proof: Proof,
}

/// A parsed plan: steps in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// The steps, in order.
    pub steps: Vec<PlanStep>,
}

impl Plan {
    /// Parse plan text into steps. Numbered lines ("1. "),
    /// bulleted lines ("- " or "* "), and plain non-empty
    /// lines each become one step. A leading "Plan:" style
    /// header line is stripped. When nothing parses, the
    /// whole trimmed text is one step.
    pub fn parse(text: &str) -> Plan {
        let mut lines: Vec<&str> = text.lines().collect();
        if let Some(first) = lines.first() {
            if first.trim().to_lowercase().starts_with("plan:") {
                lines.remove(0);
            }
        }
        let mut steps: Vec<PlanStep> = Vec::new();
        for line in lines {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let title = strip_marker(line);
            if title.is_empty() {
                continue;
            }
            steps.push(PlanStep {
                title: title.to_owned(),
                proof: Proof::Open,
            });
        }
        if steps.is_empty() {
            let whole = text.trim();
            if !whole.is_empty() {
                steps.push(PlanStep {
                    title: whole.to_owned(),
                    proof: Proof::Open,
                });
            }
        }
        Plan { steps }
    }

    /// Mark the next Open step Claimed (the hollow state:
    /// accepted on the model's word, no check run). Returns
    /// false when no open step remains.
    pub fn claim_next(&mut self) -> bool {
        match self.steps.iter_mut().find(|s| s.proof == Proof::Open) {
            Some(step) => {
                step.proof = Proof::Claimed;
                true
            }
            None => false,
        }
    }

    /// Prove one step: the ONLY road to Proven, and only
    /// with a check name. An empty check name proves
    /// nothing and changes nothing. Returns whether the
    /// step is now Proven.
    pub fn prove(&mut self, index: usize, check: &str) -> bool {
        if check.trim().is_empty() {
            return false;
        }
        match self.steps.get_mut(index) {
            Some(step) => {
                step.proof = Proof::Proven;
                true
            }
            None => false,
        }
    }

    /// How many steps are Proven (a named check passed).
    pub fn done_count(&self) -> usize {
        self.steps
            .iter()
            .filter(|s| s.proof == Proof::Proven)
            .count()
    }

    /// How many steps the plan has.
    pub fn total(&self) -> usize {
        self.steps.len()
    }

    /// The steps as a JSON array value:
    /// [{"title": ..., "proof": "open"}, ...].
    pub fn steps_json(&self) -> serde_json::Value {
        serde_json::Value::Array(
            self.steps
                .iter()
                .map(|s| {
                    serde_json::json!({
                        "title": s.title,
                        "proof": s.proof.as_str(),
                    })
                })
                .collect(),
        )
    }

    /// Render the plan as JSON: {"steps": [...]}.
    pub fn to_json(&self) -> String {
        serde_json::json!({ "steps": self.steps_json() }).to_string()
    }
}

/// Strip one leading list marker: "1. ", "- ", or "* ".
fn strip_marker(line: &str) -> &str {
    if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return rest.trim();
    }
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        if let Some(rest) = line[digits..].strip_prefix(". ") {
            return rest.trim();
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numbered_bulleted_and_plain_lines() {
        let p = Plan::parse("Plan:\n1. Read the file\n2. Reason about it\n- Report back");
        assert_eq!(p.total(), 3);
        assert_eq!(p.steps[0].title, "Read the file");
        assert_eq!(p.steps[1].title, "Reason about it");
        assert_eq!(p.steps[2].title, "Report back");
        assert!(p.steps.iter().all(|s| s.proof == Proof::Open));

        let p = Plan::parse("* One\n* Two");
        assert_eq!(p.total(), 2);
        let p = Plan::parse("Just do the thing");
        assert_eq!(p.total(), 1);
        assert_eq!(p.steps[0].title, "Just do the thing");
    }

    #[test]
    fn claim_is_hollow_and_only_a_named_check_proves() {
        let mut p = Plan::parse("1. A\n2. B");
        assert!(p.claim_next());
        assert_eq!(p.steps[0].proof, Proof::Claimed);
        assert_eq!(p.done_count(), 0);
        // No check name, no proof.
        assert!(!p.prove(0, ""));
        assert_eq!(p.steps[0].proof, Proof::Claimed);
        assert!(p.prove(0, "file_read_back"));
        assert_eq!(p.steps[0].proof, Proof::Proven);
        assert_eq!(p.done_count(), 1);
        assert!(!p.prove(9, "anything"));
    }

    #[test]
    fn to_json_carries_titles_and_proof_words() {
        let mut p = Plan::parse("1. A");
        p.claim_next();
        let v: serde_json::Value = serde_json::from_str(&p.to_json()).unwrap();
        assert_eq!(v["steps"][0]["title"], "A");
        assert_eq!(v["steps"][0]["proof"], "claimed");
    }
}
