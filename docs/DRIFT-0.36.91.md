# DRIFT 0.36.91: snippets as their own store (KG33)

## What shipped

- New module core/36-snippets (pa-snippets), one job
  per file: config (the snippets limits), diag (the
  Beacon event names), model (one snippet record: id,
  name, body, the original's SnippetEntity shape),
  validate (the original's validation shape), store
  (the store itself), expand (the slash invocation),
  slash (the composer's snippets slash list). The
  crate carries its own unit tests for every file.
- Named settings in core/01-config:
  snippets_name_max_chars (200),
  snippets_body_max_chars (100,000),
  snippets_slash_cap (12). The name and body defaults
  are the original's own validation numbers, from its
  backup merge caps.
- The store persists as one JSON file
  (files_dir/snippets.json) through the crate's store
  functions, loaded fresh on every call and saved
  through a temp file renamed over, the way our other
  small stores persist. Create, edit, delete, and the
  name-ascending list all live in the store; snippets
  do not ride the skills store or any other store.
- app-core snippets_jni: five thin wires
  (nativeSnippetsListJson, nativeSnippetsSaveJson,
  nativeSnippetsDelete, nativeSnippetsExpand,
  nativeSnippetsSlashJson). Character offsets cross
  the slash seam as Java UTF-16 offsets and convert
  at the wire.
- Java: SnippetsActivity (the management surface:
  name-sorted list, New snippet, tap a row to edit,
  Delete behind a plain confirmation, validation
  refusals in a popup box), a Settings row named
  Snippets opening it, SnippetSlashList (the docked
  list over the composer: ranked snippet rows with
  the body's first line as the hint and an argument
  marker when the body carries $ARG), and
  MainActivity wiring (a TextWatcher driving the
  list, a pick placing "/name " in the composer, and
  the expansion at the top of sendMessage).
- One expansion path: sendMessage expands the
  trimmed composer text through nativeSnippetsExpand
  before the media, plain chat, and Code branches, so
  expanded text is indistinguishable from typed text
  downstream. Precedence follows the original: a
  usable skill keeps its slash word (the expansion
  checks the invocable skill names first and leaves
  the text untouched), then the snippet branch runs.
  A snippet is the user's own words, not an
  instruction grant: expansion changes nothing about
  approvals, and expanded text rides the same ladder
  as typed text.
- Debugging, linting, telemetry from birth: store
  health and wire failures land on the diag channel
  (counts and causes only, never a snippet name or
  body), and the shell pulses the pa-snippets diag
  event names (snippets_list_opened, snippets_created,
  snippets_edited, snippets_deleted, snippets_refused,
  snippets_expanded, snippets_slash_shown,
  snippets_slash_picked) through the Beacon channel,
  event names only, never content.

## The original's shape, ported

- Record: SnippetEntity(id, name, body) in its own
  table; ours is the same record in its own store.
- List order: name ascending (the original's DAO
  order), case folded in ours so the order is
  deterministic in any letter case mix.
- Repository insert trims name and body; our
  validation trims first too.
- Invocation: the original resolves a snippet after
  built-in commands and skills, matches the name case
  insensitively, and replaces every literal $ARG with
  the words after the name when they are non-blank.
  Ours ports that branch as-is, including the part
  where words after a markerless snippet's name do
  not ride along.
- Slash menu: the original's SNIPPETS group shows
  "/name", the body's first line as the hint, and a
  usage pill when the body contains $ARG. Our list
  shows the same three things in its own section.
- Pick: the original inserts "/name " into the
  composer when nothing else is typed, and ours does
  the same. (With other text typed, the original
  sends at once through its resolver; ours leaves
  the words in the composer and the send expands,
  which reaches the same message through the normal
  send path.)

## Deliberate differences

- Edit exists. The original has no snippet update
  path (delete and re-add is its shape); the brief
  for this release requires create, edit, delete,
  list, so the store carries an update by id and the
  management surface edits in place.
- Name uniqueness is enforced at save time, case
  insensitively, with a plain refusal. The original
  enforces name identity only at backup merge (its
  merge matches by id and by name, "since a name is
  the slash command"); in its live store a duplicate
  name silently shadows by resolution order. Ours
  refuses instead of shadowing.
- Two extra name rules in validation: a name is one
  word (no whitespace) and carries no slash. The
  original's add path checks neither, but a spaced or
  slashed name can never be typed as one slash word,
  so it could never be invoked; ours refuses it at
  save time instead of storing a dead snippet.
- Validation limits are named settings, not
  constants, per the nothing-hard-coded law; the
  defaults carry the original's numbers.
- Persistence is our JSON file store shape, not a
  Room table; the record shape and list order are
  the original's.
- Snippet backup and restore (the original's
  ChatBackup carries snippets) is not built here:
  backup and restore parity is its own ledger item
  (KG41), and the store's JSON shape is the seam it
  will read when it lands.

## KG32 JOIN NOTE (for the landing finisher)

NAMED NOTE: JOIN-KG32-KG33-SLASH-MENU. Release
0.36.90 (KG32) builds the skill section of the
composer slash menu on its own branch: SlashSkillList
plus MainActivity wiring (a TextWatcher, an attached
skill chip, composed send). This release builds the
snippets section as its own docked view
(SnippetSlashList) with its own TextWatcher, over
the same composer, on the same base. When the two
branches land in order, the finisher joins them
into ONE slash menu over the composer: one docked
panel, one TextWatcher, the original's group order
(built-in commands, then skills, then snippets),
with the two cores (core/35-skill-attach and
core/36-snippets) staying separate behind it, each
owning its own rows and pick decision (a skill pick
attaches; a snippet pick inserts "/name "). Until
that join, a tree carrying both branches shows the
two lists as separate panels; that is the recorded
interim shape, not a defect in either release. The
send paths already coexist without a join: the
skill compose and the snippet expansion both run at
the top of sendMessage, skills first by precedence.

## Gates

- Server gates of record, on the hash-verified
  identical tree (per-file sha256 manifest, 1087
  files, manifest sha256 a8d373c7... both sides):
  cargo test --workspace 1,728 passed, 0 failed,
  across 112 suites, exit 0; cargo clippy
  --workspace --all-targets exit 0; cargo fmt --all
  -- --check exit 0; full-tree javac exit 0 with 398
  classes, log read directly.
- Local partials before the server run: pa-snippets
  28 tests, pa-config 77 tests, pa-android-core 203
  tests, all passing; clippy clean on the three
  touched crates; a local full workspace run died on
  this VM's home disk quota (os error 122) mid
  compile, which is why the server run is the gate
  of record.

## Proof

- The emulator drive on harness91 was NOT run at
  park time: the server release build is still
  queued behind the campaign's serialized waiter
  (queue-build-0.36.91.sh, waiting for the other
  lanes' real gate and build scripts to drop to 2;
  count was 5 at park time, logs in
  /mnt/alphaflux-data/lulu/build-0.36.91-logs).
  LANDING OBLIGATION for the finisher: when the
  queued build lands, verify the APK (size under
  146,800,640, signer 175b1863 unchanged, readelf
  clean on all 8 libraries, strings sweep zero hits
  for the old names), then run the harness91 drive
  (clone an existing harness AVD as harness91 on
  port 6174, remove copied *.lock files, verify
  dumpsys versionCode 134) and prove: create a
  snippet in the management surface, invoke it by
  slash name in a chat composer and show the
  expanded text in the conversation, edit and delete
  round trips. Until then the whole on-device leg
  stands as PHONE-PROOF with the steps below.

## Honest gaps

- The live model leg is David's end test: the
  emulator clone carries no model, so the proof
  shows the expanded text reaching the conversation
  as the user's message through the normal send
  path; a reply from a real model to an expanded
  snippet is PHONE-PROOF (steps below).
- Backup and restore of snippets rides KG41, above.

## PHONE-PROOF remainder (David's end test)

1. Open Settings, Snippets. Make a snippet named
   standup with the body "Write my standup notes
   from yesterday: $ARG" if the emulator proof did
   not already leave one on the phone.
2. In any chat, type /standup and send. The message
   in the conversation must be the snippet body with
   $ARG left as is (no words followed the name), and
   the model must answer it as a normal message.
3. Type "/standup the release notes" and send. The
   message must read "Write my standup notes from
   yesterday: the release notes".
4. Edit the snippet's body in Settings, Snippets,
   send its slash name again, and confirm the new
   body is what arrives. Delete it and confirm the
   slash name stops expanding (the words go as
   typed).
