# DRIFT 0.36.12: parity batch 3, the built-in free
provider's pooled wire-probing shape (NG9) and custom
model IDs from the picker (NG11)

Shipped 2026-12-23 as versionName 0.36.12, versionCode
56, through pull request #2 under the PR flow. Branch
release/0.36.12 off phase1-chat-apk at f27bd4f (the
0.36.11 STATUS commit on top of squash commit
3ffc191). Four lanes (core, shell, picker, router),
each built in its own worktree and merged into the
release branch, then one integration fix found by
driving the merged build.

Wait gate: the batch waited until the feed carried
0.36.11 / versionCode 55 and repo HEAD was the
0.36.11 release commit. The gate cleared
2026-12-23 17:41:52Z.

## NG9: one built-in provider named Harness

The two static presets (Kilo, Pollinations) are gone.
In their place is one built-in preset, id "harness",
name "Harness", in the core preset list beside the
server door, custom, Ollama, and LM Studio. The
Providers screen on a fresh install shows exactly
one built-in card (capture 356: "Harness, Built-in,
15/15 models, Active" against the live catalog).

The pool. The fallback pool is exactly two models:
kilo-auto/free (note "Kilo · ~200 req/hour per IP")
and openai-fast (note "Pollinations · ~4 req/min
per IP"). A refresh replaces the Kilo half with the
filtered Kilo catalog: GET {kilo base}/models, keep
entries that are free AND list tool support, dedupe;
Pollinations (openai-fast) is always last. The
refreshed list is cached with a source tag
(harness_catalog_source_tag, "kilo-free-v1"); a
cache whose tag does not match the current setting
is not served, and the picker falls back to the
two-model pool. Proof against a local fixture
server: capture 357 (refreshed list: two fixture
free tool models with the Kilo note, openai-fast
last with the Pollinations note; the paid model and
the free model without tool support are absent),
capture 358 (same list restored from cache after a
relaunch with the fixture server down), capture 359
(fallback pool after the cached tag was corrupted:
kilo-auto/free and openai-fast only).

Routing. A pooled model never touches the Zen base.
openai-fast posts to the Pollinations base, any
other pooled id to the Kilo base, path
/chat/completions, chat wire, no Authorization
header, no Zen headers. Fixture log proof: POST
/poll/chat/completions for openai-fast (capture 361)
and POST /kilo/chat/completions for a Kilo pooled
model (capture 363), both with authorization null
and no x-opencode-session.

Custom models and the Zen wires. A model that is
not in the pool is a Zen model. On first use the
app probes three wires in order, each with a
16-token body asking for the single word ok: chat
({zen}/chat/completions), Anthropic ({zen} with
the trailing /v1 removed, then /v1/messages),
Responses ({zen}/responses). A 2xx body containing
both "type":"error" and "error" does not count as
an answer. The winning wire is pinned per model
(prefs key prefix wire_pin_, values ANTHROPIC and
OPENAI_RESPONSES) and reused without probing again,
including after a force-stop and relaunch. Proof:
fixture-zen-a took chat probe (404), Anthropic
probe (200), then the real request on the Anthropic
wire with the full Zen header set (capture 365);
the second chat and the post-relaunch chat sent no
probes (capture 368; prefs read
wire_pin_fixture-zen-a = ANTHROPIC).
fixture-zen-b's chat probe answered 200 with an
Anthropic-shaped error body and was rejected; the
Anthropic probe 404'd; the pin landed on Responses
and the chat ran on /responses (capture 370; prefs
read wire_pin_fixture-zen-b = OPENAI_RESPONSES).
fixture-zen-c failed all three probes (500 each),
kept no pin, and its real request went out on the
default chat wire, surfacing the model's own error
("zen chat down", capture 374).

Zen headers and keys. Every Zen request carries
x-opencode-session (one process-stable UUID),
x-opencode-request (fresh per request),
x-opencode-client: harness, x-opencode-project:
default, and User-Agent AndroidHarness. The key is
the record's own, else any OpenCode-branded
provider's key; with no key the request goes
anonymous and gains HTTP-Referer
https://github.com/Sanuu7/AndroidHarness and
X-Title: Harness, and any Authorization or
x-api-key header is stripped. All of this was
visible in the fixture log for the probe drives.

Sanitize and the gate. When the stored model is no
longer pooled and no longer custom, the provider
quietly lands on the first pooled model that
answers the sanitize order: the default model when
it is pooled, else the first non-Pollinations
pooled model, else Pollinations. Proof: with
fixture-zen-c removed while selected, a relaunch
sent the next chat as fixture/free-alpha (the
first pooled Kilo model of the fixture pool); with
the fallback pool restored, the same stale
selection sent as kilo-auto/free (capture 378).
Forcing the stale model inside a live chat (select
it, remove it in the picker, send) surfaces the
gate wording exactly: "<model> is no longer
available in Harness. Refresh the model list and
choose an available model." (capture 376).

Settings. All values are named settings in
core/01-config: harness_enabled (true),
harness_zen_base_url, harness_kilo_base_url,
harness_pollinations_base_url,
harness_default_model (kilo-auto/free),
harness_catalog_source_tag (kilo-free-v1),
harness_probe_enabled (true), and the four probe
knobs (connect 30000 ms, write 60000 ms, read
90000 ms, max tokens 16). The shell reads them
through the provider config JSON; the Java fallback
values in ProviderPresets are only for a missing
config key and never govern a running build.

The free shelf. Router candidates for a harness
record now come from the pool in pool order (the
active model first only when it is pooled), because
the core presets JSON now emits freeShelf and
defaultModelWindow, fields the router already read
but the core never sent; the Harness free shelf
engages for the first time in this release.

## NG11: custom model IDs from the picker

Each remote provider's section header in the model
picker carries a "Custom model" entry (capture
357); local sections never have one. The dialog
(capture 364) is titled "Add custom model", body
"Add any model ID supported by <provider name>.",
one single-line Model ID field (hint "e.g.
meta-llama/llama-3.3-70b"), a "Reasoning model"
checkbox subtitled "Enables thinking level ladder
for this model", Add & Select (enabled only for
non-blank text), and Cancel. No other validation.

Custom models are stored per provider (prefs key
prefix custom_models_) as {id, reasoning (present
only when true), custom: true}; an add prepends, a
re-add replaces and moves to the front, there is
no cap, and removing the last one drops the prefs
key. In the picker, customs lead the provider's
list in stored order; when the fetched catalog
also lists the id, the fetched data wins and the
row keeps its Custom mark (capture 382). Rows show
the " · Custom" subtitle tag and a remove button
(content description "Remove custom model").
Add & Select selects the model for the current
scope at once. Proof: fixture/served-but-unlisted
was added, stored trimmed at the front of the
list, and its chat ran under that exact id
(capture 381); re-adding fixture-zen-a with
Reasoning checked left exactly one row, at the
front, with reasoning stored true (the ladder
itself is NG10, not built here); customs survived
a force-stop and relaunch at the top of the
section (captures 366 and 384); removing
fixture/free-alpha returned its plain fetched row
on the next sheet open (capture 383); removing
every custom and relaunching left the section at
its pooled three with no stale rows (capture 385).

One proof limit, stated plainly: the add in the
drive was typed through adb input text, which did
not carry the surrounding spaces into the field,
so the spaces variant of the prep drive is proven
by the stored value and the trim in the add path,
not by spaces seen in the field.

## Deviations and notes

- Picker entry point. The original puts the add
  action in a provider overflow menu. Our sheet's
  sections are per provider, so the entry sits at
  the right end of the provider's section header,
  where the provider is named.
- Remove handling. The remove button drops the
  entry from the sheet's cache list rather than
  re-running the merge: the merged cache cannot
  tell a custom-only row from a fetched row marked
  custom, and re-merging would resurrect a removed
  id. A fresh fetch on the next open restores a
  plain fetched row when the provider lists the
  id (capture 383 shows exactly that).
- Integration fix 96fdc81. AddProviderSheet still
  mapped the catalog rows "Kilo" and
  "Pollinations" to the removed preset ids, so both
  Add Provider rows dead-ended after the presets
  were replaced. Both rows now resolve to the
  harness preset; verified live (the Kilo row opens
  a form named Harness with the Zen base and
  kilo-auto/free). ProviderCatalog's featured list
  still shows Kilo and Pollinations as connectable
  catalog services; that is a pre-existing parity
  surface, unchanged.
- Kilo pool membership is the filtered Kilo
  /models list. models.dev enrichment for pooled
  rows comes from the picker's existing catalog
  lookup (context window and capability marks, see
  capture 359), not from a separate intersection
  step.
- Shell details. nativeHarnessFallbackPoolJson is
  implemented in the core but not called by the
  shell (poolJson covers both states). borrowedKey
  also skips records whose hasKey is false.
  sanitize and zenGateError fail soft on a core
  error, with a diagnostic line.
- Route::from_str in the core carries an allow for
  clippy::should_implement_trait with an
  explanatory comment; the name is a JNI-facing
  parse helper, not a FromStr impl.
- Drive method note. The proof drives point the
  harness base URLs at a fixture server through
  files/settings.json. A settings file pushed over
  adb carries the wrong SELinux category, and the
  app then silently reads defaults (an unreadable
  settings file loads defaults by design). Running
  restorecon on the pushed file fixed it; every
  drive result above was taken after that fix, with
  the fixture log as the witness.

## Side deliverable: the onboarding sighting is an
artifact, not a persistence bug

Settled by the first batch 3 coordinator's
investigation and recorded here as ordered. There
is no onboarding-complete flag. HomeActivity.onCreate
gates on hasAnyModel() (a bundled-catalog model
file at exact catalog byte length, or a .part file
over zero bytes) or a non-empty ProviderStore
(app-private SharedPreferences). OnboardingActivity
writes nothing on finish or skip. Every sighting
(0.36.5, 0.36.8, 0.36.9) was an emulator drive from
a fresh or wiped install that never created either
mark; both stores survive force-stop and update
installs, so a real install holding either mark,
including David's phone, cannot reproduce it. Two
open rows came out of the investigation and are
recorded in the ledger as NG38 and NG39; neither
is fixed in this batch.

## Carried forward: binding inputs for the batch
that takes the skills cluster (NG19 to NG23)

The skills cluster did not fit this batch and
slips whole; no format half-conversion landed
here. Two inputs bind the batch that takes it:

1. David's skill format decision (tapped "Adopt
   the standard skill format", 2026-12-23 00:20
   EST): Alpha83 skills converge on the Agent
   Skills standard shape (the Alibaba Cloud / Qwen
   portal format). The description carries
   capabilities and trigger conditions,
   requirements are declared in metadata, tool
   skills get capability tables, selection guides,
   and exact commands. Our extra fields (when,
   apps, tools, keywords) are kept. Screen
   playbooks keep prose steps. The conversion
   lands with NG19 to NG23.
2. The capability router spec (David, 2026-12-23
   00:53 EST, expanded 00:55 EST: "It should route
   skills, mcps, and tools"): a router over skills,
   MCP servers, and tool families. The map is
   generated from the real registries, never
   hand-written. The router reads the real
   definition (SKILL.md, server schemas, tool
   registration) before routing, and never reports
   an installed capability missing for being absent
   from the auto-invoked index. The pattern is Matt
   Pocock's ask-matt, with its two documented bugs
   designed out. It ships with the skills cluster.

## Gates

- cargo test --workspace on the merged tree:
  1,182 passed, 0 failed.
- cargo clippy --workspace --all-targets: no code
  warnings (only the pre-existing per-crate
  manifest warnings).
- cargo fmt --check: clean.
- APK: 133,924,842 bytes (proof build), under the
  146,800,640 cap. versionCode 56, versionName
  0.36.12. Signer SHA-256 unchanged:
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d.
- readelf sweep clean on all six libraries
  (libphoneagent, libllama, libmtmd, libggml,
  libggml-cpu, libggml-base): NEEDED entries are
  siblings or libc, libm, libdl only.
- No-secret grep over the branch diff: no
  credential values (hits are identifiers and
  comments only). No em dashes in new prose.
- The release link OOM-kills on this VM, as in
  0.36.11; the proof APK was built on
  ubuntu-server from the same tree.
