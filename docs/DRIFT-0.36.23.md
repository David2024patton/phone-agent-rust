# DRIFT 0.36.23: NG10 release R3, the Gemini transport, provider-typed wires, and the Gemini ladder (KG6 closed)

The third NG10 release from scratch/ng10-plan/NG10-PLAN.md.
R3 builds the one wire transport the app was missing,
makes the wire a property of the provider record, and
lights the Gemini family of the thinking ladder on its
own wire. KG6 (native Anthropic, Gemini, and OpenAI
Responses protocols) CLOSES on this release's Drive C.
NG10 stays OPEN: R3b (the local engine binding, spike
Branch B) and R5 (the custom reasoning editor and the
CEL merge) remain, and the ledger row says so.

## What R3 builds

The Gemini transport in core/16-cloud-brain, ported at
the level of the original's GeminiProvider.kt:

- request_gemini.rs builds the native body: system rows
  lift into systemInstruction (joined with newlines, as
  the Anthropic builder joins its system string),
  user and assistant rows become contents (assistant is
  role "model"; its tool calls become functionCall
  parts with the arguments parsed back into an object),
  and consecutive tool rows group into one user content
  of functionResponse parts. The tool name for a tool
  row is recovered by matching its call id against the
  preceding assistant rows, because our stored tool rows
  carry the id only; an unmatched id answers "unknown".
  Tools become functionDeclarations carrying
  parametersJsonSchema verbatim (Gemini's typed
  parameters rejects additionalProperties, so the schema
  rides under the JSON-schema field, as the original
  does). The resolved output cap becomes
  maxOutputTokens. The body carries no model field and
  no stream field.
- sse_gemini.rs parses the stream: text parts with the
  thought flag raise reasoning-present and are dropped,
  plain text is answer text, functionCall parts become
  complete tool calls with a synthesized id
  (gemini_{name}_{counter}) when the part carries none,
  usageMetadata is cumulative so the parser keeps the
  latest and emits one Usage at the end with completion
  equal to candidates plus thoughts and the thoughts
  count carried as reasoning tokens, and a finishReason
  marks the stream done (Gemini sends no [DONE]).
- Wire gains the Gemini variant (pin name "GEMINI", JNI
  token "gemini"), the stream Parser and the wire body
  dispatch gain their Gemini arms, and parse_models
  learns the Gemini list shape (a top-level models
  array whose name fields strip their "models/" prefix;
  the thinking boolean rides the existing reported
  facts).

Wire as a provider property:

- ProviderStore records carry a wire word (FIELD_WIRE,
  values are the pin names; an absent or empty word
  reads as CHAT_COMPLETIONS, so every record saved
  before this release keeps speaking chat completions).
  The provider form gains a Request format chooser
  (Chat completions, Anthropic messages, OpenAI
  responses, Gemini) with a plain help line, writes the
  word on both the edit and create save paths, and
  shows it on the confirmation step. The Add provider
  list's Anthropic and Gemini rows, which used to fall
  through to a "not built yet" page, now open the form
  typed: Anthropic at https://api.anthropic.com with
  claude-sonnet-4-5, Gemini at
  https://generativelanguage.googleapis.com/v1beta
  with gemini-2.5-flash. Presets carry the wire word
  too (all five shipped presets are chat completions).
- RemoteProvider's plain road follows the record:
  the model list path and key headers per wire
  (Anthropic reads v1/models with x-api-key and the
  anthropic-version header; Gemini reads models with
  x-goog-api-key), the send URL per wire (Anthropic
  v1/messages, Responses responses, Gemini
  models/{id}:streamGenerateContent?alt=sse), the body
  built by the matching core builder, and the stream
  read by the matching core parser. The chat road's
  code path is byte-for-byte the one that shipped
  before. ModelCatalog's remote fetch and the reported
  models attach follow the same per-wire rules. The
  model picker's thinking resolution reads the record's
  wire for a plain provider (the Harness pin still wins
  on the Zen road).
