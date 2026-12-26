# DRIFT 0.36.33: Pre-request history hygiene (NG17)

## What was ordered

Parity ledger NG17: the original truncates old tool
results and evicts old images every round; ours had
compaction only. Build one for one, as Phase 18
step 6, without waiting for Phase 18 steps 1 to 5.
The prep note is parity-prep-2026-12-22.md, Gap 17,
from the original's ContextHygiene.kt and
ReadToolOutputTool.kt.

## What was built

### The hygiene module

core/07-agent-loop gains hygiene.rs, one module with
one job: shrink the sent copy of the history. It is a
pure transform over the session's message JSON; it
never mutates stored messages.

Tool truncation, exactly the original's arithmetic:
the newest 6 tool messages (setting
hygiene_recent_full_tool_results) stay verbatim; an
older tool message whose text is over 4,000 chars
(setting hygiene_stale_tool_max_chars) is replaced by
head and tail, each keeping
max((4000 - marker length) / 2, 64) UTF-16 units,
joined by the marker
"[truncated <length - 4000> chars of tool output.]"
with, when the message carries a tool call id, the
recovery sentence naming read_tool_output with the
id rendered as a quoted JSON string. Lengths are
counted in UTF-16 units, the original's Kotlin
string measure, so the loose truncated count in the
marker matches the original's exactly.

Image eviction, the original's rules: images are
counted newest to oldest against a budget of 2
(setting hygiene_max_context_images). Every image on
the newest user message and every image in the
freshest tool batch (the tool results whose ids
belong to the newest assistant message) is kept
whole and counted against the budget. For an older
message, a quota that fits the whole list keeps it;
a partial quota keeps the message's last images and
carries the partial note verbatim; an exhausted
quota strips all image bytes and carries the
exhausted note verbatim. Saved files are never
deleted. A tool result whose text is the
image-inspection envelope has its image_attached
claim flipped to false with error
not_in_current_context and context_status omitted
when its images are evicted, and a claim with no
image bytes in the request is marked
attachment_unavailable, mirroring
ImageInspectionDelivery.update. Our messages carry
images in three carriers (content image parts, an
images array, or an image_data array); the original
carries one list, and the eviction acts on whichever
carrier a message uses.

for_model is ported beside the shrink: slice from
the last compaction summary onward, then shrink. Both
summary prefixes are recognized, the original's and
ours, because our stored summaries carry ours.

### The send path

AgentSession::call_model_payload clones the stored
messages, shrinks the clone, and estimates tokens
from the shrunk copy. Hygiene therefore runs on
every model round, after any compaction has folded
the stored history, and the step estimate never
double-counts text both shrinkers removed. When a
shrink does something, the trail logs the counts and
an agent_hygiene pulse fires to the Beacon collector
at pulse.itak.live. Stored messages, checkpoints,
and everything the UI renders keep the full text:
the checkpoint in every action still carries
self.messages unshrunk.

### read_tool_output

The recovery tool lives in the hygiene module and
runs in the session, because its data source is the
session's own stored messages, which no registry
family holds. The session intercepts the call before
validation and the approvals fence (the tool is
read-only and reads only its own chat) and records
it like any other call: ledger event with proof
executed or error, and the tool message fed back.

Name, description, schema, and defaults are the
original's: tool_call_id required, offset 1-based
default 1, limit default 4,000 and at most 12,000
(named settings read_tool_output_default_limit and
read_tool_output_max_limit). Error strings are the
original's verbatim, the beyond-end reply is the
original's, paging is surrogate-pair safe in UTF-16
units, and each page ends with the
"[showing chars a..b of total; next offset=b+1]"
footer. The shell offers the schema on every agent
run through a new Core export,
nativeReadToolOutputToolsJson, which returns an
empty array when the hygiene switch
(context_hygiene_enabled) is off; AgentRunner merges
it into the run's tools like any other family.

### Settings

New named settings in core/01-config, all with the
original's values as defaults: context_hygiene_enabled
(true), hygiene_recent_full_tool_results (6),
hygiene_stale_tool_max_chars (4000),
hygiene_max_context_images (2),
read_tool_output_max_limit (12000),
read_tool_output_default_limit (4000).

## Ordering with compaction and Phase 18

