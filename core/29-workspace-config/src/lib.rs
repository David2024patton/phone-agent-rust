//! Module 29-workspace-config: per-workspace config
//! documents (NG33), a port of the original AndroidHarness
//! config layer (HarnessConfig, ConfigDocument,
//! HarnessConfigRepository, SecretRedactor).
//!
//! A workspace may carry a harness.json or harness.jsonc
//! document at its root. The document layers over the app
//! settings: values it names win, values it leaves out
//! keep the app value. A document only takes effect after
//! the user approves its trust fingerprint; a changed
//! document asks again before it applies. Secret-shaped
//! values never render raw: the report this crate builds
//! is redacted before it leaves the crate, and the
//! diagnostics callback only ever receives event names
//! and counts, never values.
//!
//! Every bound and label comes from pa-config settings
//! (`workspace_config_*` in core/01-config); nothing here
//! is hard coded. The substrate for per-workspace tool
//! gating (U13) is the `extra` map on the report: document
//! keys that are not app settings (for example a `tools`
//! object) are carried through verbatim for a later lane
//! to gate on, once the document is trusted.

pub mod document;
pub mod fingerprint;
pub mod gating;
pub mod layer;
pub mod merge;
pub mod redact;
pub mod report;
pub mod trust;

#[cfg(test)]
mod tests;

pub use gating::{RouteDecision, ToolGate};
pub use layer::{approve, resolve};
pub use report::{ConfigRow, TrustState, WorkspaceConfigReport};
pub use trust::TrustStore;

/// Telemetry event name: a workspace document was found
/// and parsed. Carries counts only, never values.
pub const EVENT_DOCUMENT_FOUND: &str = "workspace_config_found";
/// Telemetry event name: a document is waiting on a trust
/// decision (first sight or changed fingerprint).
pub const EVENT_TRUST_PROMPT: &str = "workspace_config_trust_prompt";
/// Telemetry event name: the user approved a fingerprint.
pub const EVENT_TRUST_APPROVED: &str = "workspace_config_trust_approved";
/// Telemetry event name: a trusted document was layered
/// over the app settings.
pub const EVENT_DOCUMENT_APPLIED: &str = "workspace_config_applied";
/// Telemetry event name: a document failed to parse; the
/// app settings stay in effect alone.
pub const EVENT_DOCUMENT_REFUSED: &str = "workspace_config_refused";
/// Telemetry event name (U13): a trusted document's tool
/// gate was applied to a run. Carries counts only.
pub const EVENT_GATING_APPLIED: &str = "workspace_gating_applied";
/// Telemetry event name (U13): a tool gate refused a call
/// at route time. Carries the family id only, never args.
pub const EVENT_GATING_REFUSED: &str = "workspace_gating_refused";
