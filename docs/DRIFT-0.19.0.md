# Drift ledger: v0.19.0, approvals (Phase 7) and GitHub writes (Phase 11 step 4)

Successor to docs/DRIFT-0.18.0.md. That file's record stands
as the Phase 6 record. This file records what 0.19.0
changed: HARNESS-PLAN Phase 7 (approvals, the fence)
landed, and Phase 11 step 4 (the GitHub connector's first
write tools) rode on top of the landed fence, in the same
release, as the task ordered. Folded into the same
release at David's direction while the build was in
flight: the fix for the GitHub sign-in failing at the
finish on his phone (Item A, the priority defect), one
door for sign-ins (Item B), the launcher icon surround
changed from black to white, and the workspace home hero
swapped from the plain letter A to his emblem. The 1:1
mapping ledger (docs/MAPPING-LEDGER.md) was updated and
recounted in the same cycle; this file carries the shape
notes, the proof, and the honest remainder.

Release facts: versionName 0.19.0, versionCode 27,
package net.itak.phoneagent, APK 74,880,031 bytes in the
repo build, signer the AlphaAide key (certificate SHA-256
begins 175b1863), readelf sweep clean (the five known
libraries, NEEDED entries only sibling libraries or
Android system libraries). Workspace: 683 tests passing,
0 failed, clippy -D warnings clean, fmt clean.

## Part One: the fence (Phase 7)

### Step 1: the permission ladder

core/12-approvals (pa-approvals) is the standing mode
module. Four rungs in plain words: 0 Confirm everything,
1 Confirm risky actions, 2 Full auto, 3 Full access.
The rung lives in the PermissionsSheet, where it always
lived as a surface; since this release the sheet reads
and writes it through the approvals seam
(app-core/src/approvals_jni.rs), so the sheet, the agent
loop, and the Approvals screen all see one rung. Full
access shows in warning color, and turning it on requires
the device credential: the sheet fires the system
credential confirmation (KeyguardManager, no androidx in
this build) and saves only on a confirmed result. With no
secure lock screen the save is refused with a popup that
says why in plain words. The rung label names the
non-waivable list. The BLOCKED floor outranks every rung.
Named settings (01-config): approvals_enabled (true),
approval_rung (1), approval_auto_continue (false),
approval_confirm_expiry_secs (180),
approval_max_action_tools_per_request (3),
approval_action_once_per_request (true).

### Step 2: app tiers and the BLOCKED floor

Three tiers plus the unknown case. The bundled floor
(floor.rs, FLOOR_PACKAGES) holds 23 packages: 13 banking
and money, 4 authenticators, 6 crypto. A floor package is
denied at every rung with proof "refused"; no override can
be set for one (TierBook::set_override refuses floor
packages in the crate itself, so no caller can soften
it), and a settings change that tries is refused in a
popup that says why (capture 94). Category-guessed apps
(package segments bank, authenticator, crypto, wallet,
securid, or a host-reported category of finance,
authenticator, or crypto) default to BLOCKED as a guess,
and David may re-tier those himself behind the device
credential, with the decision recorded in the override
store. Unknown apps ask at every rung. A 12-package known
list (Gmail, Maps, YouTube, Photos, Calendar, Messages,
Spotify, Chrome, Firefox, WhatsApp, Outlook, Netflix)
backs the Known tier. The floor rides app updates because
it is a data table in the crate.

One addition the capture work forced, recorded here
because it changes what the app can see: since Android
11 an app sees only the packages it names in a manifest
<queries> block. ApprovalsActivity builds its rows from
the installed-apps list, so without help it could not
show David his own banking apps as locked rows. The
manifest now names the 23 floor packages in <queries>,
verified set-equal to FLOOR_PACKAGES. When the floor
grows, the <queries> list grows with it; the manifest
comment says so.

### Step 3: standing answers

A standing answer (always allow / always deny) is stored
per app and per action, scoped to the payload fingerprint
and the recipient it was given for. The fingerprint is an
FNV-1a 64 hash over canonical (recursively key-sorted)
JSON: a change detector, not a security boundary, and the
crate says so. The recipient is the first non-empty of
to, address, recipient, package, app, url, target, with
URLs reduced to their host. A changed recipient or
payload produces a different fingerprint and asks again.
Each answer carries a named expiry (approval
standing-answer lifetime is the record's expires_at_unix,
set when the answer is created through the prompt) and is
reviewable and revocable one by one in ApprovalsActivity.
Standing answers are created only through the approval
UI, never parsed from chat by the model (the Jarvis rule
below).

