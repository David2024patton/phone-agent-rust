# DRIFT 0.36.98: KG42 first-run flow shape (storage, restore, PowerUps)

## What shipped

The first-run flow gains the three steps the original
has and ours did not. The flow is now, in order:
Welcome, Storage, Restore (only when Restore was
picked on Welcome), Model, Provider, PowerUps,
Privacy, and the closing summary. The step list is
live: the restore step joins or leaves with the
welcome pick (the original drops it for a fresh start
the same way), and each of the three new steps can be
switched off by name in core/01-config
(first_run_storage_step_enabled,
first_run_restore_step_enabled,
first_run_powerups_step_enabled, all default on). The
step dots are rebuilt from the live list and the
"Step N of M" description follows it.

- Welcome: the second choice card from the original's
  shape, "Restore from a backup" / "Bring back your
  chats and settings from a backup file", beside Start
  fresh. Start fresh clears the restoring flag; the
  Restore card sets it. Both go to Storage.
- Storage step: badge headline that swaps to the
  granted wording when all-files access lands, the
  Optional body that names the fallback (the app works
  in its own folder and asks through the system
  picker), an All files access card whose Allow opens
  the system's own all-files settings door (the legacy
  runtime shape below Android 11, and an unavailable
  note instead of a dead button when the door does not
  exist on the device), and a media card (Audio on
  Android 13 and up, Photos and media below it) that
  hides once all-files lands. Grant state is re-read
  on resume; an all-files grant that lands after this
  page's Allow advances the flow on its own after the
  named beat (first_run_storage_advance_delay_ms,
  750). The bottom pill reads "Skip for now" until any
  grant lands, then "Continue". The manifest gains
  MANAGE_EXTERNAL_STORAGE, declared only: the system
  door checks for it and the app holds nothing until
  the user grants it there.
- Restore step: two cards in the original's shape,
  Restore chats and Restore settings, each with its
  own Choose a file button (Choose another after a
  pick). See the join below for what a pick does.
- PowerUps step: "Power-ups" headline, "All optional.
  You can turn any of these on later in Settings."
  body, and one card per capability. The rows are
  built in the new crate core/30-first-run
  (pa-first-run) from capability facts the shell reads
  live at that moment (FirstRunCaps): notifications,
  all files access, Shizuku (status and verb follow
  the shim's real state: Refresh when not installed or
  not running, Grant when running without permission,
  done only when granted and the service is ready),
  microphone, and battery optimization (Fix opens the
  system exemption door). A granted row shows the
  check badge and no button; an open row's button
  carries that row's own verb. Returning to the step
  rebuilds the rows from fresh facts.
- Summary: gains rows named only from live facts: file
  or media access when actually granted, the restore
  pick row (below), and a Power-ups count row read
  from the same checklist wire.
- Telemetry: first_run_storage_granted,
  first_run_restore_picked, first_run_powerups_shown,
  and first_run_powerup_done pulses through the app
  telemetry channel (Beacon), event names only, never
  a file name or any content. Diag notes land on every
  refusal and failed door.

## The restore join (KG41, release 0.36.97)

0.36.97 was building on its own branch in parallel;
no branch, worktree, or landing note for it was
reachable from this base at build time, and no backup
or restore engine exists in this tree. So the restore
step is a door, not a second restore implementation:

- RestoreDoor.java is the seam. A pick is recorded as
  a pending restore request (kind "chats" or
  "settings", content uri, display name, picked time)
  with the persistable read grant taken at pick time,
  in its own prefs file. Nothing is read out of the
  picked file and nothing in the app changes.
- The cards and the summary say this plainly: the
  file is kept as the pending restore for the backup
  and restore release, and nothing has been restored
  yet. No card shows a done check for a restore that
  has not happened.

