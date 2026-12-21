# Drift ledger: v0.22.0, Phase 8 part two (hands that act)

This release is the second half of Phase 8. Steps 4 to 6
shipped: the action executors, the virtual display
session over Shizuku, and the guards with the emergency
stop and watchdog. Step 7, the supervised on-phone
proof, is David's, on his phone, with Lulu present in
the room; it has not happened and nothing in this file
claims it has.

## What shipped

### Action executors (plan step 4, core/10-actions)

- One module per job: contract, config, host, resolver,
  verify, analysis, guard, execute, and one file per
  gesture (tap, long_press, scroll, swipe, type_text,
  launch_app, system_button), plus the tools dispatch
  and a fake host the tests run against. Seven tools,
  all classed world-acting: tap {target}, long_press
  {target}, scroll {direction, target?}, swipe
  {direction}, type_text {text, target?}, launch_app
  {package}, system_button {button: back, home, recents,
  notifications}. The name is launch_app, not open_app:
  the chat tools family already owns open_app.
- Every executor runs the same gauntlet in execute.rs:
  master and per-tool toggles, the watchdog halt check,
  the emergency stop latch, the battery and heat guard,
  a fresh foreground judgment against the approvals
  TierBook (a BLOCKED foreground refuses and the host is
  never called; launch_app judges the target package the
  same way), a fresh snapshot, target resolution, the
  act, a settle wait, an after snapshot, change
  detection, and post-action analysis. system_button on
  a masked foreground allows back and home and refuses
  recents and notifications, because those two can show
  another app's content.
- The resolver prefers exact label matches over
  contains, scores affordance flags (clickable, editable,
  scrollable, checkable), requires an editable node for
  typing, never matches a password node, and refuses an
  equal-best tie as ambiguous instead of guessing.
- Change detection compares visible labels across
  readable windows only (masked windows contribute
  nothing), and post-action analysis names what appeared
  and what is gone in plain words. A tap whose target
  moved is reported as no change, never retried blindly;
  a failed verification feeds the watchdog.
- The toggles default ON (master plus all seven tools).
  The reasoning: the Phase 7 ladder asks before any
  world-acting call at the default rung, the family only
  loads when a run asks for hands, and every executor
  re-judges the foreground before it acts. The switches
  exist so David can cut a gesture off entirely; they
  are not the safety layer, the ladder and the floor
  are.
- The shell half is ActionTools.java over the ToolHost
  protocol (action_press, action_stroke, action_set_text,
  action_launch, action_global, device_status,
  active_surface, reusing current_app and
  screen_snapshot). Node presses go through the screen
  reading service first (ACTION_CLICK on a re-found
  node, exact match then a bounds fallback), gestures
  second, and Shizuku input only for the capsule
  display. One stated bend: analysis::describe takes the
  TierBook as an extra parameter beyond the pinned
  sketch, because its masking behavior is impossible
  without it. The ActionHost trait itself was not bent.

### Virtual display session (plan step 5, core/11-virtual-display)

- The lifecycle policy is a pure Rust step function over
  named states (not_installed, shizuku_stopped,
  needs_permission, ready, starting, active, takeover,
  ending, ended, error) and named events, fed live facts
  (installed, alive, permission, boot counts). Input is
  allowed only in Active. Starting a session is gated by
  the background work switch. A reboot (the paired boot
  count no longer matches, Shizuku dead) lands in
  shizuku_stopped with prompt_repair set: pairing loss
  and re-pairing are planned states with a user line and
  a diagnostics line, never a silent stop. A test proves
  no user or diagnostics line ever carries the
  foreground package.
- The display itself is app-owned
  (DisplayManager.createVirtualDisplay in
  VirtualDisplaySession.java); apps launch onto it with
  ActivityOptions.setLaunchDisplayId. Takeover is a
  policy state: agent input off, and a "Bring to my
  screen" move for whatever is running there. The
  capsule viewer (CapsuleActivity) shows the latest
  frame, the state line, and the session buttons.
- Shizuku transport is the shell's ShizukuShim over the
  vendored official artifacts (dev.rikka.shizuku api and
  provider 13.1.5). Four jars are vendored, not two:
  shizuku-aidl.jar and shizuku-shared.jar are compile
  dependencies of the api artifact and d8 needs them;
  all four sit in app-android/libs with hashes in
  VENDOR.md. In 13.1.5 Shizuku.newProcess is private, so
  the shim reaches it by reflection using the documented
  (String[], String[], String) shape, commented in the
  file. Shizuku added no native libraries to the APK.

### Guards and the emergency stop (plan step 6)

