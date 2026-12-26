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

To fill at build end.

## Proof

To fill at build end.
