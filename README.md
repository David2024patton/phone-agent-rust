# Alpha83

Alpha83 is a mobile first coding and life assistant that runs on
your Android phone. The phone is the agent's seat: the brain, the
memory, the tools, and the approvals all live in the app, and
computers are arms and eyes it can reach, never a thin client the
phone depends on.

Alpha83 works in two modes, Code and Assistant. Its helpers are
Pros: specialist employees, each with its own name, brain choice,
instructions, knowledge, and tool set. A Crew is a bunch of Pros
together in a group, talking to each other in their own
conversation, each answering from its own brain and tools while
you watch, address one or all of them, and step in at any time.

The app runs a local GGUF model on the phone by default, with
optional cloud providers behind the same surface. Its hands can
work the phone's own apps, fenced by an approvals system that
asks before anything that matters.

Current version: 0.36.69, versionCode 113, as recorded in
app-android/VERSION on this tree. STATUS.md carries the shipped
history release by release.

## Architecture

- `core/` is a Cargo workspace, one Rust crate per module,
  numbered in flow order. Every decision lives in Rust.
- Local inference is llama.cpp, called through a hand rolled
  Rust FFI in `core/04-inference` (the `sys` module, layouts
  copied field for field from the pinned llama.cpp headers,
  commit 4530d1c). No bindings crate sits between Rust and
  llama.cpp.
- `app-core/` is the JNI bridge crate: the thin native surface
  the Android shell calls into the Rust core through.
- `app-android/` is the Android shell, written in Java (206
  Java files under app-android/ on this tree, and no files in
  any other app language there). It hosts the
  core, the screens, the accessibility and privilege services,
  the microphone and speaker, and the updater. No decisions
  live there; Rust decides, the shell moves.
- `shared/` holds the diagnostics and telemetry modules every
  module uses. Telemetry goes to our own collector only.
- `collector/` holds the collector side of that telemetry.
- `docs/hardware/` is the device and model fit reference: what
  each device can actually push, with the source for every
  number. It feeds the fit estimator in `core/02-model-store`
  as data.

## Module map

Every folder under `core/` on this tree, one line each:

- `01-config`: every named value in the app, limits, defaults, and switches; nothing is hard coded anywhere else.
- `02-model-store`: the catalog of downloaded models, the pre-load fit estimator, per-model settings, and device rules as data.
- `03-downloader`: the resumable download engine for models and app updates.
- `04-inference`: llama.cpp session management, streaming tokens, and the think filter that hides model reasoning from the chat surface.
- `05-voice-in`: voice in, frame energy voice activity detection, WAV encoding, and transcription through our own whisper server door.
- `06-voice-out`: voice out, prepares reply text for the speech engine and cuts it into speech chunks.
- `07-agent-loop`: the agent loop, the transport free decision core the shell drives turn by turn.
- `08-tools-chat`: the chat tools family the agent loop can call in chat.
- `09-perception`: the screen reading family, the tools that let the agent see the phone screen.
- `10-actions`: the hands family, the tools that tap, scroll, swipe, type, and launch apps.
- `11-virtual-display`: the virtual display session lifecycle policy, so a long job can run on a second screen.
- `12-approvals`: the safety fence, the permission ladder, app tiers with the BLOCKED floor, and the policy engine behind Allow, Deny, or Ask.
- `13-skills`: SKILL.md playbooks, their format, parsing, loading, and the skill library.
- `14-memory`: the experience store, recall, session checkpoints, and the todo and scratchpad state.
- `15-pals`: Pro presets (Pals in the code): brain choice, prompt, tools, and strictness, shipped as data.
- `16-cloud-brain`: the optional OpenAI compatible cloud client, off by default; the local model is the default brain.
- `17-local-api`: an empty placeholder crate, the named home for a future local API; nothing is served from it yet.
- `18-provider-router`: the provider router, handing a conversation to the next model when one hits its limit or fails.
- `19-connector-github`: GitHub sign-in and read tools.
- `20-connector-gitlab`: GitLab sign-in and read tools.
- `21-connector-forgejo`: Forgejo, Gitea, and Codeberg sign-in and read tools.
- `22-connector-bitbucket`: Bitbucket sign-in and read tools.
- `23-connector-azuredevops`: Azure DevOps sign-in and read tools.
- `24-connector-sourcehut`: SourceHut token sign-in and read tools.
- `25-tools-workspace`: the workspace tools family for Code mode, file reads and writes, search, and shell commands in one workspace folder.
- `26-output-rules`: the harness output rules, applied by the harness itself as a text transform.
- `27-documents`: PDF reading, OCR, and document writing.
- `28-reasoning-cel`: the bounded CEL evaluator for custom reasoning mappings.
- `29-brief`: the morning brief shown on the Assistant home.
- `29-crew-roster`: the master Pro list's crew side and pull-ins, how a Pro outside a crew gets brought in.
- `29-crews`: Crews, named groups of two or more Pros who hold a conversation together.
- `29-drafts`: drafts held for your tap, prepared work that waits for approval instead of dying.
- `29-github-provision`: GitHub token provisioning into the local toolchain.
- `29-github-workspace`: GitHub workspace import, connect, and publish.
- `29-privilege-bridge`: Alpha83's own privilege bridge, the built-in privileged server and its start flow.
- `29-pro-creation`: the Pro creation skill's write road, how a new Pro gets created and saved.
- `29-standing-jobs`: standing jobs for the Assistant, playbooks on a clock.
- `29-tools-settings`: the agent settings tools, finding and changing app settings by key.
- `29-workspace-config`: per-workspace config documents and their trust checks.
- `30-key-pool`: multiple API keys per provider with rotation.
- `30-projects`: projects and thread folders.
- `30-provider-chatgpt`: the ChatGPT subscription provider.

## Updates

Alpha83 updates itself from our own feed at
https://pulse.itak.live/feed/ . The feed carries two files:
version.json, which names the newest version, its size, and its
SHA-256, and the APK itself. The in-app updater checks the feed,
downloads the APK in the background, verifies it (SHA-256 and
the signing certificate, failing closed), and walks a state
machine (UpdateState in the shell: idle, offering,
downloading, verifying, ready, installing, refused, failed) so an
update is never a silent surprise and a failed check never
installs. Publishing is done by app-android/release.sh, which
uploads the APK first, refreshes version.json last, and reads
both back over HTTPS to prove what the phone will get.

## How this repo is organized

- `docs/PARITY-LEDGER.md` is the parity record: the gap list
  against the original app this one copies, with a status for
  every item.
- `docs/HARNESS-PLAN.md` is the plan: the phases, in order,
  with the gate that proves each one.
- `docs/campaign/` holds the campaign records, one landing
  state file per release.
- `docs/DRIFT-<version>.md` files record, per release, where
  this app drifted from the original and why.
- `PLAN.md` holds the design study behind the plan, and
  `ENDGOAL.md` holds the goal in the owner's terms.
- `STATUS.md` and `CHANGELOG.md` carry the shipped history.
- `docs/RULES.md` carries the build law for this repo. Read it
  before changing anything.

## Build shape, in brief

There is no Gradle build. app-android/build.sh builds the APK
by hand: llama.cpp is cross compiled first, the Rust core is
built for the phone, and the Java shell is compiled, packaged,
aligned, and signed with the project's own key (see
app-android/SIGNING.md). app-android/release.sh builds and
publishes to the feed as described above. The Rust workspace
gates are cargo check, cargo clippy, cargo fmt, and the module
test suites.
