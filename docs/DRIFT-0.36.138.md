# DRIFT 0.36.138: crew mention rules and the Orchestrator

David's order, 2026-12-31 18:06 EST: "On the pros in
the crew. You should have to @ the pro to get them to
talk. They should do the same thing when talking to
another AI model. We need a orcastea pro as well that
can converse with everyone etc." ("orcastea" is his
dictation for Orchestrator.) Bounded job under the
campaign stop.

## What was wrong

Crew turns ran on the Phase 22 Step 3 rules: any bare
name in a message counted as an address, and a message
addressing nobody went round the whole table in listed
order, every member speaking once before the exchange
closed. David replaced those rules: in a crew, a Pro
speaks when it is @named, and only then, and Pros hand
turns to each other by the same @mention. There was
also no Orchestrator: no built-in whose job is the
table itself, and no exemption for one.

## The rules as built

One pure policy owns the parse and the who-speaks
decision: `mention_plan` in the new
core/29-crews/src/mentions.rs, pinned by 14 unit tests
there. The old addressing half of exchange.rs
(addressed_seat, david_addressed, next_speaker, the
Exchange book) is removed whole; exchange.rs keeps the
seat shape and the crew memory rule, which did not
change. The JNI seam nativeCrewNextSpeaker is replaced
by nativeCrewMentionPlan (crew JSON + library JSON +
text + author) and nativeCrewRulesBlock.

- The parse: an @ directly followed by a Pro's name,
  case-insensitive, crew members first, then the wider
  library. The @ must not be glued to a word ahead of
  it (an email address is not a mention), the name
  must end at a word boundary (@Code never matches
  Coder; @CoderX matches nobody), the longest name
  wins where names share a prefix, and a Pro mentioned
  twice is addressed once, at its first mention.
- David's message: the mentioned members take turns
  in mention order. The composer's explicit pick still
  addresses its Pro first, as before. A message with
  no @mention gets no reply from any regular Pro.
- A Pro's reply: its @mentions hand turns on, in
  mention order; a reply mentioning nobody new ends
  the chain; the author's own @mention of itself is
  dropped by the policy, so a Pro never retriggers
  itself.
- The chain guard: the new named setting
  crew_mention_chain_max_turns, default 20, counts the
  turns a Pro's mentions seat on one David message.
  20 because it is generous (a max-size crew of 16 can
  hand a question all the way round the table and
  back, with room to spare) while a mention loop still
  dies by count, never by clock. Reaching it ends the
  chain the way any unaddressed reply does, with the
  cut on the diag channel; the 40-turn exchange cap
  (crew_exchange_max_turns) stays the one bound that
  writes its note into the thread.
- Pull-ins: an @mention of a Pro outside the crew is
  a pull-in trigger in the same plan, flagged as a
  non-member so mention order survives across members
  and outsiders. The driver routes it through
  Crews.requestPullIn with the mentioning message's
  author as the requester and the named setting
  crew_mention_pull_in_reason as the reason. The
  settle follows crew_pull_in_mode exactly: auto seats
  the Pro at once and it takes the turn it was
  mentioned for; ask records the request and the owed
  turn waits, and on David's yes (the new Approve /
  Refuse bar in CrewChatActivity, the settle surface
  DRIFT-0.36.56 item 5 named but no surface called)
  the Pro takes that turn. pa-crew-roster's
  request_pull_in now also accepts David himself as a
  requester (DAVID_REQUESTER_ID): he owns the crew and
  is unbound by isolation, and his request settles by
  the same mode setting, ask included. The join and
  request notes name him "David".
- The no-address note: when David's message resolves
  to no mention at all and no Orchestrator sits in the
  crew, nobody answers, and the driver writes the
  named setting crew_mention_no_address_note into the
  thread, so the rule teaches itself at the moment it
  bites instead of leaving silence. When the only
  mentions are outsiders, no note is written: the
  pull-in request or join event in the thread already
  says what happened.

## The Orchestrator

A fourth built-in in core/15-pals/assets/pals.json,
id "orchestrator", beside Aide, Coder, and Researcher:
global default brain (empty provider and model), tool
set "none", strictness rung 1, the same built-in
protections (the Pros surface flags built-ins from the
store data, so its menu is Duplicate only, as theirs
is). Its description: "Runs the crew table: talks with
everyone, routes each question to the Pro it belongs
to, and keeps the conversation moving." Its persona
casts it as the host of the table (warm, plain-spoken,
brief, tracking who said what). Its instructions:
converse with everyone, route a question to the right
Pro by @mentioning it, summarize where things stand,
bring a stuck point back to David with the choice he
needs to make, and not do another Pro's specialty work
when that Pro is at the table or can be pulled in.

