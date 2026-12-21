# Drift ledger: v0.18.0, tools (Phase 6)

Successor to docs/DRIFT-0.17.0.md. That file's record stands
as the Phase 12 record. This file records what 0.18.0
changed: HARNESS-PLAN Phase 6 (tools) landed, plus three
additions David ordered while the stage was in flight,
folded into the same release at his direction: the GitLab
client ID fill-in, his own artwork as the app logo, and
removing the chat home's top title bar. The 1:1 mapping
ledger (docs/MAPPING-LEDGER.md) was updated and recounted
in the same cycle; this file carries the shape notes, the
proof, and the honest remainder.

## What shipped

The chat tools family, core/08-tools-chat (pa-tools-chat),
built in the connector shape: one file per tool, one
contract (TOOL_SPECS in contract.rs carries each tool's
name, class, and argument schema), the family loaded only
when a run carries it. Twelve tools in five classes:

- Read only, default on: calculate (a recursive descent
  arithmetic evaluator), datetime (date and time math on
  a days-from-civil core, no clock access), render_html
  (a sanitizer: allowlist tags, no script, no style, no
  event attributes, no src of any kind, only http and
  https hrefs with rel="noreferrer").
- Network read, default on: read_url and web_search.
  read_url stands behind the SSRF guard below. web_search
  runs through the keyless DuckDuckGo HTML door (the
  web_search_endpoint setting), unwraps the redirect
  links, and returns title, address, and snippet. Both
  tools take a required source argument, "user_words" or
  "context": the registry cannot tell where words came
  from, so the session asks, and a call the model built
  from recalled memory, screen content, or connector
  content (source "context") asks first through the
  interim prompt, because the fetch itself is the leak.
- Draft intent, default on: draft_email and draft_sms.
  They open the phone's own mail or messages app with the
  words filled in. Nothing is sent; the human sends.
- Phone read, default on: get_time, the phone's clock
  with its DST-aware offset, read through the host seam.
- World acting, default OFF until Phase 7: set_alarm
  (opens the clock app with the alarm filled in, shown,
  not silently saved), set_reminder (opens the calendar
  editor unsaved), open_app (a link in its default app,
  or an installed app by package name).
- Sensitive, default OFF until Phase 7: get_location,
  coarse only, behind the system permission the app never
  requests itself. It asks at every approvals rung, Full
  access included.

The ask path until Phase 7 is ONE defined interim prompt
(InterimPrompt.java, SheetUi family): it names the tool,
shows its arguments, explains in one sentence what
happens if allowed, and offers Allow once or Not now.
Dismissing it answers no. The agent session parks the
call while it waits; a denied call records proof "denied"
and the plain result that the user said no.

Every call renders as a card in the run flow
(runui/ToolCard) with its input, its result, and its
proof state: Executed, Draft opened not sent, Refused,
You said no, or Error. Tapping a card opens the full
record sheet (class, full input, full result, one plain
proof sentence). Consecutive calls of the same tool still
fold into one box under CHAT_TOOL_CALL_GROUPING. The run
record is the executed-action ledger Phase 2 left owing:
every executed action is on the record with its inputs,
outcome, and proof, and one diagnostics line per tool
event carries the tool name and proof word (never
argument values).

The toggle sheet (ToolsActivity, reached from Settings,
Chat tools) carries the family master switch and one
named toggle per tool with a one-line plain description,
the asks-first extra line on the world-acting and
location rows, and the Web reading group (read-url
allowed hosts, search endpoint). Every change writes
through to the named settings in 01-config at once; a
failed save puts the switch back.

Local-brain tool calls ride the grammar path (Phase 6
step 6): core/08's build_gbnf constrains the model's
reply to either the exact call envelope or plain text
whose first character is not a brace, core/04 grew the
llama grammar sampler binding and generate_with_grammar,
and the provider parses the visible reply with the same
envelope reader. A brace-leading reply that is not one
well-formed envelope is refused with its reason in
diagnostics and the step fails; nothing executes.

Pals tool sets are real now (carried remainder b):
core/15-pals resolves a Pal's stored toolSet against the
families that exist (chat_tools and the six connector
families): "none" loads nothing, "all" loads every known
family, a comma list loads the known names and reports
the unknown ones by name. The Pal editor offers one
checkbox per known family, writes the explicit list (or
"none"), keeps unknown names it was handed, and says in
plain words that they do nothing yet.

