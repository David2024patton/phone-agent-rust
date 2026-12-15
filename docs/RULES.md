# RULES for this repo

Read before changing anything. These rules ride in every builder
brief for this repo.

## Structure
- Modular to the max: one folder per module, the folder tree mirrors
  the flow in docs/MAP.md. A feature a user can name is its own
  module. Modules talk only through the typed contracts each module
  owns.
- Nothing hard coded. Every value, limit, label, and threshold is a
  named entry in core/01-config, readable by a dashboard.
- Every feature lands behind a named settings switch with a named
  opt-out.

## Every module, from birth
- Debugging: structured diagnostics; every refusal says why, in
  plain words, through shared/diagnostics.
- Linting: cargo fmt and clippy clean, plus the module's own tests.
- Telemetry: OpenTelemetry spans to our own collector only, behind
  a config switch. Vendor telemetry off.

## Git
- Main only through pull requests. One fresh branch per task, one
  feature per branch. Gates green before merge. Branch deleted
  after merge.
- Real SemVer plus a running build number (see CHANGELOG.md).
- No secrets in any file, on any branch, ever.
- No em dashes in any file.

## Claims
- A speed or fit number in docs/ carries its source class: measured
  on the device, measured on the family, estimated, or spec sheet.
  Unchecked numbers do not ship.