FINISHER WIRING TASK, named for the landing finisher
of whichever of 0.36.97 and 0.36.98 lands second: wire
the 0.36.97 restore entry to RestoreDoor.pendingJson
(chats kind to its chat restore, settings kind to its
settings restore), call RestoreDoor.clearPending for
each kind it applies, flip the restore cards from the
pending wording to the real restore sheets, and
switch the summary row from the picked wording to the
restored counts. KG42 is closed with this part note
because the step, its shape, and the join are built;
the last wire belongs to the restore engine's own
landing.

## Deliberate differences from the original

- Our model, provider, and privacy steps keep their
  places: the original's five steps carry no model
  pick or provider step, and ours are real steps the
  flow needs. The three new steps sit in the
  original's relative order (storage before restore
  before power-ups, all before the summary).
- The PowerUps list carries a microphone row the
  original does not: dictation is a real, central
  capability of this app and its permission is a real
  grant the checklist can state truthfully. The
  original's Linux environment row is not carried:
  this build has no Linux environment to offer, and a
  row for it would claim a capability the build does
  not have.
- The storage step's media card reads "Audio access"
  on Android 13 and up, matching what the runtime
  permission there actually grants; the original
  shows the same split in its own strings.
- The summary names ready things as rows with check
  badges (our existing summary shape) rather than the
  original's chips; the content rule is the same: only
  what is actually on gets named.

## Honest gaps

- The restore engine itself is KG41 (0.36.97), not
  this release; see the join above.
- The all-files grant's effect is stated for the file
  and shell tools, whose reads run in the app process
  and so gain shared storage reach when the grant
  lands. No first-run surface beyond the checklist
  and the summary reads the grant yet; Settings does
  not yet show a storage row (the original surfaces
  these later in Settings; ours names the Settings
  route in the step wording only where the capability
  truly has one today: notifications, microphone, and
  battery all live in system settings, Shizuku in its
  own app).

## Gates and proof

Gates ran on the server against a hash-verified
identical tree (git archive of 671bc13, 1,085 files,
per-file sha256 sets equal; the local full run could
not finish under the campaign load, so the server run
is the gate of record): cargo test 1,706 passed, 0
failed, across 113 suites; cargo clippy exit 0; cargo
fmt exit 0; full-tree javac exit 0 with 397 classes
(the local javac run also passed at 397 classes, log
read directly).

Server release build from the same tree: APK
142,117,200 bytes (under the 146,800,640 cap),
sha256 aeecb649..., versionCode 141, signer SHA-256
175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
unchanged, readelf clean on all 8 native libraries,
strings sweep zero hits for AndroidHarness and
Sanuu7 across classes.dex and every library.

Emulator proof on harness98 (ubuntu-server, adb port
6244, fresh install with app data cleared, dumpsys
versionCode 141 verified before any capture): the
notification ask landed over the welcome step; the
welcome showed both cards; tapping Restore from a
backup led to the storage step ("Step 2 of 8", All
files access and Audio access cards with Allow,
"Skip for now" pill), then the restore step ("Step 3
of 8", Restore chats and Restore settings with
Choose a file and the plain pending wording), then
Model (4), Provider (5), PowerUps ("Step 6 of 8": all
five rows, Notifications in its done state from the
welcome grant, Shizuku with Refresh and the honest
not-installed body, Microphone with Allow, Battery
optimization with Fix), Privacy (7), and the summary
("Step 8 of 8", "Power-ups: 1 of 5 on", "Notifications
on"). Captures kg42-01 through kg42-10 in
app-captures/captures.

## PHONE-PROOF remainder

- The all-files system door and the battery exemption
  door open real system surfaces; on the emulator they
  are walked as far as the stock image allows. David's
  end test: on a fresh install, grant all-files from
  the storage step and confirm the flow advances on
  its own and the summary names File access on; tap
  Fix on the battery row and confirm the exemption
  lands and the row shows its done state on return.
- The restore pick on a real phone with a real backup
  file from the 0.36.97 release, once the finisher
  wiring above lands.
