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
  core/01-config. Nothing hard coded, ever. The safety floor is
  the one exception, and its list is closed: the BLOCKED floor,
  the armor line, the readelf sweep, the location ask, the
  tool-derived memory confirm, and the playbook install approval
  are not settings and carry no opt-out.
- Every module touched ships debugging, linting, and telemetry
  from birth: structured diagnostics through shared/diagnostics,
  cargo fmt and clippy clean, its own tests, OpenTelemetry spans
  to our own collector only. Diagnostics, pulses, and telemetry
  spans carry an allowlist of fields, never chat text, memory
  summaries, or tool inputs; Share debug log runs a redaction
  pass the owner can preview, and diagnostic retention is a
  named setting with a deletion path on the collector.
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
and the app-android shell. The modules this guide needs that do
not exist yet are named and slotted where their phase arrives:
19-connector-github in Phase 11, then one new crate per later
connector (20, 21, and on) in Phase 12.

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
   cancel) and carry every other core module the shell needs
   (config, model store, downloader, diagnostics, telemetry,
   update checks), one contract per module, growing by contract
   as phases land, with text crossing as raw UTF-8 bytes in both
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
sweep is clean on every .so in the finished APK; before install,
a backup snapshot of 0.6.0 settings and chat state is taken with
a named restore path; the APK installs over 0.6.0 on the TCL and
David holds a conversation on device; every item on the step 8
parity checklist is signed off one by one on the phone, not
inferred from the chat working; pulses from the Rust build
arrive at pulse.itak.live.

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
   context window, and its limits, and carry what later phases
   need through the same door: structured tool calls and tool
   results, usage and limit detail for the router, cancellation,
   and turn state for handoff. No side channels bolted on later. Local GGUF through 04-inference
   is the first implementation, so local and cloud are the same
   shape from day one.
2. Add the Anthropic provider: API key in Android Keystore through
   the shell, messages API, streaming, error classes the router
   can read (limit, failure, refusal).
3. Add the OpenAI-style provider: base URL, key, and model as
   named settings, so any OpenAI-compatible endpoint works,
   including David's own llama-server on the tailnet, and the
   never-offload rule applies to it from the day it is enabled:
   the list itself is a named setting defined here in Phase 1
   (private-by-class content by default), and Phase 14 only adds
   placement settings around it. TLS is
   required; a plaintext endpoint is refused unless it is
   localhost or a tailnet address, and that exception shows a
   plain-words warning before a key is saved against it.
4. Add the free shelf providers: the Kilo free catalog and
   Pollinations, keyless, with each model's rate limit carried
   alongside its name (roughly 200 requests per hour per IP on
   the Kilo pool; about 4 requests per minute per IP on
   Pollinations openai-fast; both observed live 2026-12-15 and
   re-checked when the catalog refreshes, never trusted stale).
5. Wire models.dev as the live catalog source for cloud and free
   listings: the picker reads the catalog, nothing about models
   or prices is hard coded in the app. The catalog is cached
   with a named expiry and a sanity check on window sizes and
   endpoints; offline or stale, the last good cache serves and
   the picker says so, and a window size that fails sanity is
   refused, not handed to the router. Endpoints are pinned per
   provider when the provider is enabled, keyed or keyless; a
   catalog refresh that moves a pinned endpoint stops and asks
   David to re-confirm before any key or conversation is sent
   to the new host.
6. Build the provider picker: providers and models as named
   settings, the active brain shown as the model chip in chat.
   Keys rest wrapped in Keystore, are unwrapped in memory only
   for the call that needs them, and never appear in logs,
   pulses, or files.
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
the conversation to the next model and the work continues with
no seam in the conversation flow; the model chip still updates
to name the brain actually answering, because invisible work is
the goal and a lying chip is not.

Modules: 18-provider-router, 16-cloud-brain, 04-inference (the
local fallback), 01-config, shared/diagnostics.

Steps:

1. Build the candidate picker: given the conversation's current
   token size and the job's needs, list the free models whose
   context window can hold it and whose capabilities fit the job
   (tool calling when the loop needs tools), in David's standing
   shelf order among those that fit. Window sizes come from the catalog,
   never from memory (the free shelf runs 100K to 1M;
   kilo-auto/free is 256K).
2. Build the switch rules: quota or limit exhaustion (Kilo's
   PROMOTION_MODEL_LIMIT_REACHED is the named case) switches
   immediately; ordinary rate limits and temporary failures retry
   first, with the retry count and wait as named settings.
3. Enforce the never-resend rule: a switch happens at a turn
   boundary, or on a failure before the first reply token. A
   partial reply is never retried and never resent. Every tool
   side effect is written to an executed-action ledger as intent
   before it acts and as outcome after; an intent with no outcome
   reads as unknown, never as not done, and the next model reads
   the ledger before acting, so a switch or a crash can never
   silently repeat an act.
4. Build the fallback ladder: another free model that fits, then
   another provider's free model, then the local model if one is
   installed and the conversation fits its window, and only then
   a plain-words message to the user that the free shelf is dry.
   A conversation too big for every rung is compacted with a
   visible marker or refused in plain words, never truncated
   silently and never handed to a window that cannot hold it.
5. Log every switch in diagnostics with its reason (limit,
   failure, window fit) and the models involved. Silent in the
   chat; always in the log. The debugging law outranks
   invisibility in the log layer.
6. Add the router settings: on/off switch, per-provider opt-outs,
   and the standing order of the free shelf, all named in
   01-config. The switch stays silent in the chat, so consent
   happens before it: a provider joins the shelf only when David
   enables it, with its logging and retention stated in plain
   words at enable time. A never-route-private marking moves a
   marked conversation to the local brain or stops it in plain
   words; it never leaves it running on a free provider. Memory
   recall, screen summaries, connector content, location, and
   tool results are private by class: they ride to a free
   provider only if David enables that class for that provider. The model chip always names the brain actually
   answering.

Gate: a forced-limit test (a scripted provider that refuses with
the Kilo limit code) shows the conversation continuing on the
next model with no seam in the flow, the chip naming the new
brain, and a full switch record in diagnostics; a forced
mid-reply failure shows no resent partial text; a conversation
too big for the free shelf compacts with its marker or refuses
in plain words.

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
   through 03-downloader. The card shows the publisher, pins the
   file's digest from the listing, and the download is verified
   against that digest before the model can load; a changed or
   mismatched file is refused with its reason, and a first load
   from a publisher David has not used before says so in plain
   words, because a digest from the same listing proves the file
   matches the listing, not that the publisher is trusted. The
   storage fit gate applies on this path too, not only on
   catalog cards.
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
   picker from Phase 3. The context meter rides beside it:
   tokens used against the active brain's window, the same count
   diagnostics records, so the Phase 5 gate has its instrument.
2. Add the rotating greeting and suggestion rows on the empty
   state, each row carrying a small drawn icon for the tool it
   implies (the AnythingLLM pattern), and only for capabilities
   that exist in the build on the phone; a row never promises a
   tool a later phase has not landed.
3. Add the per-reply speed footer under each finished reply
   (tokens per second, the PocketPal pattern). The timing already
   exists in diagnostics; this prints it.
4. Add Reset to the composer sheet: clears the thread, confirms
   with a toast, lands back on the empty state.
5. Build the settings screen: every named value from 01-config
   that a user may touch, grouped by job, searchable, each with
   a plain-words explanation under it, a changed-from-default
   marker, and a per-setting reset. Dangerous values (provider
   endpoints, server address, router order, approval strictness)
   are marked as such and sit behind the device credential.
   Nothing hard coded becomes something the owner can read and
   turn, and nothing dangerous turns by a stray tap.
6. Land Pals as presets: a Pal is a brain choice, a system
   prompt, a tool set, and an approval strictness, saved as
   named config. Built-in Pals ship as data. Switching Pals is
   switching jobs. A Pal's strictness is a floor it can raise,
   never a way past the ladder: the rung in force is the
   stricter of the ladder setting and the Pal, and a Pal
   carrying Full access takes effect only when the ladder itself
   is set to Full access with the device credential, never by
   the Pal switch alone. Until Phase 7 lands, Pal strictness is
   stored data with no loosening effect at all.
7. Add the first-run privacy line in plain words, and make it
   true: chats and models live on this device; the internet is
   used for the providers David enables, model downloads,
   catalog and update checks, and thin diagnostic pulses to his
   own collector, and for nothing else. The line names each
   flow, because a privacy line the app itself contradicts is
   worse than none. The line is generated from the flows the
   build actually has, and every later phase that adds a flow
   (search, connectors, offload) updates it in the same cycle;
   its gate checks the line against the build, every phase.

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
   (never quote or invent system prompt text), the armor line,
   and hidden mid-turn notes the user never sees, each one
   logged. The armor covers everything the loop reads that David
   did not type: tool results, web pages, connector content,
   screen summaries, recalled memories, and loaded playbooks are
   data with a provenance tag, never instructions, and no text
   from those sources can widen approvals, grant a standing
   answer, or send anything anywhere. An approved playbook is
   the one bounded exception: its steps may guide the plan
   inside the fence, and nothing in it can loosen the fence.
5. Add plan steps with proof states (the OpenGhost pattern): a
   step closes when its check passes; a step accepted only on
   the model's word is marked hollow, so the record shows which
   proof is real and which is a claim.
6. Add subagent delegation behind its own switch: the loop may
   hand a bounded sub-job to a second session with its own
   budget, and the result returns as one tool result, tagged as
   data with its provenance. The child inherits the parent's
   approval rung, standing answers, BLOCKED floor, privacy
   marking, tool scope, and action ledger; delegation is never
   a path around the fence.
7. Prove the loop on the phone with a three-step job that uses
   no phone actions yet (read, reason, report), and watch the
   plan steps close with proof or stand hollow.

Gate: the loop finishes the scripted job inside its budget,
proven on the smallest local window (2,048) with the minimum
tool set the job needs, not only on a larger brain; a forced
loop (a tool that always asks for one more step) is caught by
the ceiling and reported; the context meter in chat matches the
diagnostics count within a few percent.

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
   access gate. Read-only tools default on, but a network read
   is still a door out: read-url refuses private, tailnet, and
   localhost addresses, revalidates every redirect against the
   allowlist, and search queries carry no chat or memory content
   the user did not put in the query, and a query built from
   recalled memory, screen
   content, or connector content asks first, because the model
   composing the query is not a check, and the same ask-first
   rule covers a model-built read-url whose path or query
   carries private context, because the fetch itself is the
   leak. Render-html runs
   sandboxed: no script, no network loads, no local addresses.
   Read-url validates the resolved address, not only the name,
   so DNS cannot walk it onto a private range.
