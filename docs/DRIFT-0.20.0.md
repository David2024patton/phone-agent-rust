# Drift ledger: v0.20.0, the multimodal stage (the model's eyes and ears)

This release pulls one stage forward out of plan order. The
LFM3-Omni work was briefed on 2026-12-20 after David asked
whether the model could run on his phone, and David's order
the same night (2026-12-20 23:15 EST) was "Pull the eyes and
ears work forward": it ships as 0.20.0, ahead of Phase 8
hands. The stage brief is brief-0.20.0-omni.md in the project
folder outside the repo. Two carried items ride with it:
finding F-1 from DRIFT-0.19.0.md and the Item B sign-in list
correction. Two more items from David ride with it: Item C
(the icon goes transparent) and Item D (the living emblem).
Both are recorded in their own sections below.

## The gate that ran first: the host proof

Per the brief, no Android work started until the pinned
llama.cpp (commit 4530d1c) proved the model pair on this
machine through the multimodal library. It passed:

- llama-mtmd-cli, built from the pinned clone, answered a
  question about the mtmd tree's test-1.jpeg (the New York
  Times Apollo 11 front page) correctly: men walk on the
  moon, astronauts land on the plain and collect rocks,
  planting a flag.
- The same binary transcribed the tree's test-2.mp3, a
  spoken narration, coherently and accurately.
- The record is in the project folder:
  build/mtmd-proof/PROOF.md, image-proof.txt,
  audio-proof.txt.
