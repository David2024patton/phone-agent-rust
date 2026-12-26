//! The report shapes the shell renders. Every string in
//! a report has already passed the redactor: a report is
//! safe to show on screen and safe to log, by
//! construction.

use serde::Serialize;

/// Where a document stands with trust.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TrustState {
    /// The feature switch is off; nothing was read.
    Disabled,
    /// No document at the workspace root.
    Absent,
    /// A document exists and its fingerprint matches the
    /// stored approval: it is in effect.
    Trusted,
    /// A document exists and was never approved: it is
    /// not in effect until the user approves it.
    Untrusted,
    /// A document exists, an approval is stored, and the
    /// fingerprint no longer matches: the document
    /// changed and asks again before it takes effect.
    Changed,
    /// The document could not be read or parsed; the app
    /// settings stay in effect alone.
    Refused,
}

/// One top level key the document names, with the value
/// each layer holds, all redacted for display.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConfigRow {
    /// The top level key, for example `max_tokens`.
    pub key: String,
    /// The app settings value, redacted, or empty when
    /// the app layer has no such key (a document only
    /// key: the U13 substrate).
    pub app_value: String,
    /// The workspace document value, redacted.
    pub workspace_value: String,
    /// Which layer the effective value comes from: the
    /// app layer label or the workspace layer label from
    /// settings.
    pub effective_source: String,
}

/// The full resolution of one workspace, ready to
/// render.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WorkspaceConfigReport {
    /// The trust state.
    pub state: TrustState,
    /// The document file name found, or empty.
    pub file_name: String,
    /// The full fingerprint of the document text, or
    /// empty when there is no document.
    pub fingerprint: String,
    /// The short fingerprint for display.
    pub fingerprint_short: String,
    /// The stored approved fingerprint, or empty.
    pub approved_fingerprint: String,
    /// The rows for every top level key the document
    /// names, redacted.
    pub rows: Vec<ConfigRow>,
    /// Plain-words warnings (both documents present, and
    /// the like), redacted.
    pub warnings: Vec<String>,
    /// The refusal detail when the state is Refused:
    /// source, line, column, rule. Never document text.
    pub refusal: String,
    /// How many sensitive values the document carries.
    /// A count only; the values never leave the crate.
    pub sensitive_count: usize,
    /// Document keys that are not app settings, carried
    /// verbatim for the U13 tool gating lane. Only
    /// populated when the document is trusted; an
    /// untrusted document exposes nothing.
    #[serde(skip)]
    pub extra: serde_json::Map<String, serde_json::Value>,
    /// The effective settings after layering: the app
    /// settings with the trusted document merged over.
    /// Equals the app settings whenever the document is
    /// absent, untrusted, changed, or refused.
    #[serde(skip)]
    pub effective: pa_config::Settings,
}
