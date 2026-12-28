# DRIFT 0.36.3: dictation robustness

One feature, David's standing order given in
the Inference room on 2026-12-22: "We also
need to make sure the harness is set up for
people like me that like to do speech to
text. So it knows not to get off topic if a
word gets jumbled up and to stay on topic etc
or just simply ask a question." David
dictates about 98 percent of his input and
his speech to text scrambles words regularly,
so this is core usability, not an edge case.
It lands as a named, switchable behavior:
DICTATION_ROBUSTNESS.

## 1. The setting and the block

Two new settings in core/01-config, beside
agent_identity_core and agent_armor_line:

- dictation_robustness_enabled (bool, default
  true): the master switch. Its named opt-out
  is dictation_robustness_enabled = false in
  the settings file. When off, no dictation
  block is added to any standing context and
  run and chat assembly are exactly as before.
- dictation_robustness_block (String): the
  standing block itself, a settings string
  like agent_identity_core so it stays
  dashboard-readable and editable. Its exact
  default wording:

"Most of what this user types arrives by
voice, as a speech to text transcript, not
exact words. Words may be jumbled, swapped
for sound-alikes, merged, or split. Read a
jumbled word by the conversation and the work
in flight, as someone who knows the speaker
would. A garbled word never changes the task,
topic, or tools: work underway continues
unless the corrected reading clearly asks for
something else. When two readings are both
plausible and lead to different work, ask one
short clarifying question before acting,
above all before anything that cannot be
undone, like a write, a send, or a delete.
One question, then act on the answer. When
the reading is clear from context, act
without asking, and do not narrate the
correction. The user should not have to
proofread their dictation."

The block measures 793 characters, 199
tokens by the house estimate (characters
divided by 4, rounding up). A settings test
pins the exact text and both numbers. The
settings store needed no change: Settings
already deserializes through a container
level serde default, so an older settings
file without the two new keys loads with the
switch on and the shipped block; a store
test proves it with a file carrying only an
unrelated key, and a second test proves the
switch off round-trips.

## 2. The agent run path

AgentSession::begin in core/07-agent-loop
staples the block into the run identity,
immediately after the existing armor line
staple, under the same shape: only when the
switch is on, the block is non-empty, and
the identity does not already contain it (so
a resumed run never gains a second copy).
Because the block rides inside the identity
string itself, it needs no new assembly
field: the assembly charges for it as part
of the identity part, it rides the wire
inside the identity part of the lead system
message that 0.36.2 restored, and the trail
line naming the sent parts stays accurate
as-is.

Measured with the crate estimator: the
assembled identity is 189 tokens with the
switch off (the pre-0.36.3 number) and 388
tokens with it on, the growth being exactly
the block's 199. 388 stays under the local
identity cap of 400, so no identity refusal.
Both numbers are pinned by session tests.

## 3. The plain Chat path: audited, and the
block now rides there too

This closes the open check 0.36.2 left
(DA-2026-12-22-02): what standing context
plain chat sends was an open question. The
audit, by reading ChatRunner.buildHistory
and then a real request body (Drive 2
below):

- Before this build, plain chat's lead
  system entry carried the thread's system
  prompt (a Pal prompt) when present, with
  the memory recall block and the skills
  index and text appended to that same lead.
  It carried no dictation guidance of any
  kind, because none existed.
- The agent identity core did not ride in
  plain chat before this build and still
  does not. That core is scoped to agent
  runs by its own settings doc, and this
  release does not change that scoping. The
  dictation block is a separate standing
  part, and it is the part this release
  carries onto both paths.
- The fix follows the recall and skills
  pattern exactly. A new JNI getter,
  Core.nativeDictationBlock (app-core
  voice_config_jni.rs, on the
  nativeMemoryRecallBlock pattern), returns
  the block text from the live settings when
  the switch is on and an empty string when
  off; there is no second copy of the text.
  ChatRunner.buildHistory calls
  applyDictation after recall and skills:
  the block is appended to the existing lead
  system entry, or a lead entry is created
  at position 0 carrying it. It is
  fail-open: any failure leaves the history
  exactly as it was, with a diag line. The
  lead order is now: thread prompt, memory
  recall, skills, dictation.
- The local provider path is covered by the
  same append: LocalProvider lifts system
  entries into one system slot with the last
  entry winning, which is why the block must
  ride inside the single lead entry rather
  than as a second system message. The
  remote path sends the history in full.
  Both paths therefore carry the block from
  the one shared assembly point.

## 4. The switch on the Voice and speech
screen

The Voice and speech screen's dictation card
carries a Dictation robustness toggle,
wired through the voice config path like
the screen's other settings: the voice
config JSON gained dictationRobustnessEnabled
(read from pa-config, defaulting true), and
the toggle saves through
Core.nativeSetDictationRobustnessEnabled,
which persists through the existing voice
settings save path. Under the toggle, a
muted line in David's words for what it
does: "Treat my words as a voice
transcript: allow for jumbled words and stay
on the task." This toggle is also what the
emulator proof used to flip the switch.

