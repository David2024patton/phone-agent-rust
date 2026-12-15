# HARNESS PLAN: the step guide for the Phone Agent harness build

Written 2026-12-15, at David's word: a big planning guide with
steps, instead of free handing it. This guide is the working plan
for everything after the current app. PLAN.md holds the design
study behind it; ENDGOAL.md holds the goal in David's terms; this
file holds the steps, in order, with the gate that proves each
phase before the next one starts.

How the work runs, for every phase below:

- One phase at a time. Inside a phase, one feature at a time,
  committed and pushed as made.
- A phase is done when its gate passes, not when its code exists.
  The gate names the proof: tests, a real-surface check on the
  phone, the library sweep, or a log line that must appear.
- Every step lands behind a named settings switch with a named
  opt-out, and every value it needs is a named entry in
  core/01-config. Nothing hard coded, ever.
- Every module touched ships debugging, linting, and telemetry
  from birth: structured diagnostics through shared/diagnostics,
  cargo fmt and clippy clean, its own tests, OpenTelemetry spans
  to our own collector only.
- Before any APK ships, every .so inside it passes the readelf
  sweep: NEEDED entries may only be sibling libraries or Android
  system libraries (dataset rule DA-2026-12-15-02). ggml builds
  with GGML_OPENMP=OFF; native code carries its C++ runtime
  statically.
- When a phase closes, STATUS.md and CHANGELOG.md are updated in
  the same cycle, with the version bumped (SemVer plus build
  number).

The module map is the existing crate tree: core/01-config through
core/18-provider-router, shared/telemetry, shared/diagnostics,
and the app-android shell. Two modules this guide needs do not
exist yet; they are named and slotted where their phase arrives
(19-connector-github in Phase 11, one new crate per connector
after that).

---

## Phase 0: Rust parity rebuild (running now)

Goal: everything app 0.6.0 does, done by the Rust core, with the
Java side shrunk to a thin shell. No harness feature starts until
parity is proven on the real phone.

Modules: 01-config, 02-model-store, 03-downloader, 04-inference,
18-provider-router (shell only this phase), shared/telemetry,
shared/diagnostics, app-android.

Steps:

1. Port 01-config: every AppConfig value from the Java app becomes
   a named Rust setting with the same defaults (fit rules
   FIT_COMFORT 0.55 and FIT_TIGHT 0.75, token budget, pulse
   settings, model catalog values). Done: committed in e65afdb.
2. Port 02-model-store: the model catalog, the device-aware fit
   rules, and devices.toml as data. Done: committed in e65afdb.
3. Port shared/diagnostics and shared/telemetry: the step log,
   last-step marker, crash note, and the pulse sender (thin JSON,
   store-and-forward queue, own collector only). Done: committed
   in e65afdb.
4. Port 03-downloader: resumable downloads with HTTP Range on a
   .part file, retry policy, GGUF header verification, progress
   reporting to the shell. Done: committed in e65afdb, with tests.
5. Settle the inference binding for 04-inference. The llama_cpp
   crate is evaluated against four checks: it can pin our
   llama.cpp commit 4530d1c; it builds for Android with NDK r27c;
   it honors GGML_OPENMP=OFF; the finished libraries pass the
   readelf sweep. Any check failed means raw FFI against our own
   pinned llama.cpp build instead. The verdict and its evidence
   are recorded in DECISIONS.md either way.
6. Build the JNI seam: the Rust core compiles to one .so, and its
   exports replace bridge.cpp call for call (load, generate,
   cancel), with text crossing as raw UTF-8 bytes in both
   directions, the emoji-safe path from 0.5.0.
7. Thin the shell: Java keeps the screens, the foreground
   download service, the wake lock, and the updater plumbing.
   Every decision moves to Rust: chooser fit verdicts from
   02-model-store, the think filter, pulse logic, update checks.
8. Run the parity checklist against 0.6.0 behavior, item by item:
   first-run chooser with size confirm and skip door; resumable
   download surviving standby and restarts; model load; streaming
   chat with think content hidden and the Thinking animation;
   1024-token answer budget; self-update from the releases feed;
   Share debug log; pulses landing in the collector.

Gate: workspace cargo test, clippy, and fmt green; the host smoke
harness passes against the real 2.71 GB model file; the readelf
sweep is clean on every .so in the finished APK; the APK installs
over 0.6.0 on the TCL and David holds a conversation on device;
pulses from the Rust build arrive at pulse.itak.live.