3. Land the cheap Android intent tools: draft email, draft text,
   alarms and reminders, open-in-apps, get time, approximate
   location. The assistant drafts and opens the phone's own app;
   the human sends. World-acting tools default off and stay off
   until the Phase 7 fence passes its gate; until then the ask
   path is one defined interim prompt, not an improvisation.
   Approximate location is classed sensitive, never a free read:
   it asks at every rung, Full access included, before it rides
   a request to a cloud or free provider.
4. Build the tool-call cards: every call shows as a card in the
   chat with its input, its result, and its proof state, openable
   to the full record (the AndroidHarness card pattern).
5. Build the tools toggle sheet: every tool a named toggle with
   a one-line plain description, defaults as above, changes
   written to 01-config.
6. Wire grammar-constrained tool calls on the local brain, so a
   4B model emits tool calls the registry can trust, and a
   malformed call is refused with its reason in diagnostics.
7. Prove the set on the phone with David present: ask for a
   drafted email, an alarm, and a web search in one
   conversation; the drafts open in their apps unsent, the alarm
   asks first through the interim prompt, and every call shows
   its card. The proof is supervised; the defaults stay off
   until Phase 7.

Gate: no tool acts on the world without its toggle on and, where
the tool acts, the approval ask shown; a malformed tool call
from a scripted bad model is refused, never executed; a
chat-only conversation loads zero tool schemas, as the budget
section states.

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
   command safeguards); Full access (no approvals, shown in
   warning color, and turning it on needs the device
   credential). One rule outranks every rung, Full access
   included: the BLOCKED floor below is not a safeguard the
   ladder can switch off.
2. Build the app tiers: every app the hands may meet is tiered,
   and the bundled BLOCKED floor (banking, authenticator,
   crypto) is absolute. A settings change that tries to soften
   a BLOCKED tier is refused, in a popup that says why. An app
   the list does not know is unknown and asks; an app that looks
   like finance, authentication, or crypto by category defaults
   to BLOCKED, and the bundled list has an update path that
   rides app updates. A category default is a guess, not the
   floor: David can tier a category-defaulted app himself with
   the device credential, and that decision is recorded; an app
   on the bundled floor itself can never be softened.
3. Build standing answers: per-app and per-action answers the
   user gives once (always allow, always deny, ask every time)
   are stored as named settings, scoped to the payload shape and
   recipient they were given for, with a named expiry, and can
   be reviewed and revoked one by one. A changed recipient or
   payload asks again.
4. Build the approval prompt itself: what is being asked, which
   app, what changes, in plain words, with the timeout behavior
   named (auto-continue is off by default; when David turns it
   on, an unanswered ask proceeds only with an option the
   approvals module itself classifies as read-only and
   non-sensitive or fully in-app reversible, never on the
   model's say-so; sensitive reads, and anything that posts,
   sends, types into another app, or leaves the device, wait
   for a real answer, timer or no timer). The non-waivable list
   is named here too, the same closed list as the standing
   rules: the BLOCKED floor, the location ask, tool-derived
   memory confirms, and playbook installs ask at every rung,
   Full access included, and the rung label says so.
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
2. Mask the blocked, tree first, on every surface: wherever a
   BLOCKED-tier app is rendered (foreground, virtual display,
   split-screen, picture-in-picture, recents, notification
   shade), perception returns a masked placeholder
   instead of a summary, so accessibility-tree text (balances,
   account labels, one-time codes) never enters context or
   diagnostics; screen captures are masked the same way before
   any screenshot can reach the model or a log, and perception
   asks approvals before any screenshot leaves the module.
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
   grab the wheel at any point. Shizuku pairing, its loss on
   reboot, and the re-pairing prompt are planned states with
   diagnostics, never a silent stop.
6. Add the battery and heat guards: a battery floor that pauses
   the agent and a config switch for background work, both
   named settings. Add the emergency stop beside them: one
   stop that works from any state: a hardware-key path and a
   persistent notification action for screen-off jobs, plus a
   watchdog with named triggers (loop ceiling, repeated failed
   verification, battery floor) that halts the hands without
   needing the capsule or a gesture surface.
7. Prove the hands on the phone: a scripted job opens an app,
   reads a screen, taps one target, and verifies the change,
   all under Confirm risky actions, with the whole run
   replayable from diagnostics.

Gate: the read-only ship point passes before any action code
merges; the Phase 7 call-graph audit runs again over the new
executors and the Shizuku transport, proving every path passes
approvals and the BLOCKED floor; a tap on a moved target is
caught by change detection
and reported, not retried blindly; a BLOCKED app on screen
yields a masked capture and a masked tree summary in every
artifact the run produces, context and diagnostics included.

Status (0.21.0, 2026-12-21): the phase is split at its own
ship point. Steps 1 to 3 shipped in 0.21.0: perception
(09-perception: filters, compact summary under a named token
cap, the model never sees the raw tree), masking built before
any consumer (BLOCKED-tier windows are masked on every
surface, foreground, split, picture-in-picture, recents,
shade, and captures; a screenshot is a non-waivable ask at
every rung through the new ScreenshotAsk), and read-only
hands (current_app, screen_summary, screen_capture riding
the agent loop as read-class tools behind the landed fence,
no action tools registered). The self-screenshot slice
David asked for on 2026-12-20 shipped with it: the app
screenshots its own screens with no permission (PixelCopy),
other apps need the per-session MediaProjection grant, and
a FLAG_SECURE screen is reported unseen in plain words.
Steps 4 to 6 (action executors, virtual display over
Shizuku, battery and heat guards with the emergency stop
and watchdog) are 0.22.0. Step 7, the supervised on-phone
proof, is David's, on his phone, with Lulu present. Full
record: docs/DRIFT-0.21.0.md.

Status (0.22.0, 2026-12-21): steps 4 to 6 shipped. The
action executors live in 10-actions, one module per gesture
(target resolver, tap, long press, scroll, swipe, type,
launch app, system buttons), all classed world-acting, so
every call passes the Phase 7 ladder and the Jarvis caps,
and every executor re-judges the foreground against the
BLOCKED floor before it acts. Every action is verified by
UI change detection over the before and after snapshots,
and post-action analysis names what appeared and what is
gone; a tap whose target moved is reported as no change,
never retried blindly. The virtual display session lives
in 11-virtual-display: lifecycle policy in Rust, Shizuku
transport through the shim in the shell, the capsule
viewer with takeover, and pairing, reboot loss, and the
re-pairing prompt as planned states with diagnostics. The
guards shipped with them: battery floor and heat pause as
named settings, a background work switch (off by default),
and the emergency stop in three forms that share one latch
in the core: a persistent notification action while the
hands are armed, a volume-down long press in the screen
reading service, and the watchdog with named triggers
(loop ceiling, repeated failed verification, battery
floor). The phase gate ran: the Phase 7 call-graph audit
was re-run over the new executors and the Shizuku
transport; method and verdict are in docs/DRIFT-0.22.0.md.
Two findings from the emulator proof are recorded there
too: the tap test caught the accessibility service serving
a stale tree until it subscribed to window content change
events (fixed in this build), and the free Kilo model
declined every action and capture tool call it was
offered, so the live agent-run proof of the hands rides
with step 7. Step 7 stays David's, on his phone, with
Lulu present.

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
   date, stored only on the device, encrypted at rest with its
   key in Android Keystore, never beside the database, excluded
   from Android cloud backup, with an encrypted export the owner
   can take, encrypted under a password David sets for the
   export (never the device-bound Keystore key, so it restores
   on a replacement phone), and a restore that is tested on a
   clean install, not assumed.
2. Build recall: relevant memories are selected per request and
   loaded under the budget's memory cap, headed as saved facts,
   not instructions (the AndroidHarness armor wording).
3. Build the remember and forget tools: the agent may propose a
   memory; saving follows the approvals rung in force, except a
   memory derived from anything David did not type (tool
   results, web pages, connector content, screen summaries,
   playbooks, subagent results), which always needs David's
   explicit confirm whatever the rung, so injected text cannot
   plant a standing fact; anything saved can be forgotten from
   the same card, and forgetting reaches checkpoints, scratchpad,
   diagnostics copies, and the source chat's recall path, not
   only the store. Exports made before a forget are named in the
   forget confirmation, because the app cannot reach into them.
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
in a later request and survives nowhere else (checked against
the context assembly record, which logs classes, sizes, and
memory ids, never memory text, plus checkpoints, scratchpad,
and diagnostics); nothing
memory-shaped leaves the device in any pulse.

Status (0.23.0, 2026-12-21): the phase shipped whole. The
experience store is core/14-memory (rusqlite, bundled
SQLite): every text field is AES-256-GCM encrypted under a
store key wrapped by Android Keystore and never stored
beside the database, the memory folder is excluded from
cloud backup and device transfer, and the export envelope
(PBKDF2-SHA256 at the named iteration setting, AES-GCM)
restores under its own password on a store holding a
different key, proven in tests and again on the emulator
(add, export, clear all, import, restored). Recall selects
per request under the brain class memory cap with the
saved-facts heading; the remember and forget tools ride
the Phase 7 fence, and a memory the session cannot trace
to David's own typed words always parks at the
non-waivable memory confirm, whatever the rung. Forgetting
cascades through checkpoints, scratchpad, and todos, and
the confirmation names exports that still hold the text.
Checkpoints ride every session action, and reopening a
chat with a live checkpoint offers resume or discard. The
Gate is proven in core/07-agent-loop/tests/memory_phase9.rs
(500-memory cap, forget erasure against the assembly
record, checkpoints, scratchpad, diagnostics, and pulses)
and on the emulator at the store and screen level; the
resume dialog's positive case and the teach, recall,
forget drive through a live model are David's on his
phone. The full record is docs/DRIFT-0.23.0.md.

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
   a file is malformed. Shape is not trust: a new or changed
   playbook shows its source and a deterministic manifest of
   what it asks the agent to do (tools named, apps named, never
   a model-written summary of untrusted text), and installs only
   on David's approval, pinned to the approved content by hash;
   any later change re-asks before it loads. A playbook can
   never widen approvals, grant a standing answer, or lower a
   tier, whatever its text says, and a playbook body over its
   named size cap is refused at install, not truncated at load.
