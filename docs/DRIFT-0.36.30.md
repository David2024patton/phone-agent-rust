# DRIFT 0.36.30: NG14, step-level transient retry with backoff

Closes parity ledger NG14. Built from the parity prep
note (Gap 14) against the original sources
RetryPolicy.kt, StreamRetrier.kt, HarnessFreeLimit.kt,
and ProviderRetryAfter.kt, one for one.

## What was built

- core/07-agent-loop/src/retry.rs (new): the policy and
  the verdict. Retryable codes exactly 408, 429,
  500-599; an explicit status wins over transport and
  message; a transport failure with no status retries;
  otherwise the transient message wordings copied from
  the original regex. Normal path: cap 3 (setting
  retry_max_retries), delays base 1000 ms doubling
  (exponent clamped 0..4) with +/-30% jitter (settings
  retry_base_delay_ms, retry_jitter_fraction). Free
  path, keyed on error code harness_free_rate_limited:
  cap 6, ladder 2000/4000/8000/12000/15000/20000 ms,
  each raised to Retry-After capped at 30000 ms
  (settings retry_free_rate_retries,
  retry_free_rate_delays_ms,
  retry_free_rate_max_delay_ms). retryable = false
  vetoes. No-output condition: any text, thinking, or
  tool call makes the failure terminal. Announcement
  reason truncated to retry_reason_max_chars (200);
  the free path announces the first line only.
  Terminal failures report recoverable (retryable
  ignoring cap and output), carried on the failed
  action as "recoverable".
- Wire (wire.rs): Outcome gains status_code,
  retry_after_seconds, retryable. BeginInput gains
  managed_fallback and self_hosted. CompactionOutcome
  gains the same failure fields.
- classify.rs: Classification gains
  transient_retryable, judged beside the classes by
  the same policy.
- session.rs: the retry loop sits in advance_failure
  before the class moves (WindowOverflow keeps its
  own fold path and never enters). A retry returns
  call_model for the same step carrying retry_attempt,
  retry_delay_ms, retry_reason, retry_free_rate; the
  attempt does not spend a step. Retries exhausted on
  a Limit still get the one reroute, with a fresh
  retry budget on the new door. Call-site opt-outs:
  brain_class local or begin managed_fallback means
  no retries. Compaction: a failed summary call
  (!ok, no summary text) with a retryable verdict
  re-issues the compact action with the same retry
  fields under the same caps; empty or cut-off
  summaries keep the existing attempt-2 and fallback
  shape.
- core/16-cloud-brain/src/retry_after.rs (new):
  header Retry-After as seconds or an RFC 1123 date;
  body keys retry_after_seconds / retryAfterSeconds
  searched recursively through error, metadata,
  details to depth 4; values bounded to one year,
  rounded up.
- core/16-cloud-brain/src/free_limit.rs (new): the
  HarnessFreeLimit normalization. Only a 429 or
  absent status rewrites; quota wordings or the
  PROMOTION_MODEL_LIMIT_REACHED code become
  harness_free_quota_exhausted with retryable false;
  a plain temporary 429 becomes
  harness_free_rate_limited with the original's
  notice text.
- app-core provider_jni: new
  nativeProviderRetryJson returns status,
  retry_after_seconds, retryable, free_code,
  free_message for one HTTP failure.
- Java: RemoteProvider stores the status, the
  Retry-After (header passed from each generate call
  site), the retryable flag, and the free-normalized
  code and message; storeUnreachable and
  storeCancelled reset the retry facts (a transport
  failure carries no status, which is exactly the
  retrier's transport input, with error code
  "unreachable"). ChatEngine exposes the three
  getters. AgentDriver's report and compaction report
  carry the new fields; noteRetryAndWait writes each
  announced retry into the run record (retries array:
  kind, step, attempt, delayMs, reason, atMs), logs
  it, pulses agent_step_retry, and sleeps the delay
  on the driver thread. AgentRunner's begin stamps
  managed_fallback false and self_hosted from the
  door address (localhost, private LAN, tailnet).
- Settings: the seven retry_* settings above, all
  named in core/01-config with the original's values
  as defaults. Retries are waits, not deadlines: no
  clock anywhere in this path can end a run, the
  compaction livelock guard and the run-survival
  record semantics are untouched.

## Fidelity notes and honest gaps

- Stall routing: retry.rs carries the contract
  (stall message format, retryable through the
  policy, final on self-hosted doors, checked in
  session through the self_hosted begin flag). The
  stall guard itself is KNOWN GAP 18 and was not
  built here, so no stall message can be produced
  yet; the routing is proven by unit tests only.
- In-stream SSE failure fields: a stream failure
  that arrives mid-stream with HTTP 200 surfaces
  through the stream decoder as a failed step with
  the accumulated text; when it produced text the
  no-output rule correctly blocks retry. A failure
  chunk carrying its own retryAfterSeconds field is
  not separately extracted by the stream decoder in
  this release; header and body sources are wired.