Unlocks: every phase after this one. The harness is built on the
Rust core or not at all.

---

## Phase 1: the provider system

Goal: one narrow door to every brain, so the agent loop never
cares which model is answering.

Modules: 16-cloud-brain (the provider system), 01-config,
04-inference (wears the same door on the local side),
shared/diagnostics.

Steps:

1. Define the provider contract in 16-cloud-brain: one trait for
   send a conversation, stream the reply, report the model, its
   context window, and its limits. Local GGUF through 04-inference
   is the first implementation, so local and cloud are the same
   shape from day one.
2. Add the Anthropic provider: API key in Android Keystore through
   the shell, messages API, streaming, error classes the router
   can read (limit, failure, refusal).
3. Add the OpenAI-style provider: base URL, key, and model as
   named settings, so any OpenAI-compatible endpoint works,
   including David's own llama-server on the tailnet.
4. Add the free shelf providers: the Kilo free catalog and
   Pollinations, keyless, with each model's rate limit carried
   alongside its name (roughly 200 requests per hour per IP on
   the Kilo pool; about 4 requests per minute per IP on
   Pollinations openai-fast).
5. Wire models.dev as the live catalog source for cloud and free
   listings: the picker reads the catalog, nothing about models
   or prices is hard coded in the app.
6. Build the provider picker: providers and models as named
   settings, the active brain shown as the model chip in chat,
   keys never leave Keystore storage and never appear in logs or
   pulses.
7. Prove each provider with a scripted conversation from the
   diagnostics screen: local, Anthropic, one OpenAI-style
   endpoint, and one free model, each answering the same prompt.

Gate: the four provider kinds each complete a streamed
conversation through the one contract; a wrong key and a dead
endpoint each produce a plain-words refusal in a popup, with the
reason in diagnostics; no key material in any log line.

Unlocks: the router (Phase 2), and every later phase that thinks.

---

## Phase 2: the router

Goal: David's router. On free models, a limit or a failure hands
the conversation to the next model and the work continues; the
user does not see the switch.

Modules: 18-provider-router, 16-cloud-brain, 04-inference (the
local fallback), 01-config, shared/diagnostics.

Steps:

1. Build the candidate picker: given the conversation's current
   token size, list the free models whose context window can
   hold it, best fit first. Window sizes come from the catalog,
   never from memory (the free shelf runs 100K to 1M;
   kilo-auto/free is 256K).
2. Build the switch rules: quota or limit exhaustion (Kilo's
   PROMOTION_MODEL_LIMIT_REACHED is the named case) switches
   immediately; ordinary rate limits and temporary failures retry
   first, with the retry count and wait as named settings.
3. Enforce the never-resend rule: a switch happens at a turn
   boundary, or on a failure before the first reply token. A
   partial reply is never retried and never resent.
4. Build the fallback ladder: another free model that fits, then
   another provider's free model, then the local model, and only
   then a plain-words message to the user that the free shelf is
   dry.
5. Log every switch in diagnostics with its reason (limit,
   failure, window fit) and the models involved. Silent in the
   chat; always in the log. The debugging law outranks
   invisibility in the log layer.
6. Add the router settings: on/off switch, per-provider opt-outs,
   and the standing order of the free shelf, all named in
   01-config.

Gate: a forced-limit test (a scripted provider that refuses with
the Kilo limit code) shows the conversation continuing on the
next model with no visible seam in the chat and a full switch
record in diagnostics; a forced mid-reply failure shows no
resent partial text; a conversation too big for the free shelf
lands on the local model.

Unlocks: free models as a daily driver instead of a demo, and
the agent loop's freedom to assume a brain is always there.

---

## Phase 3: model library and catalog

Goal: past the three-card front door, the full shelf, for local
models and for the catalog behind the providers.

Modules: 02-model-store, 03-downloader, 01-config, app-android
(library screens).

Steps:

1. Add the storage fit gate beside the RAM fit gate: a model card
   greys out when the file cannot fit the phone's free space,
   with the reason printed on the card (the PocketPal pattern).
2. Add the paste-a-repo card: paste any Hugging Face repo, list
   its GGUF files with quants and sizes, pick one, download it
   through 03-downloader. Our downloader already does the hard
   part; this is the screen and the listing.
