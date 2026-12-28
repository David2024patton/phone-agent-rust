# DRIFT 0.36.4: the top bar lets go of three buttons, the picker takes the thinking control

David's order, from his own phone screenshots with red markup
(2026-12-22): "I want the sign in for GitHub icon go away as
well as the file icon and then I want the thinking merged in
with the model selection." Three UI changes, nothing else.

## The two buttons, and where their functions still live

Both top bars carried the pair: the chat header
(MainActivity.buildHeader) and the home top bar
(HomeSurface.topBar), which mirror each other. David's markup
was on the home bar; the removals were applied to both, so the
two bars stay the same shape.

- The GitHub icon button opened SignInListActivity, the
  dedicated sign-in list. Sign-in itself is untouched: the
  connector, the OAuth flows, the sign-in list, and the
  QuickMenu connection rows all work as before. The list
  still opens from the QuickMenu's Sign in row (proven in
  capture 252), and every forge's own screen still opens
  from the QuickMenu connection rows when signed in and from
  the Settings Integrations rows.
- The folder icon button opened a SlotActivity placeholder,
  "Chat files / Phase 5", whose text said files attach to a
  chat when the agent loop lands. That placeholder was the
  only thing behind the button; the button was the only road
  to it, and the placeholder is gone with it. Nothing real
  was lost: the agent loop landed long ago, and the actual
  workspace lives in the workspace tools and the Tools
  screen, not in that note.

## The thinking control, merged into the picker

Before this build there was no working thinking toggle
anywhere: the header pill and the home pill opened
ThinkingPopup, a placeholder card saying the model manages
its own effort, and the QuickMenu row read "Thinking · On"
as fixed text. (DRIFT-0.11.0 recorded the same fact: thinking
controls per model, not built.) The pill, the popup, and the
QuickMenu row are all removed; ThinkingPopup.java and the
now-unused SheetUi.topLeftCard are deleted.

The model picker owns the control now. Its footer carries a
Thinking row (brain icon, label, state line, switch) above
the scope line. It scopes the way the picker scopes:

- At "All chats" the switch writes the global value
  (UiSettings key thinking_enabled, default on, the state
  the old surfaces always displayed).
- At "This chat" the switch writes a per-thread override
  (key thinking_thread_<thread id>, "on" or "off"); a thread
  with no override follows the global value.
  UiSettings.thinkingEnabled(ctx, threadId) is the one
  resolution.

The state line names what the switch is set to and for
which scope, and says plainly when the selected model
cannot think ("The selected model does not think.") or runs
on the on-device engine ("The on-device engine manages its
own thinking.").

The switch is wired, not decorative. ChatRunner resolves the
chat's value before every turn and AgentRunner at run start,
onto ChatEngine.thinkingOff, which is synced onto every
remote provider the engine creates, holds, or routes
through. In RemoteProvider.generate, thinking off adds
"reasoning":{"exclude":true} to the request body, beside the
existing tools injection and in the same shape: the
OpenRouter-style reasoning object the free shelf's doors
speak. Thinking on leaves the body byte-identical to what it
was before this build. Doors that do not speak the field
ignore it. The on-device engine has no thinking switch in
this build: its template thinks and the app hides it, as the
old popup said; the setting is stored and shown for local
models, and its wire effect is on API models. ProviderProbe
is untouched: a settings test call is not a chat turn.

## Gates

1056 workspace tests passed, 0 failed (no Rust changed in
this build, so the count stands at 0.36.3's). Clippy clean
apart from the pre-existing per-crate manifest lint notes;
fmt clean. Readelf sweep clean: six libraries, NEEDED
entries only siblings plus libc, libm, libdl. Signer SHA-256
175b1863, unchanged. No-secret grep over the diff clean. No
em dashes in new prose. APK 103,954,410 bytes, 903,190
under the 104,857,600 limit. The shipped dex carries the new
picker strings and no ThinkingPopup.

## Proof (emulator, stub door, captures 245 to 252)

- 245: the home top bar is hamburger, model chip, and the
  three-dots button only.
- 246: the chat top bar is hamburger, the model name with
  chevron, and the three-dots button only.
- 247: the QuickMenu has no Thinking row; every other row is
  unchanged.
- 248: the picker footer Thinking row, switch on, scope
  "All chats", footer "For all chats: stub-model-x1", state
  line "The selected model does not think." (the stub model
  is catalogued as a non-thinking model, so the line names
  the model, not the switch; the switch position and the
  request bodies carry the state).
- 249: the same sheet with the switch flipped off.
- 250: with thinking off, a plain chat send to the stub; the
  stub's logged body carries "reasoning":{"exclude":true}
  (250-drive-stub-body-thinking-off.txt).
- 251: thinking flipped back on, another send; the logged
  body has no reasoning field at all
  (251-drive-stub-body-thinking-on.txt).
- 252: the QuickMenu Sign in row lands on the sign-in list,
  GitHub first: sign-in's road in is intact.

## Honest gaps

- Both proof flips were written at the All chats scope. The
  This chat write path is the same UiSettings pair the
  picker's model override pattern mirrors, but no capture
  drives a This chat flip end to end.
- The reasoning exclude shape is honored by doors that
  speak it (the OpenRouter family the free shelf rides);
  a door that does not speak it ignores the field, so
  thinking off is a request the door may not act on, and
  the app cannot prove otherwise from its side.
- All proof is emulator-side against the stub. David's
  phone is the closing proof, as with every release.
