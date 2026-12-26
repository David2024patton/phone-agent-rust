//! Transport choice inside the one privilege module.
//! There is one control stack; it picks a transport per
//! call. Alpha83's own server is first. The external
//! fallback is second, and only inside this choice: it
//! is never a second stack beside this one.

use crate::level::LevelReport;

/// A transport the one privilege module can dispatch on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PrivilegeTransport {
    /// Alpha83's own privileged server.
    OwnServer,
    /// The external fallback transport, reached through
    /// the existing guarded shim in the shell.
    ExternalFallback,
    /// No transport can run this call right now.
    None,
}

impl PrivilegeTransport {
    /// The stable word for diag and settings.
    pub fn word(self) -> &'static str {
        match self {
            PrivilegeTransport::OwnServer => "OWN_SERVER",
            PrivilegeTransport::ExternalFallback => "SHIZUKU_FALLBACK",
            PrivilegeTransport::None => "NONE",
        }
    }
}

/// Plain facts the choice steps on, measured by the
/// shell at call time.
#[derive(Debug, Clone, PartialEq)]
pub struct TransportFacts {
    /// The measured report from Alpha83's own server.
    pub own: LevelReport,
    /// Whether the own server's permission check passed.
    pub own_permission_granted: bool,
    /// Whether the external fallback is installed,
    /// running, and already permission granted.
    pub fallback_ready: bool,
}

/// Chooses the transport for one call.
///
/// `pick` is the named privilege_transport setting:
/// AUTO tries the own server first, then the fallback.
/// OWN_SERVER never falls back. SHIZUKU_FALLBACK goes
/// straight to the fallback. An unknown pick reads as
/// AUTO, matching the settings fallback rule elsewhere.
pub fn choose(pick: &str, facts: &TransportFacts) -> PrivilegeTransport {
    let own_ready = facts.own.level.is_privileged() && facts.own_permission_granted;
    match pick {
        "OWN_SERVER" => {
            if own_ready {
                PrivilegeTransport::OwnServer
            } else {
                PrivilegeTransport::None
            }
        }
        "SHIZUKU_FALLBACK" => {
            if facts.fallback_ready {
                PrivilegeTransport::ExternalFallback
            } else {
                PrivilegeTransport::None
            }
        }
        _ => {
            if own_ready {
                PrivilegeTransport::OwnServer
            } else if facts.fallback_ready {
                PrivilegeTransport::ExternalFallback
            } else {
                PrivilegeTransport::None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::LevelReport;

    fn facts(own_uid: i32, own_perm: bool, fallback: bool) -> TransportFacts {
        TransportFacts {
            own: LevelReport::measured(own_uid, own_perm),
            own_permission_granted: own_perm,
            fallback_ready: fallback,
        }
    }

    #[test]
    fn auto_prefers_own_server() {
        assert_eq!(
            choose("AUTO", &facts(2000, true, true)),
            PrivilegeTransport::OwnServer
        );
    }

    #[test]
    fn auto_falls_back_when_own_not_privileged() {
        // The own server answering at app level is not a
        // privileged transport, so AUTO moves on.
        assert_eq!(
            choose("AUTO", &facts(10300, true, true)),
            PrivilegeTransport::ExternalFallback
        );
        assert_eq!(
            choose("AUTO", &facts(-1, false, true)),
            PrivilegeTransport::ExternalFallback
        );
    }

    #[test]
    fn explicit_picks_do_not_cross_over() {
        assert_eq!(
            choose("OWN_SERVER", &facts(-1, false, true)),
            PrivilegeTransport::None
        );
        assert_eq!(
            choose("SHIZUKU_FALLBACK", &facts(2000, true, false)),
            PrivilegeTransport::None
        );
    }

    #[test]
    fn permission_is_required_for_own_server() {
        assert_eq!(
            choose("AUTO", &facts(2000, false, false)),
            PrivilegeTransport::None
        );
    }
}
