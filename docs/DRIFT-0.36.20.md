# DRIFT 0.36.20: NG10 release R2, Anthropic and Responses thinking fields

The second NG10 release from scratch/ng10-plan/NG10-PLAN.md.
R2 puts the Anthropic and Responses family rules on their
native wires: a ladder level picked in the model picker now
resolves to the thinking fields each family's own provider
sends, on the Anthropic messages wire and the OpenAI
Responses wire. NG10 stays OPEN: R3 (Gemini transport),
R3b (local engine binding), and R5 (the custom reasoning
editor and the CEL merge) remain, and the ledger row says so.

## The remainder audit: what R1 already covered

The plan wrote R2 as if the spec branches and the wire
fields landed together. R1 (0.36.17) actually split them:
it ported the spec side whole and left the delivery
half empty. Verified against the tree at 158de93 before
any code was written:

- thinking_specs.rs already carried the anthropic()
  family branch (NONE for the oldest generations,
  ADAPTIVE for current families, manual BUDGET for the
  3.7 line and the matched manual families, AUTOMATIC
  otherwise), the deepseek key borrowing rule with
  Effort remapped to Adaptive, the Responses wire
  remapping (ADAPTIVE becomes EFFORT, BUDGET and
  TOGGLE become AUTOMATIC), and reported_spec, which
  forces ADAPTIVE on the Anthropic wire and re-adds
  OFF only under the plan's section 1.3 rule.
- The delivery seam already resolved per attempt for
  all three wire kinds (app-core provider_jni
  nativeProviderThinkingJson) and merged the returned
  patch into all three wire body builds, on the plain
  chat path, the Zen wire path, and the pooled path.
- The one true remainder: reasoning_defaults.rs
  native_patch returned an empty object for
  ProviderKind::Anthropic and ProviderKind::Responses.
  The ladder resolved, displayed, and clamped
  correctly on those wires, but no thinking field ever
  reached the body. That is the whole of what R2
  builds.

## What R2 builds

The two patch arms in reasoning_defaults::native_patch,
shaped exactly as the original's native providers build
them (checked this cycle against AnthropicProvider.kt,
OpenAiResponsesProvider.kt, and ReasoningDefaults.kt
in the study clone):

- Anthropic, ADAPTIVE style. OFF sends
  {"thinking": {"type": "disabled"}} and nothing else.
  An on level sends the thinking object with type
  "adaptive" ("enabled" when the serving key is
  deepseek), the "summarized" display when the model
  is a Claude, and {"output_config": {"effort": level}}
  beside it.
- Anthropic, BUDGET style. Budget 0 sends the disabled
  object. Any other budget sends
  {"thinking": {"type": "enabled", "budget_tokens": N}}.
  The resolved output cap already grows past the
  budget in R1's resolve; the drive below shows it on
  the wire (a 4096 budget rode under a max_tokens of
  8192).
- Anthropic, every other style: no patch, mirroring
  the original provider's dispatch.
- Responses. When the resolution carries an effort
  word, the patch is {"reasoning": {"effort": word}}.
  When the word is not "none", the reasoning object
  also carries "summary": "auto" and the patch carries
  the top level "include": ["reasoning.encrypted_content"].
  At "none" the reasoning object rides alone. Styles
  with no effort word (AUTOMATIC after the BUDGET
  degradation, NONE, TOGGLE) send nothing.

Nine unit tests pin the shapes, including the
deepseek-key adaptive case, the reported-vocabulary
cases from the plan's Drive C, and the Responses
BUDGET degradation. pa-cloud-brain runs 167 lib tests
plus 4 fixture tests, all passing.

One internal normalization note: the original tests
the raw configured model id for the Claude display
check; ours tests the stripped, lowercased id, the
same normalization the family rules read. The bare
Claude ids the Anthropic wire carries behave the same
under both.

## Proof: the three drives

