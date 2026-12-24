# PHASE 22: Pros and Crews

Written 2026-12-24, at David's word, the same day
Phase 21 put Code and Assistant on the books. His
order: "Instead of Pals, name it Pros. We also need
Crews. So you can put multiple pros into a crew so
they can talk to each other etc."

Two decisions land here. First, the Pal is renamed
Pro, visible names only, the same treatment the Chat
mode gets in Phase 21 and the app itself got in
0.31.0. Second, a new piece of machinery: a Crew, a
named group of two or more Pros who hold a
conversation together, with each other and with
David, each speaking from its own brain, prompt,
knowledge, and memory.

This phase is a spec. It builds nothing by itself.
Each step below is its own release when built, gated
the way every phase in docs/HARNESS-PLAN.md is
gated: named settings in core/01-config for every
value, debugging, linting, and telemetry from birth
in every module touched, and a proof on a real
surface before the step is called done. Design
points David did not speak to are settled below as
defaults and flagged as defaults; he can change any
of them and the spec changes with his word.

## What already exists, and what this phase rides

- The Pal: core/15-pals. One Pal record carries a
  stable id, a display name, a brain (provider_id and
  model_id, empty meaning the global default brain),
  a system prompt, a tool set name, an approval rung
  (strictness, 0 to 3 on the ladder scale), an
  avatar, a description, persona text, a thinking
  level, capability names, a memory mode, a shared
  history flag, up to four conversation starters,
  its own knowledge files, and skill snapshots. The
  built-in presets ship in builtins.rs: Aide, Coder,
  and Researcher. The shell surfaces are PalsActivity
  (the list), PalEditActivity (the editor), and the
  Pal picker in chats; a chat thread carries a
  palSnapshot of the Pal it runs under.
- The plain conversation loop: ChatRunner in the
  shell. It schedules turns for one chat thread under
  one Pal, appends and saves messages through
  ChatStore, and drives the screen through its UI
  seam. Stored messages carry a role (user or
  assistant), text, a timestamp, and attachment
  media. Thread records carry no kind field today and
  messages carry no speaker field today; both facts
  matter below and are named where the spec adds
  them.
- Memory: core/14-memory, the sealed store. A memory
  row carries its kind, its text, the chat it was
  saved from, and how it arrived. It carries no Pal
  owner id today; the Pal's memory mode and shared
  history flag are what scope recall. This matters
  for the crew memory rule below and the gap is
  named there.
- The approvals ladder: core/12-approvals, with the
  BLOCKED floor under every rung. A Pal's tool set
  resolves live into the tool families a run offers
  (core/15-pals resolve), and the 0.36.15 restriction
  made a Pal's tool set a hard ceiling on both the
  agent loop and the plain chat loop.
- Phase 21: the Assistant is the active Pal's face.
  From this phase on, every "Pal" in
  docs/PHASE-21-ASSISTANT.md reads as "Pro": the
  brief speaks as the active Pro, jobs run under the
  active Pro, drafts are credited to the Pro that
  made them. Phase 21's text is not rewritten; this
  paragraph is the reading rule.

What this phase adds, named honestly: a small crew
store (crew records only), a crew kind on thread
records, a speaker Pro id on stored messages in
crew threads, and one small exchange driver that
sequences turns across Pros. Memory needs one
scoping addition for the crew memory rule. Nothing
else is new; brains, prompts, tools, the ladder,
and the thread store are the ones already in the
tree.

## Step 1: the Pros rename

Every user-visible place that says Pal says Pro:

- The list and editor surfaces: PalsActivity and
  PalEditActivity wording, the editor's field labels
  and help text, the picker rows in chats.
- The built-in presets: Aide, Coder, and Researcher
  ship as built-in Pros, named as Pros wherever the
  UI describes what they are. Their preset names
  themselves do not change.
- Settings rows, empty states, starters and
  first-run text, and any help text that names the
  Pal as a feature.
- Phase 21's surfaces when they land: the brief,
  jobs, and drafts credit the active Pro.

