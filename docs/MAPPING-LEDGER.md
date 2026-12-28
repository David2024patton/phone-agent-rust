# Mapping ledger: AndroidHarness breakdown to the AlphaAide build

Written 2026-12-20. Docs only. No code was changed for this file.

Sources mapped, all read first hand this cycle:

- `~/workspace/rust-harness-scope/feature-map.md`: sections 1 and 3
  (features), section 2 (module structure), section 4 (the 107 tool
  list and counts).
- `~/workspace/rust-harness-scope/architecture-plan.md`: the 18 crate
  module grid in its section 2.
- `~/workspace/rust-harness-scope/build-plan.md` and
  `phone-agent-survey.md`: background. The architecture plan's
  original delivery shape (Rust growing inside their Kotlin fork)
  was superseded by David on 2026-12-19. The fork is study reference
  only. Our app is built from scratch in Rust with a thin Java shell.
- `docs/HARNESS-PLAN.md`: phases 0 to 15. The owning phase named in
  this ledger for anything not yet built comes from this file.
- `docs/DRIFT-0.10.1.md` and the eight `docs/drift/` lane files.
- Our actual build: the repo tree at HEAD c532924 (0.10.1) plus the
  uncommitted work in the tree at the time of writing (19 modified
  files, 7 new files or folders, per `git status` and
  `git diff --stat`). Work present in the tree but uncommitted is
  marked "in flight" wherever it is counted as present.

Status words, used exactly as the task defines them:

- PRESENT: in our build today. The row names where.
- PARTIAL: part of the row is real today and part is not. The row
  says which half is which. Added in the 0.11.0 update, where two
  rows landed in halves.
- SLOT: a labeled slot exists in our UI. The row names the slot and
  its phase.
- NOT-YET: no surface yet. The row names the owning phase from
  HARNESS-PLAN.md.
- UNCLASSIFIED: could not be classified. Goal zero. Result: zero.

Counts, counted from the rows in this file:

- Features (Part 1): 211 total. 53 PRESENT, 26 SLOT, 111 NOT-YET,
  21 PARTIAL, 0 UNCLASSIFIED. (Recounted from the rows after the
  0.25.0 update below.)
- Modules and crates (Part 2): 81 rows across the two breakdowns.
  41 mapped to a structure that exists today (real or stub crate,
  or a Java package), 40 NOT-YET. The two breakdowns overlap in
  job, so the combined count double counts some jobs; see the
  counted totals at the end of Part 2. (The 0.18.0 recount also
  corrects these Part 2 totals: the rows had moved to 34 mapped
  at 0.17.0 while the printed count still said 32.)
- Tools (Part 3): 107 total. 13 PRESENT, 0 SLOT, 94 NOT-YET. The
  first PRESENT is github_file: 0.16.0 registered the first real
  tool family in the agent loop's registry, eight GitHub read
  tools under our own names (github_list_repos, github_list_files,
  github_read_file, github_list_issues, github_read_issue,
  github_list_pull_requests, github_read_pull_request,
  github_workflow_runs), which do the read job of their
  github_file row. Their other three GitHub names (github_api as
  a generic door, github_search, github_create_pull_request)
  stay NOT-YET: no generic API door or search tool was built,
  and creating a pull request is a write that stays locked
  until the approvals stage. 0.18.0 adds two more of their 107:
  web_search under its own name, and web_fetch through our
  read_url (the guarded fetch; see the Web section in Part 3).
  Every other named tool still gets the plain no-tools result,
  fed back honestly.
  Beside their 107, 0.17.0 registers 34 forge read tools of
  our own (Part 3's forge section: GitLab, Forgejo, Bitbucket,
  Azure DevOps, SourceHut), all PRESENT, so the agent registry
  now carries 42 PRESENT named tools in total.
  (Count correction, 0.36.7: this chain once counted the
  github_file row as 1 tool instead of its 8 registered names,
  so every running total from here on read 7 low. The totals
  above and below are corrected; with the five workspace
  tools of 0.36.0 the exposed total is 83.)
  0.18.0 adds the 12 chat tools of our own (Part 3's chat
  tools section: calculate, datetime, read_url, render_html,
  web_search, draft_email, draft_sms, get_time, set_alarm,
  set_reminder, open_app, get_location), all PRESENT, so the
  registry now carries 54 PRESENT named tools in total.
  0.19.0 adds the four GitHub write tools of our own
  (github_prepare_pull_request, github_push_prepared,
  github_open_pull_request, github_comment_issue), all
  PRESENT behind the Phase 7 fence and the
  github_write_tools_enabled switch, so the registry now
  carries 58 PRESENT named tools in total, and their
  github_create_pull_request counts PRESENT through our
  prepare, push, and open tools doing its job in two
  approved stages.
  0.21.0 adds the three perception tools of our own
  (Part 3's perception section: current_app,
  screen_summary, screen_capture), all PRESENT, so the
  registry now carries 61 PRESENT named tools in total.
  0.22.0 adds the seven action tools of our own
  (Part 3's action section: tap, long_press, scroll,
  swipe, type_text, launch_app, system_button), all
  PRESENT behind the Phase 7 fence, so the registry now
  carries 68 PRESENT named tools in total.
  0.23.0 adds the seven memory tools of our own
  (Part 3's memory section: remember, forget, memory_list,
  scratchpad_write, scratchpad_read, todo_set, todo_list),
  all PRESENT behind the Phase 7 fence, so the registry now
  carries 75 PRESENT named tools in total, and their five
  memory names plus todo_write count PRESENT through our
  tools doing their jobs (recall as begin-time loading,
  not a tool).
  0.24.0 adds the three skills tools (Part 3's skills
  section: skills_list, skill_view, skill_manage) under
  their own names, all PRESENT behind the Phase 7 fence,
  so the registry now carries 78 PRESENT named tools in
  total, and their three skills names count PRESENT
  through them.
  0.25.0 adds no agent tools (voice is a composer and
  settings surface, not a tool family), so the registry
  still carries 78 PRESENT named tools in total.

Update, 0.11.0 (2026-12-20): Phase 1 landed. The rows it moved
were updated in place and the counts above recount them: the
free shelf, key testing, and custom cloud model IDs are PRESENT;
the live catalog row and the reasoning indicators row are
PARTIAL, in the halves their notes name; the provider-core crate
row in Part 2 is MAPPED now that core/16-cloud-brain is a real
crate. The full record is docs/DRIFT-0.11.0.md.

Update, 0.12.0 (2026-12-20): Phase 2 landed. The rows it moved
were updated in place and the counts above recount them: retry
on another model and fallback chains are PRESENT; the router
crate rows in Part 2 (router/, llm/, provider-core) now describe
core/18-provider-router as a real crate. The full record is
docs/DRIFT-0.12.0.md.

Update, 0.13.0 (2026-12-20): Phase 3 landed. The rows it moved
were updated in place: the live catalog row's catalog half is
real now (models.dev wired, prices, and the meta-row estimate),
so the row stays PARTIAL for its Usage screen half alone; the
provider-core crate row in Part 2 names the catalog client
inside core/16-cloud-brain. Feature counts do not move: no row
changed status word. The full record is docs/DRIFT-0.13.0.md.

Update, 0.14.0 (2026-12-20): Phase 4 close-out landed. Chat
agents (Pals) and Saved answers are PRESENT; Separate Chat
section, Pin/archive/select, Instructions and recall, and
Start screen and section settings are PARTIAL in the halves
their notes name. Per-chat models ride the Pin row's family
and the picker: a thread can carry its own provider and
model, treated as that chat's pinned pick by the router. The
full record is docs/DRIFT-0.14.0.md.

Update, 0.15.0 (2026-12-20): Phase 5 landed. The rows it
moved were updated in place and the counts above recount
them: Compaction rules and Verification cards are PRESENT;
Pin/archive/select/context is PRESENT now that its context
half (compaction) landed; Tool call rollup, Workspaces and
projects, Project chats, Agent questions mid run, Resume
card, Context and limits editing, Task wide limits, and
Context hygiene are PARTIAL in the halves their notes name;
the agent/ and agent-core rows in Part 2 are MAPPED now
that core/07-agent-loop is a real crate. Subagent
delegation (Phase 5 step 6) was not built and its rows stay
named NOT-YET; the message queue, steering, /btw, and the
Continue in Code offer stay named with their reasons. The
full record is docs/DRIFT-0.15.0.md.

Update, 0.16.0 (2026-12-20): GitHub sign-in landed, pulled to
the front of the line by David's direct order ahead of
Phases 6 to 10 (HARNESS-PLAN Phase 11, steps 1, 2, 3, 5, 6
and the read half of its gate). The rows it moved were
updated in place and the counts above recount them: GitHub
sign in is PRESENT (device code flow, token in the Keystore
vault, connector screen with health check); the github/ and
ui/github/ rows in Part 2 are MAPPED now that
core/19-connector-github, GithubActivity, and
GithubSignInSheet are real; github_file in Part 3 is PRESENT
through the eight shipped read tools named in the tools
count above. Write tools (Phase 11 step 4) stay NOT-YET
behind the approvals stage. The full record is
docs/DRIFT-0.16.0.md.

Update, 0.17.0 (2026-12-20): the forge family landed, at
David's direct order ("Ok add a way to connect to all of
them"), executing HARNESS-PLAN Phase 12 for the GitHub
alternatives list he shared. Five sign-in rows in 1.7 are
PRESENT (GitLab, Forgejo, Bitbucket, Azure DevOps,
SourceHut), each with its one-page case in
docs/connectors/; the five connector crates and the
ui/forges/ row in Part 2 are MAPPED; Part 3 gains the 34
forge read tools as PRESENT under our own names. Radicle
is the named exception, not built, with its reason in
docs/connectors/radicle.md: it has no accounts and no
sign-in, so there is nothing for a connect button to
connect to. The full record is docs/DRIFT-0.17.0.md.

Update, 0.18.0 (2026-12-20): Phase 6 landed (tools), with
three additions from David folded in. The rows it moved
were updated in place and the counts above recount them:
Automatic read only tools in Chat and Research across
providers are PRESENT; Reading and checking, Reminders,
alarms, timers, Tool call rollup and full screen reader,
and Agent questions mid run are PARTIAL in the halves their
notes name; the tools/ and reminders/ rows in Part 2 are
MAPPED now that core/08-tools-chat is a real crate. Part 3
gains the 12 chat tools as PRESENT under our own names,
and two of the map's own 107 (web_search, web_fetch) are
PRESENT. The executed-action ledger is real for tool
actions; Files changed tracking (home entry 16) stays
NOT-YET with its reason updated in its row, and no data
source was faked for it. Folded in at David's order: the
GitLab client ID ships as a setting default and the
device endpoint was corrected to GitLab's real one (the
full record is in the drift file); the launcher icon is
David's own artwork; and the chat home's platform title
bar is removed (MainActivity alone takes the NoActionBar
theme; its in-app toolbar row is unchanged). The full
record is docs/DRIFT-0.18.0.md.

Update, 0.19.0 (2026-12-20): Phase 7 landed (approvals),
with Phase 11 step 4 (GitHub write tools) riding on top
of the fence, plus the sign-in finish fix and David's
icon and logo orders. The rows it moved were updated in
place and the counts above recount them: Open a pull
request and Remembered tool permissions are PRESENT;
Phone control approvals is PARTIAL (the gate is real;
the hands are Phase 8). core/12-approvals is a real
crate: the four-rung ladder, the bundled BLOCKED floor
(23 packages), category guesses David can re-tier
behind the device credential, standing answers scoped
to payload and recipient with named expiries, the
non-waivable list, and the approval record log. The
interim prompt from 0.18.0 is retired; ApprovalPrompt
asks in its place and the rung in force prints on the
tool card. The GitHub write tools are two-stage
(prepare, approve, push, approve, open as draft) and
off by default; no write reaches GitHub without its
approval record. The sign-in finish fix: both forges'
reply parsers now read form-encoded replies as well as
JSON, a bad poll no longer ends a sign-in, and failures
log their kind only. Both toolbar GitHub buttons now
open the sign-in list. The launcher icon surround is
white and the workspace home hero carries David's
emblem. The full record is docs/DRIFT-0.19.0.md.