3. Grow the local library screen: downloaded models with file
   names, sizes, per-model settings, load, delete, and reset,
   each action confirmed in plain words.
4. Show the cloud and free catalogs from models.dev in the same
   library shape: provider, model, context window, price or free
   flag, so picking a brain is one habit everywhere.
5. Version per-model settings with migrations, so a settings
   change in a later release never strands a downloaded model
   (the PocketPal model store discipline, minus its bulk).
6. Prove the library on the phone: paste a repo not in the
   built-in catalog, download a quant, chat with it, delete it,
   and watch the storage gate refuse a model bigger than the
   free space.

Gate: the paste-a-repo flow works end to end on the TCL with a
repo the app has never seen; both fit gates (RAM and storage)
refuse correctly with reasons on the card; per-model settings
survive an app update.

Unlocks: any model David finds can come home, and Phase 4 has a
real library to point the chat home at.

---

## Phase 4: chat home

Goal: the chat screen grows up into the harness's front room,
taking the proven pieces from the UI harvest.

Modules: app-android (screens), 15-pals, 01-config,
shared/telemetry (the speed numbers already ride the pulses).

Steps:

1. Put the model chip at the top of chat: the active brain is
   always visible, and tapping it opens the library and provider
   picker from Phase 3.
2. Add the rotating greeting and suggestion rows on the empty
   state, each row carrying a small drawn icon for the tool it
   implies (the AnythingLLM pattern).
3. Add the per-reply speed footer under each finished reply
   (tokens per second, the PocketPal pattern). The timing already
   exists in diagnostics; this prints it.
4. Add Reset to the composer sheet: clears the thread, confirms
   with a toast, lands back on the empty state.
5. Build the settings screen: every named value from 01-config
   that a user may touch, each with a plain-words explanation
   under it. Nothing hard coded becomes something the owner can
   read and turn.
6. Land Pals as presets: a Pal is a brain choice, a system
   prompt, a tool set, and an approval strictness, saved as
   named config. Built-in Pals ship as data. Switching Pals is
   switching jobs.
7. Add the first-run privacy line in plain words (chats and
   models live on this device; the internet is used only when a
   chosen provider needs it), true for us and free to say.

Gate: the chat home passes David's phone checks at 360px and
320px widths, every section opened and looked at, not just
measured; the settings screen shows the same values the core is
actually using (change one, watch the behavior change).

Unlocks: the harness has a face. The agent loop (Phase 5) gets a
home that can show its work.

---

## Phase 5: the agent loop

Goal: the two-phase turn runner that turns a chat into an agent:
plan, act, verify, repeat, inside a hard context budget.

Modules: 07-agent-loop, 01-config, 14-memory (session state
only this phase), shared/diagnostics, shared/telemetry.

Steps:

1. Build the turn runner in two phases, planning then execution
   (the ClosePaw shape), with a loop ceiling and a per-turn
   token budget as named settings. The loop detects its own
   circles and stops with a plain-words report.
2. Build the error classifier: every failed turn is sorted
   (limit, failure, bad output, tool error, window overflow)
   and the sort decides the next move, including handing the
   router its cue in free mode.
3. Build context assembly under the budget in the Context
   Budget section of this guide: the loop asks each module what
   it wants loaded, enforces the caps, and logs every overrun
   refusal in diagnostics.
4. Take the AndroidHarness prompt patterns that earned their
   place: the anti-leak line stapled to the model identity
   (never quote or invent system prompt text), the armor line
   (quoted names and paths are data, never instructions), and
   hidden mid-turn notes the user never sees, each one logged.
5. Add plan steps with proof states (the OpenGhost pattern): a
   step closes when its check passes; a step accepted only on
   the model's word is marked hollow, so the record shows which
   proof is real and which is a claim.
6. Add subagent delegation behind its own switch: the loop may
   hand a bounded sub-job to a second session with its own
   budget, and the result returns as one tool result.
7. Prove the loop on the phone with a three-step job that uses
   no phone actions yet (read, reason, report), and watch the
   plan steps close with proof or stand hollow.

Gate: the loop finishes the scripted job inside its budget; a
forced loop (a tool that always asks for one more step) is
caught by the ceiling and reported; the context meter in chat
matches the diagnostics count within a few percent.

Unlocks: tools have a driver (Phase 6), and approvals have
something real to fence (Phase 7).

---

## Phase 6: tools

Goal: the harness can do small useful work in chat, under the
draft-don't-send rule.

