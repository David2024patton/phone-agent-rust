//! The placement seam for the handoff decision.
//!
//! Placement settings proper (which jobs may offload, by
//! size, by Pal, by hand) are Phase 14 step 4, release
//! 0.36.120. This release reads placement through the narrow
//! [`PlacementPolicy`] trait, and ships one implementation,
//! [`NamedDefaultPlacement`], built from the named settings
//! that already stand: the `handoff_*` caps and the standing
//! `never_offload_classes` list from core/01-config. When
//! 0.36.120 lands its settings, it supplies its own
//! implementation of this trait and the decision function
//! does not change.
//!
//! The never-offload principle binds here even before step 4:
//! a placement refusal is evaluated against request metadata
//! only (classes, app packages, counts, and sizes), never
//! against payload contents, matching the Phase 14 gate.

use pa_approvals::floor;
use pa_config::Settings;

use crate::decide::RequestMeta;

/// Why a placement check refused, as a stable reason name for
/// diagnostics and telemetry. Names only, never payload data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementRefusal {
    /// A data class on the never-offload list is in the job.
    NeverOffloadClass,
    /// A BLOCKED floor package is among the job's apps.
    BlockedFloorPackage,
    /// The context package would exceed the byte cap.
    ContextTooLarge,
    /// The context package would exceed the message cap.
    TooManyMessages,
}

impl PlacementRefusal {
    /// The stable reason name carried in diag and telemetry.
    pub fn reason_name(self) -> &'static str {
        match self {
            PlacementRefusal::NeverOffloadClass => "never_offload_class",
            PlacementRefusal::BlockedFloorPackage => "blocked_floor_package",
            PlacementRefusal::ContextTooLarge => "context_too_large",
            PlacementRefusal::TooManyMessages => "too_many_messages",
        }
    }
}

/// The placement verdict for one handoff candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementVerdict {
    /// This job may move to the server.
    Allow,
    /// This job must stay on the phone.
    Refuse(PlacementRefusal),
}

/// The placement seam: one question, answered from metadata.
pub trait PlacementPolicy {
    /// May this job, described by `meta` alone, move to the
    /// user's server?
    fn allows(&self, meta: &RequestMeta) -> PlacementVerdict;
}

/// The named default placement policy, standing in until
/// 0.36.120 supplies the placement settings. Every value it
/// reads is a named setting in core/01-config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedDefaultPlacement {
    /// The standing never-offload class list.
    pub never_offload_classes: Vec<String>,
    /// The context package byte cap.
    pub context_max_bytes: u64,
    /// The context package message cap.
    pub context_max_messages: u32,
}

impl NamedDefaultPlacement {
    /// Build the default policy from the app settings, the
    /// one place the setting names are read.
    pub fn from_settings(s: &Settings) -> NamedDefaultPlacement {
        NamedDefaultPlacement {
            never_offload_classes: s.never_offload_classes.clone(),
            context_max_bytes: s.handoff_context_max_bytes,
            context_max_messages: s.handoff_context_max_messages,
        }
    }
}

impl PlacementPolicy for NamedDefaultPlacement {
    fn allows(&self, meta: &RequestMeta) -> PlacementVerdict {
        if meta
            .classes
            .iter()
            .any(|c| self.never_offload_classes.iter().any(|n| n == c))
        {
            return PlacementVerdict::Refuse(PlacementRefusal::NeverOffloadClass);
        }
        if meta.app_packages.iter().any(|p| floor::is_floor(p)) {
            return PlacementVerdict::Refuse(PlacementRefusal::BlockedFloorPackage);
        }
        if meta.context_bytes > self.context_max_bytes {
            return PlacementVerdict::Refuse(PlacementRefusal::ContextTooLarge);
        }
        if meta.message_count > self.context_max_messages {
            return PlacementVerdict::Refuse(PlacementRefusal::TooManyMessages);
        }
        PlacementVerdict::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> RequestMeta {
        RequestMeta {
            classes: vec!["coding".to_owned()],
            app_packages: vec![],
            context_bytes: 100,
            message_count: 3,
        }
    }

    fn policy() -> NamedDefaultPlacement {
        NamedDefaultPlacement {
            never_offload_classes: vec!["private".to_owned()],
            context_max_bytes: 1_000,
            context_max_messages: 10,
        }
    }

    #[test]
    fn plain_job_is_allowed() {
        assert_eq!(policy().allows(&meta()), PlacementVerdict::Allow);
    }

    #[test]
    fn never_offload_class_refuses() {
        let mut m = meta();
        m.classes.push("private".to_owned());
        assert_eq!(
            policy().allows(&m),
            PlacementVerdict::Refuse(PlacementRefusal::NeverOffloadClass)
        );
    }

    #[test]
    fn blocked_floor_package_refuses() {
        let mut m = meta();
        m.app_packages
            .push(pa_approvals::floor::FLOOR_PACKAGES[0].to_owned());
        assert_eq!(
            policy().allows(&m),
            PlacementVerdict::Refuse(PlacementRefusal::BlockedFloorPackage)
        );
    }

    #[test]
    fn size_caps_refuse() {
        let mut m = meta();
        m.context_bytes = 1_001;
        assert_eq!(
            policy().allows(&m),
            PlacementVerdict::Refuse(PlacementRefusal::ContextTooLarge)
        );
        let mut m = meta();
        m.message_count = 11;
        assert_eq!(
            policy().allows(&m),
            PlacementVerdict::Refuse(PlacementRefusal::TooManyMessages)
        );
    }
}