### Step 4: the approval prompt

ApprovalPrompt replaces the retired interim prompt. The
await action carries a prompt object rendered verbatim:
title, what is asked, the app label, what changes, the
rung in force, an expiry in seconds, whether a standing
answer is offered, whether the ask is non-waivable, and
whether it may auto-continue. Buttons: Allow once, Not
now (deny once), and Always allow / Always deny only when
a standing answer is offered. The ask expires after
approval_confirm_expiry_secs (180, the Jarvis 3 minutes);
dismissal and the back button answer deny once. Timeout
behavior: auto-continue is OFF by default
(approval_auto_continue). When David turns it on, an
unanswered ask may proceed only for classes the approvals
module itself classifies read-only and non-sensitive or
fully in-app reversible. The fixed table is ReadOnly and
PhoneRead only: NetworkRead leaves the device, DraftIntent
opens another app, WorldActing and Sensitive never
auto-continue. The non-waivable list asks at every rung,
Full access included, and the rung label says so:
BlockedFloor, LocationAsk, MemoryConfirm,
PlaybookInstall.

### Step 5: the Jarvis patterns

From the 2026-12-16 Jarvis study, as David approved for
this phase. A confirmation is read back in the prompt and
expires after 3 minutes (named setting above). Each
action tool runs at most once per request
(approval_action_once_per_request) and at most three
action tools run per request
(approval_max_action_tools_per_request); both caps are
enforced inside the session's single execution funnel,
counted from the session's own tool-event ledger. Verdicts
come from the executed-action ledger, never from model
claims: every tool event carries its proof word
(executed, drafted, refused, denied, error), its approval
word (not_asked, allowed_once, always_allow,
standing_answer, auto_continued, denied_once,
always_deny, expired_unanswered, blocked), its rung, and
its class, and the tool card and the tool record sheet
print the rung and the approval line.

### Step 6: retroactive fencing

Every Phase 6 world-acting tool now passes the ladder:
the session's policy pass (decide_call in
core/07-agent-loop/src/policy.rs) builds an AskRequest
for every classified call and runs pa-approvals' decide
table. The interim prompt is retired in the ladder's
favor (InterimPrompt.java is deleted; when
approvals_enabled is false the session falls back to the
old interim ask reason text, so the switch has a real
off state). The rung in force prints on the tool card.
The provenance split from Phase 6 survives as policy
input: a context-built network read asks at rung 1 even
though a user-words network read runs.

### The gate: fence proof and call-graph audit

The scripted proof is core/07-agent-loop/tests/
fence_proof.rs, nine integration tests driving the real
AgentSession through its public API with a counting stub
registry. Results: a BLOCKED app (com.venmo) is refused
at all four rungs with zero registry lookups, proof
"refused", approval "blocked", and the refusal named in
the run trail; an unknown app parks at all four rungs,
a deny leaves zero lookups and mints no approval note,
an allow executes exactly once; a known app parks at
rung 0 and executes at rungs 2 and 3 (rung 1 below); a
standing Allow executes without parking at rung 0, a
standing Deny refuses with zero lookups, an expired
Allow parks again; the location ask parks even at Full
access with standing_offered false; sanity calls
(set_alarm at rung 2, a read-only call at rung 1) execute
normally. Every verdict is asserted in the emitted action
JSON and, for refusals and parks, in the trail.

One contradiction the proof surfaced, resolved in the
plan's favor: the lane brief said a known app open should
run at rung 1. The plan's step 1 defines Confirm risky
actions as "read freely, ask before edits and commands",
and an app open is a WorldActing command, so the landed
decide table parks it at rung 1, and pa-approvals' own
unit test already asserted that. The code follows the
plan; the proof asserts the plan's behavior. If David
wants a known app open to run at Confirm risky, that is
a policy change in pa-approvals, not a test change.

