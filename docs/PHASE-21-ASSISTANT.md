# PHASE 21: Code and Assistant

Written 2026-12-24, at David's word, after he read MyCo
(an AI assistant for small businesses that you text like
a person: it drafts everything for the owner's approval,
runs standing jobs on a schedule, and opens the day with
a brief). His order: "Instead of code and chat, let's
have Code and Assistant," and then, "Let's rename and
reshape it into a real assistant. Put that on the
books."

The decision: Alpha83's two modes are Code and
Assistant. The plain conversation side stops being
called Chat, and it stops being only a conversation.
It becomes an assistant in the MyCo sense, built on the
machinery the harness already has: it knows his work
because it holds his runs, his approvals, and his Pal's
memory; it does legwork on a schedule; and nothing it
prepares goes out without his tap.

This phase is a spec. It builds nothing by itself. Each
step below is its own release when built, gated the way
every phase in docs/HARNESS-PLAN.md is gated: named
settings in core/01-config for every value, debugging,
linting, and telemetry from birth in every module
touched, and a proof on a real surface before the step
is called done.

## What already exists, and what this phase rides

Nothing in this phase invents a new engine. The pieces
are in the tree today:

- The two modes themselves: the home screen's mode
  segment in the shell (HomeActivity) offers Code and
  Chat halves, and run environments are labeled "Code"
  or "Chat" (AgentRunner). The plain conversation loop
  behind the Chat half is ChatRunner, with per-chat
  records in the shell's thread store.
- The Pal: core/15-pals. A Pal carries a name, a brain,
  a system prompt, a tool set, an approval rung, its
  own knowledge files (knowledge.rs), and its memory.
  The active Pal already decides how the conversation
  side answers and what it answers from.
- Memory: core/14-memory, the sealed store the Pal
  recalls from.
- The run records: every agent run writes a disk-backed
  record as it goes (RunStore in the shell, fed by
  core/07-agent-loop), with its steps, its state, and
  its terminal report. Since 0.36.11 a run ends only as
  finished, failed, stopped, or interrupted, and an
  interrupted run is detected and named on startup.
- The approvals ladder: core/12-approvals. Four rungs,
  the BLOCKED floor under all of them, the non-waivable
  asks, standing approvals, and the approval log. Forge
  writes already ride it through the two-stage grant in
  the connector crates (core/19-connector-github and
  its siblings).
- Playbooks: core/13-skills owns the SKILL.md playbook
  format, the catalog, the trigger matching, and
  skill_manage. The Playbooks screen in the shell lists
  and edits them.
- Voice out: core/06-voice-out speaks text on request.
- Drafting as a tool result: the Phase 6 chat tools
  already include drafting actions (a drafted email is
  the standing example), which today end at the
  approval ask and go no further if the ask is refused
  or expires.

One piece does not exist yet and is named honestly: the
tree has no scheduler and no schedule store today.
Step 3 adds exactly one small store for job schedules.
That store is the only new persistence this phase
introduces.

## Step 1: the rename

Every user-visible place that names the plain
conversation side as a mode stops saying Chat and says
Assistant:

- The home mode segment: the two halves read Code and
  Assistant.
- The run environment label and every status line that
  names the mode.
- Home and navigation wording, the mode's empty states,
  the conversation side's starters and first-run text.
- Settings rows and help text that name the mode.
- Any place the two modes are named together reads
  "Code and Assistant."

The rename is visible names only, on the 0.31.0
precedent (the Alpha83 rename): internal code names,
class names, stored keys, settings keys, and on-disk
formats do not change. ChatRunner stays ChatRunner in
the code; threads stay threads in the store. Code mode
wording is untouched everywhere. A find-and-prove pass
over the shell's strings is part of the step: any
user-visible "Chat" that names the mode and survives
the pass is a defect in the step, and any "Chat" that
names something else (a single conversation, a chat
tool family) is left alone and listed in the release
record so the line is auditable.

Gate: the release ships with a string sweep record in
its DRIFT file, and emulator captures of the home
segment, the Assistant empty state, and the settings
rows showing the new wording at phone width.

## Step 2: the morning brief

Once a day, at a time held in the named setting
assistant_brief_time (a clock time in 01-config, with
assistant_brief_enabled as its switch, default on), the
Assistant assembles a brief from what it already holds
and presents it as the first card on the Assistant
home. The brief reads only existing stores; this step
collects no new data and watches nothing new:

- Runs: finished and interrupted runs since the last
  brief, read from the run records, each named with its
  outcome and, for interrupted runs, its last step.
- Approvals waiting: asks currently open in
  core/12-approvals, counted and named by kind.
- Standing jobs: jobs due today and jobs that ran since
  the last brief, from the Step 3 schedule store, with
  their outcomes. Before Step 3 lands, this line reads
  the playbook list and reports none scheduled; the
  brief does not wait for Step 3 to ship.
- The day itself: the active Pal's starters for the
  first conversation of the day, offered under the
  brief as they are offered today.

The card speaks in the active Pal's name, because the
Pal is the Assistant's face (see below). A "Read it to
me" action on the card speaks the brief through
core/06-voice-out. The brief is assembled on device
from the stores; if the app is not opened that day, no
brief is owed and nothing is sent anywhere. Opening the
Assistant home after the brief time shows the brief
for that day, marked with its date; it is assembled
once per day, and reassembly is a named action, not a
silent refresh.