- Named settings in core/01-config:
  hands_battery_floor_percent (20),
  hands_heat_pause_tenths_celsius (450),
  hands_background_work_enabled (false),
  hands_emergency_stop_enabled (true), actions_settle_ms
  (700), actions_watchdog_max_failed_verifications (3),
  virtual_display_enabled (true),
  vd_session_idle_timeout_secs (600), plus the actions
  master and per-tool switches and the family's token
  estimate (2100).
- The watchdog lives in the actions crate: it counts
  loop turns and failed verifications and latches a halt
  at the named ceilings; the battery floor trips it from
  the guard. Once halted, every executor refuses until
  the latch is cleared.
- The emergency stop is one latch in the core
  (app-core state: hands_stopped), set three ways that
  converge on HandsControl.stopNow: the persistent
  notification's stop action while the hands are armed
  (HandsStopReceiver), a volume-down long press of 600
  ms or more in the screen reading service's key filter,
  and the watchdog. MainActivity hears the stop
  broadcast and stops the live run. AgentRunner arms the
  hands at the start of a run that carries the family
  and disarms exactly once when it ends.

### Carried item A: capture thumbnails in tool cards

Landed in code. runui/CaptureThumb.java reads the
capture marker the perception contract already writes
into a tool result, decodes the capture at most 720 px
wide, and renders it inside the run's ToolCard and in
ToolRecordSheet, capped at 320 dp tall, under the same
masking and approvals rules perception enforces (a
masked capture never produced a file to render). The
live capture is still owed: see the gaps below.

### Carried item B: the restore capture owed since 0.21.0

Captured in this build's set, end to end, after a cold
start of the app: capture 129 pins the chat to
Lightweight under "This chat" scope while the global
pick stays kilo-auto/free; capture 130 shows a fresh
chat on the global pick after the cold start; capture
131 shows the drawer's row for the pinned chat carrying
its "Lightweight" subtitle; capture 132 reopens the
chat and the toolbar shows its own Lightweight pick,
not the global one. The per-chat model truth on restore
is now proven on a real surface, not just in code.

## The phase gate: call-graph audit over the new paths

Method, the same shape as the 0.19.0 audit: every
`.lookup(` site in the workspace was grepped and
classified by hand. The agent loop's session code holds
the single execution entry; the MultiRegistry in
app-core's agent_jni.rs is the only composition point;
each connector registry falls through to EmptyRegistry
for names it does not own. The F-1 predicate in the
MultiRegistry gained the actions term in this release,
so an unclassified executable call still refuses.

Findings:

- Every host perform call in pa-actions (press, stroke,
  set_text, launch, global) sits inside exactly one
  executor file and is reachable only through
  tools::run_action, only through ActionsRegistry's
  lookup, only through the MultiRegistry when the
  actions family is installed for the run. No second
  door exists.
- Every executor calls the shared preflight first (toggle,
  watchdog, stop latch, guard), and tap, long_press,
  scroll, swipe, and type_text also judge the foreground
  before acting; launch_app judges its target package
  before host.launch is called (test-proven: a blocked
  package records zero launch calls); system_button
  applies its masked-foreground rule after preflight.
- The ladder gate sits in the shared session path: all
  seven tools report class world_acting, so the ladder
  asks at every rung below full auto and the Jarvis caps
  apply before lookup, the same as every other family.
- ShizukuShim's input methods have exactly four call
  sites, all in ActionTools.java, each inside a capsule
  branch (an active virtual display) behind the Shizuku
  readiness check. There is no path from a tool call to
  Shizuku input on the main display.
- Verdict: no path around the ladder or the BLOCKED
  floor was found in the new executors or the Shizuku
  transport.

## Bugs the emulator proof caught, all fixed in this build

- The app crashed on launch: the manifest named the
  Shizuku provider class rikka.shizuku.provider
  .ShizukuProvider; the class in the vendored provider
  jar is rikka.shizuku.ShizukuProvider. Fixed in the
  manifest; the app launches clean.
- The Hands screen's tap test first answered that the
  phone side of the hands was not available: the core's
  ToolHost is registered only when AgentRunner is
  constructed, and a settings-first session never
  constructs one. HandsActivity now registers a host
  before running the test, the same way the Eyes
  screen's tests do; a later agent run replaces it with
  its own.
- Change detection reported "the screen did not change"
  after a tap that visibly worked. The probe trail:
  the click landed (via node) a full settle before the
  after snapshot, the view showed the new label for
  minutes, an external uiautomator dump saw the new
  label, and the service's own tree still served the
  old one. Root cause: the screen reading service did
  not subscribe to window content change events, so the
  platform's accessibility node cache for its connection
  was never invalidated when text changed inside a
  window. One line in perception_service_config.xml
  (typeWindowContentChanged added to
  accessibilityEventTypes) fixed it; the tap test then
  reported the change at the default 700 ms settle:
  "appeared: Hands test target: tapped; gone: Hands
  test target." This also means 0.21.0's read tools
  could serve stale text for a screen that changed
  without a window change; the fix covers them too.