Update, 0.20.0 (2026-12-21): the multimodal stage landed,
pulled ahead of Phase 8 at David's order. It maps to no
row in the reference breakdown: their vision support rides
remote providers, while ours is an on-device model pair
(LFM3-Omni plus its mmproj companion) in the library, with
photo and audio attach in chat, so no Part 1, 2, or 3 row
changed state and the counts above stand. The release also
closed finding F-1 (unclassified executable calls are
registry contract violations, refused at both layers),
corrected the sign-in door (a dedicated SignInListActivity
replaces the 0.19.0 retitle), made the launcher icon
transparent at David's order, and made the workspace hero
emblem a living mechanical mark with a reserved voice
level input for Phase 13. Speech out stays Phase 13's
remainder: no runnable driver exists at the pinned
llama.cpp commit. The full record is docs/DRIFT-0.20.0.md.

Update, 0.21.0 (2026-12-21): Phase 8 part one landed
(perception and read-only hands, steps 1 to 3, the plan's
own ship point). core/09-perception is a real crate:
filters, masking through the approvals TierBook, the
compact summary under its named token cap, and the three
read tools (current_app, screen_summary, screen_capture)
riding the agent loop behind the Phase 7 fence, with
screen_capture a non-waivable ask at every rung
(ScreenshotAsk). The shell carries the accessibility
service, the per-session MediaProjection grant, and the
Eyes and screen reading settings screen with test rows
that run the same path the tools use. Phone control
approvals stays PARTIAL: the read half of the hands is
real, the action executors are 0.22.0. Part 3 gains the
three perception tools as PRESENT under our own names,
and the assistant/ row in Part 2 is MAPPED now that
09-perception carries the job. The release also carried
the four 0.20.0 drift items (markdown bold, per-chat
model truth on restore, the multimodal_enabled switch,
agent runs feeding the hero emblem). The full record is
docs/DRIFT-0.21.0.md.

Update, 0.22.0 (2026-12-21): Phase 8 part two landed
(the action executors, the virtual display session, and
the guards, steps 4 to 6). core/10-actions is a real
crate: the target resolver, one executor per gesture,
change detection with post-action analysis, the guards,
and the watchdog, all behind the Phase 7 ladder and the
BLOCKED floor. core/11-virtual-display is a real crate:
the session lifecycle policy in Rust, with the shell
carrying the Shizuku shim, the app-owned virtual
display, and the capsule viewer with takeover. The
emergency stop shares one latch in the core across the
notification action, the volume-down long press, and
the watchdog. Phone control approvals is PRESENT now
that the action half rides the same gate; Explicit
Shizuku access is PRESENT; Background and notifications
settings, the Shizuku compatibility runner, and Shizuku
failure reporting are PARTIAL in the halves their rows
name. Part 3 gains the seven action tools as PRESENT
under our own names, and the assistant/ row in Part 2
stays MAPPED with all three of its crates real. The
release also closed the two carried items as far as the
emulator allows: capture thumbnails render inside run
tool cards, and the per-chat model restore sequence
owed since 0.21.0 was captured end to end. The phase
gate re-ran the Phase 7 call-graph audit over the new
executors and the Shizuku transport; no path around the
ladder or the floor was found. The full record is
docs/DRIFT-0.22.0.md.

Update, 0.23.0 (2026-12-21): Phase 9 landed whole. The
Settings Memory row is a real screen now (switches, the
full list, add, edit, forget, clear, export, import);
Universal memory is PRESENT in both its rows; Project
memory is PARTIAL in the half its row names; the
memory-core row in Part 2 is MAPPED now that
core/14-memory is a real crate, and the data/db/ row
names the rusqlite store beside the thread store. Part 3
gains the seven memory tools as PRESENT under our own
names, and their memory group plus todo_write count
PRESENT through them. The release also closed the three
carried items: restored chats name the recorded model
after a re-pin, the Emergency stop subtitle says what
the switch does, and the hands notification carries a
drawn stop glyph. The full record is
docs/DRIFT-0.23.0.md.

Update, 0.24.0 (2026-12-21): Phase 10 landed whole.
core/13-skills is a real crate: the SKILL.md format
reader, the catalog, the budget-capped index that rides
standing in context, deterministic triggers (foreground
app through 09-perception, a /name mention, keywords),
and the pin store that holds a user playbook to the
exact text its owner approved. Ten per-app playbooks
ship as data inside the crate (Settings, Files,
Calendar, Photos, Chrome, Gmail, Messages, YouTube,
Maps, WhatsApp). User playbooks drop into a folder on
the phone or import as a file, show a deterministic
manifest (source, tools named, apps named, body size),
and install only through the non-waivable PlaybookInstall
approval, pinned by SHA-256 hash; any later change
re-asks. The Playbooks screen in Settings is the skills
manager, with a test card that shows what would load.
Bundled skills library and Skills manager are PRESENT;
Attach a skill is PARTIAL (a /name mention in the ask
loads the playbook; there is no separate attach button);
the skills/ and assets/skills/ rows in Part 2 are
MAPPED, with the shape divergence their rows name (ours
embed in the crate, ten playbooks, not an assets folder
of 24). Part 3 gains the three skills tools as PRESENT
under their own names. The release also carried the
release-notes fix: release.sh now refuses to publish
with empty or placeholder notes. The full record is
docs/DRIFT-0.24.0.md.

Update, 0.25.0 (2026-12-21): Phase 13 part one landed.
core/05-voice-in is a real crate (energy VAD, the speech
segmenter, the WAV writer, the transcription door client
for David's own Whisper door, the road choice, the device
and memory-fit gate) and core/06-voice-out is a real
crate (the thinking-stripper and the sentence chunker in
front of Android's own TextToSpeech through the shim,
verified offline before it is offered). Dictation is
tap-to-talk from both composers; the transcript lands in
the input per completed segment and stays as the chat
record; the Voice & speech settings screen is real
(master switch, road, public-door choice and sign-in,
door check, speak-replies, voice picker, speed). The
hero emblem takes the voice level while listening and
speaking. Voice input and Read replies aloud are
PRESENT; the §1.12 voice rows move as their notes say
(listening and speaking providers PARTIAL: the server
door and Android speech are real, the on-device Whisper
road and ONNX voices are Phase 13 part two, gated on
the feed-host decision); the data/audio/ row in Part 2
is MAPPED. Live Mode stays SLOT: dictation is
tap-to-talk, not a full-duplex live conversation mode.
The full record is docs/DRIFT-0.25.0.md.

One naming warning that runs through the whole ledger: the slot
labels inside the app (SlotActivity screens, settings rows) were
written against the build plan's phase numbers, while
HARNESS-PLAN.md numbers its phases differently for some of the
same work. Where they differ, this ledger gives the HARNESS-PLAN
phase, because the task names that file as the phase source, and
says so in the row.

---

## Part 1: Features

Grouped the way feature-map.md groups them. Feature wording is
theirs, shortened.

### 1.1 Chat (feature-map section 1, Chat)

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Separate Chat section | PARTIAL | The Chat section is real: Code / Chat toggle on the home drawer, its own recents list with pin groups, archive, multi-select, saved answers, and per-chat models (0.10.2 to 0.14.0). Drafts and a start preference have no surface; no HARNESS-PLAN Phase 4 step names them. |
| Chat agents (saved personas) | PRESENT | Pals landed in 0.14.0 (Phase 4, step 6): core/15-pals holds the records and built-in data, PalsActivity and PalEditActivity are the surfaces, and a Pal is a brain choice, a system prompt, a tool set, and an approval strictness, saved as named config. Knowledge files are not part of step 6's spec and are not built. |
| Pin, archive, select, context | PRESENT | Pin, archive, and multi-select are present: archive since 0.10.2 (Rust thread store flag), pin with a Pinned group and rename and chat details since 0.14.0, multi-select with bulk archive and delete since 0.14.0. The context half of this row is compaction, which landed with Phase 5 in 0.15.0 (see the Compaction rules row). |
| Image inspection (view / zoom chat image) | NOT-YET | Phase 6 (tools). |
| Automatic read only tools in Chat | PRESENT | Phase 6, step 2 landed in 0.18.0: calculate, datetime, read_url (allowlist plus resolved-address guard), and render_html (sandboxed) run as read-only tools in core/08-tools-chat, loaded only for runs that carry the chat tools family. |
| Research across providers | PRESENT | The web_search tool landed in 0.18.0 (Phase 6, step 2): keyless DuckDuckGo HTML door behind its named settings, result links unwrapped, and a query the model built from memory or context asks first through the interim prompt. The provider half landed in 0.11.0. |
| Reading and checking (web_search, web_fetch, citations) | PARTIAL | The search and fetch halves landed in 0.18.0 as web_search and read_url. Citations (a reply carrying its sources as checkable references) do not exist. |
| Rich replies and activity | NOT-YET | Phase 4 (chat home). In flight work covers plain text plus code rendering only (ReplySegments.java, CodeBlockView.java, uncommitted). Tables, charts, LaTeX and Mermaid have no surface. |
| Answers you can work with (attachments, gallery, Find, Quote, Regenerate) | NOT-YET | Phase 4. One piece exists: Find in chat (FindBar.java in MainActivity). Attachments, gallery, quote and regenerate have no surface. |
| Streaming answers | PRESENT | MainActivity plus ChatEngine plus ChatLog: streaming replies, think content hidden, Thinking animation. The fade-in, the plus N badge, Edit on the latest question and the Jump to section outline are not built. |
| Live Mode | SLOT | Settings row "Live Mode", slot labeled Phase 13. Matches HARNESS-PLAN Phase 13 (voice). |
| Reminders, alarms, timers | PARTIAL | The alarms and reminders halves landed in 0.18.0 (Phase 6, step 3): set_alarm opens the clock app with the alarm filled in, set_reminder opens the calendar editor unsaved; both are world-acting, default OFF until Phase 7, and ask through the interim prompt when on. Timers do not exist. |
| Retry on another model | PRESENT | Phase 2 landed in 0.12.0: the router (core/18-provider-router) retries an ordinary rate limit on the same door, then switches to another free shelf candidate, then the on-device model, for free shelf selections that were not explicitly pinned. |
| Saved answers | PRESENT | Landed in 0.14.0: the meta row Save toggle files an answer into the Rust saved-answers store (app-core saved.rs, SavedStore.java); the drawer's Saved chip opens SavedActivity with search, open-in-chat, and remove. Records carry a title snapshot and survive the chat's deletion. |
| Ask the agent to change settings | NOT-YET | Phase 6 (tools). No app_settings tool exists. |
| Instructions and recall (search_chats and friends) | PARTIAL | The instructions half is present since 0.14.0: a Pal's system prompt is stored on the thread and reaches the model on every path (remote system message, routed turns, the local session's system slot). Recall (search_chats and friends) stays Phase 9 (memory). |
| Continue in Code (offer_code_handoff) | NOT-YET | Phase 5 landed the run engine in 0.15.0; the handoff offer itself (a chat answer offering to continue as a Code run) was not part of the shipped scope and stays named. Closest owner: Phase 6. |
| Start screen and section settings | PARTIAL | Steps 1 and 5 are largely real: the model chip tops the chat with the picker behind it, and the settings screen is sectioned, searchable, and explained in plain words (0.10.1 on, Pals row added 0.14.0). Not built: the device-credential gate for dangerous values, changed-from-default markers, and per-setting reset from step 5. |
| Universal memory (Chat view) | PRESENT | 0.23.0, Phase 9: the Settings row "Memory" opens the real memory screen (switches, the full list, add, edit, forget, clear, export, import). |

Subtotal: 19 rows. 5 PRESENT, 1 SLOT, 9 NOT-YET, 4 PARTIAL.

### 1.2 Digital assistant

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Assistant over other apps | SLOT | Standalone settings row "Assistant over other apps", slot labeled Phase 8. HARNESS-PLAN Phase 8 builds perception and actions; the floating assistant panel itself is not a named step there. Perception itself landed in 0.21.0 (core/09-perception plus the accessibility service) and the actions it would drive landed in 0.22.0 (core/10-actions); the panel stays a slot. |
| Phones that cannot host it (role unavailable pages) | NOT-YET | Phase 8. No assistant role code exists. |
| Read text in images (offline OCR) | NOT-YET | Phase 8, step 1 (perception). |

Subtotal: 3 rows. 0 PRESENT, 1 SLOT, 2 NOT-YET.

