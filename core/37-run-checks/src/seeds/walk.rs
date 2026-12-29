//! Walker seed rules (TODO T-I.17): the dual-viewport
//! mobile pass pack. One rule: the mobile-cloaked skimmer
//! pattern, encoded from the Pack B threat fact
//! verification report of 2026-11-29, which rated
//! WALK-MOBILE-ONLY-SCRIPT safe as written (the underlying
//! claim, mobile-only activation at checkout in the
//! Magecart WebRTC skimmer disclosure, is CONFIRMED as a
//! researcher disclosure, InfoHawk 2026-11-27, not a vendor
//! advisory).
//!
//! Deliberately NOT in this pack, per the same report: an
//! anomalous PHPSESSID cookie check. The report found no
//! primary source for oversized or anomalous PHPSESSID
//! cookies as a PHP2Shell signal, and the check was
//! excluded from Pack B for that reason; it stays excluded
//! here. The X-Powered-By PHP version check and the
//! Connection-Allowlist header check the TODO line names
//! already exist as Pack B rules (ENG-PHP2SHELL-HEADER-VER,
//! ENG-HDR-CONN-ALLOWLIST-INFO, ENG-HDR-CHECKOUT-CONN-ALLOWLIST)
//! over the 1.18.0 header capture and are not duplicated.

use crate::types::Rule;

pub const RULES_JSON: &str = r##"
[
  {
    "schema_version": "1.0",
    "id": "WALK-MOBILE-ONLY-SCRIPT",
    "title": "Script served only to the mobile presentation of a money route",
    "lens": "code",
    "severity": "high",
    "checklist_id": "",
    "primitive": "walker_diff",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "kinds": [
        "script_src",
        "script_inline",
        "iframe_src"
      ],
      "message": "A script or injected node appears in this money route's mobile response but not in its desktop response. Serving code only to mobile visitors of checkout, billing, or login pages is the mobile-cloaked skimmer pattern: the November 2026 Magecart WebRTC skimmer disclosure (InfoHawk, 2026-11-27) activated only on mobile devices at checkout, so desktop review never sees the payload. Treat any mobile-only script on a money route as hostile until its origin is explained. The diff behind this finding comes from the fetch layer (user agent and client hints), so cloaking keyed on real touch events or rendered viewport state is outside what this check can see."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Pack B threat fact verification report 2026-11-29 rated WALK-MOBILE-ONLY-SCRIPT safe as written: mobile-only activation at checkout is confirmed in the WebRTC skimmer report (InfoHawk disclosure 2026-11-27, a researcher report, not a vendor advisory). The rule encodes the divergence pattern only; no version pin or CVE dependency."
    }
  }
]
"##;

/// The parsed walker seed rules, for evaluation and tests.
pub fn rules() -> Vec<Rule> {
    serde_json::from_str(RULES_JSON).unwrap_or_default()
}