The rename is visible names only, on the 0.31.0
precedent: the pa-pals crate name, class names
(PalEditActivity stays PalEditActivity in code),
stored keys, settings keys, and the Pal data format
do not change. A Pro saved before the rename is the
same record after it, byte for byte. A find-and-prove
pass over the shell's strings is part of the step:
any user-visible "Pal" naming the feature that
survives the pass is a defect in the step, and any
"Pal" that is part of another word or a code name
is left alone and listed in the release record.

The rename is its own small release. It may ship
with Phase 21 step 1 (the two renames are one kind
of work and one string sweep can cover both), ahead
of it, or after it, at David's call.

Gate: the release ships with a string sweep record
in its DRIFT file, and emulator captures of the Pro
list, the Pro editor, and the chat picker showing
the new wording at phone width.

## Step 2: crews, the store and the surface

A Crew is a named group of Pros. The defaults in
this step are defaults David can change:

- Membership: a crew holds two or more Pros
  (default minimum, from David's words: multiple
  pros in a crew). A crew record holds its name and
  its member Pro ids in a listed order. That order
  is the table order Step 3 uses for unaddressed
  turns, and reordering members in the editor is
  how the order changes.
- One surface: crews are created and edited in one
  place on the Assistant side (the crews list and
  the crew editor): name the crew, add Pros, remove
  Pros, reorder them. A Pro can belong to several
  crews at once.
- Membership is not editing: adding or removing a
  Pro changes the crew record only. It never opens,
  copies, or alters the Pro itself, and removing a
  Pro from a crew deletes nothing of the Pro's.
- The crew store is the one new persistence this
  step adds: crew records in the shell's store
  layer, beside the Pal store, in the same format
  discipline. Deleting a crew deletes the crew
  record and its crew threads (Step 3), nothing
  else; the Pros and their own threads are
  untouched.

Gate: emulator drives that create a crew of three
Pros, add a fourth, remove one, reorder the list,
and find the same records after a force-stop and
relaunch; a drive proving one Pro sits in two crews
at once with both crews intact; a delete drive
proving the Pros and their solo threads survive.

## Step 3: crew conversations

A crew conversation is a conversation with the
whole table. It is its own thread kind, and one
small driver runs the exchange:

- The thread kind: crew threads are thread records
  carrying a crew kind marker and the crew id, in
  the same thread store ChatStore already keeps.
  Every message in a crew thread stores its
  speaker: David, or the speaking Pro's id. The
  speaker Pro id on stored messages is an addition
  to the message shape and applies to crew threads;
  solo threads keep the shape they have. A crew
  thread reads back exactly: who said what, in
  order, after any relaunch.
- The driver: ChatRunner runs one Pal per thread
  today, so a crew exchange needs one new piece, a
  crew exchange driver in the shell beside
  ChatRunner. It holds no brain of its own. For
  each turn it resolves the speaking Pro the same
  way a solo chat does (the Pro's brain, system
  prompt, tool set, thinking level, knowledge, and
  memory, through the same seams ChatRunner uses),
  runs that one turn, stores the reply under that
  Pro's id, and picks the next speaker by the
  addressing rules. The per-turn machinery is the
  existing one; the driver is sequencing and
  bookkeeping only.
- Each Pro speaks as itself: its own brain (its
  provider and model pick, or the default brain
  where the Pro carries none), its own system
  prompt, its own knowledge files, and its own
  memory recall. A crew never blends its Pros into
  one voice, one prompt, or one memory. On screen
  each reply carries its Pro's name and avatar, the
  way a group conversation names its speakers.
- Addressing: David can address the whole crew or
  one named Pro, by name in the message or by
  picking the Pro in the composer (the driver
  supports both; the named form in text is the one
  that must work, the picker is presentation). A
  Pro can address another Pro by name in its reply,
  and that is how Pros talk to each other: an
  addressed Pro speaks next. Turn order follows who
  was addressed. When a turn addresses nobody, the
  next speaker is the next Pro in the crew's listed
  order who has not spoken since the last David
  message, and the table goes round in that order.
