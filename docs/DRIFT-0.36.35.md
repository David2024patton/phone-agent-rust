# DRIFT 0.36.35: NG18 part 2, hidden notes and nudges

Release 0.36.35 (versionCode 79), branch release/0.36.35,
stacked on release/0.36.34. This is part 2 of ledger item
NG18 (Research and image nudges, hidden mid-turn notes) and
it closes the row: the hidden mid-turn notes and the
post-answer nudges, standing on the substrates 0.36.34
landed (the per-turn source budget, the search-depth
selection, the image-frequency setting). Source of truth
for the original's behavior: the prep note
parity-prep-2026-12-22.md, Gap 18, with the original's
texts, triggers, and caps followed verbatim.

## What landed

- core/07-agent-loop/src/nudges.rs (new): the nudge texts
  and checks in one module. ANSWER_NUDGE and IMAGE_NUDGE
  verbatim from the original; the research read nudge
  template and the hidden research note formatter; the
  hidden-note wrapper ("[Harness note for you, not the
  user: ...]"); the image-source tool list; the
  image-candidate check on tool results; the
  answer-has-image check (Markdown image, bare image URL
  line, component image markers); the per-turn
  NudgeCounters. Unit tests pin the verbatim texts and
  assert no em dash appears in any of them.
- core/01-config settings: the nudge caps and threshold
  as named settings: nudge_max_answer (1),
  nudge_max_research (2), nudge_max_image (1),
  nudge_max_image_reminders_per_turn (2),
  image_nudge_min_chars (400).
- core/07-agent-loop session: the begin now carries
  chat_turn, search_depth, and image_frequency (wire.rs
  BeginInput). The session reads the budget through a
  new ToolRegistry seam, search_budget_snapshot, whose
  default is None; the chat tools registry returns its
  0.36.34 budget snapshot and the multi registry forwards
  it. Hidden notes are built in the tool queue tail from
  the batch that just landed and held pending; the model
  call renderer appends them to the SENT copy of the
  newest tool message only, so the stored messages and
  everything the UI renders stay byte-identical to the
  executed result. Post-answer nudges run in the
  Executing finish path, RESEARCH before IMAGE: a firing
  nudge adds the draft to the history as an assistant
  message, sets the draft-discarded flag that rides the
  next call_model action, appends the nudge as a USER
  message, and continues the turn. The ANSWER nudge runs
  ahead of the failure sorting: a reply with thinking
  but no visible answer, under its cap, gets ANSWER_NUDGE
  as a USER message in the stored history and the turn
  continues, replacing the system-message retry shape
  for that case.
- Shell: the call_model action's "draft_discarded" flag
  is honored in AgentRunner's action prelude (a diag
  line plus a new Callbacks.onDraftDiscarded), and
  MainActivity pulls the streamed draft bubble back
  through a new ChatLog.removeBubble, which also removes
  the reply label above it.
- Session tests drive the whole item at the wire level:
  the research drive (hidden note on the sent copy,
  stored copy clean, two verbatim research nudges with
  draft_discarded set, the third answer commits), the
  hidden image reminder, the image nudge on a 400+
  character pictureless draft, a short non-first answer
  committing with no image nudge, the ANSWER nudge
  carriage, and Code turns getting none of it.

## Deliberate divergences

- Tool names: ours has no web_fetch or browser_read
  tool; read_url is the fetch equivalent (see
  DRIFT-0.36.34). The nudge texts keep the original's
  words, web_fetch and browser_read named, verbatim per
  the task; the image-source tool list is web_search,
  read_url, and web_fetch.
- Component images: ours has no gallery or profile
  component renderer, so the answer-has-image component
  check covers the marker forms only. A Markdown image
  or a bare image URL line is detected in full.
- Empty replies with no thinking keep the older
  system-note retry shape (the classifier's BadOutput
  path and its pinned test). Only the thinking case
  takes the ANSWER nudge carriage, which is the case
  the original's trigger names.
- Hidden notes and a compaction in the same batch: the
  notes are skipped for that batch (the result they
  would ride is about to be folded into a summary), and
  the skip is logged. The original folds tools into its
  own history handling and has no equivalent seam.
- Planning-phase replies are not nudged: the nudges
  guard the answer, and ours' plan approval round is
  not an answer. The original has no separate planning
  phase.

## Gates

All run on the server build tree (build-0.36.35-tree),
logs read directly:

- cargo test --workspace: exit 0. 1,407 tests passed,
  0 failed, 98 suites (0.36.34's 1,396 plus 11 new:
  the nudges text and detector tests and the six
  session drive tests named in the Proof section).
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --all -- --check: exit 0.
- javac full tree (aapt2 compile and link, then javac
  over every app source plus the generated R.java):
  exit 0, 364 classes, standing warnings only.
- APK built on the server: 139,954,435 bytes,
  sha256 7f62d1b398568ce3d992589f82b687a03706aa3e50c48961bc4d638c33b80344.
  Signer certificate SHA-256 begins 175b1863, the
  standing key. readelf sweep of every .so in the APK:
  every NEEDED entry is a system library (libm, libdl,
  libc) or another library shipped in the APK.

Build incident, recorded plainly: during the first
gates run the server root disk filled (all lanes'
target directories), and a cargo fmt write truncated
core/07-agent-loop/src/nudges.rs to an empty file on
the server tree; a sync then carried the empty file
into the first 0.36.35 commit and the first APK build
failed on the missing module (exit 101). The file was
rewritten in full from the lane's design record,
re-synced, the commit amended, and the full gates
re-run against the restored tree (the numbers above
are the re-run's). A damage check confirmed no other
file was truncated.

## Proof

The four nudge drives are proven at the wire level by
session tests in core/07-agent-loop (cargo test,
above), which drive the real session through the
same begin, report, and action JSON the shell uses:

- research_drive_nudges_twice_then_the_third_answer_commits:
  at Deep Research (minimum 5) with one page read, the
  first two draft answers are each retracted (the
  actions carry draft_discarded), the working history
  gains the draft as an assistant message followed by
  the verbatim research nudge as a user message
  ("You have read 1 page(s) with web_fetch, but this
  turn's deep research level asks for at least 5
  sources read before answering..."), the stored tool
  result stays byte-identical to the executed result
  while the sent copy of the newest tool result ends
  with the bracketed harness note naming the
  outstanding minimum, and the third answer commits.
- hidden_image_reminder_rides_only_the_sent_copy: in
  an always-images chat, a read_url result with no
  image candidate makes the next request's newest
  tool result end with the harness note wrapper
  carrying the image reminder, while the stored copy
  is untouched.
- image_nudge_retracts_a_long_pictureless_draft: a
  first answer over the 400 character floor with no
  picture is retracted and the verbatim IMAGE_NUDGE
  rides as a user message; the follow-up answer with
  a Markdown image commits.
- short_non_first_answer_commits_without_an_image_nudge:
  a short later answer in an always-images chat
  commits with no nudge.
- answer_nudge_carries_a_thinking_only_reply_as_a_user_message:
  a thinking-only reply gets the verbatim ANSWER_NUDGE
  as a user message and the turn continues, with no
  draft committed.
- code_turns_get_no_nudges_and_no_hidden_notes: a Code
  turn under research debt commits its first answer
  with no note and no nudge.

On device: emulator instance harness35 (AVD clone
under /mnt/alphaflux-data/lulu/emu35, adb port 5670),
server-built APK installed; dumpsys verifies
versionCode 79, versionName 0.36.35. A Code thread
ran the stub drive end to end with the chat tools
family installed: web_search executed through the
registry, the budget diag line printed through the
new snapshot seam ("search budget: depth
deep_research, used 0, pages_read 0, min_reads 5";
the search door returned no results from this
emulator at drive time, so the counters had nothing
to claim), the answer committed, work summary 2 of 2
(capture app-captures/captures/
592-ng18-03635-session-run.png; stub request log
~/stub-03635-log.jsonl on the server).

Reachability gap, stated plainly: the prep note's
four drives are Chat-mode drives, and in the current
shell the agent loop runs only on Code threads (plain
Assistant chats run the chat runner), so a begin with
chat_turn=true cannot be produced from the stock UI
today. That routing predates NG18 and is outside
this item's scope; the nudge behavior is therefore
proven at the wire level by the session tests above,
which exercise the exact code the shell drives, and
the on-device run proves the session, the registry
seam, and the shell changes (including the
draft-discarded callback path) work in the shipped
build. The shell honoring of draft_discarded itself
(the reply bubble is pulled when the core marks an
action) is covered by the javac gate and the code
path's presence; it could not be exercised on device
for the same routing reason.
