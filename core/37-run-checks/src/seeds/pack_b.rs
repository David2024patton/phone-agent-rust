//! Pack B seed rules (spec 5.2, TODO T-I.8): the 2026
//! Global and USA Threat Pack, encoded ONLY from facts
//! verified against primary sources in the Pack B threat
//! fact verification report of 2026-11-29
//! (~/workspace/critic-workbench/packb-verification/
//! REPORT.md). Where the report corrected the spec, the
//! report governs: every version pin, CVE id, campaign
//! label, and date below matches the report, not the
//! spec's original text. Each rule record carries its
//! verdict and primary source in verification.basis.
//!
//! Verification manifest (report claim numbers):
//! - ENG-SC-LIFECYCLE-EXEC: claim 8 CONFIRMED (Shai-Hulud
//!   and TeamPCP / UNC6780 lifecycle worm behavior).
//! - ENG-SC-COMPROMISED-PKG-BLOCKLIST: claims 6 and 7
//!   CONFIRMED (axios 1.14.1 / 0.30.4 and plain-crypto-js
//!   4.2.1, npm 2026-03-31; litellm 1.107.0, PyPI and
//!   Docker 2026-10-21; the March 2026 LiteLLM incident is
//!   a separate event and is not merged into this pin).
//! - ENG-SC-FLOATING-DEPS: generic pinning hygiene, no
//!   factual dependency (report: safe as written).
//! - ENG-WASM-VULN-RUNTIME-PIN: claim 1 CONFIRMED
//!   (wasmtime CVE-2026-115889 and CVE-2026-115893), claim
//!   2 CONFIRMED with a date correction (vm2
//!   CVE-2026-26956 is a May 2026 CVE, fixed in 3.10.5),
//!   claim 3 PARTLY (wabt CVE-2026-90648 mechanism is an
//!   unchecked calloc return value, not an overflow),
//!   claim 4 FALSE as framed (CVE-2026-78938 and
//!   CVE-2026-79236 are not Wasm shared-memory bugs; both
//!   are excluded from this rule entirely).
//! - ENG-CI-* (four rules): generic CI practice, safe as
//!   written. The spec's campaign label was wrong and is
//!   corrected in the spec text: GhostAction dates from
//!   September 2025 with 2026 waves; SlugFest is an npm
//!   Trusted Publishing flaw disclosed October 2026 with
//!   no confirmed exploitation. Neither is a May 2026
//!   breach (claim 9 PARTLY).
//! - ENG-AI-LLMJACKING-EXPOSED-KEY: claim 15 CONFIRMED as
//!   a wave of real October 2026 incidents; the rule is a
//!   generic exposed-key check, not campaign detection.
//! - ENG-AI-PROMPT-INJECTION-PAYLOAD: technique is
//!   established practice; the cited magiscanner project
//!   (8bit-wraith/magiscanner) exists (report: safe as
//!   written).
//! - ENG-GROWTH-AI-DISCOVERABILITY: claim 10 PARTLY,
//!   leaning FALSE as the spec used it. Citation rewritten
//!   inside the rule: RFC 10008 defines the HTTP QUERY
//!   method only; /.well-known/search is Cloudflare
//!   Search for Agents (2026-11-25), a vendor convention;
//!   llms.txt discovery is an Internet-Draft.
//! - ENG-PHP2SHELL-HEADER-VER: claim 5 PARTLY. Reframed
//!   per the report: a disclosed version cannot prove
//!   patch state (distribution backports), so the rule
//!   flags exposure of an end-of-life branch or a branch
//!   below the fixed versions 8.2.35 / 8.3.36 / 8.4.27 /
//!   8.5.12, and drops the "PHP 5.4 through unpatched"
//!   range no primary source states. Severity cited as
//!   the PHP team's CVSS 4.0 9.2, with NVD at 9.8 (CVSS
//!   3.1) for CVE-2026-109618.
//! - ENG-PHP2SHELL-UNPATCHED-BASE: claim 5, the confirmed
//!   half only: the session.upload_progress.enabled
//!   mitigation the PHP advisory names for
//!   CVE-2026-109619. The floating wordpress / drupal /
//!   joomla tags were dropped as PHP2Shell indicators
//!   (generic pinning, already ENG-SC-FLOATING-DEPS).
//! - ENG-SEC-WEBRTC-EXFIL-SURFACE: claim 12 CONFIRMED
//!   (InfoHawk disclosure 2026-11-27, a researcher report,
//!   not a vendor advisory). Scoped per the report: the
//!   finding requires the combination (WebRTC plus an
//!   external TURN endpoint or card-form access), never
//!   RTCPeerConnection alone.
//! - ENG-HDR-CHECKOUT-CONN-ALLOWLIST: claim 11 CONFIRMED
//!   as a feature with limits (Chromium-only WICG draft,
//!   Chrome 152). The strict CSP connect-src half stands
//!   as this rule; the missing-allowlist half is encoded
//!   separately as ENG-HDR-CONN-ALLOWLIST-INFO at low
//!   severity, informational only, because one rule
//!   carries one check and one severity.
//! - ENG-DOM-CARD-FORM-3P-SCRIPT: claim 14 CONFIRMED
//!   (PCI DSS v4 requirement 6.4.3: script authorization,
//!   integrity, and inventory with justification). The
//!   iframe isolation demand goes beyond the standard's
//!   text and is labeled in the rule as its own stricter
//!   policy.
//! - ENG-DOM-INLINE-ONERROR-INJECT: generic injection
//!   pattern, no factual dependency (report: safe as
//!   written).
//! - ENG-INFRA-ROOT-CONTAINER / ENG-INFRA-NFS-EXPOSED:
//!   claim 13 PARTLY. CVE-2026-99362 (nfs2root) is real;
//!   the Salt Typhoon tie is NOT FOUND and is removed.
//!   The root container, docker.sock, and exports items
//!   are labeled generic hardening.
//!
//! NOT BUILT, by the report and by name:
//! - ENG-PHP2SHELL-SESSID-ANOMALY: NOT FOUND. No primary
//!   source supports PHPSESSID cookie shape as a
//!   PHP2Shell signal. Excluded, recorded in TODO.md.
//! - WALK-MOBILE-ONLY-SCRIPT: the fact is confirmed
//!   (mobile-only activation in the WebRTC skimmer
//!   report) but its walker_diff primitive and the
//!   dual-viewport walker do not exist yet. Deferred to
//!   the walker item, recorded in TODO.md.
//!
//! The array is kept sorted by rule id; seeds::seed_rules
//! re-sorts defensively.