- The Zen probe plan gains NO Gemini step, per David's
  Q4 decision: Gemini is typed by provider type, never
  probed. harness_pool's wire_path answers an empty
  path for a Gemini pin, so a hand-forged pin fails at
  the door instead of speaking a wrong wire; no code
  path can write such a pin.

The Gemini ladder:

- thinking_specs gains ProviderKind::Gemini and the
  native_provider_spec arm that calls the gemini()
  family function R1 already ported (Gemini 3 models
  take an effort word with no Off and a High default;
  the 2.5 Pro line takes budgets 128 to 32,768 with no
  Off; the 2.5 flash lines add Off; a reported
  thinking=false resolves NONE; a reported thinking
  with no vocabulary resolves AUTOMATIC).
- reasoning_defaults gains the Gemini patch: a BUDGET
  resolution merges thinkingConfig {thinkingBudget,
  includeThoughts} into generationConfig, an EFFORT
  resolution merges {thinkingLevel, includeThoughts},
  and every other style sends nothing. request.rs
  merge_patch learns a one-level object merge (when
  both sides hold an object under the same key, the
  merge descends one level and the patch wins per
  field), which is what lets a thinkingConfig patch
  land inside the builder's generationConfig without
  dropping maxOutputTokens; the chat, Anthropic, and
  Responses patches never collide with a builder key,
  so their behavior is unchanged, and the fully
  recursive merge for custom CEL mappings stays R5's
  separate seam, as the plan orders.

## The two DRIFT-0.36.20 observations, dispositioned

1. The Gemini picker NONE wording is SOLVED, and it
   was a defect in our catalog, fixed here. During R2's
   Drive B a Gemini model on a compat door read "This
   model has no reasoning control" where the AUTOMATIC
   wording belonged. The carrier: Catalog::
   reasoning_facts fell back to find_any, which borrows
   the first matching entry across ALL providers, and
   in the live models.dev feed the reseller 302ai lists
   an exact gemini-2.5-pro with reasoning=false,
   alphabetically ahead of every true entry (google's
   own entry says true, budgets 128 to 32,768). The
   borrowed false reached the spec resolution's early
   exit and resolved NONE. The original's ModelsDev
   entry never crosses providers for capability facts
   (its keyed map only, exact then suffix within the
   provider); cross-provider borrowing exists only in
   its findCost, for prices. The fix: reasoning_facts
   drops the find_any fallback (keyed provider only,
   exact then within-provider suffix), with regression
   tests pinning both the borrowed-false case and the
   keyed provider's own false. lookup() keeps find_any
   for context windows and cost, the deliberate
   asymmetry, documented at both functions. One honesty
   note: the R2-era downloaded catalog cache on the
   proof device was wiped by a parallel lane's
   reinstall before it could be re-read, so the
   identification rests on the mechanism matching every
   observed fact plus the live feed carrying exactly
   the poisoning entry. On this release's own proof
   device the ladder resolves the budget vocabulary for
   gemini-2.5-pro (capture 562), where the borrowed
   false would have read NONE. One display remainder
   rides with it: the capability CHIP on a model card
   still comes from the general facts lookup (windows,
   cost, chips), so the 2.5 Pro and flash cards show no
   Thinking chip while their ladder works; the chip is
   a display hint, the ladder is the behavior, and the
   chip path is the original's own find-any display
   road. Recorded here rather than silently passed.
2. The pre-pin display skew is closed for typed
   records and stands by construction on the Zen road.
   A typed record cannot skew: the picker and the
   request path read the wire from the same record
   field, and nothing probes on that road. Before the
   first probe on the Zen road the wire genuinely does
   not exist yet, so a pre-pin display can still differ
   from the first send's wire; the original has the
   same property. No fix is possible without probing
   eagerly, which would change NG9's shipped probe
   behavior.

## Proof: the three drives

