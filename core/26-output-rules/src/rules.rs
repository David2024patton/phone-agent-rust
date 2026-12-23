//! The output rule switches, as plain values.
//!
//! The values themselves live in pa-config
//! (core/01-config) as the named settings
//! `output_rules_enabled` and `output_rule_no_em_dash`;
//! this struct is only the typed bundle the filter takes,
//! so the crate stays free of any config dependency. The
//! next rule lands here as one more named switch beside
//! these two, with its transform in the filter.

/// The output rule switches for one filter pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputRules {
    /// Master switch: when false, no output rule runs
    /// and the text comes back byte for byte as written.
    /// Mirrors the pa-config setting
    /// `output_rules_enabled` (default on).
    pub output_rules_enabled: bool,
    /// Rule one, the dash rule: when false (and the
    /// master switch on), em dashes and double hyphens
    /// in prose are left as written. Mirrors the
    /// pa-config setting `output_rule_no_em_dash`
    /// (default on).
    pub output_rule_no_em_dash: bool,
}

impl OutputRules {
    /// True when the dash rule should run on a pass:
    /// the master switch and the rule switch both on.
    pub fn no_em_dash_active(&self) -> bool {
        self.output_rules_enabled && self.output_rule_no_em_dash
    }
}

impl Default for OutputRules {
    /// Both switches on, matching the pa-config defaults.
    fn default() -> Self {
        Self {
            output_rules_enabled: true,
            output_rule_no_em_dash: true,
        }
    }
}
