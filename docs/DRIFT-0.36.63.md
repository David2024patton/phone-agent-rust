# DRIFT 0.36.63: verified action claims and truthful capability self-description

David's phone test item 4 (2026-12-26, about 02:49 to 03:03 EST):
he asked the app to open Google Maps. It answered "Maps is open"
when nothing had opened. On retry it asked him what he was seeing,
guessed Maps might not be installed (it was), offered a Chrome
fallback and asked permission to use it, and looped. His words:
"It thinks it can open a app but doesn't have a verify etc." In
the same screenshots, asked what access it has on his phone, the
app listed Gmail, WhatsApp, Messages, and more as apps it can
open and use, which was not wired and not true in that run.

## Half 1: verify before claiming

New module `core/08-tools-chat/src/foreground_verify.rs` owns
target resolution (a plain name like Maps to its package, a
package shaped target as itself, anything else unverifiable),
the verdict wording, and the fallback choice. New module
`core/10-actions/src/foreground_verify.rs` owns the same judge
in the actions path.

- `open_app` (chat tools): after the shell accepts the launch
  intent, the core polls the real foreground through the
  perception `current_app` tool (the JavaIntentHost
  `foreground_package` bridge, which returns no package when
  the eyes are off rather than guessing). Success wording
  ("Opened X: verified, PKG is in front now.", proof
  `verified`) is produced only on an exact foreground match.
  A mismatch, an unreadable foreground, or a shell refusal
  (including not installed) produces a plain not open
  sentence, proof `unverified`, and the agent takes the
  configured web fallback itself in the same call: the maps
  web door for a maps shaped target, the generic web search
  door for other targets. It never asks the user to look,
  and never asks permission for the fallback.
- `launch_app` (actions): it already read the foreground
  back; now it judges through the new foreground_verify
  module, its success wording says verified, a mismatch is
  the plain not open sentence, and the same web fallback is
  taken by the agent through the host `open_url` door (the
  app-core bridge rides the chat `open_app` URL door). A
  launch the shell refuses (missing app) takes the fallback
  the same way.
- A URL target has no foreground package to verify against:
  its result says opening was requested and that it is not
  verified as open. It never claims the link opened.

