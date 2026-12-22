# DRIFT 0.33.0: agent reserves scale to the window

David's report, 2026-12-21 20:31 EST, from his phone
(T807W, app 0.32.0): every Code-mode first message
died instantly. All three suggestion cards he tapped
(Python hello world, Explore my workspace, HTML
landing page) ended at "Worked for 0s" over this
error:

    Run failed: even after shedding, the floor does
    not fit: identity, environment, and skills index
    at their loaded sizes (469) plus the conversation
    and answer reserves (24192) come to 24661 tokens,
    over the window of 8192 tokens

Chat mode was unaffected; his AlphaSi chats worked
all evening. The failure is Code mode only, and it
is total there: no agent run against that model
could ever start.

## Root cause (the formula, from the code)

Two numbers met that were never sized for each
other.

One, the window. AlphaSi is David's own server door
(https://ai.itak.live/v1, his Qwen4 build, real
context 131,072). The app learns a remote model's
window from the models.dev catalog
(AgentRunner.windowFor: entry value first, then
catalog facts). AlphaSi is not in the catalog, so
the window was unknown and the shell assumed
ASSUMED_WINDOW_UNKNOWN = 8192. His phone's
diagnostics carry the line verbatim: "agent run:
window unknown for AlphaSi, assuming
ASSUMED_WINDOW_UNKNOWN=8192".

Two, the reserves. Context assembly
(core/07-agent-loop/src/assembly.rs) charged the
brain class's reserve row whole:

    reserves = caps.reserve_conversation
             + caps.reserve_answer
    floor    = identity_loaded + environment_loaded
             + skills_loaded + reserves
    refuse if floor > window_tokens

The server door maps to the cloud brain class
(AgentRunner.brainClassFor: a remote entry that is
not a free door is "cloud"), whose row in
pa-config is reserve_conversation 16,000 plus
reserve_answer 8,192 = 24,192, sized for cloud
windows of 128K and up. Charged whole against the
assumed 8,192 window:

    floor = 469 + 24,192 = 24,661 > 8,192

Shedding could not help: shedding only removes
standing parts (perception, memory, playbooks,
tools), and the floor is identity, environment,
skills index, and the reserves, none of which shed.
A reserve is a budget, a hold-back of room for the
conversation and the answer. The defect is that the
hold-back was a fixed toll sized for a huge window,
larger than this whole window, so a fresh
one-message thread could never start.

## What changed

The reserves are window-aware now, in the assembly
itself (core/07-agent-loop/src/assembly.rs). Each
reserve clamps to a named fraction of the effective
window, never below a named minimum, all four
values new named settings in pa-config:

- reserve_conversation_window_fraction = 0.25
- reserve_answer_window_fraction = 0.125
- reserve_conversation_min_tokens = 256
- reserve_answer_min_tokens = 128

    reserve = min(class row,
                  max(fraction * window, minimum))

When the floor still does not fit after that clamp,
the reserves shrink further toward their minimums,
sharing the room the floor parts leave in
proportion to how far each reserve sits above its
minimum, before any refusal is written. A scale
line rides the assembly report's shed list whenever
the charged reserves differ from the class row
("the reserves scaled to the window of 8192
tokens: conversation reserve 16000 to 2048, answer
reserve 8192 to 1024"), and the report now carries
the charged reserves themselves
(reserve_conversation, reserve_answer) in its JSON,
so the next tight window is diagnosable from the
report alone.

David's exact case under the new math: floor parts
469, window 8,192, cloud row. Conversation reserve
min(16000, max(2048, 256)) = 2,048; answer reserve
min(8192, max(1024, 128)) = 1,024; floor 469 +
3,072 = 3,541, inside the window, and the run
starts. At 131,072, AlphaSi's real window, the
fractions allow more than the row, so the row
charges whole: the clamp only ever shrinks a
reserve, never grows one. The brain-class budget
law is unchanged: the rows, the standing caps, and
the shed order all stand as the plan wrote them.

Two supporting changes:

- The smallest supported window is a named setting,
  context_min_window_tokens = 1024. Below it the
  assembly refuses, and both refusal shapes now say
  in plain words what to do: "This model's window
  is too small for an agent run; pick a model with
  a bigger context window in the model picker." The
  token counts stay in the message for diagnostics;
  they are no longer the whole message.
- The unknown-window assumption is a named setting
  now, assumed_window_unknown_tokens = 8192 in
  pa-config, read by the shell through the agent
  config JSON (nativeAgentConfigJson). The Java
  constant remains only as the mirror fallback when
  that read fails, the same pattern as
  hero_emblem_size_dp. The value did not change:
  raising the assumption was not the fix and would
  have been a lie about a window the app does not
  know. The load-bearing change is the clamp.

## Tests

core/07-agent-loop/src/assembly.rs, four new tests:

- davids_phone_case_cloud_reserves_no_longer_refuse_an_8192_window:
  the phone's exact numbers (cloud class, floor
  parts 469, window 8,192, one tool family) now
  admitted, reserves charged at 2,048 and 1,024,
  conversation budget 8192 - 1669 - 1024.