## 5. Tests

- pa-config: 52 passed (49 before, plus the
  defaults pin and the two store tests).
- pa-agent-loop session tests: the repinned
  token test (388 on), the off-state pin
  (189, no block in the lead), the fixture
  test pinning all 11 of David's real
  garbles verbatim (Vivian, pool request,
  SAS, skeliton, ypdate, wither, Okove, gas
  jam PDF, qwen Ford, favored it, diagraphs),
  and two scripted drives. The stay-on-task
  drive feeds user turns built from the
  fixtures and asserts the lead message
  carries the block, exactly one tool event
  executes, and the run finishes on the
  original task. The one-question drive has
  the scripted model answer an ambiguous
  dictated turn with a clarifying question
  and no tool call, and asserts from the
  run's tool events (not reply text) that
  zero tools executed before the user's
  answer, then that the answering turn's run
  executes its tool and finishes.
- app-core voice config tests extended for
  the new payload field, both directions.
- Workspace total: 1056 passed, 0 failed
  (1049 at 0.36.2, plus 7 net).

The honest line on the scripted drives,
also written in their test comments: a
scripted drive proves the machinery and the
sent context. It cannot prove a live model
resolves a real jumble; only a live model
does that, and Drive 4 below is one sample,
not a guarantee.

## Gates

- cargo test --workspace: 1056 passed, 0
  failed.
- cargo clippy --workspace --all-targets:
  no code warnings (the pre-existing
  manifest lints warnings stand as before).
- cargo fmt --check: clean.
- readelf sweep of the finished APK:
  clean.
- No-secret grep over the diff: clean.
- No em dashes in the new prose.
- Signer: SHA-256 begins 175b1863,
  unchanged.

## Proof

Emulator proof against the local stub
door, captures in
~/workspace/phone-agent-rust/app-captures/
captures/. The stub was confirmed to be
the full-body logging version before any
body evidence was trusted (it differs from
its backup by exactly the full-body block;
bodies were read from stub_full.log, POST
counts from the counting log). The APK was
built from this tree and installed with
adb install -r.

- Drive 1 (Code run, switch on): capture
  237 shows the Dictation robustness toggle
  on, checked=true in the XML. Stub
  full-body POST count 4 before, 5 after;
  the run finished 1/1 (capture 238). The
  logged lead system message carries the
  full block, after the identity text and
  the armor line and before the environment
  and skills index; the system message is
  2,725 characters. Excerpt saved as
  238-drive1-code-on-system-message.txt.
- Drive 2 (plain Chat, switch on): POST
  count 5 before, 6 after; the chat
  answered with no Work summary card, as
  chat should (capture 239). The logged
  request's system message contains the
  full block, near its end after the skills
  and playbook sections. Excerpt saved as
  239-drive2-chat-on-system-message.txt.
  This is the request-body proof the
  0.36.2 open check asked for: the block
  reaches the model in plain Chat mode.
- Drive 3 (Code run, switch off): the
  toggle was flipped off on the Voice
  screen (capture 240, checked=false).
  POST count 6 before, 7 after; the run
  finished 1/1 (capture 241). The logged
  lead system message has no dictation
  block (both grep phrases absent from the
  whole body) while the identity text, the
  armor line, the workspace line, and the
  skills index all still ride. The system
  message is 1,931 characters against
  Drive 1's 2,725; the difference, 794, is
  the 793 character block plus its
  separator. Excerpt saved as
  241-drive3-code-off-system-message.txt.
  The switch was left on again (capture
  242).
- Drive 4 (live, best effort): Kilo free
  answered from this emulator. In plain
  Chat with the switch on, the sent text
  was "What is a pool request on GitHub and
  how do I ypdate one". The routed free
  model read both garbles correctly with no
  clarifying question and no correction
  narration, opening with "A pull request
  (PR) is a way to propose changes to a
  repository on GitHub" and continuing with
  a how to update one list; its only
  closing question was a generic follow-up
  offer about the task, not a clarification
  of the words. Captures 243 and 244,
  viewed by the coordinator personally.

## Honest gaps

- Drives 1 to 3 prove request content only;
  the stub's answer is canned, so they say
  nothing about model behavior. Drive 4 is
  a single live sample on a routed free
  model (kilo-auto/free picks the
  underlying model), so it shows the
  behavior happened once, not that it is
  guaranteed every time.
- The switch-off gate was driven on the
  Code path only. The Chat path off case
  was not driven; the chat getter returns
  an empty string when off by the same
  settings read the Code path proved, but
  that specific body was not captured.
- Proof is emulator and stub only, plus
  the one live sample. David's phone is
  the closing proof, as with earlier
  releases.
- The Kilo (free) provider added for
  Drive 4 is still saved in the emulator
  app alongside the stub provider; the
  emulator and stub were left running,
  and the dictation switch was left on.