- Stopping: an exchange runs until David stops it
  (the same stop control a solo chat carries) or
  the Pros reach a natural close, meaning a full
  round of the table in which no Pro addresses
  another Pro or David and no Pro adds anything
  new. There is no time limit on an exchange, per
  David's standing rule. One safety bound exists
  and it is a count, not a clock: the named setting
  crew_exchange_max_turns in core/01-config caps
  the turns in one exchange, default 40. Hitting
  the cap stops the exchange and writes a plain
  note into the thread saying the turn cap was
  reached and the exchange stopped there; it never
  stops silently and never trims the record.
- Where crews live: the Assistant side is the
  crew's home. Crews are listed, opened, and spoken
  with there, as the Assistant with several faces.
  Handing a crew a task in the Code sense happens
  only through the existing run machinery: a crew
  exchange is conversation, and any work a Pro does
  in the world during it rides Step 4's gates, not
  a second agent loop built for crews.

Gate: emulator drives on a fixture door where each
Pro's brain is a distinguishable stub: a crew of
three where David addresses one Pro and that Pro
answers; a drive where one Pro addresses another
by name and the addressed Pro speaks next; a round
the table drive showing listed order; a natural
close drive; a cap drive with the setting lowered,
showing the plain note in the thread; a relaunch
drive showing the thread reading back with speakers
intact. The first real crew conversation on David's
phone, with his real Pros on their real brains, is
a closing proof and is his to give.

## Step 4: tools, approvals, and memory inside a crew

A crew changes who is talking. It changes nothing
about what talking can do:

- Tools: when a Pro in a crew uses tools, that
  Pro's own tool set is the ceiling, exactly as the
  0.36.15 restriction settled for solo chats, and
  the tool families install per speaking Pro, per
  turn. One Pro's tool set never widens another's.
- Approvals: the approvals ladder applies per Pro,
  at that Pro's own rung. An approval ask raised
  inside a crew exchange names the Pro asking, so
  David always knows whose hand is up. The BLOCKED
  floor holds under every Pro at every rung, and a
  standing approval David granted a Pro covers that
  Pro in a crew exactly as it does solo, and no
  other Pro.
- World action: crew talk is conversation. Anything
  a Pro would do in the world (a send, a write, a
  forge action) goes through the same gates as the
  same act in a solo run: the ladder, the two-stage
  grants on forge writes, and Phase 21's drafts rule
  where an outward action is prepared and held.
- Memory, the rule: each Pro's memory learns only
  from exchanges it took part in. A Pro that sat in
  a crew exchange can recall what was said in it,
  under its own memory mode; a Pro that was not in
  the crew recalls nothing of it, and no Pro's
  memory absorbs another Pro's solo conversations
  through a crew. The gap, named honestly: a memory
  row today records the chat it came from and
  carries no Pro id, and recall scoping rides the
  Pal's memory mode rather than a per-row owner.
  This step carries the one memory addition the
  rule needs: memories saved from a crew exchange
  record the speaking Pro's id and the crew thread,
  and recall for a Pro reaches crew memories only
  where that Pro is the recorded speaker or a
  listed member of that crew thread's crew. Solo
  memory behavior is unchanged.

Gate: emulator drives where a fenced tool call
inside a crew exchange raises an approval ask
naming the right Pro and stops at that Pro's rung;
a drive where one Pro's narrow tool set refuses a
call another Pro in the same crew is allowed; a
memory drive where a fact stated in a crew exchange
is recalled later by a member Pro and is not
recalled by a Pro outside the crew.

## Order and honest limits

- This phase queues behind the parity campaign and
  behind Phase 21, in the plan's order, unless David
  pulls it forward. Step 1, the Pros rename, is the
  exception: it is small and may ship ahead, with or
  ahead of Phase 21 step 1, at his call. Steps 2, 3,
  and 4 ship in that order, each its own release,
  each gated as written above.
- Crews are not a group chat with other people. No
  person joins a crew; every speaker besides David
  is one of his Pros, on his phone. Talking with
  other people and their Muses is the Muse
  Network's world, not this app's, and nothing here
  builds a door to it.
- Crews are not subagent spawning. A crew exchange
  is a conversation among named Pros in one thread,
  not a run handing work to child runs. Child runs
  remain the separate recorded remainder they
  already are (the run record's children fields,
  still unpopulated because no child-spawning
  mechanism exists in the app yet), and nothing in
  this phase populates them.