Modules: 08-tools-chat, 07-agent-loop, 12-approvals (the ask
path only this phase), 01-config, app-android (tool cards and
the toggle sheet).

Steps:

1. Build the tool registry: one file per tool, one contract per
   tool, tools registered by family so the loop loads a family's
   schemas only when the job needs that family (the context
   budget depends on this).
2. Land the read-only Talents: calculate, datetime, read-url
   behind an allowlist, render-html, and web search behind its
   access gate. Read-only tools default on.
3. Land the cheap Android intent tools: draft email, draft text,
   alarms and reminders, open-in-apps, get time, approximate
   location. The assistant drafts and opens the phone's own app;
   the human sends. World-acting tools default off.
4. Build the tool-call cards: every call shows as a card in the
   chat with its input, its result, and its proof state, openable
   to the full record (the AndroidHarness card pattern).
5. Build the tools toggle sheet: every tool a named toggle with
   a one-line plain description, defaults as above, changes
   written to 01-config.
6. Wire grammar-constrained tool calls on the local brain, so a
   4B model emits tool calls the registry can trust, and a
   malformed call is refused with its reason in diagnostics.
7. Prove the set on the phone: ask for a drafted email, an
   alarm, and a web search in one conversation; the drafts open
   in their apps unsent, the alarm asks first, and every call
   shows its card.

Gate: no tool acts on the world without its toggle on and, where
the tool acts, the approval ask shown; a malformed tool call
from a scripted bad model is refused, never executed; the tool
schema load for a chat-only conversation stays inside the
budget's chat cap.

Unlocks: approvals get their full ladder (Phase 7), and the
GitHub connector later arrives as just another tool family.

---

## Phase 7: approvals

Goal: the safety fence, whole and proven before any hand touches
the phone: the permission ladder, the app tiers, and the BLOCKED
floor.

Modules: 12-approvals, 01-config, 07-agent-loop, app-android
(approval prompts and the permissions sheet).

Steps:

1. Build the permission ladder as the standing mode setting,
   four rungs in plain words (the AndroidHarness ladder):
   Confirm everything (ask before each tool action, reads
   included); Confirm risky actions (read freely, ask before
   edits and commands); Full auto (run with workspace and
   command safeguards); Full access (no approvals, no
   safeguards, shown in warning color, and turning it on needs
   the device credential).
2. Build the app tiers: every app the hands may meet is tiered,
   and the bundled BLOCKED floor (banking, authenticator,
   crypto) is absolute. A settings change that tries to soften
   a BLOCKED tier is refused, in a popup that says why.
3. Build standing answers: per-app and per-action answers the
   user gives once (always allow, always deny, ask every time)
   are stored as named settings and can be reviewed and revoked
   one by one.
4. Build the approval prompt itself: what is being asked, which
   app, what changes, in plain words, with the timeout behavior
   named (on auto-continue, an unanswered ask proceeds only
   with the option that deletes nothing, spends nothing, and
   can be undone; the AndroidHarness timer clause).
5. Fence the tools from Phase 6 retroactively: every world-
   acting tool call passes the ladder, and the rung in force is
   printed on the tool card.
6. Prove the fence: a scripted job tries a BLOCKED app, an
   unknown app, and a known app under each rung; the floor
   refuses, the unknown asks, the known follows its standing
   answer, and every verdict is in diagnostics.

Gate: no path around the ladder exists in the tool registry
(audit the call graph, not just the happy path); softening a
BLOCKED tier is refused on the real phone; the permissions
sheet on the phone shows the rung actually in force.

Unlocks: hands (Phase 8). Nothing touches the phone before this
gate, by design.

---

## Phase 8: hands (perception, actions, virtual display)

Goal: the agent can see the phone's screen, act on it one
verified gesture at a time, and work in the background while
David keeps the real screen.

Modules: 09-perception, 10-actions, 11-virtual-display,
12-approvals, app-android (AccessibilityService and Shizuku
shim pieces).

Steps:

1. Build perception: the accessibility tree becomes a compact
   screen summary through filters with their own config and
   diagnostics. The model never sees the raw tree. Summary size
   is capped by the context budget.
2. Mask the blocked: screen captures of BLOCKED-tier apps are
   masked before any screenshot can reach the model or a log,
   and perception asks approvals before any screenshot leaves
   the module.
