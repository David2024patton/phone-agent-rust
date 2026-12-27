# DRIFT 0.36.114: reopen the last conversation at launch

## What shipped

David's feature (2026-12-27 14:38 EST): the app
remembers the last conversation the user was in and
always opens back onto that conversation at launch.
There is a setting to turn this off and on, and it is
ON by default.

This is a David feature, not a parity ledger item. No
PARITY-LEDGER row flips in this release and the ledger
file is untouched.

## The setting

One named boolean in the settings surface
(core/01-config/src/settings.rs):

- `reopen_last_conversation_enabled: bool`, default
  true. The named opt-out is
  `reopen_last_conversation_enabled = false` in the
  settings file. A defaults test
  (reopen_last_conversation_defaults_on) pins the
  default, the pre-setting override file behavior (no
  key present still reads on, through the container
  serde default), and the opt-out parse.
- The agent settings catalog (core/29-tools-settings)
  picks the new field up automatically, because its
  rows are generated from the 01-config registry.
- Surfaced in the Settings UI the way the sibling
  boolean (the telemetry pulse switch) is: a row with
  a live ON or OFF state text in SettingsActivity,
  "Reopen last conversation" under Your assistant,
  backed by the JNI pair
  Core.nativeReopenLastConversationEnabled /
  nativeSetReopenLastConversationEnabled in
  app-core/src/reopen_jni.rs. The save rides the house
  save road (mutate state.settings, persist to
  files_dir/settings.json, diag every outcome), in the
  save_brief_setting shape. A refused save leaves the
  shown state at the core's value.
- The "Assistant settings" slot text in
  SettingsActivity claimed there was no startup
  behavior setting; it now names this switch instead.

## Where the id persists

No new store. The id already rides the existing prefs
road: UiSettings (the ui_settings SharedPreferences
file), key KEY_LAST_OPENED_THREAD
("last_opened_thread"), through
UiSettings.lastOpenedThread / setLastOpenedThread. It
was already written at every conversation open path
(HomeActivity chat list, search hits, new Code chat,
explore card runs; PalsActivity; SavedActivity;
StandingJobs). This release adds the two writes that
were missing:

- MainActivity.onCreate records the thread it loaded.
- MainActivity.onPause records the thread in front of
  the user (the runner's thread when the runner holds
  one, else the loaded thread). A fresh chat gains its
  thread only when the runner creates it on first
  send, after onCreate, so the pause write is what
  remembers in-place chats.

Only the id is stored. No title, no content.

## The start routing

The launcher door is unchanged: OpeningActivity plays
the emblem and hands to HomeActivity. HomeActivity is
started from nowhere else, so its onCreate is the cold
start decision point. After the onboarding gate (a
first run is never preempted), HomeActivity calls
ReopenLast.maybeReopen once per process (a static
attempt flag; a process start is a cold start, a
recreated Home inside a live process is not).

The decision itself is made in the core, in
app-core/src/reopen.rs (pure, unit tested) behind
Core.nativeReopenDecisionJson: the shell supplies the
remembered id and whether that thread still exists
(ChatStore.load returns null when missing; a crew
thread counts as not openable here, because crew
conversations open on CrewChatActivity, and crew opens
never write this pref anyway). The table:

- switch off: home list (reason switch_off).
- switch on, no id remembered: home list
  (none_remembered).
- switch on, id remembered, thread gone: home list
  (thread_gone). The fallback is silent: no error, no
  prompt, the home list simply stands.
- switch on, id remembered, thread exists: open
  MainActivity with EXTRA_THREAD_ID over the home
  list (reason remembered), with EXTRA_CODE_THREAD
  set when RunStore marks the thread a Code thread
  (MainActivity also resolves that itself when the
  extra is absent). Back from the reopened
  conversation lands on the home list.

Any failure in the helper (core unreachable, bad
JSON, store throw) is caught and degrades to the home
start. The helper never throws into HomeActivity.

## Debugging and telemetry

From birth, in the new code:

- Core diag lines on every decision and every switch
  save, carrying the reason name only (remembered,
  switch_off, none_remembered, thread_gone) and the
  switch value. Never a thread id, title, or content.
- Beacon telemetry pulses from the shell helper:
  reopen_last_conversation on a reopen,
  reopen_home on a home start decision. Names only.
- Lint: the new Rust is clippy clean under the
  workspace gate; the new Java follows the file's
  existing style.

## Proof

Gate counts and the emulator drive are recorded in
the landing note (scratch/0.36.114-landing-state.md)
and the PR receipts comment. The owed drive, on
harness114 (adb port 6404): (1) open a conversation,
kill the app, relaunch, land back on that same
conversation; (2) turn the setting off in Settings,
kill, relaunch, land on the home list.

PHONE-PROOF remainder, if the emulator drive cannot
complete under server load: David's end test is the
same two legs on his phone, plus the fallback leg:
delete the remembered conversation, relaunch, land on
the home list with no error.
