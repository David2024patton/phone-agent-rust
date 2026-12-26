# DRIFT 0.36.55: crews, the core (Phase 22)

## What shipped

Phase 22 Steps 2, 3, and 4 as one release, the crews
core. David's shape, in his words: a crew is just a
bunch of Pros together in a group.

- The crew store: a new crate, core/29-crews
  (pa-crews), with one job per file. `crew` holds the
  Crew record (id, name, member Pro ids in listed
  order, join records, timestamps), its JSON wire
  shape, and validation with plain words rejections.
  `store` holds the crew store file (crews.json,
  beside pals.json, same format discipline: temp file
  plus rename, corrupt reads as empty with a note).
  `exchange` holds the pure exchange rules.
- The crew surface: CrewsActivity (the list),
  CrewEditActivity (name, add, remove, reorder; the
  listed order is the table order), and
  CrewChatActivity (the crew thread). The Pros list
  gains a Crews button. Deleting a crew deletes the
  crew record and its crew threads only; the Pros and
  their solo threads are untouched, and a Pro can sit
  in several crews at once.
- Crew threads: thread records carry kind "crew" and
  the crew id (app-core threads summaries carry both,
  defaulting to a plain chat), and every message in a
  crew thread stores its speaker: "david" for David,
  the speaking Pro's id for a Pro. Solo threads write
  no speaker field and keep their exact prior shape.
- The exchange driver: CrewExchangeDriver in the
  shell, beside ChatRunner. It holds no brain of its
  own. Per turn it stamps the speaking Pro onto the
  thread through Pals.applyPal (the same seam a solo
  chat uses), loads that Pro's own brain when it names
  one, and runs one ChatRunner crew turn
  (runCrewTurn), which resolves the Pro's prompt
  block, tool set, thinking level, knowledge, and
  memory mode through the existing seams and stores
  the reply stamped with the speaker's Pro id. Other
  Pros' words ride the history prefixed with their
  names, so the speaking Pro can tell the table apart.
- Addressing and isolation: the core's exchange rules
  settle who speaks next. A Pro addressed by name in
  the last reply speaks next (full mesh). Unaddressed
  turns go round in listed order among Pros who have
  not spoken since David's last message; a full round
  with no addressing is the natural close. Addressing
  resolves only among crew members, so a name outside
  the crew never resolves and the outsider never
  speaks: isolation is by construction, not by a check
  that can be skipped. David addresses one Pro by name
  in his message or by the composer pick, or the whole
  crew, and interjects at any time; David is unbound.
- Stopping and the cap: David's Stop ends the exchange
  between turns. The named setting
  crew_exchange_max_turns (default 40) caps Pro turns
  in one exchange, a count and never a clock; reaching
  it writes the crew_cap_note setting's text into the
  thread as a system message, never silently.
- Tools and approvals ride the per-turn machinery:
  the speaking Pro's snapshot carries its own tool set
  and strictness, so the ladder applies per Pro at its
  own rung, and one Pro's tool set never widens
  another's, exactly as the 0.36.15 restriction
  settled for solo chats.
- Skill access (addendum one): the Pal record gains
  skillAccess, a mode ("chosen", the default, or
  "library") and a chosen list keyed by name plus
  source. An empty chosen set means snapshots only,
  which is today's behavior, and records written
  before the field existed load with the default.
  pa-pals answers the reach rule
  (reachable_library_skills): the tool set ceiling
  first, then live state (disabled or unapproved
  skills are refused in both modes), then the mode.
  The prompt block states the reach, and the Pro
  editor carries a Skill access section (mode toggle
  plus the chosen list).
- Memory (Step 4): the memory store gains a
  speaker_pro_id column (in-place migration; existing
  rows read as solo). add_with_speaker records the
  speaking Pro and the crew thread on memories saved
  from a crew exchange (nativeMemoryAddCrew), the
  memory list JSON carries the speaker, and
  select_recall_filtered applies a visibility
  predicate built from pa-crews memory_visible_to:
  the speaker, or a member whose join point is at or
  before the save, and nobody else.
- Settings, all in core/01-config, nothing hard
  coded: crews_enabled (default on), crew_min_members
  (2), crew_max_members (16), crew_name_max_chars
  (60), crew_max_crews (32), crew_exchange_max_turns
  (40), crew_cap_note, crew_david_label,
  crew_address_all_label, crew_pull_in_mode ("ask"),
  pro_creation_mode ("ask"). The shell reads them
  through nativeCrewConfigJson.
- Diagnostics and telemetry: every rejection and
  store problem is a plain words note through the app
  diag channel; the shell pulses crew event names
  (crew_created, crew_saved, crew_deleted,
  crew_message, crew_cap_reached) through
  Core.nativePulse to the Beacon collector, event
  names and diag notes only, never chat content.

## Left for the next two releases, by design

- Pull-ins and the master Pro list (0.36.56): the
  crew record already carries join records with a
  source ("editor" today, "pull_in" accepted by
  validation), the join point already bounds memory
  reach, and crew_pull_in_mode already exists with
  its "ask" default. That release adds the request
  flow and the roster surface; no record change is
  needed.
- The Pro creation skill (0.36.57): pro_creation_mode
  already exists with its "ask" default, and created
  Pros land in the Pal store like any other, so they
  appear on the master list and seat through the
  editor or pull-ins with no crew change.
- Crew memory recall in the live turn path: the
  store column, the save seam, the filtered recall,
  and the visibility rule are in and unit-proven.
  ChatRunner's plain recall block still runs unscoped
  in crew turns in this release; wiring the filtered
  recall into the crew turn's history assembly is the
  remaining Step 4 seam, stated here rather than
  implied done.
- The live library load path for skill access: the
  reach rule is settled in the core and stated in the
  prompt, and snapshots load as before. Routing an
  actual library skill load through the reach rule
  inside the agent loop's skills family is the
  remaining addendum one seam, stated the same way.

## Parity ledger

This release closes no parity ledger item and does
not edit the ledger count. PARITY-LEDGER.md is
untouched.

## Gates

PENDING

## Proof

PENDING
