# 29-workspace-config

Per-workspace config documents (NG33): harness.json and
harness.jsonc at a workspace root, layered over the app
settings, gated by a trust fingerprint, with secret
redaction at every surface that shows config values.

One job per file:

- `document.rs`: the bounded JSON / JSONC parser, a port
  of the original ConfigDocument reader (comments and
  trailing commas only in .jsonc, duplicate keys refused,
  depth and array caps from pa-config settings).
- `merge.rs`: the original layering merge (objects merge
  field by field, arrays concatenate, later layer wins).
- `fingerprint.rs`: the SHA-256 trust fingerprint of the
  exact document text.
- `trust.rs`: the stored approvals, one fingerprint per
  workspace path, and the trust state machine.
- `redact.rs`: the secret redactor, a port of the
  original SecretRedactor shapes plus the document's own
  sensitive values.
- `layer.rs`: resolution: find the document, parse it,
  check trust, layer it over the app Settings when
  trusted, and build the redacted rows a screen renders.
- `report.rs`: the report shapes the shell renders.

Diagnostics ride the caller's log callback, the same
shape core/03-downloader uses: event names and counts
only, never config values, never secrets. Telemetry
pulses carry the event names defined in `lib.rs` to the
Beacon collector through the app shell; this crate holds
no telemetry transport of its own and no vendor telemetry
is involved anywhere.