The call-graph audit method: grep the whole workspace for
every .lookup( call site and classify each, then read
every execution path in the session, every caller of the
approval-note hook, and every call site of the GitHub
write executor. Result: exactly one session lookup site
(session.rs, inside execute_tool_call); below it,
app-core's MultiRegistry routes to the family registries,
and every family body below that is routing or an
EmptyRegistry fallback. The parked-head resume path runs
the session's own stored, already-validated arguments;
the decision command carries no arguments field, so a UI
answer cannot re-supply or alter them. The approval-note
hook is called only from the decision path, on allow_once
and always_allow, never for a deny, an expiry (including
auto-continue), a rung allow, or a standing-answer allow.
The GitHub write executor has exactly one production call
site, inside the GitHub registry's lookup. Plan approval,
compaction, reroute, and retry paths execute nothing;
each re-enters through the same checked queue. Verdict:
no path around the ladder exists in the landed registry.

Finding F-1 (latent, low, not a live bypass): the session
fences only classified calls. A call whose registry
returns no tool_info skips the policy pass and the caps
and runs as not_asked. Today that cannot execute a real
tool: the only installed registry is MultiRegistry, which
classifies every name its families own and falls through
to EmptyRegistry for the rest. The risk is forward
looking: a future family that returns no class for a tool
its lookup actually executes would bypass the ladder
silently. Recommended fix, not done in this release:
treat an unclassified executable name as a registry
contract violation in MultiRegistry, or have the session
log an unclassified call in diagnostics.

## Part Two: GitHub writes (Phase 11 step 4)

The connector's first write tools, in
core/19-connector-github (prepared.rs, write_tools.rs),
off by default behind github_write_tools_enabled (false).
Four tools:

- github_prepare_pull_request (draft intent): builds a
  PreparedChange from the live read path (base ref, per
  file current state, new content), stores it locally
  under a sequential id, and returns a per-file diff
  summary (lines added and removed; a file the read path
  truncated is named not diffable). It makes zero write
  calls and needs no approval grant. Proof word "drafted".
- github_push_prepared (world acting, stage 1): requires
  the stage one approval record for that exact prepared
  change, consumes it, then pushes one commit per file
  through the Contents API. A mid-sequence failure stops
  and names the file; the change stays Prepared.
- github_open_pull_request (world acting, stage 2):
  requires the pushed state and the stage two approval
  record, consumes it, and opens the pull request as a
  draft unless the approval's own draft flag says
  otherwise (the draft argument defaults true).
- github_comment_issue (world acting, stage 0): requires
  its approval record, consumes it, posts the comment.

The fence inside the executor: a write tool called
without a matching grant (same tool, same stage, same
payload fingerprint) is refused with proof "refused" and
makes zero HTTP calls; a grant is consumed by its one
execution, so one approval buys exactly one execution.
Grants are minted only by the session's decision path
after a user allow, forwarded through MultiRegistry to
the GitHub registry, which builds the ApprovalRecord and
also appends it to the persisted approval log. Push and
open take a required summary argument, the model's copy
of the prepare result; the real binding is the prepare
id plus the stored change set, and docs/connectors/
github.md says so plainly. Proof is fixture and
approval-record proof (47 tests in the crate at lane
close, 58 after the Item A work): scripted HTTP fixtures
for the success paths, the refusal paths, the mid-push
failure, and the consumed-grant paths. No live write to
GitHub was performed from this VM. The first live write
is David's, on his phone, with his approval, and the
release notes say exactly that.

## Item A: the sign-in finish fix (priority defect)

Plainly, for the record: the first full sign-in on
David's phone failed at the finish in 0.16.0 through
0.18.0. He authorized on GitHub's site and GitHub
completed the grant, but the app's sheet answered that
GitHub could not finish the sign-in. The cause, from his
phone's own telemetry fingerprint and GitHub's docs: the
default OAuth replies are form-encoded and JSON comes
only via the Accept header, and the app's parsers read
JSON only, so on his phone the poll answer that carried
the token arrived in a shape the parser refused. This
build carries the fix, in both the GitHub and GitLab
pairs (GitLab's full authorization had also never
completed):

- Both reply parsers (device code and poll) accept both
  shapes through one shared reader per crate: JSON first,
  then form-encoded with the same keys. Fixture tests
  cover JSON success, form-encoded success, JSON pending,
  form-encoded pending, expired, denied, and slow_down in
  both crates.
- A single bad poll no longer kills the sign-in. The
  sheets keep polling through transient failures
  (transport, unreadable) until the code's own deadline;
  only expired and denied end it early, plus the
  consecutive-failure caps github_poll_max_consecutive_
  errors and gitlab_poll_max_consecutive_errors (both 6),
  which end it with a plain message. The waiting text
  names the trouble while it rides through a failure.
  The cap reaches the sheet on every poll reply, so the
  named setting takes effect without the sheet reading
  settings itself.
- Diagnostics learned the failure kind, in words, never
  content: transport; unreadable, with the body's byte
  length and whether it began with "{"; or the forge's
  own error word. Nothing else about a reply is ever
  logged: a form-encoded success body begins with the
  token itself. Tests assert the diagnostic strings built
  for token-carrying bodies contain no token-shaped
  substring. The JNI layer now logs the kind diagnostic
  and returns the kind in the poll reply, replacing the
  old collapse of every failure into one generic error.

David's retry on his phone is the closing proof: a
completed authorization cannot be produced from the
emulator, and none is claimed here.

## Item B: one door for sign-ins

David's words: there should be just one login button you
hit that shows a list of everything you can log into.
Both toolbar GitHub buttons (the chat header in
MainActivity and the workspace home toolbar in
HomeSurface) now open the integrations list screen (the
Settings screen, whose Integrations section lists all six
forge rows) with its title set to "Sign in"; each row
opens its connector screen as before, and the normal
Settings entry keeps its own title. Capture 91 proves
the chat header route.

## The icon surround, and the hero emblem

At David's order the launcher icon's surround changed
from black to white. White is the shipped choice because
a transparent adaptive-icon background is at each
launcher's mercy: several composite it over black or
grey, which would defeat the ask. That reasoning is
recorded here so the choice is on the record. The
0.18.0 foreground PNGs were full square composites of
the source art on black, not cutouts, so the emblem was
re-cut from app-android/icon-source/10344_4_ur47.jpg by
silhouette (largest component, holes filled, interior
pixels untouched, feathered edge decontaminated) and
regenerated at all five densities on a transparent
canvas; the adaptive background is now white and the
legacy PNGs are the emblem composited on white. A first
flood-fill cutout attempt was rejected by the lane's own
visual check (it ate into the emblem's black channels);
the silhouette method replaced it. Capture 87 (app
drawer) shows the emblem on white inside the launcher
circle mask, no black square, no black halo. Capture 86
is the launcher home screen and does not show the icon:
AlphaAide is not pinned there and this launcher offers
no pin route the lane could drive; the drawer capture is
the icon proof.

The workspace home hero (HomeSurface.badge) carried the
old plain letter A in a blob tile above "What do you
want to build?" It now carries David's emblem through
R.mipmap.ic_launcher, circle-clipped at the same 96 dp
slot (capture 88). The sweep for other plain-A marks,
with every slot named: the hero was the only plain-A app
mark in the app (a full search of app-android/src and
res for single-letter marks found exactly one). Checked
and already correct: the drawer header (the real
application icon beside the name text) and the onboarding
welcome mark (already the launcher resource). Checked,
not app marks: HomeRows and SettingsPalette blob tiles
(they carry drawn icons, never letters), the ChatLog
assistant label (the word AlphaAide in small caps, a text
label), the runui circles (status and tool icons), and
the Pals rows (name text only). Considered and left: the
provider catalog letter chips (ProviderCatalog,
AddProviderSheet, ModelPickerSheet and CatalogRows
provider tiles) are other companies' initial avatars in
a list, including the AlphaFlux server door's "A" chip;
they are those providers' marks, not AlphaAide's own.

## Carried fix: the Switch provider row

The model picker's "Switch provider" row no longer opens
the "Arrives with Phase 1" placeholder; it dismisses the
picker and opens ProvidersActivity. Capture 90 proves it
end to end. The picker's other slot rows (Edit list,
Model options) were out of scope and are untouched.

## Captures

All in app-captures/captures/, every one viewed by its
maker, and 87, 88, 89, 90, 91, 94 also listed here with
what they prove:

- 86-icon-home.png: the launcher home screen. Does not
  show the icon (see the icon section); kept as the
  honest record of the attempt.
- 87-icon-drawer.png: the app drawer; the emblem on
  white inside the circle mask. The icon proof.
- 88-code-home-hero.png: the workspace home; the emblem
  hero in a circle on white above the headline.
- 89-permissions-ladder.png: the PermissionsSheet with
  the four real rungs, Confirm risky actions checked,
  and the always-ask note naming the non-waivable list.
- 90-switch-provider.png: ProvidersActivity reached
  through the model picker's Switch provider row.
- 91-integrations-list.png: the "Sign in" titled list
  opened from the chat header GitHub button.
- 92-approvals-tiers-list.png: ApprovalsActivity (rung
  card, auto-continue toggle, GitHub write tools toggle,
  category-blocked and unknown rows).
- 93-approval-attempt-kilo-no-tool.png: an honest
  failure record (see the remainder).
- 94-blocked-floor-popup.png: the tiers list with the
  Venmo floor row visible (after the <queries> fix) and
  the floor popup open: "Banking, authenticator, and
  crypto apps on the blocked floor are always blocked,
  and no setting or permission rung can soften that."
  Viewed by the coordinator.
- 95-approval-attempt-agent-run.png: the second honest
  failure record (see the remainder).

## Deviations, with reasons

- pa-approvals grew small additive APIs the lanes needed
  (a rung parser sibling that carries the clamp note,
  a clear_override, a TierBook built from stored
  overrides). Nothing in the fixed contract changed
  shape.
- The agent loop supplies package identity only, so
  AppRef.category is None from the loop; the category
  tier path is exercised where a host supplies a category
  (the tiers screen's classification seam) and in the
  crate's own tests.
- Two Phase 6 tests were updated in place with reasons
  stated in the test comments: a world-acting call now
  runs at rung 3 under the ladder (the interim behavior
  it asserted is retired), and the provenance split is
  asserted at rung 1 where it binds.
- Lane D's landed ApprovalsActivity set three seam
  shapes the wiring lane then matched (the classify
  reply is an array of rows, the command key is "cmd",
  standing rows carry "app"): the landed UI won, as the
  briefs allowed.
- The floor note text lives in approvals_jni.rs, adapted
  from the crate's own denial wording, because
  pa-approvals exports no floor-note constant.
- github_prepare_pull_request's approval record maps to
  the comment stage in the registry's stage table; the
  crate gives prepare no grant lookup, so the record is
  inert by design. Push and open map to their real
  stages.
- The sign-in sheets read the poll cap from the poll
  reply and fall back to a named sheet constant (6, the
  settings default) when it is absent, because the
  sheets have no direct route to pa-config values.

## Honest remainder

- The approval prompt has no live emulator capture.
  Two honest attempts are on record. Capture 93: in the
  plain chat face, the model answered that it had no
  set_alarm tool in the conversation, which is the
  plan's own rule (a plain chat loads zero tool schemas;
  the family rides agent runs only), so no ask was ever
  emitted there. Capture 95: in a Code-side agent run on
  the keyless Kilo door, the turn was still in its
  Thinking state after about 100 seconds and never
  completed inside the capture window. The prompt's
  rendering is compile-checked Java, the park, ask,
  answer, and resume machinery is proven end to end by
  the scripted fence proof, and the ladder and tiers
  surfaces are captured live (89, 92, 94). A supervised
  on-phone prompt proof rides with David's next use,
  the same status Phase 6 step 7 already carried.
- Nothing in 0.19.0 is device-verified. The first full
  GitHub sign-in with the Item A fix, and the first live
  GitHub write, are both David's, on his phone.
- Phase 6 step 7 (supervised on-phone tool proof) is
  still owed from 0.18.0, unchanged.
- The no-secret grep over the repo and the APK binary
  found no real token shapes. The only token-shaped
  strings in the repo are the two connector crates'
  clearly fake test fixtures, which exist so the
  no-leak tests can assert the diagnostics never carry
  them; the APK binary scan is clean.
