# DRIFT 0.36.49: workspace config documents (NG33)

## What shipped

Parity item NG33: per-workspace config documents,
harness.json and harness.jsonc, with the trust
fingerprint flow and secret redaction. Before this
release ours had one app-wide settings file only.

- New crate core/29-workspace-config
  (pa-workspace-config), one job per file:
  - document.rs: the bounded parser, a port of the
    original ConfigDocument reader. Line and block
    comments and trailing commas are legal in .jsonc
    only; a trailing comma in harness.json is an
    error, as in the original. Duplicate property
    names are refused. Comment markers inside quoted
    strings stay intact. Errors carry source, line,
    and column and never carry document text.
  - merge.rs: the original layering merge. Objects
    merge field by field, arrays concatenate (app
    layer first), anything else is replaced by the
    later layer; a merged null reads as absent.
  - fingerprint.rs: SHA-256 of the exact document
    text, the trust fingerprint.
  - trust.rs: the approvals store, one fingerprint
    per workspace path, in
    workspace-config-trust.json in the app files
    directory (the file name is a named setting).
  - redact.rs: the SecretRedactor port (vendor
    prefixes, JWT and Bearer shapes, URL userinfo,
    credential-name assignments, password assignments)
    plus the document's own sensitive values, replaced
    verbatim. Match is by prefix or credential-shaped
    name, never by entropy, as in the original.
  - layer.rs: resolution. harness.json takes
    precedence over harness.jsonc with a warning,
    matching the original discover step. An untrusted
    or changed document is parsed for a redacted
    preview only and changes nothing; a trusted
    document merges over the app Settings and the
    merged set is the effective settings.
  - report.rs: the render report. Every string in it
    passed the redactor before it left the crate, so
    the report is safe to show and safe to log by
    construction.
