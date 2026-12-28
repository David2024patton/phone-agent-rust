# DRIFT 0.36.5: standing parts ride what they charge, the updater checks what it downloads

David's picks from the 2026-12-22 drift sweep
(docs/DRIFT-SWEEP-2026-12-22.md): PLACEHOLDER #1 and
NEW GAP #34, the sweep's two live defects. Both are
closed in this build. Nothing else changes.

## Defect 1: charged for standing parts that never rode (PLACEHOLDER #1)

The 0.36.2 repair put identity and environment into
the session assembly as content the session itself
staples into the lead system message, so the charge
and the send could not drift apart. Skills index,
memory recall, and playbook never got the same
shape. The shell's AgentRunner handed the session
an empty skills index string and token counts of
zero for memory recall and perception, while the
JNI prep functions slipped the recall and playbook
text into the message list through a side door the
assembly never saw. The assembly therefore charged
for recall and playbook against text it did not
hold: a shed decision could cut the charge on
paper while the full text rode anyway, the skills
index rode empty, and perception's zero was a
number the shell typed, not a fact of the run.

The fix gives the assembly the content, in the
0.36.2 shape:

- BeginInput no longer carries memory_recall_tokens,
  playbook_tokens, or perception_tokens. It carries
  the content itself: memory_recall and playbook as
  text, with memory_ids and playbook_names kept.
  The assembly derives each part's offer from its
  content with estimate_tokens, so the charge is
  computed from the same text that will ride.
- apply_shed now cuts content, not just numbers:
  recall and playbook are cut to the assembly's
  loaded budget at line boundaries, and a budget of
  zero drops the part whole, ids and names with it.
  The session log says plainly when a part is shed.
- The lead system message is assembled by the
  session from the five parts in order: identity,
  environment, skills index, memory recall,
  playbook. The trail line names everything that
  rode. The JNI prep functions hand their content
  to the session instead of inserting blocks into
  the messages; their fail-open paths are unchanged.
- Perception charges zero at begin by construction:
  there is no perception content at begin. It enters
  a run only later, as tool results, when the run
  actually looks.

What each standing part does on a Code run now:

- Skills index: real text from core prep, charged
  from its content, rides in the lead.
- Memory recall: real text from core prep, charged
  from its content, shed applied to the content
  before it rides.
- Playbook: same shape as recall.
- Perception: zero at begin by construction; rides
  per look as tool results or not at all.
- Identity and environment: unchanged from 0.36.2.

The session tests now pin the rule for every
standing part, not only these three: a part that is
charged must ride, a part that does not ride must
charge zero. Five new tests: the wire parses the
content fields; recall and playbook ride charged in
the lead; empty parts charge zero and ride nowhere;
a shed to zero does not ride and its ids come back
empty; a partial shed rides cut at a line boundary
(an 82 token recall shed to a 30 token budget rides
its first two lines only).

## Defect 2: the updater verified size and shape only (NEW GAP #34)

Updater.verifyUpdateFile checked the downloaded
file's byte count and that it parsed as a package.
A file of the right size and shape from anywhere
would have been offered. The original checks two
more things; both are added:

- SHA-256 fingerprint. version.json gains a sha256
  field, computed by release.sh from this release
  on. update_info passes it through. The updater
  fails closed before any download when the feed's
  fingerprint is missing or empty, stashes the
  expected value before downloading, and
  verifyUpdateFile compares a streaming SHA-256 of
  the downloaded file against it. install()
  re-verifies with the stashed value, so a file
  swapped after the check is still caught.
- Signing certificate. verifyUpdateFile reads the
  downloaded APK's signer through PackageManager
  and compares it against the running app's own
  signer, also read at runtime. Nothing is
  hard-coded: a candidate passes when any of its
  certificate bytes, current or signing history,
  equals any of the running app's signer or history
  certificate bytes.

Either check failing refuses the update: the file
is not offered for install, the updates folder is
left empty, and the refusal shows as a popup (title
"Update refused") in plain words naming what
failed, per house law. The old size and package
checks and the 0.32.0 part binding are unchanged.
The new feed field is additive: the parser reads
fields by name and ignores ones it does not know,
so the old app reads the new version.json as
before. The live old-app drive against the real
feed runs as part of the publish proof below.