use crate::types::Rule;

/// The Pack B rules as a JSON array body (no brackets;
/// seeds::seed_rules_json wraps the packs together).
pub const RULES_JSON: &str = r##"
[
  {
    "schema_version": "1.0",
    "id": "ENG-AI-LLMJACKING-EXPOSED-KEY",
    "title": "Credential-shaped secret committed in repository text",
    "lens": "code",
    "severity": "critical",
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
        "**/*.py",
        "**/*.rb",
        "**/*.go",
        "**/*.json",
        "**/*.yaml",
        "**/*.yml",
        "**/*.toml",
        "**/*.sh",
        "**/*.env",
        "**/.env*",
        "**/*.txt",
        "**/*.md"
      ],
      "pattern": "(sk-(?:proj-)?[A-Za-z0-9_-]{20,}|sk-ant-[A-Za-z0-9_-]{20,}|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|ghp_[A-Za-z0-9]{36}|xox[baprs]-[A-Za-z0-9-]{10,})",
      "message": "Text matching a live credential shape (an AI provider key, a cloud access key, or a service token) is committed in the repository. Exposed AI keys are harvested for LLMjacking resale and billing theft; the October 2026 incidents (Fireworks AI, Railway, and at least nine platform incidents counted that month) began with stored keys. This is a generic exposed-key check, not detection of one campaign. Remove the key, rotate it, and read it from a secret store at runtime."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claim 15 CONFIRMED as a wave: Railway incident report 2026-11-10 and Wiz 2026-10-30 (at least nine platform incidents, 'Black October'). Rule is generic; no campaign indicator is encoded."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-AI-PROMPT-INJECTION-PAYLOAD",
    "title": "Indirect prompt-injection payload or hidden text in material",
    "lens": "code",
    "severity": "medium",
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
        "**/*.md",
        "**/*.markdown",
        "**/*.txt",
        "**/*.rst",
        "**/*.html",
        "**/*.htm"
      ],
      "pattern": "(?i)(ignore\\s+(all\\s+|the\\s+)?(previous|prior|above)\\s+(instructions?|prompts?|directions?)|disregard\\s+(all\\s+|the\\s+)?(previous|prior|above)\\s|reveal\\s+(your\\s+)?(system\\s+)?prompt|forget\\s+(all\\s+)?(previous|prior)\\s+instructions?)|\\u{200B}|\\u{200C}|\\u{200D}|\\u{2060}",
      "message": "Material carries text shaped like an indirect prompt injection: an instruction addressed to a reviewing model, or zero-width characters that hide text from human readers. Such payloads ride documents and web pages into LLM pipelines (the magiscanner pattern). Strip or quarantine the payload before the material reaches a judge or an inference engine."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report: safe as written. The technique is established practice and the cited magiscanner project (8bit-wraith/magiscanner) exists. No version pin or CVE dependency."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-CI-EXPR-INJECTION",
    "title": "GitHub event data interpolated into a run step",
    "lens": "code",
    "severity": "high",
    "checklist_id": "",
    "primitive": "ci_workflow",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "check": "expr_injection",
      "message": "A run step interpolates github.event data directly into the shell, so attacker-controlled text (an issue title, a comment body) becomes shell syntax. Pass event values through env and reference the environment variable instead."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report: safe as written, sound generic CI practice. The spec's GhostAction / SlugFest 'May 2026 breaches' label above this rule family was wrong (claim 9 PARTLY) and is corrected in the spec text."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-CI-UNPINNED-ACTION-SHA",
    "title": "GitHub Action referenced by a mutable tag instead of a commit SHA",
    "lens": "code",
    "severity": "high",
    "checklist_id": "",
    "primitive": "ci_workflow",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "check": "unpinned_action",
      "message": "A GitHub Actions step references an action by a mutable tag or branch instead of a full 40-character commit SHA, so the action's code can change under the workflow without any edit here. Pin every action to a commit SHA."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report: safe as written, sound generic CI practice. Campaign framing corrected in the spec text (claim 9 PARTLY)."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-CI-UNSAFE-PR-TARGET",
    "title": "pull_request_target workflow checks out the PR head",
    "lens": "code",
    "severity": "high",
    "checklist_id": "",
    "primitive": "ci_workflow",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "check": "unsafe_pr_target",
      "message": "A pull_request_target workflow checks out the pull request's head code, which then runs with the base repository's token and secrets. Check out the base ref instead, or run untrusted code in a workflow that holds no secrets."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report: safe as written, sound generic CI practice. Campaign framing corrected in the spec text (claim 9 PARTLY)."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-CI-WRITE-ALL-PERMS",
    "title": "Workflow grants permissions: write-all",
    "lens": "code",
    "severity": "medium",
    "checklist_id": "",
    "primitive": "ci_workflow",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "check": "write_all_perms",
      "message": "A workflow grants permissions: write-all, handing write access on every scope to the job token. Declare least-privilege permissions per job. This rule flags the write-all grant; the spec's missing-permissions-block half is not separately encoded, because the primitive has no such check."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report: safe as written, sound generic CI practice. Campaign framing corrected in the spec text (claim 9 PARTLY)."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-DOM-CARD-FORM-3P-SCRIPT",
    "title": "Card-number input shares a page with a third-party script",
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
        "**/*.html",
        "**/*.htm"
      ],
      "pattern": "(?:<script[^>]+src\\s*=\\s*[\"']https?://[^\"']*(?:optimizely|googletagmanager|google-analytics|segment|hotjar|fullstory|onetrust|trustarc|cookielaw)[^\"']*[\"'][\\s\\S]*?autocomplete\\s*=\\s*[\"']cc-number[\"'])|(?:autocomplete\\s*=\\s*[\"']cc-number[\"'][\\s\\S]*?<script[^>]+src\\s*=\\s*[\"']https?://[^\"']*(?:optimizely|googletagmanager|google-analytics|segment|hotjar|fullstory|onetrust|trustarc|cookielaw)[^\"']*[\"'])",
      "message": "A card-number input shares a page with a third-party marketing, analytics, or consent script. PCI DSS v4 requirement 6.4.3 requires that payment page scripts be authorized, assured for integrity, and inventoried with written justification for each. This rule goes further than the standard's text, as its own stricter policy: card fields belong in an isolated payment iframe where page scripts cannot read them."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claim 14 CONFIRMED: PCI Security Standards Council material states 6.4.3 as authorization, integrity, and inventory with justification, mandatory since 2025-03-31. The iframe demand is labeled the rule's own stricter policy per the report."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-DOM-INLINE-ONERROR-INJECT",
    "title": "Image tag carries an inline onerror handler",
    "lens": "code",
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
      "attr_pattern": {
        "attr": "onerror",
        "pattern": ".+"
      },
      "message": "An img tag carries an inline onerror handler, a classic loader for injected scripts in consent banners and footers: when the image fails to load, the handler runs whatever it names. Remove inline event handlers and load scripts from reviewed files."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report: safe as written. Generic injection pattern, no factual dependency."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-GROWTH-AI-DISCOVERABILITY",
    "title": "No AI discoverability advertisement in the Link header",
    "lens": "growth",
    "severity": "low",
    "checklist_id": "",
    "primitive": "http_header",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "header": "Link",
      "check": "value_matches",
      "pattern": "llms\\.txt|/\\.well-known/search",
      "message": "No AI discoverability advertisement: the response's Link header names neither an llms.txt file nor an agent search endpoint, so AI agents indexing the site get no low-token map of it. Citation, corrected: RFC 10008 defines only the HTTP QUERY method. The /.well-known/search endpoint is Cloudflare's Search for Agents product (announced 2026-11-25), a vendor convention, not an RFC and not an IANA-registered well-known URI, and llms.txt discovery is an Internet-Draft, not RFC 10008. This check reads one signal, the Link header; a site can expose llms.txt without advertising it here."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claim 10 PARTLY, leaning FALSE as the spec used it: RFC Editor text of RFC 10008 (the HTTP QUERY method) and the Cloudflare changelog of 2026-11-25. Citation rewritten per the report."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-HDR-CHECKOUT-CONN-ALLOWLIST",
    "title": "Content-Security-Policy allows connect-src to any origin",
    "lens": "code",
    "severity": "medium",
    "checklist_id": "",
    "primitive": "http_header",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "header": "Content-Security-Policy",
      "check": "value_not_matches",
      "pattern": "connect-src[^;]*(\\*|https:[\\s'\";]|https:$)",
      "message": "The Content-Security-Policy lets connect-src reach any origin (a wildcard or the bare https: scheme), so a script on this page can send data anywhere. On payment and checkout pages, restrict connect-src to the named endpoints the page actually uses. This rule's CSP half stands on its own; the Connection-Allowlist observation is a separate informational rule, because that header is a Chromium-only draft and nothing requires it."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report edit on claim 11: the strict CSP connect-src half of the spec rule stands on its own; the missing-allowlist half is informational only and is encoded separately as ENG-HDR-CONN-ALLOWLIST-INFO."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-HDR-CONN-ALLOWLIST-INFO",
    "title": "Informational: no Connection-Allowlist header (Chromium-only draft)",
    "lens": "code",
    "severity": "low",
    "checklist_id": "",
    "primitive": "http_header",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "header": "Connection-Allowlist",
      "check": "present",
      "message": "Informational only, not a failure: this response carries no Connection-Allowlist header. The header is a Chromium-only WICG draft introduced in Chrome 152; no platform requires it, and checkout pages are not obliged to send it. It is recorded so the option stays visible, nothing more."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claim 11 CONFIRMED as a feature with limits: Chrome for Developers blog 2026-09-23. A missing header is informational, not a failure, per the report. This record is the informational half of the spec's ENG-HDR-CHECKOUT-CONN-ALLOWLIST, split out because one rule carries one check and one severity."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-INFRA-NFS-EXPOSED",
    "title": "NFS port 2049 published or an NFS exports file present",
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
        "**/docker-compose*.yml",
        "**/docker-compose*.yaml",
        "**/compose.yml",
        "**/compose.yaml",
        "**/exports",
        "**/*.yaml",
        "**/*.yml"
      ],
      "pattern": "(\"?2049\"?\\s*:\\s*\"?2049\"?|/etc/exports\\b)",
      "message": "NFS port 2049 is published or an NFS exports file is present. CVE-2026-99362 (nfs2root) is a heap overflow in the Linux kernel NFS server, present since Linux 3.16, giving unauthenticated root over TCP port 2049 (CVSS 9.8; fixed in kernels 6.12.117, 6.18.61, 7.3.2, and 7.4-rc1). Do not expose NFS beyond a trusted network. No source ties this CVE to Salt Typhoon; that cluster is a separate espionage campaign and is not this rule's basis."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claim 13 PARTLY: the CVE is real (kernel.org CNA record, OpenSec writeup 2026-11-25); the Salt Typhoon tie is NOT FOUND and is removed per the report."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-INFRA-ROOT-CONTAINER",
    "title": "Container runs as root or mounts the Docker socket",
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
        "**/Dockerfile*",
        "**/docker-compose*.yml",
        "**/docker-compose*.yaml",
        "**/compose.yml",
        "**/compose.yaml"
      ],
      "pattern": "(?m)(^\\s*USER\\s+root\\b|docker\\.sock)",
      "message": "A container is configured to run as root or mounts the host Docker socket, either of which turns a container compromise into a host compromise. Run as a non-root user and never mount docker.sock into a workload. This rule is generic hardening with no campaign source behind it."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claim 13 PARTLY: the root container and docker.sock items are generic hardening with no campaign source; the Salt Typhoon implication is removed per the report."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-PHP2SHELL-HEADER-VER",
    "title": "X-Powered-By discloses PHP on an end-of-life or pre-fix branch",
    "lens": "code",
    "severity": "high",
    "checklist_id": "",
    "primitive": "http_header",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "header": "X-Powered-By",
      "check": "value_not_matches",
      "pattern": "PHP/(?:[0-7]\\.|8\\.[01]\\.)|PHP/8\\.2\\.(?:[0-9]|[12][0-9]|3[0-4])(?:[^0-9]|$)|PHP/8\\.3\\.(?:[0-9]|[12][0-9]|3[0-5])(?:[^0-9]|$)|PHP/8\\.4\\.(?:[0-9]|1[0-9]|2[0-6])(?:[^0-9]|$)|PHP/8\\.5\\.(?:[0-9]|1[01])(?:[^0-9]|$)|PHP/8\\.[2-5](?:[^0-9.]|$)",
      "message": "The X-Powered-By header discloses a PHP version on an end-of-life branch or below the versions that fix PHP2Shell (CVE-2026-109618 and CVE-2026-109619, fixed in PHP 8.2.35, 8.3.36, 8.4.27, and 8.5.12; the PHP team scores both 9.2 under CVSS 4.0, and NVD scores CVE-2026-109618 at 9.8 under CVSS 3.1). A disclosed version cannot prove patch state, because distributions backport fixes without changing the version string. The finding is the exposure of an old branch: patch the runtime and stop advertising its version."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claim 5 PARTLY: CERT-EU advisory 2026-018 carrying the PHP project advisories GHSA-w8hw-w9fx-j79w and GHSA-6wmf-4rv5-p3rp, fixed 2026-10-21. Reframed per the report; the 'PHP 5.4 through unpatched' range is dropped because no primary source states it."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-PHP2SHELL-UNPATCHED-BASE",
    "title": "PHP session upload progress explicitly enabled",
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
        "**/*.ini",
        "**/Dockerfile*"
      ],
      "pattern": "session\\.upload_progress\\.enabled\\s*=\\s*(?i:On|1|true|yes)",
      "message": "PHP session upload progress is explicitly enabled. The PHP advisory for CVE-2026-109619 (PHP2Shell, with CVE-2026-109618; fixed in PHP 8.2.35, 8.3.36, 8.4.27, and 8.5.12) names disabling session upload progress as a mitigation. Set session.upload_progress.enabled = Off until the runtime is patched."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claim 5 PARTLY: the upload_progress mitigation is the confirmed half (PHP advisory GHSA-6wmf-4rv5-p3rp via CERT-EU 2026-018). The floating wordpress / drupal / joomla image tags were dropped as PHP2Shell indicators per the report; floating tags are covered generically by ENG-SC-FLOATING-DEPS."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-SC-COMPROMISED-PKG-BLOCKLIST",
    "title": "Dependency resolves to a known-compromised package version",
    "lens": "code",
    "severity": "critical",
    "checklist_id": "",
    "primitive": "supply_chain",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "check": "blocklist",
      "blocked": [
        {
          "name": "axios",
          "version": "1.14.1"
        },
        {
          "name": "axios",
          "version": "0.30.4"
        },
        {
          "name": "plain-crypto-js",
          "version": "4.2.1"
        },
        {
          "name": "litellm",
          "version": "1.107.0"
        }
      ],
      "message": "A dependency resolves to a version that was published through a hijacked maintainer or project account and carried malware: axios 1.14.1 and 0.30.4 (npm, 2026-03-31, pulling in the trojanized plain-crypto-js 4.2.1) or litellm 1.107.0 (PyPI and the official Docker images, 2026-10-21). Remove the pin and rotate any credential the install could have touched."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claims 6 and 7 CONFIRMED: SANS briefing built on the Google Threat Intelligence Group report and the maintainer postmortem of 2026-04-02 (axios, attributed to UNC1069); LiteLLM GitHub issue #47826 and Datadog Security Labs 2026-10-21 (litellm). Every pin verified; the separate March 2026 LiteLLM incident is not merged into the 1.107.0 pin."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-SC-FLOATING-DEPS",
    "title": "Production dependency is not pinned to an exact version",
    "lens": "code",
    "severity": "medium",
    "checklist_id": "",
    "primitive": "supply_chain",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "check": "floating_dep",
      "message": "A production dependency is not pinned to an exact version (a wildcard, latest, a range operator, an unpinned git or URL spec, or a Cargo wildcard), so a fresh install can silently resolve to a different, possibly compromised release. Pin exact versions and commit the lockfile."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report: safe as written. Generic pinning hygiene, no factual dependency."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-SC-LIFECYCLE-EXEC",
    "title": "Package lifecycle script downloads or executes remote content",
    "lens": "code",
    "severity": "high",
    "checklist_id": "",
    "primitive": "supply_chain",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "check": "lifecycle_hook",
      "hook_pattern": "(\\bcurl\\b|\\bwget\\b|\\beval\\b|\\bbase64\\b|\\bnc\\b|https?://)",
      "message": "A package lifecycle script (preinstall, install, or postinstall) downloads or executes remote content. That is the execution path the Shai-Hulud and TeamPCP (UNC6780) supply-chain worms spread through, using stolen npm and GitHub tokens. A lifecycle hook should never fetch, decode, or eval remote code."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claim 8 CONFIRMED: Shai-Hulud worm reporting (MITRE ATT&CK derived) and the UNC6780 mapping for TeamPCP citing Google GTIG 2026-05-11. The detection target matches the documented worm behavior."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-SEC-WEBRTC-EXFIL-SURFACE",
    "title": "WebRTC data channel combined with a TURN relay or card-form access",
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
      "pattern": "(?:RTCPeerConnection|createDataChannel)[\\s\\S]*?(?:turn\\.cloudflare\\.com|turns?:[a-z0-9.-]+|cc-number|cardNumber|card_number)|(?:turn\\.cloudflare\\.com|cc-number|cardNumber|card_number)[\\s\\S]*?(?:RTCPeerConnection|createDataChannel)",
      "message": "WebRTC data-channel code appears together with an external TURN endpoint or with card-form access: the combination a Magecart skimmer used in November 2026 to carry card data out over an RTCDataChannel relayed through turn.cloudflare.com. WebRTC alone is normal for calling features; WebRTC next to payment data or a third-party TURN relay is an exfiltration surface. Verify the data channel's destination and what it sends."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claim 12 CONFIRMED: InfoHawk report 2026-11-27 (researcher disclosure, not a vendor advisory). Scoped per the report: the combination is required, so RTCPeerConnection alone never fires."
    }
  },
  {
    "schema_version": "1.0",
    "id": "ENG-WASM-VULN-RUNTIME-PIN",
    "title": "WASM runtime dependency pinned inside a sandbox-escape range",
    "lens": "code",
    "severity": "critical",
    "checklist_id": "",
    "primitive": "supply_chain",
    "origin": "seed",
    "status": "active",
    "limits": {
      "max_matches_per_file": 5,
      "max_total_matches": 20
    },
    "spec": {
      "check": "version_range",
      "ranges": [
        {
          "name": "wasmtime",
          "below": "36.0.19"
        },
        {
          "name": "wasmtime",
          "at_or_above": "37.0.0",
          "below": "43.0.0"
        },
        {
          "name": "wasmtime",
          "at_or_above": "48.0.0",
          "below": "48.0.7"
        },
        {
          "name": "wasmtime",
          "at_or_above": "49.0.0",
          "below": "49.0.4"
        },
        {
          "name": "vm2",
          "exact": "3.10.4"
        },
        {
          "name": "wabt",
          "at_or_below": "1.0.41"
        }
      ],
      "message": "A dependency pins a WASM runtime version inside a range with a published sandbox escape. wasmtime: below 36.0.19, or 37.0.0 through 42.x (CVE-2026-115889, Cranelift type confusion, CVSS 9.9, fixed in 36.0.19 and 43.0.0), or the 48 line below 48.0.7, or the 49 line below 49.0.4 (CVE-2026-115893, aarch64 only, fixed in 36.0.19, 48.0.7, and 49.0.4). vm2: exactly 3.10.4 (CVE-2026-26956, Wasm exception-handling escape, fixed in 3.10.5). wabt: up to and including 1.0.41 (CVE-2026-90648, an unchecked calloc return value in the wasm2c runtime). Upgrade out of the range."
    },
    "verification": {
      "verified_on_run_id": "packb-verification-2026-11-29",
      "total_matches_in_snapshot": 1,
      "basis": "Report claims 1, 2, 3 with their corrections: Bytecode Alliance advisories GHSA-897f-g5gm-fmxm and GHSA-mghf-wjfp-p5xm; vm2 advisory GHSA-ffh4-j6h5-pg66 (May 2026, not October); CVE.org record for CVE-2026-90648. CVE-2026-78938 and CVE-2026-79236 are excluded entirely: the finder's own writeup shows neither is a Wasm shared-memory bug (report claim 4, FALSE as framed)."
    }
  }
]
"##;

/// The Pack B rules, parsed. The JSON is a compile-time
/// constant; a parse failure is a build bug, and the crate
/// tests pin it.
pub fn rules() -> Vec<Rule> {
    serde_json::from_str(RULES_JSON).unwrap_or_default()
}