- fresh_agent_run_is_admitted_at_4096_and_2048: the
  same fresh agent assembly at 4,096 (reserves
  1,024 and 512) and 2,048 (512 and 256, the tool
  family sheds to fit), budget math asserted at
  both.
- reserves_stay_at_the_class_row_on_a_huge_window:
  at 131,072 the cloud row charges whole and no
  scale line is written.
- window_below_the_supported_minimum_refuses_in_plain_words:
  a 512 token window refuses with the way out named.

core/01-config: reserve_scaling_defaults_are_the_named_values
pins the six new defaults and the cloud row's
24,192 total, so the row and the clamp cannot
drift apart silently.

Two existing scenarios were adjusted to the new
law, both disclosed here: the playbook shed test
works at a 230 token window, below the supported
minimum, so its settings now pin the clamp off
(fractions 1.0, minimums 0, minimum window 0) to
keep the exact shed arithmetic it was written
against; and the two session compaction tests ran
at a 1,000 token window, now below the minimum, so
their window is 1,024, which keeps their 0.5
trigger scenario intact (five 150-token messages
still cross it).

## Emulator proof

Both halves driven on the ubuntu-server emulator
against a local stub door (an OpenAI-style stub
serving one uncatalogued model, stub-model-x1, so
the app cannot learn a window and assumes 8,192;
the provider is a plain custom endpoint, so its
brain class is cloud). The drive: add the stub
provider, switch the workspace home to Code mode,
tap the "Create a Python hello world and run it"
suggestion card.

On 0.32.0 (the shipped build, reinstalled for the
proof): capture 192 shows the exact refusal in
the chat: "identity, environment, and skills
index at their loaded sizes (474) plus the
conversation and answer reserves (24192) come to
24666 tokens, over the window of 8192 tokens",
Work summary at "Worked for 0s", 0/0. The floor
parts read 474 on the emulator against 469 on
David's phone (the identity and skills load
differs slightly by surface); the signatures
24,192 and 8,192 match his phone exactly. The
stub logged zero POST /v1/chat/completions for
the whole drive: the refusal happens before any
model call, as on his phone.

On this build, the identical drive: capture 194
shows the finished run in the same chat shape:
the card text as the user message, the stub's
answer ("Hello from the stub.") under the
ALPHA83 label, a Work summary card at 1/1 steps
with its progress bar full, and a Verification
card under it. The stub logged exactly one POST
/v1/chat/completions for the run (stream=true, no
tools field, the one user message), answered with
ordinary OpenAI SSE chunks. "Worked for 0s" is
the UI's own wording: the stub answers instantly,
so there is no longer worked time to show; the
step count 1/1 and the answer in the thread are
the completion evidence. Capture 195 is the same
chat (the summary card did not expand on tap).

Getting this proof took three attempts worth
recording plainly: the first two crews drove the
same emulator at the same time and corrupted each
other's inputs, and two early success reports did
not survive a check of the capture files (the
claimed captures did not exist). The captures
cited above were re-driven one crew at a time and
verified from the files themselves. The stub the
app actually calls listens on the server at
localhost:8911 through adb reverse (a second
instance on 18923 sat unused); the app refuses
plain http for non-loopback hosts, so 10.0.2.2
was never a working address for it.

## Gates

- cargo test --workspace: 992 passed, 0 failed
  (987 at 0.32.0, plus 5 net new: 1 config, 4
  assembly).
- cargo clippy --workspace --all-targets: no code
  warnings (the per-crate manifest lint-inheritance
  notes predate this build).
- cargo fmt --check: clean.
- readelf sweep of the finished APK: six libraries
  (libggml-base, libggml-cpu, libggml, libllama,
  libmtmd, libphoneagent); NEEDED entries are
  sibling libraries and libc/libm/libdl only.
- Signer: SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  unchanged.
- No-secret grep over the diff: no matches.
- APK: 104,585,110 bytes, 272,490 bytes under the
  104,857,600 limit.

## Honest gaps

- All proof is emulator-side against a stub door.
  The closing proof is David's phone: a Code-mode
  card tap against the real AlphaSi door, whose
  window the app still does not know (the
  assumption stays 8,192, now survivable because
  the reserves scale).
- The stub run is a one-step run with no tool
  calls: it proves a fresh agent run is admitted
  and completes against an unknown-window cloud
  model. A long multi-step run against a small
  window, where compaction and shedding do the
  work over many steps, is covered by the session
  and assembly tests, not by a live drive.
- The app still cannot learn AlphaSi's true
  window: it is not in the models.dev catalog and
  the door's /v1/models answer carries no window
  the app reads. With the clamp that costs
  headroom, not the run.