- The settle wait used to sleep on the Java main thread
  inside the tool call, the same thread that must
  deliver the tap. It now sleeps on the Rust side after
  the host call returns. That was hygiene, not the fix
  above; the record keeps the two separate.
- Two wiring slips: the Hands screen read the heat
  setting under the wrong key name (the guards card now
  renders the real 45.0 degrees line), and the Pals
  resolver did not know the "actions" family id, so a
  Pal tool set naming it resolved unknown; both fixed.

## Deviations and honest limits

- Lane E deviations, kept and recorded: (1) the capsule
  input gate does not consult a session inputAllowed
  method, because VirtualDisplaySession does not have
  one; capsule input is governed by session-active plus
  Shizuku readiness. (2) There is no Shizuku long-press
  primitive; a capsule long press is a zero-distance
  Shizuku swipe. (3) While the hands are armed and the
  emergency stop is on, volume-down presses are consumed
  by the key filter, down and up, and the stop fires on
  release only when the hold reached 600 ms; the side
  effect is that short volume-down presses are also
  swallowed while the hands are armed. (4) The hands
  notification's small icon is an interim system glyph
  (ic_media_pause); a drawn app stop glyph is still
  owed.
- The Emergency stop switch's subtitle says "Stop the
  hands at once and keep them stopped until you turn
  this off." The switch enables the stop feature rather
  than being the stop itself; the wording is slightly
  off and is recorded here instead of silently polished
  later.
- Restored messages in a chat whose model was re-pinned
  show "Unknown model" as their attribution (seen in
  captures 129 and 132). Cosmetic, in the restore path
  that predates this release; recorded as observed.
- No live agent run has called an action tool or the
  capture tool yet. Four attempts on the emulator
  (captures 126 to 128 and the clean re-ask in 127)
  ended the same way as 0.21.0's perception attempt:
  the free Kilo model answered from its own knowledge
  and declined, saying it has no such tools. The first
  two attempts were also garbled by the test harness's
  own typing (underscores and literal escapes defeated
  the keyword gate); the clean attempt carried the
  keyword and the family was offered, and the model
  still declined. Consequences: carried item A's
  thumbnail is landed in code but has no live tool card
  to show yet, and no approval prompt for an action call
  has been seen live. Both close the first time a
  tool-calling model runs, or in David's supervised
  session.
- Shizuku is not installed on the emulator, so the
  capsule's proven states are the honest not-installed
  ones (captures 123 and 125). The paired path, a live
  session on the virtual display, takeover with a real
  app running there, and the re-pairing prompt after a
  reboot are policy-tested in Rust and unproven on a
  surface. They wait for a device with Shizuku, which
  means David's phone or a future emulator image.
- The emergency stop's three triggers are proven in
  code and unit tests; none was live-fired on the
  emulator for a capture. The notification only exists
  while a run has the hands armed, and no run got that
  far (see the model gap above).

## Emulator proof (captures 120 to 132, app-captures)

- 120: the Settings list carries the "Hands and acting"
  row under "Eyes and screen reading".
- 121 and 122: the Hands screen: status card, master
  switch on, all seven tool switches on with plain
  descriptions, background work off, emergency stop on,
  battery floor 20 percent, heat pause 45.0 degrees.
- 123: the second screen card in its honest no-Shizuku
  state, and the test card with the device line.
- 124: the tap test's verdict after the fix, at the
  default settle: the screen changed, naming the
  appeared and gone labels.
- 125: the capsule in the no-Shizuku state.
- 126 to 128: the agent-run attempts described above.
- 129 to 132: carried item B's restore sequence.

## Gates

- cargo test --workspace: 834 passed, 0 failed
  (pa-actions carries 60 tests, pa-virtual-display 20,
  including the blocked
  foreground recording zero host calls, the watchdog
  latching after three failed verifications, and the
  stop latch refusing every executor).
- cargo clippy --workspace with warnings denied, and
  cargo fmt --check: clean.
- readelf sweep over every .so in the finished APK:
  six libraries (libphoneagent, libllama, libggml,
  libggml-base, libggml-cpu, libmtmd); every NEEDED is a
  sibling library in the APK or a system library. The
  Shizuku jars are pure dex and added no native code.
- No-secret grep over the change set: clean. No em
  dashes in any file this release touched.
