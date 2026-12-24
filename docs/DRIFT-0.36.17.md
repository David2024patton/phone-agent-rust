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

Gates on the merged head: cargo test --workspace
1,279 passed, 0 failed (the 1,276 of the R1 build
plus the three catalog tests of the suffix fix
below); clippy exit 0 with only the standing
warnings; cargo fmt clean; full-tree javac 348
classes, no errors. The proof APK was built on
ubuntu-server from the branch tree (134,248,426
bytes before the catalog fix; the fix is core-only
and the release build is rebuilt from the merged
tree), installed on the emulator, and the installed
versionCode was verified as 61 by dumpsys before
every capture set. Captures 418-451 in
app-captures/captures. Fixture evidence is the
plain-door log (~/ng10-fixture-log.jsonl on
ubuntu-server) and the TLS kilo log
(~/ng10-tls/kilo-log.jsonl).

- Drive 1, reported vocabulary: captures 422-423.
  The fixture/effortful rows carry reasoning_effort
  "high" and "medium" in the log for the matching
  stored picks.
- Drive 2, NONE and TOGGLE degradations: capture
  427. poolside/laguna-m.1 bodies carry no thinking
  fields, which is the spec's answer for a TOGGLE
  spec without a toggle field (plan 1.5: it degrades
  to AUTOMATIC and sends nothing), and the picker
  shows the "manages its own reasoning effort" line;
  fixture/plain bodies likewise carry no fields.
- Drive 3, the clamp notice: captures 424-426,
  "Requested X-High · Using High" on fixture/wide,
  with the wire carrying "high".
- Drive 4, the router host: NOT PROVEN, for an
  environmental reason, recorded honestly. The TLS
  kilo fixture never received an app POST (its log
  holds only the two setup GET lines). The fixture
  CA could not be made trusted inside app processes:
  the bind mount into the conscrypt APEX store lives
  in the root mount namespace, app processes fork
  from zygote's namespace, toybox nsenter on this
  emulator cannot enter another namespace, and the
  last resort (restarting zygote so the new zygote
  inherits init's namespace) destabilized the
  emulator framework (system_server crash loop) and
  was abandoned. The four sends and their expected
  shapes stand ready for the first healthy rig:
  effortful at Medium carries {"reasoning":
  {"effort": "medium"}}; laguna On carries
  {"reasoning": {"enabled": true}}; laguna Off
  carries {"reasoning": {"enabled": false}};
  effortful with stored Off carries {"reasoning":
  {"effort": "none"}}. What this release does prove
  about the router road: the ours-only
  {"reasoning": {"exclude": true}} shape is deleted
  from every code path (a source sweep finds no
  "exclude" construction), and the string "exclude"
  appears 0 times in both fixture logs.
- Drive 5, scope: captures 440-444. The global,
  This chat, and All chats picks resolve
  independently and the per-chat pick is the one on
  the wire. Caveat: after an app restart the picker
  opens on the All chats view rather than the This
  chat view; the stored per-chat level is intact,
  is shown under This chat, and is used on the
  wire.
- Drive 6, the upgrade migration: captures 418,
  420, 428. A stored boolean on comes forward as
  High; a stored off resolves per the model's spec
  (effortful shows "Requested Off · Using Medium",
  its reported default, persisting across a model
  switch and back).
- Drive 7, Pal seeding: captures 445-449. A chat
  seeded by a Low Pal and an agent run seeded by
  the same Pal both carried reasoning_effort "low"
  in the fixture log.
- Compaction: captures 450-451. Two compactions
  fired in a Code run on greenpt/holo2-30b-a3b;
  both summary requests carry no thinking fields.
  That is the OFF wire form for this family on this
  door, not a miss: the door is a local host, and
  both this port (the Compat arm's is_local_host
  rule, pinned by the localhost_compat_is_automatic
  test) and the original (ThinkingSpecs.kt, the
  isLocalHost line) resolve a local-host compat
  door to AUTOMATIC, whose OFF form is no field.
  The OFF mechanism itself is pinned in code: the
  core's compact action carries "thinking": "off"
  (a session test pins it) and AgentDriver runs the
  summary step with the engine level set to "off"
  and restores it after.

Defects the drives found and this release fixed:

- The picker thinking row resolved against the
  wrong entry in the sheet form and did not resolve
  at all in the home form (captures 421 vs 436);
  fixed in 7fc251e and 7e7d574.
- The per-thread migration updated the stored
  thread but not the caller's in-memory copy, so a
  migrated pick did not take effect until a reload;
  fixed in 29207eb.
- The catalog lookup matched model ids by exact
  equality only, while the original's
  ModelsDev.entry falls back to a suffix rule.
  Catalog ids and door ids differ in vendor
  prefixing both ways: the live greenpt feed keys
  holo2-30b-a3b bare while doors report
  greenpt/holo2-30b-a3b, so catalog facts and
  reasoning facts silently missed for that whole
  class. Fixed in 4802177 (exact still wins; the
  suffix rule is the fallback), with three unit
  tests. The fix does not change holo2's result on
  the localhost fixture door (AUTOMATIC by the
  local-host rule in both implementations); it
  changes real doors whose prefixing differs.

Side observations, not R1 pass conditions: the
home form's top selector still reads "No model"
after a picker selection marks a model Current
(driver observation during Drive A), and the
Drive 5 picker-view caveat above.

NG10 stays OPEN after R1: R2 (Anthropic and
Responses wire fields), R3 (the Gemini transport,
closing KG6), R3b (the local-engine wire binding),
and R5 (the custom reasoning editor) remain, per
the plan.