Gate: emulator drive with seeded run records, a waiting
approval, and the brief time crossed, showing the card
with the right runs and the right count; a second drive
with an empty store showing an honest empty brief, not
a padded one. The spoken form is proven on David's
phone, where the voice door is real.

## Step 3: standing jobs

A user can tell the Assistant to do a named thing on a
schedule, in the MyCo shape: "every Monday at 8, check
my week and tell me what is waiting." The job is a
playbook with a clock:

- The job body is a playbook in core/13-skills, picked
  from the existing catalog or written as one through
  the existing editor. No second job format is created.
- The schedule lives in the one new store this phase
  allows: job name, playbook reference, schedule (daily
  or weekly, a time, and days where weekly), enabled
  flag, and last-run pointer. Schedule values are named
  settings where they are global (the check interval is
  a 01-config value) and record fields where they are
  per job.
- When a job comes due and the app next runs, the job
  starts as an ordinary agent run under the active Pal,
  producing an ordinary run record. Its outcome surfaces
  in the next morning brief and in the jobs list. A job
  that comes due while the app is closed runs on the
  next opening and says so in its record; this phase
  promises no background execution the phone has not
  granted, and claims none.
- Jobs are listed in one Assistant surface: name,
  schedule in plain words, last outcome, next due. Each
  job can be paused, resumed, and deleted there. Pause
  and delete are the user's acts on his own jobs and
  need no approval; they are recorded in the job store.
- Every job carries the approvals ladder. A job whose
  playbook reaches a step that would send, write, or
  act outside the phone stops at exactly the rung a
  live run would stop at, and the ask waits like any
  other ask. A job never holds a standing approval the
  user did not grant through the ladder's own standing
  approval path.

Gate: emulator drives that create a job in plain words,
see it listed with the right schedule, cross its due
time, and find its run record and its brief line; a
drive where the job's playbook reaches a fenced action
and stops at the ladder; pause and delete drives. The
plain-words creation flow is also a phone proof, in
David's own dictated words, because dictation is how
jobs will actually be given.

## Step 4: drafts held for a tap

When the Assistant prepares an outward action it cannot
complete without approval, the prepared work is stored
as a draft instead of dying at the ask. The MyCo rule,
stated plainly: it drafts, he decides, and no prepared
work is lost.

- What becomes a draft: a message or email the tools
  drafted, a forge write staged through a connector's
  two-stage grant, any outward action whose approval
  ask is refused, expires, or is deferred. The draft
  holds the finished content, its target, the Pal that
  prepared it, and the run it came from.
- The Drafts list lives in the Assistant home, beside
  the brief. Each draft opens to its full content. The
  user can edit the content, approve it, or discard it.
  Discarding is final and is recorded as discarded, by
  him, with the time.
- Approval executes through the existing approvals
  path: approving a draft raises the same ladder
  decision the live action would have raised, at the
  same rung, under the same BLOCKED floor, and the send
  or write runs through the same tool or connector call
  that prepared it. A draft is a held action, not a
  side door around the ladder; there is no path from
  the Drafts list to a send that skips core/12-approvals.
- Drafts carry no expiry of their own in this phase. A
  draft waits until he taps it or discards it. If the
  target has gone stale (a thread closed, a file moved),
  executing the draft reports that plainly and keeps the
  draft, marked with what failed.

Gate: emulator drives that draft an email through the
chat tools, refuse the ask, find the draft intact in
the list, edit it, approve it, and watch it send
through the approvals path with the approval log
showing the decision; a discard drive; a forge write
draft drive against a fixture door. The first real
draft approved on David's phone, for a real send he
wanted made, is the closing proof and is his to give.

## The Pal is the face

This is already true and the phase states it as design
so the new surfaces honor it: the Assistant is whoever
the active Pal is. The brief speaks as the active Pal,
jobs run under the active Pal's brain, prompt, tool
set, and rung, and drafts are prepared by and credited
to the Pal that made them. Switching Pals switches the
Assistant, whole: its voice, its memory
(core/14-memory as the Pal recalls it), and its
knowledge (core/15-pals knowledge files). There is no
separate Assistant identity, no second memory, and no
Assistant settings tree apart from the Pal's own and
the named settings this phase adds.

## Order and honest limits

- This phase queues behind the parity campaign, in the
  plan's order, unless David pulls it forward. Step 1,
  the rename, is the exception: it is small and may ship
  ahead of the reshape steps whenever he calls for it.
  Steps 2, 3, and 4 ship in that order, each its own
  release, each gated as written above.
- No new connectors are implied by this phase. An
  Assistant job or draft that needs a service the
  harness has no connector for waits for that connector
  to arrive by the Phase 12 order, one at a time, at
  David's pick. The brief, jobs, and drafts work with
  what is connected today.
- No server side is required. The brief is assembled on
  the phone, jobs run on the phone, drafts are held on
  the phone. Phase 14 offload, if it ever lands, may
  carry a job's thinking the way it carries any run's;
  nothing in this phase depends on it.
- Nothing in this phase sends anything without the
  approvals ladder. Not a job, not a draft, not the
  brief. The ladder and the BLOCKED floor are the whole
  law on outward action, exactly as they are today.
- The brief reads stores; it does not watch, poll, or
  collect. If a fact is not in a store the harness
  already keeps, the brief does not claim it.

## Unlocks

A harness whose second mode earns the name Assistant:
it opens his day with what changed, it does named work
on his schedule under his rules, and it holds every
prepared send for his tap. Code builds; the Assistant
runs the day.