- Named settings in core/01-config: the master switch
  workspace_config_enabled, the file names, the
  workspace folder name, the trust store file name,
  the size cap (256 KiB, the original's), the depth
  cap (32), the array cap (1024), the two layer
  labels, and the redaction marker. Nothing in the
  new module is hard coded.
- Debugging, linting, telemetry from birth: the crate
  emits diag lines through the caller's log callback
  with event names and counts only (never values,
  never secrets); the shell pulses
  workspace_config_found, workspace_config_trust_prompt,
  workspace_config_trust_approved,
  workspace_config_applied, and
  workspace_config_refused to the Beacon collector
  (pulse.itak.live/pulse) through the existing
  telemetry road. Twelve new crate tests cover the
  parser shape, the merge, the full trust flow, and
  the redaction.
- app-core workspace_config_jni: two thin exports,
  nativeWorkspaceConfigJson and
  nativeWorkspaceConfigApprove.
- Shell: WorkspaceConfigActivity (Settings row
  "Workspace config") showing the workspace folder,
  the document name, the short fingerprint, the trust
  prompt with an Approve button when approval is
  needed, the effective max tokens line, warnings,
  one row per document key with each layer's redacted
  value and the layer in effect, and the redacted
  secret count.

## What this exposes for U13

The report carries an `extra` map: document keys that
are not app settings keys (a `tools` object is the
expected shape), verbatim, populated only when the
document is trusted. U13 (per-workspace tool gating)
can gate on that map without re-reading or re-trusting
the document; an untrusted or changed document exposes
nothing. The effective Settings on the same report is
the other half of the substrate: any future consumer
reads one resolved, trusted, layered settings set.

## Honest gaps

- One workspace only: the workspace the screen reads
  is the app files folder named by
  workspace_config_dir_name ("workspace"). The
  original reads the config of whichever chat
  workspace is open, plus a global config layer under
  config/ in the app home and connected @folder
  layers; ours has no per-chat workspace concept on
  this surface yet, so there is one workspace root.
  The parser, merge, and trust store are all keyed by
  workspace path, so a second root is wiring, not a
  redesign.
- The layered effective settings are computed and
  shown, and the WorkspaceConfigActivity proves the
  layering on max_tokens; the chat and agent loops
  still read the app settings file alone. Wiring the
  resolved set into the run path belongs with the
  per-chat workspace work above.
- Document keys the original interprets (instructions,
  references, skills, mcp, permissions, agents,
  memory, plugins) are not interpreted here; they ride
  the `extra` map untouched. Each has its own ledger
  surface elsewhere in the campaign.
- The redactor is a port of the original's rules with
  the same shape discipline, but the rule list is the
  subset that fits config values: the original's
  ASSIGNMENT and PASSWORD scans run over whole tool
  outputs there; here they run over rendered config
  text. The PEM rule covers key blocks only, as
  there; certificate blocks stay readable.
- The trust prompt lives on the Workspace config
  screen only. The original also blocks a run on an
  unapproved config change through its approval
  plumbing (the config fingerprint rides its approval
  keys); ours asks on the config screen, and since
  the layered set is not yet wired into runs, nothing
  is blocked and nothing is silently applied either.

## Gates

- cargo fmt --check: exit 0 (local and server tree).
- cargo test --workspace: exit 0 on the server tree
  (identical), 1,498 passed, 0 failed, 100 suites.
  Log: server cargo-test-0.36.49.log, read directly.
  The local run was stopped under parallel lane load
  after the pa-config and pa-workspace-config suites
  passed locally (61 and 12); the full workspace pass
  is the server one, stated plainly here.
- cargo clippy --workspace --all-targets: exit 0 on
  the server tree, 0 errors. The first server clippy
  run died at the last crate on a full root disk
  (869 MB free); it was rerun whole with the target
  directory on the RAID volume and finished clean.
  The four warnings the first run raised in the new
  crate were fixed before the rerun.
- Full-tree javac: exit 0, 368 classes, warnings only
  (the pre-existing bootstrap and androidx annotation
  kinds). Log scratch/javac-0.36.49.log, read directly.
  The javac line carries -encoding UTF-8; without it
  this VM's US-ASCII default locale fails on
  pre-existing sources, which is an environment
  property, not a source change.
- Server release build (build-0.36.49.sh, the
  build-0.36.39.sh pattern): APK 140,503,299 bytes,
  sha256
  6322da245341626b23f9477b51eca2b81880d214dad86f3775a49c93cf2ade52,
  versionCode 93 and versionName 0.36.49 by aapt2,
  all 8 native libraries present, readelf sweep clean
  on all 8, signer SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  unchanged.

## Proof

Emulator harness49 (own AVD clone on ubuntu-server,
port 5660), APK installed, dumpsys versionCode 93
verified before captures. A harness.jsonc with a
comment, a trailing comma, max_tokens 4096, and an
api_key secret was dropped into the workspace folder.

- 49-1-trust-prompt.png: first sight. The screen
  shows the document, fingerprint 18280988ff9b, "This
  document has not been approved yet", the Approve
  button, effective max tokens still the app 1024,
  and the api_key value shown as [redacted].
- 49-2-approved-layered.png: after tapping Approve.
  "Trusted: this document is in effect", effective
  max tokens 4096, both the max_tokens and api_key
  rows "In effect from: Workspace document", the
  secret still [redacted].
- 49-3-changed-prompt.png: after one value in the
  file changed (4096 to 8192). New fingerprint
  c21927f2c310, "This document changed since you
  approved it (approved fingerprint: 18280988ff9b)",
  the Approve button back, and effective max tokens
  back to the app 1024 until approval.

Captures are in app-captures/captures (uncommitted,
the lane convention).

## Landing addendum (2026-12-26, coordinator)

Rebased onto phase1-chat-apk 6bf969d (0.36.48 shipped).
Records by rule: VERSION 0.36.49 with versionCode 94
(last published 93); CHANGELOG keeps all entries with
the 0.36.49 entry corrected to build 94; the parity
ledger keeps the base whole plus the NG33 flip, open
count 58 to 57 (recounted from the ledger rows).

Conflicts were the root Cargo.toml and app-core
Cargo.toml workspace member and dependency lists,
resolved as unions (the base's 29-github-workspace,
29-github-provision, and 29-tools-settings beside the
new 29-workspace-config), plus the records files
above. Auto-merges inspected by hand: the diff against
the base is purely additive. core/01-config
settings.rs gains exactly the ten workspace_config_*
named settings with their defaults and drops nothing:
all 420 base pub fields are present on the rebased
tree beside the ten new ones. app-core lib.rs gains
the workspace_config_jni module line only; Core.java
gains the workspace config natives only;
SettingsActivity gains the Workspace config row only;
the manifest gains the WorkspaceConfigActivity entry
only. Cargo.lock parses clean on the combined tree
(399 packages, the base's 398 plus
pa-workspace-config).

Recorded gaps stand and are not landing blockers:
one workspace root only, and the resolved settings
are not yet wired into the loops. U13 (per-workspace
tool gating) rides this substrate: the report's extra
map carries non-settings document keys, trusted
documents only.
