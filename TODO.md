# TODO

This file is a pointer now. It used to hold the Phase 0 and
Phase 1 checklists. Every item on those lists has shipped: the
app is at the version named in app-android/VERSION, the Rust
core modules are built and in daily use, the Java shell hosts
the core and shows chat, and the on-device proof the old list
asked for has been run many times over by the owner on his own
phone. Keeping the old checklists here made the front door
describe a scaffold that no longer exists, so they are retired.

Live work lives in two places, and only there:

- `docs/HARNESS-PLAN.md` is the plan: the phases in order,
  with the gate that proves each phase.
- `docs/PARITY-LEDGER.md` is the parity record: every open
  gap against the original app, with its status (OPEN, CLOSED
  with its release, or PHONE-PROOF). If work is open, it is
  open there, by item number.

One still-open item from the old list, named so it is not
lost: the local API (old Phase 15). It still waits for the
owner's go. Its named home is the placeholder crate
`core/17-local-api`, which serves nothing yet, and its plan
step lives in docs/HARNESS-PLAN.md. Nothing else from the old
TODO remains open as written; later phases named there
(voice, perception, actions, approvals, skills, memory, Pros,
Crews, cloud brain) are built and tracked in the ledger.
