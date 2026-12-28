# Rust Rebuild Plan: PocketPal Brain + ClosePaw Hands, One Android App

Written 2026-12-15. Plan only. No app code exists yet.
Method: Craft Anything DEEP study of both source repos (details in section 1),
plus direct reads of key files in the clones to name modules precisely.
Clones: `~/workspace/phone-agent-rust/source/closepaw` (commit 75dae26) and
`~/workspace/phone-agent-rust/source/pocketpal-ai` (commit d09af07, v1.25.1).

---

## 1. How this study was done (Craft Anything, DEEP mode)

Craft Anything was already on this VM from the 2026-12-14 AlphaFlux study:
clone at `~/workspace/craft-anything` (commit ad20226), prebuilt CLI at
`~/workspace/craft-anything/target/release/craft-anything-cli`. It was reused
as-is; no rebuild was needed. It was driven over its MCP server with `--deep`
and `--allow-run`, the same pattern as the December 14 runs in
`~/workspace/craft-runs/`. Driver script and call lists are saved beside the
outputs (`run_study.py`, `*-calls.json`).

Outputs per repo live in `~/workspace/phone-agent-rust/craft-anything/<repo>/`:
numbered JSON per tool call, `evidence-bundle.json` (the full evidence export),
`craft-anything-report.md` (the tool's own report command output), the
`study.cany` project, and `run-log.json`.

### Tools that ran, per repo

Both repos: `core_brief_write`, `core_target_open`, `core_target_triage`,
`app_source_import`, `core_archive_show`, `android_app_graph_build`,
`app_folder_explain`, `app_ledger_build`, `core_evidence_show`,
`core_evidence_export`, `core_session_show`, and the `report` command.

PocketPal only: `js_app_map` (its TypeScript graph tool). This produced the
single richest breakdown: 9,684 nodes, 20,490 edges, 1,553 source files,
598 endpoints, 24 routes (first page of 500 modules returned inline; the full
record is retained in the evidence bundle).

### What Craft Anything found, in its own numbers

- ClosePaw source import: 904 files examined, complete coverage. Languages:
  615 JVM (Kotlin), 90 Markdown, 34 Python (eval tooling), 155 other.
  Archive inventory: 2,154 entries, 1 nested container (the Shizuku APK
  bundled under `eval/tools/`).
- PocketPal source import: 2,180 files examined, complete coverage.
  Languages: 1,053 TypeScript, 429 TSX, 81 JSON, 71 JavaScript, 43 JVM,
  15 Apple, plus 467 other.
- Rebuild ledgers (the expectations a duplication must meet): PocketPal 83
  expectations, ClosePaw 8. PocketPal's ledger names its entry point
  (`index.js`), its network surface (Hugging Face, PalsHub API, Weblate), and
  two routes that matter most for us: the app also runs a local OpenAI-style
  server with `/v1/models` and `/v1/chat/completions`. ClosePaw's ledger only
  caught network calls from its bundled trace-viewer web assets; the ledger
  builder is JS-graph oriented and largely blind to Kotlin (see limits).

### Tools that could not run, with the reason (nothing faked)

- `core_feature_find` (feature tracing): refused on both repos. It is a
  native machine code tool and answered "A folder is not native machine
  code." Feature tracing on source folders is not something this build of
  Craft Anything does.
- `android_app_graph_build` on a source tree: it is built for APK packages.
  On the folders it projected the manifests it could see and found
  ClosePaw's bundled `eval/tools/shizuku.apk`, but it states plainly that
  binary AndroidManifest.xml components and permissions are not decoded by
  this projection. Partial value only.
- `app_folder_explain`: built for installed app folders. On source trees it
  only weakly identified the Gradle wrapper JAR and `package.json`. Low
  value here, kept for the record.
- The `report` command: renders only findings recorded through
  `core_finding_record`, which this study did not use, so both
  `craft-anything-report.md` files carry the brief, the method, the
  limitations, and the evidence ledger, but no findings section. The real
  breakdown lives in the JSON outputs and evidence bundles.
- The full `rebuild` flow (Craft Anything has a coding agent build the
  duplicate, then checks it): not run, on purpose. This task is plan-only.
  The ledger expectations above are the blueprint input that flow would
  consume; section 4 turns them into the Rust shape.

Where the sections below name Kotlin or TypeScript files and line-level
behavior, that comes from direct reads of the clones (Craft Anything's
source import does not extract Kotlin symbols; it does extract JS/TS
exports, imports, functions and strings, which is why PocketPal's module
evidence is deeper). Each good part below says which source backs it.

---

## 2. The good parts, app by app

### ClosePaw (the hands): what to take

Evidence: Craft Anything source import and inventory, plus direct reads of
`app/src/main/kotlin/ai/closepaw/`.

1. **Two-phase turn runner.** `agent/AgentTurnRunner.kt` (255 lines) splits
   every turn into a planning phase (`TurnPlanningPhaseRunner`) and an
   execution phase (`TurnExecutionPhaseRunner`), with a
   `TurnErrorClassifier` and a `LoopDetectionPolicy` in
   `agent/cognition/policy/`. The agent cannot ramble forever: loops are
   detected and turns are classified when they fail. Take the design whole.
2. **Perception as a module with filters.** `perception/Perceptor.kt`
   (393 lines) turns the accessibility tree into a compact `ScreenSummary`,
   with its own config and diagnostics (`PerceptorFilterConfig`,
   `PerceptorDiagnostics`). The model never sees the raw tree. Take the
   design whole.
3. **Action executors, one per gesture.** `tool/action/` has a resolver
   (`TargetResolver`), per-gesture executors (Click, LongPress, Scroll,
   Swipe, Type), a `UiChangeDetector` and `PostActionAnalysis`: every action
   is verified against what the screen did next. Take the design whole.
4. **The safety system is the best part of either repo.**
   `tool/AppClassifier.kt` tiers every app. Bundled BLOCKED apps (banking,
   authenticator, crypto) are an absolute floor: a user override that tries
   to soften a BLOCKED tier is refused (`SetOverrideResult.RefusedBlocked`),
   and screen captures of BLOCKED apps are masked before they can leak into
   a screenshot or the model's context. Around it sit `tool/PolicyEngine.kt`
   (181 lines), per-app approval prompts, and a hard-block list with no
   settings override. Take the design whole, and take the rule with it:
   some lines are not settings.
5. **Tool registry shape.** `tool/ToolRegistry`, `ToolRouter`, `ToolSpec`
   and one file per tool in `tool/impl/`: `mobile_action`, `open_app`,
   `system_button`, `shell`, `termux_shell`, `browser_script`,
   `delegate_task` (subagents, `agent/subagent/SubAgentRunner.kt`),
   `ask_user`, `scratchpad`, `write_todos`, `remember_experience`,
   `activate_skill`, `wait`, `complete_task`. A clean, extensible tool
   surface. Take the design; the tool set itself is a config choice.
6. **App-skills.** `app/src/main/assets/app_skills/` ships a SKILL.md-style
   folder per package (Chrome, Settings, Calendar, Photos, Files, OsmAnd,
   VLC, Markor, org.tasks, and more): per-app playbooks the agent loads
   when it enters that app. Plus a general `agent_skills/` catalog with
   frontmatter parsing (`agent/cognition/skills/`). Take the design whole;
   it is the cheapest capability multiplier in either codebase.
7. **Shizuku virtual display.** `platform/virtualdisplay/` (18 files) is a
   full subsystem: Shizuku client and service proxy, display/input/shell
   transports, a lifecycle arbiter, capture coordinator, and a viewer with
   touch handling. The agent works on a virtual screen while the user keeps
   the real one. Take the behavior; the implementation is the most
   Android-bound code in the repo (see section 4).
8. **Memory.** `memory/MemoryStore.kt` (279 lines) with a schema and a
   recaller: experiences the agent is told to remember, recalled into later
   sessions. Sessions add checkpoints and a todo state (`session/`).
   Take the design.
9. **LLM layer honesty.** `llm/` is cloud-first (OpenAI-compatible clients,
   Codex OAuth client, retry policies, a model catalog with discovery), and
   it already contains a stub local path: `LFMLLMClient.kt` and
   `LocalLLMConfig.kt` for Liquid AI's on-device SDK, present but not the
   product's center. This is exactly the seam where the PocketPal brain
   plugs in.

### PocketPal (the brain): what to take

Evidence: Craft Anything source import, the `js_app_map` application graph,
the 83-expectation ledger, plus direct reads of `src/`.

1. **The model store is a product by itself.** `src/store/ModelStore.ts`
   is 4,262 lines: model lifecycle (download, verify, load, unload, delete),
   per-model settings with versioned migrations (`utils/modelSettings.ts`,
   `completionSettingsVersions.ts`, `contextInitParamsVersions.ts`), and a
   memory estimator (`utils/memoryEstimator.ts`, `memoryProfile.ts`) that
   predicts whether a model fits before loading it. Take the behavior;
   a Rust version will be far smaller because most of that bulk is React
   Native state plumbing.
2. **Hugging Face flow.** `src/api/hf.ts` (223 lines) plus
   `src/store/HFStore.ts`: search the Hub from inside the app, list a
   repo's files, pick a quant sized to the device, download with progress
   (`services/downloads/DownloadManager.ts`), resume and error handling,
   optional HF token for gated models. Supporting smarts worth copying:
   `utils/ggufHeader.ts` reads a GGUF file's own metadata, `utils/hfResolve.ts`
   resolves revisions, `utils/deviceCapabilities.ts` and
   `utils/hexagonDetection.ts` size the offer to the hardware. Take the
   design whole.
3. **Inference integration shape.** The app talks to llama.cpp through
   `llama.rn` (0.13.0-rc.11) and treats the engine as a replaceable
   completion engine (`src/api/completionEngines.ts`), with a bundled
   local server mode (`src/api/llamaServer/`, `services/localApiServer/`)
   exposing OpenAI-style `/v1/models` and `/v1/chat/completions` (both in
   the Craft Anything ledger). That server shape is a gift for the
   combined app: ClosePaw's cloud client already speaks
   OpenAI-compatible HTTP, so a local engine behind the same surface
   makes local and cloud brains interchangeable. Take the design whole.
4. **Agent loop and Talents.** `services/agent/AgentRunner.ts` runs the
   tool-calling loop with a state reducer (`agentStateReducer.ts`) and
   trigger markers; `services/talents/` is a registry of small, safe tools
   with one engine per talent: Calculate (`expr-eval`), Datetime,
   ReadUrl (with an allowlist, `readUrlAllowlist.ts`), RenderHtml,
   WebSearch (behind an access gate, `searchAccess.ts`). Talents are the
   right size for a small local model: few tools, narrow jobs, hard
   edges. Take the design whole.
5. **Pals.** A Pal is a model plus a system prompt plus settings, saved,
   shared and sold through PalsHub (`store/PalStore.ts`,
   `services/palshub/`, `utils/pal-templates.ts`,
   `utils/systemPromptResolver.ts`, `store/builtinPalModels.ts`).
   For the rebuild, Pals become plain local presets: named config, no
   store needed. Take the design, skip the marketplace.
6. **Voice in and out.** ASR in `services/asr/` (whisper.cpp family:
   energy VAD, speech segmenter, tiered engines) and TTS in
   `services/tts/` (an engine registry over ONNX voices, streaming,
   a thinking-stripper so the model does not read its own reasoning
   aloud), tied together by `services/voice/cascadeEngine.ts` with a
   device gate and a memory-fit check. Take the design; the pipeline
   discipline (VAD, segmentation, memory fit) is the valuable part.
7. **Device rules.** `store/bundledDeviceRules/` and
   `services/deviceRules/`: per-device known-good settings shipped as
   data. On a Dimensity phone this is where "CPU only, 4 threads, this
   context size" lives, as config, not code. Take the design whole.

### What to skip from both

- PocketPal's account, purchases, PalsHub marketplace, feedback and
  benchmark-upload network surface (a large share of its 83 ledger
  expectations is this, plus e2e test tooling noise). None of it serves
  a personal single-user app.
- ClosePaw's trace-compile web backend expectations (its ledger's 8
  items) and its eval harness. Useful to its author, not to the rebuild.