5. Prove it: enter an app with a playbook and watch the loaded
   skill named in diagnostics and the plan change; remove the
   folder and watch the behavior revert, no rebuild involved.

Gate: the standing catalog index stays inside its budget cap
with 50 skills installed, and a trigger test proves the right
playbook still loads for its app and job at that count, paging
included; a malformed skill is refused with its reason and the
rest of the catalog still loads.

Status (0.24.0, 2026-12-21): the phase shipped whole.
core/13-skills is a real crate: the SKILL.md format reader
(frontmatter name, description, when, apps, tools, keywords;
the declared name must equal the folder name; a body over
the named cap is refused whole), the catalog, the
budget-capped index (the only standing part, counted
against a new playbook cap in the context budget, with the
listed-of-total counts always shown), deterministic
triggers (foreground app through 09-perception, a /name
mention in the ask, keywords), and the pin store. Ten
per-app playbooks ship as data inside the crate: Settings,
Files, Calendar, Photos, Chrome, Gmail, Messages, YouTube,
Maps, WhatsApp. User playbooks drop into a folder on the
phone or import as a file; a new or changed one shows its
source and a deterministic manifest (tools named, apps
named, body size, never a model summary) and installs
only through the ladder's non-waivable PlaybookInstall
approval, pinned to the approved text by SHA-256 hash;
any later change re-asks before it loads. A playbook can
never widen approvals, grant a standing answer, or lower
a tier. The skills tools (skills_list, skill_view,
skill_manage) ride the agent loop behind the Phase 7
fence, and plain chat loads the same index and playbooks.
The Gate ran as written: with 50 skills installed the
index stays inside its cap with its counts shown, the
50th skill still loads for its app and its job, and a
malformed skill is refused with its reason while the rest
of the catalog loads. The step 5 proof ran on the
emulator: a dropped-in playbook waited for approval, its
install ask named it, approving pinned it, a chat about
its job loaded it with the load named in diagnostics, and
deleting the folder took it back out with no rebuild. The
full record is docs/DRIFT-0.24.0.md.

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
   never in a log. The scope set is named and least-privilege
   (read scopes first; write scopes only when write tools land),
   shown on the connector screen. Sign-out deletes the local
   copy and, where the flow allows, revokes at GitHub; where a
   personal token cannot be revoked from the phone, the screen
   says so in plain words and points at the GitHub setting that
   kills it, so disconnect never claims more than it did.
3. Build the read tools: list repos, read a repo's files, list
   and read issues and pull requests, read workflow run state.
   Read tools default on once connected.
4. Build the write tools behind approvals: comment on an issue,
   and prepare a pull request end to end, which means the tools
   that preparation needs are built here, not assumed: a local
   workspace, clone, branch, edit, commit under a named
   identity, and push with the write scope, each step fenced.
   Approval is two-stage and the order is honest: David approves
   the prepared branch before anything pushes, then approves
   opening the pull request; a rejected draft never reaches
   GitHub. Every write is a draft the human confirms
   (draft-don't-send applied to GitHub: the agent prepares,
   David approves, then it posts).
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
disconnect leaves no usable credential on the phone and states
plainly what, if anything, still lives at GitHub.

Unlocks: the connector shelf (Phase 12) has its pattern, and
the harness can finally work where David's work lives.

---

## Phase 12: later connectors, one at a time

Goal: the shelf grows by the same pattern, one connector per
mini-phase, in the order David picks (see Decisions).

Status note (2026-12-20): the forge family from the GitHub
alternatives list David shared landed together as 0.17.0,
five connectors in one stage (GitLab, Forgejo/Gitea/Codeberg,
Bitbucket, Azure DevOps, SourceHut), each with its case page
in docs/connectors/. Radicle is the named exception and is
not a connector at all: it has no accounts and no sign-in,
identity there is a key on a peer-to-peer network, so there
is nothing for a connect button to connect to. Its case
page (docs/connectors/radicle.md) records the exception.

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
   switch out, settings archived, credential deleted from
   Keystore and revoked at the provider where the flow allows,
   with the same plain-words statement as Phase 11 where it
   cannot) without disturbing the rest, proven once on a
   connector David no longer wants.

Gate (per connector): its one-page case is on file, reads work
on the real account, writes carry approvals, and removal leaves
the app whole with no usable credential behind (grep the
artifacts, same as Phase 11).

Unlocks: the harness reaches the rest of David's stack, one
proven door at a time.

---

## Phase 13: voice in and out

Goal: David dictates, the harness answers out loud. Capture,
transcription, and speech run on device; the turn itself follows
the brain David chose, and if that brain is cloud or free the
transcript leaves the phone like any typed chat, which the
voice screen states plainly.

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
   NDK, with the engine verified offline before it is offered,
   because a network voice would break the on-device claim;
   ONNX voices follow when the build is clean.
4. Wire the cascade: spoken question in, agent turn, spoken
   answer out, with the transcript kept as the chat record.
5. Add the voice settings: voice choice, speed, and the
   speak-replies switch, all named in 01-config.
6. Prove it on the phone: dictate a three-sentence job, hear
   the answer, and check the transcript matches what was said
   and what was spoken.

Gate: transcription of the named test phrase set lands within
the word-error ceiling named in 01-config on the TCL (measured,
recorded, and able to fail; the ceiling and phrase set are set
and recorded in STATUS.md before the phase starts, not chosen
by the builder at gate time); no think content is ever spoken
in a scripted thinking reply; voice works with the screen off
for a short exchange, and a world-acting ask with the screen
off waits for the screen, because spoken approval is not
approval.

