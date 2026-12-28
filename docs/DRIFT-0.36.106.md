# DRIFT 0.36.106: U25 installer session checks

## What the ledger row asked

U25: whether ours performs minSdk, ABI, or signer checks
inside the PackageInstaller session path beyond
Updater.install re-running verifyUpdateFile. The row was a
KNOWN GAP: the session path performed none of the three,
and the only signer check stood inside verifyUpdateFile.

## Original study

The study clone (source/androidharness) carries no
PackageInstaller session path in its app sources: a grep
for PackageInstaller, minSdkVersion, and SUPPORTED_ABIS
over app/src Kotlin sources returned no hits. There was no
original session gate to copy one for one. The checks are
therefore built on our own existing session road, in the
shape our update path already uses: a small policy module
beside Updater (the UpdateInstallPolicy precedent), named
settings in core/01-config mirrored in the Java module,
plain-words refusals on the pop-up and the diagnostics
channel.

## What shipped

- New module app-android/src/net/itak/phoneagent/
  InstallerSessionChecks.java, one job: the three session
  checks. Its decision helpers (minSdkProblem, abiProblem,
  abiOfEntry, signerMismatch) are pure and take plain
  values, so they can be exercised without a device; the
  Android glue (check) reads the candidate through the
  package manager, lists its zip entries for ABI names,
  and compares signing certificates.
- Updater.installViaSystem now calls
  InstallerSessionChecks.check before the unknown-sources
  gate and before any session is created. A failure is
  terminal for that leg: the reason goes to the
  diagnostics channel as "install refused by the session
  checks", the persisted update record moves to REFUSED
  carrying the same words, the live state follows, and
  the refused pop-up shows "The update was refused:
  <reason> Nothing was installed." No session is created
  and nothing falls through to another route. A pass logs
  one diagnostics line.
- The three checks:
  1. minSdk: the candidate's minSdkVersion must not be
     newer than the device Android version level; an
     unread minimum (0) refuses, because an unread value
     is not a check that passed.
  2. ABI: the candidate's lib/<abi>/ folders must share
     at least one name with the device supported ABI
     list; a candidate with no native libraries passes.
  3. Signer: one of the candidate's signing certificates
     must equal one of this app's own, read at runtime
     from the package manager. The certificate list reader
     is Updater.signerCerts, now static, shared by
     verifyUpdateFile and the session check: one reader,
     no second copy.
- Named settings in core/01-config:
  update_session_checks_enabled (bool, default true, the
  opt-out switch for the session checks) and
  update_session_abi_lib_prefix (string, default "lib/"),
  mirrored as InstallerSessionChecks.ENABLED and
  ABI_LIB_PREFIX, with default-value tests in settings.rs.

## Deliberate differences and honest gaps

- The privileged Root and Shizuku legs dispatch through
  pm install, not a PackageInstaller session, so the new
  checks stand on the system session road only. Those
  legs still pass through Updater.install, which re-runs
  verifyUpdateFile (length, fingerprint, package name,
  signer) before any method is consulted, and the
  privileged policy keeps its own size cap. Widening the
  session checks to the privileged legs is not part of
  U25, whose words name the PackageInstaller session path.
- The session signer check and the verifyUpdateFile
  signer check now both run on the system road. That is
  the row's exact ask (a signer check inside the session
  path beyond the one in verifyUpdateFile), not
  duplication of logic: both call the one shared
  certificate reader and the same comparison shape.

## Proof

- Gates of record: server run (see the landing note for
  counts).
- Pure helpers: a throwaway JVM harness (not shipped)
  exercised the decision helpers directly against the
  gate-compiled classes: minSdk below, equal, above, and
  unread; ABI none, matching, and wrong-only; entry name
  extraction; signer match, mismatch, and empty
  own-certificate list. Result: HARNESS PASS, 14 of 14
  checks, with the refusal strings read back in plain
  words.
- PHONE-PROOF for the on-device refusal: the session
  refusal only fires inside a live update install, which
  needs a feed pointing at a bad candidate. Exact end
  test for David's phone:
  1. Publish a test feed whose APK is signed with the
     release key but built with minSdk 35, install it
     from the app's update prompt, and confirm the
     refused pop-up says the update needs Android
     version level 35 and nothing installs.
  2. Repeat with an APK carrying only x86_64 native
     libraries and confirm the pop-up names the ABI
     mismatch in plain words.
  3. Repeat with an APK signed by a different key and
     confirm the pop-up says the file is signed with a
     different key.
  4. Confirm a normal feed update still reaches the
     system installer prompt (the pass path).

## Ledger

U25 flips to CLOSED (0.36.106). Open count on this
branch: 54 (55 on the base, U25 closed).