- ClosePaw's Codex/OAuth sign-in machinery. An API key field covers the
  cloud option.
- Either app's UI framework. React Native and Compose both go away;
  see section 4.

---

## 3. The combined app concept

One Android app, working name irrelevant. Two halves, one loop:

- **Brain (PocketPal side):** GGUF models searched, downloaded and run
  entirely on the phone. The agent thinks with a local model by default.
  The provider system is multi-provider by design (settled
  2026-12-15, see section 10): local GGUF, the Anthropic API,
  OpenAI-style APIs, and the free shelf (the Kilo free catalog and
  Pollinations), with models.dev as the catalog source where a live
  catalog is needed. A router module in the provider layer moves a
  conversation to the next model when a free model hits its limit
  or fails, seamlessly, under the guardrails in section 10.
- **Hands (ClosePaw side):** the agent perceives the screen through the
  accessibility tree, acts through per-gesture executors, works on a
  Shizuku virtual display when available, and is fenced by the tier and
  approval system: BLOCKED apps are an absolute floor, unknown apps ask,
  known apps follow the user's standing answer.
- **Voice:** push-to-talk in, spoken answers out, whisper.cpp in,
  ONNX voices out, all on-device.
- **Pals:** a Pal picks the brain (local model or cloud), the system
  prompt, the tool set (chat Talents, phone tools, or both), and the
  approval strictness. Switching Pals is switching jobs.