The GitLab duplicated-scopes copy defect from 0.17.0
(carried remainder c) is fixed: the signed-out screen
carries one merged scopes paragraph (capture 83 shows
it once).

## The SSRF guard (read_url and the search door)

The guard validates the RESOLVED address, never only the
hostname, and revalidates every redirect hop the same
way; the fetch layer never follows a redirect on its own
(the crate's Net trait fetches one hop and returns the
status, so the tool walks the chain itself, hop-capped).
Refused as not public: loopback, RFC1918, link-local and
multicast, the tailnet range 100.64.0.0/10, documentation
ranges, 0.0.0.0/8, the benchmark range 198.18.0.0/15,
IPv6 loopback, ULA, link-local, and the IPv4-mapped forms
of all of those. On top of that, the read_url_allowed_hosts
setting (empty means no host restriction beyond the
guard) is checked per hop. The test set covers private,
tailnet, localhost, documentation, mapped, redirect to
private, redirect loop, and allowlist cases.

## The three folded additions

1. GitLab client ID. The AlphaAide OAuth app was
   registered at GitLab (David's account, Device
   Authorization Grant on, scopes read_api and
   read_user). Its public Application ID now ships as the
   gitlab_client_id default in 01-config, with the
   pinning test updated. With the ID set, the sign-in
   sheet no longer shows its "still being set up" state;
   capture 85 shows it holding a real code.
   The live proof also caught a real defect: the device
   endpoint the 0.17.0 connector builds,
   {base}/oauth/device/code, is not GitLab's. GitLab's
   own OAuth documentation names POST
   {base}/oauth/authorize_device. The shipped path
   answered a live 404 from gitlab.com; the corrected
   path returned a real grant (below). The fix is in
   core/20-connector-gitlab (device_code_url, its test,
   its SETTINGS.md), the 01-config field doc, and
   docs/connectors/gitlab.md.
2. The logo. David's artwork (a triangular armored A,
   teal-to-blue gradient edges on black) is the launcher
   icon now: the source file is kept at
   app-android/icon-source/10344_4_ur47.jpg, the adaptive
   icon pairs a black background with the emblem placed
   inside the adaptive safe zone (foreground PNGs at all
   five densities), and the legacy density PNGs are
   rendered from the full square composite. In-app slots
   that show the app icon as a bitmap (the onboarding
   mark) resolve the same resource and pick the artwork
   up unchanged. Capture 84b shows it in the app drawer
   under the launcher's circle mask.
3. The title bar. The chat home's topmost bar carrying
   the "AlphaAide" text was the platform ActionBar:
   MainActivity alone inherited the application theme
   (Theme.Material) while every other activity already
   used NoActionBar. MainActivity now takes the
   NoActionBar theme too; the removal is scoped to the
   chat home, and its in-app toolbar row (drawer button,
   model name, Thinking pill, workspace, GitHub, overflow)
   is untouched, as capture 81 shows against the 0.17.0
   screen, where the bar is present.

## Proof

- Workspace: cargo fmt clean, clippy --workspace
  --all-targets -D warnings clean, cargo test --workspace
  565 passed and 0 failed. The new tests include the SSRF
  guard set, the malformed-call refusal (five scripted
  bad calls, the registry's lookup count stays zero, the
  refusal is in the trail and fed back), the zero-schema
  chat-only claim (a chat-mode begin carries an empty
  tool set), and the location ask at every rung (0
  through 3, allow and deny both honest).
- Grammar, live with the real model on this machine:
  the shipped builder's GBNF for the chat tools, run
  through pa-inference's generate_with_grammar and the
  bridge's ThinkFilter exactly as the app runs it,
  produced the envelope
  {"tool_call": {"name": "calculate", "arguments":
  {"expression": "19 * 23 + 5"}}}, which the shipped
  parser read as a call (app-core example
  tools_grammar_proof, behind the proofs feature). A
  deliberately broken grammar is refused before any
  generation, and the toy-grammar smoke (yes/no) passes.
- Live web proof from this VM through the shipped
  crate (core/08 example live_proof): both read_url on
  https://example.com and web_search were REFUSED by the
  guard, correctly: this VM's egress proxy answers DNS
  with 198.18.0.0/15 benchmark addresses, which are not
  public, so the resolved-address check stopped both
  fetches before any byte moved. That is the guard
  working on real DNS answers; the fetch success path is
  fixture-proven (recorded public resolutions, hop-by-hop
  revalidation). A search through the keyless door from
  a normal network is still owed its live run.
