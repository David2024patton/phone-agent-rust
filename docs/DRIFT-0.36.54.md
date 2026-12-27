# DRIFT 0.36.54: Drafts held for a tap (Phase 21 step 4)

## What was ordered

Phase 21 step 4, from docs/PHASE-21-ASSISTANT.md
lines 199 to 240: when the Assistant prepares an
outward action it cannot complete without approval,
the prepared work is stored as a draft instead of
dying at the ask. The MyCo rule: it drafts, he
decides, and no prepared work is lost. This release
closes no parity ledger item; the ledger count is
untouched.

## What was built

### The drafts module

core/29-drafts (pa-drafts), a new module with tiny
one job files:

- record.rs: one Draft (kind, tool, the exact
  arguments of the preparing call, finished content,
  target, subject, the Pro id and name that prepared
  it, the run id it came from, hold reason, status,
  and the discard and execution records), DraftKind
  (email, message, forge_write, outward_action, from
  the tool name), and HoldReason (refused, expired,
  deferred, prepared, also read from agent loop
  decision words).
- store.rs: the one JSON store (drafts.json under
  the app files dir), following the approvals store
  pattern (missing or corrupt reads as empty plus
  notes, atomic saves, unreadable records dropped
  with a note). Hold refuses empty or over cap
  content and refuses past the open cap, in plain
  words. Edit writes the new words back into the
  arguments body and subject fields, so the call
  that later runs carries the edited words. Discard
  is final and records discarded_by "user" with the
  time. Drafts carry no expiry in this phase.
- execute.rs: the only door from a draft to a send.
  begin_approval runs core/12-approvals decide with
  the draft's own tool, class (DraftIntent for the
  chat draft tools, WorldActing for forge writes and
  other outward actions), and payload fingerprint, at
  the caller's rung, under the same BLOCKED floor.
  A Deny verdict refuses and keeps the draft. An Ask
  parks until the caller returns with the user's
  decision; an allow decision builds the approval
  record for the approval log, a deny decision
  builds it too and runs nothing. An Allow runs the
  preparing call through a DraftExecutor (the same
  tool or connector call), and finish_execution
  marks the draft executed, or keeps it marked stale
  with what failed when the call fails.
  approve_and_execute composes the two halves for
  in-process callers and is what the module tests
  drive.

### Named settings (core/01-config)

drafts_enabled (switch, default on), drafts_max_open
(200), drafts_content_max_chars (20,000),
drafts_preview_chars (80), drafts_list_label
("Drafts"), drafts_empty_text. No value is hard
coded in the module or the shell; the shell reads
the label, the empty text, and the preview size
through the core.

### The core wire (app-core drafts_jni)

nativeDraftsJson and nativeDraftsCommand (hold,
edit, discard, approve, finish) over the cached
store. On approve: a forge write draft executes in
the core through the same GitHub tool registry a
live run uses, with the two-stage grant noted
through that registry's own approval hook (which
appends the approval record), using the token the
shell passes from its vault; the token never reaches
a diagnostic line or a result. A chat tool draft
answers ready with the tool and its arguments; the
shell runs that same call through its Java tool
host and finishes the draft with the outcome. A
user decision at an ask is appended to the approval
log exactly once: this wire appends it, except on
the forge path when the write tools are enabled,
where the registry hook's record is the one that
lands. Every command result carries telemetry
event names (draft_held, draft_edited,
draft_discarded, draft_approve_asked,
draft_approve_allowed, draft_approve_denied,
draft_approve_refused, draft_executed,
draft_execute_failed) for the shell to pulse through
the existing Beacon path; diag notes carry no draft
content and no target.

### The shell

- DraftsCapture (new): AgentRunner keeps the parked
  tool ask; when the answer word is a refusal
  (deny_once, always_deny) or an expiry, and the
  ask's class is outward (draft_intent or
  world_acting), the prepared work is held as a
  draft before the decision goes to the session.
  The deferral case rides the same words: the
  prompt's "Not now" answer is deny_once today, so a
  deferred ask holds as refused; the store also
  accepts a deferred reason for callers that carry
  one.
- HomeSurface: a Drafts row in the Assistant home,
  beside where the brief card lives, in the Saved
  chip shape, carrying the label from settings and
  the live open count, shown in Assistant mode while
  any draft waits. Tapping opens DraftsActivity.
- DraftsActivity (new, manifest registered): the
  list (kind, target, content preview, Pro credit,
  time, and the status marks: sent, discarded by you
  with the time, kept with what failed), and a detail
  dialog with the full content, an editable subject
  for email drafts, Save edit, Discard behind a
  confirmation that says discarding is final, and
  Approve. Approve saves any edit first, runs the
  core's approve command, shows the ordinary
  ApprovalPrompt when the ladder asks, sends the
  decision back to the core, and for a ready chat
  draft runs the preparing call through ToolHost
  and finishes the draft in the core.

## Gates

Run on ubuntu-server in the server build tree
(build-0.36.54-tree, identical to this branch):