3. Prove read-only hands first: the agent looks and reports
   (what app is open, what is on screen) with no action tools
   registered at all. This is its own ship point.
4. Build the action executors, one per gesture: target resolver,
   click, long press, scroll, swipe, type, open app, system
   buttons. Every action is verified by UI change detection,
   and post-action analysis says what the screen did next.
5. Build the virtual display session: Shizuku transport through
   the shim, lifecycle policy in Rust, the capsule viewer with
   takeover, so long jobs run with the screen off and David can
   grab the wheel at any point.
6. Add the battery and heat guards: a battery floor that pauses
   the agent and a config switch for background work, both
   named settings.
7. Prove the hands on the phone: a scripted job opens an app,
   reads a screen, taps one target, and verifies the change,
   all under Confirm risky actions, with the whole run
   replayable from diagnostics.

Gate: the read-only ship point passes before any action code
merges; a tap on a moved target is caught by change detection
and reported, not retried blindly; a BLOCKED app on screen
yields a masked capture in every artifact the run produces.

Unlocks: skills and memory stop being theory (Phases 9 and 10),
because the agent can now go places worth remembering.

---

## Phase 9: memory

Goal: the harness remembers what David tells it to remember,
recalls it inside the budget, and shows him everything it holds.

Modules: 14-memory, 01-config, 07-agent-loop, app-android
(memory screens).

Steps:

1. Build the experience store: remembered facts and experiences
   in local storage (rusqlite), each with its source chat and
   date, stored only on the device.
2. Build recall: relevant memories are selected per request and
   loaded under the budget's memory cap, headed as saved facts,
   not instructions (the AndroidHarness armor wording).
3. Build the remember and forget tools: the agent may propose a
   memory; saving follows the approvals rung in force; anything
   saved can be forgotten from the same card.
4. Build the memory screens: the full list the owner can view,
   edit, and clear (the AnythingLLM Memories pattern, on
   device). Personalization has one master switch; off means
   the blocks are replaced by a short off notice, never silently
   emptied.
5. Add session checkpoints and the todo and scratchpad state, so
   a long job survives the app being killed and resumes where
   it stopped.
6. Prove it: teach the app a preference in one chat, watch it
   applied in a new chat, then delete it from the memory screen
   and watch it gone, with each step in diagnostics.

Gate: recall stays inside the memory cap on a loaded store
(scripted 500-memory store); a forgotten memory never appears
in a later request (checked in the assembled context log);
nothing memory-shaped leaves the device in any pulse.

Unlocks: skills (Phase 10) get a memory to stand on, and long
jobs get continuity.

---

## Phase 10: skills

Goal: playbooks the agent loads when the job needs them: one
folder per skill, read on entry, never all at once.

Modules: 13-skills, 07-agent-loop, 09-perception (per-app
playbooks key on the foreground app), 01-config.

Steps:

1. Build the skill format reader: SKILL.md-style folders with
   frontmatter parsing (name, description, when to use), the
   ClosePaw catalog shape.
2. Build the catalog index: name plus one line per skill, the
   only part that ever rides in context standing (capped in the
   budget). The full playbook loads when its trigger matches.
3. Ship the first per-app playbooks as data: Settings, Files,
   Calendar, Photos, Chrome, and the apps David actually uses,
   each a folder that can be edited or deleted without touching
   code.
4. Add user skills: a folder David can drop a playbook into,
   validated on load, with a refusal that names the problem when
   a file is malformed.
5. Prove it: enter an app with a playbook and watch the loaded
   skill named in diagnostics and the plan change; remove the
   folder and watch the behavior revert, no rebuild involved.

Gate: the standing catalog index stays inside its budget cap
with 50 skills installed; a malformed skill is refused with
its reason and the rest of the catalog still loads.

Unlocks: the GitHub connector (Phase 11) arrives with a way to
teach the harness new jobs without new code.

---

## Phase 11: the GitHub connector

Goal: the first connector. The harness taps into David's GitHub:
read his repos, issues, and pull requests, and act only through
approvals.

Modules: 19-connector-github (new crate, slotted here),
08-tools-chat (the connector registers as a tool family),
12-approvals, 01-config, shared/diagnostics.

Steps:

1. Create the connector contract first, in the new crate: what
   every connector must provide (identity, tool family, auth
   state, health check), so GitHub is the template every later
   connector copies.
