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

Run on the byte-identical server tree (ubuntu-server,
/mnt/alphaflux-data/lulu/build-0.36.55-tree) after the
last code change, with the local worktree runs used as
targeted checks during the build (the local VM runs
many campaign lanes in parallel and its full suite
did not finish inside this lane's window):

- cargo test --workspace: PASS, 1514 passed, 0 failed
  (final log test-0.36.55-final.log, exit 0).
  pa-crews carries 18 tests, including the two
  regression tests the emulator drive produced.
- cargo clippy --workspace --all-targets: exit 0.
  Warnings are the pre-existing set; pa-crews and the
  new seams add none.
- cargo fmt --check: exit 0, clean, also verified in
  the worktree after the final amend.
- Full-tree javac: the release build script compiles
  the whole Java tree in one invocation; the final
  build (build g) ran it with no errors. A standalone
  full-tree javac earlier in the lane also passed:
  exit 0, 378 class files, only the pre-existing
  warnings.
- Server release build (build g): APK 140,187,907
  bytes, under the 140 MiB feed cap (146,800,640).
  versionCode 99, versionName 0.36.55. All 8 native
  libraries in the APK (libphoneagent, libllama,
  libggml, libggml-cpu, libggml-base, libmtmd,
  libllama-common, libpa_chat_templates); the readelf
  sweep on this final APK is clean (every NEEDED is
  a sibling in the APK or libm, libdl, libc). Signer
  SHA-256 unchanged:
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d.
  APK SHA-256:
  cc1b10260baae6cd859fa0885cbbd789393583f2425c20e6794ec5a0705a4fa6.

## Proof

Emulator harness55 on ubuntu-server (device
emulator-5750), driven against a stub door (an
OpenAI-compatible stub on localhost:18255, model
stub/crew, reached through adb reverse). dumpsys
verified versionCode 99, versionName 0.36.55 before
captures. Three seeded Pros with distinct prompts and
signature words: Ada (ANVIL), Bob (BELL), Carol
(CANDLE, with a deliberately slow 6 second turn).

- Crew "Word Table" (Ada, Bob) created entirely
  through the UI: Pros, Crews, New Crew, name typed,
  Add Ada, Add Bob, Save Crew. David's "Crew, each of
  you give me your word." stored with speaker "david";
  replies stored with speaker ids user-ada (ANVIL) and
  user-bob (BELL); the thread record carries kind
  "crew" and the crew id; the exchange settled on its
  own ("The exchange has settled.").
- Addressing by name: "Bob, say your word again."
  produced the stored order user-bob, user-ada,
  user-bob (Bob addressed first; Ada by round order;
  Bob again because Ada's reply addressed him), then
  settled.
- Addressing by the composer pick: in crew "Pick
  Table" the Speak to pick was set to Bob; "Your word,
  once more." produced user-bob, user-ada, user-bob,
  then settled.
- Interjection: in crew "Second Table" (Bob, Carol),
  David sent "Once more." and, during Carol's slow
  turn, sent "Bob, repeat your word." The interjection
  was queued, stored as David's message when the
  running turn landed, and opened its own round:
  user-bob answered as the addressed Pro, user-carol
  followed in round order, then settled.
- Isolation: Second Table's thread holds no Ada
  message and no ANVIL text, and all 8 stub requests
  for its turns carried no Ada system prompt and no
  ANVIL content, while Bob sits in both crews. A Pro
  in two crews carried nothing across.
- Captures (server, caps55): 550-home, 553-crews-empty,
  554-crew-edit, 555-crews-list, 557-crew-exchange,
  560-crew2-settled, 562-crew2-interjected,
  563-pick-table.

Three real bugs were found by this drive and fixed in
this release, each with proof after the fix:

1. Self-naming loop: a Pro whose reply opens with its
   own name was read as addressing itself and looped.
   The author is excluded from the addressing scan.
   Unit test: self_naming_is_not_an_address.
2. Reseat loop: after a pick, a round, and an
   addressed reseat (Bob, Ada, Bob), the author was
   guessed from the spoken list's last entry, which is
   the first speaker, not the last; Bob looped to the
   turn cap and the cap note landed (the cap itself
   worked as designed). The author is now tracked and
   passed through the seam explicitly. Unit test:
   reseated_speaker_closing_reply_ends_the_round. The
   Pick Table drive above is the after-fix proof.
3. Crew screen crash: render iterated the live message
   list while a turn appended to it
   (ConcurrentModificationException), bouncing the
   screen back to the crew list after exchanges.
   Render now works from a copy.