## Gates

1063 workspace tests passed, 0 failed (1056 at
0.36.4, plus 5 for Defect 1 and 2 for the feed
fingerprint pass-through). Fmt clean; clippy clean
apart from the pre-existing per-crate manifest lint
notes. Readelf sweep clean: six libraries (libggml
base, libggml cpu, libggml, libllama, libmtmd,
libphoneagent), NEEDED entries only siblings plus
libc, libm, libdl. Signer SHA-256 175b1863,
unchanged. No-secret grep over the diff clean (the
one digest literal in the tree is a fake fixture in
the update_info test). No em dashes in new prose.
APK 103,958,506 bytes, 899,094 under the
104,857,600 limit. versionCode 49, versionName
0.36.5.

## Proof (emulator, captures 253 to 258)

- 253, Drive A (Defect 1, the wire is the proof): a
  Code run against the stub door with a memory
  seeded through the Memory screen ("The proof
  passphrase for the workshop is silver anvil.").
  The stub's full-body log shows exactly one system
  message, the lead, carrying the real skills index
  (10 of 10 skills listed) and the recall text; the
  passphrase occurs exactly once in the whole
  request body. The session trail line reads:
  "standing context rides as the lead system
  message: identity, environment, skills index,
  memory recall (about 717 tokens)". The full lead
  text is saved beside the capture
  (253-driveA-system-message.txt).
- 254, Drive C (wrong fingerprint): a doctored feed
  whose version.json names the digest of a
  different file than the APK it points at. The app
  downloaded all 103,958,506 bytes, then refused
  with the popup: "The update was refused: the
  file's fingerprint (SHA-256) does not match the
  update feed, so it may not be the file the feed
  published Nothing was installed." The updates
  folder was verified empty afterwards.
- 255, Drive D (wrong signer): the same 0.36.5
  content re-signed with the retired day-one key,
  its feed fingerprint correct for that file, so
  only the signer check could fire. It did: "The
  update was refused: the file is signed with a
  different key than this app, so it is not an
  update from the same maker Nothing was installed."
  The updates folder was verified empty afterwards.
- 256 to 258, Drive B (clean offer, real feed,
  run after publishing): 0.36.4 installed fresh,
  default feed untouched. The old app read the new
  version.json, sha256 field and all, and offered
  0.36.5 cleanly ("Update available / Version
  0.36.5 is ready." with the release notes, capture
  256): the additive field does not break the old
  app, proven live and not just by construction.
  Update now downloaded all 103,958,506 bytes; the
  diag log reads "update download: complete at
  103958506 of 103958506 bytes" and "update ready:
  0.36.5", the downloaded file's on-device SHA-256
  matched the feed's published value, and the
  system installer (captures 257 and 258) completed
  the update. Final installed version: versionCode
  49, versionName 0.36.5, and a relaunch offered
  nothing, correctly current.

## Honest gaps

- Drive A's stub door: the brief's 10.0.2.2 plain
  http address is refused by the app's own URL rule
  (plain http is allowed only for loopback or the
  tailnet range, core/16-cloud-brain urlrule). The
  drive used localhost with adb reverse instead;
  the wire evidence is the same full-body log.
- No playbook was installed on the emulator, so the
  wire proof covers skills index and recall.
  Playbook rides the same content path and is
  covered by the session tests, but no capture
  shows a playbook on the wire.
- The signer helper accepts a candidate whose
  signing history matches the running app's history,
  which is Android's own key rotation model. A
  candidate signed only with a rotated-out history
  certificate would pass; that is the platform's
  rule, recorded here rather than tightened
  silently.
- The shed cuts at line boundaries, so riding
  content can land under its loaded budget by up to
  one line. The charge follows the cut content, so
  the books still balance; the slack is recorded.
- All proof is emulator-side. David's phone is the
  closing proof, as with every release.
- Seen on the real surface during Drive B, outside
  this release's scope and not investigated:
  onboarding completion did not survive a process
  death on the emulator (the app returned to the
  Welcome screen after a force-stop, and again
  after the update install). Recorded here so it
  is not lost; it is not a 0.36.5 change.

## Sweep dispositions

- PLACEHOLDER #1: closed.
- NEW GAP #34: closed.
