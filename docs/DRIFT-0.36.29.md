# DRIFT 0.36.29: Overflow window learning (NG13)

## What was ordered

Parity ledger item NG13: "Original parses the real
limit, learns a smaller window, and persists it; ours
retries once and keeps the assumed window." Build one
for one from the prep note's Gap 13 section: the
original's ContextOverflow parser and Recovery state
machine (agent/ContextOverflow.kt), the ContextBudget,
the SettingsRepository learned limits map, and the
ChatContextPolicy minimum rule at run start.

## What was built

### The overflow module (core/07-agent-loop/src/overflow/)

One new module, one job per file:

- `parse.rs`: the parser. The 11 overflow markers and
  the 5 rate limit exclusions copied verbatim, the
  exclusions checked first. The six limit patterns and
  five counted-token patterns in the original's order,
  first match wins, as hand scanners: the workspace
  carries no regex crate as a direct dependency of this
  module and the patterns are fixed shapes, so a scanner
  per shape keeps the dependency surface unchanged
  while matching the original's semantics, including
  its case rule (the two JSON-shaped patterns match
  case-sensitively, the rest case-insensitively) and
  its continue-past-a-floor-failure rule (a pattern that
  matches below the floor does not stop the search).
- `recovery.rs`: the Recovery state machine. Attempts,
  learned (only when the named limit is strictly
  smaller than the current budget), estimate scale
  (only grows, only when the door's counted figure
  exceeds the loop's estimate, capped), force
  compaction flag, key, limit_for, scaled, settled,
  and the two notice strings verbatim, with the learned
  number rendered by `format.rs`.
- `budget.rs`: the ContextBudget: the mutable limit
  plus the recovery state, recover and settle.
- `format.rs`: format_token_count, the original's
  formatTokenCount copied one for one (plain below
  1000, one decimal K, M, or B above, a trailing ".0"
  dropped, Java's round-half-up matched). 32768 renders
  "32.8K" under it, as it does in the original.
- `diag.rs`: the module's diagnostic seam: the
  telemetry pulse name (agent_overflow_recovered,
  riding to our own collector, pulse_url in settings,
  system name Beacon) and the plain-words log line for
  every verdict (learned, no smaller window named,
  scale growth, recovery cap reached, output already
  started, nothing to compact). No verdict passes in
  silence.

The module's tests port the original's
ContextOverflowTest cases one for one (the gateway
error giving 197,488 and 197,589, the common provider
wordings, the twice-at-most recovery, the named window
above the budget not learned), plus the floor, the
scale cap, the notice strings, and the formatter.

### Settings (core/01-config)

The original's three hard coded constants are named
settings, per the nothing-hard-coded law, defaults
equal to the original values: overflow_max_recoveries
= 2, overflow_min_limit_tokens = 4096,
overflow_max_estimate_scale = 4.0. The learned map is
a named, dashboard-readable entry in the settings
store: learned_context_limits, a map from
"providerId|model" to tokens, merged on write by
Settings::learn_context_limit (one key at a time,
never replaced whole), surviving restart in
settings.json. The original stored the same map in
DataStore as a string set of "key=tokens" entries;
ours rides the settings file's own JSON, which is
this app's store shape. A settings file written
before this release loads with the defaults and an
empty map (pinned by a store test).

### The session (core/07-agent-loop/src/session.rs)

- The per-step overflow boolean is gone. The session
  holds one run-scoped ContextBudget, so the recovery
  cap (2) is per run across steps, as in the original.
- At begin, the begin call's new provider_id and model
  fields form the learning key, and any previously
  learned window for that key lowers the starting
  window (minimum against the begin window) before the
  assembly runs, exactly the original's runLimit fold.
  The trail logs the fold when it happens.
- On a WindowOverflow failure, the recovery gates run
  first: no recovery when the failed outcome carries
  text, thinking, or tool calls (response output had
  started), and none when there is nothing older to
  compact (one message or fewer). Otherwise
  budget.recover runs with the pre-request estimate
  (last_sent_estimate, the original's estimate.total)
  and the run's key. A recovery lowers window_tokens
  to the budget limit, pulses agent_overflow_recovered,
  logs the learning and any scale growth, and starts
  the forced compaction.
- The notice and the learned limit ride the compact
  action itself (fields "notice" and
  "learned_context_limit"), which is the original's
  persistence point: inside compact(), before the
  compaction runs. app-core persists the limit from
  that action before the shell acts on it (below).
  When the compaction lands (summary or fallback
  trim), the budget settles.
- The compaction trigger is scaled everywhere it is
  checked (begin fold and the tool queue tail) through
  compact::needs_compaction_scaled: the threshold is
  divided by the recovery's estimate scale, so a door
  that counts higher than the loop estimates compacts
  earlier for the rest of the run. Scale 1.0 is the
  plain check, unchanged.
- classify.rs now routes overflow detection through
  the new parser (the door's words first, then the
  code), so the rate limit exclusions guard the class
  too. One narrowing that follows from copying the
  marker list verbatim: the wording "request exceeds
  the context length", which our old classifier alone
  treated as overflow, is not one of the original's 11
  markers and no longer sorts as overflow; the
  classifier test now pins a verbatim marker wording
  ("the context length exceeded") in its place.

### Persistence and the shell (app-core, app-android)

- agent_jni::next_action passes every action through
  persist_learned_context_limit: an action carrying
  "learned_context_limit" merges that one key into the
  in-state settings and saves settings.json, with a
  plain diag line either way. nativeAgentConfigJson
  now also carries the three overflow settings and the
  learned_context_limits map, so the shell and the
  Context sheet read the same store.
- AgentRunner's begin JSON now carries provider_id
  (the entry's providerId) and model (the remote model
  id, else the local file name), and windowFor folds
  the learned window in as a minimum over the base
  window, with a diag line when it lowers. The session
  folds the same minimum at begin, so the two never
  disagree.
- AgentDriver holds a compact action's notice and
  writes it onto the run's compaction record in
  afterCompaction, so the run record shows why it
  folded, in the original's words.

## What this release is not

- No change to the Limit path, the router backoff, or
  step-level retry: NG14 owns transient retry, and a
  per-minute rejection still reroutes once and fails
  on the second Limit, exactly as before.
- The estimate the scale reads is the loop's own
  pre-request estimate of the rejected request. The
  original passes the same figure (estimate.total).
- Local runs: the learning key for a local entry is
  providerId plus file name, and the fold applies the
  same way; nothing local-specific was built.

## Gates

All green on this branch (gate logs in scratch):

- cargo test --workspace: exit 0, 1,407 passed,
  0 failed across 100 suites (including the 11
  overflow module tests and the new session overflow
  tests). The first full run was killed at exit 137
  by memory contention with sibling lanes building
  on the same VM, and a second run failed to link
  two test binaries because scratch/smoke-libs was
  missing libllama-common.so and
  libpa_chat_templates.so; both were copied in from
  build/llama-host/bin (scratch tooling only, no
  branch code changed) and the re-run passed whole.
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --all -- --check: exit 0.
- javac full tree: exit 0, 363 classes, warnings
  only (the log was read directly).

## Proof

Emulator harness29 (serial emulator-5640) against
a scripted stub door, APK built from this tree:
139,929,859 bytes, sha256 6b10e403f4ff...,
signer SHA-256 175b1863..., badging and dumpsys
both versionCode 73 / 0.36.29. Readelf sweep:
8 .so, GNU_STACK RW on all, no TEXTREL. Receipts
on the server in /home/server/proof-03629/
(settings-final.json, runs.json, diag.log,
stub-03629-log.jsonl, counts-final.json);
captures 600-607 in app-captures/captures.
The stub names a 6,000 token window (above the
4,096 floor, below the assumed 8,192); the notice
renders it "6K" per the original formatter.

1. Learn and persist: the stub rejected the first
   chat naming 6,000. The run's compaction record
   carries the notice "The provider accepts at
   most 6K tokens of context for this model.
   Compacting earlier messages and sending
   again.", the run completed, and the diag trail
   shows learned 6,000 persisted for the
   provider-and-model key; the estimate scale
   capped at 4.00 (door counted 9,000 against the
   loop's 981 estimate). The device settings.json
   learned_context_limits gained the 6,000 entry
   before the resend, which answered.
2. Applied on the next run: a second run on the
   same model logged "window for stub/model-1
   lowered by the learned window: 6000 under the
   base 8192", sent one chat with no summary call
   and no rejection, and answered.
3. Model-fail (always rejects naming 6,000):
   exactly two recoveries (chat 3, summary 2),
   then the run failed with the window line. The
   cap is per run, and the learned 6,000 for that
   model persisted.
4. The 429 path learned nothing: a per-minute
   429 took the Limit path (chat 2, summary 0, no
   compaction), the run ended on the Limit line,
   and no learned key was written for that model.
   A rate limit is never an overflow.
5. Below the floor: a named limit of 2,048 (under
   the 4,096 floor) still compacted and the run
   answered, but it was NOT learned: settings.json
   gained no entry for that model. Final learned
   map: the two 6,000 entries only.

One detour during the drive: `adb root` restarted
adbd and dropped the reverse forward, wedging one
new chat at "Model failed to load"; restoring the
reverse fixed it. Not an app defect.