- GitLab device flow, live: a real POST to
  https://gitlab.com/oauth/authorize_device with the
  shipped client ID and scopes read_api and read_user
  returned HTTP 200 with a real grant: verification_uri
  https://gitlab.com/oauth/device, expires_in 300,
  interval 5, user_code and device_code present. The
  code was never used to authorize anything and was left
  to expire. Capture 85 shows the shipped app itself
  holding a code from the same door.
- Build: bash app-android/build.sh green end to end. The
  APK is versionCode 26, versionName 0.18.0, 74,429,471
  bytes, signed with the AlphaAide key (SHA-256 digest
  begins 175b1863). The readelf sweep over every .so in
  the finished APK is clean: exactly the five known
  libraries, NEEDED entries only siblings and Android
  system libraries (libm, libdl, libc).
- No-secret grep: the repo tree and the built APK were
  scanned for the token shapes of every family in the
  app plus generic secret words. The only matches are
  the shape names in DRIFT-0.17.0's own proof paragraph
  and the obviously fake fixture tokens in the GitLab
  crate's tests (glpat-test-token and friends), the same
  pattern earlier releases recorded. The GitLab client ID
  in the config is a public OAuth identifier, printed in
  sign-in URLs by design, like GitHub's.
- Emulator captures (the 0.18.0 set in app-captures,
  every PNG viewed): 80-code-home (the Code home empty
  state on the new build), 81-chat-home (the chat home
  with the platform title bar gone and the toolbar row
  intact), 82-tools-sheet (the Chat tools screen: master
  switch on, the eight default-on tools on, Set an alarm
  and Set a reminder off with their asks-first lines),
  83-gitlab-signed-out (the scopes explained once, in one
  paragraph), 84-launcher and 84b-app-drawer (the system
  launcher; the drawer shows AlphaAide wearing David's
  new emblem under the circle mask, beside the separate
  AndroidHarness reference app), 85-gitlab-signin-sheet
  (the sheet holding a real code from gitlab.com through
  the corrected endpoint; the code expired unused).
  One capture could not be made: a live tool card in a
  run. The reasons are in the honest remainder.

## The honest remainder

- Plan step 7 is still owed: the supervised on-phone
  proof with David present (a drafted email, an alarm,
  and a web search in one conversation, the drafts
  opening unsent, the alarm asking first, every call
  showing its card). It cannot be done from here. The
  release notes say so in plain words.
- The interim prompt's rung parameter is carried and
  deliberately unused this phase: no approvals rung
  waives an ask for a world-acting or sensitive tool.
  The ladder itself is Phase 7.
- Provenance is enforced at the session seam, not in
  the tools crate: the crate cannot know where a call's
  words came from, so run_tool takes the source as an
  input and the session's policy decides the ask. A
  caller that lies about the source weakens the rule;
  the shipped caller passes the run's own provenance.
- The pa-tools-chat crate's own ToolsConfig::default
  was aligned to the 01-config values during integration
  (5 redirects, 15000 ms, 524288 bytes); the shipped app
  always builds its config from Settings, so the crate
  default only ever governed tests.
- Home entry 16 ("N files changed") stays NOT-YET in
  the ledger with its reason updated: the executed-action
  ledger is real for tool actions, but no file-change
  data source exists (there are still no file tools), and
  nothing was faked to fill the subtitle.
- File tools were not part of this stage's scope and do
  not exist; the registry is ready for them.
- The GitLab grant the app in capture 85 requested was
  left to expire unused, like the proof grant. David's
  first full GitLab sign-in on his phone is still his to
  do.
- No live tool-card capture: two blockers in the
  emulator. The model picker's "Switch provider" row is
  a labeled slot (it opens an "Arrives with Phase 1"
  placeholder), so this install could not be switched to
  the keyless Kilo door from the chat face; and a driven
  ask on the on-device Lightweight model produced no
  first token inside five minutes under ARM translation
  (the same wall the 0.11.0 walk hit: a completed local
  reply never landed in that emulator). The card itself
  is covered by the ToolCard builder code and the run
  record path from 0.15.0; its first live capture rides
  the step 7 phone proof with David. The slot row is
  worth its own look in a later pass: the picker offering
  a provider switch that is not wired reads as a defect
  next to the working Settings provider screens.