### 1.3 Code conversations

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Telegram remote control | NOT-YET | Phase 12 (later connectors, order is David's pick). A settings row slot exists labeled Phase 12, counted here as NOT-YET because the row names no committed phase for Telegram itself. |
| Core Code chat | PRESENT | MainActivity chat: markdown-light plain replies, streaming, thinking hidden. Since 0.15.0 a Code thread's sends are agent runs: multi-step turns, grouped tool rows fed by the honest empty registry, plan steps with proof ticks, work summary and verification cards in the flow. The live clock and token counts that never drop are not built. |
| Context ring and permission mode | PRESENT | ContextSheet.java: real local window (LocalProvider.CTX_TOKENS, 4096), estimated breakdown, Limits tab with our real numbers, plus the ring row in PlusSheet.java. Permission mode has its own sheet (PermissionsSheet.java). Since 0.15.0 the Context tab also shows the last run's real assembly breakdown (the assembly's own loaded against cap numbers) and the Recovery tab is the real compaction surface; cost and cache stats inside the panel remain labeled slots, per drift 01 entry 4. |
| Subagent button | SLOT | Run shapes in the `runui/` package, shown as labeled previews through SlotActivity plus RunPreview. Phase 5 landed in 0.15.0 without step 6 (delegation), so no subagents run today; the slot stays. |
| Goals (/goal sheet) | NOT-YET | Phase 5, step 6 covers subagent delegation; a goal sheet with a judge is not a named HARNESS-PLAN step. Closest owner: Phase 5. |
| Floating task pill | SLOT | Run shape preview in `runui/` (Phase 5 slot family). No todo store exists. |
| Browser shortcut in the header | NOT-YET | Phase 6 (tools). No browser or preview surface. |
| Rich replies in Code | NOT-YET | Phase 4. See the Chat rich replies row: only code rendering is in flight. |
| Interactive concepts in chat (artifacts) | NOT-YET | Phase 4 at the earliest. Not a named HARNESS-PLAN step; closest owner is Phase 4 chat home. |
| Custom visuals from raw fences | NOT-YET | Phase 4. No fence rendering. |
| Responsive markdown tables | NOT-YET | Phase 4. No table rendering. |
| File diff sheets | NOT-YET | Phase 6 (tools and their cards). |
| Turn metrics | SLOT | One measured duration pill renders under a finished reply (ChatLog meta row). Token count, tokens per second and cache pills do not render, because the bridge reports none of them (drift 06, chat entry 16). Full metrics: Phase 4, step 3 (speed footer) plus Phase 5. |
| Tool call rollup and full screen reader | PARTIAL | The rollup half is real since 0.15.0: run tool events render as grouped rows in the chat flow, consecutive calls of the same tool folding into one box under the CHAT_TOOL_CALL_GROUPING setting, computed in core/07-agent-loop and rendered from RunStore records (RunRender). Since 0.18.0 the rows are proof-state cards (runui/ToolCard) and tapping one opens the full record (name, class, full input, full result, proof sentence) in the record sheet (ToolRecordSheet). A separate full-screen reader surface does not exist; the record sheet is the reader. Owner: Phase 6. |
| Inline Writing and Edit rows | SLOT | Run shape preview family in `runui/` (Phase 6 slot family). No file tools exist. |
| Verification cards | PRESENT | `runui/VerificationCard.java` renders in the run flow since 0.15.0, driven by the run record's verification string. No checks run yet (checks are Phase 6 and 7), so the card honestly reads "Checks not run" until they do. |
| Voice input | PRESENT | Real since 0.25.0 (Phase 13 part one): the mic buttons in both composers run tap-to-talk dictation, capture and Rust segmentation in 05-voice-in, transcription at David's own server door. The on-device Whisper road is Phase 13 part two; the road setting refuses it honestly until then. |
| Read replies aloud | PRESENT | Real since 0.25.0: the speak control on a reply and the speak-replies switch run Android's own TextToSpeech through the shim, verified offline before it is offered, with the thinking-stripper in 06-voice-out in front so think content is never spoken. |
| Fork a turn | NOT-YET | Phase 4. ChatStore threads exist, forking does not. |
| Resume and long chat paging | PRESENT | ChatStore.java plus app-core threads.rs and threads_jni.rs (in flight changes included): threads persist, the last thread resumes, history is held per thread. Paging of very long chats in complete turns is not separately proven. |
| Workspaces and projects | PARTIAL | The run's home half landed in 0.15.0: Code threads are their own list on the home, run records and state live in RunStore, and the workspace surface starts code runs. The workspace model itself (named workspaces, a picker per chat) still does not exist, and the drawer row still opens its slot. Owner: Phase 6 with the file tools. |
| The project screen | NOT-YET | Phase 5. No project screen. |
| The app workspace (reset) | NOT-YET | Phase 5. No workspace store to reset. |
| Project chats (name patterns, workspace picker) | PARTIAL | Code chats are real since 0.15.0: the Code mode list shows code threads (RunStore marks), with run state on the rows. Project name patterns and the workspace picker do not exist. |
| Project memory | PARTIAL | 0.23.0, Phase 9: every memory records its source chat, and recall loads per request across chats. Recall is not scoped per project or workspace; that half does not exist. |
| Message queue | NOT-YET | Phase 5 (agent loop, steering family). |
| Long press your own message (Retry, Copy, Edit) | NOT-YET | Phase 4. No long press menu on own messages. |
| Agent questions mid run | PARTIAL | The plan approval half is real since 0.15.0: a plan-mode run parks in waiting_approval and presents its plan in the chat flow with Run / Do not run actions. Since 0.18.0 a second question shape is real: a tool call that needs permission parks the run and asks, and the answer is recorded honestly, including a no. Since 0.19.0 the ask is the Phase 7 approval prompt (ApprovalPrompt: what is asked, which app, what changes, rung, expiry; Allow once / Always allow / Not now / Always deny where a standing answer is offered), and the 0.18.0 interim prompt is retired. Free-form agent questions (the ask_user shape) do not exist; the question shapes stay previews. Owner: Phase 6 (ask_user tool). |
| Phone control approvals | PRESENT | The gate half is real since 0.19.0 (Phase 7): PermissionsSheet carries the four-rung ladder (Full access behind the device credential), every tool call passes the ladder in the agent loop, the BLOCKED floor refuses at every rung, and ApprovalsActivity reviews tiers and standing answers. Since 0.21.0 the gate also holds the read half of the hands: perception and screen capture ride the ladder, and a screenshot is a non-waivable ask at every rung (ScreenshotAsk). Since 0.22.0 the action half rides the same gate: the seven action tools are classed world-acting, so each call passes the ladder and the Jarvis caps, and every executor re-judges the foreground against the BLOCKED floor before it acts. What is not proven anywhere yet is a live supervised run: Phase 8 step 7 is David's, on his phone. |
| Caveman reply modes | NOT-YET | No phase in HARNESS-PLAN names it. Recorded here so it is not silently missing. |
| Chat backup | SLOT | Settings row "Backups" (slot, no phase in the plan named on the row). HARNESS-PLAN has no backup phase; the export in Phase 9 step 1 covers memory only. Recorded as a slot with no owning phase. |
| Encrypted settings backup | SLOT | Same "Backups" settings row as chat backup. Same note: no owning phase in HARNESS-PLAN. |
| Workspace layout and appearance for Code | NOT-YET | Phase 4, step 5 (settings screen). The app ships one dark face today. |
| Desktop controls (keyboard shortcuts) | NOT-YET | No phase in HARNESS-PLAN names desktop controls. Recorded so it is not silently missing. |

Subtotal: 34 rows. 3 PRESENT, 14 SLOT, 17 NOT-YET.

### 1.4 Scheduled automations

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Schedule a message from the composer | SLOT | PlusSheet.java schedule row: disabled with "Write a message first" when the composer is empty, enabled with text, opening the slot labeled Phase 6. HARNESS-PLAN has no automations phase; tools is Phase 6, and the row's own label agrees with Phase 6. See the new drift entry in Part 4 on the reasons the source gives for disabling this row. |
| Chat scheduled messages by tool | NOT-YET | Phase 6 (tools). No automation tools. |
| Delete an automation | NOT-YET | Phase 6. No automations exist. |
| Occurrence safe runs | NOT-YET | Phase 6. No scheduler exists. |
| Unmetered only schedules | NOT-YET | Phase 6. |
| Background prompt tasks | NOT-YET | Phase 6, with the shell service glue. DownloadService is a foreground service for downloads only, not for prompt tasks. |
| AI assisted planner | NOT-YET | Phase 6. |
| Automation editor sheet | SLOT | Home Tools row "Scheduled tasks" opens the slot labeled Phase 6. |
| Run history | NOT-YET | Phase 6. |

Subtotal: 9 rows. 0 PRESENT, 2 SLOT, 7 NOT-YET.

### 1.5 Agent tools (feature groups)

| Feature group | Status | Where / slot / owning phase |
|---|---|---|
| Files (read, write, edit, patch, grep and friends) | NOT-YET | Phase 6, steps 1 and 2: the registry half landed in 0.18.0 (core/08-tools-chat is a real crate carrying the chat tools family). File tools themselves were not part of the 0.18.0 scope and do not exist. |
| File history and restore | NOT-YET | Phase 6. No file history store. |
| Shell (shell, background, packages, logcat) | NOT-YET | Phase 6. No shell tool or on device toolchain. |
| Git (ten git tools) | NOT-YET | Phase 6 (tools); the GitHub connector that sits on top is Phase 11. |
| Web (web_search, web_fetch, http_request, github_api) | NOT-YET | Phase 6, step 2. |
| Environment guide (env_status) | NOT-YET | The assembly half landed in 0.15.0: every run's context carries a built environment line (date, section, device, model) charged against the environment cap. The env_status tool itself is Phase 6. |
| Android builds on device (android_sdk_install) | NOT-YET | Phase 6. No on device build toolchain. |
| Web preview and browser control (15 browser tools) | NOT-YET | Phase 6. No WebView host or browser tools. |
| Workspace configuration (harness.json) | NOT-YET | Phase 6, with config values in core/01-config. No harness.json reader. |
| Plugin manager | NOT-YET | Phase 12 at the earliest (later connectors pattern). Not a named HARNESS-PLAN phase. Closest owner: Phase 12. |
| MCP | NOT-YET | No phase in HARNESS-PLAN names MCP servers. The settings row "Connected tools" is a slot that says exactly that. Recorded so it is not silently missing. |
| CodeGraph | NOT-YET | No phase in HARNESS-PLAN names it. Our repo map equivalent is also not built. |
| Subagents (task tool and controls) | NOT-YET | Phase 5, step 6. Not built in 0.15.0: the loop shipped single-run by design this cycle; delegation stays named here. |
| Subagent settings | NOT-YET | Phase 5, step 6. Not built in 0.15.0, same reason as the row above. |
| Skills, todos, and memory (core tools) | PRESENT | Memory and todos landed in 0.23.0 (Phase 9): core/14-memory is a real crate and the loop carries remember, forget, memory_list, scratchpad and todo tools. Skills landed in 0.24.0 (Phase 10): core/13-skills is a real crate and the loop carries skills_list, skill_view and skill_manage behind the Phase 7 fence. |
| Universal memory (full) | PRESENT | 0.23.0, Phase 9: the remember and forget tools exist behind the Phase 7 fence, recall loads per request under the memory cap, and the store is encrypted on-device with a password export. |

Subtotal: 16 rows. 2 PRESENT, 0 SLOT, 13 NOT-YET, 1 PARTIAL.