Settled (David's order, 2026-12-21 00:11 EST): the emblem
carries voice states. When voice lands in this phase, the
workspace hero emblem animates with the voice so the mark
looks like it is talking: listening follows David's voice
level, speaking follows the app's speech. The emblem view
shipped in 0.20.0 is already state-driven with a reserved
level input (0 to 1) for exactly this, so Phase 13 feeds
the level without reworking the view.

Status (0.25.0, 2026-12-21): the phase is split in two,
at the feed's size limit. The APK had about 0.40 MiB of
headroom under the update feed's 100 MiB file limit, and
the on-device whisper-rs road (step 2 as written) adds a
native library that will not fit. Part one, shipped in
0.25.0, is everything that needs no new native library:
step 1 (capture through the shim, energy VAD and the
speech segmenter in core/05-voice-in, the device gate and
memory-fit check first, tap-to-talk from both composers);
transcription by the server road (the plan's later
transcription-roads note makes the server door the main
road: David's own Whisper door on the tailnet, with the
public twin as a named alternative; the road and both
addresses are named settings in 01-config, and the
on_device value exists and honestly refuses until part
two; partials land per completed segment because the
door answers request by request, it does not stream);
step 3 (Android's own TextToSpeech through the shim,
verified offline before it is offered, the
thinking-stripper in core/06-voice-out in front so no
think content is ever spoken, a speak control on replies
plus the speak-replies switch); step 4's cascade with
its two Gate rules (a voice session runs under a
foreground service and a wake lock so a short exchange
survives the screen going off, and a world-acting ask
with the screen off waits for the screen, because spoken
approval is not approval); step 5 (the Voice & speech
settings screen: voice choice, speed, speak-replies,
road, all named in 01-config); and the Settled emblem
paragraph above (the mic level feeds the emblem while
listening, the speech level while the app talks,
mechanical motion only). The voice screen states the
goal's privacy line plainly: when the brain is cloud or
free, the transcript leaves the phone like any typed
chat. Step 6 and the phrase-set half of the Gate are
David's on-phone proof and part two's work. Part two is
the on-device Whisper road: it waits on David's
feed-host decision, and its Gate values (the eight-phrase
set and the 10 percent word-error ceiling) are recorded
in STATUS.md now, before its builder runs. The full
record is docs/DRIFT-0.25.0.md.

Unlocks: the harness meets David where he actually is, talking,
and Phase 14 gets a front end worth offloading.

---

## Phase 14: cloud brain, the server offload

Goal: when the job is big, the phone starts it, the house
server does the heavy thinking, and the result comes back to
the phone. The Operit2 shape, on David's own iron.

Design note, David's own framing (2026-12-27): "Giving the
users the ability to use their home computer like an API
but with a secure connection, so it all stays local."

What that settles about the shape: the user's home computer
presents itself to their own harness as an API door; the
connection is the secure always-open line (the websocket
piece from the Antigravity study notes belongs to this
phase, as filed); and everything stays on the user's own
machines, with no vendor cloud in the middle.

Design note, harness build behavior (David, 2026-12-27):
the speed-up discipline the campaign itself runs on (shared
build cache, warm standing tree, carrying green results for
unchanged work instead of rerunning, build weight kept off
the small drive) is also how the harness should behave when
it builds for a user. When the harness builds a project, on
the phone for small work or through this phase's computer
arm for heavy work, it sets up and reuses a compiler cache
for the project's toolchain, keeps the project's build tree
and outputs warm between runs instead of starting cold, and
runs the full check suite only over what changed, carrying
prior green results for untouched modules. Cache location
and size are named settings, and the cache lives on the
drive with room, never filling the small system drive. This
is a spec note for now; it lands with the Phase 14 design
work, and no separate release is cut for it yet.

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
list covers, checked against request metadata (classes and
sizes), because the log itself never carries payloads.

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
   provider contract, behind the module's master switch. Server
   turns are plain completions: no tools, no agent loop, no Pal
   prompt, no memory recall. A named setting may add the Pal
   prompt or memory recall per caller, and that setting's screen
   states the risk in plain words; tools and the agent loop are
   never available to server turns at any setting, because
   caller text is untrusted input. The screen warns when the
   active brain
   is a paid or free cloud provider whose quota callers spend.
2. Add the guard settings: bind address locked to localhost,
   per-caller tokens David issues and can revoke one by one
   (localhost reaches every app on the phone, not only David's,
   so an unauthenticated caller is refused, always), a per-
   caller spend and rate cap, and the rate limits, all named in
   01-config.
3. Route server requests through the same context budget and
   diagnostics as chat requests; a server turn is a turn.
4. Prove it: a second app (or a curl from the phone's own
   shell) lists models and completes a chat through the local
   API while the app itself is in the background.
5. Prove the off state: with the switch off, the port is
   closed and nothing answers, verified, not assumed.

Gate: the API answers correctly from another process on the
phone; a caller without the token is refused, proven by test;
off means closed, proven by a refused connection; this
phase only starts if David confirms he wants the surface at
all (see Decisions).

Unlocks: the harness becomes a platform other tools can stand
on. Phase 16 follows this one; anything after Phase 16 is a
new guide.

---

## Phase 16: the built-in critic check

Goal: every finished run gets checked before it is presented
as done, and the check ships inside the harness itself. Any
user, on any model they already have, local on the phone or
over an API, gets the check for near zero tokens. Nothing in
this phase needs David's critic system: not the Critic
Workbench, not his critic corpus, not a specially trained
model. Those stay his. (David's constraint, 2026-12-22: other
people use this harness without needing his critic system, so
the check is built in and token-minimal whether the model is
local or API.)

Modules: a new core module for the check (number assigned at
build), 01-config, the agent session, the run store.

The check has two layers, cheapest first:

1. Code checks, zero model tokens. At run end, the run's own
   summary is verified against the run ledger the app already
   keeps. A claim of a written file needs an executed Write
   event for that path. A claim of passing tests needs a
   command event that ran them and an exit code that matches.
   Counts, paths, and refusals in the summary must match the
   records. This is plain code reading records, it runs on
   every run, and it cannot be talked out of a failure. A
   failed code check marks the run not done on its card, with
   the mismatch stated in plain words, and no model call is
   spent on a run whose own records already disagree with it.
2. A model pass, small and bounded, only when the code checks
   pass and the run did something worth judging. The model
   never sees the transcript. It gets an evidence pack built
   from the run store: the task line, the tool ledger in short
   lines (tool, target, result), and the run's final summary.
   It works from a check pack shipped with the app: short
   distilled rule lines (claims need records, a fix claim
   needs a reproduction, changes stay inside the ask, a
   refusal says why), held as a named settings string like
   the identity core, versioned with the app. It answers in
   one tight shape: PASS, or findings as EXPECTED / SAW line
   pairs, capped by a named maximum. The pass runs in its own
   clean context on the user's selected model, under its own
   named token budget, with thinking off or minimal where the
   provider allows it. A malformed answer counts as no
   verdict and is shown as no verdict, never as a pass.

Settings, all named in 01-config: critic_check_enabled
(master switch, default on), critic_model_check_enabled
(the model pass, default on), critic_check_max_tokens (the
budget for pack plus verdict), critic_check_max_findings,
critic_check_pack (the rule lines themselves). Switches off
return the pre-phase behavior exactly.

Loop-back: findings feed one more attempt with the findings
as its feedback. The same finding twice stops the run and
escalates to the user; more attempts past that point buy
nothing. The verdict renders as a critic card under the Work
summary, findings in plain words.

Steps:

1. Build the code checks against the run ledger, with tests
   drawn from real failure shapes: a summary claiming work no
   event backs, an exit code that does not match the claim, a
   path the ledger never touched.
2. Build the evidence pack builder, with its size charged in
   the run assembly budget and proven from a logged request.
3. Write check pack v1: the generic harness rules above,
   distilled to short lines. Lessons travel as constraints,
   not as transcripts; the pack is the whole of what ships.
4. Build the model pass and its verdict parser, with the
   no-verdict rule for malformed answers.
5. Wire the loop-back and the same-finding exit, and the
   critic card under the Work summary.
6. Prove it: stub-door drives showing the pack contents and
   the spend per check against the named budget, plus one
   live run on a free model checked end to end.

Gate: a run whose summary lies about its own record is
caught by the code checks with zero model tokens, proven by
test; the model pass's spend per check stays under the named
budget, proven from request logs; both switches off return
the pre-phase behavior byte for byte.

Boundary: this phase does not build, call, or restart the
Critic Workbench, which stays stopped under David's
2026-12-15 order. A user may point the model pass at any
provider they hold, including a privately trained model,
through the normal provider settings. That is configuration,
not a dependency.

Unlocks: a harness whose runs are graded against their own
records first and a small independent read second, for any
user on any model, with no second system to install.

Status (2026-12-28, 0.36.125): the deterministic layer is
built, in the form David ordered when he took the build
over from a stalled outside attempt: the Critic Workbench's
deterministic rule engine, ported into the harness as
core/37-run-checks, runs on-device at zero model tokens
over a Code run's changed files, with toggleable check
packs per language, and its verdict becomes the run's
verification text. The settings are named checks_enabled,
checks_auto_run, checks_fail_severity, and
checks_disabled_packs. Not built: this phase's model pass
(layer 2 above) and the claims-against-the-ledger checks
(layer 1 as specced above); the file checks are the layer
that shipped. The boundary holds: nothing here calls or
restarts the Critic Workbench.

Status (2026-12-29, 0.36.126): the pack set grows to
seventeen packs and 136 rules. Eight packs were added for
the languages named after 0.36.125 (HTML, PHP, C, Java,
C++, C#, SQL, and React idioms for JSX and TSX). The
workbench engine pins no tree-sitter grammar for those
languages, so the new packs are pattern based (plus the
html_dom primitive for HTML) and no grammar was added;
PACKS.md in core/37-run-checks records the per-pack rules
and the checks left out as not honestly expressible with
the ported primitives.

---

## Phase 17: output rules, enforced by the harness

Goal: standing output rules stop being advice to the model
and become behavior of the harness itself. Rule one is
David's dash rule: no em dashes and no double hyphens in
assistant prose. The identity core keeps carrying the
sentence as guidance; this phase is the guarantee behind it
(David's ruling, 2026-12-22, reversing the guidance-only
design of 0.29.0).

Modules: a new small module for output rules (number
assigned at build), 01-config, the chat and run render
seams.

Shape: a text transform in code, applied to assistant prose
before it renders, on chat replies, run summaries, and any
assistant prose surface. Prose only: fenced code, inline
code, URLs and link targets, and file paths are never
rewritten. Replacements follow the rule itself: commas,
periods, or colons as the sentence wants. Zero model
tokens, no repair loop back to the model. The transform
runs on the completed reply at the render seam, never
mid-stream, so partial words are never mangled. Speech
reads the filtered text, so what is spoken matches what is
on screen.

Settings, named in 01-config: output_rules_enabled (master
switch, default on) and one switch per rule, starting with
output_rule_no_em_dash (default on). The module is shaped
so the next rule David names lands as a setting and a small
transform in the same place, not as a new feature.

Steps:

1. Build the module and the dash transform, with tests
   drawn from real slips, including the AlphaSi run
   replies of 2026-12-22 that carried em dashes to
   David's phone.
2. Wire it at the render seam for chat and run surfaces,
   and at the speech seam.
3. Add the settings and their line on the settings screen.
4. Prove it: stub drives whose scripted replies are laden
   with em dashes in prose and in code, showing the prose
   rendered clean and the code untouched.

Gate: a dash-laden reply renders with no em dashes in its
prose and its code byte-identical, proven from captures and
the transform's tests; the master switch off returns the
pre-phase behavior byte for byte.

Unlocks: house rules the harness keeps itself, on every
model, including the local ones that ignore instructions.

---

## Phase 18: prompt economy, index in the prompt

Goal: tools, skills, and MCP servers stop taxing every
request with their full weight. The prompt carries an
index; schemas and texts load on touch and only on touch
(David's order, 2026-12-22: keep the tools, skills, and
MCPs from bloating the prompt as much as possible).

Modules: the tool registry and the agent session, the
skills module, 01-config, and the MCP surface when it
lands.

Shape: each tool family advertises one index line, its
name and a few words. A family's full schemas load when the
conversation touches it: a call into the family, a mention
the mention-gating already catches, or the model's own
request through a small loader tool. Skills ride as names
and one-liners under a hard index size cap; a skill's full
text loads only when the skill is invoked. MCP servers
register in the same index, and a server's schemas load per
server on first touch under a per-server cap. One named
ceiling covers the tool, skill, and MCP classes together,
shed by relevance with every shed logged, riding the
existing assembly budget and shed order. Mid-conversation
hygiene belongs to this phase: stale tool results shrink
and old images are evicted between compactions, under named
settings (the 2026-12-22 sweep's NEW GAP 17).

Settings, named in 01-config: prompt_economy_enabled,
the combined ceiling and the per-class shares, the skill
index cap, the per-server MCP cap, and the hygiene
switches.

Steps:

1. Family index lines and touch loading for the built-in
   tool families, the forge families first (they are the
   fattest).
2. The loader path for model-requested loads.
3. The skills index cap made a hard rule, full text on
   invocation only.
4. The MCP index contract written now, so MCP is born
   lean when it lands.
5. The combined ceiling, shed by relevance, every shed
   logged.
6. Hygiene: stale result shrink and image eviction.
7. Prove it: stub drives on a fat thread (every forge
   signed in, the full skill library) measuring standing
   load before and after, with request logs showing a
   family's schemas absent until its touch and present
   after.

Gate: standing load on the fat thread drops by a measured
amount stated in the release record; a family the thread
never touches never sends a schema; the ceiling sheds and
logs, never truncates in silence.

Unlocks: a harness that stays lean as its tool and skill
counts grow, which is the difference between a phone
harness and a prompt that eats the window before the user
speaks.

---

## Phase 19: goal runs, an end goal in and it runs

Goal: hand the harness an end goal and have it run until
the work is done, the way the original AndroidHarness does
it, with its shape read from its source on 2026-12-22 and
its weak points fixed. The running checklist is the
visible spine of the run (David's requirement, 2026-12-22).

Modules: the agent session and run management, the memory
crate's state stores, 01-config, the chat surfaces (goal
sheet, checklist dock, goal pill).

The original's shape, adopted: a /goal command opens a
setup sheet carrying the goal text (capped), a turn limit
(default 20, maximum 100), an optional check command that
must be seen passing after the last change, optional
budgets (tokens, cost, minutes), and a keep-improving
toggle with a user-written improvement queue, one
improvement per pass. Starting saves a GoalState per chat
inside the persisted run record, flushed to disk as the
run goes, so the goal survives a kill and a resume carries
it. After every finished turn, a judge runs: a separate
tool-less model call that reads the conversation and the
deterministic verification scan (which shell commands were
test, build, or lint runs, passed, failed, or gone stale
after later edits) and returns one verdict, met, continue,
blocked, or improve, with the goal split into named parts
and a done flag on each. A claim without evidence does not
count. On continue or improve, the harness itself sends
the next turn, carrying the check count, what changed, the
reason, and the next step. The run stops on met, on
blocked (it needs the user, and re-checks when the user
replies), on the turn limit, or on a budget pause. A
failed judge starts no new turn and says so. Plan runs
never goal-check; the two mechanisms do not combine.

Our corrections to the original, deliberate:

1. **The checklist persists.** In the original it is
   in-memory only and dies with the process while the
   goal survives, so a resumed run restarts with an
   empty list. Ours is stored with the goal record and
   restored on resume. It stays model-written through
   one checklist tool and re-injected every round, and
   the user watches it in a view-only dock with progress,
   like the original's.
2. **Checklist discipline lives in code, not only in
   the prompt.** One item in progress at a time is
   enforced by the store, and an item may be marked
   complete only when a tool result in the run ledger
   supports it, which is Phase 16's deterministic layer
   doing double duty.
3. **The judge's parts and the checklist are one
   list.** The original keeps the judge's breakdown and
   the model's checklist as separate inventions that can
   disagree. Ours: the judge's parts map onto checklist
   items, so what the user watches is what the verdict
   reads.
4. **Budgets are offered, not silently unlimited.** The
   original's all default off. The sheet shows the turn
   limit and the budget fields with the named default
   settings behind them, so an unlimited run is a thing
   the user chose, not a thing nobody set.

The Phase 16 tie: the goal check reuses Phase 16's two
layers, the deterministic claims-against-the-ledger check
first, the small evidence-fed judge second, under the
same token discipline. Phase 19 is the goal-shaped caller
of that machinery, not a second checker.

Steps:

1. GoalState and the persisted checklist in the run
   record, with resume restoring both.
2. The /goal sheet: goal text, turn limit, check
   command, budgets, keep-improving with its queue.
3. The verification scan (deterministic, in code) over
   the run's shell calls.
4. The judge call and its verdict parsing, fed the scan
   and the conversation, returning met, continue,
   blocked, or improve with per-part flags.
5. The continuation turns, the stop rules, and the
   notifications (reached, needs you, stopped at limit).
6. The checklist dock and the goal pill on the chat
   surface.
7. Prove it on the emulator against the stub door: a
   small end goal (build a named thing in the workspace)
   chains its turns to met; the app is killed mid-run
   and the resume carries goal and checklist both; a
   blocked case stops and asks; a tiny turn limit stops
   at the limit.

Gate: a goal run reaches met on evidence, not on the
model's say-so; the checklist on screen after a kill and
resume is the checklist from before the kill; every stop
rule fires in its proof drive.

Unlocks: the harness as David described it, an end goal
in, and it runs until the build is done, on the phone,
with the checklist where he can watch it.

---

## Phase 20: the proof shelf

Goal: bring Rattle's discipline into the harness in the
three forms that honestly transfer to Rust (David's
order, 2026-12-22, after the Rattle read). No Rattle or
AnTT code enters the harness, and no proof object from
their repo can check our Rust; what transfers is the way
of working, plus Rust-native tooling that really exists.

Shelf one, contracts at the seams. Every tool declares
its preconditions and postconditions as data in its
registration: what must hold before it runs, and what it
promises after. The runner checks the promises against
the run ledger and the real surface when the tool
finishes: the file changed as claimed, the path stayed
inside the workspace, the exit state matches the story.
A failed postcondition is a deterministic finding, fed
to Phase 16's first layer and named in the run summary.
This is Phase 16's claims-against-the-ledger rule grown
from summaries to every tool call.

Shelf two, property laws in the gates. Pure modules
carry their laws as property tests in the gate suite: a
stated law, and the machine hunts counterexamples across
generated cases. First laws, from modules that already
exist: the output transform never alters a protected
span; the workspace fence never resolves a path outside
its root; the updater accepts only a matching
fingerprint and signer; the session assembly charges
exactly what it sends. House rule, same family as the
debugging and linting law: a new pure module is not done
without its laws stated.

Shelf three, bounded proofs for the safety cores. Kani,
the Rust model checker, proves bounded claims about
small pure cores, run as a server-side gate, never on
the phone. The named cores, the places where being wrong
hurts most: the approvals floor decision (a BLOCKED
package refused at every rung, with no override path),
the workspace path fence, and the updater's
verification decision. Bounds are stated in the proof
files and in the release record. Bounded means proved up
to the stated bounds, and the record says so; nothing
here claims more than it proves.

What this phase is not: not a port, not a new language,
not a claim that the app is verified. The Android shell,
the inference engine, and every outside call stay
outside the proofs, in the open, the same honesty Rattle
prints on its own box.

Steps:

1. Contract fields in the tool registry, and the
   runner's postcondition checks wired into Phase 16's
   first layer.
2. Property law suites for the existing pure modules,
   starting with 26-output-rules, the 25-tools-workspace
   fence, and the updater verification.
3. The Kani gate on the server for the three named
   cores, bounds documented in the proof files.
4. The gate rule written into docs/RULES.md: a pure
   module is not done without its laws.

Gate: the three cores carry passing Kani proofs at
their stated bounds in a release record; a deliberately
broken postcondition in a test tool is caught by the
runner and lands in the run summary as a finding; the
property suites run inside the normal gate.

Unlocks: a harness whose strongest claims about itself
are checked by machines, at the three strengths that
actually exist for Rust, with the unproven remainder
labeled instead of hidden.

---

## Phase 21: Code and Assistant

Spec: docs/PHASE-21-ASSISTANT.md (David's order, 2026-12-24). The Chat mode is renamed Assistant and reshaped into a real assistant: a morning brief, standing jobs on schedules, and drafts held for his tap, all riding the Pals, memory, playbooks, run records, and approvals ladder that already exist.

---

## Phase 22: Pros and Crews

Spec: docs/PHASE-22-CREWS.md (David's order, 2026-12-24). Pals are renamed Pros, visible names only, and Crews arrive: a named group of two or more Pros holding one conversation together, each speaking from its own brain, prompt, knowledge, and memory, under the same tool ceilings and approvals ladder as solo chats. Addendum in the same spec (2026-12-24): Pros framed as specialist employees, crew talk confirmed full mesh, per-Pro skill access (the whole library or a chosen set, defaulting to snapshots only), and an editor input step (paste, upload, live token count beside each cap) that may ship with the rename.

---

## Run survival: agents do not die silently

Settled by David's order on 2026-12-22, after a
coordinator agent on our own build side ended marked
completed with no report and nothing delivered. The
harness he carries must never do that to him. This
section is law for the agent loop and for goal runs,
and its gate is a kill test, not a code read.

The record is the run. Every run writes its state to
its disk-backed record as it goes: the task, the
checklist, the step ledger, and a heartbeat naming the
last step and when it happened, flushed on every step
and on a short timer (Phase 19 keeps the original's
flush shape). If the process dies, the record survives,
and the run is resumable from it.

No silent endings. A run ends in exactly four honest
states: finished with a report, failed with a reason,
stopped by the user, or interrupted. Interrupted is
detected, never assumed and never dressed as success:
on startup, any record still marked active has no
living owner, the process that owned it is gone, so
the harness marks it interrupted in the open, with the
last step named. A run can never show as completed
without a terminal report written into its own record
by the harness itself.

No time limits (David's ruling, 2026-12-22). No clock
in the harness kills a tool call or a run. A call runs
until it finishes, or until David stops it. What the
harness owes him instead is sight: every active run
shows its current step and how long it has been on it,
so a call that is stuck is visible as stuck, in the
open, and the stopping is his. Heartbeats carry the
current step and its start time, so working quietly,
working slowly, and being dead stay three
distinguishable things: the first two beat, the third
leaves an ownerless record.

Resume, never restart blind. An interrupted run offers
resume from its last checkpoint. Completed steps are
not redone; the ledger is the evidence. Steps with
outside effects, writes and sends above all, carry
completion marks so a resume never double-writes or
double-sends.

Children are watched the same way. A run that spawns
child agents lists them in its record with their own
heartbeats. A child that ends without a report is
marked interrupted and surfaced to the parent, and the
parent may never report success over a child that
vanished. That is the exact failure this section
exists to forbid.

Gate, the kill test: start a run, kill the app process
mid-step, relaunch. The run shows interrupted with its
last step named, and resume finishes it without
repeating a completed step. This test rides the ship
gates for any release that touches the agent loop.

No compaction without progress (David's order,
2026-12-23, after a harness elsewhere compacted 2,731
times in 180 seconds with zero writes). Compaction
folds old messages into a summary, and what the
summary does not keep is gone. If the model re-reads
what was folded away, the conversation fills again,
compaction fires again, and a run can spend itself
folding and re-reading without ever moving. Progress
has one meaning in this rule: new tool results and
new writes since the last compaction. Re-reading
content the run has already seen is not progress, and
compacting itself is never progress. The loop counts
compactions that land with no progress between them;
the count and the limit are carried in the run record
and in the named setting
`compaction_no_progress_limit`. When the count
reaches the limit, the run stops as failed, with a
plain reason written into its own record naming how
many compactions ran and that no new tool result or
write landed between them. It never loops in silence.
A run that keeps producing new tool results and
writes compacts as often as it needs to; this rule
only stops compaction that buys nothing.

Gate for this rule: a scripted run that re-reads one
large file across repeated compactions stops at the
limit with the reason in its record, and a run that
keeps landing new tool results and writes is never
stopped by the counter. This gate rides with the run
survival build in the agent loop.

Build note: the persistence half rides Phase 19, where
it already lives; the sweep, the bounded calls, and the
kill test are agent-loop work, scheduled with Phase 19
unless David pulls them forward.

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
AndroidHarness's standing load alone is roughly six to eleven
times our entire window (23.1K against 4,096 at the wide end,
against 2,048 at the narrow end; its figures come from its own
source autopsy and are approximate across tokenizers). So this harness budgets context like money, per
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
  (name plus one line per skill) caps at 150 tokens standing on
  the local brain, which holds roughly a dozen entries, so the
  index pages by relevance and foreground app instead of
  pretending 50 skills fit in 150 tokens; the installed count
  and the paged-out count are shown, never silently dropped. A
  full playbook loads only when its trigger matches, and it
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
  brain holds the totals below. The budget is a table, not a
  number, and the router reads the target model's row before it
  hands over a conversation.
- **The meter is visible:** chat home shows tokens used against
  the active brain's window (the pattern from AndroidHarness's
  plus sheet, where Context and Usage sits at the top), and the
  loop logs every cap refusal in diagnostics. An overrun is a
  named refusal, never a silent truncation.

Standing total on the local brain, chat mode: about 625 tokens
before the user's first word (identity 400, environment 75,
skills index 150; plain chat loads no tool schemas). Agent mode
is where the caps collide: identity, environment, and skills
index (625) plus one tool family at its 1,200 ceiling is about
1,825, and memory recall (250) plus one perception summary
(300) on top reaches about 2,375, which does not fit a 2,048
window, before the conversation, tool results, or the answer.
So the caps are ceilings under a combined ceiling, not a sum
that fits by itself: the loop enforces a named combined cap per
brain class, reserves named room for the conversation and the
answer first, and sheds in a named order (perception summary
shrinks, memory recall shrinks, tool family narrows) with every
shed logged. On the smallest window an agent job runs leaner by
design, and the meter shows it; nothing truncates silently.
Conversation history outgrowing its reserve is compacted into a
summary with a visible marker naming what was folded, never
dropped in silence, and the AndroidHarness figures above are
re-derived from its source when Phase 5 starts, because this
guide carries them as an autopsy report, not as a citation.

---

## The open and private line

David's ruling (2026-12-22): the harness itself is meant to
be open source one day, while pieces of his own stack stay
proprietary, the critic system above all. The line is drawn
now, before more code lands, so no module has to be pried
apart later. David moves the line; this section records
where it stands.

The working repo is private forever. A public repo publishes
its whole history, not just today's code, so the open harness
will be published as a clean export containing only the open
crates. Nothing private was ever in that history because it
was never in that repo.

Open side, the grid and its standard tiles: the provider
system and the router, the model library, the agent loop,
the tool families and the workspace, approvals, memory,
skills and playbooks, the forge connectors, voice, the app
shell, and the Phase 16 check machinery with a small generic
starter check pack.

Private side, David's: the critic corpus and everything
trained on it, including any model weights; his production
check pack rule lines; the Critic Workbench and its
rulebook; his server side (the front door, his corpus, his
knowledge graph); his signing keys, update feed, and brand
artwork.

How the two sides meet: the open code holds only the socket,
a generic interface, never the private piece itself. Private
crates live in a private repo and are pulled into David's
build behind Cargo feature switches; a public build compiles
without them and the feature is simply absent. Interfaces
stay generic on purpose, so the socket does not leak the
design of what plugs into it. Data is not code: packs,
corpora, and weights are files, shared separately or never,
and nothing about them needs to live in any repo.

Build discipline from this ruling forward: every new module
lands on its side of the line at birth. A module that starts
mixing the two sides gets split before it grows. Which
license the open export carries is David's call, made when
the export is made.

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
- Phase 2 landed in 0.12.0: the router is David's design as
  confirmed 2026-12-15 (seamless switches on the free shelf,
  always logged, never resend a partial, quota switches at
  once, ordinary limits retry bounded first, window-respecting
  picks, ladder shelf -> local -> surface, pinned models never
  silently switched), with the named settings
  router_first_token_timeout_ms=6000,
  router_slow_backoff_ms=30000, router_rate_limit_retries=2,
  router_rate_limit_retry_delay_ms=3000, and
  router_max_switches_per_turn=4.
- Phase 3 landed in 0.13.0: the models.dev catalog is wired
  (Rust client in 16-cloud-brain, cached on the device with
  the named settings catalog_url,
  catalog_refresh_interval_hours=24,
  catalog_fetch_timeout_ms=15000,
  catalog_window_sanity_max=10000000, and a bundled snapshot
  dated by catalog_snapshot_date=2026-12-20 covering the
  free shelf). Windows now resolve preset default first,
  then the catalog, then unknown; a catalog window that
  fails sanity is refused to unknown, never handed to the
  router. The picker shows real windows, max reply, and
  capability chips from the catalog, the Thinking-only
  filter is honest now, and a provider answer's meta row
  may carry a list-price estimate marked "est." when the
  service reported usage. Pollinations is not in
  models.dev, so openai-fast stays window-unknown.
- Phase 4 close-out landed in 0.14.0: per-chat models (the
  picker's All chats / This chat scope writes the thread's
  providerId and modelId in the Rust thread store; a per-chat
  pick is that chat's pinned pick to the router), chat row
  actions (pin with a Pinned group, rename, chat details,
  multi-select with bulk archive and delete), saved answers
  (a Rust saved-answers store behind the meta row's Save
  toggle and the drawer's Saved surface), and Pals from
  step 6 (pa-pals: a Pal is a brain choice, a system prompt,
  a tool set, and an approval strictness, saved as named
  config, built-ins shipped as data; the prompt reaches the
  model on the remote, routed, and local paths; strictness
  is stored and its effective rung computed in the core,
  with a Pal's Full access taking effect only when the
  ladder itself is at Full access; tool sets are stored
  data only until Phase 6). The drawn icon set gained
  ic_compose, ic_widgets, and ic_phone, closing the last
  DRIFT-0.10.2 icon gaps.
- Phase 5 landed in 0.15.0: the agent loop is real. The
  transport-free session in core/07-agent-loop decides and
  the shell carries out its actions (the RouterSession
  pattern, over JNI): run states with working pause, resume,
  and stop; multi-step turns against the honest empty tool
  registry (a tool call gets the "no tools are connected
  yet" result fed back and the run renders that truthfully);
  plan mode with user approval riding the stored approvals
  rung, and dual planning with separate planning and
  execution model picks; context assembly under the
  per-class caps in 01-config with the Context tab showing
  the assembly's own numbers; and compaction under David's
  standing order (the summary call carries its own budget,
  compaction_summary_max_tokens, never shared with the
  answer; an incomplete summary retries once, then the run
  says plainly that compaction failed and continues with the
  oldest messages dropped, never silently and never the
  newest). The Code side of the home is the run's home:
  code threads, run records in RunStore, run state on the
  rows, and the run cards in the chat flow. Tool calls are
  stored in the session in the nested OpenAI wire shape
  regardless of the shape a shell reports, because strict
  doors reject the flat shape when it is fed back (proven
  live against the Kilo door, 2026-12-20). Subagent
  delegation (Phase 5 step 6) stays not built; its ledger
  rows stay named.
- GitHub sign-in pulled to the front (David, 2026-12-20:
  "We need to make sure we can login with GitHub. That's the
  whole point of this"). The Phase 11 sign-in stage shipped
  as 0.16.0, ahead of Phases 6 to 10: the connector contract
  and the device code flow in core/19-connector-github, the
  token in the Android Keystore vault, the connector screen
  with its health check, and the eight read tools registered
  in the agent loop when a job mentions GitHub (Phase 11
  steps 1, 2, 3, 5, 6 and the read half of the gate). The
  OAuth app "AlphaAide" is registered under the AlphaFlux-llc
  org with Device Flow enabled; its client ID
  (Ov23li6UbplK4q3TxVWx) is public, ships as the named
  editable setting github_client_id, and no client secret
  exists or may be created. Scopes are repo and read:user,
  with the honesty line on the sign-in screen: GitHub's repo
  scope covers write at their side, and our fence is that no
  write tools are built until the approvals stage (Phase 11
  step 4 stays in its place, behind Phase 7). Disconnect
  deletes the phone's copy and says plainly that the
  authorization itself is removed at
  github.com/settings/applications.
- The other forges landed together (David, 2026-12-20: "Ok
  add a way to connect to all of them", on the GitHub
  alternatives list he shared). Phase 12 executed for the
  forge family as 0.17.0: five connectors copying the GitHub
  template, one crate and one case page each. GitLab
  (core/20-connector-gitlab) uses the device authorization
  grant with scopes read_api and read_user and an editable
  base address; its shipped client ID waits on the AlphaAide
  app registration at GitLab, and until it lands the sign-in
  sheet says so plainly. Forgejo (core/21-connector-forgejo)
  is one connector for Forgejo, Gitea, and Codeberg by
  instance address: browser sign-in by authorization code
  with PKCE plus a paste-a-token door, under the no-scopes
  honesty line. Bitbucket (core/22-connector-bitbucket) and
  Azure DevOps (core/23-connector-azuredevops) are token
  doors only, each with its refusal or policy reason written
  in its case page. SourceHut (core/24-connector-sourcehut)
  is a token door with a deliberately minimal family
  (profile and git repositories). Radicle is the named
  exception, NOT built: it has no accounts and no sign-in,
  identity there is a key on a peer-to-peer network, so
  there is nothing for a connect button to connect to (case
  at docs/connectors/radicle.md). No write tools exist in
  any family; the approvals fence stands.
- Phase 6 landed in 0.18.0: tools. The chat tools family
  (core/08-tools-chat, one file and one contract per tool)
  registers 12 tools beside the connector families, loaded
  only when a run carries the family; a plain chat loads
  zero tool schemas (gate-tested). The read-only tools
  (calculate, datetime, render_html sandboxed) and the
  network reads (read_url behind the allowlist with the
  resolved-address guard refusing private, tailnet, and
  localhost answers and revalidating every redirect hop;
  web_search through the keyless DuckDuckGo door) run
  under the plan's privacy rules: a model-built query or
  URL carrying recalled context asks first through the one
  interim prompt, because the fetch itself is the leak.
  The intent tools draft and open the phone's own apps
  (draft_email, draft_sms, get_time on; set_alarm,
  set_reminder, open_app world-acting and default OFF
  until Phase 7; get_location sensitive, default OFF, and
  asks at every approvals rung). Every call renders as a
  proof-state card openable to its full record, which is
  also the executed-action ledger Phase 2 left owing:
  inputs, outcome, and proof on the record and in
  diagnostics. The toggle sheet writes every tool's named
  switch to 01-config. Local-brain calls ride the GBNF
  grammar (the model's reply is the envelope or plain text;
  a malformed call is refused with its reason, never
  executed; proven with the real model on the host). Pals
  tool sets now resolve to the real families, and the
  editor names the families that exist. Three additions
  from David folded into the same release: the GitLab
  client ID landed (the AlphaAide OAuth app registered
  2026-12-20; its public ID ships as the gitlab_client_id
  default, and the device endpoint was corrected to
  GitLab's real /oauth/authorize_device after the shipped
  path answered a live 404; the flow's first half is
  proven live against gitlab.com); the launcher icon is
  David's own artwork (adaptive icon plus legacy PNGs,
  source kept in the repo); and the chat home's platform
  title bar is removed (MainActivity takes the NoActionBar
  theme; its toolbar row is unchanged). Step 7, the
  supervised on-phone proof with David, is still owed;
  the defaults stay off until Phase 7.
- Phase 7 landed in 0.19.0: approvals. core/12-approvals
  holds the four-rung ladder (Confirm everything, Confirm
  risky actions, Full auto, Full access; Full access
  behind the device credential), the bundled BLOCKED
  floor (23 banking, authenticator, and crypto packages,
  never softenable), category guesses David can re-tier
  behind the credential, standing answers scoped to
  payload fingerprint and recipient with named expiries,
  the non-waivable list (the floor, the location ask,
  memory confirms, playbook installs), and the approval
  record log. Every classified tool call passes the
  ladder in the agent loop; the 0.18.0 interim prompt is
  retired; the rung in force prints on the tool card.
  The gate passed: a scripted fence proof
  (core/07-agent-loop/tests/fence_proof.rs) and a
  call-graph audit found no path around the ladder (one
  latent finding, F-1 in docs/DRIFT-0.19.0.md: the
  session fences only classified calls). Phase 11 step 4
  landed in the same release on top of the fence: the
  GitHub write tools (prepare, push, open, comment),
  two-stage, draft by default, off by default
  (github_write_tools_enabled), every executor requiring
  and consuming its approval record; the first live
  write is David's, on his phone. The same release
  carries the sign-in finish fix (both forges read
  form-encoded OAuth replies, a bad poll no longer ends
  a sign-in, failures log their kind only; David's retry
  is the closing proof), one door for sign-ins (both
  toolbar GitHub buttons open the "Sign in" list), the
  launcher icon on a white surround, and David's emblem
  as the workspace home hero.
- The multimodal stage landed in 0.20.0, pulled ahead of
  Phase 8 at David's order (2026-12-20 23:15 EST: "Pull
  the eyes and ears work forward"). LFM3-Omni-2B ships in
  the model library as a main-plus-companion pair
  (mmproj) over the pinned llama.cpp mtmd library: the
  on-device model can take photo and audio attachments in
  chat, with honest size and duration limits in named
  settings and the real media token count on the Context
  sheet. Speech out did not land: no runnable speech
  driver exists at the pinned commit, so it stays Phase
  13's remainder with the evidence recorded in
  docs/DRIFT-0.20.0.md. The same release closed finding
  F-1 (an unclassified executable tool call is a registry
  contract violation, refused at both layers), corrected
  Item B (the sign-in button opens a dedicated sign-in
  list screen, not a retitled Settings), made the
  launcher icon transparent at David's order (Item C,
  superseding the 0.19.0 white surround), and made the
  workspace hero emblem a living mechanical mark (Item
  D). Full record: docs/DRIFT-0.20.0.md.
- Phase 8 part one landed in 0.21.0: perception, masking
  first, and read-only hands (steps 1 to 3, the plan's own
  ship point), plus the self-screenshot slice. The phase
  splits here: steps 4 to 6 are 0.22.0, and step 7's
  supervised proof is David's on his phone. The same
  release carried the four 0.20.0 drift items: markdown
  bold in replies (A), per-chat model truth on restore
  (B), the multimodal_enabled settings switch (C), and
  agent runs feeding the hero emblem at the run level
  (D). Full record: docs/DRIFT-0.21.0.md.
- Phase 8 part two landed in 0.22.0: the action executors
  (step 4), the virtual display session over Shizuku
  (step 5), and the guards with the emergency stop and
  watchdog (step 6). The phase gate re-ran the Phase 7
  call-graph audit over the new executors and the Shizuku
  transport; no path around the ladder or the BLOCKED
  floor was found. The release also closed both carried
  items as far as the emulator allows: capture thumbnails
  render inside the run's tool cards (A; the live capture
  waits on a model that will call the tool), and the
  per-chat model restore sequence owed since 0.21.0 was
  captured end to end (B). Step 7, the supervised
  on-phone proof, is David's. Full record:
  docs/DRIFT-0.22.0.md.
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
- **The name is AlphaAide** (David's pick, 2026-12-20). An
  aide is an officer's personal assistant: carries the
  messages, keeps the record, remembers everything. That is
  the job. Collision-checked the same night: no app on either
  store, no GitHub project, no product, and no federal
  trademark found on a first look; alphaaide.com sits on a
  domain marketplace (about $4,965) if it is ever wanted.
  David's first pick, AlphaHarness, was dropped on evidence:
  a live company of that name already sells a harness for AI
  agents (alphaharness.ai). The icon is still open (see
  Decisions, Open).
- **The signing key is a fresh AlphaAide key** (David's call,
  2026-12-20): RSA 4096, CN=AlphaAide, cert SHA-256 begins
  175b1863, stored at app-android/alphaaide.keystore with its
  record in app-android/SIGNING.md. It signs every build from
  0.7.1 on and never changes. The day-one lab key
  (phoneagent.keystore) signed up to 0.7.0 and is retired;
  moving to the new key cost one uninstall and reinstall,
  once.
- **One app** (David's call, 2026-12-20): the harness grows
  inside this app, which is AlphaAide. There is no second,
  separate agent app. Chat-only use is this same app with the
  agent modules switched off, per the settings-switch law.
- **The face landed early** (David's call, 2026-12-20): the
  Phase 4 chat home was pulled forward ahead of Phases 1 to 3.
  The AlphaAide label, the drawn launcher icon (a geometric A
  monogram, generated by app-android/icon-gen), and the
  harness-look chat home (dark screen, model chip, bubble
  messages, rounded composer, utility actions in an overflow
  menu) shipped as 0.8.0, face only, no behavior change.
  Phases 1 to 3 (providers, router, model library) follow
  inside this face, in the order already set in this guide.
- **The 0.8.0 face was rejected; 0.9.0 rebuilt it to the
  reference standard** (David's verdict, 2026-12-20): David
  called the 0.8.0 face "AI slop" against the AnythingLLM
  Mobile onboarding screenshots from his own phone. It was a
  reskin of the lab layout, not a designed first run. 0.9.0
  (versionCode 13) rebuilt the first run to that reference
  standard: a real onboarding flow separate from the chat home
  (step bars at the top, model pick with drawn tier icons in
  white rounded tiles, a Recommended pill badge and accent
  border on the recommended tier, the confirm dialog with the
  real size, the download percent on the card itself with an
  accent outline, the honest skip line), then a Data Handling
  & Privacy step whose three claims were checked against the
  telemetry code (chats and the model stay on the device;
  pulses carry event names and diagnostic step notes only,
  never chat content; the Auto pulse switch turns them off).
  The chat home was cleaned in the same pass: the duplicated
  AlphaAide heading is gone (the name shows once, in the app
  bar) and the overflow affordance is a small round icon
  button. The onboarding shows only when no model is chosen
  and none is downloaded yet; after a model exists it never
  appears again. Engine, download, update, and telemetry
  behavior unchanged.
- **Design method: skeleton first, built inside out**
  (David, 2026-12-20): the new layout is built from the
  inside out. The skeleton UI goes in first: the frame, the
  flow, the empty slots where modules will live. Then pieces
  are added into the skeleton one at a time, each landing in
  its slot. A screen is never painted finished in one pass
  and called done. This is the grid-and-tiles law applied to
  the app's face: the frame is the grid, every later phase
  (providers, router, model library, tools) arrives as a
  module added into a slot the skeleton already holds.
- **The external-provider onboarding step is NOT faked**
  (settled with the 0.9.0 rebuild, 2026-12-20): the reference
  flow includes a "connect an external provider" step. Ours is
  not built and is not imitated in the onboarding. The skip
  line stays honest ("Use the app without one for now"). The
  provider step arrives with Phase 1, when the provider system
  is real.
- **The model recommendation is speed-first** (David's
  finding, 2026-12-20): David downloaded Balanced (the 2B) on
  his TCL (8 GB) and it typed too slow. The old rule badged
  the biggest model that fits in memory; fit is not speed.
  From 0.9.1 the badge follows typing speed: the pick is the
  largest comfortable model whose file is at most the named
  setting `recommend_speed_fraction` (0.10) of total memory,
  so on an 8 GB phone Lightweight carries the Recommended
  badge, Balanced is the middle choice, and Powerful the
  heavy one; the badge climbs to a bigger model only on a
  much stronger phone. The fit fractions (FIT_COMFORT 0.55,
  FIT_TIGHT 0.75) do not move: they are the safety line for
  what gets offered at all. Each tier card also carries a
  plain speed line ("Fastest typing on this phone", "Slower,
  thinks a bit more", "Slowest, best answers"). Standing
  note: the on-phone model is the offline floor, the brain
  that works with no signal at all. Real typing speed arrives
  with the provider doors (Phase 1) and the server door
  (Phase 14), where the heavy models run on hardware that can
  run them fast.
- **Updates announce themselves** (David's order,
  2026-12-20): an available update pops up on its own when
  the app opens. David lived the old way the same day: 0.8.0
  was published and the app never told him; he had to go
  hunting in the menu for Check for updates. From 0.9.2 the
  launch check shows a pop-up naming the new version and its
  release notes, with Update now (the same single updater
  flow the menu item runs) and Later (gone for that launch,
  back on a later one). At most one pop-up per launch, and a
  failed check stays silent in the diagnostics log: no pop-up,
  no error box.
- **The AndroidHarness face is the target, 100 percent**
  (David's order, 2026-12-20): the AndroidHarness UI is
  replicated in full, inside and out: the screens and flows
  on the surface, and the internal shape underneath them,
  rebuilt in our Rust and Java. David edits it into his own
  after it stands. 0.10.0 (versionCode 16) is that skeleton
  standing: HomeActivity is the launcher home, MainActivity
  is the one-thread chat screen, and Settings, Providers,
  and Guide are real screens. Wired real in 0.10.0: local
  chat, conversation persistence with the Chats list, model
  library with switching and favourites, the permissions
  rung setting saving, the Auto send setting, Find in chat,
  settings search, the launch update pop-up, and the
  telemetry toggles. Everything else is a labeled slot
  naming the phase that will fill it, never a fake working
  control.
- **Phase 1 landed in 0.11.0** (2026-12-20): the provider
  system is real. Its shape is the one this guide set: a
  Rust core (core/16-cloud-brain: preset catalog,
  chat-completions request builder, incremental SSE parser,
  stream session reusing the byte-safe ThinkFilter, HTTP
  error classifier, secret redactor, plaintext URL rule,
  /models parser) and a Java shell (ProviderStore,
  KeyVault, ProviderPresets, ProviderProbe, RemoteProvider)
  behind the existing Provider seam. Presets shipped: the
  AlphaFlux server door (public https door, tailnet
  alternate, key required), Custom endpoint, Ollama, LM
  Studio, Kilo free, and Pollinations free, plus six
  custom-style services with editable default bases and
  required keys (OpenRouter, OpenAI, Groq, DeepSeek,
  Together, Mistral). Keys sit in Keystore-wrapped
  app-private storage (AES-GCM); if the wrap itself fails
  the key falls back to app-private prefs with a marker
  and a diag line, recorded in DRIFT-0.11.0.md. The
  plaintext rule landed as planned: https required, http
  only for localhost or tailnet 100.64/10 with a warning,
  enforced in the Rust URL rule; the manifest's cleartext
  flag only makes those doors reachable at the socket
  level. Deliberately left: Anthropic and Gemini native
  shapes, OpenAI (Responses) as anything but a slot, the
  models.dev catalog with prices and cost tracking, per
  chat models, key pools and proxy, custom headers, and
  server-sized context windows. The router is Phase 2,
  untouched: a failed remote turn is stated plainly and a
  pop-up offers the on-device model, with no silent swap.
  Live proof before the build, from the VM: the server
  door answers 401 with an OpenAI-shaped auth error (door
  reachable, key gate real), Kilo keyless answered /models
  and completed a streamed kilo-auto/free reply end to end
  (that stream is now the crate's test fixture), and
  Pollinations answered /models while its completion alias
  was refused upstream with a 400, their fault, recorded
  honestly. Nothing in 0.11.0 is device-verified yet;
  David's phone is the first on-device check. Full record:
  docs/DRIFT-0.11.0.md.
- **The name is Alpha83** (David's coinage, decided
  2026-12-21): Alpha plus his birth year, 83. This
  supersedes the AlphaAide name settled 2026-12-20.
  David directed dropping the Alpha prefix, then
  supplied Nova and AlphaNova himself; both were
  killed by the sweep, and he then coined Alpha83.
  The 27-name sweep verdict for Alpha83 was MUDDY on
  exactly two doors David does not need:
  github.com/alpha83 is a dormant stranger's account,
  and alpha83.com has been registered since about
  2015 with no for-sale sign. There is no store app,
  no company, and no AI or software product on the
  name. The rename is brand only: package name,
  signing key, update feed, KeyVault record names,
  and the alphaaide://oauth scheme are unchanged.
  A formal USPTO trademark search is still owed
  before any public launch.
- **Dictation robustness is standing behavior**
  (David's order, given in the Inference room
  2026-12-22): "We also need to make sure the
  harness is set up for people like me that like
  to do speech to text. So it knows not to get
  off topic if a word gets jumbled up and to stay
  on topic etc or just simply ask a question."
  David dictates about 98 percent of his input
  and his speech to text scrambles words
  regularly, so this is core usability, not an
  edge case. Landed in 0.36.3 as the named,
  switchable behavior DICTATION_ROBUSTNESS:
  the setting dictation_robustness_enabled
  (default on, opt out by name) controls a
  standing block (dictation_robustness_block in
  01-config) that rides the standing context on
  both the agent run path and the plain Chat
  path. The block tells the model that voice
  input is a transcript rather than exact words,
  to read a jumbled word by the conversation and
  the work in flight, to never let a garble
  change the task, topic, or tools, to ask one
  short clarifying question only when two
  readings are both plausible and lead to
  different work (above all before a write, a
  send, or a delete), and to act on a clear
  reading without narrating the correction.
  The switch also sits on the Voice and speech
  screen. Full record: docs/DRIFT-0.36.3.md.
- **The critic check is built into the harness, for
  everybody** (David's ruling, 2026-12-22): other people
  use this harness without needing his critic system, so
  the check ships inside the harness and stays
  token-minimal whether the model is local or API. The
  shape is specced as Phase 16: code checks against the
  run ledger first at zero model tokens, then a small
  model pass fed a compressed evidence pack under a
  named budget, working from a distilled check pack that
  ships with the app. His critic corpus and any model he
  trains on it stay his private upgrade; the Critic
  Workbench stays stopped and is not part of this.
  Specced 2026-12-22; the build starts only on David's
  go.
- **The open and private line is drawn** (David's
  ruling, 2026-12-22): the harness is meant to be open
  source one day; his critic system, corpus, trained
  models, production check pack, server side, signing
  keys, feed, and artwork stay proprietary. The working
  repo stays private forever; the open harness will be
  a clean export of the open crates only, so no private
  material is ever in a public history. Private pieces
  meet the open code only through generic interfaces,
  from private crates behind build switches. Full
  section: "The open and private line" in this guide.
- **Phone first, always** (David's doctrine,
  2026-12-22): every other company builds for the
  computer and bridges to the phone; this harness does
  it backwards. It is built 100 percent for the phone
  first, because a person's phone never turns off, it
  is on 24/7, so the phone is the seat the agent lives
  in. Computers, TVs, and other machines are what the
  phone agent reaches, its arms and eyes, not the home
  it visits from. Other surfaces branch off the phone
  later and stay subordinate to it. Server offload
  (Phase 14) serves the phone; the phone never becomes
  a thin client for a computer's harness.
- **Output rules are enforced, and the prompt stays
  lean** (David's rulings, 2026-12-22): the em dash
  rule moves from identity guidance to a harness-side
  output filter (specced as Phase 17, reversing the
  guidance-only design of 0.29.0), and tools, skills,
  and MCPs are kept from bloating the prompt by the
  index-and-touch shape specced as Phase 18.
- **The harness keeps a running checklist** (David's
  requirement, 2026-12-22): work in flight carries a
  live checklist, the spine a goal run drives from.
  Today the app holds todo and checkpoint state inside
  the memory crate (2026-12-22 sweep), not a visible
  goal checklist; the goal-run phase that makes it one
  is specced as Phase 19, from the original
  AndroidHarness's machinery as read on 2026-12-22.
- **A skill's tool list asks; only the user's own
  Always approves** (David's ruling, 2026-12-22): a
  third-party skill's allowed-tools list never runs a
  tool on its own say-so, departing from the original
  on purpose. The approval ladder decides, exactly as
  if the model had asked. A tool a skill names runs
  without asking only where David himself has already
  granted an Always-style approval covering it, saved
  and revocable the same way as any other Always. The
  skill can point at the door; it cannot hold it open.
  This is the treatment the skills cluster build
  (sweep gap 21) follows.
- **Skills settlements** (David, 2026-12-22): skills
  the agent writes itself land live, as in the
  original, with no install gate. Skill pins do better
  than the original: a pin keys on the skill's name
  plus its source, so a user's copy and a project's
  copy of the same skill pin independently. Skill
  names allow a leading digit, the original's rule,
  chosen on merit at David's "we want the best": a
  skill name is data, not a code identifier, and the
  stricter rule only ever rejected names a user would
  naturally write.
- **Telemetry is named Beacon** (David, 2026-12-22):
  the harness's telemetry and diagnostics go to our
  own collector (the site behind pulse.itak.live),
  and Beacon is what the app and the docs call that
  road. The endpoint address is plumbing; the name is
  Beacon. OpenTelemetry is not required; the collector
  is ours, which was the point of the law.
- **Run survival** (David, 2026-12-22): agents in the
  harness do not die silently. The record is the run,
  endings are finished, failed, stopped, or detected
  interrupted, children are watched, and a mid-run kill
  test gates the agent loop. No time limits on calls:
  a call runs until it finishes or David stops it, and
  a long step is shown with its elapsed time, never
  killed by a clock. Specced in its own section of
  this plan.
- **The proof shelf** (David, 2026-12-22): Rattle's
  discipline enters the harness as tool contracts
  checked against the ledger, property laws in the
  gates, and bounded Kani proofs for the safety cores,
  specced as Phase 20. No Rattle or AnTT code enters
  the harness; the language stays Rust.
- **The releases feed moves to David's own server**
  (settled 2026-12-22, his call: whatever is best for
  the phone): the GitHub releases feed stays as the
  bridge until the switch release ships from both
  doors; after that, releases publish to the server
  door. This unblocks Phase 13 part two when it lands.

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
- **Voice timing.** Voice is Phase 13 in this guide, and David
  dictates almost everything. Pull push-to-talk dictation and
  spoken replies ahead (for example right after chat home), or
  keep the order and type through the middle phases. Trade:
  meeting David where he talks sooner, against reordering work
  the later phases stand on. (Raised by the five-critic panel
  on this guide, 2026-12-15; the order above is unchanged until
  David calls it.)
- **Mined pieces awaiting David's pick.** On 2026-12-22
  David dumped seven links in the Inference room and asked
  what can be taken out of them for this harness. The mined
  list (Magnitude, Decepticon, GPUI, the ASQ canon, Aikido)
  is filed as study material in
  docs/STUDY-2026-12-22-mined-for-the-harness.md. Trade:
  each piece is real leverage in its home phase, against
  scope the plan has not priced yet. Nothing in it builds
  until David picks the piece.
- **Goal runs.** A phase for handing the harness an end
  goal and having it run until the build is done, with
  the running checklist as its visible spine. Trade:
  true autonomy against every stop rule, budget, and
  escalation the loop needs to stay safe. The steps get
  written from a focused read of the original
  AndroidHarness's goal machinery (how a goal enters,
  how its checklist drives the loop, what keeps it
  going, what stops it). The read landed 2026-12-22
  and the phase is specced as Phase 19 in this guide.
  The build starts only on David's go, like Phase 16.

---

## Where this guide lives

This file is the plan of record for the harness phases.
PLAN.md stays the design study, ENDGOAL.md stays the goal in
David's words, STATUS.md and TODO.md track what is done. When a
phase in this guide and a phase in PLAN.md section 7 disagree,
this guide wins for order and gates, and the disagreement gets
flagged in STATUS.md the same cycle it is found.