Driven on the emulator against a fixture Zen door
(scratch/ng10-fixture/fixture_zen_r2.py) whose models
answer only one wire each, so the probe pin chooses
the wire the send must use. The fixture log is the
wire evidence; the app was at versionCode 64 for
every capture, verified by dumpsys before, during,
and after the drives. Captures 453 to 480 in
app-captures/captures.

Drive A, Anthropic. claude-opus-4-6 pinned ANTHROPIC
(the chat probe was refused, the messages probe
accepted). At Low the body carried
{"thinking": {"type": "adaptive", "display": "summarized"},
"output_config": {"effort": "low"}}; at OFF it carried
{"thinking": {"type": "disabled"}} alone.
claude-3-7-sonnet pinned ANTHROPIC the same way. At
Medium the body carried {"thinking": {"type": "enabled",
"budget_tokens": 4096}} with max_tokens raised to
8192; at OFF, the disabled object. The picker rows
matched (captures 463, 465, 468, 470).

Drive B, Responses. o3 refused the chat and Anthropic
probes and accepted the Responses probe. At High the
body carried {"reasoning": {"effort": "high",
"summary": "auto"}, "include": ["reasoning.encrypted_content"]},
and the picker showed "Thinking: High" (captures 473,
474). gemini-2.5-pro pinned RESPONSES and its send
carried no reasoning fields at all, the wire behavior
the AUTOMATIC degradation requires. One deviation,
recorded under Gaps: its picker row showed the NONE
wording instead of the AUTOMATIC wording.

Drive C, reported vocabulary. The plan's listed path
does not exist on the Zen road: the Harness provider's
model list is its stored pool plus user customs, and
it never fetches the door's /models list into the
picker, so the fixture's reported efforts for
claude-opus-4-5 never reached a picker row (capture
477 shows the search coming up empty). Run as the
plan's fallback instead: added as a custom model, the
model took its native manual-budget spec, offered the
full ladder including OFF, and sent budget 16384 at
High and 1024 at Low (captures 478 to 480). The
reported-vocabulary rules themselves are unit-proven
(reported_spec forcing ADAPTIVE on the Anthropic
wire, OFF re-added only under the section 1.3 rule);
the listed-model drive waits for a door whose list
the app actually reads, which is the provider-typed
catalog work in R3's neighborhood, not R2's.

## Gaps and deviations, stated plainly

- The gemini picker wording. During Drive B the
  gemini-2.5-pro card read "This model has no
  reasoning control" with the label Off, where the
  plan expects the AUTOMATIC wording ("This model
  manages its own reasoning effort"). The resolve
  behind both the picker row and the send took the
  NONE spec, which the resolver only produces when a
  reasoning=false fact reaches it through a live or
  catalog entry. Every other input checks out: the
  custom entry stored no flag (an unchecked Reasoning
  box stores null, verified in ProviderStore), the
  bundled catalog marks the model reasoning true, and
  the real Zen list carries no such row for this id.
  The carrier could not be isolated because a
  parallel lane's reinstall wiped the app's data one
  minute after the drives ended, before the stored
  state could be read. The wire behavior was correct
  under either spec (NONE and AUTOMATIC both send no
  reasoning fields, and the unit tests pin the
  AUTOMATIC resolution and its detail line). Left as
  an open observation, not fixed in R2: the resolver
  is honoring a reported fact exactly as designed,
  and the fact's source is data, not the wire code
  this release owns.
- The pre-pin display skew the R1 drives also saw:
  during a model's first (priming) send, the picker
  can show a resolved label that the send then
  supersedes once the probe pin lands (the opus-4-6
  priming row showed Medium while the wire carried
  Low). After the pin, display and wire agreed on
  every send. Noted here so R3's transport work meets
  it on the record.
- The drives ran through a Pal whose seeded thinking
  level (Low) overrode picker picks until the Pal's
  thinking was set to Custom, which is the designed
  precedence (Pal seed beats thread pick beats global
  pick) working as specced, recorded because it cost
  the drive two superseded sends before it was
  spotted.