- **Memory and skills:** remembered experiences and per-app skill
  playbooks carry across sessions, stored locally, exportable.

The local server shape from PocketPal is the internal spine: the agent
loop talks to the brain through one narrow interface whether the brain
is the bundled llama.cpp engine or a cloud endpoint.

---

## 4. Rust reality check

### What can be pure Rust

The engine room. A Rust core library (one Cargo workspace) holding:
agent loop, tool registry and router, policy engine, perception
summarizer, action planning, model store, downloader, inference
session management, memory store, skills catalog, settings. This is
most of the value of both apps, and all of it is platform-free Rust
that can be unit tested on this VM without a phone.

Crates, and what each covers:

- `llama-cpp-2` (the maintained Rust bindings to llama.cpp): GGUF
  loading, context, sampling, grammar-constrained output for tool
  calls. This replaces `llama.rn`. It builds llama.cpp from source
  through CMake; on Android it targets arm64 via the NDK.
- `whisper-rs`: whisper.cpp bindings for speech to text, the same
  engine family PocketPal uses.
- `ort` (ONNX Runtime bindings): TTS voices, matching PocketPal's
  ONNX voice approach. Fallback if `ort` fights the NDK build:
  Android's own `TextToSpeech` through the shim for phase 1, ONNX
  voices later.