- After the Android engine work, our own Rust path (the new
  pa-mtmd-proof bin over pa-inference's Session) reproduced
  both answers: build/mtmd-proof/rust-image-proof.txt and
  rust-audio-proof.txt. Support line: vision=true,
  audio=true, audio_sample_rate=16000. Media tokens: image
  300, audio 218.

The model pair, exactly as shipped in the library:
ggml-org/LFM3-Omni-2B-GGUF. Main file
LFM3-Omni-2B-Q4_K_M.gguf, 1,099,630,048 bytes. Companion
mmproj-LFM3-Omni-2B-Q8_0.gguf, 506,842,432 bytes, md5
fe1a417899a69455ec382898e0fee8ec (verified against a second
independent download fetched on the server).

## Speech out: the named remainder for Phase 13

The brief allowed speech out only on a passed host proof of
a runnable driver. There is none at the pinned commit:
mtmd_helper_gen_audio_* exists inside libmtmd
(tools/mtmd/mtmd-helper-gen.cpp, the lfm3a-gen path) but has
no caller anywhere in the tree, and llama-mtmd-cli itself
prints "Hint: for TTS models, please use llama-tts". So
speech out is NOT in this release. The speech_out_enabled
setting exists in 01-config (default false) documented as
reserved, and no surface consumes it. The remainder belongs
to Phase 13, with this evidence attached.

## What shipped

### The engine (core/04-inference, app-core)

- libmtmd.so built for Android (arm64-v8a, NDK r27c,
  GGML_OPENMP=OFF, LLAMA_BUILD_MTMD=ON) from the pinned
  clone and shipped in the APK. Its readelf NEEDED list is
  only the sibling ggml/llama libraries and Android system
  libraries; the full sweep over every library in the
  finished APK is in the Captures section.
- pa-inference gained a hand-rolled mtmd FFI in the same
  style as the llama FFI (sys/mtmd_types.rs,
  sys/mtmd_params.rs, sys/mtmd_functions.rs; struct sizes
  measured with a C probe against the real headers and
  asserted in tests). Session::load_multimodal loads the
  model and its projector together; a projector failure
  fails the whole load. Session::generate_media runs text
  plus image and audio inputs through the mtmd chunk flow;
  an empty media list delegates to the plain text path.
- app-core gained the JNI doors: nativeLoadMultimodal,
  nativeGenerateMedia, nativeMediaSupportJson,
  nativeLastMediaTokens. Diagnostics log only the media
  kind and byte size, never content or paths.

### The library (core/01-config, core/02-model-store)

- New named settings: multimodal_enabled (true),
  media_max_image_bytes (12,000,000),
  media_max_audio_seconds (300), media_max_image_edge_px
  (2048), hero_motion_enabled (true), speech_out_enabled
  (false, reserved; see above).
- The library gains a fourth entry beside the three tiers:
  LFM3-Omni, with its companion file and its senses line
  "Sees photos, hears audio". The first-run chooser still
  shows exactly the three tiers (nativeChooserJson is
  untouched); the library surfaces read nativeLibraryJson.
  Fit for a pair is judged on the pair's total bytes.
- Pairing rule (core/02-model-store/src/pairing.rs): a
  file whose name starts with mmproj- is a companion; it
  pairs with the model whose stem matches. Imported pairs
  follow the same rule (see the app section).

### The app (app-android)

- Pair downloads run as one DownloadService run: main file
  first, then the companion, with the progress text naming
  which file is moving ("Model file", then "Vision and
  audio file"). A pair counts as downloaded only when both
  files sit at their exact byte counts. If the companion is
  missing, the model still loads text-only and its rows say
  so ("Vision and audio file missing: text only for now").
- Imports pair the same way: a companion never renders as
  its own model row, the paired model's row gains its
  senses, and deleting the model deletes the companion.
- LocalProvider loads through nativeLoadMultimodal when
  the companion is present and complete, reads the media
  support once after the load, and generateMedia mirrors
  generate, including the system-prompt handling.
- ChatEngine.executeMedia runs media turns: it never
  routes, and it refuses in plain words unless the current
  provider is a ready local provider whose loaded support
  covers every attached kind.
- The composer's plus sheet: "Photo or image" and "Audio
  clip" are live rows. When attaching is impossible the row
  says why instead (attachments switched off; only the
  on-device model can look at attachments; this model
  cannot see photos or hear audio). Picked files are
  copied into the app's private chat-media folder, shown
  as removable chips above the composer, and stored with
  the message; the chat log renders the chips on the user
  bubble, and resending the last user turn carries its
  media again.
- Refusals are popups in plain words, with the real
  numbers from the settings: a photo over
  media_max_image_bytes ("This photo is 20 MB. The largest
  photo the model can take is 12 MB."), an audio clip over
  media_max_audio_seconds, and attachments switched off.
  An image whose edges pass media_max_image_edge_px is
  downscaled in the copy, with a diagnostics line naming
  the resize; that is the only silent transformation, and
  it is logged.
- The Context sheet's Session Tokens grid gains a "Photos
  and audio" line carrying the real media token count of
  the last media turn (300 for the proof photo below), and
  0 on text turns. Nothing is fabricated.

## Finding F-1: closed

DRIFT-0.19.0.md recorded a latent fence gap: the agent
session fenced only classified tool calls, so a call whose
registry returned no tool_info skipped the policy pass. The
recorded recommendation is now the behavior, at both
layers:

- Session layer (core/07-agent-loop): a call with no
  classification from a registry that offers tool schemas
  is refused as a registry contract violation. It never
  runs, the ledger records it as refused, and diagnostics
  name it: "registry contract violation: tool call {name}
  has no classification from a registry that offers tool
  schemas, so it was refused and never ran". The empty
  registry's honest no-tools answer is unchanged.
- Registry layer (app-core MultiRegistry::lookup): a name
  matching an installed family's predicate with no
  classification returns a refused error naming the
  violation, without executing.
- Tests: the fence proof family gains
  unclassified_executable_call_is_refused_and_never_runs
  (a registry double that offers a schema, classifies
  nothing, and counts lookups; the count stays zero) and
  empty_registry_unclassified_call_still_gets_no_tools_text.
- One honest gap: the registry-layer branch has no unit
  test. MultiRegistry is a private struct whose families
  are concrete connector registries, and every family's
  tool_info classifies every name its predicate matches,
  so the branch cannot be triggered without new test
  scaffolding. None was built; the session-layer test
  proves the fence itself, and the registry branch is a
  second lock on the same door, guarded in code.

## Item B: the sign-in list is the screen now

In 0.19.0 the chat toolbar's sign-in button opened
SettingsActivity with its title overridden to "Sign in":
a retitle, landing on the whole Settings home with the
sign-in list buried in its Integrations section. David
asked for one button that shows the list of everything he
can log into. Correction shipped here: a dedicated
SignInListActivity whose whole content is the list. The
toolbar button (in MainActivity, and now also the header
button in HomeSurface, which still used the retitle route)
opens it directly. The rows are the six forges in the
Settings visual language: GitHub, GitLab, Forgejo,
Bitbucket, Azure DevOps, SourceHut, each opening its
connector screen as before. Capture 100-signin-list.png
was taken immediately after the toolbar tap: the first
thing seen is the list itself. SettingsActivity's
EXTRA_TITLE mechanism remains in place with no caller.

## Item C: the icon goes transparent

David saw the white surround that 0.19.0 shipped on his
phone and chose transparent instead (2026-12-21 00:08
EST), superseding the white. The 0.19.0 reasoning stands
as history: a transparent adaptive background is at each
launcher's mercy. David's order overrides it.

What shipped: the emblem artwork itself on full
transparency everywhere transparency exists. The adaptive
background is @android:color/transparent; the foreground
PNGs were verified already-clean silhouette cutouts at all
five densities (transparent corners everywhere, one
centered emblem per density, no stray opaque pixels), so
no regeneration was needed; the legacy and round PNGs
were rebuilt as the same cutout resampled onto full
transparency, with RGB zeroed under fully transparent
pixels. Asset proof: corners alpha [0,0,0,0] at every
density for foreground and legacy; the legacy file is
pixel-exactly the clean resample of the foreground.
Disclosed: 2 of 15,135 interior pixels exceed their local
window range (xhdpi (37,46) by 8, xxhdpi (57,56) by 3),
both at the emblem's brightest highlight edge and
consistent with resampling ringing, not matte
contamination.

The result varies by launcher by design: a launcher may
still composite its own backing behind the mask. The asset
itself carries no surround. Captures 101-launcher-home.png
and 102-launcher-drawer.png show this emulator's launcher:
in the drawer the emblem sits directly on the drawer's own
dark background, where every other icon sits inside a
white or colored circle.

## Item D: the living emblem, mechanical

David's order (2026-12-21 00:08 EST) made the in-app hero
emblem a living, interactive mark. His correction minutes
later (00:09 EST) sets the motion language, in his words:
"My logo is more machinery than liquid." The liquid
vocabulary in the first draft of this item (morphing blob,
flowing light, breathing scale) was dropped entirely. What
shipped is mechanical:

- HeroEmblemView (its own file, Canvas only, no emoji, no
  video or GIF assets) draws David's emblem with, over its
  rim, a 24-segment ring in the emblem's teal-to-blue
  colors that turns in stepped half-segment increments
  (7.5 degrees per step, a short eased step, then held; no
  drift), six armor plates on an inner radius, and a seam
  scan of three lit segments advancing one segment at a
  time.
- States: IDLE steps the ring every 2,400 ms with one scan
  pass every 5,200 ms. WORKING (thinking or generating)
  steps every 700 ms, cycles the scan continuously, locks
  the plates once on entry, and starts a scan at once. A
  tap gets a mechanical answer only: the plates compress a
  fraction, hold, and return (300 ms); nothing else happens
  behind the tap.
- The loop runs only while the view is attached and shown,
  and stops on detach. hero_motion_enabled (default on)
  gates it, and the system reduced-motion setting stills
  it too; with motion off, the static emblem shows exactly
  as before. Diagnostics log loop start and stop, state
  switches, tap answers, and still verdicts with reasons.
- The state feed is GenerationState, set from ChatRunner's
  turn lifecycle (its single settle point covers every
  exit path). Named gap: agent runs (the AgentDriver step
  machine) do not feed it; there is no single run
  start/finish seam there, and per-step wiring would flap
  the emblem. A coordinator decision if David wants agent
  runs to drive it too.
- The view is state-driven with a reserved level input
  (setLevel, 0..1, stored and clamped, driving nothing in
  this release). Forward note from David (2026-12-21 00:11
  EST): when voice lands in Phase 13, the emblem animates
  with the voice so the mark looks like it is talking;
  Phase 13 will feed the level from the microphone while
  listening and from the speech output while the app
  talks, without reworking the view. The same order is
  recorded as a Settled line under Phase 13 in
  HARNESS-PLAN.md.
- The onboarding welcome mark stays a static brand mark by
  design (a transient first-run screen with no generation
  state to reflect). The launcher icon does not animate;
  Android does not allow it.
- A defect the captures caught and this release fixed:
  the first build decoded R.mipmap.ic_launcher for the
  emblem bitmap; on API 26+ that id is the adaptive-icon
  XML, which BitmapFactory cannot decode, so the hero
  showed the ring with an empty center. The view now
  decodes the ic_launcher_foreground PNG and logs a
  diagnostics line if the art ever fails to decode.
  Captures 105 (idle) and 107 (working) show the fixed
  rendering; the frame sequence from the proof video
  shows the scan traveling (bottom at 0 s, top at 4 s,
  bottom-left at 8 s) and the ring stepped between frames.
- Proof video: app-captures/captures/hero-motion-0.20.0.mp4
  (32 s screen recording on the emulator: idle, the tap
  answer, and the working cycle during a real media turn;
  diagnostics logged "hero emblem: tap answer (plate
  press)" at 06:06:15 and the state switches at 06:02:55
  and 06:07:46). Stills: 105-hero-idle.png and
  107-hero-working.png. A dedicated tap still was not
  captured: the press lasts 300 ms; the video and the
  diagnostics line are the tap proof.

## Captures

All in app-captures/captures/, taken on the ubuntu-server
emulator running this release, and viewed by the
coordinator:

- 100-signin-list.png: the sign-in list immediately after
  the toolbar tap (Item B).
- 101-launcher-home.png, 102-launcher-drawer.png: the
  transparent icon on the emulator launcher (Item C).
- 103-library-pair-row.png: the model picker with the
  LFM3-Omni row: "Sees photos, hears audio", no
  not-downloaded note, the pair present.
- 104-media-chat-asking.png and 104b-media-turn-thinking.png:
  the photo attached as a chip above the composer, then
  sent, the chip on the user bubble, Thinking.
- 105-hero-idle.png, 107-hero-working.png: the hero emblem
  at idle and working (Item D).
- 106-oversized-refusal.png: the "Photo is too large"
  popup over a 20 MB photo, naming the 12 MB limit.
- 108-media-chat-answer.png: the model's answer about the
  photo, in the shipped app: the Apollo 11 front page,
  "MEN WALK ON MOON", "ASTRONAUTS LAND ON PLAIN; COLLECT
  ROCKS, PLANT FLAG", the Eagle landing. Footer: LFM3-Omni.
  Diagnostics: "media generate result ok=true,
  mediaTokens=300", the same 300 the host proof counted.
- 109-audio-chat-answer.png: the model's answer about the
  audio clip, in the shipped app: a faithful transcription
  of the narration ("The New York Times from July 21st,
  1969. This isn't just newsprint and ink... Men walk on
  moon declares the bold headline across America's
  newspaper of record."). Footer: 127s, LFM3-Omni.
  Diagnostics: "media generate result ok=true,
  mediaTokens=218", the same 218 the host proof counted.
- hero-motion-0.20.0.mp4: the Item D proof video.

The library TierCard's both-sizes line ("Vision and audio
file: 484 MB · GGUF", with the main size on the card) is
code-proven; a dedicated capture of that card was not
taken, because the pick-only library surface sits behind
the completed-onboarding gate on this emulator profile.
The picker capture (103) shows the pair row and its senses
line.

Also captured in passing, the blocked-state honesty: with
a remote model current, the plus sheet's attach rows carry
"Only the on-device model can look at attachments. Switch
to it to attach." instead of opening a picker.

## Gates

- cargo test --workspace: 702 passed, 0 failed.
- cargo clippy --workspace -- -D warnings: clean (one
  pre-existing manifest lints note, no findings).
- cargo fmt --all -- --check: clean.
- Full app Java tree compiles with the build.sh javac
  invocation (the hero bitmap fix rebuilt and re-verified
  after the first capture round).
- readelf sweep over every .so in the finished APK:
  libggml-base (libm, libdl, libc), libggml-cpu
  (+libggml-base), libggml (+libggml set), libllama
  (+libggml set), libmtmd (libllama, libggml, libggml-cpu,
  libggml-base, libm, libdl, libc), libphoneagent
  (libllama, libmtmd, libdl, libm, libc). Only sibling and
  Android system libraries. No libomp, no libc++_shared.
- No-secret grep over the repo tree and the built APK:
  clean; the only tree hits are the obviously fake token
  fixtures in the GitHub and GitLab device-flow tests,
  present since 0.16.0 and 0.17.0.
- APK: 103,548,029 bytes, versionCode 28, signer SHA-256
  begins 175b1863 (the AlphaAide key).

## Deviations, with reasons

- Media chunk decode uses the mtmd helper's decode step
  over mtmd_encode_chunk output, as the pinned CLI does;
  the pinned public llama.h exposes no batch-of-embeddings
  entry point to hand-roll it.
- Prompt construction uses mtmd_tokenize with the default
  media marker rather than mtmd_tokenize_from_parts; same
  marker semantics, and the from-parts split is a
  demonstration alternative in the CLI's own comments.
- Pair download progress reports per file against its own
  total, with the part label naming the file; a single
  combined percent would have needed changes to both
  pollers' math.
- In the picker, a paired entry whose companion is missing
  reads as not downloaded, so tapping it resumes the
  companion download rather than selecting it; the
  text-only state is still reachable through a saved
  selection and is labeled in the rows.

## Honest remainder

- Speech out is Phase 13's, with the evidence above.
- Media attach is local-only in this build. Remote
  providers take no attachments yet; when remote media
  lands, the Phase 7 ladder rule applies to it (sending
  media to a remote door is a world-facing act and will
  ask like one). Recorded here so the rule is not lost.
- The multimodal on/off switch is config-side only in
  this release: multimodal_enabled lives in 01-config and
  the app reads it, but no in-app settings writer flips
  it yet.
- One observation from the capture walk: a thread restored
  through the workspace drawer after its activity was
  finished resolved its current provider to the global
  pick (Kilo), so its attach rows showed the remote-model
  note even though its last turn had run on the omni
  model, until the omni model was picked again for that
  chat. The per-chat pick machinery itself is Phase 4's
  and unchanged here; the behavior is recorded, not
  silently absorbed.
- Agent runs do not drive the hero emblem (see Item D).
- The registry-layer half of the F-1 fix has no unit test
  (see the F-1 section).
- The first full on-phone proof is David's: install
  0.20.0, ask the omni model about a photo and a voice
  clip on the TCL, and judge the transparent icon and the
  living emblem on his own launcher and home screen. The
  emulator ran this release's flows end to end (the pair
  loaded with vision=true and audio=true in the shipped
  app's own diagnostics, both media turns answered), but
  an emulator is not his phone.
