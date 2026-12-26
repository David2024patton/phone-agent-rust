# DRIFT 0.36.37: NG35 slice A, the install-method setting,
AUTO and SYSTEM dispatch, and the slice B privileged code
path with its PHONE-PROOF remainder

## What was ordered

Parity ledger NG35: the original can install silently via
Root or Shizuku with a method setting; ours always ended in
the user Install tap. The prep note for Gap 35 splits the
item in two. Slice A (the four-value install-method setting,
AUTO and SYSTEM behavior, the original's exact error
strings) is buildable now and must be complete and proven.
Slice B (the Root and Shizuku rungs) is the privilege
subsystem: build the full code path as far as code allows,
and mark what a stock emulator cannot prove PHONE-PROOF.

The ledger row closes only for slice A. The row stays OPEN
with the PHONE-PROOF remainder recorded, and the ledger
count line does NOT change for this release.

## What was built

### The setting (slice A)

- `UpdateInstallMethod.java` (new): the four values AUTO,
  ROOT, SHIZUKU, SYSTEM in the original's declaration
  order, labels "Automatic", "Root", "Shizuku",
  "Android installer", persisted exactly where the
  original persists it: SharedPreferences file
  "update-installation", key "method", default AUTO, an
  unparseable stored value falling back to AUTO. The
  setter refuses while a download or install is in flight
  (Updater.isUpdateInFlight), the way the original's
  setInstallMethod is a no-op during Downloading or
  Installing. Every refusal and set writes a diagnostics
  line; a set also fires the update_install_method_set
  pulse to our own collector (Beacon,
  https://pulse.itak.live/pulse).
- Core named settings (core/01-config settings.rs):
  update_install_method (default "AUTO"),
  update_privileged_install_timeout_ms (120000),
  update_privileged_install_max_output_chars (4000),
  update_install_max_apk_bytes (536870912), each with a
  default test pinning the value the Java side mirrors.
  The Java store follows the original's own store rather
  than the core JSON, for parity with the original's
  "update-installation"/"method" file; that choice is
  recorded here, not silent.
- Settings dropdown: a row under the Updates row in Help
  & about, headed "Installation method", subtitle showing
  the current label. Tapping opens a sheet with the four
  labels in order, the current pick marked, and the
  original's hint verbatim underneath: "Automatic uses
  enabled, already-authorized device access. If
  unavailable, it opens Android installer. A dispatched
  install is never automatically retried." While a
  download or install is in flight the rows render
  disabled and change nothing.

### The dispatch (slice A behavior, slice B code path)

Updater.install() is unchanged through its last gate: the
SHA-256 plus signer verification runs first, fail closed,
before any method is consulted. After verification:

- SYSTEM runs the system installer leg directly
  (installViaSystem): the existing PackageInstaller
  session commit, now preceded by the unknown-sources
  gate. On API 26+ when canRequestPackageInstalls() is
  false, the leg stops, shows the plain pop-up with the
  original's verbatim "Allow installs from this source to
  continue. Grant it, then tap Update again.", and opens
  the unknown-sources settings for this app.
- ROOT, SHIZUKU, and AUTO dispatch on a background thread
  through PrivilegedInstaller.tryInstall:
  - Explicit ROOT or SHIZUKU with that backend not ready:
    nothing is dispatched, no fallback, and the plain
    pop-up carries the original's verbatim "The selected
    install method is unavailable. Connect it in device
    access settings, or choose Android installer."
  - AUTO with no backend ready: nothing was dispatched,
    so AUTO falls through to the system installer leg,
    the original's fallback shape.
  - A dispatched install that does not confirm is
    terminal: the record goes to failed with the
    original's verbatim "Installation was not confirmed.
    Check the app version before retrying; the install
    was not replayed.", shown in the plain pop-up. No
    fallback, no replay.
  - A confirmed install clears the record and shows
    "Installation complete!" with "Update installed via
    Root." or "Update installed via Shizuku." in the
    plain pop-up (UpdatePrompt.showInstalled). The update
    surface also renders an installing shape ("Installing
    the verified APK. The app may close when Android
    replaces it.") while a privileged dispatch runs.

### The privileged rungs (slice B, code complete)

- `UpdateInstallPolicy.java` (new): the original's
  command and success test, one for one. The command is
  /system/bin/sh -c "/system/bin/cat '<apk path>' |
  /system/bin/pm install -r --user <user> -S <length>",
  with the user computed as Process.myUid() / 100000 at
  the dispatch site. Success is strict: exit 0, not timed
  out, and an output line trimming to exactly "Success".
  The timeout (120,000 ms) and output cap (4,000 chars)
  are the named constants above.
- `PrivilegedInstaller.java` (new): readiness is checked
  without dispatching and without asking for any new
  authorization (only already-authorized, already-ready
  backends, matching the original's installUpdate). AUTO
  tries Shizuku first when ready, then Root when
  available. Before dispatch the verified APK is staged
  as pending-update.apk in an update folder under the
  external files dir, because the shell uid can read that
  path family and cannot read the private files dir the
  download lands in; the staged copy is deleted after a
  confirmed install.
- `ShizukuShim.runPrivileged` (new method on the existing
  shim): runs one command through the shim's existing
  reflective Shizuku.newProcess road, with output capture,
  the caller's timeout, and the output cap. Before this
  release the shim could only send input commands; this
  is the general privileged-process entry the prep note
  said the Shizuku rung would need.
- `RootShell.java` (new): the root road. Availability is
  `su -c id` exiting 0 inside a 10 second probe; a run
  goes through `su -c` with timeout and capped output. A
  device with no root, or a root manager that denies this
  app, reads as unavailable and nothing is dispatched.

No parallel updater was built: all of this extends the
existing shell update path in Updater, and the existing
verification is untouched.

## Gates

- cargo test --workspace: exit 0, 1,385 passed, 0 failed
  (100 suites), run on ubuntu-server in the server build
  tree (identical branch content) because this VM's fresh
  target dir compile did not finish in the lane window;
  the one new core test pins the four install settings'
  defaults.
- cargo clippy --workspace --all-targets: exit 0 (one
  pre-existing dead-code warning in pa-inference, not this
  lane's code).
- cargo fmt --check: exit 0, clean, both on this VM and on
  the server.
- javac full tree: exit 0, 371 classes, 0 errors (aapt2
  generated R, the four Shizuku jars on the classpath).
- Server release build: APK 139,929,859 bytes,
  versionCode 81, versionName 0.36.37, sha256
  8a53a19cff2c1e77740ea7bc8ea603ffff59da2fb0e0f5d0bb3c1bad241e0200,
  signer SHA-256 175b1863... (the permanent key). All
  eight .so files present, including libllama-common.so
  and libpa_chat_templates.so. First server build used the
  0.36.27 lane script, which predates the R3b library
  copies, and produced an APK missing those two libraries
  (the app died at launch with UnsatisfiedLinkError);
  rebuilt with the 0.36.27 merged script and reverified.
  The branch's own app-android/build.sh was never wrong.

## Proof

Emulator harness37 on ubuntu-server (own AVD clone at
/mnt/alphaflux-data/lulu/emu37, port 5610), running the
server-built branch APK: dumpsys verified versionCode 81,
versionName 0.36.37 before the drives. The update drives
ran against a local test feed on the server
(http://10.0.2.2:8937/version.json, pointed to by a
settings.json feed_url override in the app files dir)
serving a proof APK of the same tree at versionCode 82,
same signer, sha256
a23fe927f354a10d9ea0a41fec523f16b39fda88d3fbc7c8c41ba3453437c344.
Between drives the app was reset to 81 with adb install
-r -d. Captures in app-captures/ng35-*.

- The setting: Settings shows the "Installation method"
  row under Updates with subtitle "Automatic"
  (ng35-settings-row). The sheet shows the header and the
  four values in order, Automatic marked current, with
  the hint verbatim underneath (ng35-method-sheet).
  Picking a value persists to shared_prefs/
  update-installation.xml under key "method" (verified
  on disk for SYSTEM, AUTO, ROOT, SHIZUKU).
- SYSTEM drive: method set to Android installer. The
  first install attempt hit the unknown-sources gate
  (below); after granting the app op, the ready card's
  Install handed the APK to the system installer, the
  confirmation "Do you want to update this app?"
  appeared (ng35-system-installer-confirm), and tapping
  Update took the app from versionCode 81 to 82 by
  dumpsys. End to end.
- AUTO drive: method set to Automatic. Diag log:
  "install: method AUTO", then "update install: no
  privileged route is ready for method AUTO", then the
  fall-through opened the identical system installer
  confirmation with no error shown
  (ng35-auto-fallthrough-confirm). Tapping Update took
  the app from 81 to 82. End to end.
- Unknown-sources gate: with the install permission not
  granted, a SYSTEM install stopped before any session
  commit, the plain pop-up showed "Allow installs from
  this source to continue. Grant it, then tap Update
  again." verbatim (ng35-need-install-permission), and
  the unknown-sources settings page for this app opened
  (ng35-unknown-sources-settings).
- ROOT refusal (slice B emulator half): method set to
  Root, update ran, diag "install: method ROOT" and "no
  privileged route is ready for method ROOT", and the
  plain pop-up showed "The selected install method is
  unavailable. Connect it in device access settings, or
  choose Android installer." verbatim
  (ng35-root-unavailable). No system installer appeared;
  versionCode stayed 81. One cosmetic leftover: the
  installing shape card stays open behind the refusal
  pop-up until its Later is tapped; the pop-up itself is
  in front and correct.
- SHIZUKU refusal (slice B emulator half): method set to
  Shizuku, ready card Install tapped, diag "install:
  method SHIZUKU" and "no privileged route is ready for
  method SHIZUKU", same verbatim pop-up
  (ng35-shizuku-unavailable), no system installer,
  versionCode stayed 81.

## What remains PHONE-PROOF

The silent success half of slice B cannot be proven on a
stock emulator: it has no authorized Shizuku server in the
original's sense and no root service backend, and adb root
is not the original's Root rung. The emulator-provable
half (each unavailable-method path answering with the
original's exact error string, and AUTO and SYSTEM
completing a real feed update install end to end) is
proven above.

David's end-of-campaign phone test must check exactly
this: on his phone, install Shizuku and pair it so this
app holds Shizuku permission, set Installation method to
Shizuku, run an update, and confirm the update installs
with no Install tap (the app closes and reopens on the
new build, and "Installation complete!" / "Update
installed via Shizuku." shows). The Root rung carries the
same remainder on a rooted device or with a root grant:
set the method to Root, run an update, confirm no Install
tap and the via Root wording.

## Ledger

NG35 rewritten: slice A shipped in 0.36.37, the row stays
OPEN on the slice B PHONE-PROOF remainder above, and the
count line does not change for this release.
