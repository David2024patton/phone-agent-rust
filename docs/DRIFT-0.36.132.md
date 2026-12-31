# DRIFT 0.36.132: raise the per-reply output budget

## What this release is

David's order of 2026-12-30 23:43 EST, in substance:
the app is not finishing anything. Replies keep
getting cut off. Something needs to be raised.

Base: main at c511d43 (0.36.131 records). Version
0.36.132, versionCode 123.

## Diagnosis: where the 1,024 lived

Read from the code before anything was changed.

1. The governing site is one setting. `Settings`
   in core/01-config carries `max_tokens`, documented
   "Cap on tokens generated per reply", and its
   shipped default was 1024 (settings.rs, the
   `Default` literal). Every chat path reads that
   one value:
   - The shell reads it through JNI
     (`Core.nativeMaxTokens`, app-core core_jni.rs).
   - ChatAgentLoop passes it on every plain chat
     send; AgentDriver falls back to it whenever a
     step action carries no per-step `max_tokens`
     (no Rust driver code emits one, so the fallback
     is the value every agent step rides on).
   - The value crosses provider_jni.rs into
     `build_wire_body_from_json` (core/16-cloud-brain
     stream.rs), which hands it to all four wire
     builders: chat completions emits `max_tokens`,
     Anthropic emits `max_tokens`, OpenAI Responses
     emits `max_output_tokens`, Gemini emits
     `generationConfig.maxOutputTokens`. One value,
     four spellings, no second cap in any builder.
   - The local on-device engine rides on the same
     value: LocalProvider generates with
     `cappedTokens(Core.nativeMaxTokens())`, and the
     multimodal road does the same. `cappedTokens`
     only lowers the request against the per-model
     fit record (LocalLimits.output, the device-fit
     share of the context window); it never raises
     it. So the setting governs local output too,
     with the fit record as a hardware ceiling under
     it, which is the right shape and is unchanged.
2. One sibling literal in a request path:
   `ANTHROPIC_DEFAULT_MAX_TOKENS: u32 = 1024` in
   core/16-cloud-brain/src/request_anthropic.rs, the
   fallback an Anthropic request rides on when the
   caller passes no cap (Anthropic refuses a request
   without the field, where the chat wire reads a
   zero cap as "the door decides"). In the app flow
   the caller always passes the setting, so this
   floor was dormant, but it was a second hard-coded
   1,024 in a request builder and it comes out in
   this release: the constant now aliases the config
   default instead of carrying its own number.
3. Budgets that are NOT the chat answer budget, read
   and deliberately left alone, each already a named
   setting or a different mechanism:
   - `compaction_summary_max_tokens` (default 4096):
     the compaction summary call's own budget. The
     settings file documents it as deliberately
     separate from `max_tokens`: a summary is not an
     answer.
   - `provider_probe_max_tokens` and
     `harness_probe_max_tokens` (16 each): connection
     probes that ask a door to say one word back.
   - The thinking ladder's reasoning budgets
     (reasoning_defaults, thinking_specs, the model
     catalog's budget_tokens ranges): how much a
     model may think, not how long its answer may
     run.
   - `LocalLimits.output`: the per-model device-fit
     record described above, a ceiling the local
     request is lowered to fit, never a request
     budget of its own.
   - The 1024 at request_gemini.rs line 224 is a
     test argument, not a cap. The 1024 in
     core/07-agent-loop/examples/kilo_live.rs is a
     development example, not a shipped path.
4. The persisted-value trap: settings save as a
   whole-file JSON, so any phone that has ever saved
   settings carries `"max_tokens": 1024` written out.
   Raising only the compiled default would leave
   every installed phone on the old wall. The store
   already has the cure as a house pattern (the
   pre-0.29.0 identity core, the pre-0.36.8 feed
   address: a stored value equal to the old shipped
   default is an untouched default and upgrades on
   load; a value the user chose differs and stands).
   This release applies the same pattern to
   `max_tokens`.

## The naming call

The brief suggested a name in the style of
`chat_output_token_budget` and left the pick to fit
the file's vocabulary. The field stays `max_tokens`.
Reasons: the file's own vocabulary already names this
exact concept `max_tokens`, sitting in a family with
`compaction_summary_max_tokens`,
`provider_probe_max_tokens`, and
`harness_probe_max_tokens`; the name is also a stored
settings key, a workspace harness.json key, and the
settings-tool catalog key, so renaming it would break
stored files and documents on every installed phone
for no change in behavior. What was broken was never
the name; it was the value, and the one sibling
literal. Both are fixed here. The shipped default is
named once, `DEFAULT_MAX_TOKENS` in pa-config, and
the Anthropic fallback reads that name.

## What changed

- `Settings::default().max_tokens`: 1024 to 8192,
  through the new named constant
  `pa_config::DEFAULT_MAX_TOKENS`. The field's doc
  now says plainly that every chat request builder
  sends this value as the output budget and the
  local engine generates against it.
- store.rs load: a stored `max_tokens` of exactly
  1024 (the pre-0.36.132 shipped default) upgrades
  to the current default on load, following the
  existing untouched-default pattern. Any other
  stored value stands as the user set it.
- request_anthropic.rs: `ANTHROPIC_DEFAULT_MAX_TOKENS`
  is now an alias of `pa_config::DEFAULT_MAX_TOKENS`;
  no request path carries its own output-cap number.
- Tests: the config defaults test pins 8192; two
  store tests pin the upgrade (stored 1024 loads as
  8192) and the respect (stored 3000 loads as 3000);
  a new wire test in stream.rs pins that every one
  of the four wire builders emits the setting's
  value as its output budget, and that a changed
  setting value changes what is emitted; the
  Anthropic zero-cap test now pins the floor at the
  config default.

## The settings surface

No new UI. The setting already lives where settings
of its kind live: the settings-tool catalog row
("Cap on tokens generated per reply.", key
`max_tokens`, changeable through the agent settings
tools) and the context sheet's value card, which
reads `Core.nativeMaxTokens()`. Both pick up the new
default and any stored change with no work.

## Honest limits

- The load upgrade cannot tell an untouched default
  from a cap a user set to exactly 1024 by hand:
  both are the same stored number. It fires on any
  stored 1024, including one set deliberately after
  this release, so 1024 exactly is the one value
  that cannot be stored durably across a restart.
  Every other value can. That is the honest cost of
  the house pattern, the same trade the feed-address
  upgrade already makes, recorded here rather than
  hidden.
- The budget is a request ceiling, not a promise: a
  door with a smaller window or its own cap still
  rules its side, and the local engine still lowers
  the request to fit the model's fit record. What
  changed is that the app no longer walks in asking
  for 1,024.