Compaction folds stored history; hygiene shrinks the
sent copy per round. The fold set for a summary call
is still built from stored messages, as before this
release: the original compacts its working history,
which hygiene has already shrunk during the run, and
ours folds at the same stored-history seam the
compaction code already owned. This is recorded as a
known, deliberate seam difference, not a silent one:
in a run long enough to compact, the summary call
sees full stale tool text where the original's would
see the truncated form. Phase 18's combined ceiling,
when it lands, accounts after hygiene, on the shrunk
estimate, which call_model_payload already computes.

## Tests

hygiene.rs carries unit tests for every fidelity
point: recent results verbatim, stale truncation
with the exact marker and quoted id, no recovery
sentence without an id, non-tool messages untouched,
the switch off, image eviction past the budget, the
newest-user and fresh-batch exemptions counted, the
partial keep of a message's last images with its
note, the envelope claim flip, for_model slicing,
read_tool_output paging with footers, and every
error string. A session test drives a full round:
eight stored tool results, the oldest two at about
20,000 chars, the sent copy truncated with stored
history proven whole by read_tool_output paging back
the omitted middle.

## Proof

Emulator instance harness33 on ubuntu-server, own
AVD home (emu33b) and port 5652, server-built branch
APK installed: dumpsys reads versionCode 77,
versionName 0.36.33. APK sha256
fe6b9b0800cfe7d17d2580b46e02202d5e243767ae8ce1580657b16f963622a1,
139,958,531 bytes, permanent signer.

The drive ran against a scripted stub door on port
18233 (stub_03633c.py on the server, log
/mnt/alphaflux-data/lulu/stub-03633c-log.jsonl).
Eight workspace files of 4,035 chars each were
staged through the app's own Write tool (three runs,
under the per-request action cap), then one chat
read all eight in one batch and paged two of them
back with read_tool_output. The proof device's
assumed_window_unknown_tokens setting was raised to
200000 in its settings file first, so compaction
stayed out of the way and the wire shows hygiene
alone; with the stock 8192 window, compaction folds
first and the kept tail never exceeds the hygiene
recency count, which the same logs show in the
earlier passes (stub-03633b log).

What the stub's logged request bodies show:

- The request after the Read batch carries 8 tool
  results: the newest 6 verbatim at 4,035 chars, the
  oldest 2 truncated to exactly 4,000 chars. The
  first carries the marker verbatim:
  "[truncated 35 chars of tool output. Use
  read_tool_output with tool_call_id=\"call1\" and
  offset/limit to retrieve omitted text.]" between
  the kept head and tail.
- The next request carries 10 tool results: the
  oldest 4 truncated, the newest 6 verbatim, and the
  two read_tool_output results. rec1 returned chars
  1501..3000 of 4035 with the footer "[showing chars
  1501..3000 of 4035; next offset=3001]"; rec2
  returned chars 1..1200 with its footer. The pages
  come from the stored full text (4,035 chars) even
  though the sent copy carried the truncated form,
  and the on-screen thread shows the full stored
  outputs (captures 600 to 606 in
  app-captures/captures, notably
  606-thread-full-history.png).
- read_tool_output is in the offered tools array of
  every chat request alongside the workspace family.

Image eviction is proven by the hygiene unit tests
only. The current shell sends history to the session
as role and text pairs (AgentRunner.buildHistoryPairs)
and tool outcomes as plain text, so no image fields
reach session messages on the real wire today; the
prep note flagged the same gap ("no image substrate
in the loop crate"). The eviction code is in place
and unit-proven against all three carriers the
session message shape supports, ready for the image
substrate when a lane lands it.

## Gates and pickup verification (2026-12-26)

The original lane ended without a final report; a
finisher lane picked the release up, verified the
records and artifacts, and parked it. Gates on the
finished tree: cargo test --workspace exit 0, 1,399
passed and 0 failed (the first run's log ended in a
rustc SIGKILL from VM memory pressure, not a test
failure; the completed rerun is
test-0.36.33b.log); cargo clippy --workspace
--all-targets exit 0 (finisher rerun, the original
clippy log carried no exit line); cargo fmt --check
exit 0; javac full tree exit 0, 363 classes, log
read directly. The server build tree's hygiene.rs,
session.rs, and VERSION hashes match the committed
tree exactly; the APK sha256, signer 175b1863, and
versionCode 77 were re-verified from the artifact,
and the readelf sweep was re-run clean on all 8
libraries. The stub-03633c log was re-analyzed and
matches the proof section above request by request,
including the verbatim truncation marker and both
read_tool_output footers.