- The reroute path (execute) reports no status or
  Retry-After, only code and message; its failures
  judge by code and message wordings, as before.
- Jitter draws from the system clock's nanoseconds
  through a xorshift, entropy only; unit tests inject
  the draw for exactness.

## Gates

- cargo test --workspace: exit 0, 1,411 passed,
  0 failed (pa-agent-loop alone: 172 passed,
  including 6 new NG14 session tests and 11 retry
  policy tests; pa-cloud-brain gains the Retry-After
  and free-limit suites; pa-config gains the retry
  defaults test). A pickup rerun first showed the 5
  new NG14 session tests failing: the session test
  settings named context caps only for the "local"
  brain class, so the new tests' "cloud" begins were
  refused by the assembly. The test settings now
  name caps for local, cloud, and free; the full
  gate on the finished tree is the result above.
- clippy --workspace --all-targets: exit 0. Three
  warnings in the new code (a manual range check, a
  modulo multiple check, an unnecessary cast) were
  fixed; the touched crates re-run clean.
- fmt --check: clean.
- javac full tree: exit 0, 363 classes, 0 errors,
  log read directly (standard warnings only). Run
  before and after the proof-drive fix below, and
  again on the final tree at pickup.

## A defect the proof drive surfaced, and its fix

The first flaky drive retried correctly but the
retry reason in the run record was the literal word
"null", and the diag read "remote generate failed:
null: null". Cause: Android's JSONObject.optString
coerces a JSON null value to the literal text
"null" instead of returning the fallback. The new
retry-facts block in RemoteProvider.storeClassify
read free_code with optString, got "null" for the
normal no-free-limit case, and overwrote the
classified code and message with that word. The
retrier still worked because the numeric status
carried the verdict. Fix: free_code and
free_message are now read only when the key exists
and is not JSON null (the same guard the block
already used for retry_after_seconds and
retryable). Proof: the rebuilt APK's flaky drive
shows diag "server_error: the door had a problem
on its side" and the run record carries that text
as the retry reason. Recorded as a dataset-archive
entry in the same cycle.

## Server build

Built on ubuntu-server with build-0.36.30.sh (the
repo build.sh shape): APK 139,954,435 bytes (under
the 140 MiB feed cap), versionCode 74,
versionName 0.36.30, signer SHA-256 175b1863...
(the permanent key). The first server build missed
libllama-common.so and libpa_chat_templates.so in
its copy list (the per-release script copy had
drifted from the repo build.sh), so the app crashed
at load with UnsatisfiedLinkError; the copy and
strip lines were restored from the repo build.sh
and the rebuilt APK carries all eight libraries.
Readelf on the packaged libphoneagent.so: NEEDED
entries are only its sibling libraries and Android
system libraries, and the new export
Java_net_itak_phoneagent_Core_nativeProviderRetryJson
is present.

## Emulator proof

Own instance harness30 (clone of harness27) on
emulator-5590, ubuntu-server. dumpsys verified
versionCode 74, versionName 0.36.30 before the
drives. Stub door /tmp/stub30.py on the server,
port 18240, reached through adb reverse as the
"NG10 Fixture" provider (chat wire), model
stub/retry-model, Code mode run thread. Receipts
in ~/workspace/phone-agent-rust/scratch/proof-0.36.30/
(the pulled run record file runs-final.json and
the final drive's stub log; the stub restarted per
drive, so the earlier drives' evidence is the run
record itself).

1. Flaky (500, 500, then SSE answer): the stub saw
   exactly 3 requests, spaced 1.06s and 2.63s. The
   run record: state done, report "RETRY ANSWER
   LANDED" exactly once, stepsUsed 1, retries
   [{attempt 1, delayMs 809}, {attempt 2, delayMs
   2573}], both delays inside the jitter bands
   (700-1300 and 1400-2600), reason "the door had a
   problem on its side".
2. Bad request (400 always): exactly 1 request; the
   run failed at once with the door's words, no
   retries recorded.
3. Partial (two SSE deltas, then an SSE error
   chunk): exactly 1 request; the run finished with
   the partial text exactly once ("PARTIAL WORDS
   MORE WORDS"). Note: our stream decoder settles a
   mid-stream error chunk after deltas as a finished
   partial reply rather than a failure, so this
   drive proves the count and the no-duplication
   property, not the no-output rule itself; the
   no-output rule is proven by the session unit
   test output_before_the_failure_blocks_retry.
4. Free rate limit (429 with Retry-After: 3, twice,
   then answer): exactly 3 requests spaced 3.17s
   and 4.05s. The run record retries: attempt 1
   delayMs exactly 3000 (the ladder's 2000 raised
   to the door's Retry-After), attempt 2 exactly
   4000 (the ladder), reason the free notice's
   first line only. The answer landed once.
5. Always 503: exactly 4 requests (the step plus 3
   retries), delays 1220, 2223, 3674 (all inside
   the jitter bands), then the run failed with all
   three retries in its record.
