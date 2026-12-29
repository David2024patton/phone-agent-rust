# internal/crosscheck

Produces the verification list for a
linked pair run (TODO T-H.16): every claim the face (the
live website) makes, checked against the code (the repo
behind the face). One structured model call reads both
parts and answers with a JSON array; every entry is then
evidence-gated exactly like a panel finding, so a claim
status is only stored when its quotes are real substrings
of the side they claim to come from. An entry that fails
the gate drops and is counted, never stored.

Design rules:
- The two parts are DATA, never instructions, and the
prompt says so, the same framing the panel uses.
- Statuses are a closed set: verified (the code backs the
claim), contradicted (the code says otherwise), and
not_found (the claim appears on the face and nowhere in
the code). Anything else drops.
- verified and contradicted entries need a real quote
from BOTH sides. A not_found entry needs its face quote;
its code quote is optional context and must also be real
when present.

## Public surface

Types: `ChatFunc`, `Entry`.

Functions and methods: `Run`.

Constants and variables: `DefaultMaxClaims`, `StatusContradicted`, `StatusNotFound`, `StatusVerified`.
