# DRIFT 0.36.144: Linux environment part D, the run surface

Part C (0.36.143) guarded installs and handed the series its
remaining surface work. This release is the run surface: the
token counts become real wherever the door reports them, and
the run display takes the original's information shape (the
study's batch three: the streaming write card, the speed pill,
the segmented step bar, per-step Thoughts rows with real
counts, in-place failure marks with a structured failure box,
per-step duration stamps). The proof exposed three defects in
this release's own wiring; all three are fixed in the shipped
tree and recorded below.

## What landed

- Usage at the wire. core/16-cloud-brain's Usage gains
  cached_tokens, cache_write_tokens, and reasoning_tokens, all
  Option<u64>: None means the door did not report the split and
  is never read as zero. The chat parser fills them from
  prompt_tokens_details and completion_tokens_details; the
  Anthropic parser folds the cache split into the prompt total
  (the NG15 convention: cached counts sit inside it); the
  Gemini parser reads cachedContentTokenCount and
  thoughtsTokenCount; the Responses parser reads the
  input/output details objects. Every parser also counts
  reasoning bytes (the reasoning channel's bytes, text never
  retained), and the think filter counts thought-block bytes
  the same way, so a step whose door reports usage but no
  reasoning split still has an honest estimate basis.
  StreamSession exposes usage_full() and reasoning_bytes();
  the provider JNI usage JSON carries the splits only when
  reported.
- Per-step records. The agent session (core/07-agent-loop)
  reports one record per attempted step: step number, ok,
  thought flag, duration, a usage object present only when the
  door reported one (with cached, cache_write, and reasoning
  keys only when reported), reasoning bytes, finish reason,
  and the error text and code on failure. Records ride the
  action stream as the step_records delta and the checkpoint
  whole; resume seeds them. Step records are per ATTEMPT: a
  retried step reports once per try, and the renderers
  collapse them (below).
- Measured tool durations. execute_tool_call times the
  registry execution and execute_read_tool_output times the
  hygiene read; the duration rides the tool event as
  duration_ms. A call that never ran (stopped, refused,
  denied) carries no duration, and renderers show no stamp
  for it.
- Reply records. ChatStore.Msg gains usageIn, usageOut,
  usageTotal, usageCached, usageCacheWrite, usageReasoning,
  contextTokens, durationMs, and remoteDoor, written only
  when set and read back with defaults, so live and restored
  replies render identically. Chat turns stamp them from the
  engine's snapshot at settle; run replies stamp them from
  the final step's facts.
- The Thoughts rows. One row per step (the last attempt's
  record), from the step record: the door's reported
  reasoning count when present (exact, no estimate mark);
  else an estimate from reasoning bytes over the named
  chars-per-token divisor, marked estimated; else seconds
  only. Records without step records keep the old single
  estimated row.
- The work summary. With step records, the summary's counts,
  failure count, and segments come from them, collapsed to
  one segment per step number (RunFacts.collapseSegments,
  the last attempt standing). Without them, the plan-proof
  and step-counter readings stand as before. The failed
  segment renders in the failure color in place; the line
  reads "Worked for Ns . M failed" with the steps chip.
- The live write card. The provider's live tool-call signal
  (polled per chunk beside the live usage signal) feeds a
  tolerant partial-JSON scanner (runui/WritePreview) that
  reads a write-family call's path and the lines completed so
  far; runui/WriteCard renders "Writing", the path, "Writing
  line N", and the last six lines in monospace. The card is
  replaced as the arguments stream and comes down when the
  tool event lands.
- The speed pill. The door's mid-stream usage report carries
  the completion count; runui/SpeedPill turns count over
  elapsed into "N tk/s". It shows on the chat road (per turn)
  and the run road (per step) and comes down at settle.
- The failure box. runui/FailureGuidance is the one wording
  module: headline, cause in plain words, and guidance, for
  the shapes a failure arrives in (shell exit code with
  stderr, tool error text, refusals, blocks, missing tools).
  It renders on the tool card under the duration stamp and
  as the record sheet's "What went wrong" section; the sheet
  also gains the measured "Duration:" line. The gate reads
  the error flag, the failure proof words, and a shell
  result's exit code (defect 2 below).
- Reply details. When the reply record carries facts, the
  sheet shows the door's real context window (or "not
  reported by this provider" for a remote door with no
  catalog window; the local engine's own constant for local
  replies) and the real prompt, reply, and total counts,
  with cached, cache-write, and reasoning lines when
  reported. Without facts it keeps the previous estimate
  behavior and its wording.

## Three defects the proof exposed

1. A failed generate inherited the previous generate's
   usage. The provider's last-generate fields were only
   overwritten by a successful stream, and the engine's
   failure-path snapshot read them as the failed step's own:
   the first proof run's failed step record carried step 2's
   counts and thought flag. The provider now clears its
   last-generate facts at every generate's start. Proven on
   the second run's records: the failed step carries no
   usage and no thought flag.
2. The failure box missed exit-code failures. Its gate read
   the error flag and the failure proof words; a shell call
   that ran and failed sets neither (the tool executed, the
   command failed, and the failure lives in the result's
   "[exit code N]"). The gate now reads the exit code too.
   Proven on the first run's Bash event: absent before,
   present on card and sheet after, with the exit code in
   the headline.
3. Retried steps inflated the bar and the failure count.
   The loop retries a failed step; the second run's summary
   read "4 failed" on three steps. The records stay per
   attempt (the run's honest account); the renderers
   collapse them per step number. Proven on the same run
   under the fixed build: "1 failed", chip "2 / 3", two
   Thoughts rows.

## Handed to part E (0.36.145)

- The cached and cache-write counts are captured at the
  wire and stored on the step records and the reply records
  in this release's shapes. Part E renders them: the
  per-request usage rows and the per-reply cache pill with
  its expansion card. Nothing of E's surfaces is built here.
- Step-record error text is carried in the record but no
  surface renders it in this release; the failure box speaks
  from tool events. If E or a later release wants a failure
  box for a step that failed before any tool call, the
  record already holds what it needs.

## Named remainders

- Plan step rows carry no duration stamps: plan steps are
  checklist items, not agent steps, and nothing measures
  them.
- The live finish path appends the Thoughts rows after the
  live tool cards (the restore path renders them ahead of
  the cards). Both render the same rows from the same
  record; only the order differs.
- The proof's second run started before the tool registry
  finished connecting after a reinstall, so its calls
  answered "No tools are connected yet". That timing is a
  proof-rig artifact of the reinstall-and-run sequence, not
  a surface defect; the first run's calls executed normally.