Proof ran on the lane's own emulator instance
(harness23, port 5590, a clone of the harness22 AVD
with its stale locks removed), versionCode 67 verified
by dumpsys before captures. Fixture doors:
scratch/ng10-fixture/fixture_gemini_r3.py (port 18231)
and fixture_anthropic_r3.py (port 18232) on
ubuntu-server, reached through adb reverse; both log
every request verbatim, and the log lines below are
quoted from those logs. Captures 560 to 570 in
app-captures/captures (numbers shared with the parallel
lanes; file names carry this release's subjects).

- Drive A (Gemini budget). The Gemini provider was
  added from the catalog row (560: the form arrives
  typed, base https://generativelanguage.googleapis
  .com/v1beta, model gemini-2.5-flash, Request format
  Gemini) and pointed at the fixture (561). In the
  picker, gemini-2.5-pro's card carries the ladder:
  "Thinking: Low, Up to 1024 thinking tokens, Up to
  32768 total output tokens" (562). Its level menu
  offers Minimal, Low, Medium, High, X-High, Max and
  NO Off (563). At Minimal the fixture logged
  generationConfig {maxOutputTokens: 4224,
  thinkingConfig: {includeThoughts: true,
  thinkingBudget: 128}} and the reply PRO-ANSWER-7231
  rendered (564). At Max it logged thinkingBudget
  32768 with maxOutputTokens 36864. On
  gemini-2.5-flash the menu carries Off (565), and
  Off sent {includeThoughts: false, thinkingBudget:
  0} with the reply FLASH-ANSWER-2290 rendered (566).
  The request path in every log line is
  /v1beta/models/{model}:streamGenerateContent?alt=sse
  with the x-goog-api-key header carrying the record's
  key, the system prompt under systemInstruction, and
  history roles mapped user, model, user.
- Drive B (Gemini effort). On gemini-3-flash the row
  reads "Thinking: High / Requested Off, Using High /
  Up to 32768 total output tokens" (567): the stored
  Off is not in the effort set, so the resolution
  falls to the spec default High and says so. The
  menu offers exactly Minimal, Low, Medium, High. At
  Low the fixture logged thinkingConfig
  {includeThoughts: true, thinkingLevel: "low"} and
  the reply G3-ANSWER-5518 rendered (568).
- Drive C (provider typing). The Gemini-typed record
  of Drives A and B is the Gemini half. The Anthropic
  half: a Custom endpoint record named Fixture
  Anthropic, base http://localhost:18232, with the
  Request format chooser set to Anthropic messages
  (569: the chooser's four labels). Its list fetch
  reached the fixture as GET /v1/models with the
  x-api-key header and anthropic-version 2023-06-01.
  The send POSTed /v1/messages with the Anthropic
  body shape (top-level system, messages, model,
  max_tokens 5120, and the ladder riding it:
  thinking {type: "enabled", budget_tokens: 1024}
  from the chat's Low pick through the Anthropic
  BUDGET family), no Zen pin anywhere in the path,
  and the reply ANTH-ANSWER-3141 rendered, attributed
  to the Fixture Anthropic provider (570). KG6
  closes on this drive.

Unit proof rides with the drives: request_gemini body
shapes (system lift, tool grouping and name recovery,
function declarations, the cap), sse_gemini event
parsing (thought parts, function calls, cumulative
usage, finish reason), the Gemini thinkingConfig
patch shapes for both families plus the Off and NONE
shapes, the one-level merge, the Gemini list parse,
and the catalog keyed-only regression tests.

## Gaps and deviations, stated plainly

- The form's Test connection probe still speaks the
  chat-completions shape for every record; against a
  Gemini-typed or Anthropic-typed door it can report a
  failure for a door that would answer a real send.
  The probe was outside R3's specced scope (the plan
  cuts the transport, the typing, and the ladder);
  recorded here as the known remainder rather than
  widened mid-lane.
- Live doors are unproven, as with every NG10
  release: the real Google and Anthropic doors with
  David's keys settle only on his phone. The fixture
  doors speak the documented shapes and log verbatim;
  they are not the vendors.
- The Gemini tool-call round trip is unit-proven
  (request grouping, response functionCall parts) but
  no emulator drive ran a tool loop against the
  Gemini fixture; the plain chat loop carries no tools
  on this road in the app today, and the agent loop's
  Gemini turn stands on the crate tests.
- The capability chip display remainder from
  observation 1 stands: chips ride the general facts
  lookup, the ladder does not.