- No new connectors are implied. A Pro in a crew
  reaches exactly the services that Pro reaches
  solo today; new services arrive by the Phase 12
  order, one at a time, at David's pick.
- No server side is required. Crews live on the
  phone: the store, the threads, the exchange, all
  on device, under the phone-first doctrine.
- Nothing in a crew acts outside the approvals
  ladder. Not a tool call, not a send, not a job a
  Pro talks another Pro into. The ladder and the
  BLOCKED floor are the whole law on outward action,
  exactly as they are today.

## Unlocks

An Assistant that is not one face but a table:
David names a crew for a job, the Pros argue it out
in their own voices and their own knowledge, each
one answerable for its own words, and he can speak
to the table or to one seat at it. Code builds; the
Assistant, now Pros and Crews, runs the day with
more than one mind at the table.

## Addendum, 2026-12-24: employees, full-mesh
crews, skill access, editor input

Written the same day as the phase, hours later,
from David's phone, with screenshots of the New
Pal editor in hand. Four refinements, in his
order: a crew can talk to every Pro; Pros are
specialists (a coding Pro, a Rust Pro, a PHP Pro,
a database Pro, a marketing Pro, a social media
manager Pro); each Pro can have the whole skill
library or only certain skills; and the editor's
text sections should carry a paste button, an
upload file button, and a live token count beside
the maximum, so a user can see the budget and
cannot go over it. The first two below are design
statements and build nothing. The third is a
record field with run-time wiring. The fourth is
a build item of its own.

### Pros are employees

The design intent for a Pro, stated plainly: a
Pro is a specialist employee, not a chat preset.
What makes the employee is its persona, its
instructions, its skills, and its brain, and the
specialty follows from those: a Pro whose
instructions and skills are Rust is the Rust Pro,
whatever its display name says. The editor already
carries most of the makeup (Persona, Instructions,
Brain, Thinking, Knowledge, Tools, Strictness,
Capabilities, Memory mode, Shared history). This
addendum names the two parts of a Pro the phase
had not named:

- Identity: the Pro's name, avatar, and
  description. They live on the record today (the
  Pal struct in core/15-pals) and in the editor's
  Basics section.
- Soul: the Pro's persona plus its instructions,
  the two long-text sections the editor already
  has. Persona is how the Pro talks and comes
  across; instructions are what the Pro is for
  and what it does.

Memory stands as the phase already has it: each
Pro carries its own memory under its memory mode,
and shared memory is the shared memory mode and
the shared history flag, both already on the
record. The built-in Aide, Coder, and Researcher
are generalist employees; the framing expects
David, and later users, to hire specialists by
writing them.

### Crew talk is full mesh

David's sharpening, and it strengthens Step 3
rather than replacing it: in a crew, every Pro can
talk to every other Pro. Pro to Pro addressing by
name, already specced in Step 3, is not a side
path; it is the normal way a crew exchange moves.
Any Pro may address any other Pro, the addressed
Pro speaks next, and the exchange driver routes by
address exactly as Step 3 says. The crew's listed
order still settles only the turns nobody
addressed. Nothing else in Step 3 changes.

### Per-Pro skill access

What exists today, verified in the tree. The
editor's Skills section attaches playbook
snapshots to the Pro: up to six snapshots, 8,000
characters each, 24,000 characters across the Pro
(MAX_SKILLS, MAX_SKILL_CONTENT_CHARS, and
MAX_SKILLS_TOTAL_CHARS in
core/15-pals/src/knowledge.rs, enforced by
Pal::validate). At run time the snapshot names
ride into the Pro's prompt (core/15-pals,
src/prompt.rs) and their texts load through the
skill_view tool; the prompt tells the model that
only these saved skill instructions are available.
Apart from the snapshots, core/13-skills owns the
live library: the catalog across the built-in,
user, and project layers, per-skill enable state,
the approval pins keyed by name plus source, the
grouped index, and the capability router. Today a
Pro reaches the library only through its
snapshots.

The addendum adds one field to the Pro record,
skill access, with two modes:

- Whole library: the Pro may load any skill in
  the library, resolved live at run time through
  the capability router's index. Live means the
  library as it stands when the run starts:
  per-skill enable state and the pins still rule,
  so a disabled skill is not reachable, and a
  changed skill whose new text is unapproved is
  not approved.
- Chosen set: the Pro may load only the library
  skills named on the Pro, keyed by name plus
  source, the way the pins are keyed.

The default is the chosen set, and an empty chosen
set means the snapshots only. That is today's
behavior exactly, so every existing Pro keeps the
reach it has and none gains library access by
surprise when the field lands. Records written
before the field existed load with the default.

How the two roads sit together: a snapshot is
fixed text pinned to the Pro, carried in the
record, the same words on every run until David
edits it. Library access is live reach; nothing is
copied onto the record but the mode and, in chosen
mode, the names. A Pro can carry both: snapshots
for the instructions that must never drift, and
library access for the skills that should stay
current. The tool set ceiling is untouched: a Pro
whose tool set leaves the skills family out loads
no skills at all, by either road, exactly as
prompt.rs rules today.

Gate: core tests pinning the default on old
records and the reach of both modes; emulator
drives where a Pro on the default loads its
snapshot and cannot load a library skill it does
not name, a chosen-set Pro loads its named skill,
and a whole-library Pro loads an enabled library
skill and is refused a disabled one.

### Editor input: paste, upload, and a live
token count

The build item. It touches PalEditActivity, on the
four long-text sections: Description, Instructions,
Persona, and Starters, and it takes the same shape
anywhere else the editor takes long text. Each of
those sections gains three things:

- A Paste button, which fills the section from
  the clipboard. The clipboard's text replaces
  what the section holds. The Knowledge section
  beside these already offers paste and file
  picking for its own adds; this item brings the
  same ease to the text sections, reading the
  clipboard directly.
- An Upload file button, which fills the section
  from a picked text file. Picking reuses the
  editor's own file picker road, the
  ACTION_OPEN_DOCUMENT intent the Knowledge
  section already uses, and reading reuses the
  app's existing text reading, the UTF-8 read the
  knowledge import performs and the same road the
  chat file attach (0.36.22) uses.
- A live count beside the section's maximum,
  showing characters and estimated tokens,
  updated as David types, pastes, or uploads. The
  token figure comes from the harness's own
  estimator, estimate_tokens in core/07-agent-loop
  (the pa-agent-loop crate, src/estimate.rs):
  characters divided by four, rounding up, the
  same estimator the context budgeting code runs
  on. The editor is Java and no seam exposes that
  estimator to the shell today, so this step
  includes one thin native seam for it. The count
  is labeled an estimate, in words, next to the
  number.

The maximum stays the maximum, enforced exactly as
today. The caps are character caps, held in
core/15-pals/src/pal.rs and enforced by
Pal::validate, with the editor's save() refusing
an over-cap section in a plain popup before the
store is reached:

- Name: 60 characters (MAX_NAME_CHARS).
- Description: 240 characters
  (MAX_DESCRIPTION_CHARS).
- Persona: 2,000 characters (MAX_PERSONA_CHARS).
- Instructions: 8,000 characters
  (MAX_SYSTEM_PROMPT_CHARS, the system prompt
  field).
- Starters: four starters, 200 characters each
  (MAX_STARTERS and MAX_STARTER_CHARS).

No token cap exists in the tree today, so the
character cap remains the enforcing limit and the
token count is a gauge, not a second gate. A paste
or an upload that would put a section over its cap
is refused in the plain popup box, with the
section's limit named, and the section keeps what
it held. A picked file that is not readable text
refuses the same way, in the same box. Typing is
never blocked mid-word; the count shows the
approach, and the save refusal stays the backstop
it is today.

This item is its own small release. It may ship
with the Step 1 Pros rename, ahead of the crew
steps, at David's call. Gate: emulator drives of
the editor showing a paste filling a section, an
upload filling a section, the count moving under
typing, paste, and upload, an over-cap paste and
an over-cap file each refused plainly with the
section unchanged, and a Pro saved after a paste
round-tripping through a relaunch. David pasting a
real persona into a Pro on his own phone is the
closing proof, and it is his to give.