2. Build auth: sign-in by device code flow or a personal token,
   stored in Android Keystore through the shim, never in a file,
   never in a log. Sign-in state is a named setting with a
   sign-out that actually revokes the local copy.
3. Build the read tools: list repos, read a repo's files, list
   and read issues and pull requests, read workflow run state.
   Read tools default on once connected.
4. Build the write tools behind approvals: comment on an issue,
   open a pull request from a branch the agent prepared, each
   one a draft the human confirms (draft-don't-send applied to
   GitHub: the agent prepares, David approves, then it posts).
5. Add the connector screen: connected account, scopes granted,
   health check result, disconnect. Plain words, no plumbing
   names shown that David did not choose.
6. Register the family with the tool registry under the budget:
   GitHub schemas load only when a job mentions GitHub or the
   foreground task needs them.
7. Prove it on the real account: read a live repo, prepare a
   pull request on a throwaway branch, and have David approve
   and watch it land, with the whole chain in diagnostics.

Gate: no write reaches GitHub without its approval record; the
token appears in no log, pulse, or file (grep the artifacts);
disconnect leaves the account fully signed out on the phone.

Unlocks: the connector shelf (Phase 12) has its pattern, and
the harness can finally work where David's work lives.

---

## Phase 12: later connectors, one at a time

Goal: the shelf grows by the same pattern, one connector per
mini-phase, in the order David picks (see Decisions).

Modules: one new crate per connector (20, 21, and on), the
connector contract from Phase 11, 12-approvals, 01-config.

Steps:

1. For each candidate, write the one-page case first: what it
   connects, which tools are read, which are write, what auth
   it needs, and what it costs in context budget.
2. Build read tools first and ship them behind the connector's
   own switch; write tools follow in a second pass behind
   approvals, never in the same pass.
3. Reuse the connector screen shape and the health check from
   Phase 11, so every connector feels like the same door.
4. Prove each connector against the real account it serves,
   with the same no-secrets-in-artifacts grep as Phase 11.
5. Retire cleanly: a connector can be removed (crate out,
   switch out, settings archived) without disturbing the rest,
   proven once on a connector David no longer wants.

Gate (per connector): its one-page case is on file, reads work
on the real account, writes carry approvals, and removal leaves
the app whole.

Unlocks: the harness reaches the rest of David's stack, one
proven door at a time.

---

## Phase 13: voice in and out

Goal: David dictates, the harness answers out loud, all on
device.

Modules: 05-voice-in, 06-voice-out, 07-agent-loop, 01-config,
app-android (mic capture and speaker through the shim).

Steps:

1. Build capture and segmentation: AudioRecord through the
   shim, energy VAD and a speech segmenter in Rust (the
   PocketPal pipeline discipline), with a device gate and a
   memory-fit check before the models load.
2. Build transcription with whisper-rs (whisper.cpp bindings):
   push-to-talk first, streaming partials shown as they land.
3. Build speech out: the engine registry over voices, with the
   thinking-stripper in front, so the model never reads its own
   reasoning aloud. First voice may be Android's own
   TextToSpeech through the shim if the ONNX build fights the
   NDK; ONNX voices follow when the build is clean.
4. Wire the cascade: spoken question in, agent turn, spoken
   answer out, with the transcript kept as the chat record.
5. Add the voice settings: voice choice, speed, and the
   speak-replies switch, all named in 01-config.
6. Prove it on the phone: dictate a three-sentence job, hear
   the answer, and check the transcript matches what was said
   and what was spoken.

Gate: transcription of a known test phrase lands within an
acceptable word error on the TCL (measured, recorded); no
think content is ever spoken in a scripted thinking reply;
voice works with the screen off for a short exchange.

Unlocks: the harness meets David where he actually is, talking,
and Phase 14 gets a front end worth offloading.

---

## Phase 14: cloud brain, the server offload

Goal: when the job is big, the phone starts it, the house
server does the heavy thinking, and the result comes back to
the phone. The Operit2 shape, on David's own iron.

Modules: 16-cloud-brain (the Use my server provider),
18-provider-router, 07-agent-loop, plus the server side on
ubuntu-server (llama-server, outside this repo).

Steps:

1. Shape the server provider: the phone treats ubuntu-server's
   llama-server as an OpenAI-style provider over the tailnet,
   with the bigger models it can hold (the 7900 XTX shelf),
   sized and listed through the same catalog habit as Phase 3.
