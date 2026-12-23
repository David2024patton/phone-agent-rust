# DRIFT 0.36.17: NG10 release R1, the thinking ladder core

The first of the five NG10 releases specced in
scratch/ng10-plan/NG10-PLAN.md. R1 retires the
0.36.4 thinking boolean and lands the ladder core:
the 8-level enum and resolution engine, catalog
parsing of reasoning_options and reported efforts,
storage migration off the boolean, the picker
ladder, native wire fields for the chat and
router-host roads, the Pal storage re-shape wired
into both runners through one resolve seam, and
compaction resolving OFF. NG10 stays OPEN: R2
(Anthropic and Responses wire fields), R3 (Gemini
family and transport), R3b (local engine binding),
and R5 (custom reasoning editor and the CEL merge)
remain, and the ledger row says so.

## The step-0 spike: Branch B

The pinned llama.cpp (4530d1c, at
~/workspace/phone-agent-rust/build/llama.cpp) has
thinking control only in its C++ common layer
(libllama-common: enable_thinking and
common_chat_templates_apply), which the app neither
links nor ships: 04-inference's build links only
llama, ggml, ggml-cpu, ggml-base, and mtmd, and the
common layer has no C API to bind from the sys
module. The one exported C seam,
llama_model_chat_template name selection, has no
thinking variant in any model. The Qwen3.5-4B
template does honor enable_thinking=false, but
only through the jinja path the app cannot reach
(our prompt building uses the non-jinja
llama_chat_apply_template). Per David's Q5, the
local wire effect is cut to remainder release R3b
rather than faked: in R1, local models get spec,
resolution, and display only (TOGGLE [Off, High])
with the picker's existing honest engine line
kept, and NG10 does not close until R3b lands.

## Where the build follows the plan exactly

- The enum, budget table, wire spellings, label and
  detail wording (including the clamp line and the
  exact AUTOMATIC-unverified string David approved
  shipping in R1, Q3), resolution and clamp rules,
  budget math, and the family rules are a line-level
  port of the original's ThinkingLevel.kt,
  ThinkingSpecs.kt, ChatGptThinking.kt,
  ModelsDev.providerKeyFor, and
  ModelCatalog.parseCatalog, verified against the
  source in this work cycle. The Anthropic family
  regexes are hand-rolled matchers with boundary
  tests because the workspace has no regex crate.
- Catalog: catalog_parse.rs reads reasoning_options
  exactly as the original's ModelsDev parser does;
  models.rs reads the live reported keys
  (supported_levels, supported_efforts,
  supported_reasoning_efforts,
  supported_reasoning_levels; defaults from
  default_level, default_effort,
  default_reasoning_effort, default_reasoning_level;
  the Gemini thinking boolean).
- Storage migration on first read, old keys
  deleted: global true to "high", false to "off";
  per-thread "on" to "high", "off" to "off". The
  migration level is the thinking_default_level
  setting's value, read through the provider config
  JSON (David's Q1: the default level is "high", a
  deliberate difference from the original's
  fresh-install OFF, recorded here as ordered).
- One resolve seam: nativeProviderThinkingJson.
  Both runners set the same effective stored level
  (Pal seed, per-thread pick, global pick) through
  ThinkingSupport.effectiveLevel; RemoteProvider
  resolves per attempt against the attempt's routed
  door, model, and wire, and the core merges the
  native patch into the body at build time. Both
  Java post-build patch sites and the whole
  thinkingOff chain are deleted; the ours-only
  {"reasoning": {"exclude": true}} shape appears in
  no request R1 builds. Router attempts re-resolve
  per attempt, as the plan's section 7 requires.
- Compaction resolves OFF twice over: the core's
  compact action JSON carries "thinking": "off"
  (pinned by a Rust test), and AgentDriver runs the
  summary step with the engine level set to "off"
  and restores the chat's level after.
- Pal re-shape: THINKING_LEVELS is the full ladder
  in Rust and Java, thinkingCustom is
  BTreeMap<String, String> / Map<String, String>,
  stored integer maps are dropped on load with a
  store note (they were never consumed by any
  runner), and the Pal editor's chooser offers the
  full ladder. Ultra stays readable everywhere and
  is not offered as a new pick in the picker menu
  or the Pal editor chooser.

## Deliberate differences from the plan's letter

- Catalog field home: the plan names the new fields
  on ModelFacts. ModelFacts is Copy and is shared
  with the JNI facts shape, so the reasoning fields
  ride a sibling struct, ReasoningFacts, on the
  catalog entry, with a reasoning_facts(provider,
  model) lookup beside lookup(). ReasoningFacts
  also carries the entry's reasoning flag as an
  Option, because the family rules distinguish
  "published false" from "not published" and the
  flat ModelFacts flag cannot. Internal shape only;
  no behavior differs.
- The resolve native's signature differs from the
  plan's sketch: it takes (baseUrl, modelId,
  wireToken, storedLevel, liveJson, maxTokens,
  local) instead of (providerJson, modelId,
  wireToken, storedLevel, customLevelsJson),
  because resolution needs the routed base URL (the
  provider key, router-host, and localhost rules all
  read it), the door-reported live entry, the
  caller's output cap, and the local flag; the
  catalog lookup happens in Rust behind the seam.
  The custom-levels input arrives with R5, which is
  what the plan's fifth parameter was for.
- The Anthropic and Responses SPEC branches landed
  in R1, ahead of the plan's R2 placement, because
  forModel's tail already routes claude models on
  compat doors through anthropic() and the resolver
  takes the wire as an input from day one (the
  plan's own R1 wording). The wire FIELDS for those
  two wires stay R2 exactly as planned: the native
  patch is empty on those kinds in R1, as today.
  The ChatGPT-subscription provider branch of
  nativeProviderSpec is absent because ours has no
  ChatGPT provider (KG7, dormant); the ChatGPT
  documented model table still applies on the compat
  road through forModel, as in the original, and
  the "Output limit managed by ChatGPT" detail line
  therefore only appears if a ChatGPT provider is
  ever built.
- forProvider's reasoning-supported fold reads the
  dev entry looked up by the routed door's key;
  the original's fold reads the entry by the raw
  config's key. Identical for plain providers; for
  Harness models the routed key is the honest one.
- The provider key table is the original's
  known-host table only: the original's refinement
  by catalog per-provider api URLs is not ported
  because our catalog does not carry provider api
  URLs. The catalog lookup's any-provider fallback
  covers the difference.
- The picker ladder sits in the slot the Thinking
  switch occupies at branch time. This lane branched
  from 0.36.12, where the switch is in the picker
  footer; the 0.36.13 lane moved it onto the current
  model's card, and the rebase at merge time carries
  the ladder into that slot (David's Q2: the ladder
  lives on the current model's card, not the
  original's chat-header chip menu).

## Proof

(Filled at merge time with the emulator capture
range and the drive results, per the plan's R1
proof design: reported vocabulary, stored intent
surviving model switches, the clamp notice, the
router-host shapes, scope behavior, the upgrade
migration, Pal seeding on both runners, and the
compaction OFF wire form, each with request-body
evidence.)
