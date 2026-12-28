# DRIFT 0.36.24: NG10 R3b, the local engine thinking binding

## What R1 left open

R1's spike (DRIFT-0.36.17) ended at Branch B: the pinned
llama.cpp (4530d1c) keeps thinking control in its C++
common layer, which the app neither linked nor shipped,
and the exported C template seam has no thinking variant.
Local models shipped R1 with spec, resolution, and
display only: the ladder was honest about what it showed,
but choosing Off or On changed nothing on the device.

## The wall had a door

The original's own source tree settles how the original
crosses the same wall: its C++ bridge
(source/androidharness, app/src/main/cpp/local_chat.cpp)
links the common layer itself (LLAMA_BUILD_COMMON ON)
and calls common_chat_templates_apply with
inputs.enable_thinking taken from the request JSON
(lines 160 and 251), with LocalThinkingMode
AUTO/THINKING/DIRECT on the Kotlin side. The pinned tree
carries the same common API
(common/chat.h: common_chat_templates_init,
common_chat_templates_apply,
common_chat_templates_support_enable_thinking), and both
of this app's llama build trees were already configured
LLAMA_BUILD_COMMON=ON. The common target was simply
never built and its library never shipped. R3b builds it
and binds it. Nothing about the wall required faking.

## What shipped

- A small C++ shim, core/04-inference/shim/
  (pa_chat_templates.h/.cpp, with its own README): two
  stateless extern "C" calls over the common layer. One
  answers whether the loaded model's template declares
  enable_thinking; the other renders system plus user
  through the jinja path with the flag set, under the
  same two-call buffer contract as
  llama_chat_apply_template. Built for Android with
  -static-libstdc++ so its NEEDED list is shipped
  siblings plus system libraries only.
- libllama-common.so now ships in the APK, stripped at
  packaging like libphoneagent.so (5,051,592 bytes
  stripped, against 98,659,024 unstripped), beside
  libpa_chat_templates.so (241,064 bytes stripped). The
  readelf sweep over all eight shipped libraries is
  clean: NEEDED entries are siblings or Android system
  libraries only.
- The plumbing: the resolved local TOGGLE level rides
  from the runners through ChatEngine's thinking sync
  into LocalProvider, which turns it into a per-turn
  bridge instruction beside the system prompt override
  (nativeSetLocalThinking: 0 off, 1 on, anything else no
  instruction). The prompt layer renders through the
  shim only when an instruction is present AND the
  loaded model's template declares the variable; every
  other local render is the classic path, byte for byte.
  A template without the variable therefore behaves
  exactly as before, which is the original's own
  property, not a silent no-op dressed as control: the
  support query is what decides, per model, at run time.
- The prefill shape, found while proving the On turn:
  a thinking render can end with the think block already
  open ("<think>" plus blank lines), so the model
  streams its reasoning with no opening tag and only the
  closing tag appears. The original's bridge detects
  exactly this on its rendered prompt and tells its UI
  through a thinking_prefill event (local_chat.cpp line
  265). Here, the session runs those pieces through a
  ThinkFilter that starts inside the block, and records
  the prefill thought on the session; the bridge ORs it
  into the turn's thought record on all three generate
  entries (plain, grammar, media). Without this, the On
  turn's reasoning showed as answer text and the thought
  record read false; the first emulator On capture
  (576) shows that defect on the pre-fix build, kept as
  the before picture.

## Proof

- Host, the shim against the real model files
  (scratch/r3b-host-proof): support=1 for both the
  Qwen3.5-4B SOMPOA file and the catalog Qwen3.5-0.8B
  file; the thinking-off render (159 bytes) pre-fills an
  empty think block after the assistant marker, the
  thinking-on render (148 bytes) leaves the block open.
- Host, through the real pa-inference session (a
  temporary smoke bin, run and then removed): mode none
  ok=true with the model's own thought; mode off ok=true
  with ever_thought=false and a direct answer; mode on
  ok=true with prefill_thought=true, the reasoning held
  back by the session filter and only the answer
  visible.
- Android, the shim cross-compiled and run on the proof
  emulator against the APK's own shipped libraries:
  support=1 and both renders byte-identical to the host.
- Emulator (own instance harness24 on port 5600,
  versionCode 68 verified by dumpsys before captures):
  captures 571 to 577. The picker on the local model
  shows the TOGGLE ladder with the new line "On this
  device, thinking follows the model's own template."
  (573). The Off turn answered directly in 147s with the
  diag record thought=false (574). The On turn on the
  pre-fix build leaked its reasoning as answer text over
  666s (576, the defect above). On the fixed build the
  same kind of turn (a fresh question, 19 plus 24) ran
  631s and closed with the diag record thought=true and
  no reasoning anywhere in the visible thread (577); its
  final step's visible answer was empty because the
  0.8B stayed inside its think block to the step cap, so
  everything it produced was thought content and was
  held back, which is the filter doing its job on a
  model that did not close its block. The full
  think-then-answer cycle, with the answer visible after
  the held-back reasoning, is the host session proof
  above.
- One transient, recorded for honesty: the very first
  send on the fresh clone failed in the same second
  (diag: generate result ok=false) after two rapid app
  restarts and a backgrounding during setup. The same
  APK, model, and stored level then completed every
  later turn, and the parent build (0.36.22) generated
  normally on the same instance in between. No code path
  was found that fails that way, and it did not recur;
  it is written down here rather than smoothed over.

## Gates

- cargo test --workspace: 1,333 passed, 0 failed.
- clippy on pa-inference and pa-android-core: clean
  apart from the standing pa-pals warning that predates
  this lane.
- cargo fmt --check on both crates: clean.
- javac over the full app tree: 0 errors.
- Release APK built on ubuntu-server from the branch
  tree: 139,733,251 bytes (cap 146,800,640), signer
  SHA-256 unchanged
  (175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d),
  versionCode 68, readelf sweep clean over eight
  libraries.

## What remains

- NG10 itself stays open until R3 (0.36.23) and R5
  (0.36.25) land; this release closes the R3b remainder
  R1 named.
- The phone proof is still David's: the binding is
  proven on the emulator's translated ARM and on host,
  not on his TCL with his real Qwen3.5-4B file. The
  template property is per model file, so his file's
  behavior is the same code path the 4B SOMPOA host
  proof already exercised (support=1, both renders
  correct), but the on-phone turn is his to run.
- Models whose templates do not declare enable_thinking
  keep the classic render. That is a property of those
  templates, surfaced per model by the support query,
  not a setting this release can override honestly.