- `reqwest` with `rustls`: Hugging Face API and file downloads
  (streaming, resume via range requests), and the cloud brain client.
  rustls avoids OpenSSL cross-compile pain.
- `serde` / `serde_json`, `tokio` (runtime for downloads, streaming
  tokens, the agent loop's async tools), `rusqlite` (memory, sessions,
  model catalog cache; SQLite is also what both originals end up on),
  `zip`/`flate2` if skill packs ship compressed.
- `cargo-ndk` plus the `jni` crate: the build and bridge tooling.
  The Rust core compiles to one `.so` per ABI (arm64-v8a is the only
  one the TCL needs; armeabi-v7a optional).

### What cannot be pure Rust: the thin Kotlin shim

Android gives these only to Java/Kotlin APIs. The shim is one small
Kotlin app module whose whole job is to host the Rust core and expose
platform powers across JNI. It stays thin on purpose: no business
logic, every decision made in Rust.

- **AccessibilityService**: declaring and running the service, reading
  the node tree, performing gestures (`dispatchGesture`), taking
  screenshots (`takeScreenshot`). This is ClosePaw's
  `platform/Accessibility*.kt` layer, and it is the single largest
  shim piece.
- **Shizuku**: the Shizuku API is a Java binder API. The virtual
  display subsystem (ClosePaw's 18 files) shrinks in the shim to:
  create and release the virtual display, inject input, hand frames
  to Rust. The lifecycle policy stays in Rust.
- **Overlays and the floating capsule** (ClosePaw's `ui/capsule/`):
  window manager overlays are Android UI. The shim draws what Rust
  tells it to draw.
- **Notifications, foreground service, permissions, intents**
  (open_app, system buttons), **microphone capture** (AudioRecord
  feeding whisper), **speaker output**, and the **settings UI
  screens** themselves. Compose or plain Views; the shim renders
  state owned by Rust.
- **App install/update plumbing**: the APK is a normal Gradle Android
  app that bundles the Rust `.so` files. Gradle stays; Cargo is
  called from it (the `cargo-ndk` Gradle flow or a prebuild step).

Honest summary: roughly 80 percent of the combined app's logic can be
Rust. The 20 percent that cannot is exactly the 20 percent that makes
it a phone app instead of a library. Anyone who says 100 percent Rust
on Android is selling something.

---

## 5. Module map (grid law: one folder per module, flow order)

The folder tree mirrors the app's flow: a request comes in, the brain
thinks, policy decides, hands act, the result is checked and
remembered. Numbered prefixes carry that order. Shared modules live
once in `shared/`.

```
phone-agent-rust/
  app-android/            Kotlin shim: manifest, AccessibilityService,
                          Shizuku bridge, overlays, mic/speaker, UI screens
  core/
    01-config/            every named value: limits, defaults, switches
    02-model-store/       catalog of downloaded models, fit estimator,
                          per-model settings, device rules as data
    03-downloader/        Hugging Face search, quant picker, resumable
                          downloads, GGUF header verification
    04-inference/         llama.cpp session: load, context, sampling,
                          streaming tokens, grammar for tool calls
    05-voice-in/          VAD, segmentation, whisper transcription
    06-voice-out/         ONNX TTS, thinking-stripper, playback queue
    07-agent-loop/        two-phase turn runner, loop detection,
                          error classification, subagent delegation
    08-tools-chat/        Talents: calculate, datetime, read-url
                          (allowlisted), render-html, web-search (gated)
    09-perception/        accessibility tree to screen summary,
                          filters, screenshot masking for blocked apps
    10-actions/           target resolver, per-gesture executors,
                          UI change detection, post-action analysis
    11-virtual-display/   Shizuku session policy: lifecycle, capture,
                          input routing (transport itself is shim)
    12-approvals/         app tiers, BLOCKED floor, policy engine,
                          approval prompts, standing answers
    13-skills/            app-skill and agent-skill catalogs,
                          frontmatter parsing, per-app playbook loading
    14-memory/            experience store, recall, session checkpoints,
                          todo and scratchpad state
    15-pals/              Pal presets: brain choice, prompt, tools,
                          strictness; built-in Pals as data
    16-cloud-brain/       the provider system: Anthropic API,
                          OpenAI-compatible endpoints, and the free
                          shelf (Kilo free catalog, Pollinations);
                          models.dev as the live catalog source;
                          keys in Android Keystore via shim
    17-local-api/         Phase 15 placeholder: an empty shell;
                          the local API is not built and has
                          no switch in config
    18-provider-router/   David's router: hands a conversation to
                          the next model on limit or failure,
                          seamlessly, under the section 10
                          guardrails; every switch logged with its
                          reason
  shared/
    telemetry/            OpenTelemetry spans and structured logs
    diagnostics/          per-module debug channel, refusal reasons
    lint-gates/           clippy config, fmt, test harness per module
  docs/                   RULES.md, MAP.md, this plan's children
```

Interfaces: modules talk only through typed messages defined in
`01-config`'s sibling contract files per module (each module owns a
`contract.rs`). The agent loop (07) is the only caller of tools (08,
10), perception (09) and inference (04); approvals (12) sits between
the loop and every action, never bypassed; perception asks approvals
before any screenshot leaves the module.

Standing build law, applied per module, no exceptions:

- **Nothing hard coded.** Every limit, label, threshold and default
  is a named entry in `01-config` (context size, thread count, loop
  ceiling, download concurrency, approval timeouts, BLOCKED list
  additions, all of it), readable by a future dashboard.
- **Debugging and lint from birth.** Every module ships structured
  diagnostics (why it refused, what it decided) and passes
  `clippy` and `fmt` gates plus its own tests before it counts as
  done.
- **Telemetry from birth.** OpenTelemetry spans per turn, per tool
  call, per inference, exported to our own collector only, behind a
  config switch with a named opt-out.
- **Features behind switches.** Each module lands behind a named
  settings switch with a named opt-out, measured on and off.

---

## 6. How it runs on David's TCL (Dimensity 7300, 8 GB RAM)

Facts of the phone: MediaTek Dimensity 7300, Mali-G615 GPU, 8 GB RAM.
llama.cpp on this class of chip is a CPU story: the Mali GPU path
(Vulkan) is not where the speed is, and PocketPal's own device rules
approach agrees (its fast paths target Qualcomm Hexagon and Adreno;
a Dimensity gets CPU). Plan on CPU inference, 4 big cores, threads
set in config.

Expectations for local models at Q4, from the earlier phone research
in this project (estimates, labeled as such there and here):

- 1B to 2B models: roughly 10 to 20 tokens per second. Chat feels
  fine. Agent turns feel workable.
- 3B to 4B models (the SOMPOA heresy v2 class at Q4_K_M, 2.71 GB):
  roughly 5 to 9 tokens per second. Fine for chat. For the agent
  loop, every turn is a full think, so a ten-step phone task can
  take minutes, not seconds.
- RAM: a 4B Q4 model plus context plus the app fits in 8 GB, with
  the fit estimator (module 02) refusing loads that would starve
  the phone. Context starts at 2,048 to 4,096 tokens in config;
  the model's headline context number is not the phone's number.

Design consequences, stated plainly:

- **The agent loop must be patient by design.** Fewer, bigger steps;
  perception summaries kept short (ClosePaw's filter discipline
  matters more on a local brain); loop ceiling low; the user sees
  progress in the capsule and can stop or take over at any point.
- **The cloud key option is not a failure mode, it is a feature.**
  Hard or long tasks can be handed to a cloud brain per Pal, with
  the same tools and the same approvals. The local brain is the
  default for privacy and cost, not a religion.
- **Vision is an add-on, not the plan.** The v2 model's mmproj file
  (about 0.67 GB) can be downloaded as an option; accessibility-tree
  perception stays the primary sense, screenshots the exception,
  exactly as ClosePaw is built.
- **Heat and battery:** sustained inference warms the phone and eats
  battery at roughly 1 percent a minute while generating (earlier
  research). Long autopilot runs belong on the virtual display with
  the screen off, and the config carries a battery floor that pauses
  the agent.

---

## 7. Phased build plan (one feature at a time, pushed as made)

**Phase 0: scaffold.** Cargo workspace with the module folders
above, the Kotlin shim as an empty shell that loads the Rust core
and shows one screen, CI gates (fmt, clippy, tests) green, config
module live, telemetry wired to a debug sink. Proof: the APK
installs on the TCL and the shim and core exchange one message.

**Phase 1: brain only (first shippable milestone, see below).**
Modules 01, 02, 03, 04: search Hugging Face in-app, download a
GGUF with progress and resume, verify its header, load it, chat
with streaming tokens. No agent, no phone control.

**Phase 2: Pals and chat tools.** Modules 15, 08: Pal presets, the
five Talents, grammar-constrained tool calls.

**Phase 3: voice.** Modules 05, 06: push-to-talk whisper in, ONNX
(or shim TTS) out, thinking stripped.

**Phase 4: perception and approvals, read-only hands.** Modules
09, 12, shim AccessibilityService: the agent can look and report,
tiers and BLOCKED floor live, approval prompts working. It cannot
touch anything yet. This phase proves the safety system before any
action exists.

**Phase 5: actions.** Module 10 plus shim gestures: tap, type,
scroll, swipe, open app, system buttons, each verified by UI change
detection, all behind approvals.

**Phase 6: virtual display.** Module 11 plus Shizuku shim:
background operation, capsule viewer, takeover.

**Phase 7: skills, memory, cloud brain, local API.** Modules 13,
14, 16, 17: app playbooks, remembered experience, optional cloud
key, optional localhost server.

### First shippable milestone

Phase 1 done and used on the real phone: David opens the app,
searches Hugging Face, downloads the SOMPOA heresy v2 Q4_K_M
(2.71 GB) from inside the app, and chats with it on-device, with
the fit estimator's verdict shown before the download starts.
That is PocketPal's core job, in Rust, on his TCL, and it proves
the hardest technical risk (llama.cpp through Rust bindings on a
Dimensity) before any agent work begins.

---

## 8. Risks and open questions

Risks, briefly: `llama-cpp-2` and `ort` Android cross-builds are
the two most likely build fights (CMake and NDK version pinning);
the AccessibilityService shim is small but permission-sensitive
(Google Play policies do not matter here, sideloading does not
care, but Android version changes can move APIs); Shizuku depends
on a separate app the user must start after every reboot; a local
4B brain will make multi-step autopilot slow enough that the cloud
option may end up carrying the agent phases in practice.

Open questions for David (five, no more):

1. Sideload only, or should the build stay Play-Store-clean just
   in case? (It changes how freely the accessibility features can
   be shaped.)
2. SETTLED 2026-12-15: no single first cloud brain. The provider
   system is full multi-provider from the start (local GGUF,
   Anthropic, OpenAI-style, free shelf). See section 10.
3. Is the localhost local-API server (module 17) wanted at all, or
   is that PocketPal surface area we skip?
4. BLOCKED list: ClosePaw's floor covers banking, authenticator
   and crypto apps. Add anything (messages, email) or keep theirs?
5. Name and icon for the combined app, or does it stay an unnamed
   lab build until phase 5?

---

## 9. Decisions folded in after the plan (2026-12-15)

David asked three follow-up questions after this plan was written:
the best language for maximum phone speed, whether Qwen4 beats the
older small models on the phone, and whether training a larger model
down (distillation) plus the sped-up llama.cpp fork changes the
shape. The answers below were given to David in the main chat the
same day and are recorded here so the plan stays current. The
distillation pilot at the end is an open offer, not an approved
build.

- **Language: Rust engine, thin Kotlin skin, mainline llama.cpp
  doing the math.** The app language is not where phone speed is
  decided; llama.cpp (C++) does the model math in every serious
  phone app, and Rust calls it through bindings with near-zero
  overhead. Rust wins the wrapper job (model loading, memory,
  agent loop, tools, downloads, safety) because it has no garbage
  collector pausing on a RAM-tight phone, and its compiler blocks
  the memory bugs that make long-running C++ agents crash. Kotlin
  stays only where Android demands it. Go is wrong for the phone
  engine (garbage collector, clumsy native bridge) and stays his
  server language. Speed levers that actually matter on the TCL:
  memory bandwidth, quantization format (Q4_0 can beat Q4_K_M on
  Cortex-A78 dot-product cores; test both), thread pinning to the
  four big cores, and ARM kernel quality.
- **The llama.cpp fork does not go on the phone.** David's fork
  (David2024patton/llama-cpp-rdna-boosts, from stew675) measured
  about 33 percent faster generation and 12 percent faster prompt
  reading than stock on the 7900 XTX (2026-11-28 bench, Qwen3.8-27B
  build). Every patch targets AMD RDNA desktop graphics. The TCL
  has ARM cores and a Mali GPU, so none of it transfers, and the
  fork's pinned base predates the newest Qwen models. The phone
  build uses current mainline llama.cpp. The fork's job in this
  project is on the server: it is the fastest engine David owns
  for running a big teacher model on the 7900 XTX.
- **No small Qwen4 exists for the phone yet (checked 2026-12-15
  against the official listings).** The smallest official open
  Qwen4 verified is Qwen4-35B-A3B
  (https://huggingface.co/Qwen/Qwen4-35B-A3B): about 3B parameters
  active per token, but 35B stored plus a roughly 20B engram
  lookup table, about 28.5 GB at 4-bit before overhead. It cannot
  fit the TCL's 8 GB. Smaller open Qwen4 models were announced
  with no sizes or dates. The phone-size pick therefore stays
  Qwen3.5-4B (https://huggingface.co/Qwen/Qwen3.5-4B), the newest
  Qwen actually made in that class. When a small Qwen4 ships, the
  model store (module 02) makes swapping a download, not a
  rebuild.
- **Distillation shape: Qwen4 teaches on the server, Qwen3.5-4B
  learns for the phone.** Qwen4-35B-A3B runs on ubuntu-server
  (fork-accelerated where it applies) as the teacher, generating
  and labeling practice examples of the agent's real job: tool
  calls, screen actions, David's stack and voice. The student is
  the clean Qwen3.5-4B, trained with LoRA (a small adapter layer,
  not a full rewrite; fits the 7900 XTX 24 GB), then quantized to
  Q4 for the phone. Train on the clean base, never the SOMPOA
  heresy v2: the heresy weight edits can disturb the exact output
  behavior tool calling depends on. If an uncensored edit is
  wanted, it goes on after training and the finished file is
  retested before it ships. The heresy v2 remains the stock
  download for the phase 1 milestone; the distilled student is a
  later swap through the same model store.
- **Open offer (awaiting David's pick, made 2026-12-15):** build a
  distillation pilot first, meaning freeze the agent tool list,
  build the example checker (right tool name, right arguments,
  tapped item really on screen), and generate about 3,000 verified
  practice steps with the teacher, so the idea is measured before
  committing a night to a 10,000 to 30,000 example run. The other
  option offered was holding off and shipping the stock
  Qwen3.5-4B. Neither has been chosen yet.

---

## 10. Scope update (2026-12-15): the end goal is the full phone harness

David confirmed the end goal after the plan was written: take
everything learned from the studied apps and build a proper phone
harness. Local models, the Anthropic API, OpenAI-style APIs, and
free models; it taps into his GitHub and connects to everything
through connectors like the studied apps. ENDGOAL.md carries the
same statement in his terms. This changes the end goal, not the
current milestone: the Rust parity rebuild (everything 0.6.0 does)
still lands first, and the harness phases in afterward through the
existing crates (07 agent loop, 08 chat tools, 10 actions, 12
approvals, 13 skills, 14 memory, 16 provider system, 17 local
API, 18 router). The bigger goal does not stall the parity
milestones.

**The provider system (module 16) is full multi-provider.** The
old open question about which cloud brain gets the key slot first
is settled: there is no single first. Providers: local GGUF,
Anthropic, OpenAI-compatible endpoints, and the free shelf (the
Kilo free catalog plus Pollinations). Where a live catalog is
needed, models.dev is the catalog source. Providers and models are
named settings, never hard coded.

**The router (module 18, David's design)** lives in the provider
layer, between the agent loop and the providers. When the harness
runs on free models and one hits its limit or fails, the router
feeds the conversation to the next model and continues where it
left off. The user does not notice the switch in the chat.
Guardrails, taken from AndroidHarness's verified fallback-chain
design plus physics:

- Quota or limit exhaustion switches immediately. Ordinary rate
  limits and temporary failures retry first, with bounded retries.
- A partial reply is never retried or resent: switching happens
  at turn boundaries, or on failures before the first reply token.
- Context windows are respected when picking the next model: never
  hand a conversation to a model whose window cannot hold it. The
  free shelf ranges from 100K to 1M; kilo-auto/free is 256K. If no
  free model fits, fall back in this order: another provider's
  free model, then the local model, and only then surface
  anything to the user.
- The switch is silent in the chat but always written to the
  diagnostics log with the reason (limit, failure, window fit).
  The debugging law outranks invisibility in the log layer.

Free shelf facts (live dig, 2026-12-15): the Kilo free tier is a
shared pool, roughly 200 requests per hour per IP, refusal code
PROMOTION_MODEL_LIMIT_REACHED. Kilo's catalog holds 13
tool-capable free models; Pollinations adds openai-fast at roughly
4 requests per minute per IP. Kilo's own kilo-auto/free router
currently rotates Muse Ember 1.1, Nemotron 3 Ultra, and Nemotron
3.5 Super VL. Our router's advantage is spanning providers, not
just one gateway's pool.

**Connector order:** GitHub first when the connector phase
starts. The rest of the connector shelf phases in after. No
connectors are built during the parity rebuild.
