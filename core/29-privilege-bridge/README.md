# 29-privilege-bridge

The start flow policy for Alpha83's own privileged
server: pairing, connect, starter, restart, and the
launch auto-start, as one-job files under
`src/flow/`, with the policy in `src/policy.rs`.

The server itself is the 0.36.59 release's module of
the same number on its own branch; at landing the
two halves of this crate join (see
docs/DRIFT-0.36.60.md for the join map). This half
owns the flow shapes and the policy; the shell
(Java) owns the sockets, the pairing exchange, and
the processes.

Rules that live here:

- The pairing code is a credential. It never
  appears in a diagnostic line, a telemetry event,
  a capture, or a fixture.
- The server auto-starts at app launch from the
  persisted pairing, verified by a tiny check
  (David's order, 2026-12-26). The manual flow is
  the recovery path when the check fails.
- The level shown is the level the server's own
  check reported, never a stronger claim.
- Ports, timeouts, the server entry, and the
  server process name are named settings in
  core/01-config, carried in as `PrivilegeConfig`.