The wired-in exemption lives in the policy, keyed by
the built-in id (pa_pals::ORCHESTRATOR_ID, passed in
as a parameter so the id is spelled once): when David
posts with no @mention at all and an Orchestrator is a
member, the plan names the Orchestrator as the one who
answers. The exemption is David-facing only: a Pro
reply mentioning nobody ends the chain even with an
Orchestrator at the table.

## The prompt road

A mention rule nobody tells the model about is a rule
the model cannot follow, so each crew turn's lead now
closes with the policy's own rules block
(pa-crews rules_block, built per speaking Pro from the
crew JSON): the table's @names, that a Pro speaks when
@named, that a reply hands the conversation on only by
@naming the next Pro, and that @naming an outsider asks
for a pull-in. The Orchestrator's block states its
exemption instead. CrewExchangeDriver sets it on the
runner beside the names map at every turn start
(ChatRunner.setCrewRulesBlock); solo turns never
carry it.

## The driver

CrewExchangeDriver now sequences by mention plans: a
turn queue in mention order (a Pro already waiting, or
speaking now, is never queued twice), chain counting
at seat time, and owed turns for ask-mode pull-ins.
Pull-in events are written into the thread file by the
core beside the driver's own thread copy, so after any
pull-in call the driver reloads its thread from the
store (between turns, or at the next turn boundary
when a settle lands mid turn, by a pending flag);
otherwise its next save would write the stale copy
over the recorded event. A seat refreshes the crew
record, the names map, and the driver JSON at once.

Owed turns are held in the driver's memory: an approval
tapped after an app relaunch seats the Pro as a member,
but the owed turn itself is gone and David @mentions
again. Recorded here as the known shape, not a silent
gap.

## The composer

CrewChatActivity gains an @ button beside the address
pick: the established AlertDialog items sheet listing
the crew's members, inserting "@Name " at the
composer's cursor (selection replaced, cursor left
after it). The composer hint now states the rule.
Pending pull-ins show above the thread with Approve
and Refuse buttons; an approval refreshes the table
line and the pick, and hands the driver the owed turn.

## Not changed

One-on-one Pro chats are untouched (the policy is only
consulted by the crew driver). Crew isolation is
unchanged: the plan's members are the crew's seats by
construction, and the JNI runs them once more through
pa-crew-roster's resolve_addressee, the stated-twice
guard. The pull-in settle semantics, the recall floor,
the turn cap and its note, the stop, and the
interjection all behave as before.

## Proof

Gates on ubuntu-server (gate-0.36.138 tree, private
CARGO_TARGET_DIR on the RAID): fmt and clippy clean,
cargo test --workspace 2,786 passed / 0 failed /
2 ignored (2,777 at 0.36.137; mentions.rs adds 14, the
pull-in road 1, the settings defaults 1, and the
removed exchange addressing takes its 7 tests with
it), javac 618 classes, every standalone Java suite
passing.

Emulator proof in app-captures/captures-0.36.138/
(harness136 AVD upgraded in place, Qwen 3.5 0.8B):
the Orchestrator was added to the existing Test Crew
through the crew editor, making Aide, Coder, and
Orchestrator the table. Four exchanges, with the
speaker tally read from the thread file at the end
(david 3, orchestrator 2, coder 2, aide 0):

- "Hello everyone. What can each of you do?" with no
  @mention: only the Orchestrator answered; Aide and
  Coder stayed silent; the exchange settled.
- "@Coder write a one-line Java hello world.": only
  Coder answered. Its reply opens by addressing
  itself ("@Coder, here's the one-line Java hello
  world:"), and the self-mention did not retrigger
  it: one Coder turn, then settled.
- "@Orchestrator please ask Coder for a one-line
  Java tip about loops.": the Orchestrator answered
  "Orchestrator: @Coder, what's the one-line Java
  tip about loops?", and Coder took the next turn on
  that Pro-to-Pro mention alone and answered with
  the loop code.
- Coder's chained reply mentions nobody new, and the
  status line reads "The exchange has settled." The
  chain end, live.

The @ sheet lists the three members and a tap left
"@Aide " in the composer (captures 06 and 07; the
text was cleared, never sent).

Reply quality, stated plainly: the words are the
0.8B proof model's. The Orchestrator's first answer
echoes David's question back instead of answering
it, and Coder answers a one-line ask with a long
lecture both times. The turn machinery, which is
what this release is judged on, matched the rules in
every exchange, and the routing behavior (the
Orchestrator handing the loops question to Coder by
@mention, unprompted by any David mention of Coder)
came through even at this size.

Not exercised on the emulator: a live pull-in through
a mention (the road is covered by the policy and
roster unit tests, ask and auto both; the
Approve/Refuse bar renders from the same pending list
the roster tests settle against).