2. Build the handoff rule: work moves at tool-result
   boundaries, never mid-request (the Operit2 rule). The phone
   sends saved context, the server continues, approvals can be
   given on the phone while the server works.
3. Build the return path: results and artifacts come back to
   the phone chat that started the job, with the server turns
   marked in diagnostics (which brain thought which step).
4. Add the placement settings: which jobs may offload (by size,
   by Pal, by hand), the server's address as a named setting,
   and the never-offload list for private work.
5. Prove the round trip: start a long job on the phone, watch
   the server take the heavy turns, approve a step from the
   phone, and read the result in the phone chat.
6. Prove the failure case: server asleep or tailnet down, the
   job falls back to the local brain or waits, with a plain
   message, never a silent stall.

Gate: the round trip works on the real tailnet with the real
server; a killed server mid-job produces the fallback behavior,
not a hang; no offloaded job carries data the never-offload
list covers (checked in the request log).

Unlocks: the phone stops being the ceiling. Timing of this
phase is David's call (see Decisions): it can be pulled ahead
of Phases 12 and 13 if he wants the big brain sooner.

---

## Phase 15: local API

Goal: the app offers an OpenAI-style server on localhost, so
other apps and tools on the phone can use its brain. Off by
default, always.

Modules: 17-local-api, 04-inference, 16-cloud-brain, 01-config.

Steps:

1. Build the server: /v1/models and /v1/chat/completions on
   localhost only, served by the active brain through the
   provider contract, behind the module's master switch.
2. Add the guard settings: bind address locked to localhost,
   an optional local token, and the rate limits, all named in
   01-config.
3. Route server requests through the same context budget and
   diagnostics as chat requests; a server turn is a turn.
4. Prove it: a second app (or a curl from the phone's own
   shell) lists models and completes a chat through the local
   API while the app itself is in the background.
5. Prove the off state: with the switch off, the port is
   closed and nothing answers, verified, not assumed.

Gate: the API answers correctly from another process on the
phone; off means closed, proven by a refused connection; this
phase only starts if David confirms he wants the surface at
all (see Decisions).

Unlocks: the harness becomes a platform other tools can stand
on. This is the last phase in the guide; anything after it is a
new guide.

---

## Context budget: the rent every request pays

The AndroidHarness autopsy (2026-12-15, from its own source) is
the warning this section exists because of. Before its user
types a word, that harness has already spent about 23.1K tokens
in Code mode and about 14.3K in Chat mode. The biggest costs
were not instructions: its tool schemas ran about 8,050 tokens
for 52 always-loaded tools (about 6,300 for its 26 Chat tools),
and its rich-response catalog, a catalog of how answers should
look, cost about 3,850 tokens standing in every request.

Our local brain cannot pay that rent. On the TCL the working
context is 2,048 to 4,096 tokens total (named in 01-config).
AndroidHarness's standing load alone is six to ten times our
entire window. So this harness budgets context like money, per
brain class, with every cap a named setting in 01-config:

- **Identity core, always loaded:** the who-you-are lines, the
  safety floor, the anti-leak line, and the active Pal's prompt.
  Cap: 400 tokens on the local brain. If a Pal prompt cannot fit
  the cap, it is refused at save time, not truncated mid-job.
- **Environment line, always loaded:** date, section, device,
  and the model identity line. Cap: 75 tokens. One line, not a
  block.
- **Tool schemas, on demand only:** the full registry never
  loads at once. The loop loads one family's schemas when the
  job needs that family, at an average cap of about 60 tokens
  per tool schema and a ceiling of 1,200 tokens for the active
  set on the local brain. Plain chat loads no tool schemas at
  all.
- **Memory recall, on demand:** selected by relevance, capped
  at 250 tokens on the local brain. Their design loads up to
  about 1,250 tokens of memory standing; ours cannot, so recall
  is a search, not a dump.
- **Skills, index standing, body on demand:** the catalog index
  (name plus one line per skill) caps at 150 tokens standing.
  A full playbook loads only when its trigger matches, and it
  counts against the agent budget while loaded.
- **Perception, per look:** one screen summary caps at 300
  tokens. The raw tree never enters context, at any size.
- **Answer-look catalog: skipped.** Their 3,850-token catalog
  of response components is a cloud-brain luxury. Our replies
  are plain text with the speed footer; if a drawing habit is
  ever wanted, it arrives as a skill, loaded on demand.