### 1.6 Files and editor

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Workspace file manager | NOT-YET | Phase 6. No file manager screen. |
| Code editor | NOT-YET | Phase 6. No editor screen. Deliberate divergence: theirs is a bundled JavaScript engine; ours, when built, is native views over Rust text logic (build plan section 2, Phase 9 in that plan's numbering). |
| Offline language tools | NOT-YET | No phase in HARNESS-PLAN names language tools. Recorded so it is not silently missing. |
| Recoverable drafts | NOT-YET | Phase 6. No editor, no draft store. |
| Diff viewer | NOT-YET | Phase 6. |
| Files changed tracking and rewind | NOT-YET | Phase 6. Reason updated in 0.18.0: the executed-action ledger is real now for tool actions (every executed call records its inputs, outcome, and proof in the run record and diagnostics), but it counts tool actions, not file changes, and there are still no file tools, so no truthful "N files changed" number exists. The home Tools subtitle (drift 03, home entry 16) still waits on a file-change data source; nothing was faked to fill it. Rewind does not exist. |
| Ask agent from a selection | NOT-YET | Phase 5 with Phase 6 file tools. |
| Safe saves | NOT-YET | Phase 6. |
| FTP and SFTP sync | SLOT | Settings row "FTP / SFTP sync" (slot, no phase in the plan). HARNESS-PLAN Phase 12 covers connectors one at a time; sync is not named there. |
| FTP sharing | SLOT | Settings row "FTP server" (slot, no phase in the plan). |

Subtotal: 10 rows. 0 PRESENT, 2 SLOT, 8 NOT-YET.

### 1.7 GitHub integration

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| GitHub sign in | PRESENT | Real in 0.16.0: GithubActivity (connector screen) and GithubSignInSheet (device code flow sheet), reached from the Settings Integrations row, the chat header GitHub button, the home header, and the quick menu. Token in the Android Keystore vault through KeyVault; scopes repo and read:user, with the plain-words honesty line that the repo scope covers write at GitHub's side and this app builds no writing tools. Health check is GET /user on the same screen. Matches HARNESS-PLAN Phase 11 steps 1, 2, 5. Since 0.19.0 both toolbar GitHub buttons open the sign-in list (the Settings screen titled "Sign in") instead of this screen directly, and the finish failure David hit on his phone is fixed: the reply parsers read form-encoded replies as well as JSON, a bad poll no longer ends the sign-in, and failures log their kind only. His retry is the closing proof. |
| GitLab sign in | PRESENT | Real in 0.17.0: GitlabActivity and GitlabSignInSheet, the GitHub pair's shape carried to GitLab's device authorization grant (17.1 and later), scopes read_api and read_user, base address editable so a self-hosted GitLab works. Token and refresh token in the KeyVault. One honest limit: this build ships with no GitLab client ID yet because the AlphaAide app registration at GitLab is not finished, so the sheet shows that plainly instead of a code; the flow itself is built and fixture-tested, and the ID lands as the gitlab_client_id setting when the registration completes. |
| Forgejo sign in | PRESENT | Real in 0.17.0: ForgejoActivity. One connector serves Forgejo, Gitea, and Codeberg through the instance address (default codeberg.org). Two doors: browser sign-in by authorization code with PKCE (redirect caught at alphaaide://oauth, no client secret; needs an OAuth app ID for the instance, which the screen explains and accepts) and a paste-a-token door that works on every instance today. The screen carries the no-scopes honesty line word for word: a token from this family carries everything the account can do, and this app builds no writing tools. Tokens in the KeyVault. |
| Bitbucket sign in | PRESENT | Real in 0.17.0: BitbucketActivity, a token door only. Bitbucket's OAuth flow needs the consumer secret inside the app; this app refuses to ship a service secret, and the screen says so in plain words. The user creates an Atlassian API token and pastes it with the account email; the email is a plain preference, the token lives only in the KeyVault. Health check is GET /user on api.bitbucket.org/2.0. |
| Azure DevOps sign in | PRESENT | Real in 0.17.0: AzureActivity, a personal access token door. The organization name is a plain preference (the azuredevops_org setting carries the shipped default shape), the PAT lives only in the KeyVault. Microsoft's device flow is named in the connector case as policy-dependent and is not built. Azure calls issues work items and the screen and tools say so. |
| SourceHut sign in | PRESENT | Real in 0.17.0: SourcehutActivity, a personal token door, the family's minimal member by design: it reads the profile and the git repositories over SourceHut's GraphQL APIs and claims nothing else (no ticket, todo, or list tools). Token only in the KeyVault. |
| Import a repository | NOT-YET | Phase 11, step 3 (read tools) and step 4 (workspace and clone). |
| Commit and push sheet | NOT-YET | Phase 11, step 4. |
| Open a pull request | PRESENT | Real in 0.19.0 (Phase 11, step 4): github_prepare_pull_request prepares a branch and change set locally (no write), github_push_prepared pushes it after the stage one approval, github_open_pull_request opens it after the stage two approval, as a draft unless that approval says otherwise. The family is off by default (github_write_tools_enabled), every executor requires and consumes its approval record, and the first live write is David's, on his phone. Fixture and approval-record proof only so far. |
| GitHub push presets | NOT-YET | Phase 11. Presets and their scheduling are not a named step; closest owner is Phase 11. |
| Doctor GitHub check | NOT-YET | Phase 11 with Phase 6 tools. No doctor tool exists. |

Subtotal: 11 rows. 6 PRESENT, 0 SLOT, 5 NOT-YET.

### 1.8 Remote development over SSH

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| SSH connections | NOT-YET | No phase in HARNESS-PLAN names SSH workspaces. Closest owner: Phase 12 (later connectors) or Phase 14 (server offload connection habits). Recorded so it is not silently missing. |
| SshFs workspace | NOT-YET | Same as above. |
| Remote agent execution | NOT-YET | Same as above, with Phase 6 tools. |
| SSH status bar | NOT-YET | Same as above. |
| Saved SSH profiles | NOT-YET | Same as above. |

Subtotal: 5 rows. 0 PRESENT, 0 SLOT, 5 NOT-YET.

### 1.9 Terminal and shells

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Command routing by target | NOT-YET | Phase 6 (shell tool) with Phase 8 for privileged routes. |
| Explicit Shizuku access | PRESENT | Phase 8 part two (0.22.0): the shell carries the Shizuku shim (ShizukuShim.java over the vendored official API and provider jars, app-android/libs), the manifest registers the Shizuku provider and the API_V23 permission, and the Hands screen requests permission and reports the installed, running, and permission states in plain words. Raw point input on the capsule display goes through Shizuku only when it is paired and ready. |
| Wireless ADB pairing | NOT-YET | No phase in HARNESS-PLAN names it. Recorded so it is not silently missing. |
| Dhizuku Device Owner | NOT-YET | No phase in HARNESS-PLAN names it. Recorded so it is not silently missing. |
| Optional root access | NOT-YET | No phase in HARNESS-PLAN names root access. The approvals floor in Phase 7 is the closest relative. |
| Bundled Bash by Android version | NOT-YET | Phase 6. No on device shell exists at all today. |
| Interactive terminal | SLOT | Home Tools row "Terminal" opens the slot labeled Phase 6. Matches the tools phase family in HARNESS-PLAN Phase 6. |

Subtotal: 7 rows. 1 PRESENT, 1 SLOT, 5 NOT-YET.

### 1.10 Reliability

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Setup without storage access | NOT-YET | Phase 4 (first run and chat home). Onboarding exists, but storage access is not part of its flow. |
| Background and notifications settings | PARTIAL | The Settings row is still the Phase 8 slot. The real halves live on the Hands screen since 0.22.0: the background work switch (hands_background_work_enabled, off by default) gates virtual display sessions, and a persistent notification with a stop action rides every armed hands run. A general background and notifications settings surface does not exist. |
| App language (21 languages) | SLOT | Settings row "App language" (slot, no phase in the plan). The app ships English only. |
| Update install route | PRESENT | Updater.java, UpdateReceiver.java, UpdatePrompt.java and the launch update pop up (0.9.2): checks the release feed, downloads in the background with resume, offers install. The route is the Android installer only; root and Shizuku install routes do not exist. |
| Learn and tips | PRESENT | GuideActivity.java plus the "Learn AlphaAide" card at the top of SettingsActivity. Guides are ours and in English only; tip cards during a run do not exist. |
| Foreground service | PRESENT | DownloadService.java: a foreground service with a wake lock keeps downloads alive with the screen off. There is no agent run service, because there are no agent runs. |
| Live activities on Android 16 | NOT-YET | No phase in HARNESS-PLAN names it. Recorded so it is not silently missing. |
| Shizuku compatibility runner | PARTIAL | Phase 8 part two (0.22.0): the Hands screen and the capsule run the session policy against live Shizuku facts (installed, running, permission, boot count) and show the resulting state in plain words. There is no dedicated self-test runner, and no Shizuku exists on the emulator, so the paired path itself is unproven until David's phone. |
| Shizuku failure reporting | PARTIAL | Phase 8 part two (0.22.0): pairing loss, reboot loss, and a stopped Shizuku are named policy states in core/11-virtual-display, each with a user line and a diagnostics line, surfaced on the Hands screen and in the capsule; the re-pairing prompt is a planned state, never a silent stop. There is no separate failure report surface. |
| Resume card (interrupted tasks) | PARTIAL | The honesty half landed in 0.15.0: RunStore sweeps records left mid-run by a dead process to "interrupted" at launch, and the Code list shows that state on the row instead of a stale Running. The card half (a resume offer that restarts the run) does not exist; resuming today means sending a new run in the same thread. |
| Troubleshooting | SLOT | Settings row "Troubleshooting" (slot, no phase in the plan). The real piece today is Share debug log (DiagShare.java), reachable in Help & about. |
| Provider request log | SLOT | Settings row "Provider request log" (slot, no phase in the plan). The surface is still a slot, but its text was reworded in 0.11.0: it no longer claims chats run only on this phone. Provider requests go to the on-device diagnostics, with secrets redacted by the redactor in core/16-cloud-brain. |
| Storage inventory and cleanup | SLOT | Settings row "Storage" (slot, no phase in the plan). |
| Settings search | PRESENT | SettingsActivity.java: a search field filters the settings list by row title and subtitle, live today. It does not yet open a page, expand a closed section and highlight one control the way theirs does. |
| Auto continue | NOT-YET | Phase 5. |
| Stream stall timeout | PRESENT | 0.36.78 (KG18): the stall module in core/16-cloud-brain owns the guard, armed on the stream session and fed proof of life on every read (keep-alive lines included); windows resolve from the named provider_stream_stall_* settings in core/01-config (15 minutes default, 10 local, 5 minutes reasoning first output, 10 self-hosted first output, clamped 30 seconds to 60 minutes, zero is Never); the shell watchdog in StreamStallGuard.java rides RemoteProvider.streamReply and settles a fired stall with the plain-words cause. The Settings picker surface for the timeout is not built; the value is a named setting only. |
| File writes as text | NOT-YET | Phase 5 with Phase 6 file tools. |
| Resume prompt | NOT-YET | Phase 5. |
| Context and limits editing | PARTIAL | The showing half is real since 0.15.0: the Context tab renders the last run's assembly breakdown from the assembly's own numbers, and the Recovery tab shows the thread's compaction state and the standing rules read live from the core config. Editing the summary, pinning instructions and removing older context do not exist. |
| Compaction rules | PRESENT | Landed in 0.15.0 under David's standing order: the summary call carries its own budget (compaction_summary_max_tokens), an incomplete summary retries once, then the run states plainly that compaction failed and continues with the oldest messages dropped, never the newest; trigger fraction and keep-recent are named settings, and the Recovery tab is the surface. |
| Task wide limits | PARTIAL | The limits exist as named core settings since 0.15.0 (agent_max_steps, agent_turn_token_budget) and the Recovery tab shows the loop ceiling read live from the config. Per-task editing of them does not exist. |
| Approvals from the notification shade | NOT-YET | Phase 7 (approvals). |
| Remembered tool permissions | PRESENT | Real in 0.19.0 (Phase 7, step 3): standing answers (always allow / always deny) are stored per app and action, scoped to the payload fingerprint and recipient they were given for, with a named expiry; a changed recipient or payload asks again. They are created only through the approval prompt, and ApprovalsActivity lists them for review and one-by-one revoke. The non-waivable list never offers a standing answer. |
| Shared drawer and sidebar tree | PRESENT | In flight: HomeActivity plus HomeSurface.java plus HomeRows.java (all uncommitted or modified in the current tree) build the drawer over the 07 home surface, with the project and chat tree, search, and the Tools footer. This is the work that closes drift 03 entries 1 and 2, which DRIFT-0.10.1 listed as not fixed. Wide window sidebar form is not built. |

Subtotal: 24 rows. 5 PRESENT, 4 SLOT, 12 NOT-YET, 3 PARTIAL.

### 1.11 Models and providers

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Continue with ChatGPT (accounts) | SLOT | Settings row "Connected accounts", slot labeled Phase 12. HARNESS-PLAN Phase 12 is later connectors; a ChatGPT account route is not named there. |
| Built in keyless Harness provider (free shelf) | PRESENT | Phase 1 landed in 0.11.0: Kilo (https://api.kilo.ai/api/gateway, default kilo-auto/free) and Pollinations (https://text.pollinations.ai/openai, default openai-fast) ship as keyless presets in the Rust preset catalog (core/16-cloud-brain) and in the Add provider sheet. One honest caveat: Pollinations answers its /models list, but its completion alias is currently refused upstream with a 400; see docs/DRIFT-0.11.0.md. |
| A2Agent preset | NOT-YET | No A2Agent preset ships in 0.11.0. The preset catalog (Rust core/16-cloud-brain, read by the shell through ProviderPresets) carries our six core presets plus six custom-style services; A2Agent is not one of them. It is connectable only if it offers an OpenAI-compatible endpoint, through the Custom endpoint preset. |
| Core provider types | PRESENT | The OpenAI-compatible shape is now the implemented general shape behind the Provider seam: the wire work (chat-completions request builder, incremental SSE parser, stream session, HTTP error classifier) lives in the Rust crate core/16-cloud-brain, with LocalProvider (local GGUF through 04-inference) and RemoteProvider in the shell behind the same seam. Anthropic and Gemini as separate wire types are still NOT-YET, and OpenAI (Responses) stays a labeled slot: a different API shape, not the chat-completions shape. |
| Fast provider setup | PRESENT | AddProviderSheet.java plus ProviderForm.java: a three step flow (picker, form, confirmation). The form carries name, base URL, the key as a masked password field (Replace in edit mode), and a model field; a plaintext warning shows before save, a bad URL is refused with its reason, and Test connection proves the door from inside the flow. Step 1 lists all six core presets, including the AlphaFlux server door, Kilo, and Pollinations rows added to ProviderCatalog.featured() at integration. |
| Connection controls (key pools, proxy) | NOT-YET | One key per provider is real and tested in 0.11.0: the key is held per provider record (ProviderStore) in KeyVault, and the add and edit flow tests the connection. Pools of up to 20 named keys, rotation and per provider proxy still do not exist. Owner: Phase 1 remainder. |
| Key testing | PRESENT | Test connection in the add and edit provider flow (ProviderProbe): GET /models first, a one-word completion as the fallback when the list route answers 404 or 405 or comes back empty, and a plain-words result either way. Models from a successful probe are tappable to fill the Model field. |
| Vision support follows the model | NOT-YET | Phase 1 remainder. The live model lists carry model ids only, with no capability data, so there is nothing honest to follow yet. |
| Custom cloud model IDs | PRESENT | The provider form (Add provider sheet, step 2) has a Model field, and the picker fills from live lists: models returned by a successful probe are tappable into the field, and the chat picker lists each provider's live-fetched models. |
| Live catalog, prices, and Usage screen | PARTIAL | The live half is real: the model picker reads each configured provider's live /models list, with favourites and recents across sources. The catalog half landed in 0.13.0: the models.dev catalog is wired (Rust client in core/16-cloud-brain, cached on device with a named refresh interval, bundled snapshot for the free shelf), windows and capability flags reach the picker, the router, and Context & limits, prices show in the catalog search, and a provider answer's meta row can carry a list-price estimate marked "est." when the service reported usage. What keeps the row PARTIAL: the Usage screen stays a settings slot with no phase in the plan, and endpoint pinning from the catalog (Phase 1, step 5, second half) is not built; no endpoint is read from the catalog today. |
| Thinking controls follow the model | SLOT | ThinkingPopup.java exists in the chat header flow, and remote reasoning is now separated and hidden by the stream session in core/16-cloud-brain (reasoning deltas and in-content think blocks both count as thought, never shown). Per model level tables, custom levels and CEL mapping do not exist. Owner: Phase 1. |
| Dual planning | NOT-YET | Phase 1. Not a named step; closest owner is the provider system. |
| Per chat models | NOT-YET | Phase 1 remainder. One active provider and model still serve all chats in 0.11.0, and the picker footer says so ("For all chats"). |
| Fallback chains | PRESENT | Phase 2 landed in 0.12.0: the Fallbacks card in Models & providers is the real router surface, opening RouterActivity (router on/off, free shelf order with per-door switches and reorder, Switch rules card). The fallback order is another candidate on the shelf (another model, then another door), then the on-device model, then a plain-words dry-shelf message. |
| One provider list | PRESENT | ProviderCatalog.java is the one list behind both ProvidersActivity (settings) and ModelPickerSheet (in chat). Disable and reorder controls from their version do not exist. |
| Favourites and Recents | PRESENT | ModelPickerSheet.java: All models, Recent and Favourites tabs, kept deliberately after drift entry C8 ruled the emulator capture incomplete against David's phone captures. |
| Provider first picker | PRESENT | ModelPickerSheet.java (923 lines): opens on the active provider, searchable, with a Manage providers route. The Use model confirm staging from their version is not copied. |
| Manage models (visibility) | SLOT | Model picker "Edit list" opens the slot labeled Phase 1. Per model visibility checkboxes do not exist; 0.11.0 did not change this row. |
| Reasoning indicators | PARTIAL | A thought flag exists for remote streams: the stream session in core/16-cloud-brain marks reasoning as thought (separated, never shown). There is no per-model indicator surface in the UI. Owner: Phase 1 remainder. |
| Custom provider headers | NOT-YET | Phase 1. No header fields exist on the provider form in 0.11.0. |
| Bulk provider actions | NOT-YET | Phase 1. No multi select in ProvidersActivity; edit and delete are per provider in 0.11.0. |
| Real context limits (server sized) | NOT-YET | Phase 1 remainder, with the context truth rules: the serving size wins. A remote window is shown only when it is known; the picker shows none rather than inventing one, and a server's props endpoint is not read. The local window (4096) stays real and shown. |

Subtotal: 22 rows. 9 PRESENT, 3 SLOT, 8 NOT-YET, 2 PARTIAL.

### 1.12 Voice and speech

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Providers for listening and speaking | PARTIAL | Part real since 0.25.0 (Phase 13 part one): listening runs through David's own Whisper door (the client in 05-voice-in) and speaking through Android's own TextToSpeech (06-voice-out in front of the shim). Not yet: the on-device Whisper provider and ONNX voices, both Phase 13 part two. |
| Edge speech is free | PRESENT | Real since 0.25.0: speech out is Android's own on-device TextToSpeech, verified offline before it is offered, so it costs nothing and needs no network. ONNX voices remain a later option in Phase 13's step 3. |
| Listening, auto send, reading aloud controls | PRESENT | Real since 0.25.0: the Voice & speech settings screen (master switch, transcription road, door choice and check, speak-replies switch, voice picker, speed) is a real screen, and dictation honors the Auto send switch when a dictation settles. |

Subtotal: 3 rows. 2 PRESENT, 0 SLOT, 0 NOT-YET, 1 PARTIAL.

### 1.13 Personalization

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Custom colour palettes | NOT-YET | Phase 4, step 5 (settings screen). SettingsPalette.java holds our named palette values; user palettes do not exist. |
| Harness Canvas (photo backdrop) | NOT-YET | No phase in HARNESS-PLAN names it. Recorded so it is not silently missing. |
| 9Router | SLOT | Settings row "9Router" (slot, no phase in the plan). Deliberate divergence: David's own free model router is built now (Phase 2, core/18-provider-router, landed in 0.12.0) and is not a port of their 9Router install; this row stays SLOT because their 9Router surface itself is not copied. See Part 2 notes. |
| Harness Glass (experimental) | NOT-YET | No phase in HARNESS-PLAN names it. |
| AH Rumble (haptics) | SLOT | Settings row "AH Rumble" (slot, no phase in the plan). The row text separates it from the diagnostic pulse on purpose. |
| Expressive settings and Your sections | SLOT | Settings home groups exist today in their shape (SettingsActivity sections). "New section" is a slot row (no phase in the plan): user created sections do not exist. The blob icon tile work is in flight (BlobDrawable.java, untracked). |
| Motion blur | NOT-YET | No phase in HARNESS-PLAN names it. |
| The AH monogram | NOT-YET | Deliberate divergence: our mark is the AlphaAide A monogram (shipped 0.8.0), not their AH monogram. The morphing behavior has no phase in the plan. |
| Starter grid, tonal feed, and sidebar | PRESENT | In flight: HomeSurface.java builds the 2 by 2 suggestion grid ("What do you want to build?" with the four reference suggestion cards, as drafts, never auto sent), the headline and the composer on the 07 home surface, and HomeActivity carries the sidebar. The tonal feed folding rules ride with Phase 5 and 6 run rendering. |

Subtotal: 9 rows. 1 PRESENT, 3 SLOT, 5 NOT-YET.

### 1.14 Local models (offline AI)

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Local model downloads and imports | PRESENT | core/02-model-store (catalog and fit), core/03-downloader (resumable downloads, GGUF header verification), core/04-inference, plus OnboardingActivity as the Local models screen (My models / Explore / Performance tabs, in flight rewrite). Safetensors import and on device conversion do not exist. |
| Import file and Explore | PRESENT | In flight in OnboardingActivity: "Import file" is real (system file pick, copy into the model folder through UserModels.java, untracked), "From link" stays a labeled slot inside that screen. Explore carries our suggested tiers. Hugging Face repository search does not exist. |
| Memory and tuning choices | PRESENT | Chooser tiers and fit rules in core/01-config and core/02-model-store (FIT_COMFORT, FIT_TIGHT), context sizes as named settings (n_ctx 4096, max_tokens 1024). Their named Chat memory choices (Short, Medium, Long) and the thread fine tune panel are not copied as such. |
| Performance tests and device overview | SLOT | The Performance tab exists in the Local models screen (OnboardingActivity, in flight). The thread sweep benchmark and the live device telemetry panel behind it are not built. Owner: Phase 3 (model library). |
| Loaded models stay in memory | PRESENT | 04-inference session stays loaded between turns through LocalProvider and LlamaBridge. Prompt prefix reuse counts are not reported the way theirs are. |
| GPU acceleration | NOT-YET | No phase in HARNESS-PLAN names the GPU runtime package. CPU inference only today; GGML_OPENMP=OFF and the readelf sweep are the standing rules. |
| Local model limits and tools | NOT-YET | Phase 5 (agent tools on local models) and Phase 6 (tools). RAM, storage and context warnings exist in the chooser fit form only. |

Subtotal: 7 rows. 4 PRESENT, 1 SLOT, 2 NOT-YET.

### 1.15 Workspace safety

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Sandboxed file access | NOT-YET | Phase 6. No file tools exist to sandbox yet; the guards land with them. |
| Storage access on demand | NOT-YET | Phase 7 (approvals family) with Phase 6 tools. |
| Workspace tools trusted per item | NOT-YET | Phase 6 with Phase 7 approvals. No workspace tools exist. |
| Repo Map | NOT-YET | Phase 5. Not a named HARNESS-PLAN step; closest owner is Phase 5 context assembly. |
| Workspace ignore files | NOT-YET | Phase 6, with the workspace the file tools use. |
| Context hygiene (secret redaction) | PARTIAL | Two of the three pieces are real: the redactor module inside core/16-cloud-brain (Phase 1, 0.11.0) scrubs provider secrets from diagnostics and errors, and the armor line landed with Phase 5 in 0.15.0 (agent_armor_line in the core config, appended to the identity the assembly charges, carrying the provenance rules). A standalone hygiene crate does not exist (see the secret-redactor row in Part 2). |
| Optional root is explicit | NOT-YET | Phase 7 (the BLOCKED floor and ladder) with Phase 8 routes. |
| Init and doctor commands | NOT-YET | Phase 10 (skills and slash command family) for /init; the doctor self test has no named phase. Closest owner: Phase 10. |

Subtotal: 8 rows. 0 PRESENT, 0 SLOT, 8 NOT-YET.

### 1.16 Skills and slash commands

| Feature | Status | Where / slot / owning phase |
|---|---|---|
| Bundled skills library | PRESENT | Phase 10 landed in 0.24.0: ten per-app playbooks ship as data inside core/13-skills (Settings, Files, Calendar, Photos, Chrome, Gmail, Messages, YouTube, Maps, WhatsApp), each a folder that can be edited or deleted without touching code. |
| Skills manager | PRESENT | The Playbooks screen in Settings (0.24.0): master switch, the catalog with source and state per playbook, the deterministic manifest view, install through the non-waivable approval, remove, import, and a test card showing what would load. |
| Attach a skill | PARTIAL | A /name mention in the ask loads that playbook into the run (0.24.0), as do the foreground-app and keyword triggers. There is no separate attach button in the chat sheet; that half is not built. |
| Slash command list | NOT-YET | Phase 10, step 2 (catalog index) with Phase 5 for /compact and /goal behavior. No slash commands exist in chat today. |
| Side questions with /btw | NOT-YET | Phase 5. |
| Steering messages | NOT-YET | Phase 5. |

Subtotal: 6 rows. 2 PRESENT, 0 SLOT, 3 NOT-YET, 1 PARTIAL.

### 1.17 In the code but not in FEATURES.md (feature-map section 3)

One row per numbered item in feature-map section 3.

| Item | Status | Where / slot / owning phase |
|---|---|---|
| 1. Prompt improver | NOT-YET | No phase in HARNESS-PLAN names it. Recorded so it is not silently missing. |
| 2. Prompt cache policy | NOT-YET | Phase 1 (provider shaping family). |
| 3. Keyless provider relay chain in detail | PRESENT | For our shelf: Kilo and Pollinations are reached direct from the app in 0.11.0, with no relay hop in between. The OpenCode Zen relay hop in their chain is theirs, not ours, and is not built. Routing between providers landed in 0.12.0 as our own router (core/18-provider-router), not as their relay chain. |
| 4. Native C++ layer | PRESENT | Our equivalent is real but different in shape: llama.cpp behind core/04-inference FFI and app-core (libphoneagent.so), pinned commit, readelf swept. The PTY, ADB pairing and safetensors native pieces do not exist. |
| 5. Editor is a bundled JavaScript engine | NOT-YET | Deliberate divergence, already noted in 1.6: ours will be native, not a port of their JavaScript engine. No editor exists today. |
| 6. Bundled Mozilla CA bundle | NOT-YET | No phase in HARNESS-PLAN names it. No bundled CA store ships. |
| 7. Snippets as their own store | NOT-YET | Phase 10 (skills family). |
| 8. A 75 chapter repo wiki | NOT-YET | Not a product feature. Our equivalent documentation is docs/MAP.md and docs/relational-map/. No wiki exists. |
| 9. ChatGPT is its own protocol stack | NOT-YET | Phase 12 at the earliest. See the Connected accounts slot in 1.11. |
| 10. Two memory systems, not one | NOT-YET | Phase 9 landed in 0.23.0 as one experience store with recall, as this row said it would; the core file plus topic files split from their design is still not copied as two systems. |
| 11. Extra tools FEATURES.md never names | NOT-YET | Phase 6 (tools) and Phase 5 (subagent controls). Every one of these tools is also in Part 3. |
| 12. Deferred tool loading | NOT-YET | Phase 6, step 1 (tools registered by family, schemas loaded per family; the budget depends on it). |
| 13. A second Rumble file | NOT-YET | Structure note, not a feature: we have no Rumble code at all. See the AH Rumble slot in 1.13. |
| 14. Provider debug log as an llm subpackage | SLOT | The surface is still the "Provider request log" settings slot in 1.10. The structure question is answered by 0.11.0: no separate debug subpackage was built. Provider diagnostics ride the existing diag and pulse channels, with secrets redacted. |
| 15. GPU runtime as a separate repo module and CI | NOT-YET | No phase in HARNESS-PLAN names it. See GPU acceleration in 1.14. |
| 16. Test weight (516 test files on their side) | PRESENT | Our discipline exists in smaller scale: every real crate carries tests (03-downloader has a tests folder; workspace cargo test is a Phase 0 gate), plus lint gates in shared/lint-gates. Parity of test volume is not claimed. |
| 17. Learn guides as data files | SLOT | GuideActivity shows guides in app; the guides are not 22 per language JSON data files. English only. See Learn and tips in 1.10. |
| 18. CodeGraph patches | NOT-YET | No phase in HARNESS-PLAN names CodeGraph. See 1.5. |

Subtotal: 18 rows. 3 PRESENT, 2 SLOT, 13 NOT-YET.

Part 1 totals: 206 rows. 27 PRESENT, 41 SLOT, 136 NOT-YET,
2 PARTIAL, 0 UNCLASSIFIED.

---

## Part 2: Modules and crates

Two breakdowns are mapped here. First, every package in
feature-map section 2. Second, every crate in the architecture
plan's 18 crate grid (its section 2). Our structure today is the
HARNESS-PLAN tree: core/01-config through core/18-provider-router,
shared/diagnostics, shared/telemetry, shared/lint-gates, app-core
(the one Rust library) and app-android (the Java shell). The build
plan's later 31 crate grid (build-plan.md section 1) is a planned
renumber, not the current tree; divergences against both grids are
named in the rows and in the notes after the tables.

Mapped means: a crate, shared crate, or Java package exists today
that carries the same job, real or as a named stub. NOT-YET means
no structure carries that job today; the owning phase is named.

### 2.1 Their packages (feature-map section 2)

| Their package | Status | Our structure / owning phase |
|---|---|---|
| App root files (AgentService, HarnessApp, MainActivity) | MAPPED | app-android shell: App.java, MainActivity.java, HomeActivity.java (launcher), DownloadService.java as the foreground service. |
| agent/ | MAPPED | core/07-agent-loop is a real crate since 0.15.0: the transport-free agent session (lifecycle, loop, failure classification, context assembly, plan with proof states, grouping, compaction, the empty tool registry), driven by the shell over JNI (app-core agent_jni.rs) and rendered by AgentRunner, AgentDriver, RunStore, and RunRender. Since 0.18.0 the registry carries real families (chat tools plus the six connector families), with call validation and the ask policy in the crate. |
| artifacts/ | NOT-YET | No crate or package. Owner: Phase 4 at the earliest. |
| assistant/ | MAPPED | core/09-perception is a real crate in 0.21.0 (Phase 8 part one): the perception contract, filters, TierBook masking, compact summary, capture judge, and the three read tools, with the shell's PerceptionService (accessibility), PerceptionTools, and ProjectionCaptureService carrying the Android half. Since 0.22.0 the other two crates are real too: core/10-actions (resolver, seven executors, change detection, guards, watchdog) and core/11-virtual-display (session policy), with the shell's ActionTools, HandsControl, ShizukuShim, VirtualDisplaySession, and the Hands and Capsule screens carrying their Android halves. |
| automation/ | NOT-YET | No crate. Owner: Phase 6 (see 1.4; HARNESS-PLAN has no automation crate). |
| browser/ | NOT-YET | No structure. Owner: Phase 6. |
| caveman/ | NOT-YET | No structure, no phase. |
| chatgpt/ | NOT-YET | No structure. Owner: Phase 12 at the earliest. |
| config/ (workspace harness.json) | NOT-YET | core/01-config holds app settings, not workspace harness.json documents. Owner: Phase 6. |
| core/ including core/response/ | MAPPED | app-core (wiring, threads, chooser, state) plus core/ message and session shapes in ChatStore and threads.rs. The rich response model does not exist; that part is Phase 4. |
| data/ (all of it) | MAPPED | Split on purpose: core/01-config (settings store), core/02-model-store, ChatStore.java and app-core threads.rs (sessions), UiSettings.java and ProviderSettings.java (shell side settings). No single data crate exists; see divergence note 1. |
| data/audio/ | MAPPED | Real crates since 0.25.0: core/05-voice-in (VAD, segmenter, WAV writer, door client, road and gate) and core/06-voice-out (thinking-stripper, sentence chunker). Owner: Phase 13. |
| data/db/ | MAPPED | ChatStore.java (file backed thread store) plus app-core threads.rs, and since 0.23.0 the rusqlite store in core/14-memory (memories, exports, checkpoints, scratchpad, todos). |
| data/env/ including data/env/adb/ | NOT-YET | No structure. Owners: Phase 6 (shell policy family), Phase 8 (privileged routes). |
| data/storage/ | NOT-YET | No structure. The Storage settings row is a slot with no phase. |
| data/transfer/ | NOT-YET | No structure. FTP rows are slots with no phase. |
| data/update/ | MAPPED | app-android Updater.java, UpdateReceiver.java, UpdatePrompt.java, plus app-core update_info.rs. |
| github/ | MAPPED | core/19-connector-github is a real crate in 0.16.0: the connector contract (identity, tool family, auth state, health check), the device flow client logic (code response parse, poll state machine), the eight GitHub read tools with their schemas and result formatting, and the health check, all transport-free over an Http trait; app-core github_jni.rs carries the ureq transport and the JNI exports, and the agent begin path installs the family into the loop's registry. |
| gitlab/ | MAPPED | core/20-connector-gitlab is a real crate in 0.17.0: the Phase 11 contract copied, the device authorization grant client (code request, poll state machine with the slow_down step), eight read tools over the /api/v4 surface (projects, tree, raw files, issues, merge requests, pipelines), and the GET /user health check, transport-free over its Http trait; app-core gitlab_jni.rs carries the transport and exports, and the composite registry installs the family when a run mentions GitLab. |
| forgejo/ | MAPPED | core/21-connector-forgejo is a real crate in 0.17.0: the contract copied, the authorization-code-with-PKCE client (authorize URL builder, S256 challenge, code exchange and refresh grants) for Forgejo, Gitea, and Codeberg instances, eight read tools over /api/v1 (repos, contents with base64 decode, issues with pull requests filtered out, pull requests, Actions runs with an honest not-offered answer), and the GET /user health check; app-core forgejo_jni.rs carries the transport and exports. |
| bitbucket/ | MAPPED | core/22-connector-bitbucket is a real crate in 0.17.0: the contract copied, a token door only (Basic auth from the account email plus an Atlassian API token; no OAuth, by the refusal recorded in its case page), eight read tools over api.bitbucket.org/2.0, and the GET /user health check; app-core bitbucket_jni.rs carries the transport and exports. The connector's Debug is hand-written so neither email nor token can print. |
| azuredevops/ | MAPPED | core/23-connector-azuredevops is a real crate in 0.17.0: the contract copied, a personal access token door (Basic with empty user), eight read tools over the Azure DevOps REST API at api-version 7.1 (repos, items, work items through the two-step WIQL flow, pull requests, pipelines), a small HTML stripper for work item descriptions, and the connectionData health check; app-core azuredevops_jni.rs carries the transport and exports. |
| sourcehut/ | MAPPED | core/24-connector-sourcehut is a real crate in 0.17.0: the contract copied, a personal token door, and a deliberately minimal family of two read tools (profile, git repositories) over SourceHut's GraphQL APIs, with GraphQL error arrays surfaced in plain words; app-core sourcehut_jni.rs carries the transport and exports. |
| llm/ including llm/debug/ | MAPPED | Split, as before, but the Rust half is real now: core/16-cloud-brain is a working crate in 0.11.0 (preset catalog, chat-completions request builder, incremental SSE parser, stream session, HTTP error classifier, secret redactor, plaintext URL rule, /models parser), and in 0.13.0 it also carries the models.dev catalog client (tolerant parser with the window sanity rule, lookup, search, list-price cost estimation, and the bundled free-shelf snapshot), reached from the shell through app-core catalog_jni.rs and the shell Catalog and CatalogStore classes, and the shell carries Provider.java, ProviderStore.java, KeyVault.java, ProviderPresets.java, RemoteProvider.java, LocalProvider.java and ChatEngine.java behind the Provider seam. core/18-provider-router is a real crate in 0.12.0 (candidate picker, switch state machine, decision, trail and pulse JSON), reached from the shell through the JNI session seam in app-core router_jni.rs and the shell Router, RouterSettings and RouterActivity classes. The debug subpackage question is answered: none was built; provider diagnostics ride the existing diag and pulse channels. |
| local/ | MAPPED | core/02-model-store, core/03-downloader, core/04-inference, app-core chooser.rs, shell ModelCatalog.java, UserModels.java and OnboardingActivity. |
| plugins/ | NOT-YET | No structure, no named phase. Closest owner: Phase 12. |
| reminders/ | MAPPED | The reminder tool landed in 0.18.0 (Phase 6, step 3): set_reminder in core/08-tools-chat over the shell's ToolHost, opening the calendar editor unsaved. No standalone reminders structure exists; the tool is the structure. |
| repomap/ | NOT-YET | No structure. Owner: Phase 5. |
| router/ (9Router) | MAPPED | Deliberate divergence in shape, mapped by job: our router is core/18-provider-router, a real crate in 0.12.0 (candidate picker, switch state machine, decision, trail and pulse JSON), with the JNI session seam in app-core router_jni.rs and the shell Router, RouterSettings and RouterActivity classes. It is David's own design from Phase 2, not their 9Router manager. |
| skills/ | MAPPED | core/13-skills is a real crate in 0.24.0 (Phase 10): the SKILL.md format reader, catalog, budget-capped index, deterministic triggers, pin store, and the ten bundled per-app playbooks as data folders inside the crate; app-core skills_jni.rs carries the wiring and the SkillsRegistry, and the shell carries SkillsActivity.java and SkillsKey.java. |
| telegram/ | NOT-YET | No structure. Owner: Phase 12 at the earliest. |
| terminal/ | NOT-YET | No crate. Owner: Phase 6 family (terminal slot). |
| tools/ including tools/mcp/ | MAPPED | The tools half mapped in 0.18.0: core/08-tools-chat is a real crate (one file per tool, one contract, the SSRF-guarded web tools, the intent tools, the grammar), registered in the agent loop beside the connector families. The MCP half has no crate and no phase. |
| ui/ (all screens) | MAPPED | app-android Java shell, 51 Java files including the in flight runui/ package (7 files). Native views, no Compose; that is the settled build shape, not a gap. |
| ui/automation/ | NOT-YET | SlotActivity screens only. Owner: Phase 6. |
| ui/buildtest/ | NOT-YET | Home Tools slot only ("Build & test", Phase 6 label). |
| ui/chat/ including components and rich | MAPPED | MainActivity.java, ChatLog.java, ChatEngine.java, ChatRunner.java, ContextSheet.java, PlusSheet.java, ModelPickerSheet.java, FindBar.java, runui/. The rich subpackage equivalent does not exist (Phase 4). |
| ui/common/ | MAPPED | UiTheme.java, SheetUi.java, BackBar.java, BackArrowView.java, SlotNote.java, StepDots.java and the drawn icon set in res/drawable. |
| ui/files/ | NOT-YET | No structure. Owner: Phase 6. |
| ui/github/ | MAPPED | GithubActivity.java (connector screen: signed-out explainer with the scope honesty line, signed-in account, scopes, health result with time, disconnect with the plain statement of what disconnect does and does not revoke) and GithubSignInSheet.java (device code sheet in the SheetUi family: code large, copy, open github.com/login/device, self-polling waiting state, cancel, plain-words expired and denied states). Real in 0.16.0. |
| ui/forges/ | MAPPED | The 0.17.0 connector screens, all in the GithubActivity shape over shared ForgeBaseActivity and ForgeTokenActivity chrome: GitlabActivity.java with GitlabSignInSheet.java (device code sheet, with the honest still-being-set-up state while no client ID is registered), ForgejoActivity.java (instance and client ID fields, browser door through OauthCallbackActivity.java at alphaaide://oauth, token door on the same screen), BitbucketActivity.java, AzureActivity.java, and SourcehutActivity.java (token doors that validate by health check before storing anything as connected). Settings Integrations carries a row for each, under GitHub. |
| ui/learn/ | MAPPED | GuideActivity.java. |
| ui/projects/ | NOT-YET | Home drawer rows only. Owner: Phase 5. |
| ui/settings/ | MAPPED | SettingsActivity.java, ModelsProvidersActivity.java, ProvidersActivity.java, AddProviderSheet.java, PermissionsSheet.java, SettingsPalette.java. Their 90 files against our single activity plus sheets is divergence note 2. |
| ui/setup/ | MAPPED | OnboardingActivity.java (1,213 lines, in flight rewrite). |
| ui/stats/ | NOT-YET | Usage settings slot only. No phase named for a stats screen. |
| ui/subagent/ | NOT-YET | runui/ previews only. Owner: Phase 5. |
| ui/terminal/ | NOT-YET | SlotActivity screen only. Owner: Phase 6. |
| ui/theme/ | MAPPED | UiTheme.java, SettingsPalette.java, BlobDrawable.java (in flight). One dark face plus the light settings face; no palette system. |
| ui/transfer/ | NOT-YET | Settings slots only. No phase named. |
| ui/update/ | MAPPED | UpdatePrompt.java plus the launch pop up in HomeActivity. |
| workspace/ | NOT-YET | No crate. Owner: Phase 5 (workspace slot) with Phase 6 file tools. |

Non Kotlin parts from feature-map section 2:

| Their part | Status | Our structure / owning phase |
|---|---|---|
| app/src/main/cpp/ (native C++) | MAPPED | Our native layer is Rust (app-core cdylib) plus the pinned llama.cpp behind core/04-inference. The PTY and ADB pairing native pieces are NOT-YET (Phase 6 and no phase). |
| local_gpu/ Gradle module | NOT-YET | No GPU runtime package. No phase named. |
| assets/editor-tools/ (JavaScript editor) | NOT-YET | Deliberate divergence: no JavaScript editor asset will be ported; the editor, when built, is native (Phase 6). |
| assets/richtext/ (KaTeX, Mermaid) | NOT-YET | Phase 4. No rich text assets ship. |
| assets/skills/ (24 bundled skills) | MAPPED | Deliberate divergence in shape only: our skills ship as data folders inside core/13-skills, embedded in the binary, not as an assets folder, and user playbooks live in a folder on the phone instead. The subject divergence closed in 0.36.94 (KG36): 22 of the 24 development skills are ported into the same bundle beside the ten per-app playbooks and the capability router (33 bundled total), androidharness-environment renamed alpha83-environment; asstest and browser are recorded not applicable in DRIFT-0.36.94. |
| assets/learn/ (22 guide JSON files) | NOT-YET | Guides live in GuideActivity code, English only. No guide data files. |
| assets/net/ (Mozilla CA bundle) | NOT-YET | No bundled CA store. |
| docs/ (their config and plugin docs) | MAPPED | Our docs/ tree (HARNESS-PLAN, DRIFT-0.10.1, drift lanes, MAP, RULES, RUNBOOK). Different content, same job. |
| repowiki/ | NOT-YET | No wiki. Our relational map under docs/relational-map/ is the closest structure. |
| scripts/ | MAPPED | Repo root build.sh and release.sh habits in app-android, plus shared/lint-gates. |
| .github/workflows/ | NOT-YET | No CI workflows in the repo. Our gates run locally (cargo test, clippy, fmt, readelf sweep). |

Subtotal: 63 rows. 30 MAPPED, 33 NOT-YET. One of the NOT-YET rows
is a deliberate divergence where the structure will never match
theirs in shape (editor-tools). The router row counted above is
MAPPED by job in 0.12.0 and stays a deliberate divergence in
shape: our router is not their 9Router manager.

### 2.2 The architecture plan's 18 crate grid

The grid below is architecture-plan.md section 2. Our tree predates
it and follows HARNESS-PLAN numbering instead, so most rows map by
job, not by name. That numbering difference is divergence note 3.

| Architecture plan crate | Status | Our structure / owning phase |
|---|---|---|
| core-bridge | MAPPED | app-core (bridge_jni.rs, core_jni.rs, download_jni.rs, threads_jni.rs): the one JNI seam, following the same job. |
| core-config | MAPPED | core/01-config (real: settings.rs, store.rs). |
| core-diag | MAPPED | shared/diagnostics plus shared/telemetry (real: step log, crash marker, pulse sender to our own collector only). |
| secret-redactor | NOT-YET | No separate crate exists. A redactor module lives inside core/16-cloud-brain (redact.rs, landed with Phase 1 in 0.11.0) and scrubs provider secrets out of diagnostics and error text. The Phase 5 armor half landed in 0.15.0 (agent_armor_line in core/01-config, charged by the assembly); a standalone crate is still not built. |
| net-guard | NOT-YET | No crate exists. Build plan crate 04; HARNESS-PLAN owner: Phase 6, step 2 (read-url address validation). |
| text-diff | NOT-YET | No crate. Owner: Phase 6 (patch and fuzzy edit inside the file tools). |
| text-search | NOT-YET | No crate. Owner: Phase 6. |
| config-doc | NOT-YET | No crate. Owner: Phase 6 (harness.json). |
| repo-map | NOT-YET | No crate. Owner: Phase 5. |
| memory-core | MAPPED | core/14-memory is a real crate in 0.23.0 (Phase 9): encrypted rusqlite store, recall selection, forget cascade, checkpoints, password export and import. |
| backup-core | NOT-YET | No crate, no phase in HARNESS-PLAN. The Backups settings row is a slot. |
| provider-core | MAPPED | core/16-cloud-brain is a real crate in 0.11.0 (see the llm/ row in 2.1), working behind the Provider seam with the shell provider surface. core/18-provider-router is a real crate in 0.12.0 (candidate picker, switch state machine, decision, trail and pulse JSON), with the JNI session seam in app-core router_jni.rs and the shell Router, RouterSettings and RouterActivity classes; the router half has landed. |
| skill-plugin-core | NOT-YET | core/13-skills is a real crate since 0.24.0 (Phase 10) and carries the skills half of this row's job; the plugin half has no phase and no structure. |
| agent-core | MAPPED | core/07-agent-loop, real since 0.15.0 (see the agent/ row in 2.1). |
| workspace-core | NOT-YET | No crate. Owners: Phase 5 and Phase 6. |
| shell-policy | NOT-YET | No crate. Owner: Phase 6 with Phase 7 approvals. |
| terminal-core | NOT-YET | No crate. Owner: Phase 6 family. |
| local-models-core | MAPPED | core/02-model-store plus core/03-downloader plus app-core chooser.rs (real). The llama.cpp engine stays C++ behind core/04-inference, exactly as this grid prescribes. |

Subtotal: 18 rows. 5 MAPPED, 13 NOT-YET.

Part 2 totals: the task asks for modules mapped / not-yet across
both breakdowns. Section 2.1 has 63 rows (30 mapped, 33 not-yet)
and section 2.2 has 18 rows (5 mapped, 13 not-yet). Combined that
is 81 rows, 35 mapped and 46 not-yet. The two breakdowns overlap
in job, so the combined number double counts some jobs (repo-map
appears in both, for example). That overlap is theirs and the
architecture plan's, not an error in the mapping.

Divergence notes:

1. Data is split, not one crate. Their data/ package (131 files)
   maps to core/01-config, ChatStore, app-core threads and shell
   settings classes. One folder per job beats one folder per
   layer, per the modular rule.
2. Settings UI is one activity plus sheets, not 90 files. Their
   ui/settings/ count is a Compose cost. Our SettingsActivity
   carries the sections and rows, with separate sheets only where
   a surface earned one (providers, permissions, context).
3. Crate numbering differs between the three plans on record.
   The tree follows HARNESS-PLAN (01-config to 18-provider-router,
   with 16-cloud-brain and 18-provider-router as the provider
   pair). The architecture plan grid uses descriptive names. The
   build plan proposes a 31 crate renumber (its Phase 0) that has
   not happened. Until that renumber is ordered, the tree's
   numbering is the truth and this ledger maps by job.
4. The router is ours, not theirs. Their router/ package manages
   the 9Router Node program. Our Phase 2 router routes chats
   between free providers, and it is built now (0.12.0,
   core/18-provider-router). Same word, different job, mapped by
   job as a divergence in shape, not a match in shape.
5. The editor will not be their editor. Theirs is a JavaScript
   engine in assets. Ours is planned as native views over Rust
   text logic. The feature rows map; the structure never will.
6. The shell is Java, not Kotlin and Compose. Settled by the
   from scratch build shape (2026-12-19): the fork is study
   reference only. Every ui/ row above maps to Java classes that
   draw the same surfaces in native views.

---

## Part 3: The 107 tools

Source: feature-map section 4, the grouped tool name list, counted
there as 16 + 12 + 14 + 3 + 15 + 14 + 5 + 8 + 6 + 5 + 9 = 107.

Status rule for this part, per the task: a tool is PRESENT only if
our build can actually do it today. Our build has no agent loop
(core/07-agent-loop is a stub), no tool registry (core/08-tools-chat
is a stub), and no tool a model can call. So every tool below is
NOT-YET, with its owning phase. None is marked SLOT: the runui/
previews are shapes for tool rows in general, not a labeled slot
for any one of these tools, and marking them SLOT would be
generous in exactly the way the task forbids.

### Files (16), owner Phase 6

list_dir, read_file, file_info, write_file, edit_file,
search_files, grep, read_image, create_dir, delete_file,
move_file, multi_edit, apply_patch, file_history, file_restore,
read_tool_output. All NOT-YET.

### Shell and packages (12), owner Phase 6

shell, shell_background, bg_list, bg_kill, pkg_install,
pkg_search, pkg_list, read_logcat, device_owner_shell,
android_sdk_install, env_status, doctor. All NOT-YET.
device_owner_shell also needs a privileged route (Phase 8 family);
doctor also rides Phase 11 for its GitHub check.

### Git and GitHub (14), owners Phase 6 and Phase 11

git_status, git_diff, git_commit, git_log, git_show, git_branch,
git_branch_manage, git_checkout, git_push, git_pull (Phase 6
tools family; the workspace they act on lands in Phase 5 and 6).
All NOT-YET. github_api, github_search, and
github_create_pull_request (Phase 11) stay NOT-YET.
github_file is PRESENT in 0.16.0 through our own read family
(github_list_files and github_read_file among the eight GitHub
read tools registered in the agent loop), which does its read
job under different names; see the Part 3 count note at the
top of this ledger.

### Forge read tools (34), ours, added in 0.17.0

These names are not in the feature map's 107; they are our
own additions from Phase 12, one read family per forge,
registered in the agent loop beside the GitHub family and
loaded only when a run mentions that forge. All 34 are
PRESENT: each is registered, runs against its forge's API
through the connector crate, and is fixture-tested. Signed
out, each answers its family's not-connected text. The
GitLab family's one honest limit closed in 0.18.0: the
AlphaAide OAuth app was registered at GitLab, its public
client ID ships as the gitlab_client_id setting default,
and the device code endpoint it uses was corrected to
GitLab's real one (/oauth/authorize_device) after the
0.17.0 build's path returned a live 404; the first half of
the flow is proven live against gitlab.com. A full sign-in
still waits on David approving a code on his phone.

gitlab_list_repos, gitlab_list_files, gitlab_read_file,
gitlab_list_issues, gitlab_read_issue,
gitlab_list_merge_requests, gitlab_read_merge_request,
gitlab_list_pipelines. forgejo_list_repos,
forgejo_list_files, forgejo_read_file, forgejo_list_issues,
forgejo_read_issue, forgejo_list_pull_requests,
forgejo_read_pull_request, forgejo_list_workflow_runs.
bitbucket_list_repos, bitbucket_list_files,
bitbucket_read_file, bitbucket_list_issues,
bitbucket_read_issue, bitbucket_list_pull_requests,
bitbucket_read_pull_request, bitbucket_list_pipelines.
azure_list_repos, azure_list_files, azure_read_file,
azure_list_issues, azure_read_issue,
azure_list_pull_requests, azure_read_pull_request,
azure_list_pipelines. sourcehut_profile,
sourcehut_list_repos (two only: SourceHut's family is
minimal on purpose, see its case page). All PRESENT.

### Web (3), owner Phase 6

web_search PRESENT in 0.18.0 under its own name (our chat
tools section below). web_fetch PRESENT in 0.18.0 through our
read_url, which does its fetch job under a different name:
one guarded GET, resolved addresses checked public, every
redirect hop revalidated, byte cap. http_request stays
NOT-YET: no generic request door was built, on purpose; the
guarded fetch is the only web door.

### Chat tools (12), ours, added in 0.18.0

These names are not in the feature map's 107; they are our
own additions from Phase 6, one family (chat_tools) in
core/08-tools-chat, registered in the agent loop beside the
connector families and loaded only when a run carries the
family. All 12 are PRESENT, each with its class and default:
calculate (read only, on), datetime (read only, on),
read_url (network read, on), render_html (read only, on),
web_search (network read, on), draft_email (draft intent,
on), draft_sms (draft intent, on), get_time (phone read, on),
set_alarm (world acting), set_reminder (world acting),
open_app (world acting), get_location (sensitive; asks
at every approvals rung). Since 0.19.0 the world-acting
and sensitive tools pass the Phase 7 ladder before they
run: their family toggles still gate availability, and
the ladder gates each call. A plain chat loads
zero tool schemas; the family rides agent runs only.

### Perception tools (3), ours, added in 0.21.0

These names are not in the feature map's 107; they are our
own additions from Phase 8 part one, one family
(perception) in core/09-perception, registered in the
agent loop beside the chat tools and loaded only when a
run carries the family. All 3 are PRESENT: current_app
(phone read, on), screen_summary (phone read, on),
screen_capture (sensitive, on; a non-waivable ask at
every approvals rung through ScreenshotAsk, and a
BLOCKED-tier foreground app is refused before any
capture runs). Masking is judged in the crate through
the approvals TierBook before any window is summarized
or captured; the model never sees the raw tree. The
family rides agent runs only, and no action tools exist
in this release at all.

### Action tools (7), ours, added in 0.22.0

These names are not in the feature map's 107; they are
our own additions from Phase 8 part two, one family
(actions) in core/10-actions, registered in the agent
loop beside the perception family and loaded only when
a run carries the family. All 7 are PRESENT: tap,
long_press, scroll, swipe, type_text, launch_app,
system_button, every one classed world-acting, so each
call passes the Phase 7 ladder and the Jarvis caps
before it runs. Every executor re-judges the foreground
against the BLOCKED floor, resolves its target against
a fresh snapshot, acts, and verifies by change
detection over the before and after snapshots;
post-action analysis names what appeared and what is
gone. The shell's ActionTools carries the Android half
through the screen reading service, with Shizuku input
as the capsule display's road. The family rides agent
runs only; the settings test row in the Hands screen
runs the same tap path the agent's tool runs. No live
agent run has called one yet: the free model declined
every offer on the emulator (docs/DRIFT-0.22.0.md), and
the supervised proof is Phase 8 step 7, David's.

### Browser (15), owner Phase 6

browser_navigate, browser_click, browser_type, browser_scroll,
browser_get_dom, browser_read, browser_eval, browser_screenshot,
browser_get_logs, browser_wait_for, browser_back,
browser_forward, browser_refresh, browser_get_url,
browser_open_external. All NOT-YET. HARNESS-PLAN has no separate
browser phase; the tools phase owns them.

### Chat and assistant (14), owners Phase 4, 5, 6 and 8

view_chat_image, zoom_chat_image (Phase 6), read_chat_text
(Phase 4), search_agent_knowledge (Phase 4, Pals), search_chats,
recent_chats, read_chat_snippet (Phase 9 recall family),
offer_code_handoff (Phase 5), create_artifact, read_artifact
(Phase 4 at the earliest), read_screen, view_image_ocr
(Phase 8), visual_guide (Phase 6), ask_user (Phase 5, fence in
Phase 7). All NOT-YET.

### Memory (5), owner Phase 9

memory_read, memory_search, memory_write, remember, recall.
All PRESENT in 0.23.0 through our own names: memory_read and
memory_search through memory_list (the whole list, decrypted,
for the model to read), memory_write and remember through
remember, and recall as the begin-time loading under the
memory cap rather than a tool. Our family adds forget,
scratchpad_write, scratchpad_read, todo_set and todo_list
beside them.

### Skills and tasks (9), owners Phase 10 and Phase 5

skill_view, skills_list, skill_manage (Phase 10), todo_write,
task, subagent_status, subagent_wait, subagent_stop (Phase 5),
tool_search (Phase 6, deferred loading). todo_write is PRESENT
in 0.23.0 through our todo_set and todo_list. The three skills
names are PRESENT in 0.24.0 under their own names:
skills_list and skill_view read the catalog and one
playbook's text, and skill_manage removes a user playbook
or installs one through the non-waivable PlaybookInstall
approval, all behind the Phase 7 fence. The rest are
NOT-YET.

### CodeGraph and language server (6), no owning phase

codegraph_explore, codegraph_node, codegraph_impact,
codegraph_affected, codegraph_sync, lsp. All NOT-YET.
HARNESS-PLAN names no CodeGraph or language server phase.
Recorded so they are not silently missing.

### App control (5), owner Phase 6

app_settings_find, app_settings_change, app_plugins,
request_storage_access, reference_read. All NOT-YET. app_plugins
also depends on the plugin work, which has no phase.

### Automations and reminders (9), owner Phase 6

automation_create, automation_list, automation_manage,
reminder_set, reminder_list, reminder_cancel, alarm_set,
timer_set. That list is 8 names; the feature-map count for this
group is 9, and recounting its own printed list gives 8. The
group total in feature-map (107) was built as 16 + 12 + 14 + 3 +
15 + 14 + 5 + 8 + 6 + 5 + 9. If this group is really 8, the true
total is 106, or a ninth name was dropped from the printed list.
This ledger maps the 8 names printed, flags the discrepancy
here, and keeps the headline at the task's 107 with this note.
All NOT-YET.

Part 3 totals: 107 claimed, 106 names printed and mapped.
0 PRESENT, 0 SLOT, 106 NOT-YET by name (107 by their count).

---

## Part 4: Source cross-check of the current stage surfaces

Method: for each surface the current stage touched, the matching
AndroidHarness code in
`~/workspace/phone-agent-rust/source/androidharness` was read and
compared against the captures, the drift lane files, and our
implementation (HEAD plus the in flight tree). Where code and
captures agree with what we built, one summary line per surface
stands. Where the code shows something the captures and drift
files missed or got wrong, a new entry was appended to the
relevant drift lane file, in that file's format, and is listed
here.

Summary lines, surfaces where the code agrees with what we built:

- Home and drawer: agrees. ProjectNavigationSidebar.kt and
  AppNav.kt carry the same sidebar tree, Tools footer and
  collapse behavior the captures showed, and HomeSurface plus
  HomeActivity (in flight) build that shape. The 07 home surface
  behind the drawer (ChatWorkspaceScreen.kt and the empty state
  components) matches the headline, workspace selector and
  suggestion grid HomeSurface builds. No new drift.
- Context & limits sheet: agrees on the tabbed sheet. The Usage
  page in ContextPanel.kt (dial, breakdown, session tiles, cost
  card) matches capture 21 and our ContextSheet Usage tab in
  structure; our numbers are our own real ones, as drift 01
  requires. The popover in ContextWindowButton.kt is a second,
  smaller surface (long press on the plus ring); see the new
  entry below for the one behavior of it we do not have.
- Local models and chooser: agrees. LocalModelsSection.kt and
  LocalModelManagementUi.kt carry the My models / Explore split,
  the experimental switch above the tabs, and the import actions
  drift 05 described; our in flight OnboardingActivity matches,
  with Import file now real and From link still a labeled slot.
  The chooser tiers and fit warnings follow LocalModelManager and
  LocalModelCatalog logic in shape. No new drift.
- Settings rows: agrees. SettingsHome.kt and the section files
  carry the same groups, row titles and subtitles drift 02
  recorded, and SettingsActivity matches them, including the two
  deliberate deviations (Auto pulse, Share debug log) that
  DRIFT-0.10.1 records. The blob tile geometry stays the known
  approximation from DRIFT-0.10.1 (S31); BlobDrawable (in flight)
  does not change that ruling. No new drift.
- Chat reply rendering: agrees, and the gap is closing. Their
  MarkdownText.kt and the rich package render code as blocks;
  drift 06 entry 12 recorded that we rendered none. The in flight
  ReplySegments.java and CodeBlockView.java now split replies
  into text and code segments and render a bordered code block,
  which matches the reference shape for the code case. Inline
  code chips and the rest of the rich catalog remain NOT-YET
  (Part 1, rich replies rows). No new drift entry: the code
  confirms the existing entry, it does not add to it.
- Run shapes: agrees. ActionCards.kt, ToolCallCard.kt,
  VerificationEvidence rendering and the work summary folding in
  their chat components match the shapes the in flight runui/
  package previews (ApprovalCard, ThoughtsRow, WorkSummaryCard,
  VerificationCard) and the grouping rule. They remain previews
  for Phase 5 to 7 features, as DRIFT-0.10.1 records. One new
  entry below covers a run adjacent surface the captures missed.

New drift entries appended this cycle (see Part 5 list):

- docs/drift/07-sheets.md, entry A8: the plus menu has a Live
  Mode row in code that no capture showed.
- docs/drift/07-sheets.md, entry A9: the Schedule row has five
  disabling reasons in code, not one, and no Schedule row exists
  in Chat conversations at all.
- docs/drift/07-sheets.md, entry A10: tapping Auto send in the
  plus menu dismisses the menu in the reference; ours toggles in
  place and keeps the sheet open.
- docs/drift/01-context.md, entry 24: the context ring exists
  only in Code conversations in code, and long press on it opens
  the context popover directly; our plus button and ring row
  show in the single chat surface with no long press route.

---

## Part 5: Files changed by this task

- Created: docs/MAPPING-LEDGER.md (this file).
- Appended: docs/drift/07-sheets.md (entries A8, A9, A10).
- Appended: docs/drift/01-context.md (entry 24).

No code files, no VERSION, no build, no commit.
