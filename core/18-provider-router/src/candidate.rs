//! One door the router may try this turn, as the shell
//! describes it in candidate JSON.

use serde::Deserialize;

/// One candidate door for a turn.
///
/// `key` is the shell's stable key for this saved provider
/// (its own bookkeeping); the router switches and backs off
/// by `provider_id`, and orders and logs by model and
/// provider name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// The shell's key for this saved provider.
    pub key: String,
    /// Provider this candidate belongs to. Quota exhaustion
    /// and backoff act on the whole provider, not one model.
    pub provider_id: String,
    /// Preset this provider was created from, or "".
    pub preset_id: String,
    /// Display name of the provider, for the trail.
    pub provider_name: String,
    /// Model to ask this door for.
    pub model_id: String,
    /// Context window of the model in tokens; 0 means
    /// unknown, and an unknown window never disqualifies.
    pub window_tokens: u64,
}

/// The wire shape of one candidate, camelCase keys.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CandidateWire {
    key: String,
    provider_id: String,
    preset_id: String,
    provider_name: String,
    model_id: String,
    window_tokens: u64,
}

impl From<CandidateWire> for Candidate {
    fn from(w: CandidateWire) -> Self {
        Self {
            key: w.key,
            provider_id: w.provider_id,
            preset_id: w.preset_id,
            provider_name: w.provider_name,
            model_id: w.model_id,
            window_tokens: w.window_tokens,
        }
    }
}

/// Parse the candidate list the shell hands `begin`.
///
/// Returns `None` when the JSON cannot be read at all, so
/// the caller can say so in the trail and start from an
/// empty shelf instead of guessing.
pub fn parse_candidates(json: &str) -> Option<Vec<Candidate>> {
    let wires: Vec<CandidateWire> = serde_json::from_str(json).ok()?;
    Some(wires.into_iter().map(Candidate::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_shells_candidate_shape() {
        let list = parse_candidates(
            r#"[{"key":"k1","providerId":"p1","presetId":"kilo","providerName":"Kilo (free)","modelId":"kilo-auto/free","windowTokens":256000}]"#,
        )
        .expect("valid JSON parses");
        assert_eq!(list.len(), 1);
        let c = &list[0];
        assert_eq!(c.key, "k1");
        assert_eq!(c.provider_id, "p1");
        assert_eq!(c.preset_id, "kilo");
        assert_eq!(c.provider_name, "Kilo (free)");
        assert_eq!(c.model_id, "kilo-auto/free");
        assert_eq!(c.window_tokens, 256_000);
    }

    #[test]
    fn missing_fields_default_and_bad_json_is_none() {
        let list = parse_candidates(r#"[{"providerId":"p1"}]"#).expect("partial parses");
        assert_eq!(list[0].window_tokens, 0);
        assert_eq!(list[0].model_id, "");
        assert!(parse_candidates("not json").is_none());
        assert!(parse_candidates("{}").is_none());
    }
}