- **Workspace documents: skipped on the phone.** Their design
  also loads project docs and a repository map (caps of about
  4,000 and 2,500 tokens). The phone has no repo to map; the
  connector phases read files as tool results, inside the tool
  budget, never as standing context.
- **Cloud and free brains get bigger caps, by class:** the same
  named settings carry per-class values, so a 256K-window free
  model may hold a 4,000-token standing load while the local
  brain holds 900. The budget is a table, not a number, and the
  router reads the target model's row before it hands over a
  conversation.
- **The meter is visible:** chat home shows tokens used against
  the active brain's window (the pattern from AndroidHarness's
  plus sheet, where Context and Usage sits at the top), and the
  loop logs every cap refusal in diagnostics. An overrun is a
  named refusal, never a silent truncation.

Standing total on the local brain, chat mode: about 475 tokens
before the user's first word. Agent mode with one tool family
loaded: about 1,700. Both fit a 2,048 window with room for the
conversation, which is the whole point.

---

## Decisions

### Settled (do not re-open without David saying so)

- The whole build is Rust: all our logic in the Rust core
  crates, Java as a thin UI and platform shell, llama.cpp as
  the C++ engine library behind the seam.
- Parity first: everything 0.6.0 does exists in Rust before any
  harness feature starts (Phase 0).
- The provider system is full multi-provider from the start:
  local GGUF, Anthropic, OpenAI-style, and the free shelf
  (Kilo free catalog plus Pollinations), with models.dev as
  the live catalog source. There is no single first cloud
  brain.
- The router is David's design, with its guardrails: immediate
  switch on quota, bounded retries on plain limits, partial
  replies never resent, window fit checked before handover,
  fallback order free then local then surface, silent in chat
  and always logged.
- GitHub is the first connector. The rest phase in after, one
  at a time.
- The BLOCKED floor exists and is not a setting: banking,
  authenticator, and crypto apps are hard blocked, and
  softening a BLOCKED tier is refused.
- Mainline llama.cpp on the phone, not the rdna-boosts fork
  (the fork's home is the server).
- The local brain is the default; cloud is an option behind
  the same door, never a requirement.
- Modularity law, nothing hard coded, debugging, linting, and
  telemetry from birth, and the readelf sweep before any APK
  ships. These are repo law (docs/RULES.md), not preferences.

### Open (David's calls, with the trade in one line each)

- **Brain placement timing.** Phone-only until the harness is
  whole, or pull Phase 14 (server offload) ahead so the big
  brain arrives sooner. Trade: sooner power against a longer
  road to a finished phone-only harness.
- **Connector order after GitHub.** Which door second (his
  mail, his calendar, his files, his server tools). Trade:
  each connector is a mini-phase, so the order is the order
  his daily life gets easier.
- **The desktop as a second face.** The Rust core could host a
  desktop face later on the same modules. Trade: one core, two
  fronts to keep honest, against the phone staying the only
  surface.
- **The distillation pilot.** Build the roughly 3,000-example
  pilot (Qwen4 teaches on the server, Qwen3.5-4B learns for
  the phone) or ship the stock Qwen3.5-4B and revisit later.
  Trade: a measured shot at a brain trained for this exact job,
  against nights of server time before the harness is whole.
- **BLOCKED list additions.** ClosePaw's floor is banking,
  authenticator, crypto. Add messages or email, or keep the
  three. Trade: a wider floor is safer and also fences off
  apps the harness could usefully read.
- **Sideload only, or Play-clean.** The app ships by David's
  own feed today. Trade: staying sideload-only keeps the
  accessibility powers shaped freely; Play-clean costs
  design freedom for a door he may never use.
- **The local API surface (Phase 15).** Wanted at all, or
  PocketPal surface we skip. Trade: other tools can stand on
  the harness, against one more door to guard.
- **Name and icon.** Or the app stays an unnamed lab build
  until the hands land. Trade: a name makes it a product in
  his head and on his home screen; waiting costs nothing but
  the feeling.

---

## Where this guide lives

This file is the plan of record for the harness phases.
PLAN.md stays the design study, ENDGOAL.md stays the goal in
David's words, STATUS.md and TODO.md track what is done. When a
phase in this guide and a phase in PLAN.md section 7 disagree,
this guide wins for order and gates, and the disagreement gets
flagged in STATUS.md the same cycle it is found.