Named settings in core/01-config, all read through the
existing config surfaces: `open_app_verify_timeout_ms`
(3000), `open_app_verify_poll_ms` (250),
`open_app_web_fallback_enabled` (true),
`open_app_maps_web_url` (https://www.google.com/maps),
`open_app_generic_web_search_url`
(https://duckduckgo.com/?q=).

Telemetry: the app-core chat registry emits the Beacon event
names `open_app.verify_match`, `open_app.verify_mismatch`,
and `open_app.fallback_taken` on the diag seam, event names
only, no target values.

## Tool audit table

Every action tool whose result text claims an outside
effect, and the treatment it got in this release.

| Tool | Family | Treatment | Why |
| --- | --- | --- | --- |
| open_app | chat_tools | Verified: foreground poll and exact match before any success claim; plain failure plus agent taken web fallback on mismatch, unreadable foreground, or missing app | This was the Maps defect itself; a real foreground check exists (perception current_app) |
| launch_app | actions | Verified: foreground judged through the new foreground_verify module; verified wording only on a match; agent taken web fallback on mismatch or shell refusal | A real foreground check exists (actions current_app) |
| draft_email | chat_tools | Requested wording: the shell now says the mail app was asked to open the draft, and that nothing was sent | No foreground or draft state check exists for another app's draft; the intent acceptance is the only real check |
| draft_sms | chat_tools | Requested wording: the messages app was asked to open the draft, nothing sent | Same as draft_email |
| set_reminder | chat_tools | Requested wording: the calendar app was asked to open its editor with the event filled in; nothing is saved until the user saves it there | The save happens in the calendar app by the user's hand; no check of its saved state exists |
| set_alarm | chat_tools | Intent accepted wording kept: the clock app shows the alarm for the user to check and save (EXTRA_SKIP_UI is false) | The clock app's own screen is the check the user performs; the tool never claimed the alarm was saved |
| tap, long_press, scroll, swipe, type_text | actions | Already verified, unchanged: the before and after snapshots are compared and the outcome describes what the screen actually did, including nothing | A real check (snapshot change detection) already existed and already gated the wording |
| system_button | actions | Already checked, unchanged: the host reports whether the global action went through, and a failure is an error outcome | The accessibility perform result is the real check for a system button |
| action_press, action_stroke, action_set_text, action_launch, action_global (Java host doors) | actions host | Requested wording for launch ("Opening PKG was requested."); press, stroke, and set text keep their performed or not performed replies, which come from the accessibility perform result | The Java doors report performance, not final state; the Rust executors above them own verification |
| Workspace file and shell tools (Write, Edit, Bash and family) | workspace | Unchanged: their results come from the real file system or process exit, read back by the tool itself | The effect and the check are the same operation; no intent only claim exists |
| Forge write tools (for example GitHub create and push doors) | forge families | Unchanged: a success result is built from the forge API response for that call | The API response is the real check; a refused or failed call returns its error, not a claim |
| web_search, read_url | chat_tools | Unchanged: results are the fetched content itself, with fetch failures as errors | No outside effect is claimed |
| calculate, datetime, render_html, get_time, get_location | chat_tools | Unchanged: read only or pure computation, results computed from the read value | No outside effect is claimed |

## Launch visibility fix (found by the emulator proof)

The first proof drive showed open_app reporting Maps as
not installed on an emulator where Maps is installed. The
cause was Android package visibility: the manifest
`<queries>` block named only the finance packages, so
`getLaunchIntentForPackage` returned null for Maps and the
shell refused the launch. The manifest now carries a
MAIN/LAUNCHER intent query (every app with a launcher
entry is visible to the launch door) plus the known name
table packages explicitly. Without this the launch path
could never reach the verification step for most apps.

## Foreground read fix (found by the emulator proof)

The first verified-success drive still reported the
target as not in front while Maps was on screen. The
accessibility service's foreground value was a cache
updated by window events delivered to the app's main
thread, and the approval answer path runs the tool on
that same main thread, so during the verify poll the
events that would update the cache could not be
delivered: the read verified nothing. ANR traces on the
emulator showed the main thread inside the tool call
while Maps was already the resumed activity.
`PerceptionService.foregroundPackage()` now reads the
active window root live from the system first and falls
back to the cache, so the check reads the real foreground
at read time.

## Half 2: truthful capability self-description

New module `core/07-agent-loop/src/capability.rs` builds the
one capability line a run may describe itself from, and
`AgentSession::begin` binds it into the lead system message
as its own standing part right after the environment, so it
never inflates the capped environment part the assembly
sheds on.

- The line is built only from the begin call's installed
  tool families (the same families the driver offered for
  the run) and from the live availability the shell stamps
  in the begin's new `availability` object.
- The shell (AgentRunner) probes the real Phase 8 surfaces
  at begin: perception_available is the accessibility
  service state, actions_available is that service or a
  live capsule with its Shizuku transport ready, and
  virtual_display_available is a virtual display session
  actually active. A probe failure leaves every flag false.
- An unknown family is never claimed. Perception, actions,
  and virtual display phrases appear only when their
  availability flag is true in that run.
- No app name is a capability: the line never names Gmail,
  WhatsApp, Messages, or any other app as something the
  assistant can open or use. App opening is claimed only as
  the generic open_app or launch_app tool wording, only
  when that family is installed (and, for launch_app, only
  when the actions surface is available).
- With no families installed the line says the run can only
  talk and must not claim it can open or use any app, send
  anything, or change anything.
- Plain Assistant chats, which install no tools in the turn
  at all, get the same line through the shell: ChatRunner
  asks the core for the empty family line through the new
  `nativeCapabilityLine` seam and appends it to the lead
  system entry on every plain turn (media turns included).
  Pal agent turns do not take that path; the loop binds
  their line from the families it installs. This closes the
  exact shape in David's screenshots, where a plain chat
  answered app questions from generic prompt material.

## Proof

See the receipts comment on the draft PR: unit tests pinning
the three required shapes, the full gate runs, the server
release build, and the emulator proof on harness63 (a launch
that lands with verified wording and the target in front, a
missing app with the honest failure and the agent taken web
fallback, and a what can you do exchange against a stub door
whose answer names only capabilities backed by that run's
tools), with captures.
