# STATUS

2026-12-27 (0.36.62 shipped):
No bare generation failure
marker (David's Item 3): every
generation failure words its
actual cause in plain words in
the thread, and the same cause
goes out on the diag channel,
landed through PR #52 on the
stored credential route: PASS
verdict (comment 8134137432 on
PR #52), marked ready, squash
merge 6a4fe98. Final head
54f65ef: the finisher-prep head
27e4cb6 rebased onto 541fed1
(landed 0.36.61 plus its STATUS
commit). Conflicts: ChatEngine
two hunks by union (the
empty-reply failure check ahead
of the base ServedStamp capture;
the step-start reset clearing
both the stamp line and the
failure message), VERSION by
rule, and the CHANGELOG union
(0.36.62 entry at build 106, 97
entries, base 96 plus one, no
duplicates). Records by rule:
versionCode 106 (last published
105 plus one); the parity ledger
is byte-identical to the landed
base and reads 54 OPEN; this
release flips no ledger row.
Seams verified: FailureText at
all eight failure seams; the
marker grep shows no code path
that can emit the bare marker;
the same cause reaches diag
through FailureText.diagLine.
Gates rerun in full on the exact
merging tree (gate-0.36.62-
landing, server): cargo test
1,850 passed, 0 failed; clippy
exit 0; fmt exit 0; javac exit 0
with 458 classes; FailureTextTest
16 passed. Wall clock 154
seconds. Published from the
merged tree: APK 142,936,400
bytes under the 146,800,640 cap,
versionCode 106 by badging,
signer SHA-256 175b1863...
unchanged, readelf sweep clean
on all 8 libraries, strings
sweep zero hits for
AndroidHarness and Sanuu7. APK
SHA-256 5b928c90484242fa1f9cbaa
c0b9f59359b01eb1c2d0783a5ea7a62
dfc03073d3. Feed read-back over
HTTPS matched on versionCode,
byte count, and SHA-256 for
version.json and the full APK
(the publish script's read-back,
plus an independent version.json
read); feed is LIVE at
versionCode 106. Item 3: a failed
generation puts the actual cause
in the thread in plain words and
emits the same cause on diag; no
bare failure marker may reach
the user. The emulator proof
(harness62, captures 62-*) is in
the landing note; David's phone
end test (force a failure and
see the plain-words cause) remains
the last open half of
DRIFT-0.36.62.

2026-12-27 (0.36.61 shipped):
Reply attribution truthfulness
(David's Item 2): the per-reply
model stamp binds to the
producing model, landed through
PR #54 on the stored credential
route: PASS verdict (comment
8133638174 on PR #54), marked
ready, squash merge ceb7009.
Final head 0d66479: the
finisher-prep head cf676b9
rebased onto ad337ca (landed
0.36.60 plus its STATUS commit).
Conflicts mechanical only:
VERSION by rule and the
CHANGELOG union (0.36.61 entry
at build 105, 96 entries, base
95 plus one, no duplicates).
Records by rule: versionCode
105 (last published 104 plus
one); the parity ledger is
byte-identical to the landed
base and reads 54 OPEN; this
release flips no ledger row.
Seams verified: ServedStamp is
captured at production time,
stored per message on
Msg.modelLine, and round-trips
through ChatStore and the
app-core thread store; pre-stamp
messages render no model line;
settings.rs 502 pub fields,
zero duplicates. Gates rerun in
full on the exact merging tree
(gate-0.36.61-landing, server):
cargo test 1,849 passed, 0
failed; clippy exit 0; fmt exit
0; javac exit 0 with 457
classes; ServedStamp seam test
11 of 11 PASS. Wall clock 270
seconds. Published from the
merged tree: APK 142,932,304
bytes under the 146,800,640 cap,
versionCode 105 by badging,
signer SHA-256 175b1863...
unchanged, readelf sweep clean
on all 8 libraries, strings
sweep zero hits for
AndroidHarness and Sanuu7. APK
SHA-256 8b38e94c70193add0b689be
49807ef797025b9ea111fc1b3fa9149
e3dddda995. Feed read-back over
HTTPS matched on versionCode,
byte count, and SHA-256 for
version.json and the full APK
(the publish script's read-back,
plus an independent version.json
read); feed is LIVE at
versionCode 105. Item 2: a reply
produced by the API model is
never stamped with a local or
lightweight label; the stamp
names the model that actually
generated the reply. The
emulator proof (harness61) is in
the landing note; David's phone
end test (API replies read
AlphaSi, a local reply names
the real local model) remains
the last open half of
DRIFT-0.36.61.

2026-12-27 (0.36.60 shipped):
Alpha83's own privilege bridge,
part 2 (the in-app start flow
with launch auto-start), landed
through PR #53 on the stored
credential route: PASS verdict
(comment 8132758468 on PR #53),
marked ready, squash merge
cd38292. Final head 1411896:
the finisher-prep head 8191241
restacked onto a82c7ea (landed
0.36.59 plus its STATUS commit)
with the two landing joins
applied (one starter builder in
flow/starter.rs, PrivilegeProbe
reading Alpha83PrivilegeAutoStart
.checkJson). Records by rule:
versionCode 104 (last published
103 plus one); the parity ledger
reads 54 OPEN, NG35 CLOSED by
this release, U15 rewritten to
its PHONE-PROOF steps. Gates ran
on the exact restacked tree
(gate-0.36.60-landing, server):
cargo test 1,848 passed, 0
failed; clippy exit 0; fmt exit
0; javac exit 0 with 456 classes.
Published from the merged tree:
APK 142,932,304 bytes under the
146,800,640 cap, versionCode 104
by badging, signer SHA-256
175b1863... unchanged, readelf
sweep clean on all 8 libraries,
strings sweep zero hits for
AndroidHarness and Sanuu7. APK
SHA-256 b2334ef6d08dd87728539aa1
26ac22772f1077f210560de23deadb80
49a850c4. Feed read-back over
HTTPS matched on versionCode,
byte count, and SHA-256 for
version.json and the full APK,
twice (the publish script's own
read-back and an independent
read-back by the recovery lane);
feed is LIVE at versionCode 104.
Landing incident recorded plain
in the landing note: the landing
finisher errored on an inference
timeout after the merge and the
server build, before the
publish; a recovery finisher
verified every step fresh, found
merge, gates, verdict, and build
already done, and completed the
publish, read-back, STATUS
records, and build tree cleanup
in the same cycle. Item 1
(David, 2026-12-26): the
privilege server auto-starts
when Alpha83 starts, with the
tiny verify check; on failure a
popup gives the reason and one
manual-start button, and a pass
shows no prompt. The emulator
failure half is proven; the
server-up half and the pairing
handshake stay PHONE-PROOF
under U15 on David's phone.

2026-12-27 (0.36.59 shipped):
Alpha83's own privilege bridge,
part 1 (the server), landed
through PR #51 on the stored
credential route: PASS verdict
(comment 8131311611 on PR #51),
marked ready through the GraphQL
markPullRequestReadyForReview
mutation, squash merge f5864fd
through the GraphQL
mergePullRequest mutation. Final
head 36929ac: the finisher-prep
head dbdf785 replayed onto
4c95846 (the landed 0.36.57 plus
its STATUS commit); conflicts
were mechanical unions only
(Cargo.toml and Cargo.lock with
both the pro-creation and
privilege-bridge entries kept,
VERSION by rule, CHANGELOG union
with the 0.36.59 entry at build
103, settings.rs auto-merged with
one copy of each privilege
field). Records by rule:
versionCode 103 (last published
102 plus one); the parity ledger
is untouched, open count stays
55, and NG35 flips CLOSED at
0.36.60. Carry decision: carries
AND reruns; every privilege code
file is byte-identical to the
finisher-prep green tree dbdf785,
and the full gate suite still ran
on the exact rebased tree in the
warm finisher tree (gate-env.sh:
sccache, GATE_MAX_CONCURRENT=4,
CARGO_BUILD_JOBS=3): cargo test
1,816 passed, 0 failed, 124
suites; clippy exit 0; fmt exit
0; javac exit 0 with 430 classes.
Gate wall-clock 820 seconds (13
minutes 40 seconds), the
speed-up package measurement
case, against the pre-package
norm of roughly 13 to 28 minutes
queued-plus-running. Published
from the merged tree: APK
142,862,672 bytes under the
146,800,640 cap, versionCode 103
by badging, signer SHA-256
175b1863... unchanged, readelf
sweep clean on all 8 libraries,
strings sweep zero hits for
AndroidHarness and Sanuu7. APK
SHA-256 b9195b9092284d50381ffdd9
7d005785f857892630dcd150f3296f21
9ffbd096. Feed read-back over
HTTPS matched on versionCode,
byte count, and SHA-256 for
version.json and the full APK,
twice (the publish script's own
read-back and an independent
server-side read-back into
readback-0.36.59); feed is LIVE
at versionCode 103. Landing
incident recorded plain in the
landing note: the original
landing lane died in a runtime
restart drain after the merge,
with the server build launched
and still running; a pickup lane
verified the state from the
record, let the build finish,
and completed the publish, the
read-back, and these records.
Gaps carried, not hidden
(DRIFT-0.36.59): the
shell-identity raise from the
persisted pairing, the in-app
pairing and start flow, and the
notify-with-button failure
surface are 0.36.60, where NG35
flips CLOSED. David tests
everything at the end.

2026-12-27 (0.36.57 shipped):
Phase 22 addendum two's third
item and addendum three, the Pro
creation skill, landed through
PR #38 on the stored credential
route: PASS verdict with receipts
(comment 8130207823 on PR #38),
marked ready through the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge b26959c through the GraphQL
mergePullRequest mutation. Final
head 17b2b1b, force-pushed with
lease pinned to 8727066,
ls-remote verified equal. The
branch was rebased onto the
landed 0.36.56 base by replaying
only this release's commits;
conflicts were mechanical unions
only (VERSION by rule, CHANGELOG
with all entries kept and the
0.36.57 entry at build 102,
settings.rs dedup of the stub
pro_creation_mode field, manifest
and PalsActivity additive unions).
Records by rule: versionCode 102
(last published 101 plus one); the
parity ledger is untouched, open
count stays 55. Gates on the
rebased tree (server gate slot
gate-0.36.57 run4, tree
hash-verified, 1,189 tracked
files): cargo test 1,801 passed,
0 failed, 122 suites; clippy exit
0; fmt exit 0; javac exit 0 with
416 classes; Cargo.lock hash
unchanged across the run.
Published from the merged tree:
APK 142,735,696 bytes under the
146,800,640 cap, versionCode 102
by badging, signer SHA-256
175b1863... unchanged, readelf
sweep clean on all 8 libraries,
strings sweep zero hits for
AndroidHarness and Sanuu7 across
the libraries, the dex, and the
full unpacked APK. APK SHA-256
2c6c514a35c498170fdd6c1554162ac7
b084aa4cdc0f28edebd4c10d5014b3a8.
Feed read-back over HTTPS matched
on versionCode, byte count, and
SHA-256 for version.json and the
full APK; feed is LIVE at
versionCode 102. Publish incident
recorded plain in the landing
note: the first attempt lost its
scp when ubuntu-server rebooted
mid-upload (feed untouched), the
second attempt's own read-back
curl failed on a local
streamed-write quirk, and the
deciding read-back was then done
directly over HTTPS to /tmp and
matched exactly. Gaps carried,
not hidden (DRIFT-0.36.57): auto
mode and David's word proven by
core tests, not an emulator
drive; the pro_create run-time
drive against a stub door was
not driven; David tests
everything at the end. This
STATUS commit was written by the
0.36.59 landing lane because the
0.36.57 finisher's own STATUS
commit had not landed when the
0.36.59 landing started; the feed
facts above were re-verified by
that lane's own HTTPS read before
writing.

2026-12-27 (0.36.56 shipped):
Phase 22 addendum two, part 1,
the master Pro list and crew
pull-ins, landed through PR #43
on the stored credential route:
PASS verdict with receipts
(comment 8128452227 on PR #43),
marked ready through the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge 346cc5d through gh-pr.py.
No replacement PR was needed.
The branch was rebased onto
85d7b57 (0.36.55 finisher
records) by replaying only this
release's commits; conflicts
were mechanical unions only
(VERSION by rule, the lib.rs
module doc, CHANGELOG with all
entries kept and the 0.36.56
entry at build 101). Records by
rule: versionCode 101 (last
published 100 plus one); the
parity ledger is untouched, open
count stays 55. The landing join
is in: app-core crew_link
implements the crew seam traits
over the landed crews core (crew
records on the real crew store
with pull_in join records,
pull-in events as note messages
in the real crew thread,
ChatStore round-tripping the
event fields, the settled
speaker passed through
resolve_addressee), and
JsonCrewStore retired. Gates on
the rebased tree (server,
1,170 files hash-verified):
cargo test 1,787 passed, 0
failed; clippy exit 0; fmt exit
0; javac exit 0 with 413
classes. Published from the
merged tree: APK 142,629,200
bytes under the 146,800,640 cap,
versionCode 101 by badging,
signer SHA-256 175b1863...
unchanged, readelf sweep clean
on all 8 libraries, strings
sweep zero hits for
AndroidHarness and Sanuu7. APK
SHA-256
49b7fe2a9d0984d0fa4672963202
cbba9aa520f32ed28fbd74816a611333e351.
Feed read-back over HTTPS
matched on versionCode, byte
count, and SHA-256 for
version.json and the full APK.
Gap carried, not hidden
(DRIFT-0.36.56): the pull-in
drive through taps is
PHONE-PROOF, because no shell
surface calls the pull-in face
yet; the seam-level flow is
proven end to end in the gate
run over the real stores.

2026-12-27 (0.36.55 shipped):
Phase 22 crews core landed
through PR #47 on the stored
credential route: PASS verdict
with receipts (comment 8126067565
on PR #47), marked ready through
the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge e3f8627 through gh-pr.py.
No replacement PR was needed.
The branch was rebased onto
c81938e (0.36.54 STATUS).
Conflicts were all mechanical
unions: CHANGELOG.md (all entries
kept, the 0.36.55 entry at build
100 on top), Cargo.toml (union:
core/29-crews added beside
core/29-standing-jobs and
core/29-drafts), app-android/VERSION
(rule: 0.36.55, versionCode 100,
last published 99), and
core/01-config settings.rs
(standing jobs, drafts, and crews
settings side by side). Cargo.lock
auto-merged and parses clean at
403 packages. The parity ledger
is untouched; open count stays 55.
Join checks at this landing, all
pass: core/14-memory carries the
base's project scope
(migrate_project_scope,
select_recall_project) and this
branch's speaker scope
(migrate_speaker, speaker_pro_id,
select_recall_filtered) side by
side; the Assistant home keeps
the brief card, standing jobs,
and Drafts row undisturbed, with
brief_jni, jobs_jni, drafts_jni,
and crews_jni all registered; the
pre-gate memory test helper fix
(speaker_pro_id solo default)
survives. Gates on the rebased
tree (server, tree byte-identical
to the worktree, aggregate sha256
over 1115 tracked files
3a094e83...): cargo test 1,763
passed, 0 failed; clippy exit 0;
fmt exit 0; javac exit 0 with 409
classes. Published from the
merged tree: server release build
in a fresh private target dir on
/mnt/alphaflux-data, APK
142,559,568 bytes under the
146,800,640 cap, versionCode 100
by badging, signer SHA-256
175b1863... unchanged, readelf
sweep clean on all 8 libraries
(NEEDED siblings plus libm, libdl,
libc only), strings sweep zero
hits for AndroidHarness and
Sanuu7. APK SHA-256
6150b6235921298cd31348e4bae319fb
385655281b5c136a9087517b948fecb7.
Feed read-back over HTTPS matched
on versionCode, byte count, and
SHA-256 for version.json and the
full APK. Gaps carried, not
hidden (DRIFT-0.36.55):
ChatRunner's plain recall is
still unscoped in crew turns
(filtered recall is core-proven);
the shell skills prepare path is
not yet filtered per speaking
Pro.

2026-12-27 (0.36.54 shipped):
Phase 21 step 4, drafts held for
a tap, landed through PR #37 on
the stored credential route:
judge verdict PASS with receipts
(comment 8123733766 on PR #37),
marked ready through the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge 962078f through gh-pr.py.
No replacement PR was needed.
The branch was rebased onto
0749d84 (0.36.53 STATUS).
Conflicts were all mechanical:
Cargo.toml and app-core/Cargo.toml
(union: every base crate stays,
core/29-drafts and pa-drafts added
beside core/29-standing-jobs),
app-android/VERSION (rule: 0.36.54,
versionCode 99, last published 98),
Cargo.lock (auto-merged union,
parses clean at 402 packages), and
CHANGELOG.md (all entries kept,
the 0.36.54 entry at build 99 on
top). The parity ledger is
untouched; open count stays 55.
Join checks read in the merged
tree: the Assistant home composes
the 0.36.52 brief card, the
0.36.53 standing jobs surfaces
(due launch on resume, Jobs door),
and the Drafts row together; the
brief seam through jobs_jni
StoreSchedule is byte-identical
to the base; core/12-approvals is
byte-identical between the branch
point and the new base, and the
drafts execute door was
re-verified to run its decide at
the same rung under the same
BLOCKED floor. Gates on the
rebased tree (server, synced tree
sha256 verified): cargo test
1,735 passed, 0 failed, 116
suites; clippy exit 0; fmt exit 0;
javac exit 0 with 398 classes.
Published from the merged tree:
APK 142,395,728 bytes, sha256
6de770a23e949ada542976c0b9fffd61
fc395b4aa6b0b116f16d48383e9177ef,
versionCode 99, signer SHA-256
175b186342955d25f3c7ca77066eec9
11ab4bc260a2b5b8438f8bd45ec85cb7d
unchanged, readelf sweep clean on
all 8 native libraries, strings
sweep zero hits for AndroidHarness
and Sanuu7, under the 146,800,640
byte feed cap. HTTPS read-back of
version.json and the full APK
matched on byte count and SHA-256.
The closing proof (the first real
approved draft on David's phone)
stays his phone proof per
DRIFT-0.36.54.

2026-12-27 (0.36.53 shipped):
Phase 21 step 3, standing jobs
and the schedule store, landed
through PR #42 on the stored
credential route: judge verdict
PASS with receipts (comment
8121886403 on PR #42), marked
ready through the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge f7ef1b3 through gh-pr.py,
branch release/0.36.53 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto 3fa9d74 (0.36.52 STATUS).
Conflicts were Cargo.toml,
app-core/Cargo.toml,
app-android/VERSION, and
HomeActivity.java, each resolved
by combining both sides' intent:
the workspace and app-core member
lists keep every base crate and
add core/29-standing-jobs
(pa-standing-jobs); HomeActivity
onResume keeps the base's
foreground update check and gains
the standing jobs due launch
after it, and the base's onPause
override stays. Auto-merges and
watched seams inspected by hand:
the brief interface join in
app-core is live at this landing
(brief_jni assembles through
jobs_jni StoreSchedule, a
store-backed pa-brief
StandingJobs source, whenever the
jobs store loads, with the
playbook-only PlaybookSchedule
source kept as the fallback
before setup; the brief's
interface shape is unchanged, and
three seam tests in app-core
prove the read); settings.rs
removes no base pub field and
adds only the five standing_jobs
named settings; Cargo.lock parses
clean on the combined tree, the
only addition being
pa-standing-jobs with serde and
serde_json. Records by rule:
VERSION 0.36.53 with versionCode
98 (last published 97); CHANGELOG
keeps all entries with the
0.36.53 entry corrected to build
98; the parity ledger keeps the
base whole, unchanged, because
this release closes no ledger
item, open count stays 55. Gates
on the rebased tree (server,
synced tree tar sha256 verified,
tracked files only, private
CARGO_TARGET_DIR on
/mnt/alphaflux-data,
CARGO_BUILD_JOBS 2, UTF-8 locale,
PA_LLAMA_LIB_DIR set to the lane's
smoke-libs-53): cargo test
--workspace 1,720 passed, 0
failed (112 suites); clippy
--workspace --all-targets exit 0;
fmt --check exit 0; javac full
tree exit 0 with 396 classes, log
read directly. Gate history: two
early test attempts were killed
by the server's memory exhaustion
under the 20-lane load with no
results produced, and the
overlapped rerun exposed one real
failure, the standing jobs store
test helper sharing one
per-process temp dir across
parallel test threads; the helper
now uses a per-call unique dir,
the fix is folded into the build
commit, and the clean single
rerun is the gate of record.
Published from the server merged
tree (fresh private target dir;
the merged tree verified
byte-identical to the gated tree
by diff): versionCode 98, APK
142,227,792 bytes, sha256
b26baec2..., signer 175b1863
unchanged, readelf clean on all
8 native libraries, strings sweep
zero hits for the old names,
under the 146,800,640 byte feed
cap. Published with release.sh's
exact upload and verification
steps using the verified server
APK (APK first, version.json
last, chmod 644); HTTPS read-back
of version.json and the full APK
matched on bytes and SHA-256.
The recorded gaps stand: a
launched run that cannot start
leaves the job outcome at
"Running" (needs a start-failure
hook in the launch path), and
dictated-words job creation is
David's phone proof, both
recorded in DRIFT-0.36.53, not
blockers.

2026-12-27 (0.36.52 shipped):
Phase 21 step 2, the morning
brief, landed through PR #40 on
the stored credential route:
judge verdict PASS with receipts
(comment 8112857214 on PR #40),
marked ready through the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge 3942c3d through gh-pr.py,
branch release/0.36.52 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto 1f94bd4 (0.36.51 STATUS).
Conflicts were Cargo.toml and
app-core/Cargo.toml only, each
resolved as a union of both
sides' intent: the base's
core/29-github-workspace,
core/29-github-provision,
core/29-tools-settings, and
core/29-workspace-config members
stay, and core/29-brief
(pa-brief) is added beside them.
Auto-merges and watched seams
inspected by hand: the brief
reads the run records and the
waiting approval surface as they
stand on the current base;
RunStore gains only the
read-only allRecords accessor
and the brief never writes a run
record; the brief card is
inserted as the first card in
the Assistant home body, changing
nothing else in HomeActivity.
settings.rs removes no base pub
field and adds only the four
brief named settings. Cargo.lock
parses clean on the combined
tree (400 packages, the base's
399 plus pa-brief). Records by
rule: VERSION 0.36.52 with
versionCode 97 (last published
96); CHANGELOG keeps all entries
with the 0.36.52 entry corrected
to build 97; the parity ledger
keeps the base whole, unchanged,
because this release closes no
ledger item, open count stays
55. Gates on the rebased tree
(server, synced to
/mnt/alphaflux-data and verified
file by file with sha256sum,
1,074 files all OK, private
CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale, PA_LLAMA_LIB_DIR
set to the lane's own smoke-libs
shipped to the server gate area):
cargo test --workspace 1,699
passed, 0 failed (110 suites);
clippy --workspace --all-targets
exit 0; fmt --check exit 0; javac
full tree exit 0 with 394
classes, log read directly.
Published from the server merged
tree (fresh private target dir):
versionCode 97, APK 142,080,336
bytes, sha256 9055a55c..., signer
175b1863 unchanged, readelf clean
on all 8 native libraries,
strings sweep zero hits for the
old names, under the 146,800,640
byte feed cap. Published with
release.sh's exact upload and
verification steps using the
verified server APK; HTTPS
read-back of version.json and
the full APK matched on bytes
and SHA-256. The recorded
remainder stands: the spoken
form of the brief is David's
phone proof, recorded in
DRIFT-0.36.52, not a blocker.

2026-12-26 (0.36.51 shipped): KG31,
project-scoped memory, landed
through PR #33 on the stored
credential route: judge verdict
PASS with receipts (comment
8112130825 on PR #33), marked
ready through the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge 926fade through gh-pr.py,
branch release/0.36.51 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto 379bbb6 (0.36.50 STATUS).
Conflicts were app-android/VERSION
(resolved by the records rule),
Core.java, MemoryActivity.java,
app-core memory_jni.rs,
core/01-config settings.rs, and
core/14-memory README, export,
lib, recall, store, and tools,
each resolved as a union of both
sides' intent. Auto-merges and
watched seams inspected by hand:
the project column rides at the
end of the shared memory row
column list, after the NG24
organisation, NG25 section and
owner, NG26 consolidation, and
NG27 use fields, so every existing
row index is unchanged; the
name-checked project migration
composes with the organisation
and section migrations in the
same open path. The branch's
plain select_recall_scoped name
was already taken by the NG25
scoped recall, so the project
functions are named
select_recall_project and
select_recall_project_hygiene,
plus select_recall_scoped_project_hygiene
where section, project, and
hygiene scopes meet: the inner
selection keeps only the memories
visible in the request's project
context first, then organisation,
section, and hygiene rules apply
inside that visible set. The
memory screen save rides the
hygiene-checked add and then sets
the project on the saved memory,
so NG27 write hygiene is not
bypassed. The KG30
workspace_notes assembly part and
the project-scoped memory recall
stay separate parts, each under
its own cap. settings.rs removes
no base pub field and adds only
the four KG31 named settings.
Cargo.lock parses clean on the
combined tree (399 packages,
unchanged from the base). Records
by rule: VERSION 0.36.51 with
versionCode 96 (last published
95); CHANGELOG keeps all entries
with the 0.36.51 entry corrected
to build 96; the ledger keeps
the base whole plus the KG31
flip. Gates on the rebased tree
(server, synced to
/mnt/alphaflux-data and verified
file by file with sha256sum,
1,061 files all OK, private
CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale): cargo test
--workspace 1,691 passed, 0
failed (108 suites); clippy
--workspace --all-targets exit 0;
fmt --check exit 0; javac full
tree exit 0 with 389 classes, log
read directly. Gate environment
notes: the first two server test
runs failed at link time on
smoke-libs paths (the server
scratch smoke-libs folder is
empty, and the llama-host-libs
copy lacks libpa_chat_templates
and libllama-common); the passing
run uses the lane's own
smoke-libs, shipped to the server
gate area, and the failures were
in the gate environment, not the
tree. Published from the server
merged tree (fresh private target
dir): versionCode 96, APK
142,006,608 bytes, sha256
3e948c32..., signer 175b1863
unchanged, readelf clean on all
8 native libraries, strings
sweep zero hits for the old
names, under the 146,800,640
byte feed cap. Published with
release.sh's exact upload and
verification steps using the
verified server APK; HTTPS
read-back of version.json and
the full APK matched on byte
count and SHA-256. Recorded gap
stands and is not a landing
blocker: live chat-turn recall
in a project context was not
driven on the lane's emulator
(no model on the clone), proven
at the crate and seam level
instead, recorded in
DRIFT-0.36.51. Ledger: KG31
CLOSED, open count 55.

2026-12-26 (0.36.50 shipped): KG30,
workspace notes, the workspace's
own memory system (.harness/memory.md
plus topic notes), landed through
PR #44 on the stored credential
route: judge verdict PASS with
receipts (comment 8111180123 on
PR #44), marked ready through the
GraphQL markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge 9494469 through gh-pr.py,
branch release/0.36.50 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto b1d615e (0.36.49 STATUS).
Conflicts were app-android/VERSION
(resolved by the records rule),
app-core workspace_jni.rs,
core/01-config settings.rs, and
core/25-tools-workspace config.rs
and test_support.rs, each an
additive field list resolved as a
union (the base's NG29 git config
fields and NG32 settings tools
fields beside the branch's notes
fields), plus CHANGELOG.md
resolved by rule. Auto-merges
inspected by hand: settings.rs
removes no base pub field and adds
only the workspace_notes_* and
tool_workspace_note_* named
settings; the notes resolve inside
the same workspace config root the
shell passes in, so they sit on
the NG33 substrate landed
immediately before (merge
fb840f4) with no second root;
notes recall rides the assembly as
its own capped workspace_notes
standing part beside memory recall
(NG24 through NG27). Cargo.lock
parses clean on the combined tree
(399 packages, unchanged from the
base). Records by rule: VERSION
0.36.50 with versionCode 95 (last
published 94); CHANGELOG keeps all
entries with the 0.36.50 entry
corrected to build 95; the ledger
keeps the base whole plus the KG30
flip. Gates on the rebased tree
(server, synced to
/mnt/alphaflux-data and verified
file by file with sha256sum,
1,054 files all OK, private
CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale): cargo test
--workspace 1,685 passed, 0
failed (110 suites); clippy
--workspace --all-targets exit 0;
fmt --check exit 0; javac full
tree exit 0 with 389 classes, log
read directly. One gate
environment note: the first server
test run failed at link time
because PA_LLAMA_LIB_DIR pointed
at an empty smoke-libs folder; the
rerun with the lane's own
smoke-libs path passed whole.
Published from the server merged
tree (fresh private target dir):
versionCode 95, APK 141,936,976
bytes, sha256 db7ffcbd..., signer
175b1863 unchanged, readelf clean
on all 8 native libraries, strings
sweep zero hits for the old names,
under the 146,800,640 byte feed
cap. Published with release.sh's
exact upload and verification
steps using the verified server
APK; HTTPS read-back of
version.json and the full APK
matched on byte count and SHA-256.
Recorded gap stands and is
deliberate (not a landing
blocker): universal recall does
not search the workspace notes
(NoteSearch does), a seam
difference from the original
recorded in DRIFT-0.36.50. Ledger:
KG30 CLOSED, open count 56.

2026-12-26 (0.36.49 shipped): NG33,
workspace config documents
(harness.json and harness.jsonc),
the trust fingerprint flow, and
secret redaction, landed through
PR #31 on the stored credential
route: judge verdict PASS with
receipts (comment 8110154376 on
PR #31), marked ready through the
GraphQL markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge fb840f4 through gh-pr.py,
branch release/0.36.49 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto 6bf969d (0.36.48 STATUS).
Conflicts were the root Cargo.toml
and app-core/Cargo.toml workspace
member and dependency lists,
resolved as unions (the base's
29-github-workspace,
29-github-provision, and
29-tools-settings beside the new
29-workspace-config), plus the
records files resolved by rule.
Auto-merges inspected by hand:
the diff against the base is
purely additive. core/01-config
settings.rs gains exactly the ten
workspace_config_* named settings
with their defaults and drops
nothing: all 420 base pub fields
are present beside the ten new
ones, so the workspace document
layer composes with the landed
settings surface and no landed
setting vanished. app-core lib.rs
gains the workspace_config_jni
module line only; Core.java gains
the workspace config natives only;
SettingsActivity gains the
Workspace config row only; the
manifest gains the
WorkspaceConfigActivity entry
only. Cargo.lock parses clean on
the combined tree (399 packages,
the base's 398 plus
pa-workspace-config). Records by
rule: VERSION 0.36.49 with
versionCode 94 (last published
93); CHANGELOG keeps all entries
with the 0.36.49 entry corrected
to build 94; the ledger keeps the
base whole plus the NG33 flip.
Gates on the rebased tree
(server, synced to
/mnt/alphaflux-data and verified
file by file with sha256sum,
1,050 files all OK, private
CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale): cargo test
--workspace 1,673 passed, 0
failed (108 suites); clippy
--workspace --all-targets exit 0;
fmt --check exit 0; javac full
tree exit 0 with 389 classes,
logs read directly. Published
from the server merged tree
(fresh private target dir):
versionCode 94, APK 141,785,424
bytes, sha256 e979bce4..., signer
175b1863 unchanged, readelf clean
on all 8 native libraries,
strings sweep over classes.dex
and every native library returned
zero hits for the old project
names, under the 146,800,640 byte
feed cap. The new JNI symbols
(nativeWorkspaceConfigJson and
nativeWorkspaceConfigApprove) are
exported from libphoneagent.so.
Published with release.sh's exact
upload and verification steps
using the verified server APK;
HTTPS read-back of version.json
and the full APK matched on byte
count and SHA-256. Recorded gaps
stand (not landing blockers): one
workspace root only, and the
resolved settings are not yet
wired into the loops. Note for
later waves: U13 (per-workspace
tool gating) rides this substrate
now that it has landed; the
report's extra map carries
non-settings document keys,
trusted documents only. Ledger:
NG33 CLOSED, open count 57.

2026-12-26 (0.36.48 shipped): NG32,
agent settings tools and the agent
settings catalog, landed through
PR #48 on the stored credential
route: judge verdict PASS with
receipts (comment 8109558560 on
PR #48), marked ready through the
GraphQL markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge c8376d7 through gh-pr.py,
branch release/0.36.48 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto b3082e4 (0.36.47 STATUS). The
NG31 registration join is
performed in this landing, in
app-core's settings_jni, against
the landed pa-config surface
exactly as the NG31 finisher
recorded it: the custom_sections
module with CustomSection and
CustomEntry re-exported, sections
stored on Settings.custom_sections,
keyed access through
custom_setting_get, set, and
remove plus set_custom_sections,
and the seven Core JNI natives.
Adaptation, branch side to the
landed surface: the branch's seam
keyed registered rows by entry
key alone, while the landed
surface keys values by section id
plus key and stores plain strings;
catalog_with_sections registers
every entry of every section as a
text row (capped by the landed
custom_sections_max_value_chars
named setting) under its section's
display name, and LiveSettingsStore
answers the registered path by
scanning the sections in order for
the first one holding the key,
reading and writing through
custom_setting_get and
custom_setting_set. First section
wins matches the builder's first
row wins rule. Two new app-core
tests cover the join and pass.
Records by rule: VERSION 0.36.48
with versionCode 93 (last
published 92); CHANGELOG keeps
all entries with the 0.36.48 entry
corrected to build 93; the ledger
keeps the base whole plus the
NG32 flip. Gates on the rebased
tree (server, synced to
/mnt/alphaflux-data and verified
file by file with sha256sum,
1,036 files all OK, private
CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale): cargo test
--workspace 1,661 passed, 0
failed (106 suites); clippy
--workspace --all-targets exit 0;
fmt --check exit 0; javac full
tree exit 0 with 388 classes,
logs read directly. Published
from the server merged tree
(fresh private target dir):
versionCode 93, APK 141,191,504
bytes, sha256 5622143b..., signer
175b1863 unchanged, readelf clean
on all 8 native libraries,
strings sweep over classes.dex
and every native library returned
zero hits for the old project
names, under the 146,800,640 byte
feed cap. All 4 new JNI symbols
(nativeSettingsToolsJson,
nativeSettingsCatalogJson,
nativeSettingsToolsSettingsJson,
nativeSaveSettingsToolsSettings)
are exported from libphoneagent.so,
beside the 7 NG31 natives.
Published with release.sh's exact
upload and verification steps
using the verified server APK;
HTTPS read-back of version.json
and the full APK matched on byte
count and SHA-256. Recorded gaps
stand (not landing blockers): ASK
mode approval preview lines are
computed in the crate but not yet
rendered inside the prompt card,
and catalog about lines are
generated from keys for most rows.
Ledger: NG32 CLOSED, open count 58.

2026-12-26 (0.36.47 shipped): NG31,
user-created custom settings
sections, landed through PR #34
on the stored credential route:
judge verdict PASS with receipts
(comment 8108846696 on PR #34),
marked ready through the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge 933f1de through gh-pr.py,
branch release/0.36.47 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto d3b10b4 (0.36.46 STATUS). The
watched seams were the settings
registry and the settings screens:
core/01-config keeps the base
chat_experience module beside the
new custom_sections module,
SettingsActivity keeps every
section the base carries and adds
only the Your sections group
(section list diffed against the
base, one addition, zero
removals), Core.java gains exactly
the 7 NG31 native declarations,
the AndroidManifest registers
CustomSectionActivity, and the
Settings struct carries the base
whole plus the custom_sections
field and the five named cap
settings. Records resolved by
rule: VERSION takes 0.36.47 with
versionCode 92 (codes assigned at
landing in landing order; last
published was 91), CHANGELOG
keeps all entries with the
0.36.47 entry corrected to build
92, and the ledger keeps the base
whole plus the NG31 CLOSED flip.
Cargo.lock parses clean on the
combined tree (397 packages).
Full gates on the rebased tree
(server run, tree synced to
/mnt/alphaflux-data and verified
file by file with sha256sum,
1,023 files all OK, private
CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale): cargo test
--workspace 1,620 passed, 0
failed (104 suites); clippy
--workspace --all-targets exit 0;
fmt --check exit 0; javac full
tree exit 0 with 388 classes,
logs read directly. Published
from the server merged tree
(fresh private target dir):
versionCode 92, APK 140,720,464
bytes, sha256 2370ff30..., signer
175b1863 unchanged, readelf clean
on all 8 native libraries,
strings sweep over classes.dex
and every native library returned
zero hits for the old project
names, under the 146,800,640 byte
feed cap. All 7 new JNI symbols
(nativeCustomSectionsJson,
nativeCustomSectionsApplyJson,
nativeCustomSectionCreate,
nativeCustomSectionDelete,
nativeCustomSettingGet,
nativeCustomSettingSet,
nativeCustomSettingRemove) are
exported from libphoneagent.so.
Published with release.sh's exact
upload and verification steps
using the verified server APK;
HTTPS read-back of version.json
and the full APK matched on byte
count and SHA-256. NG32 joins
against this surface exactly as
built: the pa-config
custom_sections module with
CustomSection and CustomEntry
re-exported at the crate root,
sections stored on
Settings.custom_sections in the
settings file, keyed access
through custom_setting_get, set,
and remove plus the validated
bulk set_custom_sections, and the
seven Core JNI natives above.
Recorded gaps stand (not landing
blockers): the original's live
catalog controls and sub-sections
are not built in this branch, and
neither are the icon picker and
reordering; the agent settings
tools are NG32 (0.36.48). Ledger:
NG31 CLOSED, open count 59.

2026-12-26 (0.36.46 shipped): NG30,
GitHub PAT fallback and workflow
scope with refresh rotation, landed
through PR #49 on the stored
credential route: judge verdict
PASS with receipts (comment
8107913041 on PR #49), marked ready
through the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge 90c198d through gh-pr.py,
branch release/0.36.46 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto e1f2ac6 (0.36.45 STATUS). The
watched seams were the connector
screen and the forge auth paths:
GithubActivity carries the PAT
form and refreshIfNeeded beside
the base's NG28 workspace entry
and NG29 provisioning sync,
Core.java declares the PAT and
refresh natives beside the
workspace and provisioning
natives, and core/01-config gains
the github_pat_enabled switch and
the two refresh timing settings
beside the NG28 and NG29 blocks.
Records resolved by rule: VERSION
takes 0.36.46 with versionCode 91
(codes assigned at landing in
landing order; last published was
90), CHANGELOG keeps all entries
with the 0.36.46 entry corrected
to build 91, and the ledger keeps
the base whole plus the NG30
CLOSED flip and the U23
GitHub-half note. Cargo.lock
parses clean on the combined tree
(397 packages). Full gates on the
rebased tree (server run, tree
synced to /mnt/alphaflux-data and
verified file by file with
sha256sum, 1,013 files all OK,
private CARGO_TARGET_DIR,
CARGO_BUILD_JOBS 2, UTF-8 locale):
cargo test --workspace 1,615
passed, 0 failed (104 suites);
clippy --workspace --all-targets
exit 0; fmt --check exit 0; javac
full tree exit 0 with 387 classes,
logs read directly. Published
from the server merged tree
(fresh private target dir):
versionCode 91, APK 140,654,928
bytes, sha256 cf80e02d..., signer
175b1863 unchanged, readelf clean
on all 8 native libraries, strings
sweep over classes.dex and every
native library returned zero hits
for the old project names, under
the 146,800,640 byte feed cap.
Both new JNI symbols
(nativeGithubConnectPat and
nativeGithubRefresh) are exported
from libphoneagent.so beside the
NG28 and NG29 symbols. Published
with release.sh's exact upload and
verification steps using the
verified server APK; HTTPS
read-back of version.json and the
full APK matched on byte count
and SHA-256. Recorded honest
limit (not a landing blocker):
offline_access is not a documented
GitHub scope, and whether the
registered app returns refresh
tokens depends on its
expiring-tokens registration,
which could not be checked from
here; the refresh road is
stub-proven, not live-GitHub-proven.
This release settles the GitHub
half of U23; the GitLab half stays
open and the ledger keeps saying
so. Ledger: NG30 CLOSED, open
count 60.

2026-12-26 (0.36.45 shipped): NG29,
GitHub token provisioning into the
local toolchain, landed through
PR #39 on the stored credential
route: judge verdict PASS with
receipts (comment 8107260438 on
PR #39), marked ready through the
GraphQL markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge 6cf4176 through gh-pr.py,
branch release/0.36.45 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto d182f67 (0.36.44 STATUS). The
watched seams were the forge auth
and toolchain file paths this
branch writes (the 0600 files and
the KeyVault seam) against the
base's NG28 workspace UI: the
workspace member list and the
app-core dependency list carry
core/29-github-workspace and
core/29-github-provision side by
side, lib.rs declares both JNI
modules, Core.java declares both
natives, and core/01-config gains
the NG29 provisioning settings
block beside the NG28 workspace
block, with the NG30 groundwork
rows untouched. Records resolved
by rule: VERSION takes 0.36.45
with versionCode 90 (codes
assigned at landing in landing
order; last published was 89),
CHANGELOG keeps all entries with
the 0.36.45 entry corrected to
build 90, and the ledger keeps
the base whole plus the NG29
CLOSED flip. One defect surfaced
in the first gate run on the
combined tree and was fixed in
the build commit before the green
run: the union resolution of
Cargo.lock had dropped the
[[package]] separator ahead of
the pa-github-provision entry, so
the lock failed to parse; the
separator is restored and the
lock parses clean. Full gates on
the rebased tree (server run,
tree synced to /mnt/alphaflux-data
and verified file by file with
sha256sum, 1,009 files all OK,
private CARGO_TARGET_DIR,
CARGO_BUILD_JOBS 2, UTF-8 locale):
cargo test --workspace 1,599
passed, 0 failed (103 suites);
clippy --workspace --all-targets
exit 0; fmt --check exit 0; javac
full tree exit 0 with 387 classes,
logs read directly. Published
from the server merged tree
(fresh private target dir):
versionCode 90, APK 140,634,448
bytes, sha256 00c6677a..., signer
175b1863 unchanged, readelf clean
on all 8 native libraries,
strings sweep over classes.dex
and every native library returned
zero hits for the old project
names, under the 146,800,640 byte
feed cap. Both new JNI symbols
(nativeGithubProvision and
nativeGithubWorkspace) are
exported from libphoneagent.so.
Published with release.sh's exact
upload and verification steps
using the verified server APK;
HTTPS read-back of version.json
and the full APK matched on byte
count and SHA-256. Recorded gaps
(not landing blockers): this
release provisions credential
files only and no git binary, so
the NG28 on-device clone gap
recorded at 0.36.44 stands
unchanged (the static glibc git
is killed by the app seccomp
policy and a bionic NDK git
segfaults at the end of clone);
the lane's own gap also stands,
that its emulator had no git
binary and host git consumed the
device-pulled gitconfig. The live
write to a real GitHub repository
stays David's end test. Ledger:
NG29 CLOSED, open count 61.

2026-12-26 (0.36.44 shipped): NG28,
GitHub workspace import, connect,
and publish UI, landed through
PR #32 on the stored credential
route: judge verdict PASS with
receipts (comment 8106512998 on
PR #32), marked ready through the
GraphQL markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge 550ddd9 through gh-pr.py,
branch release/0.36.44 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto 7a32854 (0.36.43 STATUS). The
watched seams were the forge and
workspace surfaces and the
settings anchors: the manifest
gains only the workspace activity,
app-core gains only the
github_workspace_jni module, and
core/01-config gains the NG28
settings block beside the existing
GitHub connector settings, with
the NG29 and NG30 groundwork rows
untouched. Records resolved by
rule: VERSION takes 0.36.44 with
versionCode 89 (codes assigned at
landing in landing order; last
published was 88), CHANGELOG keeps
all entries with the 0.36.44 entry
corrected to build 89, and the
ledger keeps the base whole plus
the NG28 CLOSED flip. Full gates
on the rebased tree (server run,
tree synced to /mnt/alphaflux-data
and verified file by file with
sha256sum, 997 files all OK,
private CARGO_TARGET_DIR,
CARGO_BUILD_JOBS 2, UTF-8 locale):
cargo test --workspace 1,587
passed, 0 failed (103 suites);
clippy --workspace --all-targets
exit 0; fmt --check exit 0; javac
full tree exit 0 with 386 classes,
logs read directly. Published from
the server merged tree (fresh
private target dir): versionCode
89, APK 140,593,488 bytes, sha256
48adb46a..., signer 175b1863
unchanged, readelf clean on all 8
native libraries, strings sweep
over the unpacked APK returned
zero hits for the old project
names, under the 146,800,640 byte
feed cap. Published with
release.sh's exact upload and
verification steps using the
verified server APK; HTTPS
read-back of version.json and the
full APK matched on byte count
and SHA-256. Recorded honest gap
(not a landing blocker): the
on-device fixture UI drive was
attempted at landing on a fresh
emulator (harness44land, port
5704, dumpsys verified versionCode
89 before captures, fixture remote
and settings staged, stub API
answering) but could not be
completed because the fixture git
toolchain cannot finish a clone on
the emulator: the lane's static
glibc git is killed by the app
seccomp policy (exit 159, bad
system call), and a bionic NDK
rebuild of git segfaults at the
end of clone (exit 139) in a shell
context as well as in the app.
On-device git provisioning is
NG29's neighborhood, not NG28's
code; the flow is proven end to
end by the host fixture
integration test with real git,
green in the gate run, and the
live GitHub write stays David's
end test. Ledger: NG28 CLOSED,
open count 62.

2026-12-26 (0.36.43 shipped): NG27,
memory write hygiene, landed
through PR #46 on the stored
credential route: judge verdict
PASS with receipts (comment
8104587255 on PR #46), marked ready
through the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed
in the mutation result), squash
merge aea0b5f through gh-pr.py,
branch release/0.36.43 deleted
local and remote, worktree
removed. No replacement PR was
needed. The branch was rebased
onto df65463 (0.36.42 STATUS). The
watched seams were core/14-memory
and the remember tool surface:
this branch's hygiene checks met
the base's NG24 organisation, NG25
sections, and NG26 consolidation
on the same memory row, and the
conflicts were resolved by
combining, not replacing. The
store carries one shared row shape
and column list with the
organisation, section and owner,
consolidation, and use fields
(last_used_unix, use_count)
together; every migration runs on
open. The hygiene enabled flag
folded into the organisation's
enabled value, so the row carries
one enabled value, and the decay
trim flips it through the store's
existing set_enabled. The checked
write's insert step is supplied by
the caller
(Store::write_checked_saving), so
a checked save lands with its
organisation, section, and owner
intact, and an update changes
only the text. The remember tool
keeps its organisation, section,
and agent_id arguments beside the
new memory_id, previous_text, and
allow_similar. Recall runs scoped
and hygiene together on the live
path: scope and organisation
eligibility first, then pinned,
keyword, overlap, and use score
inside a tier, with matched
memories marked used. The trim
never disables a pinned memory:
NG24 landed ahead of this
release, so the exemption the
branch recorded as pending was
applied at the landing and is
proven by a new hygiene test. The
memory tool family stays twelve
tools, so the family token
estimate stays 660. The records
were resolved by rule: VERSION
takes 0.36.43 with versionCode 88
(codes assigned at landing in
landing order; last published was
87), CHANGELOG keeps all entries
with the 0.36.43 entry corrected
to build 88, and the ledger keeps
the base whole plus the NG27
CLOSED flip. Full gates on the
rebased tree (server run, tree
synced to /mnt/alphaflux-data and
verified file by file with
sha256sum, 984 files all OK,
private CARGO_TARGET_DIR,
CARGO_BUILD_JOBS 2, UTF-8 locale):
cargo test --workspace 1,567
passed, 0 failed (100 suites);
clippy --workspace --all-targets
exit 0; fmt --check exit 0; javac
full tree exit 0 with 384 classes,
logs read directly. Published
from the server merged tree
(fresh private target dir):
versionCode 88, APK 140,429,648
bytes, sha256 8525d75c..., signer
175b1863 unchanged, readelf clean
on all 8 native libraries, strings
sweep over the unpacked APK
returned zero hits for the old
project names, under the
146,800,640 byte feed cap.
Published with release.sh's exact
upload and verification steps
using the verified server APK;
HTTPS read-back of version.json
and the full APK matched on byte
count and SHA-256. Recorded
honest gap (DRIFT-0.36.43, not a
landing blocker): the stale-update
path is proven by crate tests, not
driven on the emulator. Ledger:
NG27 CLOSED, open count 63.

2026-12-26 (0.36.42 shipped): NG26,
consolidation digests and the memory
graph, landed through PR #35 on the
stored credential route: judge
verdict PASS with receipts (comment
8103669894 on PR #35), marked ready
through the GraphQL
markPullRequestReadyForReview
mutation (isDraft false confirmed in
the mutation result), squash merge
57916b1 through gh-pr.py, branch
release/0.36.42 deleted local and
remote, worktree removed. No
replacement PR was needed. The
branch was rebased onto a8e85bb
(0.36.41 STATUS). The watched seam
was core/14-memory again: this
branch's digests and graph met the
base's NG24 organisation and NG25
sections, and the conflicts were
resolved by combining, not
replacing. The store carries one
shared row shape and column list
with the organisation, section and
owner, and consolidation fields
together; every migration runs on
open; the list hides folded
originals while keeping the
pinned-first order. The graph's hub
keys took over the original's folder
shape at this landing ("c:CATEGORY"
for built-ins, "f:Name" for custom
folders; a default memory still keys
"c:FACT"), shared trigger keywords
earn the original's 0.45 bonus with
the KEYWORD link reason, plans are
grouped by section, owner, category,
and folder before clustering, the
digest stands in its originals'
place, and an edited digest kept
after restore is disabled for later
review. The memory tool family is
twelve tools now, so the family
token estimate follows the setting's
own arithmetic to 660. The records
were resolved by rule: VERSION
takes 0.36.42 with versionCode 87
(codes assigned at landing in
landing order; last published was
86), CHANGELOG keeps all entries
with the 0.36.42 entry corrected to
build 87, and the ledger keeps the
base whole plus the NG26 CLOSED
flip. Full gates on the rebased
tree (server run, tree synced to
/mnt/alphaflux-data and verified
file by file with sha256sum, 982
files all OK, private
CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale): cargo test
--workspace 1,554 passed, 0 failed
(100 suites); clippy --workspace
--all-targets exit 0; fmt --check
exit 0; javac full tree exit 0 with
384 classes, logs read directly.
Published from the server merged
tree (fresh private target dir):
versionCode 87, APK 140,388,688
bytes, sha256 45eaa9e3..., signer
175b1863 unchanged, readelf clean
on all 8 native libraries, strings
sweep over the unpacked APK
returned zero hits for the old
project names, under the 146,800,640
byte feed cap. Published with
release.sh's exact upload and
verification steps using the
verified server APK; HTTPS
read-back of version.json and the
full APK matched on byte count and
SHA-256. This release closes NG26;
the ledger open count goes 65 to
64. Recorded honest gap
(DRIFT-0.36.42, not a landing
blocker): the consolidation surface
is a card with text lines, not the
original's drawn map view; the
graph view data is built and
exposed through the seam and the
tool, and the card lists it.

2026-12-26 (0.36.41 shipped): NG25,
memory sections (CHAT, CODE, SHARED)
and per-Pro private memory, landed
through PR #41 on the stored
credential route: judge verdict PASS
with receipts (comment 8102818817 on
PR #41), marked ready through the
GraphQL markPullRequestReadyForReview
mutation (isDraft false confirmed in
the mutation result), squash merge
57de96e through gh-pr.py, branch
release/0.36.41 deleted local and
remote, worktree removed. The branch
was rebased onto 31f93f3 (0.36.40
STATUS). The watched seam was
core/14-memory: the base's NG24
organisation and this branch's NG25
sections both extend the same store,
row shape, recall selection, export,
JNI surface, and Memory screen, and
every conflict was resolved by
combining both sides whole. The
store runs both additive migrations
on open; the shared row carries the
organisation record and the section
and owner together; a new combined
add_full saves organisation, section,
and owner in one insert and the run
remember tool calls it; recall runs
one inner selection where the scope
filter (section reach and owner)
applies first and the NG24
eligibility rules (disabled never,
trigger-only on its keyword, pinned
first) apply inside the visible set.
The records were resolved by rule:
VERSION takes 0.36.41 with
versionCode 86 (codes assigned at
landing in landing order; last
published was 85), CHANGELOG keeps
all entries with the 0.36.41 entry
corrected to build 86, and the
ledger keeps the base whole plus the
NG25 CLOSED flip. One merge defect
was found by the gates and fixed in
the build commit: the NG24 and NG25
migration tests shared one
per-process temp directory name, so
in parallel in one test binary they
shared one database file and the
NG25 test failed with a disk I/O
error on the first gate run; the
NG25 test now uses its own directory
name. Full gates on the rebased tree
(server run, tree synced to
/mnt/alphaflux-data and verified
file by file with sha256sum, 970
files all OK, private CARGO_TARGET_DIR,
CARGO_BUILD_JOBS 2, UTF-8 locale):
cargo test --workspace 1,538 passed,
0 failed; clippy --workspace
--all-targets exit 0; fmt --check
exit 0; javac full tree exit 0 with
383 classes, logs read directly.
Published from the server merged tree
(fresh private target dir):
versionCode 86, APK 140,257,616 bytes,
sha256 046dfa7f..., signer 175b1863
unchanged, readelf clean on all 8
native libraries, strings sweep over
the unpacked APK returned zero hits
for the old project names, under the
146,800,640 byte feed cap. Published
with release.sh's exact upload and
verification steps using the verified
server APK; HTTPS read-back of
version.json and the full APK matched
on byte count and SHA-256. This
release closes NG25; the ledger open
count goes 66 to 65. Recorded honest
gap (DRIFT-0.36.41, not a landing
blocker): the run seams still call
flat recall; no caller names a mode
or Pro yet.

2026-12-26 (0.36.40 shipped): NG15
part 2, cost budget enforcement with
the ModelPrices port, closing NG15,
landed through PR #45 on the stored
credential route: judge verdict PASS
with receipts (comment 8101736582 on
PR #45), marked ready through the
GraphQL markPullRequestReadyForReview
mutation (isDraft false confirmed in
the mutation result), squash merge
433b0aa through gh-pr.py, branch
release/0.36.40 deleted local and
remote, worktree removed. The branch
was rebased onto 2d43844 (0.36.39
STATUS). The one code conflict was in
session.rs, where the base's NG18
session fields and this branch's
price fields both extend AgentSession;
both sides are kept whole, side by
side, and the begin wiring for both
features is intact. The records were
resolved by rule: VERSION takes
0.36.40 with versionCode 85 (codes
assigned at landing in landing order;
last published was 84), CHANGELOG
keeps all entries with the 0.36.40
entry corrected to build 85, and the
ledger keeps the base whole plus the
NG15 CLOSED flip. The auto-merges in
the watched seams were inspected by
hand: settings.rs gains only the ten
named model_price settings, wire.rs
gains only the usage split fields,
ChatEngine.java gains exactly the
step-path usage snapshot fix, and
ContextSheet.java updates only the
Limits tab note. Full gates on the
rebased tree (server run, tree synced
to /mnt/alphaflux-data and verified
file by file with sha256sum, 968
files all OK, private CARGO_TARGET_DIR,
CARGO_BUILD_JOBS 2, UTF-8 locale):
cargo test --workspace 1,529 passed,
0 failed; clippy --workspace
--all-targets exit 0; fmt --check
exit 0; javac full tree exit 0 with
383 classes, logs read directly.
Published from the server merged tree
(fresh private target dir):
versionCode 85, APK 140,220,752 bytes,
sha256 5ca0d3a6..., signer 175b1863
unchanged, readelf clean on all 8
native libraries, strings sweep over
the unpacked APK returned zero hits
for the old project names, under the
146,800,640 byte feed cap. Published
with release.sh's exact upload and
verification steps using the verified
server APK; HTTPS read-back of
version.json and the full APK matched
on byte count and SHA-256. This
release closes NG15; the ledger open
count goes 67 to 66.

2026-12-26 (0.36.39 shipped): David's
splash fix, one logo only on cold start,
the opening animation trimmed to 4.50
seconds and the emblem at 120 percent,
landed through PR #22 on the stored
credential route: judge verdict PASS with
receipts (comment 8101081196 on PR #22),
marked ready through the GraphQL
markPullRequestReadyForReview mutation
(isDraft false confirmed in the mutation
result), squash merge 873200a through
gh-pr.py, branch release/0.36.39 deleted
local and remote, worktree removed. The
branch was rebased onto add293c (0.36.38
STATUS); the only conflicts were the
records, resolved by rule: VERSION takes
0.36.39 with versionCode 84 (codes
assigned at landing in landing order;
last published was 83), CHANGELOG keeps
all entries with the 0.36.39 entry
corrected to build 84, and the ledger
keeps the base whole, unchanged. The
manifest diff is only the OpeningActivity
theme wiring to the new OpeningTheme;
MainActivity is untouched by this
release. Full gates on the rebased tree
(server run, tree synced to
/mnt/alphaflux-data and verified file by
file with sha256sum, 965 files all OK,
private CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale): cargo test --workspace
1,521 passed, 0 failed; clippy
--workspace --all-targets exit 0; fmt
--check exit 0; javac full tree exit 0
with 383 classes, logs read directly.
Emulator spot check on the rebased build
(own AVD clone harness39r, port 5652,
dumpsys versionCode 84): the cold start
capture series showed pure black frames
with no icon, then the animated emblem
only, then the app; no static logo
anywhere. Published from the server
merged tree (fresh private target dir):
versionCode 84, APK 140,200,272 bytes,
sha256 1b1786d6..., signer 175b1863
unchanged, readelf clean on all 8 native
libraries, strings sweep over the
unpacked APK returned zero hits for the
old project names, under the 146,800,640
byte feed cap. Published with release.sh's
exact upload and verification steps using
the verified server APK; HTTPS read-back
of version.json and the full APK matched
on byte count and SHA-256. This release
closes no ledger item; the ledger open
count stays 67.

2026-12-26 (0.36.38 shipped): NG36, the
foreground update check cadence and the
changelog links, landed through PR #20 on
the stored credential route: judge verdict
PASS with receipts (comment 8100027848 on
PR #20), marked ready through the GraphQL
markPullRequestReadyForReview mutation
(isDraft false confirmed in the mutation
result), squash merge 6da5da9 through
gh-pr.py, branch release/0.36.38 deleted
local and remote, worktree removed. The
branch was rebased onto 6ae3d92 (0.36.37
STATUS). The code conflicts were the
settings.rs additions from both lanes,
combined whole; Updater.java auto-merged
and was inspected line by line: 0.36.37's
install and privilege dispatch stays
whole, and this release's cadence behavior
(fetchInfoSync, checkOnceAutomatic, the
releaseUrl Info shape) lands on top, no
behavioral conflict. The records were
resolved by rule: VERSION takes 0.36.38
with versionCode 83 (codes assigned at
landing in landing order; last published
was 82), CHANGELOG keeps all entries with
the 0.36.38 entry corrected to build 83,
and the ledger keeps the base whole plus
this branch's NG36 flip. Full gates on
the rebased tree (server run, tree synced
to /mnt/alphaflux-data and verified file
by file with sha256sum, 930 files all OK,
private CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale): cargo test --workspace
1,521 passed, 0 failed, 100 suites; clippy
--workspace --all-targets exit 0; fmt
--check exit 0; javac full tree exit 0
with 382 classes, logs read directly.
Published from the server merged tree
(fresh private target dir): versionCode
83, APK 140,245,251 bytes, sha256
17ef7203..., signer 175b1863 unchanged,
readelf clean on all 8 native libraries,
strings sweep over the unpacked APK
returned zero hits for the old project
names, under the 146,800,640 byte feed
cap. Published with release.sh's exact
upload and verification steps using the
verified server APK; HTTPS read-back of
version.json and the full APK matched on
byte count and SHA-256. NG36 is CLOSED;
the ledger open count goes 68 to 67.

2026-12-26 (0.36.37 shipped): NG35 slice A,
the install-method setting with AUTO and
SYSTEM dispatch, plus the slice B privileged
install code path, landed through PR #19 on
the stored credential route: judge verdict
PASS with receipts (comment 8099114797 on
PR #19), marked ready through the GraphQL
markPullRequestReadyForReview mutation
(isDraft false confirmed in the mutation
result), squash merge ddb30c2 through
gh-pr.py, branch release/0.36.37 deleted
local and remote, worktree removed. The
branch was rebased onto 0519dc7 (0.36.36
STATUS); the only conflicts were the
records, resolved by rule: VERSION takes
0.36.37 with versionCode 82 (codes assigned
at landing in landing order; last published
was 81), CHANGELOG keeps all entries with
the 0.36.37 entry corrected to build 82,
and the ledger keeps the base whole plus
the NG35 note for this release. Full gates
on the rebased tree (server run, tree
synced to /mnt/alphaflux-data and verified
file by file with sha256sum, 927 files all
OK, private CARGO_TARGET_DIR,
CARGO_BUILD_JOBS 2, UTF-8 locale): cargo
test --workspace 1,519 passed, 0 failed,
100 suites; clippy --workspace
--all-targets exit 0; fmt --check exit 0;
javac full tree exit 0 with 376 classes,
logs read directly. Published from the
server merged tree (fresh private target
dir, trees and logs on /mnt/alphaflux-data):
versionCode 82, APK 140,232,963 bytes,
sha256 390c3d13..., signer 175b1863
unchanged, readelf clean on all 8 native
libraries, strings sweep over the unpacked
APK returned zero hits for the old project
names, under the 146,800,640 byte feed cap.
Published with release.sh's exact upload
and verification steps using the verified
server APK; HTTPS read-back of version.json
and the full APK matched on byte count and
SHA-256. NG35 state: slice A is landed; the
slice B remainder, a live external-transport
privileged install, stays PHONE-PROOF at
David's end test, and NG35 closes fully
only when 0.36.60 lands (the campaign built
Alpha83's own privilege bridge in 0.36.59).
The NG35 row keeps its part-1 note and
gains this release's note; the ledger flips
nothing and the open count stays 68.

2026-12-26 (0.36.36 shipped): NG24, memory
organisation, landed through PR #23 on the
stored credential route: judge verdict
PASS with receipts (comment 8098253153 on
PR #23, including the gate hold
clearance), marked ready through the
GraphQL markPullRequestReadyForReview
mutation (isDraft false confirmed on
read-back), squash merge c44cf00 through
gh-pr.py, branch release/0.36.36 deleted
local and remote, worktree removed. The
branch was rebased onto 513d2e9 (0.36.35
STATUS); rebased head af4e3db includes one
landing fix commit rewording a doc comment
in core/14-memory/src/org.rs to the
scrubbed naming from 0.36.58. Records
conflicts resolved by rule: VERSION takes
0.36.36 with versionCode 81 (codes assigned
at landing in landing order; last published
was 80), CHANGELOG keeps all entries with
the 0.36.36 entry corrected to build 81,
and the ledger keeps the base whole (NG18
CLOSED, count 69) plus the NG24 CLOSED
(0.36.36) flip, open count 69 to 68. GATE
HOLD CLEARED: the lane's one full workspace
run had shown 1 failure in the
pa-android-core lib (test name never
captured, log wiped by a restart) and
reruns were blocked by a storage stall.
The full gate set was re-run on the
rebased tree (server run, tree synced to
/mnt/alphaflux-data and verified file by
file with sha256sum, 912 files all OK,
private CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale): cargo test --workspace
1,518 passed, 0 failed, 98 suites, with the
pa-android-core (phoneagent) lib suite
passing in full; the earlier single failure
was NOT reproduced. Clippy --workspace
--all-targets exit 0, fmt --check exit 0,
javac full tree exit 0 with 368 classes,
logs read directly. Published from the
server merged tree (fresh private target
dir, trees and logs on /mnt/alphaflux-data):
versionCode 81, APK 140,220,675 bytes,
sha256 603096b7..., signer 175b1863
unchanged, readelf clean on all 8 native
libraries, strings sweep over classes.dex
and every .so returned zero hits for the
old project name and the old referer name,
under the 146,800,640 byte feed cap.
Published with release.sh's exact upload
and verification steps using the verified
server APK; HTTPS read-back of version.json
and the full APK matched on byte count and
SHA-256. Ledger: NG24 CLOSED, open count
68.

2026-12-26 (0.36.35 shipped): NG18 part 2,
the hidden mid-turn notes and the
post-answer nudges, closing NG18, landed
through PR #50 on the stored credential
route, no approval card: judge verdict PASS
with receipts (comment 8093771882 on PR
#50; the same verdict was also posted on
the original PR #27 as comment 8093768651),
marked ready through the GraphQL
markPullRequestReadyForReview mutation
(isDraft false confirmed on read-back),
squash merge d526869 through gh-pr.py,
branch release/0.36.35 deleted local and
remote, worktree removed. PR #27 itself
could not be reopened: its base branch
release/0.36.34 was deleted after the
0.36.34 landing and GitHub refuses to
reopen a pull request whose base branch
has been deleted, so PR #50 was created as
its replacement carrying the same branch
rebased onto phase1-chat-apk. The branch
was based on the old pre-landing
release/0.36.34 head, so only its two
0.36.35 commits were replayed onto 033499a
(0.36.58 STATUS); rebased head a99c778
includes one rebase fix commit: the first
gate run failed on unclosed delimiters
where three combined seams in
core/07-agent-loop session.rs and its
tests had dropped a closing delimiter or
a function tail (the NG14 retry payload
block, the NG15 budget check, the NG15
budget_begin_json helper, and the tail of
the NG17 hygiene test); the fix restored
exactly the base side's own lines at those
seams and normalized order with cargo fmt,
no production behavior changed. Records
conflicts resolved by rule: VERSION takes
0.36.35 code 80, CHANGELOG keeps all
entries with the 0.36.35 entry at build
80, and the ledger keeps every closure
and note from the base plus the NG18
CLOSED (0.36.35) flip, open count 70 to
69. Gates re-verified on the exact rebased
tree: cargo test --workspace 1,509 passed,
0 failed (server run, tree synced to
/mnt/alphaflux-data and verified file by
file with sha256sum, 910 files, private
CARGO_TARGET_DIR, CARGO_BUILD_JOBS 2,
UTF-8 locale); clippy exit 0; fmt exit 0;
full-tree javac exit 0, log read directly,
368 class files. Published from the merged
tree built on ubuntu-server with a fresh
private CARGO_TARGET_DIR (build trees and
logs on /mnt/alphaflux-data): versionCode
80, APK 140,134,659 bytes, sha256
e2e127248e3bb9bceb4e6cf58d493eb4c3b631a8
cdb9f8ce27293b4bd385eb77, signer SHA-256
175b1863... unchanged, readelf sweep clean
on all eight libraries, under the
146,800,640 byte cap. Published with
release.sh's exact steps (the verified
server APK, APK first, version.json last,
chmod 644); HTTPS read-back of version.json
and the full APK matched byte count and
SHA-256. Recorded gap: the Chat-mode
nudge drives are wire-proven, not
UI-driven, because the agent loop runs
only on Code threads today; recorded in
DRIFT-0.36.35. Closes NG18; ledger open
count 69.

2026-12-26 (0.36.58 shipped): the name scrub,
Alpha83 everywhere it shows, landed through
PR #36 on the stored credential route, no
approval card: judge verdict PASS with
receipts (comment 8092885248), marked ready
through the GraphQL
markPullRequestReadyForReview mutation
(isDraft false confirmed on read-back),
squash merge aedd370 through gh-pr.py,
branch release/0.36.58 deleted local and
remote, worktree removed. The branch was
based on 6d89955, so it was rebased onto
6d28368 (0.36.34) at landing; rebased head
aa654b1. Conflicts resolved by rule: VERSION
takes 0.36.58 code 79, CHANGELOG keeps all
entries with the 0.36.58 entry in place, and
no parity ledger edit belongs to this
release (the ledger was taken whole from
the base). Gates re-verified on the exact
rebased tree: cargo test --workspace 1,498
passed, 0 failed (server run, tree synced
to /mnt/alphaflux-data and verified file by
file with sha256sum, 908 files, private
CARGO_TARGET_DIR, CARGO_BUILD_JOBS 2, UTF-8
locale); clippy exit 0; fmt exit 0; full-tree
javac exit 0, log read directly, 367 class
files. Published from the merged tree built
on ubuntu-server with a fresh private
CARGO_TARGET_DIR (build trees and logs on
/mnt/alphaflux-data): versionCode 79, APK
140,118,275 bytes, sha256
d313610de406d63957a51bb61dab667fea9b44df
cdce128c6652249860c12cfa, signer SHA-256
175b1863... unchanged, readelf sweep clean
on all eight libraries, under the
146,800,640 byte cap. PROOF GATE on the
published build: strings sweep over the
merged-tree APK (unzip, strings over
classes.dex and every .so) grepping
AndroidHarness and Sanuu7 returned ZERO
hits for both strings (grep -c printed 0
for every file, plain grep exit 1 for
both). Published with release.sh's exact
steps (the verified server APK, APK first,
version.json last, chmod 644); HTTPS
read-back of version.json and the full APK
matched byte count and SHA-256. Closes no
ledger item; ledger open count stays 70.

2026-12-26 (0.36.34 shipped): NG18 part 1,
the research and image substrates, landed
through PR #24 on the stored credential
route, no approval card: judge verdict PASS
with receipts (comment 8092068685), marked
ready through the GraphQL
markPullRequestReadyForReview mutation
(isDraft false confirmed on read-back),
squash merge 42d4ad4 through gh-pr.py,
branch release/0.36.34 deleted local and
remote, worktree removed. The branch was
based on f98738f, so it was rebased onto
6d89955 (0.36.33) at landing; rebased head
fad2485. The first landing attempt stopped
on a real rebase combination defect: cargo
test and clippy both failed with one error,
recursion limit reached while expanding the
serde_json::json! block building the agent
config JSON in app-core/src/agent_jni.rs
(lines 1553 to 1598). The 0.36.33 base and
this branch each added settings fields to
that block, and the combined block crossed
the default macro recursion limit of 128;
neither side failed alone. The fix is one
commit on the branch, 198a717: add
#![recursion_limit = "256"] to the
pa-android-core crate root
(app-core/src/lib.rs), exactly as the
compiler suggested, no production behavior
changed. Gates re-verified on the exact
fixed rebased tree: cargo test --workspace
1,498 passed, 0 failed (server run, tree
synced to /mnt/alphaflux-data and verified
file by file with sha256sum, 904 files,
private CARGO_TARGET_DIR, CARGO_BUILD_JOBS
2, UTF-8 locale); clippy exit 0; fmt exit
0; full-tree javac exit 0, log read
directly, 367 class files. Published from
the merged tree built on ubuntu-server
with a fresh private CARGO_TARGET_DIR
(build trees and logs on
/mnt/alphaflux-data): versionCode 78, APK
140,114,179 bytes, sha256
497ea5fbf67d3d72b0886794ef81af3a023ba16e4
2150cea19185499aa5957ee, signer SHA-256
175b1863... unchanged, readelf sweep clean
on all eight libraries, under the
146,800,640 byte cap. Published with
release.sh's exact steps (the verified
server APK, APK first, version.json last,
chmod 644); HTTPS read-back of version.json
and the full APK matched byte count and
SHA-256. NG18 stays OPEN with the part 1
note; ledger open count 70. The defect and
its proven fix are filed as dataset entry
DA-2026-12-26-03.

2026-12-26 (0.36.33 shipped): NG17,
pre-request history hygiene, landed through
PR #30 on the stored credential route, no
approval card: judge verdict PASS with
receipts (comment 8087122882), marked ready
through the GraphQL
markPullRequestReadyForReview mutation (isDraft
false confirmed on read-back), squash merge
4594d05 through gh-pr.py, branch
release/0.36.33 deleted local and remote,
worktree removed. The branch was based on
f98738f, so it was rebased onto 93a3900
(0.36.32) at landing; rebased head 8e3361a.
Conflicts resolved by rule and by hand:
VERSION takes 0.36.33 code 77, CHANGELOG
keeps all entries, the ledger keeps the
NG12, NG13, NG14, and NG16 closures and the
NG15 part 1 note (row stays OPEN) and gains
the NG17 closure, count line ending at 70;
settings.rs and session.rs unions keep both
the NG13 to NG16 fields and code and the
NG17 hygiene fields and code, and in
session.rs the hygiene transform runs on
the sent copy only, so the stored history
stays whole. Three landing fixes for
rebase-union splits, no production behavior
changed: the overflow re-export block in
lib.rs regained its closing brace, the NG15
invalid-limits test in session/tests.rs
regained its closing brace, and rustfmt
ordering was applied to the combined
hygiene and overflow imports. Gates
re-verified on the exact rebased tree:
cargo test --workspace 1,486 passed, 0
failed (server run on build-0.36.33-tree
synced to the rebased tree, private
CARGO_TARGET_DIR target-0.36.33-rebase,
CARGO_BUILD_JOBS 2); clippy exit 0; fmt
exit 0; full-tree javac exit 0, log read
directly, 367 class files. Proof (lane,
artifact-verified by the pickup lane): the
stub log shows the oldest tool results
truncated to exactly 4,000 chars with the
verbatim read_tool_output marker, the
newest six verbatim, and read_tool_output
paging footers working. Recorded proof
limit, standing in DRIFT-0.36.33: image
eviction is unit-proven only, because the
shell sends history as role-and-text pairs
today, so no image fields reach session
messages on the real wire. Published from
the merged tree built on ubuntu-server
with a private CARGO_TARGET_DIR
(build-0.36.33-merged-tree, target-app-core
inside the tree; disk checked first, and
the target build caches of the shipped
0.36.28 and 0.36.29 releases were deleted
to free space, 35 GB free at build time):
versionCode 77, APK 140,093,699 bytes,
sha256
e3269f156fac0935275e968a5cb614db135cc036
9744022b71cc23e7a5ae92e1, signer SHA-256
175b1863... unchanged, readelf sweep clean
on all eight libraries, under the
146,800,640 byte cap. Published with
release.sh's exact steps (APK first,
version.json last, chmod 644); HTTPS
read-back of version.json and the full APK
matched byte count and SHA-256. NG17
CLOSED; ledger open count 70.

2026-12-26 (0.36.32 shipped): NG16,
compaction input hygiene (chunked summaries),
landed through PR #29 on the stored credential
route, no approval card: judge verdict PASS
with receipts (comment 8086716866), marked
ready through the GraphQL
markPullRequestReadyForReview mutation (isDraft
false confirmed on read-back), squash merge
3dad97f through gh-pr.py, branch
release/0.36.32 deleted local and remote,
worktree removed. The branch was based on
f98738f, so it was rebased onto c782328
(0.36.31) at landing; rebased head d6518b4.
Conflicts combined by hand: session.rs (the
NG16 chunked plan state machine carries the
NG13 overflow budget settle in
land_compaction and land_fallback_trim, the
NG13 learned window and notice on the first
compact action, the NG14 compaction retrier
before the summary judge, and the NG15 task
budget check at the head of
start_compaction_value; all parts and merge
rounds count as one compaction for the
no-progress guard), wire.rs and
AgentDriver.java (the compaction report
carries both the NG14 error fields and the
NG16 tool_calls signal), lib.rs (union of
exports), VERSION takes 0.36.32 code 76,
CHANGELOG keeps all entries, the ledger keeps
the NG12, NG13, and NG14 closures and the
NG15 part 1 note (row stays OPEN) and gains
the NG16 closure, count line ending at 71.
One landing fix (d6518b4): the NG13 test
overflow_recovers_exactly_twice_per_run_then_fails
assumed the pre-NG16 shape where an empty fold
set still sent a no-op summary call; NG16
deliberately sends none (DRIFT-0.36.32), so
the test now asserts the combined semantics
(recovery 1 compacts, recovery 2 counts
against the cap but retries at once with
nothing to fold, the third overflow fails).
No production code changed for the fix.
Gates re-verified on the exact rebased tree:
cargo test --workspace 1,471 passed, 0 failed
(server run on build-0.36.32-tree synced to
the rebased tree and verified by manifest
hash, CARGO_TARGET_DIR target-0.36.32,
CARGO_BUILD_JOBS 2; the affected suite
re-ran 216 passed on the final tree after a
rustfmt rewrap of the landing fix test);
clippy exit 0; fmt exit 0; full-tree javac
exit 0, log read directly, 367 class files.
Proof (lane, artifact-verified by the pickup
lane): drive A showed seven capped part
requests and one merge request carrying the
summary separator, the next turn carrying the
merged summary; drives B and C failed with
the original's exact rejection lines; a
recovery drive compacted cleanly. Published
from the merged tree built on ubuntu-server
with a private CARGO_TARGET_DIR
(build-0.36.32-merged-tree, target-app-core
inside the tree; disk checked first, and the
target build caches of the shipped 0.36.30
and 0.36.31 releases were deleted to free
space, 29 GB free at build time): versionCode
76, APK 140,056,835 bytes, sha256
9570f18d7a9915c854731a497add46acce209a949
1301943ff39b8c4a69ab592, signer SHA-256
175b1863... unchanged, readelf sweep clean
on all eight libraries, under the
146,800,640 byte cap. Published with
release.sh's exact steps (APK first,
version.json last, chmod 644); HTTPS
read-back of version.json and the full APK
matched byte count and SHA-256. NG16
CLOSED; ledger open count 71.

2026-12-26 (0.36.31 shipped): NG15 part 1,
task-level token and time budgets, landed
through PR #26 on the stored credential route,
no approval card: judge verdict PASS with
receipts (comment 8086236847), marked ready
through the GraphQL
markPullRequestReadyForReview mutation (isDraft
false confirmed on read-back), squash merge
f5171ec through gh-pr.py, branch
release/0.36.31 deleted local and remote,
worktree removed. The branch was based on
f98738f, so it was rebased onto 6c458ce
(0.36.30) at landing; rebased head 1444ed6.
Conflicts resolved by rule: wire.rs and
session/tests.rs combined by hand (the NG14
retry fields and tests and the NG15 budget
fields and tests both kept), VERSION takes
0.36.31 code 75, CHANGELOG keeps all entries,
the ledger keeps the NG12, NG13, and NG14
closures and gains the NG15 part 1 note, with
the count line ending at 72 because this
release closes nothing. No landing fix was
needed. Gates re-verified on the exact rebased
tree: cargo test --workspace 1,460 passed, 0
failed (server run on build-0.36.31-tree synced
to the rebased tree, CARGO_TARGET_DIR
target-0.36.31, CARGO_BUILD_JOBS 2); clippy
exit 0; fmt exit 0; full-tree javac exit 0, log
read directly, 367 class files. Proof (lane,
on harness31): a token limit of 100 paused a
run with "Token limit reached" at 802 used;
force-stop and relaunch read the record back
unchanged; resume re-paused with no new stub
POST; after the limit was raised the resumed
run finished at 1,556 used; budgets off ran
clean. Published from the merged tree built on
ubuntu-server with a private CARGO_TARGET_DIR
(build-0.36.31-merged-tree, target-app-core
inside the tree; disk checked first, 21 GB
free, no cleanup needed): versionCode 75, APK
140,024,067 bytes, sha256
d96b09ef9e0e76051b37e5695c17febdbc0075f85
e2306daa502eb055ad2078d, signer SHA-256
175b1863... unchanged, readelf sweep clean on
all eight libraries, under the 146,800,640
byte cap. Published with release.sh's exact
steps (APK first, version.json last, chmod
644); feed verified by HTTPS read-back of
version.json and the full APK (versionCode 75,
bytes and sha256 match). NG15 part 1 shipped;
the NG15 item stays OPEN for the cost part
(part 2, cost enforcement with the ModelPrices
port), and the ledger open count stays 72.

2026-12-26 (0.36.30 shipped): NG14 step-level
transient retry with backoff, landed through
PR #28 on the stored credential route, no
approval card: judge verdict PASS with receipts
(comment 8085774977), marked ready through the
GraphQL markPullRequestReadyForReview mutation
(isDraft false confirmed on read-back), squash
merge e115ed1 through gh-pr.py, branch
release/0.36.30 deleted local and remote,
worktree removed. The branch was based on
f98738f, so it was rebased onto 55f9b55
(0.36.29) at landing; rebased head d486da8.
Conflicts resolved by rule: session.rs combined
by hand (the NG13 budget settle and the NG14
compaction retry reset both kept at both
compaction landing sites, the NG13 compaction
check beside the NG14 retry helpers), VERSION
takes 0.36.30 code 74, CHANGELOG keeps all
entries, the ledger keeps all three closures
(NG12, NG13, NG14) with the open count ending
at 72, and the NG15 row is unchanged. No
landing fix was needed. Gates re-verified on
the exact rebased tree: cargo test --workspace
1,448 passed, 0 failed (server run on
build-0.36.30-tree synced to the rebased tree,
CARGO_TARGET_DIR target-0.36.30,
CARGO_BUILD_JOBS 2; the count is the lane 1,411
plus the 0.36.28 and 0.36.29 additions); clippy
exit 0; fmt exit 0; full-tree javac exit 0, log
read directly, 367 class files. Proof (lane,
receipts verified line by line, in
scratch/proof-0.36.30/): flaky 500/500/OK
completed with two retries and the answer
landed once, a 400 made exactly one request, a
partial stream finished once, the free-rate
ladder delays were exact, always-503 made
exactly four requests with three recorded
retries. Published from the merged tree built
on ubuntu-server with a private CARGO_TARGET_DIR
(build-0.36.30-merged-tree, target-app-core
inside the tree; disk checked first, 23 GB free,
no cleanup needed): versionCode 74, APK
140,007,683 bytes, sha256
82cc04b10e511be2c44a4bfc6aa75e7f4f59effe
44105ded5cb66312bf230e45, signer SHA-256
175b1863... unchanged, readelf sweep clean on
all eight libraries, under the 146,800,640
byte cap. The verified server APK was published
with release.sh's exact upload and read-back
steps (APK first, version.json last, chmod
644); feed verified by HTTPS read-back of
version.json and the full APK (versionCode 74,
bytes and sha256 match). Ledger NG14 CLOSED,
open count 73 to 72 after the NG13 closure.

2026-12-25 (0.36.29 shipped): NG13 Overflow
window learning, landed through PR #25 on the
stored credential route, no approval card: judge
verdict PASS with receipts (comment 8084910703),
marked ready through the GraphQL
markPullRequestReadyForReview mutation (isDraft
false confirmed on read-back), squash merge
f54594e through gh-pr.py, branch release/0.36.29
deleted local and remote, worktree removed. The
branch was based on f98738f, so it was rebased
onto 50ae13f (0.36.28) at landing; conflicts were
records only and resolved by rule: VERSION takes
0.36.29 code 73, CHANGELOG keeps both entries,
the ledger keeps both closures (NG12 and NG13)
with the open count ending at 73. No landing fix
was needed. Gates re-verified on the exact
rebased tree: cargo test --workspace 1,421
passed, 0 failed (server run on the synced tree,
CARGO_TARGET_DIR target-0.36.29, CARGO_BUILD_JOBS
2; the count is the lane 1,407 plus the 14 hub
tests from 0.36.28); clippy exit 0; fmt exit 0;
full-tree javac exit 0, log read directly, 367
class files. Proof on harness29 (lane): the five
stub-door drives stand (learned 6000 persisted
and applied on the next run, model-fail recovered
exactly twice, 429 learned nothing, below-floor
2048 not learned). Published from the merged tree
built on ubuntu-server with a private
CARGO_TARGET_DIR (build-0.36.29-merged-tree):
versionCode 73, APK 139,979,011 bytes, sha256
6455428f363fd06383fe424f805e3bf642755db80
fd04b4422ceef96a25be86a, signer SHA-256
175b1863... unchanged, readelf sweep clean on
all eight libraries. The verified server APK was
published with release.sh's exact upload and
read-back steps (APK first, version.json last,
chmod 644); feed verified by HTTPS read-back of
version.json and the full APK (versionCode 73,
bytes and sha256 match). Ledger NG13 CLOSED,
open count 74 to 73 after the NG12 closure.

2026-12-25 (0.36.28 shipped): NG12 Hugging Face
hub search, landed through PR #21 on the stored
credential route, no approval card: judge verdict
PASS with receipts (comment 8083421057), marked
ready through the GraphQL
markPullRequestReadyForReview mutation (isDraft
false confirmed on read-back), squash merge
cf78871 through gh-pr.py, branch release/0.36.28
deleted local and remote, worktree removed. Base
phase1-chat-apk was still f98738f at landing, so
no rebase was needed. Gates re-verified on the
exact merge tree: cargo test --workspace 1,398
passed, 0 failed (98 suites, server run on the
synced tree, CARGO_TARGET_DIR target-0.36.28);
clippy exit 0; fmt exit 0; full-tree javac exit
0, log read directly, 367 class files. Proof on
harness28 (lane): captures 550 to 559, live hub
search, sorts, Should fit badge, View files,
a 752,880,160 byte download in My models.
Published from the merged tree built on
ubuntu-server with a private CARGO_TARGET_DIR
(build-0.36.28-merged-tree): versionCode 72, APK
139,974,915 bytes, sha256 59184fb2adc5eaf5590
c29820f156736018f76143ee5265013360c342fc95a78,
signer SHA-256 175b1863... unchanged, readelf
sweep clean on all eight libraries. The local
release.sh rebuild was OOM-killed once and then
starved by the ten parallel campaign lanes, so
the verified server APK was published with
release.sh's exact upload and read-back steps;
feed verified by HTTPS read-back of version.json
and the full APK (versionCode 72, bytes and
sha256 match). Ledger NG12 CLOSED, open count
75 to 74.

2026-12-25 (0.36.27 shipped): landed by the PR
flow, every GitHub write carried by the GraphQL
route on the stored credential, no approval card:
PR #18 created through GraphQL createPullRequest,
judge verdict PASS with receipts on it (comment
8066495488), marked ready through the GraphQL
markPullRequestReadyForReview mutation, squash
merge b126da0 through mergePullRequest, branch
deleted. Combined gates on the final tree: cargo
test --workspace 1,384 passed, 0 failed (the
final tree's Rust is byte-identical to the gated
tree, zero-line diff); clippy exit 0; fmt clean;
full-tree javac exit 0. Published from the
merged tree built on ubuntu-server with a
private CARGO_TARGET_DIR: versionCode 71, APK
139,909,379 bytes, sha256 bed0416d6aebcce69868
f4f7eba87cda67189d82fc54105cdbd2135e85385609,
signer SHA-256 175b1863... unchanged, readelf
sweep clean on all eight libraries; feed
verified by HTTPS read-back of version.json and
the full APK (bytes and sha256 match; the first
read-back raced the upload and was re-read clean
after the file settled).

2026-12-25 (0.36.26 shipped): landed by the PR
flow, every GitHub write carried by the GraphQL
route on the stored credential, no approval card:
judge verdict PASS with receipts on PR #13
(comment 8065916569), marked ready through the
GraphQL markPullRequestReadyForReview mutation,
squash merge eab94c2 through mergePullRequest,
branch deleted. Combined gates on the rebased
tree: cargo test --workspace 1,382 passed, 0
failed; clippy 0 errors; fmt clean; full-tree
javac exit 0. Published from the merged tree
built on ubuntu-server with a private
CARGO_TARGET_DIR: versionCode 70, APK
139,905,283 bytes, sha256 12f40a70f14688235c72
ea2a5d42232a1e118a4823a9e9ee4d56c2ad988216b7,
signer SHA-256 175b1863... unchanged, readelf
sweep clean on all eight libraries; feed
verified by HTTPS read-back of version.json and
the full APK (bytes and sha256 match).

2026-12-25 (0.36.25 shipped): landed by the PR
flow, every GitHub write carried by the GraphQL
route on the stored credential, no approval card:
judge verdict PASS with receipts on PR #16
(comment 8065453496), marked ready through the
GraphQL markPullRequestReadyForReview mutation,
squash merge 9d3eed2 through mergePullRequest.
The merged tree's first server build caught a
semantic rebase conflict the text merge had
passed: LocalProvider called the R3b-era
8-argument ThinkingSupport.resolve against R5's
widened 10-argument seam. It was fixed through
its own PR #17 (verdict comment 8065883951,
squash merge 41256ae) before publish: the local
provider gained the custom levels field and its
ChatEngine sync, and the call passes the entry's
provider id and the custom levels. Combined
gates: cargo test --workspace 1,382 passed, 0
failed; clippy exit 0; fmt clean; full-tree
javac exit 0 on the fixed tree. Published from
the fixed merged tree built on ubuntu-server
with a private CARGO_TARGET_DIR: versionCode
69, APK 139,905,283 bytes, sha256 ee214f64b02b
b31c519d13f11cae7cc9a78507b6898d653e74aa190259
862312, signer SHA-256 175b1863... unchanged,
readelf sweep clean on all eight libraries;
feed verified by HTTPS read-back of version.json
and the full APK (bytes and sha256 match).
Parity row NG10 closed by this release; the
ledger's open count goes 76 to 75.

2026-12-25 (0.36.24 shipped): landed by the PR
flow, every GitHub write carried by the GraphQL
route on the stored credential, no approval card:
judge verdict PASS with receipts on PR #14
(comment 8065258584), marked ready through the
GraphQL markPullRequestReadyForReview mutation,
squash merge f083305 through mergePullRequest,
branch deleted. Combined gates on the rebased
tree: cargo test --workspace 1,355 passed, 0
failed; clippy exit 0; fmt clean. Published from
the merged tree built on ubuntu-server with a
private CARGO_TARGET_DIR: versionCode 68, APK
139,753,731 bytes, sha256 8cdfa380c85836e98f87
be0d4654847a01c2c187c475050ef0d8e520afb1f861,
signer SHA-256 175b1863... unchanged, readelf
sweep clean on all eight libraries (the two new
ones, libllama-common and libpa_chat_templates,
included); feed verified by HTTPS read-back of
version.json and the full APK (bytes and sha256
match). NG10 stays open: R5 (0.36.25) remains in
the wave.

2026-12-25 (0.36.23 shipped): landed by the PR
flow: judge verdict PASS with receipts on PR #15
(comment 8062853904), marked ready through the
GraphQL markPullRequestReadyForReview mutation,
squash merge fa49161, branch deleted. Combined
gates on the branch tree: cargo test --workspace
1,355 passed, 0 failed; clippy and fmt clean.
Published from the merged tree built on
ubuntu-server with a private CARGO_TARGET_DIR:
versionCode 67, APK 134,453,298 bytes, sha256
f444c8879e0adaa3b3827cc69f776d2b5e1ed6dbc95e938
a7f74599d4b7a08d8, signer SHA-256 175b1863...
unchanged, readelf sweep clean on all six
libraries; feed verified by HTTPS read-back of
version.json and the full APK (bytes and sha256
match). Parity row KG6 closed by this release;
the ledger's open count goes 77 to 76. NG10
stays open: R3b (0.36.24) and R5 (0.36.25)
remain in the wave.

2026-12-25 (0.36.22 shipped): landed by the PR
flow: judge verdict PASS with receipts on PR #11
(comment 8058311791), marked ready, squash merge
79afff3, branch deleted. Combined-tree gates:
cargo test --workspace 1,333 passed, 0 failed;
clippy and fmt clean. Published from the merged
tree built on ubuntu-server with a private
CARGO_TARGET_DIR: versionCode 66, APK
134,432,818 bytes, sha256 6a868d67a6f2d404c6bb
245b53af94758f542035c1b64280bf9da7d73bb8b5dc,
signer SHA-256 175b1863... unchanged, readelf
sweep clean on all six libraries; feed verified
by HTTPS read-back of version.json and the full
APK (bytes and sha256 match). Parity row P6
closed by this release (added and closed in the
same release, so the ledger's open count stays
77).

2026-12-24 (0.36.22): chat file attachment is
real. The plus sheet's "Any file" row no longer
opens the stale Phase 6 slot page; it opens the
system picker, and FileImporter routes the pick
on the original's shape: a photo takes the photo
path, a PDF is read through the documents module,
a text-like file is read as UTF-8 under the
32,000 character inline cap, and anything else
is refused in the plain popup box. FileAttach
rides the content inline in the stored user
message as the original's headed fenced blocks,
and the bubble folds the blocks back into named
chips. Parity row P6 was added by this release
and is closed by it. Proof on a dedicated
emulator instance (captures 496 to 504): text
file and PDF answers used the files' own code
words, with the wire bodies logged verbatim;
oversize and unsupported files refused in plain
boxes; both sent messages re-rendered from
storage with named chips after a restart. Detail
and honest gaps in docs/DRIFT-0.36.22.md.
2026-12-25 (0.36.21 shipped): David's phone fixes,
the update download box and the top model pill.
Landed by the PR flow: judge verdict PASS with
receipts on PR #12 (comment 8057697809), marked
ready, squash merge 2adf300, branch deleted.
Combined-tree gates: cargo test --workspace
1,333 passed, 0 failed; clippy and fmt clean.
Published from the merged tree built on
ubuntu-server with a private CARGO_TARGET_DIR:
versionCode 65, APK 134,428,722 bytes, sha256
8e69736d422eff2ae316b43434c72ab87cb624148291
3500884cbc855e3fb675, signer SHA-256 175b1863...
unchanged, readelf sweep clean on all six
libraries; feed verified by HTTPS read-back of
version.json and the full APK (bytes and sha256
match).

2026-12-25 (0.36.20 shipped): landed by the PR
flow: judge verdict PASS with receipts on PR #10
(comment 8056845473), marked ready, squash merge
727f5d9, branch deleted. Combined-tree gates:
cargo test --workspace 1,333 passed, 0 failed;
clippy and fmt clean. Published from the merged
tree built on ubuntu-server with a private
CARGO_TARGET_DIR: versionCode 64, APK 134,424,626
bytes, sha256 372d72aa785618728eef9a547366d890
af31f237e1ba36829b2a43ebcc46dd73, signer
SHA-256 175b1863... unchanged, readelf sweep
clean on all six libraries; feed verified by
HTTPS read-back of version.json and the full APK
(bytes and sha256 match). NG10 stays open: R3,
R3b, and R5 remain.

2026-12-24 (0.36.20): NG10 release R2, the Anthropic
and Responses thinking wire fields. The remainder
audit found R1 had already ported the spec branches
and the per-attempt delivery seam; the one missing
piece was native_patch returning an empty patch for
the Anthropic and Responses kinds. Both arms are now
built in core/16-cloud-brain reasoning_defaults.rs,
shaped as the original's AnthropicProvider and
OpenAiResponsesProvider build them: adaptive thinking
with output_config effort (enabled on the deepseek
key, summarized display for Claude models), manual
budgets as budget_tokens, OFF as the disabled object
alone, and on the Responses wire the reasoning effort
with the auto summary and the encrypted-content
include (effort none rides alone). Proven at the
wire on the emulator against a fixture Zen door
whose models each speak one wire: opus-4-6 adaptive
at Low and disabled at OFF, 3-7 sonnet budget 4096
at Medium under a raised 8192 cap, o3 reasoning
effort high with summary and include, a BUDGET model
on the Responses wire sending no reasoning fields.
Drive C's listed path does not exist on the Zen
road (the Harness list never reads the door's
/models), so the reported vocabulary stands on its
unit tests and the custom path was driven instead;
one picker wording deviation on the gemini fixture
model is recorded in DRIFT-0.36.20. NG10 stays OPEN:
R3, R3b, and R5 remain.
2026-12-24 (0.36.19): the opening logo, David's
animated triangular 83 emblem as the cold-start
splash. Playback is MediaPlayer into a TextureView
(the platform VideoView captured pure black on the
test rig; the shipped path is the one proven
visible). Landed by the PR flow: judge verdict
PASS with receipts on PR #9 (comment 8055650089),
marked ready, squash merge e1f0df0, branch deleted.
Gates on the combined tree: cargo test --workspace
1,323 passed, 0 failed; clippy and fmt clean.
Emulator proof on the combined build (captures
481 to 489, each viewed): fade-up, shine crossing,
settled frame, Welcome offered after the opening,
tap skips to home, warm return does not replay.
Published from the merged tree built on
ubuntu-server with a private CARGO_TARGET_DIR:
versionCode 63, APK 134,420,530 bytes, sha256
af97ed2a545a0b3acb276012b6c594451056e53697fa58a5
5767f686cdddeaea, signer SHA-256 175b1863...
unchanged, readelf sweep clean on all six
libraries; feed verified by HTTPS read-back of
version.json and the full APK (bytes and sha256
match).

2026-12-24 (0.36.18): NG10 release R4, the reasoning
CEL evaluator crate. One new module,
core/28-reasoning-cel (package pa-reasoning-cel),
plus the workspace member line that carries it;
nothing calls the evaluator yet and no production
path is touched, so the app behaves exactly as
0.36.17 did. The custom reasoning editor (NG10
release R5) is its first caller. The plan's
build-or-adopt spike ran against cel-rust 0.10.0
and found three load-bearing bounds a wrapper
cannot enforce around it (parse recursion depth,
comprehension iterations, regex program size; its
parser aborts the process on deep nesting), so
the crate is the plan's pre-decided bounded
subset interpreter, with every bound a named
constant in the crate's config.rs and the
original's refusal strings kept verbatim. 44
crate tests green (corpus, bounds, merge, fuzz
style). Landed by the PR flow: branch
release/0.36.18 rebased onto the 0.36.17 base
(conflicts only in VERSION and CHANGELOG,
resolved by rule), judge verdict PASS with
receipts on PR #7 (comment 8023603319), squash
merge 18100e3. Combined-tree gates: cargo test
--workspace 1,323 passed, 0 failed; clippy and
fmt clean; combined APK built on ubuntu-server
with a private CARGO_TARGET_DIR. Sanity proof:
the emulator framework was down and got a full
restart; the combined build was installed,
dumpsys verified versionCode 62 before capture,
and capture 452 shows the app opening normally
on the home screen. Published from the merged
tree: APK 134,252,522 bytes against the
146,800,640 cap, sha256
f7726825677bb4aad404be9d0cc9054b5beab40b83e8f502df8b0c5a3594a4ec,
signer SHA-256 begins 175b1863 (unchanged),
readelf sweep clean on all six libraries. Feed
verified by HTTPS read-back: version.json fields
match and a full APK download matches on bytes
and sha256. NG10 stays open; R5 closes the row.
Detail in docs/DRIFT-0.36.18.md.

2026-12-23 (0.36.17): NG10 release R1, the thinking
ladder core. The 0.36.4 boolean is retired: an
8-level ladder (Off, Minimal, Low, Medium, High,
X-High, Max, Ultra) with the original's resolution
engine in core/16-cloud-brain (thinking.rs,
thinking_spec_table.rs, thinking_specs.rs,
reasoning_defaults.rs): per-model specs from the
models.dev catalog's reasoning_options and from
each door's own /models reporting, clamping that
never rewrites the stored pick, budget math with
the named settings (thinking_default_level "high",
thinking_answer_reserve_tokens,
thinking_default_output_tokens,
thinking_budget_min_default,
thinking_budget_max_default). Native wire fields
land for the chat road and the router hosts
(OpenRouter, Kilo), merged into the body in Rust
at build time; the ours-only reasoning exclude
shape and both Java post-build patch sites are
deleted, and the whole thinkingOff plumbing
(ChatEngine, ChatRunner, AgentRunner, Router) is
replaced by one resolve seam
(nativeProviderThinkingJson) that both runners
feed with the same effective stored level: Pal
seed, per-thread pick, global pick. Agent runs
now apply the Pal seed, fixing the pre-NG10
inconsistency where AgentRunner ignored Pal
thinking. Storage migrated on first read: global
true to "high", false to "off", per-thread "on"
to "high" and "off" to "off", old keys deleted;
the per-thread pick now lives on the ChatStore
thread record beside the model selection, with
the chosen-custom-level map stored empty for R5.
Pal storage re-shaped to the original's:
THINKING_LEVELS is the full ladder, thinkingCustom
is a name-to-name map, stored NG2 integer maps are
dropped on load with a note (they were never
consumed). Compaction summary calls resolve OFF:
the core's compact action carries "thinking":
"off" (pinned by a test) and AgentDriver runs the
summary step with the engine level set to "off".
The step-0 llama.cpp spike came back Branch B
(no bindable thinking seam in the pinned build),
so local models get spec, resolution, and display
only, with the picker's honest engine line kept;
the local wire effect is cut to remainder release
R3b and NG10 stays OPEN. The Anthropic and
Responses family spec branches are in (the
resolver takes the wire from day one) but those
wires carry no thinking fields until R2, as
today. NG10 stays OPEN; R2 (Anthropic and
Responses fields), R3 (Gemini), R3b (local
binding), and R5 (custom editor) remain.
Shipped through pull request #8: branch
release/0.36.17 (pinned pair base 52fb078,
head e69b325), judge verdict PASS with
receipts posted on the PR, squash merge
6787dc1, branch deleted local and remote,
feed published from the merged tree. The
proof drives (captures 418 to 451, full
record in DRIFT-0.36.17) found and fixed
four defects: the picker thinking row in
both its forms, the per-thread migration
not updating the caller's copy, and the
catalog lookup's missing suffix rule (the
original's ModelsDev.entry rule; exact
matches still win, three unit tests pin
it). Drive 4, the router host, is recorded
in DRIFT as not proven for an environmental
reason: the TLS fixture CA could not be
made trusted inside app processes on this
emulator, and the four expected wire
shapes are named there for the first
healthy rig. 1,279 workspace tests on the
merged head, fmt clean, clippy exit 0 with
only the standing warnings, javac 348
classes, readelf sweep clean on six
libraries, signer unchanged. The APK was
built on ubuntu-server from the merged
tree with a private cargo target dir, and
the publish ran release.sh's upload and
HTTPS read-back verification steps from
this VM against that build, full APK hash
match. APK 134,252,522 bytes against the
146,800,640 cap, sha256 begins 6eac304d.
The parity ledger is unchanged by R1
(NG10 was already counted open; it stays
open for R2, R3, R3b, and R5).
2026-12-23 (0.36.16): the onboarding marks,
shipped through pull request #3: branch
release/0.36.16, built and proven in parallel,
held at the numeric-order merge gate until
0.36.13, 0.36.14, and 0.36.15 had merged, then
rebased onto the merged 0.36.15 line (pinned
pair base 52b0984, head 62a69fc; conflicts only
in VERSION, CHANGELOG.md, and the ledger count
line, resolved by rule), judge verdict PASS
with receipts posted on the PR, squash merge
45cadf7, branch deleted local and remote, feed
published from the merged tree. NG38 and NG39
close; the ledger open count goes 79 to 77,
recomputed from the ledger itself (77 rows
carry status OPEN). Two named marks in
UiSettings: onboarding_done, written by an
OnboardingActivity.finish() override on every
first-run exit (pick-only mode never writes
it), and model_seen, written the first time a
model file matches the catalog inside
hasAnyModel() and read first on later calls.
The HomeActivity gate reads the marks first; a
genuinely new user with no mark, no model, and
no provider is still offered onboarding.
Proof: the branch drive (captures 386 to 392,
full record in DRIFT-0.36.16) covers the whole
matrix, including the NG39 byte-count case and
its control, and a combined-tree sanity
re-proof (captures 414 to 417) re-ran the
headline cases on the exact tree that merged,
with the installed build verified as
versionCode 60 by dumpsys before capturing:
fresh launch offers Welcome, the skip walk
lands home with onboarding_done true in the
persisted store, force-stop and relaunch stay
home on a byte-identical frame, and pm clear
restores the Welcome offer. 1,240 workspace
tests on the combined tree, fmt clean, clippy
exit 0 with only the standing warnings,
readelf sweep clean on six libraries, signer
unchanged. The APK was built on ubuntu-server
from the merged tree with a private cargo
target dir (this VM OOM-kills the fat-LTO
link), and the publish ran release.sh's
upload and HTTPS read-back verification steps
from this VM against that build, full APK
hash match. APK 134,150,122 bytes against the
146,800,640 cap, sha256 begins 17e60776.

2026-12-23 (0.36.15): U1, restrictive Pal tool
sets, shipped whole through pull request #6:
branch release/0.36.15 off the 0.36.11 line,
rebased onto the merged 0.36.13 and 0.36.14
lines when the queue cleared, judge verdict
PASS with receipts posted on the PR, squash
merge e9257f2, branch deleted, feed published
from the merged tree. U1 closes; the ledger
open count goes 80 to 79. A Pal's tool set is
restrictive now: when a Pal names its tools,
the agent loop and the plain-chat loop get
exactly the named families, intersected with
what exists and is approved, and nothing more.
Every install site was enumerated with file
evidence and intersected (DRIFT-0.36.15): the
Java selection mask in AgentRunner and the
core begin scrub in nativeAgentBegin on the
agent loop (the scrub runs after the begin
preps, so resume-reinstated families are
intersected too, and a restricted family loses
its begin flag, its charge entry, and its
family-only keys), and the offer and the
runner in pa_pals on the plain-chat loop,
where the skills family governs skill_view.
Stored "none" still means no restriction, so
the built-in Pals are unchanged. The approvals
ladder and the BLOCKED floor are untouched;
restriction only removes tools. Proof on the
emulator against a scripted stub door, run
before the rebase (captures 393 to 405) and
again on the combined tree (captures 411 to
413, installed build verified as versionCode
59 before and during): a chat-tools-only Pal
was offered exactly the eight chat tools and
its Write call was refused and recorded with
no file created; the same task under Aide
wrote the file; a workspace-only chat Pal
lost skill_view while its own knowledge
search answered; a skills chat Pal kept
skill_view. 1,240 workspace tests on the
combined tree (1,181 on this VM and 59 for
the two heavy crates on ubuntu-server from
the identical tree; this VM's disk quota
cannot link those two test binaries), fmt
clean, clippy exit 0 with two pre-existing
suggestion warnings in other lanes' files
named in the verdict, readelf sweep clean,
signer unchanged. The APK was built on
ubuntu-server from the merged tree with a
private cargo target dir (this VM OOM-kills
the fat-LTO link). APK 134,150,122 bytes
against the 146,800,640 cap, sha256 begins
a64fcb8b.

2026-12-23 (0.36.14): the skills cluster, shipped
whole through pull request #5: branch
release/0.36.14, judge verdict with receipts posted
on the PR, squash merge, branch deleted, feed
published from the merged result. NG19 to NG23
close together, and U20 and U22 settle with them;
the ledger open count goes 87 to 80. Playbooks
carry support files now (references, templates,
scripts, assets), read in full through skill_view,
with bundled scripts runnable through the shell
under its new skill-folder carve-out. Workspace
playbooks live in .harness/skills and win over
your copies, which win over the built-ins; pins
are keyed by name plus source. The compatibility
layer expands the skill variables, fills slash
arguments, defers inline shell to a placeholder
(David's ruling: an allowed-tools list is data,
never an approval), and inlines @path files. Each
skill has an enable switch, a category, and the
two invocation flags; skill_manage speaks create,
patch, and delete, and agent-written skills land
live. All eleven bundled playbooks converted to
the adopted Agent Skills shape, the eleventh
being the new capability router: it routes a
situation across skills, tool families, and
connected accounts from the real registries,
reads full definitions before describing them,
and names the decision points. Proof on the
emulator, captures 406 to 410 plus the stub drive
log: support reads, bad-path refusals, the script
run, the shell fences, variable expansion, the
index rules, both router situations, the rename
appearing in the route with no router edit, and
the manage strings all passed; the workspace
precedence and the note inlining first failed on
fixture files the app could not read (SELinux
labels from an earlier install instance, DRIFT
0.36.14), and precedence passed after the
relabel. The on-device note inlining after the
relabel was not re-captured and stands as a proof
remainder. Workspace tests 1,229 passed, 0 failed
on the rebased tree.

2026-12-23 (0.36.13): the picker and top bar
release, David's calls from his phone screenshots
of 2026-12-22. Landed through pull request #4:
branch release/0.36.13 off the 0.36.12 merge,
judge verdict PASS with receipts posted on the
PR, squash merge fdc999e, branch deleted, feed
published from the merged tree. The Thinking
switch now lives on the current model's card in
the model picker (a divider, then the thinking
row inside the card); the 0.36.4 code behind it
(thinkingValue, writeThinking, refreshThinkingRow,
the UiSettings pair) is unchanged, so the This
chat and All chats scoping works exactly as
before. The picker's bottom section is deleted
whole: the scope summary line, the current model
name and provider row with its details button,
and the Current model button; the sheet ends with
the options row. Both top bars are compact: 40 dp
tall, 36 dp buttons scoped to the bars, and the
model name rides in the same pill on the home
screen and the chat header; UiTheme.ICON_BTN
stays 44 everywhere else, the composer included.
Proof on the emulator, captures 386 to 392: the
switch on the current card with no bottom
section, the flip with the sheet staying open,
persistence across a reopen, the home pill naming
the picked model, and the Code chat header pill
against capture 313's old bar. Two honest items
ride in DRIFT-0.36.13: the This chat thinking
flip was not driven end to end (the shared
emulator was taken over by a parallel crew
mid-drive; the write path is the unchanged code),
and the wire-level reasoning proof rests on
0.36.4's. 1,182 workspace tests, fmt and clippy
clean, full-tree javac clean on the branch and on
the judge's test-merge, readelf sweep clean,
signer unchanged. The APK was built on
ubuntu-server from the merged tree (this VM
OOM-kills the fat-LTO link); the first merged
build failed on a shared cargo target dir that a
parallel crew's tree had rebuilt under it, and
the shipped build used a private target dir.
APK 133,920,746 bytes against the 146,800,640
cap, sha256 begins d1e55285.

2026-12-23 (0.36.12): parity batch 3, shipped
whole through pull request #2: branch
release/0.36.12, judge verdict with receipts posted
on the PR, squash merge f575def, branch deleted,
feed published from the merged result. NG9 replaces
the separate Kilo and Pollinations presets with one
built-in Harness provider. Its pooled shape keeps
Kilo's free tool-capable models in pool order, puts
the Pollinations model last, refreshes and caches
the Kilo list, falls back to the two named pool
models when the cache tag does not match, strips
keys and Zen headers on pooled requests, borrows a
saved OpenCode key for Zen requests, and pins each
Zen model to the first wire shape that answers:
chat, Anthropic, or Responses. A 2xx probe body
carrying an embedded error is rejected. NG11 adds
custom model IDs from the picker: the dialog stores
the trimmed ID, an optional reasoning flag, and a
custom mark; customs sort first, merge with fetched
rows without losing that mark, select at once when
added, persist across relaunch, and can be removed.
Proof on the emulator, captures 356 to 385: every
NG9 and NG11 drive step passed against a fixture
server, including refresh and cache restore, tag
corruption fallback, pooled routing for both doors,
wire probing and pin survival across relaunch,
error-body rejection, the all-wires-down path, the
exact Zen gate wording, sanitizing back to a pooled
model, custom add and select, chat under a custom
ID, re-add ordering, and removal. The proof caught
one integration defect before merge: the Add
Provider rows for Kilo and Pollinations still named
the removed preset IDs; both now open the Harness
form, verified live. The ledger closes NG9 and
NG11 and opens NG38 and NG39 from the onboarding
investigation, so the open count stays 87. The
skills cluster inputs David settled, the Agent
Skills format decision and the capability router
over skills, MCPs, and tools, are recorded in
DRIFT-0.36.12 as binding for the batch that takes
NG19 through NG23; no format conversion was done
here. 1,182 workspace tests passed with 0 failed,
fmt clean, clippy clean of code warnings, no-secret
grep clean, readelf sweep clean on all six
libraries. Built on ubuntu-server (this VM
OOM-kills the fat-LTO link) and published by
replicating release.sh's upload and read-back steps
exactly: the published APK is 133,924,842 bytes
against the 146,800,640 cap, sha256
e807421148a1319b1bf4d42bfbeb7971baa766a2b928ce786916b800cffbd547,
signer 175b1863 unchanged, feed verified by HTTPS
read-back of version.json and a full APK download
matching bytes and hash.

2026-12-23 (0.36.11): run survival, shipped whole
through pull request #1, the first release landed
under the PR flow David ordered the same morning:
branch release/0.36.11, draft PR at branch start,
judge verdict with receipts posted on the PR, squash
merge 3ffc191, branch deleted, feed published from
the merged tree. The record is the run now: a step
heartbeat (run_heartbeat_ms, default 5000) names the
current step and its start in the run record, the
run bar reads "Working, step N, for Xs", a startup
ownership sweep marks ownerless active records
interrupted with the last step named (paused records
deliberately not swept), no record settles done
without a terminal report, and resume carries the
full tool ledger, plan proof, and the compaction
count so finished steps never run twice. Children
fields and the parent gate ship in the record layer;
no child-spawning mechanism exists yet, so they are
proven by compile and code read, stated in
DRIFT-0.36.11. The timeout audit removed every kill:
the Bash deadline, the ToolHost timed wait, the
global timeouts on read URL and all six forges, the
router first-token watchdog (a notice now), the
transcription global, and the provider stream idle
kill; twenty rows dispositioned in DRIFT. The
updater keeps a persisted state record: a re-check
during a download reattaches instead of re-offering,
and the popup and the Settings Updates row show a
real progress bar with percent and MB through
downloading and verifying to the installer handoff.
The compaction livelock guard counts compactions
landing with no new tool result and no new write
between them and fails the run at
compaction_no_progress_limit (default 3) with the
reason in its record. Proof on the emulator,
captures 312 to 355: the kill test (interrupted at
step 2, Write executed exactly once across the run
pair, resumed record pointing back), three 45 second
Bash sleeps running full length past the removed
deadline, the updater rotation drive (popup at 20
percent, Settings row mirroring, bar advanced after
rotation), and the livelock drives. The proof caught
two real defects, both fixed on the branch and
re-proven: resume did not reinstate tool families
(696ed1c in the core, b21703a in the Java driver),
and the failed record's compaction count disagreed
with its own message (09342c5). One named remainder:
the UI stop does not cut an in-flight Bash command;
the record settles stopped truthfully after the
command ends, and the stop-token plumbing is
recorded in DRIFT for David to pull forward. 1,133
workspace tests, fmt clean, clippy clean of new
findings, secret scan clean. Built on ubuntu-server
(this VM OOM-kills the fat-LTO link): the published
APK is 133,834,730 bytes against the 146,800,640 cap,
sha256 4b86d13e4612143361dfa54d5bcaa6ed44c4f09776708c46923406b1a2acec3c,
signer 175b1863 unchanged, readelf sweep clean on
all six libraries, feed verified by HTTPS read-back
of version.json and a full APK download matching
bytes and hash.

2026-12-23 (0.36.10): the documents release,
David's own build pulled forward by his orders of
2026-12-22 (parser built in, both engines, and PDF
writing too). One new module, core/27-documents:
pdf-inspector classifies, unpdf extracts text and
page images, sceptre (tract) is the only OCR,
oxidize-pdf writes. The Pal editor's knowledge
import now routes text, PDF, and photo picks
through it at the KG1 caps, which closes the PDF
remainder DRIFT-0.36.7 recorded against KG1 (the
ledger row carries the note; the open count stays
87, KG1 was already closed). MakePdf is the sixth
workspace tool, world-acting, off by default,
approval-fenced like Write. The OCR models
(98,198,655 bytes) auto-download after install
with SHA-256 verification against the settings
pins; on the proof rig they were in place and
hash-exact on the first launch. The feed cap is
raised to 146,800,640 bytes (140 MiB) in
release.sh at David's 2026-12-23 call; the APK is
133,797,866 bytes. Proof on the emulator, captures
303 to 311: a text PDF imported and answered from
with its citation, both plain refusals
(password-protected, and a marked page with no
extractable image), the MakePdf run and the
read-back of its own PDF with matching text. Two
honest items ride in DRIFT-0.36.10: the proof
drive caught a real staging defect (OCR temp
images staged in the process temp dir, which
Android refuses; fixed to a stage folder inside
the models dir, rebuilt and re-proven), and OCR
recognition returned no text on the x86_64
emulator running the aarch64 build under ARM
translation, at both canvas sizes, peaking near
2.3 GiB PSS, while the identical module code,
models, and fixture run natively return the full
page text (server probe, capture 311). Recognition
on real ARM hardware is an open phone proof.
1,126 workspace tests, clippy and fmt clean,
readelf sweep clean, signer unchanged. The APK
was built on ubuntu-server (this VM OOM-kills the
fat-LTO link) and published through release.sh's
publish and verification steps; DRIFT-0.36.10
records the substitution.

2026-12-22 (0.36.9): parity batch 2 lands, the
second release of the parity campaign
(docs/PARITY-LEDGER.md). Seven ledger items close:
P2, P3, P4, P5, NG7, NG8, and U3; the ledger goes
from 94 open build items to 87. U1's remainder
stays open on purpose: making a Pal's tool set
restrictive rather than additive reworks the
keyword installs across every family and is its
own build, as batch 1 recorded; DRIFT-0.36.9.md
carries the reasoning. P2 rewrites the five stale
Settings rows as honest pointer pages (Chat
settings, Coding, Live Mode, Background &
notifications) or real doors (Web search opens
Chat tools), and the Updates row subtitle now
follows the configured feed door (capture 299
reads "Check pulse.itak.live for a newer build").
P3 gives the Context & limits sheet real Context
and Recovery tabs: per-chat pinned instructions
(a new standing part in the agent loop's lead,
charged from content and shed whole under
pressure), a saved summary override, and a
Remove older context cutoff, all saved with the
thread; the Recovery tab wires the real global
auto-continue switch and drops the false resume
prompt furniture, with the original's per-chat
recovery store recorded as a remainder, not
claimed. P4 removes the on-device voice pill:
the road is not offered until it exists. P5 makes
core/17-local-api's own docs say it is the
Phase 15 placeholder (the same correction in
PLAN.md's module map). NG7 builds the Chat-mode
empty state at the original's fidelity: Pal name,
description, avatar, and starters that send, or
four defaults that prefill; Code home unchanged.
NG8 and U3 land as one surface: message search
in the Rust thread store with the original's
word-prefix mode and Contains text mode, and the
drawer's Messages section with 180-character
highlighted snippets; tapping a hit opens the
thread scrolled to the message. Emulator proof
captures 280 to 301, each viewed. Gates: 1,112
workspace tests green (1,099 at 0.36.8, plus 13
new), fmt and clippy clean of new findings, the
readelf sweep clean on all six libraries, signer
unchanged (SHA-256 begins 175b1863), APK
104,093,674 bytes under the 104,857,600 feed
limit, sha256 (the published build)
b6332902343f5161d9b2cc5766f98dba6c70a40f6e618cf66ca8d408a4ae092e.
Two observations ride in DRIFT-0.36.9: the
ContextSheet has always keyed itself to the
newest thread rather than the open one (pre-batch
behavior, left alone), and the emulator's fresh
0.36.9 install opened on the Welcome screen, the
standing onboarding sighting again.

2026-12-22 (0.36.8): the releases feed moves to
David's own server, at his settled call. A static
door on ubuntu-server serves the feed at
https://pulse.itak.live/feed/ (an nginx container
named alpha83-feed behind the existing Traefik,
files at /home/server/alpha83-feed/files/, range
requests and the APK content type verified). The
app change is the feed_url default in 01-config
plus its stored-default migration in store.rs,
in the 0.29.0 identity shape: a settings file
carrying the old GitHub address untouched loads
with the new server address, and a hand-set
address is respected (two new store tests, 57
config tests in all). release.sh now publishes
to the server door: scp the APK first and
version.json last, chmod 644, then read both
back over HTTPS and verify byte counts and the
SHA-256 before calling it published. 0.36.8
itself shipped from BOTH doors: the GitHub feed
(releases commit bd253a9) so builds still
looking there receive the switch, and the
server door. From here on, releases publish to
the server door and the GitHub feed stays
frozen at 0.36.8 as the bridge. Gates: 1099
workspace tests, clippy and fmt clean (the one
pa-pals suggestion predates this build), readelf
sweep clean, signer 175b1863, no-secret grep
clean, APK 104,060,906 bytes, still under the
104,857,600 feed limit, which stays until a
later release raises it on purpose. Emulator
proof, captures 270 to 279: a fresh 0.36.7
install was offered 0.36.8 from GitHub on its
first check and installed it; the feed
container's access log then shows that same
install polling /feed/version.json on the
server door (log excerpt saved as capture 276's
companion file); and a staged 0.36.9 test build
published only to the server door was offered
and installed, after which the door was
restored to 0.36.8 and verified. Known
leftovers, recorded in docs/DRIFT-0.36.8.md:
the Settings Updates row subtitle still says
"Check GitHub Releases", and the emulator's
onboarding-after-update sighting from
DRIFT-0.36.5 recurred. David's phone is the
closing proof.

2026-12-22 (0.36.7): the parity campaign's
batch 1, the Pal cluster, closes ledger items
NG1 to NG6 and KG1. Pals carry the original's
full profile (avatar, description, persona,
thinking, capabilities, memory mode, shared
history, starters, knowledge files, skill
snapshots) at the original's caps; the user
library caps at 24. Threads created from a Pal
carry palSnapshot, and plain Chat gains a tool
step loop (ChatAgentLoop) so a Pal's knowledge
tool (search_agent_knowledge, passages of
1,400 chars stepped by 1,200, citation format
matching the original) and its snapshot skill
tool run inside chat. U1 partly closed: memory
and skills are registered families and a run's
approval rung takes the Pal strictness floor;
the restrictive tool set half stays open.
Proof on the emulator against a scripted stub
door, captures 264 to 269: knowledge answer
with citation, snapshot answering after an app
restart, Duplicate independence, and the cap
refusal popup. One editor defect (new Pal
capability defaults) was caught by the proof
and fixed before release. Gates: 1,097
workspace tests, clippy and fmt clean, readelf
clean, signer 175b1863, APK 104,060,906 bytes.
Ledger: 94 open build items remain.

2026-12-22 (0.36.6): Phase 17 lands. Output
rules are enforced by the harness now: the
new core/26-output-rules module filters
completed assistant prose at the store seam
(chat replies in ChatRunner, run text and
summary in AgentDriver.settleFinished), so
em dashes and double hyphens become commas
or periods in prose while code, links, and
paths stay byte-identical. Speech reads the
stored filtered text. Settings
output_rules_enabled and
output_rule_no_em_dash, both default on,
with switches on the Voice & speech screen.
Same cycle, at David's order: the keystore
password is out of the tracked files
(build.sh and SIGNING.md carried it) into
~/workspace/phone-agent-rust/keystore-password.txt
(600, outside git); the scripts read it
there and fail closed without it; no
rotation, and the value remains in git
history, recorded in the DRIFT. Gates:
1079 workspace tests, clippy and fmt clean,
readelf sweep clean, signer 175b1863,
APK 103,970,794 bytes. Emulator proof
captures 259 to 263: filter on renders
clean prose with the code block and URL
byte-identical (stored text byte-compared),
master off renders the dashes back, speech
seam shown handing the stored text to the
TTS engine. Detail in docs/DRIFT-0.36.6.md.
David's phone is the closing proof.

2026-12-22 (0.36.5): the drift sweep's two live
defects, fixed at David's pick. PLACEHOLDER #1:
Code runs charged for standing parts that never
rode. The session assembly now takes the content
itself (memory recall and playbook as text on
BeginInput, no token counts from the shell), derives
each charge from that content, cuts the content
itself when a shed lands (line boundaries, zero
drops the part whole), and builds the lead system
message from the five parts in order. Skills index
and memory recall ride real and charged; playbook
rides the same path; perception charges zero at
begin by construction and enters per look as tool
results. Session tests now fail any charged but
unsent standing part. NEW GAP #34: the updater
verified byte count and package parse only.
version.json gains a sha256 field (release.sh
computes it), the updater fails closed before
download when it is missing, compares the
downloaded file's streaming SHA-256 and its
runtime-read signer certificate against the running
app's own signer, re-verifies at install, and
refuses with a plain-words popup, file removed.
Gates: 1063 workspace tests, clippy and fmt clean,
readelf sweep clean, signer 175b1863, no-secret
grep clean, APK 103,958,506 bytes. Emulator proof
captures 253 to 255: the stub's logged Code run
body carrying the skills index and the seeded
recall exactly once, the fingerprint refusal
popup, and the wrong-signer refusal popup, the
updates folder empty after each. The clean-offer
drive against the real feed landed after publish:
0.36.4 read the new feed (sha256 field and all),
offered 0.36.5, downloaded it, and the system
installer completed the update to versionCode 49
(captures 256 to 258).
Detail in docs/DRIFT-0.36.5.md. David's phone is
the closing proof.

2026-12-22 (drift sweep): a fresh full drift sweep
against the original AndroidHarness is filed as
docs/DRIFT-SWEEP-2026-12-22.md: 76 MATCH, 44 KNOWN GAP,
37 NEW GAP, 5 PLACEHOLDER IN OURS, 18 OURS AHEAD,
16 EXTRA WORK IN OURS, 29 UNREAD. No code changed.

2026-12-22 (0.36.4): the top bar lets go of
three buttons, at David's order from his
own marked-up screenshots. The GitHub
shortcut and folder buttons are gone from
both top bars (chat and home): sign-in
still lives in the QuickMenu and Settings,
and the folder button only ever opened a
stale Phase 5 placeholder, now gone with
it. The Thinking pill, its placeholder
popup, and the QuickMenu's fixed "Thinking
· On" row are removed; the model picker's
footer owns the control now, a switch that
scopes like the picker (All chats global,
This chat per-thread override, in
UiSettings) and is wired for real: resolved
per chat onto the engine's remote
providers, thinking off adds
"reasoning":{"exclude":true} to API
request bodies and thinking on leaves
bodies byte-identical. The on-device
engine still manages its own thinking.
Gates: 1056 workspace tests (no Rust
changed), clippy and fmt clean, readelf
sweep clean, signer 175b1863, no-secret
grep clean, APK 103,954,410 bytes.
Emulator proof captures 245 to 252: both
top bars bare of the three, the QuickMenu
without the row, the picker switch on and
off, the stub's logged bodies with and
without the reasoning field, and the
sign-in list reached from the QuickMenu.
Detail in docs/DRIFT-0.36.4.md. David's
phone is the closing proof.

2026-12-22 (0.36.3): dictation robustness.
David dictates about 98 percent of his
input and his speech to text scrambles
words regularly, so the harness now treats
his words as transcripts by standing
instruction. The named behavior
DICTATION_ROBUSTNESS is two settings in
01-config: dictation_robustness_enabled
(default on, named opt-out) and
dictation_robustness_block (the standing
text, 793 characters, 199 tokens). On the
agent path, AgentSession::begin staples the
block into the run identity after the armor
line, so the assembly charges it (identity
189 tokens off, 388 on, under the 400 cap)
and it rides the lead system message. On
the plain Chat path, audited this build to
close the 0.36.2 open check, the block now
rides the chat lead system entry through
Core.nativeDictationBlock and
ChatRunner.applyDictation, after the
thread prompt, memory recall, and skills;
the agent identity core itself stays
scoped to agent runs, as its settings doc
has always said. The Voice and speech
screen carries the switch. Scripted drives
with David's 11 real garbles pin the
machinery (stay on task; one question and
no tool before the answer). Gates: 1056
workspace tests, clippy and fmt clean,
readelf sweep clean, signer 175b1863,
no-secret grep clean. Emulator proof
captures 237 to 244: stub full-body logs
show the block in a Code run body and a
plain Chat body with the switch on, and
absent (identity still riding) with it
off; one live Kilo free sample read "pool
request" and "ypdate" correctly with no
clarifying question. Full record:
docs/DRIFT-0.36.3.md.

2026-12-22 (0.36.2): the app states what it
already knows, and the standing context
actually rides. A new workspace snapshot
(core/25-tools-workspace snapshot.rs,
app-side, no model) reports exists,
file_count, total_bytes, and top-level
names under two named settings
(workspace_snapshot_max_entries 5000,
workspace_snapshot_names_cap 8), exposed
as Core.nativeWorkspaceSnapshotJson with a
one-line statement ("Workspace: empty, no
files yet", "Workspace: 2 files:
index.html, notes.md"). The explore card
(and only the card, flagged
EXTRA_FROM_EXPLORE_CARD) on an empty
workspace now stops before any run starts:
no runner start, no run record, no model
call, just the card text and one plain
message saying the workspace is empty and
how to fill it; the check fails open. The
snapshot line also rides in every Code
run's environment, charged against the
existing environment budget. The headline
under the hood: AgentSession::begin used
identity, environment, and skills_index
only as budget inputs and never sent them;
they now ride as the run's lead system
message, with a dedupe guard for resumed
runs, so the standing identity and skills
index reach the model in agent runs for
the first time (the plain Chat path was
not audited). Gates: 1049 workspace tests,
clippy and fmt clean, readelf sweep clean,
signer 175b1863, no-secret grep clean.
Emulator proof captures 225 to 236: the
first run's Drives 2 and 3 failing on
missing "Workspace:" text is what exposed
the standing-context defect; after the
fix, Drive 1 stopped with the stub count
unchanged, Drive 2's lead message carried
the seeded two-file line, Drive 3's the
empty line. Detail in docs/DRIFT-0.36.2.md.
David's phone is the closing proof.

2026-12-22 (0.36.1): three fixes in the tool
card and run record surfaces, all found by
the 0.36.0 emulator proof. Result paths
print workspace relative again (the strip
missed when the configured root and the
canonical root spelled the same folder two
ways, and the fallback dropped the leading
slash). A call that parks for approval is
recorded exactly once: the Java runner
applied the decision action's prelude
twice, once in the command method and once
in the driver, and now applies each action
object's prelude once under the lock. A
folded group opens the records it folds:
RunRender's per-name index replaces the
positional cursor that starved any group
behind an event of a different name. Gates:
1038 workspace tests, clippy and fmt clean,
readelf sweep clean (six libraries), signer
175b1863, no-secret grep clean, APK
103,933,930 bytes. Emulator proof captures
215 to 224: one Bash card in the Drive A
thread, the Read record inside its sheet
in Drive B. Detail in docs/DRIFT-0.36.1.md;
the findings are also recorded as the
addendum in docs/DRIFT-0.36.0.md. David's
phone is the closing proof.

2026-12-22 (0.36.0): the workspace tool family
and the release profile size fix. New crate
core/25-tools-workspace gives the model five
tools rooted in the workspace folder under the
app files dir: Glob and Read (read-only, ship
on), Write, Edit, and Bash (world-acting, ship
off, turned on in the Tools screen, every call
behind the approvals ladder). Every path must
resolve inside the root; escapes are refused
with the reason on the card, and Bash runs
/system/bin/sh in the folder behind a pre-run
scan that is a guard rail, not a sandbox, and
says so. core/07-agent-loop gained the honesty
rule for text-announced calls: a final reply
that announces a "Tool call: Name" block for a
tool the run did not offer now carries the
plain line naming what did not run, instead of
closing as a clean success. The feature grew
libphoneagent.so by 207,416 bytes and the
first APK came in 22,506 bytes over the feed
limit; the fix is a workspace release profile
(fat LTO, codegen-units 1, opt-level held at 3),
bringing libphoneagent.so from 7,529,632 to
6,582,488 bytes and the APK from 104,880,106 to
103,933,930 bytes, 923,670 under the limit.
Gates: 1035 workspace tests, clippy and fmt
clean, readelf sweep clean (six libraries),
signer 175b1863, no-secret grep clean, host
smoke under the new profile SMOKE OK against
the real SOMPOA model. Emulator proof against
a stub door, captures 203 to 214: Glob listing
exactly the three seeded files, a Write then
Read round trip verified on disk through adb,
the honesty line shown word for word for a
text-announced Grep, and a Read of
../secret.txt refused on its card. Edit was
not driven live. Detail in docs/DRIFT-0.36.0.md.
David's phone is the closing proof.

2026-12-21 (0.35.0): the hero is David's actual
artwork again, at his call ("No I'll just use this
image", 2026-12-21, after the 0.34.0 side-by-side).
A hero-resolution silhouette cutout of the new
artwork was generated by the icon method (new
script app-android/icon-gen/
generate_hero_from_art.py): the emblem measures
1056 by 968 px on a 1728 px transparent canvas at
the icon master's placement fractions, shipped as
res/drawable-nodpi/hero_emblem.webp (WebP lossy
quality 90 with alpha, 71,886 bytes; PNG was
699,574 and would not fit the feed headroom).
HeroEmblemView decodes it and draws the bitmap as
one piece, restoring the 0.28.0 whole-emblem
motion: stepped idle and working pulses, voice
detents scaling and lifting the emblem, tap
compress; every gate and signature unchanged.
EmblemTwin stays in the tree complete, unused by
the hero, parked not removed. Gates: 992 workspace
tests, clippy and fmt clean, readelf sweep clean
(six libraries), signer 175b1863, APK 104,671,210
bytes. Emulator proof, captures 200 to 202: the
workspace home with the real artwork as hero, the
voice-hold frame measured larger and lifted
against rest (321 by 295 against 307 by 282 on
the proof view), and the drawer icon unchanged.
The temporary proof activity was removed before
the release build and the shipped dex carries no
trace of it. Detail in docs/DRIFT-0.35.0.md.
David's phone is the closing proof.

2026-12-21 (0.34.0): David's new logo (his words
"The new logo", artwork 10464_12_fvb4.jpg: the
armored emblem with a big silver 83 set into the
center plate). The launcher icon was re-cut from
the new artwork by the 0.20.0 silhouette method at
the outgoing icons' measured placement fractions,
so the on-screen size is unchanged; the generator
is saved at app-android/icon-gen/
generate_icon_from_art.py. The 83 is legible in
the 108 px mdpi foreground and every larger asset,
and NOT in the 48 px mdpi legacy fallback (the
digits blur into one blob there; no current phone
draws that file). The hero vector twin gains two
pieces, digit_8 and digit_3 (21 to 23 pieces),
drawn over the center plates from contours
measured off the artwork's silver mask (marching
squares, Douglas-Peucker, mapped through the
silhouette box; digits span emblem x 354 to 645,
y 522 to 705, gap 20.5, centroids (421.5, 613.1)
and (586.0, 613.2)); they ride the center at
plate_center's spread weight (0.3) and voice rate
(0.45), no flare, silver graded over their own
span. Every motion contract is unchanged. Gates:
992 workspace tests, clippy and fmt clean, readelf
sweep clean (six libraries), signer 175b1863, APK
104,597,398 bytes. Emulator proof, captures 196
to 199: the drawer icon labeled Alpha83 with the
83 legible, the workspace hero with the 83 twin,
the side-by-side at rest (rest verified by pixel
measurement), and the voice-hold frame with the
digits riding the center. The temporary proof
activity was removed before the release build and
the shipped dex carries no trace of it. Detail in
docs/DRIFT-0.34.0.md. David's phone is the closing
proof.

2026-12-21 (0.33.0): one fix, proven on David's
phone that evening (app 0.32.0): every Code-mode
first message against his AlphaSi server door died
at context assembly. The door's window is unknown
to the app (AlphaSi is not in the models.dev
catalog), so the shell assumed 8,192, while the
cloud brain-class reserves (conversation 16,000 +
answer 8,192 = 24,192) were charged whole: floor
469 + 24,192 = 24,661 over the 8,192 window, and
shedding cannot touch the floor. The reserves are
window-aware now: each clamps in the assembly to a
named fraction of the effective window
(reserve_conversation_window_fraction 0.25,
reserve_answer_window_fraction 0.125), never below
its named minimum (256 and 128), and shrinks
further toward those minimums when the floor still
does not fit. David's case now charges 2,048 +
1,024 and the run starts; at a huge window the
class row still charges whole. Supporting changes:
context_min_window_tokens = 1024 names the smallest
supported window, both refusal shapes now tell the
user to pick a model with a bigger context window,
the assembly report carries the charged reserves,
and the unknown-window assumption moved from a
Java constant to the pa-config setting
assumed_window_unknown_tokens (8192, unchanged)
read through the agent config JSON. Gates: 992
workspace tests, clippy and fmt clean, readelf
sweep clean (six libraries), signer 175b1863, APK
104,585,110 bytes. Emulator proof, captures 192
to 195: the shipped 0.32.0 reinstalled against a
local stub door with an uncatalogued model
reproduces the refusal word for word (floor parts
474 on the emulator, reserves 24,192, window
8,192, zero model calls), and this build runs the
identical Code-mode card drive to a finished run
(Work summary 1/1, the stub's answer in the
thread, one model call). Detail in
docs/DRIFT-0.33.0.md. David's phone is the closing
proof: a Code-mode card tap against AlphaSi.

2026-12-21 (0.32.0): three fixes from David's
phone session (his phone still on 0.28.0). One,
the update installer failure: the root cause is
provenance, not the size check. His 0.31.0
download resumed a leftover update.apk.part from
an interrupted earlier update (0.29.0's head)
and appended 0.31.0's tail; the mixed file's
length matched the feed exactly, so the exact
size gate passed and Android refused the corrupt
file at install with
INSTALL_PARSE_FAILED_UNEXPECTED_EXCEPTION.
Fixes: the part file is version-bound
(update-{versionCode}-{expectedBytes}.apk.part)
and stale parts are deleted with a diagnostics
line before each update download; the engine
refuses an update whose expected size is
unknown; an oversized part is discarded and
restarted; the engine logs expecting, resuming,
complete, and stopped lines with byte counts;
and Updater verifies the finished file (exact
length, then PackageManager parse as this app's
own package) before the install prompt, deletes
a refused file, and shows plain words instead of
the raw installer error. The same parse guard
sits at the top of install(). Two, suggestion
cards send: the card text and the home composer's
first message now ride MainActivity.EXTRA_RUN_TEXT
and go through the real send path
(ChatRunner.send, or the agent run on a Code
thread) when the model is ready; the unread
EXTRA_DRAFT_TEXT handoff is deleted, and the
composer path no longer pre-saves an unsent
message. Three, the hero emblem is bigger: new
named setting hero_emblem_size_dp (default 192,
double the old hard-coded 96), read by the shell
through Core.nativeMultimodalConfigJson key
heroEmblemSizeDp; the twin and its motion
contracts are untouched. Gates: 987 workspace
tests, clippy and fmt clean, readelf sweep clean
(six libraries), signer 175b1863, APK
104,581,014 bytes. Emulator proof, captures
184 to 187: the home with the bigger emblem; a
card tap landing in chat with the card text as
the blue user bubble and a full reply under it;
and a local proof feed serving a right-size but
corrupt file, which downloaded, failed the parse
check, and was refused with the plain-words
status and the diag line "update file refused:
the file does not parse as an app package", the
updates folder left empty. Detail in
docs/DRIFT-0.32.0.md. David's phone is the
closing proof for all three, and note his phone
still runs the OLD updater: its first install of
0.32.0 rides the old code path, so if that
install fails the same way, the fallback is
handing him the APK directly.

2026-12-21 (0.31.0): brand-only rename, AlphaAide
to Alpha83, David's coinage (Alpha plus his birth
year). Inventory method: grep for AlphaAide and
ALPHAAIDE across the repo, every hit sorted into
changed, plumbing left alone, and fence items
listed in docs/DRIFT-0.31.0.md. Changed is the
user-visible brand only: launcher label, speaker
label, settings and About, guide, sign-in and
connector screens, notifications, and the standing
identity core. The identity core change is the name
only: the core went from 435 to 433 chars, the token
estimate is unchanged at 109, and the assembled
identity is 189 of the 400 cap (was 190; the two
fewer chars cross one rounding step of the assembly
estimate, recorded in docs/DRIFT-0.31.0.md). The store
upgrade chain is extended so installs holding
either earlier default core receive the Alpha83
core, while user-edited cores are untouched.
Plumbing left alone on purpose: package name,
signing key, update feed address, saved sign-ins
and keys, and the alphaaide://oauth scheme.

2026-12-21 (0.30.0): the vector twin hero, at
David's order ("Build the vector twin"). The hero
no longer draws his flat logo picture; it renders
EmblemTwin, a 21 piece named vector redraw of the
emblem (backing, base plate, ten armor plates
including the center hexagon and the lower center
plate split at the artwork's middle seam, six muted
steel inlays, three rim bands), living in
app-android/src/net/itak/phoneagent/EmblemTwin.java.
HeroEmblemView draws the pieces inside the exact box
the flat picture occupied (fractions measured off
the launcher foreground PNG's alpha box), keeps
every 0.28.0 contract (hero_motion_enabled, reduced
motion, setLevel and feedVoiceLevel, tap compress),
and adds per-piece motion: each piece shifts
radially from the emblem center by its own spread
weight times the pulse depth, rides the voice
detents at its own voice rate, and the flare pieces
(the two edge runs, the bottom chevrons) take a
brief white overlay as the level climbs. Geometry
was measured off the source JPG with a pixel
analysis (silhouette row profile, teal and blue
extents, silver density grid); the first eyeballed
drawing failed the side-by-side and was redrawn
from the numbers. Final measured match on capture
177: original 547x502, aspect 1.090; twin 537x494,
aspect 1.087. The rim's outer edge follows the
backing silhouette, so no backing border shows
outside it. Proof: captures 172 (real workspace
home), 178 (side-by-side), 179 (working frame from
the recording), 180 (voice sweep), and
hero-motion-0.30.0.mp4 (16 seconds; phases differ
in 20 to 24 percent of sampled emblem pixels, pieces
separating by different amounts). The temporary
TwinProofActivity proof surface was removed before
the release build. The launcher icon and all other
artwork uses are untouched. Flat fills cannot carry
the render's beveled shading; stated in
docs/DRIFT-0.30.0.md.

2026-12-21 (0.29.0): two fixes from David's first
real AlphaSi chat through his own server door. His
messages are blue now: ChatLog fills the user bubble
with UiTheme.COLOR_USER_BUBBLE (0xFF2563EB, the named
value that sat unused in the palette) and white
COLOR_ON_ACCENT text, and the find-in-chat restore
path matches. ChatLog is the single renderer for
both the Chat and Code surfaces, so one change covers
both. The standing identity core in pa-config now
ends with the no em dash rule ("Never use em dashes
or double hyphens; use commas, periods, or colons
instead."), one sentence, prompt rule only, no output
filter. The core went from 356 to 435 chars (89 to
109 tokens by the house estimate); the assembled
identity the assembly charges (core plus armor line)
went from 170 to 190 tokens, still well under the
400 local identity cap, and a session test pins the
190 with no identity refusal. Because an installed
app saves its full settings set to settings.json, the
config loader upgrades a stored identity core that
still equals the pre-0.29.0 default to the new text;
a core the user edited is left alone. Emulator proof
in app-captures 171 (a stored two exchange thread
rendered by this build, blue bubbles sampled at
#2563EB). Details in docs/DRIFT-0.29.0.md.

2026-12-21 (0.28.0): the hero is the emblem alone.
David corrected the hero twice this morning: the logo
was not supposed to have stuff around it move, the
icon itself should be animated, and then, with his
original artwork beside a hero shot, "just a logo not
the circle thing around it." The segmented ring, the
armor plates ring, and the seam scan are removed from
HeroEmblemView entirely; the emblem is drawn unclipped
on the screen background, exactly as the artwork
carries it. The emblem itself animates in stepped
mechanical increments: an occasional small pulse at
idle (2,400 ms cadence), quicker pulses while working
(700 ms), the voice level driving its scale and a
slight upward shift in quantized detents with a peak
pulse at 0.85, and a brief compression on tap. The
hero_motion_enabled switch, system reduced motion,
and the setLevel / feedVoiceLevel contract are
unchanged. Emulator proof: capture 168 (the shipped
build's workspace home, emblem alone), 169 and 170
(frames from the proof video), and hero-motion-
0.28.0.mp4; the voice sweep and working stretch were
driven through a temporary proof activity that was
removed before the release build, disclosed in
docs/DRIFT-0.28.0.md. Details there.

2026-12-21 (0.27.0): the QuickMenu's static GitHub row
is now live connection rows built by ForgeConnections:
one row per signed-in forge with its real logo and the
stored account label, or a single Sign in row when
nothing is signed in. Labels were already captured at
sign-in and on health checks into each forge's own
preferences; this release adds the reader, not new
plumbing. No per-chat repo attachment exists anywhere
in the app, so the second line carries the forge name
and no repo line was invented. Emulator proof in
app-captures 166 (signed out) and 167 (seeded fake
GitHub state, disclosed in DRIFT-0.27.0.md, seed
removed after). Details in docs/DRIFT-0.27.0.md.

2026-12-21 (0.26.0): two fixes from David's phone
screenshots that morning. The six forge rows in the
sign-in list (and the Settings Integrations rows, the
QuickMenu GitHub row, and the chat header GitHub
button) carry the real brand logos as vector glyphs;
sources in docs/forge-logos.md. The QuickMenu's
unscrollable overflow is fixed at the shared SheetUi
primitive: floating cards and sheets are height
capped and their plain content scrolls inside the
cap, while sheets that own a ScrollView keep theirs
and take the cap only. Emulator proof in app-captures
160 to 165, including a shortened 1080x1700 display
where the menu visibly scrolls to its last row.
Details in docs/DRIFT-0.26.0.md.

2026-12-21 (Phase 13 part two gate, set before the builder):
the on-device transcription road (Phase 13 part two, gated on
David's feed-host decision) will be judged on David's TCL with
the on-device model part two chooses, against this fixed
phrase set, at a ceiling of 10 percent word error rate (the
named setting voice_wer_ceiling_percent in 01-config). The
set is eight dictation-style lines, recorded verbatim:

1. "Open my GitHub and check the phone agent repo for new
   issues."
2. "Remind me to call Skyler about the Meta leads tomorrow
   morning."
3. "What is on my screen right now?"
4. "Draft a text to Liz saying I am running fifteen minutes
   late."
5. "Search the web for the weather in Mount Washington
   Kentucky."
6. "Remember that I take my coffee black and I hate seafood."
7. "Set an alarm for six thirty tomorrow morning."
8. "Read me the last message I got from Chris."

2026-12-15 (Rust rebuild): 0.7.0 built and published. Everything
that is ours is Rust now: pa-config, pa-model-store, pa-downloader,
pa-inference (hand-rolled FFI on the pinned llama.cpp 4530d1c; the
llama_cpp crate was evaluated and rejected, it cannot load the
qwen35 architecture), pa-diagnostics, pa-telemetry, and the new
app-core cdylib (libphoneagent.so) whose JNI exports replace
bridge.cpp. Java is a thin shell: UI and platform calls only.
Gates at publish: 69 workspace tests green, clippy and fmt clean,
readelf sweep of the shipped APK clean (every .so needs only
sibling or Android system libs; no libomp, no libstdc++), all 17
JNI exports present in the shipped library, chooser JSON seam
verified on both sides. Host smoke through the Rust session loads
the real SOMPOA model and streams a reply with intact emoji
(the think filter is byte-based; per-piece decoding provably
corrupts characters split across tokens). On-device proof awaits
David installing 0.7.0; the app on his phone should offer the
update on its next check.

2026-12-15 (build law): David restated hard modularity for this
build (every feature its own module, tiny single-purpose files,
defined interfaces only; violations are defects fixed before the
milestone closes, now a gate in docs/RULES.md) and noted a harness
planning guide is being drafted in parallel. When the guide lands
in this repo it governs the harness build-out order. The parity
rebuild continues on the current plan meanwhile.

2026-12-15 (scope update): David confirmed the end goal is the
full phone harness (ENDGOAL.md, PLAN.md section 10): multi-provider
by design (local GGUF, Anthropic, OpenAI-style, free shelf), his
router as module 18-provider-router, GitHub the first connector
after the parity rebuild. The Rust parity rebuild still lands
first.

2026-12-15: Phase 0 scaffold. The Craft Anything deep study of
ClosePaw and PocketPal is done, the rebuild plan is written
(PLAN.md), and the hardware and model fit reference is checked and
filed under docs/. First target device: TCL NXTPAPER 70 Pro.

2026-12-15 (later): Phase 1 quick build shipped. app-android holds
a working chat APK (Java shell, JNI bridge to llama.cpp, in-app
model download, diagnostics). APK delivered to David in chat; host
smoke proof green against the real model file. On-device TCL proof
pending David's install. Work lives on branch phase1-chat-apk.
