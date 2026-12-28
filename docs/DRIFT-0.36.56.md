# DRIFT 0.36.56: master Pro list and crew pull-ins (Phase 22 addendum two, part 1)

## What shipped

Phase 22 addendum two, part 1, built on the phase1-chat-apk HEAD
(0.36.33). The crews core (0.36.55) is not in this tree; the roster
and pull-in machinery is built against the Pro store and a crew
seam defined in this release, so the two combine at landing. The
join points are listed below.

### The master Pro list (roster)

- New module `core/15-pals/src/roster.rs`: a roster entry is id,
  name, avatar, and description ONLY. The type has no soul fields,
  so the privacy boundary is structural, not a filter: a Pro's
  persona, instructions, examples, thinking habits, provider,
  model, knowledge, and skills cannot ride the roster because the
  fields do not exist on it. Tests pin the wire shape at exactly
  four JSON keys and assert soul marker strings never appear in
  the roster JSON or the prompt block.
- The roster is exposed to a Pro's prompt context in solo and
  crew work alike: `ChatRunner.buildHistory` appends the roster
  block to the lead whenever the thread runs under a Pro. The
  block is headed "Pros on this phone", marks the viewer "(you)",
  and states in plain words that the list is awareness, not a
  channel, plus how a pull-in is asked for.

### Pull-ins

- New crate `core/29-crew-roster` (pa-crew-roster), three modules:
  - `crew.rs`: the seam. `CrewRecord` (id, name, member ids) and
    `CrewEvent` (seq, kind, actor, target, text, reason, at_ms),
    plus the `CrewStore` and `CrewThreadLog` traits the crews
    core store will implement at landing.
  - `pullin.rs`: the pull-in rules. `request_pull_in` validates
    the roster switch, crew existence, requester membership,
    target on the roster and not already a member, a non-blank
    reason under the named cap, no duplicate pending request,
    and the pending cap. `settle_pull_in` seats the Pro and
    records a join event on approval, or records a refusal
    event. The governing setting is `crew_pull_in_mode`: the
    exact value "auto" seats at once with a join event; any
    other value (default "ask") records a request event and
    waits for the user's tap.
  - `scope.rs`: the join-scoped recall floor (a pulled-in Pro
    recalls crew exchanges from its join event onward, founding
    members from the start, a removed Pro nothing), the recall
    slice helper, and `resolve_addressee`, which resolves named
    speakers to crew members only (the crew isolation rule).
- `json_store.rs` is a JSON file store implementing both seam
  traits for this branch, so every rule above is exercised end
  to end at the store level by tests today. It retires at
  landing when the crews core store implements the traits.
- Event kinds recorded in the crew thread: `pull_in_request`,
  `pull_in_refused`, `crew_join`. Beacon pulse names ride the
  outcome JSON back to the shell: crew_pull_in_requested,
  crew_pull_in_joined, crew_pull_in_approved,
  crew_pull_in_refused, crew_pull_in_no_pending,
  crew_pull_in_refused_request.

### Settings (core/01-config, all named, nothing hard coded)

- `crew_pull_in_mode`: String, default "ask".
- `crew_roster_enabled`: bool, default true (the roster switch).
- `crew_pull_in_reason_max_chars`: u32, default 500.
- `crew_pull_in_pending_max_per_crew`: u32, default 8.

### Shell face

- `app-core/src/crew_roster_jni.rs`: ten JNI exports on the Java
  class `Crews` (roster JSON, roster prompt block, config JSON,
  crew save/read, thread events, pending pull-ins, request,
  settle, recall floor), backed by the JSON crew store at
  files_dir/crew-link.json beside pals.json, gated by
  pals_enabled and crew_roster_enabled, with diag notes on every
  refusal and a `crew_roster_built` note on every roster build.
- `app-android/.../Crews.java`: the thin Java face; outcomes
  carry the Beacon pulse event name and the shell fires it
  through Core.nativePulse. Diag notes only, never chat content.

## Proof