- cargo test --workspace: exit 0, 100 suites,
  1,501 passed, 0 failed (log
  cargo-test-0.36.54.log on the server, read
  directly). The new module carries 15 tests:
  hold from a refused ask intact, empty and over
  cap holds refused, edit writes back into the
  arguments, discard final and recorded, stale
  keeps the draft open, the store file round trip,
  the ask then allow flow sending with the approval
  record, deny at the ask running nothing, edited
  content being what executes, the stale target
  flow, a forge write draft through the same door
  against a fixture executor, and a discarded draft
  refusing execution.
- cargo clippy --workspace --all-targets: exit 0.
  One warning in the new code (a ptr_arg in
  drafts_jni) was found in the first clippy run and
  fixed before the final build; the remaining
  warnings are the pre-existing kinds.
- cargo fmt --check: exit 0, local and server.
- Full tree javac (local, log read directly at
  scratch/javac-0.36.54.log): exit 0, 369 class
  files, warnings only (the bootstrap class path
  note and the pre-existing androidx annotation
  scope warnings, 8 warnings). The local javac
  needs an explicit UTF-8 encoding flag in this
  shell because its locale is POSIX; the server
  release build's javac ran clean without one.
- Server release build (build-0.36.54.sh, the
  build-0.36.39.sh pattern): APK 140,224,771 bytes,
  under the 146,800,640 feed cap, sha256
  0186068f45b0711ad3ba61236dbdee0232d105f6df56da0447f4b2e5efd89c16,
  versionCode 98 and versionName 0.36.54 by aapt2
  badging and by dumpsys after install. All 8 native
  libraries present, readelf sweep clean on each.
  Signer certificate SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  unchanged.

## Proof (emulator harness54, port 5710)

The APK was installed over the cloned AVD's data.
versionCode 98 verified by dumpsys before captures.
The store was seeded with three drafts in the
store's own format (an email draft held as refused,
a message draft held as expired, a forge write
draft held as deferred), with the approval rung set
to 0 (Confirm everything) and the GitHub write
tools enabled in the seeded settings, so every
approve had to stop at the ladder. Captures in
app-captures/captures/54-*.png.

- List: DraftsActivity shows all three drafts,
  newest first, with kind, target, preview, and
  "Prepared by Default" credit (54-list.png).
- Email gate drive: the email draft opened to its
  full content with subject and Pro credit
  (54-detail-email.png). Its content was edited in
  the detail ("Edited at proof drive." appended);
  the store shows the edit in both the content and
  the arguments body. Approve raised the ordinary
  approval prompt carrying the ladder's own prompt
  text for draft_email to friend@example.com
  (54-approve-prompt.png). Allow once: the approval
  log (approvals_log.json) gained the record
  {tool draft_email, decision allow, rung 0,
  recipient friend@example.com, id
  draft-draft-1-<time>}; the same draft_email call
  then ran through ToolHost and opened the mail app
  (Gmail welcome on top, 54-email-sent-gmail.png);
  the draft reads executed in the store and "(sent)"
  in the list (54-list-after-email.png).
- Discard drive: the message draft's Discard asked
  for confirmation naming that discarding is final;
  confirming recorded the draft as discarded,
  discarded_by "user", with the time, and the list
  shows "Discarded by you on Dec 26, 10:03 AM"
  (54-after-discard.png).
- Forge write drive against the fixture door: the
  forge draft's Approve raised the ladder prompt
  for github_push_prepared as a world acting call.
  Allow once: the approval log gained the
  github_push_prepared allow record at rung 0
  (appended by the registry's two-stage grant hook,
  exactly once); execution ran through the GitHub
  connector registry and answered in plain words
  that GitHub is not connected on this emulator;
  the draft is kept, marked stale with that note,
  and the list shows it as "kept, needs a look" with
  the failure written out (54-forge-result.png).
- Assistant home: with one draft still waiting, the
  Assistant home shows the Drafts row, "Drafts, 1
  waiting", above the starters (54-home-drafts-row.png).

## Honest gaps

- The closing proof in the spec is the first real
  approved draft on David's phone, for a real send
  he wanted made. That is his to give and has not
  happened in this lane; this release is not called
  closed on the step until it lands.
- The forge fixture door on the emulator had no
  GitHub connection or token, so the forge drive
  proves the ladder, the grant record, and the
  plain failure with the draft kept; it does not
  prove a live push. A connected forge account is
  needed for that half.
- The capture hook holds a draft on deny_once,
  always_deny, and expired answers for outward
  classes. A deferred answer in the current shell
  is the prompt's "Not now", which is deny_once, so
  deferrals hold as refused; the store's deferred
  reason exists for a caller that can tell them
  apart.
- Local cargo test --workspace did not finish on
  this VM under the parallel campaign load; the
  full workspace gates ran green on the server
  build tree instead, on the identical tree, the
  same pattern as lanes 0.36.38 and 0.36.39. Local
  pa-drafts and pa-config tests passed before the
  move (15 drafts tests in the server count).
- The server root disk filled to 100 percent
  during this lane's first rebuild (other lanes'
  build trees); this lane freed its own gates
  target (6.4 GB) and the rebuild then completed.
  Nothing of any other lane's was touched.
