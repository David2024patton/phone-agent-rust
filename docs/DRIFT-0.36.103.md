# DRIFT 0.36.103: U9, plain-chat compaction

## What the ledger row asked

U9: whether ours' plain-chat path applies any compaction
at all. The row's evidence: the remote path sends full
history unbounded, and the local path silently drops
everything but the last user message.

## What the original does (studied in the source clone)

The original runs one engine for chat and code. Its
AgentEngine estimates the context (characters divided
by 4), and when the estimate crosses the threshold
(ChatContextPolicy for chat, AutoCompaction with its
80 percent fallback for code) it compacts through
HistoryCompactor before the request, on every iteration.
Chat compaction is allowed even for a single message.
When the history still exceeds the threshold after
compaction, the chat turn stops with "The latest message
is too large for the available context". The stored
transcript is untouched by the model-facing fold except
for the compaction boundary and the summary override.

## What ours already had

The whole compaction road existed for the agent loop:
the chunked plan, the summary judge, the fallback trim,
and the summary message shape in core/07-agent-loop
(compact.rs, NG16), the overflow learning around it
(NG13), and the livelock guard in the session
(0.36.11). The thread's saved summary override and
context cutoff (the Context sheet fields, cleared by
the 0.36.66 edit-and-resend work) ride plain history
already. What was missing was only the plain path
calling any of it, plus the local provider's silent
reduction. U9 was a real gap, not already satisfied.

## What shipped

- core/07-agent-loop/src/plain_compact.rs: the plain
  seam over the existing compact module. The trigger
  decision is needs_compaction over the shared estimator;
  the fold is the same CompactionPlan; the judging
  mirrors session report_compaction (an accepted summary
  advances, a failed call retries the same part once and
  then lands the fallback trim, a content rejection fails
  plainly with history unchanged); the landed rebuild
  mirrors land_compaction (systems, summary message, kept
  tail); the fallback rebuild mirrors land_fallback_trim
  (marker ahead of the kept tail, the session's note).
  One compaction per turn at most: a rebuilt history that
  still crosses the trigger reports still_over, and the
  caller stops the turn with the original's too-large
  line rather than compacting again or sending oversized.
  The same module packs a history for a local turn
  (local_prompt): every system entry joined, a single
  user message passed through exactly, otherwise a
  role-labeled transcript under the new named cap, with
  cap drops counted and marked in the prompt.
- core/01-config: one new named setting,
  plain_compaction_local_prompt_max_chars (12000). The
  plain path reuses compaction_enabled and every existing
  compaction limit; there is no second switch and no
  hard coded compaction value.
- app-core/src/plain_compact_jni.rs: the stateful plan
  registry (the agent_jni handle shape) behind
  nativePlainCompactStart, nativePlainCompactReport,
  nativePlainCompactEnd, and nativePlainLocalPrompt.
  Diag lines carry counts only.
- PlainChatCompactor.java: resolves the serving window
  (local 4096; remote through Router.resolveWindowTokens,
  the Context sheet's resolution; 0 means no window
  published, compaction skipped with a diag), drives the
  summary calls through ChatEngine.executeStep, and hands
  the rebuilt history to the turn. Pulse events, counts
  only: plain_compaction_started, plain_compaction_landed,
  plain_compaction_fallback, plain_compaction_failed.
- ChatRunner: the direct engine.execute path in send
  and resend runs through the compactor first. A plain
  compaction failure stores through the existing failure
  shape with the core's reason; a fallback note rides
  ahead of the reply like an engine notice.
- LocalProvider: generate(List) packs through the core
  instead of reducing to the last user and last system;
  a packer failure falls back to the previous reduction
  with a diag. generateRaw now lifts every system entry
  into the pending system text, so a summary call's
  system prompt (and any agent step's) is no longer
  dropped on the local road.

## Honest gaps and deliberate differences

- Media turns do not compact: they run only on the
  local provider, their media tokens are not part of
  the text estimate, and the original's image budget is
  the hygiene module's job, already shipped for the
  agent loop. A media turn's history still packs through
  the local prompt path's previous reduction shape
  (generateMedia is untouched).
- Pal turns that offer agent tools run through the
  agent loop, which already compacts in its session;
  they do not compact twice.
- A routed turn is judged against the active selection's
  window, the window known before routing decides. The
  Context sheet makes the same choice before a turn (it
  prefers the served window only after one exists).
- The plain path does not ride the NG14 stream retrier
  for summary calls; it keeps the one-retry-then-fallback
  shape the session applies after that retrier. The
  overflow learning (NG13) also stays agent-loop only:
  a plain turn that a door rejects as too long fails
  with the door's plain reason, it does not learn a
  smaller window from the rejection.
- The local transcript packing is ours, not the
  original's: the original's local engine takes a
  structured history, ours takes one prompt, so the
  history rides as a labeled transcript. The newest
  message is never cut by the cap, even alone past it.
- Small windows inherit the existing road's limit math
  exactly: at a 4,096-token window the derived summary
  input limit falls below the named minimum, so a local
  history that crosses the trigger fails the turn with
  the core's too-small line (the same answer an agent
  run gets on that window) instead of sending oversized
  or folding by a second, looser rule set. The stored
  thread is intact and the user can switch models or
  set the thread's own summary and cutoff.
- The stored thread is never rewritten by a plain fold,
  so a long thread re-compacts on each later turn. The
  original instead moves a stored boundary at commit.
  Ours already has the stored form of that idea in the
  thread's summary override and context cutoff, which
  the user and the Context sheet control; a plain fold
  does not silently rewrite either.

## Proof

PHONE-PROOF. No harness103 AVD exists on ubuntu-server
and the server sat at load 85 to 180 under the campaign
for this whole lane, so no emulator proof was run and
no proof APK was built; the gates of record are the
local runs in the landing note (workspace tests, clippy,
fmt, and the full-tree javac, all green). The end test
on David's phone is:

1. Open a plain chat on a remote model whose window is
   published, and send messages until the stored history
   is long (paste several long messages, a few thousand
   words in all, on a small-window model if one is
   configured).
2. Send one more message. Expected: the reply still
   arrives; the diag log shows a plain compaction start
   and landing; the Context sheet's used count for the
   thread still shows the full stored history (the fold
   is model-facing only).
3. Repeat on a local model. Expected: the reply answers
   with the earlier conversation in view (it can refer
   to the first message), where before this release it
   answered the last message alone.
4. Turn compaction off in settings
   (compaction_enabled = false) and repeat step 2.
   Expected: no compaction diag lines, and the turn
   behaves exactly as before this release.
