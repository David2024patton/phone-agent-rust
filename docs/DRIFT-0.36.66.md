# DRIFT 0.36.66: Edit a sent message and resend (KG4)

## What shipped

Parity item KG4, "Edit a sent message and resend", is
CLOSED in this branch. The ledger count moves 55 to 54
on this branch's base (the base holds 55 OPEN rows and
the landed tree holds 54, the KG4 row alone differing).

The original AndroidHarness shape, read from
data/SessionRepository.kt (truncateFrom),
agent/RunManager.kt (rewindAndTruncate and the send
path's replacementMessageId handling), ui/chat/
ChatViewModel.kt (beginEdit, editResendRequest,
resendEdit), ui/chat/ChatScreen.kt, and ui/chat/
components/EditMessageSheet.kt:

- Long press a user message opens its actions; Edit
  opens an editor holding the message's text, photos,
  and files (the file content blocks are split out of
  the visible text and reattached on resend).
- A confirm dialog warns first: everything after the
  message will be deleted and file changes after it
  will be undone; the message is then resent once.
- The resend stops any running turn, clears side
  contexts, rewinds the file checkpoints of every turn
  from the edited message onward (newest first), and
  only then truncates: the edited message and
  everything after it are deleted and the compaction
  summary is cleared, because it may reference deleted
  history. The edited text goes out as a fresh turn.
- One special case: in Chat mode, when the edited
  message is the last user message and its text and
  images are unchanged (a retry, not an edit), the old
  answer is archived as a browsable answer version
  before the truncation.

Ours, in this release:

- Core rule in app-core/src/message_edit.rs (new
  module, one job): prepare_edit validates one edit
  over a stored thread record and hands back the
  truncated record. Only a user message can be edited;
  an empty replacement is refused unless the message
  carries media; the truncation drops the edited
  message and everything after it and clears the
  saved summary and the context cutoff, which are
  this app's compaction state (the counterpart of the
  original's cleared compaction summary). The edited
  message's stored media rides back for the resend.
  Nine unit tests cover the truncation, the compaction
  clear, and every refusal. Diagnostics log the event
  name and counts only, never message text, through
  the same diag channel that feeds Beacon.
- JNI: nativePrepareMessageEdit (threads_jni.rs,
  Core.java) runs the rule and returns the truncated
  record plus the message_edit_* settings, so the
  shell's labels and wordings come from the named
  settings. ChatStore.prepareEdit wraps it and parses
  the truncated record back (ChatStore.parseFull and
  toJson are the shared shapes load and save now use).
- Shell: ChatRunner.editAndResend refuses while a
  reply is running, saves the truncated record, tells
  the screen to reload the thread, and resends the
  edited text through the shared send path as a fresh
  turn, carrying the original message's media and its
  folded file blocks (FileAttach.foldedBlocks, the
  counterpart of splitForDisplay, so the resent
  message reads the same file content the original
  did). MainActivity: a long press on a user bubble
  bound to its stored message index opens
  EditMessageSheet (new file), whose confirm step
  names the truncation before anything is deleted.
  ChatLog binds user bubbles to message indexes,
  gains clearMessages for the reload, and keeps its
  parallel bubble lists in step.

Settings (core/01-config, all named, nothing hard
coded): message_edit_enabled (default on),
message_edit_label, message_edit_sheet_title,
message_edit_resend_label, message_edit_confirm_title,
message_edit_confirm_text, message_edit_empty_refusal.

## Deliberate differences

- No file rewind: the original rewinds file
  checkpoints for the truncated turns. Ours has no
  file tools and no checkpoints yet (KG24), so there
  is nothing to rewind; the confirm wording therefore
  names only the deletion and the resend. When file
  tools land, the rewind belongs in front of the
  truncation, in this same path.
- No answer-version archive for the unchanged-text
  case: answer versions are KG3, still open. An
  unchanged edit here simply truncates and resends,
  like a changed one.
- The editor edits text only. The original's editor
  also adds and removes photos and files; ours keeps
  the message's stored media and file blocks riding
  the resend unchanged, and offers no add or remove.
  Recorded as a remainder below.
- Plain chats only: code threads run the agent loop,
  whose turns are not the chat store's messages, so
  the long press offers no edit there. The original
  offers edit in both modes (its rewind is the code
  half); ours follows when the run record and the
  thread store share one turn shape.
- The editor is a dialog in this app's dialog shape
  (the rename dialog's pattern), not a bottom sheet;
  the original's is a modal bottom sheet.

## Gates

- cargo test --workspace on the server tree (identical
  code): 1,700 passed, 0 failed, including the nine
  message_edit tests. cargo clippy --workspace
  --all-targets: exit 0. cargo fmt --check: exit 0.
  Log: gates-0.36.66.log on the server tree.
- Full-tree javac locally: exit 0, 393 classes, 8
  warnings, all pre-existing kinds (bootstrap class
  path and androidx annotation scope). Log read
  directly at scratch/javac-0.36.66.log.
- The local cargo test run did not finish under the
  parallel campaign load on this VM; the server run
  on the identical tree passed in full and is the
  gate of record, the same shape as 0.36.38.
- Server release build (build-0.36.66.sh on
  ts-server, tree build-0.36.66-tree): APK
  142,121,296 bytes, sha256
  cca14aa62e2c17fddbac3d79fdbf555ddf64da07fa88a8
  ee150f5a3b6c926d48, versionCode 109, versionName
  0.36.66, signer SHA-256 175b1863... unchanged, all
  8 native libraries present, readelf sweep clean
  (every NEEDED entry is in the APK or a system
  library).

## Proof (emulator harness66, port 5924, ubuntu-server)

- Held for after the 02:00 EST server reboot, per the
  lane sequencing: re-verify the AVD instance and the
  feed door first, then prove. Filled by the landing
  note when it runs; if it cannot run, the end-test
  steps under Honest gaps are the phone proof owed.

## Honest gaps

- PHONE-PROOF: a live resend against a real model on
  real hardware is not proven by the emulator (the
  clone has no model downloaded and no provider
  connected). End test on David's phone: open a chat
  with at least two turns, long press the first user
  message, change its text, confirm, and check that
  the first reply and the whole second turn are gone,
  the edited message stands with its new text, and a
  fresh reply answers the edited text.
- The editor cannot add or remove attachments (see
  Deliberate differences); a message's media can only
  ride unchanged or be left behind by editing a
  different message.
- Editing while a reply streams is refused (the
  runner is busy), where the original stops the run
  first. The refusal is plain and nothing is deleted;
  stopping mid-stream to edit is a remainder.
