# DRIFT 0.36.84: file history, rewind, and the patch tools (KG24)

## What shipped

The workspace tools family (core/25-tools-workspace) grows from ten
tools to fourteen, closing KG24:

- A durable checkpoint store (history.rs), ported from the
  original's WorkspaceFileHistory: one version per file change,
  content plus JSON metadata (id, path, SHA-256, bytes, time,
  reason, deleted flag), deduped by hash, with the original's
  32 MiB cap as the named setting workspace_history_max_bytes.
  Content is stored as raw bytes beside the metadata instead of
  the original's gzip files; the on-disk shape is ours, the
  behavior (dedupe, caps, integrity check on restore) matches.
- Checkpoints before file edits: Write, Edit, MultiEdit, and
  ApplyPatch each record the file's current content before they
  change it, with reasons before write, before edit, before
  multi edit, and before patch.
- FileHistory (read only, the original's file_history): lists up
  to workspace_history_list_max (50) saved versions of one file.
- FileRestore (world acting, the original's file_restore): the
  rewind. Missing files restore by default; overwriting an
  existing file requires its exact current SHA-256, and the
  current content is checkpointed first (before restore, then
  restored), as the original does.
- MultiEdit (the original's multi_edit): ordered fuzzy edits on
  one file, atomic. Fuzzy matching (fuzzy.rs) ports FuzzyEdit:
  exact, line endings, then indentation levels; ambiguity at a
  stricter level is an error; whitespace only, never word
  similarity.
- ApplyPatch (the original's apply_patch): a unified diff,
  validated whole before anything is written, atomic across
  hunks and files, with create (--- /dev/null) and delete
  (+++ /dev/null) sections, a dry_run mode, repeated-section
  refusal, and a 40 line hunk search window
  (workspace_patch_search_window).

Every new module carries debugging, linting, and telemetry from
birth: outcomes carry plain diag lines naming Beacon events
(workspace.history.checkpoint_recorded is named in diag.rs with
restore and patch events; event names and proof words only,
never a path, content, or hash). All limits and labels are named
settings in core/01-config (workspace_history_*, the four new
tool_workspace_* toggles, workspace_patch_search_window), wired
through app-core workspace_jni like the rest of the family. The
world acting tools (MultiEdit, ApplyPatch, FileRestore) ride the
existing approvals ladder and the BLOCKED floor through the
family contract class, exactly as Write and Edit do.

## The KG4 join

KG4 (edit a sent message and resend) shipped its chat half
without a file checkpoint rewind because no checkpoints existed.
KG24 is where checkpoints land, and the join is named here as a
follow-up, not done in this release: edit-and-resend operates on
the chat store (it truncates and resends a conversation), while
KG24 checkpoints are scoped to workspace files with no chat or
turn identity in their metadata. Joining them needs the chat
rewind to carry the checkpoint set taken at that turn, which is
a chat store change belonging to KG4's own release. Until then,
edit-and-resend does not rewind files, and FileRestore is the
file rewind road. The reason is scope, not a missing piece:
KG24 built exactly the store KG4's join will consume.

## Deliberate differences and honest gaps

- Session scoping: the original keys versions by chat session
  id; ours keys them by workspace path only, because the
  workspace family is transport free and carries no session id
  in its config. Versions survive restarts the same way; a file
  edited in two chats of one workspace shares one history.
- No editor screen, diff viewer, or files changed count was
  built: those are separate ledger rows (1.6 editor family),
  not part of KG24's named tools.
- Deleted file versions are recorded on patch deletes and on
  restore, and a deleted version itself is not restorable,
  matching the original.
- Emulator proof: see the proof section below.

## Proof

Host proof is in the crate tests: record, dedupe, and restore
round trips; a missing file restored without a hash; an
overwrite refused without the current hash; MultiEdit applying
in order with a checkpoint and writing nothing on a bad edit;
ApplyPatch applying, dry running, refusing a bad hunk whole,
and creating and deleting files; and the end to end tool path
test (Edit checkpoints, FileHistory lists, FileRestore rewinds
the file back to its earlier content on disk).

PHONE-PROOF (emulator): the on-device version of that same
sequence still needs David's end test if the emulator surface
does not complete it in this run. Exact steps: enable the
workspace tools including Edit, FileHistory, and FileRestore;
in a Code run, ask for a file to be edited; call FileHistory on
the file and note the version id; call FileRestore with that id
and the edited file's current SHA-256; confirm the file on disk
holds its earlier content.
