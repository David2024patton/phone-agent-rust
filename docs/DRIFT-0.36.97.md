# DRIFT 0.36.97: settings and chat backup and restore (KG41)

## What shipped

Parity item KG41: the "Backups" settings row was a slot
("Encrypted settings and chat backups" opening a
not-in-the-plan note). It is now the real surface: a
Backups screen that backs up and restores, in one
package, through the system file door.

The original (source/androidharness) has two doors on
the one Backups row: a chat backup zip archive
(ChatBackupArchive, format "androidharness-backup"
version 6, manifest first, one chat per entry, SAF
CreateDocument and OpenDocument) carrying sessions,
workspaces, memories, and snippets, and a separate
password-encrypted settings JSON (SettingsBackup
version 4, AES-GCM with PBKDF2) carrying settings,
providers, MCP servers, and memories, with API keys
included only when the user opts in at export. Restore
there previews from the manifest, merges chats by id
(existing chats skipped), fills keys only into empty
slots, and merges memories.

Ours, in core/33-backup (new crate pa-backup, tiny one
job files):

- config.rs: BackupConfig, mapped from the named
  pa-config settings by app-core, the one place the two
  meet.
- sanitize.rs: the credential exclusion. Field names
  split into words; password, secret, credential,
  keystore, pairing, authorization, and cookie words, a
  trailing singular "key", key pool shapes, and a
  singular token word (unless the name is plumbing: a
  URL, a file, an estimate, a flag) mark credential
  material. Export strips those fields recursively and
  counts them; the finished package is scanned and the
  export is refused whole if any credential-shaped
  field survives, the Telegram lane (0.36.87) rule.
  Restore strips the same fields from an incoming
  package and counts them as skipped.
- package.rs: the one package shape. A JSON document
  with format word, version, exported-at, a manifest
  (chat count, message count, settings present,
  stripped count, app version), the settings document,
  the chat records, and a SHA-256 checksum over the
  payload. Decode validates size, shape, format,
  version, caps, every chat's shape and id, duplicate
  ids, manifest counts, and the checksum, in that
  order, before anything is applied.
- restore.rs: preview and apply over a BackupStore
  trait. Chats merge like the original: an id already
  on the phone is skipped, never overwritten, never
  duplicated. Settings replace the portable document.
  The report names what was restored, what was
  skipped, and why, in plain words.
- diag.rs: Beacon event names backup.export,
  backup.restore, backup.refused, and diag lines
  carrying counts only, from birth.

Settings (core/01-config, all named, nothing hard
coded): backup_enabled (default on, the opt-out),
backup_package_format ("alpha83-backup"),
backup_package_version (1), backup_file_extension
("alpha83backup"), backup_file_name_prefix
("alpha83-backup"), backup_max_package_bytes
(268435456), backup_max_chats (10000),
backup_max_messages_per_chat (100000),
backup_included_note, and backup_exclusion_note. The
exclusion note is the wording on the backup surface
itself: "Not in the backup: API keys, sign-in tokens,
pairing codes, and keystore material never leave this
phone. After a restore, sign in again where the app
asks."

Wiring:

- app-core backup_jni.rs: nativeBackupConfigJson,
  nativeBackupExport, nativeBackupPreview,
  nativeBackupRestore. The store reads settings from
  state and chats through the existing thread store.
  A settings restore merges the incoming document over
  the phone's own current settings, so a field the
  backup does not carry keeps the value this phone
  already has; nothing is invented. The merged document
  is read back through pa-config, saved into state, and
  written to settings.json like every other save.
- Shell: BackupsActivity replaces the slot for the
  Backups row (manifest entry added; the Settings row
  subtitle now reads "Settings and chat backup and
  restore"). The screen shows the included note and the
  exclusion note, builds the package before opening the
  save door (a refusal never leaves an empty file),
  writes through ACTION_CREATE_DOCUMENT, reads through
  ACTION_OPEN_DOCUMENT, previews the restore, and runs
  it only after a confirmation dialog that says
  settings will be replaced and existing chats are
  kept. Pulses fire from the shell through
  Core.nativePulse with the module's event names.
  Backup and restore do not ride the approvals ladder:
  they are the user's own data operations on their own
  device.

Tests pin the fences (pa-backup, 14 tests):
the package carries no credential fields (export
strips settings and chat credentials, the final scan
passes, stripped count recorded); a tampered package
(checksum mismatch) and a foreign package (wrong
format, newer version) are refused whole with nothing
applied; a signed-elsewhere package carrying an
api_key still loses it at the restore door; and a
round trip restores settings and chats, with a second
restore of the same package skipping both chats.

## Deliberate differences from the original

- One package, not two. The original ships a chat zip
  plus a separate encrypted settings JSON. Ours is one
  JSON package holding settings plus chats, because
  our tree has one slot row and one restore path.
- No credentials, ever. The original's settings backup
  can carry API keys when the user opts in. Ours
  excludes API keys, tokens, pairing material, and
  keystore material always; the exclusion is stated on
  the backup surface itself. KeyVault contents are
  device-wrapped and do not travel. This is the
  standing security law for this lane and it wins over
  the original where they differ.
- No password encryption. With no secrets inside, the
  package is plain JSON; the surface says to keep the
  file private because it holds chats. The original
  encrypts because its settings package can hold keys.
- No images, memories, or snippets sections. Our chat
  records carry their media as the stored JSON strings
  inside the thread record itself. The memory store is
  sealed and excluded (ledger U19, ours ahead), and
  snippets have no store of their own in our tree yet.
- Settings restore replaces the portable document
  (merged over the phone's own values for fields the
  backup does not carry) instead of the original's
  provider remapping with "(restored)" copies: our
  settings are one document, not a provider table.
- The first-run flow still offers no restore card
  (onboarding is unchanged); that shape is KG42's
  item, not this lane's. Restore lives on the Backups
  screen.

## Gates

Filled at park time in the receipts comment and the
landing state: cargo test --workspace, cargo clippy
--workspace --all-targets, cargo fmt --all -- --check,
and the full-tree javac (log read directly, never
through a pipe). Where a local full run cannot finish
under campaign load, a server run on a hash-verified
identical tree is the gate of record, and the landing
state says which.

## Proof

Emulator proof on harness97 (ubuntu-server, adb port
6234) is attempted at park time; whatever the emulator
cannot prove under server load stays PHONE-PROOF with
these exact end-test steps for David:

1. Open Settings, Data & sync, Backups. Read the two
   notes: the second must say API keys, sign-in tokens,
   pairing codes, and keystore material are not in the
   backup.
2. Change one setting you can see (for example the
   brief time) and start one chat with a line you will
   recognize.
3. Tap "Back up settings and chats" and save the file
   where the picker offers (Files or Drive).
4. Change the setting back and delete or rename the
   chat's title so both differ from step 2.
5. Tap "Restore from a backup file", pick the file from
   step 3. The preview must state the chat and message
   counts; confirm Restore on the dialog (it must say
   settings will be replaced and existing chats kept).
6. Check the setting shows the step 2 value and the
   chat is back with its messages.
7. Restore the same file again: the report must say
   the chat was skipped because it is already on the
   phone, and the chat list must not gain a duplicate.
8. Sign-in state: no provider or account may come back
   signed in from the backup; the app asks again where
   a sign-in is needed.