- Server gates on the byte-identical tree: cargo test
  --workspace 1513 passed, 0 failed; clippy --workspace
  --all-targets clean; cargo fmt --check clean. Local full-tree
  javac: exit 0, 372 class files, warnings only (log read
  directly, never piped).
- Server release build: final APK 140,183,811 bytes (under the
  146,800,640 cap), sha256
  68871841aab3a09e08823ab4bf86ac50dbb2225e3bcd26753befe046f8226db0,
  versionCode 100, versionName 0.36.56, signer SHA-256
  175b1863... unchanged, all 8 native libraries present,
  readelf sweep clean (ELF64 AArch64, no TEXTREL), all ten
  Crews JNI symbols present in the shipped libphoneagent.so.
  (A first build, sha256 f42213bf..., passed the same checks;
  one diag note was then added to the roster prompt-block path
  and the APK was rebuilt, reinstalled, and re-proven below.)
- Emulator (own AVD clone harness56, port 5730): dumpsys showed
  versionCode 100 / versionName 0.36.56 before captures. Drove
  onboarding, opened the Pros list (built-in Aide, Coder,
  Researcher), started a chat under the Aide Pro, connected a
  stub OpenAI-compatible provider (Custom endpoint), and sent a
  message. The request that reached the stub carries the roster
  block ("Pros on this phone": Aide (you), Coder, Researcher)
  in the system lead, and a grep of the captured requests proves
  the privacy boundary on the real wire across both turns sent:
  roster block present twice, Aide's own system prompt present
  twice, Coder's and Researcher's system prompts absent
  entirely. The app diag log records "crew_roster_built: 3
  entries on the master Pro list" for the turn.
- Pull-in mode behavior, request recording, refusal recording,
  join scoping, and addressee isolation are proven at the store
  level by the pa-crew-roster test suite (21 tests) plus the
  pa-pals roster tests and the pa-config defaults test.

## Crews-core join points (for the landing finisher)

1. The crews core store implements pa-crew-roster's `CrewStore`
   and `CrewThreadLog` traits; `JsonCrewStore` and
   files_dir/crew-link.json retire. The JNI layer and the Java
   face do not change: they already speak only the traits.
2. Crew threads in the real thread store carry pull-in events
   under the kinds `pull_in_request`, `pull_in_refused`, and
   `crew_join`, with seq assigned by the thread log append.
3. The crew exchange driver (Phase 22 step 3) resolves named
   speakers through `scope::resolve_addressee` so a Pro outside
   the crew is never addressed or heard (isolation).
4. Crew memory reads and writes (Phase 22 step 4) go through
   `scope::recall_floor` / `scope::recall_slice`, so a pulled-in
   Pro recalls only exchanges from its join event onward.
5. The user's tap surface for a pending pull-in calls
   `settle_pull_in` (JNI `nativeSettlePullIn` exists); approve
   seats and records the join, refuse records the refusal.
6. Crew turns ride the same `ChatRunner.buildHistory` assembly
   the solo path uses, so the roster block lands in crew prompt
   context with no further wiring.

## Landing addendum (0.36.56 finisher, 2026-12-27)

The join landed on the rebased tree (base 85d7b57, the
0.36.55 finisher records on top of merge e3f8627). The
pre-stage claim was verified by hand before the rebase:
the landed 0.36.55 tree's crews, memory, and pals
content is byte-identical to the pre-gated tree c5d54c4
(zero diff in core/29-crews, core/14-memory,
core/15-pals, crews_jni.rs, memory_jni.rs), so the
rebase met only mechanical unions (VERSION, the lib.rs
module doc, CHANGELOG), resolved by rule. Records by
rule: versionCode 101 (last published 100 plus one),
the 0.36.56 CHANGELOG entry at build 101, the ledger
taken whole from the base (this release closes no
item; open count stays 55).

Join points, as landed:

1. DONE. New app-core module `crew_link`: `CrewLinkStore`
   implements pa-crew-roster's `CrewStore` and
   `CrewThreadLog` over the crews core's stores. Crew
   records ride pa-crews' `crews.json` store; a seam
   write upserts one crew preserving its join records
   and creation stamp, and a member seated by the write
   gains a join record with source "pull_in" and the
   seating time. Writes pass pa-crews' validated save,
   so a record the crew rules reject is refused with
   its reason. `JsonCrewStore` and `crew-link.json` are
   retired (the module is deleted; the pull-in tests
   now run against an in-memory seam store, and the
   adapter carries its own end-to-end tests over the
   real stores: seed, ask, pending, settle, seat, join
   record, recall floor).
2. DONE. Pull-in events ride the real thread store as
   note messages in the crew thread: role "system" (the
   crew surface renders the line with no speaker
   label), the kind under `kind`, the actor under
   `speaker`, the second Pro under `targetId`, the
   reason under `reason`. An event's `seq` is its
   position among the thread's event messages; talk
   messages carry no `kind` and never enter the
   numbering. ChatStore round-trips the three event
   fields, so a Java-side thread save keeps the record
   whole.
3. DONE by construction, now stated twice on purpose:
   the exchange driver's seats are the crew's members
   only, and `crews_jni`'s next-speaker seam passes the
   settled speaker through `resolve_addressee`, so a
   name outside the crew can never resolve.
4. DONE at the seam level: `nativeRecallFloor` answers
   from the real thread's events through the adapter,
   and the crews core's memory rule reads the same join
   point from the crew record's joins, which the
   adapter now writes for pull-ins (source "pull_in").
5. The natives stand (`nativeSettlePullIn` exists and
   runs the joined seam), but no shell surface calls
   the pull-in face yet: there is no tap surface for a
   pending pull-in in the crew thread screen, and no
   surface raises a request. Building that surface is
   follow-on work, not part of this release's scope as
   parked; the end-to-end drive through taps is
   therefore PHONE-PROOF below.
6. DONE (unchanged): crew turns ride
   `ChatRunner.buildHistory`, which already appends the
   roster block.

Hand verification on the rebased tree: the roster
entry carries id, name, avatar, and description only
(the type has no other fields); exactly one
`crew_pull_in_mode` definition stands in settings.rs
with the "ask" default (the pre-stage duplicate did
not return); Crews.java carries both the crews core
face and the roster face whole.

### PHONE-PROOF: the pull-in drive

Seam-level proof stands in the gate run (the
`crew_link` adapter tests drive request, pending,
settle, seating, the join record, and the recall floor
end to end over the real crew and thread stores). The
live drive in a crew thread on the phone is owed, and
needs the tap surface first. End-test steps once a
surface exists (or for any interim build that wires
one): open a crew thread with two Pros, have a member
Pro ask to pull in a third Pro by name with a reason,
confirm the request line appears in the thread and the
request waits, tap approve, confirm the join line
appears, the third Pro speaks in the thread, and its
recall starts at the join (it cannot quote the talk
before it). Refusal leg: raise a second request, tap
refuse, confirm the refusal line is recorded and the
Pro never speaks.

## Honest gaps

- No crew UI exists on this branch (crews core is 0.36.55), so
  pull-ins are proven at the store level only. The end-to-end
  pull-in drive (Pro asks in a crew thread, user taps, Pro
  joins, recall starts at the join) is a landing-time proof
  obligation once 0.36.55 and this release are on one tree.
- The built-in Pros ship with empty description fields (their
  data predates the description field), so on a fresh phone the
  roster block lists their names with no description text. The
  roster carries the description whenever the record holds one
  (proven by tests with described Pros, and by the wire format);
  filling in the built-in descriptions is a data edit owned by
  whoever next touches the built-in Pro data.
- Emulator incident, disclosed: port 5680 was already another
  lane's emulator (harness47). My first launch attempt collided
  with it and I installed this APK over that emulator's installed
  app (install -r, data kept) before noticing. I relaunched on
  port 5730 as harness56 and did all proof there. The other lane
  can reinstall its own build; no data was wiped.
- Local full-tree javac passed on this VM (exit 0, 372 class
  files, warnings only). Local cargo gates on this VM were
  still crawling under the shared campaign load at park time;
  the authoritative full cargo gates are the server runs on
  the byte-identical tree above.
