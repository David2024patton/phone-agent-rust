//! Pack A seed rules (spec 5.1, TODO T-I.7): the five real
//! missed catches from the 2026-11-28 live runs on
//! alphaflux.net and alphaflux-console, encoded as
//! declarative JSON. The array is kept sorted by rule id;
//! seeds::seed_rules re-sorts defensively.

use crate::types::Rule;

/// The five Pack A rules as a JSON array body (no brackets;
/// seeds::seed_rules_json wraps the packs together).
pub const RULES_JSON: &str = r##"
[
  {
    "schema_version": "1.0",
    "id": "ENG-A11Y-IMG-EMPTY-ALT",
    "title": "Content image with empty or missing alt text",
    "lens": "ux",
    "severity": "medium",
    "checklist_id": "",
    "primitive": "html_dom",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 10,
      "max_total_matches": 20
    },
    "spec": {
      "file_globs": [
        "**/*.html",
        "**/*.htm"
      ],
      "element": "img",
      "require_attr_nonempty": "alt",
      "require_attr_present": "src",
      "exclude_if_attr": {
        "aria-hidden": [
          "true"
        ],
        "role": [
          "presentation",
          "none"
        ]
      },
      "src_exclude_substrings": [
        "spacer",
        "pixel"
      ],
      "message": "Content image has an empty or missing alt attribute, so screen readers cannot describe it. Add a short description of the image, or mark the image decorative when it carries no content."
    },
    "verification": {
      "verified_on_run_id": "seed-fixture-pack-a",
      "total_matches_in_snapshot": 1
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-CODE-JS-FRAGILE-TEXT-CHECK",
    "title": "Fragile exact-string check against rendered heading text",
    "lens": "code",
    "severity": "low",
    "checklist_id": "",
    "primitive": "pattern",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "file_globs": [
        "**/*.js",
        "**/*.ts",
        "**/*.jsx",
        "**/*.tsx",
        "**/*.mjs"
      ],
      "pattern": "(?:textContent|innerText|h1Text)(?:\\.trim\\(\\))?\\s*===?\\s*['\"`]",
      "message": "An exact-string comparison against rendered heading text breaks silently when the copy changes. Assert on a stable test id, an ARIA role, or a substring instead."
    },
    "verification": {
      "verified_on_run_id": "seed-fixture-pack-a",
      "total_matches_in_snapshot": 1
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-OPS-GO-HEALTH-AFTER-MIDDLEWARE",
    "title": "Health endpoint registered after database or tenant middleware",
    "lens": "code",
    "severity": "high",
    "checklist_id": "",
    "primitive": "sequence_order",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "file_globs": [
        "**/*.go"
      ],
      "first_pattern": "Handle(Func)?\\(\"/?health\"",
      "must_precede_pattern": "(Tenant|Auth|SiteBuilder|ServeSite|DBMiddleware)",
      "message": "/health handler appears after stateful or database middleware; transient DB stalls will fail container healthchecks."
    },
    "verification": {
      "verified_on_run_id": "seed-fixture-alphaflux-console",
      "total_matches_in_snapshot": 1
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-SEC-FETCH-POST-NO-CSRF",
    "title": "Same-origin POST fetch without a CSRF token",
    "lens": "code",
    "severity": "high",
    "checklist_id": "",
    "primitive": "pattern",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "file_globs": [
        "**/*.js",
        "**/*.ts",
        "**/*.jsx",
        "**/*.tsx",
        "**/*.mjs",
        "**/*.html",
        "**/*.htm"
      ],
      "pattern": "fetch\\s*\\((?:[^()]|\\([^()]*\\))*\\)",
      "must_also_match": [
        "method\\s*:\\s*['\"]POST['\"]",
        "credentials\\s*:\\s*['\"]same-origin['\"]"
      ],
      "must_not_match": [
        "(?i)csrf",
        "(?i)xsrf"
      ],
      "message": "A same-origin POST fetch rides the session cookie but carries no CSRF token header or field, so a cross-site request can ride the session. Send the CSRF token header the server expects."
    },
    "verification": {
      "verified_on_run_id": "seed-fixture-pack-a",
      "total_matches_in_snapshot": 1
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-UX-NONSTANDARD-HASH-ROUTE",
    "title": "Non-standard fragment link carries application state",
    "lens": "ux",
    "severity": "low",
    "checklist_id": "",
    "primitive": "html_dom",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 10,
      "max_total_matches": 20
    },
    "spec": {
      "file_globs": [
        "**/*.html",
        "**/*.htm"
      ],
      "element": "a",
      "attr_pattern": {
        "attr": "href",
        "pattern": "^/?#.*="
      },
      "message": "The link carries application state in a fragment key=value pair instead of a clean path route or a plain anchor id, so deep links and refreshes land in the wrong state. Use a path route for state."
    },
    "verification": {
      "verified_on_run_id": "seed-fixture-pack-a",
      "total_matches_in_snapshot": 1
    }
  }
]
"##;

/// The Pack A rules, parsed. The JSON is a compile-time
/// constant; a parse failure is a build bug, and the crate
/// tests pin it.
pub fn rules() -> Vec<Rule> {
    serde_json::from_str(RULES_JSON).unwrap_or_default()
}
