//! The capture judge: whether a screenshot may be
//! taken of what is in front.
//!
//! Both scopes are judged through the tier book. The
//! self scope targets our own window, and our own
//! package is never on the floor, so it comes back
//! allowed; it is judged anyway, for uniformity, and
//! if our own package somehow judged masked, the
//! blocked verdict wins. The screen scope judges
//! whatever app is in front, and a masked app is never
//! captured.

use pa_approvals::{Tier, TierBook};

use crate::host::CaptureScope;
use crate::mask::{verdict, Mask};

/// The judge's answer for one capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureJudge {
    /// The capture may be taken.
    Allowed,
    /// The capture may not be taken. The tier says
    /// which blocked kind is in front.
    Blocked(Tier),
}

/// Judge one capture: `scope` says what would be
/// pictured, `target_package` is the package in front
/// (our own package for the self scope).
pub fn judge_capture(book: &TierBook, scope: CaptureScope, target_package: &str) -> CaptureJudge {
    match scope {
        CaptureScope::SelfScreen => judge_package(book, target_package),
        CaptureScope::OtherScreen => judge_package(book, target_package),
    }
}

fn judge_package(book: &TierBook, package: &str) -> CaptureJudge {
    match verdict(book, package) {
        Mask::Masked(tier) => CaptureJudge::Blocked(tier),
        Mask::Visible => CaptureJudge::Allowed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_scope_blocks_masked_apps() {
        let book = TierBook::new();
        assert_eq!(
            judge_capture(&book, CaptureScope::OtherScreen, "com.venmo"),
            CaptureJudge::Blocked(Tier::BlockedFloor)
        );
        assert_eq!(
            judge_capture(&book, CaptureScope::OtherScreen, "com.example.bankapp"),
            CaptureJudge::Blocked(Tier::BlockedCategory)
        );
    }

    #[test]
    fn screen_scope_allows_visible_apps() {
        let book = TierBook::new();
        assert_eq!(
            judge_capture(&book, CaptureScope::OtherScreen, "com.spotify.music"),
            CaptureJudge::Allowed
        );
        assert_eq!(
            judge_capture(&book, CaptureScope::OtherScreen, "com.example.mystery"),
            CaptureJudge::Allowed
        );
    }

    #[test]
    fn self_scope_is_allowed_but_still_judged() {
        let book = TierBook::new();
        // Our own package is an ordinary app: allowed.
        assert_eq!(
            judge_capture(&book, CaptureScope::SelfScreen, "net.itak.alphaaide"),
            CaptureJudge::Allowed
        );
        // If our own package somehow judged masked, the
        // blocked verdict would still win.
        assert_eq!(
            judge_capture(&book, CaptureScope::SelfScreen, "com.venmo"),
            CaptureJudge::Blocked(Tier::BlockedFloor)
        );
    }
}
